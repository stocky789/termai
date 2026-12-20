//! File tools for the built-in agent: read_file, edit_file and write_file.
//! SSH sessions reach files over SFTP (as the login user, on the session's own
//! connection); local sessions use the file system directly. The pure parts
//! (path resolution, numbering, exact-match edits, unified diffs) are tested below.

pub mod recovery;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;

use crate::ai::ToolCall;
use crate::session::SshHandle;

/// The most lines one read_file returns…
pub const READ_MAX_LINES: usize = 2000;
/// …and the most characters (about 12k tokens).
pub const READ_MAX_CHARS: usize = 50_000;
/// Longer lines are cut (minified files, logs with huge lines).
pub const LINE_MAX_CHARS: usize = 2000;
/// Files bigger than this are not read or edited through the file tools.
pub const FILE_MAX_BYTES: u64 = 10 * 1024 * 1024;
/// Unchanged lines shown around each change in a diff.
pub const DIFF_CONTEXT: usize = 3;
/// Diffs longer than this are cut for display.
pub const DIFF_MAX_LINES: usize = 400;

pub fn is_file_tool(name: &str) -> bool {
    matches!(name, "read_file" | "edit_file" | "write_file")
}

/// edit_file and write_file change things; read_file only reads.
pub fn changes_files(name: &str) -> bool {
    matches!(name, "edit_file" | "write_file")
}

/// Where the session's files live.
#[derive(Clone)]
pub enum Host {
    Local,
    Ssh(SshHandle),
}

// ---------- pure helpers ----------

/// Whether a path is absolute for the given system style.
fn is_absolute(p: &str, windows: bool) -> bool {
    if windows {
        let b = p.as_bytes();
        (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || p.starts_with("\\\\") || p.starts_with("//")
    } else {
        p.starts_with('/')
    }
}

fn join(base: &str, rel: &str, windows: bool) -> String {
    let sep = if windows && !base.contains('/') { '\\' } else { '/' };
    let rel = rel.strip_prefix("./").or_else(|| rel.strip_prefix(".\\")).unwrap_or(rel);
    if rel.is_empty() || rel == "." {
        return base.to_string();
    }
    let base = base.trim_end_matches(['/', '\\']);
    format!("{base}{sep}{rel}")
}

/// Resolves the path the model gave: `~` goes to the home folder, relative paths
/// go against the shell's current folder when it is known (else the home folder).
/// For SSH sessions the home folder may be unknown (`home` None): then `~/x` and
/// relative paths stay relative, which SFTP resolves against the login's home.
pub fn resolve_path(path: &str, cwd: Option<&str>, home: Option<&str>, windows: bool) -> String {
    let p = path.trim().trim_matches(|c| c == '"' || c == '\'');
    // A cwd that doesn't fit this system (e.g. a Windows path on an SSH session) is ignored.
    let cwd = cwd.filter(|c| is_absolute(c, windows));
    if p == "~" {
        return home.map(str::to_string).unwrap_or_default();
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| if windows { p.strip_prefix("~\\") } else { None }) {
        return match home {
            Some(h) => join(h, rest, windows),
            None => rest.to_string(),
        };
    }
    if is_absolute(p, windows) {
        return p.to_string();
    }
    match cwd.or(home) {
        Some(base) => join(base, p, windows),
        None => p.to_string(),
    }
}

/// The file's lines numbered like `cat -n`, from line `offset` (1-based), at most
/// `limit` lines (capped), with a note when more follows.
pub fn numbered(text: &str, offset: usize, limit: Option<usize>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    if total == 0 {
        return "(the file is empty)".into();
    }
    let start = offset.max(1);
    if start > total {
        return format!("(the file has only {total} lines)");
    }
    let want = limit.unwrap_or(READ_MAX_LINES).clamp(1, READ_MAX_LINES);
    let mut out = String::new();
    let mut end = start - 1;
    for (i, l) in lines.iter().enumerate().skip(start - 1).take(want) {
        let line = if l.chars().count() > LINE_MAX_CHARS {
            format!("{}… [line cut at {LINE_MAX_CHARS} characters]", l.chars().take(LINE_MAX_CHARS).collect::<String>())
        } else {
            l.to_string()
        };
        let row = format!("{:>6}\t{}\n", i + 1, line);
        if out.len() + row.len() > READ_MAX_CHARS && end >= start {
            break;
        }
        out.push_str(&row);
        end = i + 1;
    }
    if end < total {
        out.push_str(&format!("[Showed lines {start}–{end} of {total}. Call read_file with offset {} to read on.]", end + 1));
    }
    out
}

/// Replaces the one exact occurrence of `old` with `new`. Returns the new text and
/// the line the change starts on. A file with Windows line endings also matches
/// text written with plain newlines.
pub fn apply_edit(content: &str, old: &str, new: &str) -> Result<(String, usize), String> {
    if old.is_empty() {
        return Err("old_text is empty. Give the exact text to replace, or use write_file to write the whole file.".into());
    }
    let mut variants = vec![(old.to_string(), new.to_string())];
    if content.contains("\r\n") && !old.contains("\r\n") {
        variants.push((old.replace('\n', "\r\n"), new.replace("\r\n", "\n").replace('\n', "\r\n")));
    }
    for (o, n) in &variants {
        let count = content.matches(o.as_str()).count();
        if count > 1 {
            return Err(format!("old_text matches {count} places. Include more of the surrounding lines so it matches exactly one."));
        }
        if count == 1 {
            let at = content.find(o.as_str()).unwrap_or(0);
            let line = content[..at].matches('\n').count() + 1;
            return Ok((content.replacen(o.as_str(), n, 1), line));
        }
    }
    Err("old_text was not found. It must match the file exactly, including indentation and spaces; read the part again with read_file and copy it.".into())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Same,
    Del,
    Add,
}

/// Line operations turning `a` into `b` (common start and end first, then an LCS
/// on the middle; a very large middle counts as all removed and all added).
pub fn line_ops<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(Op, &'a str)> {
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let am = &a[pre..a.len() - suf];
    let bm = &b[pre..b.len() - suf];
    let mut ops: Vec<(Op, &str)> = a[..pre].iter().map(|l| (Op::Same, *l)).collect();
    let (n, m) = (am.len(), bm.len());
    if n * m <= 1_000_000 {
        // lcs[i][j] = LCS length of am[i..] and bm[j..].
        let w = m + 1;
        let mut lcs = vec![0u32; (n + 1) * w];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * w + j] = if am[i] == bm[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if am[i] == bm[j] {
                ops.push((Op::Same, am[i]));
                i += 1;
                j += 1;
            } else if lcs[(i + 1) * w + j] >= lcs[i * w + j + 1] {
                ops.push((Op::Del, am[i]));
                i += 1;
            } else {
                ops.push((Op::Add, bm[j]));
                j += 1;
            }
        }
        ops.extend(am[i..].iter().map(|l| (Op::Del, *l)));
        ops.extend(bm[j..].iter().map(|l| (Op::Add, *l)));
    } else {
        ops.extend(am.iter().map(|l| (Op::Del, *l)));
        ops.extend(bm.iter().map(|l| (Op::Add, *l)));
    }
    ops.extend(a[a.len() - suf..].iter().map(|l| (Op::Same, *l)));
    ops
}

/// A unified diff (hunks only, no file headers) with `context` unchanged lines
/// around each change. Empty when nothing changed. Lines start with "@@", " ",
/// "-" or "+".
pub fn unified_diff(old: &str, new: &str, context: usize) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let ops = line_ops(&a, &b);
    let changed: Vec<usize> = ops.iter().enumerate().filter(|(_, o)| o.0 != Op::Same).map(|(i, _)| i).collect();
    if changed.is_empty() {
        return String::new();
    }
    // Ranges of ops to show, merged when their context touches.
    let mut ranges: Vec<(usize, usize)> = vec![];
    for &c in &changed {
        let s = c.saturating_sub(context);
        let e = (c + context + 1).min(ops.len());
        match ranges.last_mut() {
            Some(r) if s <= r.1 => r.1 = r.1.max(e),
            _ => ranges.push((s, e)),
        }
    }
    // Line numbers (1-based) of each op in the old and new text.
    let mut pos = Vec::with_capacity(ops.len());
    let (mut oa, mut ob) = (1usize, 1usize);
    for (op, _) in &ops {
        pos.push((oa, ob));
        match op {
            Op::Same => {
                oa += 1;
                ob += 1;
            }
            Op::Del => oa += 1,
            Op::Add => ob += 1,
        }
    }
    let mut out = String::new();
    for (s, e) in ranges {
        let slice = &ops[s..e];
        let old_n = slice.iter().filter(|o| o.0 != Op::Add).count();
        let new_n = slice.iter().filter(|o| o.0 != Op::Del).count();
        let (os, ns) = pos[s];
        // Unified-diff convention: an empty side names the line before it.
        let os = if old_n == 0 { os - 1 } else { os };
        let ns = if new_n == 0 { ns - 1 } else { ns };
        out.push_str(&format!("@@ -{os},{old_n} +{ns},{new_n} @@\n"));
        for (op, l) in slice {
            let mark = match op {
                Op::Same => ' ',
                Op::Del => '-',
                Op::Add => '+',
            };
            out.push(mark);
            out.push_str(l);
            out.push('\n');
        }
    }
    cut_diff(&out)
}

fn cut_diff(d: &str) -> String {
    let n = d.lines().count();
    if n <= DIFF_MAX_LINES {
        return d.to_string();
    }
    let mut out: String = d.lines().take(DIFF_MAX_LINES).map(|l| format!("{l}\n")).collect();
    out.push_str(&format!("@@ … {} more diff lines not shown @@\n", n - DIFF_MAX_LINES));
    out
}

/// "+3 −1" for a diff.
pub fn diff_stat(diff: &str) -> (usize, usize) {
    let add = diff.lines().filter(|l| l.starts_with('+')).count();
    let del = diff.lines().filter(|l| l.starts_with('-')).count();
    (add, del)
}

/// Text written with plain newlines takes the file's Windows line endings.
fn match_line_endings(old: Option<&str>, new: &str) -> String {
    match old {
        Some(o) if o.contains("\r\n") && !new.contains("\r\n") => new.replace('\n', "\r\n"),
        _ => new.to_string(),
    }
}

fn looks_binary(b: &[u8]) -> bool {
    b.iter().take(8192).any(|&c| c == 0)
}

// ---------- file access ----------

#[derive(Debug)]
enum FileErr {
    NotFound,
    Denied,
    TooBig(u64),
    Other(String),
}

fn io_err(e: std::io::Error) -> FileErr {
    match e.kind() {
        std::io::ErrorKind::NotFound => FileErr::NotFound,
        std::io::ErrorKind::PermissionDenied => FileErr::Denied,
        _ => FileErr::Other(e.to_string()),
    }
}

fn sftp_err(e: russh_sftp::client::error::Error) -> FileErr {
    use russh_sftp::client::error::Error as E;
    use russh_sftp::protocol::StatusCode as C;
    match &e {
        E::Status(s) => match s.status_code {
            C::NoSuchFile => FileErr::NotFound,
            C::PermissionDenied => FileErr::Denied,
            _ => FileErr::Other(e.to_string()),
        },
        _ => {
            forget_sftp();
            FileErr::Other(e.to_string())
        }
    }
}

/// One SFTP session per SSH connection, opened on first use (keyed by the handle's address).
static SFTP: Mutex<Vec<(usize, std::sync::Weak<crate::session::Connected>, Arc<russh_sftp::client::SftpSession>)>> = Mutex::new(Vec::new());

fn forget_sftp() {
    if let Ok(mut l) = SFTP.lock() {
        l.clear();
    }
}

async fn sftp(ssh: &SshHandle) -> Result<Arc<russh_sftp::client::SftpSession>, FileErr> {
    let key = Arc::as_ptr(ssh) as usize;
    if let Ok(mut l) = SFTP.lock() {
        l.retain(|(_, w, _)| w.strong_count() > 0);
        if let Some((_, _, s)) = l.iter().find(|(k, w, _)| *k == key && w.upgrade().is_some_and(|h| Arc::ptr_eq(&h, ssh))) {
            return Ok(s.clone());
        }
    }
    let open = async {
        let ch = ssh.channel_open_session().await.map_err(|e| e.to_string())?;
        ch.request_subsystem(true, "sftp").await.map_err(|e| e.to_string())?;
        russh_sftp::client::SftpSession::new(ch.into_stream()).await.map_err(|e| e.to_string())
    };
    let s = Arc::new(open.await.map_err(|e| FileErr::Other(format!("could not open SFTP on this connection: {e}")))?);
    if let Ok(mut l) = SFTP.lock() {
        l.push((key, Arc::downgrade(ssh), s.clone()));
    }
    Ok(s)
}

/// Makes a relative SSH path absolute (SFTP resolves it against the login's home).
async fn absolute(host: &Host, path: &str) -> String {
    match host {
        Host::Ssh(ssh) if !path.starts_with('/') => match sftp(ssh).await {
            Ok(s) => match s.canonicalize(".").await {
                Ok(home) => join(&home, path, false),
                Err(_) => path.to_string(),
            },
            Err(_) => path.to_string(),
        },
        _ => path.to_string(),
    }
}

async fn read_bytes(host: &Host, path: &str) -> Result<Vec<u8>, FileErr> {
    match host {
        Host::Local => {
            let md = tokio::fs::metadata(path).await.map_err(io_err)?;
            if !md.is_file() {
                return Err(FileErr::Other("expected a regular file".into()));
            }
            if md.len() > FILE_MAX_BYTES {
                return Err(FileErr::TooBig(md.len()));
            }
            let mut opts = tokio::fs::OpenOptions::new();
            opts.read(true);
            // A FIFO could replace the file between stat and open.
            #[cfg(unix)]
            opts.custom_flags(libc::O_NONBLOCK);
            let f = opts.open(path).await.map_err(io_err)?;
            if !f.metadata().await.map_err(io_err)?.is_file() {
                return Err(FileErr::Other("expected a regular file".into()));
            }
            use tokio::io::AsyncReadExt;
            let mut bytes = Vec::new();
            f.take(FILE_MAX_BYTES + 1).read_to_end(&mut bytes).await.map_err(io_err)?;
            if bytes.len() as u64 > FILE_MAX_BYTES {
                return Err(FileErr::TooBig(bytes.len() as u64));
            }
            Ok(bytes)
        }
        Host::Ssh(ssh) => {
            let s = sftp(ssh).await?;
            let md = s.metadata(path).await.map_err(sftp_err)?;
            if md.permissions.is_some() && !md.is_regular() {
                return Err(FileErr::Other("expected a regular file".into()));
            }
            if md.len() > FILE_MAX_BYTES {
                return Err(FileErr::TooBig(md.len()));
            }
            s.read(path).await.map_err(sftp_err)
        }
    }
}

/// Exclusive creation prevents a racing save from being overwritten without a backup.
async fn create_bytes(host: &Host, path: &str, data: &[u8]) -> Result<(), FileErr> {
    match host {
        Host::Local => {
            if let Some(dir) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
                tokio::fs::create_dir_all(dir).await.map_err(io_err)?;
            }
            use tokio::io::AsyncWriteExt;
            let mut f = tokio::fs::OpenOptions::new().write(true).create_new(true).open(path).await.map_err(io_err)?;
            f.write_all(data).await.map_err(io_err)?;
            f.flush().await.map_err(io_err)
        }
        Host::Ssh(ssh) => {
            use russh_sftp::protocol::OpenFlags;
            use tokio::io::AsyncWriteExt;
            let s = sftp(ssh).await?;
            let flags = OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::EXCLUDE;
            let mut f = match s.open_with_flags(path, flags).await {
                Ok(f) => f,
                Err(e) => match sftp_err(e) {
                    FileErr::NotFound => {
                        // Create the missing folders, then try again.
                        make_folders(&s, path).await?;
                        s.open_with_flags(path, flags).await.map_err(sftp_err)?
                    }
                    other => return Err(other),
                },
            };
            f.write_all(data).await.map_err(io_err)?;
            f.close().await.map_err(io_err)
        }
    }
}

fn describe(e: FileErr, path: &str, host: &Host, writing: bool) -> String {
    let ssh = matches!(host, Host::Ssh(_));
    match e {
        FileErr::NotFound => format!("{path} does not exist."),
        FileErr::TooBig(n) => format!("{path} is {:.1} MB, too big for the file tools. Use run_command (grep, head, tail, sed -n) instead.", n as f64 / 1_048_576.0),
        FileErr::Denied if writing && ssh => format!(
            "Permission denied: the SSH login can't write {path}. If it needs root, change it with run_command and sudo instead (for example `sudo sed -i …`, or write a copy to /tmp with write_file and `sudo cp` it into place, keeping owner and mode with `sudo install -m`)."
        ),
        FileErr::Denied if ssh => format!("Permission denied: the SSH login can't read {path}. If it needs root, read it with run_command and sudo (e.g. `sudo cat`)."),
        FileErr::Denied => format!("Permission denied for {path}. It may need an elevated shell; use run_command instead."),
        FileErr::Other(m) => format!("Could not {} {path}: {m}", if writing { "write" } else { "read" }),
    }
}

/// What a finished file step reports.
pub struct Done {
    pub sid: u64,
    pub call_id: String,
    pub ok: bool,
    /// What goes back to the model.
    pub result: String,
    /// What the step row shows when opened (numbered text, or a diff).
    pub output: String,
    pub secs: f64,
}

static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());

/// Finished file steps of one session.
pub fn take_done(sid: u64) -> Vec<Done> {
    let Ok(mut l) = DONE.lock() else { return vec![] };
    let (mine, rest): (Vec<Done>, Vec<Done>) = std::mem::take(&mut *l).into_iter().partition(|d| d.sid == sid);
    *l = rest;
    mine
}

/// Reports a file step as failed without running it.
pub fn fail(sid: u64, call_id: &str, why: &str) {
    if let Ok(mut l) = DONE.lock() {
        l.push(Done { sid, call_id: call_id.to_string(), ok: false, result: why.to_string(), output: String::new(), secs: 0.0 });
    }
}

/// Runs a file tool in the background; the result is picked up with take_done.
pub fn start(sid: u64, call: ToolCall, host: Host, path: String, ctx: egui::Context) {
    crate::session::runtime().spawn(async move {
        let t = Instant::now();
        let (ok, result, output) = run(&call, &host, &path).await;
        if let Ok(mut l) = DONE.lock() {
            l.push(Done { sid, call_id: call.id.clone(), ok, result, output, secs: t.elapsed().as_secs_f64() });
        }
        ctx.request_repaint();
    });
}

/// ACP fs/write_text_file supplies exact contents, including line endings.
pub async fn write_text(host: &Host, path: &str, content: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("No path was given.".into());
    }
    let _guard = recovery::writes(host).lock().await;
    let path = absolute(host, path).await;
    let data = content.as_bytes();
    match read_bytes(host, &path).await {
        Ok(old) if old == data => Ok(()),
        Ok(old) => recovery::replace(host, &path, &old, data, "Overwrite").await,
        Err(FileErr::NotFound) => create_bytes(host, &path, data).await.map_err(|e| describe(e, &path, host, true)),
        Err(e) => Err(format!("Cannot back up {path} ({e:?}). Write cancelled.")),
    }
}

/// Runs one file tool now: (ok, text for the model, numbered text or diff for display).
/// Also used for the same tools offered to ACP agents (acp.rs, `mcp__termai__*`).
pub async fn run(call: &ToolCall, host: &Host, path: &str) -> (bool, String, String) {
    if path.trim().is_empty() {
        return (false, "No path was given.".into(), String::new());
    }
    let _guard = if changes_files(&call.name) { Some(recovery::writes(host).lock().await) } else { None };
    let path = absolute(host, path).await;
    let path = path.as_str();
    match call.name.as_str() {
        "read_file" => match read_bytes(host, path).await {
            Ok(b) if looks_binary(&b) => (false, format!("{path} looks like a binary file ({} bytes); it was not shown.", b.len()), String::new()),
            Ok(b) => {
                let text = String::from_utf8_lossy(&b);
                let offset = call.num("offset").map(|n| n.max(1.0) as usize).unwrap_or(1);
                let limit = call.num("limit").map(|n| n.max(1.0) as usize);
                let body = numbered(&text, offset, limit);
                let total = text.lines().count();
                (true, format!("{path} ({total} lines)\n{body}"), body)
            }
            Err(e) => (false, describe(e, path, host, false), String::new()),
        },
        "edit_file" => {
            let old_text = call.str("old_text");
            let new_text = call.str("new_text");
            let bytes = match read_bytes(host, path).await {
                Ok(b) => b,
                Err(e) => return (false, describe(e, path, host, false), String::new()),
            };
            let Ok(content) = String::from_utf8(bytes) else {
                return (false, format!("{path} is not UTF-8 text, so it was not edited (that could corrupt it). Use run_command instead."), String::new());
            };
            let (updated, line) = match apply_edit(&content, &old_text, &new_text) {
                Ok(x) => x,
                Err(m) => return (false, format!("{path} was not changed: {m}"), String::new()),
            };
            if updated == content {
                return (true, format!("{path} already had that text; nothing changed."), String::new());
            }
            if let Err(e) = recovery::replace(host, path, content.as_bytes(), updated.as_bytes(), "Edit").await {
                return (false, e, String::new());
            }
            let diff = unified_diff(&content, &updated, DIFF_CONTEXT);
            let (add, del) = diff_stat(&diff);
            (true, format!("Edited {path} at line {line} (+{add} −{del} lines)."), diff)
        }
        "write_file" => {
            if call.args["content"].is_null() {
                return (false, "No content was given.".into(), String::new());
            }
            let content = call.str("content");
            let old = match read_bytes(host, path).await {
                Ok(b) => Some(b),
                Err(FileErr::NotFound) => None,
                Err(e) => return (false, format!("Cannot back up {path} ({e:?}). Write cancelled."), String::new()),
            };
            let text = old.as_deref().map(String::from_utf8_lossy);
            let content = match_line_endings(text.as_deref(), &content);
            if let Some(bytes) = &old {
                if bytes == content.as_bytes() {
                    return (true, format!("{path} already had that content."), String::new());
                }
                if let Err(e) = recovery::replace(host, path, bytes, content.as_bytes(), "Overwrite").await {
                    return (false, e, String::new());
                }
            } else if let Err(e) = create_bytes(host, path, content.as_bytes()).await {
                return (false, describe(e, path, host, true), String::new());
            }
            let diff = unified_diff(text.as_deref().unwrap_or(""), &content, DIFF_CONTEXT);
            let lines = content.lines().count();
            let what = if old.is_some() { "Replaced" } else { "Created" };
            (true, format!("{what} {path} ({lines} lines, {} bytes).", content.len()), diff)
        }
        other => (false, format!("{other} is not a file tool."), String::new()),
    }
}

// ---------- copying between hosts (crosstalk.rs) ----------

/// The biggest file copy_between_threads moves (it streams, so memory is no limit).
pub const COPY_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn file_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
}

/// (is a folder, size, Unix mode) of `path`, None when nothing is there.
async fn stat(host: &Host, path: &str) -> Result<Option<(bool, u64, Option<u32>)>, FileErr> {
    match host {
        Host::Local => match tokio::fs::metadata(path).await {
            Ok(md) => {
                #[cfg(unix)]
                let mode = Some(std::os::unix::fs::PermissionsExt::mode(&md.permissions()) & 0o7777);
                #[cfg(not(unix))]
                let mode = None;
                Ok(Some((md.is_dir(), md.len(), mode)))
            }
            Err(e) => match io_err(e) {
                FileErr::NotFound => Ok(None),
                other => Err(other),
            },
        },
        Host::Ssh(ssh) => {
            let s = sftp(ssh).await?;
            match s.metadata(path).await {
                Ok(md) => Ok(Some((md.is_dir(), md.len(), md.permissions.map(|p| p & 0o7777)))),
                Err(e) => match sftp_err(e) {
                    FileErr::NotFound => Ok(None),
                    other => Err(other),
                },
            }
        }
    }
}

/// Copies one file from `from` on `src` to `to` on `dst` (either may be this computer
/// or an SSH host), streamed through TermAI. A `to` that is a folder (or ends with a
/// slash) takes the file under its own name; missing folders are made; the Unix mode
/// is kept where both sides have one. Returns (bytes, where it was written).
pub async fn copy(src: &Host, from: &str, dst: &Host, to: &str) -> Result<(u64, String), String> {
    use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
    if from.trim().is_empty() || to.trim().is_empty() {
        return Err("Both paths are needed.".into());
    }
    let from = absolute(src, from).await;
    let mut to = absolute(dst, to).await;
    let (size, mode) = match stat(src, &from).await {
        Ok(Some((true, _, _))) => return Err(format!("{from} is a folder. Pack it first (tar czf) and copy the archive.")),
        Ok(Some((false, n, _))) if n > COPY_MAX_BYTES => return Err(format!("{from} is {:.1} GB, too big to copy through TermAI. Use scp or rsync between the hosts.", n as f64 / 1_073_741_824.0)),
        Ok(Some((false, n, mode))) => (n, mode),
        Ok(None) => return Err(format!("{from} does not exist.")),
        Err(e) => return Err(describe(e, &from, src, false)),
    };
    let into_folder = to.ends_with('/') || to.ends_with('\\') || matches!(stat(dst, &to).await, Ok(Some((true, _, _))));
    if into_folder {
        let windows = matches!(dst, Host::Local) && cfg!(windows);
        to = join(&to, file_name(&from), windows);
    }
    let mut reader: Box<dyn AsyncRead + Unpin + Send> = match src {
        Host::Local => Box::new(tokio::fs::File::open(&from).await.map_err(|e| describe(io_err(e), &from, src, false))?),
        Host::Ssh(ssh) => {
            let s = sftp(ssh).await.map_err(|e| describe(e, &from, src, false))?;
            Box::new(s.open(from.as_str()).await.map_err(|e| describe(sftp_err(e), &from, src, false))?)
        }
    };
    let mut writer: Box<dyn AsyncWrite + Unpin + Send> = match dst {
        Host::Local => {
            if let Some(dir) = std::path::Path::new(&to).parent().filter(|d| !d.as_os_str().is_empty()) {
                tokio::fs::create_dir_all(dir).await.map_err(|e| describe(io_err(e), &to, dst, true))?;
            }
            Box::new(tokio::fs::File::create(&to).await.map_err(|e| describe(io_err(e), &to, dst, true))?)
        }
        Host::Ssh(ssh) => {
            use russh_sftp::protocol::OpenFlags;
            let s = sftp(ssh).await.map_err(|e| describe(e, &to, dst, true))?;
            let flags = OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::TRUNCATE;
            let f = match s.open_with_flags(to.as_str(), flags).await {
                Ok(f) => f,
                Err(e) => match sftp_err(e) {
                    FileErr::NotFound => {
                        make_folders(&s, &to).await.map_err(|e| describe(e, &to, dst, true))?;
                        s.open_with_flags(to.as_str(), flags).await.map_err(|e| describe(sftp_err(e), &to, dst, true))?
                    }
                    other => return Err(describe(other, &to, dst, true)),
                },
            };
            Box::new(f)
        }
    };
    let mut reader = tokio::io::BufReader::with_capacity(256 * 1024, &mut reader);
    let n = tokio::io::copy_buf(&mut reader, &mut writer).await.map_err(|e| format!("The copy stopped after it began ({e}); {to} may be incomplete."))?;
    writer.shutdown().await.map_err(|e| format!("Could not finish writing {to}: {e}"))?;
    drop(writer);
    if n != size {
        return Err(format!("Only {n} of {size} bytes arrived; {to} is incomplete (did the file change while it was copied?)."));
    }
    // The mode comes along (a script stays executable); not worth failing the copy for.
    if let Some(mode) = mode {
        match dst {
            Host::Ssh(ssh) => {
                if let Ok(s) = sftp(ssh).await {
                    let mut a = russh_sftp::protocol::FileAttributes::empty();
                    a.permissions = Some(mode);
                    let _ = s.set_metadata(to.as_str(), a).await;
                }
            }
            Host::Local => {
                #[cfg(unix)]
                let _ = tokio::fs::set_permissions(&to, std::os::unix::fs::PermissionsExt::from_mode(mode)).await;
            }
        }
    }
    Ok((n, to))
}

/// Makes the folders above `path` that are missing.
async fn make_folders(s: &russh_sftp::client::SftpSession, path: &str) -> Result<(), FileErr> {
    let mut dir = String::new();
    let parts: Vec<&str> = path.split('/').collect();
    for p in &parts[..parts.len().saturating_sub(1)] {
        if p.is_empty() {
            dir.push('/');
            continue;
        }
        if !dir.is_empty() && !dir.ends_with('/') {
            dir.push('/');
        }
        dir.push_str(p);
        if !s.try_exists(dir.as_str()).await.unwrap_or(false) {
            s.create_dir(dir.as_str()).await.map_err(sftp_err)?;
        }
    }
    Ok(())
}

// ---------- previews for the approval card ----------

/// What an edit or write will change, worked out before the person presses Run.
pub struct Preview {
    pub diff: String,
    /// A warning, e.g. that old_text isn't in the file, or that it is a new file.
    pub note: Option<String>,
}

static PREVIEWS: Mutex<Vec<(String, Arc<Preview>)>> = Mutex::new(Vec::new());

/// The preview for a step, once it is ready.
pub fn preview(call_id: &str) -> Option<Arc<Preview>> {
    PREVIEWS.lock().ok()?.iter().find(|(id, _)| id == call_id).map(|(_, p)| p.clone())
}

/// The diff of just the edit's own text, for while the file is being read (or when it can't be).
pub fn fragment_diff(call: &ToolCall) -> String {
    match call.name.as_str() {
        "edit_file" => unified_diff(&call.str("old_text"), &call.str("new_text"), DIFF_CONTEXT),
        "write_file" => unified_diff("", &call.str("content"), DIFF_CONTEXT),
        _ => String::new(),
    }
}

/// Reads the current file in the background and works out the real diff.
pub fn request_preview(call: ToolCall, host: Host, path: String, ctx: egui::Context) {
    if !changes_files(&call.name) {
        return;
    }
    crate::session::runtime().spawn(async move {
        let path = absolute(&host, &path).await;
        let current = read_bytes(&host, &path).await;
        let p = match (call.name.as_str(), current) {
            ("edit_file", Ok(b)) => {
                let content = String::from_utf8_lossy(&b).to_string();
                match apply_edit(&content, &call.str("old_text"), &call.str("new_text")) {
                    Ok((updated, _)) => Preview { diff: unified_diff(&content, &updated, DIFF_CONTEXT), note: None },
                    Err(m) => Preview { diff: fragment_diff(&call), note: Some(format!("This edit won't apply: {m}")) },
                }
            }
            ("write_file", Ok(b)) => {
                let old = String::from_utf8_lossy(&b).to_string();
                let new = match_line_endings(Some(&old), &call.str("content"));
                let diff = unified_diff(&old, &new, DIFF_CONTEXT);
                let note = diff.is_empty().then(|| "Same as the current file.".to_string());
                Preview { diff, note }
            }
            ("write_file", Err(FileErr::NotFound)) => Preview { diff: fragment_diff(&call), note: Some(format!("New file: {path}")) },
            (_, Err(e)) => Preview { diff: fragment_diff(&call), note: Some(describe(e, &path, &host, false)) },
            _ => return,
        };
        if let Ok(mut l) = PREVIEWS.lock() {
            l.push((call.id.clone(), Arc::new(p)));
            let n = l.len();
            if n > 64 {
                l.drain(..n - 64);
            }
        }
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_streams_a_file_and_names_it_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("termai-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in")).unwrap();
        // Bigger than one buffer, and not text.
        let data: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
        let src = dir.join("in").join("build.bin");
        std::fs::write(&src, &data).unwrap();
        let p = |x: &std::path::Path| x.to_string_lossy().to_string();
        let rt = crate::session::runtime();
        // To a file path, in a folder that isn't there yet.
        let to = dir.join("out").join("deep").join("copy.bin");
        let (n, at) = rt.block_on(copy(&Host::Local, &p(&src), &Host::Local, &p(&to))).unwrap();
        assert_eq!(n, data.len() as u64);
        assert_eq!(std::fs::read(&at).unwrap(), data);
        // To a folder: it keeps its name.
        let (_, at) = rt.block_on(copy(&Host::Local, &p(&src), &Host::Local, &p(&dir.join("out")))).unwrap();
        assert!(at.ends_with("build.bin"), "{at}");
        assert_eq!(std::fs::read(&at).unwrap(), data);
        // A folder or a missing file is refused with words the agent can act on.
        assert!(rt.block_on(copy(&Host::Local, &p(&dir.join("in")), &Host::Local, &p(&to))).unwrap_err().contains("folder"));
        assert!(rt.block_on(copy(&Host::Local, &p(&dir.join("nope")), &Host::Local, &p(&to))).unwrap_err().contains("does not exist"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn paths_resolve_against_the_shell_folder() {
        assert_eq!(resolve_path("app.conf", Some("/etc/nginx"), None, false), "/etc/nginx/app.conf");
        assert_eq!(resolve_path("./sites/a", Some("/etc/nginx/"), None, false), "/etc/nginx/sites/a");
        assert_eq!(resolve_path("/etc/hosts", Some("/home/me"), None, false), "/etc/hosts");
        assert_eq!(resolve_path("~/.bashrc", Some("/srv"), Some("/home/me"), false), "/home/me/.bashrc");
        // SSH with the home folder unknown: stays relative (SFTP starts in home).
        assert_eq!(resolve_path("~/.bashrc", None, None, false), ".bashrc");
        assert_eq!(resolve_path("notes.txt", None, None, false), "notes.txt");
        // A Windows cwd on an SSH session is ignored.
        assert_eq!(resolve_path("x", Some("C:/Users/me"), None, false), "x");
        // Windows.
        assert_eq!(resolve_path("a.txt", Some("C:/Users/me"), None, true), "C:/Users/me/a.txt");
        assert_eq!(resolve_path("a.txt", None, Some("C:\\Users\\me"), true), "C:\\Users\\me\\a.txt");
        assert_eq!(resolve_path("D:\\x\\y.txt", Some("C:/Users/me"), None, true), "D:\\x\\y.txt");
        assert_eq!(resolve_path("\"/etc/hosts\"", None, None, false), "/etc/hosts");
    }

    #[test]
    fn numbering_and_caps() {
        let t = "a\nb\nc\n";
        assert_eq!(numbered(t, 1, None), "     1\ta\n     2\tb\n     3\tc\n");
        let two = numbered(t, 2, Some(1));
        assert!(two.starts_with("     2\tb\n") && two.contains("offset 3"), "{two}");
        assert_eq!(numbered("", 1, None), "(the file is empty)");
        assert!(numbered(t, 9, None).contains("only 3 lines"));
        let big: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        let r = numbered(&big, 1, None);
        assert_eq!(r.lines().filter(|l| l.contains('\t')).count(), READ_MAX_LINES);
        assert!(r.contains("of 5000") && r.contains("offset 2001"));
        let wide: String = (0..100).map(|_| format!("{}\n", "x".repeat(1500))).collect();
        assert!(numbered(&wide, 1, None).len() <= READ_MAX_CHARS + 200);
    }

    #[test]
    fn edits_need_one_exact_match() {
        let f = "listen 80;\nserver_name a;\nlisten 80;\n";
        assert!(apply_edit(f, "listen 80;", "listen 8080;").unwrap_err().contains("2 places"));
        let (out, line) = apply_edit(f, "server_name a;", "server_name b;").unwrap();
        assert_eq!(out, "listen 80;\nserver_name b;\nlisten 80;\n");
        assert_eq!(line, 2);
        assert!(apply_edit(f, "server_name c;", "x").unwrap_err().contains("not found"));
        assert!(apply_edit(f, "", "x").is_err());
        // Windows line endings match text written with \n, and keep \r\n.
        let w = "a = 1\r\nb = 2\r\n";
        let (out, line) = apply_edit(w, "a = 1\nb = 2", "a = 1\nb = 3").unwrap();
        assert_eq!(out, "a = 1\r\nb = 3\r\n");
        assert_eq!(line, 1);
    }

    #[test]
    fn diffs_are_unified_hunks() {
        let old: String = (1..=20).map(|i| format!("l{i}\n")).collect();
        let new = old.replace("l10\n", "l10 changed\n").replace("l11\n", "");
        let d = unified_diff(&old, &new, 3);
        assert_eq!(d, "@@ -7,8 +7,7 @@\n l7\n l8\n l9\n-l10\n-l11\n+l10 changed\n l12\n l13\n l14\n");
        assert_eq!(diff_stat(&d), (1, 2));
        assert_eq!(unified_diff("same\n", "same\n", 3), "");
        // New file: everything added; deleting everything.
        assert_eq!(unified_diff("", "a\nb\n", 3), "@@ -0,0 +1,2 @@\n+a\n+b\n");
        assert_eq!(unified_diff("a\n", "", 3), "@@ -1,1 +0,0 @@\n-a\n");
        // Two far-apart changes make two hunks.
        let new2 = old.replace("l2\n", "L2\n").replace("l19\n", "L19\n");
        assert_eq!(unified_diff(&old, &new2, 1).matches("@@ -").count(), 2);
        // Very long diffs are cut.
        let big: String = (0..1000).map(|i| format!("{i}\n")).collect();
        let d = unified_diff("", &big, 3);
        assert!(d.lines().count() <= DIFF_MAX_LINES + 1 && d.contains("more diff lines"));
    }

    #[test]
    fn writes_keep_windows_line_endings() {
        assert_eq!(match_line_endings(Some("a\r\nb\r\n"), "x\ny\n"), "x\r\ny\r\n");
        assert_eq!(match_line_endings(Some("a\nb\n"), "x\ny\n"), "x\ny\n");
        assert_eq!(match_line_endings(None, "x\n"), "x\n");
    }

    /// The local back end end-to-end: write, read, edit, errors.
    #[test]
    fn local_file_tools_round_trip() {
        let dir = std::env::temp_dir().join(format!("termai-files-{}", std::process::id()));
        let path = dir.join("sub").join("conf.txt").to_string_lossy().to_string();
        let call = |name: &str, args: serde_json::Value| ToolCall { id: "t".into(), name: name.into(), args };
        let rt = crate::session::runtime();
        let (ok, r, _) = rt.block_on(run(&call("write_file", serde_json::json!({"path": path, "content": "port = 80\nhost = a\n"})), &Host::Local, &path));
        assert!(ok && r.starts_with("Created"), "{r}");
        let (ok, r, _) = rt.block_on(run(&call("read_file", serde_json::json!({"path": path})), &Host::Local, &path));
        assert!(ok && r.contains("(2 lines)") && r.contains("     1\tport = 80"), "{r}");
        let (ok, r, diff) = rt.block_on(run(&call("edit_file", serde_json::json!({"path": path, "old_text": "port = 80", "new_text": "port = 8080"})), &Host::Local, &path));
        assert!(ok && r.contains("line 1"), "{r}");
        assert!(diff.contains("-port = 80\n+port = 8080"), "{diff}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "port = 8080\nhost = a\n");
        let (ok, r, _) = rt.block_on(run(&call("edit_file", serde_json::json!({"path": path, "old_text": "nope", "new_text": "x"})), &Host::Local, &path));
        assert!(!ok && r.contains("not found"), "{r}");
        let missing = dir.join("missing.txt").to_string_lossy().to_string();
        let (ok, r, _) = rt.block_on(run(&call("read_file", serde_json::json!({"path": missing})), &Host::Local, &missing));
        assert!(!ok && r.contains("does not exist"), "{r}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
