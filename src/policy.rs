//! Settings an organization enforces through group policy (Windows registry,
//! `HKLM` then `HKCU` `Software\Policies\TermAI`; Linux `/etc/termai/policy.json`;
//! macOS `/Library/Managed Preferences/org.TermAI.TermAI.{json,plist}` or
//! `/Library/Application Support/TermAI/policy.json`).

use std::sync::LazyLock;

/// Shown next to every setting a policy locks.
pub const MANAGED_HINT: &str = "Set by your organization.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Policy {
    /// `DisableAI` = 1: no AI requests, no coding agents, no AI mode.
    pub disable_ai: bool,
    /// `AIEndpoint`: the OpenAI-compatible base URL every AI request goes to.
    pub endpoint: Option<String>,
    /// `AIModel`: the only model AI requests use.
    pub model: Option<String>,
    /// `DisableUpdates` = 1: no automatic or manual update checks, downloads or installs.
    pub disable_updates: bool,
}

/// The policy in effect, read once at start-up.
pub fn get() -> &'static Policy {
    static POLICY: LazyLock<Policy> = LazyLock::new(read);
    &POLICY
}

#[cfg(windows)]
fn read() -> Policy {
    use crate::winplat::{policy_dword, policy_string};
    Policy::from_values(
        policy_dword("DisableAI"),
        policy_string("AIEndpoint"),
        policy_string("AIModel"),
        policy_dword("DisableUpdates"),
    )
}

#[cfg(target_os = "linux")]
fn read() -> Policy {
    read_unix_policy_json(std::path::Path::new("/etc/termai/policy.json")).unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn read() -> Policy {
    for p in [
        "/Library/Managed Preferences/org.TermAI.TermAI.json",
        "/Library/Application Support/TermAI/policy.json",
    ] {
        if let Some(pol) = read_unix_policy_json(std::path::Path::new(p)) {
            return pol;
        }
    }
    read_macos_policy_plist(std::path::Path::new("/Library/Managed Preferences/org.TermAI.TermAI.plist")).unwrap_or_default()
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn read() -> Policy {
    Policy::default()
}

/// A Unix policy file or its parent directory is trusted only when owned by root (`uid == 0`)
/// and neither group-writable nor world-writable (`mode & 0o022 == 0`).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn unix_owner_and_mode_trusted(uid: u32, mode: u32) -> bool {
    uid == 0 && (mode & 0o022) == 0
}

/// Returns why a Unix policy file should be rejected, or `None` when it meets trust checks.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn unix_policy_rejection_reason(is_file: bool, uid: u32, mode: u32, len: u64) -> Option<String> {
    if !is_file {
        Some("not a regular file".into())
    } else if !unix_owner_and_mode_trusted(uid, mode) {
        Some(format!(
            "must be owned by root and not group/world writable (uid={uid}, mode={:04o})",
            mode & 0o7777
        ))
    } else if len > 64 * 1024 {
        Some("exceeds 64 KiB size limit".into())
    } else {
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn read_unix_policy_json(path: &std::path::Path) -> Option<Policy> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    if let Some(parent) = path.parent() {
        let pm = std::fs::symlink_metadata(parent).ok()?;
        if !pm.is_dir() || !unix_owner_and_mode_trusted(pm.uid(), pm.mode()) {
            if std::fs::symlink_metadata(path).is_ok() {
                eprintln!(
                    "termai: ignoring policy file {}: parent directory {} must be owned by root and not group/world writable (uid={}, mode={:04o})",
                    path.display(),
                    parent.display(),
                    pm.uid(),
                    pm.mode() & 0o7777
                );
            }
            return None;
        }
    }
    let f = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            eprintln!("termai: ignoring policy file {}: {e}", path.display());
            return None;
        }
    };
    let m = match f.metadata() {
        Ok(m) => m,
        Err(e) => {
            eprintln!("termai: ignoring policy file {}: {e}", path.display());
            return None;
        }
    };
    if let Some(reason) = unix_policy_rejection_reason(m.is_file(), m.uid(), m.mode(), m.len()) {
        eprintln!("termai: ignoring policy file {}: {reason}", path.display());
        return None;
    }
    let mut raw = String::new();
    if let Err(e) = f.take(64 * 1024).read_to_string(&mut raw) {
        eprintln!("termai: ignoring policy file {}: {e}", path.display());
        return None;
    }
    let pol = Policy::from_json(&raw);
    if pol.is_none() {
        eprintln!("termai: ignoring policy file {}: invalid JSON", path.display());
    }
    pol
}

#[cfg(target_os = "macos")]
fn read_macos_policy_plist(path: &std::path::Path) -> Option<Policy> {
    use std::os::unix::fs::MetadataExt;

    if let Some(parent) = path.parent() {
        let pm = std::fs::symlink_metadata(parent).ok()?;
        if !pm.is_dir() || !unix_owner_and_mode_trusted(pm.uid(), pm.mode()) {
            if std::fs::symlink_metadata(path).is_ok() {
                eprintln!(
                    "termai: ignoring policy file {}: parent directory {} must be owned by root and not group/world writable (uid={}, mode={:04o})",
                    path.display(),
                    parent.display(),
                    pm.uid(),
                    pm.mode() & 0o7777
                );
            }
            return None;
        }
    }
    let m = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            eprintln!("termai: ignoring policy file {}: {e}", path.display());
            return None;
        }
    };
    if let Some(reason) = unix_policy_rejection_reason(m.is_file(), m.uid(), m.mode(), m.len()) {
        eprintln!("termai: ignoring policy file {}: {reason}", path.display());
        return None;
    }
    let out = match std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            eprintln!("termai: ignoring policy file {}: couldn't run plutil ({e})", path.display());
            return None;
        }
    };
    if !out.status.success() {
        eprintln!("termai: ignoring policy file {}: plutil failed ({})", path.display(), out.status);
        return None;
    }
    let raw = match String::from_utf8(out.stdout) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("termai: ignoring policy file {}: non-UTF-8 plist output ({e})", path.display());
            return None;
        }
    };
    let pol = Policy::from_json(&raw);
    if pol.is_none() {
        eprintln!("termai: ignoring policy file {}: invalid policy plist", path.display());
    }
    pol
}

#[cfg_attr(windows, allow(dead_code))]
fn json_flag(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<u32> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(b) = v.as_bool() {
                return Some(u32::from(b));
            }
            if let Some(n) = v.as_u64() {
                return Some(u32::from(n != 0));
            }
        }
    }
    None
}

#[cfg_attr(windows, allow(dead_code))]
fn json_string(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
            return Some(s.to_string());
        }
    }
    None
}

impl Policy {
    /// Builds the policy from raw values; blank strings and endpoints that aren't
    /// http(s) URLs are ignored.
    pub fn from_values(
        disable_ai: Option<u32>,
        endpoint: Option<String>,
        model: Option<String>,
        disable_updates: Option<u32>,
    ) -> Self {
        let endpoint = endpoint
            .map(|e| e.trim().trim_end_matches('/').to_string())
            .filter(|e| e.starts_with("https://") || e.starts_with("http://"));
        let model = model.map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
        Self {
            disable_ai: disable_ai.is_some_and(|v| v != 0),
            endpoint,
            model,
            disable_updates: disable_updates.is_some_and(|v| v != 0),
        }
    }

    /// Parses a JSON policy file (supporting both Windows registry key names such as
    /// `DisableAI`/`DisableUpdates`/`AIEndpoint`/`AIModel` and snake_case equivalents).
    #[cfg_attr(windows, allow(dead_code))]
    pub fn from_json(raw: &str) -> Option<Self> {
        let val: serde_json::Value = serde_json::from_str(raw).ok()?;
        let obj = val.as_object()?;
        Some(Self::from_values(
            json_flag(obj, &["DisableAI", "disable_ai"]),
            json_string(obj, &["AIEndpoint", "ai_endpoint", "endpoint"]),
            json_string(obj, &["AIModel", "ai_model", "model"]),
            json_flag(obj, &["DisableUpdates", "disable_updates"]),
        ))
    }

    /// Puts the locked endpoint and model into the AI settings. Only ever applied to a
    /// copy (`effective`): the person's saved settings stay theirs.
    pub fn apply(&self, ai: &mut crate::vault::AiSettings) {
        if let Some(e) = &self.endpoint {
            ai.openai_base_url = e.clone();
        }
        if let Some(m) = &self.model {
            ai.openai_model = m.clone();
            ai.enabled_models = vec![m.clone()];
        }
        if self.agents_locked() {
            ai.agent_engine = "builtin".into();
            ai.acp_agents.clear();
        }
    }

    /// A copy of the AI settings as the policy enforces them, for requests and display.
    pub fn effective(&self, ai: &crate::vault::AiSettings) -> crate::vault::AiSettings {
        let mut s = ai.clone();
        self.apply(&mut s);
        s
    }

    /// The base URL AI requests go to.
    pub fn base_url<'a>(&'a self, ai: &'a crate::vault::AiSettings) -> &'a str {
        self.endpoint.as_deref().unwrap_or_else(|| ai.base_url())
    }

    /// Coding agents talk to their own providers, so a locked endpoint or model rules them out.
    pub fn agents_locked(&self) -> bool {
        self.endpoint.is_some() || self.model.is_some()
    }

    /// The Agent-mode engine in effect: TermAI's own while coding agents are locked out.
    pub fn engine<'a>(&self, engine: &'a str) -> &'a str {
        if self.agents_locked() {
            "builtin"
        } else {
            engine
        }
    }

    /// Why a coding agent can't be started.
    pub fn agents_blocked(&self) -> Option<String> {
        self.ai_blocked().or_else(|| self.agents_locked().then(|| format!("Coding agents are turned off. {MANAGED_HINT}")))
    }

    /// Why an AI request can't be made, when AI is turned off.
    pub fn ai_blocked(&self) -> Option<String> {
        self.disable_ai.then(|| format!("AI is turned off. {MANAGED_HINT}"))
    }

    /// Why updates can't run, when updates are turned off by policy.
    pub fn updates_blocked(&self) -> Option<String> {
        self.disable_updates.then(|| format!("Updates are turned off. {MANAGED_HINT}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{unix_owner_and_mode_trusted, unix_policy_rejection_reason, Policy};

    #[test]
    fn values_are_cleaned_and_applied() {
        let p = Policy::from_values(Some(1), Some(" https://ai.corp.example/v1/ ".into()), Some("  ".into()), Some(1));
        assert_eq!(p, Policy { disable_ai: true, endpoint: Some("https://ai.corp.example/v1".into()), model: None, disable_updates: true });
        assert!(p.updates_blocked().is_some());
        assert_eq!(Policy::from_values(Some(0), Some("file:///etc/passwd".into()), None, Some(0)), Policy::default());
        assert!(Policy::default().updates_blocked().is_none());
        let mut saved = crate::vault::AiSettings::default();
        saved.agent_engine = "claude-code".into();
        let p = Policy::from_values(None, Some("http://llm:8080/v1".into()), Some("corp-model".into()), None);
        let ai = p.effective(&saved);
        assert_eq!((ai.base_url(), ai.openai_model.as_str()), ("http://llm:8080/v1", "corp-model"));
        assert_eq!(ai.enabled_models, ["corp-model"]);
        assert_eq!(ai.agent_engine, "builtin");
        assert!(ai.acp_agents.is_empty());
        // The saved settings are untouched.
        assert_eq!(saved, {
            let mut d = crate::vault::AiSettings::default();
            d.agent_engine = "claude-code".into();
            d
        });
        assert!(p.agents_blocked().is_some());
        assert_eq!(p.engine("codex"), "builtin");
        assert!(Policy::default().agents_blocked().is_none());
        assert_eq!(Policy::default().engine("codex"), "codex");
    }

    #[test]
    fn json_policy_parses_pascal_and_snake_case() {
        let p = Policy::from_json(r#"{"DisableAI":true,"DisableUpdates":1,"AIEndpoint":"https://llm.corp/v1/","AIModel":"corp-70b"}"#).unwrap();
        assert_eq!(
            p,
            Policy {
                disable_ai: true,
                endpoint: Some("https://llm.corp/v1".into()),
                model: Some("corp-70b".into()),
                disable_updates: true,
            }
        );
        let p2 = Policy::from_json(r#"{"disable_ai":false,"disable_updates":true,"endpoint":"http://10.0.0.5:8080/v1","model":"local"}"#).unwrap();
        assert_eq!(
            p2,
            Policy {
                disable_ai: false,
                endpoint: Some("http://10.0.0.5:8080/v1".into()),
                model: Some("local".into()),
                disable_updates: true,
            }
        );
        assert!(Policy::from_json("not json").is_none());
        assert!(Policy::from_json("[1,2,3]").is_none());
    }

    #[test]
    fn unix_policy_trust_requires_root_and_no_group_or_world_write() {
        assert!(unix_owner_and_mode_trusted(0, 0o100644));
        assert!(unix_owner_and_mode_trusted(0, 0o100600));
        assert!(unix_owner_and_mode_trusted(0, 0o040755));
        assert!(!unix_owner_and_mode_trusted(1000, 0o100644));
        assert!(!unix_owner_and_mode_trusted(0, 0o100664));
        assert!(!unix_owner_and_mode_trusted(0, 0o100646));
        assert!(!unix_owner_and_mode_trusted(0, 0o040777));

        assert_eq!(unix_policy_rejection_reason(true, 0, 0o100644, 128), None);
        assert!(unix_policy_rejection_reason(false, 0, 0o100644, 128).unwrap().contains("not a regular file"));
        assert!(unix_policy_rejection_reason(true, 1000, 0o100644, 128).unwrap().contains("uid=1000"));
        assert!(unix_policy_rejection_reason(true, 0, 0o100664, 128).unwrap().contains("mode=0664"));
        assert!(unix_policy_rejection_reason(true, 0, 0o100644, 64 * 1024 + 1).unwrap().contains("64 KiB"));
    }
}
