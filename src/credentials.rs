//! Credentials: spotting a program that asks for a password, passphrase, username,
//! one-time code or token, and the secure card that answers it.
//!
//! Two ways in, one card (cred_ui.rs draws it, app.rs runs it):
//! - **Tools** (primary): the built-in agent's `ask_secret`, `request_credentials` and
//!   `send_secret` (ai.rs), and the same tools served to coding agents over MCP
//!   (`mcp__termai__ask_secret`…, acp.rs). The model asks; TermAI shows the card.
//! - **Detection** (fallback): the line the cursor sits on, while a command runs and
//!   output has gone quiet, reads like a credential prompt (`classify`).
//!
//! What the person types goes straight to the running program (the session's PTY /
//! SSH channel, or a coding agent's hidden job) and nowhere else: never into the AI's
//! context, the chat, histories, logs, toasts or the vault file. The model only ever
//! reads notes such as "[TermAI: the person entered the password at the 'sudo'
//! prompt]"; secrets collected ahead (`request_credentials`) are only handles into a
//! session-scoped, in-memory [`Store`]. Buffers are zeroed when dropped ([`Secret`]),
//! and every value entered is fingerprinted (salted hash, never the text) so it can be
//! redacted if a program echoes it ([`redact`]) and refused if the model tries to type
//! it itself ([`contains_secret`]).

use std::borrow::Cow;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Value};

use crate::term::Anchor;

/// What a prompt asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Password,
    Username,
    Passphrase,
    /// A one-time / 2FA / verification code.
    Otp,
    Token,
    /// Some other secret ("Enter secret:").
    Other,
}

impl Kind {
    /// From a tool argument ("password", "passphrase", "username", "otp", "token", "other").
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "password" | "pass" | "pin" => Kind::Password,
            "username" | "user" | "login" | "user_name" | "email" => Kind::Username,
            "passphrase" => Kind::Passphrase,
            "otp" | "2fa" | "code" | "totp" | "mfa" | "verification_code" => Kind::Otp,
            "token" | "api_key" | "apikey" => Kind::Token,
            "other" | "secret" => Kind::Other,
            _ => return None,
        })
    }
    /// Whether what is typed is a secret (usernames aren't).
    pub fn is_secret(self) -> bool {
        self != Kind::Username
    }
    /// Masked field (a show/hide eye toggles it). Usernames and one-time codes are plain.
    pub fn masked(self) -> bool {
        matches!(self, Kind::Password | Kind::Passphrase | Kind::Token | Kind::Other)
    }
    /// Worth keeping in the keychain (one-time codes never are).
    pub fn rememberable(self) -> bool {
        self != Kind::Otp
    }
    /// "password", "username", …: for notes and labels.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Password => "password",
            Kind::Username => "username",
            Kind::Passphrase => "passphrase",
            Kind::Otp => "verification code",
            Kind::Token => "token",
            Kind::Other => "secret",
        }
    }
}

// =====================================================================
// Secrets in memory
// =====================================================================

/// Room reserved in a field's buffer so typing never reallocates it (a reallocation
/// would leave a copy behind in freed memory).
pub const SECRET_CAP: usize = 1024;
/// The most characters a field takes (4 bytes each at most: stays within SECRET_CAP).
pub const SECRET_CHARS: usize = 256;

/// Overwrites a buffer's whole capacity with zeros (best effort: volatile writes the
/// compiler can't drop), then empties it.
pub fn wipe_bytes(v: &mut Vec<u8>) {
    let cap = v.capacity();
    v.resize(cap, 0);
    for b in v.iter_mut() {
        // SAFETY: a valid, aligned &mut u8.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    v.clear();
}

/// [`wipe_bytes`] for a String (zero bytes are valid UTF-8).
pub fn wipe(s: &mut String) {
    // SAFETY: only zeros are written, which keeps the String valid UTF-8.
    wipe_bytes(unsafe { s.as_mut_vec() });
}

/// A secret value: zeroed when dropped, never printed by `Debug`, not `Clone`.
pub struct Secret(String);

impl Secret {
    pub fn new() -> Self {
        Secret(String::with_capacity(SECRET_CAP))
    }
    pub fn from_string(mut s: String) -> Self {
        let mut out = Secret::new();
        out.0.push_str(&s);
        wipe(&mut s);
        out
    }
    /// The field's own buffer (the only place the text lives while it is typed).
    pub fn buf(&mut self) -> &mut String {
        &mut self.0
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
    /// Moves the value out, leaving an empty buffer.
    pub fn take(&mut self) -> Secret {
        std::mem::take(self)
    }
    pub fn clear(&mut self) {
        wipe(&mut self.0);
    }
    /// The bytes to type: the value (without the newline a paste may carry), then `submit`.
    pub fn typed_bytes(&self, submit: Submit) -> Vec<u8> {
        let v = self.0.trim_end_matches(['\r', '\n']);
        let mut b = Vec::with_capacity(v.len() + 2);
        b.extend_from_slice(v.as_bytes());
        b.extend_from_slice(submit.suffix());
        b
    }
}

impl Default for Secret {
    fn default() -> Self {
        Secret::new()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(••••)")
    }
}

/// What follows the value when it is typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Submit {
    /// Enter (`\r`), as a person answering a prompt.
    Enter,
    /// Nothing.
    None,
    /// End of input for `--password-stdin`-style reads: Ctrl+D twice (the first ends the
    /// line without a newline, the second is end-of-file on a terminal).
    Eof,
}

impl Submit {
    pub fn parse(s: &str) -> Option<Submit> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "enter" | "return" | "newline" => Some(Submit::Enter),
            "none" | "no" => Some(Submit::None),
            "eof" | "ctrl_d" | "ctrl+d" => Some(Submit::Eof),
            _ => None,
        }
    }
    pub fn suffix(self) -> &'static [u8] {
        match self {
            Submit::Enter => b"\r",
            Submit::None => b"",
            Submit::Eof => b"\x04\x04",
        }
    }
}

// =====================================================================
// Fingerprints: redaction and refusal without keeping the text
// =====================================================================

/// Shortest secret that gets a fingerprint (shorter ones would redact ordinary words).
const FP_MIN: usize = 4;
const FP_MAX: usize = 64;

#[derive(Clone, Copy)]
struct Fingerprint {
    len: usize,
    hash: u64,
    p32: u32,
    bit: u16,
}

struct FpSet {
    items: Vec<Fingerprint>,
    /// 4096-bit keyed 4-byte prefix filter (fits in L1 cache).
    bitset: [u64; 64],
    min_len: usize,
}

impl FpSet {
    fn new() -> Self {
        Self { items: Vec::new(), bitset: [0; 64], min_len: usize::MAX }
    }

    fn rebuild(&mut self) {
        self.bitset = [0; 64];
        self.min_len = usize::MAX;
        for f in &self.items {
            self.bitset[(f.bit >> 6) as usize] |= 1u64 << (f.bit & 63);
            if f.len < self.min_len {
                self.min_len = f.len;
            }
        }
    }
}

fn fp_key() -> &'static std::collections::hash_map::RandomState {
    static KEY: OnceLock<std::collections::hash_map::RandomState> = OnceLock::new();
    KEY.get_or_init(std::collections::hash_map::RandomState::new)
}

fn fp_prefilter_key() -> u64 {
    static KEY: OnceLock<u64> = OnceLock::new();
    *KEY.get_or_init(|| fp_hash(b"termai-fp-prefilter-v1") | 1)
}

#[inline]
fn fp_mix4(b: &[u8]) -> (u32, u16) {
    let w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64;
    let mix = (w ^ fp_prefilter_key()).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((mix >> 32) as u32, (mix >> 52) as u16)
}

fn fps() -> &'static Mutex<FpSet> {
    static FPS: OnceLock<Mutex<FpSet>> = OnceLock::new();
    FPS.get_or_init(|| Mutex::new(FpSet::new()))
}

fn fp_hash(b: &[u8]) -> u64 {
    let mut h = fp_key().build_hasher();
    h.write(b);
    h.finish()
}

/// Remembers a keyed hash of a value the person entered (for this run of the app), so
/// it can be found in text later without keeping the text.
pub fn fingerprint(secret: &str) {
    let s = secret.trim_end_matches(['\r', '\n']);
    let bytes = s.as_bytes();
    if bytes.len() < FP_MIN {
        return;
    }
    let (p32, bit) = fp_mix4(bytes);
    let f = Fingerprint { len: bytes.len(), hash: fp_hash(bytes), p32, bit };
    let mut set = fps().lock().unwrap_or_else(|e| e.into_inner());
    if set.items.iter().any(|x| x.len == f.len && x.hash == f.hash) {
        return;
    }
    set.items.push(f);
    if set.items.len() > FP_MAX {
        set.items.remove(0);
    }
    set.rebuild();
}

/// Byte ranges of `text` that hash like a fingerprinted secret.
/// Uses a single-pass keyed 4-byte prefix bitset so scanning 120 KB across 64
/// fingerprints takes a fraction of a millisecond.
fn secret_spans(text: &str) -> Vec<(usize, usize)> {
    let (items, bitset, min_len) = {
        let set = fps().lock().unwrap_or_else(|e| e.into_inner());
        if set.items.is_empty() || text.len() < set.min_len {
            return vec![];
        }
        (set.items.clone(), set.bitset, set.min_len)
    };
    let b = text.as_bytes();
    let last = b.len() - min_len;
    let mut out: Vec<(usize, usize)> = vec![];
    for i in 0..=last {
        let (p32, bit) = fp_mix4(&b[i..]);
        if (bitset[(bit >> 6) as usize] & (1u64 << (bit & 63))) == 0 {
            continue;
        }
        if !text.is_char_boundary(i) {
            continue;
        }
        for f in &items {
            if f.p32 == p32 && i + f.len <= b.len() && text.is_char_boundary(i + f.len) && fp_hash(&b[i..i + f.len]) == f.hash {
                out.push((i, i + f.len));
            }
        }
    }
    if out.len() <= 1 {
        return out;
    }
    out.sort_by_key(|&(a, z)| (a, std::cmp::Reverse(z)));
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(out.len());
    for (a, z) in out {
        if let Some(prev) = merged.last_mut() {
            if a <= prev.1 {
                prev.1 = prev.1.max(z);
                continue;
            }
        }
        merged.push((a, z));
    }
    merged
}

/// Whether `text` contains a value the person entered in a credential card.
pub fn contains_secret(text: &str) -> bool {
    !secret_spans(text).is_empty()
}

/// The text with every entered secret replaced by "••••••" (a program that echoed one).
pub fn redact(text: &str) -> Cow<'_, str> {
    let spans = secret_spans(text);
    if spans.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (a, z) in spans {
        if a < at {
            continue;
        }
        out.push_str(&text[at..a]);
        out.push_str(REDACTED);
        at = z;
    }
    out.push_str(&text[at..]);
    Cow::Owned(out)
}

pub const REDACTED: &str = "••••••";

// =====================================================================
// Detection (fallback)
// =====================================================================

/// The longest line still read as a prompt.
pub const MAX_PROMPT_CHARS: usize = 120;
/// Output must have been quiet this long (seconds) before a prompt is read.
pub const QUIET_SECS: f64 = 0.4;
/// Detections below this confidence are ignored.
pub const MIN_CONFIDENCE: f32 = 0.6;

/// A credential prompt read from the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Detected {
    pub kind: Kind,
    /// The program asking, when known: "sudo", "su", "ssh", "ssh-key", "ssh-keygen",
    /// "openssl", "git", "psql", "mysql", "docker", "runas", "net-use", "powershell",
    /// "passwd"; empty for a generic prompt.
    pub tool: &'static str,
    pub user: Option<String>,
    pub host: Option<String>,
    pub url: Option<String>,
    pub key_file: Option<String>,
    /// Asks for a new secret (passwd, ssh-keygen): no saved value is offered.
    pub new_secret: bool,
    pub confidence: f32,
    /// The prompt line as shown (trimmed).
    pub prompt: String,
    /// The word the prompt used ("password", "PIN", "secret", …) for generic titles.
    pub word: &'static str,
}

fn has_word(text: &str, w: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').any(|x| x == w)
}

/// The text with '…', "…" and `…` spans removed.
fn strip_quoted(t: &str) -> String {
    let mut out = String::new();
    let mut q: Option<char> = None;
    for c in t.chars() {
        match q {
            Some(open) if c == open => q = None,
            Some(_) => {}
            None if c == '\'' || c == '"' || c == '`' => {
                // An apostrophe inside a word ("host's") is not a quote.
                if c == '\'' && out.chars().last().is_some_and(|p| p.is_alphanumeric()) {
                    out.push(c);
                } else {
                    q = Some(c);
                    out.push(' ');
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// The contents of '…' / "…" spans, in order.
fn quoted(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut prev: Option<char> = None;
    for c in t.chars() {
        match q {
            Some(open) if c == open => {
                out.push(std::mem::take(&mut cur));
                q = None;
            }
            Some(_) => cur.push(c),
            None if (c == '\'' && !prev.is_some_and(|p| p.is_alphanumeric())) || c == '"' => q = Some(c),
            None => {}
        }
        prev = Some(c);
    }
    out
}

/// A line that reads like a log entry or program output rather than a question.
fn looks_like_log(l: &str) -> bool {
    let b = l.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    // 2024-01-02…, 12:00…, [12:00…], [2024…
    if (digit(0) && digit(1) && digit(2) && digit(3) && b.get(4) == Some(&b'-')) || (digit(0) && digit(1) && b.get(2) == Some(&b':')) || (b.first() == Some(&b'[') && digit(1)) {
        return true;
    }
    const LEVELS: &[&str] = &["info", "warn", "warning", "error", "debug", "trace", "notice", "fatal", "err", "crit"];
    let words: Vec<&str> = l.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(3).collect();
    if words.iter().take(2).any(|w| LEVELS.contains(w)) && (l.starts_with('[') || l.contains(" [") || words.first().is_some_and(|w| LEVELS.contains(w))) {
        return true;
    }
    // Status words: "password changed", "token expired", "login failed"…
    const STATUS: &[&str] = &[
        "changed", "updated", "expired", "expires", "incorrect", "invalid", "wrong", "failed", "denied", "saved", "stored", "generated", "found", "missing", "removed", "deleted",
        "accepted", "verified", "sent", "mismatch", "successfully", "unchanged", "rotated", "leaked", "reset",
    ];
    l.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| STATUS.contains(&w))
}

/// The words of a command line, without leading `VAR=value` assignments.
fn command_words(command: Option<&str>) -> Vec<String> {
    let Some(c) = command else { return vec![] };
    // The last command of a chain is the one that runs now (usually).
    let last = c.rsplit("&&").next().unwrap_or(c).rsplit(';').next().unwrap_or(c);
    last.split_whitespace().skip_while(|w| w.contains('=') && !w.starts_with('-')).map(|w| w.trim_matches(['\'', '"']).to_string()).collect()
}

fn base_name(w: &str) -> String {
    w.rsplit(['/', '\\']).next().unwrap_or(w).trim_end_matches(".exe").to_ascii_lowercase()
}

/// The value after a flag (`-u x`, `-ux`, `--user=x`, `--user x`).
fn flag_value(words: &[String], short: &str, long: &str) -> Option<String> {
    let mut it = words.iter().peekable();
    while let Some(w) = it.next() {
        if w == short || w == long {
            return it.peek().map(|v| v.to_string());
        }
        if let Some(v) = w.strip_prefix(&format!("{long}=")) {
            return Some(v.to_string());
        }
        if short.len() == 2 && w.starts_with(short) && w.len() > 2 && !w.starts_with("--") {
            return Some(w[2..].to_string());
        }
    }
    None
}

/// Splits `https://matt@github.com/x` into (user, `https://github.com/x`).
fn url_user(url: &str) -> (Option<String>, String) {
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some((user, host)) = rest.split_once('@') {
            if !user.contains('/') {
                let user = user.split(':').next().unwrap_or(user);
                return (Some(user.to_string()), format!("{scheme}://{host}"));
            }
        }
    }
    (None, url.to_string())
}

/// Reads the line the cursor sits on (`line`, with the rows just above it in `recent`,
/// oldest first) as a credential prompt. `command` is what is running, when known.
/// Pure: the caller checks the rest (a command runs, output has gone quiet, nothing
/// follows the cursor, the person hasn't typed since).
pub fn classify(line: &str, recent: &[String], command: Option<&str>) -> Option<Detected> {
    let t = line.trim();
    let n = t.chars().count();
    if !(2..=MAX_PROMPT_CHARS).contains(&n) {
        return None;
    }
    let l = t.to_ascii_lowercase();
    let instruction = ["enter ", "please enter ", "type ", "provide "].iter().any(|p| l.starts_with(p));
    let punct = l.ends_with(':') || l.ends_with('?');
    if !punct && !instruction {
        return None;
    }
    if l.ends_with("::") || crate::app::is_shell_prompt(t) {
        return None;
    }
    let body = l.trim_end_matches([':', '?', ' ', '.']).trim().to_string();
    let bare_full = strip_quoted(&body);
    let bare = bare_full.split_whitespace().collect::<Vec<_>>().join(" ");
    if bare.is_empty() || bare.contains(':') || bare.contains('=') || bare.contains('|') || bare.contains('{') || bare.contains('<') || bare.contains('>') {
        return None;
    }
    if looks_like_log(&l) {
        return None;
    }
    let words = bare.split(' ').count();
    if words > 14 {
        return None;
    }
    let q = quoted(t);
    let cmd = command_words(command);
    let prog = cmd.first().map(|w| base_name(w)).unwrap_or_default();
    let sub = cmd.get(1).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
    let recent_l: Vec<String> = recent.iter().map(|r| r.to_ascii_lowercase()).collect();
    let ps_cred = recent_l.iter().any(|r| r.contains("credential request") || r.contains("enter your credentials")) || cmd.iter().any(|w| w.eq_ignore_ascii_case("get-credential"));

    // What it asks for.
    const OTP_PHRASES: &[&str] = &[
        "verification code", "one-time", "one time", "two-factor", "two factor", "authenticator", "security code", "authentication code", "auth code", "2-step", "mfa code", "sms code", "token code",
        "passcode",
    ];
    let otp = OTP_PHRASES.iter().any(|p| bare.contains(p))
        || ["otp", "2fa", "mfa", "totp"].iter().any(|w| has_word(&bare, w))
        || (has_word(&bare, "code") && (instruction || bare.starts_with("your ") || words <= 2));
    let (kind, word) = if bare.contains("passphrase") || bare.contains("pass phrase") {
        (Kind::Passphrase, "passphrase")
    } else if otp {
        (Kind::Otp, "verification code")
    } else if has_word(&bare, "password") || has_word(&bare, "passwd") || bare.contains("password") {
        (Kind::Password, "password")
    } else if has_word(&bare, "pin") {
        (Kind::Password, "PIN")
    } else if ["token", "api key", "api-key", "apikey", "access key", "secret key", "client secret"].iter().any(|p| bare.contains(p)) {
        (Kind::Token, "token")
    } else if has_word(&bare, "secret") {
        (Kind::Other, "secret")
    } else {
        const USER: &[&str] = &["login", "username", "user name", "user", "login as", "user id", "userid", "enter username", "enter user name", "enter your username", "enter login", "email", "email address", "e-mail"];
        let getty = bare.ends_with(" login") && words == 2;
        if USER.contains(&bare.as_str()) || bare.starts_with("username for") || bare.starts_with("user name for") || getty {
            (Kind::Username, "username")
        } else {
            return None;
        }
    };

    let mut d = Detected { kind, tool: "", user: None, host: None, url: None, key_file: None, new_secret: false, confidence: 0.0, prompt: t.to_string(), word };
    let mut strong = false;
    let after = |pat: &str| l.find(pat).map(|i| t[i + pat.len()..].trim().trim_end_matches([':', '?']).trim().to_string());

    match kind {
        Kind::Password => {
            if let Some(u) = after("[sudo] password for ") {
                d.tool = "sudo";
                d.user = u.split_whitespace().next().map(str::to_string);
                strong = true;
            } else if let Some(i) = l.find("'s password") {
                // ssh: matt@host's password
                let who = t[..i].split_whitespace().last().unwrap_or("");
                if let Some((u, h)) = who.rsplit_once('@') {
                    d.tool = "ssh";
                    d.user = Some(u.trim_start_matches('(').to_string());
                    d.host = Some(h.to_string());
                    strong = true;
                }
            } else if l.starts_with('(') && l.contains('@') && l.contains(") password") {
                // OpenSSH keyboard-interactive: (matt@host) Password:
                let inner = &t[1..t.find(')').unwrap_or(1)];
                if let Some((u, h)) = inner.rsplit_once('@') {
                    d.tool = "ssh";
                    d.user = Some(u.to_string());
                    d.host = Some(h.to_string());
                    strong = true;
                }
            } else if l.starts_with("password for '") {
                if let Some(url) = q.first() {
                    let (user, url) = url_user(url);
                    d.tool = "git";
                    d.user = user;
                    d.url = Some(url);
                    strong = true;
                }
            } else if let Some(u) = after("password for user ") {
                d.user = u.split_whitespace().next().map(str::to_string);
                d.tool = if ps_cred {
                    "powershell"
                } else if prog == "psql" || cmd.iter().any(|w| base_name(w) == "psql") || prog.is_empty() {
                    "psql"
                } else {
                    ""
                };
                strong = true;
            } else if l.starts_with("enter the password for '") && l.contains("to connect to '") {
                d.tool = "net-use";
                d.user = q.first().cloned();
                d.host = q.get(1).cloned();
                strong = true;
            } else if let Some(u) = after("enter the password for ") {
                d.tool = "runas";
                d.user = Some(u.trim_matches(['\'', '"']).to_string());
                strong = true;
            } else if prog == "mysql" || prog == "mariadb" || cmd.iter().any(|w| matches!(base_name(w).as_str(), "mysql" | "mariadb" | "mysqldump")) {
                d.tool = "mysql";
                d.user = flag_value(&cmd, "-u", "--user");
                strong = bare.contains("enter password");
            } else if matches!(prog.as_str(), "docker" | "podman" | "nerdctl") && sub == "login" {
                d.tool = "docker";
                d.user = flag_value(&cmd, "-u", "--username");
                d.host = docker_registry(&cmd);
                strong = true;
            } else if prog == "su" && bare == "password" {
                d.tool = "su";
                d.user = Some(cmd.iter().skip(1).find(|w| !w.starts_with('-')).cloned().unwrap_or_else(|| "root".into()));
                strong = true;
            } else if prog == "sudo" && bare == "password" {
                d.tool = "sudo";
                strong = true;
            } else if ps_cred {
                d.tool = "powershell";
            }
            if ["new ", "retype", "re-enter", "again", "repeat", "confirm", "verify"].iter().any(|w| bare.contains(w)) {
                d.new_secret = true;
                if prog == "passwd" || bare.contains("unix password") {
                    d.tool = "passwd";
                }
            }
        }
        Kind::Passphrase => {
            if l.contains("passphrase for key '") {
                d.tool = "ssh-key";
                d.key_file = q.first().cloned();
                strong = true;
            } else if let Some(p) = after("enter passphrase for ").filter(|p| p.starts_with('/') || p.starts_with('~') || p.get(1..3) == Some(":\\")) {
                d.tool = "ssh-key";
                d.key_file = Some(p.split_whitespace().next().unwrap_or("").trim_matches(['\'', '"']).to_string());
                strong = true;
            } else if bare.contains("pem pass phrase") || bare.contains("pem passphrase") {
                d.tool = "openssl";
                strong = true;
                d.new_secret = bare.contains("verifying");
            } else if bare.contains("empty for no passphrase") || bare.contains("same passphrase") || bare.contains("new passphrase") {
                d.tool = "ssh-keygen";
                d.new_secret = true;
                strong = true;
            }
        }
        Kind::Username => {
            if bare.starts_with("username for") {
                if let Some(url) = q.first() {
                    d.tool = "git";
                    d.url = Some(url_user(url).1);
                    strong = true;
                }
            } else if matches!(prog.as_str(), "docker" | "podman" | "nerdctl") && sub == "login" {
                d.tool = "docker";
                d.host = docker_registry(&cmd);
                strong = true;
            } else if ps_cred && (bare == "user" || bare == "user name") {
                d.tool = "powershell";
                strong = true;
            } else if bare.ends_with(" login") && words == 2 {
                d.host = bare.split(' ').next().map(str::to_string);
            }
        }
        _ => {}
    }

    d.confidence = if strong {
        0.95
    } else if instruction && punct {
        0.85
    } else if bare == word.to_ascii_lowercase() || bare == "login" || bare == "username" || bare == "user" || (words <= 3 && punct) {
        0.8
    } else if words <= 6 && punct {
        0.7
    } else if instruction {
        0.65
    } else {
        0.5
    };
    (d.confidence >= MIN_CONFIDENCE).then_some(d)
}

/// `docker login [flags] registry` → the registry.
fn docker_registry(cmd: &[String]) -> Option<String> {
    let mut it = cmd.iter().skip(2);
    while let Some(w) = it.next() {
        if matches!(w.as_str(), "-u" | "--username" | "-p" | "--password") {
            it.next();
            continue;
        }
        if !w.starts_with('-') {
            return Some(w.clone());
        }
    }
    None
}

/// "github.com" → "GitHub".
fn forge_name(url: &str) -> String {
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', ':']).next().unwrap_or(url).to_ascii_lowercase();
    match host.as_str() {
        "github.com" => "GitHub".into(),
        "gitlab.com" => "GitLab".into(),
        "bitbucket.org" => "Bitbucket".into(),
        "dev.azure.com" | "ssh.dev.azure.com" => "Azure DevOps".into(),
        "codeberg.org" => "Codeberg".into(),
        _ => host,
    }
}

fn file_name(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

impl Detected {
    /// The card's title: "sudo needs your password", "GitHub username", …
    pub fn title(&self) -> String {
        let user = self.user.as_deref().unwrap_or("");
        match (self.tool, self.kind) {
            ("sudo", _) => "sudo needs your password".into(),
            ("su", _) => format!("su needs the {} password", if user.is_empty() { "root" } else { user }),
            ("ssh", _) => format!("Password for {user}@{}", self.host.as_deref().unwrap_or("the server")),
            ("ssh-key", _) => format!("Passphrase for {}", self.key_file.as_deref().map(file_name).unwrap_or_else(|| "your SSH key".into())),
            ("ssh-keygen", _) => "New passphrase for the key".into(),
            ("openssl", _) => if self.new_secret { "Confirm the PEM pass phrase".into() } else { "Pass phrase for the PEM key".into() },
            ("git", Kind::Username) => format!("{} username", forge_name(self.url.as_deref().unwrap_or("Git"))),
            ("git", _) => {
                let f = forge_name(self.url.as_deref().unwrap_or("Git"));
                if f == "GitHub" { "GitHub token or password".into() } else { format!("{f} password") }
            }
            ("psql", _) => format!("PostgreSQL password{}", if user.is_empty() { String::new() } else { format!(" for {user}") }),
            ("mysql", _) => format!("MySQL password{}", if user.is_empty() { String::new() } else { format!(" for {user}") }),
            ("docker", k) => format!("{} {}", self.host.as_deref().unwrap_or("Docker Hub"), if k == Kind::Username { "username" } else { "password" }),
            ("runas", _) => format!("Password for {user}"),
            ("net-use", _) => format!("Password for {user}{}", self.host.as_deref().map(|h| format!(" on {h}")).unwrap_or_default()),
            ("powershell", Kind::Username) => "PowerShell asks for a user name".into(),
            ("powershell", _) => if user.is_empty() { "PowerShell asks for a password".into() } else { format!("Password for {user}") },
            ("passwd", _) => if self.prompt.to_ascii_lowercase().contains("retype") || self.prompt.to_ascii_lowercase().contains("again") { "Confirm the new password".into() } else { "New password".into() },
            (_, Kind::Username) => match &self.host {
                Some(h) => format!("Login for {h}"),
                None => "Username needed".into(),
            },
            (_, Kind::Otp) => "Verification code".into(),
            (_, Kind::Token) => "Token needed".into(),
            (_, Kind::Passphrase) => "Passphrase needed".into(),
            (_, Kind::Other) => "Secret needed".into(),
            (_, Kind::Password) => {
                if self.new_secret {
                    "New password".into()
                } else if self.word == "PIN" {
                    "PIN needed".into()
                } else if !user.is_empty() {
                    format!("Password for {user}")
                } else {
                    "Password needed".into()
                }
            }
        }
    }

    /// What the prompt is for, as the keychain names it (see [`account`]).
    pub fn target_key(&self) -> String {
        let user = self.user.as_deref().unwrap_or("");
        let base = match self.tool {
            "su" => format!("su:{}", if user.is_empty() { "root" } else { user }),
            "ssh" => format!("ssh:{user}@{}", self.host.as_deref().unwrap_or("")),
            "ssh-key" => format!("key:{}", self.key_file.as_deref().unwrap_or("")),
            "git" => format!("git:{}", self.url.as_deref().unwrap_or("")),
            "psql" => format!("psql:{user}"),
            "mysql" => format!("mysql:{}", if user.is_empty() { "default" } else { user }),
            "docker" => format!("docker:{}", self.host.as_deref().unwrap_or("docker.io")),
            "runas" => format!("runas:{user}"),
            "net-use" => format!("net:{}:{user}", self.host.as_deref().unwrap_or("")),
            "powershell" => format!("pscred:{user}"),
            "openssl" => "openssl:pem".into(),
            t if !t.is_empty() => t.to_string(),
            _ => {
                let p: String = self.prompt.to_ascii_lowercase().trim_end_matches([':', '?', ' ']).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
                format!("prompt:{}", p.trim_matches('-'))
            }
        };
        if self.kind == Kind::Username {
            format!("{base}:username")
        } else {
            base
        }
    }

    /// The program in the agent's note ("the 'sudo' prompt"); the prompt itself when unknown.
    pub fn what(&self) -> String {
        if self.tool.is_empty() {
            self.prompt.trim_end_matches([':', ' ']).to_string()
        } else {
            self.tool.to_string()
        }
    }
}

// =====================================================================
// Keychain names
// =====================================================================

/// The host part of a keychain name: the vault host's id, or "local".
pub fn host_part(host_id: Option<&str>) -> String {
    host_id.filter(|h| !h.is_empty()).unwrap_or("local").to_string()
}

/// Where "Remember for this host" keeps a value in the OS keychain: `sudo:{host}:{user}`
/// for sudo, else `cred:{host}:{target}` (target as [`Detected::target_key`] or the
/// agent's own `target`, with `:username` for usernames).
pub fn account(host: &str, tool: &str, user: Option<&str>, target: &str) -> String {
    match (tool, user) {
        ("sudo", Some(u)) if !u.is_empty() => format!("sudo:{host}:{u}"),
        _ => format!("cred:{host}:{target}"),
    }
}

/// The keychain name for a target the agent gave (`ask_secret` / `request_credentials`).
pub fn tool_account(host: &str, target: &str, kind: Kind) -> Option<String> {
    let t = target.trim();
    if t.is_empty() || !kind.rememberable() {
        return None;
    }
    Some(if kind == Kind::Username { format!("cred:{host}:{t}:username") } else { format!("cred:{host}:{t}") })
}

/// A saved value the card offers as a chip ("Use saved password for deploy@web-01").
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub account: String,
    pub label: String,
}

// =====================================================================
// Tool requests
// =====================================================================

/// `ask_secret` arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct AskSpec {
    pub kind: Kind,
    pub label: String,
    pub target: Option<String>,
    pub submit: Submit,
}

/// One field of `request_credentials`.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSpec {
    pub id: String,
    pub kind: Kind,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RequestSpec {
    pub label: String,
    pub target: Option<String>,
    pub fields: Vec<FieldSpec>,
}

fn arg_str(args: &Value, k: &str) -> String {
    args[k].as_str().unwrap_or("").trim().to_string()
}

pub fn parse_ask(args: &Value) -> Result<AskSpec, String> {
    let k = arg_str(args, "kind");
    let kind = if k.is_empty() { Kind::Password } else { Kind::parse(&k).ok_or_else(|| format!("Unknown kind \"{k}\": use password, passphrase, username, otp, token or other."))? };
    let submit_s = arg_str(args, "submit");
    let submit = Submit::parse(&submit_s).ok_or_else(|| format!("Unknown submit \"{submit_s}\": use enter, none or eof."))?;
    let mut label = arg_str(args, "label");
    if label.is_empty() {
        label = format!("{}{} needed", kind.word()[..1].to_uppercase(), &kind.word()[1..]);
    }
    let target = Some(arg_str(args, "target")).filter(|t| !t.is_empty());
    Ok(AskSpec { kind, label: clip(&label, 120), target, submit })
}

pub fn parse_request(args: &Value) -> Result<RequestSpec, String> {
    let list = args["fields"].as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        return Err("Give at least one field, e.g. [{\"id\":\"user\",\"kind\":\"username\",\"label\":\"GitHub username\"},{\"id\":\"pass\",\"kind\":\"password\",\"label\":\"Token\"}].".into());
    }
    if list.len() > 6 {
        return Err("At most 6 fields.".into());
    }
    let mut fields: Vec<FieldSpec> = vec![];
    for (i, f) in list.iter().enumerate() {
        let k = arg_str(f, "kind");
        let kind = if k.is_empty() { Kind::Password } else { Kind::parse(&k).ok_or_else(|| format!("Field {}: unknown kind \"{k}\".", i + 1))? };
        let mut id: String = arg_str(f, "id").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(32).collect();
        if id.is_empty() {
            id = format!("f{}", i + 1);
        }
        if fields.iter().any(|x| x.id == id) {
            return Err(format!("Two fields are called \"{id}\"."));
        }
        let mut label = arg_str(f, "label");
        if label.is_empty() {
            label = kind.word().to_string();
        }
        fields.push(FieldSpec { id, kind, label: clip(&label, 80) });
    }
    let mut label = arg_str(args, "label");
    if label.is_empty() {
        label = "Sign-in details needed".into();
    }
    Ok(RequestSpec { label: clip(&label, 120), target: Some(arg_str(args, "target")).filter(|t| !t.is_empty()), fields })
}

fn clip(s: &str, n: usize) -> String {
    let one = s.lines().next().unwrap_or("").trim();
    if one.chars().count() > n {
        format!("{}…", one.chars().take(n).collect::<String>())
    } else {
        one.to_string()
    }
}

// =====================================================================
// What the agent reads
// =====================================================================

pub fn result_entered(kind: Kind, value: Option<&str>) -> String {
    match value.filter(|_| kind == Kind::Username) {
        Some(v) => json!({"status": "entered", "value": v}).to_string(),
        None => json!({"status": "entered"}).to_string(),
    }
}

pub fn result_declined() -> String {
    json!({"status": "declined", "note": "The person declined to enter it (Ctrl+C was sent to the program). Don't ask for it in chat; choose another way or stop."}).to_string()
}

pub fn result_typed_in_terminal() -> String {
    json!({"status": "typed_in_terminal", "note": "The person chose to answer the prompt in the terminal themselves."}).to_string()
}

pub fn result_no_running() -> String {
    json!({"status": "no_running_command", "error": "Nothing is running to type into. Start the command first (run_command), then call this when it waits for the secret. Never put the secret on the command line."}).to_string()
}

/// Nothing was typed: the terminal isn't at a prompt that hides typing.
pub fn result_no_prompt() -> String {
    json!({"status": "no_password_prompt", "error": "Nothing was typed: the terminal is not waiting at a password prompt, so the value would show on screen. Check the screen (the command may have finished, or it reads the secret in a way that shows typing). Run it so that it asks with its own password prompt, and call this only while that prompt shows."}).to_string()
}

/// Nothing was typed: the prompt on screen was already answered and nothing has
/// printed since, so whatever reads the keyboard now is unknown.
pub fn result_prompt_answered() -> String {
    json!({"status": "prompt_already_answered", "error": "Nothing was typed: the prompt on screen was already answered and nothing has printed since. Whatever reads the keyboard now is unknown (the program may be running something whose output doesn't reach this screen, such as a full-screen program piped into head), so a secret typed there could end up anywhere. Don't type a secret again; find out what is running first."}).to_string()
}

pub fn result_sent() -> String {
    json!({"status": "sent"}).to_string()
}

pub fn result_error(msg: &str) -> String {
    json!({"status": "error", "error": msg}).to_string()
}

pub fn result_collected(handles: &[(String, String)], values: &[(String, String)]) -> String {
    let h: serde_json::Map<String, Value> = handles.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let v: serde_json::Map<String, Value> = values.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    json!({"status": "collected", "handles": h, "values": v, "note": "Pass each handle to send_secret when its prompt appears. Usernames are in values; secrets are never shown to you."}).to_string()
}

/// How a card ended, for notes and tool results.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    Entered,
    Declined,
    TypedInTerminal,
}

/// The note the agent reads about a prompt TermAI answered on its own (detection):
/// "[TermAI: the person entered the password at the 'sudo' prompt]".
pub fn note(kind: Kind, what: &str, how: Ending) -> String {
    let what = clip(what, 60);
    match how {
        Ending::Entered => format!("[TermAI: the person entered the {} at the '{what}' prompt]", kind.word()),
        Ending::Declined => format!("[TermAI: the person declined to enter the {} at the '{what}' prompt; Ctrl+C was sent]", kind.word()),
        Ending::TypedInTerminal => format!("[TermAI: the person answered the '{what}' prompt in the terminal themselves]"),
    }
}

// =====================================================================
// Collected secrets (request_credentials → send_secret)
// =====================================================================

/// How long a collected secret stays usable (seconds).
pub const STORE_TTL: f64 = 15.0 * 60.0;

pub struct Entry {
    pub handle: String,
    pub kind: Kind,
    pub value: Secret,
    pub created: f64,
}

/// A session's secrets collected ahead of their prompts: in memory only, never
/// serialized, zeroed when dropped. Cleared when the agent's run ends, on New chat,
/// when the session closes, and after [`STORE_TTL`].
#[derive(Default)]
pub struct Store {
    entries: Vec<Entry>,
}

impl Store {
    /// Keeps a value and returns its handle (`cred-<random>-<field id>`).
    pub fn put(&mut self, field: &str, kind: Kind, value: Secret, now: f64) -> String {
        let r = uuid::Uuid::new_v4().simple().to_string();
        let handle = format!("cred-{}-{field}", &r[..10]);
        if kind.is_secret() {
            fingerprint(value.expose());
        }
        self.entries.push(Entry { handle: handle.clone(), kind, value, created: now });
        handle
    }
    pub fn get(&self, handle: &str, now: f64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.handle == handle.trim() && now - e.created < STORE_TTL)
    }
    pub fn expire(&mut self, now: f64) {
        self.entries.retain(|e| now - e.created < STORE_TTL);
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// Whether `text` holds one of the stored values.
    pub fn holds_value_in(&self, text: &str) -> bool {
        self.entries.iter().any(|e| e.value.expose().len() >= FP_MIN && text.contains(e.value.expose()))
    }
}

// =====================================================================
// The card
// =====================================================================

/// Who waits for the card's answer.
pub enum Owner {
    /// Nobody: detection found the prompt (the person's own command, or an agent's
    /// command that the agent didn't ask about).
    Person,
    /// The built-in agent's tool call (its chat item).
    Builtin { item: usize },
    /// A coding agent's MCP tool call, blocked until this answers (the result text).
    Acp { reply: std::sync::mpsc::Sender<String> },
}

impl Owner {
    pub fn is_tool(&self) -> bool {
        !matches!(self, Owner::Person)
    }
}

/// Where the typed value goes.
#[derive(Clone)]
pub enum Deliver {
    /// The session's terminal (PTY / SSH channel), like keystrokes.
    Shell,
    /// A coding agent's command running on a hidden channel.
    Job(Arc<crate::acp::Job>),
}

pub struct Field {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub value: Secret,
}

impl Field {
    pub fn new(id: &str, kind: Kind, label: &str) -> Self {
        Field { id: id.to_string(), kind, label: label.to_string(), value: Secret::new() }
    }
}

pub struct Card {
    /// Unique in the session; the timeline keeps the same card (no flicker) while it
    /// moves from a username step to a password step.
    pub id: u64,
    pub title: String,
    /// The prompt line (muted mono under the title); empty until one is known.
    pub prompt: String,
    /// The program asking (see [`Detected::tool`]); for notes.
    pub tool: String,
    pub fields: Vec<Field>,
    /// The field being asked (typing mode).
    pub step: usize,
    /// `request_credentials`: every field at once, nothing typed.
    pub collect: bool,
    pub submit: Submit,
    pub owner: Owner,
    pub deliver: Deliver,
    /// A username was typed; waiting (since then) for the password prompt that follows.
    pub awaiting: Option<f64>,
    pub show: bool,
    pub remember: bool,
    pub remember_as: Option<String>,
    pub saved: Option<Saved>,
    pub error: Option<String>,
    pub anchor: Option<Anchor>,
    /// Put the keyboard in the field next frame.
    pub focus: bool,
    pub created: f64,
    /// Made from a detected prompt (else from a tool call).
    pub detected: Option<Detected>,
    /// `term.last_output` when the prompt was read (detection).
    pub seen_output: f64,
    pub target: Option<String>,
    /// The person typed a username in an earlier step (git's password title names it).
    pub typed_user: Option<String>,
}

impl Card {
    fn base(id: u64, title: String, now: f64) -> Card {
        Card {
            id,
            title,
            prompt: String::new(),
            tool: String::new(),
            fields: vec![],
            step: 0,
            collect: false,
            submit: Submit::Enter,
            owner: Owner::Person,
            deliver: Deliver::Shell,
            awaiting: None,
            show: false,
            remember: false,
            remember_as: None,
            saved: None,
            error: None,
            anchor: None,
            focus: true,
            created: now,
            detected: None,
            seen_output: 0.0,
            target: None,
            typed_user: None,
        }
    }

    /// A card for a prompt detection found.
    pub fn from_detected(id: u64, d: Detected, now: f64, seen_output: f64) -> Card {
        let mut c = Card::base(id, d.title(), now);
        c.prompt = d.prompt.clone();
        c.tool = d.tool.to_string();
        c.fields = vec![Field::new("value", d.kind, d.kind.word())];
        c.seen_output = seen_output;
        c.detected = Some(d);
        c
    }

    /// A card for `ask_secret`.
    pub fn from_ask(id: u64, spec: &AskSpec, now: f64) -> Card {
        let mut c = Card::base(id, spec.label.clone(), now);
        c.fields = vec![Field::new("value", spec.kind, spec.kind.word())];
        c.submit = spec.submit;
        c.target = spec.target.clone();
        c
    }

    /// A card for `request_credentials` (all fields, collected without typing).
    pub fn from_request(id: u64, spec: &RequestSpec, now: f64) -> Card {
        let mut c = Card::base(id, spec.label.clone(), now);
        c.fields = spec.fields.iter().map(|f| Field::new(&f.id, f.kind, &f.label)).collect();
        c.collect = true;
        c.target = spec.target.clone();
        c
    }

    /// The field being asked (typing mode).
    pub fn current(&self) -> Option<&Field> {
        self.fields.get(self.step)
    }
    pub fn current_kind(&self) -> Kind {
        self.current().map(|f| f.kind).unwrap_or(Kind::Password)
    }

    /// The fields that show now: all of them when collecting, else the current one.
    pub fn visible(&self) -> std::ops::Range<usize> {
        if self.collect {
            0..self.fields.len()
        } else {
            self.step.min(self.fields.len())..(self.step + 1).min(self.fields.len())
        }
    }

    /// Whether Submit can go: the visible fields are filled in.
    pub fn ready(&self) -> bool {
        self.awaiting.is_none() && self.visible().all(|i| !self.fields[i].value.is_empty())
    }

    /// Typing mode: takes the current field's value to type (None if it is empty).
    pub fn take_typed(&mut self) -> Option<(Kind, Secret)> {
        if self.collect || self.awaiting.is_some() {
            return None;
        }
        let f = self.fields.get_mut(self.step)?;
        if f.value.is_empty() {
            return None;
        }
        Some((f.kind, f.value.take()))
    }

    /// After a value was typed: true when the card is finished. A username typed at a
    /// detected prompt keeps the card waiting for the password prompt that follows
    /// (git, docker login, Get-Credential), so it stays in place.
    pub fn after_typed(&mut self, kind: Kind, typed_user: Option<String>, now: f64) -> bool {
        if kind == Kind::Username && !self.owner.is_tool() {
            self.awaiting = Some(now);
            self.typed_user = typed_user;
            self.error = None;
            return false;
        }
        true
    }

    /// The next prompt of a username → password flow: the same card asks for it.
    pub fn advance(&mut self, mut d: Detected, now: f64, seen_output: f64) {
        if d.tool == "git" && d.user.is_none() {
            d.user = self.typed_user.clone();
        }
        self.title = d.title();
        self.prompt = d.prompt.clone();
        self.tool = d.tool.to_string();
        self.fields.push(Field::new("value2", d.kind, d.kind.word()));
        self.step = self.fields.len() - 1;
        self.awaiting = None;
        self.error = None;
        self.saved = None;
        self.remember_as = None;
        self.show = false;
        self.focus = true;
        self.seen_output = seen_output;
        self.detected = Some(d);
        let _ = now;
    }

    /// Collecting mode: all values (None while one is empty).
    pub fn take_all(&mut self) -> Option<Vec<(String, Kind, Secret)>> {
        if !self.collect || self.fields.iter().any(|f| f.value.is_empty()) {
            return None;
        }
        Some(self.fields.iter_mut().map(|f| (f.id.clone(), f.kind, f.value.take())).collect())
    }

    /// Clears every buffer (cancel).
    pub fn wipe(&mut self) {
        for f in &mut self.fields {
            f.value.clear();
        }
    }

    /// What the agent's note calls the prompt ("sudo", or the prompt's text).
    pub fn what(&self) -> String {
        match &self.detected {
            Some(d) => d.what(),
            None if !self.tool.is_empty() => self.tool.clone(),
            None => self.title.clone(),
        }
    }

    /// A copy without any secret, for measuring the card's height.
    pub fn shape(&self) -> Card {
        let mut c = Card::base(self.id, self.title.clone(), self.created);
        c.prompt = self.prompt.clone();
        c.tool = self.tool.clone();
        c.fields = self.fields.iter().map(|f| Field::new(&f.id, f.kind, &f.label)).collect();
        c.step = self.step;
        c.collect = self.collect;
        c.awaiting = self.awaiting;
        c.show = self.show;
        c.remember = self.remember;
        c.remember_as = self.remember_as.clone();
        c.saved = self.saved.clone();
        c.error = self.error.clone();
        c.owner = Owner::Person;
        c.focus = false;
        c
    }
}

// =====================================================================
// What the person types in the AI input
// =====================================================================

/// Whether a message typed into the AI input looks like a password rather than a
/// message: one word, 6–128 characters, with a digit, a symbol or mixed case.
pub fn looks_like_secret_input(text: &str) -> bool {
    let t = text.trim();
    let n = t.chars().count();
    if !(6..=128).contains(&n) || t.contains(char::is_whitespace) || t.starts_with('/') || t.starts_with('#') {
        return false;
    }
    let digit = t.chars().any(|c| c.is_ascii_digit());
    let symbol = t.chars().any(|c| !c.is_alphanumeric());
    let upper = t.chars().any(|c| c.is_uppercase());
    let lower = t.chars().any(|c| c.is_lowercase());
    // Plain words and numbers are messages ("continue", "12345" is a choice, not a password).
    let plain_number = t.chars().all(|c| c.is_ascii_digit());
    !plain_number && (digit || symbol || (upper && lower))
}

/// Known token shapes (prefix, shortest whole length).
const TOKEN_PREFIXES: &[(&str, usize)] = &[
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("github_pat_", 40),
    ("glpat-", 20),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("sk-ant-", 24),
    ("sk-proj-", 24),
    ("sk-", 24),
    ("AKIA", 20),
    ("ASIA", 20),
    ("AIza", 30),
    ("npm_", 30),
];
const SECRET_WORDS: &[&str] = &["password", "passwd", "pwd", "passphrase", "token", "secret", "apikey", "api_key", "api-key"];
const SECRET_ENV_VARS: &[&str] = &["pgpassword", "mysql_pwd", "aws_secret_access_key", "github_token", "openai_api_key", "anthropic_api_key"];

/// Matches a PEM private key block starting at `s` (`-----BEGIN ... PRIVATE KEY...-----`).
/// Returns the byte length to redact (through `-----END ...-----` when present, or through
/// the trailing PEM body lines when truncated). Never matches public keys or certificates.
fn match_pem_private_key(s: &str) -> Option<usize> {
    if !s.starts_with("-----BEGIN ") {
        return None;
    }
    let header_end = s[11..].find("-----").map(|k| 11 + k + 5)?;
    if header_end > 80 {
        return None;
    }
    let header = &s[..header_end];
    if header.contains('\n') || header.contains('\r') || !header.contains("PRIVATE KEY") {
        return None;
    }
    // Look for a matching `-----END ... PRIVATE KEY...-----` footer.
    let mut search = header_end;
    while let Some(rel) = s[search..].find("-----END ") {
        let start = search + rel;
        if let Some(end_rel) = s[start + 9..].find("-----") {
            let footer_end = start + 9 + end_rel + 5;
            let footer = &s[start..footer_end];
            if footer.len() <= 80 && !footer.contains('\n') && footer.contains("PRIVATE KEY") {
                return Some(footer_end);
            }
        }
        search = start + 9;
    }
    // Truncated PEM block: consume contiguous armor/base64 lines following the header.
    let mut pos = header_end;
    while pos < s.len() {
        let nl = s[pos..].find('\n').map(|k| pos + k + 1).unwrap_or(s.len());
        let line = s[pos..nl].trim();
        if line.is_empty() {
            pos = nl;
            continue;
        }
        let is_armor_hdr = line.starts_with("Proc-Type:") || line.starts_with("DEK-Info:");
        let is_b64 = line.len() >= 4 && line.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='));
        if is_armor_hdr || is_b64 {
            pos = nl;
        } else {
            break;
        }
    }
    Some(pos)
}

/// Matches a known unambiguous secret token starting at `s` (caller already verified word boundary).
fn match_known_token(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let scan = |pred: fn(u8) -> bool| -> usize { b.iter().take_while(|&&c| pred(c)).count() };
    let is_tok = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
    let is_gh = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let is_slack = |c: u8| c.is_ascii_alphanumeric() || c == b'-';
    let is_aws = |c: u8| c.is_ascii_uppercase() || c.is_ascii_digit();

    match b[0] {
        b'g' => {
            for p in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"] {
                if s.starts_with(p) {
                    let len = scan(is_gh);
                    return (len >= 30).then_some(len);
                }
            }
            if s.starts_with("github_pat_") {
                let len = scan(is_gh);
                return (len >= 40).then_some(len);
            }
            if s.starts_with("glpat-") {
                let len = scan(is_tok);
                return (len >= 20).then_some(len);
            }
            None
        }
        b's' => {
            if s.starts_with("sk-ant-") || s.starts_with("sk-proj-") {
                let len = scan(is_tok);
                return (len >= 24).then_some(len);
            }
            if s.starts_with("sk-") {
                let len = scan(is_tok);
                if len < 24 {
                    return None;
                }
                // Guard against kebab-case identifiers (e.g. `sk-some-long-package-name-here`):
                // require either no hyphens in the tail or at least one digit / uppercase letter.
                let tail = &b[3..len];
                let looks_secret = !tail.contains(&b'-') || tail.iter().any(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
                return looks_secret.then_some(len);
            }
            None
        }
        b'A' => {
            if s.starts_with("AKIA") || s.starts_with("ASIA") {
                let len = scan(is_aws);
                let after = b.get(len).copied();
                let clean_end = after.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == b'_'));
                return (len >= 20 && clean_end).then_some(len);
            }
            if s.starts_with("AIza") {
                let len = scan(is_tok);
                return (len >= 30).then_some(len);
            }
            None
        }
        b'x' => {
            if s.starts_with("xoxb-") || s.starts_with("xoxp-") {
                let len = scan(is_slack);
                return (len >= 20).then_some(len);
            }
            None
        }
        _ => None,
    }
}

/// Strictly redacts unambiguous secret token prefixes (`ghp_`, `gho_`, `ghu_`, `ghs_`,
/// `ghr_`, `glpat-`, `sk-ant-`, `sk-proj-`, `sk-`, `AKIA`, `ASIA`, `xoxb-`, `xoxp-`,
/// `AIza`, and `-----BEGIN ... PRIVATE KEY-----` blocks) with minimum length checks so
/// git SHAs, UUIDs, docker IDs and normal output are never falsely redacted.
pub fn redact_known_tokens(text: &str) -> String {
    let b = text.as_bytes();
    let mut out: Option<String> = None;
    let mut copied = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let hit = match b[i] {
            b'-' if text[i..].starts_with("-----BEGIN ") => match_pem_private_key(&text[i..]),
            b'g' | b's' | b'A' | b'x' => {
                let boundary = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
                if boundary {
                    match_known_token(&text[i..])
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(len) = hit {
            let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
            buf.push_str(&text[copied..i]);
            buf.push_str(REDACTED);
            i += len;
            copied = i;
        } else {
            i += 1;
        }
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&text[copied..]);
            buf
        }
        None => text.to_string(),
    }
}

/// Redacts obvious secrets in a message for the AI: known token shapes, shell secret env
/// assignments (`PGPASSWORD=`, `MYSQL_PWD=`, `AWS_SECRET_ACCESS_KEY=`, `GITHUB_TOKEN=`,
/// `OPENAI_API_KEY=`, `ANTHROPIC_API_KEY=`), `Authorization: Bearer <token>`, values after
/// "password:" / "password=" / "password is", and anything the person entered in a
/// credential card. None when nothing was found.
pub fn redact_typed(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    // Whitespace-separated pieces, keeping the separators.
    let mut pieces: Vec<(bool, &str)> = vec![];
    let mut start = 0;
    let mut in_ws = None;
    for (i, c) in text.char_indices() {
        let ws = c.is_whitespace();
        match in_ws {
            Some(w) if w != ws => {
                pieces.push((w, &text[start..i]));
                start = i;
                in_ws = Some(ws);
            }
            None => in_ws = Some(ws),
            _ => {}
        }
    }
    if start < text.len() {
        pieces.push((in_ws.unwrap_or(false), &text[start..]));
    }
    let words: Vec<usize> = pieces.iter().enumerate().filter(|(_, p)| !p.0).map(|(i, _)| i).collect();
    let mut hide = vec![false; pieces.len()];
    let mut keep_prefix: Vec<Option<usize>> = vec![None; pieces.len()];
    for (k, &i) in words.iter().enumerate() {
        let w = pieces[i].1;
        let lw = w.to_ascii_lowercase();
        let core = w.trim_matches(|c: char| ".,;!?()[]\"'`".contains(c));
        if TOKEN_PREFIXES.iter().any(|(p, n)| core.starts_with(p) && core.len() >= *n) || (core.len() >= 4 && contains_secret(core)) {
            hide[i] = true;
            continue;
        }
        // Shell secret env assignments (PGPASSWORD=..., OPENAI_API_KEY=..., etc.).
        let trimmed_lead = lw.trim_start_matches(['"', '\'']);
        let lead_off = lw.len() - trimmed_lead.len();
        let mut matched_env = false;
        for env in SECRET_ENV_VARS {
            if let Some(rest) = trimmed_lead.strip_prefix(env) {
                if let Some(val) = rest.strip_prefix('=') {
                    if !val.trim_matches(['"', '\'']).is_empty() {
                        keep_prefix[i] = Some(lead_off + env.len() + 1);
                        matched_env = true;
                        break;
                    }
                }
            }
        }
        if matched_env {
            continue;
        }
        // `Authorization: Bearer <token>` (including inside quotes: -H "Authorization: Bearer ...").
        if trimmed_lead == "authorization:" || trimmed_lead == "authorization" {
            let mut j = k + 1;
            if trimmed_lead == "authorization" {
                if let Some(&n) = words.get(j) {
                    if pieces[n].1 == ":" {
                        j += 1;
                    }
                }
            }
            if let Some(&b_idx) = words.get(j) {
                if pieces[b_idx].1.eq_ignore_ascii_case("bearer") {
                    if let Some(&t_idx) = words.get(j + 1) {
                        let tok = pieces[t_idx].1.trim_matches(|c: char| ".,;\"'`".contains(c));
                        if !tok.is_empty() {
                            hide[t_idx] = true;
                        }
                    }
                }
            }
            continue;
        }
        // password=xyz / password:xyz in one word.
        for sw in SECRET_WORDS {
            if let Some(rest) = lw.strip_prefix(sw) {
                if let Some(r) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) {
                    if !r.is_empty() {
                        keep_prefix[i] = Some(sw.len() + 1);
                    }
                }
            }
        }
        // "password: xyz", "password is xyz", "password = xyz"
        let key = lw.trim_end_matches([':', '=']);
        if SECRET_WORDS.contains(&key) {
            let mut j = k + 1;
            if lw.ends_with(':') || lw.ends_with('=') {
                // the value is the next word
            } else if let Some(&n) = words.get(j) {
                let nw = pieces[n].1.to_ascii_lowercase();
                if nw == "is" || nw == ":" || nw == "=" || nw == "was" {
                    j += 1;
                } else {
                    continue;
                }
            }
            if let Some(&n) = words.get(j) {
                let v = pieces[n].1.trim_end_matches(['.', ',', ';', '!']);
                if v.chars().count() >= 3 && !["the", "a", "my", "your", "not", "wrong", "incorrect", "correct", "set", "required", "missing"].contains(&v.to_ascii_lowercase().as_str()) {
                    hide[n] = true;
                }
            }
        }
    }
    for (i, (_, p)) in pieces.iter().enumerate() {
        if hide[i] {
            // Sentence punctuation and closing quotes after it stay ("…ghp_xxx." → "…••••••.").
            let trail: String = p.chars().rev().take_while(|c| ".,\"'".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
            out.push_str(REDACTED);
            out.push_str(&trail);
            changed = true;
        } else if let Some(n) = keep_prefix[i] {
            let trail: String = p[n..].chars().rev().take_while(|c| "\"'".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
            out.push_str(&p[..n]);
            out.push_str(REDACTED);
            out.push_str(&trail);
            changed = true;
        } else {
            out.push_str(p);
        }
    }
    let after = redact_known_tokens(&out);
    if after != out {
        changed = true;
        out = after;
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(line: &str) -> Option<Detected> {
        classify(line, &[], None)
    }
    fn cc(line: &str, cmd: &str) -> Option<Detected> {
        classify(line, &[], Some(cmd))
    }

    #[test]
    fn sudo_and_ssh_prompts() {
        let d = c("[sudo] password for matt: ").unwrap();
        assert_eq!((d.kind, d.tool, d.user.as_deref()), (Kind::Password, "sudo", Some("matt")));
        assert_eq!(d.title(), "sudo needs your password");
        assert!(d.confidence > 0.9);
        let d = c("Password:").unwrap();
        assert_eq!((d.kind, d.tool), (Kind::Password, ""));
        assert_eq!(d.title(), "Password needed");
        let d = c("matt@nexsite's password: ").unwrap();
        assert_eq!((d.tool, d.user.as_deref(), d.host.as_deref()), ("ssh", Some("matt"), Some("nexsite")));
        assert_eq!(d.title(), "Password for matt@nexsite");
        let d = c("(deploy@10.0.1.11) Password:").unwrap();
        assert_eq!((d.tool, d.user.as_deref(), d.host.as_deref()), ("ssh", Some("deploy"), Some("10.0.1.11")));
        let d = cc("Password:", "sudo apt update").unwrap();
        assert_eq!(d.tool, "sudo");
    }

    #[test]
    fn key_passphrases() {
        let d = c("Enter passphrase for key '/home/x/.ssh/id_ed25519': ").unwrap();
        assert_eq!((d.kind, d.tool, d.key_file.as_deref()), (Kind::Passphrase, "ssh-key", Some("/home/x/.ssh/id_ed25519")));
        assert_eq!(d.title(), "Passphrase for id_ed25519");
        assert_eq!(d.target_key(), "key:/home/x/.ssh/id_ed25519");
        let d = c("Enter passphrase for /home/x/.ssh/id_rsa:").unwrap();
        assert_eq!((d.tool, d.key_file.as_deref()), ("ssh-key", Some("/home/x/.ssh/id_rsa")));
        let d = c("Enter PEM pass phrase:").unwrap();
        assert_eq!((d.kind, d.tool), (Kind::Passphrase, "openssl"));
        let d = c("Enter passphrase (empty for no passphrase): ").unwrap();
        assert!(d.new_secret);
    }

    #[test]
    fn git_username_then_password() {
        let d = c("Username for 'https://github.com': ").unwrap();
        assert_eq!((d.kind, d.tool, d.url.as_deref()), (Kind::Username, "git", Some("https://github.com")));
        assert_eq!(d.title(), "GitHub username");
        assert_eq!(d.target_key(), "git:https://github.com:username");
        let d = c("Password for 'https://matt@github.com': ").unwrap();
        assert_eq!((d.kind, d.tool, d.user.as_deref(), d.url.as_deref()), (Kind::Password, "git", Some("matt"), Some("https://github.com")));
        assert_eq!(d.title(), "GitHub token or password");
        let d = c("Password for 'https://gitlab.com':").unwrap();
        assert_eq!(d.title(), "GitLab password");
    }

    #[test]
    fn logins_and_usernames() {
        for l in ["login:", "Login:", "Username:", "User:", "login as: "] {
            assert_eq!(c(l).map(|d| d.kind), Some(Kind::Username), "{l}");
        }
        let d = c("web-01 login:").unwrap();
        assert_eq!((d.kind, d.host.as_deref()), (Kind::Username, Some("web-01")));
    }

    #[test]
    fn databases_and_docker() {
        let d = cc("Enter password:", "mysql -u root -p").unwrap();
        assert_eq!((d.tool, d.user.as_deref()), ("mysql", Some("root")));
        assert_eq!(d.title(), "MySQL password for root");
        let d = cc("Enter password:", "mysql -uadmin -p shop").unwrap();
        assert_eq!(d.user.as_deref(), Some("admin"));
        let d = cc("Password for user postgres:", "psql -h db -U postgres").unwrap();
        assert_eq!((d.tool, d.user.as_deref()), ("psql", Some("postgres")));
        assert_eq!(d.title(), "PostgreSQL password for postgres");
        let d = cc("Username: ", "docker login").unwrap();
        assert_eq!((d.kind, d.tool), (Kind::Username, "docker"));
        assert_eq!(d.title(), "Docker Hub username");
        let d = cc("Password: ", "docker login ghcr.io -u matt").unwrap();
        assert_eq!((d.kind, d.tool, d.host.as_deref(), d.user.as_deref()), (Kind::Password, "docker", Some("ghcr.io"), Some("matt")));
        assert_eq!(d.title(), "ghcr.io password");
    }

    #[test]
    fn su_snmp_otp() {
        let d = cc("Password: ", "su -").unwrap();
        assert_eq!((d.tool, d.user.as_deref()), ("su", Some("root")));
        assert_eq!(d.title(), "su needs the root password");
        let d = cc("Password:", "su postgres").unwrap();
        assert_eq!(d.user.as_deref(), Some("postgres"));
        assert_eq!(c("Enter Auth Password:").unwrap().kind, Kind::Password);
        for l in ["Verification code:", "OTP:", "Enter the code from your authenticator app:", "Enter the code from your authenticator", "2FA code:", "Two-factor authentication code: ", "Enter your 2FA token:"] {
            assert_eq!(c(l).map(|d| d.kind), Some(Kind::Otp), "{l}");
        }
        assert_eq!(c("OTP:").unwrap().title(), "Verification code");
    }

    #[test]
    fn windows_prompts() {
        let recent = vec!["PowerShell credential request".to_string(), "Enter your credentials.".to_string()];
        let d = classify("User: ", &recent, None).unwrap();
        assert_eq!((d.kind, d.tool), (Kind::Username, "powershell"));
        let d = classify("Password for user matt: ", &recent, None).unwrap();
        assert_eq!((d.kind, d.tool, d.user.as_deref()), (Kind::Password, "powershell", Some("matt")));
        let d = c("Enter the password for administrator:").unwrap();
        assert_eq!((d.tool, d.user.as_deref()), ("runas", Some("administrator")));
        let d = c("Enter the password for 'matt' to connect to 'fileserver':").unwrap();
        assert_eq!((d.tool, d.user.as_deref(), d.host.as_deref()), ("net-use", Some("matt"), Some("fileserver")));
        assert_eq!(d.title(), "Password for matt on fileserver");
        // Read-Host -AsSecureString "Enter secret" / "API key"
        assert_eq!(c("Enter secret: ").unwrap().kind, Kind::Other);
        assert_eq!(c("Enter API key: ").unwrap().kind, Kind::Token);
        assert_eq!(c("Access token:").unwrap().kind, Kind::Token);
    }

    #[test]
    fn passwd_asks_for_a_new_one() {
        let d = cc("New password: ", "passwd").unwrap();
        assert!(d.new_secret);
        assert_eq!(d.tool, "passwd");
        let d = c("Retype new UNIX password:").unwrap();
        assert!(d.new_secret);
        assert_eq!(d.title(), "Confirm the new password");
    }

    #[test]
    fn no_false_positives() {
        for l in [
            "deploy@web-01:~$ grep password config",
            "grep password config",
            "password changed",
            "Password changed successfully.",
            "2024-05-01 12:00:01 password changed for bob:",
            "[INFO] password updated:",
            "config.yml:3:  password:",
            "db.password = hunter2",
            "  password: \"{{ vault_pw }}\"",
            "Do you want to continue? [Y/n]",
            "root@db:/# ",
            "PS C:\\Users\\matt>",
            "Reading package lists... Done",
            "The password for the database is stored in /etc/app/secret which is read on start and rotated by cron every night at midnight:",
            "Your password has expired:",
            "Invalid password:",
            "",
            ":",
            "Name:",
            "Continue?",
        ] {
            assert!(c(l).is_none(), "false positive: {l:?} → {:?}", c(l));
        }
        let long = format!("Password for {}:", "x".repeat(130));
        assert!(c(&long).is_none());
    }

    #[test]
    fn keychain_names() {
        let d = c("[sudo] password for deploy:").unwrap();
        assert_eq!(account("h1", d.tool, d.user.as_deref(), &d.target_key()), "sudo:h1:deploy");
        let d = c("Password for 'https://matt@github.com':").unwrap();
        assert_eq!(account("local", d.tool, d.user.as_deref(), &d.target_key()), "cred:local:git:https://github.com");
        let d = c("matt@nexsite's password:").unwrap();
        assert_eq!(account("h2", d.tool, d.user.as_deref(), &d.target_key()), "cred:h2:ssh:matt@nexsite");
        let d = c("Enter Auth Password:").unwrap();
        assert_eq!(d.target_key(), "prompt:enter-auth-password");
        assert_eq!(host_part(None), "local");
        assert_eq!(host_part(Some("abc")), "abc");
        assert_eq!(tool_account("h1", "deploy@nexsite", Kind::Password).as_deref(), Some("cred:h1:deploy@nexsite"));
        assert_eq!(tool_account("h1", "https://github.com", Kind::Username).as_deref(), Some("cred:h1:https://github.com:username"));
        assert_eq!(tool_account("h1", "x", Kind::Otp), None);
        assert_eq!(tool_account("h1", " ", Kind::Password), None);
    }

    #[test]
    fn username_then_password_flow_keeps_one_card() {
        let d = c("Username for 'https://github.com': ").unwrap();
        let mut card = Card::from_detected(7, d, 1.0, 1.0);
        assert_eq!(card.title, "GitHub username");
        assert!(!card.current_kind().masked());
        assert!(card.take_typed().is_none(), "empty field submits nothing");
        card.fields[0].value.buf().push_str("matt");
        let (kind, v) = card.take_typed().unwrap();
        assert_eq!((kind, v.expose()), (Kind::Username, "matt"));
        assert!(card.fields[0].value.is_empty());
        assert!(!card.after_typed(kind, Some("matt".into()), 2.0), "waits for the password prompt");
        assert!(card.awaiting.is_some() && !card.ready());
        let p = c("Password for 'https://github.com': ").unwrap();
        card.advance(p, 2.5, 2.5);
        assert_eq!(card.id, 7);
        assert_eq!(card.step, 1);
        assert_eq!(card.title, "GitHub token or password");
        assert!(card.current_kind().masked() && card.focus && card.awaiting.is_none());
        assert_eq!(card.detected.as_ref().unwrap().user.as_deref(), Some("matt"), "the typed user carries over");
        card.fields[1].value.buf().push_str("s3cret!");
        let (kind, v) = card.take_typed().unwrap();
        assert_eq!(v.typed_bytes(Submit::Enter), b"s3cret!\r");
        assert!(card.after_typed(kind, None, 3.0), "done after the password");
    }

    #[test]
    fn tool_cards_finish_after_one_value_and_collect_all() {
        let spec = parse_ask(&json!({"kind": "username", "label": "GitHub username"})).unwrap();
        let mut card = Card::from_ask(1, &spec, 0.0);
        card.owner = Owner::Builtin { item: 3 };
        card.fields[0].value.buf().push_str("matt");
        let (k, _) = card.take_typed().unwrap();
        assert!(card.after_typed(k, None, 1.0));
        let spec = parse_request(&json!({"label": "GitHub", "fields": [{"id": "user", "kind": "username", "label": "User"}, {"id": "pass", "kind": "token", "label": "Token"}]})).unwrap();
        let mut card = Card::from_request(2, &spec, 0.0);
        assert_eq!(card.visible(), 0..2);
        card.fields[0].value.buf().push_str("matt");
        assert!(card.take_all().is_none() && !card.ready());
        card.fields[1].value.buf().push_str("ghp_xxx");
        assert!(card.ready());
        let all = card.take_all().unwrap();
        assert_eq!(all.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>(), vec![("user", Kind::Username), ("pass", Kind::Token)]);
        assert!(card.fields.iter().all(|f| f.value.is_empty()));
    }

    #[test]
    fn tool_arguments() {
        assert_eq!(parse_ask(&json!({})).unwrap(), AskSpec { kind: Kind::Password, label: "Password needed".into(), target: None, submit: Submit::Enter });
        let a = parse_ask(&json!({"kind": "token", "label": "Docker Hub token", "target": "docker.io", "submit": "eof"})).unwrap();
        assert_eq!((a.kind, a.submit, a.target.as_deref()), (Kind::Token, Submit::Eof, Some("docker.io")));
        assert!(parse_ask(&json!({"kind": "banana"})).is_err());
        assert!(parse_ask(&json!({"submit": "later"})).is_err());
        assert!(parse_request(&json!({"fields": []})).is_err());
        assert!(parse_request(&json!({"fields": [{"id": "a"}, {"id": "a"}]})).is_err());
        assert_eq!(Submit::Eof.suffix(), b"\x04\x04");
        assert_eq!(Submit::None.suffix(), b"");
    }

    #[test]
    fn results_never_carry_secrets_except_usernames() {
        assert_eq!(result_entered(Kind::Password, Some("hunter22")), r#"{"status":"entered"}"#);
        assert!(result_entered(Kind::Username, Some("matt")).contains("\"value\":\"matt\""));
        let r = result_collected(&[("user".into(), "cred-1-user".into()), ("pass".into(), "cred-1-pass".into())], &[("user".into(), "matt".into())]);
        let v: Value = serde_json::from_str(&r).unwrap();
        assert_eq!(v["handles"]["pass"], "cred-1-pass");
        assert_eq!(v["values"]["user"], "matt");
        assert!(v["values"].get("pass").is_none());
        assert_eq!(note(Kind::Password, "sudo", Ending::Entered), "[TermAI: the person entered the password at the 'sudo' prompt]");
        assert!(note(Kind::Password, "sudo", Ending::Declined).contains("declined"));
    }

    #[test]
    fn store_expires_and_clears() {
        let mut s = Store::default();
        let h = s.put("pass", Kind::Password, Secret::from_string("p4ss-word".into()), 10.0);
        assert!(h.starts_with("cred-") && h.ends_with("-pass"));
        let h2 = s.put("pass", Kind::Password, Secret::from_string("other-one".into()), 10.0);
        assert_ne!(h, h2, "handles are not reused");
        assert_eq!(s.get(&h, 11.0).unwrap().value.expose(), "p4ss-word");
        assert!(s.holds_value_in("echo p4ss-word | sudo -S true"));
        assert!(s.get(&h, 10.0 + STORE_TTL + 1.0).is_none());
        s.expire(10.0 + STORE_TTL + 1.0);
        assert!(s.is_empty());
        s.put("x", Kind::Password, Secret::from_string("abcdef".into()), 0.0);
        s.clear();
        assert!(s.is_empty());
    }

    #[test]
    fn secrets_are_wiped_and_never_debug_printed() {
        let mut s = Secret::from_string("hunter22".into());
        assert_eq!(format!("{s:?}"), "Secret(••••)");
        let cap = s.buf().capacity();
        assert!(cap >= SECRET_CAP);
        s.clear();
        assert!(s.expose().is_empty());
        let mut v = b"topsecret".to_vec();
        wipe_bytes(&mut v);
        assert!(v.is_empty());
        // The spare capacity holds zeros only.
        unsafe { v.set_len(v.capacity().min(9)) };
        assert!(v.iter().all(|b| *b == 0));
    }

    #[test]
    fn fingerprints_redact_without_keeping_text() {
        fingerprint("Tr0ub4dor&3");
        assert!(contains_secret("echo Tr0ub4dor&3 | sudo -S ls"));
        assert!(!contains_secret("echo hello"));
        assert_eq!(redact("pw is Tr0ub4dor&3 ok"), format!("pw is {REDACTED} ok"));
        assert_eq!(redact("nothing here"), "nothing here");
        fingerprint("abc"); // too short to fingerprint
        assert!(!contains_secret("abc"));
    }

    #[test]
    fn typed_messages() {
        assert!(looks_like_secret_input("hunter2!"));
        assert!(looks_like_secret_input("Tr0ub4dor&3"));
        assert!(!looks_like_secret_input("continue"));
        assert!(!looks_like_secret_input("why did it fail?"));
        assert!(!looks_like_secret_input("/clear"));
        assert!(!looks_like_secret_input("123456"));
        assert_eq!(redact_typed("my password is hunter22 thanks").as_deref(), Some("my password is •••••• thanks"));
        assert_eq!(redact_typed("password: s3cr3t!").as_deref(), Some("password: ••••••"));
        assert_eq!(redact_typed("use token=abc123def please").as_deref(), Some("use token=•••••• please"));
        assert_eq!(redact_typed("here ghp_0123456789abcdefghijklmnopqrstuv.").as_deref(), Some("here ••••••."));
        assert_eq!(redact_typed("why is the password prompt hanging?"), None);
        assert_eq!(redact_typed("the password is wrong"), None);
        assert_eq!(redact_typed("restart nginx"), None);
        // Shell secret idioms and Bearer auth headers.
        assert_eq!(redact_typed("PGPASSWORD=hunter2 psql -U postgres").as_deref(), Some("PGPASSWORD=•••••• psql -U postgres"));
        assert_eq!(redact_typed("MYSQL_PWD=s3cr3t mysql -u root").as_deref(), Some("MYSQL_PWD=•••••• mysql -u root"));
        assert_eq!(redact_typed("AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY aws s3 ls").as_deref(), Some("AWS_SECRET_ACCESS_KEY=•••••• aws s3 ls"));
        assert_eq!(redact_typed("export GITHUB_TOKEN=mytok12345").as_deref(), Some("export GITHUB_TOKEN=••••••"));
        assert_eq!(redact_typed("OPENAI_API_KEY=customkey99 python app.py").as_deref(), Some("OPENAI_API_KEY=•••••• python app.py"));
        assert_eq!(redact_typed("ANTHROPIC_API_KEY=customkey88 claude").as_deref(), Some("ANTHROPIC_API_KEY=•••••• claude"));
        assert_eq!(
            redact_typed(r#"curl -H "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig" https://api.example.com"#).as_deref(),
            Some(r#"curl -H "Authorization: Bearer ••••••" https://api.example.com"#)
        );
        assert_eq!(redact_typed("Authorization: Bearer abcdef123456").as_deref(), Some("Authorization: Bearer ••••••"));
    }

    #[test]
    fn redact_known_tokens_catches_secrets_without_false_positives() {
        let samples = [
            "ghp_0123456789abcdefghijklmnopqrstuv",
            "gho_0123456789abcdefghijklmnopqrstuv",
            "ghu_0123456789abcdefghijklmnopqrstuv",
            "ghs_0123456789abcdefghijklmnopqrstuv",
            "ghr_0123456789abcdefghijklmnopqrstuv",
            "glpat-abcdef0123456789ABCD",
            "sk-ant-api03-0123456789abcdefghijkl",
            "sk-proj-0123456789abcdefghijklmnop",
            "sk-0123456789abcdefghijklmnopqrstuv",
            "AKIAIOSFODNN7EXAMPLE",
            "ASIAIOSFODNN7EXAMPLE",
            "xoxb-1234567890-1234567890-abcdef",
            "xoxp-1234567890-1234567890-abcdef",
            "AIzaSyDaGmWKa4JsXZ-HjGw7ISLn_3namBGewQe",
        ];
        for tok in samples {
            let line = format!("value={tok} ok");
            assert_eq!(redact_known_tokens(&line), format!("value={REDACTED} ok"), "missed {tok}");
        }
        // PEM private key block is redacted, public key is kept.
        let pem = "key:\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjE=\n-----END OPENSSH PRIVATE KEY-----\ndone";
        assert_eq!(redact_known_tokens(pem), format!("key:\n{REDACTED}\ndone"));
        let pub_pem = "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A\n-----END PUBLIC KEY-----";
        assert_eq!(redact_known_tokens(pub_pem), pub_pem);

        // Git SHAs, docker IDs, UUIDs, kebab-case identifiers and normal text are never falsely redacted.
        for benign in [
            "commit e3b0c44298fc1c149afbf4c8996fb92427ae41e4",
            "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "container a1b2c3d4e5f6 up 2 hours",
            "uuid 550e8400-e29b-41d4-a716-446655440000",
            "package sk-some-long-kebab-case-identifier",
            "region ASIA_PACIFIC_EAST_123456789",
            "short sk-1234 ghp_short AKIA123",
        ] {
            assert_eq!(redact_known_tokens(benign), benign, "false positive on {benign:?}");
        }
    }

    #[test]
    fn fingerprints_handle_many_secrets_and_large_text() {
        for i in 0..32 {
            fingerprint(&format!("Secr3tValueNumber{i:02}!"));
        }
        let mut big = "normal terminal output line 1234567890abcdef\n".repeat(2500);
        big.push_str("leaked Secr3tValueNumber17! here\n");
        let redacted = redact(&big);
        assert!(!redacted.contains("Secr3tValueNumber17!"));
        assert!(redacted.contains(&format!("leaked {REDACTED} here")));
    }
}
