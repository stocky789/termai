//! Settings an organization enforces through group policy (Windows registry,
//! `HKLM` then `HKCU` `Software\Policies\TermAI`); nothing is enforced elsewhere.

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
}

/// The policy in effect, read once at start-up.
pub fn get() -> &'static Policy {
    static POLICY: LazyLock<Policy> = LazyLock::new(read);
    &POLICY
}

#[cfg(windows)]
fn read() -> Policy {
    use crate::winplat::{policy_dword, policy_string};
    Policy::from_values(policy_dword("DisableAI"), policy_string("AIEndpoint"), policy_string("AIModel"))
}

#[cfg(not(windows))]
fn read() -> Policy {
    Policy::default()
}

impl Policy {
    /// Builds the policy from raw values; blank strings and endpoints that aren't
    /// http(s) URLs are ignored.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn from_values(disable_ai: Option<u32>, endpoint: Option<String>, model: Option<String>) -> Self {
        let endpoint = endpoint
            .map(|e| e.trim().trim_end_matches('/').to_string())
            .filter(|e| e.starts_with("https://") || e.starts_with("http://"));
        let model = model.map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
        Self { disable_ai: disable_ai.is_some_and(|v| v != 0), endpoint, model }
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
}

#[cfg(test)]
mod tests {
    use super::Policy;

    #[test]
    fn values_are_cleaned_and_applied() {
        let p = Policy::from_values(Some(1), Some(" https://ai.corp.example/v1/ ".into()), Some("  ".into()));
        assert_eq!(p, Policy { disable_ai: true, endpoint: Some("https://ai.corp.example/v1".into()), model: None });
        assert_eq!(Policy::from_values(Some(0), Some("file:///etc/passwd".into()), None), Policy::default());
        let mut saved = crate::vault::AiSettings::default();
        saved.agent_engine = "claude-code".into();
        let p = Policy::from_values(None, Some("http://llm:8080/v1".into()), Some("corp-model".into()));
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
}
