//! File tools for the built-in agent: read_file, edit_file and write_file.
//! SSH sessions reach files over SFTP (as the login user, on the session's own
//! connection); local sessions use the file system directly. The pure parts
//! (path resolution, numbering, exact-match edits, unified diffs) are tested below.

pub mod recovery;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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

/// Maximum half-edit-distance searched by linear-space Myers (`D <= 2 * MYERS_MAX_HALF_D`).
const MYERS_MAX_HALF_D: usize = 4096;

enum MidSplit {
    /// Forward pass found overlap: `(prev_x, prev_y)` -> 1 edit -> `(x_start, y_start)` -> snake -> `(x, y)`.
    Fwd { prev_x: usize, prev_y: usize, x_start: usize, y_start: usize, x: usize, y: usize },
    /// Reverse pass found overlap: `(u, v)` -> snake -> `(x_s, y_s)` -> 1 edit -> `(p_x, p_y)`.
    Rev { u: usize, v: usize, x_s: usize, y_s: usize, p_x: usize, p_y: usize },
}

fn find_middle_snake(a: &[u32], b: &[u32], vf: &mut Vec<isize>, vb: &mut Vec<isize>) -> Option<MidSplit> {
    let n = a.len() as isize;
    let m = b.len() as isize;
    let delta = n - m;
    let odd = (delta & 1) != 0;
    let limit = (a.len() + b.len()).div_ceil(2).min(MYERS_MAX_HALF_D) as isize;
    let needed = (2 * limit + 3) as usize;
    if vf.len() < needed {
        vf.resize(needed, -1);
    }
    if vb.len() < needed {
        vb.resize(needed, -1);
    }
    let off = limit + 1;
    vf[..needed].fill(-1);
    vb[..needed].fill(-1);

    for d in 0..=limit {
        // Forward pass
        let mut k = -d;
        while k <= d {
            let (prev_x, prev_y, x_start, y_start) = if d == 0 {
                (0, 0, 0, 0)
            } else {
                let down = if k < d - 1 {
                    let px = vf[(off + k + 1) as usize];
                    if px >= 0 {
                        let py = px - (k + 1);
                        if py < m { Some((px, py, px, py + 1)) } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                let right = if k > -(d - 1) {
                    let px = vf[(off + k - 1) as usize];
                    if px >= 0 && px < n {
                        let py = px - (k - 1);
                        if py <= m { Some((px, py, px + 1, py)) } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                match (down, right) {
                    (Some(dn), Some(rt)) => {
                        if rt.2 >= dn.2 { rt } else { dn }
                    }
                    (Some(dn), None) => dn,
                    (None, Some(rt)) => rt,
                    (None, None) => {
                        vf[(off + k) as usize] = -1;
                        k += 2;
                        continue;
                    }
                }
            };
            let mut x = x_start;
            let mut y = y_start;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            vf[(off + k) as usize] = x;
            if odd && d > 0 {
                let rk = delta - k;
                if (-(d - 1)..=d - 1).contains(&rk) {
                    let rx = vb[(off + rk) as usize];
                    if rx >= 0 && x + rx >= n {
                        return Some(MidSplit::Fwd {
                            prev_x: prev_x as usize,
                            prev_y: prev_y as usize,
                            x_start: x_start as usize,
                            y_start: y_start as usize,
                            x: x as usize,
                            y: y as usize,
                        });
                    }
                }
            }
            k += 2;
        }

        // Reverse pass
        let mut rk = -d;
        while rk <= d {
            let (prev_rx, prev_ry, rx_start, ry_start) = if d == 0 {
                (0, 0, 0, 0)
            } else {
                let up = if rk < d - 1 {
                    let prx = vb[(off + rk + 1) as usize];
                    if prx >= 0 {
                        let pry = prx - (rk + 1);
                        if pry < m { Some((prx, pry, prx, pry + 1)) } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                let left = if rk > -(d - 1) {
                    let prx = vb[(off + rk - 1) as usize];
                    if prx >= 0 && prx < n {
                        let pry = prx - (rk - 1);
                        if pry <= m { Some((prx, pry, prx + 1, pry)) } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                match (up, left) {
                    (Some(u), Some(l)) => {
                        if l.2 >= u.2 { l } else { u }
                    }
                    (Some(u), None) => u,
                    (None, Some(l)) => l,
                    (None, None) => {
                        vb[(off + rk) as usize] = -1;
                        rk += 2;
                        continue;
                    }
                }
            };
            let mut rx = rx_start;
            let mut ry = ry_start;
            while rx < n && ry < m && a[(n - 1 - rx) as usize] == b[(m - 1 - ry) as usize] {
                rx += 1;
                ry += 1;
            }
            vb[(off + rk) as usize] = rx;
            if !odd && d > 0 {
                let k = delta - rk;
                if (-d..=d).contains(&k) {
                    let fx = vf[(off + k) as usize];
                    if fx >= 0 && fx + rx >= n {
                        return Some(MidSplit::Rev {
                            u: (n - rx) as usize,
                            v: (m - ry) as usize,
                            x_s: (n - rx_start) as usize,
                            y_s: (m - ry_start) as usize,
                            p_x: (n - prev_rx) as usize,
                            p_y: (m - prev_ry) as usize,
                        });
                    }
                }
            }
            rk += 2;
        }
    }
    None
}

fn myers_rec<'a>(
    a_id: &[u32],
    b_id: &[u32],
    a_str: &[&'a str],
    b_str: &[&'a str],
    out: &mut Vec<(Op, &'a str)>,
    vf: &mut Vec<isize>,
    vb: &mut Vec<isize>,
) {
    let mut pre = 0;
    while pre < a_id.len() && pre < b_id.len() && a_id[pre] == b_id[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a_id.len() - pre && suf < b_id.len() - pre && a_id[a_id.len() - 1 - suf] == b_id[b_id.len() - 1 - suf] {
        suf += 1;
    }
    out.extend(a_str[..pre].iter().map(|&l| (Op::Same, l)));
    let a_id = &a_id[pre..a_id.len() - suf];
    let b_id = &b_id[pre..b_id.len() - suf];
    let a_end = &a_str[a_str.len() - suf..];
    let a_str = &a_str[pre..a_str.len() - suf];
    let b_str = &b_str[pre..b_str.len() - suf];

    if a_id.is_empty() {
        out.extend(b_str.iter().map(|&l| (Op::Add, l)));
    } else if b_id.is_empty() {
        out.extend(a_str.iter().map(|&l| (Op::Del, l)));
    } else if a_id.len() == 1 {
        if let Some(pos) = b_id.iter().position(|&x| x == a_id[0]) {
            out.extend(b_str[..pos].iter().map(|&l| (Op::Add, l)));
            out.push((Op::Same, a_str[0]));
            out.extend(b_str[pos + 1..].iter().map(|&l| (Op::Add, l)));
        } else {
            out.push((Op::Del, a_str[0]));
            out.extend(b_str.iter().map(|&l| (Op::Add, l)));
        }
    } else if b_id.len() == 1 {
        if let Some(pos) = a_id.iter().position(|&x| x == b_id[0]) {
            out.extend(a_str[..pos].iter().map(|&l| (Op::Del, l)));
            out.push((Op::Same, b_str[0]));
            out.extend(a_str[pos + 1..].iter().map(|&l| (Op::Del, l)));
        } else {
            out.extend(a_str.iter().map(|&l| (Op::Del, l)));
            out.push((Op::Add, b_str[0]));
        }
    } else if let Some(split) = find_middle_snake(a_id, b_id, vf, vb) {
        match split {
            MidSplit::Fwd { prev_x, prev_y, x_start, y_start, x, y } => {
                myers_rec(&a_id[..prev_x], &b_id[..prev_y], &a_str[..prev_x], &b_str[..prev_y], out, vf, vb);
                if x_start > prev_x {
                    out.push((Op::Del, a_str[prev_x]));
                } else if y_start > prev_y {
                    out.push((Op::Add, b_str[prev_y]));
                }
                out.extend(a_str[x_start..x].iter().map(|&l| (Op::Same, l)));
                myers_rec(&a_id[x..], &b_id[y..], &a_str[x..], &b_str[y..], out, vf, vb);
            }
            MidSplit::Rev { u, v, x_s, y_s, p_x, p_y } => {
                myers_rec(&a_id[..u], &b_id[..v], &a_str[..u], &b_str[..v], out, vf, vb);
                out.extend(a_str[u..x_s].iter().map(|&l| (Op::Same, l)));
                if p_x > x_s {
                    out.push((Op::Del, a_str[x_s]));
                } else if p_y > y_s {
                    out.push((Op::Add, b_str[y_s]));
                }
                myers_rec(&a_id[p_x..], &b_id[p_y..], &a_str[p_x..], &b_str[p_y..], out, vf, vb);
            }
        }
    } else {
        out.extend(a_str.iter().map(|&l| (Op::Del, l)));
        out.extend(b_str.iter().map(|&l| (Op::Add, l)));
    }
    out.extend(a_end.iter().map(|&l| (Op::Same, l)));
}

/// Line operations turning `a` into `b` (common start and end trimmed, then
/// linear-space Myers diff on interned line IDs so edits near both ends of
/// large files stay fast and minimal).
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
    let mut ops: Vec<(Op, &str)> = Vec::with_capacity(a.len().max(b.len()) + 16);
    ops.extend(a[..pre].iter().map(|l| (Op::Same, *l)));
    if am.is_empty() {
        ops.extend(bm.iter().map(|l| (Op::Add, *l)));
    } else if bm.is_empty() {
        ops.extend(am.iter().map(|l| (Op::Del, *l)));
    } else {
        let mut intern: HashMap<&str, u32> = HashMap::with_capacity(am.len().max(bm.len()));
        let mut next_id = 0u32;
        let mut id_of = |s: &'a str| -> u32 {
            *intern.entry(s).or_insert_with(|| {
                let id = next_id;
                next_id += 1;
                id
            })
        };
        let a_ids: Vec<u32> = am.iter().map(|&s| id_of(s)).collect();
        let b_ids: Vec<u32> = bm.iter().map(|&s| id_of(s)).collect();
        let (mut vf, mut vb) = (Vec::new(), Vec::new());
        myers_rec(&a_ids, &b_ids, am, bm, &mut ops, &mut vf, &mut vb);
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
    /// Something is already where a new file was to be made.
    Exists,
    Denied,
    TooBig(u64),
    Other(String),
}

fn io_err(e: std::io::Error) -> FileErr {
    match e.kind() {
        std::io::ErrorKind::NotFound => FileErr::NotFound,
        std::io::ErrorKind::AlreadyExists => FileErr::Exists,
        std::io::ErrorKind::PermissionDenied => FileErr::Denied,
        _ => FileErr::Other(e.to_string()),
    }
}

fn sftp_err(ssh: &SshHandle, e: russh_sftp::client::error::Error) -> FileErr {
    use russh_sftp::client::error::Error as E;
    use russh_sftp::protocol::StatusCode as C;
    match &e {
        E::Status(s) => match s.status_code {
            C::NoSuchFile => FileErr::NotFound,
            C::PermissionDenied => FileErr::Denied,
            _ => FileErr::Other(e.to_string()),
        },
        _ => {
            forget_sftp_handle(ssh);
            FileErr::Other(e.to_string())
        }
    }
}

fn sftp_io_err(ssh: &SshHandle, e: std::io::Error) -> FileErr {
    use std::io::ErrorKind as K;
    if matches!(e.kind(), K::BrokenPipe | K::ConnectionReset | K::ConnectionAborted | K::UnexpectedEof) {
        forget_sftp_handle(ssh);
    }
    io_err(e)
}

struct SftpSlot {
    key: usize,
    sid: Option<u64>,
    weak: std::sync::Weak<crate::session::Connected>,
    session: Arc<russh_sftp::client::SftpSession>,
}

/// One SFTP session per SSH connection, opened on first use (keyed by the handle's address).
static SFTP: Mutex<Vec<SftpSlot>> = Mutex::new(Vec::new());
/// Optional mapping from session id to SSH handle address so `forget_sftp_for` can target one server.
static SESSION_KEYS: Mutex<Vec<(u64, usize)>> = Mutex::new(Vec::new());

/// Drops all cached agent SFTP handles.
#[allow(dead_code)]
pub fn forget_sftp() {
    if let Ok(mut l) = SFTP.lock() {
        l.clear();
    }
    if let Ok(mut m) = SESSION_KEYS.lock() {
        m.clear();
    }
}

/// Drops the cached agent SFTP handle for one session without disturbing other healthy servers.
pub fn forget_sftp_for(session_id: u64) {
    let mut keys = Vec::new();
    if let Ok(mut m) = SESSION_KEYS.lock() {
        m.retain(|&(sid, k)| {
            if sid == session_id {
                keys.push(k);
                false
            } else {
                true
            }
        });
    }
    if let Ok(mut l) = SFTP.lock() {
        l.retain(|slot| slot.weak.strong_count() > 0 && slot.sid != Some(session_id) && !keys.contains(&slot.key));
    }
}

/// Drops only the cached agent SFTP handle belonging to `ssh`.
fn forget_sftp_handle(ssh: &SshHandle) {
    let key = Arc::as_ptr(ssh) as usize;
    if let Ok(mut l) = SFTP.lock() {
        l.retain(|slot| slot.weak.strong_count() > 0 && !(slot.key == key && slot.weak.upgrade().is_some_and(|h| Arc::ptr_eq(&h, ssh))));
    }
}

fn tag_session(sid: u64, ssh: &SshHandle) {
    let key = Arc::as_ptr(ssh) as usize;
    if let Ok(mut m) = SESSION_KEYS.lock() {
        m.retain(|&(s, _)| s != sid);
        m.push((sid, key));
    }
    if let Ok(mut l) = SFTP.lock() {
        for slot in l.iter_mut() {
            if slot.key == key && slot.weak.upgrade().is_some_and(|h| Arc::ptr_eq(&h, ssh)) {
                slot.sid = Some(sid);
            }
        }
    }
}

async fn sftp(ssh: &SshHandle) -> Result<Arc<russh_sftp::client::SftpSession>, FileErr> {
    let key = Arc::as_ptr(ssh) as usize;
    if let Ok(mut l) = SFTP.lock() {
        l.retain(|slot| slot.weak.strong_count() > 0);
        if let Some(slot) = l.iter().find(|slot| slot.key == key && slot.weak.upgrade().is_some_and(|h| Arc::ptr_eq(&h, ssh))) {
            return Ok(slot.session.clone());
        }
    }
    let open = async {
        let ch = ssh.channel_open_session().await.map_err(|e| e.to_string())?;
        ch.request_subsystem(true, "sftp").await.map_err(|e| e.to_string())?;
        russh_sftp::client::SftpSession::new(ch.into_stream()).await.map_err(|e| e.to_string())
    };
    let s = Arc::new(open.await.map_err(|e| FileErr::Other(format!("could not open SFTP on this connection: {e}")))?);
    let sid = SESSION_KEYS.lock().ok().and_then(|m| m.iter().find(|&&(_, k)| k == key).map(|&(sid, _)| sid));
    if let Ok(mut l) = SFTP.lock() {
        l.push(SftpSlot { key, sid, weak: Arc::downgrade(ssh), session: s.clone() });
    }
    Ok(s)
}

fn strip_win_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

fn normalize_local_path(p: &Path) -> PathBuf {
    let owned;
    let p = if p.is_absolute() {
        p
    } else if let Ok(cwd) = std::env::current_dir() {
        owned = cwd.join(p);
        owned.as_path()
    } else {
        p
    };
    if let Ok(c) = std::fs::canonicalize(p) {
        return strip_win_verbatim(&c);
    }
    // Canonicalize the deepest existing ancestor so symlinks above a missing leaf still resolve.
    let mut tail = Vec::new();
    let mut cur = p;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(c) = std::fs::canonicalize(parent) {
            let mut out = strip_win_verbatim(&c);
            for seg in tail.into_iter().rev() {
                out.push(seg);
            }
            return out;
        }
        if parent == cur {
            break;
        }
        cur = parent;
    }
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    strip_win_verbatim(&out)
}

fn path_eq_or_within(candidate: &Path, target: &Path, is_dir: bool) -> bool {
    let mut c_it = candidate.components();
    for tc in target.components() {
        let Some(cc) = c_it.next() else {
            return false;
        };
        let eq = if cfg!(windows) {
            cc.as_os_str().to_string_lossy().to_lowercase() == tc.as_os_str().to_string_lossy().to_lowercase()
        } else {
            cc == tc
        };
        if !eq {
            return false;
        }
    }
    is_dir || c_it.next().is_none()
}

/// Checks whether `path` refers to TermAI's own `vault.json` or `agent-backups/`
/// directory. Normal user files (including `~/.ssh/config` and `.env`) are NOT blocked.
fn is_protected_termai_path(path: &str, vault_path: &Path, backups_dir: &Path) -> bool {
    let cand = normalize_local_path(Path::new(path));
    let vp = normalize_local_path(vault_path);
    let bd = normalize_local_path(backups_dir);
    path_eq_or_within(&cand, &vp, false) || path_eq_or_within(&cand, &bd, true)
}

fn is_termai_internal_local(path: &str) -> bool {
    let vp = crate::vault::Vault::path();
    let prod_backups = vp.with_file_name("agent-backups");
    let active_backups = recovery::backups_dir();
    is_protected_termai_path(path, &vp, &prod_backups) || is_protected_termai_path(path, &vp, &active_backups)
}

/// Centralized guard blocking agent access to TermAI's internal `vault.json` and
/// `agent-backups/` directory for any `Host::Local` path.
pub fn check_local_access(host: &Host, path: &str) -> Result<(), String> {
    if matches!(host, Host::Local) && is_termai_internal_local(path) {
        return Err(format!("Access to TermAI's internal data ({path}) is blocked."));
    }
    Ok(())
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
            if let Err(msg) = check_local_access(host, path) {
                return Err(FileErr::Other(msg));
            }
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
            use tokio::io::AsyncReadExt;
            let s = sftp(ssh).await?;
            let md = s.metadata(path).await.map_err(|e| sftp_err(ssh, e))?;
            if md.permissions.is_some() && !md.is_regular() {
                return Err(FileErr::Other("expected a regular file".into()));
            }
            if md.len() > FILE_MAX_BYTES {
                return Err(FileErr::TooBig(md.len()));
            }
            let f = s.open(path).await.map_err(|e| sftp_err(ssh, e))?;
            let mut bytes = Vec::with_capacity((md.len() as usize).min(FILE_MAX_BYTES as usize));
            f.take(FILE_MAX_BYTES + 1).read_to_end(&mut bytes).await.map_err(|e| sftp_io_err(ssh, e))?;
            if bytes.len() as u64 > FILE_MAX_BYTES {
                return Err(FileErr::TooBig(bytes.len() as u64));
            }
            Ok(bytes)
        }
    }
}

/// Exclusive creation prevents a racing save from being overwritten without a backup.
async fn create_bytes(host: &Host, path: &str, data: &[u8]) -> Result<(), FileErr> {
    match host {
        Host::Local => {
            if let Err(msg) = check_local_access(host, path) {
                return Err(FileErr::Other(msg));
            }
            if let Some(dir) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
                tokio::fs::create_dir_all(dir).await.map_err(io_err)?;
            }
            use tokio::io::AsyncWriteExt;
            let mut f = tokio::fs::OpenOptions::new().write(true).create_new(true).open(path).await.map_err(io_err)?;
            f.write_all(data).await.map_err(io_err)?;
            f.flush().await.map_err(io_err)?;
            if let Err(e) = f.sync_all().await {
                if e.kind() != std::io::ErrorKind::Unsupported {
                    return Err(io_err(e));
                }
            }
            Ok(())
        }
        Host::Ssh(ssh) => {
            use russh_sftp::protocol::OpenFlags;
            use tokio::io::AsyncWriteExt;
            let s = sftp(ssh).await?;
            let flags = OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::EXCLUDE;
            let mut f = match s.open_with_flags(path, flags).await {
                Ok(f) => f,
                Err(e) => match sftp_err(ssh, e) {
                    FileErr::NotFound => {
                        // Create the missing folders, then try again.
                        make_folders(ssh, &s, path).await?;
                        s.open_with_flags(path, flags).await.map_err(|e| sftp_err(ssh, e))?
                    }
                    other => return Err(other),
                },
            };
            f.write_all(data).await.map_err(|e| sftp_io_err(ssh, e))?;
            f.close().await.map_err(|e| sftp_io_err(ssh, e))
        }
    }
}

fn describe(e: FileErr, path: &str, host: &Host, writing: bool) -> String {
    let ssh = matches!(host, Host::Ssh(_));
    match e {
        FileErr::NotFound => format!("{path} does not exist."),
        FileErr::Exists => format!("{path} already exists. It was left unchanged."),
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
    if let Host::Ssh(ssh) = &host {
        tag_session(sid, ssh);
    }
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
    let path = absolute(host, path).await;
    check_local_access(host, &path)?;
    let _file = writing_soon(host, &path).await?;
    let _guard = recovery::writes(host).lock().await;
    let data = content.as_bytes();
    match read_bytes(host, &path).await {
        Ok(old) if old == data => Ok(()),
        Ok(old) => recovery::replace(host, &path, &old, data, "Overwrite").await.map(|_| ()),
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
    let path = absolute(host, path).await;
    let path = path.as_str();
    if let Err(msg) = check_local_access(host, path) {
        return (false, msg, String::new());
    }
    let _guards = if changes_files(&call.name) {
        // In this order everywhere: the file, then its host.
        let file = match writing_soon(host, path).await {
            Ok(f) => f,
            Err(e) => return (false, e, String::new()),
        };
        Some((file, recovery::writes(host).lock().await))
    } else {
        None
    };
    match call.name.as_str() {
        "read_file" => {
            match read_bytes(host, path).await {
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
            }
        }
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
            let warn = match recovery::replace(host, path, content.as_bytes(), updated.as_bytes(), "Edit").await {
                Ok(w) => w,
                Err(e) => return (false, e, String::new()),
            };
            let diff = unified_diff(&content, &updated, DIFF_CONTEXT);
            let (add, del) = diff_stat(&diff);
            let mut msg = format!("Edited {path} at line {line} (+{add} −{del} lines).");
            if let Some(w) = warn {
                msg.push_str(&format!(" Warning: {w}"));
            }
            (true, msg, diff)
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
            let mut warn = None;
            if let Some(bytes) = &old {
                if bytes == content.as_bytes() {
                    return (true, format!("{path} already had that content."), String::new());
                }
                match recovery::replace(host, path, bytes, content.as_bytes(), "Overwrite").await {
                    Ok(w) => warn = w,
                    Err(e) => return (false, e, String::new()),
                }
            } else if let Err(e) = create_bytes(host, path, content.as_bytes()).await {
                return (false, describe(e, path, host, true), String::new());
            }
            let diff = unified_diff(text.as_deref().unwrap_or(""), &content, DIFF_CONTEXT);
            let lines = content.lines().count();
            let what = if old.is_some() { "Replaced" } else { "Created" };
            let mut msg = format!("{what} {path} ({lines} lines, {} bytes).", content.len());
            if let Some(w) = warn {
                msg.push_str(&format!(" Warning: {w}"));
            }
            (true, msg, diff)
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

struct StatInfo {
    is_dir: bool,
    is_file: bool,
    size: u64,
    mode: Option<u32>,
}

/// Metadata of `path`, None when nothing is there.
async fn stat(host: &Host, path: &str) -> Result<Option<StatInfo>, FileErr> {
    match host {
        Host::Local => match tokio::fs::metadata(path).await {
            Ok(md) => {
                #[cfg(unix)]
                let mode = Some(std::os::unix::fs::PermissionsExt::mode(&md.permissions()) & 0o7777);
                #[cfg(not(unix))]
                let mode = None;
                Ok(Some(StatInfo { is_dir: md.is_dir(), is_file: md.is_file(), size: md.len(), mode }))
            }
            Err(e) => match io_err(e) {
                FileErr::NotFound => Ok(None),
                other => Err(other),
            },
        },
        Host::Ssh(ssh) => {
            let s = sftp(ssh).await?;
            match s.metadata(path).await {
                Ok(md) => {
                    let is_dir = md.is_dir();
                    let is_file = !is_dir && (md.permissions.is_none() || md.is_regular());
                    Ok(Some(StatInfo { is_dir, is_file, size: md.len(), mode: md.permissions.map(|p| p & 0o7777) }))
                }
                Err(e) => match sftp_err(ssh, e) {
                    FileErr::NotFound => Ok(None),
                    other => Err(other),
                },
            }
        }
    }
}

async fn apply_mode(dst: &Host, to: &str, mode: u32) {
    match dst {
        Host::Ssh(ssh) => {
            if let Ok(s) = sftp(ssh).await {
                let mut a = russh_sftp::protocol::FileAttributes::empty();
                a.permissions = Some(mode);
                let _ = s.set_metadata(to, a).await;
            }
        }
        Host::Local => {
            #[cfg(unix)]
            let _ = tokio::fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(mode)).await;
            #[cfg(not(unix))]
            let _ = (to, mode);
        }
    }
}

/// Held while `path` is written, so writers of one file take turns (a copy can stream into
/// it for minutes) without holding up the host's other files.
async fn writing(host: &Host, path: &str) -> tokio::sync::OwnedMutexGuard<()> {
    type Lock = tokio::sync::Mutex<()>;
    static LOCKS: Mutex<Vec<(String, std::sync::Weak<Lock>)>> = Mutex::new(Vec::new());
    let key = match host {
        Host::Local => {
            let p = normalize_local_path(Path::new(path)).to_string_lossy().into_owned();
            format!("local:{}", if cfg!(windows) { p.to_lowercase() } else { p })
        }
        Host::Ssh(ssh) => {
            let real = match sftp(ssh).await {
                Ok(s) => s.canonicalize(path).await.ok().map(|p| p.to_string()),
                Err(_) => None,
            };
            format!("{}:{}", ssh.fingerprint, real.as_deref().unwrap_or(path))
        }
    };
    let lock = {
        let mut l = LOCKS.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|(_, w)| w.strong_count() > 0);
        match l.iter().find(|(k, _)| *k == key).and_then(|(_, w)| w.upgrade()) {
            Some(lock) => lock,
            None => {
                let lock = Arc::new(Lock::new(()));
                l.push((key, Arc::downgrade(&lock)));
                lock
            }
        }
    };
    lock.lock_owned().await
}

/// `writing` for an edit, which doesn't wait for a long copy into the file to finish.
async fn writing_soon(host: &Host, path: &str) -> Result<tokio::sync::OwnedMutexGuard<()>, String> {
    let wait = std::time::Duration::from_secs(if cfg!(test) { 1 } else { 15 });
    tokio::time::timeout(wait, writing(host, path))
        .await
        .map_err(|_| format!("{path} is still being written by a copy or another edit, so it was not changed. Try again when that is done."))
}

type Reader = Box<dyn tokio::io::AsyncRead + Unpin + Send>;
type Writer = Box<dyn tokio::io::AsyncWrite + Unpin + Send>;

/// Opens a regular file for streaming; a pipe put there meanwhile can't block it on Unix.
async fn open_reader(host: &Host, path: &str) -> Result<Reader, FileErr> {
    match host {
        Host::Local => {
            let mut opts = tokio::fs::OpenOptions::new();
            opts.read(true);
            #[cfg(unix)]
            opts.custom_flags(libc::O_NONBLOCK);
            let f = opts.open(path).await.map_err(io_err)?;
            if !f.metadata().await.map_err(io_err)?.is_file() {
                return Err(FileErr::Other("it is not a regular file".into()));
            }
            Ok(Box::new(f))
        }
        Host::Ssh(ssh) => Ok(Box::new(sftp(ssh).await?.open(path).await.map_err(|e| sftp_err(ssh, e))?)),
    }
}

/// Creates `path` (and the folders above it) for streaming. `FileErr::Exists` when anything,
/// also a link, is there already; it is not touched.
async fn open_new(host: &Host, path: &str) -> Result<Writer, FileErr> {
    match host {
        Host::Local => {
            if let Some(dir) = Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
                tokio::fs::create_dir_all(dir).await.map_err(io_err)?;
            }
            Ok(Box::new(tokio::fs::OpenOptions::new().write(true).create_new(true).open(path).await.map_err(io_err)?))
        }
        Host::Ssh(ssh) => {
            use russh_sftp::protocol::OpenFlags;
            let s = sftp(ssh).await?;
            let flags = OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::EXCLUDE;
            let mut r = s.open_with_flags(path, flags).await.map_err(|e| sftp_err(ssh, e));
            if matches!(r, Err(FileErr::NotFound)) {
                make_folders(ssh, &s, path).await?;
                r = s.open_with_flags(path, flags).await.map_err(|e| sftp_err(ssh, e));
            }
            match r {
                Ok(f) => Ok(Box::new(f)),
                // SFTP v3 has no "already exists" status, only a general failure.
                Err(FileErr::Other(_)) if s.symlink_metadata(path).await.is_ok() => Err(FileErr::Exists),
                Err(e) => Err(e),
            }
        }
    }
}

/// The same place for sftp_ops.
async fn files_of(host: &Host) -> Result<crate::sftp_ops::Fs, FileErr> {
    Ok(match host {
        Host::Local => crate::sftp_ops::Fs::Local,
        Host::Ssh(ssh) => crate::sftp_ops::Fs::Remote(sftp(ssh).await?),
    })
}

/// Where a link to a missing file points, so the copy can create that file; any other
/// path as it is.
async fn follow_dangling(host: &Host, path: String) -> String {
    let mut at = path;
    for _ in 0..8 {
        if !matches!(stat(host, &at).await, Ok(None)) {
            break;
        }
        let next = match host {
            Host::Local => tokio::fs::read_link(&at).await.ok().map(|t| match Path::new(&at).parent() {
                Some(dir) => dir.join(t).to_string_lossy().into_owned(),
                None => t.to_string_lossy().into_owned(),
            }),
            Host::Ssh(ssh) => match sftp(ssh).await {
                Ok(s) => s.read_link(at.as_str()).await.ok().map(|t| t.to_string()).filter(|t| !t.is_empty()).map(|t| match at.rsplit_once('/') {
                    Some((dir, _)) if !t.starts_with('/') => format!("{dir}/{t}"),
                    _ => t,
                }),
                Err(_) => None,
            },
        };
        let Some(next) = next else { break };
        at = next;
    }
    at
}

/// Copies one file from `from` on `src` to `to` on `dst` (either may be this computer
/// or an SSH host), streamed through TermAI. A `to` that is a folder (or ends with a
/// slash) takes the file under its own name; missing folders are made; overwrites
/// within the recovery limit are serialized and backed up through `recovery::replace`;
/// the Unix mode is kept where both sides have one. Returns (bytes, where it
/// was written, where the version before a big overwrite was kept).
pub async fn copy(src: &Host, from: &str, dst: &Host, to: &str) -> Result<(u64, String, Option<String>), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    if from.trim().is_empty() || to.trim().is_empty() {
        return Err("Both paths are needed.".into());
    }
    let from = absolute(src, from).await;
    let mut to = absolute(dst, to).await;
    check_local_access(src, &from)?;
    check_local_access(dst, &to)?;
    let (size, mode) = match stat(src, &from).await {
        Ok(Some(info)) if info.is_dir => return Err(format!("{from} is a folder. Pack it first (tar czf) and copy the archive.")),
        Ok(Some(info)) if !info.is_file => return Err(format!("{from} is not a regular file.")),
        Ok(Some(info)) if info.size > COPY_MAX_BYTES => return Err(format!("{from} is {:.1} GB, too big to copy through TermAI. Use scp or rsync between the hosts.", info.size as f64 / 1_073_741_824.0)),
        Ok(Some(info)) => (info.size, info.mode),
        Ok(None) => return Err(format!("{from} does not exist.")),
        Err(e) => return Err(describe(e, &from, src, false)),
    };
    let into_folder = to.ends_with('/') || to.ends_with('\\') || matches!(stat(dst, &to).await, Ok(Some(info)) if info.is_dir);
    if into_folder {
        let windows = matches!(dst, Host::Local) && cfg!(windows);
        to = join(&to, file_name(&from), windows);
    }
    let to = follow_dangling(dst, to).await;
    check_local_access(dst, &to)?;

    let mut reader = open_reader(src, &from).await.map_err(|e| describe(e, &from, src, false))?;

    // Copies and edits of this one file take turns. The per-host write lock is only taken
    // around a backed-up overwrite, never while a file streams.
    let _file = writing(dst, &to).await;
    let mut buffered: Option<Vec<u8>> = None;
    let mut opened: Option<Writer> = None;
    // A new file is only ever created, never opened over something that appeared since the
    // look before it; then look again, so what is there now is handled as an overwrite.
    for _ in 0..4 {
        match stat(dst, &to).await {
            Ok(None) => match open_new(dst, &to).await {
                Ok(w) => opened = Some(w),
                Err(FileErr::Exists) => continue,
                Err(e) => return Err(describe(e, &to, dst, true)),
            },
            Ok(Some(info)) if info.is_dir => return Err(format!("{to} is a folder, so it was not replaced.")),
            // Opening a pipe or device could block forever, or do something to it.
            Ok(Some(info)) if !info.is_file => return Err(format!("{to} is not a regular file, so it was not replaced.")),
            // Within the recovery limit: an encrypted backup and a locked compare-and-replace.
            Ok(Some(info)) if size <= FILE_MAX_BYTES && info.size <= FILE_MAX_BYTES => {
                if buffered.is_none() {
                    let mut new = Vec::with_capacity(size as usize);
                    (&mut reader)
                        .take(FILE_MAX_BYTES + 1)
                        .read_to_end(&mut new)
                        .await
                        .map_err(|e| format!("Could not read {from}: {e}"))?;
                    if new.len() as u64 != size {
                        return Err(format!("Only {} of {size} bytes arrived from {from} (did the file change while it was copied?).", new.len()));
                    }
                    buffered = Some(new);
                }
                let new = buffered.as_deref().unwrap_or_default();
                let guard = recovery::writes(dst).lock().await;
                match read_bytes(dst, &to).await {
                    Ok(old) => {
                        if old != new {
                            let _warn = recovery::replace(dst, &to, &old, new, "Copy").await?;
                        }
                        drop(guard);
                        if let Some(m) = mode {
                            apply_mode(dst, &to, m).await;
                        }
                        return Ok((size, to, None));
                    }
                    // It went away or grew since the look.
                    Err(FileErr::NotFound | FileErr::TooBig(_)) => continue,
                    Err(e) => return Err(describe(e, &to, dst, true)),
                }
            }
            Ok(Some(info)) => {
                // Emptying a file that is also the source (a link, or the same path) would
                // lose it. Equal contents need no writing either way.
                if info.size == size {
                    let ours = open_reader(src, &from).await.map_err(|e| describe(e, &from, src, false))?;
                    if let Ok(theirs) = open_reader(dst, &to).await {
                        if crate::sftp_ops::same_contents(ours, theirs).await.map_err(|e| format!("Could not compare {from} with {to}: {e}"))? {
                            if let Some(m) = mode {
                                apply_mode(dst, &to, m).await;
                            }
                            return Ok((size, to, None));
                        }
                    }
                }
                // Too big for the encrypted backups: the old version stays next to it.
                let fs = files_of(dst).await.map_err(|e| describe(e, &to, dst, true))?;
                let mut held = buffered.as_deref();
                let new: &mut (dyn tokio::io::AsyncRead + Unpin + Send) = match held.as_mut() {
                    Some(data) => data,
                    None => &mut reader,
                };
                let old = fs.replace_keeping_old(&to, new, size, mode).await.map_err(|e| format!("Could not replace {to}: {e:#}"))?;
                return Ok((size, to, Some(old)));
            }
            Err(e) => return Err(describe(e, &to, dst, true)),
        }
        break;
    }
    // Something that keeps coming and going.
    let Some(mut writer) = opened else {
        return Err(format!("{to} could not be created: something else is there. Nothing was copied."));
    };
    let n = if let Some(data) = buffered {
        writer.write_all(&data).await.map_err(|e| format!("The copy stopped after it began ({e}); {to} may be incomplete."))?;
        data.len() as u64
    } else {
        let mut reader = tokio::io::BufReader::with_capacity(256 * 1024, &mut reader);
        tokio::io::copy_buf(&mut reader, &mut writer).await.map_err(|e| format!("The copy stopped after it began ({e}); {to} may be incomplete."))?
    };
    writer.shutdown().await.map_err(|e| format!("Could not finish writing {to}: {e}"))?;
    drop(writer);
    if n != size {
        return Err(format!("Only {n} of {size} bytes arrived; {to} is incomplete (did the file change while it was copied?)."));
    }
    // The mode comes along (a script stays executable); not worth failing the copy for.
    if let Some(mode) = mode {
        apply_mode(dst, &to, mode).await;
    }
    Ok((n, to, None))
}

/// Makes the folders above `path` that are missing.
async fn make_folders(ssh: &SshHandle, s: &russh_sftp::client::SftpSession, path: &str) -> Result<(), FileErr> {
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
            if let Err(e) = s.create_dir(dir.as_str()).await {
                // Another copy may have just made it.
                if !s.metadata(dir.as_str()).await.is_ok_and(|m| m.is_dir()) {
                    return Err(sftp_err(ssh, e));
                }
            }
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

struct PreviewEntry {
    call_id: String,
    path: String,
    preview: Arc<Preview>,
}

static PREVIEWS: Mutex<Vec<PreviewEntry>> = Mutex::new(Vec::new());

/// The newest preview for `call_id`, once it is ready.
pub fn preview(call_id: &str) -> Option<Arc<Preview>> {
    PREVIEWS.lock().ok()?.iter().rev().find(|e| e.call_id == call_id).map(|e| e.preview.clone())
}

/// The preview for `(call_id, path)`, avoiding collisions when multiple threads reuse short call IDs.
pub fn preview_for(call_id: &str, path: &str) -> Option<Arc<Preview>> {
    PREVIEWS
        .lock()
        .ok()?
        .iter()
        .rev()
        .find(|e| e.call_id == call_id && e.path == path)
        .map(|e| e.preview.clone())
}

fn store_preview(call_id: String, path: String, preview: Arc<Preview>) {
    if call_id.is_empty() {
        return;
    }
    if let Ok(mut l) = PREVIEWS.lock() {
        l.retain(|e| !(e.call_id == call_id && e.path == path));
        l.push(PreviewEntry { call_id, path, preview });
        let n = l.len();
        if n > 128 {
            l.drain(..n - 128);
        }
    }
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
        if let Err(msg) = check_local_access(&host, &path) {
            let diff = fragment_diff(&call);
            store_preview(call.id, path, Arc::new(Preview { diff, note: Some(msg) }));
            ctx.request_repaint();
            return;
        }
        let current = read_bytes(&host, &path).await;
        let p = match (call.name.as_str(), current) {
            ("edit_file", Ok(b)) => match String::from_utf8(b) {
                Ok(content) => match apply_edit(&content, &call.str("old_text"), &call.str("new_text")) {
                    Ok((updated, _)) => Preview { diff: unified_diff(&content, &updated, DIFF_CONTEXT), note: None },
                    Err(m) => Preview { diff: fragment_diff(&call), note: Some(format!("This edit won't apply: {m}")) },
                },
                Err(_) => Preview {
                    diff: fragment_diff(&call),
                    note: Some(format!("{path} is not UTF-8 text, so it cannot be edited with edit_file.")),
                },
            },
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
        store_preview(call.id, path, Arc::new(p));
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
        let (n, at, _) = rt.block_on(copy(&Host::Local, &p(&src), &Host::Local, &p(&to))).unwrap();
        assert_eq!(n, data.len() as u64);
        assert_eq!(std::fs::read(&at).unwrap(), data);
        // To a folder: it keeps its name.
        let (_, at, _) = rt.block_on(copy(&Host::Local, &p(&src), &Host::Local, &p(&dir.join("out")))).unwrap();
        assert!(at.ends_with("build.bin"), "{at}");
        assert_eq!(std::fs::read(&at).unwrap(), data);
        // A folder or a missing file is refused with words the agent can act on.
        assert!(rt.block_on(copy(&Host::Local, &p(&dir.join("in")), &Host::Local, &p(&to))).unwrap_err().contains("folder"));
        assert!(rt.block_on(copy(&Host::Local, &p(&dir.join("nope")), &Host::Local, &p(&to))).unwrap_err().contains("does not exist"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A new folder for one test.
    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("termai-copy-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn text(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    /// `copy`, which must not hang.
    fn copy_now(src: &Host, from: &str, dst: &Host, to: &str) -> Result<(u64, String, Option<String>), String> {
        crate::session::runtime().block_on(async { tokio::time::timeout(std::time::Duration::from_secs(60), copy(src, from, dst, to)).await.expect("the copy hung") })
    }

    /// How many backups there are of files named `name`.
    fn backups_of(name: &str) -> usize {
        recovery::list().unwrap().0.iter().filter(|b| b.path.ends_with(name)).count()
    }

    fn big(byte: u8) -> Vec<u8> {
        vec![byte; FILE_MAX_BYTES as usize + 1000]
    }

    #[test]
    fn new_files_are_never_opened_over_existing_ones() {
        let dir = scratch("excl");
        let there = dir.join("there.txt");
        std::fs::write(&there, "someone else's").unwrap();
        let rt = crate::session::runtime();
        assert!(matches!(rt.block_on(open_new(&Host::Local, &text(&there))).err(), Some(FileErr::Exists)));
        assert_eq!(std::fs::read(&there).unwrap(), b"someone else's");
        // And opening an existing one never makes it.
        assert!(rt.block_on(crate::sftp_ops::Fs::Local.open_existing(&text(&dir.join("gone")), true)).is_err());
        assert!(!dir.join("gone").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_racing_for_one_new_file_leave_one_whole_and_one_backed_up() {
        let dir = scratch("race");
        let rt = crate::session::runtime();
        let name = format!("{}.bin", uuid::Uuid::new_v4());
        let to = text(&dir.join("new").join(&name));
        let files: Vec<_> = (0..6u8).map(|i| (text(&dir.join(format!("src{i}"))), vec![i; 300_000 + i as usize])).collect();
        for (p, data) in &files {
            std::fs::write(p, data).unwrap();
        }
        let jobs: Vec<_> = files
            .iter()
            .map(|(p, _)| {
                let (p, to) = (p.clone(), to.clone());
                rt.spawn(async move { copy(&Host::Local, &p, &Host::Local, &to).await })
            })
            .collect();
        for j in jobs {
            rt.block_on(j).unwrap().unwrap();
        }
        let got = std::fs::read(&to).unwrap();
        assert!(files.iter().any(|(_, data)| *data == got), "the file is a mix");
        // Whoever came later saw a whole file and kept a backup of it.
        assert_eq!(backups_of(&name), files.len() - 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_file_copies_dont_wait_for_the_hosts_write_lock() {
        let dir = scratch("nolock");
        std::fs::write(dir.join("a"), "data").unwrap();
        let rt = crate::session::runtime();
        let guard = rt.block_on(recovery::writes(&Host::Local).lock());
        copy_now(&Host::Local, &text(&dir.join("a")), &Host::Local, &text(&dir.join("b"))).unwrap();
        drop(guard);
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"data");
        // Writers of one file wait for each other; other files don't.
        rt.block_on(async {
            let (b, c) = (text(&dir.join("b")), text(&dir.join("c")));
            let held = writing(&Host::Local, &b).await;
            let short = std::time::Duration::from_millis(100);
            assert!(tokio::time::timeout(short, writing(&Host::Local, &b)).await.is_err());
            assert!(tokio::time::timeout(std::time::Duration::from_secs(30), writing(&Host::Local, &c)).await.is_ok());
            drop(held);
            assert!(tokio::time::timeout(std::time::Duration::from_secs(30), writing(&Host::Local, &b)).await.is_ok());
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn edits_say_when_a_copy_is_still_writing_the_file() {
        let dir = scratch("busy");
        let f = text(&dir.join("f.txt"));
        std::fs::write(&f, "old").unwrap();
        let call = ToolCall { id: "busy".into(), name: "write_file".into(), args: serde_json::json!({"content": "new"}) };
        crate::session::runtime().block_on(async {
            let held = writing(&Host::Local, &f).await;
            let (ok, msg, _) = run(&call, &Host::Local, &f).await;
            assert!(!ok && msg.contains("still being written"), "{msg}");
            assert!(write_text(&Host::Local, &f, "new").await.unwrap_err().contains("still being written"));
            assert_eq!(std::fs::read(&f).unwrap(), b"old");
            drop(held);
            assert!(run(&call, &Host::Local, &f).await.0);
        });
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn big_copies_overwrite_but_never_empty_their_own_source() {
        let dir = scratch("big");
        let p = |n: &str| text(&dir.join(n));
        std::fs::write(p("a"), big(1)).unwrap();
        std::fs::hard_link(p("a"), p("same")).unwrap();
        std::fs::write(p("other"), big(2)).unwrap();
        std::fs::write(p("longer"), [big(2), big(3)].concat()).unwrap();
        for to in ["a", "same", "other", "longer"] {
            let before = std::fs::read(p(to)).unwrap();
            let (.., old) = copy_now(&Host::Local, &p("a"), &Host::Local, &p(to)).unwrap();
            assert!(std::fs::read(p(to)).unwrap() == big(1), "{to}");
            // The version before is kept, unless nothing changed.
            assert_eq!(old.is_some(), before != big(1), "{to}");
            assert!(old.is_none_or(|o| std::fs::read(o).unwrap() == before), "{to}");
        }
        // Copying the kept version back works.
        copy_now(&Host::Local, &p("other.termai-old"), &Host::Local, &p("other")).unwrap();
        assert!(std::fs::read(p("other")).unwrap() == big(2) && std::fs::read(p("other.termai-old")).unwrap() == big(1));
        // Also a small file over a big one.
        std::fs::write(p("small"), "tiny").unwrap();
        copy_now(&Host::Local, &p("small"), &Host::Local, &p("other")).unwrap();
        assert!(std::fs::read(p("other")).unwrap() == b"tiny" && std::fs::read(p("other.termai-old")).unwrap() == big(2));
        std::fs::create_dir(p("folder")).unwrap();
        std::fs::create_dir(dir.join("folder").join("a")).unwrap();
        assert!(copy_now(&Host::Local, &p("a"), &Host::Local, &p("folder")).unwrap_err().contains("is a folder"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn copies_onto_pipes_and_devices_are_refused_without_blocking() {
        let dir = scratch("fifo");
        let p = |n: &str| text(&dir.join(n));
        let c_path = std::ffi::CString::new(p("pipe")).unwrap();
        // SAFETY: c_path is a valid null-terminated path for the call.
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        std::os::unix::fs::symlink(p("pipe"), p("link")).unwrap();
        std::os::unix::fs::symlink(p("nothing"), p("dangling")).unwrap();
        std::fs::write(p("small"), "x").unwrap();
        std::fs::write(p("big"), big(1)).unwrap();
        for from in ["small", "big"] {
            for to in [p("pipe"), p("link"), "/dev/null".into()] {
                assert!(copy_now(&Host::Local, &p(from), &Host::Local, &to).unwrap_err().contains("not a regular file"), "{from} {to}");
            }
            // A link to a missing file: the file is made, the link stays.
            copy_now(&Host::Local, &p(from), &Host::Local, &p("dangling")).unwrap();
            assert!(std::fs::read(p("nothing")).unwrap() == std::fs::read(p(from)).unwrap());
            assert!(std::fs::symlink_metadata(p("dangling")).unwrap().file_type().is_symlink());
            std::fs::remove_file(p("nothing")).unwrap();
        }
        // But never into TermAI's own data.
        let hidden = recovery::backups_dir().join("planted");
        std::os::unix::fs::symlink(&hidden, p("sneaky")).unwrap();
        assert!(copy_now(&Host::Local, &p("small"), &Host::Local, &p("sneaky")).unwrap_err().contains("blocked"));
        assert!(!hidden.exists());
        // Also when it takes the file's place after the check.
        let rt = crate::session::runtime();
        assert!(rt.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(10), crate::sftp_ops::Fs::Local.open_existing(&p("pipe"), true)).await.expect("hung") }).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_over_ssh_refuse_pipes_and_survive_a_creation_race() {
        let dir = scratch("ssh");
        let root = dir.join("srv");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("pipe"), "").unwrap();
        let name = format!("{}.txt", uuid::Uuid::new_v4());
        let p = |n: &str| text(&dir.join(n));
        std::fs::write(p("small"), "ours").unwrap();
        std::fs::write(p("big"), big(1)).unwrap();

        let mut srv = crate::sftp_ops::tests::server::Srv::new(root.clone());
        srv.pipe = Some("/pipe".into());
        srv.dangling = Some(("/link".into(), "made/target".into()));
        srv.create_race = Some(b"theirs, first".to_vec());
        let opened = srv.pipe_opened.clone();
        let (session, ssh) = crate::ssh_test::connect_sftp(srv);
        let remote = Host::Ssh(ssh);

        // Another program makes the file between the look and the creation: it is backed up
        // like any overwrite, not emptied.
        copy_now(&Host::Local, &p("small"), &remote, &format!("/{name}")).unwrap();
        assert_eq!(std::fs::read(root.join(&name)).unwrap(), b"ours");
        assert_eq!(backups_of(&name), 1);

        for from in ["small", "big"] {
            assert!(copy_now(&Host::Local, &p(from), &remote, "/pipe").unwrap_err().contains("not a regular file"));
        }
        assert!(!opened.load(std::sync::atomic::Ordering::Relaxed), "the pipe must not be opened");

        // A link to a missing file: that file is made.
        copy_now(&Host::Local, &p("small"), &remote, "/link").unwrap();
        assert_eq!(std::fs::read(root.join("made/target")).unwrap(), b"ours");
        assert!(!root.join("link").exists());

        // New files in new folders, a big overwrite, and a big file onto itself.
        copy_now(&Host::Local, &p("big"), &remote, "/new/deep/f").unwrap();
        assert!(std::fs::read(root.join("new/deep/f")).unwrap() == big(1));
        std::fs::write(p("big"), big(4)).unwrap();
        assert_eq!(copy_now(&Host::Local, &p("big"), &remote, "/new/deep/f").unwrap().2.as_deref(), Some("/new/deep/f.termai-old"));
        assert!(std::fs::read(root.join("new/deep/f.termai-old")).unwrap() == big(1));
        copy_now(&remote, "/new/deep/f", &remote, "/new/deep/f").unwrap();
        assert!(std::fs::read(root.join("new/deep/f")).unwrap() == big(4));
        let _ = session.cmd.send(crate::session::SessionCmd::Close);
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

    #[test]
    fn copy_overwrite_creates_recovery_backup() {
        let dir = std::env::temp_dir().join(format!("termai-copy-bak-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.txt");
        let dst = dir.join("dst.txt");
        std::fs::write(&src, b"new contents").unwrap();
        std::fs::write(&dst, b"old contents").unwrap();
        let rt = crate::session::runtime();
        let (n, at, _) = rt
            .block_on(copy(&Host::Local, src.to_str().unwrap(), &Host::Local, dst.to_str().unwrap()))
            .unwrap();
        assert_eq!(n, 12);
        assert_eq!(std::fs::read(&at).unwrap(), b"new contents");
        let backup = recovery::list()
            .unwrap()
            .0
            .into_iter()
            .find(|b| b.action == "Copy" && b.path.ends_with(dst.file_name().unwrap().to_str().unwrap()))
            .expect("copy overwrite must create an encrypted recovery backup");
        rt.block_on(backup.restore(Host::Local)).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), b"old contents");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_file_blocks_only_termai_vault_and_backups() {
        let root = std::env::temp_dir().join(format!("termai-guard-{}", uuid::Uuid::new_v4()));
        let cfg_dir = root.join("termai-cfg");
        let backups = cfg_dir.join("agent-backups");
        let user_dir = root.join("user");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::create_dir_all(user_dir.join(".ssh")).unwrap();
        let vault_path = cfg_dir.join("vault.json");
        let bak_file = backups.join("123.bak");
        let ssh_cfg = user_dir.join(".ssh").join("config");
        let dotenv = user_dir.join(".env");
        std::fs::write(&vault_path, b"{}").unwrap();
        std::fs::write(&bak_file, b"enc").unwrap();
        std::fs::write(&ssh_cfg, b"Host foo\n").unwrap();
        std::fs::write(&dotenv, b"PORT=3000\n").unwrap();

        assert!(is_protected_termai_path(vault_path.to_str().unwrap(), &vault_path, &backups));
        assert!(is_protected_termai_path(bak_file.to_str().unwrap(), &vault_path, &backups));
        let traversal = backups.join("..").join("vault.json");
        assert!(is_protected_termai_path(traversal.to_str().unwrap(), &vault_path, &backups));

        // Normal user files including ~/.ssh/config and .env MUST remain readable.
        assert!(!is_protected_termai_path(ssh_cfg.to_str().unwrap(), &vault_path, &backups));
        assert!(!is_protected_termai_path(dotenv.to_str().unwrap(), &vault_path, &backups));

        // End-to-end check on active recovery backups directory across ALL local file operations.
        let rt = crate::session::runtime();
        let active_bak = recovery::backups_dir().join(format!("guard-{}.bak", uuid::Uuid::new_v4()));
        let active_new = recovery::backups_dir().join(format!("guard-new-{}.bak", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(active_bak.parent().unwrap()).unwrap();
        std::fs::write(&active_bak, b"secret").unwrap();

        let call = ToolCall { id: "g".into(), name: "read_file".into(), args: serde_json::json!({}) };
        let (ok, msg, _) = rt.block_on(run(&call, &Host::Local, active_bak.to_str().unwrap()));
        assert!(!ok && msg.contains("blocked"), "{msg}");

        let edit = ToolCall { id: "g2".into(), name: "edit_file".into(), args: serde_json::json!({"old_text": "secret", "new_text": "pwn"}) };
        let (ok, msg, _) = rt.block_on(run(&edit, &Host::Local, active_bak.to_str().unwrap()));
        assert!(!ok && msg.contains("blocked"), "{msg}");
        assert_eq!(std::fs::read(&active_bak).unwrap(), b"secret");

        let write = ToolCall { id: "g3".into(), name: "write_file".into(), args: serde_json::json!({"content": "pwn"}) };
        let (ok, msg, _) = rt.block_on(run(&write, &Host::Local, active_bak.to_str().unwrap()));
        assert!(!ok && msg.contains("blocked"), "{msg}");
        let (ok, msg, _) = rt.block_on(run(&write, &Host::Local, active_new.to_str().unwrap()));
        assert!(!ok && msg.contains("blocked"), "{msg}");
        assert!(!active_new.exists());

        let err = rt.block_on(write_text(&Host::Local, active_bak.to_str().unwrap(), "pwn")).unwrap_err();
        assert!(err.contains("blocked"), "{err}");
        let err = rt.block_on(write_text(&Host::Local, active_new.to_str().unwrap(), "pwn")).unwrap_err();
        assert!(err.contains("blocked"), "{err}");

        // Copy must block both source and destination (direct file path and folder destination).
        let err = rt.block_on(copy(&Host::Local, active_bak.to_str().unwrap(), &Host::Local, dotenv.to_str().unwrap())).unwrap_err();
        assert!(err.contains("blocked"), "{err}");
        let err = rt.block_on(copy(&Host::Local, dotenv.to_str().unwrap(), &Host::Local, active_new.to_str().unwrap())).unwrap_err();
        assert!(err.contains("blocked"), "{err}");
        let err = rt
            .block_on(copy(&Host::Local, dotenv.to_str().unwrap(), &Host::Local, recovery::backups_dir().to_str().unwrap()))
            .unwrap_err();
        assert!(err.contains("blocked"), "{err}");
        assert!(!active_new.exists());

        let (ok, msg, _) = rt.block_on(run(&call, &Host::Local, dotenv.to_str().unwrap()));
        assert!(ok && msg.contains("PORT=3000"), "{msg}");
        let _ = std::fs::remove_file(&active_bak);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_new_file_does_not_block_on_write_lock() {
        let dir = std::env::temp_dir().join(format!("termai-copy-lock-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        std::fs::write(&src, b"stream me").unwrap();
        let rt = crate::session::runtime();
        rt.block_on(async {
            let _held = recovery::writes(&Host::Local).lock().await;
            let (n, at, _) = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                copy(&Host::Local, src.to_str().unwrap(), &Host::Local, dst.to_str().unwrap()),
            )
            .await
            .expect("new-file copy must not block on the per-host write lock")
            .unwrap();
            assert_eq!(n, 9);
            assert_eq!(std::fs::read(&at).unwrap(), b"stream me");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn previews_avoid_collisions_and_reject_non_utf8_edit() {
        store_preview("dup".into(), "/a.txt".into(), Arc::new(Preview { diff: "+a".into(), note: None }));
        store_preview("dup".into(), "/b.txt".into(), Arc::new(Preview { diff: "+b".into(), note: None }));
        assert_eq!(preview_for("dup", "/a.txt").unwrap().diff, "+a");
        assert_eq!(preview_for("dup", "/b.txt").unwrap().diff, "+b");
        assert_eq!(preview("dup").unwrap().diff, "+b", "preview(call_id) returns the newest entry");

        // Updating the same (call_id, path) replaces the stale preview.
        store_preview("dup".into(), "/a.txt".into(), Arc::new(Preview { diff: "+a2".into(), note: None }));
        assert_eq!(preview_for("dup", "/a.txt").unwrap().diff, "+a2");

        // Non-UTF-8 file must be flagged in request_preview just like edit_file rejects it.
        let path = std::env::temp_dir().join(format!("termai-nonutf8-{}", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"hello\xffworld\n").unwrap();
        let cid = format!("nonutf8-{}", uuid::Uuid::new_v4());
        let call = ToolCall {
            id: cid.clone(),
            name: "edit_file".into(),
            args: serde_json::json!({"old_text": "hello", "new_text": "hi"}),
        };
        let ctx = egui::Context::default();
        request_preview(call, Host::Local, path.to_string_lossy().into_owned(), ctx);
        let mut got = None;
        for _ in 0..100 {
            if let Some(p) = preview(&cid) {
                got = Some(p);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let p = got.expect("preview should complete");
        assert!(p.note.as_deref().is_some_and(|n| n.contains("not UTF-8")), "{:?}", p.note);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn myers_diff_handles_large_files_with_edits_at_both_ends() {
        let a_owned: Vec<String> = (0..5000).map(|i| format!("line {i}")).collect();
        let mut b_owned = a_owned.clone();
        b_owned[2] = "LINE TWO EDITED".into();
        b_owned[4997] = "LINE 4997 EDITED".into();
        let a: Vec<&str> = a_owned.iter().map(String::as_str).collect();
        let b: Vec<&str> = b_owned.iter().map(String::as_str).collect();
        let ops = line_ops(&a, &b);

        let dels = ops.iter().filter(|(o, _)| *o == Op::Del).count();
        let adds = ops.iter().filter(|(o, _)| *o == Op::Add).count();
        let same = ops.iter().filter(|(o, _)| *o == Op::Same).count();
        assert_eq!((dels, adds, same), (2, 2, 4998), "must not fall back to deleting the whole middle");

        // Reconstruction invariant: Same+Del == a, Same+Add == b.
        let rec_a: Vec<&str> = ops.iter().filter(|(o, _)| *o != Op::Add).map(|(_, s)| *s).collect();
        let rec_b: Vec<&str> = ops.iter().filter(|(o, _)| *o != Op::Del).map(|(_, s)| *s).collect();
        assert_eq!(rec_a, a);
        assert_eq!(rec_b, b);
    }

    #[cfg(unix)]
    #[test]
    fn copy_rejects_fifo_without_hanging() {
        let dir = std::env::temp_dir().join(format!("termai-fifo-copy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("pipe");
        let dst = dir.join("out.txt");
        let c_path = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        let rt = crate::session::runtime();
        let err = rt
            .block_on(copy(&Host::Local, fifo.to_str().unwrap(), &Host::Local, dst.to_str().unwrap()))
            .unwrap_err();
        assert!(err.contains("not a regular file"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
