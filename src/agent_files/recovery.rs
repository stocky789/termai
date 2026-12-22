//! Encrypted before-images. Only the UI can request a restore.
use super::{describe, io_err, read_bytes, sftp_err, FileErr, Host, FILE_MAX_BYTES};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, SystemTime},
};

/// Orphaned `.pending` files older than this are reconciled: valid backups are
/// promoted to `.bak` (never age-deleted) and corrupt/unparseable ones are pruned.
const PENDING_ORPHAN_AGE: Duration = Duration::from_secs(24 * 3600);

fn in_flight() -> &'static Mutex<HashSet<PathBuf>> {
    static SET: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

struct InFlightGuard(PathBuf);

impl InFlightGuard {
    fn new(path: PathBuf) -> Self {
        if let Ok(mut g) = in_flight().lock() {
            g.insert(path.clone());
        }
        Self(path)
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut g) = in_flight().lock() {
            g.remove(&self.0);
        }
    }
}

fn is_in_flight(path: &Path) -> bool {
    in_flight().lock().is_ok_and(|g| g.contains(path))
}

/// Serialize the read/check/write sequence without blocking unrelated servers.
pub(super) fn writes(host: &Host) -> &'static tokio::sync::Mutex<()> {
    static LOCAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static REMOTE: [tokio::sync::Mutex<()>; 64] = [const { tokio::sync::Mutex::const_new(()) }; 64];
    match host {
        Host::Local => &LOCAL,
        Host::Ssh(s) => &REMOTE[ring::digest::digest(&ring::digest::SHA256, s.fingerprint.as_bytes()).as_ref()[0] as usize % REMOTE.len()],
    }
}
const LIMIT: usize = 100;

#[derive(Clone, Serialize, Deserialize)]
pub struct Backup {
    pub account: String,
    fingerprint: Option<String>,
    pub path: String,
    pub action: String,
    pub at: u64,
    expected: String,
    body_hash: String,
    #[serde(skip)]
    file: PathBuf,
}

pub(crate) fn backups_dir() -> PathBuf {
    directory()
}

fn directory() -> PathBuf {
    #[cfg(test)]
    {
        static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| std::env::temp_dir().join(uuid::Uuid::new_v4().to_string())).clone()
    }
    #[cfg(not(test))]
    vault::Vault::path().with_file_name("agent-backups")
}

fn hash(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

impl Backup {
    pub fn target(&self, app: &crate::app::App) -> Option<Host> {
        let Some(key) = &self.fingerprint else { return Some(Host::Local) };
        app.sessions.iter().find_map(|s| {
            let ssh = s.handle.ssh.lock().ok()?.clone()?;
            (ssh.account == self.account && ssh.fingerprint == *key && !key.is_empty()).then_some(Host::Ssh(ssh))
        })
    }

    fn original(&self, current: &[u8]) -> Result<Vec<u8>, String> {
        let mut r = BufReader::new(fs::File::open(&self.file).map_err(|e| e.to_string())?);
        let mut data = String::new();
        r.by_ref().take(65536).read_line(&mut data).map_err(|e| e.to_string())?;
        data.clear();
        r.by_ref().take(FILE_MAX_BYTES * 2 + 256).read_line(&mut data).map_err(|e| e.to_string())?;
        if data.ends_with('\n') {
            data.pop();
        }
        if hash(data.as_bytes()) != self.body_hash {
            return Err("Backup is damaged.".into());
        }
        if hash(current) != self.expected {
            // Only an interrupted write has a trailer. Authenticate the planned
            // replacement before recognizing a prefix left by a lost connection.
            let mut trailer = String::new();
            r.take(FILE_MAX_BYTES * 2 + 256).read_to_string(&mut trailer).map_err(|e| e.to_string())?;
            let intended = vault::open_for("agent-backup", &trailer).ok().and_then(|v| data_encoding::BASE64.decode(v.as_bytes()).ok());
            if !intended.is_some_and(|v| hash(&v) == self.expected && v.starts_with(current)) {
                return Err("File has changed since this action. Restore cancelled to preserve newer edits.".into());
            }
        }
        data_encoding::BASE64
            .decode(vault::open_for("agent-backup", &data)?.as_bytes())
            .map_err(|_| "Invalid backup.".into())
    }

    pub async fn restore(&self, host: Host) -> Result<(), String> {
        let _guard = writes(&host).lock().await;
        match (&host, &self.fingerprint) {
            (Host::Local, None) => (),
            (Host::Ssh(s), Some(k)) if !k.is_empty() && s.account == self.account && s.fingerprint == *k => (),
            _ => return Err("Reconnect to the original account and server.".into()),
        }
        let current = read_bytes(&host, &self.path).await.map_err(|e| describe(e, &self.path, &host, false))?;
        let original = self.original(&current)?;
        replace(&host, &self.path, &current, &original, "Restore").await.map(|_| ())
    }
}

fn files(include_pending: bool) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    match fs::read_dir(directory()) {
        Ok(entries) => {
            for entry in entries {
                let path = entry?.path();
                if path.extension().is_some_and(|x| x == "bak" || (include_pending && x == "pending")) {
                    paths.push(path);
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    paths.sort_unstable_by(|a, b| b.cmp(a));
    Ok(paths)
}

pub fn list() -> Result<(Vec<Backup>, usize), String> {
    let paths = files(true).map_err(|e| e.to_string())?;
    let count = paths.len();
    let rows: Vec<_> = paths
        .into_iter()
        .filter_map(|file| {
            let mut line = String::new();
            BufReader::new(fs::File::open(&file).ok()?).take(65536).read_line(&mut line).ok()?;
            let mut row: Backup = serde_json::from_str(&vault::open_for("agent-backup", line.trim()).ok()?).ok()?;
            row.file = file;
            Some(row)
        })
        .collect();
    let missing = count - rows.len();
    Ok((rows, missing))
}

fn save(host: &Host, path: &str, old: &[u8], new: &[u8], action: &str) -> Result<(Backup, u64), String> {
    let (account, fingerprint) = match host {
        Host::Local => ("Local".into(), None),
        Host::Ssh(s) if !s.fingerprint.is_empty() => (s.account.clone(), Some(s.fingerprint.clone())),
        _ => return Err("Missing server identity.".into()),
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let file = directory().join(format!("{:024}-{}.pending", now.as_nanos(), uuid::Uuid::new_v4()));
    let body = vault::seal_for("agent-backup", &data_encoding::BASE64.encode(old))?;
    let header = Backup {
        account,
        fingerprint,
        path: path.into(),
        action: action.into(),
        at: now.as_millis() as u64,
        expected: hash(new),
        body_hash: hash(body.as_bytes()),
        file: file.clone(),
    };
    let len = write_record(&header, &body, Some(new))?;
    Ok((header, len))
}

fn write_record(header: &Backup, body: &str, intended: Option<&[u8]>) -> Result<u64, String> {
    let line = vault::seal_for("agent-backup", &serde_json::to_string(header).map_err(|e| e.to_string())?)?;
    if line.len() >= 65535 {
        return Err("Backup path too long.".into());
    }
    let mut record = format!("{line}\n{body}");
    let len = record.len() as u64;
    if let Some(new) = intended {
        record.push('\n');
        record.push_str(&vault::seal_for("agent-backup", &data_encoding::BASE64.encode(new))?);
    }
    vault::write_private(&header.file, record.as_bytes()).map_err(|e| e.to_string())?;
    Ok(len)
}

// If readback works, pin the backup to exactly the bytes left behind. If the
// disk is full or the connection was lost, the encrypted trailer is still usable.
fn interrupted(mut backup: Backup, old: &[u8], new: &[u8], observed: Option<&[u8]>) {
    if observed == Some(old) {
        let _ = fs::remove_file(backup.file);
        return;
    }
    if let Some(bytes) = observed.filter(|b| new.starts_with(b)) {
        if let Ok(body) = vault::seal_for("agent-backup", &data_encoding::BASE64.encode(old)) {
            backup.expected = hash(bytes);
            backup.body_hash = hash(body.as_bytes());
            let _ = write_record(&backup, &body, None);
        }
    }
    let _ = finish(backup.file, None);
}

fn is_valid_backup_file(path: &Path) -> bool {
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let mut r = BufReader::new(file);
    let mut line = String::new();
    if r.by_ref().take(65536).read_line(&mut line).is_err() {
        return false;
    }
    let Ok(plain_header) = vault::open_for("agent-backup", line.trim()) else {
        return false;
    };
    let Ok(header) = serde_json::from_str::<Backup>(&plain_header) else {
        return false;
    };
    let mut body = String::new();
    if r.by_ref().take(FILE_MAX_BYTES * 2 + 256).read_line(&mut body).is_err() {
        return false;
    }
    if body.ends_with('\n') {
        body.pop();
    }
    hash(body.as_bytes()) == header.body_hash
}

/// Reconciles orphaned `.pending` files older than `min_age` that are not currently
/// in flight: valid backups are promoted to `.bak` (keeping any partial-write
/// trailer so crash-recovery backups are never silently age-deleted, while obeying
/// normal `LIMIT` retention), and corrupt/unparseable leftovers are removed.
fn reconcile_orphaned_pending(dir: &Path, min_age: Duration) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "pending") {
            if is_in_flight(&path) {
                continue;
            }
            let expired = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age > min_age);
            if !expired {
                continue;
            }
            if is_valid_backup_file(&path) {
                let dest = path.with_extension("bak");
                if !dest.exists() {
                    let _ = fs::rename(&path, dest);
                }
            } else {
                let _ = fs::remove_file(path);
            }
        }
    }
}

// Publish in completion order. Pending files survive cancellation and crashes,
// and never consume a retention slot while the remote operation is in flight.
fn finish(file: PathBuf, completed_len: Option<u64>) -> Result<(), String> {
    if let Some(len) = completed_len {
        fs::OpenOptions::new().write(true).open(&file).and_then(|f| f.set_len(len)).map_err(|e| e.to_string())?;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let dest = directory().join(format!("{:024}-{}.bak", now.as_nanos(), uuid::Uuid::new_v4()));
    fs::rename(file, dest).map_err(|e| e.to_string())?;
    reconcile_orphaned_pending(&directory(), PENDING_ORPHAN_AGE);
    if let Ok(paths) = files(false) {
        for p in paths.into_iter().skip(LIMIT) {
            let _ = fs::remove_file(p);
        }
    }
    Ok(())
}

async fn verify<F: tokio::io::AsyncRead + tokio::io::AsyncSeek + Unpin>(f: &mut F, old: &[u8]) -> Result<(), FileErr> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let mut bytes = Vec::new();
    (&mut *f).take(old.len() as u64 + 1).read_to_end(&mut bytes).await.map_err(io_err)?;
    if bytes != old {
        return Err(FileErr::Other("File changed before the write. Write cancelled.".into()));
    }
    f.rewind().await.map_err(io_err)?;
    Ok(())
}

// Never reopen by path after verification. A racing rename leaves the editor's
// replacement untouched. Unix locks are advisory and SFTP has no compare-and-swap.
async fn overwrite(host: &Host, path: &str, old: &[u8], new: &[u8], started: &mut bool) -> Result<(), FileErr> {
    use tokio::io::AsyncWriteExt;
    match host {
        Host::Local => {
            let mut opts = tokio::fs::OpenOptions::new();
            opts.read(true).write(true);
            #[cfg(windows)]
            opts.share_mode(1); // FILE_SHARE_READ only
            #[cfg(unix)]
            opts.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
            let file = opts.open(path).await.map_err(io_err)?.into_std().await;
            if !file.metadata().map_err(io_err)?.is_file() {
                return Err(FileErr::Other("expected a regular file".into()));
            }
            #[cfg(unix)]
            file.try_lock().map_err(|e| FileErr::Other(e.to_string()))?;
            let mut f = tokio::fs::File::from_std(file);
            verify(&mut f, old).await?;
            f.set_len(0).await.map_err(io_err)?;
            *started = true;
            f.write_all(new).await.map_err(io_err)?;
            f.flush().await.map_err(io_err)?;
            if let Err(e) = f.sync_all().await {
                if e.kind() != std::io::ErrorKind::Unsupported {
                    return Err(io_err(e));
                }
            }
            Ok(())
        }
        Host::Ssh(ssh) => {
            use russh_sftp::protocol::{FileAttributes, OpenFlags};
            let s = super::sftp(ssh).await?;
            let mut f = s.open_with_flags(path, OpenFlags::READ | OpenFlags::WRITE).await.map_err(|e| sftp_err(ssh, e))?;
            verify(&mut f, old).await?;
            // A lost response can mean the server already truncated the file.
            *started = true;
            f.set_metadata(FileAttributes { size: Some(0), ..Default::default() })
                .await
                .map_err(|e| sftp_err(ssh, e))?;
            // SFTP pipelines writes by default. Wait for each packet so a lost
            // connection leaves a prefix, never later packets after a hole.
            let mut remaining = new;
            while !remaining.is_empty() {
                let count = f.write(remaining).await.map_err(io_err)?;
                if count == 0 {
                    return Err(FileErr::Other("SFTP write made no progress".into()));
                }
                f.flush().await.map_err(io_err)?;
                remaining = &remaining[count..];
            }
            f.close().await.map_err(io_err)
        }
    }
}

/// Converts a post-write `finish()` result into `Ok(None)` or a non-fatal warning
/// so the caller never reports `ok = false` after the target file was already written.
fn finalize_outcome(res: Result<(), String>) -> Result<Option<String>, String> {
    match res {
        Ok(()) => Ok(None),
        Err(e) => Ok(Some(format!("File written, but backup finalization failed. {e}"))),
    }
}

/// Replaces `path` after recording an encrypted backup. Returns `Ok(None)` on
/// full success, or `Ok(Some(warning))` if the file was written cleanly and
/// only backup finalization (`.pending` -> `.bak`) failed.
pub(super) async fn replace(host: &Host, path: &str, old: &[u8], new: &[u8], action: &str) -> Result<Option<String>, String> {
    if new.len() as u64 > FILE_MAX_BYTES {
        return Err("Change exceeds the recovery size limit.".into());
    }
    let path = match host {
        Host::Local => std::fs::canonicalize(path)
            .map_err(|e| e.to_string())?
            .into_os_string()
            .into_string()
            .map_err(|_| "Invalid local path")?,
        Host::Ssh(s) => super::sftp(s)
            .await
            .map_err(|e| describe(e, path, host, false))?
            .canonicalize(path)
            .await
            .map_err(|e| e.to_string())?,
    };
    super::check_local_access(host, &path)?;
    let (backup, len) = save(host, &path, old, new, action).map_err(|e| format!("Backup failed. Write cancelled. {e}"))?;
    let _in_flight = InFlightGuard::new(backup.file.clone());
    let mut started = false;
    if let Err(e) = overwrite(host, &path, old, new, &mut started).await {
        if started {
            let observed = read_bytes(host, &path).await.ok();
            interrupted(backup, old, new, observed.as_deref());
        } else {
            let _ = fs::remove_file(backup.file);
        }
        return Err(describe(e, &path, host, true));
    }
    finalize_outcome(finish(backup.file, Some(len)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ai::ToolCall, session::runtime};
    #[test]
    fn restore_is_reversible_and_preserves_later_edits() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let name = path.to_str().unwrap();
        let original = b"\xffsecret\r\n";
        fs::write(&path, original).unwrap();
        let call = ToolCall {
            id: "a".into(),
            name: "write_file".into(),
            args: serde_json::json!({"content":"new"}),
        };
        let backups = || {
            list()
                .unwrap()
                .0
                .into_iter()
                .filter(|b| b.path.ends_with(path.file_name().unwrap().to_str().unwrap()))
                .collect::<Vec<_>>()
        };
        runtime().block_on(async {
            let (ok, msg, _) = super::super::run(&call, &Host::Local, name).await;
            assert!(ok, "{msg}");
            let first = backups().pop().unwrap();
            assert!(first.original(b"ne").is_err());
            let sealed = fs::read_to_string(&first.file).unwrap();
            assert!(!sealed.contains("secret") && !sealed.contains(name));
            fs::write(&path, "manual edit").unwrap();
            assert!(first.restore(Host::Local).await.is_err());
            assert_eq!(fs::read(&path).unwrap(), b"manual edit");
            fs::write(&path, "new").unwrap();
            first.restore(Host::Local).await.unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            backups()
                .into_iter()
                .find(|b| b.action == "Restore")
                .unwrap()
                .restore(Host::Local)
                .await
                .unwrap();
            assert_eq!(fs::read(&path).unwrap(), b"new");
            fs::write(&first.file, "broken").unwrap();
            assert!(first.restore(Host::Local).await.is_err());
            assert_eq!(fs::read(&path).unwrap(), b"new");
            for b in backups() {
                fs::remove_file(b.file).unwrap();
            }
            fs::remove_file(first.file).unwrap();
        });
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn interrupted_writes_restore_only_the_partial_replacement() {
        for observed in [Some(&b"par"[..]), None] {
            let id = uuid::Uuid::new_v4().to_string();
            let path = std::env::temp_dir().join(&id);
            let name = path.to_str().unwrap();
            let (backup, _) = save(&Host::Local, name, b"original", b"partial", "Overwrite").unwrap();
            assert!(!files(false).unwrap().contains(&backup.file));
            fs::write(&path, b"par").unwrap();
            interrupted(backup, b"original", b"partial", observed);
            let saved = list().unwrap().0.into_iter().find(|b| b.path == name).unwrap();
            assert!(saved.original(b"manual").is_err());
            if observed.is_some() {
                assert!(saved.original(b"pa").is_err());
            } else {
                assert_eq!(saved.original(b"").unwrap(), b"original");
            }
            runtime().block_on(saved.restore(Host::Local)).unwrap();
            assert_eq!(fs::read(&path).unwrap(), b"original");
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn restore_rechecks_the_open_file_before_truncation() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::write(&path, b"editor save").unwrap();
        // The restore already read and authenticated the earlier contents.
        let result = runtime().block_on(replace(&Host::Local, path.to_str().unwrap(), b"earlier", b"original", "Restore"));
        assert!(result.unwrap_err().contains("File changed"));
        assert_eq!(fs::read(&path).unwrap(), b"editor save");
        fs::remove_file(path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn restore_does_not_truncate_a_file_with_an_active_writer() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::write(&path, b"earlier").unwrap();
        let editor = fs::OpenOptions::new().write(true).open(&path).unwrap();
        let result = runtime().block_on(replace(&Host::Local, path.to_str().unwrap(), b"earlier", b"original", "Restore"));
        assert!(result.is_err());
        drop(editor);
        assert_eq!(fs::read(&path).unwrap(), b"earlier");
        fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn named_pipes_are_rejected_without_opening_a_reader() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let name = path.to_str().unwrap();
        let c_path = std::ffi::CString::new(name).unwrap();
        // SAFETY: c_path is a valid null-terminated path for the call.
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        assert!(runtime().block_on(read_bytes(&Host::Local, name)).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn unreadable_original_cannot_be_overwritten() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::File::create(&path).unwrap().set_len(FILE_MAX_BYTES + 1).unwrap();
        let call = ToolCall {
            id: "b".into(),
            name: "write_file".into(),
            args: serde_json::json!({"content":"new"}),
        };
        assert!(!runtime().block_on(super::super::run(&call, &Host::Local, path.to_str().unwrap())).0);
        assert_eq!(fs::metadata(&path).unwrap().len(), FILE_MAX_BYTES + 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn finish_failure_returns_warning_instead_of_error() {
        assert_eq!(finalize_outcome(Ok(())), Ok(None));
        let warn = finalize_outcome(Err("rename denied".into())).unwrap().unwrap();
        assert!(warn.contains("File written") && warn.contains("rename denied"));
    }

    #[test]
    fn reconciles_orphaned_pending_files_safely() {
        let dir = std::env::temp_dir().join(format!("termai-reconcile-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let old_data = b"important original";
        let new_data = b"partial replacement";
        let body = vault::seal_for("agent-backup", &data_encoding::BASE64.encode(old_data)).unwrap();
        let make_pending = |name: &str| {
            let file = dir.join(name);
            let header = Backup {
                account: "Local".into(),
                fingerprint: None,
                path: "/tmp/example".into(),
                action: "Overwrite".into(),
                at: 1,
                expected: hash(new_data),
                body_hash: hash(body.as_bytes()),
                file: file.clone(),
            };
            write_record(&header, &body, Some(new_data)).unwrap();
            (file, header)
        };

        let (orphan_valid, mut orphan_header) = make_pending("0001-orphan.pending");
        let (inflight_valid, _) = make_pending("0002-inflight.pending");
        let orphan_corrupt = dir.join("0003-corrupt.pending");
        let fresh_corrupt = dir.join("0004-fresh.pending");
        let bak = dir.join("0005-old.bak");
        fs::write(&orphan_corrupt, b"not a valid backup").unwrap();
        fs::write(&fresh_corrupt, b"partial write in progress").unwrap();
        fs::write(&bak, b"existing bak").unwrap();

        let old_time = SystemTime::now() - Duration::from_secs(48 * 3600);
        for p in [&orphan_valid, &inflight_valid, &orphan_corrupt, &bak] {
            fs::File::options().write(true).open(p).unwrap().set_modified(old_time).unwrap();
        }
        let _in_flight = InFlightGuard::new(inflight_valid.clone());

        reconcile_orphaned_pending(&dir, PENDING_ORPHAN_AGE);

        let promoted = orphan_valid.with_extension("bak");
        assert!(!orphan_valid.exists(), "valid orphaned .pending should be renamed to .bak");
        assert!(promoted.exists(), "valid orphaned .pending must be promoted to .bak, not deleted");
        orphan_header.file = promoted;
        assert_eq!(orphan_header.original(b"partial").unwrap(), old_data, "promoted backup must retain partial-write recovery");
        assert!(inflight_valid.exists() && !inflight_valid.with_extension("bak").exists(), "in-flight .pending must not be touched");
        assert!(!orphan_corrupt.exists(), "corrupt aged .pending must be cleaned up");
        assert!(fresh_corrupt.exists(), "fresh .pending must not be touched");
        assert!(bak.exists(), ".bak files must never be removed by pending reconciliation");
        drop(_in_flight);
        let _ = fs::remove_dir_all(&dir);
    }
}
