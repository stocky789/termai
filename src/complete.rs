//! Live command completion (Warp/Fig style), the pure part: a shell-aware tokenizer
//! (POSIX shells, PowerShell, cmd), a walk through the command's spec (cmdspec.rs)
//! that works out what the word at the caret is (command, subcommand, option, an
//! option's value or a positional of some kind), the candidates for it (specs,
//! history, folders, dynamic lists, recent folders) and fuzzy ranking.
//!
//! Nothing here touches the disk or the network: listings and dynamic lists come in
//! through [`Sources`], and what was missing goes back out as [`Want`]s, which
//! completer.rs fetches off the UI thread.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::OnceLock;

use crate::cmdspec::{self, Arg, ArgKind, Opt, Shell, Spec};
use crate::vault::{Host, RecentDir};

// =====================================================================
// Tokenizer
// =====================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    Word,
    /// A command separator or grouping: `|` `||` `&&` `;` `&` `(` `)` `$(` (and `{` `}` in PowerShell).
    Sep,
    /// `>` `>>` `<` `2>` `&>` …: the next word is a path.
    Redirect,
    /// `2>&1`, `<<`, `<<<` …: the next word is not a path (or there is none).
    Other,
}

#[derive(Debug, Clone)]
pub struct Tok {
    pub kind: TokKind,
    /// Words: the value with quotes and escapes removed. Others: the operator.
    pub text: String,
    /// Byte range in the input.
    pub start: usize,
    pub end: usize,
}

/// Splits a command line into words and operators, the way `shell` reads it.
pub fn tokenize(s: &str, shell: Shell) -> Vec<Tok> {
    let b: Vec<(usize, char)> = s.char_indices().collect();
    let n = b.len();
    let at = |i: usize| if i < n { b[i].0 } else { s.len() };
    let ch = |i: usize| if i < n { Some(b[i].1) } else { None };
    let esc = match shell {
        Shell::Posix => '\\',
        Shell::PowerShell => '`',
        Shell::Cmd => '^',
    };
    let is_sep = |c: char| match shell {
        Shell::Posix => matches!(c, '|' | ';' | '&' | '(' | ')' | '`'),
        Shell::PowerShell => matches!(c, '|' | ';' | '&' | '(' | ')' | '{' | '}'),
        Shell::Cmd => matches!(c, '|' | '&' | '(' | ')'),
    };
    let mut out = vec![];
    let tok = |kind, from: usize, to: usize| Tok { kind, text: s[at(from)..at(to)].to_string(), start: at(from), end: at(to) };
    let mut i = 0;
    while i < n {
        let c = b[i].1;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let next = ch(i + 1);
        // Two-character separators.
        if (c == '|' && next == Some('|')) || (c == '&' && next == Some('&')) || (shell != Shell::Cmd && c == '$' && next == Some('(')) {
            out.push(tok(TokKind::Sep, i, i + 2));
            i += 2;
            continue;
        }
        // Redirections: [n]> [n]>> < &> *> (PowerShell), then &n / &- duplications.
        let mut j = i;
        while j < n && b[j].1.is_ascii_digit() {
            j += 1;
        }
        let star = shell == Shell::PowerShell && c == '*' && next == Some('>');
        let amp = shell == Shell::Posix && c == '&' && next == Some('>');
        if star || amp {
            j = i + 1;
        }
        if j < n && (b[j].1 == '>' || b[j].1 == '<') && (j == i || star || amp || b[i].1.is_ascii_digit()) {
            let op = b[j].1;
            let mut k = j + 1;
            let mut kind = TokKind::Redirect;
            if ch(k) == Some(op) {
                k += 1;
                if op == '<' {
                    kind = TokKind::Other; // here-doc
                    if ch(k) == Some('<') {
                        k += 1;
                    }
                }
            } else if op == '>' && ch(k) == Some('|') {
                k += 1;
            }
            if ch(k) == Some('&') {
                k += 1;
                while matches!(ch(k), Some(d) if d.is_ascii_digit() || d == '-') {
                    k += 1;
                }
                kind = TokKind::Other;
            }
            out.push(tok(kind, i, k));
            i = k;
            continue;
        }
        if is_sep(c) {
            out.push(tok(TokKind::Sep, i, i + 1));
            i += 1;
            continue;
        }
        // A word: runs of plain text, quoted strings and escapes.
        let start = i;
        let mut text = String::new();
        while i < n {
            let c = b[i].1;
            if c.is_whitespace() || is_sep(c) || c == '<' || c == '>' {
                break;
            }
            if shell != Shell::Cmd && c == '$' && ch(i + 1) == Some('(') {
                break;
            }
            if c == '\'' && shell != Shell::Cmd {
                i += 1;
                loop {
                    match ch(i) {
                        None => break,
                        // PowerShell: '' inside single quotes is one quote.
                        Some('\'') if shell == Shell::PowerShell && ch(i + 1) == Some('\'') => {
                            text.push('\'');
                            i += 2;
                        }
                        Some('\'') => {
                            i += 1;
                            break;
                        }
                        Some(d) => {
                            text.push(d);
                            i += 1;
                        }
                    }
                }
                continue;
            }
            if c == '"' {
                i += 1;
                loop {
                    match ch(i) {
                        None => break,
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some(d) if d == esc && shell != Shell::Cmd && i + 1 < n && (shell == Shell::PowerShell || matches!(b[i + 1].1, '"' | '\\' | '$' | '`')) => {
                            text.push(b[i + 1].1);
                            i += 2;
                        }
                        Some(d) => {
                            text.push(d);
                            i += 1;
                        }
                    }
                }
                continue;
            }
            if c == esc {
                if let Some(d) = ch(i + 1) {
                    text.push(d);
                }
                i += 2;
                continue;
            }
            text.push(c);
            i += 1;
        }
        out.push(Tok { kind: TokKind::Word, text, start: at(start), end: at(i.min(n)) });
    }
    out
}

// =====================================================================
// What the word at the caret is
// =====================================================================

#[derive(Debug, Clone)]
pub enum Expect {
    Nothing,
    Command,
    /// An option of these specs (the innermost subcommand first); `used` are options already given.
    Option { chain: Vec<&'static Spec>, used: Vec<String> },
    /// The value of `opt`.
    OptionArg { opt: &'static Opt, arg: &'static Arg },
    /// A positional word: a subcommand of `spec` (when `subs`), and/or `arg`.
    Positional { spec: &'static Spec, subs: bool, arg: Option<&'static Arg> },
    /// A word of a command with no spec, or a redirection target.
    Path,
}

#[derive(Debug, Clone)]
pub struct Ctx {
    pub expect: Expect,
    /// The word at the caret, unquoted, up to the caret.
    pub word: String,
    /// The bytes a chosen item replaces (the whole word at the caret).
    pub replace: Range<usize>,
    /// The command after wrappers (`sudo git …` → "git"), as typed.
    pub command: String,
    /// The command's spec name (resolved alias: `gci` → "Get-ChildItem").
    pub spec_name: String,
}

/// Wrappers we know even when the spec database doesn't mark them: (name, options
/// that take a value, positionals before the command).
const WRAPPERS: &[(&str, &[&str], usize)] = &[
    ("sudo", &["-u", "-g", "-h", "-p", "-C", "-D", "-U", "-r", "-t"], 0),
    ("doas", &["-u", "-C"], 0),
    ("env", &["-u", "-C", "-S"], 0),
    ("time", &["-f", "-o"], 0),
    ("watch", &["-n", "-d"], 0),
    ("xargs", &["-I", "-n", "-P", "-d", "-L", "-s", "-E", "-a"], 0),
    ("nohup", &[], 0),
    ("nice", &["-n"], 0),
    ("ionice", &["-c", "-n"], 0),
    ("timeout", &["-s", "-k"], 1),
    ("exec", &[], 0),
    ("command", &[], 0),
    ("builtin", &[], 0),
    ("stdbuf", &["-i", "-o", "-e"], 0),
    ("strace", &["-e", "-o", "-p", "-s"], 0),
];

/// Commands whose argument is a folder to go to (the `cd` extras: recent folders, jumps).
const CD_LIKE: &[&str] = &["cd", "chdir", "pushd", "sl", "set-location", "z"];

fn basename(w: &str) -> &str {
    w.rsplit(['/', '\\']).next().unwrap_or(w)
}

fn is_assignment(w: &str) -> bool {
    match w.split_once('=') {
        Some((k, _)) => !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()),
        None => false,
    }
}

/// Whether `w` is written as an option in this shell (POSIX `-x`, PowerShell `-Name`,
/// cmd `/X`; PowerShell takes `/X` too for programs whose specs use it).
fn looks_like_option(w: &str, shell: Shell, slash_opts: bool) -> bool {
    (w.starts_with('-') && w.len() > 1) || (w.starts_with('/') && (shell == Shell::Cmd || (shell == Shell::PowerShell && slash_opts)))
}

/// The word being typed starts an option (a lone `-` or `/` already does).
fn typing_option(w: &str, shell: Shell, slash_opts: bool) -> bool {
    looks_like_option(w, shell, slash_opts) || w == "-" || (w == "/" && shell != Shell::Posix && (shell == Shell::Cmd || slash_opts))
}

fn has_slash_opts(chain: &[&'static Spec]) -> bool {
    chain.iter().any(|s| s.options.iter().any(|o| o.names.iter().any(|n| n.starts_with('/'))))
}

fn name_eq(a: &str, b: &str, shell: Shell) -> bool {
    if shell == Shell::Posix {
        a == b
    } else {
        a.eq_ignore_ascii_case(b)
    }
}

/// The option `w` names in `chain` (innermost first): exact, or a unique prefix in
/// PowerShell (`-Rec` is `-Recurse`). `=` / `:` values are cut off first.
fn find_opt(chain: &[&'static Spec], w: &str, shell: Shell) -> Option<&'static Opt> {
    let name = split_value(w, shell).0;
    for s in chain.iter().rev() {
        if let Some(o) = s.option(name).or_else(|| s.option(w)) {
            return Some(o);
        }
        if shell != Shell::Posix {
            if let Some(o) = s.options.iter().find(|o| o.names.iter().any(|n| name_eq(n, name, shell))) {
                return Some(o);
            }
        }
    }
    if shell == Shell::PowerShell && name.len() > 1 {
        let lower = name.to_ascii_lowercase();
        let hits: Vec<&'static Opt> = chain
            .iter()
            .rev()
            .flat_map(|s| s.options.iter())
            .filter(|o| o.names.iter().any(|n| n.to_ascii_lowercase().starts_with(&lower)))
            .collect();
        if hits.len() == 1 {
            return Some(hits[0]);
        }
    }
    None
}

/// `--opt=value`, `-Name:value` (PowerShell), `/MIN:5` (cmd): (name, value).
fn split_value(w: &str, shell: Shell) -> (&str, Option<&str>) {
    // `--color=auto`, `-std=c11`, `/scanfile=x`.
    if let Some(i) = w.find('=').filter(|&i| i > 1 && (w.starts_with('-') || w.starts_with('/'))) {
        return (&w[..i], Some(&w[i + 1..]));
    }
    if shell != Shell::Posix {
        if let Some(i) = w[1.min(w.len())..].find(':').map(|i| i + 1) {
            return (&w[..i], Some(&w[i + 1..]));
        }
    }
    (w, None)
}

/// An option word already typed: the option whose value is the next word, if any.
fn pending_arg(chain: &[&'static Spec], w: &str, shell: Shell) -> Option<(&'static Opt, &'static Arg)> {
    if split_value(w, shell).1.is_some() {
        return None;
    }
    if let Some(o) = find_opt(chain, w, shell) {
        return o.arg.as_ref().filter(|a| !a.optional).map(|a| (o, a));
    }
    // A POSIX cluster of short flags (`-xzf file`): the last one may take the next word.
    if shell == Shell::Posix && w.starts_with('-') && !w.starts_with("--") && w.len() > 2 {
        let chars: Vec<char> = w[1..].chars().collect();
        for (k, c) in chars.iter().enumerate() {
            let o = find_opt(chain, &format!("-{c}"), shell)?;
            if let Some(a) = o.arg.as_ref().filter(|a| !a.optional) {
                // Its value is attached (`-n5`) unless it is the last letter.
                return (k + 1 == chars.len()).then_some((o, a));
            }
        }
    }
    None
}

fn find_sub(spec: &'static Spec, w: &str, shell: Shell) -> Option<&'static Spec> {
    spec.subcommand(w).or_else(|| {
        (shell != Shell::Posix).then(|| spec.subcommands.iter().find(|s| name_eq(&s.name, w, shell) || s.aliases.iter().any(|a| name_eq(a, w, shell)))).flatten()
    })
}

/// The spec a command word resolves to. A POSIX shell falls back to Windows and
/// PowerShell specs (robocopy.exe from WSL, pwsh on Linux without shell hooks).
fn spec_for(name: &str, shell: Shell) -> Option<&'static Spec> {
    match shell {
        Shell::Posix => cmdspec::lookup(name),
        _ => cmdspec::lookup_for(name, shell),
    }
}

/// `+nightly` (cargo), `+h` (attrib): options that start with `+`.
fn plus_option(w: &str, chain: &[&'static Spec]) -> bool {
    w.starts_with('+') && chain.iter().any(|s| s.options.iter().any(|o| o.names.iter().any(|n| n.starts_with('+'))))
}

/// The positional argument at index `pos` (a trailing variadic one takes the rest).
fn arg_at(spec: &'static Spec, pos: usize) -> Option<&'static Arg> {
    spec.args.get(pos).or_else(|| spec.args.last().filter(|a| a.variadic))
}

/// Works out what the word at `caret` is.
pub fn analyze(input: &str, caret: usize, shell: Shell) -> Ctx {
    let caret = caret.min(input.len());
    let toks = tokenize(input, shell);
    let cur = toks.iter().position(|t| t.kind == TokKind::Word && t.start <= caret && caret <= t.end);
    let (word, replace, before) = match cur {
        Some(k) => {
            let t = &toks[k];
            let typed = &input[t.start..caret];
            let word = tokenize(typed, shell).into_iter().find(|x| x.kind == TokKind::Word).map(|x| x.text).unwrap_or_default();
            (word, t.start..t.end, &toks[..k])
        }
        None => {
            let k = toks.iter().position(|t| t.start >= caret).unwrap_or(toks.len());
            (String::new(), caret..caret, &toks[..k])
        }
    };
    let mut ctx = Ctx { expect: Expect::Nothing, word, replace, command: String::new(), spec_name: String::new() };
    let seg_start = before.iter().rposition(|t| t.kind == TokKind::Sep).map(|p| p + 1).unwrap_or(0);
    let seg = &before[seg_start..];
    match seg.last().map(|t| t.kind) {
        Some(TokKind::Redirect) => {
            ctx.expect = Expect::Path;
            return ctx;
        }
        Some(TokKind::Other) if seg.last().map(|t| t.text.contains("<<")).unwrap_or(false) => return ctx,
        _ => {}
    }
    // The segment's words, without redirections and their targets.
    let mut words: Vec<&str> = vec![];
    let mut skip = false;
    for t in seg {
        match t.kind {
            TokKind::Redirect => skip = true,
            TokKind::Other => skip = t.text.contains("<<"),
            TokKind::Word if skip => skip = false,
            TokKind::Word => words.push(&t.text),
            TokKind::Sep => {}
        }
    }
    expect_for(&mut ctx, &words, shell);
    ctx
}

fn expect_for(ctx: &mut Ctx, words: &[&str], shell: Shell) {
    let word = ctx.word.clone();
    let mut i = 0;
    while i < words.len() && shell == Shell::Posix && is_assignment(words[i]) {
        i += 1;
    }
    // Wrappers: sudo, env X=1, time, watch -n 2, xargs, timeout 5 … → the real command.
    loop {
        if i >= words.len() {
            ctx.expect = if shell == Shell::Posix && is_assignment(&word) { Expect::Nothing } else { Expect::Command };
            return;
        }
        let name = words[i];
        let base = basename(name);
        let spec = spec_for(name, shell);
        let fallback = WRAPPERS.iter().find(|w| w.0 == base && shell == Shell::Posix);
        if !(spec.map(|s| s.wrapper).unwrap_or(false) || fallback.is_some()) {
            break;
        }
        let chain: Vec<&'static Spec> = spec.into_iter().collect();
        let takes = |w: &str| match spec {
            Some(_) => pending_arg(&chain, w, shell).is_some(),
            None => fallback.map(|f| f.1.contains(&w)).unwrap_or(false),
        };
        let mut j = i + 1;
        let mut pos = 0;
        let mut cmd_at = None;
        while j < words.len() {
            let w = words[j];
            if looks_like_option(w, shell, false) {
                if takes(w) {
                    if j + 1 == words.len() {
                        // The current word is this option's value.
                        ctx.command = base.to_string();
                        if let Some((o, a)) = pending_arg(&chain, w, shell) {
                            ctx.expect = Expect::OptionArg { opt: o, arg: a };
                        }
                        return;
                    }
                    j += 2;
                } else {
                    j += 1;
                }
                continue;
            }
            if base == "env" && is_assignment(w) {
                j += 1;
                continue;
            }
            let before_cmd = match spec {
                Some(s) => s.args.get(pos).map(|a| a.kind != ArgKind::Command).unwrap_or(false),
                None => pos < fallback.map(|f| f.2).unwrap_or(0),
            };
            if before_cmd {
                pos += 1;
                j += 1;
            } else {
                cmd_at = Some(j);
                break;
            }
        }
        match cmd_at {
            Some(j) => i = j,
            None => {
                // The word at the caret belongs to the wrapper itself.
                ctx.command = base.to_string();
                ctx.expect = if typing_option(&word, shell, false) {
                    match spec {
                        Some(s) => Expect::Option { chain: vec![s], used: vec![] },
                        None => Expect::Nothing,
                    }
                } else if base == "env" && is_assignment(&word) {
                    Expect::Nothing
                } else {
                    match spec.and_then(|s| s.args.get(pos).filter(|a| a.kind != ArgKind::Command).map(|a| (s, a))) {
                        Some((s, a)) => Expect::Positional { spec: s, subs: false, arg: Some(a) },
                        None => Expect::Command,
                    }
                };
                return;
            }
        }
    }
    let name = words[i];
    ctx.command = basename(name).to_string();
    let Some(spec) = spec_for(name, shell) else {
        ctx.expect = if typing_option(&word, shell, false) { Expect::Nothing } else { Expect::Path };
        return;
    };
    ctx.spec_name = spec.name.clone();
    let mut cur = spec;
    let mut chain = vec![spec];
    let mut pos = 0usize;
    let mut dashdash = false;
    let mut pending: Option<(&'static Opt, &'static Arg)> = None;
    let mut used = vec![];
    for (k, &w) in words.iter().enumerate().skip(i + 1) {
        if pending.take().is_some() {
            continue;
        }
        if !dashdash && w == "--" && shell == Shell::Posix {
            dashdash = true;
            continue;
        }
        if !dashdash && (looks_like_option(w, shell, has_slash_opts(&chain)) || plus_option(w, &chain)) {
            if let Some(o) = find_opt(&chain, w, shell) {
                used.extend(o.names.iter().cloned());
            }
            pending = pending_arg(&chain, w, shell);
            continue;
        }
        if pos == 0 {
            if let Some(sub) = find_sub(cur, w, shell) {
                cur = sub;
                chain.push(sub);
                continue;
            }
        }
        // A command argument (`bundle exec rake`, `docker exec web ls`, `ssh host df`):
        // the rest of the line is that command's.
        if arg_at(cur, pos).is_some_and(|a| a.kind == ArgKind::Command) {
            expect_for(ctx, &words[k..], shell);
            return;
        }
        pos += 1;
    }
    if let Some((opt, arg)) = pending {
        ctx.expect = Expect::OptionArg { opt, arg };
        return;
    }
    if !dashdash && (typing_option(&word, shell, has_slash_opts(&chain)) || plus_option(&word, &chain)) {
        // `--opt=val` / `-Name:val` / `/X:val`: complete the value after the separator.
        if let (name, Some(val)) = split_value(&word, shell) {
            if let Some((o, a)) = find_opt(&chain, name, shell).and_then(|o| o.arg.as_ref().map(|a| (o, a))) {
                let cut = word.len() - val.len();
                ctx.replace.start = (ctx.replace.start + cut).min(ctx.replace.end);
                ctx.word = val.to_string();
                ctx.expect = Expect::OptionArg { opt: o, arg: a };
                return;
            }
        }
        chain.reverse();
        ctx.expect = Expect::Option { chain, used };
        return;
    }
    let arg = arg_at(cur, pos);
    // `key=value` operands (dd if=…, netsh mtu=…): after a `key=` choice, complete the value.
    if let Some((a, key)) = arg.and_then(|a| a.choices.iter().find(|c| c.ends_with('=') && word.starts_with(c.as_str())).map(|c| (a, c))) {
        let cut = key.len();
        ctx.word = word[cut..].to_string();
        ctx.replace.start = (ctx.replace.start + cut).min(ctx.replace.end);
        ctx.expect = if matches!(a.kind, ArgKind::Path | ArgKind::File | ArgKind::Dir) || matches!(key.as_str(), "if=" | "of=") { Expect::Path } else { Expect::Nothing };
        return;
    }
    ctx.expect = Expect::Positional { spec: cur, subs: pos == 0 && !cur.subcommands.is_empty(), arg };
}

// =====================================================================
// Candidates and ranking
// =====================================================================

/// What an entry of the list is (picks its icon).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Subcommand,
    Option,
    Value,
    Dir,
    File,
    /// A frecent folder elsewhere (z-style jump) or a recent one (`cd ` with nothing typed).
    Jump,
    History,
    Host,
    Branch,
    Remote,
    Service,
    Container,
    Image,
    Process,
    Signal,
    User,
    Interface,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub kind: Kind,
    /// Replaces [`Completion::replace`] (or the whole line for `whole_line`).
    pub insert: String,
    pub display: String,
    pub desc: String,
    /// Matched characters of `display` (char indices).
    pub hl: Vec<usize>,
    /// A history entry: replaces the whole line.
    pub whole_line: bool,
    tier: u8,
    score: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Completion {
    pub items: Vec<Item>,
    pub replace: Range<usize>,
    /// The input from the replace start to the caret, as typed (for the ghost text).
    pub typed: String,
    /// Open the list without being asked (something was typed, or a subcommand / argument is expected).
    pub auto: bool,
    /// Listings and dynamic lists this result used or missed.
    pub wants: Vec<Want>,
}

/// Lists that come from outside (fetched by completer.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dyn {
    GitBranch,
    GitRemote,
    GitRef,
    Service,
    Container,
    Image,
    Process,
    User,
    Group,
    Interface,
    /// Host names from ~/.ssh/config.
    SshHosts,
}

/// A directory listing (resolved absolute path, `/` separators) or a dynamic list
/// (with the folder for git).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Want {
    Dir(String),
    Dyn(Dyn, Option<String>),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    /// A file with an execute bit (POSIX listings; Windows runs by extension instead).
    pub exec: bool,
    /// Hidden or system (Windows attributes); dot-files count as hidden anyway.
    pub hidden: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DynItem {
    pub value: String,
    pub label: String,
    pub desc: String,
}

pub struct Sources<'a> {
    pub shell: Shell,
    /// Paths are Windows paths (drive letters, `\` accepted and appended).
    pub win: bool,
    pub history: &'a [String],
    /// Programs on PATH (local sessions).
    pub exes: &'a [String],
    pub dirs: &'a HashMap<String, Vec<Entry>>,
    pub dynamic: &'a HashMap<Want, Vec<DynItem>>,
    pub recent: &'a [RecentDir],
    pub hosts: &'a [Host],
    pub cwd: Option<&'a str>,
    pub home: Option<&'a str>,
    pub now: u64,
}

/// Fuzzy match of `pat` in `cand` (case-insensitive subsequence): (score, matched
/// char indices, is a prefix). Prefixes score highest, then word-boundary and
/// consecutive matches; exact case adds a little.
pub fn fuzzy(pat: &str, cand: &str) -> Option<(i32, Vec<usize>, bool)> {
    if pat.is_empty() {
        return Some((0, vec![], true));
    }
    let p: Vec<char> = pat.chars().collect();
    let c: Vec<char> = cand.chars().collect();
    let low = |x: &char| x.to_lowercase().next().unwrap_or(*x);
    let pl: Vec<char> = p.iter().map(low).collect();
    let cl: Vec<char> = c.iter().map(low).collect();
    if pl.len() > cl.len() {
        return None;
    }
    let case = |hl: &[usize]| hl.iter().zip(&p).filter(|(i, pc)| c[**i] == **pc).count() as i32;
    if cl.starts_with(&pl) {
        let hl: Vec<usize> = (0..p.len()).collect();
        return Some((1000 + case(&hl) * 2 - (c.len() - p.len()).min(60) as i32, hl, true));
    }
    let boundary = |i: usize| i == 0 || matches!(c[i - 1], '-' | '_' | '.' | '/' | '\\' | ' ' | ':' | '@') || (c[i].is_uppercase() && c[i - 1].is_lowercase());
    let fits = |pk: &[char], from: usize| {
        let mut it = cl[from.min(cl.len())..].iter();
        pk.iter().all(|x| it.any(|y| y == x))
    };
    let mut hl: Vec<usize> = Vec::with_capacity(p.len());
    let mut j = 0;
    for k in 0..pl.len() {
        let ok = |i: usize| cl[i] == pl[k] && fits(&pl[k + 1..], i + 1);
        let mut pick = hl.last().map(|&q| q + 1).filter(|&q| q < cl.len() && ok(q));
        if pick.is_none() {
            pick = (j..cl.len()).find(|&i| boundary(i) && ok(i));
        }
        if pick.is_none() {
            pick = (j..cl.len()).find(|&i| ok(i));
        }
        let i = pick?;
        hl.push(i);
        j = i + 1;
    }
    // Scattered letters aren't a match: at most about one run per two typed characters.
    let runs = 1 + hl.windows(2).filter(|w| w[1] != w[0] + 1).count();
    if runs > p.len().div_ceil(2) + 1 {
        return None;
    }
    let mut s = 300 + case(&hl);
    for (n, &i) in hl.iter().enumerate() {
        if boundary(i) {
            s += 40;
        }
        if n > 0 {
            if hl[n - 1] + 1 == i {
                s += 25;
            } else {
                s -= ((i - hl[n - 1] - 1).min(10) * 3) as i32;
            }
        }
    }
    s -= (hl[0] * 2) as i32 + (c.len() as i32 - p.len() as i32) / 2;
    Some((s, hl, false))
}

/// zoxide-style frecency: visits weighted by how recent the last one was.
pub fn frecency(d: &RecentDir, now: u64) -> f64 {
    let age = now.saturating_sub(d.last);
    let w = if age < 3600 {
        4.0
    } else if age < 86_400 {
        2.0
    } else if age < 604_800 {
        0.5
    } else {
        0.25
    };
    d.count as f64 * w
}

/// Most folders kept per host.
pub const RECENT_CAP: usize = 200;

/// Records a visit to `path` (the shell's new folder), keeping at most [`RECENT_CAP`].
pub fn visit(list: &mut Vec<RecentDir>, path: &str, now: u64) {
    match list.iter_mut().find(|d| d.path == path) {
        Some(d) => {
            d.count = d.count.saturating_add(1);
            d.last = now;
        }
        None => list.push(RecentDir { path: path.to_string(), count: 1, last: now }),
    }
    if list.len() > RECENT_CAP {
        let (k, _) = list
            .iter()
            .enumerate()
            .filter(|(_, d)| d.path != path)
            .min_by(|a, b| frecency(a.1, now).total_cmp(&frecency(b.1, now)))
            .expect("non-empty");
        list.remove(k);
    }
}

/// Recent folders, most frecent first.
pub fn by_frecency(list: &[RecentDir], now: u64) -> Vec<&RecentDir> {
    let mut v: Vec<&RecentDir> = list.iter().collect();
    v.sort_by(|a, b| frecency(b, now).total_cmp(&frecency(a, now)));
    v
}

/// `/home/me/x` → `~/x` (for display).
pub fn tilde(path: &str, home: Option<&str>) -> String {
    if let Some(h) = home.filter(|h| !h.is_empty()) {
        let h = h.trim_end_matches('/');
        if path == h {
            return "~".into();
        }
        if let Some(rest) = path.strip_prefix(h).filter(|r| r.starts_with('/')) {
            return format!("~{rest}");
        }
    }
    path.to_string()
}

/// Home prefixes that must stay unquoted to expand.
const HOME_PREFIXES: &[&str] = &["~", "$HOME", "$env:USERPROFILE", "$env:HOME", "%USERPROFILE%", "%HOMEPATH%"];

/// Splits a leading home prefix (`~/`, `$HOME\`, `%USERPROFILE%\`…) off a path.
fn home_prefix(raw: &str) -> (&str, &str) {
    for pre in HOME_PREFIXES {
        if raw.len() > pre.len() && raw[..pre.len()].eq_ignore_ascii_case(pre) && raw[pre.len()..].starts_with(['/', '\\']) {
            return raw.split_at(pre.len() + 1);
        }
    }
    ("", raw)
}

/// Quotes a word for the shell when it needs it (spaces, globs, operators…), in the
/// shell's style: POSIX and PowerShell `'…'`, cmd `"…"`. A home prefix stays outside
/// (POSIX) or the word uses expanding double quotes (PowerShell `"$env:USERPROFILE\…"`).
pub fn quote(raw: &str, shell: Shell) -> String {
    let special: &[char] = match shell {
        Shell::Posix => &['\'', '"', '$', '&', '(', ')', '|', ';', '<', '>', '*', '?', '[', ']', '{', '}', '!', '`', '\\', '#'],
        Shell::PowerShell => &['\'', '"', '$', '&', '(', ')', '|', ';', '<', '>', '`', ',', '{', '}', '@', '#'],
        Shell::Cmd => &['&', '(', ')', '|', '<', '>', '^', ','],
    };
    let (pre, rest) = home_prefix(raw);
    if !rest.chars().any(|c| c.is_whitespace() || special.contains(&c)) {
        return raw.to_string();
    }
    match shell {
        Shell::Posix if pre.is_empty() => format!("'{}'", rest.replace('\'', "'\\''")),
        Shell::Posix => format!("{pre}{}", quote(rest, shell)),
        Shell::PowerShell if pre.starts_with('$') => format!("\"{pre}{}\"", rest.replace('`', "``").replace('"', "`\"").replace('$', "`$")),
        Shell::PowerShell => format!("'{}'", raw.replace('\'', "''")),
        Shell::Cmd => format!("\"{}\"", raw.replace('"', "")),
    }
}

fn is_drive_path(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Lexically cleans an absolute path: `/` separators, no `.`/`..`/empty parts, no
/// trailing slash (except a root: `/`, `C:/`, `//server/share`).
pub fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let (root, rest) = if let Some(r) = p.strip_prefix("//") {
        ("//".to_string(), r.to_string())
    } else if is_drive_path(&p) {
        (format!("{}/", p[..2].to_ascii_uppercase()), p[2..].to_string())
    } else if let Some(r) = p.strip_prefix('/') {
        ("/".to_string(), r.to_string())
    } else {
        (String::new(), p.clone())
    };
    let mut parts: Vec<&str> = vec![];
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    format!("{root}{}", parts.join("/"))
}

/// Expands a leading `~`, `$HOME`, `$env:USERPROFILE` or `%USERPROFILE%`.
fn expand_home<'a>(d: &'a str, home: Option<&str>) -> Option<(String, &'a str)> {
    for pre in HOME_PREFIXES {
        if d.len() >= pre.len() && d[..pre.len()].eq_ignore_ascii_case(pre) {
            let rest = &d[pre.len()..];
            if rest.is_empty() || rest.starts_with(['/', '\\']) {
                return Some((home.map(str::to_string).unwrap_or_else(|| "~".into()), rest));
            }
        }
    }
    None
}

/// The folder a typed directory part (`src/`, `~/x/`, `C:\Users\`) lists, as an
/// absolute, normalized path (`~/…` stays when the home isn't known yet).
pub fn resolve_dir(dir_part: &str, src: &Sources) -> Option<String> {
    if let Some((home, rest)) = expand_home(dir_part, src.home) {
        return Some(if home == "~" { format!("~{}", rest.replace('\\', "/").trim_end_matches('/')) } else { normalize(&format!("{home}/{rest}")) });
    }
    let abs = dir_part.starts_with('/') || dir_part.starts_with('\\') || is_drive_path(dir_part);
    if abs {
        // `\foo` on Windows is relative to the current drive.
        if src.win && dir_part.starts_with('\\') && !dir_part.starts_with("\\\\") {
            let drive = src.cwd.filter(|c| is_drive_path(c)).map(|c| &c[..2]).unwrap_or("C:");
            return Some(normalize(&format!("{drive}{dir_part}")));
        }
        if is_drive_path(dir_part) && dir_part.len() == 2 {
            return Some(normalize(&format!("{dir_part}/")));
        }
        return Some(normalize(dir_part));
    }
    let cwd = src.cwd?;
    Some(normalize(&format!("{cwd}/{dir_part}")))
}

struct Out<'s, 'a> {
    src: &'s Sources<'a>,
    items: Vec<Item>,
    wants: Vec<Want>,
    seen: HashSet<String>,
}

impl Out<'_, '_> {
    /// Adds a candidate if `word` fuzzy-matches `display` (single letters: prefixes only).
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, kind: Kind, word: &str, display: &str, match_on: Option<&str>, mut insert: String, desc: &str, bias: i32) -> bool {
        // `--color=`, `/scanfile=`, `if=`, `-Name:`: the value follows without a space.
        if matches!(kind, Kind::Option | Kind::Value | Kind::Subcommand) && (insert.ends_with("= ") || insert.ends_with(": ")) {
            insert.pop();
        }
        let key = if self.src.shell == Shell::Posix { insert.clone() } else { insert.to_ascii_lowercase() };
        if self.seen.contains(&key) {
            return false;
        }
        let target = match_on.unwrap_or(display);
        let Some((score, hl, prefix)) = fuzzy(word, target) else { return false };
        if !prefix && word.chars().count() < 2 {
            return false;
        }
        // Highlights index `display`; when matching on another string, only a shared prefix maps.
        let hl = if match_on.is_none() || display.starts_with(target) { hl } else { vec![] };
        self.seen.insert(key);
        self.items.push(Item { kind, insert, display: display.to_string(), desc: desc.to_string(), hl, whole_line: false, tier: if prefix { 3 } else { 1 }, score: score + bias });
        true
    }
}

/// Candidates for the word at `caret`, ranked.
pub fn complete(input: &str, caret: usize, src: &Sources) -> Completion {
    let caret = caret.min(input.len());
    let ctx = analyze(input, caret, src.shell);
    let mut out = Out { src, items: vec![], wants: vec![], seen: HashSet::new() };
    let w = ctx.word.as_str();
    let cd = CD_LIKE.contains(&ctx.command.to_ascii_lowercase().as_str());
    let mut auto = !w.is_empty();
    match &ctx.expect {
        Expect::Nothing => auto = false,
        // `./run.sh`, `~/bin/x`, `../tool`, `.\app.exe`: a program by its path.
        Expect::Command if path_like(w, src) => paths(&mut out, w, ArgKind::Path, false, true),
        Expect::Command => {
            if !w.is_empty() {
                commands(&mut out, w);
                programs_here(&mut out, w);
            }
        }
        Expect::Option { chain, used } => options(&mut out, w, chain, used),
        Expect::OptionArg { opt, arg } => {
            auto |= arg_auto(arg);
            arg_items(&mut out, w, arg, &ctx, Some(opt), cd);
        }
        Expect::Positional { spec, subs, arg } => {
            if *subs {
                auto = true;
                for s in &spec.subcommands {
                    out.push(Kind::Subcommand, w, &s.name, None, format!("{} ", s.name), &s.description, 0);
                    for a in &s.aliases {
                        out.push(Kind::Subcommand, w, a, None, format!("{a} "), &s.description, -5);
                    }
                }
            }
            match arg {
                Some(a) => {
                    auto |= arg_auto(a);
                    arg_items(&mut out, w, a, &ctx, None, cd);
                }
                None if !*subs && !w.is_empty() => paths(&mut out, w, ArgKind::Path, false, false),
                None => {}
            }
        }
        Expect::Path => {
            if !w.is_empty() {
                paths(&mut out, w, ArgKind::Path, false, false);
            }
        }
    }
    history(&mut out, input, caret);
    let Out { mut items, wants, .. } = out;
    // Stable: equal entries keep their source order (spec order for options, …).
    items.sort_by(|a, b| b.tier.cmp(&a.tier).then(b.score.cmp(&a.score)));
    items.truncate(80);
    let auto = auto && !items.is_empty();
    Completion { typed: input[ctx.replace.start.min(caret)..caret].to_string(), replace: ctx.replace, items, auto, wants }
}

/// Whether an argument of this kind opens the list right after a space.
fn arg_auto(a: &Arg) -> bool {
    !a.choices.is_empty() || !matches!(a.kind, ArgKind::Any | ArgKind::Package | ArgKind::Port | ArgKind::Url | ArgKind::Number)
}

/// [`cmdspec::command_names_for`], worked out once per shell.
fn command_names(shell: Shell) -> &'static [(&'static str, &'static Spec)] {
    type Names = OnceLock<Vec<(&'static str, &'static Spec)>>;
    static NAMES: [Names; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let i = match shell {
        Shell::Posix => 0,
        Shell::PowerShell => 1,
        Shell::Cmd => 2,
    };
    NAMES[i].get_or_init(|| cmdspec::command_names_for(shell))
}

fn commands(out: &mut Out, w: &str) {
    let src = out.src;
    // Commands from history first (how often they were run lifts them).
    let mut counts: HashMap<&str, i32> = HashMap::new();
    for h in src.history {
        if let Some(first) = h.split_whitespace().next() {
            *counts.entry(first).or_default() += 1;
        }
    }
    let desc_of = |name: &str| spec_for(name, src.shell).map(|s| s.description.as_str()).unwrap_or("");
    let mut hist: Vec<(&str, i32)> = counts.into_iter().collect();
    hist.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (name, n) in hist.into_iter().take(200) {
        out.push(Kind::Command, w, name, None, format!("{name} "), desc_of(name), 20 + n.min(20) * 3);
    }
    let names = command_names(src.shell);
    for &(name, s) in names.iter().filter(|(n, s)| *n == s.name) {
        out.push(Kind::Command, w, name, None, format!("{name} "), &s.description, 10);
    }
    // Aliases (gci, sl, vi…) after the real names.
    for &(name, s) in names.iter().filter(|(n, s)| *n != s.name) {
        let desc = format!("Alias of {}", s.name);
        out.push(Kind::Command, w, name, None, format!("{name} "), &desc, 0);
    }
    for e in src.exes {
        out.push(Kind::Command, w, e, None, format!("{e} "), "", 0);
    }
}

fn options(out: &mut Out, w: &str, chain: &[&'static Spec], used: &[String]) {
    let shell = out.src.shell;
    let long_only = shell == Shell::Posix && w.starts_with("--");
    for (depth, s) in chain.iter().enumerate() {
        for o in &s.options {
            if o.names.iter().any(|n| used.iter().any(|u| name_eq(u, n, shell))) {
                continue;
            }
            // One row per option, under the name that fits what was typed best.
            let names = o.names.iter().filter(|n| !long_only || n.starts_with("--"));
            let best = names
                .filter_map(|n| fuzzy(w, n).map(|m| (m, n)))
                .max_by(|a, b| a.0 .2.cmp(&b.0 .2).then(a.0 .0.cmp(&b.0 .0)).then(b.1.len().cmp(&a.1.len())));
            let Some((_, name)) = best else { continue };
            // cmd-style switches are case-insensitive: follow the case typed (`/MI` → `/MIR`).
            let upper;
            let name = if name.starts_with('/') && w.chars().any(|c| c.is_alphabetic()) && !w.chars().any(|c| c.is_lowercase()) {
                upper = name.to_uppercase();
                &upper
            } else {
                name
            };
            let (display, insert) = match &o.arg {
                // An optional value is attached: `--color=` stays open for its choices.
                Some(a) if a.optional && name.starts_with("--") => (format!("{name}[={}]", a.name), format!("{name}=")),
                Some(a) => (format!("{name} <{}>", a.name), format!("{name} ")),
                None => (name.clone(), format!("{name} ")),
            };
            let mut desc = o.description.clone();
            let others: Vec<&str> = o.names.iter().filter(|n| *n != name).map(String::as_str).collect();
            if !others.is_empty() && desc.len() < 60 {
                desc = if desc.is_empty() { others.join(", ") } else { format!("{desc}  ·  {}", others.join(", ")) };
            }
            // Only dashes typed: keep the spec's order (no shorter-is-better).
            let flat = if w.chars().all(|c| c == '-' || c == '/') { (name.chars().count() - w.chars().count()).min(60) as i32 } else { 0 };
            out.push(Kind::Option, w, &display, Some(name), insert, &desc, flat - (depth as i32) * 5);
        }
    }
}

const SIGNALS: &[(&str, &str)] = &[
    ("TERM", "Ask to terminate (default)"),
    ("KILL", "Kill at once (can't be caught)"),
    ("HUP", "Hang up: many daemons reload"),
    ("INT", "Interrupt (Ctrl+C)"),
    ("QUIT", "Quit with a core dump"),
    ("STOP", "Pause the process"),
    ("CONT", "Resume a paused process"),
    ("USR1", "User-defined signal 1"),
    ("USR2", "User-defined signal 2"),
    ("TSTP", "Terminal stop (Ctrl+Z)"),
    ("WINCH", "Window size changed"),
    ("ALRM", "Alarm clock"),
    ("PIPE", "Broken pipe"),
];

fn arg_items(out: &mut Out, w: &str, a: &'static Arg, ctx: &Ctx, opt: Option<&'static Opt>, cd: bool) {
    for c in &a.choices {
        out.push(Kind::Value, w, c, None, format!("{c} "), "", 30);
    }
    let src = out.src;
    let git_cwd = src.cwd.map(str::to_string);
    let dyn_items = |out: &mut Out, d: Dyn, kind: Kind, folder: Option<String>, use_label: bool| {
        let key = Want::Dyn(d, folder);
        out.wants.push(key.clone());
        if let Some(list) = src.dynamic.get(&key) {
            for it in list {
                let ins = if use_label { &it.label } else { &it.value };
                let shown = if it.label.is_empty() { &it.value } else { &it.label };
                out.push(kind, w, shown, None, format!("{} ", quote(ins, src.shell)), &it.desc, 0);
            }
        }
    };
    match a.kind {
        ArgKind::Path | ArgKind::File | ArgKind::Dir => paths(out, w, a.kind, cd, false),
        ArgKind::Command => {
            if !w.is_empty() {
                commands(out, w);
            }
        }
        ArgKind::GitBranch => dyn_items(out, Dyn::GitBranch, Kind::Branch, git_cwd, false),
        ArgKind::GitRef => dyn_items(out, Dyn::GitRef, Kind::Branch, git_cwd, false),
        ArgKind::GitRemote => dyn_items(out, Dyn::GitRemote, Kind::Remote, git_cwd, false),
        ArgKind::Service => dyn_items(out, Dyn::Service, Kind::Service, None, false),
        ArgKind::Container => dyn_items(out, Dyn::Container, Kind::Container, None, false),
        ArgKind::Image => dyn_items(out, Dyn::Image, Kind::Image, None, false),
        ArgKind::User => dyn_items(out, Dyn::User, Kind::User, None, false),
        ArgKind::Group => dyn_items(out, Dyn::Group, Kind::User, None, false),
        ArgKind::Interface => dyn_items(out, Dyn::Interface, Kind::Interface, None, false),
        ArgKind::Process => {
            // PIDs for `kill` and `-Id`; names for `pkill`, `-Name`, `Get-Process`…
            let by_pid = match opt {
                Some(o) => o.names.iter().any(|n| n.to_ascii_lowercase().ends_with("id")),
                None => (ctx.command == "kill" && src.shell == Shell::Posix) || ctx.spec_name == "Stop-Process",
            };
            dyn_items(out, Dyn::Process, Kind::Process, None, !by_pid);
        }
        ArgKind::Signal => {
            for (s, d) in SIGNALS {
                out.push(Kind::Signal, w, s, None, format!("{s} "), d, 0);
            }
        }
        ArgKind::Host => hosts(out, w),
        ArgKind::Any | ArgKind::Package | ArgKind::Port | ArgKind::Url | ArgKind::Number => {}
    }
}

/// Hosts from the vault and ~/.ssh/config; `user@` typed first is kept.
fn hosts(out: &mut Out, w: &str) {
    let src = out.src;
    let (user, w) = match w.split_once('@') {
        Some((u, rest)) => (format!("{u}@"), rest),
        None => (String::new(), w),
    };
    for h in src.hosts {
        let target = if user.is_empty() && !h.username.is_empty() { format!("{}@{}", h.username, h.address) } else { format!("{user}{}", h.address) };
        let label = h.title();
        let desc = h.target();
        if !out.push(Kind::Host, w, &label, None, format!("{target} "), &desc, 10) && label != h.address {
            out.push(Kind::Host, w, &h.address, None, format!("{target} "), &label, 5);
        }
    }
    let key = Want::Dyn(Dyn::SshHosts, None);
    out.wants.push(key.clone());
    if let Some(list) = src.dynamic.get(&key) {
        for it in list {
            out.push(Kind::Host, w, &it.value, None, format!("{user}{} ", it.value), &it.desc, 0);
        }
    }
}

/// The separators a path may use in this session.
fn seps(src: &Sources) -> &'static [char] {
    if src.win || src.shell != Shell::Posix {
        &['/', '\\']
    } else {
        &['/']
    }
}

/// A command word written as a path (`./x`, `../x`, `~/x`, `/usr/bin/x`, `.\x`).
fn path_like(w: &str, src: &Sources) -> bool {
    w.contains(seps(src)) || w == "~"
}

/// Extensions Windows runs as programs.
const WIN_EXEC: &[&str] = &["exe", "bat", "cmd", "com", "ps1", "msi"];

/// Whether a listed file can be run: its execute bit, or on Windows its extension.
fn runnable(e: &Entry, src: &Sources) -> bool {
    !e.dir && (e.exec || ((src.win || src.shell != Shell::Posix) && e.name.rsplit_once('.').is_some_and(|(_, x)| WIN_EXEC.iter().any(|w| w.eq_ignore_ascii_case(x)))))
}

/// A bare command word that names a program in the current folder: offered as
/// `./name` (POSIX and PowerShell need the path; cmd runs it by name), after the
/// commands it may also match.
fn programs_here(out: &mut Out, w: &str) {
    let src = out.src;
    if w.chars().count() < 2 {
        return;
    }
    let Some(cwd) = src.cwd else { return };
    let key = normalize(cwd);
    out.wants.push(Want::Dir(key.clone()));
    let Some(list) = src.dirs.get(&key) else { return };
    let lower = w.to_lowercase();
    let lead = match src.shell {
        Shell::Cmd => "",
        _ if src.win => ".\\",
        _ => "./",
    };
    for e in list.iter().filter(|e| runnable(e, src) && e.name.to_lowercase().starts_with(&lower)) {
        let raw = format!("{lead}{}", e.name);
        out.push(Kind::File, w, &raw, Some(&e.name), format!("{} ", quote(&raw, src.shell)), "Program in this folder", -40);
    }
}

/// Files and folders for the word (Dir: folders only). `cd` adds recent folders when
/// nothing is typed, and z-style jumps when no folder here matches. `run`: the word is
/// the command, so programs come first and other files after them.
fn paths(out: &mut Out, w: &str, kind: ArgKind, cd: bool, run: bool) {
    let src = out.src;
    let shell = src.shell;
    let seps = seps(src);
    let split = w.rfind(seps).map(|p| p + 1).unwrap_or(0);
    let (dir_part, base) = w.split_at(split);
    // The separator a folder gets: `\` on Windows unless the person typed `/`.
    let sep = if src.win && !(dir_part.contains('/') && !dir_part.contains('\\')) { '\\' } else { '/' };
    let mut child_prefix = false;
    if cd && w.is_empty() {
        let now = src.now;
        for (n, d) in by_frecency(src.recent, now).into_iter().filter(|d| Some(d.path.as_str()) != src.cwd).take(6).enumerate() {
            let shown = tilde(&d.path, src.home);
            let ins = if shell == Shell::Cmd { d.path.replace('/', "\\") } else { shown.clone() };
            let desc = format!("Recent  ·  {}×", d.count);
            out.push(Kind::Jump, w, &shown, None, format!("{} ", quote(&ins, shell)), &desc, 600 - n as i32);
        }
        out.push(Kind::Dir, w, "..", None, format!("..{sep}"), "Parent folder", 400);
        if shell != Shell::Cmd {
            out.push(Kind::Dir, w, "-", None, "- ".into(), "Previous folder", 390);
            out.push(Kind::Dir, w, "~", None, format!("~{sep}"), "Home folder", 380);
        }
    }
    if w == "~" || w == ".." {
        out.push(Kind::Dir, w, &format!("{w}{sep}"), None, format!("{w}{sep}"), if w == "~" { "Home folder" } else { "Parent folder" }, 50);
    }
    if let Some(key) = resolve_dir(dir_part, src) {
        out.wants.push(Want::Dir(key.clone()));
        if let Some(list) = src.dirs.get(&key) {
            let hidden_ok = base.starts_with('.');
            let lower_base = base.to_lowercase();
            for e in list {
                if (e.hidden || e.name.starts_with('.')) && !hidden_ok {
                    continue;
                }
                if kind == ArgKind::Dir && !e.dir {
                    continue;
                }
                let raw = format!("{dir_part}{}", e.name);
                let full = if key.ends_with('/') { format!("{key}{}", e.name) } else { format!("{key}/{}", e.name) };
                let bias = src.recent.iter().find(|d| d.path == full).map(|d| (frecency(d, src.now) * 10.0).min(200.0) as i32).unwrap_or(0) + if e.dir { 5 } else { 0 };
                let (display, insert) = if e.dir { (format!("{}{sep}", e.name), quote(&format!("{raw}{sep}"), shell)) } else { (e.name.clone(), format!("{} ", quote(&raw, shell))) };
                let (desc, bias) = match (run, e.dir, runnable(e, src)) {
                    (true, false, true) => ("Program", bias + 60),
                    (true, false, false) => ("", bias - 60),
                    _ => ("", bias),
                };
                if out.push(if e.dir { Kind::Dir } else { Kind::File }, base, &display, Some(&e.name), insert, desc, bias) && e.dir && e.name.to_lowercase().starts_with(&lower_base) {
                    child_prefix = true;
                }
            }
        }
    }
    // z-style jump: no folder here starts with the word → frecent folders that contain it.
    if cd && !w.is_empty() && !child_prefix && !w.contains(seps) {
        for d in src.recent {
            if Some(d.path.as_str()) == src.cwd {
                continue;
            }
            let shown = tilde(&d.path, src.home);
            let last = shown.rsplit('/').next().unwrap_or(&shown);
            let Some((s, _, _)) = fuzzy(w, &shown) else { continue };
            let in_last = fuzzy(w, last).is_some();
            let ins = if shell == Shell::Cmd { d.path.replace('/', "\\") } else { shown.clone() };
            let bias = (frecency(d, src.now) * 5.0).min(300.0) as i32 + if in_last { 300 } else { 0 } - s.min(0);
            let len_before = out.items.len();
            if out.push(Kind::Jump, w, &shown, None, format!("{} ", quote(&ins, shell)), "Jump", bias) {
                // Jumps rank after the folders here.
                if let Some(it) = out.items.get_mut(len_before) {
                    it.tier = 1;
                }
            }
        }
    }
}

/// Whole earlier commands that start with the line typed so far (most frecent first).
fn history(out: &mut Out, input: &str, caret: usize) {
    let line = input[..caret].trim_start();
    if caret != input.len() || line.chars().count() < 2 || input.contains('\n') {
        return;
    }
    let lead = input.len() - input.trim_start().len();
    let mut score: HashMap<&str, f64> = HashMap::new();
    let n = out.src.history.len();
    for (i, h) in out.src.history.iter().enumerate() {
        if h.len() > line.len() && h.starts_with(line) {
            let age = (n - 1 - i) as f64;
            *score.entry(h.as_str()).or_default() += 1.0 / (1.0 + age * 0.05);
        }
    }
    let mut v: Vec<(&str, f64)> = score.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let k = line.chars().count();
    for (h, s) in v.into_iter().take(3) {
        if out.seen.insert(format!("\u{1}{h}")) {
            out.items.push(Item {
                kind: Kind::History,
                insert: format!("{}{h}", &input[..lead]),
                display: h.to_string(),
                desc: "History".into(),
                hl: (0..k).collect(),
                whole_line: true,
                tier: 2,
                score: (s * 100.0) as i32,
            });
        }
    }
}

// =====================================================================
// Parsing dynamic lists (the output of the commands completer.rs runs)
// =====================================================================

/// Turns a command's output into list entries.
pub fn parse_dyn(d: Dyn, text: &str) -> Vec<DynItem> {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let it = |value: &str, label: &str, desc: String| DynItem { value: value.to_string(), label: label.to_string(), desc };
    let mut v: Vec<DynItem> = match d {
        Dyn::GitBranch | Dyn::GitRef => lines
            .filter_map(|l| {
                let l = l.trim_matches('\'');
                if let Some(b) = l.strip_prefix("refs/heads/") {
                    Some(it(b, b, "Branch".into()))
                } else if let Some(r) = l.strip_prefix("refs/remotes/") {
                    (!r.ends_with("/HEAD")).then(|| it(r, r, "Remote branch".into()))
                } else {
                    l.strip_prefix("refs/tags/").map(|t| it(t, t, "Tag".into()))
                }
            })
            .collect(),
        Dyn::GitRemote | Dyn::User | Dyn::Group | Dyn::Interface => lines.filter(|l| !l.contains(' ')).map(|l| it(l, l, String::new())).collect(),
        Dyn::Service => lines
            .filter_map(|l| {
                // systemctl: "name.service loaded active running Description…"
                // PowerShell (ours): "Name|Status|DisplayName"
                if let Some((name, rest)) = l.split_once('|') {
                    let (status, disp) = rest.split_once('|').unwrap_or((rest, ""));
                    return Some(it(name, name, format!("{status}  ·  {disp}")));
                }
                let cols: Vec<&str> = l.split_whitespace().collect();
                let name = cols.first()?.strip_suffix(".service")?;
                let state = cols.get(3).copied().unwrap_or("");
                let desc = cols.get(4..).map(|c| c.join(" ")).unwrap_or_default();
                Some(it(name, name, if desc.is_empty() { state.to_string() } else { format!("{state}  ·  {desc}") }))
            })
            .collect(),
        Dyn::Container => lines
            .filter_map(|l| {
                let mut p = l.trim_matches('\'').split('|');
                let name = p.next()?;
                let image = p.next().unwrap_or("");
                let status = p.next().unwrap_or("");
                Some(it(name, name, format!("{image}  ·  {status}")))
            })
            .collect(),
        Dyn::Image => lines.map(|l| l.trim_matches('\'')).filter(|l| !l.contains("<none>")).map(|l| it(l, l, String::new())).collect(),
        Dyn::Process => lines
            .filter_map(|l| {
                if l.starts_with('"') {
                    // tasklist /fo csv /nh: "image.exe","pid","session","#","mem"
                    let cols: Vec<&str> = l.split("\",\"").map(|c| c.trim_matches('"')).collect();
                    let name = cols.first()?.trim_end_matches(".exe");
                    let pid = cols.get(1)?;
                    return Some(it(pid, name, format!("PID {pid}  ·  {}", cols.get(4).unwrap_or(&""))));
                }
                // ps -eo pid=,user=,comm=
                let mut p = l.split_whitespace();
                let pid = p.next()?;
                let user = p.next()?;
                let comm = p.collect::<Vec<_>>().join(" ");
                pid.chars().all(|c| c.is_ascii_digit()).then(|| it(pid, &comm, format!("PID {pid}  ·  {user}")))
            })
            .collect(),
        Dyn::SshHosts => lines
            .filter_map(|l| {
                let (k, rest) = l.split_once(char::is_whitespace)?;
                k.eq_ignore_ascii_case("host").then_some(rest)
            })
            .flat_map(|rest| rest.split_whitespace().map(str::to_string).collect::<Vec<_>>())
            .filter(|h| !h.contains(['*', '?', '!']))
            .map(|h| it(&h, &h, "~/.ssh/config".into()))
            .collect(),
    };
    v.truncate(2000);
    v
}

// =====================================================================
// Tests
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str, shell: Shell) -> Vec<String> {
        tokenize(s, shell).into_iter().map(|t| if t.kind == TokKind::Word { t.text } else { format!("<{}>", t.text) }).collect()
    }

    #[test]
    fn tokenizes_quotes_escapes_and_operators() {
        let p = Shell::Posix;
        assert_eq!(words(r#"echo 'a b' "c \"d\"" e\ f"#, p), ["echo", "a b", "c \"d\"", "e f"]);
        assert_eq!(words("a|b && c||d; e & f", p), ["a", "<|>", "b", "<&&>", "c", "<||>", "d", "<;>", "e", "<&>", "f"]);
        assert_eq!(words("ls > out 2>&1 2>err <in &>all", p), ["ls", "<>>", "out", "<2>&1>", "<2>>", "err", "<<>", "in", "<&>>", "all"]);
        assert_eq!(words("echo $(git rev-parse HEAD)", p), ["echo", "<$(>", "git", "rev-parse", "HEAD", "<)>"]);
        // An unterminated quote runs to the end.
        let t = tokenize("cd 'my d", p);
        assert_eq!((t[1].text.as_str(), t[1].end), ("my d", 8));
        // A word containing digits isn't a redirection: `x2>y` is `x2` `>` `y`.
        assert_eq!(words("a2>b", p), ["a2", "<>>", "b"]);
    }

    #[test]
    fn tokenizes_powershell_and_cmd() {
        let ps = Shell::PowerShell;
        // Backslashes are path separators, backtick escapes, '' is a quote inside '…'.
        assert_eq!(words(r"cd C:\Users\me; Get-Item 'it''s' `$x", ps), ["cd", r"C:\Users\me", "<;>", "Get-Item", "it's", "$x"]);
        assert_eq!(words("gci | ? { $_.Length -gt 1 } *> log.txt", ps), ["gci", "<|>", "?", "<{>", "$_.Length", "-gt", "1", "<}>", "<*>>", "log.txt"]);
        assert_eq!(words("git pull && dotnet build", ps), ["git", "pull", "<&&>", "dotnet", "build"]);
        let cmd = Shell::Cmd;
        assert_eq!(words(r#"dir "C:\Program Files" & echo a^&b && type x.txt|more"#, cmd), ["dir", r"C:\Program Files", "<&>", "echo", "a&b", "<&&>", "type", "x.txt", "<|>", "more"]);
        // cmd has no single quotes.
        assert_eq!(words("echo 'a b'", cmd), ["echo", "'a", "b'"]);
    }

    fn ex(input: &str) -> Ctx {
        analyze(input, input.len(), Shell::Posix)
    }

    fn sub_of(c: &Ctx) -> Option<String> {
        match &c.expect {
            Expect::Positional { spec, subs: true, .. } => Some(spec.name.clone()),
            _ => None,
        }
    }

    fn arg_kind(c: &Ctx) -> Option<ArgKind> {
        match &c.expect {
            Expect::Positional { arg: Some(a), .. } | Expect::OptionArg { arg: a, .. } => Some(a.kind),
            _ => None,
        }
    }

    #[test]
    fn finds_the_command_through_wrappers() {
        assert!(matches!(ex("gi").expect, Expect::Command));
        assert_eq!(ex("gi").word, "gi");
        assert_eq!(sub_of(&ex("git ch")).as_deref(), Some("git"));
        assert_eq!(sub_of(&ex("sudo git ")).as_deref(), Some("git"));
        assert_eq!(sub_of(&ex("sudo -u deploy systemctl re")).as_deref(), Some("systemctl"));
        assert_eq!(sub_of(&ex("env X=1 Y=2 git ")).as_deref(), Some("git"));
        assert_eq!(sub_of(&ex("time watch -n 2 systemctl ")).as_deref(), Some("systemctl"));
        assert_eq!(sub_of(&ex("timeout 5 git ")).as_deref(), Some("git"));
        assert_eq!(sub_of(&ex("FOO=bar git ")).as_deref(), Some("git"));
        assert!(matches!(ex("sudo ").expect, Expect::Command));
        assert!(matches!(ex("ls | gr").expect, Expect::Command));
        assert!(matches!(ex("echo $(gi").expect, Expect::Command));
        assert!(matches!(ex("a && sudo sy").expect, Expect::Command));
        // sudo's own option value.
        assert_eq!(arg_kind(&ex("sudo -u ")), Some(ArgKind::User));
        assert_eq!(ex("sudo git ch").command, "git");
    }

    #[test]
    fn walks_subcommands_options_and_values() {
        assert_eq!(arg_kind(&ex("git checkout ")), Some(ArgKind::GitBranch));
        assert_eq!(arg_kind(&ex("systemctl restart ng")), Some(ArgKind::Service));
        // Variadic: still services after one.
        assert_eq!(arg_kind(&ex("systemctl restart nginx ph")), Some(ArgKind::Service));
        // An option that takes a value consumes the next word.
        assert!(matches!(ex("git commit -m ").expect, Expect::OptionArg { .. }));
        assert!(matches!(ex("git commit -m 'fix it' --am").expect, Expect::Option { .. }));
        // A global option with a value before the subcommand.
        assert_eq!(sub_of(&ex("git -C /srv/app ")).as_deref(), Some("git"));
        assert_eq!(arg_kind(&ex("git -C /srv/app checkout ")), Some(ArgKind::GitBranch));
        assert_eq!(arg_kind(&ex("ssh -p 2222 ")), Some(ArgKind::Host));
        assert_eq!(arg_kind(&ex("ssh -i ")), Some(ArgKind::File));
        assert_eq!(arg_kind(&ex("kill -s ")), Some(ArgKind::Signal));
        assert_eq!(arg_kind(&ex("docker exec -it ")), Some(ArgKind::Container));
        // --opt=value completes the value.
        let c = ex("docker run --restart=un");
        assert!(matches!(c.expect, Expect::OptionArg { .. }));
        assert_eq!((c.word.as_str(), c.replace.start), ("un", "docker run --restart=".len()));
        // After `--` everything is positional.
        assert_eq!(arg_kind(&ex("ls -- -")), Some(ArgKind::Path));
        // Options already given aren't offered again.
        match ex("ls -l -").expect {
            Expect::Option { used, .. } => assert!(used.contains(&"-l".to_string())),
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn redirections_and_unknown_commands_complete_paths() {
        assert!(matches!(ex("ls > ou").expect, Expect::Path));
        assert!(matches!(ex("sort < ").expect, Expect::Path));
        // The redirect target isn't an argument: `ls > x -` still offers ls's options.
        assert!(matches!(ex("ls > x -").expect, Expect::Option { .. }));
        assert!(matches!(ex("frobnicate some/pa").expect, Expect::Path));
        assert!(matches!(ex("cat <<EOF").expect, Expect::Nothing));
    }

    #[test]
    fn the_caret_picks_the_word() {
        let s = "git ch main";
        let c = analyze(s, 6, Shell::Posix);
        assert_eq!((c.word.as_str(), c.replace.clone()), ("ch", 4..6));
        // Inside a word: the whole word is replaced, the part before the caret matches.
        let c = analyze("git checkout", 6, Shell::Posix);
        assert_eq!((c.word.as_str(), c.replace.clone()), ("ch", 4..12));
        // Quoted word: unquoted text.
        let c = ex("cat 'my fi");
        assert_eq!(c.word, "my fi");
    }

    struct Fx {
        dirs: HashMap<String, Vec<Entry>>,
        dynamic: HashMap<Want, Vec<DynItem>>,
        recent: Vec<RecentDir>,
        history: Vec<String>,
        hosts: Vec<Host>,
    }

    fn e(name: &str, dir: bool) -> Entry {
        Entry { name: name.into(), dir, exec: false, hidden: false }
    }

    fn fx() -> Fx {
        let mut dirs = HashMap::new();
        dirs.insert("/home/me".into(), vec![e("apps", true), e("my notes", true), e("logs", true), e(".ssh", true), e("deploy.sh", false), e("README.md", false), e(".bashrc", false)]);
        dirs.insert("/home/me/apps".into(), vec![e("shop-api", true), e("web", true)]);
        dirs.insert("C:/".into(), vec![e("Users", true), e("Windows", true), e("pagefile.sys", false), Entry { name: "$Recycle.Bin".into(), dir: true, exec: false, hidden: true }]);
        dirs.insert("C:/Users/me".into(), vec![e("Documents", true), e("Downloads", true), e("NTUSER.DAT", false), e("setup.exe", false)]);
        let x = |name: &str| Entry { name: name.into(), dir: false, exec: true, hidden: false };
        dirs.insert("/home/me/Downloads".into(), vec![x("TermAI-1.1.0-x86_64.AppImage"), e("Termux-notes.txt", false), e("Templates", true)]);
        let mut dynamic = HashMap::new();
        dynamic.insert(Want::Dyn(Dyn::GitBranch, Some("/home/me".into())), parse_dyn(Dyn::GitBranch, "refs/heads/main\nrefs/heads/feature/login\nrefs/remotes/origin/HEAD\nrefs/remotes/origin/main\n"));
        let recent = vec![
            RecentDir { path: "/srv/app/current".into(), count: 30, last: 1_000_000 },
            RecentDir { path: "/var/log/nginx".into(), count: 5, last: 1_000_000 - 90_000 },
            RecentDir { path: "/home/me".into(), count: 50, last: 1_000_000 },
        ];
        let hosts = vec![Host { label: "web-01".into(), address: "10.0.1.11".into(), username: "deploy".into(), ..Default::default() }];
        Fx { dirs, dynamic, recent, history: vec!["git checkout main".into(), "git status".into(), "git checkout feature/login".into(), "cd /srv/app".into()], hosts }
    }

    fn run(f: &Fx, input: &str, shell: Shell, cwd: &str) -> Completion {
        let home = if cwd.starts_with("C:") { "C:/Users/me" } else { "/home/me" };
        let src = Sources {
            shell,
            win: cwd.starts_with("C:"),
            history: &f.history,
            exes: &[],
            dirs: &f.dirs,
            dynamic: &f.dynamic,
            recent: &f.recent,
            hosts: &f.hosts,
            cwd: Some(cwd),
            home: Some(home),
            now: 1_000_000,
        };
        complete(input, input.len(), &src)
    }

    fn disp(c: &Completion) -> Vec<&str> {
        c.items.iter().map(|i| i.display.as_str()).collect()
    }

    #[test]
    fn ranks_prefixes_first_then_history_then_fuzzy() {
        let f = fx();
        let c = run(&f, "git ch", Shell::Posix, "/home/me");
        let d = disp(&c);
        assert_eq!(&d[..2], ["checkout", "cherry-pick"]);
        assert!(d.contains(&"switch"), "fuzzy match: {d:?}");
        let hist = d.iter().position(|x| x.starts_with("git checkout")).unwrap();
        let sw = d.iter().position(|x| *x == "switch").unwrap();
        assert!(hist > 1 && hist < sw, "{d:?}");
        assert_eq!(c.items[0].insert, "checkout ");
        assert_eq!(c.typed, "ch");
        assert_eq!(c.items[0].hl, [0, 1]);
        assert!(c.auto);
        // The frecent history entry (newest) comes first.
        let h: Vec<&Item> = c.items.iter().filter(|i| i.kind == Kind::History).collect();
        assert_eq!(h[0].display, "git checkout feature/login");
        assert!(h[0].whole_line);
    }

    #[test]
    fn programs_by_path_and_in_this_folder() {
        let f = fx();
        // `./TermA`: the folder's entries, the program first, with a path the shell runs.
        let c = run(&f, "./TermA", Shell::Posix, "/home/me/Downloads");
        assert!(c.auto);
        assert_eq!(c.items[0].display, "TermAI-1.1.0-x86_64.AppImage");
        assert_eq!(c.items[0].insert, "./TermAI-1.1.0-x86_64.AppImage ");
        assert_eq!(c.items[0].desc, "Program");
        assert!(c.wants.contains(&Want::Dir("/home/me/Downloads".into())));
        // `./` alone: programs, then folders, then other files.
        let c = run(&f, "./", Shell::Posix, "/home/me/Downloads");
        assert_eq!(disp(&c), ["TermAI-1.1.0-x86_64.AppImage", "Templates/", "Termux-notes.txt"]);
        // Other folders by path: `../`, `~/`, absolute.
        let c = run(&f, "~/de", Shell::Posix, "/srv");
        assert_eq!(c.items[0].insert, "~/deploy.sh ");
        let c = run(&f, "../Downloads/Ter", Shell::Posix, "/home/me/apps");
        assert_eq!(c.items[0].insert, "../Downloads/TermAI-1.1.0-x86_64.AppImage ");
        // A bare word: commands first, then `./program` from this folder (not plain files).
        let c = run(&f, "TermA", Shell::Posix, "/home/me/Downloads");
        let it = c.items.iter().find(|i| i.desc == "Program in this folder").expect("program here");
        assert_eq!(it.insert, "./TermAI-1.1.0-x86_64.AppImage ");
        assert!(!disp(&c).iter().any(|d| d.contains("Termux")));
        // Windows: runnable by extension, `.\` for PowerShell.
        let c = run(&f, "set", Shell::PowerShell, "C:/Users/me");
        assert!(c.items.iter().any(|i| i.insert == ".\\setup.exe "), "{:?}", disp(&c));
        let c = run(&f, ".\\se", Shell::PowerShell, "C:/Users/me");
        assert_eq!(c.items[0].insert, ".\\setup.exe ");
    }

    #[test]
    fn fuzzy_prefers_boundaries_and_prefixes() {
        assert!(fuzzy("co", "checkout").is_some());
        assert!(fuzzy("xyz", "checkout").is_none());
        let (s1, _, p1) = fuzzy("chp", "cherry-pick").unwrap();
        assert!(!p1);
        let (_, hl, _) = fuzzy("cp", "cherry-pick").unwrap();
        assert_eq!(hl, [0, 7], "boundary match");
        let (s2, _, _) = fuzzy("che", "cherry-pick").unwrap();
        assert!(s2 > s1);
        let (_, _, pre) = fuzzy("Get-Ser", "get-service").unwrap();
        assert!(pre, "case-insensitive prefix");
        assert!(fuzzy("Get-Ser", "git-credential-helper-selector").is_none(), "too scattered");
        assert!(fuzzy("gco", "git-checkout").is_some());
    }

    #[test]
    fn options_values_and_dynamic_lists() {
        let f = fx();
        let c = run(&f, "docker run --", Shell::Posix, "/home/me");
        let d = disp(&c);
        assert_eq!(d[0], "--detach", "spec order for a bare --: {d:?}");
        assert!(d.contains(&"--name <name>"));
        assert!(d.iter().all(|x| x.starts_with("--")));
        let c = run(&f, "docker run --restart=un", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "unless-stopped ");
        let c = run(&f, "ls --col", Shell::Posix, "/home/me");
        assert_eq!((c.items[0].insert.as_str(), c.items[0].insert.ends_with(['/', '='])), ("--color=", true));
        // Branches come from the dynamic list for this folder (the remote HEAD is skipped).
        let c = run(&f, "git checkout ", Shell::Posix, "/home/me");
        assert!(c.auto);
        assert_eq!(&disp(&c)[..3], ["main", "feature/login", "origin/main"]);
        assert!(c.wants.contains(&Want::Dyn(Dyn::GitBranch, Some("/home/me".into()))));
        // Not fetched yet: nothing, but it's wanted.
        let c = run(&f, "git checkout ", Shell::Posix, "/srv");
        assert!(c.items.iter().all(|i| i.kind == Kind::History) && c.wants.contains(&Want::Dyn(Dyn::GitBranch, Some("/srv".into()))));
        let c = run(&f, "kill -s K", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "KILL ");
        let c = run(&f, "ssh dep@web", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "dep@10.0.1.11 ");
        let c = run(&f, "ssh web", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "deploy@10.0.1.11 ");
    }

    #[test]
    fn paths_folders_hidden_and_quoting() {
        let f = fx();
        let c = run(&f, "cat ", Shell::Posix, "/home/me");
        let d = disp(&c);
        assert!(d.contains(&"apps/") && d.contains(&"deploy.sh") && !d.contains(&".bashrc"), "{d:?}");
        let c = run(&f, "cat .b", Shell::Posix, "/home/me");
        assert_eq!(disp(&c), [".bashrc"]);
        let c = run(&f, "cat my", Shell::Posix, "/home/me");
        assert_eq!((c.items[0].insert.as_str(), c.items[0].insert.trim_end_matches('\'').ends_with('/')), ("'my notes/'", true));
        let c = run(&f, "cat ~/my", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "~/'my notes/'");
        let c = run(&f, "cat apps/sh", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].insert, "apps/shop-api/");
        let c = run(&f, "cat dep", Shell::Posix, "/home/me");
        assert_eq!((c.items[0].insert.as_str(), c.items[0].insert.ends_with(['/', '='])), ("deploy.sh ", false));
        // Not listed yet: the folder is wanted.
        let c = run(&f, "cat /etc/ng", Shell::Posix, "/home/me");
        assert!(c.wants.contains(&Want::Dir("/etc".into())));
        // Quoting per shell.
        assert_eq!(quote("my notes/", Shell::PowerShell), "'my notes/'");
        assert_eq!(quote("it's", Shell::Posix), r"'it'\''s'");
        assert_eq!(quote(r"C:\Program Files\", Shell::Cmd), r#""C:\Program Files\""#);
        assert_eq!(quote(r"$env:USERPROFILE\my docs\", Shell::PowerShell), r#""$env:USERPROFILE\my docs\""#);
        assert_eq!(quote("$HOME/my docs/", Shell::Posix), "$HOME/'my docs/'");
        assert_eq!(normalize("/home/me/../x/./y/"), "/home/x/y");
        assert_eq!(normalize(r"c:\Users\me\"), "C:/Users/me");
    }

    #[test]
    fn cd_offers_recent_folders_and_jumps() {
        let f = fx();
        let c = run(&f, "cd ", Shell::Posix, "/home/me");
        let d = disp(&c);
        assert!(c.auto);
        // Recent first (not the folder we're in), then .. - ~, then folders here only.
        assert_eq!(&d[..2], ["/srv/app/current", "/var/log/nginx"]);
        assert_eq!(&d[2..5], ["..", "-", "~"]);
        assert!(d.contains(&"apps/") && !d.contains(&"deploy.sh"), "{d:?}");
        // No folder here starts with "ngi": jump to the frecent one.
        let c = run(&f, "cd ngi", Shell::Posix, "/home/me");
        assert_eq!(c.items[0].kind, Kind::Jump);
        assert_eq!(c.items[0].insert, "/var/log/nginx ");
        // A folder here matches: no jumps.
        let c = run(&f, "cd ap", Shell::Posix, "/home/me");
        assert!(c.items.iter().all(|i| i.kind != Kind::Jump));
        assert_eq!(c.items[0].insert, "apps/");
    }

    #[test]
    fn frecency_visits_and_cap() {
        let mut v = vec![];
        for i in 0..250u64 {
            visit(&mut v, &format!("/d{i}"), 1000 + i);
        }
        visit(&mut v, "/d249", 2000);
        assert_eq!(v.len(), RECENT_CAP);
        assert_eq!(v.iter().find(|d| d.path == "/d249").unwrap().count, 2);
        assert_eq!(by_frecency(&v, 2000)[0].path, "/d249");
        assert_eq!(tilde("/home/me/x", Some("/home/me")), "~/x");
        assert_eq!(tilde("/home/meow", Some("/home/me")), "/home/meow");
    }

    #[test]
    fn spec_wrappers_attached_values_and_shells() {
        let f = fx();
        let p = Shell::Posix;
        // Wrappers read their own args: `timeout <duration> cmd`, `nice -n 10 cmd`.
        assert_eq!(sub_of(&ex("timeout -s KILL 5 git ")).as_deref(), Some("git"));
        assert_eq!(arg_kind(&ex("timeout -s ")), Some(ArgKind::Signal));
        assert!(matches!(ex("timeout 5 ").expect, Expect::Command));
        assert_eq!(sub_of(&ex("nice -n 10 git ")).as_deref(), Some("git"));
        // The command is optional for sudo: `sudo -` lists sudo's options.
        assert!(matches!(ex("sudo -").expect, Expect::Option { .. }));
        // A subcommand-level wrapper and a command argument hand over to the inner command.
        assert_eq!(sub_of(&ex("bundle exec git ")).as_deref(), Some("git"));
        assert_eq!(arg_kind(&ex("docker exec -it web git checkout ")), Some(ArgKind::GitBranch));
        assert_eq!(ex("ssh web-01 systemctl st").command, "systemctl");
        // `+` options don't use up the subcommand slot.
        assert_eq!(run(&f, "cargo +ni", p, "/home/me").items[0].insert, "+nightly ");
        assert_eq!(sub_of(&ex("cargo +nightly ")).as_deref(), Some("cargo"));
        assert!(run(&f, "cargo +nightly b", p, "/home/me").items.iter().any(|i| i.insert == "build "));
        // Multi-letter single-dash options are whole words; `key=` operands take their
        // value without a space.
        assert_eq!(run(&f, "gcc -std=c1", p, "/home/me").items[0].insert, "-std=c11 ");
        assert_eq!(run(&f, "dd i", p, "/home/me").items[0].insert, "if=");
        let c = run(&f, "dd if=dep", p, "/home/me");
        assert_eq!((c.items[0].insert.as_str(), c.replace.start), ("deploy.sh ", 6));
        // An attached value isn't mistaken for a cluster of short flags.
        assert!(matches!(arg_kind(&ex("gcc -std=c11 -Wall -o ")), Some(ArgKind::File | ArgKind::Path)));
        // Per-shell resolution: curl is real curl in bash, Invoke-WebRequest in PowerShell,
        // and real curl again as curl.exe.
        let ps = Shell::PowerShell;
        assert_eq!(analyze("curl ", 5, p).spec_name, "curl");
        assert_eq!(analyze("curl ", 5, ps).spec_name, "Invoke-WebRequest");
        assert_eq!(analyze("curl.exe ", 9, ps).spec_name, "curl");
        assert_eq!(run(&f, "curl -Out", ps, "C:/Users/me").items[0].insert, "-OutFile ");
        // `?` and `%` are commands in PowerShell, and shadowed names aren't offered twice.
        assert_eq!(analyze("gci | ? -Pr", 11, ps).spec_name, "Where-Object");
        assert_eq!(analyze("gci | % ", 8, ps).spec_name, "ForEach-Object");
        let c = run(&f, "cur", ps, "C:/Users/me");
        assert_eq!(c.items.iter().filter(|i| i.insert == "curl ").count(), 1);
        assert_eq!(c.items.iter().find(|i| i.insert == "curl ").map(|i| i.desc.as_str()), Some("Alias of Invoke-WebRequest"));
        // A Windows tool still resolves from a POSIX shell (robocopy.exe from WSL).
        assert_eq!(analyze("robocopy.exe a b /MI", 20, p).spec_name, "robocopy");
    }

    #[test]
    fn powershell_parameters_aliases_and_paths() {
        let f = fx();
        let ps = Shell::PowerShell;
        let c = run(&f, "Get-ChildItem -Pa", ps, "C:/Users/me");
        assert_eq!(c.items[0].insert, "-Path ");
        // Aliases resolve, case-insensitively: gci → Get-ChildItem.
        let c = run(&f, "gci -Re", ps, "C:/Users/me");
        assert_eq!(c.items[0].insert, "-Recurse ");
        let c = run(&f, "GCI -re", ps, "C:/Users/me");
        assert_eq!(c.items[0].insert, "-Recurse ");
        // An abbreviated parameter still takes its value: -Pa <path>.
        assert!(matches!(analyze("gci -Pa ", 8, ps).expect, Expect::OptionArg { .. }));
        // Windows paths: drive letters, backslashes kept and appended, case-insensitive.
        let c = run(&f, r"cd C:\Us", ps, "C:/Users/me");
        assert_eq!(c.items[0].insert, r"C:\Users\");
        let c = run(&f, "cd c:/us", ps, "C:/Users/me");
        assert_eq!(c.items[0].insert, "c:/Users/");
        // Hidden/system entries need a leading dot.
        let c = run(&f, r"cd C:\", ps, "C:/Users/me");
        assert!(!disp(&c).iter().any(|d| d.contains("Recycle")));
        // ~ and $env:USERPROFILE expand.
        let c = run(&f, r"cd $env:USERPROFILE\Doc", ps, "C:/");
        assert_eq!(c.items[0].insert, r"$env:USERPROFILE\Documents\");
        let c = run(&f, r"cd ~\Dow", ps, "C:/");
        assert_eq!(c.items[0].insert, r"~\Downloads\");
        // Set-Location is cd-like: recent folders on an empty word.
        let c = run(&f, "Set-Location ", ps, "C:/Users/me");
        assert_eq!(c.items[0].kind, Kind::Jump);
        // UNC paths don't crash.
        let _ = run(&f, r"cd \\server\share\x", ps, "C:/Users/me");
        let c = run(&f, "Get-Ser", ps, "C:/Users/me");
        assert_eq!(c.items[0].display, "Get-Service");
    }

    #[test]
    fn cmd_switches_and_robocopy() {
        let f = fx();
        let c = run(&f, "robocopy src dst /MI", Shell::Cmd, "C:/Users/me");
        assert_eq!(c.items[0].insert, "/MIR ");
        // /R:3 is a switch with its value attached; the next word is positional again.
        let c = run(&f, "robocopy src dst /R:3 /mo", Shell::Cmd, "C:/Users/me");
        assert_eq!(c.items[0].insert, "/mov ");
        assert!(c.items.iter().any(|i| i.insert == "/move "));
        // A switch that takes its value after `=` keeps the caret on it.
        assert_eq!(run(&f, "sfc /scanf", Shell::Cmd, "C:/").items[0].insert, "/scanfile=");
        // cmd quotes with double quotes.
        let c = run(&f, r"cd C:\Users\me\", Shell::Cmd, "C:/");
        assert!(c.items.iter().any(|i| i.insert == r"C:\Users\me\Documents\"));
        // In PowerShell, /X is a switch only for programs whose specs use them.
        let c = run(&f, "robocopy a b /MI", Shell::PowerShell, "C:/Users/me");
        assert_eq!(c.items[0].insert, "/MIR ");
    }

    #[test]
    fn parses_dynamic_outputs() {
        let s = parse_dyn(Dyn::Service, "nginx.service loaded active running A high performance web server\nssh.socket loaded active listening x\n");
        assert_eq!((s.len(), s[0].value.as_str()), (1, "nginx"));
        assert!(s[0].desc.starts_with("running"));
        let s = parse_dyn(Dyn::Service, "Spooler|Running|Print Spooler\n");
        assert_eq!((s[0].value.as_str(), s[0].desc.as_str()), ("Spooler", "Running  ·  Print Spooler"));
        let p = parse_dyn(Dyn::Process, "  1123 www-data nginx\n 1 root systemd\n");
        assert_eq!((p[0].value.as_str(), p[0].label.as_str()), ("1123", "nginx"));
        let p = parse_dyn(Dyn::Process, "\"chrome.exe\",\"4242\",\"Console\",\"1\",\"120,000 K\"\n");
        assert_eq!((p[0].value.as_str(), p[0].label.as_str()), ("4242", "chrome"));
        let h = parse_dyn(Dyn::SshHosts, "Host web-01 web-02\n  HostName 10.0.0.1\nHost *\nhost bastion\n");
        assert_eq!(h.iter().map(|x| x.value.as_str()).collect::<Vec<_>>(), ["web-01", "web-02", "bastion"]);
        let c = parse_dyn(Dyn::Container, "api|shop/api:1.4|Up 3 hours\n");
        assert_eq!((c[0].value.as_str(), c[0].desc.as_str()), ("api", "shop/api:1.4  ·  Up 3 hours"));
    }
}
