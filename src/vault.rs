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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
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
    /// Coding agents that speak the Agent Client Protocol (Claude Code, Codex, Gemini CLI…).
    pub acp_agents: Vec<AcpAgent>,
    /// Which engine Agent mode uses: "builtin" (the model above) or an ACP agent's id.
    pub agent_engine: String,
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
        a("gemini", "Gemini CLI", "Google's agent. Uses your Google login or GEMINI_API_KEY."),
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

/// Writes a file only its owner can read (0600 on unix), through a temp file.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = std::fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&tmp)?;
        // A leftover temp file keeps its old mode, so set it again.
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(bytes)?;
    }
    #[cfg(not(unix))]
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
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
        Some(s) => {
            let raw = data_encoding::BASE64.decode(s.trim().as_bytes()).map_err(|_| "The vault key in the system keychain is damaged.".to_string())?;
            <[u8; 32]>::try_from(raw.as_slice()).map_err(|_| "The vault key in the system keychain is damaged.".to_string())?
        }
        None if create => {
            use ring::rand::SecureRandom;
            let mut k = [0u8; 32];
            ring::rand::SystemRandom::new().fill(&mut k).map_err(|_| "Couldn't create a vault key.".to_string())?;
            secret_set(VAULT_KEY_ACCOUNT, &data_encoding::BASE64.encode(&k))?;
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

/// Encrypts a private key for the vault file: `"v1:" + BASE64(nonce[12] || ciphertext+tag)`.
/// Creates the vault key on first use; fails when the system keychain isn't available.
pub fn seal(plain: &str) -> Result<String, String> {
    use ring::rand::SecureRandom;
    let key = seal_key(&vault_key(true)?)?;
    let mut nonce = [0u8; 12];
    ring::rand::SystemRandom::new().fill(&mut nonce).map_err(|_| "Couldn't encrypt the key.".to_string())?;
    let mut data = plain.as_bytes().to_vec();
    key.seal_in_place_append_tag(ring::aead::Nonce::assume_unique_for_key(nonce), ring::aead::Aad::from(SEAL_AAD), &mut data)
        .map_err(|_| "Couldn't encrypt the key.".to_string())?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&data);
    Ok(format!("{SEAL_PREFIX}{}", data_encoding::BASE64.encode(&out)))
}

/// Decrypts what `seal` made. Never creates a vault key.
pub fn open(sealed: &str) -> Result<String, String> {
    let body = sealed.strip_prefix(SEAL_PREFIX).ok_or("The encrypted key has an unknown format.")?;
    let mut raw = data_encoding::BASE64.decode(body.as_bytes()).map_err(|_| "The encrypted key is damaged.".to_string())?;
    // A 12-byte nonce and a 16-byte tag at least.
    if raw.len() < 28 {
        return Err("The encrypted key is damaged.".into());
    }
    let key = seal_key(&vault_key(false)?)?;
    let (nonce, data) = raw.split_at_mut(12);
    let nonce = ring::aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| "The encrypted key is damaged.".to_string())?;
    let plain = key
        .open_in_place(nonce, ring::aead::Aad::from(SEAL_AAD), data)
        .map_err(|_| "Can't decrypt: the vault key in the system keychain doesn't match.".to_string())?;
    String::from_utf8(plain.to_vec()).map_err(|_| "The decrypted key isn't text.".to_string())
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
}
