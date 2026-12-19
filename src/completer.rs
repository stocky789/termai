//! Completion at run time, per session: the caches behind the engine (complete.rs),
//! fetching what it asked for off the UI thread, and the per-input result cache.
//!
//! - Folder listings: `std::fs` on a worker thread for local tabs; SFTP over the
//!   session's SSH connection for remote ones (one lightweight SFTP channel per
//!   session, `ls` over an exec channel when the server has no SFTP).
//! - Dynamic lists (git branches, services, containers, processes, users, ssh
//!   hosts…): local commands run hidden with a timeout; for SSH, a separate exec
//!   channel on the existing connection (never typed into the person's shell).
//! - Remote fetches wait ~80 ms of quiet first (debounce); results are kept ~10 s;
//!   failures are cached as empty (silently).

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use russh::ChannelMsg;
use russh_sftp::client::SftpSession;

use crate::cmdspec::Shell;
use crate::complete::{self, Completion, Dyn, DynItem, Entry, Sources, Want};
use crate::session::{runtime, SshHandle};
use crate::vault::{Host, RecentDir};

/// How long a listing or list is used before it's fetched again.
const FRESH: Duration = Duration::from_secs(10);
/// Quiet time before a remote fetch starts.
const DEBOUNCE: f64 = 0.08;
/// Longest a fetch may take.
const TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Default)]
struct Cache {
    /// Bumped whenever something lands (invalidates the cached result).
    gen: u64,
    dirs: HashMap<String, Vec<Entry>>,
    dynamic: HashMap<Want, Vec<DynItem>>,
    fetched: HashMap<Want, Instant>,
    inflight: HashSet<Want>,
    /// The remote home folder (SFTP `realpath .`).
    home: Option<String>,
    home_asked: bool,
    /// Demo data: never fetched.
    pinned: bool,
}

type SftpCell = Arc<tokio::sync::Mutex<Option<Arc<SftpSession>>>>;

/// What the completer needs to know about the session this frame.
pub struct Env<'a> {
    pub shell: Shell,
    pub local: bool,
    pub ssh: &'a Arc<Mutex<Option<SshHandle>>>,
    pub cwd: Option<&'a str>,
    pub history: &'a [String],
    pub hosts: &'a [Host],
    /// egui time (seconds), for the debounce.
    pub now: f64,
}

/// Per-session completion state (lives in `ViewState`).
#[derive(Default)]
pub struct Completer {
    shared: Arc<Mutex<Cache>>,
    sftp: SftpCell,
    /// (input, caret, cache generation) the result was computed for.
    key: Option<(String, usize, u64)>,
    pub result: Completion,
    /// Selected row.
    pub sel: usize,
    /// The list was shown last frame (keys go to it).
    pub open: bool,
    /// Esc closed the list for the word starting here.
    pub dismissed: Option<usize>,
    /// The input came from history (↑) or was inserted: no list until the next edit.
    pub quiet: bool,
    /// Scroll the selected row into view next frame.
    pub scroll_to_sel: bool,
    /// The list's measured (name, description) widths for this result (complete_ui.rs).
    pub widths: Option<(f32, f32)>,
    /// Where the list was drawn last frame: pressing on it takes the keyboard focus away from
    /// the editor, and the list must stay up until the click lands (complete_ui.rs).
    pub rect: Option<egui::Rect>,
    wanted: HashMap<Want, f64>,
    /// This host's visited folders (from the vault, kept in step by the app).
    pub recent: Vec<RecentDir>,
    pub recent_loaded: bool,
    /// The shell folder last reported to the app.
    pub last_cwd: Option<String>,
}

impl Completer {
    /// Recomputes the completion for `input` / `caret` when either (or the caches)
    /// changed, and starts the fetches it asked for.
    pub fn update(&mut self, input: &str, caret: usize, env: &Env, ctx: &egui::Context) {
        let exes: &[String] = if env.local { exes(ctx) } else { &[] };
        let g = self.shared.lock().unwrap();
        let gen = g.gen * 2 + exes.is_empty() as u64;
        let same = matches!(&self.key, Some((i, c, k)) if i == input && *c == caret && *k == gen);
        if !same {
            let home = if env.local { local_home() } else { g.home.as_deref() };
            let win = (env.local && cfg!(windows)) || env.cwd.map(|c| c.as_bytes().get(1) == Some(&b':')).unwrap_or(false);
            let src = Sources {
                shell: env.shell,
                win,
                history: env.history,
                exes,
                dirs: &g.dirs,
                dynamic: &g.dynamic,
                recent: &self.recent,
                hosts: env.hosts,
                cwd: env.cwd,
                home,
                now: crate::vault::now_secs(),
            };
            let c = complete::complete(input, caret, &src);
            self.wanted.retain(|w, _| c.wants.contains(w));
            if !g.pinned {
                for w in &c.wants {
                    let fresh = g.fetched.get(w).map(|t| t.elapsed() < FRESH).unwrap_or(false);
                    if !fresh && !g.inflight.contains(w) {
                        self.wanted.entry(w.clone()).or_insert(env.now);
                    }
                }
            }
            let input_changed = self.key.as_ref().map(|k| k.0 != input).unwrap_or(true);
            if input_changed || c.replace.start != self.result.replace.start {
                self.sel = 0;
                self.scroll_to_sel = true;
            }
            if self.dismissed.is_some_and(|d| d != c.replace.start) {
                self.dismissed = None;
            }
            self.sel = self.sel.min(c.items.len().saturating_sub(1));
            self.result = c;
            self.widths = None;
            self.key = Some((input.to_string(), caret, gen));
        }
        let ask_home = !env.local && !g.pinned && g.home.is_none() && !g.home_asked;
        drop(g);
        if ask_home {
            self.fetch_home(env, ctx);
        }
        self.pump(env, ctx);
    }

    /// Whether the list should show (there's something, it wasn't closed).
    pub fn wants_open(&self) -> bool {
        !self.quiet && self.dismissed.is_none() && self.result.auto && !self.result.items.is_empty()
    }

    /// Esc: closed until the next word.
    pub fn dismiss(&mut self) {
        self.dismissed = Some(self.result.replace.start);
        self.open = false;
    }

    /// ↑ / ↓ in the open list (wraps around).
    pub fn step(&mut self, up: bool) {
        let n = self.result.items.len();
        if n == 0 {
            return;
        }
        self.sel = if up { (self.sel + n - 1) % n } else { (self.sel + 1) % n };
        self.scroll_to_sel = true;
    }

    /// New recent folders / vault hosts from the app: the next frame recomputes.
    pub fn set_context(&mut self, recent: Vec<RecentDir>) {
        self.recent = recent;
        self.key = None;
    }

    /// Demo/screenshot data is in use (the list shows without keyboard focus).
    pub fn is_demo(&self) -> bool {
        self.shared.lock().unwrap().pinned
    }

    /// Forget the cached result (after an accept, the input changes anyway).
    pub fn reset(&mut self) {
        self.key = None;
        self.sel = 0;
        self.dismissed = None;
        self.scroll_to_sel = true;
    }

    /// The home folder for display (`~`): the local one, or the remote one once known.
    pub fn home(&self, local: bool) -> Option<String> {
        if local {
            local_home().map(str::to_string)
        } else {
            self.shared.lock().unwrap().home.clone()
        }
    }

    /// Demo/screenshot data: listings, lists and a home folder that are never fetched.
    pub fn seed_demo(&mut self, dirs: Vec<(String, Vec<Entry>)>, dynamic: Vec<(Want, Vec<DynItem>)>, home: &str) {
        let mut g = self.shared.lock().unwrap();
        g.pinned = true;
        g.home = Some(home.to_string());
        g.dirs.extend(dirs);
        g.dynamic.extend(dynamic);
        g.gen += 1;
    }

    /// Starts the fetches that have waited out the debounce.
    fn pump(&mut self, env: &Env, ctx: &egui::Context) {
        if self.wanted.is_empty() {
            return;
        }
        let debounce = if env.local { 0.0 } else { DEBOUNCE };
        let due: Vec<Want> = self.wanted.iter().filter(|(_, t)| env.now - **t >= debounce).map(|(w, _)| w.clone()).collect();
        for w in due {
            self.wanted.remove(&w);
            self.fetch(w, env, ctx);
        }
        if !self.wanted.is_empty() {
            ctx.request_repaint_after(Duration::from_secs_f64(debounce));
        }
    }

    fn fetch(&self, w: Want, env: &Env, ctx: &egui::Context) {
        let shared = self.shared.clone();
        shared.lock().unwrap().inflight.insert(w.clone());
        let ctx = ctx.clone();
        let shell = env.shell;
        let done = move |w: Want, list: Option<Vec<Entry>>, items: Option<Vec<DynItem>>| {
            let mut g = shared.lock().unwrap();
            g.inflight.remove(&w);
            g.fetched.insert(w.clone(), Instant::now());
            match (&w, list, items) {
                (Want::Dir(p), Some(l), _) => {
                    g.dirs.insert(p.clone(), l);
                }
                (Want::Dir(p), None, _) => {
                    g.dirs.entry(p.clone()).or_default();
                }
                (_, _, items) => {
                    let items = items.unwrap_or_default();
                    g.dynamic.insert(w, items);
                }
            }
            g.gen += 1;
            drop(g);
            ctx.request_repaint();
        };
        if env.local {
            std::thread::spawn(move || match &w {
                Want::Dir(p) => {
                    let l = list_local(p);
                    done(w, Some(l), None);
                }
                Want::Dyn(d, cwd) => {
                    let items = run_local(*d, cwd.as_deref(), shell);
                    done(w, None, Some(items));
                }
            });
            return;
        }
        let ssh = env.ssh.lock().unwrap().clone();
        let Some(ssh) = ssh else {
            done(w, None, None);
            return;
        };
        let sftp = self.sftp.clone();
        let home = self.shared.lock().unwrap().home.clone();
        runtime().spawn(async move {
            match &w {
                Want::Dir(p) => {
                    let l = tokio::time::timeout(TIMEOUT, list_remote(&ssh, &sftp, p, home.as_deref(), shell)).await.ok().flatten();
                    done(w, l, None);
                }
                Want::Dyn(d, cwd) => {
                    let items = match remote_dyn_command(*d, cwd.as_deref(), shell) {
                        Some(cmd) => tokio::time::timeout(TIMEOUT, ssh_exec(&ssh, cmd)).await.ok().flatten().map(|out| complete::parse_dyn(*d, &out)),
                        None => None,
                    };
                    done(w, None, items);
                }
            }
        });
    }

    /// Learns the remote home folder (for `~` and the breadcrumb).
    fn fetch_home(&self, env: &Env, ctx: &egui::Context) {
        let ssh = env.ssh.lock().unwrap().clone();
        let Some(ssh) = ssh else { return };
        self.shared.lock().unwrap().home_asked = true;
        let shared = self.shared.clone();
        let sftp = self.sftp.clone();
        let ctx = ctx.clone();
        runtime().spawn(async move {
            let home = tokio::time::timeout(TIMEOUT, async {
                let s = open_sftp(&ssh, &sftp).await?;
                s.canonicalize(".").await.ok().map(|h| from_sftp_path(&h.to_string()))
            })
            .await
            .ok()
            .flatten();
            if let Some(h) = home {
                let mut g = shared.lock().unwrap();
                g.home = Some(h);
                g.gen += 1;
                drop(g);
                ctx.request_repaint();
            }
        });
    }
}

/// The shell a session's command line is for: the hooks' report when there is one,
/// else (local) the configured program or (SSH) the host's OS hint.
pub fn detect_shell(local: bool, hooks: Option<&str>, os_hint: &str, local_shell: &str) -> Shell {
    match hooks {
        Some("pwsh" | "powershell") => return Shell::PowerShell,
        Some("cmd") => return Shell::Cmd,
        Some(_) => return Shell::Posix,
        None => {}
    }
    if local {
        let prog = local_shell.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let base = prog.rsplit(['/', '\\']).next().unwrap_or(&prog).trim_end_matches(".exe").to_string();
        return match base.as_str() {
            "pwsh" | "powershell" => Shell::PowerShell,
            "cmd" => Shell::Cmd,
            "" if cfg!(windows) => Shell::PowerShell,
            _ => Shell::Posix,
        };
    }
    let os = os_hint.to_ascii_lowercase();
    if os.contains("windows") {
        Shell::PowerShell
    } else {
        Shell::Posix
    }
}

// ---------------------------------------------------------------------
// Local
// ---------------------------------------------------------------------

/// The local home folder, `/` separators.
pub fn local_home() -> Option<&'static str> {
    static HOME: OnceLock<Option<String>> = OnceLock::new();
    HOME.get_or_init(|| directories::UserDirs::new().map(|d| d.home_dir().to_string_lossy().replace('\\', "/"))).as_deref()
}

/// Programs on PATH (scanned once, in the background; empty until then).
fn exes(ctx: &egui::Context) -> &'static [String] {
    static EXES: OnceLock<Vec<String>> = OnceLock::new();
    static STARTED: AtomicBool = AtomicBool::new(false);
    if let Some(v) = EXES.get() {
        return v;
    }
    if !STARTED.swap(true, Ordering::SeqCst) {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = EXES.set(scan_path());
            ctx.request_repaint();
        });
    }
    &[]
}

fn scan_path() -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    let exts: Vec<String> = if cfg!(windows) {
        let pe = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        let mut v: Vec<String> = pe.split(';').filter(|e| !e.is_empty()).map(|e| e.to_ascii_lowercase()).collect();
        v.push(".ps1".into());
        v
    } else {
        vec![]
    };
    let Some(path) = std::env::var_os("PATH") else { return out };
    for dir in std::env::split_paths(&path) {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let cmd = if cfg!(windows) {
                let lower = name.to_ascii_lowercase();
                match exts.iter().find(|x| lower.ends_with(x.as_str())) {
                    Some(x) => name[..name.len() - x.len()].to_string(),
                    None => continue,
                }
            } else {
                if !is_executable(&e) {
                    continue;
                }
                name
            };
            if cmd.is_empty() || cmd.starts_with('.') {
                continue;
            }
            if seen.insert(cmd.to_ascii_lowercase()) {
                out.push(cmd);
            }
            if out.len() > 20_000 {
                return out;
            }
        }
    }
    out.sort_by_key(|a| a.to_ascii_lowercase());
    out
}

#[cfg(unix)]
fn is_executable(e: &std::fs::DirEntry) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(e.path()).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(_e: &std::fs::DirEntry) -> bool {
    true
}

fn list_local(path: &str) -> Vec<Entry> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(if path.ends_with(':') { format!("{path}/") } else { path.to_string() }) else { return out };
    for e in rd.flatten().take(5000) {
        let name = e.file_name().to_string_lossy().to_string();
        let ft = e.file_type().ok();
        let link = ft.map(|t| t.is_symlink()).unwrap_or(false);
        let dir = ft.map(|t| t.is_dir()).unwrap_or(false) || (link && std::fs::metadata(e.path()).map(|m| m.is_dir()).unwrap_or(false));
        // PATH scanning counts every file as a program on Windows; listings don't (the
        // engine goes by extension there).
        let exec = cfg!(unix) && !dir && is_executable(&e);
        out.push(Entry { name, dir, exec, hidden: hidden_attr(&e) });
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Windows hidden or system attribute.
#[cfg(windows)]
fn hidden_attr(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().map(|m| m.file_attributes() & 0x6 != 0).unwrap_or(false)
}

#[cfg(not(windows))]
fn hidden_attr(_e: &std::fs::DirEntry) -> bool {
    false
}

/// Runs a program hidden (no console window), without stdin, for at most `timeout`.
fn run_prog(prog: &str, args: &[&str], cwd: Option<&str>, timeout: Duration) -> Option<String> {
    let mut c = std::process::Command::new(prog);
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    if let Some(d) = cwd.filter(|d| std::path::Path::new(d).is_dir()) {
        c.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = c.spawn().ok()?;
    let out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out.take(4 << 20).read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    reader.join().ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

const PS_SERVICES: &str = "Get-Service | ForEach-Object { $_.Name + '|' + $_.Status + '|' + $_.DisplayName }";
const PS_SSH_CONFIG: &str = "Get-Content -LiteralPath (Join-Path $HOME '.ssh/config') -ErrorAction SilentlyContinue";

fn git_args(d: Dyn) -> &'static [&'static str] {
    match d {
        Dyn::GitBranch => &["for-each-ref", "--format=%(refname)", "refs/heads", "refs/remotes"],
        Dyn::GitRef => &["for-each-ref", "--format=%(refname)", "refs/heads", "refs/tags", "refs/remotes"],
        _ => &["remote"],
    }
}

fn run_local(d: Dyn, cwd: Option<&str>, shell: Shell) -> Vec<DynItem> {
    let t = Duration::from_secs(3);
    let out = match d {
        Dyn::GitBranch | Dyn::GitRef | Dyn::GitRemote => run_prog("git", git_args(d), cwd, t),
        Dyn::Container => run_prog("docker", &["ps", "-a", "--format", "{{.Names}}|{{.Image}}|{{.Status}}"], None, t),
        Dyn::Image => run_prog("docker", &["images", "--format", "{{.Repository}}:{{.Tag}}"], None, t),
        Dyn::SshHosts => local_home().and_then(|h| std::fs::read_to_string(format!("{h}/.ssh/config")).ok()),
        _ if cfg!(windows) => match d {
            Dyn::Service => run_prog("powershell.exe", &["-NoProfile", "-NonInteractive", "-EncodedCommand", &encode_ps(PS_SERVICES)], None, Duration::from_secs(6)),
            Dyn::Process => run_prog("tasklist", &["/fo", "csv", "/nh"], None, t),
            _ => None,
        },
        _ => remote_dyn_command(d, None, shell).and_then(|cmd| run_prog("sh", &["-c", &cmd], cwd, t)),
    };
    out.map(|o| complete::parse_dyn(d, &o)).unwrap_or_default()
}

// ---------------------------------------------------------------------
// SSH
// ---------------------------------------------------------------------

/// The command that prints a dynamic list on the server (run over an exec channel).
fn remote_dyn_command(d: Dyn, cwd: Option<&str>, shell: Shell) -> Option<String> {
    let win = shell != Shell::Posix;
    let q = |s: &str| if win { format!("\"{s}\"") } else { complete::quote(s, Shell::Posix) };
    let git = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|a| if a.contains('(') { q(a) } else { a.to_string() }).collect();
        match cwd {
            Some(c) => format!("git -C {} {}", q(c), args.join(" ")),
            None => format!("git {}", args.join(" ")),
        }
    };
    let ps = |script: &str| format!("powershell -NoProfile -NonInteractive -EncodedCommand {}", encode_ps(script));
    Some(match d {
        Dyn::GitBranch | Dyn::GitRef | Dyn::GitRemote => git(git_args(d)),
        Dyn::Container => format!("docker ps -a --format {}", q("{{.Names}}|{{.Image}}|{{.Status}}")),
        Dyn::Image => format!("docker images --format {}", q("{{.Repository}}:{{.Tag}}")),
        Dyn::Service if win => ps(PS_SERVICES),
        Dyn::Service => "systemctl list-units --type=service --all --no-legend --plain --no-pager 2>/dev/null".into(),
        Dyn::Process if win => "tasklist /fo csv /nh".into(),
        Dyn::Process => "ps -eo pid=,user=,comm=".into(),
        Dyn::SshHosts if win => ps(PS_SSH_CONFIG),
        Dyn::SshHosts => "cat ~/.ssh/config 2>/dev/null".into(),
        _ if win => return None,
        Dyn::User => "cut -d: -f1 /etc/passwd".into(),
        Dyn::Group => "cut -d: -f1 /etc/group".into(),
        Dyn::Interface => "ls /sys/class/net".into(),
    })
}

/// Runs a command over a new exec channel on the session's connection; its stdout.
async fn ssh_exec(ssh: &SshHandle, cmd: String) -> Option<String> {
    let mut ch = ssh.channel_open_session().await.ok()?;
    ch.exec(true, cmd).await.ok()?;
    let mut out = Vec::new();
    while let Some(msg) = ch.wait().await {
        match msg {
            ChannelMsg::Data { data } => {
                out.extend_from_slice(&data);
                if out.len() > 4 << 20 {
                    break;
                }
            }
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    let _ = ch.close().await;
    Some(String::from_utf8_lossy(&out).into_owned())
}

async fn open_sftp(ssh: &SshHandle, cell: &SftpCell) -> Option<Arc<SftpSession>> {
    let mut g = cell.lock().await;
    if let Some(s) = g.as_ref() {
        return Some(s.clone());
    }
    let ch = ssh.channel_open_session().await.ok()?;
    ch.request_subsystem(true, "sftp").await.ok()?;
    let s = Arc::new(SftpSession::new(ch.into_stream()).await.ok()?);
    *g = Some(s.clone());
    Some(s)
}

/// `/C:/Users/me` (Windows OpenSSH) → `C:/Users/me`.
fn from_sftp_path(p: &str) -> String {
    let b = p.as_bytes();
    if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        p[1..].to_string()
    } else {
        p.to_string()
    }
}

/// `C:/Users/me` → `/C:/Users/me` for Windows OpenSSH's SFTP server.
fn to_sftp_path(p: &str) -> String {
    let b = p.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        format!("/{p}")
    } else {
        p.to_string()
    }
}

async fn list_remote(ssh: &SshHandle, cell: &SftpCell, path: &str, home: Option<&str>, shell: Shell) -> Option<Vec<Entry>> {
    let sftp = open_sftp(ssh, cell).await;
    // `~/x` before the home folder is known.
    let path = match path.strip_prefix('~') {
        Some(rest) => {
            let h = match (home, sftp.as_ref()) {
                (Some(h), _) => h.to_string(),
                (None, Some(s)) => from_sftp_path(&s.canonicalize(".").await.ok()?.to_string()),
                (None, None) => return None,
            };
            complete::normalize(&format!("{h}/{rest}"))
        }
        None => path.to_string(),
    };
    let Some(s) = sftp else {
        // No SFTP on this server: `ls` over an exec channel (POSIX shells only).
        if shell != Shell::Posix {
            return None;
        }
        // -F marks folders `/` and programs `*`; -L follows links to what they point at.
        let out = ssh_exec(ssh, format!("ls -1ALF -- {}", complete::quote(&path, Shell::Posix))).await?;
        return Some(out.lines().filter(|l| !l.is_empty()).map(ls_entry).collect());
    };
    let target = to_sftp_path(&path);
    let mut out = vec![];
    let mut links = 0;
    for e in s.read_dir(target.as_str()).await.ok()? {
        let name = e.file_name().to_string();
        if name == "." || name == ".." {
            continue;
        }
        let md = e.metadata();
        let mut dir = md.is_dir();
        let mut mode = md.permissions;
        if md.is_symlink() {
            // A link's own mode is 0777: what it points at decides.
            mode = None;
            if links < 64 {
                links += 1;
                let full = if target.ends_with('/') { format!("{target}{name}") } else { format!("{target}/{name}") };
                if let Ok(m) = s.metadata(full).await {
                    dir = m.is_dir();
                    mode = m.permissions;
                }
            }
        }
        let exec = !dir && mode.is_some_and(|m| m & 0o111 != 0);
        out.push(Entry { name, dir, exec, hidden: false });
        if out.len() >= 5000 {
            break;
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Some(out)
}

/// A line of `ls -1ALF`: the name without its type mark (`/` folder, `*` program,
/// `|` pipe, `=` socket, `@` broken link).
fn ls_entry(l: &str) -> Entry {
    let (name, mark) = match l.char_indices().last() {
        Some((i, c @ ('/' | '*' | '|' | '=' | '@'))) => (&l[..i], Some(c)),
        _ => (l, None),
    };
    Entry { name: name.to_string(), dir: mark == Some('/'), exec: mark == Some('*'), hidden: false }
}

/// PowerShell's -EncodedCommand: base64 of the UTF-16LE script (no quoting trouble
/// whichever shell the server starts).
fn encode_ps(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    base64(&bytes)
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_encoded_command() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(encode_ps("a"), "YQA=");
    }

    #[test]
    fn detects_the_shell() {
        assert_eq!(detect_shell(true, None, "", "pwsh.exe"), Shell::PowerShell);
        assert_eq!(detect_shell(true, None, "", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe -NoLogo"), Shell::PowerShell);
        assert_eq!(detect_shell(true, None, "", "cmd.exe"), Shell::Cmd);
        assert_eq!(detect_shell(true, None, "", "/bin/zsh"), Shell::Posix);
        assert_eq!(detect_shell(false, Some("pwsh"), "ubuntu", ""), Shell::PowerShell);
        assert_eq!(detect_shell(false, Some("bash"), "windows", ""), Shell::Posix);
        assert_eq!(detect_shell(false, None, "Windows Server", ""), Shell::PowerShell);
        assert_eq!(detect_shell(false, None, "debian", ""), Shell::Posix);
    }

    #[test]
    fn remote_commands_per_shell() {
        assert_eq!(remote_dyn_command(Dyn::GitBranch, Some("/srv/my app"), Shell::Posix).unwrap(), "git -C '/srv/my app' for-each-ref '--format=%(refname)' refs/heads refs/remotes");
        assert_eq!(remote_dyn_command(Dyn::GitRemote, Some("C:/src"), Shell::PowerShell).unwrap(), "git -C \"C:/src\" remote");
        assert!(remote_dyn_command(Dyn::Service, None, Shell::Cmd).unwrap().starts_with("powershell -NoProfile"));
        assert_eq!(remote_dyn_command(Dyn::User, None, Shell::Cmd), None);
        assert_eq!(from_sftp_path("/C:/Users/me"), "C:/Users/me");
        assert_eq!(to_sftp_path("C:/Users/me"), "/C:/Users/me");
        assert_eq!(to_sftp_path("/home/me"), "/home/me");
    }

    #[test]
    fn lists_a_local_folder() {
        let dir = std::env::temp_dir().join(format!("termai-complete-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("sub dir"));
        let _ = std::fs::write(dir.join("file.txt"), b"x");
        let l = list_local(&dir.to_string_lossy().replace('\\', "/"));
        assert!(l.iter().any(|e| e.name == "sub dir" && e.dir));
        assert!(l.iter().any(|e| e.name == "file.txt" && !e.dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
