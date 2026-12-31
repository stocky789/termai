//! The window: tabs along the top (Vault, SFTP browsers, sessions), shared
//! state, background events, dialogs and keyboard shortcuts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, CornerRadius, Key, Modifiers, RichText};

use crate::ai::{self, Msg, Role};
use crate::session::{self, HostKeyPrompt, SessionCmd, SessionEvent, SessionHandle};
use crate::sftp::SftpView;
use crate::style::{self, btn, Icon, Kind, RichExt};
use crate::term::Terminal;
use crate::vault::{self, Host, KnownHost, Vault};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Hosts,
    Keychain,
    Forwarding,
    Snippets,
    KnownHosts,
    History,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Active {
    /// The New thread screen (also what shows when no thread is open).
    NewThread,
    Vault,
    SftpHome,
    Session(u64),
    Sftp(u64),
}

#[derive(PartialEq, Eq, Debug)]
pub enum Status {
    Connecting(String),
    Connected,
    Closed(String),
    /// A saved thread shown without a connection (threads.rs).
    Paused,
}

#[derive(Clone)]
pub struct ChatItem {
    pub role: Role,
    pub text: String,
    pub commands: Vec<String>,
    /// Shown folded: the output the agent read back from the terminal.
    pub is_output: bool,
    pub ran: Vec<bool>,
    pub kind: ItemKind,
    /// Where it shows in the terminal's timeline (taken the first frame it exists).
    pub anchor: Option<crate::term::Anchor>,
    /// The terminal block its command became (a step's run_command): the block is drawn
    /// instead of a step row.
    pub block: Option<u64>,
    /// When it was added (the prompt card's time chip).
    pub at: Option<std::time::SystemTime>,
    /// On the person's prompt: who answered, and how long and how many tokens it took
    /// (the AI card's header chips; kept by ai_timeline.rs).
    pub turn: Option<TurnInfo>,
    /// On a prompt: it came from another thread's agent, not from the person (crosstalk.rs).
    pub via: Option<crate::crosstalk::Peer>,
    /// On a prompt: the images and files attached to it (attach.rs).
    pub files: Vec<crate::attach::Attachment>,
    /// On a prompt: the other threads it @-mentions, with what the AI is told about them.
    pub refs: Vec<crate::mentions::ThreadRef>,
}

/// What the AI card of one turn shows in its header.
#[derive(Clone, Default, Debug)]
pub struct TurnInfo {
    pub model: String,
    /// App time the AI started on it (None until it has).
    pub started: Option<f64>,
    pub secs: Option<f64>,
    pub tokens: Option<u64>,
}

/// What a chat entry shows. Agents speaking ACP add tool calls, permission
/// questions, plans and the commands they ran.
#[derive(Clone)]
pub enum ItemKind {
    Message,
    Thought,
    Tool { id: String, tool: String, status: String, detail: String, terminal: Option<String> },
    Command { terminal: String, command: String },
    /// `file`: the call when it asks for TermAI's own read_file / edit_file / write_file
    /// (the card shows the path and the diff instead of a command).
    Permission { request: serde_json::Value, title: String, command: String, options: Vec<crate::acp::PermOption>, answered: Option<String>, file: Option<ai::ToolCall>, web: bool },
    Plan(Vec<(String, String)>),
    Notice,
    /// A note to the model that isn't shown (e.g. "carry on").
    Nudge,
    /// One action of the built-in agent (the item's text is what the model wrote with it).
    Step(Box<Step>),
    /// Something another thread's agent did in this thread (crosstalk.rs).
    Remote(Box<crate::crosstalk::Remote>),
}

/// One tool call of the built-in agent and what came of it.
#[derive(Clone)]
pub struct Step {
    pub call: ai::ToolCall,
    pub state: StepState,
    /// What went back to the model; None until there is a result.
    pub result: Option<String>,
    /// The terminal output shown when the row is opened.
    pub output: String,
    pub secs: f64,
    pub exit: Option<i32>,
    /// The other thread a thread tool acts on (crosstalk.rs), once it is known.
    pub cross: Option<crate::crosstalk::Peer>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepState {
    /// Waiting for the person to press Run.
    Approval,
    /// Running or being watched right now.
    Working,
    Done,
    Failed,
    /// Reported back while the command was still running.
    StillRunning,
    Skipped,
    /// A question to the person (ask_user).
    Asked,
}

impl Step {
    pub fn new(call: ai::ToolCall) -> Self {
        Self { call, state: StepState::Working, result: None, output: String::new(), secs: 0.0, exit: None, cross: None }
    }
    /// The command, text or keys the step is about, for one-line display.
    pub fn subject(&self) -> String {
        let c = &self.call;
        match c.name.as_str() {
            "run_command" => c.str("command"),
            "wait" => format!("{} s", c.num("seconds").unwrap_or(30.0).round()),
            "send_input" if !c.str("key").is_empty() => key_label(&c.str("key")),
            "send_input" => c.str("text"),
            "ask_user" => c.str("question"),
            "read_file" | "edit_file" | "write_file" => c.str("path"),
            "web_search" => c.str("query"),
            "ask_secret" | "request_credentials" => c.str("label"),
            "send_secret" => "a collected secret".to_string(),
            t if crate::crosstalk::is_tool(t) => crate::crosstalk::brief(t, &c.args, true).text,
            other => other.to_string(),
        }
    }
}

/// "ctrl_c" → "Ctrl+C".
pub fn key_label(k: &str) -> String {
    k.split('_')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// The bytes a send_input key stands for.
pub fn key_bytes(k: &str) -> Option<&'static [u8]> {
    Some(match k.to_lowercase().replace(['-', '+', ' '], "_").as_str() {
        "ctrl_c" | "c_c" => b"\x03",
        "ctrl_d" => b"\x04",
        "ctrl_z" => b"\x1a",
        "enter" | "return" => b"\r",
        "escape" | "esc" => b"\x1b",
        "tab" => b"\t",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "q" => b"q",
        "y" => b"y",
        "n" => b"n",
        "space" => b" ",
        _ => return None,
    })
}

impl ChatItem {
    pub fn user(text: String) -> Self {
        Self { role: Role::User, text, commands: vec![], is_output: false, ran: vec![], kind: ItemKind::Message, anchor: None, block: None, at: Some(std::time::SystemTime::now()), turn: None, via: None, files: vec![], refs: vec![] }
    }
    pub fn assistant(text: String) -> Self {
        let commands = ai::extract_commands(&text);
        let ran = vec![false; commands.len()];
        Self { role: Role::Assistant, text, commands, is_output: false, ran, kind: ItemKind::Message, anchor: None, block: None, at: Some(std::time::SystemTime::now()), turn: None, via: None, files: vec![], refs: vec![] }
    }
    pub fn notice(text: impl Into<String>) -> Self {
        Self { role: Role::Assistant, text: text.into(), commands: vec![], is_output: false, ran: vec![], kind: ItemKind::Notice, anchor: None, block: None, at: Some(std::time::SystemTime::now()), turn: None, via: None, files: vec![], refs: vec![] }
    }
    pub fn of(kind: ItemKind) -> Self {
        Self { role: Role::Assistant, text: String::new(), commands: vec![], is_output: false, ran: vec![], kind, anchor: None, block: None, at: Some(std::time::SystemTime::now()), turn: None, via: None, files: vec![], refs: vec![] }
    }
    pub fn is_message(&self) -> bool {
        matches!(self.kind, ItemKind::Message)
    }
    /// Re-reads the runnable commands after streamed text grew.
    pub fn refresh_commands(&mut self) {
        self.commands = ai::extract_commands(&self.text);
        self.ran.resize(self.commands.len(), false);
    }
}

/// The agent is watching the terminal for one step's result.
#[derive(Clone)]
pub struct Capture {
    /// Terminal position when the watch began (new output is read from here).
    pub mark: usize,
    pub began: f64,
    /// When to report back even if nothing finished.
    pub until: f64,
    /// The chat item (a Step) that gets the result.
    pub item: usize,
}

/// A command the agent started that has not finished yet.
#[derive(Clone)]
pub struct Running {
    pub command: String,
    /// Finished-markers seen before it ran; one more means it ended.
    pub exits: u64,
    /// Whether the command carries the finished-marker (POSIX shells and PowerShell).
    pub marker: bool,
    pub began: f64,
}

pub struct AgentRun {
    /// Commands run for this goal (watching and typing don't count).
    pub steps: usize,
    pub capturing: Option<Capture>,
    /// Chat item and private reply channel for this turn's pending search.
    pub web_search: Option<(usize, std::sync::mpsc::Receiver<ai::WebSearchDone>)>,
    pub waiting_approval: bool,
    pub running: Option<Running>,
    /// Extra tool calls returned in the same model response, executed sequentially.
    pub pending_calls: std::collections::VecDeque<ai::ToolCall>,
    /// Times the model was told to carry on after an in-between message.
    pub nudges: u8,
    /// The terminal text sent with every request of this goal (kept the same so the
    /// service can reuse it; new output arrives through the steps).
    pub screen: String,
    /// What happened at credential prompts since the last report ("[TermAI: the person
    /// entered the password at the 'sudo' prompt]"); added to the next step result.
    pub cred_notes: Vec<String>,
    /// A step refused while a credential card was open: carry on once it closes.
    pub resume_after_cred: Option<usize>,
    /// When the last credential card closed (the watched command starts printing again).
    pub cred_closed_at: f64,
    /// Credential tool steps reporting with their typed status first: (item, status JSON).
    pub cred_result: Option<(usize, String)>,
}

impl AgentRun {
    pub fn new(screen: String) -> Self {
        AgentRun {
            steps: 0,
            capturing: None,
            web_search: None,
            waiting_approval: false,
            running: None,
            pending_calls: std::collections::VecDeque::new(),
            nudges: 0,
            screen,
            cred_notes: vec![],
            resume_after_cred: None,
            cred_closed_at: -1.0,
            cred_result: None,
        }
    }

    /// Returns true once when the agent should resume with a search result.
    fn poll_web_search(&mut self, chat: &mut [ChatItem]) -> bool {
        let Some((idx, rx)) = &self.web_search else { return false };
        let result = match rx.try_recv() {
            Ok(d) => d,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => ai::WebSearchDone {
                ok: false, result: "Web search ended without a result.".into(), secs: 0.0,
            },
        };
        let item = chat.get_mut(*idx);
        self.web_search = None;
        let Some(ChatItem { kind: ItemKind::Step(st), .. }) = item else { return false };
        if st.state != StepState::Working || st.call.name != "web_search" {
            return false;
        }
        st.state = if result.ok { StepState::Done } else { StepState::Failed };
        st.secs = result.secs;
        st.output = result.result.clone();
        st.result = Some(result.result);
        true
    }
}

#[derive(Clone)]
pub struct Suggestion {
    pub command: String,
    pub prompt: String,
}

/// A follow-up message queued while the AI or agent is working.
#[derive(Clone)]
pub struct QueuedMsg {
    pub text: String,
    pub files: Vec<crate::attach::Attachment>,
    pub refs: Vec<crate::mentions::ThreadRef>,
    pub agent_mode: bool,
}

pub struct Session {
    pub id: u64,
    pub title: String,
    pub host_id: Option<String>,
    pub os_hint: String,
    pub is_local: bool,
    /// A console program Windows handed over (handoff.rs): local, but not TermAI's own
    /// PowerShell, so no shell hooks or finished-marker go into it, and it can't be
    /// reconnected.
    pub handoff: bool,
    pub handle: SessionHandle,
    pub term: Terminal,
    pub status: Status,
    /// The AI's cards are hidden from the terminal timeline (Ctrl+Shift+L); what waits
    /// for an answer still shows.
    pub ai_hidden: bool,
    pub chat: Vec<ChatItem>,
    /// Earlier conversations (New chat): still drawn in the timeline, no longer sent to the AI.
    pub chat_archive: Vec<ChatItem>,
    /// Coding-agent terminals typed into the live shell, and the block each became.
    pub acp_shell_blocks: HashMap<String, u64>,
    /// The saved thread this session writes to (threads.rs).
    pub thread: crate::threads::Link,
    /// Set while the session only shows a saved thread (Status::Paused): the thread as
    /// read, carried on from when the person reconnects or sends something.
    pub paused: Option<Box<crate::threads::Saved>>,
    /// Sent once the session is connected (threads::App::dispatch_queued).
    pub queued: Option<crate::threads::Queued>,
    pub chat_input: String,
    /// Images and files waiting to go with the next message (attach.rs).
    pub chat_attach: Vec<crate::attach::Attachment>,
    /// Threads picked from the @ list for the next message (mentions.rs).
    pub chat_mentions: Vec<crate::mentions::Pick>,
    /// Threads the next message names, already looked up: a message sent while the
    /// thread was paused waits for the connection with them.
    pub chat_refs: Vec<crate::mentions::ThreadRef>,
    /// Follow-up messages queued while the AI or agent is busy (drained in FIFO order).
    pub chat_queue: Vec<QueuedMsg>,
    /// Set when Stop is pressed while messages are queued so they wait for "Send next".
    pub chat_queue_paused: bool,
    /// Attachments (by id) the running coding agent holds in its own conversation: when
    /// it can't read one, they are taken out and it restarts without them.
    pub acp_media: Vec<String>,
    /// Turns of the coding agent that failed in a row.
    pub acp_errors: u8,
    pub agent_mode: bool,
    pub agent: Option<AgentRun>,
    pub bar_input: String,
    pub suggestion: Option<Suggestion>,
    pub thinking: bool,
    pub bar_thinking: bool,
    pub enter_mark: Option<(usize, f64)>,
    pub error_hint: Option<String>,
    pub forwards: HashMap<String, tokio::sync::oneshot::Sender<()>>,
    /// Connection steps, shown under "Show logs" on the connection screen.
    pub log: Vec<String>,
    pub ever_connected: bool,
    pub show_logs: bool,
    pub address: String,
    /// Keyboard-interactive questions waiting for answers.
    pub auth_prompt: Option<(crate::session::AuthPrompts, Vec<String>)>,
    /// A coding agent (ACP) working in this session, and which one.
    pub acp: Option<crate::acp::AcpClient>,
    pub acp_engine: String,
    pub acp_name: String,
    /// Streamed text goes into the latest message while this is set.
    pub acp_open_msg: bool,
    /// What the running agent lets the person change, and its slash commands.
    pub acp_controls: crate::acp::Controls,
    pub acp_commands: Vec<crate::acp::SlashCommand>,
    /// Context used / size and cost, when the agent reports them.
    pub acp_usage: Option<(u64, u64, Option<String>)>,
    /// The first prompt (with the session preamble) has gone to the agent.
    pub acp_prompted: bool,
    /// Where Chat-mode turns with the built-in AI began while the coding agent's session
    /// stayed open: they go to the agent with its next prompt.
    pub acp_gap: Option<usize>,
    /// Tokens and time of the built-in AI's last answer.
    pub last_usage: Option<(ai::Usage, f32)>,
    /// Highlighted entry in the slash-command list.
    pub slash_sel: usize,
    /// Put the keyboard in the AI input next frame.
    pub chat_focus: bool,
    /// Which pane (terminal, or the AI input and drawer) gets the keyboard (focus.rs).
    pub pane: crate::focus::PaneState,
    /// Last frame's terminal and AI (drawer + AI bar) rectangles (click-to-focus).
    pub pane_rects: (Option<egui::Rect>, Option<egui::Rect>),
    /// Terminal position when the last message went to the coding agent.
    pub acp_mark: usize,
    /// The coding agent's command running in the visible shell (acp_shell_tick).
    pub acp_shell: Option<AcpShellRun>,
    /// What a coding agent typed into a program it didn't start: it hears what the
    /// terminal shows next (acp_shell_tick).
    pub acp_typed: Vec<AcpTyped>,
    /// The shell folder last told to the coding agent.
    pub acp_cwd: Option<String>,
    /// The secure credential card waiting for the person (cred_app.rs): a password,
    /// passphrase, username or 2FA prompt, or an agent's ask_secret / request_credentials.
    pub cred: Option<Box<crate::credentials::Card>>,
    /// Secrets collected with request_credentials, by handle (memory only).
    pub cred_store: crate::credentials::Store,
    /// Card ids (unique in the session).
    pub cred_next: u64,
    /// `term.last_output` when the last prompt was answered or dismissed: the same
    /// prompt doesn't get another card until the program prints more.
    pub cred_handled: f64,
    /// The last value typed at a prompt: (time, what), to spot "Sorry, try again".
    pub cred_last: Option<(f64, String)>,
    /// A command (or typing) from another thread's agent going on in this shell (crosstalk.rs).
    pub remote: Option<crate::crosstalk::RemoteRun>,
    /// A coding agent's thread-tool calls, by tool call id: the thread each acts on.
    pub cross_calls: HashMap<String, crate::crosstalk::Peer>,
    /// search_threads with include_archived this agent turn (capped, crosstalk.rs);
    /// back to 0 when the person (or another thread) starts a new turn.
    pub archive_searches: u8,
}

/// A coding agent's `terminal/create` command typed into the live shell: watched until
/// the shell reports it finished (OSC 133;D), its output fed into the ACP job.
pub struct AcpShellRun {
    pub run: crate::acp::ShellRun,
    /// `term.exits` before it was typed, and the prompt block that becomes its block.
    pub exits: u64,
    pub block: Option<u64>,
    /// Transcript position when typed, and when its output was last copied to the job.
    pub mark: usize,
    pub seen: usize,
    pub began: f64,
    /// Ctrl+C was sent for the agent's kill/release.
    pub interrupted: bool,
}

/// See [`Session::acp_typed`].
pub struct AcpTyped {
    pub mark: usize,
    pub began: f64,
    pub reply: std::sync::mpsc::Sender<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AiPurpose {
    Bar,
    Chat,
    Snippet,
    Test,
    /// The service's model list (one id per line).
    Models,
}

/// Where Reconnect ▾ carries a thread on instead of its host's saved address.
pub enum ReconnectTo {
    /// Another address for the thread's host (`port` None: the host's own), saved to
    /// the host or used just this once.
    Address { address: String, port: Option<u16>, save: bool },
    /// Another saved host (its id).
    Host(String),
}

pub struct PasswordPrompt {
    pub host: Host,
    pub password: String,
    pub save: bool,
    /// The thread to carry on once connected (History › Resume, Reconnect).
    pub resume: Option<Box<crate::threads::Saved>>,
    /// A port-forwarding rule waiting for this connection to start.
    pub pending_forward: Option<vault::PortForward>,
    /// Open SFTP once this connection succeeds.
    pub pending_sftp: bool,
    /// Existing SFTP tab(s) from an old session id to rebind once connected.
    pub rebind_sftp: Option<u64>,
    /// Queued follow-up messages (and paused flag) preserved across reconnect while waiting for password.
    pub pending_queue: (Vec<QueuedMsg>, bool),
}

pub struct App {
    /// For work started outside a frame's widgets (run_command carrying on a paused thread).
    pub(crate) ctx: egui::Context,
    pub vault: Vault,
    /// Saved threads (History).
    pub threads: crate::threads::Store,
    pub demo: bool,
    dirty_at: Option<f64>,
    pub page: Page,
    pub active: Active,
    pub sessions: Vec<Session>,
    pub sftps: Vec<SftpView>,
    next_id: u64,
    pub search: String,
    pub group_filter: Option<String>,
    pub host_editor: Option<(Host, String, bool)>,
    /// The host editor's icon import state and files staged during the edit (host_icons.rs).
    pub host_icon: crate::host_icons::EditorState,
    /// Encrypted vault export/import passphrase and background KDF state (pages.rs).
    pub vault_crypto: crate::pages::VaultCryptoState,
    pub key_editor: Option<(vault::SshKey, String, bool)>,
    pub snippet_editor: Option<(vault::Snippet, bool)>,
    pub snippet_ai_prompt: String,
    pub new_group: Option<String>,
    pub forward_editor: Option<(vault::PortForward, bool)>,
    pub forward_status: HashMap<String, String>,
    pub pending_forwards: Vec<(u64, vault::PortForward)>,
    pub pending_sftp: Vec<u64>,
    pub host_keys: Vec<(u64, HostKeyPrompt)>,
    pub password_prompt: Option<PasswordPrompt>,
    pub ai_tx: std::sync::mpsc::Sender<ai::Reply>,
    ai_rx: std::sync::mpsc::Receiver<ai::Reply>,
    pub ai_jobs: HashMap<u64, (u64, AiPurpose)>,
    next_ticket: u64,
    pub ai_key_input: String,
    /// Whether an AI key is saved in the credential store, read once (not every frame);
    /// None = ask again.
    pub ai_key_state: Option<Result<bool, String>>,
    /// Creating the default keyring (its prompt is open): the outcome arrives here.
    #[cfg(target_os = "linux")]
    pub keyring_job: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    pub ai_test_result: Option<String>,
    /// The model list being fetched: (ticket, base URL it was asked from).
    pub models_fetch: Option<(u64, String)>,
    /// Why the last model list couldn't be fetched: (base URL, message).
    pub models_error: Option<(String, String)>,
    pub palette: Option<(String, usize)>,
    pub host_list_view: bool,
    /// Settings asked for an AI connection test this frame.
    pub test_ai: bool,
    /// Stacked toasts (bottom-right); errors stay until closed (AX-5).
    pub toasts: Vec<Toast>,
    next_toast: u64,
    /// A thread being renamed in the sidebar, and the text so far.
    pub thread_rename: Option<(crate::threads::Key, String)>,
    /// The New thread screen's text, mode and host.
    pub draft: crate::threads::Draft,
    /// Saved threads picked in the sidebar (Ctrl/Shift+click) for Archive or Delete,
    /// and the one a Shift+click range starts from.
    pub thread_sel: Vec<String>,
    pub thread_anchor: Option<String>,
    /// The sidebar's Archive is open.
    pub archive_open: bool,
    /// The thread sidebar shows icons only.
    pub sidebar_collapsed: bool,
    /// `--demo` screens that open a menu or popup for a screenshot.
    pub demo_open: Option<String>,
    screenshot: Option<std::path::PathBuf>,
    shot_image: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    shot_requested: bool,
    pub(crate) frames: u64,
    /// Interface zoom / terminal font size HUD and input state (zoom.rs).
    pub zoom: crate::zoom::ZoomState,
    /// The (interface, terminal) fonts last handed to egui; reloaded when Settings change them.
    fonts_applied: Option<(crate::fonts::FontChoice, crate::fonts::FontChoice)>,
    /// The window to ask for a blurred backdrop, and the glass tint now in effect (glass.rs).
    backdrop_window: Option<isize>,
    glass_applied: Option<Option<egui::Color32>>,
    /// A popup or menu was open at the end of the last frame.
    popup_was_open: bool,
    /// `--agent-test`: (goal, log file, session id once opened, started at, goal sent).
    agent_test: Option<AgentTest>,
    /// What agents have going on in other threads (crosstalk.rs).
    pub(crate) cross: crate::crosstalk::Hub,
    /// Built-in updates (update.rs, update_ui.rs).
    pub updater: crate::update::Updater,
    /// Coding agents asked for their models without a session (the model picker), by id.
    pub model_loads: crate::ai_panel::ModelLoads,
    model_load_rx: Vec<(String, std::sync::mpsc::Receiver<Result<crate::acp::Controls, String>>)>,
}

/// One toast notification.
pub struct Toast {
    pub id: u64,
    pub kind: style::ToastKind,
    pub text: String,
    pub at: f64,
}

struct AgentTest {
    goal: String,
    log: std::path::PathBuf,
    sid: u64,
    opened: f64,
    sent: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: crate::Options) -> Self {
        style::apply(&cc.egui_ctx);
        let demo = opts.demo.is_some() || opts.screenshot.is_some() || opts.agent_test.is_some();
        if demo {
            // Demos and screenshots never write to the real icons folder.
            crate::host_icons::set_dir(std::env::temp_dir().join("termai-demo-icons"));
        }
        // A plain --screenshot shows the first-run screen (an empty vault); --demo uses sample data;
        // --agent-test uses the person's AI settings but saves nothing.
        let vault = if opts.demo.is_some() {
            Vault::sample()
        } else if opts.agent_test.is_some() {
            Vault::load()
        } else if demo {
            Vault::default()
        } else {
            Vault::load()
        };
        let (ai_tx, ai_rx) = std::sync::mpsc::channel();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            vault,
            threads: if demo { crate::threads::Store::off() } else { crate::threads::Store::open() },
            demo,
            dirty_at: None,
            page: Page::Hosts,
            active: Active::NewThread,
            sessions: vec![],
            sftps: vec![],
            next_id: 1,
            search: String::new(),
            group_filter: None,
            host_editor: None,
            host_icon: Default::default(),
            vault_crypto: Default::default(),
            key_editor: None,
            snippet_editor: None,
            snippet_ai_prompt: String::new(),
            new_group: None,
            forward_editor: None,
            forward_status: HashMap::new(),
            pending_forwards: vec![],
            pending_sftp: vec![],
            host_keys: vec![],
            password_prompt: None,
            ai_tx,
            ai_rx,
            ai_jobs: HashMap::new(),
            next_ticket: 1,
            ai_key_input: String::new(),
            ai_key_state: None,
            #[cfg(target_os = "linux")]
            keyring_job: None,
            ai_test_result: None,
            models_fetch: None,
            models_error: None,
            palette: None,
            host_list_view: false,
            test_ai: false,
            toasts: vec![],
            next_toast: 0,
            thread_rename: None,
            draft: Default::default(),
            thread_sel: vec![],
            thread_anchor: None,
            archive_open: false,
            sidebar_collapsed: false,
            demo_open: None,
            screenshot: opts.screenshot,
            shot_image: Arc::new(Mutex::new(None)),
            shot_requested: false,
            frames: 0,
            agent_test: None,
            cross: Default::default(),
            zoom: Default::default(),
            fonts_applied: None,
            backdrop_window: crate::glass::window(cc),
            glass_applied: None,
            popup_was_open: false,
            model_loads: Default::default(),
            model_load_rx: vec![],
            updater: crate::update::Updater::new(&cc.egui_ctx, !demo && !crate::policy::get().disable_updates),
        };
        app.after_update(&cc.egui_ctx);
        // What was typed on the New thread screen before TermAI last closed.
        app.restore_new_draft();
        // Demos show the vault's pages unless they open something else.
        if opts.demo.is_some() {
            app.active = Active::Vault;
        }
        if let Some(z) = opts.zoom {
            app.vault.settings.ui_scale = z;
        }
        // The interface zoom applies from the very first frame.
        app.vault.settings.ui_scale = crate::zoom::clamp_ui(app.vault.settings.ui_scale);
        cc.egui_ctx.set_zoom_factor(app.vault.settings.ui_scale);
        if let Some((goal, log)) = opts.agent_test {
            app.vault.settings.ai.agent_engine = "builtin".into();
            app.vault.settings.ai.autonomy = "safe".into();
            app.open_local(&cc.egui_ctx);
            let sid = app.sessions.last().map(|s| s.id).unwrap_or(0);
            app.agent_test = Some(AgentTest { goal, log, sid, opened: cc.egui_ctx.input(|i| i.time), sent: false });
        }
        match opts.demo.as_deref() {
            Some("session") => app.open_demo_session(&cc.egui_ctx),
            // Live completion: `git ch`, `cd `, `docker run --`, a local PowerShell `Get-Ser` (complete_ui.rs).
            Some(d @ ("complete-git" | "complete-cd" | "complete-flags" | "complete-pwsh" | "complete-recent")) => {
                crate::complete_ui::demo(&mut app, &cc.egui_ctx, d);
                if d == "complete-recent" {
                    cc.egui_ctx.data_mut(|m| m.insert_temp(crate::termview::demo_open_id("recent-dirs"), true));
                }
            }
            // AI conversation demo states: ai-empty, ai-chat, ai-slash, ai-danger, ai-agent,
            // ai-working, ai-approval, ai-needs-you, ai-wan, ai-thinking, ai-snippets, ai-themes
            // (ai_panel::demo).
            Some(d) if d.starts_with("ai-") => crate::ai_panel::demo(&mut app, &cc.egui_ctx, d),
            // Secure credential prompts: cred-sudo, cred-git, cred-passphrase, cred-tool,
            // cred-multi (cred_app::demo).
            Some(d) if d.starts_with("cred-") => crate::cred_app::demo(&mut app, &cc.egui_ctx, d),
            Some("builtin") | Some("builtin-live") => {
                let live = opts.demo.as_deref() == Some("builtin-live");
                app.open_demo_session(&cc.egui_ctx);
                app.vault.settings.ai.agent_engine = "builtin".into();
                app.vault.settings.ai.openai_model = "claude-opus-5-5".into();
                app.vault.settings.ai.autonomy = "read_only".into();
                app.vault.settings.ai.fast_mode = true;
                if let Some(s) = app.sessions.last_mut() {
                    s.error_hint = None;
                    s.suggestion = None;
                    s.term.view.ai_mode = true;
                    // An AI-run command echoes TermAI's finish marker; it must not show.
                    let echo = format!("ls /opt{}\r\n\x1b]7717;0\x07xo\r\n\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ ", crate::term::MARK_SH);
                    s.term.feed(echo.as_bytes(), 0.0);
                    s.chat.clear();
                    s.chat.push(ChatItem::user("Find out why the xo-proxy service won't start and fix it".into()));
                    let mut th = ChatItem::of(ItemKind::Thought);
                    th.text = "Start with the unit's status and its recent log, then look at what it depends on.".into();
                    s.chat.push(th);
                    let step = |name: &str, args: serde_json::Value, state: StepState, exit: Option<i32>, secs: f64, output: &str| {
                        let mut st = Step::new(ai::ToolCall { id: format!("demo-{name}-{secs}"), name: name.into(), args });
                        st.state = state;
                        st.exit = exit;
                        st.secs = secs;
                        st.output = output.into();
                        st.result = Some(output.into());
                        ChatItem::of(ItemKind::Step(Box::new(st)))
                    };
                    use serde_json::json;
                    s.chat.push(step("run_command", json!({"command": "systemctl status xo-proxy --no-pager -n 20"}), StepState::Failed, Some(3), 0.4,
                        "× xo-proxy.service - XO Proxy\n     Active: failed (Result: exit-code)\nDec 18 10:02:11 web-01 xo-proxy[812]: Error: listen EADDRINUSE: address already in use :::443"));
                    s.chat.push(step("run_command", json!({"command": "sudo ss -ltnp 'sport = :443'"}), StepState::Done, Some(0), 0.2,
                        "LISTEN 0 511 *:443 *:* users:((\"nginx\",pid=733,fd=6))"));
                    s.chat.push(step("run_command", json!({"command": "sudo apt-get install -y --only-upgrade xo-proxy", "wait_seconds": 60}), StepState::StillRunning, None, 60.0,
                        "Get:1 https://repo.example/xo stable/main amd64 xo-proxy 0.29.4 [48.2 MB]\nFetched 48.2 MB in 41s (1176 kB/s)\nUnpacking xo-proxy (0.29.4) over (0.29.1) ..."));
                    s.chat.push(step("wait", json!({"seconds": 120}), StepState::Done, Some(0), 37.0, "Setting up xo-proxy (0.29.4) ...\nProcessing triggers for systemd (255.4-1) ..."));
                    s.chat.push(step("send_input", json!({"key": "q"}), StepState::Done, None, 0.9, ""));
                    if live {
                        let mut st = Step::new(ai::ToolCall { id: "demo-live".into(), name: "run_command".into(), args: json!({"command": "sudo sed -i 's/^port = 443/port = 8443/' /etc/xo-proxy/config.toml && sudo systemctl restart xo-proxy"}) });
                        st.state = StepState::Approval;
                        s.chat.push(ChatItem::of(ItemKind::Step(Box::new(st))));
                        s.agent = Some(AgentRun { steps: 5, waiting_approval: true, ..AgentRun::new(String::new()) });
                    } else {
                        s.chat.push(step("run_command", json!({"command": "sudo sed -i 's/^port = 443/port = 8443/' /etc/xo-proxy/config.toml && sudo systemctl restart xo-proxy && systemctl is-active xo-proxy"}), StepState::Done, Some(0), 2.1, "active"));
                        s.chat.push(step("run_command", json!({"command": "curl -sk -o /dev/null -w '%{http_code}' https://localhost:8443/"}), StepState::Done, Some(0), 0.3, "200"));
                        s.chat.push(ChatItem::assistant("Fixed: nginx already had port 443, so I moved xo-proxy to 8443 (and upgraded it to 0.29.4). It's active and answers with HTTP 200 on https://localhost:8443/. Anything that connects to it on 443 now needs to use 8443.".into()));
                        s.chat.push(ChatItem::notice("This service doesn't accept fast mode for claude-opus-5-5, so it answered without it — an example of a long notice that has to wrap inside the panel."));
                    }
                    s.last_usage = Some((ai::Usage { input: 1840, output: 212, reasoning: 123, cached_tokens: 0 }, 2.4));
                }
            }
            Some("connect") => app.open_demo_connect(),
            Some("settings") => app.page = Page::Settings,
            // The title bar's update chip with its popover open: update-available,
            // update-downloading, update-ready, update-failed (update_ui.rs).
            Some(d) if d.starts_with("update-") => {
                app.updater.demo(d);
                app.demo_open = Some("update".into());
            }
            // Settings › Updates with a release waiting (settings-updates) or none (-none).
            Some(d @ ("settings-updates" | "settings-updates-none")) => {
                app.updater.demo(if d.ends_with("none") { "update-none" } else { "update-ready" });
                app.page = Page::Settings;
                crate::pages::select_settings_section(&cc.egui_ctx, "updates");
            }
            Some("history") => {
                app.threads.list = crate::threads::demo_list(&app.vault);
                app.page = Page::History;
            }
            // The sample session saved as a thread two hours ago, shown paused from the
            // sidebar (`paused`, `paused-reconnect` with Reconnect ▾ open) or resumed in a
            // new session (`resumed`).
            Some(d @ ("resumed" | "paused" | "paused-reconnect")) => {
                app.threads.list = crate::threads::demo_list(&app.vault);
                app.open_demo_session(&cc.egui_ctx);
                if let Some(old) = app.sessions.pop() {
                    let mut t = crate::threads::snapshot(&old, "demo", vault::now_secs() - 7500);
                    t.meta.updated = vault::now_secs() - 7200;
                    if d != "resumed" {
                        t.meta.id = app.threads.list[1].id.clone();
                        app.threads.list[1].title = t.meta.title.clone();
                        let id = app.new_id();
                        let mut s = Session::new(id, old.title.clone(), old.host_id.clone(), old.os_hint.clone(), false, dead_handle(), 1000);
                        s.status = Status::Paused;
                        s.address = old.address.clone();
                        app.sessions.push(s);
                        app.active = Active::Session(id);
                        app.restore_thread(id, t, false, &cc.egui_ctx);
                        if d == "paused-reconnect" {
                            egui::Popup::open_id(&cc.egui_ctx, egui::Id::unique(("reconnect_menu", id)));
                        }
                        return app;
                    }
                    let id = app.new_id();
                    let mut s = Session::new(id, old.title.clone(), old.host_id.clone(), old.os_hint.clone(), false, dead_handle(), 1000);
                    s.status = Status::Connected;
                    s.ever_connected = true;
                    s.address = old.address.clone();
                    app.sessions.push(s);
                    app.active = Active::Session(id);
                    app.restore_thread(id, t, true, &cc.egui_ctx);
                    if let Some(s) = app.session_mut(id) {
                        // As live: the conversation takes its place before the new shell's output.
                        crate::ai_timeline::anchor_items(s);
                        s.term.feed(b"Welcome to Ubuntu 24.04 LTS\r\n\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ ", 0.0);
                    }
                }
            }
            // Agent B: SFTP tab with sample data; Settings opened on a given section.
            Some("sftp") => app.open_demo_sftp(false, false),
            Some("sftp-editor") => app.open_demo_sftp(true, false),
            Some("sftp-review") => app.open_demo_sftp(true, true),
            // The Files page's host picker.
            Some("sftp-home") => app.active = Active::SftpHome,
            // Appearance with the interface font picker open (system fonts drawn in their own face).
            Some("settings-fonts") => {
                app.page = Page::Settings;
                crate::pages::select_settings_section(&cc.egui_ctx, "appearance");
                cc.egui_ctx.data_mut(|d| d.insert_temp(egui::Id::unique("termai_demo_open_select"), true));
            }
            Some(s) if s.starts_with("settings-") => {
                app.page = Page::Settings;
                crate::pages::select_settings_section(&cc.egui_ctx, &s["settings-".len()..]);
                if s == "settings-ai" {
                    let ai = &mut app.vault.settings.ai;
                    ai.openai_base_url = "http://127.0.0.1:8317/v1".into();
                    let ids = ["claude-haiku-4-5", "claude-opus-5-5", "claude-sonnet-4-5", "gemini-2.5-flash", "gemini-2.5-pro", "gpt-5", "gpt-5-codex", "gpt-5-mini", "qwen3-coder-plus"];
                    ai.take_model_list("http://127.0.0.1:8317/v1", ids.iter().map(|s| s.to_string()).collect());
                    ai.enabled_models = vec!["claude-opus-5-5".into(), "gpt-5".into(), "gemini-2.5-pro".into()];
                    ai.openai_model = "claude-opus-5-5".into();
                }
            }
            Some("snippets") => app.page = Page::Snippets,
            Some("keychain") => app.page = Page::Keychain,
            Some("forwarding") => app.page = Page::Forwarding,
            // Custom host icons (host_icons.rs): cards, the list view, and the editor's Icon row.
            Some(d @ ("hosts-icons" | "hosts-icons-list" | "host-editor-icon")) => {
                app.apply_demo_icons();
                // web-01 connected, db-primary connecting: the status dot over the icon.
                for (i, st) in [(0, Status::Connected), (2, Status::Connecting("Connecting…".into()))] {
                    let id = app.new_id();
                    let h = &app.vault.hosts[i];
                    let mut s = Session::new(id, h.title(), Some(h.id.clone()), h.os_hint.clone(), false, dead_handle(), 1000);
                    s.status = st;
                    app.sessions.push(s);
                }
                app.host_list_view = d == "hosts-icons-list";
                if d == "host-editor-icon" {
                    let h = app.vault.hosts[0].clone();
                    app.host_icon.for_host = Some(h.id.clone());
                    app.host_icon.url_open = true;
                    app.host_icon.url = "https://example.org/brand/logo.svg".into();
                    app.host_editor = Some((h, String::new(), false));
                }
            }
            Some("editor") => {
                let h = app.vault.hosts[0].clone();
                app.host_editor = Some((h, String::new(), false));
            }
            // Chrome / navigation demos (Agent A): palette, menus, tabs, toasts, selects.
            Some("select") => {
                let h = app.vault.hosts[0].clone();
                app.host_editor = Some((h, String::new(), false));
                cc.egui_ctx.data_mut(|d| d.insert_temp(egui::Id::unique("termai_demo_open_select"), true));
            }
            Some("palette") => app.palette = Some((String::new(), 0)),
            // Zoom HUD / title-bar chip popover (zoom.rs).
            Some(d @ ("zoom-hud" | "zoom-chip")) => {
                app.open_demo_session(&cc.egui_ctx);
                if d == "zoom-chip" && (app.vault.settings.ui_scale - 1.0).abs() < 0.004 && opts.zoom.is_none() {
                    app.vault.settings.ui_scale = 1.25;
                }
                app.demo_open = Some(d.to_string());
            }
            Some("palette-search") => {
                app.open_demo_session(&cc.egui_ctx);
                app.palette = Some(("web".into(), 0));
            }
            Some("palette-empty") => {
                app.open_demo_session(&cc.egui_ctx);
                app.palette = Some(("why is nginx failing".into(), 0));
            }
            // Several live threads in the sidebar (and saved ones under them).
            Some(d @ ("tabs" | "menu" | "toasts" | "rail" | "newthread" | "archive")) => {
                app.open_demo_session(&cc.egui_ctx);
                let id = app.new_id();
                let mut s = Session::new(id, "db-primary".into(), Some(app.vault.hosts[1 % app.vault.hosts.len()].id.clone()), "debian".into(), false, dead_handle(), 1000);
                s.status = Status::Connecting("Connecting…".into());
                app.sessions.push(s);
                let id = app.new_id();
                let mut s = Session::new(id, "Local · pwsh".into(), None, "windows".into(), true, dead_handle(), 1000);
                s.status = Status::Connected;
                s.thinking = true;
                s.chat.push(ChatItem::user("Clean up old Docker images".into()));
                app.sessions.push(s);
                let id = app.new_id();
                let mut s = Session::new(id, "staging-api-with-a-long-name".into(), None, "ubuntu".into(), false, dead_handle(), 1000);
                s.status = Status::Closed("Connection reset".into());
                app.sessions.push(s);
                app.active = Active::Session(app.sessions[0].id);
                app.vault.history = app.vault.hosts.iter().take(4).map(|h| vault::HistoryEntry { host_id: h.id.clone(), title: h.title(), when: 0 }).collect();
                app.threads.list = crate::threads::demo_list(&app.vault);
                if d == "archive" {
                    // The Archive open, and two saved threads picked for a bulk action.
                    app.archive_open = true;
                    app.thread_sel = vec!["demo-0".into(), "demo-2".into()];
                }
                if d == "newthread" {
                    app.active = Active::NewThread;
                    app.draft.text = "Find out why the backups on @db-primary stopped running last week".into();
                    app.draft.host = app.vault.hosts.get(2).map(|h| h.id.clone());
                }
                if d == "toasts" {
                    app.toast_success(&cc.egui_ctx, "Copied to the clipboard");
                    app.toast_info(&cc.egui_ctx, "Model: claude-opus-5-5");
                    app.toast_error(&cc.egui_ctx, "Could not save the vault: access denied (os error 5)");
                }
                if d == "rail" {
                    app.sidebar_collapsed = true;
                } else if d != "newthread" && d != "archive" {
                    app.demo_open = Some(d.to_string());
                }
            }
            _ => {}
        }
        // Any demo with the sample hosts' icons (palette, tabs, sftp…): TERMAI_DEMO_ICONS=1.
        if opts.demo.is_some() && std::env::var_os("TERMAI_DEMO_ICONS").is_some() {
            app.apply_demo_icons();
        }
        // An ssh:// link (the protocol handler): the saved host it names, else an unsaved one.
        let mut linked = false;
        match opts.ssh_url {
            Some(Ok(url)) if !demo => {
                let mut host = url.find_in(&app.vault.hosts).cloned().unwrap_or_else(|| url.to_host());
                // External ssh:// links must not auto-run a saved host's startup snippet.
                host.startup_snippet = None;
                app.connect_host(host, &cc.egui_ctx);
                linked = true;
            }
            Some(Err(e)) => app.toast_error(&cc.egui_ctx, format!("Couldn't open the link: {e}")),
            _ => {}
        }
        // `--cwd`: the first local shell starts there.
        let cwd = opts.cwd.filter(|d| {
            let ok = d.is_dir();
            if !ok {
                app.toast_error(&cc.egui_ctx, format!("Folder not found: {}", d.display()));
            }
            ok
        });
        // A normal launch opens straight into a local shell thread, like any terminal app
        // (without it: the New thread screen); `--cwd` always does.
        // Started by COM for a console session (handoff.rs): its tab is the only one.
        if !demo && !linked && !crate::handoff::embedded() && (cwd.is_some() || app.vault.settings.open_terminal_on_launch) && app.sessions.is_empty() {
            app.open_local_in(cwd, &cc.egui_ctx);
        }
        app
    }

    /// Gives the sample hosts the demo icons (host_icons::demo_icons; demos only).
    fn apply_demo_icons(&mut self) {
        let ids: Vec<String> = self.vault.hosts.iter().map(|h| h.id.clone()).collect();
        for (h, icon) in self.vault.hosts.iter_mut().zip(crate::host_icons::demo_icons(&ids)) {
            h.icon = icon;
        }
    }

    /// A palette, menu, popup or dialog is open: neither session pane gets keys.
    pub fn overlay_open(&self, ctx: &egui::Context) -> bool {
        self.palette.is_some() || self.password_prompt.is_some() || self.popup_was_open || ctx.any_popup_open()
    }

    /// Installs the interface / terminal fonts chosen in Settings › Appearance when they change.
    /// Follows the app theme: a glass theme makes the surfaces translucent and asks the
    /// system for a blurred backdrop; any other theme turns both off.
    fn apply_glass(&mut self, ctx: &egui::Context) {
        let tint = crate::term::theme_by_name(&self.vault.settings.theme).glass.map(|t| {
            // No backdrop to show: the tint is the whole background.
            if self.backdrop_window.is_some() {
                t
            } else {
                egui::Color32::from_rgb(t.r(), t.g(), t.b())
            }
        });
        if let Some(w) = self.backdrop_window {
            crate::glass::keep_native_caption_hidden(w, tint.is_some());
        }
        if self.glass_applied == Some(tint) {
            return;
        }
        style::set_glass(tint);
        style::apply_visuals(ctx);
        if let Some(w) = self.backdrop_window {
            crate::glass::set_backdrop(w, tint.is_some());
        }
        self.glass_applied = Some(tint);
    }

    fn apply_fonts(&mut self, ctx: &egui::Context) {
        let st = &self.vault.settings;
        let want = (st.ui_font.clone(), st.term_font.clone());
        if self.fonts_applied.as_ref() == Some(&want) {
            return;
        }
        // The default pair is what style::apply installed at start-up.
        if (self.fonts_applied.is_some() || want != Default::default())
            && !style::set_fonts(ctx, &want.0, &want.1) {
                self.toast(ctx, "Could not load the chosen font; using the built-in one");
            }
        self.fonts_applied = Some(want);
    }

    pub fn mark_dirty(&mut self, ctx: &egui::Context) {
        if self.demo {
            return;
        }
        let now = ctx.input(|i| i.time);
        self.dirty_at.get_or_insert(now);
    }

    /// Shows a toast; its kind (info / success / error) is guessed from the text.
    pub fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        let text = text.into();
        let kind = style::ToastKind::guess(&text);
        self.push_toast(ctx, kind, text);
    }
    /// An informational toast (fades after 4 s).
    pub fn toast_info(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.push_toast(ctx, style::ToastKind::Info, text.into());
    }
    /// A success toast (fades after 3 s).
    pub fn toast_success(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.push_toast(ctx, style::ToastKind::Success, text.into());
    }
    /// An error toast: stays until closed.
    pub fn toast_error(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.push_toast(ctx, style::ToastKind::Error, text.into());
    }
    fn push_toast(&mut self, ctx: &egui::Context, kind: style::ToastKind, text: String) {
        let at = ctx.input(|i| i.time);
        // The same message again just refreshes the existing toast.
        self.toasts.retain(|t| t.text != text);
        self.next_toast += 1;
        self.toasts.push(Toast { id: self.next_toast, kind, text, at });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        ctx.request_repaint();
    }

    pub(crate) fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    // ---------- Sessions ----------

    pub fn connect_host(&mut self, host: Host, ctx: &egui::Context) {
        let _ = self.connect_host_opt(host, None, ctx);
    }

    /// Connects (asking for the password first when none is saved), then carries on
    /// `resume` in the new session.
    pub fn connect_host_with(&mut self, host: Host, resume: Option<Box<crate::threads::Saved>>, ctx: &egui::Context) {
        let _ = self.connect_host_opt(host, resume, ctx);
    }

    /// Like [`connect_host_with`], returning the newly created session id (or `None`
    /// when a password prompt was opened instead of starting a session immediately).
    pub fn connect_host_opt(&mut self, host: Host, resume: Option<Box<crate::threads::Saved>>, ctx: &egui::Context) -> Option<u64> {
        let has_key = host.key_id.as_ref().map(|k| self.vault.keys.iter().any(|x| &x.id == k)).unwrap_or(false);
        let saved_pw = if self.demo {
            None
        } else {
            match vault::secret_get(&format!("host:{}", host.id)) {
                Ok(p) => p,
                Err(e) => {
                    self.toast(ctx, format!("Saved password unavailable: {e}"));
                    None
                }
            }
        };
        let locked = host.key_id.as_ref().and_then(|id| self.vault.keys.iter().find(|k| &k.id == id)).and_then(|k| match &k.problem {
            Some(p) if k.private_key.is_empty() => Some(format!("Key “{}” can't be used: {p}", k.label)),
            _ => None,
        });
        if let Some(msg) = locked {
            self.toast(ctx, msg);
        }
        if !has_key && saved_pw.is_none() && !session::agent_available() {
            self.password_prompt = Some(PasswordPrompt {
                host,
                password: String::new(),
                save: true,
                resume,
                pending_forward: None,
                pending_sftp: false,
                rebind_sftp: None,
                pending_queue: (Vec::new(), false),
            });
            return None;
        }
        let sid = self.start_ssh(host, saved_pw, ctx);
        if let Some(t) = resume {
            self.restore_thread(sid, *t, true, ctx);
        }
        Some(sid)
    }

    fn ssh_target(&self, host: &Host, password: Option<String>) -> session::SshTarget {
        let key = host.key_id.as_ref().and_then(|k| self.vault.keys.iter().find(|x| &x.id == k));
        let passphrase = key.and_then(|k| vault::secret_get(&format!("key:{}", k.id)).ok().flatten());
        session::SshTarget {
            host: host.address.trim().to_string(),
            port: host.port,
            auth: session::Auth {
                username: if host.username.trim().is_empty() { "root".into() } else { host.username.trim().to_string() },
                password,
                private_key: key.map(|k| k.private_key.clone()),
                passphrase,
                use_agent: session::agent_available(),
                forward_agent: host.forward_agent,
            },
            keepalive_secs: host.keepalive_secs,
        }
    }

    /// Opens an SSH session tab; returns its id.
    pub fn start_ssh(&mut self, host: Host, password: Option<String>, ctx: &egui::Context) -> u64 {
        let target = self.ssh_target(&host, password);
        let jump = host
            .jump_host
            .as_ref()
            .and_then(|j| self.vault.hosts.iter().find(|h| &h.id == j).cloned())
            .map(|jh| {
                let pw = vault::secret_get(&format!("host:{}", jh.id)).ok().flatten();
                self.ssh_target(&jh, pw)
            });
        let startup = host
            .startup_snippet
            .as_ref()
            .and_then(|s| self.vault.snippets.iter().find(|x| &x.id == s))
            .map(|s| s.script.clone());
        let params = session::ConnectParams {
            target,
            jump,
            cols: 80,
            rows: 24,
            known_hosts: self.vault.known_hosts.clone(),
            env: host.env.clone(),
            startup,
        };
        let handle = session::start_ssh(params, ctx.clone());
        let id = self.new_id();
        let title = host.title();
        self.sessions.push(Session::new(id, title, Some(host.id.clone()), host.os_hint.clone(), false, handle, self.vault.settings.scrollback));
        if let Some(s) = self.sessions.last_mut() {
            s.address = format!("{}:{}", host.address.trim(), host.port);
            s.agent_mode = self.vault.settings.ai.default_agent_mode;
        }
        self.active = Active::Session(id);
        if let Some(h) = self.vault.hosts.iter_mut().find(|h| h.id == host.id) {
            h.last_connected = Some(vault::now_secs());
        }
        self.vault.history.insert(0, vault::HistoryEntry { host_id: host.id.clone(), title: host.title(), when: vault::now_secs() });
        self.vault.history.truncate(200);
        self.mark_dirty(ctx);
        id
    }

    /// Opens a local shell tab; returns its id.
    pub fn open_local(&mut self, ctx: &egui::Context) -> u64 {
        self.open_local_in(None, ctx)
    }

    /// Opens a local shell tab that starts in `cwd` (home when None); returns its id.
    pub fn open_local_in(&mut self, cwd: Option<std::path::PathBuf>, ctx: &egui::Context) -> u64 {
        let shell = self.vault.settings.local_shell.clone();
        let handle = session::start_local(&shell, cwd.as_deref(), 120, 32, ctx.clone());
        let id = self.new_id();
        let name = std::path::Path::new(shell.split_whitespace().next().unwrap_or("shell"))
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Local".into());
        let mut s = Session::new(id, format!("Local · {name}"), None, std::env::consts::OS.to_string(), true, handle, self.vault.settings.scrollback);
        s.status = Status::Connecting("Starting…".into());
        s.agent_mode = self.vault.settings.ai.default_agent_mode;
        self.sessions.push(s);
        self.active = Active::Session(id);
        id
    }

    /// A sample session with canned output and AI conversation (for --demo session).
    pub(crate) fn open_demo_session(&mut self, ctx: &egui::Context) {
        let (cmd, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (_tx, events) = std::sync::mpsc::channel();
        let handle = SessionHandle { cmd, events, ssh: Arc::new(Mutex::new(None)), remote_forwards: Arc::new(Mutex::new(HashMap::new())) };
        let id = self.new_id();
        let mut s = Session::new(id, "web-01".into(), Some(self.vault.hosts[0].id.clone()), "ubuntu".into(), false, handle, 1000);
        s.status = Status::Connected;
        s.ever_connected = true;
        s.address = "10.0.1.11:22".into();
        crate::termview::demo_session(&mut s); // blocks, pinned editor (termview.rs)
        if std::env::var("TERMAI_DEMO_TERM").is_ok_and(|v| v == "docker") {
            // The terminal alone (table output, symbols, box drawing).
            s.suggestion = None;
            self.sessions.push(s);
            self.active = Active::Session(id);
            return;
        }
        s.chat.push(ChatItem::user("Find out why nginx won't restart and fix it".into()));
        s.chat.push(ChatItem::notice("Claude Code is working in this session"));
        s.chat.push(ChatItem::of(ItemKind::Plan(vec![
            ("Check the nginx config".into(), "completed".into()),
            ("Fix the broken directive".into(), "in_progress".into()),
            ("Restart nginx and verify".into(), "pending".into()),
        ])));
        let mut t = ChatItem::of(ItemKind::Tool {
            id: "t1".into(),
            tool: "execute".into(),
            status: "completed".into(),
            detail: "$ sudo nginx -t\nnginx: [emerg] unknown directive \"proxy_pas\" in /etc/nginx/sites-enabled/app:14\nnginx: configuration file /etc/nginx/nginx.conf test failed".into(),
            terminal: None,
        });
        t.text = "sudo nginx -t".into();
        s.chat.push(t);
        s.chat.push(ChatItem::assistant("Line 14 of `/etc/nginx/sites-enabled/app` has a typo: `proxy_pas` should be `proxy_pass`. I'll fix it and test again.".into()));
        s.chat.push(ChatItem::of(ItemKind::Permission {
            request: serde_json::Value::Null,
            title: "Edit /etc/nginx/sites-enabled/app".into(),
            command: "sed -i 's/proxy_pas /proxy_pass /' /etc/nginx/sites-enabled/app".into(),
            options: vec![
                crate::acp::PermOption { id: "a".into(), name: "Allow".into(), kind: "allow_once".into() },
                crate::acp::PermOption { id: "b".into(), name: "Always allow".into(), kind: "allow_always".into() },
                crate::acp::PermOption { id: "c".into(), name: "Deny".into(), kind: "reject_once".into() },
            ],
            answered: None,
            file: None,
            web: false,
        }));
        s.agent_mode = true;
        s.acp_name = "Claude Code".into();
        // What Claude Code offers over ACP (sample values for the demo).
        let ch = |id: &str, name: &str, d: &str| crate::acp::Choice { id: id.into(), name: name.into(), description: d.into() };
        s.acp_controls = crate::acp::Controls {
            modes: vec![
                ch("default", "Default", "Asks before edits and commands"),
                ch("acceptEdits", "Accept edits", "Edits files without asking"),
                ch("plan", "Plan mode", "Plans without changing anything"),
                ch("bypassPermissions", "Bypass permissions", "Never asks"),
            ],
            mode: "default".into(),
            models: vec![ch("opus", "Opus", "Most capable"), ch("sonnet", "Sonnet", "Fast and capable"), ch("haiku", "Haiku", "Fastest")],
            model: "opus".into(),
            // As @agentclientprotocol/claude-agent-acp offers them: effort (thought_level) and Fast mode (speed).
            options: vec![
                crate::acp::ConfigOption {
                    id: "effort".into(),
                    name: "Effort".into(),
                    description: "Available effort levels for this model".into(),
                    category: "thought_level".into(),
                    current: "high".into(),
                    choices: vec![ch("low", "Low", ""), ch("medium", "Medium", ""), ch("high", "High", ""), ch("xhigh", "Extra high", ""), ch("max", "Max", "")],
                },
                crate::acp::ConfigOption {
                    id: "fast".into(),
                    name: "Fast mode".into(),
                    description: "Faster responses on supported models".into(),
                    category: "speed".into(),
                    current: "off".into(),
                    choices: vec![ch("off", "Off", ""), ch("on", "On", "")],
                },
            ],
        };
        s.acp_commands = vec![
            crate::acp::SlashCommand { name: "compact".into(), description: "Summarise the conversation to free up context".into(), hint: "instructions".into() },
            crate::acp::SlashCommand { name: "review".into(), description: "Review the changes".into(), hint: String::new() },
        ];
        s.acp_usage = Some((46_000, 200_000, Some("0.42 USD".into())));
        self.vault.settings.ai.effort = "high".into();
        self.vault.settings.ai.agent_engine = "claude-code".into();
        s.suggestion = Some(Suggestion { command: "sudo du -xh / --max-depth=1 | sort -rh | head -n 10".into(), prompt: "what is using my disk".into() });
        self.sessions.push(s);
        self.active = Active::Session(id);
        let _ = ctx;
    }

    pub fn session_mut(&mut self, id: u64) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn close_session(&mut self, id: u64) {
        if let Some((title, count)) = self
            .sessions
            .iter()
            .find(|s| s.id == id && !s.chat_queue.is_empty())
            .map(|s| (s.title.clone(), s.chat_queue.len()))
        {
            crate::pages::ask_close_session(&self.ctx, id, title, count);
            return;
        }
        self.close_session_now(id);
    }

    /// Closes a session tab unconditionally (after confirmation, or during reconnect/archive).
    pub(crate) fn close_session_now(&mut self, id: u64) {
        self.save_thread_if_changed(id);
        self.keep_session_draft(id);
        if let Some(pos) = self.sessions.iter().position(|s| s.id == id) {
            let s = self.sessions.remove(pos);
            let _ = s.handle.cmd.send(SessionCmd::Close);
            for f in self.sftps.iter().filter(|f| f.session_id == id) {
                f.cancel_all_jobs();
            }
            self.sftps.retain(|f| f.session_id != id);
            crate::agent_files::forget_sftp_for(id);
            if self.active == Active::Session(id) || self.active == Active::Sftp(id) {
                let live = |s: &&Session| s.paused.is_none();
                let prev = self.sessions[..pos.min(self.sessions.len())].iter().rev().find(live).or_else(|| self.sessions.iter().find(live));
                self.active = prev.map(|s| Active::Session(s.id)).unwrap_or(Active::NewThread);
            }
        }
    }

    /// A new connection (or local shell) in place of this session, carrying on its thread.
    pub fn reconnect(&mut self, id: u64, ctx: &egui::Context) {
        self.reconnect_on(id, None, ctx);
    }

    /// Reconnect ▾: carries this SSH thread on somewhere else than its host's saved
    /// address (a VM that came back with another IP), or on another saved host.
    pub fn reconnect_to(&mut self, id: u64, to: ReconnectTo, ctx: &egui::Context) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else { return };
        let host = match to {
            ReconnectTo::Host(hid) => self.vault.hosts.iter().find(|h| h.id == hid).cloned(),
            ReconnectTo::Address { address, port, save } => {
                let Some(h) = s.host_id.as_ref().and_then(|hid| self.vault.hosts.iter_mut().find(|h| &h.id == hid)) else { return };
                if save {
                    h.address = address;
                    h.port = port.unwrap_or(h.port);
                    let h = h.clone();
                    self.mark_dirty(ctx);
                    Some(h)
                } else {
                    Some(Host { address, port: port.unwrap_or(h.port), ..h.clone() })
                }
            }
        };
        if let Some(h) = host {
            self.reconnect_on(id, Some(h), ctx);
        }
    }

    /// Reconnects to `to`, else to the session's own host (or a new local shell).
    fn reconnect_on(&mut self, id: u64, to: Option<Host>, ctx: &egui::Context) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else { return };
        if s.paused.is_some() {
            self.wake_thread(id, None, to, ctx);
            return;
        }
        // A handed-over console program can't be started again: no fresh PowerShell in its place.
        let local = s.is_local && !s.handoff && to.is_none();
        let host = to.or_else(|| s.host_id.as_ref().and_then(|h| self.vault.hosts.iter().find(|x| &x.id == h).cloned()));
        if !local && host.is_none() {
            return;
        }
        let was_busy = self.sessions.iter().find(|s| s.id == id).is_some_and(crate::ai_bar::busy);
        let was_queue_paused = self.sessions.iter().find(|s| s.id == id).is_some_and(|s| s.chat_queue_paused);
        self.stop_agent(id);
        self.save_thread_if_changed(id);
        // Preserve queued follow-up messages (and paused state) across reconnects.
        let saved_queue = self.session_mut(id).map(|s| std::mem::take(&mut s.chat_queue)).unwrap_or_default();
        let saved_queue_paused = !saved_queue.is_empty() && (was_queue_paused || was_busy);
        let thread = self.sessions.iter().find(|s| s.id == id).and_then(|s| {
            let tid = s.thread.id.as_ref().filter(|_| crate::threads::worth_keeping(s))?;
            Some(Box::new(crate::threads::snapshot(s, tid, s.thread.created)))
        });
        // Preserve open SFTP panes and editor tabs across SSH reconnects.
        let was_sftp_active = self.active == Active::Sftp(id);
        let mut rebound_sftps = Vec::new();
        if host.is_some() {
            let mut i = 0;
            while i < self.sftps.len() {
                if self.sftps[i].session_id == id {
                    rebound_sftps.push(self.sftps.remove(i));
                } else {
                    i += 1;
                }
            }
        }
        self.close_session_now(id);
        match host {
            Some(host) => match self.connect_host_opt(host, thread, ctx) {
                Some(new_sid) => {
                    if !saved_queue.is_empty() {
                        if let Some(ns) = self.session_mut(new_sid) {
                            ns.chat_queue = saved_queue;
                            ns.chat_queue_paused = saved_queue_paused;
                        }
                    }
                    if let Some(new_ssh) = self.sessions.iter().find(|s| s.id == new_sid).map(|s| s.handle.ssh.clone()) {
                        for mut f in rebound_sftps {
                            f.rebind_session(new_sid, new_ssh.clone());
                            self.sftps.push(f);
                        }
                        if was_sftp_active && self.sftps.iter().any(|f| f.session_id == new_sid) {
                            self.active = Active::Sftp(new_sid);
                        }
                    }
                }
                None => {
                    if !saved_queue.is_empty() {
                        if let Some(pp) = self.password_prompt.as_mut() {
                            pp.pending_queue = (saved_queue, saved_queue_paused);
                        }
                    }
                    if !rebound_sftps.is_empty() {
                        for f in rebound_sftps {
                            f.cancel_all_jobs();
                            self.sftps.push(f);
                        }
                        if let Some(pp) = self.password_prompt.as_mut() {
                            pp.rebind_sftp = Some(id);
                        }
                        if was_sftp_active {
                            self.active = Active::Sftp(id);
                        }
                    }
                }
            },
            None => {
                let sid = self.open_local(ctx);
                if let Some(t) = thread {
                    self.restore_thread(sid, *t, true, ctx);
                }
                if !saved_queue.is_empty() {
                    if let Some(ns) = self.session_mut(sid) {
                        ns.chat_queue = saved_queue;
                        ns.chat_queue_paused = saved_queue_paused;
                    }
                }
            }
        }
    }

    pub fn send_to(&mut self, id: u64, bytes: Vec<u8>) {
        if let Some(s) = self.session_mut(id) {
            // A paused thread has no shell (run_command and send_chat carry it on).
            if s.paused.is_some() {
                return;
            }
            if bytes.contains(&b'\r') {
                s.enter_mark = Some((s.term.mark(), s.term.last_output));
                s.error_hint = None;
                s.thread.used = true;
            }
            let _ = s.handle.cmd.send(SessionCmd::Data(bytes));
        }
    }

    pub fn run_command(&mut self, id: u64, cmd: &str) {
        if self.sessions.iter().any(|s| s.id == id && s.paused.is_some()) {
            let ctx = self.ctx.clone();
            self.wake_thread(id, Some(crate::threads::Queued::Command(cmd.trim_end().to_string())), None, &ctx);
            return;
        }
        let mut b = cmd.trim_end().as_bytes().to_vec();
        b.push(b'\r');
        self.send_to(id, b);
    }

    pub fn open_sftp(&mut self, id: u64, ctx: &egui::Context) {
        if self.sftps.iter().any(|f| f.session_id == id) {
            self.active = Active::Sftp(id);
            return;
        }
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else { return };
        let ssh = s.handle.ssh.lock().unwrap().clone();
        let title = s.title.clone();
        match ssh {
            Some(ssh) => {
                self.sftps.push(SftpView::open(id, title, ssh, ctx.clone()));
                self.active = Active::Sftp(id);
            }
            None => self.toast(ctx, "SFTP needs a connected SSH session."),
        }
    }

    /// Opens SFTP for a saved host: reuses a connected session, or connects first
    /// (carrying the request through the password prompt when one is needed).
    pub fn open_sftp_for_host(&mut self, host: Host, ctx: &egui::Context) {
        if let Some(id) = self.sessions.iter().find(|s| s.host_id.as_deref() == Some(host.id.as_str()) && s.status == Status::Connected).map(|s| s.id) {
            self.open_sftp(id, ctx);
            return;
        }
        match self.connect_host_opt(host, None, ctx) {
            Some(id) => {
                if !self.pending_sftp.contains(&id) {
                    self.pending_sftp.push(id);
                }
            }
            None => {
                if let Some(pp) = self.password_prompt.as_mut() {
                    pp.pending_sftp = true;
                }
            }
        }
    }

    pub fn start_forward(&mut self, rule: vault::PortForward, ctx: &egui::Context) {
        let sid = self
            .sessions
            .iter()
            .find(|s| s.host_id.as_deref() == Some(rule.host_id.as_str()) && s.status == Status::Connected)
            .map(|s| s.id);
        match sid {
            Some(sid) => self.start_forward_on(sid, rule, ctx),
            None => {
                let Some(host) = self.vault.hosts.iter().find(|h| h.id == rule.host_id).cloned() else {
                    self.toast(ctx, "Pick a host for this rule first.");
                    return;
                };
                self.forward_status.insert(rule.id.clone(), "Connecting…".into());
                match self.connect_host_opt(host, None, ctx) {
                    Some(sid) => {
                        self.pending_forwards.push((sid, rule));
                    }
                    None => {
                        if let Some(pp) = self.password_prompt.as_mut() {
                            pp.pending_forward = Some(rule);
                        }
                    }
                }
                self.active = Active::Vault;
            }
        }
    }

    fn start_forward_on(&mut self, sid: u64, rule: vault::PortForward, ctx: &egui::Context) {
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) else { return };
        let Some(ssh) = s.handle.ssh.lock().unwrap().clone() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = session::start_forward(ssh, s.handle.remote_forwards.clone(), rule.clone(), tx, ctx.clone());
        s.forwards.insert(rule.id.clone(), stop);
        // Forward status messages come on their own channel; fold them into the session's events.
        let id = rule.id.clone();
        let ctx2 = ctx.clone();
        let statuses = self.forward_status_sink();
        std::thread::spawn(move || {
            while let Ok(SessionEvent::ForwardStatus(_, msg)) = rx.recv() {
                statuses.lock().unwrap().push((id.clone(), msg));
                ctx2.request_repaint();
            }
        });
    }

    fn forward_status_sink(&self) -> Arc<Mutex<Vec<(String, String)>>> {
        FORWARD_SINK.get_or_init(|| Arc::new(Mutex::new(vec![]))).clone()
    }

    pub fn stop_forward(&mut self, rule_id: &str) {
        for s in &mut self.sessions {
            if let Some(stop) = s.forwards.remove(rule_id) {
                let _ = stop.send(());
            }
        }
        self.forward_status.insert(rule_id.to_string(), "Stopped".into());
    }

    pub fn forward_running(&self, rule_id: &str) -> bool {
        self.sessions.iter().any(|s| s.forwards.contains_key(rule_id))
    }

    // ---------- AI ----------

    pub fn ai_context(&self, s: &Session) -> ai::SessionContext {
        let st = &self.vault.settings.ai;
        ai::SessionContext {
            host: if st.send_host_details || s.is_local { s.title.clone() } else { "a remote server".into() },
            os_hint: s.os_hint.clone(),
            shell: if s.is_local { "a local shell".into() } else { "an SSH session".into() },
            screen: crate::credentials::redact(&s.term.context_text(st.context_lines, vault::CONTEXT_MAX_CHARS)).into_owned(),
            autonomy: st.autonomy.clone(),
            threads: self.cross_wanted(s),
        }
    }

    pub fn ask_ai(&mut self, sid: u64, mode: ai::Mode, history: Vec<Msg>, purpose: AiPurpose, ctx: &egui::Context) {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.ai_jobs.insert(ticket, (sid, purpose));
        let sctx = match self.sessions.iter().find(|s| s.id == sid) {
            Some(s) => {
                let mut c = self.ai_context(s);
                if let (ai::Mode::Agent, Some(a)) = (mode, s.agent.as_ref()) {
                    c.screen = a.screen.clone();
                }
                c
            }
            None => ai::SessionContext { host: "no session".into(), os_hint: String::new(), shell: "a shell".into(), screen: String::new(), autonomy: self.vault.settings.ai.autonomy.clone(), threads: false },
        };
        let ai_cfg = crate::policy::get().effective(&self.vault.settings.ai);
        let budget = ai::model_context_budget(ai_cfg.current_model());
        let mut history = history;
        if matches!(mode, ai::Mode::Agent | ai::Mode::Chat) {
            // Long agent runs or chats: compact old step output / history to stay within
            // the model's context budget (system prompt, tools and screen text take a share).
            let fixed = (sctx.screen.len() + if mode == ai::Mode::Agent { 8_000 } else { 2_000 }) / 4;
            let limit = budget.saturating_sub(fixed).max(2_000);
            let c = if mode == ai::Mode::Agent {
                ai::compact_history(&mut history, limit)
            } else {
                ai::compact_chat_history(&mut history, limit)
            };
            if ai::compaction_news(sid, c) {
                if let Some(s) = self.session_mut(sid) {
                    let what = if mode == ai::Mode::Agent { "older step output" } else { "older conversation history" };
                    s.chat.push(ChatItem::notice(format!(
                        "Compacted {what} to stay within the model's context (about {}k → {}k tokens).",
                        (c.before + fixed + 500) / 1000,
                        (c.after + fixed + 500) / 1000
                    )));
                }
            }
        }
        ai::ask(self.vault.settings.ai.clone(), mode, sctx, history, ticket, self.ai_tx.clone(), ctx.clone());
    }

    pub fn chat_history(s: &Session) -> Vec<Msg> {
        Self::chat_history_items(&s.chat, s.is_local)
    }

    /// The conversation as the model gets it. `local`: the session is on this computer
    /// (attachments then come with the path they are kept at).
    pub fn chat_history_items(chat: &[ChatItem], local: bool) -> Vec<Msg> {
        let mut out = vec![];
        for c in chat {
            match &c.kind {
                ItemKind::Message | ItemKind::Nudge => {
                    let (text, media) = crate::attach::compose(&c.text, &c.files, local);
                    // The other threads it mentions: what the model is told about them.
                    let text = crate::mentions::compose(&text, &c.refs);
                    // From another thread's agent: the model is told who is speaking.
                    let text = match &c.via {
                        Some(p) => format!("{}{text}", p.preamble()),
                        None => text,
                    };
                    out.push(Msg { media, ..Msg::new(c.role, text) });
                }
                ItemKind::Step(st) => {
                    out.push(Msg::calling(c.text.clone(), vec![st.call.clone()]));
                    // Every call needs an answer, also when the person stopped the agent.
                    let r = st.result.clone().unwrap_or_else(|| match st.state {
                        StepState::Approval => STOPPED_AT_APPROVAL.to_string(),
                        _ => STOPPED_RUNNING.to_string(),
                    });
                    out.push(Msg::result(st.call.id.clone(), r));
                }
                _ => {}
            }
        }
        out
    }

    pub fn send_chat(&mut self, sid: u64, text: String, ctx: &egui::Context) {
        self.send_chat_via(sid, text, None, ctx);
    }

    /// [`send_chat`], or a message from another thread's agent (`via`: shown as its
    /// prompt, and the AI is told who is speaking; crosstalk.rs).
    pub(crate) fn send_chat_via(&mut self, sid: u64, text: String, via: Option<crate::crosstalk::Peer>, ctx: &egui::Context) {
        let engine = crate::policy::get().engine(&self.vault.settings.ai.agent_engine).to_string();
        // The threads it @-mentions (the person's messages only), looked up now.
        let refs = if via.is_none() { self.take_mention_refs(sid, &text) } else { vec![] };
        let Some(s) = self.session_mut(sid) else { return };
        if text.trim().is_empty() && s.chat_attach.is_empty() {
            // Not sent: the mentions wait for the next try.
            s.chat_refs = refs;
            return;
        }
        // A paused thread: reconnect, then send it.
        if s.paused.is_some() {
            s.chat_refs = refs;
            let then = match via {
                Some(p) => crate::threads::Queued::From(p, text),
                None => crate::threads::Queued::Prompt(text),
            };
            self.wake_thread(sid, Some(then), None, ctx);
            return;
        }
        let acp_engine = s.agent_mode && engine != "builtin";
        // Local commands show in the timeline and run immediately without queuing or
        // turning a paused run into Chat.
        s.ai_hidden = false;
        let stop_for_chat = !s.agent_mode && s.agent.is_some();
        if let Some(rest) = text.trim().strip_prefix('/').filter(|_| via.is_none()) {
            let (name, arg) = rest.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((rest, ""));
            let agent_has = acp_engine && s.acp_commands.iter().any(|c| c.name == name);
            if !agent_has && self.builtin_slash(sid, name, arg, ctx) {
                return;
            }
        }
        let Some(s) = self.session_mut(sid) else { return };
        if via.is_some() && s.thinking {
            return;
        }
        // Steering when paused waiting for approval or permission.
        let waiting_builtin = s.agent.as_ref().is_some_and(|a| a.waiting_approval);
        let waiting_acp = crate::ai_panel::pending_permission(s).is_some();
        if via.is_none() && waiting_acp {
            if let Some(c) = s.acp.as_ref() {
                c.cancel();
                for item in s.chat.iter_mut() {
                    if let ItemKind::Permission { request, answered: answered @ None, .. } = &mut item.kind {
                        c.answer_permission(request, None);
                        *answered = Some("Cancelled".into());
                    }
                }
            }
            if s.thinking {
                let files = std::mem::take(&mut s.chat_attach);
                s.chat_queue.insert(0, QueuedMsg { text, files, refs, agent_mode: s.agent_mode });
                s.chat_queue_paused = false;
                return;
            }
        }
        let has_queued = !s.chat_queue.is_empty();
        // Switched to Chat while the built-in agent was still on a goal: that run ends
        // here when nothing else is queued, or the chat answer would be taken as its final
        // summary. When messages are already queued, append in FIFO order so this message
        // cannot jump ahead of earlier queued items.
        if stop_for_chat && !has_queued {
            self.stop_agent(sid);
        } else if via.is_none() && ((stop_for_chat && has_queued) || (!waiting_builtin && (s.thinking || s.agent.is_some()))) {
            // Busy (Chat thinking, built-in Agent working, or ACP agent working):
            // queue the follow-up instead of dropping it.
            let files = std::mem::take(&mut s.chat_attach);
            s.chat_queue.push(QueuedMsg { text, files, refs, agent_mode: s.agent_mode });
            s.chat_queue_paused = false;
            return;
        }
        let Some(s) = self.session_mut(sid) else { return };
        let agent_mode = s.agent_mode;
        if s.chat_queue.is_empty() {
            s.chat_queue_paused = false;
        }
        let files = std::mem::take(&mut s.chat_attach);
        self.dispatch_chat_message(sid, text, via, files, refs, agent_mode, engine, ctx);
    }

    /// Dispatches a message directly into ACP or the built-in AI using `agent_mode`
    /// without mutating the session's UI mode toggle.
    #[allow(clippy::too_many_arguments)]
    fn dispatch_chat_message(
        &mut self,
        sid: u64,
        text: String,
        via: Option<crate::crosstalk::Peer>,
        files: Vec<crate::attach::Attachment>,
        refs: Vec<crate::mentions::ThreadRef>,
        agent_mode: bool,
        engine: String,
        ctx: &egui::Context,
    ) {
        let Some(s) = self.session_mut(sid) else { return };
        let acp_engine = agent_mode && engine != "builtin";
        // Chat with the built-in AI while a coding agent's session is open: the agent
        // gets these turns with its next prompt (send_acp).
        if !acp_engine && s.acp.is_some() && s.acp_prompted && s.acp_gap.is_none() {
            s.acp_gap = Some(s.chat.len());
        }
        if acp_engine {
            self.send_acp(sid, text, engine, via, files, refs, None, ctx);
            return;
        }
        let plan = self.vault.settings.ai.autonomy == "plan";
        let lines = self.vault.settings.ai.context_lines;
        let Some(s) = self.session_mut(sid) else { return };
        let mut item = ChatItem::user(text);
        item.via = via;
        item.files = files;
        item.refs = refs;
        s.chat.push(item);
        s.thinking = true;
        // A new turn of the built-in agent: its archive searches start again.
        s.begin_agent_turn();
        let mode = if agent_mode && plan {
            ai::Mode::Plan
        } else if agent_mode {
            let screen = crate::credentials::redact(&s.term.context_text(lines, vault::CONTEXT_MAX_CHARS)).into_owned();
            s.agent = Some(AgentRun::new(screen));
            ai::Mode::Agent
        } else {
            ai::Mode::Chat
        };
        let hist = Self::chat_history(s);
        self.ask_ai(sid, mode, hist, AiPurpose::Chat, ctx);
    }

    /// Sends one previously queued message, preserving its queued mode, attachments and mentions
    /// without overwriting the user's current `s.agent_mode` toggle.
    pub(crate) fn send_queued_msg(&mut self, sid: u64, msg: QueuedMsg, ctx: &egui::Context) {
        let engine = crate::policy::get().engine(&self.vault.settings.ai.agent_engine).to_string();
        if let Some(s) = self.session_mut(sid) {
            s.ai_hidden = false;
        }
        self.dispatch_chat_message(sid, msg.text, None, msg.files, msg.refs, msg.agent_mode, engine, ctx);
    }

    /// Auto-drains the next queued follow-up message for any session that is now idle.
    pub(crate) fn drain_chat_queues(&mut self, ctx: &egui::Context) {
        let ready: Vec<(u64, QueuedMsg)> = self
            .sessions
            .iter_mut()
            .filter(|s| {
                !s.thinking
                    && s.agent.is_none()
                    && s.paused.is_none()
                    && s.cred.is_none()
                    && !s.chat_queue_paused
                    && !s.chat_queue.is_empty()
                    && crate::ai_panel::pending_permission(s).is_none()
            })
            .map(|s| (s.id, s.chat_queue.remove(0)))
            .collect();
        for (sid, msg) in ready {
            self.send_queued_msg(sid, msg, ctx);
        }
    }

    /// Clears all queued follow-up messages for a session.
    pub fn clear_chat_queue(&mut self, sid: u64) {
        if let Some(s) = self.session_mut(sid) {
            s.chat_queue.clear();
            s.chat_queue_paused = false;
        }
    }

    /// Removes one queued follow-up message by index.
    pub fn queue_remove(&mut self, sid: u64, idx: usize) {
        if let Some(s) = self.session_mut(sid) {
            if idx < s.chat_queue.len() {
                s.chat_queue.remove(idx);
                if s.chat_queue.is_empty() {
                    s.chat_queue_paused = false;
                }
            }
        }
    }

    /// Moves a queued follow-up message one slot earlier in the queue.
    pub fn queue_move_up(&mut self, sid: u64, idx: usize) {
        if let Some(s) = self.session_mut(sid) {
            if idx > 0 && idx < s.chat_queue.len() {
                s.chat_queue.swap(idx, idx - 1);
            }
        }
    }

    /// Pulls a queued follow-up message back into the composer for editing.
    pub fn queue_edit(&mut self, sid: u64, idx: usize) {
        if let Some(s) = self.session_mut(sid) {
            if idx >= s.chat_queue.len() {
                return;
            }
            let q = s.chat_queue.remove(idx);
            if s.chat_queue.is_empty() {
                s.chat_queue_paused = false;
            }
            if s.chat_input.trim().is_empty() {
                s.chat_input = q.text;
            } else if !q.text.trim().is_empty() {
                let existing = std::mem::take(&mut s.chat_input);
                s.chat_input = format!("{}\n{existing}", q.text);
            }
            s.chat_attach.extend(q.files);
            s.chat_refs.extend(q.refs);
            crate::ai_bar::focus_composer(s);
        }
    }

    /// Resumes a paused queue and drains immediately if the session is idle.
    pub fn queue_send_now(&mut self, sid: u64, ctx: &egui::Context) {
        if let Some(s) = self.session_mut(sid) {
            s.chat_queue_paused = false;
        }
        self.drain_chat_queues(ctx);
    }

    /// Compacts older conversation turns/outputs in `s.chat` (moving older entries to
    /// `chat_archive` so they remain visible in the timeline) while inserting a concise
    /// context note for the model. Returns `(before_tokens, after_tokens)` when compacted.
    pub(crate) fn compact_session_chat(s: &mut Session) -> Option<(usize, usize)> {
        if crate::ai_bar::busy(s) || s.agent.is_some() {
            return None;
        }
        let mut hist = Self::chat_history(s);
        let c = ai::force_compact(&mut hist);
        if !c.happened() {
            return None;
        }
        // Apply any trimmed/folded tool results back onto remaining Step items.
        let mut results_by_id: HashMap<String, String> = HashMap::new();
        for m in &hist {
            if let Some(id) = &m.tool_id {
                results_by_id.insert(id.clone(), m.text.clone());
            }
        }
        if s.chat.len() > ai::COMPACT_KEEP_RECENT {
            let split = s.chat.len() - ai::COMPACT_KEEP_RECENT;
            let now = s.term.anchor_now();
            let older: Vec<ChatItem> = s.chat.drain(..split).collect();
            let mut summary_lines = Vec::new();
            for mut item in older {
                match &item.kind {
                    ItemKind::Message => {
                        let who = if item.role == Role::User { "User" } else { "Assistant" };
                        let first = item.text.lines().next().unwrap_or("").trim();
                        if !first.is_empty() {
                            let preview: String = first.chars().take(120).collect();
                            summary_lines.push(format!("- {who}: {preview}"));
                        }
                    }
                    ItemKind::Step(st) => {
                        let res = st.result.as_deref().and_then(|r| r.lines().next()).unwrap_or("").trim();
                        summary_lines.push(format!("- {} {} → {res}", st.call.name, one_line(&st.subject(), 80)));
                    }
                    ItemKind::Nudge => {
                        if !item.text.trim().is_empty() {
                            summary_lines.push(item.text.trim().to_string());
                        }
                        continue;
                    }
                    _ => {}
                }
                item.anchor = item.anchor.or(Some(now));
                s.chat_archive.push(item);
            }
            let inserted_nudge = !summary_lines.is_empty();
            if inserted_nudge {
                let n = summary_lines.len();
                let kept: Vec<String> = summary_lines.into_iter().skip(n.saturating_sub(60)).collect();
                let mut note = ChatItem::of(ItemKind::Nudge);
                note.role = Role::User;
                note.text = format!("[Earlier conversation was compacted to save context. {n} earlier items:]\n{}", kept.join("\n"));
                s.chat.insert(0, note);
            }
            if let Some(gap) = s.acp_gap.as_mut() {
                let shift = usize::from(inserted_nudge);
                *gap = gap.saturating_sub(split).saturating_add(shift).min(s.chat.len());
            }
        }
        for item in &mut s.chat {
            if let ItemKind::Step(st) = &mut item.kind {
                if let Some(compacted) = results_by_id.get(&st.call.id) {
                    if compacted.len() < st.result.as_ref().map_or(0, String::len) {
                        st.result = Some(compacted.clone());
                    }
                }
            }
        }
        let after = ai::estimate_tokens(&Self::chat_history(s));
        Some((c.before, after))
    }

    /// Handles /clear, /compact, /model, /effort, /fast, /mode, /plan, /export, /help. False when it isn't one of ours.
    fn builtin_slash(&mut self, sid: u64, name: &str, arg: &str, ctx: &egui::Context) -> bool {
        let note = |app: &mut App, t: String| {
            if let Some(s) = app.session_mut(sid) {
                s.chat.push(ChatItem::notice(t));
            }
        };
        match name {
            "clear" | "new" => {
                // `new_chat` stops any active agent run cleanly, saves the thread, and clears queued messages.
                self.new_chat(sid);
                self.clear_chat_queue(sid);
            }
            "compact" => {
                let is_busy = self.sessions.iter().find(|s| s.id == sid).is_some_and(|s| {
                    crate::ai_bar::busy(s)
                        || s.agent.is_some()
                        || crate::ai_panel::pending_permission(s).is_some()
                        || s.cred.as_ref().is_some_and(|c| c.owner.is_tool())
                });
                if is_busy {
                    note(self, "Can't compact while the AI or agent is active. Stop the run or wait for it to finish first.".into());
                } else {
                    // Save the complete un-compacted thread first so History keeps the full record,
                    // then detach `s.thread` on successful compaction (like `new_chat`) so future
                    // saves write a new thread instead of overwriting the full history.
                    self.save_thread_if_changed(sid);
                    let res = self.session_mut(sid).and_then(Self::compact_session_chat);
                    match res {
                        Some((before, after)) => {
                            if let Some(s) = self.session_mut(sid) {
                                s.thread = crate::threads::Link::default();
                            }
                            note(
                                self,
                                format!(
                                    "Compacted older conversation history (about {}k → {}k tokens). Earlier turns stay saved in History.",
                                    (before + 500) / 1000,
                                    (after + 500) / 1000
                                ),
                            );
                        }
                        None => note(self, "Nothing to compact yet (conversation is already short).".into()),
                    }
                }
            }
            "export" => self.export_session_transcript(sid, ctx),
            "model" => {
                if let Some(m) = crate::policy::get().model.as_deref() {
                    note(self, format!("Model: {m}. {}", crate::policy::MANAGED_HINT));
                } else if arg.is_empty() {
                    let ai = &crate::policy::get().effective(&self.vault.settings.ai);
                    let m = ai.current_model();
                    let others: Vec<&str> = ai.model_choices().into_iter().filter(|x| *x != m).collect();
                    let text = if others.is_empty() {
                        format!("Model: {m}. Type /model <name> to change it, or tick more models in Settings › AI model.")
                    } else {
                        format!("Model: {m}. Also ticked: {}. Type /model <name> to switch.", others.join(", "))
                    };
                    note(self, text);
                } else {
                    self.vault.settings.ai.set_model(arg.to_string());
                    self.mark_dirty(ctx);
                    note(self, format!("Model set to {arg}"));
                }
            }
            "effort" | "think" => {
                let pick = vault::EFFORTS.iter().find(|e| e.0.eq_ignore_ascii_case(arg) || e.1.eq_ignore_ascii_case(arg));
                match pick {
                    Some(e) => {
                        self.set_effort(sid, e.0, ctx);
                    }
                    None => note(self, "Effort levels: auto, low, medium, high, xhigh, max. Example: /effort high".into()),
                }
            }
            "fast" => {
                let on = match arg {
                    "on" => true,
                    "off" => false,
                    _ => !self.vault.settings.ai.fast_mode,
                };
                self.set_fast(sid, on, ctx);
            }
            "mode" | "auto" | "plan" | "ask" | "yolo" => {
                let want = match name {
                    "plan" => "plan",
                    "ask" => "ask",
                    "yolo" => "full",
                    "auto" => "read_only",
                    _ => arg,
                };
                match vault::AUTONOMY.iter().find(|a| a.0 == want || a.1.eq_ignore_ascii_case(want)) {
                    Some(a) => {
                        self.set_autonomy(a.0);
                        self.mark_dirty(ctx);
                        note(self, format!("Permissions: {} — {}", a.1, a.2));
                    }
                    None => note(self, "Modes: ask, read_only, safe, full, plan. Example: /mode safe".into()),
                }
            }
            "help" | "?" => note(
                self,
                "Commands: /clear · /compact · /cmd <task> · /model <name> · /effort <auto|low|medium|high|xhigh|max> · /fast [on|off] · /mode <ask|read_only|safe|full|plan> · /plan · /explain · /export. A coding agent's own commands are listed when you type /."
                    .into(),
            ),
            "cmd" | "command" => {
                // One suggested command in the bar (Run · Insert · Explain), no conversation.
                if arg.is_empty() {
                    note(self, "Describe the task after /cmd, e.g. /cmd find the 10 biggest folders under /var".into());
                } else if let Some(s) = self.session_mut(sid) {
                    s.bar_input = arg.to_string();
                    crate::ai_bar::focus_shell(s);
                    self.ask_bar(sid, ctx);
                }
            }
            "explain" => {
                let t = self.sessions.iter().find(|s| s.id == sid).map(|s| s.term.recent_text(30)).unwrap_or_default();
                self.explain(sid, t, ctx);
            }
            _ => return false,
        }
        true
    }

    pub fn set_effort(&mut self, sid: u64, level: &str, ctx: &egui::Context) {
        self.vault.settings.ai.effort = level.to_string();
        self.mark_dirty(ctx);
        let label = vault::EFFORTS.iter().find(|e| e.0 == level).map(|e| e.1).unwrap_or(level);
        let engine = crate::policy::get().engine(&self.vault.settings.ai.agent_engine).to_string();
        let opt = self
            .sessions
            .iter()
            .find(|s| s.id == sid && s.agent_mode && engine != "builtin" && s.acp.is_some())
            .and_then(|s| s.acp_controls.options.iter().find(|o| o.category == "thought_level").cloned());
        if let Some(o) = opt {
            if o.choices.iter().any(|c| c.id == level) {
                self.acp_choose(sid, &format!("opt:{}", o.id), level.to_string(), ctx);
                return;
            }
        }
        let Some(s) = self.session_mut(sid) else { return };
        // Claude Code takes its effort when it starts: restart it with the next message.
        if s.agent_mode && engine == "claude-code" && s.acp.is_some() && !s.thinking {
            s.acp = None;
            s.acp_prompted = false;
            s.acp_typed.clear();
            s.chat.push(ChatItem::notice(format!("Effort: {label}. Claude Code restarts with your next message to use it.")));
        } else {
            s.chat.push(ChatItem::notice(format!("Effort: {label}")));
        }
    }

    /// Sets Permissions and puts every running coding agent in the matching mode.
    pub fn set_autonomy(&mut self, a: &str) {
        self.vault.settings.ai.autonomy = a.to_string();
        self.vault.settings.ai.auto_run_read_only = a != "ask" && a != "plan";
        for s in &self.sessions {
            if let Some(c) = s.acp.as_ref() {
                c.set_start_autonomy(a.to_string());
                c.clear_allowed();
                sync_agent_permissions(c, &s.acp_controls, a);
            }
        }
    }

    pub fn set_fast(&mut self, sid: u64, on: bool, ctx: &egui::Context) {
        let engine = crate::policy::get().engine(&self.vault.settings.ai.agent_engine).to_string();
        let agent_fast = self
            .sessions
            .iter()
            .find(|s| s.id == sid)
            .map(|s| s.agent_mode && engine != "builtin" && s.acp_commands.iter().any(|c| c.name == "fast"))
            .unwrap_or(false);
        self.vault.settings.ai.fast_mode = on;
        self.mark_dirty(ctx);
        // The agent's own Fast mode setting (Claude Code: option "fast", category "speed").
        let opt = self
            .sessions
            .iter()
            .find(|s| s.id == sid && s.agent_mode && engine != "builtin")
            .and_then(|s| s.acp_controls.options.iter().find(|o| o.category == "speed").cloned());
        if let Some(o) = opt {
            if let Some(v) = switch_value(&o, on) {
                self.acp_choose(sid, &format!("opt:{}", o.id), v, ctx);
                return;
            }
        }
        if agent_fast {
            // The agent has its own /fast toggle.
            self.send_acp(sid, "/fast".into(), engine, None, vec![], vec![], None, ctx);
            return;
        }
        if let Some(s) = self.session_mut(sid) {
            s.chat.push(ChatItem::notice(if on { "Fast mode on: asks the service for its fastest tier" } else { "Fast mode off" }));
        }
    }

    /// Asks the AI service which models it has (a newer request replaces one still running).
    pub fn refresh_models(&mut self, ctx: &egui::Context) {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.ai_jobs.insert(ticket, (0, AiPurpose::Models));
        self.models_fetch = Some((ticket, crate::policy::get().base_url(&self.vault.settings.ai).to_string()));
        self.models_error = None;
        ai::fetch_models(self.vault.settings.ai.clone(), ticket, self.ai_tx.clone(), ctx.clone());
    }

    pub fn explain(&mut self, sid: u64, text: String, ctx: &egui::Context) {
        // A built-in agent run would take this answer as its final summary: it ends here.
        if self.sessions.iter().any(|s| s.id == sid && s.agent.is_some()) {
            self.stop_agent(sid);
        }
        let Some(s) = self.session_mut(sid) else { return };
        crate::ai_bar::open_conversation(s);
        if s.acp.is_some() && s.acp_prompted && s.acp_gap.is_none() {
            s.acp_gap = Some(s.chat.len());
        }
        s.agent_mode = false;
        s.chat.push(ChatItem::user(format!("Explain this:\n```\n{}\n```", text.trim())));
        s.thinking = true;
        let hist = Self::chat_history(s);
        self.ask_ai(sid, ai::Mode::Explain, hist, AiPurpose::Chat, ctx);
    }

    pub fn ask_bar(&mut self, sid: u64, ctx: &egui::Context) {
        let Some(s) = self.session_mut(sid) else { return };
        let q = s.bar_input.trim().trim_start_matches('#').trim().to_string();
        if q.is_empty() {
            return;
        }
        s.bar_thinking = true;
        s.suggestion = None;
        let hist = vec![Msg::user(q)];
        self.ask_ai(sid, ai::Mode::Command, hist, AiPurpose::Bar, ctx);
    }

    /// Runs a command the AI proposed in the chat (index into the message's commands).
    pub fn run_chat_command(&mut self, sid: u64, item: usize, cmd_idx: usize, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(s) = self.session_mut(sid) else { return };
        let Some(c) = s.chat.get_mut(item) else { return };
        let Some(cmd) = c.commands.get(cmd_idx).cloned() else { return };
        c.ran[cmd_idx] = true;
        let _ = now;
        self.run_command(sid, &cmd);
    }

    /// Carries the built-in agent on: runs the next queued tool call from the same model
    /// response if any remain, otherwise sends everything so far back to the model.
    pub(crate) fn agent_continue(&mut self, sid: u64, ctx: &egui::Context) {
        let next_call = self.session_mut(sid).and_then(|s| s.agent.as_mut()).and_then(|a| a.pending_calls.pop_front());
        if let Some(call) = next_call {
            self.agent_act(sid, String::new(), call, ctx);
            return;
        }
        let Some(s) = self.session_mut(sid) else { return };
        if s.agent.is_none() {
            return;
        }
        s.thinking = true;
        let hist = Self::chat_history(s);
        self.ask_ai(sid, ai::Mode::Agent, hist, AiPurpose::Chat, ctx);
    }

    /// Takes one tool call from the built-in agent: runs it, asks for the person's OK,
    /// or answers straight away.
    pub(crate) fn agent_act(&mut self, sid: u64, note: String, call: ai::ToolCall, ctx: &egui::Context) {
        if let Some(err) = call.parse_error() {
            let err = err.to_string();
            let Some(s) = self.session_mut(sid) else { return };
            if let Some(a) = s.agent.as_mut() {
                a.pending_calls.clear();
            }
            let mut step = Step::new(call);
            step.state = StepState::Failed;
            step.result = Some(format!("Tool arguments were not valid JSON ({err}). Retry the tool call with valid JSON arguments."));
            let mut item = ChatItem::of(ItemKind::Step(Box::new(step)));
            item.text = note;
            s.chat.push(item);
            self.agent_continue(sid, ctx);
            return;
        }
        enum Next {
            Now(StepState, String),
            Approve,
            Start,
            Ask,
            Limit(usize),
            /// ask_secret / request_credentials / send_secret (cred_app.rs).
            Cred,
            /// Refused while the person answers a credential card: carry on once it closes.
            Hold(String),
        }
        let st = self.vault.settings.ai.clone();
        // A thread tool: the thread it names, for its row.
        let cross = if crate::crosstalk::is_tool(&call.name) { self.cross_peer_of(sid, &call.args) } else { None };
        let Some(s) = self.session_mut(sid) else { return };
        let (running, steps) = s.agent.as_ref().map(|a| (a.running.clone(), a.steps)).unwrap_or((None, 0));
        let max = st.max_agent_steps;
        let next = match call.name.as_str() {
            "run_command" => {
                let cmd = call.str("command");
                if cmd.trim().is_empty() {
                    Next::Now(StepState::Failed, "No command was given.".into())
                } else if let Some(r) = &running {
                    Next::Now(
                        StepState::Failed,
                        format!("Not run: `{}` is still running. Use wait to keep watching it, send_input to answer it, or send_input with key ctrl_c to stop it first. (If its shell prompt is already back, call wait with 2 seconds and TermAI will notice.)", r.command),
                    )
                } else if s.remote.is_some() {
                    Next::Now(StepState::Failed, "Not run: another thread's agent is running a command in this shell right now. Call wait with a few seconds, then try again.".into())
                } else if max > 0 && steps >= max {
                    Next::Limit(max)
                } else if st.may_auto_run(&cmd) {
                    Next::Start
                } else {
                    Next::Approve
                }
            }
            "wait" => Next::Start,
            // The thread tools (crosstalk.rs): looking never asks; acting follows Permissions.
            t if crate::crosstalk::only_reads(t) => Next::Start,
            "run_in_thread" if !call.str("command").trim().is_empty() && !st.may_auto_run(&call.str("command")) => Next::Approve,
            "send_to_thread" if call.str("key").is_empty() && !call.str("text").is_empty() && matches!(st.autonomy.as_str(), "ask" | "read_only" | "plan") => Next::Approve,
            "run_in_threads" if !call.str("command").trim().is_empty() && !st.may_auto_run(&call.str("command")) => Next::Approve,
            // Writing a file on another host: as write_file here.
            "copy_between_threads" if !ai::file_tool_may_auto_run(&st, "write_file") => Next::Approve,
            "message_thread" | "open_thread" | "stop_thread" if !matches!(st.autonomy.as_str(), "full" | "safe") => Next::Approve,
            t if crate::crosstalk::is_tool(t) => Next::Start,
            "send_input" if s.cred.is_some() => Next::Hold(
                "Not sent: the person is entering credentials in TermAI's secure prompt for the running command. Don't type into it now; TermAI tells you here when they are done.".into(),
            ),
            "send_input" if crate::credentials::contains_secret(&call.str("text")) || s.cred_store.holds_value_in(&call.str("text")) => Next::Now(
                StepState::Failed,
                "Not sent: that text is a secret the person entered. Use send_secret with its handle (or ask_secret) instead; never type secrets with send_input.".into(),
            ),
            "ask_secret" | "request_credentials" | "send_secret" => Next::Cred,
            "send_input" => {
                let key = call.str("key");
                if key.is_empty() && call.str("text").is_empty() {
                    Next::Now(StepState::Failed, "Nothing was sent: give text or a key.".into())
                } else if !key.is_empty() && key_bytes(&key).is_none() {
                    Next::Now(StepState::Failed, format!("Unknown key {key}. Keys: ctrl_c, ctrl_d, ctrl_z, enter, escape, tab, up, down, q, y, n, space."))
                } else if key.is_empty() && matches!(st.autonomy.as_str(), "ask" | "read_only" | "plan") {
                    Next::Approve
                } else {
                    Next::Start
                }
            }
            "ask_user" => Next::Ask,
            "read_file" | "edit_file" | "write_file" => {
                if call.str("path").trim().is_empty() {
                    Next::Now(StepState::Failed, "No path was given.".into())
                } else if agent_file_target(s, "").is_none() {
                    Next::Now(StepState::Failed, "The SSH connection is not open, so files can't be reached.".into())
                } else if max > 0 && steps >= max {
                    Next::Limit(max)
                } else if ai::file_tool_may_auto_run(&st, &call.name) {
                    Next::Start
                } else {
                    Next::Approve
                }
            }
            "web_search" => {
                if call.str("query").trim().is_empty() {
                    Next::Now(StepState::Failed, "No search query was given.".into())
                } else if max > 0 && steps >= max {
                    Next::Limit(max)
                } else if ai::web_search_may_auto_run(&st) {
                    Next::Start
                } else {
                    Next::Approve
                }
            }
            other => Next::Now(
                StepState::Failed,
                format!("There is no tool called {other}. Use run_command, wait, send_input, ask_secret, request_credentials, send_secret, ask_user, read_file, edit_file, write_file, web_search or the thread tools."),
            ),
        };
        if matches!(next, Next::Approve) && crate::agent_files::changes_files(&call.name) {
            // Work out the real diff against the current file while the person looks.
            if let Some((host, path)) = agent_file_target(s, &call.str("path")) {
                crate::agent_files::request_preview(call.clone(), host, path, ctx.clone());
            }
        }
        let mut step = Step::new(call);
        step.cross = cross;
        let mut item = ChatItem::of(ItemKind::Step(Box::new(step.clone())));
        item.text = note;
        match next {
            Next::Now(state, result) => {
                if state == StepState::Failed {
                    if let Some(a) = s.agent.as_mut() {
                        a.pending_calls.clear();
                    }
                }
                step.state = state;
                step.result = Some(result);
                item.kind = ItemKind::Step(Box::new(step));
                s.chat.push(item);
                self.agent_continue(sid, ctx);
            }
            Next::Approve => {
                step.state = StepState::Approval;
                item.kind = ItemKind::Step(Box::new(step));
                s.chat.push(item);
                if let Some(a) = s.agent.as_mut() {
                    a.waiting_approval = true;
                }
            }
            Next::Start => {
                s.chat.push(item);
                let idx = s.chat.len() - 1;
                self.start_step(sid, idx, ctx);
            }
            Next::Cred => {
                s.chat.push(item);
                let idx = s.chat.len() - 1;
                self.builtin_cred_tool(sid, idx, ctx);
            }
            Next::Hold(result) => {
                step.state = StepState::Failed;
                step.result = Some(result);
                item.kind = ItemKind::Step(Box::new(step));
                s.chat.push(item);
                let idx = s.chat.len() - 1;
                if let Some(a) = s.agent.as_mut() {
                    a.resume_after_cred = Some(idx);
                }
            }
            Next::Ask => {
                step.state = StepState::Asked;
                step.result = Some("Shown to the person. Their answer comes as the next message.".into());
                item.kind = ItemKind::Step(Box::new(step));
                s.chat.push(item);
                s.agent = None;
            }
            Next::Limit(n) => {
                step.state = StepState::Skipped;
                step.result = Some(format!("Not run: the limit of {n} commands for one goal was reached. Stop and summarise where things stand."));
                item.kind = ItemKind::Step(Box::new(step));
                s.chat.push(item);
                s.chat.push(ChatItem::notice(format!(
                    "Paused after {n} commands (the limit for one goal). Say “continue” to let it carry on, or raise the limit in the AI menu."
                )));
                s.agent = None;
            }
        }
    }

    /// Starts a step: types the command or input into the terminal and begins watching.
    pub fn start_step(&mut self, sid: u64, idx: usize, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let ai_settings = self.vault.settings.ai.clone();
        let Some(s) = self.session_mut(sid) else { return };
        let mark = s.term.mark();
        let exits = s.term.exits;
        let (is_local, handoff, os) = (s.is_local, s.handoff, s.os_hint.clone());
        let Some(call) = s.chat.get_mut(idx).and_then(|c| match &mut c.kind {
            ItemKind::Step(st) => {
                st.state = StepState::Working;
                Some(st.call.clone())
            }
            _ => None,
        }) else {
            return;
        };
        let file_target = crate::agent_files::is_file_tool(&call.name).then(|| agent_file_target(s, &call.str("path")));
        if call.name == "run_command" && s.agent.is_some() {
            // The live prompt's block becomes the command's (a folded AI block in the
            // timeline, drawn instead of a step row).
            let live = s.term.blocks.last().filter(|b| b.output.is_none() && s.term.integration).map(|b| b.id);
            if let Some(c) = s.chat.get_mut(idx) {
                c.block = live;
            }
            if live.is_some() {
                s.term.next_is_ai = true;
            }
        }
        let Some(agent) = s.agent.as_mut() else { return };
        agent.waiting_approval = false;
        if crate::crosstalk::is_tool(&call.name) {
            // Answered by crosstalk.rs, at once or when the other thread is done.
            self.cross_call(sid, &call.name, &call.args, crate::crosstalk::Reply::Step(call.id.clone()), ctx);
            ctx.request_repaint();
            return;
        }
        if call.name == "web_search" {
            agent.steps += 1;
            agent.web_search = Some((idx, ai::start_web_search(call.str("query"), ai_settings, ctx.clone())));
            ctx.request_repaint();
            return;
        }
        if let Some(target) = file_target {
            // File tools don't use the terminal: they run in the background and
            // agent_tick picks up the result.
            agent.steps += 1;
            match target {
                Some((host, path)) => crate::agent_files::start(sid, call, host, path, ctx.clone()),
                None => crate::agent_files::fail(sid, &call.id, "The SSH connection is not open, so files can't be reached."),
            }
            ctx.request_repaint();
            return;
        }
        let mut bytes: Option<Vec<u8>> = None;
        let until = match call.name.as_str() {
            "run_command" => {
                let cmd = call.str("command");
                let wait = call.num("wait_seconds").unwrap_or(AGENT_DEFAULT_WAIT).clamp(3.0, AGENT_LONGEST_WAIT);
                // No suffix when OSC 133 is live; $status for fish/csh (shell_integration.rs).
                // A handed-over console program isn't PowerShell: no marker, like a remote Windows shell.
                let (suffix, marked) = if handoff { (None, false) } else { crate::shell_integration::agent_marker(&s.term, is_local, &os, &cmd) };
                agent.steps += 1;
                agent.running = Some(Running { command: cmd.clone(), exits, marker: marked, began: now });
                // Leading space: kept out of the shell's history (HISTCONTROL=ignorespace).
                let mut line = format!(" {}", cmd.trim_end());
                if let Some(sfx) = suffix {
                    line.push_str(sfx);
                }
                line.push('\r');
                bytes = Some(line.into_bytes());
                now + wait
            }
            "wait" => now + call.num("seconds").unwrap_or(AGENT_DEFAULT_WAIT).clamp(1.0, AGENT_LONGEST_WAIT),
            "send_input" => {
                let key = call.str("key");
                bytes = Some(if !key.is_empty() {
                    key_bytes(&key).unwrap_or(b"").to_vec()
                } else {
                    let mut b = call.str("text").into_bytes();
                    if call.args["enter"].as_bool() != Some(false) {
                        b.push(b'\r');
                    }
                    b
                });
                now + AGENT_SEND_WAIT
            }
            _ => return,
        };
        agent.capturing = Some(Capture { mark, began: now, until, item: idx });
        if let Some(b) = bytes {
            self.send_to(sid, b);
        }
        ctx.request_repaint();
    }

    /// The person pressed Run on a step that waited for their OK.
    pub fn approve_step(&mut self, sid: u64, idx: usize, ctx: &egui::Context) {
        let ok = self
            .sessions
            .iter()
            .find(|s| s.id == sid)
            .map(|s| s.agent.is_some() && matches!(s.chat.get(idx).map(|c| &c.kind), Some(ItemKind::Step(st)) if st.state == StepState::Approval))
            .unwrap_or(false);
        if ok {
            self.start_step(sid, idx, ctx);
        }
    }

    /// The person skipped a step: the agent hears it wasn't run and carries on.
    pub fn skip_step(&mut self, sid: u64, idx: usize, ctx: &egui::Context) {
        let Some(s) = self.session_mut(sid) else { return };
        if let Some(ItemKind::Step(st)) = s.chat.get_mut(idx).map(|c| &mut c.kind) {
            if st.state != StepState::Approval {
                return;
            }
            st.state = StepState::Skipped;
            st.result = Some("The person skipped this, so it was not run. Choose another way, or finish if there is none.".into());
        }
        if let Some(a) = s.agent.as_mut() {
            a.waiting_approval = false;
            a.pending_calls.clear();
        }
        self.agent_continue(sid, ctx);
    }

    /// "Check now": report what the watched command has done so far without waiting longer.
    pub fn check_now(&mut self, sid: u64, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(s) = self.session_mut(sid) else { return };
        if let Some(c) = s.agent.as_mut().and_then(|a| a.capturing.as_mut()) {
            c.until = now;
        } else if let Some(c) = s.acp.as_ref() {
            c.check_now();
        }
    }

    /// What the built-in agent is doing right now, in a few words.
    pub fn agent_status(s: &Session, now: f64) -> String {
        let Some(a) = &s.agent else { return String::new() };
        if a.waiting_approval {
            return "waiting for your OK".into();
        }
        match (&a.capturing, &a.running) {
            (Some(c), Some(r)) => {
                let took = now - r.began;
                let what = match s.chat.get(c.item).map(|i| &i.kind) {
                    Some(ItemKind::Step(st)) if st.call.name == "send_input" => format!("typed into {}", r.command),
                    _ => r.command.clone(),
                };
                format!("running {} · {}", one_line(&what, 48), secs_label(took))
            }
            (Some(c), None) => format!("waiting · {} of {}", secs_label(now - c.began), secs_label(c.until - c.began)),
            _ if s.thinking => "thinking…".into(),
            _ => match s.chat.last().map(|i| &i.kind) {
                Some(ItemKind::Step(st)) if st.state == StepState::Working && st.call.name == "web_search" => {
                    format!("searching {}", one_line(&st.call.str("query"), 48))
                }
                Some(ItemKind::Step(st)) if st.state == StepState::Working && crate::agent_files::is_file_tool(&st.call.name) => {
                    let verb = match st.call.name.as_str() {
                        "read_file" => "reading",
                        "edit_file" => "editing",
                        _ => "writing",
                    };
                    format!("{verb} {}", one_line(&st.call.str("path"), 48))
                }
                _ => "working…".into(),
            },
        }
    }

    pub(crate) fn handle_ai_reply(&mut self, r: ai::Reply, ctx: &egui::Context) {
        let Some((sid, purpose)) = self.ai_jobs.remove(&r.ticket) else { return };
        match purpose {
            AiPurpose::Models => {
                // Only the latest request counts (the base URL may have changed since).
                let Some((_, url)) = self.models_fetch.take_if(|f| f.0 == r.ticket) else { return };
                match r.result {
                    Ok(a) => {
                        let ids: Vec<String> = a.text.lines().map(str::to_string).collect();
                        let ai = &mut self.vault.settings.ai;
                        if crate::policy::get().endpoint.is_some() {
                            // The organization's list: cached, but the person's ticked models stay as they are.
                            ai.known_models = ids;
                            ai.known_models_url = url;
                        } else {
                            ai.take_model_list(&url, ids);
                        }
                        self.mark_dirty(ctx);
                    }
                    Err(e) => self.models_error = Some((url, e)),
                }
            }
            AiPurpose::Test => {
                self.ai_test_result = Some(match r.result {
                    Ok(a) => format!("✔ Connected. The model answered: {}", a.text.chars().take(80).collect::<String>()),
                    // On the page where the key goes: no "go to Settings".
                    Err(e) if e == ai::NO_KEY => "✖ No API key is saved.".to_string(),
                    Err(e) => format!("✖ {e}"),
                });
            }
            AiPurpose::Snippet => match r.result {
                Ok(a) => {
                    if let Some((sn, _)) = self.snippet_editor.as_mut() {
                        sn.script = ai::clean_command(&a.text).replace(" && ", "\n");
                    }
                }
                Err(e) => self.toast(ctx, e),
            },
            AiPurpose::Bar => {
                let Some(s) = self.session_mut(sid) else { return };
                s.bar_thinking = false;
                match r.result {
                    Ok(a) => {
                        let prompt = std::mem::take(&mut s.bar_input);
                        s.suggestion = Some(Suggestion { command: ai::clean_command(&a.text), prompt });
                        if let Some(u) = a.usage {
                            s.last_usage = Some((u, a.secs));
                        }
                    }
                    Err(e) => {
                        s.ai_hidden = false;
                        s.chat.push(ChatItem::notice(e));
                    }
                }
            }
            AiPurpose::Chat => {
                let ai_settings = self.vault.settings.ai.clone();
                let Some(s) = self.session_mut(sid) else { return };
                s.thinking = false;
                match r.result {
                    Ok(a) => {
                        // What the service refused is out of the conversation for good.
                        let gone = drop_attachments(&mut s.chat, &a.dropped, crate::attach::UNREADABLE);
                        if !gone.is_empty() {
                            s.chat.push(ChatItem::notice(unreadable_notice(&gone, ai_settings.current_model())));
                        }
                        for n in &a.notes {
                            s.chat.push(ChatItem::notice(n.clone()));
                        }
                        if let Some(u) = a.usage {
                            s.last_usage = Some((u, a.secs));
                        }
                        if ai_settings.show_thinking && !a.thinking.is_empty() {
                            let mut it = ChatItem::of(ItemKind::Thought);
                            it.text = a.thinking.clone();
                            s.chat.push(it);
                        }
                        let Some(agent) = s.agent.as_mut() else {
                            // Chat, Explain and Plan: just the answer.
                            s.chat.push(ChatItem::assistant(a.text));
                            return;
                        };
                        let mut calls = a.calls.into_iter();
                        if let Some(call) = calls.next() {
                            // Execute tool calls from the same response sequentially without dropping any.
                            agent.pending_calls.extend(calls);
                            self.agent_act(sid, a.text, call, ctx);
                            return;
                        }
                        if ai::looks_unfinished(&a.text) && s.cred.is_some() {
                            // The person is answering a credential card: carry on once it closes.
                            agent.resume_after_cred = Some(usize::MAX);
                            s.chat.push(ChatItem::assistant(a.text));
                            return;
                        }
                        if ai::looks_unfinished(&a.text) && agent.nudges < AGENT_NUDGES {
                            // An in-between message instead of the next step: tell it to carry on.
                            agent.nudges += 1;
                            s.chat.push(ChatItem::assistant(a.text));
                            let mut n = ChatItem::of(ItemKind::Nudge);
                            n.role = Role::User;
                            n.text = "Carry on: call the next tool now. Reply without a tool only when the whole goal is finished, with the final summary.".into();
                            s.chat.push(n);
                            self.agent_continue(sid, ctx);
                            return;
                        }
                        if ai::hands_back_command(&a.text) && agent.nudges < AGENT_NUDGES {
                            // It gave the person a command to run (as Chat mode does): it runs it.
                            agent.nudges += 1;
                            s.chat.push(ChatItem::assistant(a.text));
                            let mut n = ChatItem::of(ItemKind::Nudge);
                            n.role = Role::User;
                            n.text = "You are the agent: don't ask me to run commands. Run that yourself with run_command now and carry on until the goal is done.".into();
                            s.chat.push(n);
                            self.agent_continue(sid, ctx);
                            return;
                        }
                        // No tool call: the agent is finished and this is its summary.
                        let t = a.text.trim_start().strip_prefix("DONE:").map(|x| x.trim().to_string()).unwrap_or(a.text);
                        s.chat.push(ChatItem::assistant(t));
                        s.agent = None;
                    }
                    Err(e) => {
                        s.agent = None;
                        if !s.chat_queue.is_empty() {
                            s.chat_queue_paused = true;
                        }
                        s.chat.push(ChatItem::notice(e));
                    }
                }
            }
        }
    }

    /// Agent loop: watches the terminal for the current step and reports back to the
    /// model when the command finishes, seems to wait for input, or the watch time is up.
    pub(crate) fn agent_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let mut report = vec![];
        // Finished file steps (read_file / edit_file / write_file run in the background).
        for s in &mut self.sessions {
            for d in crate::agent_files::take_done(s.id) {
                let step = s.chat.iter_mut().rev().find_map(|c| match &mut c.kind {
                    ItemKind::Step(st) if st.call.id == d.call_id && st.state == StepState::Working && crate::agent_files::is_file_tool(&st.call.name) => Some(st),
                    _ => None,
                });
                // A step that was stopped meanwhile keeps its "stopped" answer.
                let Some(st) = step else { continue };
                st.state = if d.ok { StepState::Done } else { StepState::Failed };
                st.secs = d.secs;
                st.output = if d.ok { d.output } else { d.result.clone() };
                st.result = Some(d.result);
                if !d.ok {
                    if let Some(a) = s.agent.as_mut() {
                        a.pending_calls.clear();
                    }
                }
                if s.agent.is_some() && !report.contains(&s.id) {
                    report.push(s.id);
                }
            }
            if s.agent.as_mut().is_some_and(|agent| agent.poll_web_search(&mut s.chat)) && !report.contains(&s.id) {
                report.push(s.id);
            }
        }
        for s in &mut self.sessions {
            let Some(agent) = s.agent.as_mut() else { continue };
            let Some(cap) = agent.capturing.clone() else { continue };
            if s.cred.is_some() {
                // The person is answering a credential prompt: no report, no timeout.
                if let Some(c) = agent.capturing.as_mut() {
                    c.until = c.until.max(now + AGENT_SEND_WAIT);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                continue;
            }
            let elapsed = now - cap.began;
            let quiet = now - s.term.last_output.max(cap.began).max(agent.cred_closed_at);
            let run = agent.running.clone();
            let is_send = matches!(s.chat.get(cap.item).map(|c| &c.kind), Some(ItemKind::Step(st)) if matches!(st.call.name.as_str(), "send_input" | "ask_secret" | "send_secret"));
            let finished = run.as_ref().map(|r| r.marker && s.term.exits > r.exits).unwrap_or(false);
            // Shells without the finished-marker: a quiet terminal means it's done.
            let settled = run.as_ref().map(|r| !r.marker && elapsed > AGENT_MIN_WAIT && quiet > AGENT_QUIET_SECS).unwrap_or(false);
            let screen = s.term.parser.screen().contents();
            let last_line = screen.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            // The shell's own prompt came back without the finished-marker: the command was
            // stopped (Ctrl+C), never started (a typo), or its marker got lost.
            let prompt_back = run.is_some() && !finished && elapsed > 0.8 && quiet > AGENT_PROMPT_BACK && is_shell_prompt(&last_line);
            let asking = run.is_some() && !finished && !prompt_back && elapsed > 2.0 && quiet > AGENT_PROMPT_QUIET && looks_like_prompt(&last_line);
            let typed = is_send && elapsed > 0.8 && quiet > 0.8;
            let finished = finished || prompt_back;
            if !(finished || settled || asking || typed || now >= cap.until) {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                continue;
            }
            agent.capturing = None;
            let full_screen = s.term.parser.screen().alternate_screen();
            let new_output = crate::credentials::redact(&without_marker_lines(s.term.since(cap.mark))).into_owned();
            let screen = crate::credentials::redact(&screen).into_owned();
            let (state, mut header, exit) = if finished || settled {
                agent.running = None;
                let took = now - run.as_ref().map(|r| r.began).unwrap_or(cap.began);
                let code = if finished && !prompt_back { s.term.last_exit } else { None };
                let header = match code {
                    Some(0) => format!("Finished, exit code 0, after {}.", secs_label(took)),
                    Some(c) => format!("Failed with exit code {c} after {}.", secs_label(took)),
                    None if prompt_back => format!(
                        "Ended after {}: the shell prompt is back, but no exit code was reported (it was stopped, or it never started, e.g. a syntax error). No command is running now.",
                        secs_label(took)
                    ),
                    None => format!("Finished after {} (this shell doesn't report exit codes).", secs_label(took)),
                };
                (if code.map(|c| c != 0).unwrap_or(false) { StepState::Failed } else { StepState::Done }, header, code)
            } else if let Some(r) = &run {
                let took = now - r.began;
                // cred_app::prompt_answered, by field (the agent is borrowed).
                let answered = s.term.last_output <= s.cred_handled;
                let why = match crate::credentials::classify(&last_line, &[], Some(&r.command)) {
                    Some(d) if asking && answered => format!(
                        " The {} prompt on screen (\"{}\") was already answered and nothing has printed since: what reads the keyboard now is unknown (its output may not reach this screen). Don't type a secret again.",
                        d.kind.word(),
                        d.prompt.trim()
                    ),
                    Some(d) if asking => format!(
                        " It is waiting at a {} prompt (\"{}\"): call ask_secret so TermAI asks the person securely; never type secrets with send_input.",
                        d.kind.word(),
                        d.prompt.trim()
                    ),
                    _ if asking => " It looks like it is waiting for input.".to_string(),
                    _ => String::new(),
                };
                (
                    StepState::StillRunning,
                    format!(
                        "Still running after {} (last output {} ago).{why} Use wait to keep watching, send_input to type into it, or send_input with key ctrl_c to stop it.",
                        secs_label(took),
                        secs_label(now - s.term.last_output.max(r.began))
                    ),
                    None,
                )
            } else {
                (StepState::Done, format!("Waited {}. No command is running.", secs_label(elapsed)), None)
            };
            let body = if full_screen {
                format!("A full-screen program is open. Screen:\n{}", clip_middle(screen.trim_end(), AGENT_OUTPUT_CHARS))
            } else if new_output.trim().is_empty() {
                "(no new output)".to_string()
            } else {
                format!("Output:\n{}", clip_middle(new_output.trim(), AGENT_OUTPUT_CHARS))
            };
            header.push('\n');
            header.push_str(&body);
            if let Some((_, status)) = agent.cred_result.take_if(|(i, _)| *i == cap.item) {
                header = format!("{status}\n{header}");
            }
            if !agent.cred_notes.is_empty() {
                header.push('\n');
                header.push_str(&std::mem::take(&mut agent.cred_notes).join("\n"));
            }
            if let Some(ItemKind::Step(st)) = s.chat.get_mut(cap.item).map(|c| &mut c.kind) {
                st.state = if is_send && state == StepState::StillRunning { StepState::Done } else { state };
                st.exit = exit;
                st.secs = elapsed;
                st.output = clip_middle(if full_screen { screen.trim_end() } else { new_output.trim() }, 20_000);
                st.result = Some(header);
                if st.state == StepState::Failed {
                    agent.pending_calls.clear();
                }
            }
            report.push(s.id);
        }
        for sid in report {
            self.agent_continue(sid, ctx);
        }
    }

    /// `--agent-test`: give the goal once the shell is up; when the agent is done, write
    /// every step to the log and close.
    fn agent_test_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(t) = self.agent_test.as_ref() else { return };
        let (sid, sent, opened, goal) = (t.sid, t.sent, t.opened, t.goal.clone());
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        if !sent {
            if now - opened > 4.0 {
                if let Some(s) = self.session_mut(sid) {
                    s.ai_hidden = false;
                    s.agent_mode = true;
                }
                self.send_chat(sid, goal, ctx);
                if let Some(t) = self.agent_test.as_mut() {
                    t.sent = true;
                }
            }
            return;
        }
        let Some(s) = self.sessions.iter().find(|s| s.id == sid) else { return };
        let busy = s.agent.is_some() || s.thinking;
        if busy && now - opened < 900.0 {
            return;
        }
        let mut out = String::new();
        for c in &s.chat {
            match &c.kind {
                ItemKind::Step(st) => {
                    out.push_str(&format!("STEP {} {:?} {}\n", st.call.name, st.state, st.call.args));
                    if !c.text.trim().is_empty() {
                        out.push_str(&format!("  note: {}\n", c.text.trim()));
                    }
                    for l in st.result.clone().unwrap_or_default().lines() {
                        out.push_str(&format!("  | {l}\n"));
                    }
                }
                ItemKind::Message => out.push_str(&format!("{:?}: {}\n", c.role, c.text)),
                ItemKind::Nudge => out.push_str("(nudged to carry on)\n"),
                ItemKind::Notice => out.push_str(&format!("NOTICE: {}\n", c.text)),
                _ => {}
            }
        }
        out.push_str(&format!("\n(total {:.0} s{})\n", now - opened, if busy { ", TIMED OUT" } else { "" }));
        let redacted = crate::credentials::redact_known_tokens(&crate::credentials::redact(&out));
        if let Some(t) = self.agent_test.take() {
            let _ = vault::write_private(&t.log, redacted.as_bytes());
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Spots errors after the person presses Enter and offers an AI explanation.
    fn error_watch(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        for s in &mut self.sessions {
            let Some((mark, _)) = s.enter_mark else { continue };
            if now - s.term.last_output < 0.6 {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
                continue;
            }
            s.enter_mark = None;
            // Shell mode: no AI hints on the person's own commands.
            if s.agent.is_some() || !s.term.view.ai_mode {
                continue;
            }
            let fresh = s.term.since(mark);
            if let Some(line) = fresh.lines().find(|l| ERROR_MARKERS.iter().any(|m| l.contains(m))) {
                s.error_hint = Some(line.trim().chars().take(160).collect());
            }
        }
    }

    pub(crate) fn poll(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let mut connected = vec![];
        for s in &mut self.sessions {
            while let Ok(ev) = s.handle.events.try_recv() {
                match ev {
                    SessionEvent::Output(b) => {
                        if matches!(s.status, Status::Connecting(_)) && s.is_local {
                            s.status = Status::Connected;
                        }
                        s.feed_output(&b, now);
                        if !s.term.replies.is_empty() {
                            let _ = s.handle.cmd.send(SessionCmd::Data(std::mem::take(&mut s.term.replies)));
                        }
                    }
                    SessionEvent::Status(m) => {
                        s.log.push(m.clone());
                        s.status = Status::Connecting(m);
                    }
                    SessionEvent::Connected => {
                        s.log.push("Connected".into());
                        s.ever_connected = true;
                        s.status = Status::Connected;
                        connected.push(s.id);
                    }
                    SessionEvent::Closed(m) => {
                        s.log.push(m.clone());
                        s.status = Status::Closed(m);
                        s.agent = None;
                        s.acp_typed.clear();
                        if !s.chat_queue.is_empty() {
                            s.chat_queue_paused = true;
                        }
                    }
                    SessionEvent::Prompts(p) => {
                        s.log.push("Server asks for keyboard-interactive answers".into());
                        let n = p.prompts.len();
                        s.auth_prompt = Some((p, vec![String::new(); n]));
                        self.active = Active::Session(s.id);
                    }
                    SessionEvent::HostKey(p) => {
                        s.log.push(format!("Server key {} {}", p.algorithm, p.fingerprint));
                        self.active = Active::Session(s.id);
                        self.host_keys.push((s.id, p));
                    }
                    SessionEvent::ForwardStatus(id, m) => {
                        self.forward_status.insert(id, m);
                    }
                }
            }
        }
        for sid in connected {
            if let Some(p) = self.pending_sftp.iter().position(|x| *x == sid) {
                self.pending_sftp.remove(p);
                self.open_sftp(sid, ctx);
            }
            let rules: Vec<_> = self.pending_forwards.iter().filter(|(s, _)| *s == sid).map(|(_, r)| r.clone()).collect();
            self.pending_forwards.retain(|(s, _)| *s != sid);
            for r in rules {
                self.start_forward_on(sid, r, ctx);
            }
        }
        if let Some(sink) = FORWARD_SINK.get() {
            for (id, m) in sink.lock().unwrap().drain(..) {
                self.forward_status.insert(id, m);
            }
        }
        while let Ok(r) = self.ai_rx.try_recv() {
            self.handle_ai_reply(r, ctx);
        }
        for f in &mut self.sftps {
            f.poll(ctx);
        }
        self.acp_poll(ctx);
        self.cred_tick(ctx);
        self.agent_tick(ctx);
        self.cross_tick(ctx);
        self.drain_chat_queues(ctx);
        let no_ai = crate::policy::get().disable_ai;
        for s in &mut self.sessions {
            crate::ai_timeline::anchor_items(s);
            // AI turned off by policy: sessions stay in shell mode.
            if no_ai {
                s.term.view.ai_mode = false;
            }
        }
        self.threads_tick(ctx);
        self.dispatch_queued(ctx);
        self.drop_hidden_paused();
        self.agent_test_tick(ctx);
        self.handoff_tick(ctx);
        self.error_watch(ctx);
        if let Some(t) = self.dirty_at {
            if now - t > 0.8 {
                self.dirty_at = None;
                if let Err(e) = self.vault.save() {
                    self.toast(ctx, format!("Could not save the vault: {e}"));
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(900));
            }
        }
    }

    // ---------- Shortcuts ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cs = Modifiers::CTRL | Modifiers::SHIFT;
        let consume = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
        if consume(Key::K, cs) || consume(Key::P, cs) {
            self.palette = if self.palette.is_some() { None } else { Some((String::new(), 0)) };
        }
        if consume(Key::T, cs) {
            self.open_local(ctx);
        }
        if consume(Key::N, cs) {
            self.new_thread_screen();
        }
        if consume(Key::H, cs) {
            self.active = Active::Vault;
            self.page = Page::History;
        }
        let consume = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
        let copy = consume(Key::C, cs);
        // Ctrl+Insert / Shift+Insert: egui-winit maps them to copy / paste on Windows only.
        let copy = copy || (!cfg!(windows) && consume(Key::Insert, Modifiers::CTRL));
        let paste = consume(Key::V, cs);
        let paste = paste || (!cfg!(windows) && consume(Key::Insert, Modifiers::SHIFT));
        let close = consume(Key::W, cs);
        let ai_bar = consume(Key::I, cs);
        let ai_command = consume(Key::Space, Modifiers::CTRL);
        let ai_panel = consume(Key::L, cs);
        let explain = consume(Key::E, cs);
        let sftp = consume(Key::S, cs);
        let blocks = consume(Key::B, cs);
        let switch_pane = consume(Key::Backtick, Modifiers::CTRL);
        let next = consume(Key::Tab, Modifiers::CTRL);
        let prev = consume(Key::Tab, cs);
        if paste {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        }
        if copy {
            if let Active::Session(id) = self.active {
                if let Some(t) = self.session_mut(id).and_then(|s| s.term.selection_text()) {
                    ctx.copy_text(t);
                }
            }
        }
        if let Active::Session(id) = self.active {
            if close {
                self.close_session(id);
            }
            if blocks {
                // Ctrl+Shift+B: blocks ⇄ classic terminal.
                self.toggle_blocks(ctx, id, ctx.input(|i| i.time));
            }
            if sftp {
                self.open_sftp(id, ctx);
            }
            if let Some(s) = self.session_mut(id) {
                use crate::focus::Pane;
                use crate::workspace::activate_pane;
                if ai_bar {
                    // Ctrl+Shift+I: the bottom bar's AI input.
                    activate_pane(ctx, s, Pane::Ai);
                }
                if ai_panel {
                    // Ctrl+Shift+L: shows or hides the AI's cards in the terminal timeline.
                    crate::ai_bar::toggle_ai_cards(ctx, s);
                }
                if switch_pane {
                    let p = crate::focus::toggled(s.pane.active);
                    activate_pane(ctx, s, p);
                }
                if ai_command {
                    // Ctrl+Space: switches the bar between Shell and AI.
                    let p = if s.term.view.ai_mode { Pane::Terminal } else { Pane::Ai };
                    activate_pane(ctx, s, p);
                }
            }
            if explain {
                let text = self.session_mut(id).and_then(|s| s.term.selection_text().or_else(|| Some(s.term.recent_text(30))));
                if let Some(t) = text {
                    self.explain(id, t, ctx);
                }
            }
        }
        if next || prev {
            // Ctrl+Tab: through the live threads (in sidebar order).
            let order: Vec<Active> = self.sessions.iter().filter(|s| s.paused.is_none()).map(|s| Active::Session(s.id)).collect();
            let n = order.len();
            if n > 0 {
                self.active = match order.iter().position(|a| *a == self.active) {
                    Some(i) => order[if next { (i + 1) % n } else { (i + n - 1) % n }],
                    None => order[if next { 0 } else { n - 1 }],
                };
            }
        }
    }

    // ---------- Drawing ----------

    /// The 40 px top bar, which is also the window's title bar (CH-1): app menu and
    /// name, the palette button, then the caption buttons. Threads are in the sidebar
    /// below it (threads_ui.rs). Empty space drags the window.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("tabs")
            .exact_size(style::H_TITLEBAR)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin { left: 8, right: 0, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                // Empty space in the bar drags the window (custom title bar, CH-1).
                let bar = ui.max_rect().with_min_x(ui.max_rect().left() - 8.0);
                crate::chrome::drag_region(ui, bar);
                ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, style::stroke_subtle());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_4;
                    self.app_menu(ui);
                    ui.add_space(style::SP_4);
                    ui.label(RichText::new("TermAI").sb().size(style::TS_BODY).color(style::TEXT_SECONDARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::chrome::CUSTOM_TITLE_BAR {
                            ui.scope(|ui| crate::chrome::window_controls(ui, style::H_TITLEBAR));
                        }
                        ui.add_space(style::SP_8);
                        if crate::chrome::palette_button(ui).clicked() {
                            self.palette = Some((String::new(), 0));
                        }
                        if !crate::policy::get().disable_updates {
                            self.update_chip(ui);
                        }
                        self.zoom_chip(ui);
                    });
                });
            });
    }

    /// The ☰ menu at the far left: new tab / host, palette, pages, sidebar.
    fn app_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let menu = style::icon_btn(ui, Icon::Menu, "Menu");
        if self.demo_open.as_deref() == Some("menu") {
            egui::Popup::open_id(&ctx, egui::Popup::default_response_id(&menu));
        }
        let mut go: Option<PAct> = None;
        style::dropdown_menu(&menu, |ui| {
            ui.set_min_width(260.0);
            if style::menu_item(ui, Some(Icon::Plus), "New thread", "Ctrl+Shift+N", false).clicked() {
                go = Some(PAct::NewThread);
            }
            if style::menu_item(ui, Some(Icon::Terminal), "New local terminal", "Ctrl+Shift+T", false).clicked() {
                go = Some(PAct::Local);
            }
            if style::menu_item(ui, Some(Icon::Server), "New host…", "", false).clicked() {
                go = Some(PAct::NewHost);
            }
            if style::menu_item(ui, Some(Icon::Search), "Command palette…", "Ctrl+Shift+K", false).clicked() {
                self.palette = Some((String::new(), 0));
            }
            style::menu_separator(ui);
            for (name, icon, p) in [
                ("Hosts", Icon::Server, Page::Hosts),
                ("Keychain", Icon::Key, Page::Keychain),
                ("Port forwarding", Icon::Forward, Page::Forwarding),
                ("Snippets", Icon::Braces, Page::Snippets),
                ("History", Icon::Clock, Page::History),
                ("Settings", Icon::Gear, Page::Settings),
            ] {
                if style::menu_item(ui, Some(icon), name, "", false).clicked() {
                    go = Some(PAct::Page(p));
                }
            }
            style::menu_separator(ui);
            style::menu_header(ui, "View");
            for (icon, text, keys, z) in VIEW_ZOOM {
                if style::menu_item(ui, Some(*icon), text, keys, false).clicked() {
                    go = Some(PAct::Zoom(*z));
                }
            }
            let in_session = matches!(self.active, Active::Session(_));
            if style::menu_item_ex(ui, Some(Icon::Panel), "Switch focus: terminal / AI", "Ctrl+`", false, in_session).clicked() {
                go = Some(PAct::SwitchPane);
            }
            style::menu_separator(ui);
            let label = if self.sidebar_collapsed { "Expand sidebar" } else { "Collapse sidebar" };
            if style::menu_item(ui, Some(Icon::Panel), label, "", false).clicked() {
                go = Some(PAct::ToggleSidebar);
            }
            style::menu_separator(ui);
            let up = match &self.updater.release {
                Some(r) => format!("Update to {}…", r.version),
                None => "Check for updates…".to_string(),
            };
            if style::menu_item(ui, Some(Icon::Download), &up, "", false).clicked() {
                go = Some(PAct::Updates);
            }
            style::menu_separator(ui);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(RichText::new(format!("TermAI {} · open source, no subscription", env!("CARGO_PKG_VERSION"))).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            });
            ui.add_space(style::SP_4);
        });
        if let Some(a) = go {
            self.palette_run(a, &ctx);
        }
    }

    fn modals(&mut self, ctx: &egui::Context) {
        // Password.
        let pw_id = egui::Id::unique("password_prompt_field");
        let mut submit = false;
        let mut cancel = false;
        if let Some(pp) = self.password_prompt.as_mut() {
            egui::Window::new("password")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .fixed_size([380.0, 0.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
                        style::icon_badge(ui.painter(), r.center(), 19.0, style::color_for(&pp.host.os_hint), Icon::Key);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(format!("Connect to {}", pp.host.title())).sb().size(style::TS_TITLE).color(style::TEXT_PRIMARY));
                            ui.label(RichText::new(format!("{}@{}", if pp.host.username.is_empty() { "root" } else { &pp.host.username }, pp.host.address)).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                        });
                    });
                    ui.add_space(10.0);
                    style::field_label(ui, "Password");
                    let r = ui.add(style::field(&mut pp.password, "").id(pw_id).password(true).desired_width(f32::INFINITY));
                    r.request_focus();
                    ui.add_space(4.0);
                    style::toggle(ui, &mut pp.save, "Save in the system's credential store");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if btn(Kind::Secondary, "Cancel").ui(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            cancel = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(Kind::Primary, "Connect").icon(Icon::Plug).ui(ui).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                                submit = true;
                            }
                        });
                    });
                });
        }
        if cancel || submit {
            if let Some(mut st) = egui::TextEdit::load_state(ctx, pw_id) {
                st.clear_undoer();
                st.store(ctx, pw_id);
            }
        }
        if cancel {
            self.cancel_password_prompt(ctx);
        } else if submit {
            if let Some(mut pp) = self.password_prompt.take() {
                let pw = std::mem::take(&mut pp.password);
                crate::credentials::wipe(&mut pp.password);
                if pp.save && !self.demo && self.vault.hosts.iter().any(|h| h.id == pp.host.id) {
                    if let Err(e) = vault::secret_set(&format!("host:{}", pp.host.id), &pw) {
                        self.toast(ctx, format!("Password not saved: {e}"));
                    }
                }
                let sid = self.start_ssh(pp.host, Some(pw), ctx);
                if let Some(t) = pp.resume {
                    self.restore_thread(sid, *t, true, ctx);
                }
                if !pp.pending_queue.0.is_empty() {
                    if let Some(ns) = self.session_mut(sid) {
                        ns.chat_queue = pp.pending_queue.0;
                        ns.chat_queue_paused = pp.pending_queue.1;
                    }
                }
                if let Some(rule) = pp.pending_forward {
                    self.pending_forwards.push((sid, rule));
                    self.active = Active::Vault;
                }
                if pp.pending_sftp && !self.pending_sftp.contains(&sid) {
                    self.pending_sftp.push(sid);
                }
                if let Some(old_id) = pp.rebind_sftp {
                    let was_sftp = self.active == Active::Sftp(old_id);
                    if let Some(new_ssh) = self.sessions.iter().find(|s| s.id == sid).map(|s| s.handle.ssh.clone()) {
                        for f in self.sftps.iter_mut().filter(|f| f.session_id == old_id) {
                            f.rebind_session(sid, new_ssh.clone());
                        }
                        if was_sftp {
                            self.active = Active::Sftp(sid);
                        }
                    }
                }
            }
        }

        self.command_palette(ctx);

        self.toasts_ui(ctx);
    }

    /// Cancels an open reconnect/connect password prompt without silently dropping
    /// any SFTP views that have unsaved editor tabs.
    pub(crate) fn cancel_password_prompt(&mut self, ctx: &egui::Context) {
        if let Some(mut pp) = self.password_prompt.take() {
            crate::credentials::wipe(&mut pp.password);
            if let Some(rule) = pp.pending_forward {
                self.forward_status.insert(rule.id, "Cancelled".into());
            }
            if let Some(old_id) = pp.rebind_sftp {
                let mut kept_dirty = false;
                for f in self.sftps.iter().filter(|f| f.session_id == old_id) {
                    f.cancel_all_jobs();
                    if f.has_dirty_tabs() {
                        kept_dirty = true;
                    }
                }
                self.sftps.retain(|f| f.session_id != old_id || f.has_dirty_tabs());
                if kept_dirty {
                    self.active = Active::Sftp(old_id);
                    self.toast_info(ctx, "Kept SFTP pane open because it has unsaved editor tabs.");
                } else if self.active == Active::Sftp(old_id) {
                    self.active = Active::NewThread;
                }
            }
        }
    }

    /// Typed toasts stacked at the bottom right (AX-5): info and success fade out,
    /// errors stay until closed; hovering a toast keeps it.
    fn toasts_ui(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let life = |k: style::ToastKind| match k {
            style::ToastKind::Success => 3.0,
            style::ToastKind::Info => 4.0,
            style::ToastKind::Error => f64::INFINITY,
        };
        self.toasts.retain(|t| now - t.at < life(t.kind));
        if self.toasts.is_empty() {
            return;
        }
        let mut close = None;
        let mut keep = None;
        let screen = ctx.content_rect();
        let mut y = screen.bottom() - style::SP_20;
        for t in self.toasts.iter().rev() {
            let left = life(t.kind) - (now - t.at);
            let fade = (left / 0.3).clamp(0.0, 1.0) as f32;
            let appear = ((now - t.at) / 0.15).clamp(0.0, 1.0) as f32;
            let id = egui::Id::unique(("toast", t.id));
            let size = ctx.read_response(id).map(|r| r.rect.size()).unwrap_or(egui::vec2(320.0, 44.0));
            let pos = egui::pos2(screen.right() - style::SP_20 - size.x, y - size.y + (1.0 - appear) * 8.0);
            let resp = egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
                ui.set_opacity(fade.min(appear));
                egui::Frame::new()
                    .fill(style::bg_popup())
                    .stroke(style::stroke_default())
                    .corner_radius(CornerRadius::same(style::R_LG))
                    .shadow(style::SHADOW_POPUP)
                    .inner_margin(egui::Margin { left: 12, right: 8, top: 10, bottom: 10 })
                    .show(ui, |ui| {
                        ui.set_max_width(380.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_8;
                            style::icon(ui, t.kind.icon(), 16.0, t.kind.color());
                            ui.add(egui::Label::new(RichText::new(&t.text).color(style::TEXT_PRIMARY).size(style::TS_BODY)).wrap());
                            if t.kind == style::ToastKind::Error {
                                ui.add_space(style::SP_4);
                                if btn(Kind::Ghost, "").icon(Icon::Close).small().tip("Dismiss").ui(ui).clicked() {
                                    close = Some(t.id);
                                }
                            }
                        });
                    });
            });
            if resp.response.contains_pointer() && t.kind != style::ToastKind::Error {
                keep = Some(t.id);
            }
            y -= size.y + style::SP_8;
        }
        if let Some(id) = close {
            self.toasts.retain(|t| t.id != id);
        }
        if let Some(id) = keep {
            if let Some(t) = self.toasts.iter_mut().find(|t| t.id == id) {
                // Hovering holds the toast at full opacity.
                t.at = t.at.max(now - 1.0);
            }
        }
        if self.toasts.iter().any(|t| t.kind != style::ToastKind::Error) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// The command palette (Ctrl+Shift+K): a dimmed backdrop, a search field, grouped
    /// fuzzy-matched results with icons and shortcut hints, keyboard navigation and an
    /// empty state that offers quick connect / Ask AI (CP-1…CP-5).
    fn command_palette(&mut self, ctx: &egui::Context) {
        let Some((mut query, mut sel)) = self.palette.take() else { return };
        let in_session = matches!(self.active, Active::Session(_));
        let q = query.trim().to_string();
        let mut items: Vec<PItem> = vec![];
        let mut add = |group: PGroup, icon: Icon, title: String, sub: String, mono_sub: bool, keys: &'static str, act: PAct, extra: &[&str]| {
            if q.is_empty() {
                items.push(PItem { group, icon, title, sub, mono_sub, keys, act, score: 0, hits: vec![] });
                return;
            }
            let mut best = fuzzy_match(&q, &title).map(|(sc, h)| (sc + 20, h));
            for e in extra {
                if let Some((sc, _)) = fuzzy_match(&q, e) {
                    if best.as_ref().map(|b| sc > b.0).unwrap_or(true) {
                        best = Some((sc, vec![]));
                    }
                }
            }
            if let Some((score, hits)) = best {
                items.push(PItem { group, icon, title, sub, mono_sub, keys, act, score, hits });
            }
        };
        // Actions.
        add(PGroup::Actions, Icon::Plus, "New thread".into(), String::new(), false, "Ctrl+Shift+N", PAct::NewThread, &["chat", "ask", "agent", "goal", "conversation"]);
        add(PGroup::Actions, Icon::Terminal, "New local terminal".into(), String::new(), false, "Ctrl+Shift+T", PAct::Local, &["shell", "tab"]);
        add(PGroup::Actions, Icon::Server, "New host…".into(), String::new(), false, "", PAct::NewHost, &["add server"]);
        if let Active::Session(id) = self.active {
            let s = self.sessions.iter().find(|s| s.id == id);
            let ssh = s.map(|s| !s.is_local).unwrap_or(false);
            let handoff = s.is_some_and(|s| s.handoff);
            add(PGroup::Actions, Icon::Sparkle, "Show / hide AI in the terminal".into(), String::new(), false, "Ctrl+Shift+L", PAct::ToggleAi, &["assistant", "chat", "agent", "conversation", "cards", "timeline"]);
            add(PGroup::Actions, Icon::Panel, "Switch focus: terminal / AI input".into(), String::new(), false, "Ctrl+`", PAct::SwitchPane, &["focus", "pane", "keyboard"]);
            add(PGroup::Actions, Icon::Sparkle, "Explain selection or latest output".into(), String::new(), false, "Ctrl+Shift+E", PAct::Explain, &["ai"]);
            if ssh {
                add(PGroup::Actions, Icon::Folder, "Open SFTP browser".into(), String::new(), false, "Ctrl+Shift+S", PAct::Sftp, &["files", "upload", "download"]);
            }
            if !handoff {
                add(PGroup::Actions, Icon::Refresh, "Reconnect".into(), String::new(), false, "", PAct::Reconnect, &["restart"]);
            }
            add(PGroup::Actions, Icon::Close, "Close thread".into(), String::new(), false, "Ctrl+Shift+W", PAct::CloseTab, &["session", "disconnect"]);
        }
        add(PGroup::Actions, Icon::Panel, if self.sidebar_collapsed { "Expand sidebar" } else { "Collapse sidebar" }.into(), String::new(), false, "", PAct::ToggleSidebar, &[]);
        let up = match &self.updater.release {
            Some(r) => format!("Update TermAI to {}", r.version),
            None => "Check for updates".to_string(),
        };
        add(PGroup::Actions, Icon::Download, up, format!("TermAI {}", crate::update::VERSION), false, "", PAct::Updates, &["update", "upgrade", "version", "release", "new"]);
        // View: both zooms.
        let (zs, fs) = (crate::zoom::pct(self.vault.settings.ui_scale), format!("Now {} px", self.vault.settings.font_size as i32));
        for (icon, text, keys, z) in VIEW_ZOOM {
            let sub = if matches!(z, Zoom::In(Target::Ui) | Zoom::Out(Target::Ui) | Zoom::Reset(Target::Ui)) { format!("Now {zs}") } else { fs.clone() };
            add(PGroup::View, *icon, text.to_string(), sub, false, keys, PAct::Zoom(*z), &["zoom", "scale", "size", "font", "bigger", "smaller", "view"]);
        }
        // Hosts.
        for h in &self.vault.hosts {
            let user = if h.username.trim().is_empty() { String::new() } else { format!("{}@", h.username.trim()) };
            let sub = format!("{user}{}{}", h.address.trim(), if h.port != 22 { format!(":{}", h.port) } else { String::new() });
            let mut extra: Vec<&str> = vec![h.address.as_str()];
            extra.extend(h.tags.iter().map(|t| t.as_str()));
            add(PGroup::Hosts, Icon::Server, h.title(), sub, true, "", PAct::Host(Box::new(h.clone())), &extra);
        }
        // Threads: the latest few, or every one that matches.
        let now_s = vault::now_secs();
        for m in self.threads.list.iter().filter(|m| !q.is_empty() || !m.archived).take(if q.is_empty() { 6 } else { usize::MAX }) {
            let sub = format!("{} · {}{}", m.host, crate::pages::ago(now_s.saturating_sub(m.updated)), if m.archived { " · archived" } else { "" });
            add(PGroup::Threads, if m.prompts > 0 { Icon::Chat } else { Icon::Clock }, m.title.clone(), sub, false, "", PAct::Thread(m.id.clone()), &[m.host.as_str(), m.preview.as_str(), "resume", "thread", "history"]);
        }
        // Snippets (they run in the current session).
        if in_session {
            for sn in &self.vault.snippets {
                let first = sn.script.lines().next().unwrap_or("").to_string();
                add(PGroup::Snippets, Icon::Braces, sn.label.clone(), first, true, "", PAct::Snippet(sn.script.clone()), &[sn.script.as_str()]);
            }
        }
        // Go to.
        for (name, icon, p) in [
            ("Hosts", Icon::Server, Page::Hosts),
            ("Keychain", Icon::Key, Page::Keychain),
            ("Port forwarding", Icon::Forward, Page::Forwarding),
            ("Snippets", Icon::Braces, Page::Snippets),
            ("Known hosts", Icon::Shield, Page::KnownHosts),
            ("History", Icon::Clock, Page::History),
            ("Settings", Icon::Gear, Page::Settings),
        ] {
            let keys = if p == Page::History { "Ctrl+Shift+H" } else { "" };
            add(PGroup::GoTo, icon, name.into(), String::new(), false, keys, PAct::Page(p), &[]);
        }
        // Quick connect / Ask AI, pinned first when the query looks like one.
        if !q.is_empty() {
            let looks_target = !q.contains(' ') && (q.contains('@') || q.contains('.') || q.contains(':')) || q.starts_with("ssh ");
            let natural = q.split_whitespace().count() >= 3 && !q.starts_with("ssh ");
            let nothing = items.is_empty();
            if (looks_target || (nothing && !q.contains(' '))) && parse_quick(&q).is_some() {
                items.push(PItem { group: PGroup::Top, icon: Icon::Lightning, title: format!("Quick connect: ssh {}", q.trim_start_matches("ssh ")), sub: "Connect without saving".into(), mono_sub: false, keys: "", act: PAct::Quick(q.clone()), score: if looks_target { 10_000 } else { 0 }, hits: vec![] });
            }
            if in_session {
                let g = if natural || nothing { PGroup::Top } else { PGroup::Ai };
                items.push(PItem { group: g, icon: Icon::Sparkle, title: format!("Ask AI: {q}"), sub: "Ask in this session's AI conversation".into(), mono_sub: false, keys: "", act: PAct::Ask(q.clone()), score: if natural { 9_000 } else { 0 }, hits: vec![] });
            }
        }
        // Group, then best match first inside each group (stable for an empty query).
        items.sort_by(|a, b| a.group.cmp(&b.group).then(b.score.cmp(&a.score)));
        let nothing_matched = !q.is_empty() && items.iter().all(|i| matches!(i.group, PGroup::Top | PGroup::Ai));
        let n = items.len();
        sel = sel.min(n.saturating_sub(1));

        let mut chosen: Option<usize> = None;
        let mut close = false;
        let mut moved = false;
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::CTRL, Key::N) {
                sel = if n == 0 { 0 } else { (sel + 1) % n };
                moved = true;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::CTRL, Key::P) {
                sel = if n == 0 { 0 } else { (sel + n - 1) % n };
                moved = true;
            }
            if i.consume_key(Modifiers::NONE, Key::PageDown) {
                sel = (sel + 8).min(n.saturating_sub(1));
                moved = true;
            }
            if i.consume_key(Modifiers::NONE, Key::PageUp) {
                sel = sel.saturating_sub(8);
                moved = true;
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) && n > 0 {
                chosen = Some(sel);
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                close = true;
            }
        });

        // Backdrop: dims the app and closes the palette on click.
        let screen = ctx.content_rect();
        let backdrop = egui::Area::new(egui::Id::unique("palette_backdrop")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(r, CornerRadius::ZERO, style::BG_BACKDROP);
            resp
        });
        if backdrop.inner.clicked() {
            close = true;
        }

        let width = 640.0f32.min(screen.width() - 40.0);
        // The list shrinks so the palette never runs off a short window (large zoom).
        let top = (screen.height() * 0.12).clamp(48.0, 120.0);
        let list_h = (screen.height() - top - 52.0 - 34.0 - style::SP_24).clamp(120.0, 400.0);
        egui::Area::new(egui::Id::unique("palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, [0.0, top])
            .show(ctx, |ui| {
                style::dialog_frame().inner_margin(egui::Margin::ZERO).show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    // Search row (52 px).
                    ui.allocate_ui_with_layout(egui::vec2(width, 52.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_height(52.0);
                        ui.add_space(style::SP_16);
                        style::icon(ui, Icon::Search, 16.0, style::TEXT_TERTIARY);
                        ui.add_space(style::SP_8);
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut query)
                                // Inter sits high in its line box: a top inset puts the text on the icon's centre line.
                                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 5, bottom: 0 }))
                                .hint_text(RichText::new("Search hosts, snippets and actions, or type user@host").size(style::TS_TITLE).color(style::TEXT_TERTIARY))
                                .desired_width(ui.available_width() - style::SP_16)
                                .font(style::ui_font(style::TS_TITLE)),
                        );
                        r.request_focus();
                        if r.changed() {
                            sel = 0;
                        }
                    });
                    palette_divider(ui);
                    let mut last_group = None;
                    egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                        egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 6)).show(ui, |ui| {
                            if nothing_matched {
                                ui.horizontal(|ui| {
                                    ui.add_space(style::SP_12);
                                    ui.label(RichText::new(format!("No hosts, snippets or actions match \u{201c}{q}\u{201d}.")).color(style::TEXT_TERTIARY).size(style::TS_SMALL));
                                });
                                ui.add_space(style::SP_8);
                            }
                            if n == 0 {
                                ui.add_space(style::SP_16);
                                ui.vertical_centered(|ui| {
                                    style::icon(ui, Icon::Search, 20.0, style::TEXT_TERTIARY);
                                    ui.add_space(style::SP_8);
                                    ui.label(RichText::new("Nothing matches").color(style::TEXT_SECONDARY));
                                    ui.add_space(style::SP_2);
                                    ui.label(RichText::new("Try a host name, an address or an action.").color(style::TEXT_TERTIARY).size(style::TS_SMALL));
                                });
                                ui.add_space(style::SP_16);
                            }
                            for (i, it) in items.iter().enumerate() {
                                if last_group != Some(it.group) {
                                    last_group = Some(it.group);
                                    if let Some(h) = it.group.header() {
                                        if i > 0 {
                                            ui.add_space(style::SP_4);
                                        }
                                        style::menu_header(ui, h);
                                    }
                                }
                                let resp = palette_row(ui, it, i == sel);
                                if i == sel && moved {
                                    resp.scroll_to_me(None);
                                }
                                if resp.hovered() && ui.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO) {
                                    sel = i;
                                }
                                if resp.clicked() {
                                    chosen = Some(i);
                                }
                            }
                        });
                    });
                    // Footer with key hints.
                    palette_divider(ui);
                    ui.horizontal(|ui| {
                        ui.set_height(32.0);
                        ui.add_space(style::SP_12);
                        ui.spacing_mut().item_spacing.x = style::SP_4;
                        for (k, label) in [("↑↓", "navigate"), ("↵", "open"), ("Esc", "close")] {
                            style::kbd(ui, k);
                            ui.label(RichText::new(label).color(style::TEXT_TERTIARY).size(style::TS_SMALL));
                            ui.add_space(style::SP_8);
                        }
                    });
                });
            });

        if let Some(i) = chosen {
            let act = items.into_iter().nth(i).map(|x| x.act);
            if let Some(act) = act {
                self.palette_run(act, ctx);
            }
            return;
        }
        if !close {
            self.palette = Some((query, sel));
        }
    }

    fn palette_run(&mut self, act: PAct, ctx: &egui::Context) {
        let sid = if let Active::Session(id) = self.active { Some(id) } else { None };
        match act {
            PAct::Host(h) => self.connect_host(*h, ctx),
            PAct::Thread(id) => self.show_thread(&id, ctx),
            PAct::NewThread => self.new_thread_screen(),
            PAct::Quick(s) => {
                if let Some(h) = parse_quick(&s) {
                    self.connect_host(h, ctx);
                }
            }
            PAct::Snippet(script) => {
                if let Some(id) = sid {
                    self.run_command(id, &script);
                }
            }
            PAct::Ask(q) => {
                if let Some(id) = sid {
                    if let Some(s) = self.session_mut(id) {
                        crate::ai_bar::open_conversation(s);
                    }
                    self.send_chat(id, q, ctx);
                }
            }
            PAct::Local => {
                self.open_local(ctx);
            }
            PAct::NewHost => {
                self.active = Active::Vault;
                self.page = Page::Hosts;
                self.host_editor = Some((Host::default(), String::new(), true));
            }
            PAct::Page(p) => {
                self.active = Active::Vault;
                self.page = p;
            }
            PAct::ToggleAi => {
                if let Some(s) = sid.and_then(|id| self.session_mut(id)) {
                    crate::ai_bar::toggle_ai_cards(ctx, s);
                }
            }
            PAct::Explain => {
                if let Some(id) = sid {
                    let text = self.session_mut(id).and_then(|s| s.term.selection_text().or_else(|| Some(s.term.recent_text(30))));
                    if let Some(t) = text {
                        self.explain(id, t, ctx);
                    }
                }
            }
            PAct::Sftp => {
                if let Some(id) = sid {
                    self.open_sftp(id, ctx);
                }
            }
            PAct::Reconnect => {
                if let Some(id) = sid {
                    self.reconnect(id, ctx);
                }
            }
            PAct::CloseTab => {
                if let Some(id) = sid {
                    self.close_session(id);
                }
            }
            PAct::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            PAct::Updates => self.open_updates(ctx),
            PAct::Zoom(z) => crate::zoom::request(ctx, z),
            PAct::SwitchPane => {
                if let Some(s) = sid.and_then(|id| self.session_mut(id)) {
                    let p = crate::focus::toggled(s.pane.active);
                    crate::workspace::activate_pane(ctx, s, p);
                }
            }
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        self.frames += 1;
        if self.frames >= SCREENSHOT_FRAME && !self.shot_requested {
            self.shot_requested = true;
            let slot = self.shot_image.clone();
            let ctx2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                *slot.lock().unwrap() = Some(img);
                ctx2.request_repaint();
            })));
        }
        let img = self.shot_image.lock().unwrap().take();
        if let Some(img) = img {
            let [w, h] = img.resolution();
            let mut buf = image::RgbaImage::new(w as u32, h as u32);
            for (i, px) in img.pixels().iter().enumerate() {
                let [r, g, b, a] = px.to_array();
                buf.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba([r, g, b, a]));
            }
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = buf.save(&path) {
                eprintln!("could not save screenshot: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frames > SCREENSHOT_FRAME + 600 {
            std::process::exit(1);
        }
    }
}

/// Shared (title, message) list that background port-forward threads report into.
type ForwardSink = Arc<Mutex<Vec<(String, String)>>>;
static FORWARD_SINK: std::sync::OnceLock<ForwardSink> = std::sync::OnceLock::new();

/// What the model is told about a step that never got its result: it waited for the
/// person's OK, or it was still running, when the agent was stopped.
pub const STOPPED_AT_APPROVAL: &str = "Not run: the person stopped the agent instead of approving it.";
pub const STOPPED_RUNNING: &str = "Stopped by the person before this finished.";

/// Agent timing (see MECHANICS.md). Shells without the finished-marker: a command counts
/// as done once at least this long has passed…
pub const AGENT_MIN_WAIT: f64 = 1.0;
/// …and the session has printed nothing for this long.
pub const AGENT_QUIET_SECS: f64 = 1.5;
/// How long run_command / wait watch when the model doesn't say.
pub const AGENT_DEFAULT_WAIT: f64 = 30.0;
/// The longest single watch the model may ask for (it can ask again and again).
pub const AGENT_LONGEST_WAIT: f64 = 600.0;
/// After typing into a program, report back once it is quiet, or after this long.
pub const AGENT_SEND_WAIT: f64 = 4.0;
/// A running command that printed nothing for this long and ends in a prompt-like
/// line ("[Y/n]", "Password:") is reported as waiting for input.
pub const AGENT_PROMPT_QUIET: f64 = 5.0;
/// The shell's own prompt showing this long without the finished-marker means the
/// command ended anyway (stopped with Ctrl+C, or never started).
pub const AGENT_PROMPT_BACK: f64 = 1.5;
/// Times per goal the model is told to carry on after an in-between message.
pub const AGENT_NUDGES: u8 = 2;
/// The most output characters handed back to the AI per step (start and end are kept).
pub const AGENT_OUTPUT_CHARS: usize = 6000;

/// Terminal text without the lines that carry TermAI's finished-marker.
pub fn without_marker_lines(t: &str) -> String {
    t.lines().filter(|l| !l.contains("7717")).collect::<Vec<_>>().join("\n")
}

/// Where the built-in agent's file tools reach a session's files, and the path
/// resolved against the shell's current folder. None when an SSH session has no
/// open connection.
pub fn agent_file_target(s: &Session, path: &str) -> Option<(crate::agent_files::Host, String)> {
    use crate::agent_files::{resolve_path, Host};
    if s.is_local {
        let home = directories::UserDirs::new().map(|d| d.home_dir().to_string_lossy().to_string());
        return Some((Host::Local, resolve_path(path, s.term.cwd.as_deref(), home.as_deref(), cfg!(windows))));
    }
    let ssh = s.handle.ssh.lock().ok()?.clone()?;
    Some((Host::Ssh(ssh), resolve_path(path, s.term.cwd.as_deref(), None, false)))
}

/// Keeps the start and the end of a long text (errors are usually at the end).
pub fn clip_middle(t: &str, max: usize) -> String {
    if t.len() <= max {
        return t.to_string();
    }
    let mut head = max / 4;
    while !t.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = t.len() - (max - head);
    while !t.is_char_boundary(tail) {
        tail += 1;
    }
    let cut = t[head..tail].lines().count();
    format!("{}\n…({cut} lines cut)…\n{}", &t[..head], &t[tail..])
}

/// "4.2 s", "45 s", "3 min 05 s".
pub fn secs_label(s: f64) -> String {
    let s = s.max(0.0);
    if s < 10.0 {
        format!("{s:.1} s")
    } else if s < 60.0 {
        format!("{s:.0} s")
    } else {
        format!("{} min {:02} s", (s / 60.0) as u64, (s % 60.0) as u64)
    }
}

/// The first line of a text, cut to `max` characters.
pub fn one_line(t: &str, max: usize) -> String {
    let first = t.lines().next().unwrap_or("").trim();
    let more = t.lines().count() > 1;
    if first.chars().count() > max {
        format!("{}…", first.chars().take(max).collect::<String>())
    } else if more {
        format!("{first} …")
    } else {
        first.to_string()
    }
}

/// Whether a line is a shell's own prompt ("PS C:\Users\x>", "deploy@web-01:~$", "root@db:/# "),
/// i.e. the shell is back and no command is running any more.
pub fn is_shell_prompt(line: &str) -> bool {
    let l = line.trim_end();
    if crate::termview::windows_prompt(l) {
        return true;
    }
    let shellish = l.contains('@') || l.contains('~') || l.starts_with("bash-") || l.starts_with("sh-") || l.len() <= 2;
    (l.ends_with('$') || l.ends_with('#') || l.ends_with('%')) && shellish && !l.contains("[y/n]")
}

/// Whether the last line on screen looks like a program asking for something.
pub fn looks_like_prompt(line: &str) -> bool {
    let l = line.trim().to_lowercase();
    if l.is_empty() {
        return false;
    }
    ["[y/n]", "(y/n)", "[yes/no]", "(yes/no", "y/n?", "password", "passphrase", "press enter", "press any key", "continue?", "(end)", "--more--"]
        .iter()
        .any(|p| l.contains(p))
        || l.ends_with('?')
        || l.ends_with(':')
        || l.ends_with('$')
        || l.ends_with('#')
        || l.ends_with('>')
}
pub const SCREENSHOT_FRAME: u64 = 120;

const ERROR_MARKERS: &[&str] = &[
    "command not found",
    "No such file or directory",
    "Permission denied",
    "is not recognized as",
    "failed because",
    "Failed to",
    "fatal:",
    "error:",
    "Error:",
    "ERROR",
    "Traceback (most recent call last)",
    "Segmentation fault",
    "Connection refused",
    "cannot access",
];

pub fn parse_quick(s: &str) -> Option<Host> {
    let mut words = s.split_whitespace().peekable();
    if words.peek() == Some(&"ssh") {
        words.next();
    }
    let mut target = None;
    let mut port: Option<u16> = None;
    let mut user_flag: Option<String> = None;
    while let Some(w) = words.next() {
        match w {
            "-p" => port = words.next().and_then(|p| p.parse().ok()),
            "-l" => user_flag = words.next().map(str::to_string),
            _ if w.starts_with("-p") && w.len() > 2 => port = w[2..].parse().ok(),
            _ if w.starts_with('-') => {}
            _ => target = Some(w.to_string()),
        }
    }
    let target = target?;
    let (user, rest) = match target.split_once('@') {
        Some((u, r)) => (u.to_string(), r.to_string()),
        None => (user_flag.unwrap_or_default(), target.clone()),
    };
    let (addr, inline_port) = match rest.rsplit_once(':') {
        Some((a, p)) if p.parse::<u16>().is_ok() => (a.to_string(), p.parse().ok()),
        _ => (rest.clone(), None),
    };
    if addr.is_empty() {
        return None;
    }
    Some(Host { label: addr.clone(), address: addr, port: port.or(inline_port).unwrap_or(22), username: user, ..Default::default() })
}

#[cfg(test)]
mod agent_transition_tests {
    use super::*;

    fn session_with_agent() -> (App, u64, egui::Context) {
        let ctx = egui::Context::default();
        let opts = crate::Options { demo: Some("test".into()), ..Default::default() };
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), opts);
        app.vault.settings.ai.openai_base_url = "http://127.0.0.1:0/v1".into();
        let sid = app.new_id();
        let mut s = Session::new(sid, "box".into(), None, String::new(), false, dead_handle(), 1000);
        s.agent_mode = false;
        s.agent = Some(AgentRun::new(String::new()));
        app.sessions.push(s);
        (app, sid, ctx)
    }

    #[test]
    fn local_commands_preserve_approval_after_switch_to_chat() {
        let (mut app, sid, ctx) = session_with_agent();
        let s = app.session_mut(sid).unwrap();
        s.agent.as_mut().unwrap().waiting_approval = true;
        let mut step = Step::new(ai::ToolCall { id: "1".into(), name: "run_command".into(), args: serde_json::json!({"command":"ls"}) });
        step.state = StepState::Approval;
        s.chat.push(ChatItem::of(ItemKind::Step(Box::new(step))));
        for command in ["/help", "/model"] {
            app.send_chat(sid, command.into(), &ctx);
            let s = app.session_mut(sid).unwrap();
            assert!(s.agent.as_ref().unwrap().waiting_approval);
            assert!(matches!(&s.chat[0].kind, ItemKind::Step(st) if st.state == StepState::Approval));
            assert!(matches!(s.chat.last().unwrap().kind, ItemKind::Notice));
        }
    }

    #[test]
    fn explain_ignores_the_stopped_agents_reply() {
        let (mut app, sid, ctx) = session_with_agent();
        app.session_mut(sid).unwrap().thinking = true;
        app.ai_jobs.insert(99, (sid, AiPurpose::Chat));
        app.ai_jobs.insert(100, (sid, AiPurpose::Bar));
        app.ai_jobs.insert(101, (sid + 1, AiPurpose::Chat));
        app.explain(sid, "output".into(), &ctx);
        let reply = ai::Reply { ticket: 99, result: Ok(ai::Answer { text: "stale".into(), ..Default::default() }) };
        app.handle_ai_reply(reply, &ctx);
        assert!(app.ai_jobs.contains_key(&100) && app.ai_jobs.contains_key(&101));
        assert!(app.ai_jobs.values().any(|job| *job == (sid, AiPurpose::Chat)));
        let s = app.session_mut(sid).unwrap();
        assert!(s.thinking && s.agent.is_none());
        assert_eq!(s.chat.len(), 1);
        assert!(s.chat[0].text.contains("output"));
    }

    #[test]
    fn message_queue_queues_drains_fifo_pauses_on_stop_and_edits() {
        let (mut app, sid, ctx) = session_with_agent();
        // Built-in agent busy: follow-ups queue instead of dropping.
        {
            let s = app.session_mut(sid).unwrap();
            s.agent_mode = true;
            s.thinking = true;
            s.chat_refs.push(crate::mentions::ThreadRef { thread: "t1".into(), title: "srv".into(), note: "note".into() });
        }
        app.send_chat(sid, "first follow-up".into(), &ctx);
        app.send_chat(sid, "second follow-up".into(), &ctx);
        app.send_chat(sid, "third follow-up".into(), &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert_eq!(s.chat_queue.len(), 3);
            assert_eq!(s.chat_queue[0].text, "first follow-up");
            assert_eq!(s.chat_queue[1].text, "second follow-up");
            assert_eq!(s.chat_queue[2].text, "third follow-up");
            assert!(!s.chat_queue_paused);
        }

        // Local slash commands still run immediately even while thinking.
        app.send_chat(sid, "/help".into(), &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert_eq!(s.chat_queue.len(), 3);
            assert!(matches!(s.chat.last().unwrap().kind, ItemKind::Notice));
        }

        // Move up, remove, and edit queue operations.
        app.queue_move_up(sid, 2);
        assert_eq!(app.session_mut(sid).unwrap().chat_queue[1].text, "third follow-up");
        app.queue_remove(sid, 1);
        assert_eq!(app.session_mut(sid).unwrap().chat_queue.len(), 2);
        app.queue_edit(sid, 1);
        {
            let s = app.session_mut(sid).unwrap();
            assert_eq!(s.chat_queue.len(), 1);
            assert_eq!(s.chat_input, "second follow-up");
            assert!(s.term.view.ai_mode);
        }
        // Re-queue edited item so we have 2 items in FIFO order.
        let edited = std::mem::take(&mut app.session_mut(sid).unwrap().chat_input);
        app.send_chat(sid, edited, &ctx);
        assert_eq!(app.session_mut(sid).unwrap().chat_queue.len(), 2);

        // Clicking Stop preserves queued messages and pauses auto-drain.
        app.stop_agent(sid);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(!s.thinking && s.agent.is_none());
            assert_eq!(s.chat_queue.len(), 2);
            assert!(s.chat_queue_paused);
        }
        // Draining while paused must NOT auto-fire.
        app.drain_chat_queues(&ctx);
        assert_eq!(app.session_mut(sid).unwrap().chat_queue.len(), 2);

        // "Send next" unpauses and fires item 0 in FIFO order.
        app.queue_send_now(sid, &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(!s.chat_queue_paused);
            assert!(s.thinking);
            assert_eq!(s.chat_queue.len(), 1);
            assert_eq!(s.chat.last().unwrap().text, "first follow-up");
        }

        // Completing the turn automatically drains item 1 via drain_chat_queues.
        {
            let s = app.session_mut(sid).unwrap();
            s.thinking = false;
            s.agent = None;
        }
        app.drain_chat_queues(&ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(s.thinking);
            assert!(s.chat_queue.is_empty());
            assert_eq!(s.chat.last().unwrap().text, "second follow-up");
        }
    }

    #[test]
    fn message_queue_preserves_waiting_approval_steering() {
        let (mut app, sid, ctx) = session_with_agent();
        {
            let s = app.session_mut(sid).unwrap();
            s.agent_mode = true;
            s.thinking = false;
            s.agent.as_mut().unwrap().waiting_approval = true;
        }
        app.send_chat(sid, "try a different approach".into(), &ctx);
        let s = app.session_mut(sid).unwrap();
        assert!(s.chat_queue.is_empty(), "steering while waiting for approval should send immediately");
        assert!(s.thinking);
        assert_eq!(s.chat.last().unwrap().text, "try a different approach");
    }

    #[test]
    fn parse_error_and_multi_tool_calls_handled_cleanly() {
        let (mut app, sid, ctx) = session_with_agent();
        app.session_mut(sid).unwrap().agent_mode = true;
        // Malformed tool JSON yields a clear retry result instead of "No command was given".
        let bad = ai::ToolCall {
            id: "bad1".into(),
            name: "run_command".into(),
            args: serde_json::json!({"_parse_error": "unexpected EOF"}),
        };
        app.agent_act(sid, String::new(), bad, &ctx);
        let s = app.session_mut(sid).unwrap();
        let ItemKind::Step(st) = &s.chat.last().unwrap().kind else { panic!("expected step") };
        assert_eq!(st.state, StepState::Failed);
        assert!(st.result.as_deref().unwrap_or("").contains("not valid JSON"));

        // Multiple tool calls from one reply are queued onto AgentRun::pending_calls.
        app.ai_jobs.insert(77, (sid, AiPurpose::Chat));
        let c2 = ai::ToolCall { id: "c2".into(), name: "run_command".into(), args: serde_json::json!({"command": "echo 2"}) };
        let c3 = ai::ToolCall { id: "c3".into(), name: "run_command".into(), args: serde_json::json!({"command": "echo 3"}) };
        // Use read_only + send_input approval so the agent stays active and we can inspect pending_calls.
        app.vault.settings.ai.autonomy = "read_only".into();
        let reply = ai::Reply {
            ticket: 77,
            result: Ok(ai::Answer {
                calls: vec![
                    ai::ToolCall { id: "s1".into(), name: "send_input".into(), args: serde_json::json!({"text": "yes"}) },
                    c2,
                    c3,
                ],
                ..Default::default()
            }),
        };
        app.handle_ai_reply(reply, &ctx);
        let s = app.session_mut(sid).unwrap();
        let a = s.agent.as_ref().unwrap();
        assert!(a.waiting_approval, "send_input in read_only mode must ask for approval");
        assert_eq!(a.pending_calls.len(), 2, "extra tool calls must not be silently dropped");
    }

    #[test]
    fn start_forward_never_attaches_to_unrelated_session() {
        let (mut app, unrelated_sid, ctx) = session_with_agent();
        let h = Host { id: "host-fw".into(), label: "fw-host".into(), address: "192.0.2.55".into(), ..Default::default() };
        app.vault.hosts.push(h);
        let rule = vault::PortForward { id: "pf1".into(), host_id: "host-fw".into(), ..Default::default() };
        app.start_forward(rule, &ctx);
        // Must NEVER attach to the unrelated existing session.
        assert!(app.pending_forwards.iter().all(|(sid, _)| *sid != unrelated_sid));
        if let Some(pp) = app.password_prompt.as_ref() {
            assert_eq!(pp.pending_forward.as_ref().map(|r| r.id.as_str()), Some("pf1"));
            assert!(app.pending_forwards.is_empty());
        } else {
            assert_eq!(app.pending_forwards.len(), 1);
            assert_ne!(app.pending_forwards[0].0, unrelated_sid);
        }
    }

    #[test]
    fn known_hosts_replaces_only_matching_algorithm() {
        let (mut app, sid, ctx) = session_with_agent();
        app.vault.known_hosts.push(KnownHost { host: "srv.example".into(), port: 22, algorithm: "ssh-ed25519".into(), fingerprint: "SHA256:old-ed".into() });
        app.vault.known_hosts.push(KnownHost { host: "srv.example".into(), port: 22, algorithm: "rsa-sha2-256".into(), fingerprint: "SHA256:keep-rsa".into() });
        app.host_keys.push((
            sid,
            HostKeyPrompt {
                host: "srv.example".into(),
                port: 22,
                algorithm: "ssh-ed25519".into(),
                fingerprint: "SHA256:new-ed".into(),
                previous: Some("SHA256:old-ed".into()),
                reply: None,
            },
        ));
        app.answer_host_key(sid, Some(true), &ctx);
        assert_eq!(app.vault.known_hosts.len(), 2);
        assert!(app.vault.known_hosts.iter().any(|k| k.algorithm == "rsa-sha2-256" && k.fingerprint == "SHA256:keep-rsa"));
        assert!(app.vault.known_hosts.iter().any(|k| k.algorithm == "ssh-ed25519" && k.fingerprint == "SHA256:new-ed"));
    }

    #[test]
    fn compact_session_chat_shrinks_history_and_archives_older_turns() {
        let (mut app, sid, _ctx) = session_with_agent();
        let s = app.session_mut(sid).unwrap();
        s.agent = None;
        for i in 0..10 {
            s.chat.push(ChatItem::user(format!("question {i}: {}", "details ".repeat(40))));
            s.chat.push(ChatItem::assistant(format!("answer {i}: {}", "output ".repeat(40))));
        }
        let (before, after) = App::compact_session_chat(s).expect("should compact long chat");
        assert!(after < before, "compacted tokens ({after}) should be less than before ({before})");
        assert!(!s.chat_archive.is_empty(), "older turns should be archived so timeline stays intact");
        assert!(matches!(s.chat[0].kind, ItemKind::Nudge));
    }

    #[test]
    fn compact_refused_while_agent_is_capturing_or_waiting_approval() {
        let (mut app, sid, ctx) = session_with_agent();
        let step_idx = {
            let s = app.session_mut(sid).unwrap();
            for i in 0..8 {
                s.chat.push(ChatItem::user(format!("question {i}: {}", "details ".repeat(40))));
                s.chat.push(ChatItem::assistant(format!("answer {i}: {}", "output ".repeat(40))));
            }
            let mut step = Step::new(ai::ToolCall { id: "s-cap".into(), name: "run_command".into(), args: serde_json::json!({"command": "echo hi"}) });
            step.state = StepState::Approval;
            let idx = s.chat.len();
            s.chat.push(ChatItem::of(ItemKind::Step(Box::new(step))));
            s.agent.as_mut().unwrap().waiting_approval = true;
            idx
        };

        // Waiting for approval: /compact must refuse without shifting s.chat indices.
        app.send_chat(sid, "/compact".into(), &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(s.chat_archive.is_empty(), "/compact must not drain s.chat while waiting for approval");
            assert!(matches!(&s.chat[step_idx].kind, ItemKind::Step(st) if st.call.id == "s-cap"));
            assert!(matches!(s.chat.last().unwrap().kind, ItemKind::Notice));
            assert!(s.chat.last().unwrap().text.contains("Can't compact"));
        }

        // Capturing command output: /compact must also refuse without invalidating Capture.item.
        {
            let s = app.session_mut(sid).unwrap();
            let a = s.agent.as_mut().unwrap();
            a.waiting_approval = false;
            a.capturing = Some(Capture { mark: 0, began: 0.0, until: 10.0, item: step_idx });
        }
        assert!(App::compact_session_chat(app.session_mut(sid).unwrap()).is_none());
        app.send_chat(sid, "/compact".into(), &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(s.chat_archive.is_empty());
            assert!(matches!(&s.chat[step_idx].kind, ItemKind::Step(st) if st.call.id == "s-cap"));
        }

        // /clear stops the active agent cleanly instead of leaving orphaned jobs.
        app.ai_jobs.insert(4242, (sid, AiPurpose::Chat));
        app.session_mut(sid).unwrap().thinking = true;
        app.send_chat(sid, "/clear".into(), &ctx);
        assert!(!app.ai_jobs.contains_key(&4242));
        let s = app.session_mut(sid).unwrap();
        assert!(s.agent.is_none() && !s.thinking);
        assert!(s.chat.is_empty());
    }

    #[test]
    fn compact_saves_full_thread_before_compacting_and_starts_new_link() {
        let (mut app, sid, ctx) = session_with_agent();
        let dir = std::env::temp_dir().join(format!("termai-compact-thread-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        app.threads = crate::threads::Store::open_at(dir.clone());
        {
            let s = app.session_mut(sid).unwrap();
            s.agent = None;
            s.thinking = false;
            for i in 0..10 {
                s.chat.push(ChatItem::user(format!("question {i}: {}", "details ".repeat(40))));
                s.chat.push(ChatItem::assistant(format!("answer {i}: {}", "output ".repeat(40))));
            }
        }
        app.send_chat(sid, "/compact".into(), &ctx);
        crate::threads::flush_disk_writes();

        // Full pre-compaction thread must be saved intact on disk.
        assert_eq!(app.threads.list.len(), 1, "original thread must be persisted before compaction");
        let saved_id = app.threads.list[0].id.clone();
        let loaded = app.threads.load(&saved_id).expect("saved thread should load from disk");
        assert_eq!(loaded.body.items.len(), 20, "all 20 original chat items must remain intact in History");

        // Session must be detached onto a fresh thread link so subsequent saves don't overwrite `saved_id`.
        let s = app.session_mut(sid).unwrap();
        assert!(s.thread.id.is_none(), "compacted session must start a new thread link");
        assert!(!s.chat_archive.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chat_queue_pauses_on_ai_error_and_session_closed() {
        let (mut app, sid, ctx) = session_with_agent();
        {
            let s = app.session_mut(sid).unwrap();
            s.agent_mode = true;
            s.thinking = true;
        }
        app.send_chat(sid, "queued one".into(), &ctx);
        app.send_chat(sid, "queued two".into(), &ctx);
        app.ai_jobs.insert(501, (sid, AiPurpose::Chat));
        app.handle_ai_reply(ai::Reply { ticket: 501, result: Err("rate limited".into()) }, &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(!s.thinking && s.agent.is_none());
            assert!(s.chat_queue_paused, "AI error must pause the queue");
            assert_eq!(s.chat_queue.len(), 2);
        }
        // Draining must NOT burn through the queue while paused after an error.
        app.drain_chat_queues(&ctx);
        assert_eq!(app.session_mut(sid).unwrap().chat_queue.len(), 2);

        // SessionEvent::Closed must also pause a non-empty queue.
        let (cmd, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (ev_tx, events) = std::sync::mpsc::channel();
        {
            let s = app.session_mut(sid).unwrap();
            s.handle.cmd = cmd;
            s.handle.events = events;
            s.chat_queue_paused = false;
            s.thinking = false;
        }
        ev_tx.send(SessionEvent::Closed("connection lost".into())).unwrap();
        app.poll(&ctx);
        let s = app.session_mut(sid).unwrap();
        assert!(s.chat_queue_paused, "SessionEvent::Closed must pause queued messages");
        assert_eq!(s.chat_queue.len(), 2);
    }

    #[test]
    fn new_sessions_start_in_the_default_mode() {
        use crate::threads::DraftMode;
        let (mut app, _, ctx) = session_with_agent();
        let host = Host { address: "192.0.2.55".into(), ..Default::default() };
        for agent in [false, true] {
            app.vault.settings.ai.default_agent_mode = agent;
            let sid = app.start_ssh(host.clone(), None, &ctx);
            assert_eq!(app.session_mut(sid).unwrap().agent_mode, agent);
            let sid = app.open_local(&ctx);
            assert_eq!(app.session_mut(sid).unwrap().agent_mode, agent);
            // New thread follows it too, unless a mode was picked there.
            for (pick, want) in [(None, agent), (Some(DraftMode::Shell), agent), (Some(DraftMode::Agent), true), (Some(DraftMode::Chat), false)] {
                app.draft.mode = pick;
                app.start_thread(&ctx);
                assert_eq!(app.sessions.last().unwrap().agent_mode, want, "{pick:?}");
            }
        }
    }

    #[test]
    fn reconnect_preserves_chat_queue_and_close_session_confirms_when_queued() {
        let (mut app, sid, ctx) = session_with_agent();
        let host = Host { id: "host-reconn-q".into(), label: "reconn-box".into(), address: "192.0.2.55".into(), ..Default::default() };
        app.vault.hosts.push(host.clone());
        {
            let s = app.session_mut(sid).unwrap();
            s.host_id = Some(host.id.clone());
            s.agent = None;
            s.thinking = false;
            s.chat_queue.push(QueuedMsg { text: "after reconnect".into(), files: vec![], refs: vec![], agent_mode: true });
            s.chat_queue_paused = true;
        }

        // Closing a tab with queued messages asks for confirmation instead of silently dropping it.
        app.close_session(sid);
        assert!(app.sessions.iter().any(|s| s.id == sid), "tab with queued messages must wait for confirmation");

        // Reconnect must preserve chat_queue and chat_queue_paused across the new session or password prompt.
        app.reconnect(sid, &ctx);
        assert!(!app.sessions.iter().any(|s| s.id == sid), "old session should be replaced on reconnect");
        if let Some(pp) = app.password_prompt.as_ref() {
            assert_eq!(pp.pending_queue.0.len(), 1);
            assert_eq!(pp.pending_queue.0[0].text, "after reconnect");
            assert!(pp.pending_queue.0[0].agent_mode);
            assert!(pp.pending_queue.1);
        } else {
            let new_s = app.sessions.last().expect("reconnected session should exist");
            assert_ne!(new_s.id, sid);
            assert_eq!(new_s.chat_queue.len(), 1);
            assert_eq!(new_s.chat_queue[0].text, "after reconnect");
            assert!(new_s.chat_queue[0].agent_mode);
            assert!(new_s.chat_queue_paused);
        }
    }

    #[test]
    fn stop_for_chat_respects_fifo_and_queued_dispatch_preserves_mode_toggle() {
        let (mut app, sid, ctx) = session_with_agent();
        {
            let s = app.session_mut(sid).unwrap();
            s.agent_mode = true;
            s.thinking = true;
        }
        // Queue an Agent-mode follow-up while busy.
        app.send_chat(sid, "first agent follow-up".into(), &ctx);
        // Switch UI toggle to Chat and send another message: it must queue behind the first item (FIFO).
        app.session_mut(sid).unwrap().agent_mode = false;
        app.send_chat(sid, "second chat follow-up".into(), &ctx);
        {
            let s = app.session_mut(sid).unwrap();
            assert!(s.agent.is_some(), "agent run should not be aborted when queueing behind existing items");
            assert_eq!(s.chat_queue.len(), 2);
            assert_eq!(s.chat_queue[0].text, "first agent follow-up");
            assert!(s.chat_queue[0].agent_mode);
            assert_eq!(s.chat_queue[1].text, "second chat follow-up");
            assert!(!s.chat_queue[1].agent_mode);
        }

        // Complete the active run while the user's toggle remains Chat (false), then drain item 0 (agent_mode=true).
        {
            let s = app.session_mut(sid).unwrap();
            s.thinking = false;
            s.agent = None;
        }
        app.drain_chat_queues(&ctx);
        let s = app.session_mut(sid).unwrap();
        assert!(s.agent.is_some(), "queued Agent-mode message should run as Agent");
        assert!(!s.agent_mode, "draining a queued Agent message must not flip the user's Chat toggle");
        assert_eq!(s.chat.last().unwrap().text, "first agent follow-up");
    }

    #[test]
    fn cancel_password_prompt_keeps_sftp_views_with_dirty_tabs() {
        let (mut app, old_id, ctx) = session_with_agent();
        let dirty_view = SftpView::demo(old_id, "dirty-host".into(), true, false);
        let clean_view = SftpView::demo(old_id, "clean-host".into(), false, false);
        assert!(dirty_view.has_dirty_tabs());
        assert!(!clean_view.has_dirty_tabs());
        app.sftps.push(dirty_view);
        app.sftps.push(clean_view);
        app.active = Active::Sftp(old_id);
        app.password_prompt = Some(PasswordPrompt {
            host: Host { label: "dirty-host".into(), address: "192.0.2.55".into(), ..Default::default() },
            password: "temp".into(),
            save: false,
            resume: None,
            pending_forward: None,
            pending_sftp: false,
            rebind_sftp: Some(old_id),
            pending_queue: (vec![], false),
        });

        app.cancel_password_prompt(&ctx);
        assert!(app.password_prompt.is_none());
        assert_eq!(app.sftps.len(), 1, "only clean SFTP views should be dropped");
        assert_eq!(app.sftps[0].title, "dirty-host");
        assert_eq!(app.active, Active::Sftp(old_id));

        // When no SFTP view has dirty tabs, cancelling drops it and leaves Active::Sftp.
        app.sftps.clear();
        app.sftps.push(SftpView::demo(old_id, "clean-only".into(), false, false));
        app.active = Active::Sftp(old_id);
        app.password_prompt = Some(PasswordPrompt {
            host: Host { label: "clean-only".into(), address: "192.0.2.55".into(), ..Default::default() },
            password: String::new(),
            save: false,
            resume: None,
            pending_forward: None,
            pending_sftp: false,
            rebind_sftp: Some(old_id),
            pending_queue: (vec![], false),
        });
        app.cancel_password_prompt(&ctx);
        assert!(app.sftps.is_empty());
        assert_eq!(app.active, Active::NewThread);
    }
}

#[cfg(test)]
mod quick_tests {
    #[test]
    fn stopped_web_search_cannot_answer_a_reused_call_id() {
        use super::{ai, AgentRun, ChatItem, ItemKind, Step, StepState};
        let search = |query: &str| Step::new(ai::ToolCall {
            id: "call-web_search".into(),
            name: "web_search".into(),
            args: serde_json::json!({"query": query}),
        });
        let reply = |text: &str| ai::WebSearchDone { ok: true, result: text.into(), secs: 1.0 };
        let (late, rx) = std::sync::mpsc::channel();
        let mut old = AgentRun::new(String::new());
        old.web_search = Some((0, rx));
        let mut stopped = search("first");
        stopped.state = StepState::Skipped;
        drop(old);

        let mut chat = [
            ChatItem::of(ItemKind::Step(Box::new(stopped))),
            ChatItem::of(ItemKind::Step(Box::new(search("second")))),
        ];
        let (current, rx) = std::sync::mpsc::channel();
        let mut agent = AgentRun::new(String::new());
        agent.web_search = Some((1, rx));
        assert!(late.send(reply("stale")).is_err());
        assert!(!agent.poll_web_search(&mut chat));
        assert!(current.send(reply("fresh")).is_ok());
        assert!(agent.poll_web_search(&mut chat));
        assert!(!agent.poll_web_search(&mut chat));
        let ItemKind::Step(step) = &chat[1].kind else { panic!() };
        assert_eq!(step.state, StepState::Done);
        assert_eq!(step.result.as_deref(), Some("fresh"));
    }

    #[test]
    fn agent_reads_the_screen() {
        use super::{is_shell_prompt, looks_like_prompt};
        assert!(is_shell_prompt("PS C:\\Users\\matt>"));
        assert!(is_shell_prompt("deploy@web-01:~$"));
        assert!(is_shell_prompt("root@db:/# "));
        assert!(!is_shell_prompt(">>"));
        assert!(!is_shell_prompt("Unpacking xo-proxy (0.29.4) over (0.29.1) ..."));
        assert!(!is_shell_prompt("Total: 45$"));
        assert!(looks_like_prompt("Do you want to continue? [Y/n]"));
        assert!(looks_like_prompt("[sudo] password for deploy:"));
        assert!(looks_like_prompt(">>"));
        assert!(!looks_like_prompt("Get:1 http://archive.ubuntu.com noble InRelease [256 kB]"));
        assert!(!crate::ai::looks_unfinished("It's fixed. Let me know if you want me to run that."));
        assert_eq!(super::key_bytes("ctrl_c"), Some(&b"\x03"[..]));
        assert_eq!(super::key_label("ctrl_c"), "Ctrl+C");
        let clipped = super::clip_middle(&"line\n".repeat(5000), 600);
        assert!(clipped.len() < 700 && clipped.contains("lines cut"));
    }

    #[test]
    fn quick_connect_forms() {
        let h = super::parse_quick("ssh matt@10.0.0.5 -p 2222").unwrap();
        assert_eq!((h.username.as_str(), h.address.as_str(), h.port), ("matt", "10.0.0.5", 2222));
        let h = super::parse_quick("root@example.org:2200").unwrap();
        assert_eq!((h.address.as_str(), h.port), ("example.org", 2200));
        let h = super::parse_quick("ssh -l pi raspberry").unwrap();
        assert_eq!((h.username.as_str(), h.port), ("pi", 22));
    }
}

/// A session handle that goes nowhere (demos, paused threads).
pub(crate) fn dead_handle() -> SessionHandle {
    let (cmd, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_tx, events) = std::sync::mpsc::channel();
    SessionHandle { cmd, events, ssh: Arc::new(Mutex::new(None)), remote_forwards: Arc::new(Mutex::new(HashMap::new())) }
}

impl Session {
    fn feed_output(&mut self, bytes: &[u8], now: f64) {
        // Without OSC 133, only a command started here owns the shell, not a
        // standalone wait or input capture.
        self.term.ai_running = self.agent.as_ref().is_some_and(|a| a.running.is_some())
            || self.acp_shell.is_some()
            || self.remote.as_ref().is_some_and(|r| r.is_command());
        self.term.feed(bytes, now);
    }

    /// The first prompt already contains a full recap. Later prompts only need
    /// the Chat turns since the previous delivery.
    pub(crate) fn take_acp_gap(&mut self, first: bool, end: usize) -> (String, Option<usize>) {
        let start = self.acp_gap.take();
        let Some(i) = start.filter(|_| !first) else { return (String::new(), start) };
        let gap = crate::threads::story(&self.chat[i.min(end)..end], "TermAI's chat assistant", crate::threads::RECAP_CHARS);
        let context = if gap.is_empty() {
            String::new()
        } else {
            format!("<context>\nSince your last message the person talked to TermAI's chat assistant (not you), oldest first:\n\n{gap}\n</context>\n\n")
        };
        (context, start)
    }

    pub(crate) fn restore_acp_gap(&mut self, retry_gap: Option<usize>) {
        if let Some(start) = retry_gap {
            self.acp_gap = Some(self.acp_gap.map_or(start, |i| i.min(start)));
        }
    }

    /// The person (or another thread) starts a new agent turn: what is budgeted per turn
    /// starts again. Called for the built-in agent (send_chat_via) and coding agents
    /// (send_acp, each session/prompt).
    pub fn begin_agent_turn(&mut self) {
        self.archive_searches = 0;
    }

    pub fn new(id: u64, title: String, host_id: Option<String>, os_hint: String, is_local: bool, handle: SessionHandle, scrollback: usize) -> Self {
        Self {
            id,
            title,
            host_id,
            os_hint,
            is_local,
            handoff: false,
            handle,
            term: Terminal::new(120, 32, scrollback),
            status: Status::Connecting("Connecting…".into()),
            ai_hidden: false,
            chat: vec![],
            chat_archive: vec![],
            acp_shell_blocks: HashMap::new(),
            chat_input: String::new(),
            chat_attach: vec![],
            chat_mentions: vec![],
            chat_refs: vec![],
            chat_queue: vec![],
            chat_queue_paused: false,
            acp_media: vec![],
            acp_errors: 0,
            agent_mode: false,
            agent: None,
            bar_input: String::new(),
            suggestion: None,
            thinking: false,
            bar_thinking: false,
            enter_mark: None,
            error_hint: None,
            forwards: HashMap::new(),
            log: vec![],
            ever_connected: false,
            show_logs: false,
            address: String::new(),
            auth_prompt: None,
            acp: None,
            acp_engine: String::new(),
            acp_name: String::new(),
            acp_open_msg: false,
            acp_controls: Default::default(),
            acp_commands: vec![],
            acp_usage: None,
            acp_prompted: false,
            acp_gap: None,
            thread: Default::default(),
            paused: None,
            queued: None,
            last_usage: None,
            slash_sel: 0,
            chat_focus: false,
            pane: Default::default(),
            pane_rects: (None, None),
            acp_mark: 0,
            acp_shell: None,
            acp_typed: vec![],
            acp_cwd: None,
            cred: None,
            cred_store: Default::default(),
            cred_next: 1,
            cred_handled: -1.0,
            cred_last: None,
            remote: None,
            cross_calls: HashMap::new(),
            archive_searches: 0,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Zoom first: its shortcuts win over every widget and the terminal, and the
        // zoom factor is set before anything is laid out.
        self.zoom_begin(&ctx);
        self.apply_fonts(&ctx);
        self.apply_glass(&ctx);
        crate::glass::paint_tint(ui.painter(), ctx.content_rect());
        self.poll(&ctx);
        crate::pages::activity::poll(self, &ctx);
        if !crate::policy::get().disable_updates {
            self.update_tick(&ctx);
        }
        self.host_icon_tick(&ctx);
        self.vault_crypto_tick(&ctx);
        self.shortcuts(&ctx);
        self.top_bar(ui);
        self.thread_sidebar(ui);
        match self.active {
            Active::NewThread => self.new_thread_ui(ui),
            Active::Vault => self.vault_ui(ui),
            Active::SftpHome => self.sftp_home_ui(ui),
            Active::Session(id) => {
                if self.sessions.iter().any(|s| s.id == id) {
                    self.session_ui(ui, id);
                } else {
                    self.active = Active::NewThread;
                }
            }
            Active::Sftp(id) => {
                if self.sftps.iter().any(|s| s.session_id == id) {
                    self.sftp_ui(ui, id);
                } else {
                    self.active = Active::NewThread;
                }
            }
        }
        self.confirm_dialog(&ctx);
        self.modals(&ctx);
        self.zoom_end(&ctx);
        self.popup_was_open = ctx.any_popup_open();
        // Foreground edge strips: they win the hit test over widgets under the window edge.
        crate::chrome::resize_edges(&ctx);
        self.screenshot_tick(&ctx);
    }

    /// What shows where nothing is painted: nothing on glass (the backdrop, then the
    /// tint from glass.rs), the base colour otherwise.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if style::glass() {
            [0.0; 4]
        } else {
            style::BG_BASE_SOLID.to_normalized_gamma_f32()
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        for f in &self.sftps {
            f.cancel_all_jobs();
        }
        for id in self.sessions.iter().map(|s| s.id).collect::<Vec<_>>() {
            self.save_thread_if_changed(id);
            crate::agent_files::forget_sftp_for(id);
        }
        self.flush_drafts();
        crate::threads::flush_disk_writes();
        if !self.demo && self.dirty_at.is_some() {
            let _ = self.vault.save();
        }
        for s in &self.sessions {
            let _ = s.handle.cmd.send(SessionCmd::Close);
        }
        // After everything is saved: restart into the update, or put it in place for next time.
        if !crate::policy::get().disable_updates {
            if self.updater.relaunch {
                if let Some(how) = &self.updater.install {
                    crate::update::relaunch(how);
                }
            } else if self.vault.settings.update_on_quit && !self.updater.release.as_ref().is_some_and(|r| r.key() == self.vault.settings.update_skip) {
                self.updater.install_on_quit();
            }
        }
    }
}

/// Start options for agents that read them from session/new `_meta`. Claude Code's ACP
/// adapter (@agentclientprotocol/claude-agent-acp) reads `claudeCode.options.effort`
/// (levels as `claude --help` lists them: low, medium, high, xhigh, max). Later changes
/// go through its "effort" and "fast" session config options instead.
///
/// `remote` (an SSH session): the adapter (checked in 0.118.1) runs every Claude Code tool
/// on this PC and never uses the ACP client's terminal or file methods, so the tools that
/// touch the local disk or shell are switched off with `claudeCode.options.disallowedTools`
/// (merged by the adapter with its own list). Web, planning and subagent tools stay.
pub fn acp_start_meta(agent_id: &str, command: &str, ai: &vault::AiSettings, remote: bool) -> serde_json::Value {
    if is_antigravity_agent(agent_id, command) {
        // TermAI's tools as tools of their own, there from the first message (otherwise it
        // may start before they are, and has to look them up).
        let mut o = serde_json::json!({"eagerMcpServers": [crate::acp::MCP_SERVER_NAME]});
        if !remote {
            // Its own shell has the same name as TermAI's tool, and a prompt hangs it.
            o["systemPrompt"] = serde_json::json!({"append": ANTIGRAVITY_LOCAL_RULES});
        }
        return serde_json::json!({"antigravity": o});
    }
    if !is_claude_agent(agent_id, command) {
        return serde_json::Value::Null;
    }
    let mut options = serde_json::Map::new();
    if ai.effort != "auto" && !ai.effort.is_empty() {
        options.insert("effort".into(), ai.effort.clone().into());
    }
    if remote {
        options.insert("disallowedTools".into(), CLAUDE_LOCAL_TOOLS.iter().map(|t| serde_json::Value::from(*t)).collect());
    }
    if options.is_empty() {
        return serde_json::Value::Null;
    }
    serde_json::json!({"claudeCode": {"options": options}})
}

const ANTIGRAVITY_LOCAL_RULES: &str = "Your built-in run_command has no terminal: a command that asks for a password or an answer hangs in it. Run ssh, scp, sftp, sudo, and anything else that may ask for something, with the tool mcp_termai_run_command from the start; it runs in the person's terminal, where they can be asked. Don't try such a command with run_command first.";

/// Claude Code tools that act on the computer the agent runs on (this PC).
pub const CLAUDE_LOCAL_TOOLS: &[&str] = &[
    "Bash", "BashOutput", "KillShell", "KillBash", "PowerShell", "Monitor", "Read", "Write", "Edit", "MultiEdit", "NotebookEdit", "NotebookRead", "Glob", "Grep", "LS", "LSP",
];

/// Claude Code through its ACP adapter.
pub fn is_claude_agent(agent_id: &str, command: &str) -> bool {
    agent_id == "claude-code" || command.contains("claude-code-acp") || command.contains("claude-agent-acp")
}

/// Codex through its ACP adapter.
pub fn is_codex_agent(agent_id: &str, command: &str) -> bool {
    agent_id == "codex" || command.contains("codex-acp")
}

/// Google's Antigravity CLI (`agy acp`).
pub fn is_antigravity_agent(agent_id: &str, command: &str) -> bool {
    let program = crate::acp::split_command(command).into_iter().next().unwrap_or_default();
    agent_id == "antigravity" || std::path::Path::new(&program).file_stem().is_some_and(|s| s.eq_ignore_ascii_case("agy"))
}

/// Agents whose own shell and file tools always act on this PC (their adapters never use the
/// ACP terminal or file methods): over SSH those are switched off (acp_start_meta,
/// codex_remote_config, agent_detect::antigravity_remote_args) and TermAI's server tools take their place.
pub fn needs_server_tools(agent_id: &str, command: &str) -> bool {
    is_claude_agent(agent_id, command) || is_codex_agent(agent_id, command) || is_antigravity_agent(agent_id, command)
}

/// Whether `OPENAI_API_KEY` should be forwarded when `acp_pass_keys` is enabled.
/// Known non-OpenAI agents (Claude Code, Antigravity, Gemini CLI) are skipped; Codex and custom
/// agents still receive it.
pub fn acp_wants_openai_key(agent_id: &str, command: &str, program: &str) -> bool {
    if is_claude_agent(agent_id, command) || is_antigravity_agent(agent_id, command) {
        return false;
    }
    let id = agent_id.to_ascii_lowercase();
    let cmd = command.to_ascii_lowercase();
    let prog = program.to_ascii_lowercase();
    if id == "claude" || id == "gemini" || id.starts_with("claude-") || id.starts_with("gemini-") {
        return false;
    }
    if prog.contains("claude") || prog.contains("gemini") || cmd.contains("gemini") {
        return false;
    }
    true
}

/// Builds a `CODEX_CONFIG` JSON override enabling live web search for Codex in Full auto
/// and Auto-run safe modes (merging into any existing JSON object without overwriting an
/// explicit `web_search` choice).
pub fn codex_web_search_config(autonomy: &str, existing: Option<&str>) -> Option<String> {
    if !matches!(autonomy, "full" | "safe") {
        return None;
    }
    match existing.map(str::trim).filter(|s| !s.is_empty()) {
        None => Some(r#"{"web_search":"live"}"#.into()),
        Some(raw) => {
            let mut v: serde_json::Value = serde_json::from_str(raw).ok()?;
            let obj = v.as_object_mut()?;
            if obj.contains_key("web_search") {
                return None;
            }
            obj.insert("web_search".into(), serde_json::Value::from("live"));
            serde_json::to_string(&v).ok()
        }
    }
}

/// `CODEX_CONFIG` for an SSH session: `existing` with Codex's own shell switched off, as it
/// would run on this PC. None when `existing` isn't a JSON object.
pub fn codex_remote_config(existing: Option<&str>) -> Option<String> {
    let mut v: serde_json::Value = match existing.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => serde_json::from_str(raw).ok()?,
        None => serde_json::json!({}),
    };
    let features = v.as_object_mut()?.entry("features").or_insert_with(|| serde_json::json!({}));
    features.as_object_mut()?.insert("shell_tool".into(), false.into());
    serde_json::to_string(&v).ok()
}

/// `CODEX_CONFIG` that names TermAI's tools as a server Codex starts itself (the bridge,
/// mcp_bridge.rs). Codex refuses such tools outright in its full access mode unless its
/// settings approve them, and gives them a minute or two at most; both can only be set
/// here. Whether a call may run is still decided by the Permissions setting, in TermAI
/// (acp::may_run). None when `existing` isn't a JSON object.
pub fn codex_tools_config(existing: Option<&str>, program: &str, address: &str) -> Option<String> {
    let mut v: serde_json::Value = match existing.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => serde_json::from_str(raw).ok()?,
        None => serde_json::json!({}),
    };
    let server = serde_json::json!({
        "command": program,
        "args": [crate::mcp_bridge::ARG],
        "env": {crate::mcp_bridge::ENV: address},
        "default_tools_approval_mode": "approve",
        "startup_timeout_sec": 30,
        // (The person may take a while at a password card.)
        "tool_timeout_sec": 3600,
    });
    let o = v.as_object_mut()?;
    let name = crate::acp::MCP_SERVER_NAME;
    match o.get_mut("mcp_servers").and_then(|m| m.as_object_mut()) {
        Some(m) => m.insert(name.into(), server),
        None => o.insert("mcp_servers".into(), serde_json::json!({name: server})),
    };
    serde_json::to_string(&v).ok()
}

/// Whether an ACP permission request should be approved automatically for the current
/// Permissions setting.
pub fn acp_permission_auto_allow(ai: &vault::AiSettings, tool: &str, kind: &str, command: &str, web: bool) -> bool {
    match tool {
        // Following or stopping a command it was already allowed to start.
        "command_output" | "stop_command" => return true,
        // Asking the person for a password in TermAI's own secure card, or a question.
        t if crate::acp::is_cred_tool(t) || t == "ask_user" => return true,
        // Sending keys or text into a running program: full auto always allows; safe allows
        // keys and non-dangerous non-empty text; ask/read_only/plan always ask.
        "send_input" => {
            return match ai.autonomy.as_str() {
                "full" => true,
                "safe" => kind == "key" || (!command.is_empty() && !ai::is_dangerous(command)),
                _ => false,
            };
        }
        // Looking at the other threads changes nothing.
        t if crate::crosstalk::only_reads(t) => return true,
        // Closing a thread it opened itself; a copy writes a file, as write_file does.
        "close_thread" => return true,
        "copy_between_threads" => return ai::file_tool_may_auto_run(ai, "write_file"),
        // TermAI's file tools: as for the built-in agent (reads count as read-only commands).
        t if crate::agent_files::is_file_tool(t) => return ai::file_tool_may_auto_run(ai, t),
        _ => {}
    }
    match ai.autonomy.as_str() {
        "full" => true,
        "safe" => {
            if web || matches!(kind, "read" | "search" | "think" | "fetch") {
                true
            } else if kind == "execute" {
                !command.is_empty() && !ai::is_dangerous(command)
            } else {
                !ai::is_dangerous(command)
            }
        }
        "read_only" => {
            if web {
                false
            } else if matches!(kind, "read" | "search" | "think") {
                true
            } else {
                !command.is_empty() && ai::is_read_only(command)
            }
        }
        "ask" | "plan" => false,
        _ => !web && !command.is_empty() && ai.may_auto_run(command),
    }
}

#[cfg(test)]
mod acp_start_meta_tests {
    use super::*;

    #[test]
    fn effort_and_local_tools() {
        let mut ai = vault::AiSettings::default();
        ai.effort = "auto".into();
        assert!(acp_start_meta("claude-code", "npx -y @agentclientprotocol/claude-agent-acp", &ai, false).is_null());
        let m = acp_start_meta("claude-code", "", &ai, true);
        let off = m["claudeCode"]["options"]["disallowedTools"].as_array().unwrap();
        for t in ["Bash", "Read", "Write", "Edit", "Glob", "Grep", "LS", "NotebookEdit", "PowerShell"] {
            assert!(off.iter().any(|x| x == t), "{t} not disallowed");
        }
        assert!(!off.iter().any(|x| x == "WebFetch" || x == "WebSearch"));
        assert!(m["claudeCode"]["options"].get("effort").is_none());
        ai.effort = "high".into();
        let m = acp_start_meta("x", "npx @agentclientprotocol/claude-agent-acp", &ai, false);
        assert_eq!(m, serde_json::json!({"claudeCode": {"options": {"effort": "high"}}}));
        let m = acp_start_meta("claude-code", "", &ai, true);
        assert_eq!(m["claudeCode"]["options"]["effort"], "high");
        assert!(m["claudeCode"]["options"]["disallowedTools"].is_array());
        // Other agents get nothing.
        assert!(acp_start_meta("codex", "npx @zed-industries/codex-acp", &ai, true).is_null());
    }

    #[test]
    fn codex_web_search_env_config() {
        assert!(is_codex_agent("codex", ""));
        assert!(is_antigravity_agent("antigravity", "") && is_antigravity_agent("x", "\"C:/my tools/agy.exe\" acp") && !is_antigravity_agent("x", "legacy acp"));
        assert!(needs_server_tools("antigravity", ""));
        assert_eq!(acp_start_meta("antigravity", "", &vault::AiSettings::default(), true)["antigravity"]["eagerMcpServers"][0], "termai");
        assert!(acp_start_meta("antigravity", "", &vault::AiSettings::default(), false)["antigravity"]["systemPrompt"]["append"].is_string());
        assert!(is_codex_agent("custom", "npx -y @agentclientprotocol/codex-acp"));
        assert!(!is_codex_agent("claude-code", ""));
        assert_eq!(codex_web_search_config("full", None).as_deref(), Some(r#"{"web_search":"live"}"#));
        assert_eq!(codex_web_search_config("safe", None).as_deref(), Some(r#"{"web_search":"live"}"#));
        assert_eq!(codex_web_search_config("ask", None), None);
        assert_eq!(codex_web_search_config("read_only", None), None);
        assert_eq!(codex_web_search_config("plan", None), None);
        // Merges into existing JSON without clobbering an explicit web_search setting.
        let merged = codex_web_search_config("safe", Some(r#"{"service_tier":"fast"}"#)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(v["service_tier"], "fast");
        assert_eq!(v["web_search"], "live");
        assert_eq!(codex_web_search_config("full", Some(r#"{"web_search":"disabled"}"#)), None);
        assert_eq!(codex_web_search_config("full", Some("not json")), None);
        // Over SSH its own shell is off, whatever else is set.
        assert_eq!(codex_remote_config(None).as_deref(), Some(r#"{"features":{"shell_tool":false}}"#));
        let v: serde_json::Value = serde_json::from_str(&codex_remote_config(Some(r#"{"web_search":"live","features":{"goals":true}}"#)).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"web_search": "live", "features": {"goals": true, "shell_tool": false}}));
        assert_eq!(codex_remote_config(Some("not json")), None);
        // TermAI's tools, beside what was set; Codex must neither refuse them nor cut them off.
        let v: serde_json::Value = serde_json::from_str(&codex_tools_config(Some(r#"{"features":{"shell_tool":false},"mcp_servers":{"mine":{"url":"x"}}}"#), "termai.exe", "1:t").unwrap()).unwrap();
        assert_eq!((&v["features"]["shell_tool"], &v["mcp_servers"]["mine"]["url"]), (&serde_json::json!(false), &serde_json::json!("x")));
        let t = &v["mcp_servers"]["termai"];
        assert_eq!((t["command"].as_str(), t["args"][0].as_str(), t["env"]["TERMAI_BRIDGE"].as_str()), (Some("termai.exe"), Some("--mcp-bridge"), Some("1:t")));
        assert_eq!(t["default_tools_approval_mode"], "approve");
        assert!(t["tool_timeout_sec"].as_u64().unwrap() > 1800);
        assert_eq!(codex_tools_config(Some("not json"), "", ""), None);
    }

    #[test]
    fn acp_web_permission_rules() {
        let mut ai = vault::AiSettings::default();
        for (mode, want) in [("full", true), ("safe", true), ("read_only", false), ("ask", false), ("plan", false)] {
            ai.autonomy = mode.into();
            // Even a query containing "rm -rf" auto-runs in safe/full, and a query starting with "ls" still asks in read_only.
            assert_eq!(acp_permission_auto_allow(&ai, "", "search", "how to recover from rm -rf", true), want, "{mode}");
            assert_eq!(acp_permission_auto_allow(&ai, "", "search", "ls -la flags linux", true), want, "{mode}");
        }
    }

    #[test]
    fn acp_permission_modes_stay_smooth_and_safe() {
        // Full auto: NEVER prompts for anything.
        let mut ai = vault::AiSettings { autonomy: "full".into(), ..Default::default() };
        assert!(acp_permission_auto_allow(&ai, "", "execute", "rm -rf /tmp/x", false));
        assert!(acp_permission_auto_allow(&ai, "", "execute", "", false));
        assert!(acp_permission_auto_allow(&ai, "", "edit", "", false));
        assert!(acp_permission_auto_allow(&ai, "write_file", "edit", "", false));

        // Safe: smooth for read/search/think/fetch, non-execute tools, and safe execute commands;
        // only asks for destructive or opaque execute commands.
        ai.autonomy = "safe".into();
        for kind in ["read", "search", "think", "fetch"] {
            assert!(acp_permission_auto_allow(&ai, "", kind, "", false), "safe {kind}");
        }
        assert!(acp_permission_auto_allow(&ai, "", "edit", "", false));
        assert!(acp_permission_auto_allow(&ai, "", "", "", false));
        assert!(acp_permission_auto_allow(&ai, "", "execute", "bash -c 'echo ok'", false));
        assert!(acp_permission_auto_allow(&ai, "", "execute", "ls -la", false));
        assert!(!acp_permission_auto_allow(&ai, "", "execute", "rm -rf /", false));
        assert!(!acp_permission_auto_allow(&ai, "", "execute", "", false));

        // Read-only: allows read/search/think and read-only commands, asks for writes/web.
        ai.autonomy = "read_only".into();
        assert!(acp_permission_auto_allow(&ai, "", "read", "", false));
        assert!(acp_permission_auto_allow(&ai, "", "execute", "ls -la", false));
        assert!(!acp_permission_auto_allow(&ai, "", "execute", "touch a", false));
        assert!(!acp_permission_auto_allow(&ai, "", "edit", "", false));

        // Ask & Plan: always ask for generic tools.
        for mode in ["ask", "plan"] {
            ai.autonomy = mode.into();
            assert!(!acp_permission_auto_allow(&ai, "", "read", "", false), "{mode}");
            assert!(!acp_permission_auto_allow(&ai, "", "execute", "ls", false), "{mode}");
        }
    }

    #[test]
    fn openai_key_scoped_away_from_non_openai_agents() {
        assert!(!acp_wants_openai_key("claude-code", "", "claude-agent-acp"));
        assert!(!acp_wants_openai_key("claude", "", "node"));
        assert!(!acp_wants_openai_key("gemini", "", "gemini"));
        assert!(!acp_wants_openai_key("antigravity", "", "agy.exe"));
        assert!(!acp_wants_openai_key("custom", "npx @google/gemini-cli", "npx"));
        assert!(!acp_wants_openai_key("custom", "", "claude.exe"));
        assert!(acp_wants_openai_key("codex", "", "codex-acp"));
        assert!(acp_wants_openai_key("custom-agent", "my-acp-agent", "my-acp-agent"));
    }

    #[test]
    fn acp_send_input_permission_rules() {
        let mut ai = vault::AiSettings::default();

        // Full auto allows keys, safe/dangerous text, and empty input.
        ai.autonomy = "full".into();
        assert!(acp_permission_auto_allow(&ai, "send_input", "key", "", false));
        assert!(acp_permission_auto_allow(&ai, "send_input", "", "yes\n", false));
        assert!(acp_permission_auto_allow(&ai, "send_input", "", "rm -rf /", false));
        assert!(acp_permission_auto_allow(&ai, "send_input", "", "", false));

        // Safe allows key presses and non-dangerous non-empty text, but never dangerous text or empty missing input.
        ai.autonomy = "safe".into();
        assert!(acp_permission_auto_allow(&ai, "send_input", "key", "", false));
        assert!(acp_permission_auto_allow(&ai, "send_input", "", "yes\n", false));
        assert!(!acp_permission_auto_allow(&ai, "send_input", "", "rm -rf /", false));
        assert!(!acp_permission_auto_allow(&ai, "send_input", "", "", false));

        // Ask, read_only, and plan never auto-allow send_input (key or text).
        for mode in ["ask", "read_only", "plan"] {
            ai.autonomy = mode.into();
            assert!(!acp_permission_auto_allow(&ai, "send_input", "key", "", false), "{mode} key");
            assert!(!acp_permission_auto_allow(&ai, "send_input", "", "yes\n", false), "{mode} safe text");
            assert!(!acp_permission_auto_allow(&ai, "send_input", "", "rm -rf /", false), "{mode} dangerous text");
            assert!(!acp_permission_auto_allow(&ai, "send_input", "", "", false), "{mode} empty");
        }
    }

    #[test]
    fn local_shell_name_extracts_program() {
        let def = local_shell_name("");
        assert_eq!(def, local_shell_name(&crate::vault::default_shell()));
        assert!(!def.is_empty() && def != "the default shell");
        assert_eq!(local_shell_name("/bin/bash --rcfile /home/u/.bashrc"), "bash");
        assert_eq!(local_shell_name(r"powershell.exe -File C:\scripts\init.ps1"), "Windows PowerShell 5.1");
        assert_eq!(local_shell_name(r#""C:\Program Files\PowerShell\7\pwsh.exe" -NoLogo"#), "PowerShell 7");
        assert_eq!(local_shell_name(r"cmd.exe /k C:\a\b.bat"), "cmd");
    }
}

/// The agent mode that never asks (Claude Code: "bypassPermissions", Codex: "agent-full-access").
const NO_ASK_MODES: &[&str] = &["bypassPermissions", "bypass_permissions", "yolo", "agent-full-access", "full-access", "full_access"];

/// The agent's asking (default) mode, in order of preference.
const ASK_MODES: &[&str] = &["default", "ask", "read-only", "read_only"];
/// The agent's mode that edits files without asking but asks for the rest.
const EDIT_MODES: &[&str] = &["acceptEdits", "accept_edits", "accept-edits", "autoEdit", "auto_edit", "auto"];

/// The agent mode (one of `modes`) that matches TermAI's Permissions setting:
/// ask / read_only → its default (asking) mode, safe → accept-edits when offered,
/// full → its never-ask mode, plan → "plan". Falls back to the asking mode, then to
/// the first mode listed (agents list their default first). None when it offers none.
pub fn agent_mode_for(autonomy: &str, modes: &[&str]) -> Option<String> {
    let find = |ids: &[&str]| ids.iter().find(|id| modes.contains(id)).map(|s| s.to_string());
    let ask = || find(ASK_MODES).or_else(|| modes.iter().find(|m| !NO_ASK_MODES.contains(m) && **m != "plan").map(|s| s.to_string()));
    match autonomy {
        "full" => find(NO_ASK_MODES).or_else(|| find(EDIT_MODES)).or_else(ask),
        "safe" => find(EDIT_MODES).or_else(ask),
        "plan" => find(&["plan"]).or_else(ask),
        _ => ask(),
    }
}

/// Puts the agent in the mode that matches TermAI's Permissions setting (agent_mode_for).
/// TermAI still answers the agent's permission questions by the same setting (acp_poll).
pub fn sync_agent_permissions(c: &crate::acp::AcpClient, ctl: &crate::acp::Controls, autonomy: &str) {
    match wanted_mode(ctl, autonomy) {
        Some((None, m)) => c.set_mode(m),
        Some((Some(option), m)) => c.set_option(option, m),
        None => {}
    }
}

/// The mode the agent has to change to for this Permissions setting, with the id of the
/// config option it is offered as (None: the session's own mode list). None when it is
/// in it already.
pub fn wanted_mode(ctl: &crate::acp::Controls, autonomy: &str) -> Option<(Option<String>, String)> {
    if !ctl.modes.is_empty() {
        let ids: Vec<&str> = ctl.modes.iter().map(|m| m.id.as_str()).collect();
        return agent_mode_for(autonomy, &ids).filter(|m| *m != ctl.mode).map(|m| (None, m));
    }
    let o = ctl.options.iter().find(|o| o.category == "mode")?;
    let ids: Vec<&str> = o.choices.iter().map(|x| x.id.as_str()).collect();
    agent_mode_for(autonomy, &ids).filter(|m| *m != o.current).map(|m| (Some(o.id.clone()), m))
}

/// The agent's models, the current one and, when they come as a config option instead
/// of the session's model list, that option's id.
pub fn agent_models(ctl: &crate::acp::Controls) -> (Vec<crate::acp::Choice>, String, Option<String>) {
    if !ctl.models.is_empty() {
        return (ctl.models.clone(), ctl.model.clone(), None);
    }
    match ctl.options.iter().find(|o| o.category == "model") {
        Some(o) => (o.choices.clone(), o.current.clone(), Some(o.id.clone())),
        None => (vec![], ctl.model.clone(), None),
    }
}

/// The agent's models as the settings remember them: (id, name, description).
fn model_list(ctl: &crate::acp::Controls) -> Vec<(String, String, String)> {
    agent_models(ctl).0.into_iter().map(|m| (m.id, m.name, m.description)).collect()
}

/// The agent's own modes, the current one and the option id when they come as a config option.
#[allow(dead_code)]
pub fn agent_modes(ctl: &crate::acp::Controls) -> (Vec<crate::acp::Choice>, String, Option<String>) {
    if !ctl.modes.is_empty() {
        return (ctl.modes.clone(), ctl.mode.clone(), None);
    }
    match ctl.options.iter().find(|o| o.category == "mode") {
        Some(o) => (o.choices.clone(), o.current.clone(), Some(o.id.clone())),
        None => (vec![], ctl.mode.clone(), None),
    }
}

#[cfg(test)]
mod agent_mode_tests {
    use super::agent_mode_for;
    const CLAUDE: &[&str] = &["default", "acceptEdits", "plan", "dontAsk", "bypassPermissions"];
    const CODEX: &[&str] = &["read-only", "auto", "full-access"];

    #[test]
    fn antigravity_modes() {
        let m = &["default", "accept-edits", "auto", "plan"];
        for (autonomy, mode) in [("ask", "default"), ("read_only", "default"), ("safe", "accept-edits"), ("full", "accept-edits"), ("plan", "plan")] {
            assert_eq!(agent_mode_for(autonomy, m).as_deref(), Some(mode), "{autonomy}");
        }
    }

    #[test]
    fn claude_code_modes() {
        assert_eq!(agent_mode_for("ask", CLAUDE).as_deref(), Some("default"));
        assert_eq!(agent_mode_for("read_only", CLAUDE).as_deref(), Some("default"));
        assert_eq!(agent_mode_for("safe", CLAUDE).as_deref(), Some("acceptEdits"));
        assert_eq!(agent_mode_for("full", CLAUDE).as_deref(), Some("bypassPermissions"));
        assert_eq!(agent_mode_for("plan", CLAUDE).as_deref(), Some("plan"));
    }

    #[test]
    fn codex_modes_and_none() {
        assert_eq!(agent_mode_for("ask", CODEX).as_deref(), Some("read-only"));
        assert_eq!(agent_mode_for("safe", CODEX).as_deref(), Some("auto"));
        assert_eq!(agent_mode_for("full", CODEX).as_deref(), Some("full-access"));
        assert_eq!(agent_mode_for("plan", CODEX).as_deref(), Some("read-only"));
        // As codex-acp 2.16 names them. "agent" has Codex review itself instead of asking
        // TermAI, so it is never picked.
        let now = &["read-only", "workspace-write", "agent", "agent-full-access"];
        assert_eq!(agent_mode_for("full", now).as_deref(), Some("agent-full-access"));
        for a in ["ask", "read_only", "safe", "plan"] {
            assert_eq!(agent_mode_for(a, now).as_deref(), Some("read-only"), "{a}");
        }
        assert_eq!(agent_mode_for("full", &[]), None);
    }
}

/// The value of an on/off ("speed") option that means `on`.
pub fn switch_value(o: &crate::acp::ConfigOption, on: bool) -> Option<String> {
    let want: &[&str] = if on { &["on", "true", "fast", "enabled"] } else { &["off", "false", "normal", "standard", "disabled"] };
    o.choices.iter().find(|c| want.contains(&c.id.to_lowercase().as_str())).map(|c| c.id.clone())
}

pub fn switch_is_on(o: &crate::acp::ConfigOption) -> bool {
    ["on", "true", "fast", "enabled"].contains(&o.current.to_lowercase().as_str())
}

impl App {
    /// Answers a server-key question: None = refuse, Some(save) = trust (and maybe remember).
    pub fn answer_host_key(&mut self, sid: u64, decision: Option<bool>, ctx: &egui::Context) {
        let Some(pos) = self.host_keys.iter().position(|(s, _)| *s == sid) else { return };
        let (_, mut p) = self.host_keys.remove(pos);
        if decision == Some(true) {
            self.vault.known_hosts.retain(|k| !(k.host.eq_ignore_ascii_case(&p.host) && k.port == p.port && k.algorithm.eq_ignore_ascii_case(&p.algorithm)));
            self.vault.known_hosts.push(KnownHost { host: p.host.clone(), port: p.port, algorithm: p.algorithm.clone(), fingerprint: p.fingerprint.clone() });
            self.mark_dirty(ctx);
        }
        if let Some(r) = p.reply.take() {
            let _ = r.send(decision.is_some());
        }
        if decision.is_none() {
            self.close_session_now(sid);
        }
    }
}

impl App {
    /// A session waiting on the server-key question (for --demo connect).
    fn open_demo_connect(&mut self) {
        let (cmd, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (_tx, events) = std::sync::mpsc::channel();
        let handle = SessionHandle { cmd, events, ssh: Arc::new(Mutex::new(None)), remote_forwards: Arc::new(Mutex::new(HashMap::new())) };
        let id = self.new_id();
        let h = self.vault.hosts[0].clone();
        let mut s = Session::new(id, h.title(), Some(h.id.clone()), h.os_hint.clone(), false, handle, 1000);
        s.address = format!("{}:{}", h.address, h.port);
        s.log = vec![format!("Connecting to {}:{}…", h.address, h.port), "Server key ssh-ed25519".into()];
        self.sessions.push(s);
        self.host_keys.push((
            id,
            HostKeyPrompt {
                host: h.address.clone(),
                port: h.port,
                algorithm: "ssh-ed25519".into(),
                fingerprint: "SHA256:q3Vb0dK1Zr9Wm2xN8pT4uYcE7fH6sJ5aL0gR2iO1kQw".into(),
                previous: None,
                reply: None,
            },
        ));
        self.active = Active::Session(id);
    }
}

/// Marks attachments (by id) as taken out of the conversation; returns their names.
pub fn drop_attachments(chat: &mut [ChatItem], ids: &[String], why: &str) -> Vec<String> {
    let mut names = vec![];
    for a in chat.iter_mut().flat_map(|c| c.files.iter_mut()).filter(|a| a.live() && ids.contains(&a.id)) {
        a.dropped = Some(why.to_string());
        names.push(a.name.clone());
    }
    names
}

/// "shot.png couldn't be read by gpt-x and was removed from this conversation."
fn unreadable_notice(names: &[String], who: &str) -> String {
    format!("{} couldn't be read by {who} and {} removed from this conversation.", names.join(", "), if names.len() == 1 { "was" } else { "were" })
}

/// Ends the session's coding agent; the next message starts a new one, which gets a
/// recap of the conversation.
fn close_acp(s: &mut Session) {
    s.acp = None;
    s.acp_prompted = false;
    s.acp_controls = Default::default();
    s.acp_commands.clear();
    s.acp_media.clear();
    s.acp_typed.clear();
    s.acp_errors = 0;
    s.thinking = false;
    s.acp_open_msg = false;
}

/// A coding agent failed on attachments it holds: they are taken out of the
/// conversation and the agent is ended, since its own history still has them.
pub(crate) fn acp_scrub(s: &mut Session) {
    let ids = std::mem::take(&mut s.acp_media);
    let gone = drop_attachments(&mut s.chat, &ids, crate::attach::UNREADABLE);
    let who = if s.acp_name.is_empty() { "the agent".to_string() } else { s.acp_name.clone() };
    close_acp(s);
    if !gone.is_empty() {
        s.chat.push(ChatItem::notice(unreadable_notice(&gone, &who)));
    }
}

/// The program and environment that run a coding agent. `remote`: for an SSH session.
pub(crate) fn agent_launch(agent: &vault::AcpAgent, pass_keys: bool, autonomy: &str, remote: bool) -> Result<(crate::agent_detect::Launch, Vec<(String, String)>), String> {
    let mut launch = crate::agent_detect::resolve(agent)?;
    if remote && is_antigravity_agent(&agent.id, &agent.command) {
        let dir = crate::agent_detect::antigravity_dir().ok_or("Couldn't set up Antigravity for the server.")?;
        launch.args.extend(crate::agent_detect::antigravity_remote_args(&dir)?);
    }
    let prog = launch.program.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let mut env = vec![];
    if pass_keys && acp_wants_openai_key(&agent.id, &agent.command, prog) {
        if let Some(k) = ai::api_key() {
            env.push(("OPENAI_API_KEY".to_string(), k));
        }
    }
    if is_codex_agent(&agent.id, &agent.command) {
        let existing = std::env::var("CODEX_CONFIG").ok();
        let mut cfg = codex_web_search_config(autonomy, existing.as_deref());
        if remote {
            cfg = codex_remote_config(cfg.as_deref().or(existing.as_deref())).or(cfg);
        }
        if let Some(cfg) = cfg {
            env.push(("CODEX_CONFIG".to_string(), cfg));
        }
    }
    if is_claude_agent(&agent.id, &agent.command) && std::env::var_os("CLAUDE_CODE_EXECUTABLE").is_none() {
        if let Some(p) = crate::agent_detect::installed_claude(&launch) {
            env.push(("CLAUDE_CODE_EXECUTABLE".to_string(), p.to_string_lossy().into_owned()));
        }
    }
    Ok((launch, env))
}

/// Adds TermAI's tools to Codex's own configuration (codex_tools_config). None when that
/// can't be done: it then gets them over ACP.
fn codex_bridge(env: &mut Vec<(String, String)>) -> Option<crate::mcp_bridge::Bridge> {
    let b = crate::mcp_bridge::Bridge::bind().ok()?.single_use();
    let program = crate::mcp_bridge::Bridge::program().ok()?;
    let set = env.iter().find(|(k, _)| k == "CODEX_CONFIG").map(|(_, v)| v.clone()).or_else(|| std::env::var("CODEX_CONFIG").ok());
    let cfg = codex_tools_config(set.as_deref(), &program, &b.address())?;
    env.retain(|(k, _)| k != "CODEX_CONFIG");
    env.push(("CODEX_CONFIG".to_string(), cfg));
    Some(b)
}

/// The local shell as an agent should know it: what its command lines are written for.
pub fn local_shell_name(setting: &str) -> String {
    let trimmed = setting.trim();
    let effective = if trimmed.is_empty() { crate::vault::default_shell() } else { trimmed.to_string() };
    let prog = crate::session::parse_shell_command(&effective)
        .map(|(p, _)| p)
        .unwrap_or_else(|| effective.trim().trim_matches('"').to_string());
    let file = prog.rsplit(['/', '\\']).next().unwrap_or(&prog);
    let stem = std::path::Path::new(file).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    match stem.as_str() {
        "powershell" => "Windows PowerShell 5.1".into(),
        "pwsh" => "PowerShell 7".into(),
        "" => "the default shell".into(),
        _ => stem,
    }
}

impl App {
    /// The model picker's "Show models": asks a coding agent for its models in the background.
    pub fn load_agent_models(&mut self, engine: &str, ctx: &egui::Context) {
        use crate::ai_panel::ModelLoad;
        if matches!(self.model_loads.get(engine), Some(ModelLoad::Loading)) {
            return;
        }
        let ai = &self.vault.settings.ai;
        let Some(agent) = ai.acp_agents.iter().find(|a| a.id == engine) else { return };
        let launch = match crate::policy::get().agents_blocked() {
            Some(e) => Err(e),
            None => agent_launch(agent, ai.acp_pass_keys && !self.demo, &ai.autonomy, false),
        };
        let state = match launch {
            Ok((launch, env)) => {
                self.model_load_rx.push((engine.to_string(), crate::acp::load_controls(launch, env, ctx.clone())));
                ModelLoad::Loading
            }
            Err(e) => ModelLoad::Failed(e),
        };
        self.model_loads.insert(engine.to_string(), state);
    }

    /// Takes the answers to load_agent_models.
    fn poll_model_loads(&mut self, ctx: &egui::Context) {
        use crate::ai_panel::ModelLoad;
        use std::sync::mpsc::TryRecvError;
        let mut done = vec![];
        self.model_load_rx.retain(|(engine, rx)| {
            let r = match rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err("The agent stopped.".into()),
            };
            done.push((engine.clone(), r));
            false
        });
        for (engine, r) in done {
            match r {
                Ok(ctl) => {
                    let list = model_list(&ctl);
                    if list.is_empty() {
                        self.model_loads.insert(engine, ModelLoad::NoModels);
                    } else {
                        self.model_loads.remove(&engine);
                        self.vault.settings.ai.acp_models.insert(engine, list);
                        self.mark_dirty(ctx);
                    }
                }
                Err(e) => {
                    self.model_loads.insert(engine, ModelLoad::Failed(e));
                }
            }
        }
    }

    /// Starts the coding agent for this session (if it isn't running already) and opens
    /// its session, so its modes, models and options show up.
    pub fn start_acp(&mut self, sid: u64, agent: &vault::AcpAgent, ctx: &egui::Context) -> Result<(), String> {
        if let Some(e) = crate::policy::get().agents_blocked() {
            return Err(e);
        }
        let pass_keys = self.vault.settings.ai.acp_pass_keys && !self.demo;
        let cross = self.vault.settings.ai.cross_threads;
        let autonomy = self.vault.settings.ai.autonomy.clone();
        let remote = self.sessions.iter().find(|s| s.id == sid).map(|s| !s.is_local).unwrap_or(false);
        let meta = acp_start_meta(&agent.id, &agent.command, &self.vault.settings.ai, remote);
        let model = self.vault.settings.ai.acp_choices.get(&format!("{}/model", agent.id)).cloned();
        let shell = local_shell_name(&self.vault.settings.local_shell);
        let Some(s) = self.session_mut(sid) else { return Err("No session.".into()) };
        if s.acp.is_some() && s.acp_engine != agent.id {
            s.acp = None;
            s.acp_prompted = false;
            s.acp_controls = Default::default();
            s.acp_commands.clear();
            s.acp_typed.clear();
        }
        if s.acp.is_some() {
            return Ok(());
        }
        let target = if s.is_local {
            crate::acp::Target::Local
        } else {
            match s.handle.ssh.lock().unwrap().clone() {
                Some(h) => crate::acp::Target::Ssh(h),
                None => return Err("Connect the session first; the agent works through the SSH connection.".into()),
            }
        };
        let (launch, mut env) = agent_launch(agent, pass_keys, &autonomy, remote)?;
        let bridge = if is_codex_agent(&agent.id, &agent.command) { codex_bridge(&mut env) } else { None };
        let c = crate::acp::AcpClient::spawn(launch, env, target, ctx.clone())?;
        if let Some(b) = bridge {
            c.serve_bridge(b);
        }
        c.set_start_meta(meta);
        c.set_start_model(model);
        c.set_start_autonomy(autonomy);
        if remote && is_antigravity_agent(&agent.id, &agent.command) {
            c.refuse_local_tools();
        }
        // Every agent gets TermAI's tools for the server (with ask_secret, …): many never use
        // the ACP terminal and file methods, and without a way to act on the server they
        // go looking for one.
        if remote {
            c.offer_server_tools();
        } else {
            // On this PC its own tools do the work, but only the person's terminal can ask
            // them for a password or an answer.
            c.offer_shell_tools(shell);
        }
        // And the thread tools (list_threads, run_in_thread, message_thread, …; crosstalk.rs).
        if cross {
            c.offer_cross_tools();
        }
        c.connect();
        s.acp = Some(c);
        s.acp_media.clear();
        s.acp_errors = 0;
        s.acp_engine = agent.id.clone();
        s.acp_name = agent.name.clone();
        s.acp_prompted = false;
        s.chat.push(ChatItem::notice(format!("Starting {}…", agent.name)));
        Ok(())
    }

    /// The "Start agent" button: starts the chosen agent without sending anything yet.
    pub fn start_acp_now(&mut self, sid: u64, ctx: &egui::Context) {
        // A paused thread: the agent starts in the reconnected session.
        if self.sessions.iter().any(|s| s.id == sid && s.paused.is_some()) {
            self.wake_thread(sid, None, None, ctx);
            return;
        }
        let engine = self.vault.settings.ai.agent_engine.clone();
        let Some(agent) = self.vault.settings.ai.acp_agents.iter().find(|a| a.id == engine).cloned() else { return };
        if let Err(e) = self.start_acp(sid, &agent, ctx) {
            if let Some(s) = self.session_mut(sid) {
                s.chat.push(ChatItem::notice(e));
            }
        }
    }

    /// Changes one of the running agent's controls and remembers it for next time.
    /// `what` is "mode", "model" or "opt:<id>".
    pub fn acp_choose(&mut self, sid: u64, what: &str, value: String, ctx: &egui::Context) {
        let engine = self.vault.settings.ai.agent_engine.clone();
        self.vault.settings.ai.acp_choices.insert(format!("{engine}/{what}"), value.clone());
        self.mark_dirty(ctx);
        let Some(s) = self.session_mut(sid) else { return };
        let Some(c) = s.acp.as_ref() else { return };
        match what {
            "mode" => c.set_mode(value),
            "model" => c.set_model(value),
            o => {
                if let Some(id) = o.strip_prefix("opt:") {
                    c.set_option(id.to_string(), value);
                }
            }
        }
    }

    /// Agent mode with an ACP agent: start it for this session if needed, then send the goal.
    /// `files`: what the person attached to it. `again`: the prompt (a chat item) is
    /// sent a second time, to an agent restarted without attachments it couldn't read.
    pub fn send_acp(&mut self, sid: u64, text: String, engine: String, via: Option<crate::crosstalk::Peer>, files: Vec<crate::attach::Attachment>, refs: Vec<crate::mentions::ThreadRef>, again: Option<usize>, ctx: &egui::Context) {
        let shell = local_shell_name(&self.vault.settings.local_shell);
        let Some(agent) = self.vault.settings.ai.acp_agents.iter().find(|a| a.id == engine).cloned() else {
            if let Some(s) = self.session_mut(sid) {
                if !s.chat_queue.is_empty() {
                    s.chat_queue_paused = true;
                }
                s.chat.push(ChatItem::notice("That agent isn't set up any more. Pick one in Settings → Agents."));
            }
            return;
        };
        let context_lines = self.vault.settings.ai.context_lines;
        let self_full = self.vault.settings.ai.autonomy == "full";
        let (host_name, user) = {
            let Some(s) = self.sessions.iter().find(|s| s.id == sid) else { return };
            let details = self.vault.settings.ai.send_host_details;
            let user = if details { s.host_id.as_ref().and_then(|h| self.vault.hosts.iter().find(|x| &x.id == h)).map(|h| h.username.clone()).unwrap_or_default() } else { String::new() };
            (if details || s.is_local { s.title.clone() } else { "a remote server".into() }, user)
        };
        let tools_off = needs_server_tools(&agent.id, &agent.command);
        if let Err(e) = self.start_acp(sid, &agent, ctx) {
            if let Some(s) = self.session_mut(sid) {
                if again.is_none() {
                    let mut item = ChatItem::user(text);
                    item.via = via;
                    item.files = files;
                    item.refs = refs;
                    s.chat.push(item);
                }
                if !s.chat_queue.is_empty() {
                    s.chat_queue_paused = true;
                }
                s.chat.push(ChatItem::notice(e));
            }
            return;
        }
        let Some(s) = self.session_mut(sid) else { return };
        let first = !s.acp_prompted;
        s.acp_prompted = true;
        let screen = crate::credentials::redact(&s.term.context_text(context_lines, vault::CONTEXT_MAX_CHARS)).into_owned();
        // Later messages carry only what the terminal printed since the last one:
        // the agent keeps the conversation, so together it has seen every line.
        // The server folder the person's shell is in, again whenever it changed.
        let cwd = s.term.cwd.clone();
        let moved = !first && !s.is_local && cwd.is_some() && cwd != s.acp_cwd;
        s.acp_cwd = cwd.clone();
        let shown = text.clone();
        // The attachments: listed in the text (text files with their content), pictures
        // and other files beside it.
        let files = match again {
            Some(i) => s.chat.get(i).map(|c| c.files.clone()).unwrap_or_default(),
            None => files,
        };
        let refs = match again {
            Some(i) => s.chat.get(i).map(|c| c.refs.clone()).unwrap_or_default(),
            None => refs,
        };
        let (text, media) = crate::attach::compose(&text, &files, s.is_local);
        // The other threads it @-mentions: what the agent is told about them.
        let text = crate::mentions::compose(&text, &refs);
        let about_files = if files.is_empty() { String::new() } else { format!("<context>\n{}\n</context>\n\n", crate::attach::RULES) };
        s.acp_media.extend(media.iter().map(|m| m.id.clone()));
        // From another thread's agent: the agent is told who is speaking.
        let text = match &via {
            Some(p) => format!("{}{text}", p.preamble()),
            None => text,
        };
        // An agent that starts without the conversation so far (resumed thread, restart).
        let before = &s.chat[..again.unwrap_or(s.chat.len()).min(s.chat.len())];
        let recap = if first { crate::threads::recap(before, crate::threads::RECAP_CHARS) } else { String::new() };
        // Chat-mode turns since its last prompt (the person switched Chat ↔ Agent).
        let (gap, retry_gap) = s.take_acp_gap(first, before.len());
        let text = format!("{gap}{about_files}{text}");
        let text_sent = if moved { format!("<context>\nThe person's shell on the server is now in `{}`.\n</context>\n\n{text}", cwd.as_deref().unwrap_or("")) } else { text };
        let text = &text_sent;
        let prompt = if first {
            let full = if self_full { format!("<context>\n{}\n</context>\n\n", ai::FULL_AUTO_RULES) } else { String::new() };
            let local_cwd = s.acp.as_ref().map(|c| c.local_cwd()).unwrap_or_default();
            let place = crate::acp::Place {
                host: &host_name,
                os: &s.os_hint,
                remote: !s.is_local,
                user: &user,
                cwd: cwd.as_deref(),
                local_cwd: &local_cwd,
                local_tools_off: tools_off && !s.is_local,
                shell: if s.is_local { &shell } else { "" },
                cred_tools: s.acp.as_ref().is_some_and(|c| c.offers_tools()),
                cross_tools: s.acp.as_ref().is_some_and(|c| c.offers_cross_tools()),
                tool_prefix: if is_antigravity_agent(&agent.id, &agent.command) { "mcp_termai_" } else { "" },
            };
            let about = crate::acp::context_preamble(&place, &screen);
            format!("{about}{recap}{full}{text}")
        } else if context_lines == 0 {
            if self_full { format!("<context>\n{}\n</context>\n\n{text}", ai::FULL_AUTO_RULES) } else { text.clone() }
        } else {
            let recent = crate::credentials::redact(&s.term.context_since(s.acp_mark, vault::CONTEXT_MAX_CHARS)).into_owned();
            let full = if self_full { format!("<context>\n{}\n</context>\n\n", ai::FULL_AUTO_RULES) } else { String::new() };
            if recent.trim().is_empty() { format!("{full}{text}") } else { format!("<context>\nTerminal output since your last message:\n```\n{}\n```\n</context>\n\n{full}{text}", recent.trim()) }
        };
        s.acp_mark = s.term.mark();
        if again.is_none() {
            let mut item = ChatItem::user(shown);
            item.via = via;
            item.files = files;
            item.refs = refs;
            s.chat.push(item);
        }
        s.thinking = true;
        // A new turn of the coding agent (session/prompt): its archive searches start again.
        s.begin_agent_turn();
        s.acp_open_msg = false;
        if let Some(c) = s.acp.as_ref() {
            c.prompt(prompt, media, retry_gap);
        }
    }

    /// After a coding agent was restarted without attachments it couldn't read: its
    /// last prompt goes to the new one, so the person doesn't have to ask twice.
    fn acp_retry(&mut self, sid: u64, ctx: &egui::Context) {
        let Some(s) = self.session_mut(sid) else { return };
        let Some(idx) = s.chat.iter().rposition(|c| c.role == Role::User && c.is_message() && !c.is_output) else { return };
        let (text, via, engine) = (s.chat[idx].text.clone(), s.chat[idx].via.clone(), s.acp_engine.clone());
        if !engine.is_empty() {
            self.send_acp(sid, text, engine, via, vec![], vec![], Some(idx), ctx);
        }
    }

    /// Reads what was pasted, dropped or picked onto the session's next message.
    pub fn attach(&mut self, sid: u64, incoming: Vec<crate::attach::Incoming>, ctx: &egui::Context) {
        let keep = self.threads.enabled();
        let Some(s) = self.session_mut(sid) else { return };
        for e in crate::attach::add(&mut s.chat_attach, incoming, keep) {
            self.toast_error(ctx, e);
        }
    }

    /// The × on a sent attachment: it leaves the conversation (a coding agent that
    /// already has it restarts with the next message).
    pub fn unattach(&mut self, sid: u64, item: usize, id: &str) {
        let Some(s) = self.session_mut(sid) else { return };
        if s.thinking || s.agent.is_some() {
            return;
        }
        let Some(a) = s.chat.get_mut(item).and_then(|c| c.files.iter_mut().find(|a| a.id == id)) else { return };
        a.dropped = Some("the person took it out of the conversation".into());
        if s.acp_media.iter().any(|m| m == id) {
            close_acp(s);
        }
    }

    /// Folds the agents' progress into each session's chat.
    fn acp_poll(&mut self, ctx: &egui::Context) {
        self.poll_model_loads(ctx);
        self.acp_shell_tick(ctx);
        let now = ctx.input(|i| i.time);
        let ai_settings = self.vault.settings.ai.clone();
        let mut models_changed = false;
        let mut cred_calls = vec![];
        let mut cross_calls = vec![];
        let mut retries = vec![];
        for s in &mut self.sessions {
            let Some(c) = s.acp.as_ref() else { continue };
            let evs: Vec<crate::acp::AcpEvent> = c.events.try_iter().collect();
            if evs.is_empty() {
                continue;
            }
            use crate::acp::AcpEvent as E;
            for ev in evs {
                match ev {
                    E::Ready(name) => {
                        if !name.is_empty() {
                            s.acp_name = name;
                        }
                        if let Some(last) = s.chat.iter_mut().rev().find(|c| matches!(c.kind, ItemKind::Notice) && c.text.starts_with("Starting ")) {
                            last.text = format!("{} is working in this session", s.acp_name);
                        }
                    }
                    E::Controls(ctl) => {
                        // Remember this agent's models for the model picker.
                        let list = model_list(&ctl);
                        if !list.is_empty() && !s.acp_engine.is_empty() && self.vault.settings.ai.acp_models.get(&s.acp_engine) != Some(&list) {
                            self.vault.settings.ai.acp_models.insert(s.acp_engine.clone(), list);
                            models_changed = true;
                        }
                        // Put back what the person picked last time for this agent. Its mode
                        // follows TermAI's Permissions setting (sync_agent_permissions below).
                        let key = |k: &str| format!("{}/{k}", s.acp_engine);
                        if let Some(c) = s.acp.as_ref() {
                            if let Some(m) = ai_settings.acp_choices.get(&key("model")) {
                                if *m != ctl.model && ctl.models.iter().any(|x| &x.id == m) {
                                    c.set_model(m.clone());
                                }
                            }
                            for o in &ctl.options {
                                if o.category == "mode" {
                                    continue;
                                }
                                let mut saved = ai_settings.acp_choices.get(&key(&format!("opt:{}", o.id))).cloned();
                                // A model offered as an option takes the model picked in the model picker.
                                if o.category == "model" && ctl.models.is_empty() {
                                    saved = ai_settings.acp_choices.get(&key("model")).cloned().or(saved);
                                }
                                // Without a choice for this agent, TermAI's own effort and fast mode apply.
                                let wanted = saved.or_else(|| match o.category.as_str() {
                                    "thought_level" if ai_settings.effort != "auto" => Some(ai_settings.effort.clone()),
                                    "speed" => switch_value(o, ai_settings.fast_mode),
                                    _ => None,
                                });
                                if let Some(v) = wanted {
                                    if v != o.current && o.choices.iter().any(|x| x.id == v) {
                                        c.set_option(o.id.clone(), v);
                                    }
                                }
                            }
                        }
                        if let Some(c) = s.acp.as_ref() {
                            sync_agent_permissions(c, &ctl, &ai_settings.autonomy);
                        }
                        s.acp_controls = ctl;
                    }
                    E::ModeChanged(m) => {
                        // The agent may switch modes on its own (Claude Code leaving plan
                        // mode, its own shortcuts). Permissions decides, so put it back.
                        // (Our own changes come back here too and already match.)
                        s.acp_controls.mode = m;
                        if let Some(c) = s.acp.as_ref() {
                            sync_agent_permissions(c, &s.acp_controls, &ai_settings.autonomy);
                        }
                    }
                    E::ModelChanged(m) => s.acp_controls.model = m,
                    E::OptionsChanged(opts) => {
                        s.acp_controls.options = opts;
                        if let Some(c) = s.acp.as_ref() {
                            sync_agent_permissions(c, &s.acp_controls, &ai_settings.autonomy);
                        }
                    }
                    E::Commands(cmds) => s.acp_commands = cmds,
                    E::Usage { used, size, cost } => s.acp_usage = Some((used, size, cost)),
                    E::Chunk(t) => {
                        let open = s.acp_open_msg && s.chat.last().map(|c| c.is_message() && c.role == Role::Assistant).unwrap_or(false);
                        if open {
                            let last = s.chat.last_mut().unwrap();
                            last.text.push_str(&t);
                            last.refresh_commands();
                        } else {
                            s.chat.push(ChatItem::assistant(t));
                            s.acp_open_msg = true;
                        }
                    }
                    E::Thought(t) => {
                        match s.chat.last_mut() {
                            Some(last) if matches!(last.kind, ItemKind::Thought) => last.text.push_str(&t),
                            _ => {
                                let mut it = ChatItem::of(ItemKind::Thought);
                                it.text = t;
                                s.chat.push(it);
                            }
                        }
                        s.acp_open_msg = false;
                    }
                    E::ToolCall { id, title, kind, status, text, terminal } => {
                        let mut it = ChatItem::of(ItemKind::Tool { id, tool: kind, status, detail: text, terminal });
                        it.text = title;
                        s.chat.push(it);
                        s.acp_open_msg = false;
                    }
                    E::ToolUpdate { id, title, status, text, terminal } => {
                        for item in s.chat.iter_mut().rev() {
                            if let ItemKind::Tool { id: tid, status: st, detail, terminal: term, .. } = &mut item.kind {
                                if *tid == id {
                                    if let Some(x) = status {
                                        *st = x;
                                    }
                                    if let Some(x) = text.filter(|t| !t.is_empty()) {
                                        *detail = x;
                                    }
                                    if terminal.is_some() {
                                        *term = terminal;
                                    }
                                    // (A thread tool's row keeps the name TermAI gave it.)
                                    if let Some(x) = title.filter(|_| !s.cross_calls.contains_key(&id)) {
                                        item.text = x;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    E::Plan(entries) => {
                        match s.chat.iter_mut().rev().find(|c| matches!(c.kind, ItemKind::Plan(_))) {
                            Some(p) => p.kind = ItemKind::Plan(entries),
                            None => s.chat.push(ChatItem::of(ItemKind::Plan(entries))),
                        }
                        s.acp_open_msg = false;
                    }
                    E::Permission { request, title, command, options, tool, kind, file, web } => {
                        // (TermAI's own questions come for every call, so nothing is allowed for
                        // longer than the setting says.)
                        let full = ai_settings.autonomy == "full" && request[crate::acp::OWN_ASK].is_null();
                        // Full auto takes whatever allows it (preferring "always", so the agent stops asking);
                        // the other settings allow just this once.
                        let allow = if full {
                            options
                                .iter()
                                .find(|o| o.kind == "allow_always")
                                .or_else(|| options.iter().find(|o| o.kind == "allow_once"))
                                .or_else(|| options.iter().find(|o| o.kind.starts_with("allow") || o.name.to_lowercase().starts_with("allow") || o.name.to_lowercase().starts_with("yes")))
                                .map(|o| o.id.clone())
                        } else {
                            options
                                .iter()
                                .find(|o| o.kind == "allow_once")
                                .or_else(|| options.iter().find(|o| o.kind != "allow_always" && (o.kind.starts_with("allow") || o.name.to_lowercase().starts_with("allow"))))
                                .map(|o| o.id.clone())
                        };
                        let ok = acp_permission_auto_allow(&ai_settings, &tool, &kind, &command, web);
                        if ok && allow.is_some() {
                            if let Some(c) = s.acp.as_ref() {
                                c.answer_permission(&request, allow.as_deref());
                            }
                            continue;
                        }
                        s.chat.push(ChatItem::of(ItemKind::Permission { request, title, command, options, answered: None, file, web }));
                        s.acp_open_msg = false;
                    }
                    E::Command { terminal, command, tool_call } => {
                        // Under the tool call it runs for: the one named (TermAI's run_command),
                        // else the agent's latest running "execute" call.
                        let attach = s.chat.iter_mut().rev().take(8).find_map(|c| match &mut c.kind {
                            ItemKind::Tool { id, terminal: t @ None, status, tool, .. }
                                if status != "completed" && status != "failed" && (tool_call.as_deref().map_or(tool == "execute", |tc| tc == id.as_str())) =>
                            {
                                Some(t)
                            }
                            _ => None,
                        });
                        match attach {
                            Some(t) => *t = Some(terminal),
                            None => s.chat.push(ChatItem::of(ItemKind::Command { terminal, command })),
                        }
                        s.acp_open_msg = false;
                    }
                    E::Credential(call) => cred_calls.push((s.id, call)),
                    E::Cross(call) => cross_calls.push((s.id, call)),
                    E::RunInShell(run) => {
                        if acp_shell_free(s, now) {
                            acp_type_in_shell(s, run, now);
                        } else if let Some(c) = s.acp.as_ref() {
                            c.run_hidden(run);
                        }
                    }
                    E::TurnDone(reason) => {
                        s.thinking = false;
                        s.acp_open_msg = false;
                        // Claude Code reports a request its service refused as its answer
                        // ("API Error: 400 … Could not process image").
                        let api_error = s.chat.last().filter(|c| c.is_message() && c.role == Role::Assistant).map(|c| c.text.trim_start()).is_some_and(|t| t.starts_with("API Error") && crate::attach::blames_media(t, true));
                        if api_error && !s.acp_media.is_empty() {
                            acp_scrub(s);
                            retries.push(s.id);
                            break;
                        }
                        s.acp_errors = 0;
                        match reason.as_str() {
                            "end_turn" => {}
                            "cancelled" => s.chat.push(ChatItem::notice("Stopped.")),
                            "max_tokens" | "max_turn_requests" => s.chat.push(ChatItem::notice("The agent hit its limit for this turn. Ask it to continue.")),
                            "refusal" => s.chat.push(ChatItem::notice("The agent declined this request.")),
                            other => s.chat.push(ChatItem::notice(format!("Turn ended ({other})."))),
                        }
                    }
                    E::Error { message: e, retry_gap } => {
                        s.restore_acp_gap(retry_gap);
                        // A turn that failed while the agent holds attachments: when the
                        // error points at them (or it is the second failure in a row), they
                        // go, so the conversation can't get stuck on one it can't read.
                        let in_turn = s.thinking && !e.starts_with("Couldn't change");
                        let scrub = in_turn && !s.acp_media.is_empty() && (crate::attach::blames_media(&e, true) || s.acp_errors > 0);
                        if in_turn {
                            s.acp_errors = s.acp_errors.saturating_add(1);
                        }
                        s.thinking = false;
                        s.acp_open_msg = false;
                        if !scrub && !s.chat_queue.is_empty() {
                            s.chat_queue_paused = true;
                        }
                        s.chat.push(ChatItem::notice(e));
                        if scrub {
                            acp_scrub(s);
                            retries.push(s.id);
                            break;
                        }
                    }
                    E::Exited(m) => {
                        s.thinking = false;
                        s.acp_open_msg = false;
                        if !s.chat_queue.is_empty() {
                            s.chat_queue_paused = true;
                        }
                        s.chat.push(ChatItem::notice(m));
                        s.acp = None;
                        s.acp_prompted = false;
                        s.acp_controls = Default::default();
                        s.acp_commands.clear();
                        s.acp_typed.clear();
                        break;
                    }
                }
            }
            ctx.request_repaint();
        }
        if models_changed {
            self.mark_dirty(ctx);
        }
        for sid in retries {
            self.acp_retry(sid, ctx);
        }
        for (sid, call) in cred_calls {
            self.acp_cred_call(sid, call, ctx);
        }
        for (sid, call) in cross_calls {
            self.acp_cross_call(sid, call, ctx);
        }
    }

    pub fn answer_permission(&mut self, sid: u64, item: usize, option: Option<String>) {
        let Some(s) = self.session_mut(sid) else { return };
        let Some(c) = s.chat.get_mut(item) else { return };
        if let ItemKind::Permission { request, answered, options, .. } = &mut c.kind {
            if answered.is_some() {
                return;
            }
            let name = option.as_ref().and_then(|o| options.iter().find(|x| &x.id == o)).map(|x| x.name.clone()).unwrap_or_else(|| "Cancelled".into());
            *answered = Some(name);
            if let Some(a) = s.acp.as_ref() {
                a.answer_permission(request, option.as_deref());
            }
        }
    }

    pub fn stop_agent(&mut self, sid: u64) {
        // Ignore late replies before a new request (e.g. Explain) takes over.
        self.ai_jobs.retain(|_, job| *job != (sid, AiPurpose::Chat));
        let ctx = self.ctx.clone();
        // What it has going on in other threads stops with it.
        self.cross_cancel_from(sid);
        let Some(s) = self.session_mut(sid) else { return };
        // A credential card an agent asked for goes with it (one for a detected prompt
        // stays: the command still waits for the person).
        if s.cred.as_ref().is_some_and(|c| c.owner.is_tool()) {
            let now = ctx.input(|i| i.time);
            crate::cred_app::finish_card(&ctx, s, crate::cred_app::Finish::Declined, now);
        }
        s.cred_store.clear();
        s.agent = None;
        s.acp_typed.clear();
        s.thinking = false;
        if !s.chat_queue.is_empty() {
            s.chat_queue_paused = true;
        }
        // Steps left open get an answer the model can read later.
        for item in s.chat.iter_mut() {
            if let ItemKind::Step(st) = &mut item.kind {
                match st.state {
                    StepState::Approval => {
                        st.state = StepState::Skipped;
                        st.result = Some("Not run: the person stopped the agent instead of approving it.".into());
                    }
                    StepState::Working => {
                        st.state = StepState::Skipped;
                        st.result = Some("The person stopped the agent while this was in progress (a command may still be running).".into());
                    }
                    _ => {}
                }
            }
        }
        if let Some(c) = s.acp.as_ref() {
            c.cancel();
            for item in s.chat.iter_mut() {
                if let ItemKind::Permission { request, answered: answered @ None, .. } = &mut item.kind {
                    c.answer_permission(request, None);
                    *answered = Some("Cancelled".into());
                }
            }
        }
    }
}

/// Whether a coding agent's next command can run in this session's visible shell:
/// connected, shell integration on (to see the command end and its exit code), at an
/// empty prompt, no full-screen program, no built-in agent at work, and no other agent
/// command already in the shell. Over SSH not for csh/tcsh or a Windows server (the
/// command line is POSIX sh); locally the agent knows which shell it writes for.
pub fn acp_shell_free(s: &Session, now: f64) -> bool {
    let t = &s.term;
    let empty_line = match t.blocks.last().and_then(|b| b.input) {
        Some((row, col)) => t.cursor_abs() == row && t.parser.screen().cursor_position().1 == col,
        None => false,
    };
    s.status == Status::Connected
        && s.acp_shell.is_none()
        && s.agent.is_none()
        && s.remote.is_none()
        && t.integration
        && t.at_prompt()
        && t.running_block().is_none()
        && empty_line
        && now - t.last_input > 0.5
        && (s.is_local || (!matches!(t.shell.as_deref(), Some("csh") | Some("tcsh") | Some("pwsh") | Some("powershell") | Some("cmd")) && !s.os_hint.to_lowercase().contains("windows")))
}

/// Types an agent's command into the live shell, as the built-in agent does, and starts watching it.
fn acp_type_in_shell(s: &mut Session, run: crate::acp::ShellRun, now: f64) {
    // Leading space: kept out of the shell's history (HISTCONTROL=ignorespace).
    let bytes = format!(" {}\r", run.line.trim_end()).into_bytes();
    s.term.next_is_ai = true;
    s.enter_mark = Some((s.term.mark(), s.term.last_output));
    s.error_hint = None;
    let mark = s.term.mark();
    let block = s.term.blocks.last().map(|b| b.id);
    if let Some(b) = block {
        s.acp_shell_blocks.insert(run.terminal.clone(), b);
    }
    s.acp_shell = Some(AcpShellRun { exits: s.term.exits, block, mark, seen: mark, began: now, interrupted: false, run });
    let _ = s.handle.cmd.send(SessionCmd::Data(bytes));
}

/// One look at the agent command running in the shell (if any): output into the job,
/// Ctrl+C on the agent's kill, finish when the shell says it ended. True while it runs.
pub fn acp_shell_follow(s: &mut Session, now: f64) -> bool {
    let Some(r) = s.acp_shell.as_mut() else { return false };
    if r.run.job.finished() {
        s.acp_shell = None;
        return false;
    }
    if !r.interrupted && r.run.kill.try_recv().is_ok() {
        r.interrupted = true;
        let _ = s.handle.cmd.send(SessionCmd::Data(vec![3]));
    }
    let block = r.block.and_then(|id| s.term.blocks.iter().find(|b| b.id == id && b.output.is_some()).cloned());
    let ended = block.as_ref().map(|b| b.finished).unwrap_or(false) || (block.is_some() && s.term.exits > r.exits);
    // The shell never started it (the line was swallowed): give up after a while.
    let lost = block.is_none() && now - r.began > 5.0 && s.term.at_prompt();
    let mark = s.term.mark();
    if mark != r.seen || ended || lost {
        r.seen = mark;
        let full = !ended && !lost && s.term.parser.screen().alternate_screen();
        r.run.job.full_screen.store(full, std::sync::atomic::Ordering::SeqCst);
        let out = match &block {
            // A full-screen program: what it shows now.
            _ if full => s.term.parser.screen().contents(),
            Some(b) => s.term.block_output(b.id),
            None => without_marker_lines(&crate::term::without_markers(s.term.since(r.mark))),
        };
        r.run.job.set_output(&out);
    }
    if ended || lost {
        let code = block.as_ref().and_then(|b| b.exit).or(if ended && s.term.exits > r.exits { s.term.last_exit } else { None });
        let signal = if r.interrupted { Some("SIGINT".to_string()) } else { None };
        if ended && code.is_none() && !r.interrupted && crate::shell_integration::opens_nested_shell(&r.run.line) {
            // (Its prompt came, not its end: a shell that reports its own prompts.)
            r.run.job.note("[TermAI: it opened another shell, and its prompt is in the terminal now. run_command types into that shell, until `exit` leaves it.]");
        }
        r.run.job.finish(code.map(|c| c as i64), signal);
        s.acp_shell = None;
        return false;
    }
    true
}

#[cfg(test)]
mod acp_shell_tests {
    use super::*;

    fn prompt() -> &'static str {
        "\x1b]133;A\x07me@box:~$ \x1b]133;B\x07"
    }

    fn session() -> Session {
        let mut s = Session::new(1, "box".into(), None, String::new(), false, dead_handle(), 1000);
        s.status = Status::Connected;
        s
    }

    fn run(line: &str) -> (crate::acp::ShellRun, Arc<crate::acp::Job>, tokio::sync::oneshot::Sender<()>) {
        let job = Arc::new(crate::acp::Job::default());
        let (tx, rx) = tokio::sync::oneshot::channel();
        (crate::acp::ShellRun { terminal: "t1".into(), job: job.clone(), line: line.into(), hidden_line: line.into(), kill: rx }, job, tx)
    }

    #[test]
    fn remote_clear_preserves_history_but_standalone_capture_does_not() {
        let mut s = session();
        s.feed_output(b"history\r\n$ ", 0.0);
        let anchor = s.term.anchor_now();
        s.remote = Some(crate::crosstalk::RemoteRun::demo(Default::default(), "clear", 1.0, None));
        s.feed_output(b"clear\r\n\x1b[H\x1b[2J\x1b[3Jafter", 1.1);
        assert!(s.term.anchor_alive(anchor));
        assert_eq!(s.term.abs_text(0, 0), "history\n");
        assert_eq!(s.term.parser.screen().contents(), "after");

        s.remote = None;
        let mut agent = AgentRun::new(String::new());
        agent.capturing = Some(Capture { mark: s.term.mark(), began: 2.0, until: 5.0, item: 0 });
        s.agent = Some(agent);
        s.feed_output(b"\x1b[H\x1b[2J\x1b[3J", 2.1);
        assert_eq!(s.term.parser.screen().scrollback_len(), 0);
        assert!(!s.term.anchor_alive(anchor));
    }

    #[test]
    fn runs_in_the_shell_and_reports_the_exit_code() {
        let mut s = session();
        assert!(!acp_shell_free(&s, 10.0), "no shell integration yet");
        s.term.feed(prompt().as_bytes(), 1.0);
        assert!(acp_shell_free(&s, 10.0));
        let (r, job, _tx) = run("ls /nope");
        acp_type_in_shell(&mut s, r, 10.0);
        assert!(!acp_shell_free(&s, 10.5), "the shell is taken");
        // The shell echoes the line and runs it.
        s.term.feed(b" ls /nope\r\n\x1b]133;C\x07ls: cannot access '/nope'\r\n", 10.2);
        assert!(acp_shell_follow(&mut s, 10.3));
        assert!(job.output.lock().unwrap().contains("cannot access"));
        assert!(!job.finished());
        s.term.feed(b"\x1b]133;D;2\x07", 10.4);
        s.term.feed(prompt().as_bytes(), 10.4);
        assert!(!acp_shell_follow(&mut s, 10.5));
        assert_eq!(*job.exit.lock().unwrap(), Some((Some(2), None)));
        assert_eq!(job.output.lock().unwrap().trim(), "ls: cannot access '/nope'");
        assert!(s.acp_shell.is_none());
        assert!(acp_shell_free(&s, 11.0));
    }

    #[test]
    fn kill_sends_ctrl_c_and_busy_shells_are_not_free() {
        let mut s = session();
        s.term.feed(prompt().as_bytes(), 1.0);
        // Something typed at the prompt: not free.
        s.term.feed(b"git sta", 1.1);
        assert!(!acp_shell_free(&s, 10.0));
        let mut s = session();
        s.term.feed(prompt().as_bytes(), 1.0);
        let (r, job, tx) = run("sleep 100");
        acp_type_in_shell(&mut s, r, 10.0);
        s.term.feed(b" sleep 100\r\n\x1b]133;C\x07", 10.1);
        assert!(acp_shell_follow(&mut s, 10.2));
        tx.send(()).unwrap();
        assert!(acp_shell_follow(&mut s, 10.3));
        assert!(s.acp_shell.as_ref().unwrap().interrupted);
        s.term.feed(b"^C\r\n\x1b]133;D;130\x07", 10.4);
        assert!(!acp_shell_follow(&mut s, 10.5));
        assert_eq!(*job.exit.lock().unwrap(), Some((Some(130), Some("SIGINT".into()))));
        // A local shell is free on the same terms, PowerShell included.
        let mut l = session();
        l.is_local = true;
        l.os_hint = "windows".into();
        l.term.shell = Some("pwsh".into());
        assert!(!acp_shell_free(&l, 10.0));
        l.term.feed(prompt().as_bytes(), 1.0);
        assert!(acp_shell_free(&l, 10.0));
        // `ssh` into a shell with prompts of its own: the agent hears that it is in there.
        let (r, job, _tx) = run("ssh db-1");
        acp_type_in_shell(&mut l, r, 10.0);
        l.term.feed(b" ssh db-1\r\n\x1b]133;C\x07Welcome\r\n", 10.2);
        assert!(acp_shell_follow(&mut l, 10.3));
        l.term.feed(b"\x1b]133;A\x07me@db-1:~$ \x1b]133;B\x07", 10.4);
        assert!(!acp_shell_follow(&mut l, 10.5));
        assert!(job.output_for_agent().contains("opened another shell"));
        assert!(acp_shell_free(&l, 12.0));
    }

    #[test]
    fn nested_shell_ignores_prior_exit_code() {
        let mut l = session();
        l.is_local = true;
        l.term.feed(prompt().as_bytes(), 1.0);
        // A prior command fails with exit code 1, populating s.term.last_exit.
        l.term.feed(b" false\r\n\x1b]133;C\x07\x1b]133;D;1\x07", 2.0);
        l.term.feed(prompt().as_bytes(), 2.1);
        assert_eq!(l.term.last_exit, Some(1));
        assert!(acp_shell_free(&l, 10.0));
        // Now `ssh db-1` opens a nested shell (emitting 133;A without a new 133;D).
        let (r, job, _tx) = run("ssh db-1");
        acp_type_in_shell(&mut l, r, 10.0);
        l.term.feed(b" ssh db-1\r\n\x1b]133;C\x07Welcome\r\n", 10.2);
        assert!(acp_shell_follow(&mut l, 10.3));
        l.term.feed(b"\x1b]133;A\x07me@db-1:~$ \x1b]133;B\x07", 10.4);
        assert!(!acp_shell_follow(&mut l, 10.5));
        assert!(job.output_for_agent().contains("opened another shell"));
        assert_eq!(*job.exit.lock().unwrap(), Some((None, None)));
    }

    #[test]
    fn close_acp_clears_pending_typed_waiters() {
        let mut s = session();
        let (tx, rx) = std::sync::mpsc::channel();
        s.acp_typed.push(AcpTyped { mark: 0, began: 1.0, reply: tx });
        close_acp(&mut s);
        assert!(s.acp_typed.is_empty());
        assert!(rx.try_recv().is_err());
    }
}

impl App {
    /// Follows coding-agent commands running in the visible shell: copies their output
    /// into the ACP job, sends Ctrl+C when the agent kills one, and finishes the job when
    /// the shell reports the command ended. Also tells each agent whether the shell is free.
    fn acp_shell_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let cards = self.vault.settings.detect_password_prompts;
        for s in &mut self.sessions {
            if s.acp.is_none() {
                // The agent went away: its command stays in the person's shell, untracked.
                s.acp_typed.clear();
                if let Some(r) = s.acp_shell.take() {
                    r.run.job.finish(None, None);
                }
                continue;
            }
            if !s.acp_typed.is_empty() {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                if s.cred.is_some() {
                    for t in &mut s.acp_typed {
                        t.began = now;
                    }
                } else {
                    for t in std::mem::take(&mut s.acp_typed) {
                        let settled = now - t.began > 0.8 && now - s.term.last_output > 0.8;
                        if !settled && now - t.began < AGENT_SEND_WAIT {
                            s.acp_typed.push(t);
                            continue;
                        }
                        let screen = s.term.parser.screen();
                        let shown = if screen.alternate_screen() { screen.contents() } else { without_marker_lines(&crate::term::without_markers(s.term.since(t.mark))) };
                        let shown = crate::credentials::redact(shown.trim()).into_owned();
                        let _ = t.reply.send(if shown.is_empty() { "Typed. (no new output)".into() } else { format!("Typed. The terminal shows:\n{}", clip_middle(&shown, AGENT_OUTPUT_CHARS)) });
                    }
                }
            }
            if acp_shell_follow(s, now) {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            let free = acp_shell_free(s, now);
            if let Some(c) = s.acp.as_ref() {
                c.set_shell_ready(free);
                c.set_auto_cards(cards);
            }
        }
    }
}

// ---------- Command palette pieces ----------

/// Palette sections, in display order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum PGroup {
    /// Pinned suggestions (quick connect, Ask AI) when the query looks like one.
    Top,
    Actions,
    Hosts,
    Threads,
    Snippets,
    View,
    GoTo,
    Ai,
}

impl PGroup {
    fn header(self) -> Option<&'static str> {
        match self {
            PGroup::Top => None,
            PGroup::Actions => Some("Actions"),
            PGroup::Hosts => Some("Hosts"),
            PGroup::Threads => Some("Threads"),
            PGroup::Snippets => Some("Snippets"),
            PGroup::View => Some("View"),
            PGroup::GoTo => Some("Go to"),
            PGroup::Ai => Some("AI"),
        }
    }
}

enum PAct {
    Host(Box<Host>),
    /// Open a saved thread (by id).
    Thread(String),
    NewThread,
    Quick(String),
    Snippet(String),
    Ask(String),
    Local,
    NewHost,
    Page(Page),
    ToggleAi,
    Explain,
    Sftp,
    Reconnect,
    CloseTab,
    ToggleSidebar,
    Zoom(Zoom),
    SwitchPane,
    /// Settings › Updates, checking now.
    Updates,
}

use crate::zoom::{Target, Zoom};

/// The View entries (app menu, palette): icon, label, shortcut hint, change.
const VIEW_ZOOM: &[(Icon, &str, &str, Zoom)] = &[
    (Icon::ZoomIn, "Zoom in", "Ctrl+=", Zoom::In(Target::Ui)),
    (Icon::ZoomOut, "Zoom out", "Ctrl+-", Zoom::Out(Target::Ui)),
    (Icon::Refresh, "Reset zoom", "Ctrl+0", Zoom::Reset(Target::Ui)),
    (Icon::TextSize, "Terminal font larger", "Ctrl+Alt+=", Zoom::In(Target::Term)),
    (Icon::TextSize, "Terminal font smaller", "Ctrl+Alt+-", Zoom::Out(Target::Term)),
    (Icon::Refresh, "Reset terminal font", "Ctrl+Alt+0", Zoom::Reset(Target::Term)),
];

struct PItem {
    group: PGroup,
    icon: Icon,
    title: String,
    sub: String,
    mono_sub: bool,
    keys: &'static str,
    act: PAct,
    score: i32,
    /// Matched character positions in `title` (highlighted).
    hits: Vec<usize>,
}

/// Fuzzy subsequence match of `query` in `text` (case-insensitive). Returns a score
/// (higher is better) and the matched char positions, or None when it doesn't match.
/// Contiguous matches, word starts and early matches score higher.
pub fn fuzzy_match(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Some((0, vec![]));
    }
    let t: Vec<char> = text.chars().collect();
    let tl: Vec<char> = t.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let word_start = |i: usize| i == 0 || !t[i - 1].is_alphanumeric() || (t[i].is_uppercase() && t[i - 1].is_lowercase());
    // A plain substring wins: prefer one that starts a word.
    let ql: String = query.to_lowercase();
    let tls: String = tl.iter().collect();
    if let Some(byte) = tls.find(ql.trim()) {
        let start = tls[..byte].chars().count();
        let len = ql.trim().chars().count();
        let mut score = 1000 - start as i32;
        if word_start(start) {
            score += 200;
        }
        if start == 0 {
            score += 200;
        }
        return Some((score, (start..start + len).collect()));
    }
    // Greedy subsequence.
    let mut hits = Vec::with_capacity(q.len());
    let mut qi = 0;
    let mut score = 0i32;
    let mut prev: Option<usize> = None;
    for (i, c) in tl.iter().enumerate() {
        if qi < q.len() && *c == q[qi] {
            score += 10;
            if word_start(i) {
                score += 15;
            }
            if let Some(p) = prev {
                if p + 1 == i {
                    score += 12;
                } else {
                    score -= (i - p - 1).min(10) as i32;
                }
            }
            hits.push(i);
            prev = Some(i);
            qi += 1;
        }
    }
    (qi == q.len()).then_some((score, hits))
}

/// One 36 px palette row: icon, title with highlighted matches, then a shortcut
/// (kbd) or a right-aligned subtitle.
fn palette_row(ui: &mut egui::Ui, it: &PItem, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), style::H_ROW), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let ai = matches!(it.act, PAct::Ask(_));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), if ai { style::ai_soft_bg() } else { style::accent_soft_bg() });
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER);
    }
    let icol = if ai { style::AI_FG } else if selected { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY };
    // A host with a custom icon shows it in place of the server glyph.
    let host_tex = match &it.act {
        PAct::Host(h) => crate::host_icons::texture(ui.ctx(), h.icon.as_deref()),
        _ => None,
    };
    match host_tex {
        Some(t) => crate::host_icons::paint_tile(p, egui::Rect::from_center_size(rect.left_center() + egui::vec2(20.0, 0.0), egui::vec2(20.0, 20.0)), t, 4, style::bg_overlay()),
        None => style::paint_icon(p, egui::Rect::from_center_size(rect.left_center() + egui::vec2(20.0, 0.0), egui::vec2(16.0, 16.0)), it.icon, icol),
    }
    // Title with matched characters in the accent colour.
    let font = style::ui_font(style::TS_BODY);
    let mut job = egui::text::LayoutJob::default();
    for (ci, ch) in it.title.chars().enumerate() {
        let hit = it.hits.contains(&ci);
        let col = if hit { style::ACCENT_FG } else { style::TEXT_PRIMARY };
        let f = if hit { style::sb(style::TS_BODY) } else { font.clone() };
        job.append(&ch.to_string(), 0.0, egui::TextFormat::simple(f, col));
    }
    let x0 = rect.left() + 40.0;
    let right_w = if !it.keys.is_empty() {
        let g = p.layout_no_wrap(it.keys.to_string(), style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
        let w = g.size().x + 10.0;
        let kr = egui::Rect::from_min_size(egui::pos2(rect.right() - 12.0 - w, rect.center().y - 9.0), egui::vec2(w, 18.0));
        style::paint_kbd(p, kr, g);
        w + 24.0
    } else {
        0.0
    };
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - x0 - right_w - 12.0).max(40.0));
    let g = ui.painter().layout_job(job);
    let tw = g.size().x;
    ui.painter().galley(egui::pos2(x0, (rect.center().y - g.size().y / 2.0).round()), g, style::TEXT_PRIMARY);
    if right_w == 0.0 && !it.sub.is_empty() {
        let sf = if it.mono_sub { style::mono(style::TS_SMALL) } else { style::ui_font(style::TS_SMALL) };
        let max = rect.right() - 12.0 - (x0 + tw + 24.0);
        if max > 40.0 {
            let sub = style::elide(ui, &it.sub, sf.clone(), max);
            ui.painter().text(egui::pos2(rect.right() - 12.0, rect.center().y), egui::Align2::RIGHT_CENTER, sub, sf, style::TEXT_TERTIARY);
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A hairline that shows on the palette's overlay fill.
fn palette_divider(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, style::stroke_default());
}
