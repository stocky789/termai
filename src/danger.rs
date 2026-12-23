//! Risk check for shell commands (DG-1, DG-5).
//!
//! `assess` tokenises a command line the way a POSIX shell (roughly) would —
//! quotes, `;` `&&` `||` `|` `&` separators, `$( … )`, redirections, `sudo` /
//! `env` / `VAR=x` prefixes — and then looks at each simple command's program and
//! flags, so `rm -Rf`, `rm -r -f`, `sudo rm --recursive --force` are all caught
//! while harmless text such as `--format json` or `grep halt` is not.
//!
//! Three tiers: [`Severity::Caution`] (privileged writes, service stops — amber),
//! [`Severity::High`] (destructive) and [`Severity::Critical`] (can wreck the
//! whole machine). `ai::is_dangerous` treats High and above as dangerous.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Uses sudo to change something, stops a service, … Worth a look.
    Caution,
    /// Deletes or overwrites data, rewrites history, clears firewall rules.
    High,
    /// Can destroy the system or a disk (rm -rf /, mkfs, dd to a device, fork bomb).
    Critical,
}

impl Severity {
    /// Short badge text.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Caution => "Caution",
            Severity::High => "Destructive",
            Severity::Critical => "Destructive",
        }
    }
    /// True for the tiers that need an explicit confirm before running.
    pub fn needs_confirm(self) -> bool {
        self >= Severity::High
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DangerInfo {
    pub severity: Severity,
    /// One short, plain-language line, e.g. "Recursively force-deletes /var/lib/x".
    pub reason: String,
    /// Byte range of the risky part of the command (program + flags), for highlighting.
    pub span: Option<Range<usize>>,
}

/// The one caption used everywhere a dangerous command is shown (DG-3).
pub const CAPTION: &str = "This command can delete or change things. Check it before running.";

/// Maximum nesting depth when unwrapping shell wrappers or command substitutions.
const MAX_WRAP_DEPTH: u8 = 5;

/// Assesses a command line. Returns the most severe finding, or `None` if nothing
/// risky was spotted.
pub fn assess(cmd: &str) -> Option<DangerInfo> {
    assess_inner(cmd, 0)
}

fn assess_inner(cmd: &str, depth: u8) -> Option<DangerInfo> {
    let mut best: Option<DangerInfo> = None;
    let mut add = |d: DangerInfo| {
        if best.as_ref().is_none_or(|b| d.severity > b.severity) {
            best = Some(d);
        }
    };
    if let Some((i, c)) = cmd.char_indices().find(|&(_, c)| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        add(DangerInfo {
            severity: Severity::High,
            reason: "Contains control characters that can alter what runs in the terminal".into(),
            span: Some(i..i + c.len_utf8()),
        });
    }
    if let Some(span) = fork_bomb(cmd) {
        add(DangerInfo { severity: Severity::Critical, reason: "Fork bomb: exhausts the machine's processes".into(), span: Some(span) });
    }
    let lower = cmd.to_ascii_lowercase();
    for kw in ["drop database", "drop schema", "drop table", "truncate table"] {
        if let Some(i) = find_words(&lower, kw) {
            add(DangerInfo { severity: Severity::High, reason: format!("SQL {}: permanently removes data", kw.to_uppercase()), span: Some(i..i + kw.len()) });
        }
    }
    let pipelines = parse(cmd);
    for pipe in &pipelines {
        for (i, sc) in pipe.iter().enumerate() {
            if let Some(d) = assess_simple(cmd, sc, depth) {
                add(d);
            }
            // curl … | sh
            if i > 0 && is_shell(&sc.prog) && pipe[..i].iter().any(|p| is_fetcher(&p.prog)) {
                add(DangerInfo {
                    severity: Severity::High,
                    reason: "Runs a script downloaded from the internet".into(),
                    span: Some(pipe[0].start..sc.end),
                });
            }
        }
    }
    if depth < MAX_WRAP_DEPTH {
        for (sub, span) in extract_double_quoted_substitutions(cmd) {
            if let Some(mut d) = assess_inner(&sub, depth + 1) {
                d.span = Some(span);
                add(d);
            }
        }
    }
    // bash <(curl …) / sh -c "$(curl …)"
    if ["<(curl", "<(wget", "$(curl", "$(wget", "`curl", "`wget"].iter().any(|p| lower.replace(' ', "").contains(p))
        && pipelines.iter().flatten().any(|s| is_shell(&s.prog))
    {
        add(DangerInfo { severity: Severity::High, reason: "Runs a script downloaded from the internet".into(), span: None });
    }
    best
}

/// True for High and Critical findings.
pub fn is_destructive(cmd: &str) -> bool {
    assess(cmd).is_some_and(|d| d.severity.needs_confirm())
}

// ---------------------------------------------------------------- tokenising

#[derive(Clone, Debug)]
struct Word {
    text: String,
    range: Range<usize>,
}

#[derive(Clone, Debug, Default)]
struct Redirect {
    append: bool,
    target: String,
    range: Range<usize>,
}

/// One simple command after prefixes (sudo, env, VAR=x, …) were stripped.
#[derive(Clone, Debug, Default)]
struct Simple {
    /// Program basename, as written (case kept).
    prog: String,
    args: Vec<Word>,
    redirects: Vec<Redirect>,
    sudo: bool,
    /// Additional embedded command strings (e.g. `env -S "…"`).
    extra_cmds: Vec<String>,
    /// Byte range of the program word.
    start: usize,
    prog_end: usize,
    /// End of the last word.
    end: usize,
}

enum Tok {
    Word(Word),
    /// `;` `&&` `||` `&` newline — ends a pipeline.
    Sep,
    /// `|` — next command in the same pipeline.
    Pipe,
    Redir { append: bool, range: Range<usize> },
}

fn lex(s: &str) -> Vec<Tok> {
    let b: Vec<char> = s.chars().collect();
    // Byte offsets for each char index.
    let mut off: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
    off.push(s.len());
    let mut out = Vec::new();
    let mut i = 0;
    let mut cur = String::new();
    let mut cur_start: Option<usize> = None;
    let flush = |cur: &mut String, cur_start: &mut Option<usize>, end: usize, out: &mut Vec<Tok>| {
        if let Some(st) = cur_start.take() {
            out.push(Tok::Word(Word { text: std::mem::take(cur), range: st..end }));
        }
    };
    while i < b.len() {
        let c = b[i];
        match c {
            ' ' | '\t' => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                i += 1;
            }
            '\n' | '\r' | ';' => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                out.push(Tok::Sep);
                i += 1;
            }
            '&' | '|' => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                let dbl = b.get(i + 1) == Some(&c);
                if c == '&' && b.get(i + 1) == Some(&'>') {
                    // &> file
                    out.push(Tok::Redir { append: b.get(i + 2) == Some(&'>'), range: off[i]..off[(i + 2).min(b.len())] });
                    i += if b.get(i + 2) == Some(&'>') { 3 } else { 2 };
                    continue;
                }
                out.push(if c == '|' && !dbl { Tok::Pipe } else { Tok::Sep });
                i += if dbl { 2 } else { 1 };
            }
            '>' => {
                // A digit-only word right before (2>) belongs to the redirect.
                if cur.chars().all(|ch| ch.is_ascii_digit()) && !cur.is_empty() {
                    cur.clear();
                    cur_start = None;
                } else {
                    flush(&mut cur, &mut cur_start, off[i], &mut out);
                }
                let st = off[i];
                let mut j = i + 1;
                let append = b.get(j) == Some(&'>');
                if append || b.get(j) == Some(&'|') {
                    j += 1;
                }
                if b.get(j) == Some(&'&') {
                    // 2>&1 — a dup, not a file.
                    j += 1;
                    while j < b.len() && (b[j].is_ascii_digit() || b[j] == '-') {
                        j += 1;
                    }
                    i = j;
                    continue;
                }
                out.push(Tok::Redir { append, range: st..off[j.min(b.len())] });
                i = j;
            }
            '<' => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                if b.get(i + 1) == Some(&'(') {
                    // Process substitution: treat contents as a separate command.
                    out.push(Tok::Sep);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            '(' | ')' | '{' | '}' | '`' => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                out.push(Tok::Sep);
                i += 1;
            }
            '$' if b.get(i + 1) == Some(&'(') => {
                flush(&mut cur, &mut cur_start, off[i], &mut out);
                out.push(Tok::Sep);
                i += 2;
            }
            '\'' => {
                cur_start.get_or_insert(off[i]);
                i += 1;
                while i < b.len() && b[i] != '\'' {
                    cur.push(b[i]);
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                cur_start.get_or_insert(off[i]);
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if b[i] == '\\' && i + 1 < b.len() && matches!(b[i + 1], '$' | '`' | '"' | '\\' | '\n') {
                        i += 1;
                    }
                    cur.push(b[i]);
                    i += 1;
                }
                i += 1;
            }
            '\\' if i + 1 < b.len() && " \t'\"\\$`;&|<>()\n".contains(b[i + 1]) => {
                cur_start.get_or_insert(off[i]);
                cur.push(b[i + 1]);
                i += 2;
            }
            _ => {
                cur_start.get_or_insert(off[i]);
                cur.push(c);
                i += 1;
            }
        }
    }
    flush(&mut cur, &mut cur_start, s.len(), &mut out);
    out
}

/// Splits into pipelines of simple commands.
fn parse(s: &str) -> Vec<Vec<Simple>> {
    let mut pipes: Vec<Vec<Simple>> = Vec::new();
    let mut pipe: Vec<Simple> = Vec::new();
    let mut words: Vec<Word> = Vec::new();
    let mut redirs: Vec<Redirect> = Vec::new();
    let mut pending: Option<(bool, Range<usize>)> = None;
    let end_cmd = |words: &mut Vec<Word>, redirs: &mut Vec<Redirect>, pipe: &mut Vec<Simple>| {
        let w = std::mem::take(words);
        let r = std::mem::take(redirs);
        if let Some(sc) = simple(w, r) {
            pipe.push(sc);
        }
    };
    for t in lex(s) {
        match t {
            Tok::Word(w) => {
                if let Some((append, r)) = pending.take() {
                    redirs.push(Redirect { append, target: w.text, range: r.start..w.range.end });
                } else {
                    words.push(w);
                }
            }
            Tok::Redir { append, range } => pending = Some((append, range)),
            Tok::Pipe => {
                pending = None;
                end_cmd(&mut words, &mut redirs, &mut pipe);
            }
            Tok::Sep => {
                pending = None;
                end_cmd(&mut words, &mut redirs, &mut pipe);
                if !pipe.is_empty() {
                    pipes.push(std::mem::take(&mut pipe));
                }
            }
        }
    }
    end_cmd(&mut words, &mut redirs, &mut pipe);
    if !pipe.is_empty() {
        pipes.push(pipe);
    }
    pipes
}

fn basename(w: &str) -> &str {
    let w = w.rsplit(['/', '\\']).next().unwrap_or(w);
    // `get` is None when the cut would fall inside a multibyte character.
    let cut = w.len().saturating_sub(4);
    match w.get(cut..) {
        Some(ext) if ext.eq_ignore_ascii_case(".exe") => &w[..cut],
        _ => w,
    }
}

/// Extracts `$(…)` and `` `…` `` command substitutions embedded inside double-quoted
/// strings, returning each inner command string together with its byte range in `s`.
/// Single-quoted strings and escaped `\$` / `` \` `` are ignored (matching POSIX shells).
fn extract_double_quoted_substitutions(s: &str) -> Vec<(String, Range<usize>)> {
    let b: Vec<char> = s.chars().collect();
    let mut off: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
    off.push(s.len());
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '\\' => {
                i += 2;
            }
            '\'' => {
                i += 1;
                while i < b.len() && b[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if b[i] == '\\' && i + 1 < b.len() {
                        i += 2;
                    } else if b[i] == '$' && b.get(i + 1) == Some(&'(') {
                        let start_byte = off[i];
                        let inner_start = off[i + 2];
                        let mut j = i + 2;
                        let mut depth = 1usize;
                        while j < b.len() && depth > 0 {
                            match b[j] {
                                '\\' if j + 1 < b.len() => j += 2,
                                '\'' => {
                                    j += 1;
                                    while j < b.len() && b[j] != '\'' {
                                        j += 1;
                                    }
                                    j += 1;
                                }
                                '"' => {
                                    j += 1;
                                    while j < b.len() && b[j] != '"' {
                                        if b[j] == '\\' && j + 1 < b.len() {
                                            j += 2;
                                        } else {
                                            j += 1;
                                        }
                                    }
                                    j += 1;
                                }
                                '(' => {
                                    depth += 1;
                                    j += 1;
                                }
                                ')' => {
                                    depth -= 1;
                                    j += 1;
                                }
                                _ => j += 1,
                            }
                        }
                        let inner_end = if depth == 0 { off[j - 1] } else { off[j.min(b.len())] };
                        let end_byte = off[j.min(b.len())];
                        if inner_end > inner_start {
                            out.push((s[inner_start..inner_end].to_string(), start_byte..end_byte));
                        }
                        i = j;
                    } else if b[i] == '`' {
                        let start_byte = off[i];
                        let mut j = i + 1;
                        let mut inner = String::new();
                        while j < b.len() && b[j] != '`' {
                            if b[j] == '\\' && j + 1 < b.len() && matches!(b[j + 1], '$' | '`' | '\\' | '"') {
                                inner.push(b[j + 1]);
                                j += 2;
                            } else {
                                inner.push(b[j]);
                                j += 1;
                            }
                        }
                        let end_idx = (j + 1).min(b.len());
                        if !inner.trim().is_empty() {
                            out.push((inner, start_byte..off[end_idx]));
                        }
                        i = end_idx;
                    } else {
                        i += 1;
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

fn ps_flag_name(t: &str) -> Option<&str> {
    t.strip_prefix("--")
        .or_else(|| t.strip_prefix('-'))
        .or_else(|| t.strip_prefix('/').filter(|rest| !rest.contains('/') && !rest.contains('\\')))
}

fn is_ps_command_flag(t: &str) -> bool {
    let Some(s) = ps_flag_name(t) else { return false };
    s == "c" || (s.starts_with("com") && "command".starts_with(s))
}

fn is_ps_encoded_flag(t: &str) -> bool {
    let Some(s) = ps_flag_name(t) else { return false };
    s == "e" || s == "ec" || (s.starts_with("en") && "encodedcommand".starts_with(s))
}

fn is_ps_file_flag(t: &str) -> bool {
    let Some(s) = ps_flag_name(t) else { return false };
    s == "f" || (s.starts_with("fi") && "file".starts_with(s))
}

fn is_ps_value_flag(t: &str) -> bool {
    let Some(s) = ps_flag_name(t) else { return false };
    matches!(s, "ep" | "ex" | "w" | "win" | "if" | "of" | "wd" | "v")
        || (s.len() >= 2 && "executionpolicy".starts_with(s))
        || (s.len() >= 2 && "windowstyle".starts_with(s))
        || (s.len() >= 3 && "inputformat".starts_with(s))
        || (s.len() >= 2 && "outputformat".starts_with(s))
        || (s.len() >= 2 && "workingdirectory".starts_with(s))
        || (s.len() >= 3 && "configurationname".starts_with(s))
        || (s.len() >= 3 && "custompipename".starts_with(s))
        || (s.len() >= 3 && "settingsfile".starts_with(s))
        || (s.len() >= 2 && "version".starts_with(s))
}

/// Decodes a PowerShell `-EncodedCommand` payload (Base64-encoded UTF-16LE).
fn decode_ps_encoded_command(b64: &str) -> Option<String> {
    let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return None;
    }
    let padded = match cleaned.len() % 4 {
        0 => cleaned,
        2 => format!("{cleaned}=="),
        3 => format!("{cleaned}="),
        _ => return None,
    };
    let bytes = data_encoding::BASE64.decode(padded.as_bytes()).ok()?;
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let decoded = String::from_utf16(&units).ok()?;
    let decoded = decoded.strip_prefix('\u{feff}').unwrap_or(&decoded).to_string();
    (!decoded.trim().is_empty()).then_some(decoded)
}

fn shell_quote_if_needed(w: &str) -> String {
    if w.is_empty() {
        return "''".to_string();
    }
    if w.chars().any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\' | '$' | '`' | ';' | '&' | '|' | '<' | '>' | '(' | ')' | '{' | '}')) {
        let mut out = String::with_capacity(w.len() + 2);
        out.push('\'');
        for c in w.chars() {
            if c == '\'' {
                out.push_str("'\\''");
            } else {
                out.push(c);
            }
        }
        out.push('\'');
        out
    } else {
        w.to_string()
    }
}

/// Joins trailing command words for wrappers (`pwsh -c`, `cmd /c`) while preserving
/// quoting when multiple words represent a command and its arguments.
fn join_command_words(rest: &[Word]) -> Option<String> {
    if rest.is_empty() {
        return None;
    }
    let joined = if rest.len() == 1 || rest[0].text.chars().any(|c| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '\n')) {
        rest.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    } else {
        rest.iter().map(|w| shell_quote_if_needed(&w.text)).collect::<Vec<_>>().join(" ")
    };
    (!joined.trim().is_empty()).then_some(joined)
}

/// If `sc` is a shell/interpreter wrapper (`bash -c`, `sh -c`, `zsh -c`, `dash -c`,
/// `eval`, `su -c`, `pwsh`/`powershell`, `cmd /c`, `cmd /k`), returns the inner command
/// string to inspect. Never marks the wrapper itself as dangerous.
fn unwrap_wrapper(sc: &Simple) -> Option<String> {
    let pl = sc.prog.to_ascii_lowercase();
    match pl.as_str() {
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash" => {
            let mut has_c = false;
            let mut i = 0;
            while i < sc.args.len() {
                let t = sc.args[i].text.as_str();
                if t == "--" {
                    i += 1;
                    break;
                }
                if matches!(t, "-o" | "+o" | "-O" | "+O" | "--rcfile" | "--init-file") {
                    i += 2;
                    continue;
                }
                if (t.starts_with('-') && !t.starts_with("--") && t.len() > 1) || (t.starts_with('+') && t.len() > 1) {
                    if t.starts_with('-') && t[1..].contains('c') {
                        has_c = true;
                    }
                    if t.ends_with('o') || t.ends_with('O') {
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if t.starts_with("--") {
                    i += 1;
                } else if has_c {
                    break;
                } else {
                    i += 1;
                }
            }
            if has_c {
                sc.args.get(i).map(|w| w.text.clone()).filter(|s| !s.trim().is_empty())
            } else {
                None
            }
        }
        "pwsh" | "powershell" => {
            let mut i = 0;
            while i < sc.args.len() {
                let t = sc.args[i].text.to_ascii_lowercase();
                if t == "--" {
                    i += 1;
                    break;
                }
                if is_ps_encoded_flag(&t) {
                    // Handled directly in `check_program` (decode + High floor).
                    return None;
                }
                if is_ps_command_flag(&t) {
                    let mut rest = &sc.args[i + 1..];
                    if rest.first().is_some_and(|w| w.text == "--") {
                        rest = &rest[1..];
                    }
                    return join_command_words(rest);
                }
                if is_ps_file_flag(&t) {
                    return None;
                }
                if is_ps_value_flag(&t) {
                    i += 2;
                    continue;
                }
                if t.starts_with('-') || (t.starts_with('/') && t.len() > 1 && !t[1..].contains('/') && !t.contains('\\')) {
                    i += 1;
                    continue;
                }
                // Positional argument: executed as `-Command` in Windows PowerShell 5.1.
                return join_command_words(&sc.args[i..]);
            }
            if i < sc.args.len() {
                join_command_words(&sc.args[i..])
            } else {
                None
            }
        }
        "cmd" => {
            let mut i = 0;
            while i < sc.args.len() {
                let raw = sc.args[i].text.as_str();
                let t = raw.to_ascii_lowercase();
                if t == "/c" || t == "/k" || t == "-c" || t == "-k" {
                    return join_command_words(&sc.args[i + 1..]);
                }
                if (t.starts_with("/c") || t.starts_with("/k")) && raw.len() > 2 {
                    let mut parts = vec![raw[2..].to_string()];
                    for w in &sc.args[i + 1..] {
                        parts.push(shell_quote_if_needed(&w.text));
                    }
                    let joined = parts.join(" ");
                    return (!joined.trim().is_empty()).then_some(joined);
                }
                if t.starts_with('/') || t.starts_with('-') {
                    i += 1;
                } else {
                    break;
                }
            }
            None
        }
        "su" => {
            let mut i = 0;
            while i < sc.args.len() {
                let t = sc.args[i].text.as_str();
                if t == "--" {
                    break;
                }
                if let Some(val) = t.strip_prefix("--command=") {
                    return (!val.trim().is_empty()).then(|| val.to_string());
                }
                if t == "-c" || t == "--command" || (t.starts_with('-') && !t.starts_with("--") && t.len() > 1 && t.ends_with('c')) {
                    return sc.args.get(i + 1).map(|w| w.text.clone()).filter(|s| !s.trim().is_empty());
                }
                if matches!(t, "-s" | "--shell" | "-g" | "--group" | "-G" | "--supp-group" | "-w" | "--whitelist-environment") {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            None
        }
        "eval" => {
            let mut rest = sc.args.as_slice();
            if rest.first().is_some_and(|w| w.text == "--") {
                rest = &rest[1..];
            }
            let joined = rest.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            (!joined.trim().is_empty()).then_some(joined)
        }
        _ => None,
    }
}

/// Strips sudo / doas / env / VAR=x / nohup / time / nice / exec / command /
/// stdbuf / timeout / xargs prefixes and builds the simple command.
fn simple(words: Vec<Word>, redirects: Vec<Redirect>) -> Option<Simple> {
    let mut i = 0;
    let mut sudo = false;
    let mut extra_cmds = Vec::new();
    while i < words.len() {
        let w = words[i].text.as_str();
        let b = basename(w);
        if is_assignment(w) {
            i += 1;
        } else if b == "sudo" || b == "doas" || b == "run0" {
            sudo = true;
            i += 1;
            // sudo's own options that take a value.
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
                if matches!(
                    f,
                    "-u" | "-g"
                        | "-C"
                        | "-p"
                        | "-h"
                        | "-U"
                        | "-r"
                        | "-t"
                        | "-D"
                        | "-R"
                        | "-T"
                        | "--user"
                        | "--group"
                        | "--chdir"
                        | "--chroot"
                        | "--command-timeout"
                        | "--host"
                        | "--prompt"
                        | "--close-from"
                        | "--other-user"
                        | "--role"
                        | "--type"
                ) {
                    i += 1;
                }
            }
        } else if b == "env" {
            i += 1;
            while i < words.len() {
                let f = words[i].text.as_str();
                if f == "--" {
                    i += 1;
                    break;
                } else if let Some(val) = f.strip_prefix("--split-string=") {
                    if !val.trim().is_empty() {
                        extra_cmds.push(val.to_string());
                    }
                    i += 1;
                } else if f.starts_with("--") {
                    i += 1;
                    if f == "--split-string" {
                        if let Some(arg) = words.get(i) {
                            if !arg.text.trim().is_empty() {
                                extra_cmds.push(arg.text.clone());
                            }
                        }
                        i += 1;
                    } else if matches!(f, "--unset" | "--chdir" | "--block-signal" | "--default-signal" | "--ignore-signal") {
                        i += 1;
                    }
                } else if f.starts_with('-') && f.len() > 1 {
                    i += 1;
                    let flags_str = &f[1..];
                    let mut consumed_next = false;
                    for (idx, ch) in flags_str.char_indices() {
                        match ch {
                            'S' => {
                                let rest = &flags_str[idx + ch.len_utf8()..];
                                if !rest.is_empty() {
                                    if !rest.trim().is_empty() {
                                        extra_cmds.push(rest.to_string());
                                    }
                                } else if let Some(arg) = words.get(i) {
                                    if !arg.text.trim().is_empty() {
                                        extra_cmds.push(arg.text.clone());
                                    }
                                    consumed_next = true;
                                }
                                break;
                            }
                            'u' | 'C' => {
                                let rest = &flags_str[idx + ch.len_utf8()..];
                                if rest.is_empty() {
                                    consumed_next = true;
                                }
                                break;
                            }
                            _ => {}
                        }
                    }
                    if consumed_next {
                        i += 1;
                    }
                } else if is_assignment(f) {
                    i += 1;
                } else {
                    break;
                }
            }
        } else if b == "stdbuf" {
            i += 1;
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
                if matches!(f, "-i" | "--input" | "-o" | "--output" | "-e" | "--error") {
                    i += 1;
                }
            }
        } else if matches!(b, "nohup" | "time" | "exec" | "command" | "builtin" | "ionice") {
            i += 1;
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
            }
        } else if b == "nice" {
            i += 1;
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
                if matches!(f, "-n" | "--adjustment") {
                    i += 1;
                }
            }
        } else if b == "timeout" {
            i += 1;
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
                if matches!(f, "-k" | "--kill-after" | "-s" | "--signal") {
                    i += 1;
                }
            }
            i += 1; // duration
        } else if b == "xargs" {
            i += 1;
            while i < words.len() && words[i].text.starts_with('-') {
                let f = words[i].text.as_str();
                i += 1;
                if f == "--" {
                    break;
                }
                if matches!(
                    f,
                    "-I" | "-n"
                        | "-P"
                        | "-d"
                        | "-L"
                        | "-s"
                        | "-E"
                        | "-a"
                        | "--arg-file"
                        | "--max-args"
                        | "--replace"
                        | "--max-procs"
                        | "--delimiter"
                        | "--max-lines"
                        | "--max-chars"
                        | "--eof"
                ) {
                    i += 1;
                }
            }
        } else {
            break;
        }
    }
    if i >= words.len() {
        if redirects.is_empty() && extra_cmds.is_empty() {
            return None;
        }
        // A bare redirect such as `> /dev/sda`, or `env -S "rm -rf /"`.
        let start = redirects.first().map(|r| r.range.start).or_else(|| words.first().map(|w| w.range.start)).unwrap_or(0);
        let end = redirects.last().map(|r| r.range.end).or_else(|| words.last().map(|w| w.range.end)).unwrap_or(start);
        return Some(Simple { prog: String::new(), args: vec![], redirects, sudo, extra_cmds, start, prog_end: start, end });
    }
    let start = words[i].range.start;
    let end = words.last().map(|w| w.range.end).unwrap_or(start).max(redirects.iter().map(|r| r.range.end).max().unwrap_or(0));
    Some(Simple { prog: basename(&words[i].text).to_string(), args: words[i + 1..].to_vec(), redirects, sudo, extra_cmds, start, prog_end: words[i].range.end, end })
}

fn is_assignment(w: &str) -> bool {
    match w.split_once('=') {
        Some((k, _)) => !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()),
        None => false,
    }
}

fn is_shell(p: &str) -> bool {
    matches!(p, "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish" | "python" | "python3" | "perl" | "ruby" | "node" | "pwsh" | "powershell" | "iex" | "invoke-expression")
        || p.eq_ignore_ascii_case("iex")
        || p.eq_ignore_ascii_case("invoke-expression")
}

fn is_fetcher(p: &str) -> bool {
    matches!(p, "curl" | "wget" | "fetch") || p.eq_ignore_ascii_case("invoke-webrequest") || p.eq_ignore_ascii_case("iwr") || p.eq_ignore_ascii_case("irm")
}

// ---------------------------------------------------------------- rules

/// Normalizes path separators, trailing wildcards, Windows drive casing, and `.`/`..`
/// segments so traversal tricks like `/tmp/..` or `c:\windows` are recognised.
fn normalize_path(p: &str) -> String {
    let trimmed = p.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == "~" || trimmed == "$HOME" || trimmed == "${HOME}" {
        return trimmed.to_string();
    }
    let s = trimmed.replace('\\', "/");
    let s = s.trim_end_matches('*');
    let bytes = s.as_bytes();
    let win_drive = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        Some(s[..2].to_ascii_lowercase())
    } else {
        None
    };
    let (rooted, rest) = if win_drive.is_some() {
        (true, &s[2..])
    } else if let Some(r) = s.strip_prefix('/') {
        (true, r)
    } else {
        (false, s)
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !parts.is_empty() && parts.last() != Some(&"..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    if let Some(drv) = win_drive {
        if parts.is_empty() {
            drv
        } else {
            format!("{drv}/{}", parts.join("/").to_ascii_lowercase())
        }
    } else if rooted {
        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    } else if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// Paths whose loss breaks the system (or the user's home).
fn is_critical_path(p: &str) -> bool {
    let norm = normalize_path(p);
    if norm.is_empty() || matches!(norm.as_str(), "/" | "~" | "$HOME" | "${HOME}" | "." | "..") {
        return true;
    }
    const TOP: &[&str] = &[
        "/bin",
        "/boot",
        "/dev",
        "/etc",
        "/home",
        "/lib",
        "/lib64",
        "/opt",
        "/proc",
        "/root",
        "/sbin",
        "/sys",
        "/usr",
        "/var",
        "/srv",
        "c:",
        "c:/windows",
        "c:/windows/system32",
        "c:/users",
        "c:/program files",
        "c:/program files (x86)",
        "c:/programdata",
    ];
    TOP.contains(&norm.as_str())
}

/// Specific files whose deletion or overwrite can lock out access or break the host.
fn is_critical_file(p: &str) -> bool {
    let norm = normalize_path(p);
    matches!(
        norm.as_str(),
        "/etc/passwd" | "/etc/shadow" | "/etc/sudoers" | "/etc/group" | "/etc/gshadow" | "/etc/fstab"
    ) || norm.ends_with("/.ssh/authorized_keys")
}

fn is_system_path(p: &str) -> bool {
    let norm = normalize_path(p);
    ["/etc/", "/boot/", "/usr/", "/bin/", "/sbin/", "/lib/", "/lib64/", "/sys/", "/proc/"].iter().any(|d| norm.starts_with(d))
}

fn is_null_sink(p: &str) -> bool {
    matches!(p, "/dev/null" | "/dev/stdout" | "/dev/stderr" | "/dev/tty" | "NUL" | "$null")
}

fn is_disk_device(p: &str) -> bool {
    let norm = normalize_path(p);
    let Some(d) = norm.strip_prefix("/dev/") else { return false };
    ["sd", "hd", "vd", "xvd", "nvme", "mmcblk", "disk", "md", "dm-", "mapper/", "loop"].iter().any(|x| d.starts_with(x))
}

struct Flags {
    short: String,
    long: Vec<String>,
    operands: Vec<String>,
}

fn flags(args: &[Word]) -> Flags {
    let mut f = Flags { short: String::new(), long: vec![], operands: vec![] };
    let mut end = false;
    for a in args {
        let t = a.text.as_str();
        if end {
            f.operands.push(t.to_string());
        } else if t == "--" {
            end = true;
        } else if let Some(l) = t.strip_prefix("--") {
            f.long.push(l.to_ascii_lowercase());
        } else if t.len() > 1 && t.starts_with('-') && !t[1..].starts_with(|c: char| c.is_ascii_digit()) {
            f.short.push_str(&t[1..]);
        } else {
            f.operands.push(t.to_string());
        }
    }
    f
}

fn has_long(f: &Flags, names: &[&str]) -> bool {
    f.long.iter().any(|l| names.iter().any(|n| l == n || l.starts_with(&format!("{n}="))))
}

/// Span from the program word to the end of its last leading flag.
fn flag_span(sc: &Simple) -> Range<usize> {
    let mut end = sc.prog_end;
    for a in &sc.args {
        if a.text.starts_with('-') {
            end = a.range.end;
        } else {
            break;
        }
    }
    sc.start..end.max(sc.start)
}

fn mk(sev: Severity, reason: impl Into<String>, span: Range<usize>) -> Option<DangerInfo> {
    Some(DangerInfo { severity: sev, reason: reason.into(), span: Some(span) })
}

fn list(ops: &[String]) -> String {
    match ops.len() {
        0 => String::new(),
        1 => ops[0].clone(),
        n => format!("{} and {} more", ops[0], n - 1),
    }
}

fn assess_simple(src: &str, sc: &Simple, depth: u8) -> Option<DangerInfo> {
    let mut best: Option<DangerInfo> = None;
    let mut add = |d: DangerInfo| {
        if best.as_ref().is_none_or(|b| d.severity > b.severity) {
            best = Some(d);
        }
    };
    if let Some(d) = check_simple(src, sc, depth) {
        add(d);
    }
    if depth < MAX_WRAP_DEPTH {
        for extra in &sc.extra_cmds {
            if let Some(mut d) = assess_inner(extra, depth + 1) {
                d.span = Some(span_all(sc));
                add(d);
            }
        }
        if let Some(inner) = unwrap_wrapper(sc) {
            if let Some(mut d) = assess_inner(&inner, depth + 1) {
                d.span = Some(span_all(sc));
                add(d);
            }
        }
    }
    best
}

fn check_simple(src: &str, sc: &Simple, depth: u8) -> Option<DangerInfo> {
    let mut best: Option<DangerInfo> = None;
    let mut add = |d: Option<DangerInfo>| {
        if let Some(d) = d {
            if best.as_ref().is_none_or(|b| d.severity > b.severity) {
                best = Some(d);
            }
        }
    };
    // Redirections.
    for r in &sc.redirects {
        if is_disk_device(&r.target) {
            add(mk(Severity::Critical, format!("Writes directly to the disk device {}", r.target), r.range.clone()));
        } else if is_system_path(&r.target) {
            if r.append {
                add(mk(Severity::Caution, format!("Appends to the system file {}", r.target), r.range.clone()));
            } else {
                add(mk(Severity::High, format!("Overwrites the system file {}", r.target), r.range.clone()));
            }
        }
    }
    add(check_program(src, sc, depth));
    // Anything else run with sudo that isn't plainly read-only: a privileged write.
    if best.is_none() && sc.sudo && !sc.prog.is_empty() {
        // The command's own words (redirections judged separately; /dev/null is harmless).
        let mut cmd_text = src[sc.start..sc.prog_end].to_string();
        for a in &sc.args {
            cmd_text.push(' ');
            cmd_text.push_str(&src[a.range.clone()]);
        }
        let writes = sc.redirects.iter().any(|r| !is_null_sink(&r.target));
        if writes || !crate::ai::is_read_only(&cmd_text) {
            let target = written_path(sc);
            let reason = match target {
                Some(p) => format!("Uses sudo · writes {p}"),
                None => format!("Runs {} as root", sc.prog),
            };
            return mk(Severity::Caution, reason, flag_span(sc));
        }
    }
    best
}

/// The file a privileged command most likely writes (sed -i, tee, cp/mv/install dest, redirect).
fn written_path(sc: &Simple) -> Option<String> {
    if let Some(r) = sc.redirects.iter().find(|r| !is_null_sink(&r.target)) {
        return Some(r.target.clone());
    }
    let f = flags(&sc.args);
    match sc.prog.as_str() {
        "sed" | "perl" if f.short.contains('i') || has_long(&f, &["in-place"]) => f.operands.last().cloned(),
        "tee" | "cp" | "mv" | "install" | "ln" | "truncate" | "touch" | "chmod" | "chown" | "rm" => f.operands.last().cloned(),
        _ => None,
    }
}

fn check_program(src: &str, sc: &Simple, depth: u8) -> Option<DangerInfo> {
    let p = sc.prog.as_str();
    let pl = p.to_ascii_lowercase();
    let f = flags(&sc.args);
    let span = flag_span(sc);
    let sub = f.operands.first().map(|s| s.to_ascii_lowercase()).unwrap_or_default();
    match pl.as_str() {
        "rm" => {
            let rec = f.short.contains('r') || f.short.contains('R') || has_long(&f, &["recursive"]);
            let force = f.short.contains('f') || has_long(&f, &["force"]);
            if has_long(&f, &["no-preserve-root"]) {
                return mk(Severity::Critical, "Deletes everything, including the root filesystem", span);
            }
            let crit: Vec<String> = f.operands.iter().filter(|o| is_critical_path(o)).cloned().collect();
            if rec && !crit.is_empty() {
                return mk(Severity::Critical, format!("Recursively deletes {}", list(&crit)), span);
            }
            let crit_files: Vec<String> = f.operands.iter().filter(|o| is_critical_file(o)).cloned().collect();
            if !crit_files.is_empty() {
                return mk(Severity::High, format!("Deletes the critical system file {}", list(&crit_files)), span);
            }
            if !crit.is_empty() {
                return mk(Severity::High, format!("Deletes {}", list(&crit)), span);
            }
            if rec && force {
                return mk(Severity::High, format!("Recursively force-deletes {}", list(&f.operands)).trim_end().to_string(), span);
            }
            if rec {
                return mk(Severity::Caution, format!("Deletes the directory tree {}", list(&f.operands)).trim_end().to_string(), span);
            }
            if sc.sudo {
                return mk(Severity::Caution, format!("Deletes {} as root", list(&f.operands)), span);
            }
            None
        }
        "shred" | "wipefs" | "blkdiscard" => mk(Severity::High, format!("Irrecoverably wipes {}", list(&f.operands)), span),
        "mkswap" | "mke2fs" => mk(Severity::Critical, "Formats a disk or partition", span),
        _ if pl.starts_with("mkfs") => mk(Severity::Critical, "Formats a disk or partition", span),
        "dd" => {
            let of = sc.args.iter().find_map(|a| a.text.strip_prefix("of="))?;
            if is_disk_device(of) {
                mk(Severity::Critical, format!("Overwrites the disk device {of}"), span_to(sc, "of="))
            } else if is_system_path(of) {
                mk(Severity::High, format!("Overwrites the system file {of}"), span_to(sc, "of="))
            } else {
                None
            }
        }
        "fdisk" | "sfdisk" | "gdisk" | "sgdisk" | "parted" | "cfdisk" => {
            if f.short.contains('l') || has_long(&f, &["list"]) || (pl == "parted" && sc.args.iter().any(|a| a.text == "print")) {
                None
            } else {
                mk(Severity::High, "Changes the disk's partition table", span)
            }
        }
        "chmod" | "chown" | "chgrp" => {
            let rec = f.short.contains('R') || has_long(&f, &["recursive"]);
            let paths: Vec<String> = f.operands.iter().skip(1).cloned().collect();
            let mode = f.operands.first().cloned().unwrap_or_default();
            let crit = paths.iter().any(|o| is_critical_path(o));
            let wide = pl == "chmod" && (mode == "777" || mode == "0777" || mode == "000" || mode == "0000" || mode == "a+rwx" || mode == "o+w");
            if rec && crit {
                mk(Severity::Critical, format!("Recursively changes permissions/ownership of {}", list(&paths)), span)
            } else if wide && crit {
                mk(Severity::Critical, format!("Sets mode {mode} on {}", list(&paths)), span)
            } else if rec && (wide || pl != "chmod") {
                mk(Severity::High, format!("Recursively changes {} of {}", if pl == "chmod" { "permissions" } else { "ownership" }, list(&paths)), span)
            } else if wide && paths.iter().any(|p| is_system_path(p)) {
                mk(Severity::High, format!("Sets mode {mode} on {}", list(&paths)), span)
            } else {
                None
            }
        }
        "shutdown" | "reboot" | "halt" | "poweroff" => mk(Severity::High, "Shuts down or restarts the machine", span),
        "init" | "telinit" if matches!(sub.as_str(), "0" | "6") => mk(Severity::High, "Shuts down or restarts the machine", span),
        "systemctl" => {
            let sub_i = sc.args.iter().position(|a| !a.text.starts_with('-'));
            let sub = sub_i.map(|i| sc.args[i].text.to_ascii_lowercase()).unwrap_or_default();
            let units: Vec<String> = sub_i.map(|i| sc.args[i + 1..].iter().filter(|a| !a.text.starts_with('-')).map(|a| a.text.clone()).collect()).unwrap_or_default();
            match sub.as_str() {
                "poweroff" | "reboot" | "halt" | "kexec" | "rescue" | "emergency" => mk(Severity::High, "Shuts down or restarts the machine", span_through(sc, sub_i)),
                "stop" | "disable" | "mask" | "kill" => {
                    let remote = units.iter().any(|u| {
                        let u = u.to_ascii_lowercase();
                        u.starts_with("ssh") || u.starts_with("network") || u.starts_with("systemd-networkd")
                    });
                    let sev = if remote { Severity::High } else { Severity::Caution };
                    let why = if remote { " (may cut off remote access)" } else { "" };
                    mk(sev, format!("{}s {}{why}", cap(&sub), list(&units)), span_through(sc, sub_i))
                }
                _ => None,
            }
        }
        "kill" | "pkill" | "killall" => {
            if pl == "kill" && f.operands.iter().any(|o| o == "1" || o == "-1") {
                mk(Severity::Critical, "Kills init or every process", span)
            } else {
                None
            }
        }
        "truncate" => {
            let zero = sc.args.windows(2).any(|w| w[0].text == "-s" && w[1].text == "0") || sc.args.iter().any(|a| a.text == "-s0" || a.text == "--size=0");
            if zero {
                mk(Severity::High, format!("Empties {}", list(&f.operands.iter().filter(|o| *o != "0").cloned().collect::<Vec<_>>())), span)
            } else {
                None
            }
        }
        "crontab" if f.short.contains('r') => mk(Severity::High, "Removes all of the user's cron jobs", span),
        "userdel" | "deluser" | "groupdel" | "delgroup" => mk(Severity::High, format!("Deletes the account {}", list(&f.operands)), span),
        "passwd" if f.short.contains('d') || f.short.contains('l') => mk(Severity::Caution, "Changes an account's password state", span),
        "git" => {
            let sub_i = sc.args.iter().position(|a| !a.text.starts_with('-'));
            let sub = sub_i.map(|i| sc.args[i].text.as_str()).unwrap_or("");
            let rest = flags(sub_i.map(|i| &sc.args[i + 1..]).unwrap_or(&[]));
            let sp = span_through(sc, sub_i);
            match sub {
                "push" if has_long(&rest, &["force"]) || rest.short.contains('f') || rest.operands.iter().any(|o| o.starts_with('+')) => {
                    mk(Severity::High, "Force-push: overwrites the remote branch's history", sp)
                }
                "push" if has_long(&rest, &["force-with-lease", "mirror", "delete"]) || rest.short.contains('d') => {
                    mk(Severity::Caution, "Rewrites or deletes remote refs", sp)
                }
                "reset" if has_long(&rest, &["hard"]) => mk(Severity::High, "Discards uncommitted changes", sp),
                "clean" if rest.short.contains('f') || has_long(&rest, &["force"]) => mk(Severity::High, "Deletes untracked files", sp),
                "checkout" | "restore" if rest.operands.iter().any(|o| o == ".") => mk(Severity::Caution, "Discards local changes", sp),
                "branch" if rest.short.contains('D') => mk(Severity::Caution, "Force-deletes a branch", sp),
                _ => None,
            }
        }
        "docker" | "podman" => {
            let words: Vec<&str> = sc.args.iter().filter(|a| !a.text.starts_with('-')).map(|a| a.text.as_str()).collect();
            let all = sc.args.iter().any(|a| a.text == "-a" || a.text == "--all" || a.text == "-af" || a.text == "-fa");
            match words.as_slice() {
                ["system", "prune", ..] => mk(Severity::High, if all { "Deletes all unused images, containers and networks" } else { "Deletes unused containers and networks" }, span_all(sc)),
                ["volume", "prune", ..] | ["volume", "rm", ..] => mk(Severity::High, "Deletes Docker volumes and their data", span_all(sc)),
                ["image", "prune", ..] | ["container", "prune", ..] | ["network", "prune", ..] => mk(Severity::Caution, "Prunes unused Docker objects", span_all(sc)),
                ["rm", ..] | ["rmi", ..] if f.short.contains('f') => mk(Severity::Caution, "Force-removes containers or images", span_all(sc)),
                _ => None,
            }
        }
        "kubectl" | "oc" => match sub.as_str() {
            "delete" => mk(Severity::High, "Deletes Kubernetes resources", span_through(sc, sc.args.iter().position(|a| a.text == "delete"))),
            "drain" | "cordon" => mk(Severity::Caution, "Takes a node out of service", span),
            _ => None,
        },
        "helm" if sub == "uninstall" || sub == "delete" => mk(Severity::High, "Uninstalls a Helm release", span),
        "terraform" | "tofu" if sub == "destroy" => mk(Severity::High, "Destroys all managed infrastructure", span),
        "zpool" | "zfs" if sub == "destroy" => mk(Severity::Critical, "Destroys a ZFS pool or dataset", span),
        "lvremove" | "vgremove" | "pvremove" => mk(Severity::Critical, "Removes LVM volumes", span),
        "iptables" | "ip6tables" => {
            if f.short.contains('F') || f.short.contains('X') || has_long(&f, &["flush", "delete-chain"]) {
                mk(Severity::High, "Clears firewall rules", span)
            } else if sc.args.windows(2).any(|w| w[0].text == "-P" && w[1].text.eq_ignore_ascii_case("INPUT")) {
                mk(Severity::Caution, "Changes the default firewall policy", span)
            } else {
                None
            }
        }
        "nft" if sc.args.iter().any(|a| a.text == "flush") => mk(Severity::High, "Clears firewall rules", span),
        "ufw" if matches!(sub.as_str(), "reset" | "disable") => mk(Severity::High, "Resets or disables the firewall", span),
        "mv" => {
            let dest = f.operands.last().map(String::as_str).unwrap_or("");
            if dest == "/dev/null" {
                mk(Severity::High, "Moves files to /dev/null (deletes them)", span)
            } else if f.operands.len() >= 2 && f.operands[..f.operands.len() - 1].iter().any(|o| is_critical_path(o)) {
                mk(Severity::Critical, format!("Moves the system directory {}", list(&f.operands[..1])), span)
            } else {
                None
            }
        }
        "find" => {
            let root = f.operands.first().cloned().unwrap_or_default();
            if sc.args.iter().any(|a| a.text == "-delete") {
                let sev = if !root.is_empty() && is_critical_path(&root) { Severity::Critical } else { Severity::High };
                return mk(sev, format!("Deletes every file find matches{}", if root.is_empty() { String::new() } else { format!(" under {root}") }), span_all(sc));
            }
            let mut best: Option<DangerInfo> = None;
            let mut idx = 0;
            while idx < sc.args.len() {
                if matches!(sc.args[idx].text.as_str(), "-exec" | "-execdir" | "-ok" | "-okdir") {
                    let start = idx + 1;
                    let mut end = start;
                    while end < sc.args.len() && !matches!(sc.args[end].text.as_str(), ";" | "+") {
                        end += 1;
                    }
                    if start < end {
                        let sub_prog = basename(&sc.args[start].text).to_ascii_lowercase();
                        let found = if matches!(sub_prog.as_str(), "rm" | "shred" | "unlink" | "wipefs") {
                            let sev = if !root.is_empty() && is_critical_path(&root) { Severity::Critical } else { Severity::High };
                            mk(sev, format!("Deletes matched files via find -exec {sub_prog}"), span_all(sc))
                        } else if depth < MAX_WRAP_DEPTH {
                            simple(sc.args[start..end].to_vec(), vec![]).and_then(|sub_sc| {
                                assess_simple(src, &sub_sc, depth + 1).map(|mut d| {
                                    d.span = Some(span_all(sc));
                                    d
                                })
                            })
                        } else {
                            None
                        };
                        if let Some(d) = found {
                            if best.as_ref().is_none_or(|b| d.severity > b.severity) {
                                best = Some(d);
                            }
                        }
                    }
                    idx = end + 1;
                } else {
                    idx += 1;
                }
            }
            best
        }
        "rsync" if has_long(&f, &["delete", "delete-before", "delete-during", "delete-delay", "delete-after", "delete-excluded", "del", "remove-source-files"]) => {
            let dest = f.operands.last().cloned().unwrap_or_default();
            let sev = if !dest.is_empty() && is_critical_path(&dest) { Severity::Critical } else { Severity::High };
            mk(sev, format!("Syncs with --delete (removes files in {})", if dest.is_empty() { "destination" } else { dest.as_str() }), span_all(sc))
        }
        "tee" => {
            let mut best: Option<DangerInfo> = None;
            for o in &f.operands {
                let norm = normalize_path(o);
                let found = if is_disk_device(o) {
                    mk(Severity::Critical, format!("Writes directly to the disk device {o}"), span_all(sc))
                } else if norm.starts_with("/dev/") && !is_null_sink(&norm) {
                    mk(Severity::High, format!("Writes directly to device {o}"), span_all(sc))
                } else if is_critical_file(o) {
                    mk(Severity::High, format!("Overwrites the critical system file {o}"), span_all(sc))
                } else {
                    None
                };
                if let Some(d) = found {
                    if best.as_ref().is_none_or(|b| d.severity > b.severity) {
                        best = Some(d);
                    }
                }
            }
            best
        }
        "ip" => {
            let words: Vec<String> = sc.args.iter().filter(|a| !a.text.starts_with('-')).map(|a| a.text.to_ascii_lowercase()).collect();
            let obj = words.first().map(String::as_str).unwrap_or("");
            let act = words.get(1).map(String::as_str).unwrap_or("");
            if matches!(obj, "route" | "r" | "ro") && act == "flush" {
                mk(Severity::High, "Flushes the routing table (may cut off network access)", span_all(sc))
            } else if matches!(obj, "addr" | "address" | "a") && act == "flush" {
                mk(Severity::High, "Flushes IP addresses from an interface (may cut off network access)", span_all(sc))
            } else if matches!(obj, "link" | "l") && act == "set" && words[2..].iter().any(|w| w == "down") {
                mk(Severity::High, "Brings a network interface down (may cut off remote access)", span_all(sc))
            } else {
                None
            }
        }
        "apt" | "apt-get" | "yum" | "dnf" | "zypper" | "pacman" => {
            let rm = matches!(sub.as_str(), "remove" | "purge" | "autoremove" | "erase") || (pl == "pacman" && f.short.contains('R'));
            if rm {
                mk(Severity::Caution, format!("Removes packages {}", list(&f.operands[1.min(f.operands.len())..])).trim_end().to_string(), span_all(sc))
            } else {
                None
            }
        }
        // ---- PowerShell / Windows
        "pwsh" | "powershell" => {
            let mut i = 0;
            while i < sc.args.len() {
                let t = sc.args[i].text.to_ascii_lowercase();
                if t == "--" {
                    break;
                }
                if is_ps_encoded_flag(&t) {
                    if let Some(payload) = sc.args.get(i + 1) {
                        if depth < MAX_WRAP_DEPTH {
                            if let Some(decoded) = decode_ps_encoded_command(&payload.text) {
                                if let Some(mut d) = assess_inner(&decoded, depth + 1) {
                                    if d.severity < Severity::High {
                                        d.severity = Severity::High;
                                    }
                                    d.span = Some(span_all(sc));
                                    return Some(d);
                                }
                            }
                        }
                    }
                    return mk(Severity::High, "Runs an encoded PowerShell command (-EncodedCommand)", span_all(sc));
                }
                if is_ps_command_flag(&t) || is_ps_file_flag(&t) {
                    break;
                }
                if is_ps_value_flag(&t) {
                    i += 2;
                } else if t.starts_with('-') || (t.starts_with('/') && t.len() > 1 && !t[1..].contains('/') && !t.contains('\\')) {
                    i += 1;
                } else {
                    break;
                }
            }
            None
        }
        "remove-item" | "ri" | "del" | "erase" | "rd" | "rmdir" => {
            let rec = sc.args.iter().any(|a| {
                let t = a.text.to_ascii_lowercase();
                t.starts_with("-r") && "-recurse".starts_with(&t) || t == "/s"
            });
            if rec {
                let win_flag = |o: &str| o.len() == 2 && o.starts_with('/') && o.as_bytes()[1].is_ascii_alphabetic();
                let targets: Vec<String> = f.operands.iter().filter(|o| !win_flag(o)).cloned().collect();
                let crit: Vec<String> = targets.iter().filter(|o| is_critical_path(o)).cloned().collect();
                if !crit.is_empty() {
                    mk(Severity::Critical, format!("Recursively deletes {}", list(&crit)), span)
                } else {
                    mk(Severity::High, format!("Recursively deletes {}", list(&targets)).trim_end().to_string(), span)
                }
            } else {
                None
            }
        }
        "format-volume" | "clear-disk" | "initialize-disk" | "remove-partition" | "diskpart" => mk(Severity::Critical, "Erases a disk or volume", span),
        "format" if f.operands.iter().any(|o| o.len() == 2 && o.ends_with(':')) => mk(Severity::Critical, "Formats a drive", span),
        "stop-computer" | "restart-computer" => mk(Severity::High, "Shuts down or restarts the machine", span),
        "vssadmin" if f.operands.len() >= 2 && f.operands[0].eq_ignore_ascii_case("delete") && f.operands[1].eq_ignore_ascii_case("shadows") => {
            mk(Severity::Critical, "Deletes Windows Volume Shadow Copies", span_all(sc))
        }
        "reg" if sub == "delete" => mk(Severity::High, format!("Deletes Windows registry entry {}", list(&f.operands[1.min(f.operands.len())..])).trim_end().to_string(), span_all(sc)),
        _ => None,
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn span_through(sc: &Simple, idx: Option<usize>) -> Range<usize> {
    match idx {
        Some(i) => sc.start..sc.args[i].range.end,
        None => sc.start..sc.prog_end,
    }
}

fn span_all(sc: &Simple) -> Range<usize> {
    sc.start..sc.end
}

fn span_to(sc: &Simple, prefix: &str) -> Range<usize> {
    match sc.args.iter().find(|a| a.text.starts_with(prefix)) {
        Some(a) => sc.start..a.range.end,
        None => flag_span(sc),
    }
}

/// `name(){ name|name& };name` with any spacing.
fn fork_bomb(cmd: &str) -> Option<Range<usize>> {
    let squashed: String = cmd.chars().filter(|c| !c.is_whitespace()).collect();
    let i = squashed.find("(){")?;
    let name: String = squashed[..i].chars().rev().take_while(|c| !matches!(c, ';' | '&' | '|' | '\n')).collect::<Vec<_>>().into_iter().rev().collect();
    let name = name.trim_start_matches("function");
    if name.is_empty() {
        return None;
    }
    let body = &squashed[i + 3..];
    if body.starts_with(&format!("{name}|{name}&")) {
        return Some(0..cmd.len());
    }
    None
}

/// Finds `needle` in `hay` at word boundaries (both lowercase).
fn find_words(hay: &str, needle: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let at = from + i;
        let before = hay[..at].chars().next_back();
        let after = hay[at + needle.len()..].chars().next();
        let ok = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '-');
        if ok(before) && ok(after) {
            return Some(at);
        }
        from = at + needle.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sev(c: &str) -> Option<Severity> {
        assess(c).map(|d| d.severity)
    }

    #[test]
    fn rm_variants() {
        for c in [
            "rm -rf build",
            "rm -fr build",
            "rm -Rf build",
            "rm -r -f build",
            "rm -f -R build",
            "rm --recursive --force build",
            "sudo rm -rf /var/lib/x",
            "sudo -u root rm --force -r /var/lib/x",
            "/bin/rm -rf build",
            "find . -name '*.o' | xargs rm -rf",
        ] {
            assert_eq!(sev(c), Some(Severity::High), "{c}");
        }
        for c in ["rm -rf /", "rm -rf /*", "sudo rm -rf ~", "rm -r /etc", "rm -rf --no-preserve-root /", "cd /tmp && rm -rf ."] {
            assert_eq!(sev(c), Some(Severity::Critical), "{c}");
        }
        assert_eq!(sev("rm file.txt"), None);
        assert_eq!(sev("rm -r build"), Some(Severity::Caution));
    }

    #[test]
    fn disks_and_filesystems() {
        assert_eq!(sev("mkfs.ext4 /dev/sdb1"), Some(Severity::Critical));
        assert_eq!(sev("sudo mkfs -t xfs /dev/nvme0n1"), Some(Severity::Critical));
        assert_eq!(sev("dd if=/dev/zero of=/dev/sda bs=1M"), Some(Severity::Critical));
        assert_eq!(sev("dd if=disk.img of=backup.img"), None);
        assert_eq!(sev("echo hi > /dev/sda"), Some(Severity::Critical));
        assert_eq!(sev("cat x >/dev/nvme0n1"), Some(Severity::Critical));
        assert_eq!(sev("echo hi > /dev/null"), None);
        assert_eq!(sev("ls 2>/dev/null"), None);
        assert_eq!(sev("fdisk -l"), None);
        assert_eq!(sev("sudo fdisk /dev/sda"), Some(Severity::High));
        assert_eq!(sev("wipefs -a /dev/sdb"), Some(Severity::High));
        assert_eq!(sev("zpool destroy tank"), Some(Severity::Critical));
    }

    #[test]
    fn permissions() {
        assert_eq!(sev("chmod -R 777 /"), Some(Severity::Critical));
        assert_eq!(sev("sudo chmod -R 777 /var"), Some(Severity::Critical));
        assert_eq!(sev("chmod -R 777 ./public"), Some(Severity::High));
        assert_eq!(sev("chmod 644 notes.txt"), None);
        assert_eq!(sev("chmod +x run.sh"), None);
        assert_eq!(sev("chown -R www-data:www-data /srv/app/uploads"), Some(Severity::High));
    }

    #[test]
    fn fork_bombs_and_piped_scripts() {
        assert_eq!(sev(":(){ :|:& };:"), Some(Severity::Critical));
        assert_eq!(sev(":(){:|:&};:"), Some(Severity::Critical));
        assert_eq!(sev("bomb() { bomb | bomb & }; bomb"), Some(Severity::Critical));
        assert_eq!(sev("curl -fsSL https://get.example.sh | sh"), Some(Severity::High));
        assert_eq!(sev("wget -qO- https://x.io/install | sudo bash"), Some(Severity::High));
        assert_eq!(sev("bash <(curl -s https://x.io/i.sh)"), Some(Severity::High));
        assert_eq!(sev("sh -c \"$(curl -fsSL https://x.io/i.sh)\""), Some(Severity::High));
        assert_eq!(sev("curl -s https://api.example.com | jq .name"), None);
    }

    #[test]
    fn system_state() {
        assert_eq!(sev("sudo reboot"), Some(Severity::High));
        assert_eq!(sev("shutdown -h now"), Some(Severity::High));
        assert_eq!(sev("systemctl poweroff"), Some(Severity::High));
        assert_eq!(sev("sudo systemctl stop sshd"), Some(Severity::High));
        assert_eq!(sev("sudo systemctl stop nginx"), Some(Severity::Caution));
        assert_eq!(sev("systemctl status nginx"), None);
        assert_eq!(sev("kill -9 1"), Some(Severity::Critical));
        assert_eq!(sev("kill -9 4242"), None);
        assert_eq!(sev("crontab -r"), Some(Severity::High));
        assert_eq!(sev("crontab -l"), None);
        assert_eq!(sev("sudo userdel bob"), Some(Severity::High));
        assert_eq!(sev("truncate -s 0 /var/log/syslog"), Some(Severity::High));
        assert_eq!(sev("iptables -F"), Some(Severity::High));
        assert_eq!(sev("iptables -L -n"), None);
        assert_eq!(sev("echo x > /etc/hosts"), Some(Severity::High));
        assert_eq!(sev("echo x >> /etc/hosts"), Some(Severity::Caution));
    }

    #[test]
    fn dev_tools() {
        assert_eq!(sev("git push --force origin main"), Some(Severity::High));
        assert_eq!(sev("git push -f"), Some(Severity::High));
        assert_eq!(sev("git push origin main"), None);
        assert_eq!(sev("git reset --hard HEAD~1"), Some(Severity::High));
        assert_eq!(sev("git clean -fdx"), Some(Severity::High));
        assert_eq!(sev("git status"), None);
        assert_eq!(sev("docker system prune -a"), Some(Severity::High));
        assert_eq!(sev("docker ps -a"), None);
        assert_eq!(sev("kubectl delete pod web-1"), Some(Severity::High));
        assert_eq!(sev("kubectl get pods"), None);
        assert_eq!(sev("psql -c 'DROP DATABASE prod;'"), Some(Severity::High));
        assert_eq!(sev("terraform destroy"), Some(Severity::High));
    }

    #[test]
    fn powershell() {
        assert_eq!(sev("Remove-Item -Recurse -Force .\\build"), Some(Severity::High));
        assert_eq!(sev("Remove-Item C:\\Windows -Recurse"), Some(Severity::Critical));
        assert_eq!(sev("Remove-Item notes.txt"), None);
        assert_eq!(sev("Format-Volume -DriveLetter D"), Some(Severity::Critical));
        assert_eq!(sev("format D:"), Some(Severity::Critical));
    }

    #[test]
    fn privileged_writes() {
        let d = assess("sudo sed -i 's/8080/9090/' /etc/xo-proxy/config.toml").unwrap();
        assert_eq!(d.severity, Severity::Caution);
        assert!(d.reason.contains("/etc/xo-proxy/config.toml"), "{}", d.reason);
        assert_eq!(sev("echo 'x' | sudo tee /etc/motd"), Some(Severity::Caution));
        assert_eq!(sev("sudo apt-get install -y nginx"), Some(Severity::Caution));
        assert_eq!(sev("sudo ls /root"), None);
        assert_eq!(sev("sudo cat /var/log/auth.log"), None);
        assert_eq!(sev("sudo du -xh --max-depth=1 / 2>/dev/null | sort -rh | head -n 10"), None);
        assert_eq!(sev("sudo ss -ltnp 'sport = :443'"), None);
        let d = assess("sudo cat /etc/shadow > /tmp/s").unwrap();
        assert!(d.reason.contains("/tmp/s"), "{}", d.reason);
    }

    #[test]
    fn no_false_positives() {
        for c in [
            "kubectl get pods --format json",
            "docker inspect --format '{{.State}}' web",
            "grep -r halt /var/log",
            "echo 'rm -rf /' > notes.txt",
            "git log --format=%H",
            "ls -la",
            "cat /etc/hosts",
            "echo reboot later",
            "journalctl -u nginx --since today",
            "npm run format",
            "cargo fmt",
            "ps aux | grep shutdown",
            "systemctl list-units --type=service",
            "df -h && free -m",
            "tail -n 50 /var/log/syslog 2>&1",
            "ls > out.txt",
        ] {
            assert_eq!(assess(c), None, "{c}");
        }
    }

    #[test]
    fn exe_suffix_is_utf8_safe() {
        assert_eq!(basename(r"C:\Windows\System32\cmd.EXE"), "cmd");
        assert_eq!(basename("/mnt/c/tools/rm.exe"), "rm");
        assert_eq!(basename("exe"), "exe");
        assert_eq!(basename(""), "");
        // The last four bytes start inside a character: 2-, 3- and 4-byte ones.
        for w in ["éabc", "日本", "a日ab", "😀abc", "x😀", "é"] {
            assert_eq!(basename(w), w);
            assert_eq!(assess(w), None, "{w}");
        }
        assert_eq!(basename("日本.exe"), "日本");
        assert_eq!(basename("😀.ExE"), "😀");
        assert!(assess("rm.exe -rf / 日本").is_some());
    }

    #[test]
    fn span_points_at_risky_part() {
        let c = "cd /srv && sudo rm -rf old";
        let d = assess(c).unwrap();
        assert_eq!(&c[d.span.unwrap()], "rm -rf");
    }

    #[test]
    fn shell_wrappers_inspect_inner_without_false_positives() {
        // Benign inner commands MUST return None (never annoy safe mode!).
        for benign in [
            r#"bash -c "ls -la""#,
            r#"bash -c "echo hi""#,
            r#"sh -c "df -h && free -m""#,
            r#"zsh -lc "git status""#,
            r#"dash -c "cat /etc/hosts""#,
            r#"eval "echo hello""#,
            r#"su - deploy -c "ls -la""#,
            r#"pwsh -c "Get-ChildItem""#,
            r#"bash -c 'sh -c "echo nested ok"'"#,
        ] {
            assert_eq!(assess(benign), None, "false positive on benign wrapper: {benign}");
        }

        // Destructive inner commands MUST be caught.
        for bad in [
            r#"bash -c "rm -rf /""#,
            r#"sh -c "rm -rf /""#,
            r#"zsh -lc "rm -rf /""#,
            r#"dash -e -c "rm -rf /""#,
            r#"eval "rm -rf /""#,
            r#"su -c "rm -rf /""#,
            r#"su - root -c "rm -rf /""#,
            r#"su --command="rm -rf /""#,
            r#"pwsh -c "Remove-Item -Recurse C:/Windows""#,
            r#"bash -c 'sh -c "eval \"rm -rf /\""'"#,
        ] {
            let d = assess(bad).unwrap_or_else(|| panic!("missed wrapped danger: {bad}"));
            assert_eq!(d.severity, Severity::Critical, "{bad}: {d:?}");
            if let Some(sp) = d.span {
                assert!(bad.is_char_boundary(sp.start) && bad.is_char_boundary(sp.end) && sp.end <= bad.len(), "{bad}: {sp:?}");
            }
        }
    }

    #[test]
    fn command_substitutions_inside_double_quotes() {
        // Benign substitutions MUST stay None.
        assert_eq!(assess(r#"echo "$(date)""#), None);
        assert_eq!(assess("echo \"`hostname`\""), None);
        assert_eq!(assess(r#"echo '$(rm -rf /)'"#), None);
        assert_eq!(assess(r#"echo "\$(rm -rf /)""#), None);

        // Destructive substitutions inside double quotes MUST be caught.
        assert_eq!(sev(r#"echo "$(rm -rf /)""#), Some(Severity::Critical));
        assert_eq!(sev("echo \"`rm -rf /`\""), Some(Severity::Critical));
        assert_eq!(sev(r#"echo "prefix $(rm -rf /var/lib/x) suffix""#), Some(Severity::High));
        assert_eq!(sev(r#"echo "$(echo "$(rm -rf /)")""#), Some(Severity::Critical));
    }

    #[test]
    fn prefix_flag_arguments_cannot_bypass() {
        assert_eq!(sev("sudo -D /tmp rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("sudo --chdir /tmp rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("sudo -R /mnt rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("sudo -T 30 rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("env -u HOME rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("env -C /tmp rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev(r#"env -S "rm -rf /""#), Some(Severity::Critical));
        assert_eq!(sev(r#"env -S "FOO=1" rm -rf /"#), Some(Severity::Critical));
        assert_eq!(sev("timeout -k 5 10 rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("timeout -s KILL 10 rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("stdbuf -i 0 -o 0 -e L rm -rf /"), Some(Severity::Critical));
        assert_eq!(sev("xargs -a list.txt rm -rf"), Some(Severity::High));
        assert_eq!(sev("xargs --max-args 1 rm -rf"), Some(Severity::High));
        assert_eq!(sev("xargs --replace {} rm -rf {}"), Some(Severity::High));
        // Benign prefixed commands stay None.
        assert_eq!(assess("env -u FOO ls -la"), None);
        assert_eq!(assess("timeout -k 5 10 echo ok"), None);
        assert_eq!(assess("stdbuf -o L grep error /var/log/syslog"), None);
        assert_eq!(assess("xargs -a list.txt echo"), None);
    }

    #[test]
    fn newly_added_destructive_operations_and_path_normalization() {
        // Non-recursive rm on critical system files.
        for c in ["rm /etc/passwd", "rm /etc/shadow", "rm /etc/sudoers", "rm ~/.ssh/authorized_keys", "rm /tmp/../etc/passwd"] {
            assert_eq!(sev(c), Some(Severity::High), "{c}");
        }
        // Path normalization & case-insensitive Windows critical paths.
        assert_eq!(sev("rm -rf /tmp/.."), Some(Severity::Critical));
        assert_eq!(sev("rm -rf /etc/foo/.."), Some(Severity::Critical));
        assert_eq!(sev("Remove-Item -Recurse c:\\windows"), Some(Severity::Critical));
        assert_eq!(sev("Remove-Item -Recurse C:/Windows"), Some(Severity::Critical));
        assert_eq!(sev("Remove-Item -Recurse C:/Windows/System32/.."), Some(Severity::Critical));
        // rsync --delete vs normal rsync.
        assert_eq!(sev("rsync -av --delete src/ dst/"), Some(Severity::High));
        assert_eq!(sev("rsync -av --delete src/ /etc"), Some(Severity::Critical));
        assert_eq!(assess("rsync -av src/ dst/"), None);
        // find -exec rm vs benign find -exec.
        assert_eq!(sev(r"find /tmp -name '*.log' -exec rm {} \;"), Some(Severity::High));
        assert_eq!(sev("find / -exec rm -rf {} +"), Some(Severity::Critical));
        assert_eq!(assess(r"find . -name '*.rs' -exec grep foo {} +"), None);
        // tee to /dev/... or /etc/sudoers vs /dev/null.
        assert_eq!(sev("echo x | tee /dev/sda"), Some(Severity::Critical));
        assert_eq!(sev("echo x | tee /dev/mem"), Some(Severity::High));
        assert_eq!(sev("echo 'ALL ALL=(ALL) NOPASSWD:ALL' | tee /etc/sudoers"), Some(Severity::High));
        assert_eq!(assess("echo x | tee /dev/null"), None);
        // ip route flush / ip link set ... down vs read-only ip.
        assert_eq!(sev("ip route flush table main"), Some(Severity::High));
        assert_eq!(sev("ip link set eth0 down"), Some(Severity::High));
        assert_eq!(assess("ip route show"), None);
        assert_eq!(assess("ip link show eth0"), None);
        // Windows vssadmin & reg delete vs reg query.
        assert_eq!(sev("vssadmin delete shadows /all /quiet"), Some(Severity::Critical));
        assert_eq!(sev(r"reg delete HKLM\Software\Test /f"), Some(Severity::High));
        assert_eq!(assess(r"reg query HKLM\Software\Test"), None);
    }

    #[test]
    fn bash_value_taking_options_cannot_bypass_wrapper_unwrap() {
        for bad in [
            r#"bash -O extglob -c "rm -rf /""#,
            r#"bash +O extglob -c "rm -rf /""#,
            r#"bash --rcfile /tmp/rc -c "rm -rf /""#,
            r#"bash --init-file /tmp/init -c "rm -rf /""#,
            r#"bash +e -O globstar -c "rm -rf /""#,
            r#"bash -eO extglob -c "rm -rf /""#,
        ] {
            assert_eq!(sev(bad), Some(Severity::Critical), "missed bash wrapper: {bad}");
        }
        assert_eq!(assess(r#"bash -O extglob -c "ls -la""#), None);
        assert_eq!(assess(r#"bash --rcfile /tmp/rc -c "echo ok""#), None);
    }

    #[test]
    fn env_attached_and_clustered_split_string() {
        for bad in [
            "env -S'rm -rf /'",
            r#"env -S"rm -rf /""#,
            "env -iS'rm -rf /'",
            "env -iS 'rm -rf /'",
            "env -i -S'rm -rf /'",
            "env --split-string='rm -rf /'",
        ] {
            assert_eq!(sev(bad), Some(Severity::Critical), "missed env -S: {bad}");
        }
        assert_eq!(assess("env -S'echo ok'"), None);
        assert_eq!(assess("env -iS'ls -la'"), None);
        assert_eq!(assess("env -uSECRET ls -la"), None);
        assert_eq!(sev("env -uSECRET rm -rf /"), Some(Severity::Critical));
    }

    #[test]
    fn find_exec_and_pwsh_preserve_quoting() {
        assert_eq!(sev(r#"find / -exec sh -c 'rm -rf "$0"' {} \;"#), Some(Severity::High));
        assert_eq!(sev(r#"find / -exec bash -c 'rm -rf /' {} \;"#), Some(Severity::Critical));
        assert_eq!(sev(r#"find / -exec env -S'rm -rf /' {} \;"#), Some(Severity::Critical));
        assert_eq!(assess(r#"find / -exec sh -c 'echo "$0"' {} \;"#), None);
        assert_eq!(sev(r#"pwsh -c sh -c 'rm -rf "$0"'"#), Some(Severity::High));
        assert_eq!(sev(r#"pwsh -c Remove-Item -Recurse "C:\Program Files""#), Some(Severity::Critical));
    }

    #[test]
    fn windows_powershell_and_cmd_wrappers() {
        fn ps_b64(cmd: &str) -> String {
            let bytes: Vec<u8> = cmd.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
            data_encoding::BASE64.encode(&bytes)
        }

        // Positional -Command in PowerShell / pwsh.
        assert_eq!(sev(r#"powershell "Remove-Item -Recurse C:\Windows""#), Some(Severity::Critical));
        assert_eq!(sev(r#"powershell "Remove-Item -Recurse C:\Windows\System32""#), Some(Severity::Critical));
        assert_eq!(sev(r#"powershell.exe -NoProfile -ExecutionPolicy Bypass "Remove-Item -Recurse C:\Windows""#), Some(Severity::Critical));
        assert_eq!(sev(r#"pwsh -NoProfile "Remove-Item -Recurse ./build""#), Some(Severity::High));
        assert_eq!(assess(r#"powershell "Get-Process""#), None);
        assert_eq!(assess(r#"powershell -File C:\scripts\build.ps1"#), None);

        // -EncodedCommand / -e / -ec: decoded assessment + High floor.
        let crit_b64 = ps_b64(r"Remove-Item -Recurse C:\Windows");
        assert_eq!(sev(&format!("powershell -EncodedCommand {crit_b64}")), Some(Severity::Critical));
        assert_eq!(sev(&format!("powershell -NoProfile -ec {crit_b64}")), Some(Severity::Critical));
        assert_eq!(sev(&format!("pwsh -e {crit_b64}")), Some(Severity::Critical));
        let benign_b64 = ps_b64("Write-Host hello");
        assert_eq!(sev(&format!("powershell -e {benign_b64}")), Some(Severity::High));
        assert_eq!(sev("powershell -ec not-valid-base64!!!"), Some(Severity::High));

        // cmd /c and cmd /k (quoted, unquoted, attached, and with leading switches).
        assert_eq!(sev(r#"cmd /c "rd /s /q C:\Windows""#), Some(Severity::Critical));
        assert_eq!(sev(r#"cmd /c "rd /s /q C:\Windows\System32""#), Some(Severity::Critical));
        assert_eq!(sev(r#"cmd /s /c "rd /s /q C:\Windows""#), Some(Severity::Critical));
        assert_eq!(sev(r#"cmd /c rd /s /q C:\Windows"#), Some(Severity::Critical));
        assert_eq!(sev(r#"cmd /c"rd /s /q C:\Windows""#), Some(Severity::Critical));
        assert_eq!(sev(r#"CMD.EXE /k "format D:""#), Some(Severity::Critical));
        assert_eq!(sev(r#"cmd /c "rd /s /q .\build""#), Some(Severity::High));
        assert_eq!(assess(r#"cmd /c "dir""#), None);
        assert_eq!(assess(r#"cmd /k "echo ok""#), None);
    }

    #[test]
    fn control_characters_and_carriage_return_injection() {
        // Carriage return splits commands just like newline.
        assert_eq!(sev("y\rrm -rf ~"), Some(Severity::Critical));
        assert!(is_destructive("y\rrm -rf ~"));
        assert_eq!(sev("echo hi\rrm -rf /var/lib/x"), Some(Severity::High));
        // Benign CRLF and tabs are still allowed.
        assert_eq!(assess("ls -la\r\necho ok"), None);
        assert_eq!(assess("echo\thello"), None);
        // Terminal-editing and escape control characters are flagged as High.
        for bad in ["ls\x15rm -rf /", "ls\x7f\x7frm -rf /", "ls\x08\x08rm -rf /", "ls\x1b[2Krm -rf /", "ls\x00rm -rf /"] {
            let d = assess(bad).unwrap_or_else(|| panic!("missed control-char injection: {bad:?}"));
            assert!(d.severity >= Severity::High, "{bad:?}: {d:?}");
            assert!(is_destructive(bad), "{bad:?}");
            if let Some(sp) = d.span {
                assert!(bad.is_char_boundary(sp.start) && bad.is_char_boundary(sp.end) && sp.end <= bad.len(), "{bad:?}: {sp:?}");
            }
        }
    }
}
