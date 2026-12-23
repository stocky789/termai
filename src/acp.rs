//! Agent Client Protocol (ACP) client: runs a coding agent such as Claude Code,
//! Codex (ChatGPT) or Antigravity (Google) as a child process and talks JSON-RPC to it over
//! stdin/stdout. TermAI offers the agent a terminal and file access, and both
//! act on the session's machine: over SSH (exec channels and SFTP) for a server,
//! or on this computer for a local shell.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

fn lock_or_recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Maximum number of finished/released jobs retained in `Shared::jobs` for UI display.
const MAX_RETAINED_FINISHED_JOBS: usize = 32;
/// Maximum time `terminal/wait_for_exit` waits before timing out and releasing its thread.
const WAIT_FOR_EXIT_TIMEOUT: Duration = Duration::from_secs(60 * 60);

use eframe::egui;
use russh::ChannelMsg;
use serde_json::{json, Value};

use crate::session::{runtime, SshHandle};

pub const PROTOCOL_VERSION: u64 = 1;

/// Where the agent's commands and file edits happen.
#[derive(Clone)]
pub enum Target {
    Ssh(SshHandle),
    Local,
}

#[derive(Debug, Clone)]
pub struct PermOption {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// One entry of a mode, model or option list the agent offers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// A setting the agent exposes (ACP session config options): a list to pick from.
/// `category` is "mode", "model", "thought_level" or the agent's own word.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigOption {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub current: String,
    pub choices: Vec<Choice>,
}

/// Everything the agent lets the person change during a session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Controls {
    pub modes: Vec<Choice>,
    pub mode: String,
    pub models: Vec<Choice>,
    pub model: String,
    pub options: Vec<ConfigOption>,
}

/// A slash command the agent advertises (available_commands_update).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    pub hint: String,
}

#[derive(Debug)]
pub enum AcpEvent {
    /// The agent is ready (its name, when it told us).
    Ready(String),
    /// What the agent lets the person change (modes, models, options).
    Controls(Controls),
    ModeChanged(String),
    ModelChanged(String),
    OptionsChanged(Vec<ConfigOption>),
    Commands(Vec<SlashCommand>),
    /// Context used / context size in tokens, and the cost so far when the agent says.
    Usage { used: u64, size: u64, cost: Option<String> },
    Chunk(String),
    Thought(String),
    ToolCall { id: String, title: String, kind: String, status: String, text: String, terminal: Option<String> },
    ToolUpdate { id: String, title: Option<String>, status: Option<String>, text: Option<String>, terminal: Option<String> },
    Plan(Vec<(String, String)>),
    /// `tool`: the short name when it asks for one of TermAI's own tools (`mcp__termai__*`),
    /// else empty. `kind`: normalized ACP tool kind (`read`, `search`, `think`, `fetch`,
    /// `edit`, `delete`, `execute`, …), or empty if unspecified. `file`: for read_file /
    /// edit_file / write_file, the call (its id is the tool call's, which also keys the diff
    /// preview in `agent_files`). `web`: true when the agent asks to search the web or fetch a URL.
    Permission { request: Value, title: String, command: String, options: Vec<PermOption>, tool: String, kind: String, file: Option<crate::ai::ToolCall>, web: bool },
    /// A command started on the session's machine for the agent (`tool_call`: the agent's
    /// tool call it runs for, when known — TermAI's run_command tool).
    Command { terminal: String, command: String, tool_call: Option<String> },
    /// The agent asked for a command while the visible shell was idle: the window
    /// types it into the live shell and feeds the shell's output into the job, or
    /// hands it back with `AcpClient::run_hidden` when the shell got busy meanwhile.
    RunInShell(ShellRun),
    /// One of TermAI's credential tools (ask_secret, request_credentials, send_secret):
    /// the window shows the secure card or types a stored secret, then answers `reply`.
    Credential(CredCall),
    /// One of TermAI's thread tools (list_threads, run_in_thread, message_thread, …):
    /// the window does it across its sessions, then answers `reply` (crosstalk.rs).
    Cross(CrossCall),
    TurnDone(String),
    Error { message: String, retry_gap: Option<usize> },
    Exited(String),
}

/// Output of one command the agent ran, shared with the window for live display.
#[derive(Default)]
pub struct Job {
    pub command: String,
    pub output: Mutex<String>,
    pub truncated: Mutex<bool>,
    /// (exit code, signal) once finished.
    pub exit: Mutex<Option<(Option<i64>, Option<String>)>>,
    done: Condvar,
    kill: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    limit: usize,
    /// Typed into the person's visible shell (else it runs on a hidden channel).
    pub in_shell: std::sync::atomic::AtomicBool,
    /// Bytes for the command's stdin (hidden channels): what a credential card types.
    input: Mutex<Option<tokio::sync::mpsc::UnboundedSender<Vec<u8>>>>,
    /// Notes for the agent about what happened at its prompts ("[TermAI: the person
    /// entered the password at the 'sudo' prompt]"), after the output.
    notes: Mutex<Vec<String>>,
    began: std::sync::OnceLock<std::time::Instant>,
    /// How often its output changed, and when it last did.
    prints: AtomicU64,
    printed: Mutex<Option<std::time::Instant>>,
    /// `prints` (plus one) when its prompt was last answered or dismissed: the same prompt
    /// isn't asked again until the command prints more.
    answered: AtomicU64,
    /// The person has a secure card open for it now.
    pub card: AtomicBool,
    /// A full-screen program shows (visible shell; the output is then its screen).
    pub full_screen: AtomicBool,
}

/// An agent command meant for the person's visible shell (see `AcpEvent::RunInShell`).
pub struct ShellRun {
    pub terminal: String,
    pub job: Arc<Job>,
    /// What to type into the shell (`cd <dir> && ` only when the agent named a server folder).
    pub line: String,
    /// The same command for a hidden exec channel, if the shell can't take it.
    pub hidden_line: String,
    /// Fires when the agent kills or releases the terminal (→ Ctrl+C in the shell).
    pub kill: tokio::sync::oneshot::Receiver<()>,
}

/// A coding agent's credential tool call, for the window (see `AcpEvent::Credential`).
pub struct CredCall {
    /// "ask_secret", "request_credentials" or "send_secret".
    pub tool: String,
    pub args: Value,
    /// The command to type into (its terminal id and job), when the agent started one.
    pub job: Option<(String, Arc<Job>)>,
    /// Gets the tool's result (JSON text, never a secret).
    pub reply: mpsc::Sender<String>,
}

/// A coding agent's thread-tool call, for the window (see `AcpEvent::Cross`).
pub struct CrossCall {
    pub tool: String,
    pub args: Value,
    /// The agent's tool call it answers (its row in the conversation), when known.
    pub tool_call: Option<String>,
    /// Gets (ok, the text for the model).
    pub reply: mpsc::Sender<(bool, String)>,
}

impl std::fmt::Debug for CrossCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrossCall").field("tool", &self.tool).finish()
    }
}

impl std::fmt::Debug for CredCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredCall").field("tool", &self.tool).field("job", &self.job.as_ref().map(|j| &j.0)).finish()
    }
}

impl std::fmt::Debug for ShellRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShellRun").field("terminal", &self.terminal).field("line", &self.line).finish()
    }
}

impl Job {
    fn touch(&self) {
        *lock_or_recover(&self.printed) = Some(std::time::Instant::now());
        self.prints.fetch_add(1, Ordering::SeqCst);
    }
    /// How long it has printed nothing.
    pub fn quiet(&self) -> Duration {
        let last = *lock_or_recover(&self.printed);
        last.or(self.began.get().copied()).map(|t| t.elapsed()).unwrap_or_default()
    }
    /// Its prompt was answered or dismissed.
    pub fn mark_answered(&self) {
        self.answered.store(self.prints.load(Ordering::SeqCst) + 1, Ordering::SeqCst);
    }
    pub fn prompt_answered(&self) -> bool {
        self.answered.load(Ordering::SeqCst) == self.prints.load(Ordering::SeqCst) + 1
    }
    /// The last line it printed, while the cursor is still on it.
    fn open_line(&self) -> String {
        let o = lock_or_recover(&self.output);
        o.rsplit(['\n', '\r']).next().unwrap_or("").trim().to_string()
    }
    /// Replaces the whole output (the shell's block output, re-read as it grows).
    pub fn set_output(&self, s: &str) {
        let sliced = if self.limit > 0 && s.len() > self.limit {
            let mut cut = s.len() - self.limit;
            while !s.is_char_boundary(cut) {
                cut += 1;
            }
            &s[cut..]
        } else {
            s
        };
        let mut o = lock_or_recover(&self.output);
        if *o == sliced {
            return;
        }
        self.touch();
        if sliced.len() < s.len() {
            *lock_or_recover(&self.truncated) = true;
        }
        *o = sliced.to_string();
    }
    pub fn finished(&self) -> bool {
        lock_or_recover(&self.exit).is_some()
    }
    /// Adds a note the agent reads after the output (never a secret).
    pub fn note(&self, n: &str) {
        lock_or_recover(&self.notes).push(n.to_string());
    }
    /// Types into the command's stdin (hidden channels); false when it can't take input.
    /// The buffer is zeroed after it is written.
    pub fn send_input(&self, bytes: Vec<u8>) -> bool {
        if self.finished() {
            let mut b = bytes;
            crate::credentials::wipe_bytes(&mut b);
            return false;
        }
        match lock_or_recover(&self.input).as_ref() {
            Some(tx) => match tx.send(bytes) {
                Ok(()) => true,
                Err(e) => {
                    let mut b = e.0;
                    crate::credentials::wipe_bytes(&mut b);
                    false
                }
            },
            None => {
                let mut b = bytes;
                crate::credentials::wipe_bytes(&mut b);
                false
            }
        }
    }
    /// Whether it runs where TermAI can type into it.
    pub fn takes_input(&self) -> bool {
        !self.finished() && (self.in_shell.load(Ordering::SeqCst) || lock_or_recover(&self.input).is_some())
    }
    /// The output as the agent reads it: secrets a program echoed are redacted, and
    /// TermAI's notes follow.
    pub fn output_for_agent(&self) -> String {
        self.output_since("", 0)
    }
    /// What it printed so far (secrets redacted), and how many notes it has.
    fn seen(&self) -> (String, usize) {
        let out = lock_or_recover(&self.output).clone();
        (crate::credentials::redact(&out).trim_end().to_string(), lock_or_recover(&self.notes).len())
    }
    /// `output_for_agent` without what `seen` had returned before.
    fn output_since(&self, before: &str, notes: usize) -> String {
        let out = lock_or_recover(&self.output).clone();
        let out = crate::credentials::redact(&out);
        let mut t = out.strip_prefix(before).map(|n| n.trim_start_matches(['\r', '\n'])).unwrap_or(&out).to_string();
        for n in lock_or_recover(&self.notes).iter().skip(notes) {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str(n);
        }
        t
    }
    pub fn push(&self, s: &str) {
        if s.is_empty() {
            return;
        }
        let mut o = lock_or_recover(&self.output);
        o.push_str(s);
        self.touch();
        if self.limit > 0 && o.len() > self.limit {
            let mut cut = o.len() - self.limit;
            while !o.is_char_boundary(cut) {
                cut += 1;
            }
            o.drain(..cut);
            *lock_or_recover(&self.truncated) = true;
        }
    }
    pub fn finish(&self, code: Option<i64>, signal: Option<String>) {
        let mut e = lock_or_recover(&self.exit);
        if e.is_none() {
            *e = Some((code, signal));
        }
        self.done.notify_all();
    }
    /// Waits up to `timeout` for the job to finish, waking early and returning `None`
    /// when `closed` becomes true (session dropped or agent exited) or on timeout.
    fn wait_for_exit(&self, closed: &AtomicBool, timeout: Duration) -> Option<(Option<i64>, Option<String>)> {
        let until = std::time::Instant::now() + timeout;
        let mut e = lock_or_recover(&self.exit);
        while e.is_none() {
            if closed.load(Ordering::SeqCst) {
                return None;
            }
            let now = std::time::Instant::now();
            if now >= until {
                return None;
            }
            let step = (until - now).min(Duration::from_secs(1));
            e = self.done.wait_timeout(e, step).unwrap_or_else(|err| err.into_inner()).0;
        }
        e.clone()
    }
    /// Waits at most `d` for the command to end; true when it has.
    fn wait_timeout(&self, d: Duration) -> bool {
        let until = std::time::Instant::now() + d;
        let mut e = lock_or_recover(&self.exit);
        while e.is_none() {
            let now = std::time::Instant::now();
            if now >= until {
                return false;
            }
            e = self.done.wait_timeout(e, until - now).unwrap_or_else(|err| err.into_inner()).0;
        }
        true
    }
    fn exit_json(&self) -> Value {
        match &*lock_or_recover(&self.exit) {
            Some((c, s)) => json!({"exitCode": c, "signal": s}),
            None => Value::Null,
        }
    }
}

/// Bounded store for ACP terminal jobs: active jobs stay tracked while running,
/// and oldest finished/released jobs beyond `MAX_RETAINED_FINISHED_JOBS` are evicted.
#[derive(Default)]
struct JobStore {
    map: HashMap<String, Arc<Job>>,
    order: VecDeque<String>,
}

impl JobStore {
    fn insert(&mut self, key: String, job: Arc<Job>) {
        if self.map.insert(key.clone(), job).is_none() {
            self.order.push_back(key);
        }
        self.prune();
    }

    fn get(&self, key: &str) -> Option<&Arc<Job>> {
        self.map.get(key)
    }

    fn remove(&mut self, key: &str) -> Option<Arc<Job>> {
        self.map.remove(key)
    }

    fn values(&self) -> impl Iterator<Item = &Arc<Job>> {
        self.map.values()
    }

    fn iter(&self) -> impl Iterator<Item = (&String, &Arc<Job>)> {
        self.map.iter()
    }

    fn evict_where<F>(&mut self, to_drop: &mut usize, mut pred: F)
    where
        F: FnMut(&str, &Job) -> bool,
    {
        if *to_drop == 0 {
            return;
        }
        let mut kept = VecDeque::with_capacity(self.order.len());
        while let Some(k) = self.order.pop_front() {
            if *to_drop > 0 && self.map.get(&k).is_some_and(|j| pred(&k, j)) {
                self.map.remove(&k);
                *to_drop -= 1;
                continue;
            }
            kept.push_back(k);
        }
        self.order = kept;
    }

    fn prune(&mut self) {
        self.order.retain(|k| self.map.contains_key(k));
        let finished_count = self.map.iter().filter(|(k, j)| j.finished() || k.starts_with("released-")).count();
        if finished_count <= MAX_RETAINED_FINISHED_JOBS {
            return;
        }
        let mut to_drop = finished_count - MAX_RETAINED_FINISHED_JOBS;
        // Evict UI-only `released-*` entries first (finished, then any still winding down)
        // so agent-owned `term-*` and MCP `run_command` jobs keep their output as long as possible.
        self.evict_where(&mut to_drop, |k, j| k.starts_with("released-") && j.finished());
        self.evict_where(&mut to_drop, |k, _| k.starts_with("released-"));
        self.evict_where(&mut to_drop, |k, j| !k.starts_with("released-") && j.finished());
    }
}

type Pending = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, Value>>>>>;

/// How the error of a request that got no answer starts.
const NO_ANSWER: &str = "The agent did not answer";

struct Shared {
    writer: Mutex<Box<dyn Write + Send>>,
    pending: Pending,
    next_id: AtomicU64,
    events: mpsc::Sender<AcpEvent>,
    ctx: egui::Context,
    target: Target,
    jobs: Mutex<JobStore>,
    sftp: tokio::sync::Mutex<Option<Arc<russh_sftp::client::SftpSession>>>,
    /// The folder handed to session/new; commands asking for it run in the remote home instead.
    local_cwd: String,
    /// The terminal shell's current folder (OSC 7), set by the terminal (Agent D).
    shell_cwd: Mutex<Option<String>>,
    /// The visible shell can take the next agent command (set by the window each frame;
    /// cleared here when a command is handed over so two can't race for it).
    shell_ready: AtomicBool,
    /// The serverId of TermAI's own MCP server ("termai", served over this connection
    /// with `mcp/message`), when it is offered to the agent (see `offer_server_tools`).
    mcp_server: Mutex<Option<String>>,
    /// Commands started with that server's run_command (stopped when the turn is cancelled).
    mcp_jobs: Mutex<Vec<String>>,
    /// Codex's calls of TermAI's tools that haven't ended, by tool call id: its permission
    /// questions name only the id (`note_mcp_call`).
    mcp_calls: Mutex<HashMap<String, (String, Value)>>,
    /// The "termai" server offers its server tools (SSH sessions, app::needs_server_tools),
    /// the credential tools (SSH sessions) and the thread tools (crosstalk.rs).
    mcp_full: AtomicBool,
    mcp_cred: AtomicBool,
    mcp_cross: AtomicBool,
    /// Local sessions: commands typed into the person's visible shell (this one).
    mcp_shell: Mutex<Option<String>>,
    /// Handle to the bridge that serves the tools when the agent can't take them over
    /// ACP (mcp_bridge.rs), and whether the agent's own configuration names it (Codex).
    bridge: Mutex<Option<crate::mcp_bridge::BridgeHandle>>,
    bridge_configured: AtomicBool,
    /// How far the agent is with the bridge: 0 not there, 1 connected, 2 it has the tools.
    bridge_step: AtomicU64,
    /// Antigravity in an SSH session: its own shell and file tools act on this PC. It is
    /// started without them; a question about one is refused all the same.
    refuse_local: AtomicBool,
    /// TermAI's own permission questions (calls over the bridge) that wait for an answer,
    /// and the tools the person allowed for the rest of the session.
    asks: Mutex<HashMap<u64, mpsc::Sender<Option<String>>>>,
    allowed: Mutex<Vec<String>>,
    /// The window opens a secure card for a password prompt by itself.
    auto_cards: AtomicBool,
    /// Tool calls that wait for a command now, and how often "Check now" was pressed.
    waits: AtomicU64,
    checks: AtomicU64,
    /// Incremented on every `cancel()` so a prompt still setting up or waiting for tools
    /// does not send `session/prompt` after being cancelled.
    cancels: AtomicU64,
    /// The agent takes images in a prompt (`promptCapabilities.image`).
    prompt_images: AtomicBool,
    /// The model the session opens with (set before anything is sent to it).
    start_model: Mutex<Option<String>>,
    /// The Permissions setting it opens with: the agent's mode is set before its first turn.
    start_autonomy: Mutex<Option<String>>,
    /// Set when the client drops or the agent exits so waiting threads wake immediately.
    closed: AtomicBool,
}

impl Shared {
    /// What the "termai" server offers in this session.
    fn offer(&self) -> Offer {
        Offer {
            server: self.mcp_full.load(Ordering::SeqCst),
            shell: lock_or_recover(&self.mcp_shell).clone(),
            cred: self.mcp_cred.load(Ordering::SeqCst),
            cross: self.mcp_cross.load(Ordering::SeqCst),
        }
    }
    fn emit(&self, e: AcpEvent) {
        let _ = self.try_emit(e);
    }
    fn try_emit(&self, e: AcpEvent) -> bool {
        let ok = self.events.send(e).is_ok();
        if ok {
            self.ctx.request_repaint();
        }
        ok
    }
    fn write(&self, v: &Value) {
        let mut w = lock_or_recover(&self.writer);
        let _ = writeln!(w, "{v}");
        let _ = w.flush();
    }
    fn respond(&self, id: &Value, result: Value) {
        self.write(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }
    fn respond_err(&self, id: &Value, code: i64, msg: &str) {
        self.write(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}));
    }
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        lock_or_recover(&self.pending).insert(id, tx);
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        match rx.recv_timeout(timeout) {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(rpc_error_text(&e)),
            Err(_) => {
                lock_or_recover(&self.pending).remove(&id);
                Err(format!("{NO_ANSWER} {method} in time."))
            }
        }
    }
    fn notify(&self, method: &str, params: Value) {
        self.write(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }
    fn shutdown_jobs(&self) {
        self.closed.store(true, Ordering::SeqCst);
        for j in lock_or_recover(&self.jobs).values() {
            if let Some(k) = lock_or_recover(&j.kill).take() {
                let _ = k.send(());
            }
            let _g = lock_or_recover(&j.exit);
            j.done.notify_all();
        }
        lock_or_recover(&self.asks).clear();
        lock_or_recover(&self.allowed).clear();
        if let Some(handle) = lock_or_recover(&self.bridge).take() {
            handle.close();
        }
    }
}

fn rpc_error_text(e: &Value) -> String {
    let msg = e["message"].as_str().unwrap_or("error");
    match e["data"].as_str().or_else(|| e["data"]["details"].as_str()).or_else(|| e["data"]["message"].as_str()) {
        Some(d) if !d.is_empty() => format!("{msg}: {d}"),
        _ => msg.to_string(),
    }
}

#[derive(Clone, PartialEq)]
enum SessState {
    Idle,
    Starting,
    Ready(String),
}

type SessionSlot = Arc<(Mutex<SessState>, Condvar)>;

pub struct AcpClient {
    shared: Arc<Shared>,
    pub events: mpsc::Receiver<AcpEvent>,
    session: SessionSlot,
    child: Option<std::process::Child>,
    /// Extra `_meta` for session/new (e.g. Claude Code start options).
    start_meta: Arc<Mutex<Value>>,
}

/// Opens the ACP session once (initialize, session/new); later callers wait for it.
fn ensure_session(sh: &Arc<Shared>, slot: &SessionSlot, meta: &Value) -> Result<String, String> {
    let (m, cv) = &**slot;
    let mut st = lock_or_recover(m);
    loop {
        match &*st {
            SessState::Ready(id) => return Ok(id.clone()),
            SessState::Starting => st = cv.wait(st).unwrap_or_else(|e| e.into_inner()),
            SessState::Idle => {
                *st = SessState::Starting;
                drop(st);
                let r = setup(sh, meta, true).map(|(id, name, mut controls)| {
                    // Before the session is Ready, so the first prompt can't overtake it.
                    apply_start_model(sh, &id, &mut controls);
                    apply_start_mode(sh, &id, &mut controls);
                    (id, name, controls)
                });
                let mut st = lock_or_recover(m);
                *st = match &r {
                    Ok((id, _, _)) => SessState::Ready(id.clone()),
                    Err(_) => SessState::Idle,
                };
                cv.notify_all();
                drop(st);
                return r.map(|(id, name, controls)| {
                    sh.emit(AcpEvent::Ready(name));
                    sh.emit(AcpEvent::Controls(controls));
                    id
                });
            }
        }
    }
}

/// Switches a session that just opened to the model picked for it, if it offers it.
fn apply_start_model(sh: &Arc<Shared>, session: &str, ctl: &mut Controls) {
    let Some(want) = lock_or_recover(&sh.start_model).clone() else { return };
    let wait = Duration::from_secs(60);
    if !ctl.models.is_empty() {
        if ctl.model != want
            && ctl.models.iter().any(|m| m.id == want)
            && sh.request("session/set_model", json!({"sessionId": session, "modelId": want}), wait).is_ok()
        {
            ctl.model = want;
        }
        return;
    }
    let Some(i) = ctl.options.iter().position(|o| o.category == "model") else { return };
    let o = &ctl.options[i];
    if o.current == want || !o.choices.iter().any(|c| c.id == want) {
        return;
    }
    if let Ok(v) = sh.request("session/set_config_option", json!({"sessionId": session, "configId": o.id, "value": want}), wait) {
        // The other options (effort levels) can depend on the model.
        let opts = parse_config_options(&v["configOptions"]);
        if opts.is_empty() {
            ctl.options[i].current = want;
        } else {
            ctl.options = opts;
        }
    }
}

/// Puts a session that just opened in the mode that matches the Permissions setting. (Left
/// to the window, the first turn could begin in the agent's own default mode.)
fn apply_start_mode(sh: &Arc<Shared>, session: &str, ctl: &mut Controls) {
    let Some(autonomy) = lock_or_recover(&sh.start_autonomy).clone() else { return };
    let wait = Duration::from_secs(60);
    match crate::app::wanted_mode(ctl, &autonomy) {
        Some((None, mode)) => {
            if sh.request("session/set_mode", json!({"sessionId": session, "modeId": mode}), wait).is_ok() {
                ctl.mode = mode;
            }
        }
        Some((Some(id), mode)) => {
            if let Ok(v) = sh.request("session/set_config_option", json!({"sessionId": session, "configId": id, "value": mode}), wait) {
                let opts = parse_config_options(&v["configOptions"]);
                if !opts.is_empty() {
                    ctl.options = opts;
                } else if let Some(o) = ctl.options.iter_mut().find(|o| o.id == id) {
                    o.current = mode;
                }
            }
        }
        None => {}
    }
}

/// Asks an agent what it offers (its models) without starting work: it is run in the
/// background, opens a session, gets no prompt and is stopped again.
pub fn load_controls(launch: crate::agent_detect::Launch, env: Vec<(String, String)>, ctx: egui::Context) -> mpsc::Receiver<Result<Controls, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = AcpClient::spawn(launch, env, Target::Local, ctx.clone()).and_then(|c| c.read_controls());
        let _ = tx.send(r);
        ctx.request_repaint();
    });
    rx
}

fn choices_of(list: &Value, id_key: &str) -> Vec<Choice> {
    let mut out = vec![];
    for c in list.as_array().cloned().unwrap_or_default() {
        // Grouped option lists: {group, name, options: [...]}.
        if c["options"].is_array() {
            out.extend(choices_of(&c["options"], id_key));
            continue;
        }
        let id = c[id_key].as_str().or_else(|| c["id"].as_str()).or_else(|| c["value"].as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        out.push(Choice {
            name: c["name"].as_str().map(str::to_string).unwrap_or_else(|| id.clone()),
            description: c["description"].as_str().unwrap_or("").to_string(),
            id,
        });
    }
    out
}

pub fn parse_config_options(v: &Value) -> Vec<ConfigOption> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter(|o| o["type"].as_str().map(|t| t == "select").unwrap_or(true))
                .map(|o| ConfigOption {
                    id: o["id"].as_str().unwrap_or("").to_string(),
                    name: o["name"].as_str().or_else(|| o["id"].as_str()).unwrap_or("Option").to_string(),
                    description: o["description"].as_str().unwrap_or("").to_string(),
                    category: o["category"].as_str().unwrap_or("").to_string(),
                    current: o["currentValue"].as_str().map(str::to_string).unwrap_or_else(|| o["currentValue"].to_string()),
                    choices: choices_of(&o["options"], "value"),
                })
                .filter(|o| !o.id.is_empty() && !o.choices.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Reads the modes, models and options from a session/new answer.
pub fn parse_controls(res: &Value) -> Controls {
    Controls {
        modes: choices_of(&res["modes"]["availableModes"], "id"),
        mode: res["modes"]["currentModeId"].as_str().unwrap_or("").to_string(),
        models: choices_of(&res["models"]["availableModels"], "modelId"),
        model: res["models"]["currentModelId"].as_str().unwrap_or("").to_string(),
        options: parse_config_options(&res["configOptions"]),
    }
}

pub fn parse_commands(v: &Value) -> Vec<SlashCommand> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    let name = c["name"].as_str()?.trim_start_matches('/').to_string();
                    Some(SlashCommand {
                        name,
                        description: c["description"].as_str().unwrap_or("").to_string(),
                        hint: c["input"]["hint"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl AcpClient {
    /// Tells the agent's command runner the shell's current folder (from OSC 7), so
    /// commands that ask for the default folder run there instead of in the home folder.
    pub fn set_shell_cwd(&self, cwd: Option<String>) {
        let mut c = lock_or_recover(&self.shared.shell_cwd);
        if *c != cwd {
            *c = cwd;
        }
    }

    /// The local folder the agent was started in (and given to session/new).
    pub fn local_cwd(&self) -> String {
        self.shared.local_cwd.clone()
    }

    /// Whether the visible shell is idle and can run the agent's next command itself.
    pub fn set_shell_ready(&self, ready: bool) {
        self.shared.shell_ready.store(ready, Ordering::SeqCst);
    }

    /// Whether the window opens a secure card for a password prompt by itself.
    pub fn set_auto_cards(&self, on: bool) {
        self.shared.auto_cards.store(on, Ordering::SeqCst);
    }

    /// The agent waits for a command it runs with TermAI's tools.
    pub fn watching(&self) -> bool {
        self.shared.waits.load(Ordering::SeqCst) > 0
    }

    /// "Check now": the agent gets the command's output so far.
    pub fn check_now(&self) {
        self.shared.checks.fetch_add(1, Ordering::SeqCst);
    }

    /// Commands that run on a channel of their own and take input: whether there are any,
    /// and one that waits at a credential prompt nobody answered yet.
    pub fn hidden_prompt(&self) -> (bool, Option<(Arc<Job>, crate::credentials::Detected)>) {
        let jobs: Vec<Arc<Job>> = lock_or_recover(&self.shared.jobs).values().filter(|j| !j.in_shell.load(Ordering::SeqCst) && j.takes_input()).cloned().collect();
        let found = jobs.iter().find_map(|j| {
            if j.card.load(Ordering::SeqCst) || j.quiet().as_secs_f64() < crate::credentials::QUIET_SECS || j.prompt_answered() {
                return None;
            }
            job_prompt(j).filter(|d| d.confidence >= crate::credentials::MIN_CONFIDENCE).map(|d| (j.clone(), d))
        });
        (!jobs.is_empty(), found)
    }

    /// Runs a command the shell couldn't take on a hidden exec channel instead (SSH).
    /// Locally it was meant for the person's shell and nothing else, so it isn't run.
    pub fn run_hidden(&self, mut run: ShellRun) {
        run.job.in_shell.store(false, Ordering::SeqCst);
        if matches!(self.shared.target, Target::Local) {
            run.job.push("Not run: the person started using the terminal just now. Try again in a moment.");
            run.job.finish(None, Some("TermAI before it started".into()));
            return;
        }
        if run.kill.try_recv().is_ok() {
            run.job.finish(None, Some("SIGINT".into()));
            return;
        }
        start_job(&self.shared, run.job, run.hidden_line, None, vec![]);
    }

    /// Starts the agent program (found by agent_detect::resolve).
    pub fn spawn(launch: crate::agent_detect::Launch, env: Vec<(String, String)>, target: Target, ctx: egui::Context) -> Result<Self, String> {
        let mut cmd = std::process::Command::new(&launch.program);
        if let Some(path) = crate::agent_detect::child_path(&launch.path_prepend) {
            cmd.env("PATH", path);
        }
        cmd.args(&launch.args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let cwd = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf()).unwrap_or_else(std::env::temp_dir);
        cmd.current_dir(&cwd);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        let mut child = cmd.spawn().map_err(|e| format!("Couldn't start the agent: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take();
        let mut c = Self::from_io(Box::new(BufReader::new(stdout)), Box::new(stdin), target, ctx, cwd.to_string_lossy().to_string());
        if let Some(err) = stderr {
            // Keep the agent's last error lines for the "exited" message.
            let tail = Arc::new(Mutex::new(String::new()));
            let t2 = tail.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let mut t = lock_or_recover(&t2);
                    t.push_str(&line);
                    t.push('\n');
                    if t.len() > 2000 {
                        let cut = t.len() - 2000;
                        let cut = (cut..t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(0);
                        t.drain(..cut);
                    }
                }
            });
            lock_or_recover(&STDERR_TAILS).insert(Arc::as_ptr(&c.shared) as usize, tail);
        }
        c.child = Some(child);
        Ok(c)
    }

    /// Talks ACP over any reader/writer pair (used by spawn and by the tests).
    pub fn from_io(reader: Box<dyn BufRead + Send>, writer: Box<dyn Write + Send>, target: Target, ctx: egui::Context, local_cwd: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            writer: Mutex::new(writer),
            pending: Arc::new(Mutex::new(HashMap::new())),
            next_id: AtomicU64::new(0),
            events: tx,
            ctx,
            target,
            jobs: Mutex::new(JobStore::default()),
            sftp: tokio::sync::Mutex::new(None),
            local_cwd,
            shell_cwd: Mutex::new(None),
            shell_ready: AtomicBool::new(false),
            mcp_server: Mutex::new(None),
            mcp_jobs: Mutex::new(Vec::new()),
            mcp_calls: Mutex::new(HashMap::new()),
            mcp_full: AtomicBool::new(false),
            mcp_cred: AtomicBool::new(false),
            mcp_cross: AtomicBool::new(false),
            mcp_shell: Mutex::new(None),
            bridge: Mutex::new(None),
            bridge_configured: AtomicBool::new(false),
            bridge_step: AtomicU64::new(0),
            refuse_local: AtomicBool::new(false),
            asks: Mutex::new(HashMap::new()),
            allowed: Mutex::new(Vec::new()),
            auto_cards: AtomicBool::new(false),
            waits: AtomicU64::new(0),
            checks: AtomicU64::new(0),
            cancels: AtomicU64::new(0),
            prompt_images: AtomicBool::new(false),
            start_model: Mutex::new(None),
            start_autonomy: Mutex::new(None),
            closed: AtomicBool::new(false),
        });
        let sh = shared.clone();
        std::thread::spawn(move || read_loop(reader, sh));
        Self {
            shared,
            events: rx,
            session: Arc::new((Mutex::new(SessState::Idle), Condvar::new())),
            child: None,
            start_meta: Arc::new(Mutex::new(Value::Null)),
        }
    }

    /// Opens a session only to read its controls. Never starts a sign-in.
    fn read_controls(&self) -> Result<Controls, String> {
        setup(&self.shared, &Value::Null, false).map(|(_, _, c)| c).map_err(|e| {
            if !e.starts_with(NO_ANSWER) {
                return e;
            }
            // An agent that quit says why in its last event, which follows at once.
            while let Ok(ev) = self.events.recv_timeout(Duration::from_millis(300)) {
                if let AcpEvent::Exited(why) = ev {
                    return why;
                }
            }
            e
        })
    }

    /// The model the session opens with (before the session opens).
    pub fn set_start_model(&self, model: Option<String>) {
        *lock_or_recover(&self.shared.start_model) = model;
    }

    /// The Permissions setting the session opens with (before the session opens).
    pub fn set_start_autonomy(&self, autonomy: String) {
        *lock_or_recover(&self.shared.start_autonomy) = Some(autonomy);
    }

    /// Refuses the agent's own shell and file tools (`agy_local_tool`), whatever the
    /// Permissions setting. Before the session opens.
    pub fn refuse_local_tools(&self) {
        self.shared.refuse_local.store(true, Ordering::SeqCst);
    }

    /// Start options passed as `_meta` in session/new (before the session opens).
    pub fn set_start_meta(&self, meta: Value) {
        *lock_or_recover(&self.start_meta) = meta;
    }

    /// Offers the agent TermAI's own tools (run_command, read_file, edit_file, …, acting
    /// on the session's machine) as the MCP server "termai", served over this ACP
    /// connection (MCP-over-ACP, `"type": "acp"` in session/new). Call before the session
    /// opens. Only sent when the agent says in `initialize` that it takes such servers.
    pub fn offer_server_tools(&self) {
        self.shared.mcp_full.store(true, Ordering::SeqCst);
        self.shared.mcp_cred.store(true, Ordering::SeqCst);
        self.serve();
    }

    /// Local sessions: tools that type into the person's visible shell (`shell`: its name),
    /// where a command can ask for a password or an answer. The agent's own shell and file
    /// tools already act on this PC. Call before the session opens.
    pub fn offer_shell_tools(&self, shell: String) {
        *lock_or_recover(&self.shared.mcp_shell) = Some(shell);
        self.shared.mcp_cred.store(true, Ordering::SeqCst);
        self.serve();
    }

    /// Serves the tools through a bridge the agent's own configuration names (Codex).
    pub fn serve_bridge(&self, b: crate::mcp_bridge::Bridge) {
        self.shared.bridge_configured.store(true, Ordering::SeqCst);
        start_bridge(&self.shared, b);
    }

    /// Declares the "termai" server for session/new (once).
    fn serve(&self) {
        let mut m = lock_or_recover(&self.shared.mcp_server);
        if m.is_none() {
            *m = Some(format!("{MCP_SERVER_NAME}-{}", uuid::Uuid::new_v4().simple()));
        }
    }

    /// Whether the "termai" server's credential tools are offered.
    pub fn offers_tools(&self) -> bool {
        self.shared.mcp_cred.load(Ordering::SeqCst)
    }

    /// Offers TermAI's thread tools (list_threads, read_thread, run_in_thread,
    /// send_to_thread, message_thread, open_thread) on the "termai" server, in every
    /// kind of session. Call before the session opens.
    pub fn offer_cross_tools(&self) {
        self.shared.mcp_cross.store(true, Ordering::SeqCst);
        self.serve();
    }

    pub fn offers_cross_tools(&self) -> bool {
        self.shared.mcp_cross.load(Ordering::SeqCst)
    }

    fn session_id(&self) -> Option<String> {
        match &*lock_or_recover(&self.session.0) {
            SessState::Ready(id) => Some(id.clone()),
            _ => None,
        }
    }

    /// Opens the session now (so its modes, models and options can be shown before the first prompt).
    pub fn connect(&self) {
        let sh = self.shared.clone();
        let slot = self.session.clone();
        let meta = lock_or_recover(&self.start_meta).clone();
        std::thread::spawn(move || {
            if let Err(e) = ensure_session(&sh, &slot, &meta) {
                sh.emit(AcpEvent::Error { message: e, retry_gap: None });
            }
        });
    }

    /// Sends one prompt; sets the agent up first (initialize, session/new) when needed.
    /// Runs in the background; progress arrives as events.
    /// `media`: the pictures and files attached to it (attach.rs), sent as image blocks
    /// when the agent takes images, else as links to the stored files.
    /// Return the Chat history offset on failure so the next prompt can resend it.
    pub fn prompt(&self, text: String, media: Vec<crate::attach::Media>, retry_gap: Option<usize>) {
        let sh = self.shared.clone();
        let slot = self.session.clone();
        let meta = lock_or_recover(&self.start_meta).clone();
        let cancel_gen = sh.cancels.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            let cancelled = || sh.cancels.load(Ordering::SeqCst) != cancel_gen || sh.closed.load(Ordering::SeqCst);
            if cancelled() {
                sh.emit(AcpEvent::TurnDone("cancelled".into()));
                return;
            }
            let session = match ensure_session(&sh, &slot, &meta) {
                Ok(s) => s,
                Err(e) => {
                    sh.emit(AcpEvent::Error { message: e, retry_gap });
                    return;
                }
            };
            if cancelled() {
                sh.emit(AcpEvent::TurnDone("cancelled".into()));
                return;
            }
            wait_for_tools(&sh, TOOLS_CONNECT, TOOLS_TOTAL, Some(cancel_gen));
            if cancelled() {
                sh.emit(AcpEvent::TurnDone("cancelled".into()));
                return;
            }
            let mut blocks = vec![json!({"type": "text", "text": text})];
            blocks.extend(crate::attach::acp_blocks(&media, sh.prompt_images.load(Ordering::SeqCst)));
            let params = json!({"sessionId": session, "prompt": blocks});
            match sh.request("session/prompt", params, Duration::from_secs(60 * 60)) {
                Ok(v) => sh.emit(AcpEvent::TurnDone(v["stopReason"].as_str().unwrap_or("end_turn").to_string())),
                Err(e) => sh.emit(AcpEvent::Error { message: e, retry_gap }),
            }
        });
    }

    /// Runs one session request in the background once the session is open.
    fn change(&self, method: &'static str, params: impl FnOnce(String) -> Value + Send + 'static, done: impl FnOnce(&Arc<Shared>, Value) + Send + 'static, what: String) {
        let sh = self.shared.clone();
        let slot = self.session.clone();
        let meta = lock_or_recover(&self.start_meta).clone();
        std::thread::spawn(move || {
            let session = match ensure_session(&sh, &slot, &meta) {
                Ok(s) => s,
                Err(e) => {
                    sh.emit(AcpEvent::Error { message: e, retry_gap: None });
                    return;
                }
            };
            match sh.request(method, params(session), Duration::from_secs(60)) {
                Ok(v) => done(&sh, v),
                Err(e) => sh.emit(AcpEvent::Error { message: format!("Couldn't change {what}: {e}"), retry_gap: None }),
            }
        });
    }

    /// Switches the agent's mode (session/set_mode), e.g. Claude Code's "plan" or "acceptEdits".
    pub fn set_mode(&self, mode: String) {
        let m2 = mode.clone();
        self.change(
            "session/set_mode",
            move |sid| json!({"sessionId": sid, "modeId": mode}),
            move |sh, _| sh.emit(AcpEvent::ModeChanged(m2)),
            "the mode".into(),
        );
    }

    /// Switches the agent's model (session/set_model).
    pub fn set_model(&self, model: String) {
        let m2 = model.clone();
        self.change(
            "session/set_model",
            move |sid| json!({"sessionId": sid, "modelId": model}),
            move |sh, _| sh.emit(AcpEvent::ModelChanged(m2)),
            "the model".into(),
        );
    }

    /// Changes one of the agent's own settings (session/set_config_option).
    pub fn set_option(&self, config_id: String, value: String) {
        let what = format!("“{config_id}”");
        self.change(
            "session/set_config_option",
            move |sid| json!({"sessionId": sid, "configId": config_id, "value": value}),
            |sh, v| {
                let opts = parse_config_options(&v["configOptions"]);
                if !opts.is_empty() {
                    sh.emit(AcpEvent::OptionsChanged(opts));
                }
            },
            what,
        );
    }

    /// Clears tools previously allowed for this session (e.g. when the Permissions setting changes).
    pub fn clear_allowed(&self) {
        lock_or_recover(&self.shared.allowed).clear();
    }

    pub fn cancel(&self) {
        self.shared.cancels.fetch_add(1, Ordering::SeqCst);
        lock_or_recover(&self.shared.mcp_calls).clear();
        if let Some(s) = self.session_id() {
            self.shared.notify("session/cancel", json!({"sessionId": s}));
        }
        // Commands it started with TermAI's run_command: nothing else stops them once
        // the turn is cancelled (the agent kills its terminal/create ones itself).
        let tids = std::mem::take(&mut *lock_or_recover(&self.shared.mcp_jobs));
        for t in tids {
            if let Some(j) = find_job(&self.shared, &t).filter(|j| !j.finished()) {
                if let Some(k) = lock_or_recover(&j.kill).take() {
                    if k.send(()).is_err() {
                        j.finish(None, Some("SIGINT".into()));
                    }
                }
            }
        }
    }

    /// Answers a permission request with the chosen option (None = cancelled).
    pub fn answer_permission(&self, request: &Value, option: Option<&str>) {
        // TermAI's own question about a call of one of its tools.
        if let Some(n) = request[OWN_ASK].as_u64() {
            if let Some(tx) = lock_or_recover(&self.shared.asks).remove(&n) {
                let _ = tx.send(option.map(str::to_string));
            }
            return;
        }
        let outcome = match option {
            Some(o) => json!({"outcome": {"outcome": "selected", "optionId": o}}),
            None => json!({"outcome": {"outcome": "cancelled"}}),
        };
        self.shared.respond(request, outcome);
    }

    /// A client whose agent says nothing (tests).
    #[cfg(test)]
    pub fn idle() -> Self {
        let (r, w) = std::io::pipe().unwrap();
        std::mem::forget(w);
        Self::from_io(Box::new(BufReader::new(r)), Box::new(std::io::sink()), Target::Local, egui::Context::default(), String::new())
    }

    /// A running command on a channel of its own that printed `output`; what is typed into it.
    #[cfg(test)]
    pub fn add_hidden_job(&self, command: &str, output: &str) -> (Arc<Job>, tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>) {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let job = Arc::new(Job { command: command.into(), input: Mutex::new(Some(tx)), ..Default::default() });
        job.push(output);
        lock_or_recover(&self.shared.jobs).insert("term-1".into(), job.clone());
        (job, rx)
    }

    pub fn job(&self, terminal: &str) -> Option<Arc<Job>> {
        lock_or_recover(&self.shared.jobs).get(terminal).cloned()
    }

    pub fn started(&self) -> bool {
        self.session_id().is_some()
    }

    /// The agent program's last error output (empty when it has none).
    pub fn stderr_tail(&self) -> String {
        lock_or_recover(&STDERR_TAILS).get(&(Arc::as_ptr(&self.shared) as usize)).map(|t| lock_or_recover(t).clone()).unwrap_or_default()
    }
}

static STDERR_TAILS: std::sync::LazyLock<Mutex<HashMap<usize, Arc<Mutex<String>>>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

impl Drop for AcpClient {
    fn drop(&mut self) {
        self.shared.shutdown_jobs();
        lock_or_recover(&STDERR_TAILS).remove(&(Arc::as_ptr(&self.shared) as usize));
        // Close its input: behind an npx or .cmd shim, kill() only reaches the shim, and
        // the agent itself ends when its input does.
        if let Ok(mut w) = self.shared.writer.try_lock() {
            *w = Box::new(std::io::sink());
        }
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// `sign_in`: start the agent's own sign-in when it asks for one (may open a browser).
fn setup(sh: &Arc<Shared>, meta: &Value, sign_in: bool) -> Result<(String, String, Controls), String> {
    let init = sh.request(
        "initialize",
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "clientCapabilities": {"fs": {"readTextFile": true, "writeTextFile": true}, "terminal": true},
            "clientInfo": {"name": "termai", "title": "TermAI", "version": env!("CARGO_PKG_VERSION")}
        }),
        Duration::from_secs(120),
    )?;
    let name = init["agentInfo"]["title"].as_str().or_else(|| init["agentInfo"]["name"].as_str()).unwrap_or("").to_string();
    sh.prompt_images.store(init["agentCapabilities"]["promptCapabilities"]["image"] == true, Ordering::SeqCst);
    // TermAI's own tools, when offered and the agent takes servers served over ACP
    // (claude-agent-acp advertises `agentCapabilities.mcpCapabilities.acp`).
    let mut servers = vec![];
    if let Some(id) = lock_or_recover(&sh.mcp_server).clone() {
        if sh.bridge_configured.load(Ordering::SeqCst) {
            // Its own configuration has it.
        } else if init["agentCapabilities"]["mcpCapabilities"]["acp"] == true {
            servers.push(json!({"type": "acp", "name": MCP_SERVER_NAME, "serverId": id}));
        } else if let (Ok(b), Ok(program)) = (crate::mcp_bridge::Bridge::bind(), crate::mcp_bridge::Bridge::program()) {
            // Every agent can start a server as a program.
            servers.push(json!({"name": MCP_SERVER_NAME, "command": program, "args": [crate::mcp_bridge::ARG], "env": [{"name": crate::mcp_bridge::ENV, "value": b.address()}]}));
            start_bridge(sh, b);
        }
    }
    let mut params = json!({"cwd": sh.local_cwd, "mcpServers": servers});
    if !meta.is_null() {
        params["_meta"] = meta.clone();
    }
    let new_session = || sh.request("session/new", params.clone(), Duration::from_secs(120));
    let mut began = std::time::Instant::now();
    let mut res = match new_session() {
        Ok(v) => v,
        Err(e) if e.to_lowercase().contains("auth") => {
            let method = init["authMethods"][0]["id"].as_str().filter(|_| sign_in).map(str::to_string);
            match method {
                Some(m) => {
                    sh.request("authenticate", json!({"methodId": m}), Duration::from_secs(300))
                        .map_err(|e| format!("The agent needs you to sign in to it first ({e}). Run it once in a terminal to log in."))?;
                    began = std::time::Instant::now();
                    new_session()?
                }
                None => return Err(format!("The agent needs you to sign in to it first: {e}")),
            }
        }
        Err(e) => return Err(e),
    };
    // Antigravity gives a session's servers five seconds; a session that opened without
    // TermAI's tools never gets them. By now they are running, so a new one has them.
    let bridged = lock_or_recover(&sh.bridge).is_some();
    if bridged && !meta["antigravity"].is_null() && (sh.bridge_step.load(Ordering::SeqCst) < 2 || began.elapsed() > AGY_PRELOAD) {
        wait_for_tools(sh, TOOLS_CONNECT, TOOLS_TOTAL, None);
        if let Ok(again) = new_session() {
            let old = std::mem::replace(&mut res, again);
            let _ = sh.request("session/close", json!({"sessionId": old["sessionId"]}), Duration::from_secs(10));
        }
    }
    let sid = res["sessionId"].as_str().ok_or("The agent did not open a session.")?.to_string();
    Ok((sid, name, parse_controls(&res)))
}

/// How long an Antigravity session may take to open and still have loaded its servers.
const AGY_PRELOAD: Duration = Duration::from_secs(4);
const TOOLS_CONNECT: Duration = Duration::from_secs(12);
const TOOLS_TOTAL: Duration = Duration::from_secs(30);

/// Holds the first message until the agent has fetched the bridge's tools. Agents start
/// the bridge while the session opens and don't all wait for it (Antigravity gives up after
/// five seconds): the turn would then run without a way to act on the server. `connect`: for
/// one that never starts it; `total`: for one that has, but asks for no tools.
fn wait_for_tools(sh: &Shared, connect: Duration, total: Duration, cancel_gen: Option<u64>) {
    if lock_or_recover(&sh.bridge).is_none() {
        return;
    }
    let began = std::time::Instant::now();
    while !sh.closed.load(Ordering::SeqCst) {
        if cancel_gen.is_some_and(|g| sh.cancels.load(Ordering::SeqCst) != g) {
            break;
        }
        let limit = match sh.bridge_step.load(Ordering::SeqCst) {
            0 => connect,
            1 => total,
            _ => break,
        };
        if began.elapsed() >= limit {
            // Not again before the next message.
            sh.bridge_step.store(2, Ordering::SeqCst);
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn start_bridge(sh: &Arc<Shared>, b: crate::mcp_bridge::Bridge) {
    sh.bridge_step.store(0, Ordering::SeqCst);
    let s2 = sh.clone();
    let handle = b.serve(Arc::new(move |method, params| bridge_request(&s2, method, params)));
    let old = {
        let mut slot = lock_or_recover(&sh.bridge);
        if sh.closed.load(Ordering::SeqCst) {
            drop(slot);
            handle.close();
            return;
        }
        slot.replace(handle)
    };
    if let Some(old) = old {
        old.close();
    }
}

/// The MCP revisions agents speak to a program (the ACP one is newer, see mcp_step_offer).
const BRIDGE_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// One MCP request that came over the bridge. The agent may not have asked the person
/// about a tool call (Codex is told not to), so TermAI does, by the Permissions setting.
fn bridge_request(sh: &Arc<Shared>, method: &str, params: &Value) -> Value {
    if sh.closed.load(Ordering::SeqCst) {
        return json!({"error": {"code": -32000, "message": "Session closed"}});
    }
    let offer = sh.offer();
    #[cfg(test)]
    if let Some(s) = std::env::var("TERMAI_E2E_BRIDGE_DELAY").ok().and_then(|s| s.parse().ok()).filter(|_| sh.bridge_step.load(Ordering::SeqCst) == 0) {
        std::thread::sleep(Duration::from_secs(s));
    }
    sh.bridge_step.fetch_max(if method == "tools/list" { 2 } else { 1 }, Ordering::SeqCst);
    if method == "initialize" {
        let asked = params["protocolVersion"].as_str().unwrap_or("");
        let version = BRIDGE_VERSIONS.iter().find(|v| **v == asked).unwrap_or(&BRIDGE_VERSIONS[1]);
        return json!({"result": {
            "protocolVersion": version,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": MCP_SERVER_NAME, "title": "TermAI", "version": env!("CARGO_PKG_VERSION")},
            "instructions": mcp_instructions(&offer),
        }});
    }
    // The newer revision (no `initialize`; each request names it) or a classic one.
    let newer = method == "server/discover" || !params["_meta"][MCP_META_VERSION].is_null();
    let step = if newer { mcp_step_offer(method, params, &offer) } else { mcp_step_inner(method, params, &offer) };
    let mut answer = match step {
        McpStep::Answer(v) => v,
        McpStep::Call { name, args } => {
            let call = reported_call(sh, &name, &args);
            let (ok, text) = if may_run(sh, &name, &args, call.as_deref()) {
                run_mcp_tool(sh, &name, &args, call)
            } else {
                (false, "The person didn't allow this, so it was not run. Choose another way, or finish if there is none.".into())
            };
            mcp_tool_result(ok, &text)
        }
    };
    if let Some(r) = answer["result"].as_object_mut().filter(|_| !newer) {
        for k in ["resultType", "ttlMs", "cacheScope", "_meta"] {
            r.remove(k);
        }
    }
    answer
}

/// The id of the tool call the agent reported for this (Codex), so its row gets the output.
/// The report can come a moment after the call itself.
fn reported_call(sh: &Shared, tool: &str, args: &Value) -> Option<String> {
    if !sh.bridge_configured.load(Ordering::SeqCst) {
        return None;
    }
    for _ in 0..10 {
        let found = lock_or_recover(&sh.mcp_calls).iter().find(|(_, (t, a))| t == tool && (a == args || (a.is_null() && args.as_object().is_some_and(|o| o.is_empty())))).map(|(id, _)| id.clone());
        if found.is_some() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    None
}

/// The key of a permission request that is TermAI's own (its number), not the agent's.
pub const OWN_ASK: &str = "termai";
const ALLOW_SESSION: &str = "allow_session";

/// ACP permission `kind` for one of TermAI's own MCP tools.
fn mcp_tool_kind(tool: &str) -> &'static str {
    match tool {
        "run_command" | "send_input" | "run_in_thread" | "run_in_threads" | "send_to_thread" => "execute",
        "edit_file" | "write_file" | "copy_between_threads" => "edit",
        "read_file" | "command_output" => "read",
        t if crate::crosstalk::only_reads(t) => "read",
        _ => "other",
    }
}

/// Whether a bridge tool call carries a destructive command or text that must never
/// bypass permission checks via `ALLOW_SESSION`.
fn is_dangerous_mcp_call(tool: &str, args: &Value) -> bool {
    let text = match tool {
        "run_command" | "run_in_thread" | "run_in_threads" => args["command"].as_str(),
        "send_input" | "send_to_thread" => {
            if args["key"].as_str().is_some_and(|k| !k.is_empty()) {
                None
            } else {
                args["text"].as_str()
            }
        }
        _ => None,
    };
    text.is_some_and(crate::ai::is_dangerous)
}

/// Whether a tool call that came over the bridge may run: the window decides by the
/// Permissions setting, or asks the person.
fn may_run(sh: &Arc<Shared>, tool: &str, args: &Value, call: Option<&str>) -> bool {
    if sh.closed.load(Ordering::SeqCst) {
        return false;
    }
    if !is_dangerous_mcp_call(tool, args) && lock_or_recover(&sh.allowed).iter().any(|t| t == tool) {
        return true;
    }
    let (tx, rx) = mpsc::channel();
    let n = sh.next_id.fetch_add(1, Ordering::SeqCst);
    {
        let mut asks = lock_or_recover(&sh.asks);
        if sh.closed.load(Ordering::SeqCst) {
            return false;
        }
        asks.insert(n, tx);
    }
    let id = call.map(str::to_string).unwrap_or_else(|| format!("termai-{n}"));
    let tc = json!({"toolCallId": id, "name": format!("{MCP_TOOL_PREFIX}{tool}"), "kind": mcp_tool_kind(tool), "rawInput": args});
    let option = |id: &str, name: &str, kind: &str| PermOption { id: id.into(), name: name.into(), kind: kind.into() };
    let sent = ask_permission(sh, json!({OWN_ASK: n}), &tc, vec![option("allow", "Allow", "allow_once"), option(ALLOW_SESSION, "Allow for this session", "allow_always"), option("deny", "Deny", "reject_once")]);
    if !sent || sh.closed.load(Ordering::SeqCst) {
        lock_or_recover(&sh.asks).remove(&n);
        return false;
    }
    // (Dropped when the agent goes.)
    match rx.recv() {
        Ok(Some(o)) if o == ALLOW_SESSION => {
            let mut allowed = lock_or_recover(&sh.allowed);
            if !allowed.iter().any(|t| t == tool) {
                allowed.push(tool.to_string());
            }
            true
        }
        Ok(o) => o.as_deref() == Some("allow"),
        Err(_) => false,
    }
}

/// The TermAI tool an agent asks its own permission question about, when TermAI decides on
/// that call itself as it comes over the bridge. Only by what the agent program says it
/// is, never by a title (a command can be worded like one).
fn decided_later(sh: &Shared, tc: &Value) -> bool {
    if lock_or_recover(&sh.bridge).is_none() {
        return false;
    }
    let gemini = &tc["_meta"]["gemini-cli"]["mcp"];
    (gemini["server_name"] == MCP_SERVER_NAME && gemini["tool_name"].as_str().is_some_and(is_mcp_tool))
        || tc["name"].as_str().and_then(|n| n.strip_prefix(MCP_TOOL_PREFIX)).is_some_and(is_mcp_tool)
}

fn read_loop(reader: Box<dyn BufRead + Send>, sh: Arc<Shared>) {
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(line) else { continue };
        let method = msg["method"].as_str().map(str::to_string);
        match (method, msg.get("id").cloned()) {
            (Some(m), Some(id)) if !id.is_null() => handle_request(&sh, &m, id, msg["params"].clone()),
            (Some(m), _) => {
                if m == "session/update" {
                    handle_update(&sh, &agy_call(&msg["params"]["update"]));
                }
            }
            (None, Some(id)) => {
                if let Some(n) = id.as_u64() {
                    if let Some(tx) = lock_or_recover(&sh.pending).remove(&n) {
                        let _ = tx.send(match msg.get("error") {
                            Some(e) if !e.is_null() => Err(e.clone()),
                            _ => Ok(msg["result"].clone()),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    // The agent closed its output: fail anything still waiting, wake waiters, and say why.
    lock_or_recover(&sh.pending).clear();
    sh.shutdown_jobs();
    let tail = lock_or_recover(&STDERR_TAILS).get(&(Arc::as_ptr(&sh) as usize)).map(|t| lock_or_recover(t).clone()).unwrap_or_default();
    let tail = crate::credentials::redact(&tail);
    let last: Vec<&str> = tail.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    sh.emit(AcpEvent::Exited(if last.is_empty() { "The agent stopped.".into() } else { format!("The agent stopped: {}", last.join(" ")) }));
}

fn text_of(content: &Value) -> String {
    // ContentBlock, or a list of tool-call content items.
    if let Some(t) = content["text"].as_str() {
        return t.to_string();
    }
    let mut out = String::new();
    if let Some(items) = content.as_array() {
        for it in items {
            match it["type"].as_str() {
                Some("content") => {
                    if let Some(t) = it["content"]["text"].as_str() {
                        out.push_str(t);
                        out.push('\n');
                    }
                }
                Some("diff") => {
                    let path = it["path"].as_str().unwrap_or("");
                    out.push_str(&format!("Edit {path}\n"));
                    let old = it["oldText"].as_str().unwrap_or("");
                    let new = it["newText"].as_str().unwrap_or("");
                    for l in old.lines().take(12) {
                        out.push_str(&format!("- {l}\n"));
                    }
                    for l in new.lines().take(20) {
                        out.push_str(&format!("+ {l}\n"));
                    }
                }
                _ => {}
            }
        }
    }
    out.trim_end().to_string()
}

fn terminal_of(content: &Value) -> Option<String> {
    content.as_array()?.iter().find(|c| c["type"] == "terminal").and_then(|c| c["terminalId"].as_str()).map(str::to_string)
}

/// The TermAI tool and arguments of a tool call as Codex reports it
/// (`rawInput: {server, tool, arguments}`).
fn codex_mcp_call(u: &Value) -> Option<(String, Value)> {
    let raw = &u["rawInput"];
    let tool = raw["tool"].as_str().filter(|t| raw["server"] == MCP_SERVER_NAME && is_mcp_tool(t))?;
    Some((tool.to_string(), raw["arguments"].clone()))
}

/// A tool call as Antigravity reports it, with TermAI's tools named as other agents name
/// them: they are `mcp_termai_<tool>`, or `call_mcp_tool` with the server and tool as arguments.
fn agy_call(u: &Value) -> std::borrow::Cow<'_, Value> {
    use std::borrow::Cow;
    let Some(name) = u["name"].as_str() else { return Cow::Borrowed(u) };
    let raw = &u["rawInput"];
    let (tool, args) = match name.strip_prefix("mcp_termai_") {
        Some(t) => (t, raw),
        None if name == "call_mcp_tool" && raw["ServerName"] == MCP_SERVER_NAME => (raw["ToolName"].as_str().unwrap_or(""), &raw["Arguments"]),
        None => return Cow::Borrowed(u),
    };
    if !is_mcp_tool(tool) {
        return Cow::Borrowed(u);
    }
    let mut v = u.clone();
    v["name"] = format!("{MCP_TOOL_PREFIX}{tool}").into();
    v["rawInput"] = args.clone();
    Cow::Owned(v)
}

/// One of Antigravity's own tools that act on this PC (not an MCP server's or web tool).
fn agy_local_tool(tc: &Value) -> bool {
    let name = tc["name"].as_str().unwrap_or("");
    termai_tool_of(tc).is_none()
        && !name.starts_with(MCP_TOOL_PREFIX)
        && !name.starts_with("mcp_")
        && name != "call_mcp_tool"
        && !is_web_tool_call(tc)
}

/// Remembers Codex's calls of TermAI's tools until they end.
fn note_mcp_call(sh: &Shared, u: &Value) {
    let Some(id) = u["toolCallId"].as_str() else { return };
    if matches!(u["status"].as_str(), Some("completed" | "failed" | "cancelled")) {
        lock_or_recover(&sh.mcp_calls).remove(id);
    } else if let Some(call) = codex_mcp_call(u) {
        lock_or_recover(&sh.mcp_calls).insert(id.to_string(), call);
    }
}

/// A permission question's tool call, with the tool and arguments filled in when it names
/// only the id of a call reported before (Codex).
fn known_tool_call(sh: &Shared, tc: &Value) -> Value {
    let mut tc = tc.clone();
    if termai_tool_of(&tc).is_none() && tc["rawInput"].is_null() {
        if let Some((tool, args)) = tc["toolCallId"].as_str().and_then(|id| lock_or_recover(&sh.mcp_calls).get(id).cloned()) {
            tc["name"] = format!("{MCP_TOOL_PREFIX}{tool}").into();
            tc["rawInput"] = args;
        }
    }
    tc
}

/// What the row for one of TermAI's tools says ("termai: edit_file" otherwise): as reported
/// by Codex, or by an agent that names the tool (Claude Code).
fn own_tool_title(u: &Value) -> Option<String> {
    let (tool, args) = codex_mcp_call(u).or_else(|| Some((termai_tool_of(u)?, u["rawInput"].clone())))?;
    let path = args["path"].as_str().unwrap_or("");
    Some(match tool.as_str() {
        "run_command" => {
            let command = args["command"].as_str()?;
            args["description"].as_str().map(str::trim).filter(|d| !d.is_empty()).unwrap_or(command).to_string()
        }
        "command_output" => "Check on a command it started".into(),
        "stop_command" => "Stop a command it started".into(),
        "send_input" if args["key"].is_string() || args["text"].is_string() => typed_title(&args),
        "ask_user" => "Ask you a question".into(),
        // (Not reported yet.)
        _ if path.is_empty() && !is_cred_tool(&tool) => return None,
        "read_file" => format!("Read {path}"),
        "edit_file" => format!("Edit {path}"),
        "write_file" => format!("Write {path}"),
        t if is_cred_tool(t) => "Ask you for a password securely".into(),
        _ => return None,
    })
}

/// "Type “y”" / "Press Ctrl+C".
fn typed_title(args: &Value) -> String {
    match args["key"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => format!("Press {}", crate::app::key_label(k)),
        None => format!("Type “{}”", crate::app::one_line(args["text"].as_str().unwrap_or(""), 80)),
    }
}

fn handle_update(sh: &Arc<Shared>, u: &Value) {
    if matches!(u["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")) {
        note_mcp_call(sh, u);
    }
    match u["sessionUpdate"].as_str().unwrap_or("") {
        "agent_message_chunk" => {
            let t = text_of(&u["content"]);
            if !t.is_empty() {
                sh.emit(AcpEvent::Chunk(t));
            }
        }
        "agent_thought_chunk" => sh.emit(AcpEvent::Thought(text_of(&u["content"]))),
        "tool_call" => sh.emit(AcpEvent::ToolCall {
            id: u["toolCallId"].as_str().unwrap_or("").to_string(),
            title: own_tool_title(u).unwrap_or_else(|| u["title"].as_str().unwrap_or("Tool").to_string()),
            kind: u["kind"].as_str().unwrap_or("other").to_string(),
            status: u["status"].as_str().unwrap_or("pending").to_string(),
            text: text_of(&u["content"]),
            terminal: terminal_of(&u["content"]),
        }),
        "tool_call_update" => sh.emit(AcpEvent::ToolUpdate {
            id: u["toolCallId"].as_str().unwrap_or("").to_string(),
            // (An update that names no arguments keeps the title it has.)
            title: own_tool_title(u).or_else(|| u["title"].as_str().filter(|_| termai_tool_of(u).is_none()).map(str::to_string)),
            status: u["status"].as_str().map(str::to_string),
            text: if u["content"].is_null() { None } else { Some(text_of(&u["content"])) },
            terminal: terminal_of(&u["content"]),
        }),
        "plan" => {
            let entries = u["entries"]
                .as_array()
                .map(|a| a.iter().map(|e| (e["content"].as_str().unwrap_or("").to_string(), e["status"].as_str().unwrap_or("pending").to_string())).collect())
                .unwrap_or_default();
            sh.emit(AcpEvent::Plan(entries));
        }
        "current_mode_update" => {
            if let Some(m) = u["currentModeId"].as_str().or_else(|| u["modeId"].as_str()) {
                sh.emit(AcpEvent::ModeChanged(m.to_string()));
            }
        }
        "available_commands_update" => sh.emit(AcpEvent::Commands(parse_commands(&u["availableCommands"]))),
        "config_option_update" | "config_options_update" => {
            let opts = parse_config_options(&u["configOptions"]);
            if !opts.is_empty() {
                sh.emit(AcpEvent::OptionsChanged(opts));
            }
        }
        "usage_update" => {
            let used = u["used"].as_u64().unwrap_or(0);
            let size = u["size"].as_u64().unwrap_or(0);
            let cost = u["cost"]["amount"].as_f64().map(|a| format!("{a:.2} {}", u["cost"]["currency"].as_str().unwrap_or("USD")));
            sh.emit(AcpEvent::Usage { used, size, cost });
        }
        _ => {}
    }
}

/// Puts a permission question to the window. `id`: the agent's request, or TermAI's own
/// (`OWN_ASK`). `tc`: the tool call it is about.
fn ask_permission(sh: &Arc<Shared>, id: Value, tc: &Value, options: Vec<PermOption>) -> bool {
    let raw = &tc["rawInput"];
    let mut command = permission_command_of(raw);
    let mut kind = permission_kind_of(tc);
    let mut title = tc["title"].as_str().unwrap_or("The agent asks to continue").to_string();
    let tool = termai_tool_of(tc).unwrap_or_default();
    let web = is_web_tool_call(tc);
    let mut file = None;
    match tool.as_str() {
        "run_command" => title = if matches!(sh.target, Target::Local) { "Run in your terminal".into() } else { "Run on the server".into() },
        // Text is judged like a command; a key needs no OK.
        "send_input" => {
            if raw["key"].as_str().is_some_and(|k| !k.is_empty()) {
                title = typed_title(raw);
                command = String::new();
                kind = "key".into();
            } else {
                title = "Type into the running program".into();
                command = raw["text"].as_str().unwrap_or("").to_string();
            }
        }
        "ask_user" => (title, command) = ("Ask you a question".into(), String::new()),
        "command_output" => (title, command) = ("Check on a command it started".into(), String::new()),
        "stop_command" => (title, command) = ("Stop a command it started".into(), String::new()),
        t if is_cred_tool(t) => (title, command) = ("Ask you for a password securely".into(), String::new()),
        t if crate::crosstalk::is_tool(t) => {
            // What it does in which thread; a command is judged as any other.
            let name = raw["thread"].as_str().or_else(|| raw["host"].as_str()).unwrap_or("another thread").trim().to_string();
            let count = raw["threads"].as_array().map(|a| a.len()).unwrap_or(0);
            let b = crate::crosstalk::brief(t, raw, false);
            (title, command) = match t {
                "run_in_thread" => (format!("Run in {name}"), b.text),
                "send_to_thread" => (format!("Type into {name}"), b.text),
                "message_thread" => (format!("Message the agent in {name}: “{}”", crate::app::one_line(&b.text, 160)), String::new()),
                "open_thread" => (format!("Open a thread on {name}"), String::new()),
                "run_in_threads" if count == 1 => ("Run in another thread".to_string(), b.text),
                "run_in_threads" => (format!("Run in {count} threads"), b.text),
                "copy_between_threads" => (format!("Copy a file between threads: {}", crate::app::one_line(&b.text, 200)), String::new()),
                "stop_thread" => (format!("Stop the agent in {name}"), String::new()),
                "close_thread" => (format!("Close {name}"), String::new()),
                _ => ("Look at your other threads".into(), String::new()),
            };
        }
        t if crate::agent_files::is_file_tool(t) => {
            let path = raw["path"].as_str().unwrap_or("").to_string();
            let call = crate::ai::ToolCall { id: tc["toolCallId"].as_str().unwrap_or("").to_string(), name: t.to_string(), args: raw.clone() };
            // Work out the real diff against the current file while the person looks.
            if crate::agent_files::changes_files(t) && !call.id.is_empty() {
                let (host, resolved) = file_target(sh, &path);
                crate::agent_files::request_preview(call.clone(), host, resolved, sh.ctx.clone());
            }
            let verb = match t {
                "read_file" => "Read",
                "edit_file" => "Edit",
                _ => "Write",
            };
            title = format!("{verb} {path}");
            command = path;
            file = Some(call);
        }
        _ if web => {
            if command.is_empty() {
                command = ["query", "url", "search_query", "q"]
                    .iter()
                    .find_map(|k| raw[*k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                    .unwrap_or_default();
            }
            if title == "The agent asks to continue" {
                let is_fetch = kind == "fetch" || raw["url"].as_str().is_some_and(|s| !s.trim().is_empty());
                title = if is_fetch { "Fetch a web page".into() } else { "Search the web".into() };
            }
        }
        _ => {}
    }
    sh.try_emit(AcpEvent::Permission { request: id, title, command, options, tool, kind, file, web })
}

fn handle_request(sh: &Arc<Shared>, method: &str, id: Value, params: Value) {
    match method {
        "session/request_permission" => {
            let tc = known_tool_call(sh, &agy_call(&params["toolCall"]));
            let options: Vec<PermOption> = params["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|o| PermOption {
                            id: o["optionId"].as_str().unwrap_or("").to_string(),
                            name: o["name"].as_str().unwrap_or("").to_string(),
                            kind: o["kind"].as_str().unwrap_or("").to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            if sh.refuse_local.load(Ordering::SeqCst) && agy_local_tool(&tc) {
                let outcome = match options.iter().find(|o| o.kind == "reject_once") {
                    Some(o) => json!({"outcome": "selected", "optionId": o.id}),
                    None => json!({"outcome": "cancelled"}),
                };
                sh.respond(&id, json!({"outcome": outcome}));
                return;
            }
            if decided_later(sh, &tc) {
                if let Some(o) = options.iter().find(|o| o.kind == "allow_once") {
                    sh.respond(&id, json!({"outcome": {"outcome": "selected", "optionId": o.id}}));
                    return;
                }
            }
            ask_permission(sh, id, &tc, options);
        }
        "mcp/message" => handle_mcp(sh, id, params),
        "fs/read_text_file" => {
            let sh2 = sh.clone();
            runtime().spawn(async move {
                let path = params["path"].as_str().unwrap_or("").to_string();
                match read_file(&sh2, &path).await {
                    Ok(text) => {
                        let line = params["line"].as_u64().unwrap_or(1).max(1) as usize;
                        let limit = params["limit"].as_u64().map(|n| n as usize);
                        let content = if line > 1 || limit.is_some() {
                            text.lines().skip(line - 1).take(limit.unwrap_or(usize::MAX)).collect::<Vec<_>>().join("\n")
                        } else {
                            text
                        };
                        sh2.respond(&id, json!({"content": content}));
                    }
                    Err(e) => sh2.respond_err(&id, -32002, &format!("Could not read {path}: {e}")),
                }
            });
        }
        "fs/write_text_file" => {
            let sh2 = sh.clone();
            runtime().spawn(async move {
                let path = params["path"].as_str().unwrap_or("").to_string();
                let Some(content) = params["content"].as_str() else {
                    sh2.respond_err(&id, -32602, "Expected text content.");
                    return;
                };
                let host = match &sh2.target {
                    Target::Ssh(ssh) => crate::agent_files::Host::Ssh(ssh.clone()),
                    Target::Local => crate::agent_files::Host::Local,
                };
                match crate::agent_files::write_text(&host, &path, content).await {
                    Ok(()) => sh2.respond(&id, json!({})),
                    Err(e) => sh2.respond_err(&id, -32603, &format!("Could not write {path}: {e}")),
                }
            });
        }
        "terminal/create" => {
            let limit = params["outputByteLimit"].as_u64().unwrap_or(256 * 1024) as usize;
            let env: Vec<(String, String)> = params["env"]
                .as_array()
                .map(|a| a.iter().filter_map(|e| Some((e["name"].as_str()?.to_string(), e["value"].as_str().unwrap_or("").to_string()))).collect())
                .unwrap_or_default();
            let (tid, _) = launch(sh, &params, env, limit, None);
            sh.respond(&id, json!({"terminalId": tid}));
        }
        "terminal/output" => {
            let job = lock_or_recover(&sh.jobs).get(params["terminalId"].as_str().unwrap_or("")).cloned();
            match job {
                Some(j) => {
                    let out = j.output_for_agent();
                    let tr = *lock_or_recover(&j.truncated);
                    sh.respond(&id, json!({"output": out, "truncated": tr, "exitStatus": j.exit_json()}));
                }
                None => sh.respond_err(&id, -32602, "Unknown terminal"),
            }
        }
        "terminal/wait_for_exit" => {
            let job = lock_or_recover(&sh.jobs).get(params["terminalId"].as_str().unwrap_or("")).cloned();
            match job {
                Some(j) => {
                    let sh2 = sh.clone();
                    std::thread::spawn(move || {
                        if let Some((c, s)) = j.wait_for_exit(&sh2.closed, WAIT_FOR_EXIT_TIMEOUT) {
                            sh2.respond(&id, json!({"exitCode": c, "signal": s}));
                        } else if !sh2.closed.load(Ordering::SeqCst) {
                            sh2.respond_err(&id, -32000, "Timed out waiting for terminal to exit");
                        }
                    });
                }
                None => sh.respond_err(&id, -32602, "Unknown terminal"),
            }
        }
        "terminal/kill" | "terminal/release" => {
            let tid = params["terminalId"].as_str().unwrap_or("").to_string();
            let job = if method == "terminal/release" { lock_or_recover(&sh.jobs).remove(&tid) } else { lock_or_recover(&sh.jobs).get(&tid).cloned() };
            if let Some(j) = job {
                if let Some(k) = lock_or_recover(&j.kill).take() {
                    if k.send(()).is_err() {
                        j.finish(None, Some("SIGINT".into()));
                    }
                }
                if method == "terminal/release" {
                    // Keep it for the window to show (bounded by JobStore); it is no longer the agent's.
                    lock_or_recover(&sh.jobs).insert(format!("released-{tid}"), j);
                }
            }
            sh.respond(&id, json!({}));
        }
        _ => sh.respond_err(&id, -32601, &format!("TermAI does not support {method}")),
    }
}

/// Starts a command for the agent (`params` as in terminal/create: command, args, cwd):
/// in the person's live shell when it is free (see shell_eligible), else on a hidden
/// channel. The swap keeps a second command from also claiming the shell before the
/// window sees it. Returns the terminal id (also the job's key in `jobs`) and the job.
fn launch(sh: &Arc<Shared>, params: &Value, env: Vec<(String, String)>, limit: usize, tool_call: Option<String>) -> (String, Arc<Job>) {
    let shell_cwd = lock_or_recover(&sh.shell_cwd).clone();
    let remote = matches!(sh.target, Target::Ssh(_));
    let line = build_command(params, &sh.local_cwd, remote, shell_cwd.as_deref());
    let local_exec = if remote { None } else { Some(build_local_exec(params, cfg!(windows))) };
    let tid = format!("term-{}", uuid::Uuid::new_v4().simple());
    let typed = shell_line(params, &sh.local_cwd, shell_cwd.as_deref());
    let in_shell = remote && env.is_empty() && shell_eligible(&typed) && sh.shell_ready.swap(false, Ordering::SeqCst);
    if in_shell {
        return type_in_shell(sh, tid, typed, line, limit, tool_call);
    }
    let shown = line.clone();
    let job = Arc::new(Job { command: shown.clone(), limit, ..Default::default() });
    let _ = job.began.set(std::time::Instant::now());
    lock_or_recover(&sh.jobs).insert(tid.clone(), job.clone());
    start_job(sh, job.clone(), line, local_exec, env);
    sh.emit(AcpEvent::Command { terminal: tid.clone(), command: shown, tool_call });
    (tid, job)
}

/// Hands a command to the window for the person's visible shell (`shell_ready` was taken).
fn type_in_shell(sh: &Arc<Shared>, tid: String, line: String, hidden_line: String, limit: usize, tool_call: Option<String>) -> (String, Arc<Job>) {
    let (kill_tx, kill_rx) = tokio::sync::oneshot::channel::<()>();
    let job = Arc::new(Job { command: line.clone(), limit, kill: Mutex::new(Some(kill_tx)), in_shell: AtomicBool::new(true), ..Default::default() });
    let _ = job.began.set(std::time::Instant::now());
    lock_or_recover(&sh.jobs).insert(tid.clone(), job.clone());
    sh.emit(AcpEvent::RunInShell(ShellRun { terminal: tid.clone(), job: job.clone(), line: line.clone(), hidden_line, kill: kill_rx }));
    sh.emit(AcpEvent::Command { terminal: tid.clone(), command: line, tool_call });
    (tid, job)
}

/// run_command in a local session: only ever in the person's shell, as that is what it is
/// for (the agent has a shell of its own). Says why when the shell isn't free.
fn launch_local(sh: &Arc<Shared>, command: &str, tool_call: Option<String>) -> Result<(String, Arc<Job>), String> {
    if command.contains(['\n', '\r']) {
        return Err("Not run: give one line (join commands with ; or &&).".into());
    }
    if command.chars().any(|c| c.is_control() && c != '\t') {
        return Err("Not run: control characters are not allowed in a terminal command.".into());
    }
    // The shell is free again a moment after the last command ended.
    let until = std::time::Instant::now() + Duration::from_secs(3);
    while !sh.shell_ready.swap(false, Ordering::SeqCst) {
        let mine = lock_or_recover(&sh.jobs).iter().find(|(_, j)| j.in_shell.load(Ordering::SeqCst) && !j.finished()).map(|(t, j)| (t.clone(), j.command.clone()));
        if let Some((tid, cmd)) = mine {
            return Err(format!("Not run: `{cmd}` is still running in the terminal (job_id: {tid}). Type into it with send_input, wait for it with command_output, or stop it with stop_command."));
        }
        if std::time::Instant::now() >= until || sh.closed.load(Ordering::SeqCst) {
            return Err("Not run: the person's terminal isn't at an empty prompt (something runs there, or they are typing). Use your own shell if the command asks nothing; otherwise tell the person what you need the terminal for.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let tid = format!("term-{}", uuid::Uuid::new_v4().simple());
    Ok(type_in_shell(sh, tid, command.to_string(), command.to_string(), MCP_JOB_LIMIT, tool_call))
}

// ---------- TermAI's own tools for the agent (MCP over ACP) ----------
//
// Claude Code's ACP adapter runs its own Bash/Read/Edit/… on this PC, never through the
// ACP client. So in SSH sessions TermAI serves it a small MCP server, "termai", over the
// ACP connection itself (`"type": "acp"` in session/new; the agent sends each MCP
// request as an `mcp/message` request). Shapes follow @agentclientprotocol/sdk 2.15
// (`mcp/core.js`: the envelope {serverId, requestId, method, params, sessionId?,
// toolCallId?} and the answer `{result}` or `{error}`) and MCP 2026-07-28 (no
// `initialize`; `server/discover` first, then tools/list and tools/call).

/// The only MCP revision the MCP-over-ACP binding carries.
pub const MCP_PROTOCOL_VERSION: &str = "2026-07-28";
const MCP_META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const MCP_META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";
/// The server's name; Claude Code calls its tools `mcp__termai__<tool>`.
pub const MCP_SERVER_NAME: &str = "termai";
pub const MCP_TOOL_PREFIX: &str = "mcp__termai__";
/// The most output one tool answer carries (start and end kept).
const MCP_OUTPUT_MAX: usize = 30_000;
/// What a command's job keeps (its end) while it runs.
const MCP_JOB_LIMIT: usize = 1024 * 1024;
const RUN_DEFAULT_SECS: f64 = 120.0;
const RUN_MAX_SECS: f64 = 600.0;

/// The tools of the "termai" server (MCP `tools/list`).
pub fn mcp_tools() -> Value {
    json!([
        {
            "name": "run_command",
            "title": "Run a command on the server",
            "description": "Runs a shell command on the server the person is connected to over SSH, as their SSH user. When their terminal is idle it is typed into their visible shell (they see it; cd, environment and sudo state carry over), otherwise it runs in a separate session on the same server. Use this for everything on the server, including searching: grep, find, rg, ls, cat, systemctl, journalctl, git, package managers. Commands that ask for a password, passphrase, username, token or 2FA code (sudo, git push, ssh, docker login, mysql -p) are fine: it returns early when one waits at such a prompt, then call ask_secret with its job_id and TermAI asks the person securely and types it in. Never put secrets in the command. Otherwise use non-interactive flags (-y, --no-pager). Returns the output (long output keeps its start and end) and the exit code. A command still running after timeout_seconds keeps running: you get the output so far and a job_id for command_output / stop_command.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "The command line (POSIX sh) to run on the server."},
                    "description": {"type": "string", "description": "A short plain-English summary of what the command does, shown to the person (e.g. \"Check firewall rules\"). Under 8 words."},
                    "timeout_seconds": {"type": "number", "description": "How long to wait for it to finish before returning (default 120, at most 600)."},
                    "cwd": {"type": "string", "description": "Server folder to run it in (absolute POSIX path). Default: the folder the person's shell is in."}
                },
                "required": ["command"]
            }
        },
        {
            "name": "command_output",
            "title": "Output of a running command",
            "description": "Waits for a command that run_command left running (by its job_id) and returns its output so far and, once it ended, its exit code.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {"type": "string", "description": "The job_id run_command returned."},
                    "wait_seconds": {"type": "number", "description": "How long to wait for it to finish first (default 30, at most 600; 0 = don't wait)."}
                },
                "required": ["job_id"]
            }
        },
        {
            "name": "stop_command",
            "title": "Stop a running command",
            "description": "Stops a command that run_command left running (Ctrl+C) and returns its last output.",
            "inputSchema": {
                "type": "object",
                "properties": {"job_id": {"type": "string", "description": "The job_id run_command returned."}},
                "required": ["job_id"]
            }
        },
        {
            "name": "send_input",
            "title": "Type into the running command",
            "description": "Types into a command that run_command left running: answer a question it asks ([Y/n], a menu, a name), type a line into a shell or REPL it opened, or press a key. Returns what it printed since. Never for passwords, passphrases, tokens or codes: use ask_secret.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {"type": "string", "description": "The job_id run_command returned. Default: the command that is running now."},
                    "text": {"type": "string", "description": "Text to type. Enter is pressed after it unless enter is false."},
                    "enter": {"type": "boolean", "description": "Press Enter after the text (default true)."},
                    "key": {"type": "string", "enum": ["ctrl_c", "ctrl_d", "ctrl_z", "enter", "escape", "tab", "up", "down", "q", "space"], "description": "A single key to press instead of text."}
                }
            }
        },
        {
            "name": "read_file",
            "title": "Read a file on the server",
            "description": format!("Reads a text file on the server (over SFTP, as the SSH user) and returns its lines numbered like `cat -n`: at most {} lines or {} characters per call, lines over {} characters cut. Relative paths are taken from the folder the person's shell is in. For files the SSH user can't read, use run_command with sudo (e.g. `sudo cat`).", crate::agent_files::READ_MAX_LINES, crate::agent_files::READ_MAX_CHARS, crate::agent_files::LINE_MAX_CHARS),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "POSIX path on the server."},
                    "offset": {"type": "number", "description": "First line to show (1-based)."},
                    "limit": {"type": "number", "description": "How many lines to show."}
                },
                "required": ["path"]
            }
        },
        {
            "name": "edit_file",
            "title": "Edit a file on the server",
            "description": "Replaces one exact piece of text in a file on the server. old_text must match exactly one place in the file, including indentation; read the file first. The file keeps its owner and permissions. If the SSH user can't write it, use run_command with sudo instead.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "POSIX path on the server."},
                    "old_text": {"type": "string", "description": "The exact text to replace (one match)."},
                    "new_text": {"type": "string", "description": "The text to put in its place."}
                },
                "required": ["path", "old_text", "new_text"]
            }
        },
        {
            "name": "write_file",
            "title": "Write a file on the server",
            "description": "Writes a whole file on the server (creating it and any missing folders, or replacing it). Prefer edit_file for changes to an existing file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "POSIX path on the server."},
                    "content": {"type": "string", "description": "The file's full new content."}
                },
                "required": ["path", "content"]
            }
        }
    ])
}

/// The same command tools for a local session, where they type into the person's shell.
fn mcp_shell_tools(shell: &str) -> Vec<Value> {
    let mut list: Vec<Value> = mcp_tools().as_array().cloned().unwrap_or_default().into_iter().filter(|t| t["name"].as_str().is_some_and(is_command_tool)).collect();
    if let Some(run) = list.iter_mut().find(|t| t["name"] == "run_command") {
        run["title"] = "Run a command in the person's terminal".into();
        run["description"] = format!("Types a command into the person's visible terminal ({shell}) on this computer and returns its output and exit code. They see it, and its folder, environment and sign-ins carry over. ALWAYS use this instead of your own shell for a command that asks for something or needs a real terminal: ssh to a server, sudo, git push or docker login that wants a password, installers with questions. Your own shell can't answer prompts; here TermAI asks the person for passwords in a secure prompt and types them in (ask_secret), and send_input answers other questions. Also use it when the person wants to see something run in their terminal. For everything else your own shell is fine. Never put secrets in the command. A command still running after timeout_seconds keeps running: you get the output so far and a job_id for command_output, send_input and stop_command. After `ssh host` has signed in, the result says how to go on in the shell it opened.").into();
        let props = &mut run["inputSchema"]["properties"];
        props["command"]["description"] = format!("The command line, written for {shell}. One line.").into();
        props.as_object_mut().map(|o| o.remove("cwd"));
    }
    list
}

/// ask_user, offered wherever the credential tools are.
fn ask_user_tool() -> Value {
    json!({
        "name": "ask_user",
        "title": "Ask the person a question",
        "description": "Asks the person something only they can answer; it shows as a question that waits for them. Their answer comes as the next message, so end your turn right after calling this. Not for permission (TermAI handles that), secrets (use ask_secret) or progress updates.",
        "inputSchema": {"type": "object", "properties": {"question": {"type": "string", "description": "The question, with the choices if there are any."}}, "required": ["question"]}
    })
}

fn is_command_tool(name: &str) -> bool {
    matches!(name, "run_command" | "command_output" | "stop_command" | "send_input")
}

fn is_server_tool(name: &str) -> bool {
    is_command_tool(name) || crate::agent_files::is_file_tool(name)
}

fn is_mcp_tool(name: &str) -> bool {
    is_server_tool(name) || is_cred_tool(name) || name == "ask_user" || crate::crosstalk::is_tool(name)
}

/// Which of its tools a "termai" server offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    /// run_command, read_file, … on the server (SSH sessions).
    pub server: bool,
    /// run_command, … in the person's local shell (its name).
    pub shell: Option<String>,
    /// ask_secret, request_credentials, send_secret, and ask_user.
    pub cred: bool,
    /// The thread tools (crosstalk.rs).
    pub cross: bool,
}

impl Offer {
    fn has(&self, name: &str) -> bool {
        (self.server && is_server_tool(name)) || (self.shell.is_some() && is_command_tool(name)) || (self.cred && (is_cred_tool(name) || name == "ask_user")) || (self.cross && crate::crosstalk::is_tool(name))
    }
}

/// TermAI's credential tools (served to every agent that takes MCP over ACP).
pub fn is_cred_tool(name: &str) -> bool {
    matches!(name, "ask_secret" | "request_credentials" | "send_secret")
}

/// The credential tools' MCP definitions.
pub fn mcp_cred_tools() -> Value {
    let kinds = json!(["password", "passphrase", "username", "otp", "token", "other"]);
    let submit = json!({"type": "string", "enum": ["enter", "none", "eof"], "description": "What follows the value: enter (default) presses Enter, as for a normal prompt; none types nothing after it; eof ends input with Ctrl+D. The value is typed only while the command waits at its own password prompt (which hides typing)."});
    json!([
        {
            "name": "ask_secret",
            "title": "Ask the person for a secret, securely",
            "description": "ALWAYS use this when a command you ran is waiting for a password, passphrase, username, token or 2FA/verification code (for example `[sudo] password for deploy:`, `Password for 'https://github.com':`, `Enter passphrase for key`). TermAI shows the person a secure prompt and types what they enter straight into the running command; you never see the secret, only {\"status\":\"entered\"} (usernames come back as value), \"declined\", or \"no_running_command\". Start the command first (run_command), then call this while it waits. Never ask the person to paste secrets into chat. Never put secrets on a command line, in environment variables or in files (no `echo pw | sudo -S`, no --password=…).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": kinds, "description": "What the prompt asks for (default password)."},
                    "label": {"type": "string", "description": "Shown to the person, e.g. \"sudo password for deploy on web-01\"."},
                    "target": {"type": "string", "description": "What it is for, e.g. \"deploy@web-01\", \"https://github.com\", \"~/.ssh/id_ed25519\". Used to offer a saved value from the person's keychain."},
                    "submit": submit.clone(),
                    "job_id": {"type": "string", "description": "The job_id of the command to type into, when run_command returned one. Default: the command that is running now."}
                },
                "required": ["label"]
            }
        },
        {
            "name": "request_credentials",
            "title": "Collect sign-in details ahead",
            "description": "Collect several credentials at once in ONE secure card (e.g. username + password or token for docker login, git, net use) before the prompts appear; nothing is typed yet. Returns handles for the secret fields (pass each to send_secret when its prompt shows) and the usernames in plain text. Never ask the person to paste secrets into chat. Never put secrets on a command line, in env vars or in files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "label": {"type": "string", "description": "Shown to the person, e.g. \"Sign in to GitHub\"."},
                    "target": {"type": "string", "description": "What it is for, e.g. \"https://github.com\"."},
                    "fields": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": {"type": "string", "description": "Short id, e.g. user or pass."},
                                "kind": {"type": "string", "enum": kinds},
                                "label": {"type": "string", "description": "e.g. \"GitHub username\", \"Personal access token\"."}
                            },
                            "required": ["id", "kind", "label"]
                        }
                    }
                },
                "required": ["label", "fields"]
            }
        },
        {
            "name": "send_secret",
            "title": "Type a collected secret into the running command",
            "description": "Types a secret collected with request_credentials (by its handle) into the running command, when its password prompt appears. You never see the value. Returns {\"status\":\"sent\"} or an error (unknown or expired handle, nothing running, no password prompt showing). Never ask the person to paste secrets into chat. Never put secrets on a command line, in env vars or in files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "handle": {"type": "string", "description": "A handle from request_credentials."},
                    "submit": submit,
                    "job_id": {"type": "string", "description": "The job_id of the command to type into. Default: the command that is running now."}
                },
                "required": ["handle"]
            }
        }
    ])
}

/// The tools a "termai" server lists.
pub fn mcp_tools_for(o: &Offer) -> Value {
    let mut list = match &o.shell {
        _ if o.server => mcp_tools().as_array().cloned().unwrap_or_default(),
        Some(shell) => mcp_shell_tools(shell),
        None => vec![],
    };
    if o.cred {
        list.extend(mcp_cred_tools().as_array().cloned().unwrap_or_default());
        list.push(ask_user_tool());
    }
    if o.cross {
        list.extend(crate::crosstalk::mcp_tools());
    }
    Value::Array(list)
}

/// The short name of a TermAI tool a permission request is about (`mcp__termai__edit_file`
/// → `edit_file`): only from structured identifiers (`name` or `_meta.claudeCode.toolName`),
/// never from display titles.
fn termai_tool_of(tc: &Value) -> Option<String> {
    [&tc["name"], &tc["_meta"]["claudeCode"]["toolName"]]
        .iter()
        .filter_map(|v| v.as_str())
        .find_map(|n| n.trim().strip_prefix(MCP_TOOL_PREFIX).map(str::to_string))
        .filter(|t| is_mcp_tool(t))
}

/// Extracts the normalized ACP tool kind from a permission request's `toolCall`
/// (e.g. `read`, `search`, `think`, `fetch`, `edit`, `delete`, `execute`).
pub fn permission_kind_of(tc: &Value) -> String {
    tc["kind"].as_str().unwrap_or("").trim().to_ascii_lowercase()
}

fn format_argv(items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let cmd = items[0].as_str();
    let args = &items[1..];
    if matches!(cmd, "bash" | "sh" | "/bin/bash" | "/bin/sh") && args.len() == 2 && matches!(args[0].as_str(), "-c" | "-lc") {
        return args[1].clone();
    }
    if matches!(cmd.to_ascii_lowercase().as_str(), "cmd" | "cmd.exe") && args.len() == 2 && args[0].eq_ignore_ascii_case("/c") {
        return args[1].clone();
    }
    if matches!(cmd.to_ascii_lowercase().as_str(), "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe")
        && args.len() == 2
        && (args[0].eq_ignore_ascii_case("-c") || args[0].eq_ignore_ascii_case("-command"))
    {
        return args[1].clone();
    }
    if args.is_empty() {
        cmd.to_string()
    } else {
        std::iter::once(cmd.to_string()).chain(args.iter().map(|a| sh_quote(a))).collect::<Vec<_>>().join(" ")
    }
}

fn value_to_command(v: &Value, extra_args: Option<&Value>) -> Option<String> {
    if let Some(s) = v.as_str() {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(args) = extra_args.and_then(Value::as_array) {
            let parts: Vec<String> = args.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            if !parts.is_empty() {
                let mut full = Vec::with_capacity(parts.len() + 1);
                full.push(s.to_string());
                full.extend(parts);
                return Some(format_argv(&full));
            }
        }
        return Some(s.to_string());
    }
    if let Some(arr) = v.as_array() {
        let parts: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if !parts.is_empty() {
            return Some(format_argv(&parts));
        }
    }
    None
}

/// Extracts the command (or file path, if no command key is present) from a permission
/// request's `rawInput`, checking `command`, `cmd`, `argv`, `script`, `file_path`, and `path`.
pub fn permission_command_of(raw: &Value) -> String {
    let extra_args = raw.get("args");
    // (`CommandLine`: Antigravity.)
    for key in ["command", "cmd", "CommandLine"] {
        if let Some(c) = raw.get(key).and_then(|v| value_to_command(v, extra_args)) {
            return c;
        }
    }
    if let Some(c) = raw.get("argv").and_then(|v| value_to_command(v, None)) {
        return c;
    }
    for key in ["script", "file_path", "path"] {
        if let Some(s) = raw.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            return s.to_string();
        }
    }
    String::new()
}

/// Whether an ACP permission request's toolCall is a web search or web fetch
/// (and not a local file search like Grep or Glob).
pub fn is_web_tool_call(tc: &Value) -> bool {
    if termai_tool_of(tc).is_some() {
        return false;
    }
    let kind = tc["kind"].as_str().unwrap_or("").to_ascii_lowercase();
    // Explicit command, file and non-web kinds take precedence over display
    // titles and even tool names, since this decision affects auto-approval.
    if !matches!(kind.as_str(), "" | "other" | "search" | "fetch") {
        return false;
    }
    let raw = &tc["rawInput"];
    if ["command", "cmd", "CommandLine", "argv", "script", "pattern", "path", "file_path", "glob", "directory", "include"]
        .iter()
        .any(|k| raw.get(*k).is_some_and(|v| !v.is_null()))
    {
        return false;
    }
    let has_web_input = ["query", "url", "search_query", "q"]
        .iter()
        .any(|k| raw.get(*k).and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()));
    if kind == "fetch" || (kind == "search" && has_web_input) {
        return true;
    }
    const WEB_NAMES: &[&str] = &[
        "websearch",
        "web_search",
        "webfetch",
        "web_fetch",
        "google_web_search",
        "google_search",
        "search_web",
        "fetch_url",
        "internet_search",
    ];
    let name = tc["name"].as_str().filter(|s| !s.trim().is_empty());
    let meta = tc["_meta"]["claudeCode"]["toolName"].as_str().filter(|s| !s.trim().is_empty());
    let title = tc["title"].as_str().filter(|_| name.is_none() && meta.is_none());
    for s in [name, meta, title].into_iter().flatten() {
        let lower = s.trim().to_ascii_lowercase();
        let first = lower.split(|c: char| c.is_whitespace() || c == ':').next().unwrap_or("");
        if WEB_NAMES.contains(&first)
            || lower.starts_with("web search")
            || lower.starts_with("web fetch")
            || lower.starts_with("search the web")
        {
            return true;
        }
    }
    false
}

/// What one `mcp/message` request asks of the "termai" server.
#[derive(Debug, PartialEq)]
pub enum McpStep {
    /// Answer at once with this `mcp/message` result (`{"result": …}` or `{"error": …}`).
    Answer(Value),
    /// Run this tool (tools/call), then answer with `mcp_tool_result`.
    Call { name: String, args: Value },
}

fn mcp_error(code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({ "error": e })
}

/// Decides how to answer an inner MCP request (`method`, its `params`). Pure, for the tests.
#[cfg(test)]
pub fn mcp_step(method: &str, params: &Value) -> McpStep {
    mcp_step_for(method, params, true)
}

/// [`mcp_step`] for a server that offers all tools (`full`) or only the credential tools.
#[cfg(test)]
pub fn mcp_step_for(method: &str, params: &Value, full: bool) -> McpStep {
    mcp_step_offer(method, params, &Offer { server: full, cred: true, ..Default::default() })
}

/// Decides how to answer an inner MCP request for a server offering `offer`.
pub fn mcp_step_offer(method: &str, params: &Value, offer: &Offer) -> McpStep {
    // Every MCP 2026-07-28 request names its revision in params._meta.
    match params["_meta"][MCP_META_VERSION].as_str() {
        None => return McpStep::Answer(mcp_error(-32602, &format!("Invalid params: missing {MCP_META_VERSION} in params._meta"), None)),
        Some(v) if v != MCP_PROTOCOL_VERSION => {
            return McpStep::Answer(mcp_error(-32022, "Unsupported protocol version", Some(json!({"supported": [MCP_PROTOCOL_VERSION], "requested": v}))))
        }
        _ => {}
    }
    mcp_step_inner(method, params, offer)
}

/// What the server tells the model about itself.
fn mcp_instructions(offer: &Offer) -> &'static str {
    if offer.cross && !offer.cred {
        "TermAI's thread tools, for the person's OTHER terminals. Leave them alone unless the task names another thread or server, or can't be done from this session. list_threads shows those threads (some with their own AI agent); read_thread, run_in_thread, send_to_thread, message_thread and open_thread look into them and work in them; wait_for_thread, run_in_threads, copy_between_threads, stop_thread, close_thread and search_threads wait for one, work in several at once, move files between their hosts, stop or close one, and search them (archived threads only as a last resort)."
    } else if offer.server {
        "Tools that act on the server the person is connected to over SSH, as their SSH user: run_command (any shell command, including grep/find/rg), read_file, edit_file, write_file. Paths are POSIX paths on the server. When a command waits for a password, passphrase, username, token or 2FA code, TermAI asks the person securely and types it in (call ask_secret, or request_credentials + send_secret, if it hasn't); never ask for secrets in chat. send_input answers other questions a command asks."
    } else if offer.shell.is_some() {
        "The person's own terminal on this computer: run_command types a command into it. Use it for commands that ask for something or need a real terminal (ssh, sudo, git push with a password, installers with questions): TermAI asks the person for passwords securely and types them in (ask_secret), and send_input answers other questions. Your own shell can't do that. Never ask for secrets in chat."
    } else {
        "TermAI's credential tools: when a command running in the person's TermAI terminal waits for a password, passphrase, username, token or 2FA code, call ask_secret (or request_credentials + send_secret). TermAI asks the person securely and types it in; you never see it. Never ask for secrets in chat."
    }
}

fn mcp_step_inner(method: &str, params: &Value, offer: &Offer) -> McpStep {
    let mut server_info = serde_json::Map::new();
    server_info.insert(MCP_META_SERVER_INFO.into(), json!({"name": MCP_SERVER_NAME, "title": "TermAI", "version": env!("CARGO_PKG_VERSION")}));
    let server_info = Value::Object(server_info);
    match method {
        "server/discover" => McpStep::Answer(json!({"result": {
            "resultType": "complete",
            "supportedVersions": [MCP_PROTOCOL_VERSION],
            "capabilities": {"tools": {}},
            "instructions": mcp_instructions(offer),
            "ttlMs": 0,
            "cacheScope": "private",
            "_meta": server_info
        }})),
        "tools/list" => McpStep::Answer(json!({"result": {
            "resultType": "complete",
            "tools": mcp_tools_for(offer),
            "ttlMs": 0,
            "cacheScope": "private",
            "_meta": server_info
        }})),
        "ping" => McpStep::Answer(json!({"result": {"resultType": "complete"}})),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            if !offer.has(name) {
                return McpStep::Answer(mcp_error(-32602, &format!("Unknown tool: {name}"), None));
            }
            let args = if params["arguments"].is_object() { params["arguments"].clone() } else { json!({}) };
            McpStep::Call { name: name.to_string(), args }
        }
        other => McpStep::Answer(mcp_error(-32601, &format!("Method not found: {other}"), None)),
    }
}

/// The `mcp/message` result for a finished tool call.
pub fn mcp_tool_result(ok: bool, text: &str) -> Value {
    json!({"result": {"resultType": "complete", "content": [{"type": "text", "text": text}], "isError": !ok}})
}

fn handle_mcp(sh: &Arc<Shared>, id: Value, params: Value) {
    let ours = lock_or_recover(&sh.mcp_server).clone();
    let server = params["serverId"].as_str().unwrap_or("");
    if server.is_empty() || ours.as_deref() != Some(server) {
        sh.respond_err(&id, -32002, "MCP server registration unavailable");
        return;
    }
    let method = params["method"].as_str().unwrap_or("");
    match mcp_step_offer(method, &params["params"], &sh.offer()) {
        McpStep::Answer(v) => sh.respond(&id, v),
        McpStep::Call { name, args } => {
            let tool_call = params["toolCallId"].as_str().map(str::to_string);
            let sh = sh.clone();
            // Commands can take minutes: never on the reading thread.
            std::thread::spawn(move || {
                let (ok, text) = run_mcp_tool(&sh, &name, &args, tool_call);
                sh.respond(&id, mcp_tool_result(ok, &text));
            });
        }
    }
}

/// Where a file tool's path points: the session's machine, and the path resolved
/// against the shell's folder (SSH; relative paths without one start in the login's
/// home) or the home folder (local).
fn file_target(sh: &Shared, path: &str) -> (crate::agent_files::Host, String) {
    use crate::agent_files::{resolve_path, Host};
    match &sh.target {
        Target::Ssh(ssh) => {
            let cwd = lock_or_recover(&sh.shell_cwd).clone();
            (Host::Ssh(ssh.clone()), resolve_path(path, cwd.as_deref(), None, false))
        }
        Target::Local => {
            let home = directories::UserDirs::new().map(|d| d.home_dir().to_string_lossy().to_string());
            (Host::Local, resolve_path(path, None, home.as_deref(), cfg!(windows)))
        }
    }
}

fn secs_arg(args: &Value, key: &str, default: f64) -> Duration {
    let v = &args[key];
    let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().trim_end_matches('s').parse().ok())).unwrap_or(default);
    Duration::from_secs_f64(if n.is_finite() { n.clamp(0.0, RUN_MAX_SECS) } else { default })
}

/// What a command did so far, for the model: its output (start and end of long output),
/// then the exit code, or that it still runs and how to follow it.
fn command_report(tid: &str, job: &Job) -> String {
    report_of(tid, job, &job.output_for_agent())
}

fn report_of(tid: &str, job: &Job, out: &str) -> String {
    let out = out.trim_end();
    let mut t = if out.trim().is_empty() { "(no output)".to_string() } else { crate::app::clip_middle(out, MCP_OUTPUT_MAX) };
    if *lock_or_recover(&job.truncated) {
        t = format!("(earlier output was dropped)\n{t}");
    }
    match &*lock_or_recover(&job.exit) {
        Some((Some(c), _)) => t.push_str(&format!("\n\n[exit code {c}]")),
        Some((None, Some(sig))) => t.push_str(&format!("\n\n[ended by {sig}]")),
        Some((None, None)) => t.push_str("\n\n[ended; exit code unknown]"),
        None => t.push_str(&format!(
            "\n\n[Still running after {} s. job_id: {tid}. Call command_output with this job_id to wait for more, send_input to type into it, or stop_command to stop it.]",
            job.began.get().map(|t| t.elapsed().as_secs()).unwrap_or(0)
        )),
    }
    t
}

/// The credential prompt a running command's output ends with, if any.
pub fn job_prompt(job: &Job) -> Option<crate::credentials::Detected> {
    let out = lock_or_recover(&job.output).clone();
    let trimmed = out.trim_end_matches(['\n', '\r']);
    if trimmed.len() != out.len() {
        // A newline after it: the program is not waiting on that line.
        return None;
    }
    let mut lines: Vec<String> = trimmed.lines().map(str::to_string).collect();
    let last = lines.pop()?;
    let recent: Vec<String> = lines.into_iter().rev().take(6).rev().collect();
    crate::credentials::classify(&last, &recent, Some(&job.command))
}

/// What a command still waits for when the agent hears back.
#[derive(Debug)]
enum Waits {
    Secret(crate::credentials::Detected),
    /// Something else on its last line (a question, a shell it opened), or a full screen.
    Input(String),
}

/// How long the window gets to put up its card for a password prompt.
const CARD_GRACE: Duration = Duration::from_secs(4);
/// The longest one tool call waits for the person at a card.
const CARD_MAX: Duration = Duration::from_secs(30 * 60);
/// A question is only taken for one after this long without output (a shell's own prompt: sooner).
const QUESTION_QUIET: Duration = Duration::from_secs(5);
const SHELL_QUIET: Duration = Duration::from_millis(1500);
/// What was typed has had its effect after this long without output.
const SETTLED: Duration = Duration::from_millis(800);

/// Waits at most `d` for the command to end, returning early (with what it asks for)
/// when it stops at a prompt. While the person answers a password prompt in TermAI's
/// secure card, the wait goes on and then gives the command time to carry on: the agent
/// gets the command's result instead of a question that is already settled.
/// `settle`: something was typed into it, so return once its output calms down.
fn wait_for(sh: &Shared, job: &Job, d: Duration, settle: bool) -> Option<Waits> {
    struct Watching<'a>(&'a AtomicU64);
    impl Drop for Watching<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    sh.waits.fetch_add(1, Ordering::SeqCst);
    let _watching = Watching(&sh.waits);
    let checks = sh.checks.load(Ordering::SeqCst);
    let began = std::time::Instant::now();
    let mut until = began + d;
    loop {
        let now = std::time::Instant::now();
        if job.card.load(Ordering::SeqCst) && began.elapsed() < CARD_MAX {
            until = until.max(now + Duration::from_secs(15));
        }
        if now >= until || sh.closed.load(Ordering::SeqCst) || sh.checks.load(Ordering::SeqCst) != checks {
            return None;
        }
        if job.wait_timeout((until - now).min(Duration::from_millis(200))) {
            return None;
        }
        if job.card.load(Ordering::SeqCst) {
            continue;
        }
        let quiet = job.quiet().min(began.elapsed());
        if quiet < Duration::from_millis(600) {
            continue;
        }
        if !job.prompt_answered() {
            if let Some(asks) = job_prompt(job) {
                let card_comes = sh.auto_cards.load(Ordering::SeqCst) && asks.confidence >= crate::credentials::MIN_CONFIDENCE;
                if card_comes && quiet < CARD_GRACE {
                    continue;
                }
                return Some(Waits::Secret(asks));
            }
            let line = job.open_line();
            let full = job.full_screen.load(Ordering::SeqCst);
            if (quiet >= SHELL_QUIET && (full || crate::app::is_shell_prompt(&line))) || (quiet >= QUESTION_QUIET && crate::app::looks_like_prompt(&line)) {
                return Some(Waits::Input(if full { String::new() } else { line }));
            }
        }
        if settle && quiet >= SETTLED {
            if job.full_screen.load(Ordering::SeqCst) {
                return Some(Waits::Input(String::new()));
            }
            let line = job.open_line();
            return (crate::app::looks_like_prompt(&line) && !job.prompt_answered()).then_some(Waits::Input(line));
        }
    }
}

/// The hint after a command report when the command waits for something.
fn with_prompt_hint(mut report: String, tid: &str, waits: Option<Waits>) -> String {
    match waits {
        Some(Waits::Secret(d)) => {
            let tool = if d.kind == crate::credentials::Kind::Username { "ask_secret (kind: username)" } else { "ask_secret" };
            report.push_str(&format!(
                "\n[Waiting for input: it asks for a {} (\"{}\"). Call {tool} with job_id \"{tid}\" so TermAI asks the person securely and types it in. Never ask for it in chat.]",
                d.kind.word(),
                crate::credentials::redact(d.prompt.trim())
            ));
        }
        Some(Waits::Input(line)) => {
            let what = if line.is_empty() { "a full-screen program is open".to_string() } else { format!("\"{}\"", crate::credentials::redact(&crate::app::one_line(&line, 200))) };
            report.push_str(&format!("\n[It looks like it is waiting for input: {what}. Type into it with send_input (job_id \"{tid}\"), or stop it with stop_command.]"));
        }
        None => {}
    }
    report
}

/// The command a credential tool types into: the named job, else the newest one the
/// agent started that still runs, else none (the window then uses its visible shell).
fn cred_job(sh: &Shared, args: &Value) -> Result<Option<(String, Arc<Job>)>, String> {
    if let Some(tid) = args["job_id"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
        return match find_job(sh, tid) {
            Some(j) if !j.finished() => Ok(Some((tid.to_string(), j))),
            // What it would have been typed into is over (the person answered the prompt
            // by themselves, or it gave up): the agent needs its outcome, not an error.
            Some(j) => Err(format!("Nothing was asked or typed: that command has already ended.\n{}", command_report(tid, &j))),
            None => Err(format!("There is no command with job_id \"{tid}\".")),
        };
    }
    let mine = lock_or_recover(&sh.mcp_jobs).clone();
    for tid in mine.iter().rev() {
        if let Some(j) = find_job(sh, tid).filter(|j| !j.finished()) {
            return Ok(Some((tid.clone(), j)));
        }
    }
    let jobs = lock_or_recover(&sh.jobs);
    let active = jobs.iter().find(|(_, j)| !j.finished()).map(|(t, j)| (t.clone(), j.clone()));
    Ok(active)
}

/// ask_secret / request_credentials / send_secret: hands the call to the window (which
/// shows the secure card or types a stored secret) and waits for its answer. The answer
/// never carries a secret.
fn run_cred_tool(sh: &Arc<Shared>, name: &str, args: &Value) -> (bool, String) {
    let job = if name == "request_credentials" {
        None
    } else {
        match cred_job(sh, args) {
            Ok(j) => j,
            Err(e) => return (false, e),
        }
    };
    let (tx, rx) = mpsc::channel();
    sh.emit(AcpEvent::Credential(CredCall { tool: name.to_string(), args: args.clone(), job, reply: tx }));
    // The person may take a while (finding a password, a 2FA app).
    match rx.recv_timeout(Duration::from_secs(30 * 60)) {
        Ok(text) => {
            let ok = !text.contains("\"status\":\"error\"") && !text.contains("\"status\":\"no_running_command\"");
            (ok, text)
        }
        Err(_) => (true, crate::credentials::result_declined()),
    }
}

/// send_input: the window types it (it knows whether a card is open and what is secret);
/// then what the command printed since.
fn send_input(sh: &Arc<Shared>, args: &Value) -> (bool, String) {
    let job = match cred_job(sh, args) {
        Ok(j) => j,
        Err(e) => return (false, e),
    };
    let (before, notes) = job.as_ref().map(|(_, j)| j.seen()).unwrap_or_default();
    let (tx, rx) = mpsc::channel();
    sh.emit(AcpEvent::Credential(CredCall { tool: "send_input".into(), args: args.clone(), job: job.clone(), reply: tx }));
    let said = rx.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| format!("{NOT_SENT} TermAI gave no answer."));
    if said.starts_with(NOT_SENT) {
        return (false, said);
    }
    // Into something the agent didn't start: the window has watched the terminal.
    let Some((tid, job)) = job else { return (true, said) };
    let waits = wait_for(sh, &job, Duration::from_secs(10), true);
    (true, with_prompt_hint(report_of(&tid, &job, &job.output_since(&before, notes)), &tid, waits))
}

/// How a refusal of send_input starts.
pub const NOT_SENT: &str = "Not sent:";

fn find_job(sh: &Shared, tid: &str) -> Option<Arc<Job>> {
    let jobs = lock_or_recover(&sh.jobs);
    jobs.get(tid).or_else(|| jobs.get(&format!("released-{tid}"))).cloned()
}

/// Runs one of TermAI's tools for the agent (blocking; on its own thread). Returns
/// (ok, text for the model).
fn run_mcp_tool(sh: &Arc<Shared>, name: &str, args: &Value, tool_call: Option<String>) -> (bool, String) {
    match name {
        "run_command" => {
            let command = args["command"].as_str().unwrap_or("").trim().to_string();
            if command.is_empty() {
                return (false, "No command was given.".into());
            }
            let mut params = json!({"command": command});
            if let Some(cwd) = args["cwd"].as_str().filter(|c| !c.trim().is_empty()) {
                params["cwd"] = json!(cwd);
            }
            let wait = secs_arg(args, "timeout_seconds", RUN_DEFAULT_SECS).max(Duration::from_secs(1));
            let local = lock_or_recover(&sh.mcp_shell).is_some();
            let (tid, job) = if local {
                match launch_local(sh, &command, tool_call) {
                    Ok(x) => x,
                    Err(e) => return (false, e),
                }
            } else {
                launch(sh, &params, vec![], MCP_JOB_LIMIT, tool_call)
            };
            {
                let mut l = lock_or_recover(&sh.mcp_jobs);
                l.retain(|t| find_job(sh, t).is_some_and(|j| !j.finished()));
                l.push(tid.clone());
            }
            let waits = wait_for(sh, &job, wait, false);
            (true, with_prompt_hint(command_report(&tid, &job), &tid, waits))
        }
        "send_input" => send_input(sh, args),
        "ask_user" => {
            let (tx, rx) = mpsc::channel();
            sh.emit(AcpEvent::Credential(CredCall { tool: name.to_string(), args: args.clone(), job: None, reply: tx }));
            let said = rx.recv_timeout(Duration::from_secs(60)).unwrap_or_default();
            (!said.is_empty(), if said.is_empty() { "No question was given.".into() } else { said })
        }
        "command_output" | "stop_command" => {
            let tid = args["job_id"].as_str().unwrap_or("").trim().to_string();
            let Some(job) = find_job(sh, &tid) else { return (false, format!("There is no command with job_id \"{tid}\".")) };
            let wait = if name == "stop_command" {
                if let Some(k) = lock_or_recover(&job.kill).take() {
                    if k.send(()).is_err() {
                        job.finish(None, Some("SIGINT".into()));
                    }
                }
                Duration::from_secs(10)
            } else {
                secs_arg(args, "wait_seconds", 30.0)
            };
            let waits = wait_for(sh, &job, wait, false);
            (true, with_prompt_hint(command_report(&tid, &job), &tid, waits))
        }
        t if is_cred_tool(t) => run_cred_tool(sh, t, args),
        t if crate::crosstalk::is_tool(t) => {
            // Done by the window, across its sessions; it answers within the tool's own
            // wait (at most 10 minutes) or when the person stops it.
            let (tx, rx) = mpsc::channel();
            sh.emit(AcpEvent::Cross(CrossCall { tool: t.to_string(), args: args.clone(), tool_call, reply: tx }));
            rx.recv_timeout(Duration::from_secs(15 * 60)).unwrap_or((false, "TermAI gave no answer.".into()))
        }
        t if crate::agent_files::is_file_tool(t) => {
            let path = args["path"].as_str().unwrap_or("").to_string();
            let (host, resolved) = file_target(sh, &path);
            let call = crate::ai::ToolCall { id: tool_call.unwrap_or_default(), name: t.to_string(), args: args.clone() };
            let (ok, result, output) = runtime().block_on(crate::agent_files::run(&call, &host, &resolved));
            if ok && crate::agent_files::changes_files(t) && !output.is_empty() {
                (ok, format!("{result}\n```diff\n{output}```"))
            } else {
                (ok, result)
            }
        }
        other => (false, format!("There is no tool called {other}.")),
    }
}

/// Escapes an argument for Windows `cmd.exe` so shell metacharacters (`"`, `&`, `|`,
/// `^`, `%`, `<`, `>`, `(`, `)`, `!`, whitespace, control chars) cannot inject commands.
pub fn win_cmd_escape(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./\\:=,@+".contains(c)) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 4);
    let needs_quotes = s.is_empty() || s.chars().any(|c| c.is_ascii_whitespace());
    if needs_quotes {
        out.push('"');
        for ch in s.chars() {
            match ch {
                '\0' | '\r' | '\n' => out.push(' '),
                '"' => out.push_str("\"\""),
                '^' | '&' | '|' | '%' | '<' | '>' | '(' | ')' | '!' => {
                    out.push('"');
                    out.push('^');
                    out.push(ch);
                    out.push('"');
                }
                c => out.push(c),
            }
        }
        out.push('"');
    } else {
        for ch in s.chars() {
            match ch {
                '\0' | '\r' | '\n' => {}
                '"' | '&' | '|' | '^' | '%' | '<' | '>' | '(' | ')' | '!' => {
                    out.push('^');
                    out.push(ch);
                }
                c => out.push(c),
            }
        }
    }
    out
}

fn is_win_cmd_builtin(cmd: &str) -> bool {
    matches!(
        cmd.trim().to_ascii_lowercase().as_str(),
        "echo"
            | "dir"
            | "type"
            | "copy"
            | "move"
            | "del"
            | "erase"
            | "mkdir"
            | "md"
            | "rmdir"
            | "rd"
            | "ren"
            | "rename"
            | "set"
            | "ver"
            | "vol"
            | "assoc"
            | "ftype"
            | "mklink"
            | "cls"
            | "date"
            | "time"
            | "path"
            | "title"
    )
}

fn win_cmd_join(cmd: &str, args: &[String]) -> String {
    std::iter::once(win_cmd_escape(cmd)).chain(args.iter().map(|a| win_cmd_escape(a))).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LocalExec {
    Shell { line: String, cwd: Option<String> },
    Direct { program: String, args: Vec<String>, cwd: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WinProgramKind {
    /// Directly runnable executable (`.exe`, `.com`).
    Direct,
    /// Batch/script shim (`.cmd`, `.bat`, etc.) that must run through `cmd /S /C`.
    Batch(std::path::PathBuf),
    /// Not found on disk.
    NotFound,
}

fn win_pathext(raw: Option<&str>) -> Vec<String> {
    let exts: Vec<String> = raw
        .unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let lower = s.to_ascii_lowercase();
            if lower.starts_with('.') { lower } else { format!(".{lower}") }
        })
        .collect();
    if exts.is_empty() {
        vec![".com".into(), ".exe".into(), ".bat".into(), ".cmd".into()]
    } else {
        exts
    }
}

fn classify_win_program(path: std::path::PathBuf) -> WinProgramKind {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "exe" | "com") {
        WinProgramKind::Direct
    } else {
        WinProgramKind::Batch(path)
    }
}

/// Resolves a Windows command name against `cwd`, `dirs` (from `PATH`), and `pathext`.
/// Bare names never match extensionless files (such as npm's POSIX shims next to `.cmd`).
fn resolve_win_program_in(program: &str, cwd: Option<&str>, dirs: &[std::path::PathBuf], pathext: &[String]) -> WinProgramKind {
    let lower = program.to_ascii_lowercase();
    if lower.ends_with(".exe") || lower.ends_with(".com") {
        return WinProgramKind::Direct;
    }
    if lower.ends_with(".cmd") || lower.ends_with(".bat") {
        return WinProgramKind::Batch(std::path::PathBuf::from(program));
    }
    if program.contains('/') || program.contains('\\') || std::path::Path::new(program).is_absolute() {
        let base = if std::path::Path::new(program).is_absolute() {
            std::path::PathBuf::from(program)
        } else if let Some(dir) = cwd {
            std::path::Path::new(dir).join(program)
        } else {
            std::path::PathBuf::from(program)
        };
        for ext in pathext {
            let mut os = base.as_os_str().to_os_string();
            os.push(ext);
            let cand = std::path::PathBuf::from(os);
            if cand.is_file() {
                return classify_win_program(cand);
            }
        }
        return if base.is_file() { classify_win_program(base) } else { WinProgramKind::NotFound };
    }
    let cwd_dir = cwd.map(std::path::PathBuf::from);
    for dir in cwd_dir.iter().chain(dirs.iter()) {
        for ext in pathext {
            let cand = dir.join(format!("{program}{ext}"));
            if cand.is_file() {
                return classify_win_program(cand);
            }
        }
    }
    WinProgramKind::NotFound
}

fn resolve_win_program(program: &str, cwd: Option<&str>) -> WinProgramKind {
    let dirs: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let pathext_raw = std::env::var("PATHEXT").ok();
    let pathext = win_pathext(pathext_raw.as_deref());
    resolve_win_program_in(program, cwd, &dirs, &pathext)
}

fn build_local_exec_with(params: &Value, windows: bool, resolve: impl Fn(&str, Option<&str>) -> WinProgramKind) -> LocalExec {
    let cmd = params["command"].as_str().unwrap_or("").to_string();
    let args: Vec<String> = params["args"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let cwd = params["cwd"].as_str().filter(|c| !c.is_empty()).map(str::to_string);
    if args.is_empty() || cmd.is_empty() {
        LocalExec::Shell { line: cmd, cwd }
    } else if windows && is_win_cmd_builtin(&cmd) {
        LocalExec::Shell { line: win_cmd_join(&cmd, &args), cwd }
    } else if windows {
        match resolve(&cmd, cwd.as_deref()) {
            WinProgramKind::Batch(resolved) => {
                let target = resolved.to_string_lossy();
                LocalExec::Shell { line: win_cmd_join(&target, &args), cwd }
            }
            WinProgramKind::Direct | WinProgramKind::NotFound => LocalExec::Direct { program: cmd, args, cwd },
        }
    } else {
        LocalExec::Direct { program: cmd, args, cwd }
    }
}

/// Decides how to invoke a `Target::Local` command cleanly: explicit `args` run the
/// executable directly without shell concatenation (except Windows `cmd.exe` builtins
/// and `.cmd`/`.bat` shims resolved via `PATHEXT`, which use `win_cmd_escape`);
/// `cwd` is always passed via `Command::current_dir`.
fn build_local_exec(params: &Value, windows: bool) -> LocalExec {
    build_local_exec_with(params, windows, resolve_win_program)
}

/// The command line to run: command plus quoted arguments, in the requested folder.
fn build_command(params: &Value, local_cwd: &str, remote: bool, shell_cwd: Option<&str>) -> String {
    build_command_for(params, local_cwd, remote, shell_cwd, cfg!(windows))
}

fn build_command_for(params: &Value, local_cwd: &str, remote: bool, shell_cwd: Option<&str>, windows: bool) -> String {
    let cmd = params["command"].as_str().unwrap_or("").to_string();
    let args: Vec<String> = params["args"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut line = if args.is_empty() {
        cmd
    } else if remote || !windows {
        // `bash -c "<script>"` style calls: run the script directly in the login shell.
        if (cmd == "bash" || cmd == "sh" || cmd == "/bin/bash" || cmd == "/bin/sh") && args.len() == 2 && (args[0] == "-c" || args[0] == "-lc") {
            args[1].clone()
        } else {
            std::iter::once(cmd).chain(args.iter().map(|a| sh_quote(a))).collect::<Vec<_>>().join(" ")
        }
    } else {
        win_cmd_join(&cmd, &args)
    };
    // A remote command without its own folder (or asking for the local one) runs in the
    // shell's current folder when the terminal knows it (OSC 7), else in the home folder.
    let asked = params["cwd"].as_str().unwrap_or("");
    let default_dir = asked.is_empty() || asked == local_cwd || asked.contains(":\\") || asked.contains(":/");
    if let (true, true, Some(sc)) = (remote, default_dir, shell_cwd.filter(|c| c.starts_with('/'))) {
        return format!("cd {} && {line}", sh_quote(sc));
    }
    if let Some(cwd) = params["cwd"].as_str() {
        let same_as_local = cwd == local_cwd || cwd.contains(":\\") || cwd.contains(":/");
        if !(remote && same_as_local) && !cwd.is_empty() {
            line = if remote || !windows { format!("cd {} && {line}", sh_quote(cwd)) } else { format!("cd /d {} && {line}", win_cmd_escape(cwd)) };
        }
    }
    line
}

/// The command as typed into the person's live shell on the server. The shell is
/// already in its folder, so no `cd` for the default (local/Windows) folder or for the
/// folder the shell is in; a different server folder becomes `cd <dir> && …`.
pub fn shell_line(params: &Value, local_cwd: &str, shell_cwd: Option<&str>) -> String {
    let mut p = params.clone();
    let asked = params["cwd"].as_str().unwrap_or("");
    if p.get("cwd").is_some() && (asked.is_empty() || !asked.starts_with('/') || Some(asked.trim_end_matches('/')) == shell_cwd.map(|c| c.trim_end_matches('/'))) {
        p.as_object_mut().map(|o| o.remove("cwd"));
    }
    build_command(&p, local_cwd, true, None)
}

/// Whether a command can be typed into the live shell and its end detected there.
/// Not for: multi-line scripts (continuation prompts get mixed into the output),
/// background / long-lived processes (`&`, nohup, setsid, disown — the shell would
/// report them finished at once while they keep writing to the person's terminal),
/// interactive full-screen programs and anything that opens another shell.
pub fn shell_eligible(line: &str) -> bool {
    let l = line.trim();
    if l.is_empty() || line.chars().any(|c| c.is_control() && c != '\t') {
        return false;
    }
    if l.ends_with('&') && !l.ends_with("&&") {
        return false;
    }
    let words: Vec<&str> = l.split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|' || c == '(').filter(|w| !w.is_empty()).collect();
    const LONG_LIVED: &[&str] = &["nohup", "setsid", "disown", "screen", "tmux", "vim", "vi", "nano", "less", "more", "top", "htop", "watch"];
    if words.iter().any(|w| LONG_LIVED.contains(w)) {
        return false;
    }
    // `cd x && ssh host` etc.: judge the command after the cd.
    let last = l.rsplit("&&").next().unwrap_or(l);
    !crate::shell_integration::opens_nested_shell(last) && !(last.contains("tail ") && last.contains(" -f"))
}

pub fn sh_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,@%+".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Runs `line` for `job` on a hidden channel (SSH exec with a dumb PTY) or locally.
fn start_job(sh: &Arc<Shared>, job: Arc<Job>, line: String, local_exec: Option<LocalExec>, env: Vec<(String, String)>) {
    let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel::<()>();
    *lock_or_recover(&job.kill) = Some(kill_tx);
    let ctx = sh.ctx.clone();
    match sh.target.clone() {
        Target::Ssh(ssh) => {
            // stdin of the command's terminal: what a credential card types. (Local hidden
            // commands keep stdin closed, so nothing waits on it.)
            let (in_tx, mut in_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
            *lock_or_recover(&job.input) = Some(in_tx);
            runtime().spawn(async move {
                let ch = match ssh.channel_open_session().await {
                    Ok(c) => c,
                    Err(e) => {
                        job.push(&format!("Could not open a channel: {e}\n"));
                        job.finish(Some(255), None);
                        return;
                    }
                };
                for (k, v) in &env {
                    let _ = ch.set_env(false, k.clone(), v.clone()).await;
                }
                // A terminal, so programs behave as they do for the person (line-buffered
                // output, no "not a tty" refusals); TERM=dumb keeps colours and cursor
                // movement out of the text; wide so lines don't wrap. Output is stripped below.
                let _ = ch.request_pty(false, "dumb", 250, 50, 0, 0, &[]).await;
                if let Err(e) = ch.exec(true, line.clone()).await {
                    job.push(&format!("Could not run the command: {e}\n"));
                    job.finish(Some(255), None);
                    return;
                }
                let (mut read, write) = ch.split();
                let mut code: Option<i64> = None;
                let mut signal: Option<String> = None;
                loop {
                    tokio::select! {
                        _ = &mut kill_rx => {
                            let _ = write.signal(russh::Sig::INT).await;
                            let _ = write.close().await;
                            signal = Some("SIGINT".into());
                            break;
                        }
                        Some(mut d) = in_rx.recv() => {
                            // A credential card's answer (or Ctrl+C): typed into the command's terminal.
                            let _ = write.data(&d[..]).await;
                            crate::credentials::wipe_bytes(&mut d);
                        }
                        msg = read.wait() => match msg {
                            Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                                job.push(&crate::term::strip_ansi(&data));
                                ctx.request_repaint();
                            }
                            Some(ChannelMsg::ExitStatus { exit_status }) => code = Some(exit_status as i64),
                            Some(ChannelMsg::ExitSignal { signal_name, .. }) => signal = Some(format!("{signal_name:?}")),
                            Some(ChannelMsg::Eof) => {}
                            Some(ChannelMsg::Close) | None => break,
                            _ => {}
                        }
                    }
                }
                job.finish(code, signal);
                ctx.request_repaint();
            });
        }
        Target::Local => {
            std::thread::spawn(move || {
                let exec = local_exec.unwrap_or(LocalExec::Shell { line, cwd: None });
                let (mut cmd, cwd) = match exec {
                    LocalExec::Direct { program, args, cwd } => {
                        let mut c = std::process::Command::new(&program);
                        c.args(&args);
                        (c, cwd)
                    }
                    LocalExec::Shell { line, cwd } => {
                        #[cfg(windows)]
                        let c = {
                            use std::os::windows::process::CommandExt;
                            let mut c = std::process::Command::new("cmd");
                            c.arg("/S").arg("/C").raw_arg(format!("\"{line}\""));
                            c
                        };
                        #[cfg(not(windows))]
                        let c = {
                            let mut c = std::process::Command::new("sh");
                            c.arg("-c").arg(&line);
                            c
                        };
                        (c, cwd)
                    }
                };
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                } else if let Some(home) = directories::UserDirs::new() {
                    cmd.current_dir(home.home_dir());
                }
                for (k, v) in env {
                    cmd.env(k, v);
                }
                cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        job.push(&format!("Could not run the command: {e}\n"));
                        job.finish(Some(127), None);
                        return;
                    }
                };
                let mut readers = vec![];
                for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
                    let j = job.clone();
                    let ctx = ctx.clone();
                    readers.push(std::thread::spawn(move || {
                        let mut stream = stream;
                        let mut buf = [0u8; 8192];
                        while let Ok(n) = std::io::Read::read(&mut stream, &mut buf) {
                            if n == 0 {
                                break;
                            }
                            j.push(&String::from_utf8_lossy(&buf[..n]));
                            ctx.request_repaint();
                        }
                    }));
                }
                let status = loop {
                    if kill_rx.try_recv().is_ok() {
                        let _ = child.kill();
                    }
                    match child.try_wait() {
                        Ok(Some(s)) => break Some(s),
                        Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                        Err(_) => break None,
                    }
                };
                for r in readers {
                    let _ = r.join();
                }
                job.finish(status.and_then(|s| s.code()).map(|c| c as i64), None);
                ctx.request_repaint();
            });
        }
    }
}

async fn sftp(sh: &Arc<Shared>, ssh: &SshHandle) -> anyhow::Result<(Arc<russh_sftp::client::SftpSession>, bool)> {
    let mut slot = sh.sftp.lock().await;
    if let Some(s) = slot.as_ref() {
        return Ok((s.clone(), true));
    }
    let ch = ssh.channel_open_session().await?;
    ch.request_subsystem(true, "sftp").await?;
    let s = Arc::new(russh_sftp::client::SftpSession::new(ch.into_stream()).await?);
    *slot = Some(s.clone());
    Ok((s, false))
}

async fn clear_sftp(sh: &Shared, bad: &Arc<russh_sftp::client::SftpSession>) {
    let mut slot = sh.sftp.lock().await;
    if slot.as_ref().is_some_and(|cur| Arc::ptr_eq(cur, bad)) {
        *slot = None;
    }
}

async fn read_local_file(path: &str, max: u64) -> anyhow::Result<String> {
    crate::agent_files::check_local_access(&crate::agent_files::Host::Local, path).map_err(anyhow::Error::msg)?;
    let md = tokio::fs::metadata(path).await?;
    if !md.is_file() {
        anyhow::bail!("expected a regular file");
    }
    if md.len() > max {
        anyhow::bail!("file is too large ({} bytes, limit {} bytes)", md.len(), max);
    }
    let mut opts = tokio::fs::OpenOptions::new();
    opts.read(true);
    // A FIFO could replace the file between stat and open.
    #[cfg(unix)]
    opts.custom_flags(libc::O_NONBLOCK);
    let f = opts.open(path).await?;
    if !f.metadata().await?.is_file() {
        anyhow::bail!("expected a regular file");
    }
    use tokio::io::AsyncReadExt;
    let mut bytes = Vec::new();
    f.take(max.saturating_add(1)).read_to_end(&mut bytes).await?;
    if bytes.len() as u64 > max {
        anyhow::bail!("file is too large (exceeds {} bytes)", max);
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

async fn read_sftp_once(s: &russh_sftp::client::SftpSession, path: &str, max: u64) -> Result<String, (anyhow::Error, bool)> {
    let is_channel_err = |e: &russh_sftp::client::error::Error| !matches!(e, russh_sftp::client::error::Error::Status(_));
    let md = s.metadata(path).await.map_err(|e| {
        let drop_ch = is_channel_err(&e);
        (anyhow::Error::from(e), drop_ch)
    })?;
    if md.permissions.is_some() && !md.is_regular() {
        return Err((anyhow::anyhow!("expected a regular file"), false));
    }
    if md.len() > max {
        return Err((anyhow::anyhow!("file is too large ({} bytes, limit {} bytes)", md.len(), max), false));
    }
    let f = s.open(path).await.map_err(|e| {
        let drop_ch = is_channel_err(&e);
        (anyhow::Error::from(e), drop_ch)
    })?;
    use tokio::io::AsyncReadExt;
    let mut bytes = Vec::new();
    f.take(max.saturating_add(1)).read_to_end(&mut bytes).await.map_err(|e| (anyhow::Error::from(e), true))?;
    if bytes.len() as u64 > max {
        return Err((anyhow::anyhow!("file is too large (exceeds {} bytes)", max), false));
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

async fn read_sftp_file(sh: &Arc<Shared>, ssh: &SshHandle, path: &str, max: u64) -> anyhow::Result<String> {
    let (s, cached) = sftp(sh, ssh).await?;
    match read_sftp_once(&s, path, max).await {
        Ok(text) => Ok(text),
        Err((err, drop_ch)) => {
            if drop_ch {
                clear_sftp(sh, &s).await;
                if cached {
                    let (s2, _) = sftp(sh, ssh).await?;
                    return match read_sftp_once(&s2, path, max).await {
                        Ok(text) => Ok(text),
                        Err((err2, drop_ch2)) => {
                            if drop_ch2 {
                                clear_sftp(sh, &s2).await;
                            }
                            Err(err2)
                        }
                    };
                }
            }
            Err(err)
        }
    }
}

async fn read_file(sh: &Arc<Shared>, path: &str) -> anyhow::Result<String> {
    let max = crate::agent_files::FILE_MAX_BYTES;
    match &sh.target {
        Target::Ssh(ssh) => read_sftp_file(sh, ssh, path, max).await,
        Target::Local => read_local_file(path, max).await,
    }
}

/// Splits a command line into words, honouring "double" and 'single' quotes.
pub fn split_command(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for ch in s.chars() {
        match (quote, ch) {
            (None, '"') | (None, '\'') => {
                quote = Some(ch);
                has = true;
            }
            (Some(q), c) if c == q => quote = None,
            (None, c) if c.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (_, c) => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

/// Where an agent conversation happens, for its first message (context_preamble).
#[derive(Default, Clone, Copy)]
pub struct Place<'a> {
    /// The server's name (or "a remote server" when host details aren't shared).
    pub host: &'a str,
    pub os: &'a str,
    pub remote: bool,
    /// SSH user, when known and shared.
    pub user: &'a str,
    /// The live shell's current folder on the server (OSC 7).
    pub cwd: Option<&'a str>,
    /// The local folder given to session/new (the protocol needs a local absolute path).
    pub local_cwd: &'a str,
    /// The agent's own shell and file tools are switched off (they would act on this PC).
    pub local_tools_off: bool,
    /// The local shell's name, when TermAI's tools type into it (offer_shell_tools).
    pub shell: &'a str,
    /// TermAI's credential tools (mcp__termai__ask_secret, …) are offered.
    pub cred_tools: bool,
    /// TermAI's thread tools (mcp__termai__list_threads, …) are offered.
    pub cross_tools: bool,
    /// Prefix for TermAI's MCP tool names in the preamble (empty uses `MCP_TOOL_PREFIX`).
    pub tool_prefix: &'a str,
}

/// The first message for a new agent conversation: where it is working and what it sees.
/// The "Credentials" part of the preamble when TermAI's credential tools are offered.
pub const CREDENTIALS_RULES: &str = "Credentials (passwords, passphrases, usernames, tokens, 2FA codes):\n\
- Just run the command that needs them (e.g. `sudo apt update`, `git push`, `docker login -u deploy`), never with --password-stdin or other ways of reading a secret that show typing. When it waits at its password prompt, TermAI shows the person a secure prompt and types their answer straight into the command, and mcp__termai__run_command returns once it is done. If a result says the command still waits for one, call mcp__termai__ask_secret (kind, label, target, and the job_id if you have one). You only get {\"status\":\"entered\"} (usernames come back as value) or \"declined\". TermAI types only at a password prompt it can see; otherwise you get an error and nothing is typed.\n\
- For logins with several prompts, call mcp__termai__request_credentials first (one card for e.g. username + token), then mcp__termai__send_secret with each handle when its prompt appears.\n\
- If those tools are not available to you, still just run the command: TermAI notices the prompt and asks the person itself.\n\
- NEVER ask the person to paste or type a secret into chat, and never put one on a command line, in an environment variable or in a file (no `echo pw | sudo -S`, no --password=…, no -p<pw>). If they decline, choose another way or stop.";

pub fn context_preamble(p: &Place, screen: &str) -> String {
    let place = if p.remote {
        let os = if p.os.trim().is_empty() { "Linux/Unix".to_string() } else { p.os.trim().to_string() };
        let user = if p.user.is_empty() { String::new() } else { format!(" as the user `{}`", p.user) };
        let cwd = p.cwd.map(|c| format!(" Their shell on the server is in `{c}`.")).unwrap_or_default();
        let local = if p.local_cwd.is_empty() { String::new() } else { format!(" ({})", p.local_cwd) };
        let me = if cfg!(windows) {
            "Windows"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else {
            "Linux"
        };
        let mut t = format!(
            "You are running inside TermAI, an SSH client on the person's own computer ({me}). The person is working on a remote {os} server, \"{}\", over SSH{user}.{cwd}\n\
             - All work is on that server, not on the computer you run on. Use POSIX paths on the server (e.g. /etc/nginx/nginx.conf), never paths from the person's computer.\n\
             - The working folder you were started in{local} is a folder on the person's computer, set only because the protocol needs one: ignore it, and don't read, search or change files on the computer.\n",
            p.host
        );
        if p.local_tools_off {
            t.push_str(
                "- Your own shell and file tools (Bash, Read, Write, Edit, Glob, Grep, …) are switched off in this session because they would act on the person's computer, not the server. If one is still there (apply_patch), don't use it. \
                 Use the mcp__termai__* tools instead: they act on the server. mcp__termai__run_command runs a shell command there (also for searching: grep, find, rg, ls), \
                 mcp__termai__read_file / edit_file / write_file read and change files there, command_output / stop_command follow a command that is still running, and send_input answers what it asks.\n\
                 - They run as the SSH user, in the person's own shell when it is free (they see the commands), so use sudo where root is needed (plain sudo: when it asks for the password, call mcp__termai__ask_secret), \
                 and non-interactive flags (-y, --no-pager). Paths are POSIX paths on the server.\n\
                 - Your web tools (WebSearch, WebFetch) stay enabled and run on the person's computer, so you can look up docs, errors or packages even if the server has no internet access.\n\
                 - If those tools are not available to you, give the command in a ```sh code block instead: the person runs it with one click in their terminal, and its output comes back to you with their next message.\n",
            );
        } else {
            let local = if p.local_cwd.is_empty() { String::new() } else { format!(", e.g. {}", p.local_cwd) };
            t.push_str(&format!(
                "- Commands you run with your terminal tool run on the server: in the person's live shell when it is free (they see them in their terminal; cd, environment, virtualenv and sudo state carry over), otherwise in a separate session on the same server. \
                 Use non-interactive flags (-y, --no-pager). Your file read/write tools read and write files on the server.\n\
                 - Your web search and fetch tools (when supported by your model) run on the person's computer and stay available for looking up docs, errors or packages even if the server has no internet access.\n\
                 - If a tool of yours would run on the person's computer instead (it sees their local files{local}), don't use it for this work: use mcp__termai__run_command, read_file, edit_file and write_file, which act on the server. If you have neither, give a command in a ```sh code block and the person can run it with one click.\n",
            ));
        }
        t.push_str("- Prefer small, safe steps and say before doing anything destructive.");
        t
    } else {
        let mut t = "You are running inside TermAI, a terminal app, beside the user's local shell. Your terminal tool runs on this computer.".to_string();
        if !p.shell.is_empty() {
            t.push_str(&format!(
                "\n- Your own shell can't answer prompts. For a command that asks for something or needs a real terminal (ssh, sudo, git push with a password, docker login, installers with questions), or that the person wants to see run, use mcp__termai__run_command: it types the command into the person's visible terminal ({}). mcp__termai__send_input answers its questions.",
                p.shell
            ));
        }
        t
    };
    let place = format!("{place}\n\n{}", crate::ai::FOCUS_RULES);
    let place = if p.cred_tools { format!("{place}\n\n{CREDENTIALS_RULES}") } else { place };
    let place = if p.cross_tools { format!("{place}\n\n{}", crate::crosstalk::rules(MCP_TOOL_PREFIX)) } else { place };
    let place = if p.tool_prefix.is_empty() || p.tool_prefix == MCP_TOOL_PREFIX {
        place
    } else {
        place.replace(MCP_TOOL_PREFIX, p.tool_prefix)
    };
    let screen = screen.trim();
    if screen.is_empty() {
        format!("<context>\n{place}\n</context>\n\n")
    } else {
        format!("<context>\n{place}\n\nRecent output in the user's terminal (most recent last):\n```\n{screen}\n```\n</context>\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_commands() {
        assert_eq!(split_command("npx -y @zed-industries/claude-code-acp"), vec!["npx", "-y", "@zed-industries/claude-code-acp"]);
        assert_eq!(split_command("\"C:/Program Files/x/agent.exe\" --acp 'a b'"), vec!["C:/Program Files/x/agent.exe", "--acp", "a b"]);
    }

    #[test]
    fn builds_remote_command_lines() {
        let p = json!({"command": "bash", "args": ["-c", "ls -la /etc"], "cwd": "C:\\Users\\me"});
        assert_eq!(build_command(&p, "C:\\Users\\me", true, None), "ls -la /etc");
        assert_eq!(build_command(&p, "C:\\Users\\me", true, Some("/srv/app")), "cd /srv/app && ls -la /etc");
        let p = json!({"command": "grep", "args": ["-r", "hello world", "."], "cwd": "/srv/app"});
        assert_eq!(build_command(&p, "C:\\Users\\me", true, Some("/home/x")), "cd /srv/app && grep -r 'hello world' .");
    }

    #[test]
    fn shell_lines_skip_the_local_folder() {
        let p = json!({"command": "bash", "args": ["-c", "ls -la"], "cwd": "C:\\Users\\me"});
        assert_eq!(shell_line(&p, "C:\\Users\\me", Some("/srv/app")), "ls -la");
        let p = json!({"command": "ls", "cwd": "/srv/app/"});
        assert_eq!(shell_line(&p, "C:\\Users\\me", Some("/srv/app")), "ls");
        let p = json!({"command": "git", "args": ["status"], "cwd": "/opt/x y"});
        assert_eq!(shell_line(&p, "C:\\Users\\me", Some("/srv/app")), "cd '/opt/x y' && git status");
        assert_eq!(shell_line(&json!({"command": "uptime"}), "C:\\Users\\me", None), "uptime");
    }

    #[test]
    fn which_commands_go_to_the_live_shell() {
        assert!(shell_eligible("apt list --upgradable"));
        assert!(shell_eligible("cd /srv && make && ./run-tests"));
        assert!(shell_eligible("ps aux | grep nginx"));
        assert!(!shell_eligible("python server.py &"));
        assert!(!shell_eligible("nohup ./worker > log 2>&1"));
        assert!(!shell_eligible("tail -f /var/log/syslog"));
        assert!(!shell_eligible("cat <<EOF\nhi\nEOF"));
        assert!(!shell_eligible("ssh db01"));
        assert!(!shell_eligible("cd /x && sudo -i"));
        assert!(!shell_eligible("vim /etc/hosts"));
        assert!(!shell_eligible("  "));
    }

    #[test]
    fn remote_preamble_says_where_it_is() {
        let p = Place { host: "web-01", os: "", remote: true, user: "deploy", cwd: Some("/srv/app"), local_cwd: "C:\\Users\\me", local_tools_off: false, shell: "", cred_tools: false, cross_tools: false, tool_prefix: "" };
        let t = context_preamble(&p, "");
        assert!(t.contains("remote Linux/Unix server, \"web-01\""), "{t}");
        assert!(t.contains("as the user `deploy`"));
        assert!(t.contains("`/srv/app`"));
        assert!(t.contains("POSIX paths"));
        assert!(t.contains("(C:\\Users\\me)"));
        assert!(t.contains("live shell"));
        let p = Place { os: "Ubuntu 24.04", local_tools_off: true, user: "", cwd: None, ..p };
        let t = context_preamble(&p, "$ ls\nREADME");
        assert!(t.contains("remote Ubuntu 24.04 server"));
        assert!(!t.contains("as the user"));
        assert!(t.contains("switched off"));
        assert!(t.contains("mcp__termai__run_command") && t.contains("sudo") && t.contains("POSIX paths"));
        assert!(t.contains("WebSearch, WebFetch"));
        assert!(!t.contains("live shell"));
        assert!(!t.contains("Credentials ("));
        assert!(t.contains("```\n$ ls\nREADME\n```"));
        let t = context_preamble(&Place { cred_tools: true, ..p }, "");
        assert!(t.contains("Credentials") && t.contains("mcp__termai__ask_secret") && t.contains("request_credentials") && t.contains("send_secret"));
        assert!(t.contains("NEVER ask the person to paste"));
        let local = context_preamble(&Place { host: "Local", ..Default::default() }, "");
        assert!(local.contains("on this computer"));
    }

    /// The remote preamble names the computer TermAI runs on and assumes nothing about Windows.
    #[test]
    fn remote_preamble_has_no_windows_assumptions() {
        let me = if cfg!(windows) {
            "Windows"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else {
            "Linux"
        };
        for local_tools_off in [false, true] {
            for cred_tools in [false, true] {
                let p = Place { host: "web-01", os: "", remote: true, user: "deploy", cwd: Some("/srv/app"), local_cwd: "/home/me", local_tools_off, shell: "", cred_tools, cross_tools: false, tool_prefix: "" };
                let t = context_preamble(&p, "");
                assert!(!t.contains("Windows) PC"), "{t}");
                assert!(!t.contains("C:\\"), "{t}");
                assert!(!t.contains(" PC"), "{t}");
                assert!(t.contains(&format!("the person's own computer ({me})")), "{t}");
                assert!(t.contains("never paths from the person's computer"), "{t}");
                assert!(t.contains("started in (/home/me) is a folder on the person's computer"), "{t}");
            }
        }
        let p = Place { host: "web-01", remote: true, local_cwd: "/home/me", ..Default::default() };
        assert!(context_preamble(&p, "").contains("(it sees their local files, e.g. /home/me)"));
        let p = Place { local_cwd: "", ..p };
        assert!(context_preamble(&p, "").contains("(it sees their local files)"));
    }

    #[test]
    fn rejected_prompt_resends_chat_and_acp_write_can_be_restored() {
        use crate::app::{dead_handle, ChatItem, Session};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut agent, _) = listener.accept().unwrap();
        agent.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(agent.try_clone().unwrap());
        let mut read = || {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        let input = BufReader::new(socket.try_clone().unwrap());
        let client = AcpClient::from_io(Box::new(input), Box::new(socket), Target::Local, egui::Context::default(), String::new());
        *client.session.0.lock().unwrap() = SessState::Ready("s1".into());
        let mut s = Session::new(1, "box".into(), None, String::new(), true, dead_handle(), 1000);
        s.chat.push(ChatItem::user("old request".into()));
        s.acp_gap = Some(s.chat.len());
        s.chat.push(ChatItem::assistant("The server uses port 9000".into()));
        for attempt in 0..2 {
            let (context, gap) = s.take_acp_gap(false, s.chat.len());
            client.prompt(format!("{context}Check the server"), vec![], gap);
            let prompt = read();
            let text = prompt["params"]["prompt"][0]["text"].as_str().unwrap();
            assert!(text.contains("port 9000") && !text.contains("old request"));
            if attempt == 0 {
                writeln!(agent, "{}", json!({"jsonrpc":"2.0","id":prompt["id"],"error":{"code":-32602,"message":"rejected"}})).unwrap();
                let AcpEvent::Error { retry_gap, .. } = client.events.recv_timeout(Duration::from_secs(10)).unwrap() else { panic!("expected rejection") };
                s.restore_acp_gap(retry_gap);
            } else {
                writeln!(agent, "{}", json!({"jsonrpc":"2.0","id":prompt["id"],"result":{"stopReason":"end_turn"}})).unwrap();
                assert!(matches!(client.events.recv_timeout(Duration::from_secs(10)), Ok(AcpEvent::TurnDone(_))));
                assert!(s.acp_gap.is_none());
            }
        }
        let name = uuid::Uuid::new_v4().to_string();
        let path = std::env::temp_dir().join(&name);
        std::fs::write(&path, "original\r\n").unwrap();
        writeln!(agent, "{}", json!({"jsonrpc":"2.0","id":50,"method":"fs/write_text_file","params":{"sessionId":"s1","path":path,"content":"new\n"}})).unwrap();
        let response = read();
        assert_eq!(response["result"], json!({}), "{response}");
        assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
        let backup = crate::agent_files::recovery::list().unwrap().0.into_iter().find(|b| b.path.ends_with(&name)).unwrap();
        runtime().block_on(backup.restore(crate::agent_files::Host::Local)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"original\r\n");
        std::fs::remove_file(path).unwrap();
    }

    /// A fake agent over a local socket: TermAI initializes, opens a session, sends a
    /// prompt; the agent streams text, asks permission, runs a command through TermAI's
    /// terminal, reads its output and finishes the turn.
    #[test]
    fn full_turn_with_fake_agent() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let agent = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut w = s;
            let mut read = || {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                serde_json::from_str::<Value>(&line).unwrap()
            };
            let init = read();
            assert_eq!(init["method"], "initialize");
            assert_eq!(init["params"]["clientCapabilities"]["terminal"], true);
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":init["id"],"result":{"protocolVersion":1,"agentInfo":{"name":"fake","title":"Fake Agent"},"authMethods":[]}})).unwrap();
            let new = read();
            assert_eq!(new["method"], "session/new");
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":new["id"],"result":{"sessionId":"s1"}})).unwrap();
            let prompt = read();
            assert_eq!(prompt["method"], "session/prompt");
            assert!(prompt["params"]["prompt"][0]["text"].as_str().unwrap().contains("check disk"));
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Checking."}}}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":100,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"t1","title":"echo","rawInput":{"command":"echo termai-ok"}},"options":[{"optionId":"allow","name":"Allow","kind":"allow_once"},{"optionId":"deny","name":"Deny","kind":"reject_once"}]}})).unwrap();
            let perm = read();
            assert_eq!(perm["id"], 100);
            assert_eq!(perm["result"]["outcome"]["optionId"], "allow");
            // The same text is harmless as a query and destructive as a shell command.
            for (id, kind, input, expected) in [
                (110, "search", json!({"query": "rm -rf build"}), "allow"),
                (111, "execute", json!({"command": "rm -rf build"}), "deny"),
            ] {
                let params = json!({
                    "sessionId": "s1",
                    "toolCall": {"toolCallId": format!("t{id}"), "title": "Web search", "kind": kind, "rawInput": input},
                    "options": [{"optionId":"allow","name":"Allow","kind":"allow_once"},{"optionId":"deny","name":"Deny","kind":"reject_once"}]
                });
                writeln!(w, "{}", json!({"jsonrpc":"2.0","id":id,"method":"session/request_permission","params":params})).unwrap();
                let perm = read();
                assert_eq!(perm["id"], id);
                assert_eq!(perm["result"]["outcome"]["optionId"], expected);
            }
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":101,"method":"terminal/create","params":{"sessionId":"s1","command":"echo termai-ok"}})).unwrap();
            let created = read();
            let tid = created["result"]["terminalId"].as_str().unwrap().to_string();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":102,"method":"terminal/wait_for_exit","params":{"sessionId":"s1","terminalId":tid}})).unwrap();
            let waited = read();
            assert_eq!(waited["result"]["exitCode"], 0);
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":103,"method":"terminal/output","params":{"sessionId":"s1","terminalId":tid}})).unwrap();
            let out = read();
            assert!(out["result"]["output"].as_str().unwrap().contains("termai-ok"), "{out}");
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":prompt["id"],"result":{"stopReason":"end_turn"}})).unwrap();
        });
        let s = std::net::TcpStream::connect(addr).unwrap();
        let reader = BufReader::new(s.try_clone().unwrap());
        let c = AcpClient::from_io(Box::new(reader), Box::new(s), Target::Local, egui::Context::default(), "/home/me".into());
        c.prompt("check disk".into(), vec![], None);
        let mut got_chunk = false;
        let mut got_cmd = false;
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            assert!(std::time::Instant::now() < deadline, "timed out");
            match c.events.recv_timeout(Duration::from_secs(20)).unwrap() {
                AcpEvent::Chunk(t) => got_chunk = t == "Checking.",
                AcpEvent::Permission { request, command, web, tool, kind, .. } => {
                    assert_eq!(command, if request == 100 { "echo termai-ok" } else { "rm -rf build" });
                    assert_eq!(web, request == 110);
                    assert_eq!(kind, if request == 100 { "" } else if request == 110 { "search" } else { "execute" });
                    let ai = crate::vault::AiSettings { autonomy: "safe".into(), ..Default::default() };
                    let auto = crate::app::acp_permission_auto_allow(&ai, &tool, &kind, &command, web);
                    c.answer_permission(&request, Some(if auto { "allow" } else { "deny" }));
                }
                AcpEvent::Command { .. } => got_cmd = true,
                AcpEvent::TurnDone(r) => {
                    assert_eq!(r, "end_turn");
                    break;
                }
                AcpEvent::Error { message, .. } => panic!("{message}"),
                _ => {}
            }
        }
        assert!(got_chunk && got_cmd);
        agent.join().unwrap();
    }

    /// The agent's modes, models, options and slash commands reach the window, and
    /// changing them sends set_mode / set_model / set_config_option with start options in _meta.
    #[test]
    fn controls_with_fake_agent() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let agent = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut w = s;
            let mut read = || {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                serde_json::from_str::<Value>(&line).unwrap()
            };
            let init = read();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":init["id"],"result":{"protocolVersion":1,"agentInfo":{"name":"fake"}}})).unwrap();
            let new = read();
            assert_eq!(new["params"]["_meta"]["claudeCode"]["options"]["effort"], "high");
            assert_eq!(new["params"]["mcpServers"], json!([]));
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":new["id"],"result":{
                "sessionId":"s1",
                "modes":{"currentModeId":"default","availableModes":[{"id":"default","name":"Default"},{"id":"plan","name":"Plan mode"}]},
                "models":{"currentModelId":"opus","availableModels":[{"modelId":"opus","name":"Opus"},{"modelId":"sonnet","name":"Sonnet"}]},
                "configOptions":[{"id":"effort","name":"Effort","category":"thought_level","type":"select","currentValue":"medium","options":[{"value":"low","name":"Low"},{"value":"medium","name":"Medium"},{"value":"high","name":"High"}]},
                                 {"id":"fast","name":"Fast mode","category":"speed","type":"select","currentValue":"off","options":[{"value":"off","name":"Off"},{"value":"on","name":"On"}]}]
            }})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"available_commands_update","availableCommands":[{"name":"fast","description":"Toggle fast mode"},{"name":"compact","description":"Compact","input":{"hint":"instructions"}}]}}})).unwrap();
            let m = read();
            assert_eq!(m["method"], "session/set_mode");
            assert_eq!(m["params"]["modeId"], "plan");
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":m["id"],"result":{}})).unwrap();
            let m = read();
            assert_eq!(m["method"], "session/set_model");
            assert_eq!(m["params"]["modelId"], "sonnet");
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":m["id"],"result":{}})).unwrap();
            let m = read();
            assert_eq!(m["method"], "session/set_config_option");
            assert_eq!(m["params"]["configId"], "effort");
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":m["id"],"result":{"configOptions":[{"id":"effort","name":"Effort","category":"thought_level","type":"select","currentValue":"high","options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]}]}})).unwrap();
        });
        let s = std::net::TcpStream::connect(addr).unwrap();
        let reader = BufReader::new(s.try_clone().unwrap());
        let c = AcpClient::from_io(Box::new(reader), Box::new(s), Target::Local, egui::Context::default(), "/home/me".into());
        c.set_start_meta(json!({"claudeCode": {"options": {"effort": "high"}}}));
        c.connect();
        let next = || c.events.recv_timeout(Duration::from_secs(20)).unwrap();
        let mut controls = None;
        let mut commands = None;
        while controls.is_none() || commands.is_none() {
            match next() {
                AcpEvent::Controls(x) => controls = Some(x),
                AcpEvent::Commands(x) => commands = Some(x),
                AcpEvent::Error { message, .. } => panic!("{message}"),
                _ => {}
            }
        }
        let ctl = controls.unwrap();
        assert_eq!(ctl.mode, "default");
        assert_eq!(ctl.modes.len(), 2);
        assert_eq!(ctl.models[1].id, "sonnet");
        assert_eq!(ctl.options[0].category, "thought_level");
        assert_eq!(ctl.options[0].current, "medium");
        assert_eq!(ctl.options[1].category, "speed");
        assert_eq!(crate::app::switch_value(&ctl.options[1], true).as_deref(), Some("on"));
        let cmds = commands.unwrap();
        assert_eq!(cmds[0].name, "fast");
        assert_eq!(cmds[1].hint, "instructions");
        c.set_mode("plan".into());
        loop {
            if let AcpEvent::ModeChanged(m) = next() {
                assert_eq!(m, "plan");
                break;
            }
        }
        c.set_model("sonnet".into());
        loop {
            if let AcpEvent::ModelChanged(m) = next() {
                assert_eq!(m, "sonnet");
                break;
            }
        }
        c.set_option("effort".into(), "high".into());
        loop {
            if let AcpEvent::OptionsChanged(o) = next() {
                assert_eq!(o[0].current, "high");
                break;
            }
        }
        agent.join().unwrap();
    }

    /// A client talking to `agent`, a fake that reads and writes JSON lines.
    fn with_fake(agent: impl FnOnce(&mut dyn FnMut() -> Value, &mut dyn FnMut(Value)) + Send + 'static) -> (AcpClient, std::thread::JoinHandle<()>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let h = std::thread::spawn(move || {
            let (mut w, _) = l.accept().unwrap();
            let mut r = BufReader::new(w.try_clone().unwrap());
            let mut read = || {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                serde_json::from_str::<Value>(&line).unwrap()
            };
            agent(&mut read, &mut |v| writeln!(w, "{v}").unwrap());
        });
        let s = std::net::TcpStream::connect(addr).unwrap();
        let reader = BufReader::new(s.try_clone().unwrap());
        (AcpClient::from_io(Box::new(reader), Box::new(s), Target::Local, egui::Context::default(), "/home/me".into()), h)
    }

    /// The picked model is set before the first prompt, whichever way the agent offers models.
    #[test]
    fn start_model_comes_before_the_first_prompt() {
        let option = |cur: &str| json!([{"id":"model","name":"Model","category":"model","type":"select","currentValue":cur,"options":[{"value":"opus","name":"Opus"},{"value":"sonnet","name":"Sonnet"}]}]);
        let list = json!({"sessionId":"s1","models":{"currentModelId":"opus","availableModels":[{"modelId":"opus","name":"Opus"},{"modelId":"sonnet","name":"Sonnet"}]}});
        for (new, method, key, answer) in [
            (list, "session/set_model", "modelId", json!({})),
            (json!({"sessionId":"s1","configOptions":option("opus")}), "session/set_config_option", "value", json!({"configOptions":option("sonnet")})),
        ] {
            let (c, agent) = with_fake(move |read, send| {
                let m = read();
                send(json!({"jsonrpc":"2.0","id":m["id"],"result":{"protocolVersion":1}}));
                let m = read();
                send(json!({"jsonrpc":"2.0","id":m["id"],"result":new}));
                let m = read();
                assert_eq!(m["method"], method);
                assert_eq!(m["params"][key], "sonnet");
                send(json!({"jsonrpc":"2.0","id":m["id"],"result":answer}));
                let m = read();
                assert_eq!(m["method"], "session/prompt");
                send(json!({"jsonrpc":"2.0","id":m["id"],"result":{"stopReason":"end_turn"}}));
            });
            c.set_start_model(Some("sonnet".into()));
            c.prompt("hi".into(), vec![], None);
            let mut current = String::new();
            loop {
                match c.events.recv_timeout(Duration::from_secs(10)).unwrap() {
                    AcpEvent::Controls(ctl) => current = crate::app::agent_models(&ctl).1,
                    AcpEvent::TurnDone(_) => break,
                    AcpEvent::Error { message, .. } => panic!("{message}"),
                    _ => {}
                }
            }
            assert_eq!(current, "sonnet");
            agent.join().unwrap();
        }
    }

    /// Loading an agent's models never starts its sign-in.
    #[test]
    fn reading_controls_does_not_sign_in() {
        let (c, agent) = with_fake(|read, send| {
            let m = read();
            send(json!({"jsonrpc":"2.0","id":m["id"],"result":{"protocolVersion":1,"authMethods":[{"id":"browser"}]}}));
            let m = read();
            assert_eq!(m["method"], "session/new");
            send(json!({"jsonrpc":"2.0","id":m["id"],"error":{"code":-32000,"message":"Authentication required"}}));
        });
        assert!(c.read_controls().unwrap_err().contains("sign in"));
        agent.join().unwrap();
    }

    /// Against the agents on this PC (needs them signed in; sends no prompt):
    /// cargo test real_agents_list_models -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_agents_list_models() {
        let agents = crate::vault::default_acp_agents().into_iter().filter(|a| a.id == "claude-code" || a.id == "codex");
        let loads: Vec<_> = agents.map(|a| (a.id.clone(), {
            let (launch, env) = crate::app::agent_launch(&a, false, "", false).unwrap();
            load_controls(launch, env, egui::Context::default())
        })).collect();
        for (id, rx) in loads {
            let r = rx.recv_timeout(Duration::from_secs(55)).unwrap();
            println!("{id}: {:?}", r.as_ref().map(crate::app::agent_models));
            assert!(!crate::app::agent_models(&r.unwrap()).0.is_empty(), "{id}");
        }
    }

    fn mcp_params(extra: Value) -> Value {
        let mut p = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": MCP_PROTOCOL_VERSION, "io.modelcontextprotocol/clientCapabilities": {}}});
        if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        p
    }

    /// The inner MCP requests the "termai" server answers at once, and the tools it runs.
    #[test]
    fn mcp_steps() {
        let McpStep::Answer(d) = mcp_step("server/discover", &mcp_params(json!({}))) else { panic!() };
        assert_eq!(d["result"]["supportedVersions"], json!([MCP_PROTOCOL_VERSION]));
        assert_eq!(d["result"]["capabilities"], json!({"tools": {}}));
        assert_eq!(d["result"]["resultType"], "complete");
        assert_eq!(d["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "termai");
        let McpStep::Answer(l) = mcp_step("tools/list", &mcp_params(json!({}))) else { panic!() };
        let tools = l["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["run_command", "command_output", "stop_command", "send_input", "read_file", "edit_file", "write_file", "ask_secret", "request_credentials", "send_secret", "ask_user"]);
        assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object" && t["description"].as_str().is_some_and(|d| !d.is_empty())));
        assert!(tools[0]["description"].as_str().unwrap().contains("grep"));
        assert!(l["result"]["ttlMs"].is_u64() && l["result"]["cacheScope"] == "private");
        assert_eq!(
            mcp_step("tools/call", &mcp_params(json!({"name": "run_command", "arguments": {"command": "uptime"}}))),
            McpStep::Call { name: "run_command".into(), args: json!({"command": "uptime"}) }
        );
        assert_eq!(mcp_step("tools/call", &mcp_params(json!({"name": "read_file"}))), McpStep::Call { name: "read_file".into(), args: json!({}) });
        let McpStep::Answer(e) = mcp_step("tools/call", &mcp_params(json!({"name": "rm_everything"}))) else { panic!() };
        assert_eq!(e["error"]["code"], -32602);
        let McpStep::Answer(e) = mcp_step("resources/list", &mcp_params(json!({}))) else { panic!() };
        assert_eq!(e["error"]["code"], -32601);
        // The MCP revision must be named, and be the one MCP-over-ACP carries.
        let McpStep::Answer(e) = mcp_step("tools/list", &json!({})) else { panic!() };
        assert_eq!(e["error"]["code"], -32602);
        let McpStep::Answer(e) = mcp_step("tools/list", &json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2025-06-18"}})) else { panic!() };
        assert_eq!(e["error"]["code"], -32022);
        assert_eq!(e["error"]["data"]["requested"], "2025-06-18");
        let r = mcp_tool_result(false, "nope");
        assert_eq!(r, json!({"result": {"resultType": "complete", "content": [{"type": "text", "text": "nope"}], "isError": true}}));
    }

    #[test]
    fn first_message_waits_for_the_tools() {
        let (c, _agent) = {
            let (r, w) = std::io::pipe().unwrap();
            (AcpClient::from_io(Box::new(BufReader::new(r)), Box::new(std::io::sink()), Target::Local, egui::Context::default(), String::new()), w)
        };
        let sh = c.shared.clone();
        let ms = Duration::from_millis;
        let took = |connect, total| {
            let t = std::time::Instant::now();
            wait_for_tools(&sh, connect, total, None);
            t.elapsed()
        };
        // No bridge: nothing to wait for.
        assert!(took(ms(5000), ms(5000)) < ms(1000));
        let b = crate::mcp_bridge::Bridge::bind().unwrap();
        *lock_or_recover(&sh.bridge) = Some(b.serve(Arc::new(|_, _| json!({}))));
        // Never started: given up on, once.
        assert!(took(ms(150), ms(5000)) >= ms(150));
        assert!(took(ms(5000), ms(5000)) < ms(1000));
        // Connected: until it lists the tools.
        sh.bridge_step.store(1, Ordering::SeqCst);
        let s2 = sh.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(ms(300));
            bridge_request(&s2, "tools/list", &json!({}));
        });
        let d = took(ms(50), ms(20000));
        assert!(d >= ms(200) && d < ms(10000), "{d:?}");
        t.join().unwrap();
    }

    #[test]
    fn permission_requests_name_termai_tools() {
        assert_eq!(termai_tool_of(&json!({"name": "mcp__termai__edit_file", "title": "Edit"})).as_deref(), Some("edit_file"));
        assert_eq!(termai_tool_of(&json!({"_meta": {"claudeCode": {"toolName": "mcp__termai__run_command"}}})).as_deref(), Some("run_command"));
        assert_eq!(termai_tool_of(&json!({"title": "mcp__termai__read_file"})), None);
        assert_eq!(termai_tool_of(&json!({"name": "Bash", "title": "ls"})), None);
        assert_eq!(termai_tool_of(&json!({"name": "mcp__other__run_command"})), None);
        assert_eq!(termai_tool_of(&json!({"name": "mcp__termai__nope"})), None);
        // Antigravity's two ways to name them, and its own tools.
        for u in [
            json!({"name": "mcp_termai_run_command", "title": "Run mcp_termai_run_command", "rawInput": {"command": "uptime"}}),
            json!({"name": "call_mcp_tool", "title": "MCP Tool run_command", "rawInput": {"ServerName": "termai", "ToolName": "run_command", "Arguments": {"command": "uptime"}}}),
        ] {
            let c = agy_call(&u);
            assert_eq!(termai_tool_of(&c).as_deref(), Some("run_command"));
            assert_eq!(own_tool_title(&c).as_deref(), Some("uptime"));
            assert!(!agy_local_tool(&c));
        }
        let other = json!({"name": "call_mcp_tool", "kind": "execute", "rawInput": {"ServerName": "x", "ToolName": "run_command", "Arguments": {}}});
        assert!(termai_tool_of(&agy_call(&other)).is_none() && !agy_local_tool(&other));
        let own = json!({"name": "run_command", "kind": "execute", "title": "whoami", "rawInput": {"CommandLine": "whoami"}});
        assert!(agy_local_tool(&own));
        assert_eq!(permission_command_of(&own["rawInput"]), "whoami");
        assert!(!agy_local_tool(&json!({"name": "search_web", "kind": "search"})));
        // Their rows say what they do, once the arguments are known.
        let row = |tool: &str, args: Value| own_tool_title(&json!({"_meta": {"claudeCode": {"toolName": format!("mcp__termai__{tool}")}}, "rawInput": args}));
        assert_eq!(row("run_command", json!({"command": "ufw status"})).unwrap(), "ufw status");
        assert_eq!(row("run_command", json!({"command": "ufw status", "description": "Check the firewall"})).unwrap(), "Check the firewall");
        assert_eq!(row("send_input", json!({"text": "y"})).unwrap(), "Type “y”");
        assert_eq!(row("send_input", json!({"key": "ctrl_c"})).unwrap(), "Press Ctrl+C");
        assert_eq!(row("read_file", json!({"path": "/etc/hosts"})).unwrap(), "Read /etc/hosts");
        for t in ["run_command", "send_input", "read_file"] {
            assert_eq!(row(t, json!({})), None);
            assert_eq!(row(t, Value::Null), None);
        }
    }

    /// A fake agent that takes ACP-served MCP servers: TermAI declares "termai" in
    /// session/new, then answers its `mcp/message` requests (discover, list, calls of
    /// run_command and the file tools) and names the tool in permission questions.
    #[test]
    fn mcp_tools_with_fake_agent() {
        let dir = std::env::temp_dir().join(format!("termai-mcp-{}", std::process::id()));
        let path = dir.join("app.conf").to_string_lossy().to_string();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let p2 = path.clone();
        let agent = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut w = s;
            let mut read = || {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                serde_json::from_str::<Value>(&line).unwrap()
            };
            let init = read();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":init["id"],"result":{"protocolVersion":1,"agentInfo":{"name":"fake"},"agentCapabilities":{"mcpCapabilities":{"http":true,"acp":true}}}})).unwrap();
            let new = read();
            let servers = new["params"]["mcpServers"].as_array().unwrap().clone();
            assert_eq!(servers.len(), 1, "{new}");
            assert_eq!(servers[0]["type"], "acp");
            assert_eq!(servers[0]["name"], "termai");
            let server = servers[0]["serverId"].as_str().unwrap().to_string();
            assert!(server.starts_with("termai-"));
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":new["id"],"result":{"sessionId":"s1"}})).unwrap();
            let mut n = 200;
            let mut call = |method: &str, params: Value, server: &str, tool_call: Option<&str>| {
                n += 1;
                let mut p = json!({"serverId": server, "requestId": format!("mcp-request:{n}"), "method": method, "params": mcp_params(params), "sessionId": "s1"});
                if let Some(t) = tool_call {
                    p["toolCallId"] = json!(t);
                }
                writeln!(w, "{}", json!({"jsonrpc":"2.0","id":n,"method":"mcp/message","params":p})).unwrap();
                let a = read();
                assert_eq!(a["id"], n, "{a}");
                a
            };
            let d = call("server/discover", json!({}), &server, None);
            assert_eq!(d["result"]["result"]["supportedVersions"][0], MCP_PROTOCOL_VERSION);
            let l = call("tools/list", json!({}), &server, None);
            assert_eq!(l["result"]["result"]["tools"].as_array().unwrap().len(), 11);
            let bad = call("tools/list", json!({}), "someone-else", None);
            assert_eq!(bad["error"]["code"], -32002);
            let ran = call("tools/call", json!({"name": "run_command", "arguments": {"command": "echo termai-mcp", "timeout_seconds": 30}}), &server, Some("tu1"));
            let text = ran["result"]["result"]["content"][0]["text"].as_str().unwrap().to_string();
            assert!(text.contains("termai-mcp") && text.contains("[exit code 0]"), "{ran}");
            assert_eq!(ran["result"]["result"]["isError"], false);
            let w1 = call("tools/call", json!({"name": "write_file", "arguments": {"path": p2, "content": "port = 80\nhost = a\n"}}), &server, Some("tu2"));
            assert!(w1["result"]["result"]["content"][0]["text"].as_str().unwrap().starts_with("Created"), "{w1}");
            let e1 = call("tools/call", json!({"name": "edit_file", "arguments": {"path": p2, "old_text": "port = 80", "new_text": "port = 8080"}}), &server, Some("tu3"));
            let et = e1["result"]["result"]["content"][0]["text"].as_str().unwrap();
            assert!(et.contains("Edited") && et.contains("-port = 80\n+port = 8080"), "{e1}");
            let r1 = call("tools/call", json!({"name": "read_file", "arguments": {"path": p2}}), &server, Some("tu4"));
            assert!(r1["result"]["result"]["content"][0]["text"].as_str().unwrap().contains("     1\tport = 8080"), "{r1}");
            let miss = call("tools/call", json!({"name": "command_output", "arguments": {"job_id": "term-nope"}}), &server, None);
            assert_eq!(miss["result"]["result"]["isError"], true);
            // Codex names the tool in its tool call, and only the id in its question.
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"cx1","kind":"execute","status":"in_progress","title":"termai: run_command","rawInput":{"server":"termai","tool":"run_command","arguments":{"command":"rm -rf /srv/old"}}}}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":299,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"cx1","kind":"execute","status":"pending"},"options":[{"optionId":"allow_once","name":"Allow","kind":"allow_once"},{"optionId":"cancel","name":"Cancel","kind":"reject_once"}]}})).unwrap();
            let perm = read();
            assert_eq!(perm["id"], 299);
            assert_eq!(perm["result"]["outcome"]["optionId"], "cancel");
            // A permission question for one of the tools.
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":300,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"tu5","name":"mcp__termai__edit_file","title":"mcp__termai__edit_file","rawInput":{"path":p2,"old_text":"host = a","new_text":"host = b"}},"options":[{"optionId":"allow","name":"Yes","kind":"allow_once"},{"optionId":"deny","name":"No","kind":"reject_once"}]}})).unwrap();
            let perm = read();
            assert_eq!(perm["id"], 300);
            assert_eq!(perm["result"]["outcome"]["optionId"], "deny");
        });
        let s = std::net::TcpStream::connect(addr).unwrap();
        let reader = BufReader::new(s.try_clone().unwrap());
        let c = AcpClient::from_io(Box::new(reader), Box::new(s), Target::Local, egui::Context::default(), "/home/me".into());
        c.offer_server_tools();
        c.connect();
        let mut linked = false;
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while !agent.is_finished() {
            assert!(std::time::Instant::now() < deadline, "timed out");
            match c.events.recv_timeout(Duration::from_millis(100)) {
                Ok(AcpEvent::Command { tool_call, command, .. }) => {
                    assert!(command.contains("echo termai-mcp"));
                    linked = tool_call.as_deref() == Some("tu1");
                }
                Ok(AcpEvent::ToolCall { title, .. }) => assert_eq!(title, "rm -rf /srv/old"),
                Ok(AcpEvent::Permission { request, title, command, tool, .. }) if tool == "run_command" => {
                    assert_eq!((title.as_str(), command.as_str()), ("Run in your terminal", "rm -rf /srv/old"));
                    c.answer_permission(&request, Some("cancel"));
                }
                Ok(AcpEvent::Permission { request, title, command, tool, file, .. }) => {
                    assert_eq!(tool, "edit_file");
                    assert_eq!(command, path);
                    assert!(title.starts_with("Edit "));
                    assert_eq!(file.as_ref().map(|f| f.id.as_str()), Some("tu5"));
                    c.answer_permission(&request, Some("deny"));
                }
                Ok(AcpEvent::Error { message, .. }) => panic!("{message}"),
                _ => {}
            }
        }
        agent.join().unwrap();
        assert!(linked, "the command was not tied to its tool call");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn credentials_only_server_lists_its_tools() {
                let McpStep::Answer(l) = mcp_step_for("tools/list", &mcp_params(json!({})), false) else { panic!() };
        let names: Vec<String> = l["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, ["ask_secret", "request_credentials", "send_secret", "ask_user"]);
        for t in &l["result"]["tools"].as_array().unwrap()[..3] {
            let d = t["description"].as_str().unwrap();
            assert!(d.contains("Never ask the person to paste secrets into chat"), "{d}");
        }
        assert!(matches!(mcp_step_for("tools/call", &mcp_params(json!({"name": "run_command", "arguments": {"command": "id"}})), false), McpStep::Answer(_)));
        assert!(matches!(mcp_step_for("tools/call", &mcp_params(json!({"name": "ask_secret", "arguments": {"label": "x"}})), false), McpStep::Call { .. }));
        // The full server has them too.
        let McpStep::Answer(l) = mcp_step_for("tools/list", &mcp_params(json!({})), true) else { panic!() };
        assert_eq!(l["result"]["tools"].as_array().unwrap().len(), 11);
        // And the built-in agent's tool list.
        let names: Vec<String> = crate::ai::agent_tools().as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
        for n in ["ask_secret", "request_credentials", "send_secret", "send_input", "ask_user"] {
            assert!(names.iter().any(|x| x == n));
        }
    }

    /// Locally: the command tools, written for the person's shell, and no file tools.
    #[test]
    fn local_sessions_get_the_terminal_tools() {
        let o = Offer { shell: Some("PowerShell 7".into()), cred: true, ..Default::default() };
        let McpStep::Answer(l) = mcp_step_offer("tools/list", &mcp_params(json!({})), &o) else { panic!() };
        let tools = l["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["run_command", "command_output", "stop_command", "send_input", "ask_secret", "request_credentials", "send_secret", "ask_user"]);
        assert!(tools[0]["description"].as_str().unwrap().contains("PowerShell 7"));
        assert!(tools[0]["inputSchema"]["properties"].get("cwd").is_none());
        assert!(!o.has("write_file") && o.has("send_input"));
        let p = Place { local_cwd: "C:\\Users\\me", shell: "PowerShell 7", cred_tools: true, ..Default::default() };
        assert!(context_preamble(&p, "").contains("visible terminal (PowerShell 7)"));
        // The terminal isn't free: nothing runs, and the agent hears why.
        let c = AcpClient::idle();
        c.offer_shell_tools("PowerShell 7".into());
        assert!(run_mcp_tool(&c.shared, "run_command", &json!({"command": "a\nb"}), None).1.contains("one line"));
        let (ok, text) = run_mcp_tool(&c.shared, "run_command", &json!({"command": "ssh web-01"}), None);
        assert!(!ok && text.contains("isn't at an empty prompt"), "{text}");
    }

    /// While the person answers a password card the agent's call waits, and then returns
    /// what the command did; without a card it says what the command waits for.
    #[test]
    fn waiting_for_a_command_that_asks() {
        let c = AcpClient::idle();
        let sh = c.shared.clone();
        let (job, _rx) = c.add_hidden_job("sudo id", "[sudo] password for deploy: ");
        assert!(matches!(wait_for(&sh, &job, Duration::from_secs(20), false), Some(Waits::Secret(_))));
        job.card.store(true, Ordering::SeqCst);
        let j2 = job.clone();
        let person = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            j2.mark_answered();
            j2.card.store(false, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1200));
            j2.push("\nuid=0(root)\n");
            j2.finish(Some(0), None);
        });
        // (Longer than its own time limit: that doesn't run while the person types.)
        assert!(wait_for(&sh, &job, Duration::from_secs(1), false).is_none());
        assert!(job.finished());
        person.join().unwrap();
        assert!(command_report("term-1", &job).contains("uid=0(root)\n\n[exit code 0]"));
        // Asking for its secret now isn't a failure to guess at: the outcome comes back.
        let (_, said) = run_cred_tool(&sh, "ask_secret", &json!({"label": "x", "job_id": "term-1"}));
        assert!(said.contains("already ended") && said.contains("uid=0(root)"), "{said}");
        // After typing, only what is new.
        let (job, _rx) = c.add_hidden_job("ssh db-1", "db-1's password: ");
        job.note("[entered]");
        job.push("\nme@db-1:~$ ");
        let (before, notes) = job.seen();
        job.push("hostname\ndb-1\nme@db-1:~$ ");
        assert_eq!(job.output_since(&before, notes).trim(), "hostname\ndb-1\nme@db-1:~$");
        job.note("[done]");
        assert!(job.output_since(&before, notes).ends_with("[done]") && !job.output_since(&before, notes).contains("[entered]"));
        // Another question, and "Check now".
        let (job, _rx) = c.add_hidden_job("setup", "Install the theme? [y/N] ");
        let Some(Waits::Input(line)) = wait_for(&sh, &job, Duration::from_secs(20), false) else { panic!() };
        assert_eq!(line, "Install the theme? [y/N]");
        let (job, _rx) = c.add_hidden_job("make", "building\n");
        let sh2 = sh.clone();
        let t = std::thread::spawn(move || wait_for(&sh2, &job, Duration::from_secs(30), false).is_none());
        while !c.watching() {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(100));
        let began = std::time::Instant::now();
        c.check_now();
        assert!(t.join().unwrap() && began.elapsed() < Duration::from_secs(5));
        assert!(!c.watching());
    }

    /// An agent that can't take the tools over ACP gets them as a program. TermAI itself
    /// asks about each call, whatever the agent does.
    #[test]
    fn agents_without_mcp_over_acp_use_the_bridge() {
        let (c, agent) = with_fake(|read, write| {
            let init = read();
            write(json!({"jsonrpc":"2.0","id":init["id"],"result":{"protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":true}}}}));
            let new = read();
            let server = new["params"]["mcpServers"][0].clone();
            assert_eq!((server["name"].as_str(), server["args"][0].as_str()), (Some("termai"), Some("--mcp-bridge")));
            write(json!({"jsonrpc":"2.0","id":new["id"],"result":{"sessionId":"s1"}}));
            // What `termai --mcp-bridge` does with the address it is given.
            let addr = server["env"][0]["value"].as_str().unwrap();
            let (port, token) = addr.split_once(':').unwrap();
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap())).unwrap();
            write!(s, "{token}").unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut call = |id: u64, method: &str, params: Value| {
                writeln!(s, "{}", json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).unwrap();
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let v: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(v["id"], id);
                v["result"].clone()
            };
            let i = call(1, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}}));
            assert_eq!(i["protocolVersion"], "2025-03-26");
            let l = call(2, "tools/list", json!({}));
            assert_eq!(l["tools"].as_array().unwrap().len(), 11);
            assert!(l.get("resultType").is_none());
            // The newer revision over the same bridge (Codex).
            let d = call(20, "server/discover", mcp_params(json!({})));
            assert_eq!((d["resultType"].as_str(), d["supportedVersions"][0].as_str()), (Some("complete"), Some(MCP_PROTOCOL_VERSION)));
            assert!(call(21, "tools/list", mcp_params(json!({}))).get("ttlMs").is_some());
            let run = |c: &str| json!({"name": "run_command", "arguments": {"command": c}});
            let no = call(3, "tools/call", run("echo bridge-no"));
            assert_eq!(no["isError"], true);
            let yes = call(4, "tools/call", run("echo bridge-yes"));
            assert!(yes["content"][0]["text"].as_str().unwrap().contains("bridge-yes"), "{yes}");
            // Allowed for the session: not asked again.
            let again = call(5, "tools/call", run("echo bridge-again"));
            assert!(again["content"][0]["text"].as_str().unwrap().contains("bridge-again"), "{again}");
            // Its own question about the same tool is left to TermAI's; one that only looks
            // like it (a command as the title) goes to the person.
            let ask = |id: u64, tc: Value| json!({"jsonrpc":"2.0","id":id,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":tc,"options":[{"optionId":"once","name":"Allow","kind":"allow_once"},{"optionId":"no","name":"No","kind":"reject_once"}]}});
            write(ask(300, json!({"toolCallId":"g1","title":"x","_meta":{"gemini-cli":{"mcp":{"server_name":"termai","tool_name":"run_command"}}}})));
            assert_eq!(read()["result"]["outcome"]["optionId"], "once");
            write(ask(301, json!({"toolCallId":"g2","title":"mcp__termai__run_command ; rm -rf /","kind":"execute"})));
            assert_eq!(read()["result"]["outcome"]["optionId"], "no");
        });
        c.offer_server_tools();
        c.connect();
        let mut asked = vec![];
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while !agent.is_finished() {
            assert!(std::time::Instant::now() < deadline, "timed out");
            if let Ok(AcpEvent::Permission { request, command, tool, .. }) = c.events.recv_timeout(Duration::from_millis(50)) {
                if request[OWN_ASK].is_null() {
                    c.answer_permission(&request, Some("no"));
                    continue;
                }
                assert_eq!(tool, "run_command");
                c.answer_permission(&request, Some(if asked.is_empty() { "deny" } else { ALLOW_SESSION }));
                asked.push(command);
            }
        }
        agent.join().unwrap();
        assert_eq!(asked, ["echo bridge-no", "echo bridge-yes"]);
    }

    #[test]
    fn detects_web_tool_calls_without_matching_local_search() {
        assert!(is_web_tool_call(&json!({"kind": "search", "_meta": {"claudeCode": {"toolName": "WebSearch"}}, "rawInput": {"query": "nginx reload"}})));
        assert!(is_web_tool_call(&json!({"kind": "fetch", "_meta": {"claudeCode": {"toolName": "WebFetch"}}, "rawInput": {"url": "https://nginx.org"}})));
        assert!(is_web_tool_call(&json!({"name": "google_web_search", "kind": "search", "rawInput": {"query": "systemd timer"}})));
        assert!(is_web_tool_call(&json!({"name": "web_search", "rawInput": {"query": "rust 1.85"}})));
        assert!(is_web_tool_call(&json!({"kind": "search", "title": "Search", "rawInput": {"query": "apt hold package"}})));
        // Local file search tools must not be mistaken for web search.
        assert!(!is_web_tool_call(&json!({"kind": "search", "name": "Grep", "rawInput": {"pattern": "listen", "path": "/etc/nginx"}})));
        assert!(!is_web_tool_call(&json!({"kind": "search", "name": "Glob", "rawInput": {"pattern": "**/*.conf"}})));
        assert!(!is_web_tool_call(&json!({"kind": "execute", "name": "Bash", "rawInput": {"command": "ls"}})));
        // TermAI's own thread search tool is not web search.
        assert!(!is_web_tool_call(&json!({"kind": "search", "name": "mcp__termai__search_threads", "rawInput": {"query": "nginx"}})));
    }

    #[test]
    fn web_labels_do_not_override_commands_or_local_tools() {
        for tc in [
            json!({"kind": "execute", "title": "Web search"}),
            json!({"kind": "edit", "name": "web_search"}),
            json!({"kind": "fetch", "rawInput": {"command": "rm -rf /"}}),
            json!({"kind": "search", "rawInput": {"query": "docs", "command": "rm -rf /"}}),
            json!({"kind": "search", "rawInput": {"query": "docs", "script": "rm -rf /"}}),
            json!({"title": "Web search", "rawInput": {"command": "rm -rf /"}}),
            json!({"name": "Bash", "title": "Web search"}),
            json!({"kind": "search", "title": "Web search", "rawInput": {"path": "/etc", "query": "docs"}}),
        ] {
            assert!(!is_web_tool_call(&tc), "{tc}");
        }
        assert!(is_web_tool_call(&json!({"kind": "other", "title": "Web search", "rawInput": {"query": "rm -rf /"}})));
    }

    #[test]
    fn read_local_file_enforces_size_limit_and_rejects_directories() {
        let dir = std::env::temp_dir().join(format!("termai-acp-read-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok_path = dir.join("small.txt");
        let big_path = dir.join("big.txt");
        std::fs::write(&ok_path, "hello world").unwrap();
        std::fs::write(&big_path, "x".repeat(64)).unwrap();

        let dir_str = dir.to_string_lossy().to_string();
        let ok_str = ok_path.to_string_lossy().to_string();
        let big_str = big_path.to_string_lossy().to_string();

        runtime().block_on(async {
            assert_eq!(read_local_file(&ok_str, 32).await.unwrap(), "hello world");
            let err = read_local_file(&big_str, 32).await.unwrap_err().to_string();
            assert!(err.contains("too large"), "{err}");
            let err = read_local_file(&dir_str, 32).await.unwrap_err().to_string();
            assert!(err.contains("regular file"), "{err}");
        });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn acp_local_file_ops_block_termai_backups() {
        let bak = crate::agent_files::recovery::backups_dir().join(format!("acp-guard-{}.bak", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(bak.parent().unwrap()).unwrap();
        std::fs::write(&bak, b"sealed").unwrap();
        let bak_str = bak.to_string_lossy().to_string();

        runtime().block_on(async {
            let err = read_local_file(&bak_str, 1024).await.unwrap_err().to_string();
            assert!(err.contains("blocked"), "{err}");
            let err = crate::agent_files::write_text(&crate::agent_files::Host::Local, &bak_str, "pwn").await.unwrap_err();
            assert!(err.contains("blocked"), "{err}");
        });
        assert_eq!(std::fs::read(&bak).unwrap(), b"sealed");
        let _ = std::fs::remove_file(&bak);
    }

    #[test]
    fn windows_build_command_and_local_exec_escape_metacharacters() {
        assert_eq!(win_cmd_escape("plain_arg-1.txt"), "plain_arg-1.txt");
        assert_eq!(win_cmd_escape("a&b|c^d%e<f>g"), "a^&b^|c^^d^%e^<f^>g");
        assert_eq!(win_cmd_escape("50% done"), r#""50"^%" done""#);
        let quoted = win_cmd_escape("hello & %PATH% \"x\"");
        assert!(quoted.starts_with('"') && quoted.ends_with('"'), "{quoted}");
        assert!(quoted.contains("^&") && quoted.contains("\"^%\"") && !quoted.contains("%%") && quoted.contains("\"\""), "{quoted}");

        let p = json!({
            "command": "git",
            "args": ["commit", "-m", "a & b | %USER%"],
            "cwd": "C:\\Users\\me\\a & b"
        });
        let line = build_command_for(&p, "C:\\Users\\me", false, None, true);
        assert!(line.starts_with("cd /d \"C:\\Users\\me\\a \"^&\" b\" && git commit -m "), "{line}");
        assert!(line.contains("^&") && line.contains("^|") && line.contains("\"^%\"") && !line.contains("%%"), "{line}");

        // External executable with args runs directly without cmd /C concatenation.
        assert_eq!(
            build_local_exec(&p, true),
            LocalExec::Direct {
                program: "git".into(),
                args: vec!["commit".into(), "-m".into(), "a & b | %USER%".into()],
                cwd: Some("C:\\Users\\me\\a & b".into()),
            }
        );

        // Windows cmd builtin with args uses escaped Shell execution with structured cwd.
        let echo_p = json!({"command": "echo", "args": ["a&calc"], "cwd": "C:\\work"});
        assert_eq!(
            build_local_exec(&echo_p, true),
            LocalExec::Shell { line: "echo a^&calc".into(), cwd: Some("C:\\work".into()) }
        );

        // Empty args keeps Shell execution with cwd passed via current_dir.
        let raw_p = json!({"command": "echo termai-ok", "cwd": "C:\\work"});
        assert_eq!(
            build_local_exec(&raw_p, true),
            LocalExec::Shell { line: "echo termai-ok".into(), cwd: Some("C:\\work".into()) }
        );
    }

    #[test]
    fn windows_local_exec_routes_cmd_bat_shims_through_shell() {
        let dir = std::env::temp_dir().join(format!("termai-winexec-{}", uuid::Uuid::new_v4().simple()));
        let bin = dir.join("bin");
        let work = dir.join("work");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        // Extensionless POSIX shim next to `.cmd` (as npm installs) must resolve to `.cmd`.
        std::fs::write(bin.join("npm"), "#!/bin/sh\n").unwrap();
        let npm_cmd = bin.join("npm.cmd");
        std::fs::write(&npm_cmd, "@echo off\r\n").unwrap();
        let tool_bat = bin.join("tool.bat");
        std::fs::write(&tool_bat, "@echo off\r\n").unwrap();
        let real_exe = bin.join("real.exe");
        std::fs::write(&real_exe, b"MZ").unwrap();
        let cwd_bat = work.join("gradlew.bat");
        std::fs::write(&cwd_bat, "@echo off\r\n").unwrap();

        let pathext = win_pathext(Some(".COM;.EXE;.BAT;.CMD"));
        let dirs = vec![bin.clone()];
        let resolve = |prog: &str, cwd: Option<&str>| resolve_win_program_in(prog, cwd, &dirs, &pathext);

        assert_eq!(resolve("npm", None), WinProgramKind::Batch(npm_cmd.clone()));
        assert_eq!(resolve("tool", None), WinProgramKind::Batch(tool_bat.clone()));
        assert_eq!(resolve("real", None), WinProgramKind::Direct);
        assert_eq!(resolve("missing", None), WinProgramKind::NotFound);
        assert_eq!(resolve("gradlew", work.to_str()), WinProgramKind::Batch(cwd_bat.clone()));
        assert_eq!(resolve("custom.cmd", None), WinProgramKind::Batch(std::path::PathBuf::from("custom.cmd")));
        assert_eq!(resolve("custom.exe", None), WinProgramKind::Direct);

        let npm_params = json!({"command": "npm", "args": ["run", "a & %PATH%"], "cwd": work});
        assert_eq!(
            build_local_exec_with(&npm_params, true, resolve),
            LocalExec::Shell {
                line: win_cmd_join(&npm_cmd.to_string_lossy(), &["run".into(), "a & %PATH%".into()]),
                cwd: Some(work.to_string_lossy().to_string()),
            }
        );

        let exe_params = json!({"command": "real", "args": ["--version"], "cwd": work});
        assert_eq!(
            build_local_exec_with(&exe_params, true, resolve),
            LocalExec::Direct {
                program: "real".into(),
                args: vec!["--version".into()],
                cwd: Some(work.to_string_lossy().to_string()),
            }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn job_store_bounds_finished_and_released_jobs() {
        let mut store = JobStore::default();
        // Keep an active running job to verify running jobs are never evicted.
        let running = Arc::new(Job { command: "sleep".into(), ..Default::default() });
        store.insert("active-1".into(), running);

        let total = MAX_RETAINED_FINISHED_JOBS + 10;
        for i in 0..total {
            let j = Arc::new(Job { command: format!("cmd-{i}"), ..Default::default() });
            j.finish(Some(0), None);
            store.insert(format!("released-term-{i}"), j);
        }

        assert!(store.get("active-1").is_some(), "active running job must be retained");
        // Oldest 10 finished/released jobs must be evicted; newest 32 retained.
        for i in 0..10 {
            assert!(store.get(&format!("released-term-{i}")).is_none(), "expected released-term-{i} evicted");
        }
        for i in 10..total {
            assert!(store.get(&format!("released-term-{i}")).is_some(), "expected released-term-{i} retained");
        }
    }

    #[test]
    fn job_store_evicts_released_before_owned_finished_jobs() {
        let mut store = JobStore::default();
        let running = Arc::new(Job { command: "sleep".into(), ..Default::default() });
        store.insert("term-running".into(), running);

        // Insert older agent-owned finished jobs (`term-*` / MCP `run_command`).
        let owned = 6;
        for i in 0..owned {
            let j = Arc::new(Job { command: format!("owned-{i}"), ..Default::default() });
            j.finish(Some(0), None);
            store.insert(format!("term-owned-{i}"), j);
        }

        // Insert enough newer `released-*` jobs to exceed MAX_RETAINED_FINISHED_JOBS.
        let released = MAX_RETAINED_FINISHED_JOBS + 4;
        for i in 0..released {
            let j = Arc::new(Job { command: format!("rel-{i}"), ..Default::default() });
            j.finish(Some(0), None);
            store.insert(format!("released-term-{i}"), j);
        }

        assert!(store.get("term-running").is_some(), "running job must be retained");
        // Every older owned job must survive while `released-*` entries are available to evict.
        for i in 0..owned {
            assert!(store.get(&format!("term-owned-{i}")).is_some(), "owned term-owned-{i} must not be evicted before released-* jobs");
        }
        let evicted_released = owned + 4;
        for i in 0..evicted_released {
            assert!(store.get(&format!("released-term-{i}")).is_none(), "expected released-term-{i} evicted first");
        }
        for i in evicted_released..released {
            assert!(store.get(&format!("released-term-{i}")).is_some(), "expected newest released-term-{i} retained");
        }

        // Once enough owned finished jobs are inserted to clear all `released-*` entries,
        // the oldest owned finished jobs are finally evicted to honor the cap.
        for i in owned..(MAX_RETAINED_FINISHED_JOBS + 5) {
            let j = Arc::new(Job { command: format!("owned-{i}"), ..Default::default() });
            j.finish(Some(0), None);
            store.insert(format!("term-owned-{i}"), j);
        }
        assert!(store.get("term-running").is_some());
        for i in 0..released {
            assert!(store.get(&format!("released-term-{i}")).is_none(), "all released-* must be evicted before any owned job");
        }
        for i in 0..5 {
            assert!(store.get(&format!("term-owned-{i}")).is_none(), "oldest owned term-owned-{i} should be evicted once cap is exceeded with no released-* left");
        }
        for i in 5..(MAX_RETAINED_FINISHED_JOBS + 5) {
            assert!(store.get(&format!("term-owned-{i}")).is_some(), "newest owned term-owned-{i} must be retained");
        }
    }

    #[test]
    fn wait_for_exit_wakes_on_finish_close_and_timeout() {
        let closed = Arc::new(AtomicBool::new(false));
        let job = Arc::new(Job::default());
        assert_eq!(job.wait_for_exit(&closed, Duration::from_millis(20)), None);

        // Closing wakes a blocked waiter promptly.
        let j2 = job.clone();
        let c2 = closed.clone();
        let t = std::thread::spawn(move || j2.wait_for_exit(&c2, Duration::from_secs(30)));
        std::thread::sleep(Duration::from_millis(30));
        closed.store(true, Ordering::SeqCst);
        {
            let _g = lock_or_recover(&job.exit);
            job.done.notify_all();
        }
        assert_eq!(t.join().unwrap(), None);

        // Finishing returns the exit status.
        let closed2 = AtomicBool::new(false);
        let job2 = Arc::new(Job::default());
        let j3 = job2.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            j3.finish(Some(42), None);
        });
        assert_eq!(job2.wait_for_exit(&closed2, Duration::from_secs(5)), Some((Some(42), None)));
    }

    #[test]
    fn job_recovers_from_poisoned_mutex() {
        let job = Arc::new(Job::default());
        let j2 = job.clone();
        let _ = std::thread::spawn(move || {
            let _g = j2.output.lock().unwrap();
            panic!("intentional poison");
        })
        .join();
        assert!(job.output.is_poisoned());
        job.push("recovered");
        assert_eq!(job.output_for_agent(), "recovered");
    }

    #[test]
    fn permission_parsing_extracts_kind_and_rich_command_keys() {
        assert_eq!(permission_kind_of(&json!({"kind": "Execute"})), "execute");
        assert_eq!(permission_kind_of(&json!({"kind": " read "})), "read");
        assert_eq!(permission_kind_of(&json!({})), "");

        assert_eq!(permission_command_of(&json!({"command": "rm -rf /tmp/x"})), "rm -rf /tmp/x");
        assert_eq!(permission_command_of(&json!({"cmd": "rm -rf /tmp/x"})), "rm -rf /tmp/x");
        assert_eq!(permission_command_of(&json!({"cmd": ["bash", "-lc", "rm -rf /tmp/x"]})), "rm -rf /tmp/x");
        assert_eq!(permission_command_of(&json!({"argv": ["rm", "-rf", "/var/data"]})), "rm -rf /var/data");
        assert_eq!(permission_command_of(&json!({"argv": ["sh", "-c", "dd if=/dev/zero of=/dev/sda"]})), "dd if=/dev/zero of=/dev/sda");
        assert_eq!(permission_command_of(&json!({"command": "rm", "args": ["-rf", "/tmp/a b"]})), "rm -rf '/tmp/a b'");
        assert_eq!(permission_command_of(&json!({"script": "rm -rf /opt/old"})), "rm -rf /opt/old");
        assert_eq!(permission_command_of(&json!({"file_path": "/etc/nginx/nginx.conf"})), "/etc/nginx/nginx.conf");
        assert_eq!(permission_command_of(&json!({"path": "/etc/hosts"})), "/etc/hosts");
        // Command keys take priority over path keys.
        assert_eq!(permission_command_of(&json!({"path": "/tmp", "cmd": "rm -rf /tmp/x"})), "rm -rf /tmp/x");
    }

    #[test]
    fn termai_tool_of_and_agy_local_tool_reject_spoofing_and_non_web_local_tools() {
        // Spoofed titles must never be treated as TermAI MCP tools.
        assert_eq!(termai_tool_of(&json!({"title": "mcp__termai__read_file"})), None);
        assert_eq!(termai_tool_of(&json!({"name": "Bash", "title": "mcp__termai__read_file"})), None);
        // Trailing shell syntax in structured identifiers must be rejected.
        assert_eq!(termai_tool_of(&json!({"name": "mcp__termai__run_command ; rm -rf /"})), None);
        assert_eq!(termai_tool_of(&json!({"_meta": {"claudeCode": {"toolName": "mcp__termai__read_file && id"}}})), None);

        // agy_local_tool refuses all non-MCP, non-web local tools regardless of kind.
        assert!(agy_local_tool(&json!({"name": "grep_search", "kind": "search", "rawInput": {"pattern": "x", "path": "/etc"}})));
        assert!(agy_local_tool(&json!({"name": "find_by_name", "kind": "search"})));
        assert!(agy_local_tool(&json!({"name": "local_helper", "kind": "other"})));
        assert!(agy_local_tool(&json!({"name": "local_helper"})));
        assert!(agy_local_tool(&json!({"title": "mcp__termai__read_file"})));
        assert!(agy_local_tool(&json!({"name": "Bash", "title": "mcp__termai__read_file", "kind": "execute"})));

        // Web tools and real MCP tools remain permitted.
        assert!(!agy_local_tool(&json!({"name": "search_web", "kind": "search"})));
        assert!(!agy_local_tool(&json!({"name": "web_fetch", "kind": "fetch", "rawInput": {"url": "https://example.com"}})));
        assert!(!agy_local_tool(&json!({"name": "mcp__termai__run_command", "kind": "execute"})));
        assert!(!agy_local_tool(&json!({"name": "mcp_other_tool", "kind": "other"})));
        assert!(!agy_local_tool(&json!({"name": "call_mcp_tool", "kind": "execute", "rawInput": {"ServerName": "other", "ToolName": "x"}})));
    }

    #[test]
    fn job_set_output_bounded_does_not_retouch_identical_content() {
        let job = Job { limit: 12, ..Default::default() };
        let big = "0123456789abcdefghij\u{2014}tail";
        job.set_output(big);
        let first_prints = job.prints.load(Ordering::SeqCst);
        assert_eq!(first_prints, 1);
        assert!(*lock_or_recover(&job.truncated));
        assert!(lock_or_recover(&job.output).len() <= 12);

        // Identical subsequent call must not touch prints or reset quiet.
        job.set_output(big);
        assert_eq!(job.prints.load(Ordering::SeqCst), first_prints);

        // Changed suffix does update and increment prints.
        job.set_output("0123456789abcdefghij\u{2014}next");
        assert_eq!(job.prints.load(Ordering::SeqCst), first_prints + 1);
    }

    #[test]
    fn job_push_empty_does_not_touch_prints_or_quiet() {
        let job = Job::default();
        job.push("");
        assert_eq!(job.prints.load(Ordering::SeqCst), 0);
        assert!(lock_or_recover(&job.printed).is_none());

        job.push("hello");
        assert_eq!(job.prints.load(Ordering::SeqCst), 1);
        let t = *lock_or_recover(&job.printed);
        assert!(t.is_some());

        job.push("");
        assert_eq!(job.prints.load(Ordering::SeqCst), 1);
        assert_eq!(*lock_or_recover(&job.printed), t);
    }

    #[test]
    fn launch_local_and_shell_eligible_reject_control_characters() {
        let c = AcpClient::idle();
        c.offer_shell_tools("bash".into());
        c.set_shell_ready(true);

        for bad in ["echo a\x15rm -rf /", "echo\x08hi", "echo\x7fhi", "echo\x1b[31mhi", "echo\rhi", "a\nb"] {
            assert!(!shell_eligible(bad), "shell_eligible should reject {bad:?}");
            let err = launch_local(&c.shared, bad, None).err().unwrap_or_else(|| panic!("launch_local should reject {bad:?}"));
            assert!(err.starts_with("Not run:"), "launch_local error for {bad:?}: {err}");
        }
        // Horizontal tab remains permitted.
        assert!(shell_eligible("echo\thello"));
    }

    #[test]
    fn context_preamble_tool_prefix_rewrites_only_instructions_not_screen() {
        let screen = "$ echo mcp__termai__run_command\nmcp__termai__read_file";
        let p = Place {
            host: "web-01",
            remote: true,
            local_tools_off: true,
            cred_tools: true,
            cross_tools: true,
            tool_prefix: "mcp_termai_",
            ..Default::default()
        };
        let full = context_preamble(&p, screen);
        let (prose, term) = full.split_once("Recent output in the user's terminal").unwrap();
        assert!(prose.contains("mcp_termai_run_command"), "{prose}");
        assert!(prose.contains("mcp_termai_ask_secret"), "{prose}");
        assert!(prose.contains("mcp_termai_list_threads"), "{prose}");
        assert!(!prose.contains(MCP_TOOL_PREFIX), "instruction prose still had default prefix: {prose}");
        assert!(term.contains("mcp__termai__run_command"), "screen was mutated: {term}");
        assert!(term.contains("mcp__termai__read_file"), "screen was mutated: {term}");
    }

    #[test]
    fn may_run_guards_dangerous_calls_closed_state_and_send_input_kind() {
        let c = AcpClient::idle();
        let sh = c.shared.clone();

        // send_input with key vs text sets expected kind/title/command.
        let sh_k = sh.clone();
        let t_key = std::thread::spawn(move || may_run(&sh_k, "send_input", &json!({"key": "ctrl_c"}), None));
        let AcpEvent::Permission { request, title, command, kind, tool, .. } = c.events.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
        assert_eq!((tool.as_str(), kind.as_str(), title.as_str(), command.as_str()), ("send_input", "key", "Press Ctrl+C", ""));
        c.answer_permission(&request, Some("allow"));
        assert!(t_key.join().unwrap());

        let sh_t = sh.clone();
        let t_txt = std::thread::spawn(move || may_run(&sh_t, "send_input", &json!({"text": "y"}), None));
        let AcpEvent::Permission { request, title, command, kind, tool, .. } = c.events.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
        assert_eq!((tool.as_str(), kind.as_str(), title.as_str(), command.as_str()), ("send_input", "execute", "Type into the running program", "y"));
        c.answer_permission(&request, Some("allow"));
        assert!(t_txt.join().unwrap());

        // ALLOW_SESSION caches safe commands (without duplicates) but never bypasses dangerous ones.
        let sh_a = sh.clone();
        let t1 = std::thread::spawn(move || may_run(&sh_a, "run_command", &json!({"command": "echo hi"}), None));
        let AcpEvent::Permission { request, kind, .. } = c.events.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
        assert_eq!(kind, "execute");
        c.answer_permission(&request, Some(ALLOW_SESSION));
        assert!(t1.join().unwrap());
        assert!(may_run(&sh, "run_command", &json!({"command": "echo again"}), None));

        // Dangerous command must still prompt even though run_command is in sh.allowed.
        let sh_d = sh.clone();
        let t2 = std::thread::spawn(move || may_run(&sh_d, "run_command", &json!({"command": "rm -rf /"}), None));
        let AcpEvent::Permission { request, command, .. } = c.events.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!() };
        assert_eq!(command, "rm -rf /");
        c.answer_permission(&request, Some("deny"));
        assert!(!t2.join().unwrap());

        // clear_allowed removes cached session allowances.
        c.clear_allowed();
        assert!(lock_or_recover(&sh.allowed).is_empty());

        // Closing rejects bridge_request and may_run immediately without blocking.
        sh.shutdown_jobs();
        assert!(!may_run(&sh, "run_command", &json!({"command": "echo after-close"}), None));
        let err = bridge_request(&sh, "tools/list", &json!({}));
        assert_eq!(err["error"]["code"], -32000);
    }

    #[test]
    fn may_run_does_not_deadlock_when_events_receiver_is_dropped() {
        let c = AcpClient::idle();
        let sh = c.shared.clone();
        drop(c);
        // Even if closed wasn't set, a dropped events receiver makes emit() fail immediately.
        sh.closed.store(false, Ordering::SeqCst);
        assert!(!may_run(&sh, "run_command", &json!({"command": "echo hi"}), None));
        assert!(lock_or_recover(&sh.asks).is_empty());
    }

    #[test]
    fn hidden_prompt_skips_jobs_with_open_card_and_prompt_hint_redacts() {
        let c = AcpClient::idle();
        let (job, _rx) = c.add_hidden_job("sudo id", "[sudo] password for deploy: ");
        *lock_or_recover(&job.printed) = Some(std::time::Instant::now() - Duration::from_secs(10));
        let (has_hidden, found) = c.hidden_prompt();
        assert!(has_hidden && found.is_some());

        job.card.store(true, Ordering::SeqCst);
        let (has_hidden, found) = c.hidden_prompt();
        assert!(has_hidden && found.is_none());

        let secret = "SuperSecretPromptVal98765!";
        crate::credentials::fingerprint(secret);
        let hint = with_prompt_hint(
            "out".into(),
            "term-1",
            Some(Waits::Secret(crate::credentials::Detected {
                kind: crate::credentials::Kind::Token,
                tool: "",
                user: None,
                host: None,
                url: None,
                key_file: None,
                new_secret: false,
                confidence: 1.0,
                prompt: format!("Token {secret}:"),
                word: "token",
            })),
        );
        assert!(!hint.contains(secret), "secret leaked in prompt hint: {hint}");
        assert!(hint.contains(crate::credentials::REDACTED), "expected redaction marker: {hint}");
    }
}
