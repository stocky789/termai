//! Shell integration: the hooks that make a shell print OSC 133 (prompt / command /
//! output / finished + exit code) and OSC 7 (current folder) markers, so the
//! terminal can draw Warp-style blocks for every command.
//!
//! - Local shells (PowerShell, bash, zsh, fish) get the hooks at start-up through an
//!   init file or argument; the person's own profile still loads first.
//! - SSH sessions, and shells opened from a session showing blocks (ssh, su, sudo -i,
//!   docker exec), get them as a short line typed in once the prompt settles, with a
//!   leading space (kept out of history and out of view). Nothing is ever written to
//!   ~/.bashrc and friends.
//! - Hosts whose prompt already prints OSC 133 (Starship, oh-my-posh, vte.sh, …)
//!   need nothing: the markers are recognised as they are.

use crate::term::{Terminal, MARK_PS, MARK_SH, MARK_STATUS};

/// bash and zsh hooks (one script; it picks the shell it runs in).
///
/// bash has no preexec, so 133;C comes from a DEBUG trap. That trap also fires for
/// every command PROMPT_COMMAND runs, so the "armed" flag is set only by the last of
/// them (`__termai_ps`) and dropped when the trap sees `__termai_pc` start; otherwise
/// C went out at prompt time and never before the command. The guard variable is
/// versioned so turning blocks on again in a shell with the older hooks replaces them.
pub const SH_HOOKS: &str = r#"if [ -z "$__termai_on2" ]; then
__termai_on2=1
if [ -n "$ZSH_VERSION" ]; then
  __termai_pc() { local e=$?; [ -n "$__termai_r" ] && printf '\033]133;D;%s\007' "$e"; __termai_r=; printf '\033]7;file://%s%s\007' "$HOST" "$PWD"; return $e; }
  __termai_ps() { case "$PS1" in *133\;A*) ;; *) PS1=$'%{\e]133;A\a%}'"$PS1"$'%{\e]133;B\a%}';; esac; }
  __termai_px() { __termai_r=1; printf '\033]133;C\007'; }
  autoload -Uz add-zsh-hook
  precmd_functions=(__termai_pc $precmd_functions __termai_ps)
  add-zsh-hook preexec __termai_px
  printf '\033]7719;zsh\007'
elif [ -n "$BASH_VERSION" ]; then
  __termai_pc() { local e=$?; [ -n "$__termai_r" ] && printf '\033]133;D;%s\007' "$e"; __termai_r=; printf '\033]7;file://%s%s\007' "$HOSTNAME" "$PWD"; return $e; }
  __termai_ps() { case "$PS1" in *133\;A*) ;; *) PS1='\[\033]133;A\007\]'"$PS1"'\[\033]133;B\007\]';; esac; __termai_p=1; }
  __termai_px() { case "$BASH_COMMAND" in __termai_pc*) __termai_p=; return 0;; esac; [ -n "$__termai_p" ] || return 0; [ -n "$COMP_LINE" ] && return 0; __termai_p=; __termai_r=1; printf '\033]133;C\007'; }
  __termai_old="${PROMPT_COMMAND%;}"; __termai_old="${__termai_old//__termai_pc;/}"; __termai_old="${__termai_old//;__termai_ps/}"
  PROMPT_COMMAND="__termai_pc${__termai_old:+;$__termai_old};__termai_ps"
  trap '__termai_px' DEBUG
  printf '\033]7719;bash\007'
fi
fi
"#;

/// fish hooks (fish_preexec / fish_postexec / fish_prompt events).
pub const FISH_HOOKS: &str = r#"if not set -q __termai_on
  set -g __termai_on 1
  function __termai_post --on-event fish_postexec
    printf '\e]133;D;%s\a' $status
  end
  function __termai_pre --on-event fish_preexec
    printf '\e]133;C\a'
  end
  function __termai_prompt --on-event fish_prompt
    printf '\e]7;file://%s%s\a' (hostname) $PWD
    printf '\e]133;A\a'
  end
  functions -c fish_prompt __termai_orig_prompt
  function fish_prompt
    __termai_orig_prompt
    printf '\e]133;B\a'
  end
  printf '\e]7719;fish\a'
end
"#;

/// PowerShell hooks: wraps `prompt` (D, cwd, A … B) and PSReadLine's
/// PSConsoleHostReadLine (C). Keeps $LASTEXITCODE as it was.
pub const PS_HOOKS: &str = r#"if (-not $global:__termai_on) {
$global:__termai_on = $true
$global:__termai_ran = $false
$global:__termai_orig_prompt = $function:prompt
function global:prompt {
  $ok = $global:?
  $code = $global:LASTEXITCODE
  $e = [char]27; $b = [char]7
  $s = ''
  if ($global:__termai_ran) {
    $ec = if ($ok) { 0 } elseif (($code -is [int]) -and ($code -ne 0)) { $code } else { 1 }
    $s += "$e]133;D;$ec$b"
  }
  $global:__termai_ran = $false
  $loc = $executionContext.SessionState.Path.CurrentLocation
  if ($loc.Provider.Name -eq 'FileSystem') { $p = $loc.ProviderPath -replace '\\','/'; if (-not $p.StartsWith('/')) { $p = '/' + $p }; $s += "$e]7;file://$([Environment]::MachineName)$p$b" }
  $s += "$e]133;A$b"
  $p = & $global:__termai_orig_prompt
  $global:LASTEXITCODE = $code
  "$s$p$e]133;B$b"
}
if (Get-Command PSConsoleHostReadLine -ErrorAction SilentlyContinue) {
  $global:__termai_orig_rl = $function:PSConsoleHostReadLine
  function global:PSConsoleHostReadLine {
    $line = & $global:__termai_orig_rl
    $global:__termai_ran = $true
    [Console]::Write("$([char]27)]133;C$([char]7)")
    $line
  }
}
[Console]::Write("$([char]27)]7719;pwsh$([char]7)")
}
"#;

/// Which shell a program path is.
pub fn shell_kind(program: &str) -> Option<&'static str> {
    let stem = std::path::Path::new(program).file_stem()?.to_string_lossy().to_lowercase();
    match stem.as_str() {
        "powershell" | "pwsh" => Some("pwsh"),
        "bash" => Some("bash"),
        "zsh" => Some("zsh"),
        "fish" => Some("fish"),
        _ => None,
    }
}

/// The private folder the shell hook files are written to (Linux: `$XDG_RUNTIME_DIR/termai/shell-integration`).
/// Created on demand; owner-only on unix.
pub fn integration_dir() -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("org", "TermAI", "TermAI")?;
    let dir = dirs.runtime_dir().unwrap_or_else(|| dirs.cache_dir()).join("shell-integration");
    std::fs::create_dir_all(&dir).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).ok()?;
    }
    Some(dir)
}

/// Escapes single quotes for a PowerShell single-quoted string literal (`'` → `''`).
pub fn ps_single_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// Safely single-quotes a value for POSIX shells / zsh (`'` → `'\''`).
fn sh_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Builds the `.zshenv` and `.zshrc` shim scripts for a given original `ZDOTDIR`.
fn zsh_scripts(zdot: &str) -> (String, String) {
    if zdot.is_empty() {
        (
            "[ -f ~/.zshenv ] && . ~/.zshenv\n".into(),
            format!("unset ZDOTDIR\n[ -f ~/.zshrc ] && . ~/.zshrc\n{SH_HOOKS}"),
        )
    } else {
        let q = sh_single_quote(zdot);
        (
            format!("[ -f {q}/.zshenv ] && . {q}/.zshenv\n"),
            format!("ZDOTDIR={q}\n[ -f \"$ZDOTDIR/.zshrc\" ] && . \"$ZDOTDIR/.zshrc\"\n{SH_HOOKS}"),
        )
    }
}

/// Writes `text` to `dir/name` atomically via a unique temp file + rename, skipping
/// the write when the file already contains the exact bytes so concurrent launches
/// never clobber a file another shell is sourcing.
fn write_atomic_in(dir: &std::path::Path, name: &str, text: &str) -> Option<std::path::PathBuf> {
    let dest = dir.join(name);
    if std::fs::read(&dest).ok().as_deref() == Some(text.as_bytes()) {
        return Some(dest);
    }
    let tmp = dir.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()));
    if std::fs::write(&tmp, text).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    match std::fs::rename(&tmp, &dest) {
        Ok(()) => Some(dest),
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
            // On Windows, another process may hold `dest` open while sourcing it, or
            // another tab may have just finished writing the exact same bytes.
            if std::fs::read(&dest).ok().as_deref() == Some(text.as_bytes()) {
                Some(dest)
            } else {
                std::fs::write(&dest, text).ok()?;
                Some(dest)
            }
        }
    }
}

/// Writes a hook file into `integration_dir()` atomically.
pub fn write_hook_file(name: &str, text: &str) -> Option<std::path::PathBuf> {
    let dir = integration_dir()?;
    write_atomic_in(&dir, name, text)
}

/// Extra arguments and environment that load TermAI's hooks into a local shell.
/// Empty when the shell is unknown or the person passed their own start-up arguments.
pub fn local_injection(program: &str, args: &[String]) -> (Vec<String>, Vec<(String, String)>) {
    let none = (vec![], vec![]);
    let Some(kind) = shell_kind(program) else { return none };
    let lower: Vec<String> = args.iter().map(|a| a.to_lowercase()).collect();
    match kind {
        "pwsh" => {
            let own = lower.iter().any(|a| ["-command", "-c", "-file", "-f", "-noexit", "-encodedcommand"].contains(&a.as_str()));
            if own {
                return none;
            }
            let Some(p) = write_hook_file("termai.ps1", PS_HOOKS) else { return none };
            let escaped = ps_single_quote(&p.display().to_string());
            (vec!["-NoExit".into(), "-Command".into(), format!(". '{escaped}'")], vec![])
        }
        "bash" => {
            if lower.iter().any(|a| a != "-i") {
                return none;
            }
            let rc = format!("[ -f ~/.bashrc ] && . ~/.bashrc\n{SH_HOOKS}");
            let Some(p) = write_hook_file("bashrc", &rc) else { return none };
            (vec!["--rcfile".into(), p.display().to_string()], vec![])
        }
        "zsh" => {
            if !args.is_empty() {
                return none;
            }
            let home = directories::UserDirs::new().map(|u| u.home_dir().display().to_string()).unwrap_or_default();
            let zdot = std::env::var("ZDOTDIR").unwrap_or(home);
            let (env_file, rc) = zsh_scripts(&zdot);
            let (Some(_), Some(p)) = (write_hook_file(".zshenv", &env_file), write_hook_file(".zshrc", &rc)) else { return none };
            let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
            (vec![], vec![("ZDOTDIR".into(), dir)])
        }
        "fish" => {
            if !args.is_empty() {
                return none;
            }
            (vec!["-C".into(), FISH_HOOKS.to_string()], vec![])
        }
        _ => none,
    }
}

/// The line typed into an SSH session or nested shell to turn its hooks on.
/// It starts with a space (kept out of history with HISTCONTROL=ignorespace),
/// works in bash, zsh and fish (3.4+), and first moves the cursor back up over its
/// own echo and clears it, so the screen looks as if nothing was typed.
/// `prompt_col` is where the cursor sits after the prompt; `cols` the width.
pub fn bootstrap_line(prompt_col: u16, cols: u16) -> String {
    let body = format!(
        "test -n \"$FISH_VERSION\" && eval \"$(printf %s {} | base64 -d)\" 2>/dev/null || eval \"$(printf %s {} | base64 -d)\" 2>/dev/null",
        base64(FISH_HOOKS.as_bytes()),
        base64(SH_HOOKS.as_bytes())
    );
    // The echo takes this many rows; go back up over them and clear (the rows below too).
    let probe = format!(" printf '\\033[99A\\r\\033[J'; {body}");
    let len = prompt_col as usize + probe.chars().count();
    let n = len / (cols.max(1) as usize) + 1;
    format!(" printf '\\033[{n}A\\r\\033[J'; {body}")
}

/// The prompt cmd.exe gets for blocks over SSH: OSC 133 D (no exit code: cmd has
/// none to give), the folder (OSC 7), the shell's name, then A, the original prompt
/// text and B. Only ESC (`$E`) is available in a cmd prompt, so the markers end with
/// ESC \ instead of BEL. Windows Terminal documents the same prompt for cmd.
fn cmd_prompt(orig: &str) -> String {
    format!("$E]133;D$E\\$E]7;file://localhost/$P$E\\$E]7719;cmd$E\\$E]133;A$E\\{orig}$E]133;B$E\\")
}

/// The lines typed into a remote cmd.exe to turn blocks on (each sent with Enter).
/// The first gives an unset PROMPT the default so the second can wrap it; `cls`
/// then takes the typed lines off the screen.
pub fn cmd_bootstrap_lines() -> Vec<String> {
    vec![" if not defined PROMPT prompt $P$G".into(), format!(" prompt {}& cls", cmd_prompt("%PROMPT%"))]
}

/// The line typed into a remote PowerShell to turn blocks on: the hooks go over as
/// base64 (the script has line breaks), and the echoed line is cleared off the screen
/// first, as for bash.
pub fn pwsh_bootstrap_line(prompt_col: u16, cols: u16) -> String {
    let body = format!("iex ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')))", base64(PS_HOOKS.as_bytes()));
    let clear = |n: usize| format!(" [Console]::Write(\"$([char]27)[{n}A`r$([char]27)[J\"); ");
    let len = prompt_col as usize + clear(99).chars().count() + body.chars().count();
    let n = len / (cols.max(1) as usize) + 1;
    format!("{}{body}", clear(n))
}

/// The suffix that makes the shell print TermAI's finished marker after an agent
/// command, and whether the command's end can be detected at all.
/// - With live shell integration no suffix is needed: OSC 133;D carries the exit code.
/// - fish and csh/tcsh use $status instead of $?.
/// - PowerShell only locally (remote Windows hosts aren't marked).
pub fn agent_marker(term: &Terminal, is_local: bool, os_hint: &str, cmd: &str) -> (Option<&'static str>, bool) {
    if cmd.contains('\n') || cmd.trim_end().ends_with('&') {
        return (None, false);
    }
    if term.integration && term.running_block().is_none() && !term.parser.screen().alternate_screen() {
        return (None, true);
    }
    let windows = os_hint.to_lowercase().contains("windows") || (is_local && cfg!(windows));
    if windows {
        return if is_local { (Some(MARK_PS), true) } else { (None, false) };
    }
    match term.shell.as_deref() {
        Some("fish") | Some("csh") | Some("tcsh") => (Some(MARK_STATUS), true),
        _ => (Some(MARK_SH), true),
    }
}

/// Whether a running command opens another shell that has no hooks yet
/// (ssh, su, sudo -i, docker exec, …).
pub fn opens_nested_shell(cmd: &str) -> bool {
    let c = cmd.trim();
    let first = c.split_whitespace().next().unwrap_or("");
    match first {
        "ssh" | "mosh" | "su" | "telnet" => true,
        "sudo" => c.contains(" -i") || c.contains(" -s") || c.contains(" su") || c.ends_with("bash") || c.ends_with("zsh"),
        "docker" | "podman" | "kubectl" | "nerdctl" => c.contains(" exec ") && (c.contains(" -it") || c.contains(" -ti") || c.contains(" -i ")),
        "bash" | "zsh" | "fish" | "sh" => !c.contains(" -c"),
        _ => false,
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b"hi"), "aGk=");
        assert_eq!(base64(b"abc"), "YWJj");
        assert_eq!(base64(b"abcd"), "YWJjZA==");
    }

    #[test]
    fn marker_suffix_follows_the_shell() {
        let mut t = Terminal::new(80, 24, 100);
        // Unknown POSIX shell: $?
        assert_eq!(agent_marker(&t, false, "ubuntu", "ls"), (Some(MARK_SH), true));
        // fish / tcsh: $status
        t.shell = Some("fish".into());
        assert_eq!(agent_marker(&t, false, "ubuntu", "ls"), (Some(MARK_STATUS), true));
        t.shell = Some("tcsh".into());
        assert_eq!(agent_marker(&t, false, "ubuntu", "ls"), (Some(MARK_STATUS), true));
        // Local Windows: PowerShell marker; remote Windows: none.
        t.shell = None;
        assert_eq!(agent_marker(&t, false, "windows", "dir"), (None, false));
        // Multi-line and background commands can't be marked.
        assert_eq!(agent_marker(&t, false, "ubuntu", "a\nb"), (None, false));
        assert_eq!(agent_marker(&t, false, "ubuntu", "sleep 9 &"), (None, false));
        // OSC 133 live: no suffix, D carries the exit code.
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.0);
        assert_eq!(agent_marker(&t, false, "ubuntu", "ls"), (None, true));
        // ...unless a nested shell without hooks is running.
        t.feed(b"ssh db\r\n\x1b]133;C\x07", 0.1);
        assert_eq!(agent_marker(&t, false, "ubuntu", "ls"), (Some(MARK_SH), true));
    }

    #[test]
    fn bootstrap_is_one_hidden_line() {
        let l = bootstrap_line(20, 100);
        assert!(l.starts_with(" printf '\\033["));
        assert!(!l.contains('\n'));
        assert!(l.contains("base64 -d"));
    }

    #[test]
    fn windows_bootstrap_lines() {
        let l = cmd_bootstrap_lines();
        assert_eq!(l.len(), 2);
        assert!(l[1].starts_with(" prompt $E]133;D$E\\"));
        assert!(l[1].contains("%PROMPT%$E]133;B$E\\& cls"));
        // The cmd prompt's markers parse as the terminal expects.
        let mut t = Terminal::new(80, 24, 100);
        t.feed(b"\x1b]133;D\x1b\\\x1b]7;file://localhost/C:\\Users\\me\x1b\\\x1b]7719;cmd\x1b\\\x1b]133;A\x1b\\me@PC C:\\Users\\me>\x1b]133;B\x1b\\", 0.0);
        assert!(t.integration && t.at_prompt());
        assert_eq!(t.shell.as_deref(), Some("cmd"));
        assert_eq!(t.cwd.as_deref(), Some("C:\\Users\\me"));
        t.feed(b"dir\r\n Volume in drive C\r\n\r\n\x1b]133;D\x1b\\\x1b]133;A\x1b\\me@PC C:\\Users\\me>\x1b]133;B\x1b\\", 1.0);
        let b = t.blocks.iter().find(|b| b.finished).expect("a finished block");
        assert_eq!((b.command.as_str(), b.exit), ("dir", None));
        let p = pwsh_bootstrap_line(20, 100);
        assert!(p.starts_with(" [Console]::Write(") && p.contains("FromBase64String") && !p.contains('\n'));
    }

    #[test]
    fn ps_and_zsh_quoting_handles_special_chars() {
        assert_eq!(ps_single_quote(r"C:\Users\O'Connor\termai.ps1"), r"C:\Users\O''Connor\termai.ps1");
        assert_eq!(sh_single_quote("/home/a'b/$USER/`id`/\"q\""), "'/home/a'\\''b/$USER/`id`/\"q\"'");

        let (env, rc) = zsh_scripts("/home/O'Brien/$(whoami)");
        assert_eq!(env, "[ -f '/home/O'\\''Brien/$(whoami)'/.zshenv ] && . '/home/O'\\''Brien/$(whoami)'/.zshenv\n");
        assert!(rc.starts_with("ZDOTDIR='/home/O'\\''Brien/$(whoami)'\n"), "{rc}");
        assert!(rc.contains("[ -f \"$ZDOTDIR/.zshrc\" ] && . \"$ZDOTDIR/.zshrc\""));

        let (env_empty, rc_empty) = zsh_scripts("");
        assert_eq!(env_empty, "[ -f ~/.zshenv ] && . ~/.zshenv\n");
        assert!(rc_empty.starts_with("unset ZDOTDIR\n"));
    }

    #[test]
    fn atomic_hook_writes_handle_concurrency() {
        let dir = std::env::temp_dir().join(format!("termai-sh-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let d = dir.clone();
                std::thread::spawn(move || {
                    for _ in 0..10 {
                        let p = write_atomic_in(&d, "termai.ps1", PS_HOOKS).expect("write ok");
                        let got = std::fs::read_to_string(&p).expect("read ok");
                        assert_eq!(got, PS_HOOKS);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        // No leftover temp files.
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover tmp files: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_shell_commands() {
        assert!(opens_nested_shell("ssh db-01"));
        assert!(opens_nested_shell("sudo -i"));
        assert!(opens_nested_shell("docker exec -it web bash"));
        assert!(!opens_nested_shell("sudo apt update"));
        assert!(!opens_nested_shell("ls -la"));
    }

    /// Real local PowerShell through ConPTY: the hooks produce blocks with exit codes.
    /// Slow and machine-dependent, so run it on demand: `cargo test -- --ignored pwsh`.
    #[test]
    #[ignore]
    fn pwsh_blocks_end_to_end() {
        real_shell_blocks("powershell.exe -NoLogo", "cmd /c exit 3");
    }

    /// Same with Git Bash's bash (`cargo test -- --ignored bash`).
    #[test]
    #[ignore]
    fn bash_blocks_end_to_end() {
        let bash = if cfg!(windows) { "C:/PROGRA~1/Git/bin/bash.exe" } else { "bash" };
        real_shell_blocks(bash, "(exit 3)");
    }

    /// The SSH bootstrap line typed into a bash without hooks (`cargo test -- --ignored bootstrap`).
    #[test]
    #[ignore]
    fn bootstrap_turns_bash_hooks_on() {
        use crate::session::{start_local, SessionCmd, SessionEvent};
        use std::time::{Duration, Instant};
        let bash = if cfg!(windows) { "C:/PROGRA~1/Git/bin/bash.exe --norc -i" } else { "bash --norc -i" };
        let h = start_local(bash, None, 100, 30, eframe::egui::Context::default());
        let mut t = Terminal::new(100, 30, 1000);
        let pump = |t: &mut Terminal, secs: f64, until: &dyn Fn(&Terminal) -> bool| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end && !until(t) {
                if let Ok(SessionEvent::Output(b)) = h.events.recv_timeout(Duration::from_millis(100)) {
                    t.feed(&b, 0.0);
                    if !t.replies.is_empty() {
                        let _ = h.cmd.send(SessionCmd::Data(std::mem::take(&mut t.replies)));
                    }
                }
            }
        };
        pump(&mut t, 3.0, &|_| false);
        assert!(!t.integration);
        let col = t.parser.screen().cursor_position().1;
        let _ = h.cmd.send(SessionCmd::Data(format!("{}\r", bootstrap_line(col, 100)).into_bytes()));
        pump(&mut t, 10.0, &|t| t.at_prompt());
        assert!(t.integration, "screen: {}", t.parser.screen().contents());
        assert_eq!(t.shell.as_deref(), Some("bash"));
        // The typed line was cleared off the screen.
        assert!(!t.parser.screen().contents().contains("base64"), "screen: {}", t.parser.screen().contents());
        let _ = h.cmd.send(SessionCmd::Data(b"false\r".to_vec()));
        pump(&mut t, 10.0, &|t| t.blocks.iter().any(|b| b.finished));
        let _ = h.cmd.send(SessionCmd::Close);
        let b = t.blocks.iter().find(|b| b.finished).expect("a finished block");
        assert_eq!((b.command.as_str(), b.exit), ("false", Some(1)));
    }

    fn real_shell_blocks(shell: &str, fail: &str) {
        use crate::session::{start_local, SessionCmd, SessionEvent};
        use std::time::{Duration, Instant};
        let h = start_local(shell, None, 100, 30, eframe::egui::Context::default());
        let mut t = Terminal::new(100, 30, 1000);
        let pump = |t: &mut Terminal, secs: f64, until: &dyn Fn(&Terminal) -> bool| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end && !until(t) {
                if let Ok(SessionEvent::Output(b)) = h.events.recv_timeout(Duration::from_millis(100)) {
                    t.feed(&b, 0.0);
                    if !t.replies.is_empty() {
                        let _ = h.cmd.send(SessionCmd::Data(std::mem::take(&mut t.replies)));
                    }
                }
            }
        };
        pump(&mut t, 20.0, &|t| t.at_prompt());
        assert!(t.integration, "no OSC 133 from the shell; screen: {}", t.parser.screen().contents());
        let _ = h.cmd.send(SessionCmd::Data(b"echo hello-blocks\r".to_vec()));
        pump(&mut t, 10.0, &|t| t.blocks.iter().any(|b| b.finished));
        let _ = h.cmd.send(SessionCmd::Data(format!("{fail}\r").into_bytes()));
        pump(&mut t, 10.0, &|t| t.blocks.iter().filter(|b| b.finished).count() >= 2);
        let _ = h.cmd.send(SessionCmd::Close);
        let done: Vec<_> = t.blocks.iter().filter(|b| b.finished).collect();
        eprintln!("{:#?}", t.blocks);
        assert_eq!(done[0].command, "echo hello-blocks");
        assert_eq!(done[0].exit, Some(0));
        assert_eq!(done[0].output_text.as_deref().map(str::trim), Some("hello-blocks"));
        assert_eq!(done[1].command, fail);
        assert_eq!(done[1].exit, Some(3));
        assert!(t.cwd.is_some());
    }
}
