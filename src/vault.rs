//! The vault: hosts, groups, keys, snippets, port forwarding rules, known hosts,
//! history and settings. Stored as JSON in the user's config folder; passwords,
//! key passphrases and AI keys go to the operating system's credential store.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const KEYRING_SERVICE: &str = "TermAI";
/// The credential-store account of the key that encrypts SSH private keys in the vault file.
const VAULT_KEY_ACCOUNT: &str = "vault-key";
/// The vault key, once read from (or created in) the credential store.
static VAULT_KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
/// Bound into every sealed private key. A constant: key ids are not stable for legacy entries.
const SEAL_AAD: &[u8] = b"termai-ssh-key-v1";
const SEAL_PREFIX: &str = "v1:";
const SEAL_PREFIX_V2: &str = "enc2:";
const EXPORT_FORMAT: &str = "termai-vault-encrypted-v1";
const EXPORT_KDF: &str = "pbkdf2-hmac-sha256";
const EXPORT_PBKDF2_ITERS: u32 = 600_000;
const EXPORT_PBKDF2_MIN_ITERS: u32 = 100_000;
const EXPORT_PBKDF2_MAX_ITERS: u32 = 2_000_000;
const EXPORT_AAD: &[u8] = b"termai-vault-export-v1";

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Host {
    pub id: String,
    pub label: String,
    pub address: String,
    pub port: u16,
    pub username: String,
    /// "password", "key" or "agent-less key + password" are all allowed; key wins when set.
    pub key_id: Option<String>,
    pub group: String,
    pub tags: Vec<String>,
    pub startup_snippet: Option<String>,
    pub jump_host: Option<String>,
    pub keepalive_secs: u64,
    pub env: Vec<(String, String)>,
    pub theme: Option<String>,
    pub os_hint: String,
    pub notes: String,
    pub last_connected: Option<u64>,
    pub ai_enabled: bool,
    /// Terminal blocks (shell integration) on this host: Some(false) = a plain terminal
    /// (the hooks aren't typed in), else blocks (the default; Some(true) is from older
    /// versions' "always").
    pub blocks: Option<bool>,
    /// A custom icon: the file name of a normalised 128 px PNG in the `icons` folder next
    /// to the vault (host_icons.rs). None, or a missing file, shows the letter avatar.
    pub icon: Option<String>,
    /// Forward the local SSH agent to this host (off by default; only enable for trusted hosts).
    #[serde(default)]
    pub forward_agent: bool,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            id: new_id(),
            label: String::new(),
            address: String::new(),
            port: 22,
            username: String::new(),
            key_id: None,
            group: String::new(),
            tags: vec![],
            startup_snippet: None,
            jump_host: None,
            keepalive_secs: 60,
            env: vec![],
            theme: None,
            os_hint: String::new(),
            notes: String::new(),
            last_connected: None,
            ai_enabled: true,
            blocks: None,
            icon: None,
            forward_agent: false,
        }
    }
}

impl Host {
    pub fn title(&self) -> String {
        if self.label.trim().is_empty() {
            self.address.clone()
        } else {
            self.label.clone()
        }
    }
    /// "user@address" (plus ":port" when it isn't 22), for mono subtitles.
    pub fn target(&self) -> String {
        let user = if self.username.is_empty() { String::new() } else { format!("{}@", self.username) };
        if self.port == 22 {
            format!("{user}{}", self.address)
        } else {
            format!("{user}{}:{}", self.address, self.port)
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SshKey {
    pub id: String,
    pub label: String,
    pub kind: String,
    /// The private key in OpenSSH text format; its passphrase lives in the credential store.
    /// Decrypted in memory; on disk only `private_key_enc` (see `Vault::save`).
    pub private_key: String,
    /// The on-disk form: `"v1:" + BASE64(nonce[12] || AES-256-GCM ciphertext+tag)`.
    pub private_key_enc: String,
    pub public_key: String,
    /// Why the key isn't usable or isn't protected.
    #[serde(skip)]
    pub problem: Option<String>,
}

impl std::fmt::Debug for SshKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshKey")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("kind", &self.kind)
            .field("private_key", &"[redacted]")
            .field("private_key_enc", &if self.private_key_enc.is_empty() { "" } else { "[redacted]" })
            .field("public_key", &self.public_key)
            .field("problem", &self.problem)
            .finish()
    }
}

impl Default for SshKey {
    fn default() -> Self {
        Self { id: new_id(), label: String::new(), kind: String::new(), private_key: String::new(), private_key_enc: String::new(), public_key: String::new(), problem: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Snippet {
    pub id: String,
    pub label: String,
    pub script: String,
    pub tags: Vec<String>,
}

impl Default for Snippet {
    fn default() -> Self {
        Self { id: new_id(), label: String::new(), script: String::new(), tags: vec![] }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ForwardKind {
    Local,
    Remote,
    Dynamic,
}

impl ForwardKind {
    pub fn name(&self) -> &'static str {
        match self {
            ForwardKind::Local => "Local",
            ForwardKind::Remote => "Remote",
            ForwardKind::Dynamic => "Dynamic",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PortForward {
    pub id: String,
    pub label: String,
    pub kind: ForwardKind,
    pub host_id: String,
    pub bind_address: String,
    pub local_port: u16,
    pub destination: String,
    pub destination_port: u16,
}

impl Default for PortForward {
    fn default() -> Self {
        Self {
            id: new_id(),
            label: String::new(),
            kind: ForwardKind::Local,
            host_id: String::new(),
            bind_address: "127.0.0.1".into(),
            local_port: 8080,
            destination: "127.0.0.1".into(),
            destination_port: 80,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct KnownHost {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
#[derive(Default)]
pub struct HistoryEntry {
    pub host_id: String,
    pub title: String,
    pub when: u64,
}


#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiSettings {
    /// Any OpenAI-compatible service (older vaults' "provider" and "anthropic_model"
    /// fields are ignored when loading: the direct Anthropic API was removed).
    pub openai_base_url: String,
    pub openai_model: String,
    /// Commands the agent proposes run only after you press Run, unless this is on
    /// and the command is on the read-only list.
    pub auto_run_read_only: bool,
    pub context_lines: usize,
    pub max_agent_steps: usize,
    pub send_host_details: bool,
    /// Coding agents that speak the Agent Client Protocol (Claude Code, Codex, Antigravity…).
    pub acp_agents: Vec<AcpAgent>,
    /// Which engine Agent mode uses: "builtin" (the model above) or an ACP agent's id.
    pub agent_engine: String,
    /// New terminals and threads start in Agent mode instead of Chat.
    pub default_agent_mode: bool,
    /// Hand the saved API key to ACP agents as OPENAI_API_KEY.
    pub acp_pass_keys: bool,
    /// Reasoning effort: "auto" (not sent), "low", "medium", "high", "xhigh" or "max".
    pub effort: String,
    /// Ask the service for its faster (priority) tier.
    pub fast_mode: bool,
    /// How much the agent may do on its own: "ask", "read_only", "safe", "full" or "plan".
    /// (Empty in vaults saved before it existed; `migrate` fills it from auto_run_read_only.)
    #[serde(default)]
    pub autonomy: String,
    /// Models the service offered last time we asked, and the base URL they came from.
    pub known_models: Vec<String>,
    pub known_models_url: String,
    /// The models the person ticked in Settings › AI model: what the model pickers offer.
    /// (Empty in vaults saved before it existed; `migrate` ticks the model in use.)
    #[serde(default)]
    pub enabled_models: Vec<String>,
    /// Show the model's reasoning when the service returns it.
    pub show_thinking: bool,
    /// Choices made in a coding agent's own controls, "agent-id/control-id" → value,
    /// applied again when that agent starts.
    pub acp_choices: std::collections::BTreeMap<String, String>,
    /// Each coding agent's models as it last reported them, agent id → (id, name,
    /// description), so the model picker can list them before the agent starts.
    #[serde(default)]
    pub acp_models: std::collections::BTreeMap<String, Vec<(String, String, String)>>,
    /// Agents may look into and work in the other threads (crosstalk.rs).
    pub cross_threads: bool,
}

/// A short name for an OpenAI-compatible endpoint: its host without "www.", or
/// host:port for localhost and IP addresses ("api.openai.com", "127.0.0.1:8317").
pub fn endpoint_label(base_url: &str) -> String {
    let rest = base_url.trim().split("://").nth(1).unwrap_or(base_url.trim());
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if authority.is_empty() {
        return "API".into();
    }
    // Split host and port ("[::1]:8080", "host:port").
    let (host, port) = if let Some(r) = authority.strip_prefix('[') {
        match r.split_once(']') {
            Some((h, p)) => (h, p.strip_prefix(':')),
            None => (r, None),
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h, Some(p)),
            _ => (authority, None),
        }
    };
    let host = host.to_lowercase();
    let local = host == "localhost" || host.parse::<std::net::IpAddr>().is_ok();
    if local {
        let shown = if host.contains(':') { format!("[{host}]") } else { host };
        return match port {
            Some(p) if !p.is_empty() => format!("{shown}:{p}"),
            _ => shown,
        };
    }
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

impl AiSettings {
    pub fn current_model(&self) -> &str {
        &self.openai_model
    }
    /// The base URL without spaces or a trailing slash (what model lists are keyed by).
    pub fn base_url(&self) -> &str {
        self.openai_base_url.trim().trim_end_matches('/')
    }
    /// Whether `known_models` is the list of the service at `url`.
    pub fn models_listed(&self, url: &str) -> bool {
        !self.known_models.is_empty() && self.known_models_url == url
    }
    /// The models the pickers offer: the ticked ones, with the one in use first if it isn't ticked.
    pub fn model_choices(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.enabled_models.iter().map(String::as_str).collect();
        let cur = self.openai_model.as_str();
        if !cur.is_empty() && !v.contains(&cur) {
            v.insert(0, cur);
        }
        v
    }
    /// Switches to `m`, ticking it if it wasn't.
    pub fn set_model(&mut self, m: String) {
        if !self.enabled_models.contains(&m) {
            self.enabled_models.push(m.clone());
        }
        self.openai_model = m;
    }
    /// Ticks or unticks a model. Ticking one while the model in use isn't ticked switches to
    /// it; unticking the one in use switches to the first still ticked. The last ticked
    /// model can't be unticked (returns false).
    pub fn tick_model(&mut self, m: &str, on: bool) -> bool {
        let has = self.enabled_models.iter().any(|x| x == m);
        if on {
            if !has {
                self.enabled_models.push(m.to_string());
            }
            if !self.enabled_models.contains(&self.openai_model) {
                self.openai_model = m.to_string();
            }
            return true;
        }
        if !has {
            return true;
        }
        if self.enabled_models.len() == 1 {
            return false;
        }
        self.enabled_models.retain(|x| x != m);
        if self.openai_model == m {
            self.openai_model = self.enabled_models[0].clone();
        }
        true
    }
    /// Unticks everything but the model in use.
    pub fn untick_all_models(&mut self) {
        self.enabled_models.clear();
        if !self.openai_model.is_empty() {
            self.enabled_models.push(self.openai_model.clone());
        }
    }
    /// Switches to another service (a preset): its default model, ticked alone, and no model list yet.
    pub fn use_service(&mut self, base_url: &str, model: &str) {
        self.openai_base_url = base_url.to_string();
        self.openai_model = model.to_string();
        self.enabled_models = vec![model.to_string()];
        self.known_models.clear();
        self.known_models_url.clear();
    }
    /// Takes a fresh model list from the service at `url`. For a different service than last
    /// time, ticked models it doesn't offer are dropped, and the model in use moves to an
    /// offered one (staying put when none of the ticked ones is offered).
    pub fn take_model_list(&mut self, url: &str, ids: Vec<String>) {
        let new_service = self.known_models_url != url;
        self.known_models = ids;
        self.known_models_url = url.to_string();
        if !new_service {
            return;
        }
        let known = &self.known_models;
        self.enabled_models.retain(|m| known.contains(m));
        if known.contains(&self.openai_model) {
            if !self.enabled_models.contains(&self.openai_model) {
                self.enabled_models.insert(0, self.openai_model.clone());
            }
        } else if let Some(first) = self.enabled_models.first() {
            self.openai_model = first.clone();
        }
    }
    /// Whether a command may run without the person pressing Run.
    pub fn may_auto_run(&self, cmd: &str) -> bool {
        match self.autonomy.as_str() {
            "full" => true,
            "safe" => !crate::ai::is_dangerous(cmd),
            "read_only" => crate::ai::is_read_only(cmd),
            "plan" | "ask" => false,
            _ => self.auto_run_read_only && crate::ai::is_read_only(cmd),
        }
    }
}

pub const EFFORTS: &[(&str, &str, &str)] = &[
    ("auto", "Auto", "Let the model decide (nothing extra is sent)"),
    ("low", "Low", "Quick answers, least thinking"),
    ("medium", "Medium", "Balanced"),
    ("high", "High", "Thinks harder before answering"),
    ("xhigh", "Extra high", "Deeper reasoning for tricky problems"),
    ("max", "Max", "Most thorough; slowest and costs the most"),
];

pub const AUTONOMY: &[(&str, &str, &str)] = &[
    ("ask", "Ask every time", "Every command waits for you to press Run"),
    ("read_only", "Auto-run read-only", "ls, cat, df, systemctl status… run on their own; the rest waits"),
    ("safe", "Auto-run safe", "Everything except commands that delete or change things runs on its own"),
    ("full", "Full auto", "Runs every command without asking. Use with care"),
    ("plan", "Plan only", "Writes a step-by-step plan with commands but runs nothing"),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AcpAgent {
    pub id: String,
    pub name: String,
    pub command: String,
    pub note: String,
}

impl Default for AcpAgent {
    fn default() -> Self {
        Self { id: new_id(), name: "Custom agent".into(), command: String::new(), note: String::new() }
    }
}

/// The built-in agents. An empty command means "automatic": agent_detect finds an
/// installed adapter or falls back to npx.
pub fn default_acp_agents() -> Vec<AcpAgent> {
    let a = |id: &str, name: &str, note: &str| AcpAgent { id: id.into(), name: name.into(), command: String::new(), note: note.into() };
    vec![
        a("claude-code", "Claude Code", "Anthropic's coding agent. Uses your Claude login."),
        a("codex", "Codex (ChatGPT)", "OpenAI's coding agent. Uses your ChatGPT login or OpenAI key."),
        a("antigravity", "Antigravity", "Google's agent. Uses your Google login."),
    ]
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            openai_base_url: "https://api.openai.com/v1".into(),
            openai_model: "gpt-4o-mini".into(),
            auto_run_read_only: false,
            context_lines: CONTEXT_ALL,
            max_agent_steps: 0,
            send_host_details: true,
            acp_agents: default_acp_agents(),
            agent_engine: "builtin".into(),
            default_agent_mode: false,
            acp_pass_keys: false,
            effort: "auto".into(),
            fast_mode: false,
            autonomy: "ask".into(),
            known_models: vec![],
            known_models_url: String::new(),
            enabled_models: vec!["gpt-4o-mini".into()],
            show_thinking: true,
            acp_choices: Default::default(),
            acp_models: Default::default(),
            cross_threads: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub font_size: f32,
    pub theme: String,
    pub scrollback: usize,
    pub copy_on_select: bool,
    pub cursor_blink: bool,
    pub local_shell: String,
    /// Open a local terminal tab when TermAI starts (pinned to the taskbar, it opens straight
    /// into a shell like any terminal app).
    pub open_terminal_on_launch: bool,
    pub ai: AiSettings,
    /// Extra space between terminal lines (1.0 = none).
    pub line_height: f32,
    /// Bumped when the default look changes; older vaults on the old default move to the new one.
    /// (Field default 0, so vaults saved before it existed get migrated once.)
    #[serde(default)]
    pub look_rev: u32,
    /// Interface zoom (1.0 = 100 %), Settings › Appearance.
    pub ui_scale: f32,
    /// Interface font (Settings › Appearance); empty family = bundled Inter.
    pub ui_font: crate::fonts::FontChoice,
    /// Terminal / monospace font (Settings › Appearance); empty family = bundled JetBrains Mono.
    pub term_font: crate::fonts::FontChoice,
    /// Live completions above the bar's shell input while typing (Settings › Terminal).
    pub autocomplete: bool,
    /// The completion list shows each entry's description.
    pub complete_descriptions: bool,
    /// A command waiting at a password / passphrase / username / 2FA prompt gets
    /// TermAI's secure credential card (Settings › Behaviour).
    pub detect_password_prompts: bool,
    /// Check for new versions at start and every few hours (Settings › Updates).
    pub update_check: bool,
    /// Download a new version in the background so it installs with one click.
    pub update_download: bool,
    /// Put a downloaded update in place when TermAI closes.
    pub update_on_quit: bool,
    /// A release the person chose to skip ("1.2.0+57", update::Release::key).
    pub update_skip: String,
    /// The version that ran last, to say "Updated to …" once after an update.
    pub last_version: String,
    /// Allow terminal applications to write to the system clipboard via OSC 52 (off by default).
    #[serde(default)]
    pub osc52_clipboard: bool,
}

pub const LOOK_REV: u32 = 4;

/// "Terminal lines the AI sees" = all of them (the whole session, newest kept when it is very long).
pub const CONTEXT_ALL: usize = usize::MAX;
/// The most terminal text sent with one request when "All" is chosen (about 30 000 tokens).
pub const CONTEXT_MAX_CHARS: usize = 120_000;

impl Default for Settings {
    fn default() -> Self {
        Self {
            line_height: 1.2,
            look_rev: LOOK_REV,
            font_size: 14.0,
            theme: crate::term::DEFAULT_THEME.into(),
            scrollback: 40_000,
            copy_on_select: false,
            cursor_blink: true,
            local_shell: default_shell(),
            open_terminal_on_launch: true,
            ai: AiSettings::default(),
            ui_scale: 1.0,
            ui_font: Default::default(),
            term_font: Default::default(),
            autocomplete: true,
            complete_descriptions: true,
            detect_password_prompts: true,
            update_check: true,
            update_download: true,
            update_on_quit: false,
            update_skip: String::new(),
            last_version: String::new(),
            osc52_clipboard: false,
        }
    }
}

pub fn default_shell() -> String {
    if cfg!(windows) {
        // PowerShell 7 when it's installed (what Windows Terminal defaults to), else Windows PowerShell.
        const PWSH7: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
        if crate::session::find_program("pwsh").is_some() {
            "pwsh.exe".into()
        } else if std::path::Path::new(PWSH7).exists() {
            PWSH7.into()
        } else {
            "powershell.exe".into()
        }
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Vault {
    pub hosts: Vec<Host>,
    pub groups: Vec<String>,
    pub keys: Vec<SshKey>,
    pub snippets: Vec<Snippet>,
    pub forwards: Vec<PortForward>,
    pub known_hosts: Vec<KnownHost>,
    pub history: Vec<HistoryEntry>,
    pub settings: Settings,
    /// Folders the shell visited (OSC 7), per host id ("local" for local tabs), for
    /// `cd` completion, jumps and the bar's recent-folders menu (complete.rs).
    pub dirs: std::collections::BTreeMap<String, Vec<RecentDir>>,
    /// The vault file was there but couldn't be read (damaged, or from a newer TermAI).
    /// `save` then leaves it alone rather than replacing it with this empty vault.
    #[serde(skip)]
    pub load_failed: bool,
}

/// A folder the shell visited: how often and when last (frecency, see complete::frecency).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct RecentDir {
    pub path: String,
    pub count: u32,
    pub last: u64,
}

impl Vault {
    pub fn path() -> PathBuf {
        if let Some(dirs) = directories::ProjectDirs::from("org", "TermAI", "TermAI") {
            dirs.config_dir().join("vault.json")
        } else {
            PathBuf::from("termai-vault.json")
        }
    }

    /// The credential-store accounts this vault's hosts, keys and AI settings use.
    pub fn keyring_accounts(&self) -> Vec<String> {
        let mut out: Vec<String> = self.hosts.iter().map(|h| format!("host:{}", h.id)).collect();
        out.extend(self.keys.iter().map(|k| format!("key:{}", k.id)));
        out.push(crate::ai::OPENAI_KEY.into());
        out.push(VAULT_KEY_ACCOUNT.into());
        out
    }

    pub fn load() -> Self {
        let path = Self::path();
        if !cfg!(test) {
            if let Some(parent) = path.parent() {
                cleanup_stale_temp_files(parent);
                cleanup_stale_temp_files(&parent.join("threads"));
            }
        }
        let mut v: Vault = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                // Keep a copy of what couldn't be read; the file itself is never overwritten.
                let _ = std::fs::copy(&path, path.with_extension(format!("json.unreadable-{}", now_secs())));
                Vault { load_failed: true, ..Self::default() }
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(_) => Vault { load_failed: true, ..Self::default() },
        };
        v.migrate();
        // Not in tests: a vault key from the mock keychain would make the real keys unreadable.
        if v.unseal_keys() && !cfg!(test) && !v.load_failed {
            let _ = v.save();
        }
        v
    }

    /// Decrypts the private keys into memory and encrypts the ones still stored as plain
    /// text (older vaults, imports). True when the on-disk form changed.
    pub fn unseal_keys(&mut self) -> bool {
        let mut changed = false;
        for k in &mut self.keys {
            if !k.private_key_enc.is_empty() {
                match open(&k.private_key_enc) {
                    Ok(plain) => {
                        k.private_key = plain;
                        k.problem = None;
                    }
                    Err(e) => {
                        k.private_key.clear();
                        k.problem = Some(e);
                    }
                }
            } else if !k.private_key.is_empty() {
                match seal(&k.private_key) {
                    Ok(enc) => {
                        k.private_key_enc = enc;
                        k.problem = None;
                        changed = true;
                    }
                    Err(e) => k.problem = Some(format!("Stored unencrypted in the vault file until the system keychain is available. {e}")),
                }
            }
        }
        changed
    }

    /// Moves settings saved by older versions to the current defaults.
    pub fn migrate(&mut self) {
        let st = &mut self.settings;
        // Handled in the background like Warp, with no settings (the person asked on
        // 2026-12-18): the AI sees the whole session, and the agent works until the goal is
        // done, with no command limit.
        st.ai.context_lines = CONTEXT_ALL;
        st.ai.max_agent_steps = 0;
        if st.look_rev < LOOK_REV {
            if st.theme == "Midnight Green" {
                st.theme = crate::term::DEFAULT_THEME.into();
            }
            if st.line_height < 1.0 {
                st.line_height = 1.2;
            }
            st.look_rev = LOOK_REV;
        }
        if st.ai.autonomy.is_empty() {
            st.ai.autonomy = if st.ai.auto_run_read_only { "read_only".into() } else { "ask".into() };
        }
        if st.ai.effort.is_empty() {
            st.ai.effort = "auto".into();
        }
        // Vaults from before the model checklist: the model in use is the one ticked.
        if st.ai.enabled_models.is_empty() && !st.ai.openai_model.is_empty() {
            st.ai.enabled_models.push(st.ai.openai_model.clone());
        }
        // Built-in agents still on a stock npx command line (old or current adapter
        // names) become automatic, so TermAI picks how to start them. Their notes
        // follow the current wording.
        let defaults = default_acp_agents();
        // Google's agent was Gemini CLI, now it is Antigravity. One with a command of the
        // person's own stays as it is, as a custom agent.
        if let Some(i) = st.ai.acp_agents.iter().position(|a| a.id == "gemini" && crate::agent_detect::is_stock_command(&a.id, &a.command)) {
            st.ai.acp_agents.remove(i);
            if !st.ai.acp_agents.iter().any(|a| a.id == "antigravity") {
                st.ai.acp_agents.splice(i..i, defaults.iter().filter(|d| d.id == "antigravity").cloned());
            }
            if st.ai.agent_engine == "gemini" {
                st.ai.agent_engine = "antigravity".into();
            }
            // Its models and modes have other names.
            st.ai.acp_choices.retain(|k, _| !k.starts_with("gemini/"));
            st.ai.acp_models.remove("gemini");
        }
        for a in &mut st.ai.acp_agents {
            if crate::agent_detect::is_stock_command(&a.id, &a.command) {
                a.command.clear();
            }
            if let Some(d) = defaults.iter().find(|d| d.id == a.id) {
                if a.note.is_empty() || a.note.ends_with("Needs Node.js.") {
                    a.note = d.note.clone();
                }
            }
        }
    }

    /// Identifies the vault's current contents, to tell whether anything changed meanwhile.
    /// Hashed as it is written out, so no second copy of the private keys is made.
    pub fn revision(&self) -> Option<[u8; 32]> {
        struct Hasher(ring::digest::Context);
        impl std::io::Write for Hasher {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.update(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut h = Hasher(ring::digest::Context::new(&ring::digest::SHA256));
        serde_json::to_writer(&mut h, self).ok()?;
        h.0.finish().as_ref().try_into().ok()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if self.load_failed {
            anyhow::bail!("{} couldn't be read at start, so it was left unchanged", path.display());
        }
        write_private(&path, self.disk_json()?.as_bytes())?;
        // Threads and icons live under this folder too.
        #[cfg(unix)]
        if let Some(parent) = path.parent() {
            harden_dir(parent);
        }
        Ok(())
    }

    /// The vault file's text: a sealed key is written without its plain text. Keys that
    /// couldn't be sealed keep their plain text; locked keys keep `private_key_enc`.
    fn disk_json(&self) -> serde_json::Result<String> {
        let mut doc = serde_json::to_value(self)?;
        for k in doc.get_mut("keys").and_then(|k| k.as_array_mut()).into_iter().flatten() {
            let Some(o) = k.as_object_mut() else { continue };
            if o.get("private_key_enc").and_then(|e| e.as_str()).is_some_and(|e| !e.is_empty()) {
                o.remove("private_key");
            }
        }
        serde_json::to_string_pretty(&doc)
    }

    /// The vault for moving to another machine: private keys in plain text, since the
    /// encrypted form only opens with this machine's vault key.
    pub fn export_json(&self) -> serde_json::Result<String> {
        let mut doc = serde_json::to_value(self)?;
        for k in doc.get_mut("keys").and_then(|k| k.as_array_mut()).into_iter().flatten() {
            if let Some(o) = k.as_object_mut() {
                o.remove("private_key_enc");
            }
        }
        serde_json::to_string_pretty(&doc)
    }

    /// Whether `raw` is a passphrase-encrypted vault export made by [`Vault::export_encrypted_json`].
    pub fn is_encrypted_export(raw: &str) -> bool {
        serde_json::from_str::<serde_json::Value>(raw)
            .ok()
            .and_then(|v| v.get("format").and_then(|f| f.as_str()).map(|s| s == EXPORT_FORMAT))
            .unwrap_or(false)
    }

    /// Exports the vault encrypted with `passphrase` (PBKDF2-HMAC-SHA256, 600,000 iterations
    /// + AES-256-GCM), so SSH private keys stay protected in transit and on disk.
    pub fn export_encrypted_json(&self, passphrase: &str) -> anyhow::Result<String> {
        use ring::rand::SecureRandom;
        if passphrase.is_empty() {
            anyhow::bail!("A passphrase is required to encrypt the vault export.");
        }
        let mut plain = self.export_json()?;
        let rng = ring::rand::SystemRandom::new();
        let mut salt = [0u8; 16];
        let mut nonce_bytes = [0u8; 12];
        rng.fill(&mut salt).map_err(|_| anyhow::anyhow!("Couldn't generate encryption salt."))?;
        rng.fill(&mut nonce_bytes).map_err(|_| anyhow::anyhow!("Couldn't generate encryption nonce."))?;

        let mut derived = [0u8; 32];
        let iters = std::num::NonZeroU32::new(EXPORT_PBKDF2_ITERS).expect("non-zero iterations");
        ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, iters, &salt, passphrase.as_bytes(), &mut derived);
        let key_res = seal_key(&derived);
        zeroize_slice(&mut derived);
        let key = key_res.map_err(|e| anyhow::anyhow!(e))?;

        let mut data = plain.as_bytes().to_vec();
        crate::credentials::wipe(&mut plain);
        if key
            .seal_in_place_append_tag(
                ring::aead::Nonce::assume_unique_for_key(nonce_bytes),
                ring::aead::Aad::from(EXPORT_AAD),
                &mut data,
            )
            .is_err()
        {
            crate::credentials::wipe_bytes(&mut data);
            anyhow::bail!("Couldn't encrypt the vault export.");
        }

        let envelope = EncryptedVaultExport {
            format: EXPORT_FORMAT.into(),
            kdf: EXPORT_KDF.into(),
            iterations: EXPORT_PBKDF2_ITERS,
            salt: data_encoding::BASE64.encode(&salt),
            nonce: data_encoding::BASE64.encode(&nonce_bytes),
            ciphertext: data_encoding::BASE64.encode(&data),
        };
        Ok(serde_json::to_string_pretty(&envelope)?)
    }

    /// Imports either a plain JSON vault or a passphrase-encrypted vault export made by
    /// [`Vault::export_encrypted_json`].
    pub fn import_json_or_encrypted(raw: &str, passphrase: Option<&str>) -> anyhow::Result<Vault> {
        let val: serde_json::Value = serde_json::from_str(raw)?;
        if val.get("format").and_then(|v| v.as_str()) != Some(EXPORT_FORMAT) {
            let mut v: Vault = serde_json::from_value(val)?;
            v.migrate();
            return Ok(v);
        }
        let env: EncryptedVaultExport = serde_json::from_value(val)?;
        if env.kdf != EXPORT_KDF {
            anyhow::bail!("Unsupported vault encryption method: {}", env.kdf);
        }
        if !(EXPORT_PBKDF2_MIN_ITERS..=EXPORT_PBKDF2_MAX_ITERS).contains(&env.iterations) {
            anyhow::bail!("Unsupported PBKDF2 iteration count: {}", env.iterations);
        }
        let pass = passphrase
            .filter(|p| !p.is_empty())
            .ok_or_else(|| anyhow::anyhow!("This vault export is encrypted; enter its passphrase to import it."))?;
        let salt = data_encoding::BASE64.decode(env.salt.trim().as_bytes()).map_err(|_| anyhow::anyhow!("The encrypted vault export is damaged (bad salt)."))?;
        if salt.len() < 8 {
            anyhow::bail!("The encrypted vault export is damaged (short salt).");
        }
        let nonce_raw = data_encoding::BASE64.decode(env.nonce.trim().as_bytes()).map_err(|_| anyhow::anyhow!("The encrypted vault export is damaged (bad nonce)."))?;
        let nonce = ring::aead::Nonce::try_assume_unique_for_key(&nonce_raw).map_err(|_| anyhow::anyhow!("The encrypted vault export is damaged (bad nonce length)."))?;
        let mut ct = data_encoding::BASE64.decode(env.ciphertext.trim().as_bytes()).map_err(|_| anyhow::anyhow!("The encrypted vault export is damaged (bad ciphertext)."))?;
        if ct.len() < 16 {
            anyhow::bail!("The encrypted vault export is damaged.");
        }

        let mut derived = [0u8; 32];
        let iters = std::num::NonZeroU32::new(env.iterations).ok_or_else(|| anyhow::anyhow!("Invalid PBKDF2 iterations."))?;
        ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, iters, &salt, pass.as_bytes(), &mut derived);
        let key_res = seal_key(&derived);
        zeroize_slice(&mut derived);
        let key = key_res.map_err(|e| anyhow::anyhow!(e))?;

        let parsed = match key.open_in_place(nonce, ring::aead::Aad::from(EXPORT_AAD), &mut ct) {
            Ok(plain) => serde_json::from_slice::<Vault>(plain).map_err(anyhow::Error::from),
            Err(_) => Err(anyhow::anyhow!("Couldn't decrypt the vault export: wrong passphrase or damaged file.")),
        };
        crate::credentials::wipe_bytes(&mut ct);
        let mut v = parsed?;
        v.migrate();
        Ok(v)
    }

    /// A small sample vault shown on first start and in screenshots.
    pub fn sample() -> Self {
        let mut v = Vault { groups: vec!["Production".into(), "Staging".into(), "Home lab".into()], ..Default::default() };
        let mk = |label: &str, addr: &str, user: &str, group: &str, os: &str, tags: &[&str]| Host {
            label: label.into(),
            address: addr.into(),
            username: user.into(),
            group: group.into(),
            os_hint: os.into(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        v.hosts = vec![
            mk("web-01", "10.0.1.11", "deploy", "Production", "ubuntu", &["web"]),
            mk("web-02", "10.0.1.12", "deploy", "Production", "ubuntu", &["web"]),
            mk("db-primary", "10.0.2.20", "admin", "Production", "debian", &["db"]),
            mk("staging", "staging.example.org", "ubuntu", "Staging", "ubuntu", &[]),
            mk("raspberry-pi", "192.168.1.50", "pi", "Home lab", "raspbian", &["iot"]),
            mk("nas", "192.168.1.10", "root", "Home lab", "freebsd", &[]),
        ];
        v.snippets = vec![
            Snippet { label: "Disk usage".into(), script: "df -h".into(), ..Default::default() },
            Snippet { label: "Top memory processes".into(), script: "ps aux --sort=-%mem | head -n 15".into(), ..Default::default() },
            Snippet { label: "Follow syslog".into(), script: "sudo journalctl -f".into(), ..Default::default() },
            Snippet { label: "Update packages".into(), script: "sudo apt update && sudo apt upgrade -y".into(), ..Default::default() },
        ];
        v
    }
}

fn entry(account: &str) -> keyring::Result<keyring::Entry> {
    // Tests never touch the real keychain.
    #[cfg(test)]
    {
        static MOCK: std::sync::Once = std::sync::Once::new();
        MOCK.call_once(|| keyring::set_default_credential_builder(keyring::mock::default_credential_builder()));
    }
    keyring::Entry::new(KEYRING_SERVICE, account)
}

fn store_error(e: &keyring::Error) -> String {
    #[cfg(target_os = "linux")]
    if matches!(e, keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_)) {
        if let Some(p) = crate::keychain::problem() {
            return p.message().into();
        }
    }
    format!("The system credential store failed: {e}")
}

/// A secret from the system's credential store; `Ok(None)` when there is none.
pub fn secret_get(account: &str) -> Result<Option<String>, String> {
    match entry(account).and_then(|e| e.get_password()) {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(store_error(&e)),
    }
}

/// Saves a secret in the system's credential store; an empty value deletes it.
pub fn secret_set(account: &str, value: &str) -> Result<(), String> {
    let entry = entry(account).map_err(|e| store_error(&e))?;
    let r = if value.is_empty() {
        match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            r => r,
        }
    } else {
        entry.set_password(value)
    };
    r.map_err(|e| store_error(&e))
}

#[derive(Serialize, Deserialize)]
struct EncryptedVaultExport {
    format: String,
    kdf: String,
    iterations: u32,
    salt: String,
    nonce: String,
    ciphertext: String,
}

/// Overwrites a byte slice with zeros using volatile writes and a memory fence.
fn zeroize_slice(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        // SAFETY: `b` is a valid, aligned mutable reference to a byte.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Returns the embedded PID if `name` matches the `.{file}.{pid}.{n}.tmp` pattern
/// created by [`write_private`].
fn write_private_tmp_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('.')?.strip_suffix(".tmp")?;
    let (rest, counter) = rest.rsplit_once('.')?;
    if counter.is_empty() || !counter.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (orig, pid_str) = rest.rsplit_once('.')?;
    if orig.is_empty() || pid_str.is_empty() || !pid_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    pid_str.parse::<u32>().ok()
}

/// A temp file lives for as long as one write takes. Younger ones are never cleaned up, as
/// their process may be out of sight (a container or another computer sharing the folder).
const STALE_TEMP_AGE: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// True only when the system says no process has this id; false when unsure.
#[cfg(unix)]
fn process_is_gone(pid: u32) -> bool {
    // 0 and negative ids mean process groups.
    let Some(pid) = i32::try_from(pid).ok().filter(|p| *p > 0) else { return false };
    // SAFETY: signal 0 only checks that the process exists.
    let r = unsafe { libc::kill(pid, 0) };
    r != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// True only when the system says no process has this id; false when unsure.
#[cfg(windows)]
fn process_is_gone(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    if pid == 0 {
        return false;
    }
    // SAFETY: the handle is checked, only waited on without blocking, and closed.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            // Anything else, like access denied, is a process that exists.
            return GetLastError() == ERROR_INVALID_PARAMETER;
        }
        // An exited process stays openable while someone holds a handle to it.
        let exited = WaitForSingleObject(h, 0) == WAIT_OBJECT_0;
        CloseHandle(h);
        exited
    }
}

#[cfg(not(any(unix, windows)))]
fn process_is_gone(_pid: u32) -> bool {
    false
}

/// Removes leftover `.{name}.{pid}.{n}.tmp` files left in `dir` by a crashed
/// [`write_private`] call: only old ones whose process is known to be gone, so another
/// running TermAI never loses a file it is writing. Never follows symlinks or removes
/// files from the current PID.
pub fn cleanup_stale_temp_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let my_pid = std::process::id();
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else { continue };
        let Some(pid) = write_private_tmp_pid(name_str).filter(|pid| *pid != my_pid) else { continue };
        // No time, or one in the future, counts as young.
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok());
        if age.is_some_and(|a| a >= STALE_TEMP_AGE) && process_is_gone(pid) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Applies a protected owner-only DACL (current process user SID, Full Control) to `path`,
/// preventing inherited parent-directory ACEs from granting other local users access.
#[cfg(windows)]
fn set_owner_only_dacl(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        AddAccessAllowedAce, GetLengthSid, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
        SetFileSecurityW, SetSecurityDescriptorControl, SetSecurityDescriptorDacl, TokenUser, ACCESS_ALLOWED_ACE,
        ACL, ACL_REVISION, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR,
        SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    const SECURITY_DESCRIPTOR_REVISION: u32 = 1;
    // FILE_ALL_ACCESS = STANDARD_RIGHTS_REQUIRED (0x000F_0000) | SYNCHRONIZE (0x0010_0000) | 0x01FF
    const FILE_ALL_ACCESS: u32 = 0x001F_01FF;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: Win32 handles, buffers and pointers are sized from the reported lengths,
    // aligned for TOKEN_USER (u64) and ACL (u32), and kept alive through SetFileSecurityW.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return;
        }
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        if len == 0 {
            CloseHandle(token);
            return;
        }
        let mut token_buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(token, TokenUser, token_buf.as_mut_ptr().cast(), len, &mut len) != 0;
        CloseHandle(token);
        if !ok {
            return;
        }
        let sid = (*token_buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if sid.is_null() {
            return;
        }
        let sid_len = GetLengthSid(sid) as usize;
        if sid_len == 0 {
            return;
        }
        let acl_size = (std::mem::size_of::<ACL>() + std::mem::size_of::<ACCESS_ALLOWED_ACE>() - std::mem::size_of::<u32>() + sid_len + 3) & !3;
        if acl_size > u16::MAX as usize {
            return;
        }
        let mut acl_buf = vec![0u32; acl_size / 4];
        let acl_ptr = acl_buf.as_mut_ptr().cast::<ACL>();
        if InitializeAcl(acl_ptr, acl_size as u32, ACL_REVISION) == 0 {
            return;
        }
        if AddAccessAllowedAce(acl_ptr, ACL_REVISION, FILE_ALL_ACCESS, sid) == 0 {
            return;
        }
        let mut sd = SECURITY_DESCRIPTOR::default();
        let sd_ptr: PSECURITY_DESCRIPTOR = (&mut sd as *mut SECURITY_DESCRIPTOR).cast();
        if InitializeSecurityDescriptor(sd_ptr, SECURITY_DESCRIPTOR_REVISION) == 0 {
            return;
        }
        if SetSecurityDescriptorDacl(sd_ptr, 1, acl_ptr.cast_const(), 0) == 0 {
            return;
        }
        if SetSecurityDescriptorControl(sd_ptr, SE_DACL_PROTECTED, SE_DACL_PROTECTED) == 0 {
            return;
        }
        let _ = SetFileSecurityW(wide.as_ptr(), DACL_SECURITY_INFORMATION, sd_ptr);
    }
}

/// Writes a file only its owner can read (0600 on unix, owner-only DACL on Windows), through
/// a unique temp file in the same parent directory with `sync_all()` before atomic rename.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let tmp = loop {
        let tmp = path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
        // A crashed TermAI that had this process id may have left one with the same name.
        if std::fs::symlink_metadata(&tmp).is_err() {
            break tmp;
        }
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    #[cfg(not(unix))]
    {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        #[cfg(windows)]
        set_owner_only_dacl(&tmp);
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }

    #[cfg(windows)]
    let rename_res = {
        let mut last = Ok(());
        for attempt in 0..4 {
            match std::fs::rename(&tmp, path) {
                Ok(()) => {
                    last = Ok(());
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && attempt < 3 => {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                    last = Err(e);
                }
                Err(e) => {
                    last = Err(e);
                    break;
                }
            }
        }
        last
    };
    #[cfg(not(windows))]
    let rename_res = std::fs::rename(&tmp, path);

    if let Err(e) = rename_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(unix)]
fn harden_dir(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
}

/// The key that encrypts SSH private keys, kept in the system's credential store.
fn vault_key(create: bool) -> Result<[u8; 32], String> {
    let mut cache = VAULT_KEY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = *cache {
        return Ok(k);
    }
    let key = match secret_get(VAULT_KEY_ACCOUNT)? {
        // A damaged value is never overwritten: the keys sealed with it would be lost.
        Some(mut s) => {
            let raw_res = data_encoding::BASE64.decode(s.trim().as_bytes());
            crate::credentials::wipe(&mut s);
            let mut raw = raw_res.map_err(|_| "The vault key in the system keychain is damaged.".to_string())?;
            let key_res = <[u8; 32]>::try_from(raw.as_slice()).map_err(|_| "The vault key in the system keychain is damaged.".to_string());
            crate::credentials::wipe_bytes(&mut raw);
            key_res?
        }
        None if create => {
            use ring::rand::SecureRandom;
            let mut k = [0u8; 32];
            ring::rand::SystemRandom::new().fill(&mut k).map_err(|_| "Couldn't create a vault key.".to_string())?;
            let mut b64 = data_encoding::BASE64.encode(&k);
            let res = secret_set(VAULT_KEY_ACCOUNT, &b64);
            crate::credentials::wipe(&mut b64);
            if let Err(e) = res {
                zeroize_slice(&mut k);
                return Err(e);
            }
            k
        }
        None => return Err("The vault key is missing from the system keychain.".into()),
    };
    *cache = Some(key);
    Ok(key)
}

fn seal_key(key: &[u8; 32]) -> Result<ring::aead::LessSafeKey, String> {
    ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, key).map(ring::aead::LessSafeKey::new).map_err(|_| "The vault key can't be used.".to_string())
}

fn seal_with_aad(plain: &str, aad: &[u8], prefix: &str) -> Result<String, String> {
    use ring::rand::SecureRandom;
    let mut raw_key = vault_key(true)?;
    let key_res = seal_key(&raw_key);
    zeroize_slice(&mut raw_key);
    let key = key_res?;
    let mut nonce = [0u8; 12];
    ring::rand::SystemRandom::new().fill(&mut nonce).map_err(|_| "Couldn't encrypt the key.".to_string())?;
    let mut data = plain.as_bytes().to_vec();
    if key
        .seal_in_place_append_tag(ring::aead::Nonce::assume_unique_for_key(nonce), ring::aead::Aad::from(aad), &mut data)
        .is_err()
    {
        crate::credentials::wipe_bytes(&mut data);
        return Err("Couldn't encrypt the key.".to_string());
    }
    let mut out = nonce.to_vec();
    out.extend_from_slice(&data);
    Ok(format!("{prefix}{}", data_encoding::BASE64.encode(&out)))
}

fn open_with_aad(body: &str, aad: &[u8]) -> Result<String, String> {
    let mut raw = data_encoding::BASE64.decode(body.as_bytes()).map_err(|_| "The encrypted key is damaged.".to_string())?;
    // A 12-byte nonce and a 16-byte tag at least.
    if raw.len() < 28 {
        crate::credentials::wipe_bytes(&mut raw);
        return Err("The encrypted key is damaged.".into());
    }
    let mut raw_key = vault_key(false)?;
    let key_res = seal_key(&raw_key);
    zeroize_slice(&mut raw_key);
    let key = key_res?;
    let result = {
        let (nonce, data) = raw.split_at_mut(12);
        match ring::aead::Nonce::try_assume_unique_for_key(nonce) {
            Ok(nonce) => match key.open_in_place(nonce, ring::aead::Aad::from(aad), data) {
                Ok(plain) => std::str::from_utf8(plain).map(str::to_string).map_err(|_| "The decrypted key isn't text.".to_string()),
                Err(_) => Err("Can't decrypt: the vault key in the system keychain doesn't match.".to_string()),
            },
            Err(_) => Err("The encrypted key is damaged.".to_string()),
        }
    };
    crate::credentials::wipe_bytes(&mut raw);
    result
}

/// Encrypts a private key for the vault file: `"v1:" + BASE64(nonce[12] || ciphertext+tag)`.
/// Creates the vault key on first use; fails when the system keychain isn't available.
pub fn seal(plain: &str) -> Result<String, String> {
    seal_with_aad(plain, SEAL_AAD, SEAL_PREFIX)
}

/// Decrypts what `seal` made. Never creates a vault key.
pub fn open(sealed: &str) -> Result<String, String> {
    let body = sealed.strip_prefix(SEAL_PREFIX).ok_or("The encrypted key has an unknown format.")?;
    open_with_aad(body, SEAL_AAD)
}

/// Encrypts `plain` with domain-separated AAD (`"termai-{domain}-v2"`, prefix `"enc2:"`).
pub fn seal_for(domain: &str, plain: &str) -> Result<String, String> {
    let d = domain.trim();
    if d.is_empty() {
        return Err("Invalid encryption domain.".into());
    }
    let aad = format!("termai-{d}-v2");
    seal_with_aad(plain, aad.as_bytes(), SEAL_PREFIX_V2)
}

/// Decrypts `ct` sealed with [`seal_for`] for `domain`. Also seamlessly opens legacy
/// `"v1:"` ciphertexts sealed with [`seal`] for backward compatibility.
pub fn open_for(domain: &str, ct: &str) -> Result<String, String> {
    let d = domain.trim();
    if d.is_empty() {
        return Err("Invalid encryption domain.".into());
    }
    if let Some(body) = ct.strip_prefix(SEAL_PREFIX_V2) {
        let aad = format!("termai-{d}-v2");
        open_with_aad(body, aad.as_bytes())
    } else if ct.starts_with(SEAL_PREFIX) {
        open(ct)
    } else {
        Err("The encrypted key has an unknown format.".into())
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod migrate_tests {
    use super::*;

    #[test]
    fn endpoint_labels() {
        assert_eq!(endpoint_label("https://api.openai.com/v1"), "api.openai.com");
        assert_eq!(endpoint_label("http://cliproxy:8317/v1"), "cliproxy");
        assert_eq!(endpoint_label("https://www.example.com"), "example.com");
        assert_eq!(endpoint_label("http://localhost:11434/v1"), "localhost:11434");
        assert_eq!(endpoint_label("http://127.0.0.1:8317/v1"), "127.0.0.1:8317");
        assert_eq!(endpoint_label("http://[::1]:8080/v1"), "[::1]:8080");
        assert_eq!(endpoint_label(""), "API");
    }

    #[test]
    fn acp_models_default_when_missing() {
        let ai: AiSettings = serde_json::from_str(r#"{"openai_model":"m"}"#).unwrap();
        assert!(ai.acp_models.is_empty());
        let mut ai = AiSettings::default();
        ai.acp_models.insert("claude-code".into(), vec![("opus".into(), "Opus".into(), String::new())]);
        let back: AiSettings = serde_json::from_str(&serde_json::to_string(&ai).unwrap()).unwrap();
        assert_eq!(back.acp_models, ai.acp_models);
    }
    /// A vault saved by the previous version (direct-Anthropic provider, old adapter
    /// commands, no autonomy/look fields) still loads, keeps its data and moves forward.
    #[test]
    fn old_vault_loads_and_migrates() {
        let old = r#"{"hosts":[{"label":"proxy","address":"192.0.2.10","port":22}],
            "settings":{"font_size":14.0,"theme":"Midnight Green","ai":{"provider":"Anthropic","anthropic_model":"claude-x",
            "openai_base_url":"https://proxy.example/v1","openai_model":"claude-opus-5-5","auto_run_read_only":true,
            "acp_agents":[{"id":"claude-code","name":"Claude Code","command":"npx -y @zed-industries/claude-code-acp","note":""}]}}}"#;
        let mut v: Vault = serde_json::from_str(old).expect("old vault must still load");
        v.migrate();
        assert_eq!(v.hosts[0].label, "proxy");
        assert_eq!(v.settings.ai.openai_model, "claude-opus-5-5");
        assert_eq!(v.settings.ai.autonomy, "read_only");
        assert_eq!(v.settings.theme, "TermAI Dark");
        assert_eq!(v.settings.ai.acp_agents[0].command, "", "stock command becomes automatic");
        assert_eq!(v.settings.ai.enabled_models, ["claude-opus-5-5"]);
    }

    /// The Google agent of older vaults (Gemini CLI) becomes Antigravity.
    #[test]
    fn gemini_cli_becomes_antigravity() {
        let google = |id: &str, command: &str| AcpAgent { id: id.into(), name: "Gemini CLI".into(), command: command.into(), note: String::new() };
        let ids = |v: &Vault| v.settings.ai.acp_agents.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        for command in ["", "npx -y @google/gemini-cli --experimental-acp"] {
            let mut v = Vault::default();
            let ai = &mut v.settings.ai;
            ai.acp_agents = vec![google("codex", ""), google("gemini", command), google("mine", "x")];
            ai.agent_engine = "gemini".into();
            ai.acp_choices.insert("gemini/model".into(), "old".into());
            ai.acp_choices.insert("codex/model".into(), "kept".into());
            ai.acp_models.insert("gemini".into(), vec![("gemini-2.5".into(), "Gemini 2.5".into(), String::new())]);
            ai.acp_models.insert("codex".into(), vec![("gpt-5".into(), "GPT-5".into(), String::new())]);
            v.migrate();
            assert_eq!(ids(&v), ["codex", "antigravity", "mine"]);
            let ai = &v.settings.ai;
            assert_eq!((ai.agent_engine.as_str(), ai.acp_agents[1].name.as_str(), ai.acp_agents[1].command.as_str()), ("antigravity", "Antigravity", ""));
            assert_eq!(ai.acp_choices.keys().collect::<Vec<_>>(), ["codex/model"]);
            assert_eq!(ai.acp_models.keys().collect::<Vec<_>>(), ["codex"]);
            assert_eq!(ai.acp_models["codex"][0].0, "gpt-5");
        }
        // Both listed: one is left. A command of the person's own stays.
        let mut v = Vault::default();
        v.settings.ai.acp_agents.push(google("gemini", ""));
        v.migrate();
        assert_eq!(ids(&v), ["claude-code", "codex", "antigravity"]);
        v.settings.ai.acp_agents = vec![google("gemini", "C:/g/gemini.cmd --acp")];
        v.settings.ai.agent_engine = "gemini".into();
        v.migrate();
        assert_eq!((ids(&v), v.settings.ai.agent_engine.as_str()), (vec!["gemini".to_string()], "gemini"));
    }

    const PEM: &str = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk\n-----END OPENSSH PRIVATE KEY-----\n";

    #[test]
    fn seal_then_open_gives_back_the_input() {
        let sealed = seal(PEM).unwrap();
        assert!(sealed.starts_with("v1:"));
        assert!(!sealed.contains("OPENSSH"));
        assert_eq!(open(&sealed).unwrap(), PEM);
        assert_ne!(seal(PEM).unwrap(), sealed, "a fresh nonce each time");
    }

    #[test]
    fn open_rejects_a_tampered_or_unprefixed_value() {
        let sealed = seal(PEM).unwrap();
        let mut raw = data_encoding::BASE64.decode(&sealed.as_bytes()["v1:".len()..]).unwrap();
        raw[20] ^= 1;
        let tampered = format!("v1:{}", data_encoding::BASE64.encode(&raw));
        assert_eq!(open(&tampered).unwrap_err(), "Can't decrypt: the vault key in the system keychain doesn't match.");
        assert!(open(&sealed["v1:".len()..]).is_err(), "no v1: prefix");
        assert!(open("v1:not base64!").is_err());
        assert!(open("v1:AAAA").is_err(), "too short");
    }

    fn keys_json(text: &str) -> Vec<serde_json::Value> {
        serde_json::from_str::<serde_json::Value>(text).unwrap()["keys"].as_array().unwrap().clone()
    }

    #[test]
    fn disk_json_drops_the_plain_text_of_a_sealed_key() {
        let mut v = Vault { keys: vec![SshKey { label: "k".into(), private_key: PEM.into(), ..Default::default() }], ..Default::default() };
        assert!(v.unseal_keys(), "a plain-text key gets sealed");
        assert_eq!(v.keys[0].problem, None);
        let text = v.disk_json().unwrap();
        let keys = keys_json(&text);
        assert!(keys[0]["private_key_enc"].as_str().unwrap().starts_with("v1:"));
        assert!(keys[0].get("private_key").is_none());
        assert!(!text.contains("OPENSSH"));
        // What was written loads back to the same key.
        let mut back: Vault = serde_json::from_str(&text).unwrap();
        assert!(back.keys[0].private_key.is_empty());
        assert!(!back.unseal_keys(), "nothing left to seal");
        assert_eq!(back.keys[0].private_key, PEM);
    }

    #[test]
    fn disk_json_keeps_the_plain_text_of_a_key_that_was_not_sealed() {
        let v = Vault { keys: vec![SshKey { private_key: PEM.into(), problem: Some("no keychain".into()), ..Default::default() }], ..Default::default() };
        let keys = keys_json(&v.disk_json().unwrap());
        assert_eq!(keys[0]["private_key"], PEM);
        assert_eq!(keys[0]["private_key_enc"], "");
        assert!(keys[0].get("problem").is_none());
    }

    #[test]
    fn a_key_that_does_not_open_is_kept_and_marked() {
        let mut v = Vault { keys: vec![SshKey { private_key_enc: "v1:AAAA".into(), ..Default::default() }], ..Default::default() };
        assert!(!v.unseal_keys());
        assert!(v.keys[0].problem.is_some());
        assert!(v.keys[0].private_key.is_empty());
        assert_eq!(keys_json(&v.disk_json().unwrap())[0]["private_key_enc"], "v1:AAAA");
    }

    #[test]
    fn export_json_has_plain_text_keys_only() {
        let mut v = Vault { keys: vec![SshKey { private_key: PEM.into(), ..Default::default() }], ..Default::default() };
        v.unseal_keys();
        let keys = keys_json(&v.export_json().unwrap());
        assert_eq!(keys[0]["private_key"], PEM);
        assert!(keys[0].get("private_key_enc").is_none());
    }

    fn ai_with(cur: &str, ticked: &[&str]) -> AiSettings {
        AiSettings { openai_model: cur.into(), enabled_models: ticked.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn unticking_the_model_in_use_moves_to_another_and_the_last_stays() {
        let mut ai = ai_with("a", &["a", "b"]);
        assert!(ai.tick_model("a", false));
        assert_eq!((ai.openai_model.as_str(), ai.enabled_models.clone()), ("b", vec!["b".to_string()]));
        assert!(!ai.tick_model("b", false));
        assert_eq!(ai.enabled_models, ["b"]);
        assert_eq!(ai.model_choices(), ["b"]);
    }

    #[test]
    fn model_list_from_a_new_service_drops_models_it_doesnt_offer() {
        // The model in use isn't offered: move to an offered ticked one.
        let mut ai = ai_with("gpt-4o-mini", &["gpt-4o-mini", "claude-opus-5-5"]);
        ai.take_model_list("http://127.0.0.1:8317/v1", vec!["claude-opus-5-5".into(), "gemini-2.5-pro".into()]);
        assert_eq!(ai.openai_model, "claude-opus-5-5");
        assert_eq!(ai.enabled_models, ["claude-opus-5-5"]);
        // Same service again: a model added by hand survives a refresh.
        ai.tick_model("custom-model", true);
        ai.take_model_list("http://127.0.0.1:8317/v1", vec!["claude-opus-5-5".into()]);
        assert_eq!(ai.enabled_models, ["claude-opus-5-5", "custom-model"]);
        // Nothing ticked is offered: the model in use stays (still offered in the picker), and
        // ticking an offered one switches to it.
        let mut ai = ai_with("gpt-4o-mini", &["gpt-4o-mini"]);
        ai.take_model_list("http://other/v1", vec!["x".into(), "y".into()]);
        assert_eq!(ai.openai_model, "gpt-4o-mini");
        assert!(ai.enabled_models.is_empty());
        assert_eq!(ai.model_choices(), ["gpt-4o-mini"]);
        ai.tick_model("y", true);
        assert_eq!((ai.openai_model.as_str(), ai.model_choices()), ("y", vec!["y"]));
    }

    #[test]
    fn ssh_key_debug_redacts_private_key() {
        let k = SshKey { label: "prod".into(), private_key: PEM.into(), private_key_enc: "v1:secretblob".into(), ..Default::default() };
        let dbg = format!("{k:?}");
        assert!(dbg.contains("[redacted]"), "{dbg}");
        assert!(!dbg.contains("OPENSSH"), "{dbg}");
        assert!(!dbg.contains("b3BlbnNzaC1rZXk"), "{dbg}");
        assert!(!dbg.contains("secretblob"), "{dbg}");
    }

    #[test]
    fn seal_for_domain_separation_and_legacy_v1_compat() {
        let ct = seal_for("agent-backup", PEM).unwrap();
        assert!(ct.starts_with("enc2:"));
        assert_eq!(open_for("agent-backup", &ct).unwrap(), PEM);
        // Different domain cannot open enc2 ciphertext.
        assert!(open_for("ssh-key", &ct).is_err());
        // Legacy v1: ciphertexts still open through both open() and open_for().
        let legacy = seal(PEM).unwrap();
        assert!(legacy.starts_with("v1:"));
        assert_eq!(open(&legacy).unwrap(), PEM);
        assert_eq!(open_for("agent-backup", &legacy).unwrap(), PEM);
    }

    #[test]
    fn write_private_handles_markdown_and_leaves_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("termai-write-private-{}", uuid::Uuid::new_v4()));
        let md = dir.join("transcript.md");
        write_private(&md, b"# hello\n").unwrap();
        assert_eq!(std::fs::read(&md).unwrap(), b"# hello\n");
        let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(entries.len(), 1, "no leftover temp files");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encrypted_export_and_import_round_trip() {
        let mut v = Vault {
            hosts: vec![Host { label: "web-01".into(), address: "10.0.1.11".into(), ..Default::default() }],
            keys: vec![SshKey { label: "deploy".into(), private_key: PEM.into(), ..Default::default() }],
            ..Default::default()
        };
        v.unseal_keys();

        // Plain export still imports seamlessly without a passphrase.
        let plain = v.export_json().unwrap();
        assert!(!Vault::is_encrypted_export(&plain));
        let imported_plain = Vault::import_json_or_encrypted(&plain, None).unwrap();
        assert_eq!(imported_plain.keys[0].private_key, PEM);

        // Encrypted export hides private keys and requires the passphrase to import.
        let enc = v.export_encrypted_json("correct horse battery staple").unwrap();
        assert!(Vault::is_encrypted_export(&enc));
        assert!(!enc.contains("OPENSSH"));
        assert!(!enc.contains("web-01"));
        assert!(Vault::import_json_or_encrypted(&enc, None).is_err());
        assert!(Vault::import_json_or_encrypted(&enc, Some("wrong-passphrase")).is_err());
        let imported = Vault::import_json_or_encrypted(&enc, Some("correct horse battery staple")).unwrap();
        assert_eq!(imported.hosts[0].label, "web-01");
        assert_eq!(imported.keys[0].private_key, PEM);
        assert!(imported.keys[0].private_key_enc.is_empty());
    }

    #[test]
    fn known_host_algorithm_serde_compat() {
        let legacy: KnownHost = serde_json::from_str(r#"{"host":"web","port":22,"fingerprint":"SHA256:abc"}"#).unwrap();
        assert_eq!((legacy.host.as_str(), legacy.port, legacy.algorithm.as_str(), legacy.fingerprint.as_str()), ("web", 22, "", "SHA256:abc"));
        let multi: KnownHost = serde_json::from_str(r#"{"host":"web","port":22,"algorithm":"ssh-ed25519","fingerprint":"SHA256:def"}"#).unwrap();
        assert_eq!(multi.algorithm, "ssh-ed25519");
    }

    #[test]
    fn encrypted_import_rejects_excessive_or_weak_pbkdf2_iterations() {
        let make = |iters: u32| {
            serde_json::json!({
                "format": EXPORT_FORMAT,
                "kdf": EXPORT_KDF,
                "iterations": iters,
                "salt": data_encoding::BASE64.encode(&[1u8; 16]),
                "nonce": data_encoding::BASE64.encode(&[2u8; 12]),
                "ciphertext": data_encoding::BASE64.encode(&[3u8; 32]),
            })
            .to_string()
        };
        assert!(Vault::import_json_or_encrypted(&make(EXPORT_PBKDF2_MAX_ITERS + 1), Some("pw")).is_err());
        assert!(Vault::import_json_or_encrypted(&make(10_000_000), Some("pw")).is_err());
        assert!(Vault::import_json_or_encrypted(&make(EXPORT_PBKDF2_MIN_ITERS - 1), Some("pw")).is_err());
    }

    /// Another process that keeps running until it is killed.
    fn helper_process() -> std::process::Child {
        let mut c = if cfg!(windows) {
            let mut c = std::process::Command::new("ping");
            c.args(["-n", "120", "127.0.0.1"]);
            c
        } else {
            let mut c = std::process::Command::new("sleep");
            c.arg("120");
            c
        };
        c.stdout(std::process::Stdio::null()).spawn().unwrap()
    }

    #[test]
    fn revision_follows_every_change() {
        let mut v = Vault::sample();
        let r = v.revision().unwrap();
        assert_eq!(v.clone().revision().unwrap(), r);
        v.settings.font_size += 1.0;
        let r2 = v.revision().unwrap();
        assert_ne!(r2, r);
        v.hosts[0].label.push('x');
        assert_ne!(v.revision().unwrap(), r2);
    }

    #[test]
    fn cleanup_stale_temp_files_removes_only_foreign_temp_pattern() {
        let dir = std::env::temp_dir().join(format!("termai-cleanup-tmp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // A process that has ended, one that is running and ids that can't be checked.
        let dead_pid = {
            let mut child = helper_process();
            let pid = child.id();
            child.kill().unwrap();
            child.wait().unwrap();
            pid
        };
        let mut running = helper_process();
        let other_pid = dead_pid;
        let stale1 = dir.join(format!(".vault.json.{other_pid}.0.tmp"));
        let stale2 = dir.join(format!(".transcript.md.{other_pid}.42.tmp"));
        let own_tmp = dir.join(format!(".vault.json.{}.0.tmp", std::process::id()));
        let keep_vault = dir.join("vault.json");
        let keep_other = dir.join(".vault.json.tmp");
        let keep_bak = dir.join(format!(".vault.json.{other_pid}.0.tmp.bak"));
        let active = dir.join(format!(".vault.json.{}.0.tmp", running.id()));
        let unknown = dir.join(".vault.json.0.0.tmp");
        let young = dir.join(format!(".vault.json.{dead_pid}.7.tmp"));
        let future = dir.join(format!(".vault.json.{dead_pid}.8.tmp"));
        let write_aged = |p: &Path, t: std::time::SystemTime| {
            std::fs::write(p, b"data").unwrap();
            std::fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
        };
        let now = std::time::SystemTime::now();
        for p in [&stale1, &stale2, &own_tmp, &keep_vault, &keep_other, &keep_bak, &active, &unknown] {
            write_aged(p, now - STALE_TEMP_AGE * 2);
        }
        write_aged(&young, now);
        write_aged(&future, now + STALE_TEMP_AGE * 2);
        assert!(process_is_gone(dead_pid) && !process_is_gone(running.id()) && !process_is_gone(std::process::id()));
        cleanup_stale_temp_files(&dir);
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(!stale1.exists());
        assert!(!stale2.exists());
        assert!(active.exists(), "another running TermAI's file must stay");
        assert!(unknown.exists() && young.exists() && future.exists());
        assert!(own_tmp.exists());
        assert!(keep_vault.exists());
        assert!(keep_other.exists());
        assert!(keep_bak.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
