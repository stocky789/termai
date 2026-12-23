//! Finds how to start the built-in coding agents (Claude Code, Codex, Antigravity) on this
//! machine, so the person never has to type a command line.
//!
//! A built-in agent whose command is left empty is "automatic". It prefers a globally
//! installed ACP adapter (`claude-agent-acp`, `codex-acp`, `agy`) and otherwise uses
//! `npx -y <package>` when Node.js is present. A command the person typed is used as is.
//!
//! Programs are looked up on PATH and also in the usual install folders (npm global,
//! Volta, nvm, Homebrew, ~/.local/bin, …). An app started from the Dock or Start menu
//! often has a shorter PATH than a terminal, and Node.js installed after TermAI started
//! isn't on its PATH at all.

use std::path::{Path, PathBuf};

use crate::vault::AcpAgent;

/// A built-in agent and the ways it can be started.
pub struct Known {
    pub id: &'static str,
    /// The globally installed adapter program (`npm i -g <package>` puts it on PATH).
    pub bin: &'static str,
    /// The npm package that provides `bin`, run with `npx -y` when it isn't installed.
    /// Empty: it comes with an installer of its own.
    pub package: &'static str,
    /// Arguments that make the program speak ACP.
    pub args: &'static [&'static str],
}

pub const KNOWN: &[Known] = &[
    Known { id: "claude-code", bin: "claude-agent-acp", package: "@agentclientprotocol/claude-agent-acp", args: &[] },
    Known { id: "codex", bin: "codex-acp", package: "@agentclientprotocol/codex-acp", args: &[] },
    Known { id: "antigravity", bin: "agy", package: "", args: &["acp"] },
];

pub fn known(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.id == id)
}

/// The npx command line a built-in agent used to be saved with (any of these counts as
/// "automatic" when an older vault is loaded).
pub fn is_stock_command(id: &str, command: &str) -> bool {
    let c = command.split_whitespace().collect::<Vec<_>>().join(" ");
    match id {
        "claude-code" => matches!(
            c.as_str(),
            "npx -y @agentclientprotocol/claude-agent-acp" | "npx -y @zed-industries/claude-code-acp" | "npx @agentclientprotocol/claude-agent-acp" | "npx @zed-industries/claude-code-acp"
        ),
        "codex" => matches!(c.as_str(), "npx -y @agentclientprotocol/codex-acp" | "npx -y @zed-industries/codex-acp" | "npx @agentclientprotocol/codex-acp" | "npx @zed-industries/codex-acp"),
        // (Google's agent before Antigravity; `Vault::migrate` moves it over.)
        "gemini" => matches!(c.as_str(), "" | "npx -y @google/gemini-cli --experimental-acp" | "npx @google/gemini-cli --experimental-acp" | "gemini --experimental-acp"),
        _ => false,
    }
}

/// A program and arguments ready to start, with folders to put in front of the child's PATH
/// (so an npm `.cmd` shim, or npx itself, can find `node`).
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub path_prepend: Vec<PathBuf>,
}

/// How a built-in agent will start, for Settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// The adapter is installed: starts straight away.
    Installed(PathBuf),
    /// Node.js is here, so npx downloads the adapter on first use (then caches it).
    ViaNpx,
    /// No adapter and no Node.js.
    NeedsNode,
    /// The person typed a command: whether its program was found.
    Custom { found: bool, program: String },
}

/// How this agent would start right now.
pub fn status(agent: &AcpAgent) -> Status {
    let cmd = agent.command.trim();
    if cmd.is_empty() {
        if let Some(k) = known(&agent.id) {
            if let Some(p) = find(k.bin) {
                return Status::Installed(p);
            }
            if k.package.is_empty() {
                return Status::Custom { found: false, program: k.bin.into() };
            }
            return if find("npx").is_some() { Status::ViaNpx } else { Status::NeedsNode };
        }
    }
    let program = crate::acp::split_command(cmd).into_iter().next().unwrap_or_default();
    Status::Custom { found: !program.is_empty() && find(&program).is_some(), program }
}

/// `status`, remembered for a few seconds per agent and command (Settings draws every
/// frame; this notices Node.js or an adapter installed while TermAI is open).
pub fn status_cached(agent: &AcpAgent) -> Status {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<HashMap<(String, String), (Instant, Status)>>> = Mutex::new(None);
    let key = (agent.id.clone(), agent.command.trim().to_string());
    let mut g = CACHE.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if let Some((at, s)) = map.get(&key) {
        if at.elapsed() < Duration::from_secs(5) {
            return s.clone();
        }
    }
    let s = status(agent);
    map.insert(key, (Instant::now(), s.clone()));
    s
}

/// Works out the program to start for this agent, or a message saying what to install.
pub fn resolve(agent: &AcpAgent) -> Result<Launch, String> {
    let cmd = agent.command.trim();
    let name = if agent.name.is_empty() { "The agent" } else { agent.name.as_str() };
    let node_dirs = || find("node").and_then(|n| n.parent().map(Path::to_path_buf)).into_iter().collect::<Vec<_>>();
    if cmd.is_empty() {
        let Some(k) = known(&agent.id) else { return Err("Set the agent's command in Settings → Agents.".into()) };
        if let Some(p) = find(k.bin) {
            let mut pre: Vec<PathBuf> = p.parent().map(Path::to_path_buf).into_iter().collect();
            pre.extend(node_dirs());
            return Ok(Launch { program: p, args: k.args.iter().map(|s| s.to_string()).collect(), path_prepend: pre });
        }
        if k.package.is_empty() {
            return Err(format!("{name} isn't installed on this computer. Install it, then try again."));
        }
        let Some(npx) = find("npx") else {
            return Err(format!("{name} needs Node.js. Install it from nodejs.org (the LTS version), then try again. TermAI finds it without a restart."));
        };
        let mut args = vec!["-y".to_string(), k.package.to_string()];
        args.extend(k.args.iter().map(|s| s.to_string()));
        let mut pre: Vec<PathBuf> = npx.parent().map(Path::to_path_buf).into_iter().collect();
        pre.extend(node_dirs());
        return Ok(Launch { program: npx, args, path_prepend: pre });
    }
    let words = crate::acp::split_command(cmd);
    let Some(program) = words.first() else { return Err("Set the agent's command in Settings → Agents.".into()) };
    let resolved = find(program).ok_or_else(|| {
        if matches!(program.as_str(), "npx" | "node" | "npm") {
            format!("Couldn't find \"{program}\". Install Node.js from nodejs.org, or clear the command in Settings → Agents to let TermAI find the agent.")
        } else {
            format!("Couldn't find \"{program}\". Install it, or change the command in Settings → Agents.")
        }
    })?;
    let mut pre: Vec<PathBuf> = resolved.parent().map(Path::to_path_buf).into_iter().collect();
    pre.extend(node_dirs());
    Ok(Launch { program: resolved, args: words[1..].to_vec(), path_prepend: pre })
}

/// The Claude Code installed on this PC, when it is at least as new as the copy that the
/// ACP adapter brings along. The adapter's copy only changes with adapter releases, so it
/// can miss models the installed one already has. An older install, or an adapter whose
/// copy can't be found (npx hasn't downloaded it yet), leaves the adapter to its own.
pub fn installed_claude(launch: &Launch) -> Option<PathBuf> {
    let bundled = bundled_claude_version(&adapter_module_dirs(launch))?;
    let claude = find("claude")?;
    (claude_version(&claude)? >= bundled).then_some(claude)
}

/// The agent Antigravity runs as in an SSH session (antigravity_remote_args).
const SERVER_AGENT: &str = "termai-server";

/// Its definition: no tools of its own but the web ones, so nothing runs on this PC.
/// Tools of MCP servers (TermAI's) are not affected by the list.
const SERVER_AGENT_FILE: &str = "---
name: termai-server
description: Works on a server through TermAI.
tools: [search_web, read_url_content]
excludeDefaultComponents: true
subagent: false
---
You are a careful engineer who works on the person's server through the tools of the MCP server \"termai\".
";

/// Antigravity's own shell and file tools always act on this PC, and it can only be told to
/// go without them by a definition file: the arguments that select it. An error when it
/// can't be written, as Antigravity silently keeps every tool when it finds no such agent.
pub fn antigravity_remote_args(dir: &Path) -> Result<Vec<String>, String> {
    let file = dir.join(".agents").join("agents").join(format!("{SERVER_AGENT}.md"));
    if std::fs::read_to_string(&file).ok().as_deref() != Some(SERVER_AGENT_FILE) {
        let parent = file.parent().unwrap_or(dir);
        write_server_agent_file(parent, &file)
            .map_err(|e| format!("Couldn't set up Antigravity for the server ({}: {e}).", file.display()))?;
    }
    Ok(vec!["--agent".into(), SERVER_AGENT.into(), "--add-dir".into(), dir.to_string_lossy().into_owned()])
}

/// Writes [`SERVER_AGENT_FILE`] to `file` atomically via a unique temp file in `parent`,
/// tolerating concurrent tabs writing the same file and Windows rename replacement races.
fn write_server_agent_file(parent: &Path, file: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{SERVER_AGENT}.{}.{}.tmp", std::process::id(), uuid::Uuid::new_v4().simple()));
    if let Err(e) = std::fs::write(&tmp, SERVER_AGENT_FILE) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, file) {
        if std::fs::read_to_string(file).ok().as_deref() == Some(SERVER_AGENT_FILE) {
            let _ = std::fs::remove_file(&tmp);
            return Ok(());
        }
        #[cfg(windows)]
        {
            let _ = std::fs::remove_file(file);
            if std::fs::rename(&tmp, file).is_ok()
                || std::fs::read_to_string(file).ok().as_deref() == Some(SERVER_AGENT_FILE)
            {
                let _ = std::fs::remove_file(&tmp);
                return Ok(());
            }
        }
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Where TermAI keeps that definition.
pub fn antigravity_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "TermAI", "TermAI").map(|d| d.data_local_dir().join("antigravity"))
}

type Version = (u64, u64, u64);

/// The `node_modules` folders the Claude adapter may run from: npm's global one, next to
/// the installed adapter, and those in npx's cache.
fn adapter_module_dirs(launch: &Launch) -> Vec<PathBuf> {
    let mut dirs = vec![];
    if launch.program.file_stem().is_some_and(|s| s == "claude-agent-acp") {
        if let Some(bin) = launch.program.parent() {
            dirs.push(bin.join("node_modules"));
            dirs.push(bin.join("../lib/node_modules"));
        }
        return dirs;
    }
    let cache = std::env::var_os("npm_config_cache").map(PathBuf::from).or_else(|| {
        if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("npm-cache"))
        } else {
            directories::UserDirs::new().map(|u| u.home_dir().join(".npm"))
        }
    });
    if let Some(rd) = cache.and_then(|c| std::fs::read_dir(c.join("_npx")).ok()) {
        dirs.extend(rd.flatten().map(|e| e.path().join("node_modules")));
    }
    dirs
}

/// The newest Claude Code that an adapter in these `node_modules` folders brings along.
fn bundled_claude_version(modules: &[PathBuf]) -> Option<Version> {
    const SDK: &str = "@anthropic-ai/claude-agent-sdk/package.json";
    modules
        .iter()
        .map(|m| (m, m.join("@agentclientprotocol/claude-agent-acp")))
        .filter(|(_, adapter)| adapter.is_dir())
        .flat_map(|(m, adapter)| [adapter.join("node_modules").join(SDK), m.join(SDK)])
        .filter_map(|p| {
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
            crate::update::parse_version(v["claudeCodeVersion"].as_str()?)
        })
        .max()
}

/// What `claude --version` says ("2.1.354 (Claude Code)"), remembered until the file changes.
fn claude_version(claude: &Path) -> Option<Version> {
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::time::{Duration, Instant, SystemTime};
    static LAST: Mutex<Option<(PathBuf, SystemTime, Version)>> = Mutex::new(None);
    let changed = std::fs::metadata(claude).and_then(|m| m.modified()).ok()?;
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, t, v)) = last.as_ref() {
        if p == claude && *t == changed {
            return Some(*v);
        }
    }
    let mut cmd = Command::new(claude);
    cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = cmd.spawn().ok()?;
    let started = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if started.elapsed() > Duration::from_secs(3) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().ok()?;
    let v = crate::update::parse_version(String::from_utf8_lossy(&out.stdout).split_whitespace().next()?)?;
    *last = Some((claude.to_path_buf(), changed, v));
    Some(v)
}

/// Finds a program on PATH, then in the usual install folders.
pub fn find(name: &str) -> Option<PathBuf> {
    crate::session::find_program(name).or_else(|| crate::session::find_in_dirs(name, &extra_dirs()))
}

/// Install folders that are often missing from a GUI app's PATH.
pub fn extra_dirs() -> Vec<PathBuf> {
    let mut d: Vec<PathBuf> = vec![];
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let home = directories::UserDirs::new().map(|u| u.home_dir().to_path_buf());
    if cfg!(windows) {
        if let Some(a) = env("APPDATA") {
            d.push(a.join("npm"));
        }
        for pf in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(p) = env(pf) {
                d.push(p.join("nodejs"));
            }
        }
        if let Some(l) = env("LOCALAPPDATA") {
            d.push(l.join("Volta").join("bin"));
            d.push(l.join("Microsoft").join("WinGet").join("Links"));
            d.push(l.join("pnpm"));
            d.push(l.join("Programs").join("nodejs"));
            d.push(l.join("agy").join("bin"));
        }
        // nvm-windows links the active Node version here.
        if let Some(s) = env("NVM_SYMLINK") {
            d.push(s);
        }
        if let Some(h) = &home {
            d.push(h.join(".local").join("bin"));
            d.push(h.join("scoop").join("shims"));
            d.push(h.join(".bun").join("bin"));
            d.push(h.join(".volta").join("bin"));
        }
    } else {
        if let Some(h) = &home {
            for sub in [
                ".local/bin",
                ".npm-global/bin",
                ".volta/bin",
                ".bun/bin",
                ".yarn/bin",
                "bin",
                ".local/share/pnpm",
                "Library/pnpm",
                ".linuxbrew/bin",
                ".asdf/shims",
                ".local/share/mise/shims",
            ] {
                d.push(h.join(sub));
            }
            // nvm and fnm: the newest installed Node version.
            d.extend(newest_child(&h.join(".nvm/versions/node")).map(|p| p.join("bin")));
            d.extend(newest_child(&h.join(".local/share/fnm/node-versions")).map(|p| p.join("installation/bin")));
            d.extend(newest_child(&h.join("Library/Application Support/fnm/node-versions")).map(|p| p.join("installation/bin")));
            d.extend(newest_child(&h.join(".fnm/node-versions")).map(|p| p.join("installation/bin")));
        }
        // nvm installed somewhere other than ~/.nvm.
        if let Some(n) = env("NVM_DIR").filter(|n| !n.as_os_str().is_empty()) {
            if home.as_ref().map(|h| h.join(".nvm")) != Some(n.clone()) {
                d.extend(newest_child(&n.join("versions/node")).map(|p| p.join("bin")));
            }
        }
        for p in ["/opt/homebrew/bin", "/snap/bin", "/home/linuxbrew/.linuxbrew/bin", "/usr/local/bin", "/usr/bin"] {
            d.push(PathBuf::from(p));
        }
    }
    d
}

/// The subfolder with the highest version-like name (v18.2.0 < v20.11.1).
fn newest_child(dir: &Path) -> Option<PathBuf> {
    let key = |p: &PathBuf| -> Vec<u64> {
        p.file_name().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect()
    };
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).max_by_key(key)
}

/// Builds the child's PATH: `pre` first, then the current PATH, then the install folders.
pub fn child_path(pre: &[PathBuf]) -> Option<std::ffi::OsString> {
    let mut all: Vec<PathBuf> = pre.to_vec();
    if let Some(p) = std::env::var_os("PATH") {
        all.extend(std::env::split_paths(&p));
    }
    all.extend(extra_dirs());
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.to_string_lossy().to_ascii_lowercase()));
    std::env::join_paths(all).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            Self(std::env::temp_dir().join(format!("{prefix}-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple())))
        }
    }

    impl std::ops::Deref for TempDir {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn stock_commands_are_automatic() {
        assert!(is_stock_command("claude-code", "npx -y @agentclientprotocol/claude-agent-acp"));
        assert!(is_stock_command("claude-code", "  npx  -y @zed-industries/claude-code-acp "));
        assert!(is_stock_command("codex", "npx -y @zed-industries/codex-acp"));
        assert!(is_stock_command("gemini", "npx -y @google/gemini-cli --experimental-acp"));
        assert!(!is_stock_command("claude-code", "C:/tools/claude-agent-acp.cmd"));
        assert!(!is_stock_command("my-agent", "npx -y @agentclientprotocol/claude-agent-acp"));
    }

    #[test]
    fn antigravity_has_no_local_tools_on_a_server() {
        let tmp = TempDir::new("termai-agy");
        let args = antigravity_remote_args(&tmp).unwrap();
        assert_eq!(args, vec!["--agent", "termai-server", "--add-dir", tmp.to_string_lossy().as_ref()]);
        let file = tmp.join(".agents/agents/termai-server.md");
        // Put back when something changed it.
        std::fs::write(&file, "tools: [run_command]").unwrap();
        antigravity_remote_args(&tmp).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("excludeDefaultComponents: true") && !text.contains("run_command"));
        let leftovers: Vec<_> = std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover tmp files: {leftovers:?}");
        // It must not start without the file.
        let blocked = tmp.join("file");
        std::fs::write(&blocked, "x").unwrap();
        assert!(antigravity_remote_args(&blocked).is_err());
    }

    #[test]
    fn antigravity_remote_args_concurrent_writes_leave_no_temp_files() {
        let tmp = TempDir::new("termai-agy-conc");
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let root = tmp.to_path_buf();
                std::thread::spawn(move || {
                    for _ in 0..5 {
                        let args = antigravity_remote_args(&root).expect("atomic write ok");
                        assert_eq!(args, vec!["--agent", "termai-server", "--add-dir", root.to_string_lossy().as_ref()]);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let file = tmp.join(".agents/agents/termai-server.md");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SERVER_AGENT_FILE);
        let leftovers: Vec<_> = std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover tmp files: {leftovers:?}");
    }

    #[test]
    fn custom_command_without_program_says_so() {
        let a = AcpAgent { id: "x".into(), name: "X".into(), command: "definitely-not-a-real-program-xyz --acp".into(), note: String::new() };
        let e = resolve(&a).unwrap_err();
        assert!(e.contains("definitely-not-a-real-program-xyz"), "{e}");
        assert_eq!(status(&a), Status::Custom { found: false, program: "definitely-not-a-real-program-xyz".into() });
    }

    #[test]
    fn bundled_claude_is_the_adapters() {
        let tmp = TempDir::new("termai-bc");
        let sdk = |root: &Path, v: &str| {
            let d = root.join("@anthropic-ai/claude-agent-sdk");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("package.json"), format!(r#"{{"version":"0.3.1","claudeCodeVersion":"{v}"}}"#)).unwrap();
        };
        let (a, b, other) = (tmp.join("a"), tmp.join("b"), tmp.join("other"));
        // Hoisted next to the adapter, inside it, and one that belongs to something else.
        std::fs::create_dir_all(a.join("@agentclientprotocol/claude-agent-acp")).unwrap();
        sdk(&a, "2.1.99");
        sdk(&b.join("@agentclientprotocol/claude-agent-acp/node_modules"), "2.1.353");
        sdk(&other, "3.0.0");
        assert_eq!(bundled_claude_version(&[a, b, other.clone()]), Some((2, 1, 353)));
        assert_eq!(bundled_claude_version(&[other]), None);
    }

    #[test]
    fn newest_version_folder() {
        let tmp = TempDir::new("termai-nv");
        for v in ["v18.2.0", "v20.11.1", "v9.0.0"] {
            std::fs::create_dir_all(tmp.join(v)).unwrap();
        }
        assert_eq!(newest_child(&tmp).unwrap().file_name().unwrap(), "v20.11.1");
    }
}
