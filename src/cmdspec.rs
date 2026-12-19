//! Command-knowledge database for shell autocomplete (Warp/Fig style).
//!
//! The data lives in `assets/cmdspecs.json`, which is generated from the compact
//! DSL in `specgen/src/*.spec` by `specgen/gen.py`. Edit the DSL, not the JSON.
//! It is parsed once, on first use, and indexed for O(1) lookup by name or alias.

use std::collections::HashMap;
use std::sync::OnceLock;

/// What a positional or option argument is, so the engine can offer dynamic values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgKind {
    #[default]
    Any,
    /// File or directory.
    Path,
    File,
    Dir,
    /// The name of another command (e.g. `which`, `man`).
    Command,
    Host,
    User,
    Group,
    Process,
    Service,
    Package,
    GitBranch,
    GitRemote,
    /// Any commit-ish: branch, tag, SHA, `HEAD~2`…
    GitRef,
    Container,
    Image,
    Signal,
    Interface,
    Port,
    Url,
    Number,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Arg {
    pub name: String,
    pub kind: ArgKind,
    /// Fixed set of accepted values; empty when the value is free-form.
    pub choices: Vec<String>,
    pub optional: bool,
    pub variadic: bool,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Opt {
    /// e.g. `["-a", "--all"]`; short forms first.
    pub names: Vec<String>,
    pub description: String,
    /// The value this option takes, if any.
    pub arg: Option<Arg>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Spec {
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub subcommands: Vec<Spec>,
    pub options: Vec<Opt>,
    pub args: Vec<Arg>,
    /// sudo, env, time, watch, xargs, nohup, nice, exec…: the next word is itself a command.
    pub wrapper: bool,
    /// Where this command exists: "linux" | "macos" | "windows" | "powershell" | "cmd".
    /// Empty = everywhere (git, docker, curl, ssh…). Only set on top-level specs.
    /// "windows" = a Windows executable usable from both PowerShell and cmd.exe;
    /// "powershell" = a cmdlet or PowerShell alias; "cmd" = a cmd.exe built-in.
    pub platforms: Vec<String>,
}

/// The shell the user is typing into; decides which spec a word resolves to
/// (e.g. `ls` is GNU ls in bash but Get-ChildItem in PowerShell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[allow(clippy::enum_variant_names)] // `Shell::PowerShell` is the agreed API name
pub enum Shell {
    /// bash, zsh, fish, sh… on Linux or macOS (or any remote SSH session).
    #[default]
    Posix,
    PowerShell,
    Cmd,
}

impl Spec {
    /// A direct subcommand by name or alias.
    pub fn subcommand(&self, word: &str) -> Option<&Spec> {
        self.subcommands
            .iter()
            .find(|s| s.name == word || s.aliases.iter().any(|a| a == word))
    }

    /// An option of this spec by one of its names (`-a`, `--all`, `/S`).
    /// Slash switches and PowerShell parameters are matched case-insensitively.
    pub fn option(&self, name: &str) -> Option<&Opt> {
        self.options
            .iter()
            .find(|o| o.names.iter().any(|n| n == name))
            .or_else(|| {
                if name.starts_with('/') || (self.name.contains('-') && name.starts_with('-')) {
                    self.options
                        .iter()
                        .find(|o| o.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
                } else {
                    None
                }
            })
    }

    /// Whether this (top-level) command is usable from `shell`.
    pub fn available_in(&self, shell: Shell) -> bool {
        rank(&self.platforms, shell).is_some()
    }

    fn names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.name).chain(self.aliases.iter())
    }
}

/// Priority of a spec for a shell (lower wins), or None if the shell can't run it.
/// Keep in sync with `shell_rank` in specgen/gen.py, which rejects ties.
fn rank(platforms: &[String], shell: Shell) -> Option<u8> {
    let has = |p: &str| platforms.iter().any(|x| x == p);
    match shell {
        Shell::Posix if platforms.is_empty() => Some(1),
        Shell::Posix => (has("linux") || has("macos")).then_some(0),
        Shell::PowerShell | Shell::Cmd => {
            let own = if shell == Shell::PowerShell { "powershell" } else { "cmd" };
            if has(own) {
                Some(0)
            } else if has("windows") {
                Some(1)
            } else if platforms.is_empty() {
                Some(2)
            } else {
                None
            }
        }
    }
}

struct Db {
    specs: Vec<Spec>,
    /// Lowercased name/alias -> indices into `specs` (a name can exist once per shell).
    by_name: HashMap<String, Vec<usize>>,
}

static DB: OnceLock<Db> = OnceLock::new();

const JSON: &str = include_str!("../assets/cmdspecs.json");

fn db() -> &'static Db {
    DB.get_or_init(|| {
        let mut specs: Vec<Spec> = serde_json::from_str(JSON).unwrap_or_else(|e| {
            debug_assert!(false, "assets/cmdspecs.json is invalid: {e}");
            Vec::new()
        });
        specs.sort_by(|a, b| a.name.cmp(&b.name));
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::with_capacity(specs.len() * 3);
        for (i, s) in specs.iter().enumerate() {
            for n in s.names() {
                let v = by_name.entry(n.to_lowercase()).or_default();
                if !v.contains(&i) {
                    v.push(i);
                }
            }
        }
        Db { specs, by_name }
    })
}

/// A top-level command by name or alias (a path like /usr/bin/git or ./git looks up "git").
/// Posix-first: `ls` is GNU ls. Falls back to PowerShell then cmd.exe, so cmdlets and
/// Windows tools (`Get-ChildItem`, `robocopy`) still resolve when the shell is unknown.
pub fn lookup(command: &str) -> Option<&'static Spec> {
    lookup_for(command, Shell::Posix)
        .or_else(|| lookup_for(command, Shell::PowerShell))
        .or_else(|| lookup_for(command, Shell::Cmd))
}

/// A top-level command as `shell` would resolve it: `ls` → GNU ls in Posix but
/// Get-ChildItem in PowerShell; `dir` → the cmd.exe built-in in Cmd. Windows shells
/// match case-insensitively and accept `.exe`/`.cmd`/`.bat`/`.com` suffixes; an explicit
/// suffix skips cmdlets, aliases and built-ins (`curl.exe` in PowerShell is real curl).
pub fn lookup_for(command: &str, shell: Shell) -> Option<&'static Spec> {
    let db = db();
    let base = command.rsplit(['/', '\\']).next().unwrap_or(command);
    if base.is_empty() {
        return None;
    }
    let lower = base.to_lowercase();
    let stripped = [".exe", ".cmd", ".bat", ".com"]
        .iter()
        .find_map(|ext| lower.strip_suffix(ext))
        .filter(|s| !s.is_empty());

    let best = |key: &str, exact: Option<&str>, executable_only: bool| -> Option<&'static Spec> {
        db.by_name
            .get(key)?
            .iter()
            .map(|&i| &db.specs[i])
            .filter(|s| exact.is_none_or(|e| s.names().any(|n| n == e)))
            .filter_map(|s| rank(&s.platforms, shell).map(|r| (r, s)))
            .filter(|&(r, _)| !(executable_only && r == 0 && shell != Shell::Posix))
            .min_by_key(|&(r, _)| r)
            .map(|(_, s)| s)
    };

    match shell {
        // Case-sensitive; `git.exe` from WSL or Git Bash still finds git.
        Shell::Posix => best(&lower, Some(base), false).or_else(|| {
            let s = stripped?;
            best(s, Some(base.get(..s.len())?), false)
        }),
        Shell::PowerShell | Shell::Cmd => match stripped {
            Some(s) => best(s, None, true),
            None => best(&lower, None, false),
        },
    }
}

/// Every top-level command, sorted by name. A name may appear more than once with
/// disjoint `platforms` (e.g. GNU `ping` and Windows `ping`); use [`lookup_for`].
pub fn commands() -> &'static [Spec] {
    &db().specs
}

/// The top-level commands usable from `shell`, sorted by name. Specs whose every
/// name is shadowed in this shell are still included; for first-word completion
/// use [`command_names_for`], which resolves each name the way the shell would.
pub fn commands_for(shell: Shell) -> Vec<&'static Spec> {
    db().specs.iter().filter(|s| s.available_in(shell)).collect()
}

/// Every command name and alias `shell` can run, each paired with the spec it resolves
/// to there, sorted case-insensitively. Shadowed names are dropped (in PowerShell, `ls`
/// maps to Get-ChildItem only).
pub fn command_names_for(shell: Shell) -> Vec<(&'static str, &'static Spec)> {
    let mut out: Vec<(&'static str, &'static Spec)> = Vec::new();
    for s in commands_for(shell) {
        for n in s.names() {
            if lookup_for(n, shell).is_some_and(|w| std::ptr::eq(w, s)) {
                out.push((n.as_str(), s));
            }
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()).then(a.0.cmp(b.0)));
    out.dedup_by(|a, b| a.0.eq_ignore_ascii_case(b.0) && std::ptr::eq(a.1, b.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    const PLATFORMS: [&str; 5] = ["linux", "macos", "windows", "powershell", "cmd"];
    const SHELLS: [Shell; 3] = [Shell::Posix, Shell::PowerShell, Shell::Cmd];

    fn walk<'a>(spec: &'a Spec, path: String, out: &mut Vec<(String, &'a Spec)>) {
        for sub in &spec.subcommands {
            walk(sub, format!("{path} {}", sub.name), out);
        }
        out.push((path, spec));
    }

    /// (path, spec, top-level spec) for every spec and subcommand.
    fn all_specs() -> Vec<(String, &'static Spec, &'static Spec)> {
        let mut out = Vec::new();
        for top in commands() {
            let mut v = Vec::new();
            walk(top, top.name.clone(), &mut v);
            out.extend(v.into_iter().map(|(p, s)| (p, s, top)));
        }
        out
    }

    fn sub_in(shell: Shell, path: &str) -> &'static Spec {
        let mut words = path.split_whitespace();
        let first = words.next().unwrap();
        let mut cur = lookup_for(first, shell).unwrap_or_else(|| panic!("no {first} in {shell:?}"));
        for w in words {
            cur = cur.subcommand(w).unwrap_or_else(|| panic!("no {w} in {path}"));
        }
        cur
    }

    fn sub(path: &str) -> &'static Spec {
        sub_in(Shell::Posix, path)
    }

    fn first_arg_kind(path: &str) -> ArgKind {
        sub(path).args.first().unwrap_or_else(|| panic!("{path} has no args")).kind
    }

    fn opt_kind(spec: &Spec, opt: &str) -> ArgKind {
        let o = spec.option(opt).unwrap_or_else(|| panic!("{} has no {opt}", spec.name));
        o.arg.as_ref().unwrap_or_else(|| panic!("{} {opt} takes no arg", spec.name)).kind
    }

    #[test]
    fn cmdspec_json_parses() {
        let parsed: Vec<Spec> = serde_json::from_str(JSON).expect("cmdspecs.json parses");
        assert!(parsed.len() >= 400, "only {} commands", parsed.len());
        assert_eq!(commands().len(), parsed.len());
        for shell in SHELLS {
            assert!(commands_for(shell).len() >= 200, "{shell:?} has few commands");
        }
    }

    #[test]
    fn cmdspec_sorted() {
        let names: Vec<&str> = commands().iter().map(|s| s.name.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    #[test]
    fn cmdspec_lookup_names_aliases_paths() {
        assert_eq!(lookup("git").unwrap().name, "git");
        assert_eq!(lookup("/usr/bin/git").unwrap().name, "git");
        assert_eq!(lookup("./git").unwrap().name, "git");
        assert_eq!(lookup(r"C:\Program Files\Git\cmd\git.exe").unwrap().name, "git");
        assert_eq!(lookup("python3").unwrap().name, "python");
        assert_eq!(lookup("pip3").unwrap().name, "pip");
        assert_eq!(lookup("gci").unwrap().name, "Get-ChildItem");
        assert_eq!(lookup("get-childitem").unwrap().name, "Get-ChildItem");
        assert_eq!(lookup("robocopy").unwrap().name, "robocopy");
        assert!(lookup("Git").is_none() || lookup("Git").unwrap().name == "git");
        assert!(lookup("definitely-not-a-command").is_none());
        assert!(lookup("").is_none());
        assert!(lookup("/usr/bin/").is_none());
        assert!(lookup(".exe").is_none());
    }

    #[test]
    fn cmdspec_lookup_per_shell() {
        // Same word, different command per shell.
        assert_eq!(lookup("ls").unwrap().name, "ls");
        assert_eq!(lookup_for("ls", Shell::Posix).unwrap().name, "ls");
        assert_eq!(lookup_for("ls", Shell::PowerShell).unwrap().name, "Get-ChildItem");
        assert_eq!(lookup_for("LS", Shell::PowerShell).unwrap().name, "Get-ChildItem");
        assert_eq!(lookup_for("cd", Shell::PowerShell).unwrap().name, "Set-Location");
        assert_eq!(lookup_for("kill", Shell::PowerShell).unwrap().name, "Stop-Process");
        assert_eq!(lookup_for("curl", Shell::PowerShell).unwrap().name, "Invoke-WebRequest");
        assert_eq!(lookup_for("curl.exe", Shell::PowerShell).unwrap().name, "curl");
        assert_eq!(lookup_for("curl", Shell::Posix).unwrap().name, "curl");
        let dir = lookup_for("dir", Shell::Cmd).unwrap();
        assert!(dir.platforms.iter().any(|p| p == "cmd"));
        assert!(dir.option("/s").is_some() && dir.option("/S").is_some());
        assert!(lookup_for("PING", Shell::Cmd).unwrap().platforms.iter().any(|p| p == "windows"));
        assert!(lookup_for("ping", Shell::Posix).unwrap().available_in(Shell::Posix));
        // Visibility.
        assert!(lookup_for("systemctl", Shell::PowerShell).is_none());
        assert!(lookup_for("Get-ChildItem", Shell::Posix).is_none());
        assert!(lookup_for("Get-ChildItem", Shell::Cmd).is_none());
        assert!(lookup_for("robocopy", Shell::PowerShell).is_some());
        assert!(lookup_for("robocopy", Shell::Posix).is_none());
        for shell in SHELLS {
            assert_eq!(lookup_for("git", shell).unwrap().name, "git", "{shell:?}");
            assert_eq!(lookup_for("docker", shell).unwrap().name, "docker", "{shell:?}");
        }
        // First-word completion resolves shadowing.
        let ps = command_names_for(Shell::PowerShell);
        let ls: Vec<_> = ps.iter().filter(|(n, _)| n.eq_ignore_ascii_case("ls")).collect();
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].1.name, "Get-ChildItem");
        assert!(ps.iter().all(|(_, s)| s.available_in(Shell::PowerShell)));
        assert!(command_names_for(Shell::Posix).iter().any(|(n, _)| *n == "systemctl"));
    }

    /// No word may resolve ambiguously: within one shell, two specs sharing a name or
    /// alias must have different ranks (gen.py enforces the same rule).
    #[test]
    fn cmdspec_no_ambiguous_names() {
        for shell in SHELLS {
            let mut seen: HashMap<(String, u8), &str> = HashMap::new();
            for s in commands() {
                let Some(r) = rank(&s.platforms, shell) else { continue };
                for n in s.names() {
                    let key = if shell == Shell::Posix { n.clone() } else { n.to_lowercase() };
                    if let Some(prev) = seen.insert((key, r), &s.name) {
                        assert_eq!(prev, s.name, "{shell:?}: {n} is ambiguous ({prev} vs {})", s.name);
                    }
                }
            }
        }
        // And each spec is unique within its own name.
        let mut ids = HashSet::new();
        for s in commands() {
            assert!(ids.insert((s.name.clone(), s.platforms.clone())), "duplicate spec {}", s.name);
        }
    }

    #[test]
    fn cmdspec_platforms_valid() {
        for s in commands() {
            for p in &s.platforms {
                assert!(PLATFORMS.contains(&p.as_str()), "{}: bad platform {p}", s.name);
            }
            assert!(SHELLS.iter().any(|&sh| s.available_in(sh)), "{} is unreachable", s.name);
        }
        for (path, spec, top) in all_specs() {
            if !std::ptr::eq(spec, top) {
                assert!(spec.platforms.is_empty(), "{path}: platforms on a subcommand");
            }
        }
    }

    #[test]
    fn cmdspec_no_duplicate_subcommands_or_options() {
        for (path, spec, _) in all_specs() {
            let mut subs = HashSet::new();
            for s in &spec.subcommands {
                for n in s.names() {
                    assert!(subs.insert(n.clone()), "duplicate subcommand {path} {n}");
                }
            }
            let mut opts = HashSet::new();
            for o in &spec.options {
                for n in &o.names {
                    assert!(opts.insert(n.clone()), "duplicate option {path} {n}");
                }
            }
        }
    }

    #[test]
    fn cmdspec_descriptions_present() {
        for (path, spec, _) in all_specs() {
            assert!(!spec.description.trim().is_empty(), "{path} has no description");
            assert!(!spec.name.is_empty(), "unnamed spec under {path}");
            for o in &spec.options {
                assert!(!o.description.trim().is_empty(), "{path} {:?} has no description", o.names);
            }
        }
    }

    #[test]
    fn cmdspec_option_names_well_formed() {
        for (path, spec, top) in all_specs() {
            let windows_only = !top.platforms.is_empty()
                && top.platforms.iter().all(|p| p == "windows" || p == "cmd");
            for o in &spec.options {
                assert!(!o.names.is_empty(), "{path} has an unnamed option");
                for n in &o.names {
                    let prefix_ok = n.starts_with('-')
                        || n.starts_with('+')
                        || (windows_only && n.starts_with('/'));
                    assert!(
                        prefix_ok && n.len() > 1 && !n.contains(' '),
                        "{path}: bad option name {n:?}"
                    );
                }
                if let Some(a) = &o.arg {
                    assert!(!a.name.is_empty(), "{path} {:?} arg has no name", o.names);
                }
            }
            for a in &spec.args {
                assert!(!a.name.is_empty(), "{path} has an unnamed arg");
            }
        }
    }

    #[test]
    fn cmdspec_spot_checks() {
        // git
        let checkout = sub("git checkout");
        assert!(checkout.args.iter().any(|a| a.kind == ArgKind::GitBranch));
        assert_eq!(first_arg_kind("git switch"), ArgKind::GitBranch);
        assert_eq!(first_arg_kind("git merge"), ArgKind::GitBranch);
        assert_eq!(first_arg_kind("git rebase"), ArgKind::GitBranch);
        assert_eq!(first_arg_kind("git push"), ArgKind::GitRemote);
        assert_eq!(first_arg_kind("git pull"), ArgKind::GitRemote);
        assert_eq!(first_arg_kind("git fetch"), ArgKind::GitRemote);
        assert_eq!(opt_kind(sub("git branch"), "-d"), ArgKind::GitBranch);
        assert!(sub("git commit").option("-m").unwrap().arg.is_some());
        assert_eq!(sub("git co").name, "checkout");
        // systemd
        assert_eq!(first_arg_kind("systemctl restart"), ArgKind::Service);
        assert_eq!(first_arg_kind("systemctl status"), ArgKind::Service);
        assert_eq!(opt_kind(sub("journalctl"), "-u"), ArgKind::Service);
        // files and hosts
        assert_eq!(first_arg_kind("cd"), ArgKind::Dir);
        assert_eq!(first_arg_kind("pushd"), ArgKind::Dir);
        assert_eq!(first_arg_kind("cat"), ArgKind::File);
        assert_eq!(first_arg_kind("less"), ArgKind::File);
        assert_eq!(first_arg_kind("vim"), ArgKind::File);
        assert_eq!(first_arg_kind("rm"), ArgKind::Path);
        assert_eq!(first_arg_kind("ls"), ArgKind::Path);
        assert_eq!(first_arg_kind("ssh"), ArgKind::Host);
        assert_eq!(first_arg_kind("ping"), ArgKind::Host);
        assert_eq!(first_arg_kind("dig"), ArgKind::Host);
        // processes and signals
        assert_eq!(lookup("kill").unwrap().args.last().unwrap().kind, ArgKind::Process);
        assert_eq!(opt_kind(sub("kill"), "-s"), ArgKind::Signal);
        // packages
        assert_eq!(first_arg_kind("apt install"), ArgKind::Package);
        // containers
        assert_eq!(first_arg_kind("docker exec"), ArgKind::Container);
        assert_eq!(first_arg_kind("docker logs"), ArgKind::Container);
        assert_eq!(first_arg_kind("docker stop"), ArgKind::Container);
        assert_eq!(first_arg_kind("docker rm"), ArgKind::Container);
        assert_eq!(first_arg_kind("docker run"), ArgKind::Image);
        assert_eq!(first_arg_kind("docker rmi"), ArgKind::Image);
        assert!(sub("docker compose up").option("-d").is_some());
        assert!(sub("docker-compose up").option("-d").is_some());
        // kubectl output formats are choices
        let o = sub("kubectl get").option("-o").unwrap().arg.as_ref().unwrap();
        assert!(o.choices.iter().any(|c| c == "yaml"));
        // ip … dev → interface somewhere under `ip link`
        assert!(sub("ip link show").args.iter().any(|a| a.kind == ArgKind::Interface));
        // wrappers
        for w in ["sudo", "env", "time", "watch", "xargs", "nohup", "nice", "exec"] {
            assert!(lookup(w).unwrap_or_else(|| panic!("no {w}")).wrapper, "{w} should be a wrapper");
        }
        assert!(!lookup("git").unwrap().wrapper);
    }

    #[test]
    fn cmdspec_windows_spot_checks() {
        let ps = Shell::PowerShell;
        assert!(sub_in(ps, "Get-ChildItem").option("-Recurse").is_some());
        assert!(sub_in(ps, "gci").option("-recurse").is_some(), "PowerShell params ignore case");
        assert_eq!(opt_kind(sub_in(ps, "Set-Location"), "-Path"), ArgKind::Dir);
        assert_eq!(opt_kind(sub_in(ps, "Get-Service"), "-Name"), ArgKind::Service);
        assert_eq!(opt_kind(sub_in(ps, "Restart-Service"), "-Name"), ArgKind::Service);
        assert_eq!(opt_kind(sub_in(ps, "Stop-Process"), "-Id"), ArgKind::Process);
        assert_eq!(opt_kind(sub_in(ps, "Get-Process"), "-Name"), ArgKind::Process);
        assert!(sub_in(ps, "Remove-Item").option("-Recurse").is_some());
        assert!(sub_in(ps, "Remove-Item").option("-WhatIf").is_some());
        assert!(sub_in(ps, "Test-NetConnection").option("-Port").is_some());
        let cmd = Shell::Cmd;
        assert!(sub_in(cmd, "robocopy").option("/MIR").is_some());
        assert!(sub_in(cmd, "dir").option("/b").is_some());
        assert_eq!(opt_kind(sub_in(cmd, "taskkill"), "/PID"), ArgKind::Process);
        assert_eq!(sub_in(cmd, "sc query").args.first().unwrap().kind, ArgKind::Service);
        assert_eq!(sub_in(cmd, "net start").args.first().unwrap().kind, ArgKind::Service);
        assert!(sub_in(cmd, "reg query").description.len() > 3);
        assert!(sub_in(ps, "winget install").option("--id").is_some());
        assert!(sub_in(cmd, "wsl").option("--shutdown").is_some());
    }

    #[test]
    fn cmdspec_macos_spot_checks() {
        for c in ["open", "pbcopy", "pbpaste", "defaults", "launchctl", "diskutil", "caffeinate"] {
            let s = lookup_for(c, Shell::Posix).unwrap_or_else(|| panic!("no {c}"));
            assert!(s.platforms.iter().any(|p| p == "macos"), "{c} should be macos");
            assert!(lookup_for(c, Shell::PowerShell).is_none_or(|w| !std::ptr::eq(w, s)));
        }
        assert!(sub("brew install").args.iter().any(|a| a.kind == ArgKind::Package));
        assert!(sub("diskutil list").description.len() > 3);
    }
}
