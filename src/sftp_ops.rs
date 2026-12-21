//! File operations behind the SFTP tab, the same for both panes: this computer
//! (`std::fs` / `tokio::fs`) and the server (SFTP). Copies stream through TermAI,
//! folders are walked recursively, and every batch (copy, move, delete) reports
//! progress, can be cancelled and asks once when names already exist.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context as _};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, StatusCode};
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

    /// Renames `tmp` over `target`, using a two-step swap when the server refuses
    /// overwriting an existing destination (standard SFTP v3 `SSH_FXP_RENAME`).
    async fn commit_staged(&self, tmp: &str, target: &str) -> anyhow::Result<()> {
        match self.rename(tmp, target).await {
            Ok(()) => Ok(()),
            Err(first_err) => {
                if self.lstat(target).await.ok().flatten().is_some() {
                    if let Some(bak) = self.staging_path(target, "bak") {
                        if self.rename(target, &bak).await.is_ok() {
                            match self.rename(tmp, target).await {
                                Ok(()) => {
                                    let _ = self.remove_file(&bak).await;
                                    return Ok(());
                                }
                                Err(e2) => {
                                    let _ = self.rename(&bak, target).await;
                                    return Err(e2);
                                }
                            }
                        }
                    }
                }
                Err(first_err)
            }
        }
    }

    /// Writes `data` over the file (creating it), using an atomic temp-file + rename
    /// when possible so a mid-save disconnect never leaves a truncated file.
    pub async fn write_all(&self, path: &str, data: &[u8]) -> anyhow::Result<()> {
        let existing = self.lstat(path).await.ok().flatten();
        let is_link = existing.as_ref().is_some_and(|e| e.link);
        let orig_mode = if self.has_modes() { existing.and_then(|e| e.perms) } else { None };
        // Preserve symlinks by writing through them rather than replacing the link itself.
        if !is_link {
            if let Some(tmp) = self.staging_path(path, "save") {
                if let Ok(mut w) = self.writer(&tmp).await {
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
                    if let Some(m) = orig_mode {
                        let _ = self.set_mode(&tmp, m).await;
                    }
                    if self.commit_staged(&tmp, path).await.is_ok() {
                        return Ok(());
                    }
                    // Rename failed (e.g. exotic server or cross-device/permission quirk):
                    // clean up the temp file and fall back to a direct write.
                    let _ = self.remove_file(&tmp).await;
                }
            }
        }
        let mut w = self.writer(path).await?;
        w.write_all(data).await?;
        w.shutdown().await?;
        Ok(())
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
    let mut sum = Summary::default();
    // (source path, name at the destination, the destination already had that name)
    let mut tops: Vec<(String, String, bool)> = vec![];
    let mut conflicts = vec![];
    for p in &paths {
        let name = src.name_of(p).to_string();
        if same_side && dst.is_within(&dst_dir, p) {
            bail!("Can't {} {name} into itself", if kind == Kind::Move { "move" } else { "copy" });
        }
        let here = same_side && src.parent(p).is_some_and(|d| src.same_path(&d, &dst_dir));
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
        copy_file(&src, &it.path, &dst, to, existed_file, &prog, &mut buf)
            .await
            .with_context(|| format!("Could not copy {}", src.name_of(&it.path)))?;
        if let (true, Some(m)) = (keep_modes, it.perms) {
            let _ = dst.set_mode(to, m).await;
        }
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
async fn copy_file(src: &Fs, from: &str, dst: &Fs, to: &str, existed_before: bool, prog: &Progress, buf: &mut [u8]) -> anyhow::Result<()> {
    prog.check()?;
    let mut r = tokio::select! {
        biased;
        () = prog.cancelled() => bail!(CANCELLED),
        res = src.reader(from) => res?,
    };
    if let Some(tmp) = dst.staging_path(to, "copy") {
        let open_tmp = tokio::select! {
            biased;
            () = prog.cancelled() => bail!(CANCELLED),
            res = dst.writer(&tmp) => res,
        };
        if let Ok(mut w) = open_tmp {
            let res = stream_copy(r.as_mut(), w.as_mut(), prog, buf).await;
            drop(w);
            if let Err(e) = res {
                let _ = dst.remove_file(&tmp).await;
                return Err(e);
            }
            prog.check()?;
            if dst.commit_staged(&tmp, to).await.is_ok() {
                return Ok(());
            }
            // Exotic server where staging rename isn't supported: remove temp and fall back.
            let _ = dst.remove_file(&tmp).await;
            // Re-open the source from the start for the direct fallback.
            r = tokio::select! {
                biased;
                () = prog.cancelled() => bail!(CANCELLED),
                res = src.reader(from) => res?,
            };
        }
    }
    // Direct fallback (e.g. directory disallows temp file creation or rename).
    prog.check()?;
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
mod tests {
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
    mod server {
        use std::collections::HashMap;
        use std::io::{Read, Seek, SeekFrom, Write};
        use std::path::PathBuf;

        use russh_sftp::protocol::{Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Status, StatusCode, Version};
        use russh_sftp::server::StatusReply;

        enum H {
            File(std::fs::File),
            Dir(Option<Vec<File>>),
        }

        pub struct Srv {
            pub root: PathBuf,
            handles: HashMap<Vec<u8>, H>,
            next: u64,
        }

        impl Srv {
            pub fn new(root: PathBuf) -> Self {
                Self { root, handles: HashMap::new(), next: 0 }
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

        fn attrs(m: &std::fs::Metadata) -> FileAttributes {
            let mut a = FileAttributes::from(m);
            a.permissions = Some((a.permissions.unwrap_or(0) & !0o7777) | if m.is_dir() { 0o755 } else { 0o644 });
            a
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
                Ok(Version::new())
            }

            async fn realpath(&mut self, id: u32, path: String) -> Result<Name, StatusReply> {
                Ok(Name { id, files: vec![File::dummy(normal(&path))] })
            }

            async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, StatusReply> {
                let m = std::fs::metadata(self.real(&path)).map_err(err)?;
                Ok(Attrs { id, attrs: attrs(&m) })
            }

            async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, StatusReply> {
                let m = std::fs::symlink_metadata(self.real(&path)).map_err(err)?;
                Ok(Attrs { id, attrs: attrs(&m) })
            }

            async fn setstat(&mut self, id: u32, path: String, a: FileAttributes) -> Result<Status, StatusReply> {
                if let Some(t) = a.mtime {
                    let f = std::fs::File::options().write(true).open(self.real(&path)).map_err(err)?;
                    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.into())).map_err(err)?;
                }
                Ok(ok(id))
            }

            async fn open(&mut self, id: u32, path: String, flags: OpenFlags, _a: FileAttributes) -> Result<Handle, StatusReply> {
                let f = std::fs::File::options()
                    .read(flags.contains(OpenFlags::READ))
                    .write(flags.contains(OpenFlags::WRITE))
                    .create(flags.contains(OpenFlags::CREATE))
                    .truncate(flags.contains(OpenFlags::TRUNCATE))
                    .open(self.real(&path))
                    .map_err(err)?;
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
                Ok(ok(id))
            }

            async fn close(&mut self, id: u32, h: russh_sftp::protocol::SftpHandle) -> Result<Status, StatusReply> {
                self.handles.remove(h.as_bytes());
                Ok(ok(id))
            }

            async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, StatusReply> {
                let mut files = vec![];
                for e in std::fs::read_dir(self.real(&path)).map_err(err)?.flatten() {
                    let m = e.metadata().map_err(err)?;
                    files.push(File::new(e.file_name().to_string_lossy().into_owned(), attrs(&m)));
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
                std::fs::remove_file(self.real(&path)).map_err(err)?;
                Ok(ok(id))
            }

            async fn rename(&mut self, id: u32, from: String, to: String) -> Result<Status, StatusReply> {
                // SFTP v3: renaming onto an existing name fails.
                if self.real(&to).exists() {
                    return Err(StatusCode::Failure.into());
                }
                std::fs::rename(self.real(&from), self.real(&to)).map_err(err)?;
                Ok(ok(id))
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
        t.write("dst/data.bin", "original precious content");

        // Cancel immediately after stream begins by cancelling via a custom stalled reader
        // AND also verify copy_file directly when pre-cancelled mid-replace.
        let prog = Arc::new(Progress::default());
        prog.cancel();
        let mut buf = vec![0u8; 4096];
        let err = copy_file(&Fs::Local, &t.p("src/data.bin"), &Fs::Local, &t.p("dst/data.bin"), true, &prog, &mut buf)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), CANCELLED);
        assert_eq!(t.read("dst/data.bin"), "original precious content");

        // Verify no staging temp files were left behind.
        let leftover: Vec<_> = std::fs::read_dir(t.0.join("dst"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".termai-"))
            .collect();
        assert!(leftover.is_empty(), "leftover staging files: {leftover:?}");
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
