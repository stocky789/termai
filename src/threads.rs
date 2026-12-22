//! Threads: every session tab you used (ran a command in, or talked to the AI in),
//! saved on this PC so it can be picked up again later — the AI conversation, the
//! terminal's last output and the commands you ran. The History page lists them;
//! Resume reconnects to the same host (or opens a local shell), puts the old output
//! back above the new prompt and carries the conversation on, so the AI still knows
//! everything that was said and done.
//!
//! Storage: `threads/<id>.json` (one thread) beside the vault, and `threads/index.json`
//! (what the History page lists), rebuilt from the thread files when it is missing.
//! Written a few seconds after the conversation changes (sooner than terminal-only
//! changes), when a tab closes, on New chat and when TermAI quits.
//!
//! What the person has typed but not sent (the AI input and the shell editor of each
//! thread, and the New thread screen) is kept in `threads/drafts.json`, so it is
//! still there after leaving a thread, closing its tab or restarting TermAI.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::ai::{self, Role};
use crate::app::{App, ChatItem, ItemKind, Session, Step, StepState, TurnInfo};
use crate::vault;

/// Threads kept; the oldest go first.
const MAX_THREADS: usize = 300;
/// Terminal output kept per thread: the newest lines, then the newest characters.
const TERM_LINES: usize = 1500;
const TERM_CHARS: usize = 120_000;
/// Command output and tool details kept per chat item (start and end).
const ITEM_CHARS: usize = 20_000;
/// Shell-editor history entries kept (↑ in the pinned editor).
const SHELL_HISTORY: usize = 200;
/// The conversation changed: written this long after the first change (so streamed
/// text is saved every few seconds, not every frame).
const CHAT_DELAY: f64 = 3.0;
/// Only the terminal changed: written at most this often.
const TERM_DELAY: f64 = 20.0;
/// The earlier conversation given to a coding agent that starts without it.
pub const RECAP_CHARS: usize = 16_000;
/// Unsent drafts are written this long after they last changed.
const DRAFT_DELAY: f64 = 1.0;
/// The drafts file's key for the New thread screen.
pub const NEW_DRAFT: &str = "new";
/// The longest draft kept on disk (per input).
const DRAFT_CHARS: usize = 100_000;

/// What was typed in a thread and not sent yet.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Drafted {
    /// The AI input.
    pub chat: String,
    /// The pinned shell editor.
    pub shell: String,
}

impl Drafted {
    fn is_empty(&self) -> bool {
        self.chat.trim().is_empty() && self.shell.trim().is_empty()
    }

    /// Kept in memory only: it looks like a password or token (those are asked for in
    /// a secure field, and never written in plain text).
    fn secret(&self) -> bool {
        let looks = |t: &str| crate::credentials::looks_like_secret_input(t) || crate::credentials::redact_typed(t).is_some();
        looks(&self.chat) || looks(&self.shell)
    }
}

// ---------------------------------------------------------------------
// On disk
// ---------------------------------------------------------------------

/// What the History page shows of a thread.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Meta {
    pub id: String,
    /// The first thing asked, or the commands run when there was no conversation.
    pub title: String,
    pub host_id: Option<String>,
    /// The tab's title when it was last saved ("web-01", "Local · pwsh").
    pub host: String,
    pub local: bool,
    /// Unix seconds.
    pub created: u64,
    pub updated: u64,
    /// Prompts the person sent.
    pub prompts: usize,
    /// The AI's last answer (or the last command), one line.
    pub preview: String,
    /// The model (or coding agent) that answered last.
    pub model: String,
    /// The title was given by the person (Rename), not taken from the first prompt.
    pub named: bool,
    /// Put away in the sidebar's Archive (any later activity brings it back: a thread
    /// is saved with this off).
    pub archived: bool,
}

/// The rest of a thread, read when it is resumed.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub agent_mode: bool,
    pub os_hint: String,
    pub address: String,
    pub cwd: Option<String>,
    /// The terminal's last output, plain text.
    pub terminal: String,
    /// Commands run from the pinned editor (newest last).
    pub shell_history: Vec<String>,
    pub items: Vec<Item>,
    /// Shell integration (blocks) was on: turned on again in the next shell.
    pub blocks: bool,
    /// The classic terminal view was chosen (termview::ViewState::classic).
    pub classic: bool,
}

/// A thread as read from disk.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub meta: Meta,
    pub body: Body,
    /// What to do once the session it reopens in is connected (not saved).
    #[serde(skip)]
    pub then: Option<Queued>,
    /// Attachments waiting to go with the next message (with `then`; not saved).
    #[serde(skip)]
    pub files: Vec<crate::attach::Attachment>,
    /// Threads the next message @-mentions (with `then`; not saved).
    #[serde(skip)]
    pub refs: Vec<crate::mentions::ThreadRef>,
}

/// Sent once a thread's session is connected: what the person typed while it was
/// paused, or the first message of a new thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Queued {
    /// To the AI (send_chat).
    Prompt(String),
    /// To the shell.
    Command(String),
    /// To the AI, from another thread's agent (crosstalk.rs).
    From(crate::crosstalk::Peer, String),
}

/// What the New thread screen holds until it is sent.
#[derive(Default)]
pub struct Draft {
    pub text: String,
    /// The mode picked on the screen; None follows the default mode in Settings.
    pub mode: Option<DraftMode>,
    /// The host it runs on (None: this computer).
    pub host: Option<String>,
    /// Images and files to go with the first message (attach.rs).
    pub files: Vec<crate::attach::Attachment>,
    /// Threads picked from the @ list (mentions.rs).
    pub mentions: Vec<crate::mentions::Pick>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DraftMode {
    /// The agent works towards the goal, running commands.
    Agent,
    /// Answers and suggested commands; nothing runs on its own.
    Chat,
    /// The text is a shell command.
    Shell,
}

impl Draft {
    pub fn mode(&self, default_agent: bool) -> DraftMode {
        self.mode.unwrap_or(if default_agent { DraftMode::Agent } else { DraftMode::Chat })
    }
}

/// A thread in the sidebar: one open in a session, or one only on disk.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Live(u64),
    Saved(String),
}

#[derive(Serialize)]
struct SavedRef<'a> {
    meta: &'a Meta,
    body: &'a Body,
}

/// One chat item.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Item {
    pub user: bool,
    pub text: String,
    pub is_output: bool,
    pub ran: Vec<bool>,
    /// Unix milliseconds (0 = unknown).
    pub at: u64,
    pub turn: Option<Turn>,
    pub kind: Kind,
    /// A prompt that came from another thread's agent: (its thread, the agent).
    pub via: Option<(String, String)>,
    /// A prompt's attachments (their bytes are in the attachments folder; attach.rs).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileRef>,
    /// The other threads a prompt @-mentions, with what the AI was told (mentions.rs).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<crate::mentions::ThreadRef>,
}

/// An attachment on a saved prompt.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FileRef {
    pub id: String,
    pub name: String,
    pub mime: String,
    /// "image", "text" or "file".
    pub kind: String,
    pub size: u64,
    /// Its file name in the attachments folder.
    pub file: String,
    /// Why it was taken out of the conversation, when it was.
    pub dropped: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Turn {
    pub model: String,
    pub secs: Option<f64>,
    pub tokens: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PermOpt {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// What a chat item is. A coding agent's commands are saved as tool rows with their
/// output (the agent's jobs don't outlive the session).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Message,
    Thought,
    Tool { id: String, tool: String, status: String, detail: String },
    Permission { title: String, command: String, options: Vec<PermOpt>, answered: Option<String>, file: Option<Call>, #[serde(default)] web: bool },
    Plan { entries: Vec<(String, String)> },
    Notice,
    Nudge,
    Step { call: Call, state: String, result: Option<String>, output: String, secs: f64, exit: Option<i32> },
    /// Something another thread's agent did here (crosstalk.rs): `what` is "run",
    /// "input" or "read".
    Remote { thread: String, agent: String, what: String, text: String, state: String, output: String, secs: f64, exit: Option<i32> },
}

fn to_ms(t: Option<SystemTime>) -> u64 {
    t.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn from_ms(ms: u64) -> Option<SystemTime> {
    (ms > 0).then(|| UNIX_EPOCH + Duration::from_millis(ms))
}

fn state_name(s: StepState) -> &'static str {
    match s {
        StepState::Approval => "approval",
        StepState::Working => "working",
        StepState::Done => "done",
        StepState::Failed => "failed",
        StepState::StillRunning => "still_running",
        StepState::Skipped => "skipped",
        StepState::Asked => "asked",
    }
}

fn state_from(s: &str) -> StepState {
    match s {
        "approval" => StepState::Approval,
        "working" => StepState::Working,
        "done" => StepState::Done,
        "failed" => StepState::Failed,
        "still_running" => StepState::StillRunning,
        "asked" => StepState::Asked,
        _ => StepState::Skipped,
    }
}

fn call_out(c: &ai::ToolCall) -> Call {
    Call { id: c.id.clone(), name: c.name.clone(), args: c.args.clone() }
}

fn call_in(c: Call) -> ai::ToolCall {
    ai::ToolCall { id: c.id, name: c.name, args: c.args }
}

fn clip(t: &str) -> String {
    crate::app::clip_middle(t, ITEM_CHARS)
}

/// A coding agent's job as "$ command" and its output, and whether it failed.
fn job_text(acp: Option<&crate::acp::AcpClient>, terminal: &str) -> Option<(String, bool)> {
    let job = acp?.job(terminal).or_else(|| acp?.job(&format!("released-{terminal}")))?;
    let out = job.output.lock().unwrap().clone();
    let exit = job.exit.lock().unwrap().clone();
    let failed = matches!(&exit, Some((c, _)) if *c != Some(0));
    let tail = match exit {
        Some((Some(c), _)) => format!("\n(exit {c})"),
        Some((None, Some(sig))) => format!("\n(ended: {sig})"),
        _ => String::new(),
    };
    Some((format!("$ {}\n{}{tail}", job.command, out.trim_end()), failed))
}

fn item_out(c: &ChatItem, acp: Option<&crate::acp::AcpClient>) -> Item {
    let mut text = c.text.clone();
    let kind = match &c.kind {
        ItemKind::Message => Kind::Message,
        ItemKind::Thought => Kind::Thought,
        ItemKind::Notice => Kind::Notice,
        ItemKind::Nudge => Kind::Nudge,
        ItemKind::Tool { id, tool, status, detail, terminal } => {
            let detail = match terminal.as_deref().and_then(|t| job_text(acp, t)) {
                Some((out, _)) => out,
                None => detail.clone(),
            };
            Kind::Tool { id: id.clone(), tool: tool.clone(), status: status.clone(), detail: clip(&detail) }
        }
        ItemKind::Command { terminal, command } => {
            let (detail, failed) = job_text(acp, terminal).unwrap_or_else(|| (format!("$ {command}"), false));
            if text.trim().is_empty() {
                text = command.clone();
            }
            Kind::Tool { id: terminal.clone(), tool: "execute".into(), status: if failed { "failed" } else { "completed" }.into(), detail: clip(&detail) }
        }
        ItemKind::Permission { title, command, options, answered, file, web, .. } => Kind::Permission {
            title: title.clone(),
            command: command.clone(),
            options: options.iter().map(|o| PermOpt { id: o.id.clone(), name: o.name.clone(), kind: o.kind.clone() }).collect(),
            answered: answered.clone(),
            file: file.as_ref().map(call_out),
            web: *web,
        },
        ItemKind::Plan(p) => Kind::Plan { entries: p.clone() },
        ItemKind::Remote(r) => {
            use crate::crosstalk::{RState, What};
            let what = match r.what {
                What::Run => "run",
                What::Input => "input",
                What::Read => "read",
                What::Copy => "copy",
            };
            let state = match r.state {
                RState::Working => "working",
                RState::Done => "done",
                RState::Failed => "failed",
                RState::StillRunning => "still_running",
                RState::Stopped => "stopped",
            };
            Kind::Remote { thread: r.peer.thread.clone(), agent: r.peer.agent.clone(), what: what.into(), text: r.text.clone(), state: state.into(), output: clip(&r.output), secs: r.secs, exit: r.exit }
        }
        ItemKind::Step(st) => Kind::Step {
            call: call_out(&st.call),
            state: state_name(st.state).into(),
            result: st.result.as_deref().map(clip),
            output: clip(&st.output),
            secs: st.secs,
            exit: st.exit,
        },
    };
    Item {
        user: c.role == Role::User,
        text,
        is_output: c.is_output,
        ran: c.ran.clone(),
        at: to_ms(c.at),
        turn: c.turn.as_ref().map(|t| Turn { model: t.model.clone(), secs: t.secs, tokens: t.tokens }),
        kind,
        via: c.via.as_ref().map(|p| (p.thread.clone(), p.agent.clone())),
        files: c.files.iter().map(|a| FileRef { id: a.id.clone(), name: a.name.clone(), mime: a.mime.clone(), kind: a.kind.word().into(), size: a.size, file: a.file.clone(), dropped: a.dropped.clone() }).collect(),
        refs: c.refs.clone(),
    }
}

/// A saved item back as a chat item. Whatever still waited for the person or was
/// running is closed: the agent that asked is gone.
pub(crate) fn item_in(it: Item) -> ChatItem {
    let kind = match it.kind {
        Kind::Message => ItemKind::Message,
        Kind::Thought => ItemKind::Thought,
        Kind::Notice => ItemKind::Notice,
        Kind::Nudge => ItemKind::Nudge,
        Kind::Tool { id, tool, status, detail } => {
            let status = if status == "completed" || status == "failed" { status } else { "failed".into() };
            ItemKind::Tool { id, tool, status, detail, terminal: None }
        }
        Kind::Permission { title, command, options, answered, file, web } => ItemKind::Permission {
            request: serde_json::Value::Null,
            title,
            command,
            options: options.into_iter().map(|o| crate::acp::PermOption { id: o.id, name: o.name, kind: o.kind }).collect(),
            answered: Some(answered.unwrap_or_else(|| "Not answered".into())),
            file: file.map(call_in),
            web,
        },
        Kind::Remote { thread, agent, what, text, state, output, secs, exit } => {
            use crate::crosstalk::{Peer, RState, Remote, What};
            let what = match what.as_str() {
                "input" => What::Input,
                "read" => What::Read,
                "copy" => What::Copy,
                _ => What::Run,
            };
            let state = match state.as_str() {
                "done" => RState::Done,
                "failed" => RState::Failed,
                "still_running" => RState::StillRunning,
                // Nothing is in progress any more.
                _ => RState::Stopped,
            };
            ItemKind::Remote(Box::new(Remote { op: 0, peer: Peer { sid: 0, thread, agent }, what, text, state, output, exit, secs }))
        }
        // Nothing is in progress any more.
        Kind::Plan { entries } => ItemKind::Plan(entries.into_iter().map(|(t, s)| (t, if s == "in_progress" { "pending".into() } else { s })).collect()),
        Kind::Step { call, state, result, output, secs, exit } => {
            let mut st = Step::new(call_in(call));
            // The answers the model got (App::chat_history) when these were stopped.
            let (state, stopped) = match state_from(&state) {
                StepState::Approval => (StepState::Skipped, Some("Not run: the person stopped the agent instead of approving it.")),
                StepState::Working => (StepState::Skipped, Some("Stopped by the person before this finished.")),
                s => (s, None),
            };
            st.state = state;
            st.result = result.or_else(|| stopped.map(String::from));
            st.output = output;
            st.secs = secs;
            st.exit = exit;
            ItemKind::Step(Box::new(st))
        }
    };
    let mut c = ChatItem::of(kind);
    c.role = if it.user { Role::User } else { Role::Assistant };
    c.text = it.text;
    c.is_output = it.is_output;
    if c.is_message() && c.role == Role::Assistant {
        c.refresh_commands();
        for (i, r) in it.ran.into_iter().enumerate().take(c.ran.len()) {
            c.ran[i] = r;
        }
    }
    c.at = from_ms(it.at).or(c.at);
    c.via = it.via.map(|(thread, agent)| crate::crosstalk::Peer { sid: 0, thread, agent });
    c.turn = it.turn.map(|t| TurnInfo { model: t.model, started: None, secs: t.secs, tokens: t.tokens });
    c.files = it.files.into_iter().map(|f| crate::attach::Attachment::stored(f.id, f.name, f.mime, crate::attach::Kind::from_word(&f.kind), f.size, f.file, f.dropped)).collect();
    c.refs = it.refs;
    c
}

// ---------------------------------------------------------------------
// From and into a session
// ---------------------------------------------------------------------

/// The person's prompt (not a nudge, not output the agent read back).
fn is_prompt(c: &ChatItem) -> bool {
    c.role == Role::User && c.is_message() && !c.is_output
}

/// A text as one line of at most `max` characters, skipping code fences.
pub fn headline(text: &str, max: usize) -> String {
    let joined = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")).collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= max {
        return joined;
    }
    let mut s: String = joined.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// The commands this session ran, newest last (its blocks, else the editor's history).
fn commands(s: &Session) -> Vec<String> {
    let blocks: Vec<String> = s.term.blocks.iter().map(|b| b.command.trim().to_string()).filter(|c| !c.is_empty()).collect();
    if blocks.is_empty() {
        s.term.view.history.clone()
    } else {
        blocks
    }
}

/// Whether the session is worth a thread: it already has one, the person ran
/// something in it, or there is a conversation (more than notices). A paused thread
/// being looked at is never written (nothing in it changes).
pub fn worth_keeping(s: &Session) -> bool {
    let l = &s.thread;
    s.paused.is_none() && !l.off && (l.id.is_some() || l.used || s.chat.iter().any(|c| !matches!(c.kind, ItemKind::Notice | ItemKind::Nudge)))
}

/// The thread's name: the one the person gave it, else its first prompt, else the
/// last commands it ran, else None (the sidebar then shows the host).
pub fn auto_title(s: &Session) -> Option<String> {
    if let Some(t) = &s.thread.title {
        return Some(t.clone());
    }
    if let Some(t) = s.chat.iter().find(|c| is_prompt(c)).map(|c| headline(&c.text, 120)).filter(|t| !t.is_empty()) {
        return Some(t);
    }
    let blocks: Vec<&str> = s.term.blocks.iter().rev().map(|b| b.command.trim()).filter(|c| !c.is_empty()).take(3).collect();
    let recent: Vec<&str> = if blocks.is_empty() { s.term.view.history.iter().rev().take(3).map(String::as_str).collect() } else { blocks };
    (!recent.is_empty()).then(|| headline(&recent.into_iter().rev().collect::<Vec<_>>().join("  ·  "), 120))
}

/// The newest `TERM_LINES` lines of output (at most `TERM_CHARS` characters).
fn terminal_tail(s: &Session) -> String {
    let t = s.term.recent_text(TERM_LINES);
    let t = t.trim_end();
    if t.len() <= TERM_CHARS {
        return t.to_string();
    }
    let mut i = t.len() - TERM_CHARS;
    while !t.is_char_boundary(i) {
        i += 1;
    }
    // Start on a whole line.
    let rest = &t[i..];
    rest.split_once('\n').map(|(_, r)| r).unwrap_or(rest).to_string()
}

fn redact_text(s: &str) -> String {
    let r = crate::credentials::redact(s);
    crate::credentials::redact_known_tokens(&r)
}

fn redact_json_value(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s) => {
            let r = redact_text(s);
            if r != *s {
                *s = r;
            }
        }
        serde_json::Value::Array(arr) => {
            for x in arr {
                redact_json_value(x);
            }
        }
        serde_json::Value::Object(map) => {
            for x in map.values_mut() {
                redact_json_value(x);
            }
        }
        _ => {}
    }
}

fn redact_item(it: &mut Item) {
    it.text = redact_text(&it.text);
    for r in &mut it.refs {
        r.title = redact_text(&r.title);
        r.note = redact_text(&r.note);
    }
    match &mut it.kind {
        Kind::Message | Kind::Thought | Kind::Notice | Kind::Nudge => {}
        Kind::Tool { detail, .. } => {
            *detail = redact_text(detail);
        }
        Kind::Permission { title, command, file, .. } => {
            *title = redact_text(title);
            *command = redact_text(command);
            if let Some(c) = file {
                redact_json_value(&mut c.args);
            }
        }
        Kind::Plan { entries } => {
            for (t, _) in entries {
                *t = redact_text(t);
            }
        }
        Kind::Step { call, result, output, .. } => {
            redact_json_value(&mut call.args);
            if let Some(r) = result {
                *r = redact_text(r);
            }
            *output = redact_text(output);
        }
        Kind::Remote { text, output, .. } => {
            *text = redact_text(text);
            *output = redact_text(output);
        }
    }
}

/// The session as a thread (with fingerprinted secrets and known token prefixes redacted
/// before saving to disk).
pub fn snapshot(s: &Session, id: &str, created: u64) -> Saved {
    let acp = s.acp.as_ref();
    let mut items: Vec<Item> = s.chat.iter().map(|c| item_out(c, acp)).collect();
    for it in &mut items {
        redact_item(it);
    }
    let cmds = commands(s);
    let title = redact_text(&auto_title(s).unwrap_or_else(|| format!("Shell on {}", s.title)));
    let preview = redact_text(
        &s.chat
            .iter()
            .rev()
            .find(|c| c.role == Role::Assistant && c.is_message() && !c.text.trim().is_empty())
            .map(|c| headline(&c.text, 200))
            .or_else(|| cmds.last().map(|c| format!("$ {}", headline(c, 200))))
            .unwrap_or_default(),
    );
    let model = s.chat.iter().rev().find_map(|c| c.turn.as_ref().map(|t| t.model.clone())).unwrap_or_default();
    let history = &s.term.view.history;
    let shell_history: Vec<String> = history[history.len().saturating_sub(SHELL_HISTORY)..].iter().map(|h| redact_text(h)).collect();
    let meta = Meta {
        id: id.to_string(),
        title,
        host_id: s.host_id.clone(),
        host: s.title.clone(),
        local: s.is_local,
        created,
        updated: vault::now_secs(),
        prompts: s.chat.iter().filter(|c| is_prompt(c)).count(),
        preview,
        model,
        named: s.thread.title.is_some(),
        // Saved because it was used: out of the Archive.
        archived: false,
    };
    let body = Body {
        agent_mode: s.agent_mode,
        os_hint: s.os_hint.clone(),
        address: s.address.clone(),
        cwd: s.term.cwd.clone(),
        terminal: redact_text(&terminal_tail(s)),
        shell_history,
        items,
        blocks: s.term.integration || s.thread.blocks,
        classic: s.term.view.classic,
    };
    Saved { meta, body, then: None, files: vec![], refs: vec![] }
}

/// A cheap summary of the conversation that changes whenever something worth saving
/// does (streamed text grows, a step finishes, a question is answered).
fn fingerprint(s: &Session) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.agent_mode.hash(&mut h);
    s.chat.len().hash(&mut h);
    for c in &s.chat {
        c.text.len().hash(&mut h);
        c.ran.hash(&mut h);
        c.turn.as_ref().map(|t| t.secs.is_some()).hash(&mut h);
        std::mem::discriminant(&c.kind).hash(&mut h);
        match &c.kind {
            ItemKind::Step(st) => {
                (st.state as u8).hash(&mut h);
                st.result.as_ref().map(String::len).hash(&mut h);
                st.output.len().hash(&mut h);
                st.exit.hash(&mut h);
            }
            ItemKind::Tool { status, detail, .. } => {
                status.hash(&mut h);
                detail.len().hash(&mut h);
            }
            ItemKind::Permission { answered, .. } => answered.hash(&mut h),
            ItemKind::Plan(p) => p.hash(&mut h),
            ItemKind::Remote(r) => (r.state, r.output.len(), r.exit).hash(&mut h),
            _ => {}
        }
    }
    h.finish()
}

/// A session's link to its thread.
#[derive(Default)]
pub struct Link {
    /// Set once the thread is first written (or when the session resumed one).
    pub id: Option<String>,
    pub created: u64,
    /// The person ran something in this session.
    pub used: bool,
    /// The thread was deleted while its tab was open: not written again.
    pub off: bool,
    /// The name the person gave it (Rename).
    pub title: Option<String>,
    /// It came back from disk with a conversation or output (so a connection that is
    /// still being made shows over the timeline, not instead of it).
    pub restored: bool,
    /// The thread had blocks on: the new shell gets its hooks once its prompt settles
    /// (termview.rs), as for a host set to "always enable".
    pub blocks: bool,
    saved_fp: u64,
    saved_mark: usize,
    dirty_chat: Option<f64>,
    dirty_term: Option<f64>,
}

/// The rows of the old output put back into a thread's terminal (dimmed, under a line
/// saying where they come from; `live`: a new shell follows them).
fn restored_output(text: &str, when: &str, live: bool) -> Vec<u8> {
    let mut out = format!("\x1b[2m── Earlier output · {when} ──\r\n");
    for line in text.lines() {
        // Plain text only: no control characters reach the parser.
        out.extend(line.chars().map(|c| if c.is_control() && c != '\t' { ' ' } else { c }));
        out.push_str("\r\n");
    }
    if live {
        out.push_str("── New session ──");
    }
    out.push_str("\x1b[0m\r\n");
    out.into_bytes()
}

/// The earlier conversation, for a coding agent that starts without it (TermAI was
/// closed, the thread resumed, or the agent restarted). Empty when nothing was said.
pub fn recap(chat: &[ChatItem], max: usize) -> String {
    let body = story(chat, "You", max);
    if body.is_empty() {
        return String::new();
    }
    format!(
        "<context>\nThis conversation started earlier, before you were (re)started, so you don't have its history. \
         What was said and done so far, oldest first (the terminal may have changed since; check before relying on it):\n\n{body}\n</context>\n\n"
    )
}

/// What was said and done in a conversation, oldest first, with the AI called `ai`
/// ("You" for the agent itself, "Its agent" for another thread reading it). Empty when
/// nothing was said.
pub fn story(chat: &[ChatItem], ai: &str, max: usize) -> String {
    if !chat.iter().any(|c| c.is_message() && !c.text.trim().is_empty()) {
        return String::new();
    }
    let mut lines = vec![];
    for c in chat {
        match &c.kind {
            ItemKind::Message if c.text.trim().is_empty() && c.files.is_empty() => {}
            ItemKind::Message => {
                let who = match (&c.via, c.role) {
                    (Some(p), _) => format!("{} (the agent of thread “{}”)", p.agent, p.thread),
                    (None, Role::User) => "Person".to_string(),
                    _ => ai.to_string(),
                };
                lines.push(format!("{who}: {}{}", c.text.trim(), crate::attach::recap_note(&c.files)));
            }
            ItemKind::Step(st) => {
                let how = match (st.state, st.exit) {
                    (_, Some(code)) => format!(" (exit {code})"),
                    (StepState::Skipped, _) => " (not run)".into(),
                    (StepState::Failed, _) => " (failed)".into(),
                    _ => String::new(),
                };
                lines.push(format!("{ai} used {}: `{}`{how}", st.call.name, st.subject()));
            }
            ItemKind::Tool { tool, status, .. } => lines.push(format!("{ai} used a tool ({tool}, {status}): {}", headline(&c.text, 200))),
            ItemKind::Command { command, .. } => lines.push(format!("{ai} ran: `{}`", headline(command, 300))),
            ItemKind::Plan(p) => lines.push(format!("{ai} planned: {}", p.iter().map(|(t, s)| format!("[{s}] {t}")).collect::<Vec<_>>().join("; "))),
            ItemKind::Permission { title, answered, .. } => lines.push(format!("{ai} asked permission: {title} → {}", answered.as_deref().unwrap_or("no answer"))),
            ItemKind::Remote(r) if r.what == crate::crosstalk::What::Copy => {
                lines.push(format!("{} (the agent of thread “{}”) copied a file: {}", r.peer.agent, r.peer.thread, headline(&r.text, 300)));
            }
            ItemKind::Remote(r) if r.what != crate::crosstalk::What::Read => {
                let how = r.exit.map(|c| format!(" (exit {c})")).unwrap_or_default();
                lines.push(format!("{} (the agent of thread “{}”) ran here: `{}`{how}", r.peer.agent, r.peer.thread, headline(&r.text, 300)));
            }
            _ => {}
        }
    }
    crate::app::clip_middle(&lines.join("\n\n"), max)
}

/// The thread as Markdown (History › Copy as Markdown).
pub fn markdown(t: &Saved) -> String {
    let mut out = format!("# {}\n\n_{}_\n\n", t.meta.title, t.meta.host);
    for it in &t.body.items {
        match &it.kind {
            Kind::Message if it.user && !it.is_output => out.push_str(&format!("**You:** {}\n\n", it.text.trim())),
            Kind::Message if !it.text.trim().is_empty() => out.push_str(&format!("{}\n\n", it.text.trim())),
            Kind::Step { call, output, exit, .. } => {
                let step = Step::new(call_in(call.clone()));
                let exit = exit.map(|c| format!(" (exit {c})")).unwrap_or_default();
                out.push_str(&format!("`{}: {}`{exit}\n\n", call.name, step.subject()));
                if !output.trim().is_empty() {
                    out.push_str(&format!("```\n{}\n```\n\n", output.trim_end()));
                }
            }
            Kind::Tool { detail, .. } => {
                out.push_str(&format!("`{}`\n\n", headline(&it.text, 300)));
                if !detail.trim().is_empty() {
                    out.push_str(&format!("```\n{}\n```\n\n", detail.trim_end()));
                }
            }
            Kind::Plan { entries } => {
                for (t, s) in entries {
                    out.push_str(&format!("- [{}] {t}\n", if s == "completed" { "x" } else { " " }));
                }
                out.push('\n');
            }
            _ => {}
        }
    }
    redact_text(&out)
}

// ---------------------------------------------------------------------
// Export transcript
// ---------------------------------------------------------------------

/// What only an open session knows, added to its transcript.
pub struct Live {
    pub status: String,
    /// The AI in use and its settings, one line.
    pub ai: String,
    /// Connection steps (the connection screen's "Show logs").
    pub log: Vec<String>,
    /// The coding agent's last error output.
    pub agent_stderr: String,
    /// Earlier conversations of this tab (before New chat).
    pub earlier: Vec<Item>,
    /// The commands run in the terminal's blocks: (command, exit, ran by the AI, folder, started).
    pub blocks: Vec<(String, Option<i32>, bool, Option<String>, u64)>,
}

impl Live {
    pub fn of(s: &Session, ai: String) -> Self {
        let status = match &s.status {
            crate::app::Status::Connecting(m) => format!("Connecting ({m})"),
            crate::app::Status::Connected => "Connected".into(),
            crate::app::Status::Closed(m) => format!("Closed ({m})"),
            crate::app::Status::Paused => "Paused (saved thread, not connected)".into(),
        };
        let acp = s.acp.as_ref();
        Live {
            status,
            ai,
            log: s.log.clone(),
            agent_stderr: acp.map(|a| a.stderr_tail()).unwrap_or_default(),
            earlier: s.chat_archive.iter().map(|c| item_out(c, acp)).collect(),
            blocks: s.term.blocks.iter().filter(|b| !b.command.trim().is_empty()).map(|b| (b.command.trim().to_string(), b.exit, b.ai, b.cwd.clone(), to_ms(b.wall_start))).collect(),
        }
    }
}

/// "2026-12-19 14:05:09 UTC" (empty when unknown).
pub(crate) fn stamp(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    let secs = ms / 1000;
    let (y, m, d) = crate::sftp::civil((secs / 86400) as i64);
    let t = secs % 86400;
    format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", t / 3600, t % 3600 / 60, t % 60)
}

/// `text` in a code fence longer than any run of backticks inside it.
fn fence(out: &mut String, label: &str, text: &str) {
    let text = text.trim_end();
    if text.trim().is_empty() {
        return;
    }
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let f = "`".repeat((longest + 1).max(3));
    if !label.is_empty() {
        out.push_str(&format!("{label}\n\n"));
    }
    out.push_str(&format!("{f}text\n{text}\n{f}\n\n"));
}

/// One chat item of a transcript: a heading with who and when, then all of it.
fn transcript_item(out: &mut String, it: &Item) {
    let when = stamp(it.at);
    let head = |out: &mut String, what: &str| {
        if when.is_empty() {
            out.push_str(&format!("### {what}\n\n"));
        } else {
            out.push_str(&format!("### {what} · {when}\n\n"));
        }
    };
    let text = it.text.trim();
    match &it.kind {
        Kind::Message if it.user && it.is_output => {
            head(out, "Terminal output sent to the AI");
            fence(out, "", text);
        }
        Kind::Message if it.user => {
            match &it.via {
                Some((thread, agent)) => head(out, &format!("{agent} (the agent of thread “{thread}”)")),
                None => head(out, "You"),
            }
            out.push_str(&format!("{text}\n\n"));
            if let Some(t) = &it.turn {
                let mut parts = vec![];
                if !t.model.is_empty() {
                    parts.push(format!("answered by {}", t.model));
                }
                if let Some(s) = t.secs {
                    parts.push(format!("in {s:.1} s"));
                }
                if let Some(n) = t.tokens {
                    parts.push(format!("{n} tokens"));
                }
                if !parts.is_empty() {
                    out.push_str(&format!("_Turn: {}_\n\n", parts.join(", ")));
                }
            }
        }
        Kind::Message => {
            head(out, "AI");
            out.push_str(&format!("{text}\n\n"));
        }
        Kind::Thought => {
            head(out, "AI thinking");
            for l in text.lines() {
                out.push_str(&format!("> {l}\n"));
            }
            out.push('\n');
        }
        Kind::Notice => {
            head(out, "Notice");
            out.push_str(&format!("{text}\n\n"));
        }
        Kind::Nudge => {
            head(out, "Note from TermAI to the AI (not shown in the app)");
            out.push_str(&format!("{text}\n\n"));
        }
        Kind::Step { call, state, result, output, secs, exit } => {
            head(out, &format!("Tool call `{}` · {state}", call.name));
            if !text.is_empty() {
                out.push_str(&format!("{text}\n\n"));
            }
            fence(out, "Arguments:", &serde_json::to_string_pretty(&call.args).unwrap_or_default());
            let mut facts = vec![];
            if let Some(c) = exit {
                facts.push(format!("exit {c}"));
            }
            if *secs > 0.0 {
                facts.push(format!("{secs:.1} s"));
            }
            if !facts.is_empty() {
                out.push_str(&format!("_{}_\n\n", facts.join(" · ")));
            }
            fence(out, "Output:", output);
            if let Some(r) = result {
                fence(out, "Result sent to the AI:", r);
            }
        }
        Kind::Tool { tool, status, detail, .. } => {
            head(out, &format!("Agent tool `{tool}` · {status}"));
            if !text.is_empty() {
                out.push_str(&format!("{text}\n\n"));
            }
            fence(out, "", detail);
        }
        Kind::Permission { title, command, options, answered, file, .. } => {
            head(out, "Permission asked");
            out.push_str(&format!("{title}\n\n"));
            fence(out, "", command);
            if let Some(c) = file {
                fence(out, &format!("`{}` arguments:", c.name), &serde_json::to_string_pretty(&c.args).unwrap_or_default());
            }
            if !options.is_empty() {
                out.push_str(&format!("Options: {}\n\n", options.iter().map(|o| format!("{} ({})", o.name, o.kind)).collect::<Vec<_>>().join(" · ")));
            }
            out.push_str(&format!("Answer: {}\n\n", answered.as_deref().unwrap_or("none")));
        }
        Kind::Plan { entries } => {
            head(out, "Plan");
            for (t, s) in entries {
                out.push_str(&format!("- [{s}] {t}\n"));
            }
            out.push('\n');
        }
        Kind::Remote { thread, agent, what, text: r, state, output, secs, exit } => {
            head(out, &format!("{agent} (the agent of thread “{thread}”): {what} · {state}"));
            fence(out, "", r);
            let mut facts = vec![];
            if let Some(c) = exit {
                facts.push(format!("exit {c}"));
            }
            if *secs > 0.0 {
                facts.push(format!("{secs:.1} s"));
            }
            if !facts.is_empty() {
                out.push_str(&format!("_{}_\n\n", facts.join(" · ")));
            }
            fence(out, "Output:", output);
        }
    }
}

/// The thread as a full Markdown transcript for troubleshooting (Export transcript):
/// the session's details, every chat item with its time (tool calls with their
/// arguments, output and what went back to the AI; notices and errors; permissions),
/// the commands run and the terminal's output. `live`: what the open session adds.
/// Values entered in credential cards are masked.
pub fn transcript(t: &Saved, live: Option<&Live>) -> String {
    let (m, b) = (&t.meta, &t.body);
    let mut out = format!("# TermAI transcript: {}\n\n", m.title);
    let mut row = |k: &str, v: &str| {
        if !v.trim().is_empty() {
            out.push_str(&format!("- **{k}:** {}\n", v.trim()));
        }
    };
    row("Exported", &stamp(vault::now_secs() * 1000));
    row("TermAI", &format!("{} on {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    row("Session", &if m.local { format!("{} (local shell)", m.host) } else { format!("{} (SSH {})", m.host, b.address) });
    if let Some(l) = live {
        row("Status", &l.status);
    }
    row("Remote OS", &b.os_hint);
    row("Folder", b.cwd.as_deref().unwrap_or(""));
    row("Mode", if b.agent_mode { "Agent" } else { "Chat" });
    match live {
        Some(l) => row("AI", &l.ai),
        None => row("Model (last answer)", &m.model),
    }
    row("Shell integration (blocks)", if b.blocks { "on" } else { "off" });
    row("Thread", &m.id);
    row("Started", &stamp(m.created * 1000));
    row("Last saved", &stamp(m.updated * 1000));
    out.push('\n');
    if let Some(l) = live {
        if !l.log.is_empty() {
            out.push_str("## Connection log\n\n");
            fence(&mut out, "", &l.log.join("\n"));
        }
        if !l.earlier.is_empty() {
            out.push_str("## Earlier conversations in this tab\n\n");
            for it in &l.earlier {
                transcript_item(&mut out, it);
            }
        }
    }
    out.push_str("## Conversation\n\n");
    if b.items.is_empty() {
        out.push_str("_No conversation._\n\n");
    }
    for it in &b.items {
        transcript_item(&mut out, it);
    }
    if let Some(l) = live.filter(|l| !l.agent_stderr.trim().is_empty()) {
        out.push_str("## Coding agent error output (last lines)\n\n");
        fence(&mut out, "", &l.agent_stderr);
    }
    match live.filter(|l| !l.blocks.is_empty()) {
        Some(l) => {
            out.push_str("## Commands run in the terminal\n\n");
            for (cmd, exit, by_ai, cwd, at) in &l.blocks {
                let mut facts = vec![exit.map_or("no exit code".to_string(), |c| format!("exit {c}"))];
                if *by_ai {
                    facts.push("run by the AI".into());
                }
                if let Some(c) = cwd {
                    facts.push(format!("in {c}"));
                }
                let at = stamp(*at);
                if !at.is_empty() {
                    facts.push(at);
                }
                out.push_str(&format!("- `{}` ({})\n", cmd.replace('`', "'"), facts.join(", ")));
            }
            out.push('\n');
        }
        None if !b.shell_history.is_empty() => {
            out.push_str("## Commands typed in the terminal\n\n");
            for c in &b.shell_history {
                out.push_str(&format!("- `{}`\n", c.replace('`', "'")));
            }
            out.push('\n');
        }
        None => {}
    }
    if !b.terminal.trim().is_empty() {
        out.push_str(&format!("## Terminal output (last {TERM_LINES} lines at most)\n\n"));
        fence(&mut out, "", &b.terminal);
    }
    redact_text(&out)
}

/// A file name for a transcript: "termai-transcript-web-01-20261219-140509.md".
fn transcript_file_name(host: &str) -> String {
    let mut slug: String = host.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let secs = vault::now_secs();
    let (y, m, d) = crate::sftp::civil((secs / 86400) as i64);
    let t = secs % 86400;
    let when = format!("{y}{m:02}{d:02}-{:02}{:02}{:02}", t / 3600, t % 3600 / 60, t % 60);
    if slug.is_empty() {
        format!("termai-transcript-{when}.md")
    } else {
        format!("termai-transcript-{slug}-{when}.md")
    }
}

// ---------------------------------------------------------------------
// Dedicated background disk writer (with coalescing)
// ---------------------------------------------------------------------

enum DiskOp {
    Write { path: PathBuf, bytes: Vec<u8>, err_prefix: &'static str },
    Remove { path: PathBuf, err_prefix: Option<&'static str> },
    Flush(std::sync::mpsc::Sender<()>),
}

enum PendingDiskOp {
    Write { bytes: Vec<u8>, err_prefix: &'static str },
    Remove { err_prefix: Option<&'static str> },
}

struct DiskWriter {
    tx: std::sync::mpsc::Sender<DiskOp>,
    last_error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

static DISK_WRITER: std::sync::OnceLock<DiskWriter> = std::sync::OnceLock::new();

fn disk_writer() -> &'static DiskWriter {
    DISK_WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<DiskOp>();
        let last_error = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
        let err_slot = last_error.clone();
        std::thread::Builder::new()
            .name("termai-threads-writer".into())
            .spawn(move || writer_loop(rx, err_slot))
            .expect("spawn termai-threads-writer");
        DiskWriter { tx, last_error }
    })
}

fn writer_loop(rx: std::sync::mpsc::Receiver<DiskOp>, err_slot: std::sync::Arc<std::sync::Mutex<Option<String>>>) {
    let mut pending: Vec<(PathBuf, PendingDiskOp)> = Vec::new();
    let flush_pending = |pending: &mut Vec<(PathBuf, PendingDiskOp)>| {
        for (path, op) in pending.drain(..) {
            let res = match op {
                PendingDiskOp::Write { bytes, err_prefix } => crate::vault::write_private(&path, &bytes).map_err(|e| format!("{err_prefix}: {e}")),
                PendingDiskOp::Remove { err_prefix } => match std::fs::remove_file(&path) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => match err_prefix {
                        Some(p) => Err(format!("{p}: {e}")),
                        None => Ok(()),
                    },
                },
            };
            if let Err(msg) = res {
                *err_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg);
            }
        }
    };
    let push_coalesced = |pending: &mut Vec<(PathBuf, PendingDiskOp)>, path: PathBuf, op: PendingDiskOp| {
        if let Some(pos) = pending.iter().position(|(p, _)| *p == path) {
            pending.remove(pos);
        }
        pending.push((path, op));
    };
    while let Ok(first) = rx.recv() {
        let mut batch = vec![first];
        while let Ok(more) = rx.try_recv() {
            batch.push(more);
        }
        for op in batch {
            match op {
                DiskOp::Write { path, bytes, err_prefix } => {
                    push_coalesced(&mut pending, path, PendingDiskOp::Write { bytes, err_prefix });
                }
                DiskOp::Remove { path, err_prefix } => {
                    push_coalesced(&mut pending, path, PendingDiskOp::Remove { err_prefix });
                }
                DiskOp::Flush(ack) => {
                    flush_pending(&mut pending);
                    let _ = ack.send(());
                }
            }
        }
        flush_pending(&mut pending);
    }
}

fn enqueue_write(path: PathBuf, bytes: Vec<u8>, err_prefix: &'static str) {
    let _ = disk_writer().tx.send(DiskOp::Write { path, bytes, err_prefix });
}

fn enqueue_remove(path: PathBuf, err_prefix: Option<&'static str>) {
    let _ = disk_writer().tx.send(DiskOp::Remove { path, err_prefix });
}

fn take_writer_error() -> Option<String> {
    DISK_WRITER.get()?.last_error.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Blocks until all queued thread, index and draft disk writes have finished.
/// Call from `App::on_exit()` so shutdown never loses a pending write.
pub fn flush_disk_writes() {
    let Some(w) = DISK_WRITER.get() else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    if w.tx.send(DiskOp::Flush(tx)).is_ok() {
        let _ = rx.recv();
    }
}

// ---------------------------------------------------------------------
// The store
// ---------------------------------------------------------------------

/// The saved threads (their list in memory, each body on disk).
#[derive(Clone)]
pub struct Store {
    /// None: nothing is read or written (demos, screenshots, --agent-test).
    dir: Option<PathBuf>,
    /// Newest first.
    pub list: Vec<Meta>,
    error: Option<String>,
    /// Unsent drafts by thread id ([`NEW_DRAFT`]: the New thread screen).
    drafts: std::collections::HashMap<String, Drafted>,
    /// App time the drafts first changed since they were last written.
    drafts_dirty: Option<f64>,
}

/// Thread ids are UUIDs: anything else in the index is not used as a file name.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Store {
    pub fn off() -> Self {
        Self { dir: None, list: vec![], error: None, drafts: Default::default(), drafts_dirty: None }
    }

    pub fn open() -> Self {
        let dir = vault::Vault::path().parent().map(|p| p.join("threads")).unwrap_or_else(|| PathBuf::from("termai-threads"));
        Self::open_at(dir)
    }

    pub(crate) fn open_at(dir: PathBuf) -> Self {
        flush_disk_writes();
        let list = match std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice::<Vec<Meta>>(&b).ok()) {
            Some(l) => l,
            None => Self::scan(&dir),
        };
        let drafts = std::fs::read(dir.join("drafts.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut s = Self { dir: Some(dir), list, error: None, drafts, drafts_dirty: None };
        s.list.retain(|m| valid_id(&m.id));
        s.list.sort_by_key(|m| std::cmp::Reverse(m.updated));
        // Drafts of threads that are gone go with them.
        let known: std::collections::HashSet<&str> = s.list.iter().map(|m| m.id.as_str()).collect();
        let before = s.drafts.len();
        s.drafts.retain(|k, d| (k == NEW_DRAFT || known.contains(k.as_str())) && !d.is_empty());
        if s.drafts.len() != before {
            s.write_drafts();
        }
        s
    }

    /// What was typed and not sent in this thread (or [`NEW_DRAFT`]).
    pub fn draft(&self, key: &str) -> Option<&Drafted> {
        self.drafts.get(key)
    }

    /// Keeps what is typed in a thread now; written to disk soon after (`now`: app time).
    pub fn set_draft(&mut self, key: &str, chat: &str, shell: &str, now: f64) {
        let empty = chat.trim().is_empty() && shell.trim().is_empty();
        let same = match self.drafts.get(key) {
            Some(d) => d.chat == chat && d.shell == shell,
            None => empty,
        };
        if same {
            return;
        }
        if empty {
            self.drafts.remove(key);
        } else {
            self.drafts.insert(key.to_string(), Drafted { chat: chat.to_string(), shell: shell.to_string() });
        }
        self.drafts_dirty.get_or_insert(now);
    }

    /// Seconds until the drafts are due to be written (None: nothing to write).
    fn drafts_due_in(&self, now: f64) -> Option<f64> {
        self.drafts_dirty.map(|t| t + DRAFT_DELAY - now)
    }

    /// Queues the drafts write on the background writer (those that look like secrets stay
    /// in memory only).
    pub fn write_drafts(&mut self) {
        self.drafts_dirty = None;
        let Some(dir) = self.dir.clone() else { return };
        let keep: std::collections::BTreeMap<&String, Drafted> = self
            .drafts
            .iter()
            .filter(|(_, d)| !d.is_empty() && !d.secret())
            .map(|(k, d)| (k, Drafted { chat: crate::app::clip_middle(&d.chat, DRAFT_CHARS), shell: crate::app::clip_middle(&d.shell, DRAFT_CHARS) }))
            .collect();
        let path = dir.join("drafts.json");
        if keep.is_empty() {
            enqueue_remove(path, Some("Could not save what you typed"));
        } else {
            match serde_json::to_vec(&keep) {
                Ok(b) => enqueue_write(path, b, "Could not save what you typed"),
                Err(e) => self.error = Some(format!("Could not save what you typed: {e}")),
            }
        }
    }

    /// The list rebuilt from the thread files (no index yet, or it was damaged).
    fn scan(dir: &std::path::Path) -> Vec<Meta> {
        let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
        rd.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json") && e.file_name() != "index.json" && e.file_name() != "drafts.json")
            .filter_map(|e| std::fs::read(e.path()).ok())
            .filter_map(|b| serde_json::from_slice::<Saved>(&b).ok())
            .map(|t| t.meta)
            .collect()
    }

    pub fn enabled(&self) -> bool {
        self.dir.is_some()
    }

    pub fn get(&self, id: &str) -> Option<&Meta> {
        self.list.iter().find(|m| m.id == id)
    }

    /// The last error since it was last asked for (shown once as a toast).
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take().or_else(take_writer_error)
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        let dir = self.dir.as_ref()?;
        valid_id(id).then(|| dir.join(format!("{id}.json")))
    }

    fn write_index(&mut self) {
        let Some(dir) = self.dir.clone() else { return };
        match serde_json::to_vec(&self.list) {
            Ok(b) => enqueue_write(dir.join("index.json"), b, "Could not save the thread list"),
            Err(e) => self.error = Some(format!("Could not save the thread list: {e}")),
        }
    }

    pub fn save(&mut self, meta: Meta, body: &Body) {
        let Some(path) = self.file(&meta.id) else { return };
        let bytes = match serde_json::to_vec(&SavedRef { meta: &meta, body }) {
            Ok(b) => b,
            Err(e) => {
                self.error = Some(format!("Could not save the thread: {e}"));
                return;
            }
        };
        enqueue_write(path, bytes, "Could not save the thread");
        self.list.retain(|m| m.id != meta.id);
        self.list.insert(0, meta);
        self.list.sort_by_key(|m| std::cmp::Reverse(m.updated));
        while self.list.len() > MAX_THREADS {
            if let Some(old) = self.list.pop() {
                if let Some(p) = self.file(&old.id) {
                    enqueue_remove(p, None);
                }
            }
        }
        self.write_index();
    }

    pub fn load(&self, id: &str) -> Option<Saved> {
        let path = self.file(id)?;
        flush_disk_writes();
        let b = std::fs::read(path).ok()?;
        let mut t: Saved = serde_json::from_slice(&b).ok()?;
        // The list has the newest title and times.
        if let Some(m) = self.get(id) {
            t.meta = m.clone();
        }
        Some(t)
    }

    /// Renames a thread on disk (its list entry; `load` takes the title from there).
    pub fn rename(&mut self, id: &str, title: &str) {
        let Some(m) = self.list.iter_mut().find(|m| m.id == id) else { return };
        m.title = title.to_string();
        m.named = true;
        self.write_index();
    }

    /// Archives (or brings back) these threads.
    pub fn set_archived(&mut self, ids: &[String], on: bool) {
        for m in self.list.iter_mut().filter(|m| ids.contains(&m.id)) {
            m.archived = on;
        }
        self.write_index();
    }

    /// The stored attachments of a thread on disk go with it.
    fn remove_attachments(path: &std::path::Path) {
        let Some(t) = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) else { return };
        crate::attach::remove_files(t.body.items.iter().flat_map(|i| i.files.iter().map(|f| f.file.as_str())));
    }

    pub fn delete(&mut self, ids: &[String]) {
        flush_disk_writes();
        for id in ids {
            if let Some(p) = self.file(id) {
                Self::remove_attachments(&p);
                enqueue_remove(p, None);
            }
        }
        self.list.retain(|m| !ids.contains(&m.id));
        self.write_index();
        if ids.iter().any(|id| self.drafts.remove(id).is_some()) {
            self.write_drafts();
        }
    }

    pub fn clear(&mut self) {
        flush_disk_writes();
        for id in self.list.iter().map(|m| m.id.clone()).collect::<Vec<_>>() {
            if let Some(p) = self.file(&id) {
                Self::remove_attachments(&p);
                enqueue_remove(p, None);
            }
        }
        self.list.clear();
        self.write_index();
        self.drafts.retain(|k, _| k == NEW_DRAFT);
        self.write_drafts();
    }
}

// ---------------------------------------------------------------------
// The app
// ---------------------------------------------------------------------

impl App {
    /// Writes threads whose conversation (soon) or terminal (now and then) changed.
    /// Runs every frame; asks for a frame when a write is due.
    pub(crate) fn threads_tick(&mut self, ctx: &egui::Context) {
        if !self.threads.enabled() {
            return;
        }
        let now = ctx.input(|i| i.time);
        self.sync_drafts(now);
        match self.threads.drafts_due_in(now) {
            Some(t) if t <= 0.0 => self.threads.write_drafts(),
            Some(t) => ctx.request_repaint_after(Duration::from_secs_f64(t.max(0.05))),
            None => {}
        }
        let mut due = vec![];
        let mut wake = f64::INFINITY;
        for s in &mut self.sessions {
            if !worth_keeping(s) {
                continue;
            }
            let fp = fingerprint(s);
            let mark = s.term.mark();
            let l = &mut s.thread;
            if fp != l.saved_fp {
                l.dirty_chat.get_or_insert(now);
            }
            if mark != l.saved_mark {
                l.dirty_term.get_or_insert(now);
            }
            let at = l.dirty_chat.map(|t| t + CHAT_DELAY).unwrap_or(f64::INFINITY).min(l.dirty_term.map(|t| t + TERM_DELAY).unwrap_or(f64::INFINITY));
            if at <= now {
                due.push(s.id);
            } else {
                wake = wake.min(at - now);
            }
        }
        for sid in due {
            self.save_thread(sid);
        }
        if wake.is_finite() {
            ctx.request_repaint_after(Duration::from_secs_f64(wake.max(0.05)));
        }
        if let Some(e) = self.threads.take_error() {
            self.toast_error(ctx, e);
        }
    }

    /// Writes the session's thread now (when it is worth keeping).
    pub(crate) fn save_thread(&mut self, sid: u64) {
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) else { return };
        if !self.threads.enabled() || !worth_keeping(s) {
            return;
        }
        let id = s.thread.id.get_or_insert_with(|| uuid::Uuid::new_v4().to_string()).clone();
        if s.thread.created == 0 {
            s.thread.created = vault::now_secs();
        }
        let t = snapshot(s, &id, s.thread.created);
        s.thread.saved_fp = fingerprint(s);
        s.thread.saved_mark = s.term.mark();
        s.thread.dirty_chat = None;
        s.thread.dirty_term = None;
        self.threads.save(t.meta, &t.body);
    }

    /// Writes the thread if anything changed since it was last written (a tab closing,
    /// TermAI quitting, a new chat).
    pub(crate) fn save_thread_if_changed(&mut self, sid: u64) {
        let changed = self.sessions.iter().find(|s| s.id == sid).is_some_and(|s| {
            worth_keeping(s) && (s.thread.id.is_none() || fingerprint(s) != s.thread.saved_fp || s.term.mark() != s.thread.saved_mark)
        });
        if changed {
            self.save_thread(sid);
        }
    }

    /// New chat (/clear, /new, the New chat button): the conversation so far stays in
    /// the timeline and in its thread; what follows is a new thread.
    pub fn new_chat(&mut self, sid: u64) {
        self.stop_agent(sid);
        self.save_thread_if_changed(sid);
        if let Some(s) = self.session_mut(sid) {
            crate::ai_timeline::archive_chat(s);
            s.chat_queue.clear();
            s.chat_queue_paused = false;
            s.acp = None;
            s.acp_prompted = false;
            s.last_usage = None;
            s.acp_usage = None;
            s.thread = Link::default();
        }
    }

    /// The live session (connected, connecting or dropped, not paused) of this thread.
    pub fn thread_session(&self, id: &str) -> Option<u64> {
        self.sessions.iter().find(|s| s.paused.is_none() && s.thread.id.as_deref() == Some(id)).map(|s| s.id)
    }

    /// The session showing this thread, live or paused.
    pub fn shown_session(&self, id: &str) -> Option<u64> {
        self.sessions.iter().find(|s| s.thread.id.as_deref() == Some(id)).map(|s| s.id)
    }

    /// History › Resume: shows the thread when it is live, else reconnects it.
    pub fn resume_thread(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(sid) = self.thread_session(id) {
            self.active = crate::app::Active::Session(sid);
            return;
        }
        if let Some(sid) = self.shown_session(id) {
            self.wake_thread(sid, None, None, ctx);
            return;
        }
        match self.threads.load(id) {
            Some(t) => self.open_thread(t, ctx),
            None => self.toast_error(ctx, "Could not read this thread from disk."),
        }
    }

    /// Opens a thread from the sidebar: its live session, or the saved thread paused
    /// (read from disk, no connection until the person carries on).
    pub fn show_thread(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(sid) = self.shown_session(id) {
            self.active = crate::app::Active::Session(sid);
            return;
        }
        let Some(t) = self.threads.load(id) else {
            self.toast_error(ctx, "Could not read this thread from disk.");
            return;
        };
        let sid = self.new_id();
        let mut s = Session::new(sid, t.meta.host.clone(), t.meta.host_id.clone(), t.body.os_hint.clone(), t.meta.local, crate::app::dead_handle(), self.vault.settings.scrollback);
        s.status = crate::app::Status::Paused;
        s.address = t.body.address.clone();
        self.sessions.push(s);
        self.active = crate::app::Active::Session(sid);
        self.restore_thread(sid, t, false, ctx);
    }

    /// Carries on a paused thread: a new connection (or local shell) with the thread
    /// in it, then `then` once it is connected. `to`: the host to connect to instead
    /// of the thread's own (Reconnect ▾).
    pub fn wake_thread(&mut self, sid: u64, then: Option<Queued>, to: Option<crate::vault::Host>, ctx: &egui::Context) {
        let Some(pos) = self.sessions.iter().position(|s| s.id == sid && s.paused.is_some()) else { return };
        let s = &self.sessions[pos];
        if to.is_none() && !s.is_local && !s.host_id.as_ref().is_some_and(|h| self.vault.hosts.iter().any(|x| &x.id == h)) {
            let host = s.title.clone();
            self.toast_error(ctx, format!("{host} isn't in your vault any more, so this thread can't reconnect. Its conversation can still be copied from History."));
            return;
        }
        let s = self.sessions.remove(pos);
        let Some(mut t) = s.paused else { return };
        t.files = s.chat_attach;
        t.refs = s.chat_refs;
        // What changed while it was paused: the mode, its name.
        t.body.agent_mode = s.agent_mode;
        if let Some(name) = s.thread.title {
            t.meta.title = name;
            t.meta.named = true;
        }
        t.then = then;
        match to {
            Some(h) => self.connect_host_with(h, Some(t), ctx),
            None => self.open_thread(*t, ctx),
        }
    }

    /// Keeps what is typed in every thread's inputs (and on the New thread screen), so
    /// it is still there when the thread is shown again, reopened or TermAI restarts.
    pub(crate) fn sync_drafts(&mut self, now: f64) {
        for s in &self.sessions {
            if let Some(id) = s.thread.id.as_deref().filter(|_| !s.thread.off) {
                self.threads.set_draft(id, &s.chat_input, &s.term.view.input, now);
            }
        }
        self.threads.set_draft(NEW_DRAFT, &self.draft.text, "", now);
    }

    /// A tab closing: what it had typed is kept with its thread right away.
    pub(crate) fn keep_session_draft(&mut self, sid: u64) {
        let Some(s) = self.sessions.iter().find(|s| s.id == sid) else { return };
        if let Some(id) = s.thread.id.as_deref().filter(|_| !s.thread.off) {
            self.threads.set_draft(id, &s.chat_input, &s.term.view.input, 0.0);
            self.threads.write_drafts();
        }
    }

    /// TermAI quitting: every draft written now and all queued background writes flushed.
    pub(crate) fn flush_drafts(&mut self) {
        if self.threads.enabled() {
            self.sync_drafts(0.0);
            self.threads.write_drafts();
        }
        flush_disk_writes();
    }

    /// The New thread screen's text as it was left (also before a restart).
    pub(crate) fn restore_new_draft(&mut self) {
        if self.draft.text.is_empty() {
            if let Some(d) = self.threads.draft(NEW_DRAFT) {
                self.draft.text = d.chat.clone();
            }
        }
    }

    /// Paused threads nobody is looking at any more are dropped (they are on disk;
    /// what was typed in them was kept by sync_drafts, which runs just before).
    pub(crate) fn drop_hidden_paused(&mut self) {
        let active = self.active;
        self.sessions.retain(|s| s.paused.is_none() || active == crate::app::Active::Session(s.id));
    }

    /// Sends what waited for the connection (the first message of a new thread, or what
    /// was typed in a paused one) once the session is connected.
    /// On an SSH host it first waits for the blocks to come on (at most 12 s), so the
    /// AI's first command is already a block and the view doesn't change under it.
    pub(crate) fn dispatch_queued(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let hosts = &self.vault.hosts;
        let ready: Vec<(u64, Queued)> = self
            .sessions
            .iter_mut()
            .filter(|s| s.status == crate::app::Status::Connected && s.queued.is_some())
            .filter_map(|s| {
                let host_blocks = s.host_id.as_ref().and_then(|h| hosts.iter().find(|x| &x.id == h)).and_then(|h| h.blocks);
                if crate::termview::blocks_pending(s, host_blocks) {
                    let since = *s.term.view.queued_since.get_or_insert(now);
                    if now - since <= 12.0 {
                        ctx.request_repaint_after(std::time::Duration::from_millis(250));
                        return None;
                    }
                }
                s.queued.take().map(|q| (s.id, q))
            })
            .collect();
        for (sid, q) in ready {
            match q {
                Queued::Prompt(text) => {
                    if let Some(s) = self.session_mut(sid) {
                        crate::ai_bar::open_conversation(s);
                    }
                    self.send_chat(sid, text, ctx);
                }
                Queued::From(peer, text) => self.send_chat_via(sid, text, Some(peer), ctx),
                Queued::Command(cmd) => self.run_command(sid, &cmd),
            }
        }
    }

    /// Rename in the sidebar: a live thread's name (written with the thread), or a
    /// saved one's on disk.
    pub fn rename_thread(&mut self, key: Key, title: &str) {
        let title = title.trim();
        if title.is_empty() {
            return;
        }
        match key {
            Key::Live(sid) => {
                if let Some(s) = self.session_mut(sid) {
                    s.thread.title = Some(title.to_string());
                    if let Some(id) = s.thread.id.clone().filter(|_| s.paused.is_some()) {
                        self.threads.rename(&id, title);
                        return;
                    }
                }
                self.save_thread(sid);
            }
            Key::Saved(id) => {
                self.threads.rename(&id, title);
                for s in &mut self.sessions {
                    if s.thread.id.as_deref() == Some(id.as_str()) {
                        s.thread.title = Some(title.to_string());
                    }
                }
            }
        }
    }

    /// The New thread screen's Start: a local shell (or a connection to the chosen
    /// host) with the first message sent once it is ready.
    pub fn start_thread(&mut self, ctx: &egui::Context) {
        let default_agent = self.vault.settings.ai.default_agent_mode;
        let mode = self.draft.mode(default_agent);
        // The threads the first message @-mentions (not for a shell command).
        let refs = if mode == DraftMode::Shell { vec![] } else { self.mention_refs(None, &self.draft.text, &self.draft.mentions) };
        let d = &mut self.draft;
        d.mentions.clear();
        let text = std::mem::take(&mut d.text).trim().to_string();
        // Attachments go to the AI; a shell command has none.
        let files = if mode == DraftMode::Shell { vec![] } else { std::mem::take(&mut d.files) };
        let then = match mode {
            _ if text.is_empty() && files.is_empty() => None,
            DraftMode::Shell => Some(Queued::Command(text)),
            _ => Some(Queued::Prompt(text)),
        };
        // The AI input of a plain shell starts in the default mode.
        let agent = if mode == DraftMode::Shell { default_agent } else { mode == DraftMode::Agent };
        let host = d.host.as_ref().and_then(|h| self.vault.hosts.iter().find(|x| &x.id == h)).cloned();
        match host {
            None => {
                let sid = self.open_local(ctx);
                if let Some(s) = self.session_mut(sid) {
                    s.agent_mode = agent;
                    s.queued = then;
                    s.chat_attach = files;
                    s.chat_refs = refs;
                }
            }
            Some(h) => {
                let meta = Meta { id: uuid::Uuid::new_v4().to_string(), host_id: Some(h.id.clone()), host: h.title(), created: vault::now_secs(), ..Default::default() };
                let t = Saved { meta, body: Body { agent_mode: agent, os_hint: h.os_hint.clone(), ..Default::default() }, then, files, refs };
                self.connect_host_with(h, Some(Box::new(t)), ctx);
            }
        }
    }

    /// Opens a session for a thread: a local shell, or a connection to its host.
    pub(crate) fn open_thread(&mut self, t: Saved, ctx: &egui::Context) {
        if t.meta.local {
            let sid = self.open_local(ctx);
            self.restore_thread(sid, t, true, ctx);
            return;
        }
        let host = t.meta.host_id.as_ref().and_then(|h| self.vault.hosts.iter().find(|x| &x.id == h)).cloned();
        match host {
            Some(h) => self.connect_host_with(h, Some(Box::new(t)), ctx),
            None => self.toast_error(ctx, format!("{} isn't in your vault any more, so this thread can't reconnect. Its conversation can still be copied from History.", t.meta.host)),
        }
    }

    /// Puts a thread into a session: the old output, the pinned editor's history and
    /// the conversation. `live`: a new shell follows and the AI carries on (told the
    /// shell is new); else the session only shows the thread, paused.
    pub(crate) fn restore_thread(&mut self, sid: u64, t: Saved, live: bool, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let keep = (!live).then(|| Box::new(t.clone()));
        // What was typed in it and not sent, unless that is what is being sent now.
        let drafted = self.threads.draft(&t.meta.id).cloned().unwrap_or_default();
        let sending_chat = matches!(t.then, Some(Queued::Prompt(_) | Queued::From(..)));
        let sending_shell = matches!(t.then, Some(Queued::Command(_)));
        let Some(s) = self.session_mut(sid) else { return };
        if s.chat_input.is_empty() && !sending_chat {
            s.chat_input = drafted.chat;
        }
        if s.term.view.input.is_empty() && !sending_shell {
            s.term.view.input = drafted.shell;
        }
        let when = crate::pages::ago(vault::now_secs().saturating_sub(t.meta.updated));
        let Saved { meta, body, then, files, refs } = t;
        // A new thread (nothing in it yet) gets its id once it is used, like any session.
        let restored = !body.terminal.trim().is_empty() || !body.items.is_empty();
        s.thread = Link {
            id: (restored || !live).then(|| meta.id.clone()),
            created: meta.created,
            used: restored,
            restored,
            title: meta.named.then(|| meta.title.clone()),
            blocks: body.blocks,
            ..Default::default()
        };
        s.agent_mode = body.agent_mode;
        s.queued = then;
        s.chat_attach = files;
        s.chat_refs = refs;
        s.paused = keep;
        s.term.view.classic = body.classic;
        if !live {
            // The AI input is what carries a paused thread on.
            s.term.view.ai_mode = true;
            s.pane.active = crate::focus::Pane::Ai;
        }
        if !body.terminal.trim().is_empty() {
            s.term.feed(&restored_output(&body.terminal, &when, live), now);
        }
        if !live {
            // No shell behind it: no cursor either.
            s.term.feed(b"\x1b[?25l", now);
        }
        if s.term.view.history.is_empty() {
            s.term.view.history = body.shell_history;
        }
        let mut chat: Vec<ChatItem> = body.items.into_iter().map(item_in).collect();
        if live && chat.iter().any(|c| c.is_message()) {
            chat.push(ChatItem::notice(format!(
                "Resumed this thread (last active {when}). The AI has the whole conversation; the shell is a new one, so its folder, variables and running programs start fresh."
            )));
            let place = if s.is_local { "on this computer".to_string() } else { format!("on {}", s.title) };
            let mut n = ChatItem::of(ItemKind::Nudge);
            n.role = Role::User;
            n.text = format!(
                "[TermAI] The person closed this session and has now resumed the conversation in a new terminal session {place}. Anything that was running then has stopped, \
                 and the shell's state (current folder, environment, background jobs) starts fresh. Check the current state before relying on earlier output. Wait for their next message."
            );
            chat.push(n);
        }
        chat.append(&mut s.chat);
        s.chat = chat;
    }

    /// Deletes threads (an open session of one is not written again; a paused one goes
    /// away).
    pub fn delete_threads(&mut self, ids: &[String]) {
        let hit = |s: &Session| s.thread.id.as_ref().is_some_and(|id| ids.contains(id));
        self.sessions.retain(|s| s.paused.is_none() || !hit(s));
        for s in &mut self.sessions {
            if hit(s) {
                s.thread.off = true;
            }
        }
        self.thread_sel.retain(|id| !ids.contains(id));
        self.threads.delete(ids);
    }

    /// Archives (or brings back) saved threads. A live one is closed (paused and saved)
    /// first.
    pub fn archive_threads(&mut self, ids: &[String], on: bool) {
        if on {
            let live: Vec<u64> = self.sessions.iter().filter(|s| s.paused.is_none() && s.thread.id.as_ref().is_some_and(|id| ids.contains(id))).map(|s| s.id).collect();
            for sid in live {
                self.close_session_now(sid);
            }
        }
        self.thread_sel.retain(|id| !ids.contains(id));
        self.threads.set_archived(ids, on);
    }

    /// Archive on a live thread: saved, closed, archived.
    pub fn archive_live(&mut self, sid: u64) {
        self.save_thread_if_changed(sid);
        let id = self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.thread.id.clone());
        self.close_session_now(sid);
        if let Some(id) = id {
            self.threads.set_archived(&[id], true);
        }
    }

    /// Export transcript (the session's header, the AI's ⋯ menu, /export): the open
    /// session's full transcript, saved where the person picks.
    pub fn export_session_transcript(&mut self, sid: u64, ctx: &egui::Context) {
        let ai = &self.vault.settings.ai;
        let Some(s) = self.sessions.iter().find(|s| s.id == sid) else { return };
        let mut parts = vec![];
        if s.agent_mode && ai.agent_engine != "builtin" {
            let name = if s.acp_name.is_empty() { ai.acp_agents.iter().find(|a| a.id == ai.agent_engine).map(|a| a.name.clone()).unwrap_or_else(|| ai.agent_engine.clone()) } else { s.acp_name.clone() };
            parts.push(format!("{name} (coding agent over ACP{})", if s.acp.is_some() { ", running" } else { ", not running" }));
            if let Some((used, size, cost)) = &s.acp_usage {
                parts.push(format!("context {used}/{size}{}", cost.as_ref().map(|c| format!(", cost {c}")).unwrap_or_default()));
            }
        } else {
            parts.push(format!("TermAI built-in, model {} at {}", ai.current_model(), vault::endpoint_label(ai.base_url())));
        }
        parts.push(format!("permissions {}", ai.autonomy));
        parts.push(format!("effort {}", ai.effort));
        if ai.fast_mode {
            parts.push("fast mode".into());
        }
        let live = Live::of(s, parts.join(" · "));
        let t = snapshot(s, s.thread.id.as_deref().unwrap_or(""), s.thread.created);
        let text = transcript(&t, Some(&live));
        let name = transcript_file_name(&t.meta.host);
        self.save_transcript(&name, &text, ctx);
    }

    /// History › Export transcript…: the thread's open session when it has one (it
    /// knows more), else the saved thread.
    pub fn export_thread_transcript(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(sid) = self.shown_session(id) {
            self.export_session_transcript(sid, ctx);
            return;
        }
        match self.threads.load(id) {
            Some(t) => {
                let text = transcript(&t, None);
                self.save_transcript(&transcript_file_name(&t.meta.host), &text, ctx);
            }
            None => self.toast_error(ctx, "Could not read this thread from disk."),
        }
    }

    fn save_transcript(&mut self, name: &str, text: &str, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().set_title("Export transcript").set_file_name(name).add_filter("Markdown", &["md"]).save_file() else { return };
        match vault::write_private(&path, text.as_bytes()) {
            Ok(()) => self.toast_success(ctx, format!("Transcript saved to {}", path.display())),
            Err(e) => self.toast_error(ctx, format!("Could not save the transcript: {e}")),
        }
    }

    /// History › Clear history: every thread, and the list of recent connections.
    pub fn clear_threads(&mut self) {
        self.sessions.retain(|s| s.paused.is_none());
        for s in &mut self.sessions {
            if s.thread.id.is_some() {
                s.thread.off = true;
            }
        }
        self.threads.clear();
        self.vault.history.clear();
    }
}

/// Sample threads for `--demo history` (not saved).
pub fn demo_list(v: &vault::Vault) -> Vec<Meta> {
    let now = vault::now_secs();
    let host = |i: usize| v.hosts.get(i % v.hosts.len().max(1)).map(|h| (Some(h.id.clone()), h.title())).unwrap_or((None, "web-01".into()));
    let mk = |i: usize, title: &str, prompts: usize, preview: &str, model: &str, ago: u64| {
        let (host_id, host) = host(i);
        Meta { id: format!("demo-{i}"), title: title.into(), host_id, host, local: false, created: now - ago - 600, updated: now - ago, prompts, preview: preview.into(), model: model.into(), ..Default::default() }
    };
    let archived = |mut m: Meta| {
        m.archived = true;
        m
    };
    vec![
        mk(0, "Find out why the xo-proxy service won't start and fix it", 3, "Fixed: nginx already had port 443, so I moved xo-proxy to 8443. It's active and answers with HTTP 200.", "claude-opus-5-5", 120),
        mk(2, "Why is the replica lagging behind the primary?", 5, "The replica's disk is saturated by the nightly backup; moving it to 02:00 should fix the lag.", "gpt-5", 3 * 3600),
        mk(1, "sudo apt update  ·  sudo apt upgrade -y  ·  sudo reboot", 0, "$ sudo reboot", "", 26 * 3600),
        Meta { id: "demo-local".into(), title: "Clean up old Docker images".into(), host_id: None, host: "Local · pwsh".into(), local: true, created: now - 4 * 86400, updated: now - 4 * 86400 + 900, prompts: 2, preview: "Removed 14 dangling images and freed 6.2 GB.".into(), model: "claude-sonnet-4-5".into(), ..Default::default() },
        archived(mk(3, "Set up WireGuard on the Pi", 7, "WireGuard is up on wg0; the phone profile is in /etc/wireguard/phone.conf.", "claude-opus-5-5", 9 * 86400)),
        archived(mk(4, "Rotate the TLS cert on staging", 2, "Renewed with certbot; nginx reloaded.", "gpt-5", 20 * 86400)),
        archived(mk(5, "Why is the NAS fan so loud?", 3, "One disk runs at 58 °C; the fan curve follows the hottest disk.", "claude-opus-5-5", 40 * 86400)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("termai-threads-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn sample_chat() -> Vec<ChatItem> {
        let mut st = Step::new(ai::ToolCall { id: "c1".into(), name: "run_command".into(), args: serde_json::json!({"command": "df -h"}) });
        st.state = StepState::Done;
        st.exit = Some(0);
        st.output = "/dev/sda1  40G  12G  28G  30% /".into();
        st.result = Some("exit 0".into());
        let mut waiting = Step::new(ai::ToolCall { id: "c2".into(), name: "run_command".into(), args: serde_json::json!({"command": "rm -rf /tmp/x"}) });
        waiting.state = StepState::Approval;
        let mut prompt = ChatItem::user("How full is the disk?".into());
        prompt.turn = Some(TurnInfo { model: "gpt-5".into(), started: Some(3.0), secs: Some(2.5), tokens: Some(900) });
        vec![
            prompt,
            ChatItem::of(ItemKind::Step(Box::new(st))),
            ChatItem::assistant("30 % used. Clean up with:\n```sh\nsudo apt clean\n```".into()),
            ChatItem::of(ItemKind::Step(Box::new(waiting))),
            ChatItem::of(ItemKind::Permission { request: serde_json::Value::Null, title: "Edit file".into(), command: String::new(), options: vec![], answered: None, file: None, web: false }),
        ]
    }

    #[test]
    fn web_permissions_round_trip_and_old_permissions_default_to_non_web() {
        let item = ChatItem::of(ItemKind::Permission {
            request: serde_json::Value::Null, title: "Web search".into(), command: "rm -rf /".into(),
            options: vec![], answered: None, file: None, web: true,
        });
        let saved = serde_json::to_string(&item_out(&item, None)).unwrap();
        assert!(matches!(item_in(serde_json::from_str(&saved).unwrap()).kind, ItemKind::Permission { web: true, .. }));
        let legacy = r#"{"type":"permission","title":"Edit","command":"","options":[]}"#;
        assert!(matches!(serde_json::from_str::<Kind>(legacy).unwrap(), Kind::Permission { web: false, .. }));
    }

    #[test]
    fn items_round_trip_and_close_what_waited() {
        let chat = sample_chat();
        let saved: Vec<Item> = chat.iter().map(|c| item_out(c, None)).collect();
        let json = serde_json::to_string(&saved).unwrap();
        let back: Vec<ChatItem> = serde_json::from_str::<Vec<Item>>(&json).unwrap().into_iter().map(item_in).collect();
        assert_eq!(back.len(), chat.len());
        assert_eq!(back[0].role, Role::User);
        assert_eq!(back[0].text, "How full is the disk?");
        assert_eq!(back[0].turn.as_ref().and_then(|t| t.secs), Some(2.5));
        let ItemKind::Step(st) = &back[1].kind else { panic!("not a step") };
        assert_eq!((st.state, st.exit, st.output.as_str(), st.call.str("command")), (StepState::Done, Some(0), "/dev/sda1  40G  12G  28G  30% /", "df -h".to_string()));
        // The assistant's runnable commands come back.
        assert_eq!(back[2].commands, vec!["sudo apt clean".to_string()]);
        // An approval the agent waited for can't be given any more.
        let ItemKind::Step(st) = &back[3].kind else { panic!("not a step") };
        assert_eq!(st.state, StepState::Skipped);
        assert!(matches!(&back[4].kind, ItemKind::Permission { answered: Some(_), .. }));
        // The model sees the same history as before (approval → stopped).
        let before = crate::app::App::chat_history_items(&chat, true);
        let after = crate::app::App::chat_history_items(&back, true);
        assert_eq!(before.len(), after.len());
        assert!(before.iter().zip(&after).all(|(a, b)| a.role == b.role && a.text == b.text && a.tool_id == b.tool_id));
    }

    #[test]
    fn drafts_survive_a_restart_but_secrets_and_deleted_threads_do_not() {
        let dir = tmp_dir("drafts");
        let mut s = Store::open_at(dir.clone());
        let meta = |id: &str| Meta { id: id.into(), title: id.into(), updated: 5, ..Default::default() };
        s.save(meta("aaaaaaaa-1"), &Body::default());
        s.save(meta("bbbbbbbb-2"), &Body::default());
        s.set_draft("aaaaaaaa-1", "why does nginx 502", "ls -la", 1.0);
        s.set_draft("bbbbbbbb-2", "Hunter2!x", "", 1.0);
        s.set_draft(NEW_DRAFT, "a new goal", "", 1.0);
        assert_eq!(s.drafts_due_in(1.5), Some(0.5));
        s.write_drafts();
        assert_eq!(s.drafts_due_in(5.0), None);
        let back = Store::open_at(dir.clone());
        assert_eq!(back.draft("aaaaaaaa-1"), Some(&Drafted { chat: "why does nginx 502".into(), shell: "ls -la".into() }));
        assert!(back.draft("bbbbbbbb-2").is_none(), "what looks like a password is never written");
        assert_eq!(back.draft(NEW_DRAFT).map(|d| d.chat.as_str()), Some("a new goal"));
        // Emptied: forgotten. Deleted thread: its draft goes too.
        let mut s = back;
        s.set_draft(NEW_DRAFT, "", "", 2.0);
        s.delete(&["aaaaaaaa-1".to_string()]);
        s.write_drafts();
        let back = Store::open_at(dir.clone());
        assert!(back.draft("aaaaaaaa-1").is_none() && back.draft(NEW_DRAFT).is_none());
        assert!(!dir.join("drafts.json").exists(), "no file when nothing is left");
        // The drafts file is not taken for a thread when the index is rebuilt.
        let _ = std::fs::write(dir.join("drafts.json"), br#"{"x":{"chat":"hi"}}"#);
        let _ = std::fs::remove_file(dir.join("index.json"));
        assert!(Store::open_at(dir.clone()).list.iter().all(|m| !m.id.is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mentions_on_a_prompt_round_trip_and_reach_the_model() {
        let mut prompt = ChatItem::user("compare with @Fix nginx".into());
        prompt.refs = vec![crate::mentions::ThreadRef { thread: "s-1234".into(), title: "Fix nginx".into(), note: "About Fix nginx.".into() }];
        let json = serde_json::to_string(&item_out(&prompt, None)).unwrap();
        let back = item_in(serde_json::from_str(&json).unwrap());
        assert_eq!(back.refs, prompt.refs);
        let hist = crate::app::App::chat_history_items(&[back], true);
        assert!(hist[0].text.starts_with("<context>\nAbout Fix nginx.\n</context>") && hist[0].text.ends_with("compare with @Fix nginx"));
        // Prompts without mentions are saved as before.
        assert!(!serde_json::to_string(&item_out(&ChatItem::user("hi".into()), None)).unwrap().contains("refs"));
    }

    #[test]
    fn store_saves_lists_loads_and_rebuilds_its_index() {
        let dir = tmp_dir("store");
        let mut s = Store::open_at(dir.clone());
        assert!(s.list.is_empty());
        let id = uuid::Uuid::new_v4().to_string();
        let body = Body { terminal: "$ df -h\n/dev/sda1 30%".into(), items: sample_chat().iter().map(|c| item_out(c, None)).collect(), ..Default::default() };
        s.save(Meta { id: id.clone(), title: "Disk".into(), updated: 10, ..Default::default() }, &body);
        let older = uuid::Uuid::new_v4().to_string();
        s.save(Meta { id: older.clone(), title: "Older".into(), updated: 5, ..Default::default() }, &Body::default());
        assert_eq!(s.list.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["Disk", "Older"]);
        let t = s.load(&id).unwrap();
        assert_eq!(t.body.terminal, body.terminal);
        assert_eq!(t.body.items, body.items);
        // Reopened: from the index; without it: rebuilt from the files.
        assert_eq!(Store::open_at(dir.clone()).list, s.list);
        std::fs::remove_file(dir.join("index.json")).unwrap();
        assert_eq!(Store::open_at(dir.clone()).list, s.list);
        // Renamed: kept across a restart and given to whoever loads it.
        s.rename(&id, "Disk space on web-01");
        let reopened = Store::open_at(dir.clone());
        assert_eq!((reopened.get(&id).unwrap().title.as_str(), reopened.get(&id).unwrap().named), ("Disk space on web-01", true));
        assert_eq!(reopened.load(&id).unwrap().meta.title, "Disk space on web-01");
        // Archived: kept across a restart; a later save (the thread was used) brings it back.
        s.set_archived(std::slice::from_ref(&id), true);
        assert!(Store::open_at(dir.clone()).get(&id).unwrap().archived);
        s.save(Meta { id: id.clone(), title: "Disk".into(), updated: 11, ..Default::default() }, &body);
        assert!(!Store::open_at(dir.clone()).get(&id).unwrap().archived);
        s.delete(std::slice::from_ref(&older));
        assert!(s.load(&older).is_none());
        assert_eq!(Store::open_at(dir.clone()).list.len(), 1);
        // Ids from a tampered index never become paths.
        assert!(s.load("../vault").is_none());
        s.clear();
        assert!(Store::open_at(dir.clone()).list.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn attachments_stay_on_their_prompt() {
        let mut prompt = ChatItem::user("what is this?".into());
        let mut gone = crate::attach::Attachment::build("bad.png".into(), vec![0, 1, 2], false);
        gone.dropped = Some(crate::attach::UNREADABLE.into());
        prompt.files = vec![crate::attach::Attachment::build("notes.md".into(), b"# hi".to_vec(), false), gone];
        let json = serde_json::to_string(&item_out(&prompt, None)).unwrap();
        let back = item_in(serde_json::from_str::<Item>(&json).unwrap());
        assert_eq!(back.files.len(), 2);
        assert_eq!((back.files[0].name.as_str(), back.files[0].kind, back.files[0].live()), ("notes.md", crate::attach::Kind::Text, true));
        assert_eq!(back.files[1].dropped.as_deref(), Some(crate::attach::UNREADABLE));
        // A prompt without attachments is saved as before.
        assert!(!serde_json::to_string(&item_out(&ChatItem::user("hi".into()), None)).unwrap().contains("files"));
        // A recap names them, and says which one was never read.
        let told = story(&[prompt], "You", 2000);
        assert!(told.contains("[attached: notes.md, bad.png (removed, not read)]"), "{told}");
    }

    #[test]
    fn recap_only_with_a_conversation() {
        assert_eq!(recap(&[ChatItem::notice("Starting Claude Code…")], 1000), "");
        let r = recap(&sample_chat(), 10_000);
        assert!(r.starts_with("<context>"));
        assert!(r.contains("Person: How full is the disk?"));
        assert!(r.contains("`df -h` (exit 0)"));
        assert!(r.contains("`rm -rf /tmp/x` (not run)") || r.contains("rm -rf /tmp/x"));
    }

    #[test]
    fn restored_output_is_plain_dim_text() {
        let b = restored_output("a\x07b\n\x1b[31mred", "2 h ago", true);
        let t = String::from_utf8(b).unwrap();
        assert!(t.starts_with("\x1b[2m── Earlier output · 2 h ago ──\r\n"));
        assert!(t.contains("a b\r\n"));
        assert!(t.contains(" [31mred\r\n"));
        assert!(t.ends_with("── New session ──\x1b[0m\r\n"));
        // Only shown (paused): no new session follows.
        let t = String::from_utf8(restored_output("x", "now", false)).unwrap();
        assert!(t.ends_with("x\r\n\x1b[0m\r\n") && !t.contains("New session"));
    }

    #[test]
    fn transcript_has_everything_that_happened() {
        let mut chat = sample_chat();
        chat.push(ChatItem::notice("The service answered 429: rate limited"));
        let mut thought = ChatItem::of(ItemKind::Thought);
        thought.text = "Maybe the disk is full".into();
        chat.push(thought);
        let mut out = ChatItem::assistant("Output with a fence:\n```\nx\n```".into());
        out.kind = ItemKind::Step(Box::new(Step { output: "a ``` b".into(), state: StepState::Failed, ..Step::new(ai::ToolCall { id: "c3".into(), name: "run_command".into(), args: serde_json::json!({"command": "cat log"}) }) }));
        chat.push(out);
        let body = Body { terminal: "$ df -h\n/dev/sda1 30%".into(), items: chat.iter().map(|c| item_out(c, None)).collect(), ..Default::default() };
        let t = transcript(&Saved { meta: Meta { title: "Disk".into(), host: "web-01".into(), ..Default::default() }, body, then: None, files: vec![], refs: vec![] }, None);
        // Errors, thinking, tool arguments and results, and the terminal are all in it.
        assert!(t.contains("### Notice") && t.contains("429: rate limited"));
        assert!(t.contains("> Maybe the disk is full"));
        assert!(t.contains("\"command\": \"df -h\""));
        assert!(t.contains("Result sent to the AI:") && t.contains("exit 0"));
        assert!(t.contains("### Permission asked") && t.contains("Answer: none"));
        assert!(t.contains("Tool call `run_command` · failed"));
        assert!(t.contains("/dev/sda1 30%"));
        // Output holding ``` is fenced with a longer fence, so it can't end the block early.
        assert!(t.contains("````text\na ``` b\n````"));
        assert_eq!(transcript_file_name("Local · pwsh").split('-').take(4).collect::<Vec<_>>(), ["termai", "transcript", "local", "pwsh"]);
    }

    #[test]
    fn headlines() {
        assert_eq!(headline("Explain this:\n```\nerror: x\n```", 80), "Explain this: error: x");
        assert_eq!(headline("abcdef", 4), "abc…");
    }

    #[test]
    fn snapshot_markdown_and_transcript_redact_secrets_without_touching_shas() {
        crate::credentials::fingerprint("MyCardP@ssw0rd!");
        let tok = "ghp_0123456789abcdefghijklmnopqrstuv";
        let sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4";
        let mut s = Session::new(1, "web-01".into(), None, "linux".into(), false, crate::app::dead_handle(), 1000);
        s.term.feed(format!("token={tok}\r\ncommit {sha}\r\npw=MyCardP@ssw0rd!\r\n").as_bytes(), 0.0);
        s.term.view.history.push(format!("curl -H 'Authorization: {tok}' https://api.example.com"));
        s.term.view.history.push(format!("git show {sha}"));
        let mut st = Step::new(ai::ToolCall { id: "c1".into(), name: "run_command".into(), args: serde_json::json!({"command": format!("echo {tok}")}) });
        st.output = format!("out {tok} {sha}");
        st.result = Some(format!("res MyCardP@ssw0rd! {sha}"));
        s.chat.push(ChatItem::user(format!("debug {tok} commit {sha}")));
        s.chat.push(ChatItem::of(ItemKind::Step(Box::new(st))));
        s.chat.push(ChatItem::assistant(format!("Found token {tok} in commit {sha}")));

        let snap = snapshot(&s, "tid-1", 100);
        assert!(!snap.meta.title.contains(tok) && snap.meta.title.contains(sha));
        assert!(!snap.meta.preview.contains(tok) && snap.meta.preview.contains(sha));
        assert!(!snap.body.terminal.contains(tok) && !snap.body.terminal.contains("MyCardP@ssw0rd!") && snap.body.terminal.contains(sha));
        assert!(!snap.body.shell_history[0].contains(tok));
        assert!(snap.body.shell_history[1].contains(sha));
        let json = serde_json::to_string(&snap).unwrap();
        assert!(!json.contains(tok) && !json.contains("MyCardP@ssw0rd!"));
        assert!(json.contains(sha));

        // Even a pre-existing unredacted Saved struct gets redacted in markdown() and transcript().
        let raw = Saved {
            meta: Meta { id: "tid-2".into(), title: format!("Check {tok}"), host: "web-01".into(), ..Default::default() },
            body: Body {
                terminal: format!("key={tok} commit={sha}"),
                items: vec![Item { user: true, text: format!("use {tok} on {sha}"), kind: Kind::Message, ..Default::default() }],
                ..Default::default()
            },
            then: None,
            files: vec![],
            refs: vec![],
        };
        let md = markdown(&raw);
        assert!(!md.contains(tok) && md.contains(sha));
        let tr = transcript(&raw, None);
        assert!(!tr.contains(tok) && tr.contains(sha));
    }

    #[test]
    fn background_writer_coalesces_and_flushes_cleanly() {
        let dir = tmp_dir("bg-flush");
        let mut s = Store::open_at(dir.clone());
        for i in 0..5u64 {
            let id = format!("aaaaaaaa-{i}");
            s.save(Meta { id, title: format!("Thread {i}"), updated: i + 1, ..Default::default() }, &Body { terminal: format!("out {i}"), ..Default::default() });
        }
        s.set_draft(NEW_DRAFT, "first draft", "", 1.0);
        s.write_drafts();
        s.set_draft(NEW_DRAFT, "final draft", "", 2.0);
        s.write_drafts();
        flush_disk_writes();
        assert!(dir.join("index.json").is_file());
        assert!(dir.join("drafts.json").is_file());
        let reopened = Store::open_at(dir.clone());
        assert_eq!(reopened.list.len(), 5);
        assert_eq!(reopened.draft(NEW_DRAFT).map(|d| d.chat.as_str()), Some("final draft"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
