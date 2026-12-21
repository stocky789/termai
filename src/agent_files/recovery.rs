//! Encrypted before-images. Only the UI can request a restore.
use super::{describe, io_err, read_bytes, sftp_err, FileErr, Host, FILE_MAX_BYTES};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Orphaned `.pending` files older than this are pruned during cleanup.
const PENDING_MAX_AGE: Duration = Duration::from_secs(24 * 3600);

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

pub(super) fn backups_dir() -> PathBuf {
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

/// Removes orphaned `.pending` files older than `max_age` so crash leftovers
/// do not accumulate indefinitely.
fn prune_stale_pending(dir: &Path, max_age: Duration) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "pending") {
            let expired = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age > max_age);
            if expired {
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
    if let Ok(paths) = files(false) {
        for p in paths.into_iter().skip(LIMIT) {
            let _ = fs::remove_file(p);
        }
    }
    prune_stale_pending(&directory(), PENDING_MAX_AGE);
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
    let (backup, len) = save(host, &path, old, new, action).map_err(|e| format!("Backup failed. Write cancelled. {e}"))?;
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
    fn prunes_only_stale_pending_files() {
        let dir = std::env::temp_dir().join(format!("termai-prune-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let stale = dir.join("old.pending");
        let fresh = dir.join("fresh.pending");
        let bak = dir.join("old.bak");
        fs::write(&stale, b"a").unwrap();
        fs::write(&fresh, b"b").unwrap();
        fs::write(&bak, b"c").unwrap();
        let old_time = SystemTime::now() - Duration::from_secs(48 * 3600);
        fs::File::options().write(true).open(&stale).unwrap().set_modified(old_time).unwrap();
        fs::File::options().write(true).open(&bak).unwrap().set_modified(old_time).unwrap();

        prune_stale_pending(&dir, PENDING_MAX_AGE);

        assert!(!stale.exists(), "stale .pending file must be pruned");
        assert!(fresh.exists(), "fresh .pending file must be kept");
        assert!(bak.exists(), ".bak files must never be pruned by pending cleanup");
        let _ = fs::remove_dir_all(&dir);
    }
}
