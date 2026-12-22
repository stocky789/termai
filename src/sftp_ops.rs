//! File operations behind the SFTP tab, the same for both panes: this computer
//! (`std::fs` / `tokio::fs`) and the server (SFTP). Copies stream through TermAI,
//! folders are walked recursively, and every batch (copy, move, delete) reports
//! progress, can be cancelled and asks once when names already exist.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context as _};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The error text of a cancelled job.
pub const CANCELLED: &str = "Cancelled";

/// Maximum concurrent remote `STAT` RPCs when resolving symlinks in a directory listing.
const MAX_STAT_CONCURRENCY: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// A folder, or a link to one.
    pub is_dir: bool,
    /// A symbolic link (`is_dir` and `size` describe what it points at).
    pub link: bool,
    /// A dot file (or a file with the Windows hidden attribute).
    pub hidden: bool,
    pub size: u64,
    /// Last modification, seconds since the Unix epoch.
    pub modified: Option<u64>,
    /// Unix permission bits, when known.
    pub perms: Option<u32>,
    /// The owner's name (or uid), when the server says.
    pub owner: Option<String>,
}

/// One side of the file manager.
#[derive(Clone)]
pub enum Fs {
    Local,
    Remote(Arc<SftpSession>),
}

impl Fs {
    pub fn is_remote(&self) -> bool {
        matches!(self, Fs::Remote(_))
    }

    /// Whether permission bits can be changed on this side.
    pub fn has_modes(&self) -> bool {
        self.is_remote() || cfg!(unix)
    }

    pub fn join(&self, dir: &str, name: &str) -> String {
        match self {
            Fs::Remote(_) if dir.ends_with('/') => format!("{dir}{name}"),
            Fs::Remote(_) => format!("{dir}/{name}"),
            Fs::Local => Path::new(dir).join(name).to_string_lossy().into_owned(),
        }
    }

    /// The folder holding `path`; None at the root.
    pub fn parent(&self, path: &str) -> Option<String> {
        match self {
            Fs::Remote(_) => remote_parent(path),
            Fs::Local => Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()),
        }
    }

    /// The last segment of `path`.
    pub fn name_of<'a>(&self, path: &'a str) -> &'a str {
        let seps: &[char] = if self.is_remote() || !cfg!(windows) { &['/'] } else { &['/', '\\'] };
        let t = path.trim_end_matches(seps);
        t.rsplit(seps).next().unwrap_or(t)
    }

    /// True when `path` is `dir` or inside it.
    pub fn is_within(&self, path: &str, dir: &str) -> bool {
        match self {
            Fs::Remote(_) => {
                let d = dir.trim_end_matches('/');
                path == dir || path.trim_end_matches('/') == d || path.starts_with(&format!("{d}/"))
            }
            Fs::Local => {
                if cfg!(windows) {
                    local_is_within_ci(path, dir)
                } else {
                    Path::new(path).starts_with(dir)
                }
            }
        }
    }

    pub fn same_path(&self, a: &str, b: &str) -> bool {
        match self {
            Fs::Remote(_) => a.trim_end_matches('/') == b.trim_end_matches('/'),
            Fs::Local => {
                if cfg!(windows) {
                    local_same_path_ci(a, b)
                } else {
                    Path::new(a) == Path::new(b)
                }
            }
        }
    }

    /// `path` with every link resolved; None when that isn't possible.
    async fn real_path(&self, path: &str) -> Option<String> {
        match self {
            Fs::Local => tokio::fs::canonicalize(path).await.ok().map(|p| p.to_string_lossy().into_owned()),
            Fs::Remote(s) => s.canonicalize(path).await.ok().map(|p| p.to_string()),
        }
    }

    /// The entries of a folder (without `.` and `..`); links say what they point at.
    pub async fn read_dir(&self, dir: &str) -> anyhow::Result<Vec<Entry>> {
        match self {
            Fs::Local => {
                let dir = dir.to_string();
                tokio::task::spawn_blocking(move || local_list(&dir)).await?
            }
            Fs::Remote(s) => {
                let mut out = vec![];
                let mut links = tokio::task::JoinSet::new();
                let sem = Arc::new(tokio::sync::Semaphore::new(MAX_STAT_CONCURRENCY));
                for e in s.read_dir(dir).await? {
                    let name = e.file_name();
                    if name == "." || name == ".." {
                        continue;
                    }
                    let en = remote_entry(name, &e.metadata());
                    if en.link {
                        // Resolve link targets with bounded concurrency so large folders
                        // like /usr/bin don't flood the SFTP channel with hundreds of RPCs.
                        let (s, path, i, sem) = (s.clone(), self.join(dir, &en.name), out.len(), sem.clone());
                        links.spawn(async move {
                            let _permit = sem.acquire_owned().await.ok()?;
                            Some((i, s.metadata(path).await.ok()))
                        });
                    }
                    out.push(en);
                }
                while let Some(r) = links.join_next().await {
                    if let Ok(Some((i, Some(md)))) = r {
                        out[i].is_dir = md.is_dir();
                        out[i].size = md.size.unwrap_or(0);
                    }
                }
                Ok(out)
            }
        }
    }

    /// What is at `path` without following a link there; None when nothing is.
    pub async fn lstat(&self, path: &str) -> anyhow::Result<Option<Entry>> {
        let name = self.name_of(path).to_string();
        match self {
            Fs::Local => {
                let path = path.to_string();
                tokio::task::spawn_blocking(move || match std::fs::symlink_metadata(&path) {
                    Ok(md) => Ok(Some(local_entry(name, &md, md.file_type().is_symlink()))),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                })
                .await?
            }
            Fs::Remote(s) => match s.symlink_metadata(path).await {
                Ok(md) => Ok(Some(remote_entry(name, &md))),
                Err(e) if not_found(&e) => Ok(None),
                Err(e) => Err(e.into()),
            },
        }
    }

    /// What is at `path`, following links.
    pub async fn stat(&self, path: &str) -> anyhow::Result<Entry> {
        let name = self.name_of(path).to_string();
        match self {
            Fs::Local => {
                let path = path.to_string();
                tokio::task::spawn_blocking(move || {
                    let link = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink());
                    Ok(local_entry(name, &std::fs::metadata(&path)?, link))
                })
                .await?
            }
            Fs::Remote(s) => {
                let link = s.symlink_metadata(path).await.is_ok_and(|m| m.file_type().is_symlink());
                let mut e = remote_entry(name, &s.metadata(path).await?);
                e.link = link;
                Ok(e)
            }
        }
    }

    pub async fn mkdir(&self, path: &str) -> anyhow::Result<()> {
        match self {
            Fs::Local => tokio::fs::create_dir(path).await?,
            Fs::Remote(s) => s.create_dir(path).await?,
        }
        Ok(())
    }

    /// Removes a file or a link.
    pub async fn remove_file(&self, path: &str) -> anyhow::Result<()> {
        match self {
            Fs::Local => {
                if let Err(e) = tokio::fs::remove_file(path).await {
                    // Windows: a link to a folder goes like a folder.
                    if tokio::fs::remove_dir(path).await.is_err() {
                        return Err(e.into());
                    }
                }
            }
            Fs::Remote(s) => s.remove_file(path).await?,
        }
        Ok(())
    }

    /// Removes an empty folder.
    pub async fn remove_dir(&self, path: &str) -> anyhow::Result<()> {
        match self {
            Fs::Local => tokio::fs::remove_dir(path).await?,
            Fs::Remote(s) => s.remove_dir(path).await?,
        }
        Ok(())
    }

    pub async fn rename(&self, from: &str, to: &str) -> anyhow::Result<()> {
        match self {
            Fs::Local => tokio::fs::rename(from, to).await?,
            Fs::Remote(s) => s.rename(from, to).await?,
        }
        Ok(())
    }

    pub async fn reader(&self, path: &str) -> anyhow::Result<Box<dyn AsyncRead + Unpin + Send>> {
        Ok(match self {
            Fs::Local => Box::new(tokio::fs::File::open(path).await?),
            Fs::Remote(s) => Box::new(s.open(path).await?),
        })
    }

    /// Creates (or truncates) a file for writing; an existing file keeps its permissions.
    pub async fn writer(&self, path: &str) -> anyhow::Result<Box<dyn AsyncWrite + Unpin + Send>> {
        Ok(match self {
            Fs::Local => Box::new(tokio::fs::File::create(path).await?),
            Fs::Remote(s) => Box::new(s.create(path).await?),
        })
    }

    /// Sets the permission bits (no-op where there are none).
    pub async fn set_mode(&self, path: &str, mode: u32) -> anyhow::Result<()> {
        match self {
            Fs::Remote(s) => {
                let mut a = FileAttributes::empty();
                a.permissions = Some(mode & 0o7777);
                s.set_metadata(path, a).await?;
            }
            #[cfg(unix)]
            Fs::Local => {
                use std::os::unix::fs::PermissionsExt;
                tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o7777)).await?;
            }
            #[cfg(not(unix))]
            Fs::Local => {}
        }
        Ok(())
    }

    /// Sets the modification (and access) time.
    async fn set_mtime(&self, path: &str, secs: u64) -> anyhow::Result<()> {
        match self {
            Fs::Remote(s) => {
                // SFTP v3 uses unsigned 32-bit epoch seconds; clamp instead of wrapping.
                let clamped = u32::try_from(secs).unwrap_or(u32::MAX);
                let mut a = FileAttributes::empty();
                a.atime = Some(clamped);
                a.mtime = Some(clamped);
                s.set_metadata(path, a).await?;
            }
            Fs::Local => {
                let path = path.to_string();
                tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
                    let Some(t) = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(secs)) else {
                        return Ok(());
                    };
                    std::fs::File::options().write(true).open(&path)?.set_modified(t)?;
                    Ok(())
                })
                .await??;
            }
        }
        Ok(())
    }

    /// The whole file, refused when bigger than `max` bytes.
    pub async fn read_all(&self, path: &str, max: u64) -> anyhow::Result<Vec<u8>> {
        let size = self.stat(path).await?.size;
        if size > max {
            bail!("{} is {}; files over {} open in the editor only after downloading", self.name_of(path), human_size(size), human_size(max));
        }
        let cap = (size as usize).min(max as usize).min(4 * 1024 * 1024);
        let mut out = Vec::with_capacity(cap);
        let mut reader = self.reader(path).await?.take(max.saturating_add(1));
        reader.read_to_end(&mut out).await?;
        if out.len() as u64 > max {
            bail!("{} is larger than {}; files over {} open in the editor only after downloading", self.name_of(path), human_size(max), human_size(max));
        }
        Ok(out)
    }

    /// Builds a unique staging path in the same folder as `target`.
    fn staging_path(&self, target: &str, tag: &str) -> Option<String> {
        if target.trim_end_matches(['/', '\\']).is_empty() {
            return None;
        }
        let name = format!(".termai-{tag}-{}", uuid::Uuid::new_v4().simple());
        match self {
            Fs::Remote(_) => match remote_parent(target) {
                Some(p) => Some(self.join(&p, &name)),
                None if !target.contains('/') => Some(name),
                None => None,
            },
            Fs::Local => Path::new(target).parent().map(|p| p.join(&name).to_string_lossy().into_owned()),
        }
    }

    /// Creates a new staging file with an explicit Unix mode when supplied, so
    /// restricted files (e.g. `0600`) are never temporarily world-readable.
    async fn create_staged(&self, path: &str, mode: Option<u32>) -> anyhow::Result<Box<dyn AsyncWrite + Unpin + Send>> {
        match self {
            Fs::Local => {
                let mut opts = tokio::fs::OpenOptions::new();
                opts.write(true).create_new(true);
                #[cfg(unix)]
                if let Some(m) = mode {
                    opts.mode(m & 0o7777);
                }
                #[cfg(not(unix))]
                let _ = mode;
                Ok(Box::new(opts.open(path).await?))
            }
            Fs::Remote(s) => {
                let mut attrs = FileAttributes::empty();
                if let Some(m) = mode {
                    attrs.permissions = Some(m & 0o7777);
                }
                let f = s
                    .open_with_flags_and_attributes(
                        path,
                        OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
                        attrs,
                    )
                    .await?;
                Ok(Box::new(f))
            }
        }
    }

    /// Inspects an existing destination file to decide whether temp-file staging
    /// can safely preserve its permissions, ownership, symlinks and hardlinks.
    async fn existing_file_info(&self, path: &str) -> Option<ExistingFileInfo> {
        match self {
            Fs::Local => {
                let path = path.to_string();
                tokio::task::spawn_blocking(move || {
                    let md = std::fs::symlink_metadata(&path).ok()?;
                    let is_link = md.file_type().is_symlink();
                    let readonly = md.permissions().readonly();
                    #[cfg(unix)]
                    let (mode, extra_in_place) = {
                        use std::os::unix::fs::{MetadataExt, PermissionsExt};
                        let m = md.permissions().mode() & 0o7777;
                        let owner_readonly = m & 0o200 == 0;
                        let hardlinked = md.nlink() > 1;
                        let diff_owner = unsafe { md.uid() != libc::geteuid() || md.gid() != libc::getegid() };
                        (Some(m), owner_readonly || hardlinked || diff_owner)
                    };
                    #[cfg(not(unix))]
                    let (mode, extra_in_place) = (None, false);
                    Some(ExistingFileInfo {
                        mode,
                        in_place_only: is_link || readonly || extra_in_place,
                        remote_uid: None,
                        remote_gid: None,
                    })
                })
                .await
                .ok()
                .flatten()
            }
            Fs::Remote(s) => {
                let md = s.symlink_metadata(path).await.ok()?;
                let is_link = md.file_type().is_symlink();
                let mode = md.permissions.map(|m| m & 0o7777);
                let readonly = mode.is_some_and(|m| m & 0o200 == 0);
                Some(ExistingFileInfo {
                    mode,
                    in_place_only: is_link || readonly,
                    remote_uid: md.uid,
                    remote_gid: md.gid,
                })
            }
        }
    }

    /// Verifies that a newly created remote staging file has the same uid/gid as the
    /// existing destination (when reported), so replacing it won't silently change ownership.
    async fn staged_owner_matches(&self, tmp: &str, existing: &ExistingFileInfo) -> bool {
        let Fs::Remote(s) = self else {
            return true;
        };
        if existing.remote_uid.is_none() && existing.remote_gid.is_none() {
            return true;
        }
        let Ok(md) = s.symlink_metadata(tmp).await else {
            return true;
        };
        let uid_ok = existing.remote_uid.is_none() || md.uid.is_none() || existing.remote_uid == md.uid;
        let gid_ok = existing.remote_gid.is_none() || md.gid.is_none() || existing.remote_gid == md.gid;
        uid_ok && gid_ok
    }

    /// Renames `tmp` over `target`, preferring `posix-rename@openssh.com` on SFTP when
    /// advertised for a single-step atomic overwrite, and falling back to standard
    /// `rename` (with a two-step backup swap on SFTP v3 servers that reject overwriting
    /// an existing destination).
    async fn commit_staged(&self, tmp: &str, target: &str) -> Result<(), CommitError> {
        if let Fs::Remote(s) = self {
            match s.posix_rename(tmp, target).await {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(_) => return Err(CommitError::Failed),
            }
        }
        match self.rename(tmp, target).await {
            Ok(()) => Ok(()),
            Err(_) => {
                if self.lstat(target).await.ok().flatten().is_some() {
                    if let Some(bak) = self.staging_path(target, "bak") {
                        if self.rename(target, &bak).await.is_ok() {
                            match self.rename(tmp, target).await {
                                Ok(()) => {
                                    let _ = self.remove_file(&bak).await;
                                    return Ok(());
                                }
                                Err(e2) => {
                                    if let Err(rb_err) = self.rename(&bak, target).await {
                                        return Err(CommitError::RollbackFailed(anyhow!(
                                            "Could not replace {target} ({e2:#}) and restoring the original file failed ({rb_err:#}); original content is preserved at {bak}"
                                        )));
                                    }
                                    return Err(CommitError::Failed);
                                }
                            }
                        }
                    }
                }
                Err(CommitError::Failed)
            }
        }
    }

    /// Writes `data` over the file (creating it), using an atomic temp-file + rename
    /// when safe so a mid-save disconnect never leaves a truncated file. Falls back
    /// to an in-place write for symlinks, read-only files, hardlinks, different
    /// owners/groups, or when permissions cannot be preserved on the staging file.
    pub async fn write_all(&self, path: &str, data: &[u8]) -> anyhow::Result<()> {
        let existing = self.existing_file_info(path).await;
        let can_stage = existing.as_ref().is_none_or(|e| !e.in_place_only);
        let orig_mode = if self.has_modes() { existing.as_ref().and_then(|e| e.mode) } else { None };
        if can_stage {
            if let Some(tmp) = self.staging_path(path, "save") {
                if let Ok(mut w) = self.create_staged(&tmp, orig_mode).await {
                    let owner_ok = match existing.as_ref() {
                        Some(ex) => self.staged_owner_matches(&tmp, ex).await,
                        None => true,
                    };
                    if !owner_ok {
                        drop(w);
                        let _ = self.remove_file(&tmp).await;
                    } else {
                        let write_res = async {
                            w.write_all(data).await?;
                            w.shutdown().await?;
                            anyhow::Ok(())
                        }
                        .await;
                        drop(w);
                        if let Err(e) = write_res {
                            let _ = self.remove_file(&tmp).await;
                            return Err(e);
                        }
                        let mode_ok = match orig_mode {
                            Some(m) => self.set_mode(&tmp, m).await.is_ok(),
                            None => true,
                        };
                        if mode_ok {
                            match self.commit_staged(&tmp, path).await {
                                Ok(()) => return Ok(()),
                                Err(CommitError::RollbackFailed(e)) => {
                                    let _ = self.remove_file(&tmp).await;
                                    return Err(e);
                                }
                                Err(CommitError::Failed) => {}
                            }
                        }
                        // Could not preserve mode or rename cleanly: remove temp and fall back to in-place write.
                        let _ = self.remove_file(&tmp).await;
                    }
                }
            }
        }
        let mut w = self.writer(path).await?;
        w.write_all(data).await?;
        w.shutdown().await?;
        Ok(())
    }

    /// Opens an existing regular file for writing, emptying it when `empty`; never creates one.
    pub(crate) async fn open_existing(&self, path: &str, empty: bool) -> anyhow::Result<Box<dyn AsyncWrite + Unpin + Send>> {
        match self {
            Fs::Local => {
                let mut opts = tokio::fs::OpenOptions::new();
                opts.write(true);
                // A pipe could have replaced the file since it was looked at.
                #[cfg(unix)]
                opts.custom_flags(libc::O_NONBLOCK);
                let f = opts.open(path).await?;
                if !f.metadata().await?.is_file() {
                    bail!("it is not a regular file");
                }
                if empty {
                    f.set_len(0).await?;
                }
                Ok(Box::new(f))
            }
            Fs::Remote(s) => {
                let flags = if empty { OpenFlags::WRITE | OpenFlags::TRUNCATE } else { OpenFlags::WRITE };
                Ok(Box::new(s.open_with_flags(path, flags).await?))
            }
        }
    }

    /// Renames `from` to `to`, replacing a file there.
    async fn rename_over(&self, from: &str, to: &str) -> anyhow::Result<()> {
        if let Fs::Remote(s) = self {
            if s.posix_rename(from, to).await? {
                return Ok(());
            }
            // Plain SFTP renames don't replace.
            if self.lstat(to).await?.is_some() {
                self.remove_file(to).await?;
            }
        }
        self.rename(from, to).await
    }

    /// Replaces the existing file `to` with the `size` bytes of `r`, for files too big for the
    /// encrypted backups: the version before stays next to it, and its path is returned.
    /// `to` only changes once everything has arrived, unless it must be written in place
    /// (hard links, another owner); then the old version is copied first.
    pub(crate) async fn replace_keeping_old(&self, to: &str, r: &mut (dyn AsyncRead + Unpin + Send), size: u64, mode: Option<u32>) -> anyhow::Result<String> {
        // A link stays a link to the file.
        let is_link = self.lstat(to).await?.is_some_and(|e| e.link);
        let to = if is_link { self.real_path(to).await.ok_or_else(|| anyhow!("its link could not be followed"))? } else { to.to_string() };
        let old = format!("{to}{OLD_SUFFIX}");
        if self.lstat(&old).await?.is_some_and(|e| e.is_dir) {
            bail!("the version before could not be kept: {old} is a folder");
        }
        let existing = self.existing_file_info(&to).await.ok_or_else(|| anyhow!("it could not be examined"))?;
        // Permission to write is asked of the file itself, not just of its folder.
        drop(self.open_existing(&to, false).await?);
        let staging = || self.staging_path(&to, "copy").ok_or_else(|| anyhow!("it has no folder"));
        const NO_ROOM: &str = "the version before could not be kept next to it, so nothing was changed";

        if !existing.in_place_only {
            let new_mode = if self.has_modes() { mode.or(existing.mode) } else { None };
            let tmp = TempFile::new(self, staging()?);
            let mut w = self.create_staged(&tmp.path, new_mode).await.context(NO_ROOM)?;
            if self.staged_owner_matches(&tmp.path, &existing).await {
                copy_exactly(r, w.as_mut(), size).await.context("nothing was changed")?;
                drop(w);
                if let Some(m) = new_mode {
                    let _ = self.set_mode(&tmp.path, m).await;
                }
                self.rename_over(&to, &old).await.context(NO_ROOM)?;
                if let Err(e) = self.rename(&tmp.path, &to).await {
                    if let Err(back) = self.rename(&old, &to).await {
                        bail!("{e:#}; the version before is at {old} and could not be put back ({back:#})");
                    }
                    return Err(e.context("nothing was changed"));
                }
                tmp.keep();
                return Ok(old);
            }
            drop(w);
            tmp.remove().await;
        }

        let tmp = TempFile::new(self, staging()?);
        let was = self.stat(&to).await?.size;
        let mut w = self.create_staged(&tmp.path, existing.mode).await.context(NO_ROOM)?;
        copy_exactly(self.reader(&to).await?.as_mut(), w.as_mut(), was).await.context(NO_ROOM)?;
        drop(w);
        self.rename_over(&tmp.path, &old).await.context(NO_ROOM)?;
        tmp.keep();
        let written = async {
            let mut w = self.open_existing(&to, true).await?;
            copy_exactly(r, w.as_mut(), size).await
        };
        written.await.with_context(|| format!("it may be incomplete; the version before is at {old}"))?;
        if let Some(m) = mode.filter(|_| self.has_modes()) {
            let _ = self.set_mode(&to, m).await;
        }
        Ok(old)
    }

    /// `name` in `dir`, numbered ("report (2).txt") until nothing has that name.
    pub async fn free_name(&self, dir: &str, name: &str, is_dir: bool) -> anyhow::Result<String> {
        for n in 2.. {
            let cand = numbered_name(name, n, is_dir);
            if self.lstat(&self.join(dir, &cand)).await?.is_none() {
                return Ok(cand);
            }
        }
        unreachable!()
    }
}

/// What identifies a file or folder on this computer (device and inode, or volume and
/// file id), whatever name it was reached by.
#[cfg(unix)]
fn local_file_id(path: &Path) -> std::io::Result<(u64, u128)> {
    use std::os::unix::fs::MetadataExt;
    let md = std::fs::metadata(path)?;
    Ok((md.dev(), md.ino().into()))
}
#[cfg(windows)]
fn local_file_id(path: &Path) -> std::io::Result<(u64, u128)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        FileIdInfo, GetFileInformationByHandle, GetFileInformationByHandleEx, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_INFO,
    };
    // No access rights are needed to ask; the flag lets folders be opened too.
    let f = std::fs::File::options().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path)?;
    // The 128-bit id first: the 64-bit one isn't unique on ReFS (Dev Drives).
    let mut id = FILE_ID_INFO::default();
    // SAFETY: the handle is open for the call; `id` is a writable struct of the size given.
    if unsafe { GetFileInformationByHandleEx(f.as_raw_handle(), FileIdInfo, (&mut id as *mut FILE_ID_INFO).cast(), std::mem::size_of::<FILE_ID_INFO>() as u32) } != 0 {
        return Ok((id.VolumeSerialNumber, u128::from_le_bytes(id.FileId.Identifier)));
    }
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: as above.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let index = (u128::from(info.nFileIndexHigh) << 32) | u128::from(info.nFileIndexLow);
    if index == 0 {
        // Some network drives have no ids.
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    Ok((info.dwVolumeSerialNumber.into(), index))
}

/// Whether two local paths are one file (hard links, links, other spellings); None when unknown.
async fn same_local_file(a: &str, b: &str) -> Option<bool> {
    let (a, b) = (a.to_string(), b.to_string());
    tokio::task::spawn_blocking(move || Some(local_file_id(Path::new(&a)).ok()? == local_file_id(Path::new(&b)).ok()?)).await.ok().flatten()
}

/// Whether both readers give the same bytes; stops at the first difference.
pub(crate) async fn same_contents(a: impl AsyncRead + Unpin, b: impl AsyncRead + Unpin) -> std::io::Result<bool> {
    use tokio::io::AsyncBufReadExt;
    let mut a = tokio::io::BufReader::with_capacity(256 * 1024, a);
    let mut b = tokio::io::BufReader::with_capacity(256 * 1024, b);
    loop {
        let (x, y) = (a.fill_buf().await?, b.fill_buf().await?);
        let n = x.len().min(y.len());
        if n == 0 {
            return Ok(x.len() == y.len());
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
        a.consume(n);
        b.consume(n);
    }
}

/// Whether writing `to` in place would write into the source or change nothing. SFTP can't
/// tell that two names are one file, so there the contents are compared: a file that is its
/// own source always matches, and one that matches needs no writing.
async fn nothing_to_write(src: &Fs, from: &str, dst: &Fs, to: &str) -> anyhow::Result<bool> {
    if let (Fs::Local, Fs::Local) = (src, dst) {
        if let Some(same) = same_local_file(from, to).await {
            return Ok(same);
        }
    }
    let Some(there) = dst.lstat(to).await? else { return Ok(false) };
    // A link that points nowhere yet holds nothing to lose.
    let there = if there.link { dst.stat(to).await.ok() } else { Some(there) };
    if !there.is_some_and(|t| !t.is_dir) || src.stat(from).await?.size != dst.stat(to).await?.size {
        return Ok(false);
    }
    // The source was readable, so a destination that isn't is another file.
    let Ok(there) = dst.reader(to).await else { return Ok(false) };
    Ok(same_contents(src.reader(from).await?, there).await?)
}

/// Added to a file's name for the version before a big overwrite. One is kept per file.
pub(crate) const OLD_SUFFIX: &str = ".termai-old";

/// Streams `r` into `w`, which must be `size` bytes.
async fn copy_exactly(r: &mut (dyn AsyncRead + Unpin + Send), w: &mut (dyn AsyncWrite + Unpin + Send), size: u64) -> anyhow::Result<()> {
    let mut r = tokio::io::BufReader::with_capacity(256 * 1024, r);
    let n = tokio::io::copy_buf(&mut r, w).await?;
    w.shutdown().await?;
    if n != size {
        bail!("only {n} of {size} bytes arrived (did the file change while it was copied?)");
    }
    Ok(())
}

/// A staging file, removed when dropped (also when the copy's task is stopped).
struct TempFile {
    fs: Fs,
    path: String,
    armed: bool,
}

impl TempFile {
    fn new(fs: &Fs, path: String) -> Self {
        Self { fs: fs.clone(), path, armed: true }
    }
    /// It has been renamed into place.
    fn keep(mut self) {
        self.armed = false;
    }
    async fn remove(mut self) {
        self.armed = false;
        let _ = self.fs.remove_file(&self.path).await;
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let (fs, path) = (self.fs.clone(), std::mem::take(&mut self.path));
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                let _ = fs.remove_file(&path).await;
            });
        }
    }
}

struct ExistingFileInfo {
    mode: Option<u32>,
    /// True when replacing via staging + rename would break semantics
    /// (symlink, read-only, hardlinks, or different local owner/group).
    in_place_only: bool,
    /// Remote uid/gid when known, to verify a staging file keeps the same owner/group.
    remote_uid: Option<u32>,
    remote_gid: Option<u32>,
}

enum CommitError {
    /// Target was untouched (or cleanly rolled back); caller may fall back to direct write.
    Failed,
    /// Two-step swap moved target to `.termai-bak-*` and rollback also failed.
    RollbackFailed(anyhow::Error),
}

fn norm_win_parts(p: &str) -> (bool, Vec<String>) {
    let unc = p.starts_with(r"\\") || p.starts_with("//");
    let mut parts = Vec::new();
    for seg in p.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg.to_lowercase());
    }
    (unc, parts)
}

fn local_is_within_ci(path: &str, dir: &str) -> bool {
    let (u1, p) = norm_win_parts(path);
    let (u2, d) = norm_win_parts(dir);
    u1 == u2 && !d.is_empty() && p.len() >= d.len() && p[..d.len()] == d[..]
}

fn local_same_path_ci(a: &str, b: &str) -> bool {
    norm_win_parts(a) == norm_win_parts(b)
}

fn not_found(e: &russh_sftp::client::error::Error) -> bool {
    matches!(e, russh_sftp::client::error::Error::Status(s) if s.status_code == StatusCode::NoSuchFile)
}

fn remote_parent(path: &str) -> Option<String> {
    let t = path.trim_end_matches('/');
    if t.is_empty() {
        return None;
    }
    match t.rfind('/') {
        Some(0) => Some("/".into()),
        Some(i) => Some(t[..i].to_string()),
        None => None,
    }
}

fn remote_entry(name: String, md: &FileAttributes) -> Entry {
    Entry {
        hidden: name.starts_with('.'),
        name,
        is_dir: md.is_dir(),
        link: md.file_type().is_symlink(),
        size: md.size.unwrap_or(0),
        modified: md.mtime.map(u64::from),
        perms: md.permissions,
        owner: md.user.clone().or_else(|| md.uid.map(|u| u.to_string())),
    }
}

/// An entry from the metadata of what it points at (`md`).
fn local_entry(name: String, md: &std::fs::Metadata, link: bool) -> Entry {
    #[cfg(windows)]
    let hidden_attr = {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & 0x2 != 0
    };
    #[cfg(not(windows))]
    let hidden_attr = false;
    Entry {
        hidden: name.starts_with('.') || hidden_attr,
        name,
        is_dir: md.is_dir(),
        link,
        size: if md.is_dir() { 0 } else { md.len() },
        modified: md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()),
        perms: local_mode(md),
        owner: None,
    }
}

#[cfg(unix)]
fn local_mode(m: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(m.permissions().mode())
}
#[cfg(not(unix))]
fn local_mode(_m: &std::fs::Metadata) -> Option<u32> {
    None
}

fn local_list(dir: &str) -> anyhow::Result<Vec<Entry>> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let link = e.file_type().is_ok_and(|t| t.is_symlink());
        // Follow links for what they point at; a broken link describes itself.
        let md = if link { std::fs::metadata(e.path()).or_else(|_| e.metadata()) } else { e.metadata() };
        if let Ok(md) = md {
            out.push(local_entry(name, &md, link));
        }
    }
    Ok(out)
}

/// "report (2).txt", "logs (3)", ".env (2)".
pub fn numbered_name(name: &str, n: u32, is_dir: bool) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && !is_dir => format!("{} ({n}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({n})"),
    }
}

pub fn human_size(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

// ---------- batches ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Copy,
    Move,
    Delete,
}

/// What to do with names that already exist where things are going.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    /// Overwrite files; merge folders.
    Replace,
    /// Give the new copy a numbered name.
    KeepBoth,
    /// Leave those items out.
    Skip,
}

/// A batch: `paths` (full source paths on `src`) copied or moved into `dst_dir`
/// on `dst`, or deleted (`dst` unused).
#[derive(Clone)]
pub struct Spec {
    pub kind: Kind,
    pub src: Fs,
    pub paths: Vec<String>,
    pub dst: Fs,
    pub dst_dir: String,
}

/// Live progress of a batch, read by the UI.
#[derive(Default)]
pub struct Progress {
    pub bytes: AtomicU64,
    pub bytes_total: AtomicU64,
    pub files: AtomicU64,
    pub files_total: AtomicU64,
    /// The item being worked on.
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
    cancel_notify: tokio::sync::Notify,
}

impl Progress {
    /// Marks the job cancelled and immediately wakes any in-flight I/O waiting on it.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
        self.cancel_notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    /// Resolves as soon as cancellation is requested.
    pub async fn cancelled(&self) {
        let notified = self.cancel_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }

    fn set_current(&self, s: &str) {
        if let Ok(mut c) = self.current.lock() {
            c.clear();
            c.push_str(s);
        }
    }
    fn check(&self) -> anyhow::Result<()> {
        if self.is_cancelled() {
            bail!(CANCELLED);
        }
        Ok(())
    }
}

/// How a batch went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// Selected items handled.
    pub items: usize,
    /// Items left out because their name existed (Skip).
    pub skipped: usize,
    /// Links to folders inside copied folders (not followed).
    pub links: usize,
}

/// Runs a batch. `ask` is called once with the names that already exist at the
/// destination and resolves to the person's choice (dropped = cancel).
pub async fn run<A>(spec: Spec, prog: Arc<Progress>, ask: A) -> anyhow::Result<Summary>
where
    A: FnOnce(Vec<String>) -> tokio::sync::oneshot::Receiver<Policy>,
{
    match spec.kind {
        Kind::Delete => {
            let mut items = vec![];
            for p in &spec.paths {
                let (mut it, _) = walk(&spec.src, p, false, &prog).await?;
                items.append(&mut it);
            }
            prog.files_total.store(items.len() as u64, Ordering::Relaxed);
            remove_items(&spec.src, &items, &prog).await?;
            Ok(Summary { items: spec.paths.len(), ..Default::default() })
        }
        Kind::Copy | Kind::Move => transfer(spec, prog, ask).await,
    }
}

/// One thing found by [`walk`]: a file, folder or link at `path`, `rel` segments
/// below the walked root.
#[derive(Debug)]
struct Item {
    path: String,
    rel: Vec<String>,
    is_dir: bool,
    size: u64,
    modified: Option<u64>,
    perms: Option<u32>,
}

/// Everything at and under `root`, parents before their contents. For a copy
/// (`copy`) a link at the root is followed, links to files are read through and
/// links to folders inside are left out (counted); for a delete links are removed
/// themselves, never followed.
async fn walk(fs: &Fs, root: &str, copy: bool, prog: &Progress) -> anyhow::Result<(Vec<Item>, usize)> {
    let top = if copy { fs.stat(root).await.with_context(|| format!("Could not read {root}"))? } else { fs.lstat(root).await?.ok_or_else(|| anyhow!("{root} no longer exists"))? };
    let top_dir = top.is_dir && (copy || !top.link);
    let mut items = vec![Item { path: root.to_string(), rel: vec![], is_dir: top_dir, size: top.size, modified: top.modified, perms: top.perms }];
    let mut links = 0;
    let mut stack = if top_dir { vec![(root.to_string(), vec![])] } else { vec![] };
    while let Some((dir, rel)) = stack.pop() {
        prog.check()?;
        prog.set_current(&dir);
        let list = fs.read_dir(&dir).await.with_context(|| format!("Could not list {dir}"))?;
        for e in list {
            if copy && e.link && e.is_dir {
                links += 1;
                continue;
            }
            let path = fs.join(&dir, &e.name);
            let mut r = rel.clone();
            r.push(e.name.clone());
            let is_dir = e.is_dir && !e.link;
            if is_dir {
                stack.push((path.clone(), r.clone()));
            }
            items.push(Item { path, rel: r, is_dir, size: if is_dir { 0 } else { e.size }, modified: e.modified, perms: e.perms });
        }
    }
    Ok((items, links))
}

/// Removes walked items, contents before their folders.
async fn remove_items(fs: &Fs, items: &[Item], prog: &Progress) -> anyhow::Result<()> {
    for it in items.iter().rev() {
        prog.check()?;
        prog.set_current(&it.path);
        let r = if it.is_dir { fs.remove_dir(&it.path).await } else { fs.remove_file(&it.path).await };
        r.with_context(|| format!("Could not delete {}", it.path))?;
        prog.files.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

/// Removes `path` and everything under it.
async fn remove_tree(fs: &Fs, path: &str, prog: &Progress) -> anyhow::Result<()> {
    let (items, _) = walk(fs, path, false, prog).await?;
    let before = prog.files.load(Ordering::Relaxed);
    remove_items(fs, &items, prog).await?;
    // Deleting here is housekeeping, not progress.
    prog.files.store(before, Ordering::Relaxed);
    Ok(())
}

async fn transfer<A>(spec: Spec, prog: Arc<Progress>, ask: A) -> anyhow::Result<Summary>
where
    A: FnOnce(Vec<String>) -> tokio::sync::oneshot::Receiver<Policy>,
{
    let Spec { kind, src, paths, dst, dst_dir } = spec;
    if !dst.stat(&dst_dir).await.is_ok_and(|e| e.is_dir) {
        bail!("{dst_dir} is not a folder");
    }
    let same_side = src.is_remote() == dst.is_remote();
    // Folders reached through links count as what they are: a move would otherwise copy
    // things onto themselves and then delete them.
    let real_dst = if same_side { dst.real_path(&dst_dir).await } else { None };
    // The last source folder, resolved, and whether it is `dst_dir`: a selection mostly
    // shares one, and asking a server takes a round trip.
    let mut parent: Option<(String, Option<String>, bool)> = None;
    let mut sum = Summary::default();
    // (source path, name at the destination, the destination already had that name)
    let mut tops: Vec<(String, String, bool)> = vec![];
    let mut conflicts = vec![];
    for p in &paths {
        let name = src.name_of(p).to_string();
        if let Some(d) = src.parent(p).filter(|d| same_side && parent.as_ref().is_none_or(|(last, ..)| last != d)) {
            let real = src.real_path(&d).await;
            let same = src.same_path(&d, &dst_dir)
                || matches!((&real, &real_dst), (Some(a), Some(b)) if src.same_path(a, b))
                || (!src.is_remote() && same_local_file(&d, &dst_dir).await == Some(true));
            parent = Some((d, real, same));
        }
        let (real_parent, here) = match &parent {
            Some((_, real, same)) if same_side && src.parent(p).is_some() => (real.as_deref(), *same),
            _ => (None, false),
        };
        // `real_dst` has no links in it, so a link can still go into the folder it points at.
        let into_real = matches!((&real_dst, real_parent), (Some(d), Some(up)) if dst.is_within(d, &src.join(up, &name)));
        if into_real || (same_side && dst.is_within(&dst_dir, p)) {
            bail!("Can't {} {name} into itself", if kind == Kind::Move { "move" } else { "copy" });
        }
        if here {
            if kind == Kind::Move {
                // Moving into the folder it is already in.
                sum.items += 1;
                continue;
            }
            // Copying into its own folder makes a numbered duplicate.
            let is_dir = src.lstat(p).await?.is_some_and(|e| e.is_dir);
            let free = dst.free_name(&dst_dir, &name, is_dir).await?;
            tops.push((p.clone(), free, false));
            continue;
        }
        let exists = dst.lstat(&dst.join(&dst_dir, &name)).await?.is_some();
        if exists {
            conflicts.push(name.clone());
        }
        tops.push((p.clone(), name, exists));
    }
    if !conflicts.is_empty() {
        let policy = tokio::select! {
            biased;
            () = prog.cancelled() => bail!(CANCELLED),
            ans = ask(conflicts) => ans.map_err(|_| anyhow!(CANCELLED))?,
        };
        let mut kept = vec![];
        for (p, name, exists) in tops {
            if !exists {
                kept.push((p, name, false));
                continue;
            }
            match policy {
                Policy::Skip => sum.skipped += 1,
                Policy::Replace => kept.push((p, name, true)),
                Policy::KeepBoth => {
                    let is_dir = src.stat(&p).await.is_ok_and(|e| e.is_dir);
                    let free = dst.free_name(&dst_dir, &name, is_dir).await?;
                    kept.push((p, free, false));
                }
            }
        }
        tops = kept;
    }
    if same_side {
        // Before anything changes: replacing a folder removes or overwrites what is in it.
        if let Some((folder, inside)) = replaced_folder_with_source(&src, &tops, &dst_dir, real_dst.as_deref()).await {
            bail!("Can't replace {folder}: {inside} is inside it");
        }
    }
    // A move within one side is a rename when nothing is in the way.
    if kind == Kind::Move && same_side {
        let mut rest = vec![];
        for (p, name, exists) in tops {
            prog.check()?;
            if !exists && src.rename(&p, &dst.join(&dst_dir, &name)).await.is_ok() {
                sum.items += 1;
            } else {
                rest.push((p, name, exists));
            }
        }
        tops = rest;
    }
    // Plan every file so progress knows the total.
    let mut plan: Vec<(usize, Item, String)> = vec![];
    for (k, (p, name, _)) in tops.iter().enumerate() {
        prog.check()?;
        let (items, links) = walk(&src, p, true, &prog).await?;
        sum.links += links;
        for it in items {
            let to = it.rel.iter().fold(dst.join(&dst_dir, name), |acc, seg| dst.join(&acc, seg));
            plan.push((k, it, to));
        }
    }
    prog.files_total.store(plan.iter().filter(|(_, it, _)| !it.is_dir).count() as u64, Ordering::Relaxed);
    prog.bytes_total.store(plan.iter().map(|(_, it, _)| it.size).sum(), Ordering::Relaxed);
    let mut buf = vec![0u8; 256 * 1024];
    let keep_modes = dst.has_modes();
    for (k, it, to) in &plan {
        prog.check()?;
        prog.set_current(&it.path);
        // Only a destination that already existed (Replace) can have things in the way.
        let existing = if tops[*k].2 { dst.lstat(to).await? } else { None };
        if it.is_dir {
            match existing {
                Some(e) if e.is_dir && !e.link => {}
                Some(_) => {
                    dst.remove_file(to).await.with_context(|| format!("Could not replace {to}"))?;
                    dst.mkdir(to).await.with_context(|| format!("Could not create {to}"))?;
                }
                None => dst.mkdir(to).await.with_context(|| format!("Could not create {to}"))?,
            }
            continue;
        }
        let mut existed_file = false;
        if let Some(e) = existing {
            if e.is_dir && !e.link {
                remove_tree(&dst, to, &prog).await?;
            } else if e.link {
                // Replace the link itself, not what it points at.
                dst.remove_file(to).await?;
            } else {
                existed_file = true;
            }
        }
        let src_mode = if keep_modes { it.perms } else { None };
        copy_file(&src, &it.path, &dst, to, existed_file, src_mode, &prog, &mut buf)
            .await
            .with_context(|| format!("Could not copy {}", src.name_of(&it.path)))?;
        if let Some(t) = it.modified {
            let _ = dst.set_mtime(to, t).await;
        }
        prog.files.fetch_add(1, Ordering::Relaxed);
    }
    sum.items += tops.len();
    if kind == Kind::Move {
        for (p, _, _) in &tops {
            prog.check()?;
            remove_tree(&src, p, &prog).await.with_context(|| format!("Copied, but could not remove {p}"))?;
        }
    }
    Ok(sum)
}

/// A replaced destination (its name) that holds one of the things being copied or moved
/// (its name), given the batch's `(source path, destination name, replaces)`.
async fn replaced_folder_with_source(fs: &Fs, tops: &[(String, String, bool)], dst_dir: &str, real_dst: Option<&str>) -> Option<(String, String)> {
    let replaced: Vec<&String> = tops.iter().filter(|(.., exists)| *exists).map(|(_, name, _)| name).collect();
    if replaced.is_empty() {
        return None;
    }
    let paths: Vec<String> = replaced.iter().map(|name| fs.join(dst_dir, name)).collect();
    let ids = local_ids(fs, paths.clone()).await;
    let mut seen = std::collections::HashSet::new();
    for (p, ..) in tops {
        // A selection mostly shares one folder.
        let Some(dir) = fs.parent(p).filter(|d| seen.insert(d.clone())) else { continue };
        let real = fs.real_path(&dir).await;
        let above = local_ids(fs, Path::new(&dir).ancestors().map(|a| a.to_string_lossy().into_owned()).collect()).await;
        for (i, name) in replaced.iter().enumerate() {
            let holds = fs.is_within(&dir, &paths[i])
                || matches!((&real, real_dst), (Some(dir), Some(d)) if fs.is_within(dir, &fs.join(d, name)))
                || ids[i].is_some_and(|id| above.contains(&Some(id)));
            if holds {
                return Some((name.to_string(), fs.name_of(p).to_string()));
            }
        }
    }
    None
}

/// `local_file_id` of each path; None where there is none, and always on a server.
async fn local_ids(fs: &Fs, paths: Vec<String>) -> Vec<Option<(u64, u128)>> {
    let n = paths.len();
    if fs.is_remote() {
        return vec![None; n];
    }
    tokio::task::spawn_blocking(move || paths.iter().map(|p| local_file_id(Path::new(p)).ok()).collect()).await.unwrap_or_else(|_| vec![None; n])
}

/// Streams `r` into `w`, waking immediately if `prog.cancel()` is called.
async fn stream_copy(
    r: &mut (dyn AsyncRead + Unpin + Send),
    w: &mut (dyn AsyncWrite + Unpin + Send),
    prog: &Progress,
    buf: &mut [u8],
) -> anyhow::Result<()> {
    loop {
        prog.check()?;
        let n = tokio::select! {
            biased;
            () = prog.cancelled() => bail!(CANCELLED),
            res = r.read(buf) => res?,
        };
        if n == 0 {
            break;
        }
        tokio::select! {
            biased;
            () = prog.cancelled() => bail!(CANCELLED),
            res = w.write_all(&buf[..n]) => res?,
        }
        prog.bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    tokio::select! {
        biased;
        () = prog.cancelled() => bail!(CANCELLED),
        res = w.shutdown() => res?,
    }
    Ok(())
}

/// Streams one file through a unique staging temp file in the destination folder
/// and renames it into place on completion, so cancelling or failing mid-copy
/// never truncates or deletes a pre-existing destination file.
///
/// When overwriting an existing file without a source mode (`src_mode == None`),
/// the existing destination's mode is preserved. Symlinks, read-only files,
/// hardlinks, different owners/groups, or failed `set_mode` fall back to an
/// in-place write.
async fn copy_file(
    src: &Fs,
    from: &str,
    dst: &Fs,
    to: &str,
    existed_before: bool,
    src_mode: Option<u32>,
    prog: &Progress,
    buf: &mut [u8],
) -> anyhow::Result<()> {
    prog.check()?;
    // Two names of one file: it already holds what would be copied.
    if existed_before && !src.is_remote() && !dst.is_remote() && same_local_file(from, to).await == Some(true) {
        prog.bytes.fetch_add(src.stat(from).await?.size, Ordering::Relaxed);
        return Ok(());
    }
    let existing = if existed_before { dst.existing_file_info(to).await } else { None };
    let can_stage = existing.as_ref().is_none_or(|e| !e.in_place_only);
    let desired_mode = if dst.has_modes() {
        src_mode.or_else(|| existing.as_ref().and_then(|e| e.mode))
    } else {
        None
    };

    let mut r = tokio::select! {
        biased;
        () = prog.cancelled() => bail!(CANCELLED),
        res = src.reader(from) => res?,
    };
    if can_stage {
        if let Some(tmp) = dst.staging_path(to, "copy") {
            let open_tmp = tokio::select! {
                biased;
                () = prog.cancelled() => bail!(CANCELLED),
                res = dst.create_staged(&tmp, desired_mode) => res,
            };
            if let Ok(mut w) = open_tmp {
                let owner_ok = match existing.as_ref() {
                    Some(ex) => dst.staged_owner_matches(&tmp, ex).await,
                    None => true,
                };
                if !owner_ok {
                    drop(w);
                    let _ = dst.remove_file(&tmp).await;
                } else {
                    let bytes_before = prog.bytes.load(Ordering::Relaxed);
                    let res = stream_copy(r.as_mut(), w.as_mut(), prog, buf).await;
                    drop(w);
                    if let Err(e) = res {
                        let _ = dst.remove_file(&tmp).await;
                        return Err(e);
                    }
                    if let Err(e) = prog.check() {
                        let _ = dst.remove_file(&tmp).await;
                        return Err(e);
                    }
                    let mode_ok = match desired_mode {
                        Some(m) => dst.set_mode(&tmp, m).await.is_ok() || existing.is_none(),
                        None => true,
                    };
                    if mode_ok {
                        match dst.commit_staged(&tmp, to).await {
                            Ok(()) => return Ok(()),
                            Err(CommitError::RollbackFailed(e)) => {
                                let _ = dst.remove_file(&tmp).await;
                                return Err(e);
                            }
                            Err(CommitError::Failed) => {}
                        }
                    }
                    // Could not preserve mode or rename cleanly: remove temp and fall back.
                    let _ = dst.remove_file(&tmp).await;
                    prog.bytes.store(bytes_before, Ordering::Relaxed);
                    // Re-open the source from the start for the direct fallback.
                    r = tokio::select! {
                        biased;
                        () = prog.cancelled() => bail!(CANCELLED),
                        res = src.reader(from) => res?,
                    };
                }
            }
        }
    }
    // Direct fallback (e.g. read-only/hardlinked/different-owner destination, or
    // directory disallows temp file creation or rename). Opening the writer empties the
    // file, so first make sure it isn't the source under another name.
    prog.check()?;
    let unchanged = tokio::select! {
        biased;
        () = prog.cancelled() => bail!(CANCELLED),
        res = nothing_to_write(src, from, dst, to) => res?,
    };
    if unchanged {
        prog.bytes.fetch_add(src.stat(from).await?.size, Ordering::Relaxed);
    } else {
        let mut w = tokio::select! {
            biased;
            () = prog.cancelled() => bail!(CANCELLED),
            res = dst.writer(to) => res?,
        };
        let res = stream_copy(r.as_mut(), w.as_mut(), prog, buf).await;
        drop(w);
        if let Err(e) = res {
            if !existed_before {
                let _ = dst.remove_file(to).await;
            }
            return Err(e);
        }
    }
    let fallback_mode = if !existed_before {
        desired_mode
    } else if dst.has_modes() {
        src_mode
    } else {
        None
    };
    if let Some(m) = fallback_mode {
        let _ = dst.set_mode(to, m).await;
    }
    Ok(())
}

/// Files, folders and bytes at and under `paths` (links to folders not followed).
pub async fn measure(fs: Fs, paths: Vec<String>) -> anyhow::Result<(u64, u64, u64)> {
    let prog = Progress::default();
    let (mut files, mut dirs, mut bytes) = (0, 0, 0);
    for p in &paths {
        for it in walk(&fs, p, true, &prog).await?.0 {
            if it.is_dir {
                dirs += 1;
            } else {
                files += 1;
                bytes += it.size;
            }
        }
    }
    Ok((files, dirs, bytes))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A scratch folder removed on drop.
    struct Tmp(std::path::PathBuf);
    impl Tmp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("termai-ops-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn p(&self, rel: &str) -> String {
            self.0.join(rel).to_string_lossy().into_owned()
        }
        fn write(&self, rel: &str, text: &str) {
            let p = self.0.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        fn read(&self, rel: &str) -> String {
            std::fs::read_to_string(self.0.join(rel)).unwrap()
        }
        fn exists(&self, rel: &str) -> bool {
            self.0.join(rel).exists()
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn spec(kind: Kind, paths: Vec<String>, dst_dir: String) -> Spec {
        Spec { kind, src: Fs::Local, paths, dst: Fs::Local, dst_dir }
    }

    /// Runs a batch, answering a conflict question with `answer` and recording the names asked about.
    async fn go(s: Spec, answer: Option<Policy>) -> (anyhow::Result<Summary>, Vec<String>) {
        let asked = Arc::new(Mutex::new(vec![]));
        let a2 = asked.clone();
        let r = run(s, Arc::new(Progress::default()), move |names| {
            *a2.lock().unwrap() = names;
            let (tx, rx) = tokio::sync::oneshot::channel();
            if let Some(p) = answer {
                let _ = tx.send(p);
            }
            rx
        })
        .await;
        let names = asked.lock().unwrap().clone();
        (r, names)
    }

    #[tokio::test]
    async fn copies_folders_recursively_with_times() {
        let t = Tmp::new();
        t.write("a/src/x.txt", "x");
        t.write("a/src/deep/y.txt", "yy");
        std::fs::create_dir_all(t.0.join("a/src/empty")).unwrap();
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options().write(true).open(t.0.join("a/src/deep/y.txt")).unwrap().set_modified(old).unwrap();
        std::fs::create_dir_all(t.0.join("b")).unwrap();
        let (r, asked) = go(spec(Kind::Copy, vec![t.p("a/src")], t.p("b")), None).await;
        assert_eq!(r.unwrap().items, 1);
        assert!(asked.is_empty());
        assert_eq!(t.read("b/src/x.txt"), "x");
        assert_eq!(t.read("b/src/deep/y.txt"), "yy");
        assert!(t.0.join("b/src/empty").is_dir());
        assert_eq!(std::fs::metadata(t.0.join("b/src/deep/y.txt")).unwrap().modified().unwrap(), old);
        assert_eq!(t.read("a/src/x.txt"), "x", "a copy leaves the source");
    }

    #[tokio::test]
    async fn copying_into_the_same_folder_duplicates() {
        let t = Tmp::new();
        t.write("d/report.txt", "r");
        let (r, asked) = go(spec(Kind::Copy, vec![t.p("d/report.txt")], t.p("d")), None).await;
        r.unwrap();
        assert!(asked.is_empty());
        assert_eq!(t.read("d/report (2).txt"), "r");
        let (r, _) = go(spec(Kind::Copy, vec![t.p("d/report.txt")], t.p("d")), None).await;
        r.unwrap();
        assert_eq!(t.read("d/report (3).txt"), "r");
    }

    #[tokio::test]
    async fn conflicts_ask_once_and_follow_the_answer() {
        let t = Tmp::new();
        t.write("src/f.txt", "new");
        t.write("src/dir/inner.txt", "new inner");
        t.write("src/dir/added.txt", "added");
        t.write("src/fresh.txt", "fresh");
        t.write("dst/f.txt", "old");
        t.write("dst/dir/inner.txt", "old inner");
        t.write("dst/dir/kept.txt", "kept");
        let paths = vec![t.p("src/f.txt"), t.p("src/dir"), t.p("src/fresh.txt")];

        let (r, asked) = go(spec(Kind::Copy, paths.clone(), t.p("dst")), Some(Policy::Skip)).await;
        assert_eq!(asked, vec!["f.txt".to_string(), "dir".to_string()]);
        assert_eq!(r.unwrap(), Summary { items: 1, skipped: 2, links: 0 });
        assert_eq!(t.read("dst/f.txt"), "old");
        assert_eq!(t.read("dst/fresh.txt"), "fresh");

        let (r, _) = go(spec(Kind::Copy, paths.clone(), t.p("dst")), Some(Policy::KeepBoth)).await;
        r.unwrap();
        assert_eq!(t.read("dst/f (2).txt"), "new");
        assert_eq!(t.read("dst/dir (2)/inner.txt"), "new inner");
        assert_eq!(t.read("dst/f.txt"), "old");

        let (r, _) = go(spec(Kind::Copy, paths.clone(), t.p("dst")), Some(Policy::Replace)).await;
        r.unwrap();
        assert_eq!(t.read("dst/f.txt"), "new");
        assert_eq!(t.read("dst/dir/inner.txt"), "new inner");
        assert_eq!(t.read("dst/dir/added.txt"), "added");
        assert_eq!(t.read("dst/dir/kept.txt"), "kept", "Replace merges folders");

        let (r, _) = go(spec(Kind::Copy, paths, t.p("dst")), None).await;
        assert_eq!(r.unwrap_err().to_string(), CANCELLED);
    }

    #[tokio::test]
    async fn replace_swaps_a_file_for_a_folder_and_back() {
        let t = Tmp::new();
        t.write("src/a/x.txt", "x");
        t.write("dst/a", "a file");
        let (r, _) = go(spec(Kind::Copy, vec![t.p("src/a")], t.p("dst")), Some(Policy::Replace)).await;
        r.unwrap();
        assert_eq!(t.read("dst/a/x.txt"), "x");
        t.write("src2/a", "file again");
        let (r, _) = go(spec(Kind::Copy, vec![t.p("src2/a")], t.p("dst")), Some(Policy::Replace)).await;
        r.unwrap();
        assert_eq!(t.read("dst/a"), "file again");
    }

    #[tokio::test]
    async fn moves_rename_or_merge_and_remove_the_source() {
        let t = Tmp::new();
        t.write("src/m.txt", "m");
        t.write("src/tree/z.txt", "z");
        t.write("dst/tree/old.txt", "old");
        let (r, asked) = go(spec(Kind::Move, vec![t.p("src/m.txt"), t.p("src/tree")], t.p("dst")), Some(Policy::Replace)).await;
        assert_eq!(r.unwrap().items, 2);
        assert_eq!(asked, vec!["tree".to_string()]);
        assert_eq!(t.read("dst/m.txt"), "m");
        assert_eq!(t.read("dst/tree/z.txt"), "z");
        assert_eq!(t.read("dst/tree/old.txt"), "old");
        assert!(!t.exists("src/m.txt") && !t.exists("src/tree"));
        // Moving into the folder it is in changes nothing.
        let (r, _) = go(spec(Kind::Move, vec![t.p("dst/m.txt")], t.p("dst")), None).await;
        r.unwrap();
        assert_eq!(t.read("dst/m.txt"), "m");
    }

    #[tokio::test]
    async fn refuses_to_copy_a_folder_into_itself() {
        let t = Tmp::new();
        t.write("a/b/c.txt", "c");
        for kind in [Kind::Copy, Kind::Move] {
            let (r, _) = go(spec(kind, vec![t.p("a")], t.p("a/b")), None).await;
            assert!(r.unwrap_err().to_string().contains("into itself"));
        }
        assert_eq!(t.read("a/b/c.txt"), "c");
    }

    #[tokio::test]
    async fn refuses_a_missing_destination() {
        let t = Tmp::new();
        t.write("a.txt", "a");
        let (r, _) = go(spec(Kind::Copy, vec![t.p("a.txt")], t.p("nope")), None).await;
        assert!(r.unwrap_err().to_string().contains("is not a folder"));
    }

    #[tokio::test]
    async fn deletes_trees() {
        let t = Tmp::new();
        t.write("x/y/z.txt", "z");
        t.write("x/w.txt", "w");
        t.write("keep.txt", "k");
        let (r, _) = go(spec(Kind::Delete, vec![t.p("x"), t.p("keep.txt")], String::new()), None).await;
        assert_eq!(r.unwrap().items, 2);
        assert!(!t.exists("x") && !t.exists("keep.txt"));
    }

    #[tokio::test]
    async fn cancel_stops_before_writing() {
        let t = Tmp::new();
        t.write("s/a.txt", "a");
        std::fs::create_dir_all(t.0.join("d")).unwrap();
        let prog = Arc::new(Progress::default());
        prog.cancel.store(true, Ordering::Relaxed);
        let r = run(spec(Kind::Copy, vec![t.p("s/a.txt")], t.p("d")), prog, |_| tokio::sync::oneshot::channel().1).await;
        assert_eq!(r.unwrap_err().to_string(), CANCELLED);
        assert!(!t.exists("d/a.txt"));
    }

    #[tokio::test]
    async fn measures_trees() {
        let t = Tmp::new();
        t.write("m/a.txt", "abc");
        t.write("m/s/b.txt", "de");
        assert_eq!(measure(Fs::Local, vec![t.p("m")]).await.unwrap(), (2, 2, 5));
    }

    /// A small SFTP server over a folder (paths "/x" are `root/x`), enough for the client calls Fs makes.
    pub(crate) mod server {
        use std::collections::HashMap;
        use std::io::{Read, Seek, SeekFrom, Write};
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};

        use russh_sftp::protocol::{Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Packet, Status, StatusCode, Version};
        use russh_sftp::server::StatusReply;

        enum H {
            File(std::fs::File),
            Dir(Option<Vec<File>>),
        }

        pub struct Srv {
            pub root: PathBuf,
            handles: HashMap<Vec<u8>, H>,
            next: u64,
            modes: HashMap<PathBuf, u32>,
            pub posix_rename: bool,
            pub posix_rename_count: Arc<AtomicUsize>,
            pub fail_setstat: bool,
            pub fail_rename_after_backup: bool,
            backup_taken: bool,
            pub cancel_after_first_write: Option<Arc<super::Progress>>,
            pub open_modes: Arc<Mutex<Vec<(String, Option<u32>)>>>,
            /// Another program writes this to the next file created, just before it is.
            pub create_race: Option<Vec<u8>>,
            /// This path is reported as a named pipe.
            pub pipe: Option<String>,
            pub pipe_opened: Arc<AtomicBool>,
            /// A link and what it points at, which doesn't exist.
            pub dangling: Option<(String, String)>,
            /// This path belongs to another user than new files do.
            pub foreign: Option<String>,
        }

        impl Srv {
            pub fn new(root: PathBuf) -> Self {
                Self {
                    root,
                    handles: HashMap::new(),
                    next: 0,
                    modes: HashMap::new(),
                    posix_rename: false,
                    posix_rename_count: Arc::new(AtomicUsize::new(0)),
                    fail_setstat: false,
                    fail_rename_after_backup: false,
                    backup_taken: false,
                    cancel_after_first_write: None,
                    open_modes: Arc::new(Mutex::new(vec![])),
                    create_race: None,
                    pipe: None,
                    pipe_opened: Default::default(),
                    dangling: None,
                    foreign: None,
                }
            }
            fn real(&self, p: &str) -> PathBuf {
                self.root.join(p.trim_start_matches('/'))
            }
            fn handle(&mut self, h: H) -> russh_sftp::protocol::SftpHandle {
                self.next += 1;
                let k = self.next.to_string().into_bytes();
                self.handles.insert(k.clone(), h);
                k.into()
            }
            pub fn set_initial_mode(&mut self, path: &str, mode: u32) {
                let real = self.real(path);
                self.modes.insert(real, mode & 0o7777);
            }
            fn attrs_for(&self, real: &Path, m: &std::fs::Metadata) -> FileAttributes {
                let mut a = FileAttributes::from(m);
                let perm = self.modes.get(real).copied().unwrap_or(if m.is_dir() { 0o755 } else { 0o644 });
                a.permissions = Some((a.permissions.unwrap_or(0) & !0o7777) | (perm & 0o7777));
                a.uid = Some(if self.foreign.as_ref().is_some_and(|p| self.real(p) == real) { 0 } else { 1000 });
                if self.pipe.as_ref().is_some_and(|p| self.real(p) == real) {
                    a.permissions = Some(0o010_000 | (perm & 0o7777));
                }
                a
            }
        }

        fn read_sftp_str(buf: &[u8]) -> Option<(String, &[u8])> {
            let len = u32::from_be_bytes(buf.get(..4)?.try_into().ok()?) as usize;
            let rest = buf.get(4..)?;
            let s = std::str::from_utf8(rest.get(..len)?).ok()?.to_string();
            Some((s, rest.get(len..)?))
        }

        fn ok(id: u32) -> Status {
            Status { id, status_code: StatusCode::Ok, error_message: "Ok".into(), language_tag: "en-US".into() }
        }

        fn err(e: std::io::Error) -> StatusReply {
            match e.kind() {
                std::io::ErrorKind::NotFound => StatusCode::NoSuchFile.into(),
                std::io::ErrorKind::PermissionDenied => StatusCode::PermissionDenied.into(),
                _ => StatusReply::new(StatusCode::Failure).with_message(e.to_string()),
            }
        }

        /// "/a/./b/../c" → "/a/c".
        fn normal(p: &str) -> String {
            let mut out: Vec<&str> = vec![];
            for seg in p.split('/') {
                match seg {
                    "" | "." => {}
                    ".." => {
                        out.pop();
                    }
                    s => out.push(s),
                }
            }
            format!("/{}", out.join("/"))
        }

        impl russh_sftp::server::Handler for Srv {
            type Error = StatusReply;

            fn unimplemented(&self) -> StatusReply {
                StatusCode::OpUnsupported.into()
            }

            async fn init(&mut self, _v: u32, _e: HashMap<String, String>) -> Result<Version, StatusReply> {
                let mut ver = Version::new();
                if self.posix_rename {
                    ver.extensions.insert(russh_sftp::extensions::POSIX_RENAME.to_owned(), "1".to_owned());
                }
                Ok(ver)
            }

            async fn realpath(&mut self, id: u32, path: String) -> Result<Name, StatusReply> {
                Ok(Name { id, files: vec![File::dummy(normal(&path))] })
            }

            async fn readlink(&mut self, id: u32, path: String) -> Result<Name, StatusReply> {
                match &self.dangling {
                    Some((link, target)) if *link == path => Ok(Name { id, files: vec![File::dummy(target.clone())] }),
                    _ => Err(StatusCode::Failure.into()),
                }
            }

            async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, StatusReply> {
                let real = self.real(&path);
                let m = std::fs::metadata(&real).map_err(err)?;
                Ok(Attrs { id, attrs: self.attrs_for(&real, &m) })
            }

            async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, StatusReply> {
                let real = self.real(&path);
                if self.dangling.as_ref().is_some_and(|(link, _)| *link == path) {
                    let mut a = FileAttributes::empty();
                    a.permissions = Some(0o120_777);
                    return Ok(Attrs { id, attrs: a });
                }
                let m = std::fs::symlink_metadata(&real).map_err(err)?;
                Ok(Attrs { id, attrs: self.attrs_for(&real, &m) })
            }

            async fn setstat(&mut self, id: u32, path: String, a: FileAttributes) -> Result<Status, StatusReply> {
                let real = self.real(&path);
                if a.permissions.is_some() && self.fail_setstat {
                    return Err(StatusCode::PermissionDenied.into());
                }
                if let Some(perm) = a.permissions {
                    self.modes.insert(real.clone(), perm & 0o7777);
                }
                if let Some(t) = a.mtime {
                    let f = std::fs::File::options().write(true).open(&real).map_err(err)?;
                    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.into())).map_err(err)?;
                }
                Ok(ok(id))
            }

            async fn fsetstat(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle, a: FileAttributes) -> Result<Status, StatusReply> {
                let Some(H::File(f)) = self.handles.get_mut(h.as_bytes()) else { return Err(StatusCode::Failure.into()) };
                if let Some(size) = a.size {
                    f.set_len(size).map_err(err)?;
                }
                Ok(ok(id))
            }

            async fn open(&mut self, id: u32, path: String, flags: OpenFlags, a: FileAttributes) -> Result<Handle, StatusReply> {
                let real = self.real(&path);
                if self.pipe.as_ref() == Some(&path) {
                    self.pipe_opened.store(true, Ordering::Relaxed);
                }
                if flags.contains(OpenFlags::CREATE) && real.parent().is_some_and(|d| d.exists()) {
                    if let Some(theirs) = self.create_race.take() {
                        std::fs::write(&real, theirs).map_err(err)?;
                    }
                }
                let existed = real.exists();
                if existed && flags.contains(OpenFlags::WRITE) && self.modes.get(&real).is_some_and(|&m| m & 0o200 == 0) {
                    return Err(StatusCode::PermissionDenied.into());
                }
                if flags.contains(OpenFlags::CREATE) {
                    self.open_modes.lock().unwrap().push((path.clone(), a.permissions));
                }
                let mut opts = std::fs::File::options();
                opts.read(flags.contains(OpenFlags::READ))
                    .write(flags.contains(OpenFlags::WRITE))
                    .truncate(flags.contains(OpenFlags::TRUNCATE));
                if flags.contains(OpenFlags::CREATE) {
                    if flags.contains(OpenFlags::EXCLUDE) {
                        opts.create_new(true);
                    } else {
                        opts.create(true);
                    }
                }
                let f = opts.open(&real).map_err(err)?;
                if !existed {
                    let initial_mode = a.permissions.map(|m| m & 0o7777).unwrap_or(0o644);
                    self.modes.insert(real, initial_mode);
                }
                Ok(Handle { id, handle: self.handle(H::File(f)) })
            }

            async fn read(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle, offset: u64, len: u32) -> Result<Data, StatusReply> {
                let Some(H::File(f)) = self.handles.get_mut(h.as_bytes()) else { return Err(StatusCode::Failure.into()) };
                f.seek(SeekFrom::Start(offset)).map_err(err)?;
                let mut buf = vec![0; len as usize];
                let n = f.read(&mut buf).map_err(err)?;
                if n == 0 {
                    return Err(StatusCode::Eof.into());
                }
                buf.truncate(n);
                Ok(Data { id, data: buf })
            }

            async fn write(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle, offset: u64, data: Vec<u8>) -> Result<Status, StatusReply> {
                let Some(H::File(f)) = self.handles.get_mut(h.as_bytes()) else { return Err(StatusCode::Failure.into()) };
                f.seek(SeekFrom::Start(offset)).map_err(err)?;
                f.write_all(&data).map_err(err)?;
                if let Some(prog) = self.cancel_after_first_write.take() {
                    prog.cancel();
                }
                Ok(ok(id))
            }

            async fn close(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle) -> Result<Status, StatusReply> {
                self.handles.remove(h.as_bytes());
                Ok(ok(id))
            }

            async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, StatusReply> {
                let mut files = vec![];
                for e in std::fs::read_dir(self.real(&path)).map_err(err)?.flatten() {
                    let p = e.path();
                    let m = e.metadata().map_err(err)?;
                    files.push(File::new(e.file_name().to_string_lossy().into_owned(), self.attrs_for(&p, &m)));
                }
                Ok(Handle { id, handle: self.handle(H::Dir(Some(files))) })
            }

            async fn readdir(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle) -> Result<Name, StatusReply> {
                match self.handles.get_mut(h.as_bytes()) {
                    Some(H::Dir(files)) => match files.take() {
                        Some(files) => Ok(Name { id, files }),
                        None => Err(StatusCode::Eof.into()),
                    },
                    _ => Err(StatusCode::Failure.into()),
                }
            }

            async fn mkdir(&mut self, id: u32, path: String, _a: FileAttributes) -> Result<Status, StatusReply> {
                std::fs::create_dir(self.real(&path)).map_err(err)?;
                Ok(ok(id))
            }

            async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, StatusReply> {
                std::fs::remove_dir(self.real(&path)).map_err(err)?;
                Ok(ok(id))
            }

            async fn remove(&mut self, id: u32, path: String) -> Result<Status, StatusReply> {
                let real = self.real(&path);
                std::fs::remove_file(&real).map_err(err)?;
                self.modes.remove(&real);
                Ok(ok(id))
            }

            async fn rename(&mut self, id: u32, from: String, to: String) -> Result<Status, StatusReply> {
                if self.fail_rename_after_backup && self.backup_taken {
                    return Err(StatusCode::Failure.into());
                }
                let src = self.real(&from);
                let dst = self.real(&to);
                // SFTP v3: renaming onto an existing name fails.
                if dst.exists() {
                    return Err(StatusCode::Failure.into());
                }
                std::fs::rename(&src, &dst).map_err(err)?;
                if let Some(m) = self.modes.remove(&src) {
                    self.modes.insert(dst, m);
                }
                if self.fail_rename_after_backup && to.contains(".termai-bak-") {
                    self.backup_taken = true;
                }
                Ok(ok(id))
            }

            async fn extended(&mut self, id: u32, request: String, data: Vec<u8>) -> Result<Packet, StatusReply> {
                if self.posix_rename && request == russh_sftp::extensions::POSIX_RENAME {
                    let (from, rest) = read_sftp_str(&data).ok_or_else(|| StatusReply::from(StatusCode::BadMessage))?;
                    let (to, _) = read_sftp_str(rest).ok_or_else(|| StatusReply::from(StatusCode::BadMessage))?;
                    let src = self.real(&from);
                    let dst = self.real(&to);
                    std::fs::rename(&src, &dst).map_err(err)?;
                    if let Some(m) = self.modes.remove(&src) {
                        self.modes.insert(dst, m);
                    }
                    self.posix_rename_count.fetch_add(1, Ordering::Relaxed);
                    return Ok(Packet::Status(ok(id)));
                }
                Err(self.unimplemented())
            }
        }
    }

    /// The same batches over a real SFTP client/server pair: the server's files are `srv/`.
    #[tokio::test]
    async fn batches_over_sftp() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, server::Srv::new(t.0.join("srv"))).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));
        let local = Fs::Local;

        // Upload a folder (with a file big enough for several reads) into the server's root.
        let big: String = (0..200_000).map(|i| format!("{i}\n")).collect();
        t.write("up/site/index.html", "<h1>hi</h1>");
        t.write("up/site/assets/big.txt", &big);
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options().write(true).open(t.0.join("up/site/index.html")).unwrap().set_modified(old).unwrap();
        let up = Spec { kind: Kind::Copy, src: local.clone(), paths: vec![t.p("up/site")], dst: remote.clone(), dst_dir: "/".into() };
        let (r, asked) = go(up.clone(), None).await;
        assert_eq!(r.unwrap().items, 1);
        assert!(asked.is_empty());
        assert_eq!(t.read("srv/site/assets/big.txt"), big);
        assert_eq!(std::fs::metadata(t.0.join("srv/site/index.html")).unwrap().modified().unwrap(), old, "times are kept");

        // What the panes see.
        let list = remote.read_dir("/site").await.unwrap();
        let mut names: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.is_dir)).collect();
        names.sort();
        assert_eq!(names, [("assets", true), ("index.html", false)]);
        assert!(remote.lstat("/site/nope").await.unwrap().is_none(), "a missing name is None, not an error");
        assert_eq!(remote.stat("/site/assets/big.txt").await.unwrap().size, big.len() as u64);

        // Uploading again asks once; Keep both makes "site (2)".
        let (r, asked) = go(up, Some(Policy::KeepBoth)).await;
        r.unwrap();
        assert_eq!(asked, ["site".to_string()]);
        assert_eq!(t.read("srv/site (2)/index.html"), "<h1>hi</h1>");

        // Duplicate on the server, move into a folder there, then download everything.
        let (r, _) = go(Spec { kind: Kind::Copy, src: remote.clone(), paths: vec!["/site/index.html".into()], dst: remote.clone(), dst_dir: "/site".into() }, None).await;
        r.unwrap();
        assert_eq!(t.read("srv/site/index (2).html"), "<h1>hi</h1>");
        let (r, _) = go(Spec { kind: Kind::Move, src: remote.clone(), paths: vec!["/site/index (2).html".into()], dst: remote.clone(), dst_dir: "/site/assets".into() }, None).await;
        r.unwrap();
        assert!(t.exists("srv/site/assets/index (2).html") && !t.exists("srv/site/index (2).html"));
        std::fs::create_dir_all(t.0.join("down")).unwrap();
        let (r, _) = go(Spec { kind: Kind::Copy, src: remote.clone(), paths: vec!["/site".into(), "/site (2)".into()], dst: local.clone(), dst_dir: t.p("down") }, None).await;
        r.unwrap();
        assert_eq!(t.read("down/site/assets/big.txt"), big);
        assert_eq!(t.read("down/site (2)/index.html"), "<h1>hi</h1>");

        // Editor round trip, rename, and deleting a tree on the server.
        remote.write_all("/site/notes.txt", b"one\ntwo\n").await.unwrap();
        assert_eq!(remote.read_all("/site/notes.txt", 1024).await.unwrap(), b"one\ntwo\n");
        assert!(remote.read_all("/site/assets/big.txt", 1024).await.unwrap_err().to_string().contains("only after downloading"));
        remote.rename("/site/notes.txt", "/site/todo.txt").await.unwrap();
        assert!(t.exists("srv/site/todo.txt"));
        assert_eq!(measure(remote.clone(), vec!["/site".into()]).await.unwrap(), (4, 2, (big.len() + 11 + 11 + 8) as u64));
        let (r, _) = go(Spec { kind: Kind::Delete, src: remote.clone(), paths: vec!["/site".into(), "/site (2)".into()], dst: remote.clone(), dst_dir: String::new() }, None).await;
        r.unwrap();
        assert!(remote.read_dir("/").await.unwrap().is_empty());
    }

    #[test]
    fn numbered_names() {
        assert_eq!(numbered_name("report.txt", 2, false), "report (2).txt");
        assert_eq!(numbered_name("archive.tar.gz", 3, false), "archive.tar (3).gz");
        assert_eq!(numbered_name(".env", 2, false), ".env (2)");
        assert_eq!(numbered_name("v1.2", 2, true), "v1.2 (2)");
        assert_eq!(numbered_name("Makefile", 2, false), "Makefile (2)");
    }

    #[test]
    fn remote_paths() {
        assert_eq!(remote_parent("/home/me/x"), Some("/home/me".into()));
        assert_eq!(remote_parent("/home"), Some("/".into()));
        assert_eq!(remote_parent("/"), None);
        assert_eq!(remote_parent("/var/log/"), Some("/var".into()));
    }

    #[test]
    fn windows_case_insensitive_is_within_and_same_path() {
        assert!(local_is_within_ci(r"C:\Users\Matt\Docs", r"c:\users\matt"));
        assert!(local_is_within_ci(r"C:\Users\Matt", r"c:\users\matt"));
        assert!(!local_is_within_ci(r"C:\Users\Matthew", r"c:\users\matt"));
        assert!(local_same_path_ci(r"C:\Users\Matt", r"c:\users\matt"));
        assert!(!local_same_path_ci(r"C:\Users\Matt", r"c:\users\other"));
    }

    #[tokio::test]
    async fn cancel_during_replace_preserves_existing_destination() {
        let t = Tmp::new();
        let big = "x".repeat(2 * 1024 * 1024);
        t.write("src/data.bin", &big);
        t.write("srv/data.bin", "original precious content");

        // Cancel mid-copy right after the first chunk is written to the staging file;
        // a 64 KiB duplex buffer guarantees the server runs mid-stream.
        let prog = Arc::new(Progress::default());
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.cancel_after_first_write = Some(prog.clone());
        let (a, b) = tokio::io::duplex(64 * 1024);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        let mut buf = vec![0u8; 4096];
        let err = copy_file(&Fs::Local, &t.p("src/data.bin"), &remote, "/data.bin", true, None, &prog, &mut buf)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), CANCELLED);
        let copied = prog.bytes.load(Ordering::Relaxed);
        assert!(copied > 0 && copied < big.len() as u64, "expected partial copy before cancel, got {copied}");
        assert_eq!(t.read("srv/data.bin"), "original precious content");

        // Verify no staging temp files were left behind.
        let leftover: Vec<_> = std::fs::read_dir(t.0.join("srv"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".termai-"))
            .collect();
        assert!(leftover.is_empty(), "leftover staging files: {leftover:?}");
    }

    #[tokio::test]
    async fn posix_rename_used_when_server_advertises_extension() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.posix_rename = true;
        let count = srv.posix_rename_count.clone();
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        remote.write_all("/cfg.toml", b"old = 1\n").await.unwrap();
        remote.write_all("/cfg.toml", b"new = 2\n").await.unwrap();
        assert_eq!(t.read("srv/cfg.toml"), "new = 2\n");
        assert!(count.load(Ordering::Relaxed) >= 2, "expected posix-rename@openssh.com to be used");
    }

    #[tokio::test]
    async fn write_all_and_copy_file_preserve_modes_and_refuse_readonly_over_sftp() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.posix_rename = true;
        let open_modes = srv.open_modes.clone();
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        // 1. 0600 file: staging temp file must be opened with 0600 from birth (never world-readable).
        remote.write_all("/secret.env", b"KEY=old\n").await.unwrap();
        remote.set_mode("/secret.env", 0o600).await.unwrap();
        open_modes.lock().unwrap().clear();
        remote.write_all("/secret.env", b"KEY=new\n").await.unwrap();
        assert_eq!(t.read("srv/secret.env"), "KEY=new\n");
        assert_eq!(remote.stat("/secret.env").await.unwrap().perms.unwrap() & 0o7777, 0o600);
        let opens = open_modes.lock().unwrap().clone();
        assert!(
            opens.iter().any(|(p, m)| p.contains(".termai-save-") && *m == Some(0o600)),
            "staging file must be created with original 0600 permissions, got {opens:?}"
        );

        // 2. Read-only file (0444): must fail instead of silently replacing via rename.
        remote.write_all("/ro.txt", b"immutable").await.unwrap();
        remote.set_mode("/ro.txt", 0o444).await.unwrap();
        assert!(remote.write_all("/ro.txt", b"bypassed").await.is_err());
        assert_eq!(t.read("srv/ro.txt"), "immutable");

        // 3. copy_file overwriting an existing +x file with src_mode == None (e.g. Windows upload
        // or keep_modes == false) must preserve the destination's +x mode.
        remote.write_all("/run.sh", b"#!/bin/sh\necho old\n").await.unwrap();
        remote.set_mode("/run.sh", 0o755).await.unwrap();
        t.write("local/run.sh", "#!/bin/sh\necho new\n");
        let prog = Arc::new(Progress::default());
        let mut buf = vec![0u8; 4096];
        copy_file(&Fs::Local, &t.p("local/run.sh"), &remote, "/run.sh", true, None, &prog, &mut buf)
            .await
            .unwrap();
        assert_eq!(t.read("srv/run.sh"), "#!/bin/sh\necho new\n");
        assert_eq!(remote.stat("/run.sh").await.unwrap().perms.unwrap() & 0o7777, 0o755);
    }

    #[tokio::test]
    async fn write_all_falls_back_in_place_when_set_mode_fails_over_sftp() {
        let t = Tmp::new();
        t.write("srv/secret.env", "old");
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.set_initial_mode("/secret.env", 0o600);
        srv.posix_rename = true;
        srv.fail_setstat = true;
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        // setstat fails, so staging aborts and falls back to in-place write, keeping 0600 and leaving no temp files.
        remote.write_all("/secret.env", b"updated").await.unwrap();
        assert_eq!(t.read("srv/secret.env"), "updated");
        assert_eq!(remote.stat("/secret.env").await.unwrap().perms.unwrap() & 0o7777, 0o600);
        let entries = remote.read_dir("/").await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "secret.env");
    }

    #[tokio::test]
    async fn commit_staged_reports_backup_path_when_rollback_fails() {
        let t = Tmp::new();
        t.write("srv/important.txt", "precious original");
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.fail_rename_after_backup = true;
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        let err = remote.write_all("/important.txt", b"replacement").await.unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains(".termai-bak-"), "failed rollback must name backup path, got: {msg}");
        // Original content is still safely preserved under the reported backup name.
        let baks: Vec<_> = std::fs::read_dir(t.0.join("srv"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".termai-bak-"))
            .collect();
        assert_eq!(baks.len(), 1);
        assert_eq!(std::fs::read_to_string(baks[0].path()).unwrap(), "precious original");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn local_write_all_preserves_mode_symlink_and_hardlinks() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let t = Tmp::new();

        // 0600 mode preserved.
        t.write("secret.env", "A=1");
        std::fs::set_permissions(t.0.join("secret.env"), std::fs::Permissions::from_mode(0o600)).unwrap();
        Fs::Local.write_all(&t.p("secret.env"), b"A=2").await.unwrap();
        assert_eq!(t.read("secret.env"), "A=2");
        assert_eq!(std::fs::metadata(t.0.join("secret.env")).unwrap().permissions().mode() & 0o7777, 0o600);

        // Symlink preserved (writes through to target).
        t.write("real.txt", "before");
        std::os::unix::fs::symlink(t.0.join("real.txt"), t.0.join("link.txt")).unwrap();
        Fs::Local.write_all(&t.p("link.txt"), b"after").await.unwrap();
        assert!(std::fs::symlink_metadata(t.0.join("link.txt")).unwrap().file_type().is_symlink());
        assert_eq!(t.read("real.txt"), "after");

        // Hardlink preserved (writes in-place, keeps shared inode).
        t.write("hl1.txt", "v1");
        std::fs::hard_link(t.0.join("hl1.txt"), t.0.join("hl2.txt")).unwrap();
        let ino_before = std::fs::metadata(t.0.join("hl1.txt")).unwrap().ino();
        Fs::Local.write_all(&t.p("hl1.txt"), b"v2").await.unwrap();
        assert_eq!(t.read("hl2.txt"), "v2");
        assert_eq!(std::fs::metadata(t.0.join("hl1.txt")).unwrap().ino(), ino_before);

        // Read-only file refused when non-root.
        if unsafe { libc::geteuid() != 0 } {
            t.write("ro.txt", "keep");
            std::fs::set_permissions(t.0.join("ro.txt"), std::fs::Permissions::from_mode(0o444)).unwrap();
            assert!(Fs::Local.write_all(&t.p("ro.txt"), b"nope").await.is_err());
            assert_eq!(t.read("ro.txt"), "keep");
            let _ = std::fs::set_permissions(t.0.join("ro.txt"), std::fs::Permissions::from_mode(0o644));
        }
    }

    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)]
    #[tokio::test]
    async fn local_write_all_refuses_readonly_on_windows() {
        let t = Tmp::new();
        t.write("ro.txt", "keep");
        let p = t.0.join("ro.txt");
        let mut perms = std::fs::metadata(&p).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&p, perms.clone()).unwrap();
        assert!(Fs::Local.write_all(&t.p("ro.txt"), b"nope").await.is_err());
        assert_eq!(t.read("ro.txt"), "keep");
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&p, perms);
    }

    #[tokio::test]
    async fn cancel_wakes_stalled_stream_copy_immediately() {
        let (_tx, mut rx) = tokio::io::duplex(64);
        let (mut w_in, _w_out) = tokio::io::duplex(64);
        let prog = Arc::new(Progress::default());
        let p2 = prog.clone();
        let handle = tokio::spawn(async move {
            let mut buf = vec![0u8; 64];
            stream_copy(&mut rx, &mut w_in, &p2, &mut buf).await
        });
        tokio::task::yield_now().await;
        prog.cancel();
        let res = tokio::time::timeout(std::time::Duration::from_secs(2), handle)
            .await
            .expect("cancel must wake stalled read immediately")
            .unwrap();
        assert_eq!(res.unwrap_err().to_string(), CANCELLED);
    }

    #[tokio::test]
    async fn atomic_write_all_replaces_existing_over_sftp_v3() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, server::Srv::new(t.0.join("srv"))).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));

        remote.write_all("/cfg.toml", b"old = 1\n").await.unwrap();
        assert_eq!(t.read("srv/cfg.toml"), "old = 1\n");
        // SFTP v3 test server rejects rename onto existing file, exercising two-step swap.
        remote.write_all("/cfg.toml", b"new = 2\n").await.unwrap();
        assert_eq!(t.read("srv/cfg.toml"), "new = 2\n");
        let entries = remote.read_dir("/").await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "cfg.toml");
    }

    /// Runs `copy_file` over an existing destination.
    async fn overwrite(src: &Fs, from: &str, dst: &Fs, to: &str) {
        let (prog, mut buf) = (Progress::default(), vec![0u8; 4096]);
        copy_file(src, from, dst, to, true, None, &prog, &mut buf).await.unwrap();
        assert_eq!(prog.bytes.load(Ordering::Relaxed), src.stat(from).await.unwrap().size);
    }

    #[tokio::test]
    async fn replacing_a_hard_link_of_the_source_keeps_the_contents() {
        let t = Tmp::new();
        t.write("a/f.txt", "precious");
        std::fs::create_dir_all(t.0.join("b")).unwrap();
        std::fs::hard_link(t.0.join("a/f.txt"), t.0.join("b/f.txt")).unwrap();
        assert_eq!(same_local_file(&t.p("a/f.txt"), &t.p("b/f.txt")).await, Some(true));
        let (r, _) = go(spec(Kind::Copy, vec![t.p("a/f.txt")], t.p("b")), Some(Policy::Replace)).await;
        assert_eq!(r.unwrap().items, 1);
        assert_eq!((t.read("a/f.txt"), t.read("b/f.txt")), ("precious".into(), "precious".into()));
        // Still one file.
        assert_eq!(same_local_file(&t.p("a/f.txt"), &t.p("b/f.txt")).await, Some(true));
        // A move leaves the destination's name only.
        let (r, _) = go(spec(Kind::Move, vec![t.p("a/f.txt")], t.p("b")), Some(Policy::Replace)).await;
        r.unwrap();
        assert!(!t.exists("a/f.txt"));
        assert_eq!(t.read("b/f.txt"), "precious");
        // Another file with the same contents is not the same file, and is still replaced.
        t.write("a/f.txt", "newer...");
        assert_eq!(same_local_file(&t.p("a/f.txt"), &t.p("b/f.txt")).await, Some(false));
        overwrite(&Fs::Local, &t.p("a/f.txt"), &Fs::Local, &t.p("b/f.txt")).await;
        assert_eq!(t.read("b/f.txt"), "newer...");
    }

    /// SFTP doesn't say that two names are one file; the in-place fallback must not empty it.
    #[tokio::test]
    async fn in_place_fallback_over_sftp_keeps_a_hard_linked_source() {
        let t = Tmp::new();
        t.write("srv/a.txt", "precious");
        t.write("srv/other.txt", "replaced");
        t.write("srv/longer.txt", "something longer");
        std::fs::hard_link(t.0.join("srv/a.txt"), t.0.join("srv/b.txt")).unwrap();
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.fail_setstat = true; // no staging: the destination's mode can't be kept
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));
        overwrite(&remote, "/a.txt", &remote, "/b.txt").await;
        assert_eq!((t.read("srv/a.txt"), t.read("srv/b.txt")), ("precious".into(), "precious".into()));
        for to in ["other.txt", "longer.txt"] {
            overwrite(&remote, "/a.txt", &remote, &format!("/{to}")).await;
            assert_eq!(t.read(&format!("srv/{to}")), "precious");
        }
    }

    #[tokio::test]
    async fn same_contents_stops_at_differences() {
        let long = vec![7u8; 600_000];
        assert!(same_contents(&long[..], &long[..]).await.unwrap());
        assert!(!same_contents(&long[..], &long[1..]).await.unwrap());
        assert!(!same_contents(&b"abc"[..], &b"abd"[..]).await.unwrap());
        assert!(same_contents(&b""[..], &b""[..]).await.unwrap());
    }

    /// Replacing a folder with something from inside it would delete the thing first.
    #[tokio::test]
    async fn a_folder_is_not_replaced_by_something_inside_it() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, server::Srv::new(t.0.join("srv"))).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));
        for (fs, root) in [(Fs::Local, t.p("srv")), (remote, String::new())] {
            t.write("srv/a/x/x", "a file");
            t.write("srv/a/x/other", "sibling");
            t.write("srv/a/y/y/y/f", "deep");
            t.write("srv/b/x", "from b");
            let p = |rel: &str| format!("{root}/{rel}");
            let run = |kind, paths: &[&str], policy| {
                let s = Spec { kind, src: fs.clone(), paths: paths.iter().map(|x| p(x)).collect(), dst: fs.clone(), dst_dir: p("a") };
                go(s, Some(policy))
            };
            for kind in [Kind::Copy, Kind::Move] {
                // Itself, a folder whose contents would land on it, and another item of the batch.
                for paths in [&["a/x/x"][..], &["a/y/y"], &["b/x", "a/x/other"]] {
                    let e = run(kind, paths, Policy::Replace).await.0.unwrap_err().to_string();
                    assert!(e.contains("is inside it"), "{e}");
                }
            }
            assert_eq!((t.read("srv/a/x/x"), t.read("srv/a/x/other"), t.read("srv/a/y/y/y/f")), ("a file".into(), "sibling".into(), "deep".into()));
            assert_eq!(t.read("srv/b/x"), "from b");
            // Keeping both works, and so does replacing with something from elsewhere.
            run(Kind::Copy, &["a/x/x"], Policy::KeepBoth).await.0.unwrap();
            assert_eq!(t.read("srv/a/x (2)"), "a file");
            run(Kind::Copy, &["b/x"], Policy::Replace).await.0.unwrap();
            assert_eq!(t.read("srv/a/x"), "from b");
            std::fs::remove_dir_all(t.0.join("srv/a")).unwrap();
        }
    }

    #[tokio::test]
    async fn big_replacements_keep_the_version_before() {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("srv")).unwrap();
        let mut srv = server::Srv::new(t.0.join("srv"));
        srv.set_initial_mode("/ro", 0o444);
        srv.foreign = Some("/root-owned".into());
        let (a, b) = tokio::io::duplex(1 << 20);
        russh_sftp::server::run(b, srv).await;
        let remote = Fs::Remote(Arc::new(SftpSession::new(a).await.unwrap()));
        for (fs, f) in [(Fs::Local, t.p("srv/f")), (remote.clone(), "/f".to_string())] {
            t.write("srv/f", "one");
            let old = fs.replace_keeping_old(&f, &mut &b"two!"[..], 4, None).await.unwrap();
            assert_eq!(old, format!("{f}{OLD_SUFFIX}"));
            assert_eq!((t.read("srv/f"), t.read("srv/f.termai-old")), ("two!".into(), "one".into()));
            // Only the newest is kept.
            fs.replace_keeping_old(&f, &mut &b"three"[..], 5, None).await.unwrap();
            assert_eq!((t.read("srv/f"), t.read("srv/f.termai-old")), ("three".into(), "two!".into()));
            // Cut short: nothing changes, and no temp file stays.
            assert!(fs.replace_keeping_old(&f, &mut &b"par"[..], 5, None).await.is_err());
            assert_eq!((t.read("srv/f"), t.read("srv/f.termai-old")), ("three".into(), "two!".into()));
            for _ in 0..200 {
                if std::fs::read_dir(t.0.join("srv")).unwrap().count() == 2 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            assert_eq!(std::fs::read_dir(t.0.join("srv")).unwrap().count(), 2);
            std::fs::remove_file(t.0.join("srv/f")).unwrap();
            std::fs::remove_file(t.0.join("srv/f.termai-old")).unwrap();
        }
        // Another user's file is written in place (a swap would change its owner), after
        // its contents were copied; the copy stays also when the new contents are cut short.
        t.write("srv/root-owned", "one");
        remote.replace_keeping_old("/root-owned", &mut &b"two!"[..], 4, None).await.unwrap();
        assert_eq!((t.read("srv/root-owned"), t.read("srv/root-owned.termai-old")), ("two!".into(), "one".into()));
        let e = remote.replace_keeping_old("/root-owned", &mut &b"par"[..], 5, None).await.unwrap_err();
        assert!(format!("{e:#}").contains("/root-owned.termai-old"), "{e:#}");
        assert_eq!(t.read("srv/root-owned.termai-old"), "two!");
        assert_eq!(std::fs::read_dir(t.0.join("srv")).unwrap().count(), 2, "no temp file stays");
        // A read-only file is refused, though its folder would allow the swap.
        t.write("srv/ro", "keep");
        assert!(remote.replace_keeping_old("/ro", &mut &b"new"[..], 3, None).await.is_err());
        assert_eq!(t.read("srv/ro"), "keep");
        assert!(!t.exists("srv/ro.termai-old"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn big_replacements_keep_links_and_hard_links() {
        let t = Tmp::new();
        t.write("f", "one");
        std::fs::hard_link(t.0.join("f"), t.0.join("hard")).unwrap();
        std::os::unix::fs::symlink(t.0.join("f"), t.0.join("link")).unwrap();
        Fs::Local.replace_keeping_old(&t.p("link"), &mut &b"two"[..], 3, None).await.unwrap();
        assert!(std::fs::symlink_metadata(t.0.join("link")).unwrap().file_type().is_symlink());
        assert_eq!((t.read("f"), t.read("hard"), t.read("f.termai-old")), ("two".into(), "two".into(), "one".into()));
    }

    /// A folder reached through a link is the same folder: moving into it must not copy
    /// files onto themselves and then delete them.
    #[tokio::test]
    async fn moving_through_a_linked_folder_keeps_the_files() {
        let t = Tmp::new();
        t.write("real/f.txt", "precious");
        t.write("real/d/g.txt", "also");
        #[cfg(unix)]
        std::os::unix::fs::symlink(t.0.join("real"), t.0.join("link")).unwrap();
        #[cfg(windows)]
        {
            // A junction needs no special rights.
            let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J", &t.p("link"), &t.p("real")]).output().unwrap();
            assert!(made.status.success(), "{made:?}");
        }
        let (r, asked) = go(spec(Kind::Move, vec![t.p("real/f.txt"), t.p("real/d")], t.p("link")), Some(Policy::Replace)).await;
        assert_eq!(r.unwrap().items, 2);
        assert!(asked.is_empty());
        assert!(go(spec(Kind::Move, vec![t.p("real/d")], t.p("link/d")), Some(Policy::Replace)).await.0.is_err());
        assert_eq!((t.read("real/f.txt"), t.read("real/d/g.txt")), ("precious".into(), "also".into()));
        // A copy makes a numbered duplicate, as in the folder itself.
        go(spec(Kind::Copy, vec![t.p("real/f.txt")], t.p("link")), None).await.0.unwrap();
        assert_eq!(t.read("real/f (2).txt"), "precious");
        // Removes the link, not the folder behind it.
        Fs::Local.remove_file(&t.p("link")).await.unwrap();
        assert!(t.exists("real/f.txt"));
    }

    #[tokio::test]
    async fn read_all_respects_max_boundary_and_set_mtime_clamps() {
        let t = Tmp::new();
        t.write("f.txt", "12345");
        assert_eq!(Fs::Local.read_all(&t.p("f.txt"), 5).await.unwrap(), b"12345");
        assert!(Fs::Local.read_all(&t.p("f.txt"), 4).await.is_err());
        // Huge timestamp must not panic.
        Fs::Local.set_mtime(&t.p("f.txt"), u64::MAX).await.unwrap();
    }
}
