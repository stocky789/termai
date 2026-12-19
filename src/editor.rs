//! The SFTP tab's built-in text editor: one remote or local text file with a
//! line-number gutter, live change markers, indent guides, smart indentation,
//! find/replace, go to line, a review-changes diff and a status bar.
//!
//! The SFTP tab owns the file I/O: [`Editor::ui`] returns an [`EditorAct`], and
//! the tab reports back with [`Editor::saved`], [`Editor::save_failed`] or
//! [`Editor::reload`].
//!
//! Tabs: egui draws a tab as a fixed 4-space advance (no tab stops), so leading
//! tabs line up with the indent guides but a tab after other text is not aligned
//! to the next stop. The status bar's column counts real tab stops.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Event, FontId, Id, Key, Layout, Modifiers, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder};
use egui::text::{CCursor, CCursorRange, CharIndex, Galley, LayoutJob};
use egui::text_edit::TextEditState;

use crate::agent_files::{line_ops, Op};
use crate::style::{self, Icon, Kind};

/// Files bigger than this are not opened in the editor.
pub const MAX_EDIT_BYTES: u64 = 5 * 1024 * 1024;

/// Display width of a tab, in columns (egui's font tweak default).
const TAB_W: usize = 4;
/// Editor font size.
const FONT_SIZE: f32 = 13.0;
/// A NUL byte in this many leading bytes means the file is binary.
const SNIFF_BYTES: usize = 8 * 1024;
/// Unchanged lines shown around each change in the review diff.
const CONTEXT: usize = 3;
/// Find stops counting after this many matches.
const MAX_MATCHES: usize = 100_000;
/// How far a blank line looks up and down for the indentation its guides follow.
const GUIDE_SCAN: usize = 50;
/// Height of the toolbar, find bar and go-to bar.
const BAR_H: f32 = 36.0;
/// Height of the status bar.
const STATUS_H: f32 = 26.0;

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Gives each editor its own widget ids (the same file can be open twice).
static NEXT_UID: AtomicU64 = AtomicU64::new(1);

/// What the person asked the SFTP tab to do.
pub enum EditorAct {
    /// Write these bytes to the file (line endings and final newline already applied).
    Save(Vec<u8>),
    /// Read the file again and call `reload`.
    Reload,
}

// =====================================================================
// Pure text logic
// =====================================================================

/// How the file indents.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Indent {
    Tabs,
    Spaces(usize),
}

impl Indent {
    /// Columns per indent level.
    fn width(self) -> usize {
        match self {
            Indent::Tabs => TAB_W,
            Indent::Spaces(n) => n,
        }
    }
    /// One indent level as text.
    fn unit(self) -> String {
        match self {
            Indent::Tabs => "\t".into(),
            Indent::Spaces(n) => " ".repeat(n),
        }
    }
    fn label(self) -> String {
        match self {
            Indent::Tabs => format!("Tab Size: {TAB_W}"),
            Indent::Spaces(n) => format!("Spaces: {n}"),
        }
    }
}

/// Line ending written on save.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    fn bytes(self) -> &'static [u8] {
        match self {
            Eol::Lf => b"\n",
            Eol::Crlf => b"\r\n",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Eol::Lf => "LF",
            Eol::Crlf => "CRLF",
        }
    }
}

/// A file's bytes split into the text being edited and how to write it back.
#[derive(Debug, PartialEq)]
struct Decoded {
    /// `\n` line endings, without the final newline.
    text: String,
    eol: Eol,
    final_newline: bool,
    bom: bool,
}

/// Reads file bytes for editing: refuses binary and non-UTF-8 files (a lossy
/// decode would corrupt them on save), strips a BOM and normalises CRLF.
fn decode(bytes: &[u8]) -> Result<Decoded, String> {
    if bytes[..bytes.len().min(SNIFF_BYTES)].contains(&0) {
        return Err("This looks like a binary file, so it can't be opened in the editor.".into());
    }
    let (bom, body) = match bytes.strip_prefix(BOM) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    let s = std::str::from_utf8(body).map_err(|e| {
        format!("This file isn't valid UTF-8 text (bad byte at offset {}), so it can't be edited here without corrupting it.", e.valid_up_to() + if bom { BOM.len() } else { 0 })
    })?;
    let lf = s.bytes().filter(|&b| b == b'\n').count();
    let crlf = s.matches("\r\n").count();
    // The majority ending wins; the rest are normalised on save.
    let eol = if crlf > 0 && crlf * 2 >= lf { Eol::Crlf } else { Eol::Lf };
    let mut text = if crlf > 0 { s.replace("\r\n", "\n") } else { s.to_owned() };
    let final_newline = text.ends_with('\n');
    if final_newline {
        text.pop();
    }
    Ok(Decoded { text, eol, final_newline, bom })
}

/// The bytes to save: BOM, `text` with `eol` endings and the final newline.
fn encode(text: &str, eol: Eol, final_newline: bool, bom: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + if eol == Eol::Crlf { text.len() / 16 } else { 0 } + 8);
    if bom {
        out.extend_from_slice(BOM);
    }
    match eol {
        Eol::Lf => out.extend_from_slice(text.as_bytes()),
        Eol::Crlf => {
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    out.extend_from_slice(b"\r\n");
                }
                out.extend_from_slice(line.as_bytes());
            }
        }
    }
    if final_newline {
        out.extend_from_slice(eol.bytes());
    }
    out
}

/// Guesses the file's indentation: tabs when more lines start with a tab than
/// with spaces, else 2, 4 or 8 spaces by the most common change in leading
/// spaces between neighbouring lines; 4 spaces when nothing is indented.
fn detect_indent(text: &str) -> Indent {
    let (mut tabbed, mut spaced) = (0usize, 0usize);
    // Votes for 4, 2 and 8 (ties go to the earlier one).
    let mut votes = [(4usize, 0usize), (2, 0), (8, 0)];
    let mut prev = 0usize;
    for line in text.split('\n') {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            tabbed += 1;
            continue;
        }
        let n = line.len() - line.trim_start_matches(' ').len();
        if n > 0 {
            spaced += 1;
        }
        let d = n.abs_diff(prev);
        if let Some(v) = votes.iter_mut().find(|v| v.0 == d) {
            v.1 += 1;
        }
        prev = n;
    }
    if tabbed > spaced {
        return Indent::Tabs;
    }
    let best = votes.iter().fold((4, 0), |best, &v| if v.1 > best.1 { v } else { best });
    Indent::Spaces(best.0)
}

/// Display column at the end of `prefix` (tabs advance to the next tab stop).
fn visual_col(prefix: &str) -> usize {
    prefix.chars().fold(0, |c, ch| if ch == '\t' { c + TAB_W - c % TAB_W } else { c + 1 })
}

/// Width of a line's leading whitespace as egui draws it (a tab is a fixed advance).
fn lead_cols(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { TAB_W } else { 1 }).sum()
}

/// Byte offset of the start of the line holding byte `at`.
fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Byte offset of the end (before `\n`) of the line holding byte `at`.
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Bytes of leading indentation one outdent removes from `line`: a tab, or up to
/// one indent width of spaces.
fn outdent_len(line: &str, indent: Indent) -> usize {
    if line.starts_with('\t') {
        1
    } else {
        line.bytes().take(indent.width()).take_while(|&b| b == b' ').count()
    }
}

/// One text replacement and the selection after it (byte offsets into the new
/// text; both at or after `range.start`).
#[derive(Debug, PartialEq)]
struct Edit {
    range: Range<usize>,
    insert: String,
    anchor: usize,
    caret: usize,
}

impl Edit {
    fn apply(&self, text: &mut String) {
        text.replace_range(self.range.clone(), &self.insert);
    }
}

/// Indents (or outdents) every line touched by the selection `s..e`; a
/// selection ending at the start of a line leaves that line alone. Empty lines
/// stay empty. The new selection covers the lines.
fn shift_lines(text: &str, s: usize, e: usize, indent: Indent, outdent: bool) -> Edit {
    let first = line_start(text, s);
    let e = if e > s && e > first && text.as_bytes()[e - 1] == b'\n' { e - 1 } else { e };
    let last = line_end(text, e);
    let unit = indent.unit();
    let mut out = String::with_capacity(last - first + 64);
    for (i, line) in text[first..last].split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if outdent {
            out.push_str(&line[outdent_len(line, indent)..]);
        } else {
            if !line.is_empty() {
                out.push_str(&unit);
            }
            out.push_str(line);
        }
    }
    let end = first + out.len();
    Edit { range: first..last, insert: out, anchor: first, caret: end }
}

/// Tab: indents every selected line of a multi-line selection; otherwise
/// replaces the selection with one indent (spaces up to the next stop).
fn tab_edit(text: &str, anchor: usize, caret: usize, indent: Indent) -> Edit {
    let (s, e) = (anchor.min(caret), anchor.max(caret));
    if text[s..e].contains('\n') {
        return shift_lines(text, s, e, indent, false);
    }
    let insert = match indent {
        Indent::Tabs => "\t".to_string(),
        Indent::Spaces(n) => " ".repeat(n - visual_col(&text[line_start(text, s)..s]) % n),
    };
    let at = s + insert.len();
    Edit { range: s..e, insert, anchor: at, caret: at }
}

/// Shift+Tab: outdents every selected line, or the cursor's line. None when
/// there is nothing to remove.
fn outdent_edit(text: &str, anchor: usize, caret: usize, indent: Indent) -> Option<Edit> {
    let (s, e) = (anchor.min(caret), anchor.max(caret));
    if text[s..e].contains('\n') {
        let ed = shift_lines(text, s, e, indent, true);
        return (ed.insert != text[ed.range.clone()]).then_some(ed);
    }
    let ls = line_start(text, s);
    let r = outdent_len(&text[ls..], indent);
    if r == 0 {
        return None;
    }
    let shift = |p: usize| if p >= ls + r { p - r } else { ls };
    Some(Edit { range: ls..ls + r, insert: String::new(), anchor: shift(anchor), caret: shift(caret) })
}

/// Enter: a newline that keeps the line's leading whitespace, one level deeper
/// after a line ending in `{`, `[`, `(` or `:`. Between a bracket pair the
/// closing bracket moves to its own line under the opening one.
fn newline_edit(text: &str, anchor: usize, caret: usize, indent: Indent) -> Edit {
    let (s, mut e) = (anchor.min(caret), anchor.max(caret));
    let before = &text[line_start(text, s)..s];
    let ws = &before[..before.len() - before.trim_start_matches([' ', '\t']).len()];
    let opener = before.trim_end().chars().last().filter(|c| matches!(c, '{' | '[' | '(' | ':'));
    let mut insert = String::with_capacity(ws.len() * 2 + 8);
    insert.push('\n');
    insert.push_str(ws);
    if opener.is_some() {
        insert.push_str(&indent.unit());
    }
    let at = s + insert.len();
    let closer = match opener {
        Some('{') => Some('}'),
        Some('[') => Some(']'),
        Some('(') => Some(')'),
        _ => None,
    };
    if let Some(c) = closer {
        let rest = &text[e..line_end(text, e)];
        let trimmed = rest.trim_start_matches([' ', '\t']);
        if trimmed.starts_with(c) {
            e += rest.len() - trimmed.len();
            insert.push('\n');
            insert.push_str(ws);
        }
    }
    Edit { range: s..e, insert, anchor: at, caret: at }
}

/// Backspace inside leading spaces: removes back to the previous indent stop.
/// None when the cursor is not inside pure leading spaces.
fn backspace_edit(text: &str, pos: usize, indent: Indent) -> Option<Edit> {
    let ls = line_start(text, pos);
    let before = &text[ls..pos];
    if before.is_empty() || !before.bytes().all(|b| b == b' ') {
        return None;
    }
    let w = indent.width().max(1);
    let to = ls + (before.len() - 1) / w * w;
    Some(Edit { range: to..pos, insert: String::new(), anchor: to, caret: to })
}

/// Line start offsets of a text (byte and char), for cursor ↔ line lookups.
#[derive(Default)]
struct Lines {
    bytes: Vec<usize>,
    chars: Vec<usize>,
    /// Total chars in the text.
    total: usize,
}

impl Lines {
    fn new(text: &str) -> Self {
        let (mut bytes, mut chars) = (vec![0], vec![0]);
        let total = if text.is_ascii() {
            for (i, b) in text.bytes().enumerate() {
                if b == b'\n' {
                    bytes.push(i + 1);
                    chars.push(i + 1);
                }
            }
            text.len()
        } else {
            let mut n = 0;
            for (i, c) in text.char_indices() {
                n += 1;
                if c == '\n' {
                    bytes.push(i + 1);
                    chars.push(n);
                }
            }
            n
        };
        Lines { bytes, chars, total }
    }
    fn count(&self) -> usize {
        self.bytes.len()
    }
    /// Line (0-based) holding char `ci`.
    fn line_of_char(&self, ci: usize) -> usize {
        self.chars.partition_point(|&c| c <= ci).saturating_sub(1)
    }
    /// Byte range of line `l` without its `\n`.
    fn range(&self, text: &str, l: usize) -> Range<usize> {
        self.bytes[l]..self.bytes.get(l + 1).map_or(text.len(), |&b| b - 1)
    }
    fn line_text<'a>(&self, text: &'a str, l: usize) -> &'a str {
        &text[self.range(text, l)]
    }
    /// Byte offset of char `ci` (clamped to the end).
    fn byte_of_char(&self, text: &str, ci: usize) -> usize {
        let ci = ci.min(self.total);
        let l = self.line_of_char(ci);
        let start = self.bytes[l];
        text[start..].char_indices().nth(ci - self.chars[l]).map_or(text.len(), |(b, _)| start + b)
    }
    /// Char index of byte offset `b` (a char boundary).
    fn char_of_byte(&self, text: &str, b: usize) -> usize {
        let l = self.bytes.partition_point(|&x| x <= b).saturating_sub(1);
        self.chars[l] + text[self.bytes[l]..b].chars().count()
    }
    /// 0-based line and display column (tab stops) of char `ci`.
    fn line_col(&self, text: &str, ci: usize) -> (usize, usize) {
        let ci = ci.min(self.total);
        let l = self.line_of_char(ci);
        (l, visual_col(&text[self.bytes[l]..self.byte_of_char(text, ci)]))
    }
}

/// A line's change against the baseline, for the gutter.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mark {
    #[default]
    None,
    Added,
    Modified,
}

/// Gutter change markers of the current text against the baseline.
#[derive(Default, Debug, PartialEq)]
struct Marks {
    /// One per current line.
    lines: Vec<Mark>,
    /// Current lines with removed lines just above them, ascending; the line
    /// count means "after the last line".
    deleted: Vec<usize>,
    added: usize,
    removed: usize,
}

fn change_marks(base: &str, cur: &str) -> Marks {
    let b: Vec<&str> = cur.split('\n').collect();
    let mut m = Marks { lines: vec![Mark::None; b.len()], ..Default::default() };
    if base == cur {
        return m;
    }
    let a: Vec<&str> = base.split('\n').collect();
    let (mut j, mut dels, mut adds) = (0usize, 0usize, 0usize);
    let flush = |m: &mut Marks, j: usize, dels: &mut usize, adds: &mut usize| {
        if *adds == 0 && *dels > 0 {
            m.deleted.push(j);
        }
        for k in 0..*adds {
            m.lines[j - *adds + k] = if k < *dels { Mark::Modified } else { Mark::Added };
        }
        (*dels, *adds) = (0, 0);
    };
    for (op, _) in line_ops(&a, &b) {
        match op {
            Op::Same => {
                flush(&mut m, j, &mut dels, &mut adds);
                j += 1;
            }
            Op::Del => {
                dels += 1;
                m.removed += 1;
            }
            Op::Add => {
                adds += 1;
                m.added += 1;
                j += 1;
            }
        }
    }
    flush(&mut m, j, &mut dels, &mut adds);
    m
}

/// One row of the review diff (0-based line indices).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DiffRow {
    Hunk { old: usize, old_len: usize, new: usize, new_len: usize },
    Same { old: usize, new: usize },
    Del { old: usize },
    Add { new: usize },
}

/// Unified diff rows of `base` → `cur`: hunks with `CONTEXT` lines around each
/// change, plus the added and removed line counts.
fn diff_rows(base: &str, cur: &str) -> (Vec<DiffRow>, usize, usize) {
    if base == cur {
        return (Vec::new(), 0, 0);
    }
    let a: Vec<&str> = base.split('\n').collect();
    let b: Vec<&str> = cur.split('\n').collect();
    let (mut i, mut j, mut added, mut removed) = (0, 0, 0, 0);
    let all: Vec<DiffRow> = line_ops(&a, &b)
        .into_iter()
        .map(|(op, _)| match op {
            Op::Same => {
                (i, j) = (i + 1, j + 1);
                DiffRow::Same { old: i - 1, new: j - 1 }
            }
            Op::Del => {
                (i, removed) = (i + 1, removed + 1);
                DiffRow::Del { old: i - 1 }
            }
            Op::Add => {
                (j, added) = (j + 1, added + 1);
                DiffRow::Add { new: j - 1 }
            }
        })
        .collect();
    let n = all.len();
    let mut keep = vec![false; n];
    for (k, r) in all.iter().enumerate() {
        if !matches!(r, DiffRow::Same { .. }) {
            keep[k.saturating_sub(CONTEXT)..(k + CONTEXT + 1).min(n)].fill(true);
        }
    }
    let mut rows = Vec::new();
    let mut k = 0;
    while k < n {
        if !keep[k] {
            k += 1;
            continue;
        }
        let start = k;
        while k < n && keep[k] {
            k += 1;
        }
        let hunk = &all[start..k];
        // Where this hunk starts in each file: the first row that has a line there,
        // else the line after the last one before it.
        let old = hunk.iter().find_map(|r| match r {
            DiffRow::Same { old, .. } | DiffRow::Del { old } => Some(*old),
            _ => None,
        });
        let new = hunk.iter().find_map(|r| match r {
            DiffRow::Same { new, .. } | DiffRow::Add { new } => Some(*new),
            _ => None,
        });
        let before = |f: fn(&DiffRow) -> Option<usize>| all[..start].iter().rev().find_map(f).map_or(0, |x| x + 1);
        let old = old.unwrap_or_else(|| before(|r| match r {
            DiffRow::Same { old, .. } | DiffRow::Del { old } => Some(*old),
            _ => None,
        }));
        let new = new.unwrap_or_else(|| before(|r| match r {
            DiffRow::Same { new, .. } | DiffRow::Add { new } => Some(*new),
            _ => None,
        }));
        let old_len = hunk.iter().filter(|r| !matches!(r, DiffRow::Add { .. })).count();
        let new_len = hunk.iter().filter(|r| !matches!(r, DiffRow::Del { .. })).count();
        rows.push(DiffRow::Hunk { old, old_len, new, new_len });
        rows.extend_from_slice(hunk);
    }
    (rows, added, removed)
}

/// Byte ranges of non-overlapping matches of `query` (at most `limit`).
/// Ignoring case folds ASCII fast and other text char by char.
fn find_all(text: &str, query: &str, case: bool, limit: usize) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    if case {
        return text.match_indices(query).take(limit).map(|(i, m)| i..i + m.len()).collect();
    }
    let mut out = Vec::new();
    if query.is_ascii() {
        // An ASCII byte never sits inside a multi-byte char, so both ends are char boundaries.
        let (t, q) = (text.as_bytes(), query.as_bytes());
        let mut i = 0;
        while i + q.len() <= t.len() && out.len() < limit {
            if t[i..i + q.len()].eq_ignore_ascii_case(q) {
                out.push(i..i + q.len());
                i += q.len();
            } else {
                i += 1;
            }
        }
        return out;
    }
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut skip_to = 0;
    for (b, _) in text.char_indices() {
        if b < skip_to {
            continue;
        }
        if out.len() >= limit {
            break;
        }
        let (mut k, mut end) = (0, b);
        for ch in text[b..].chars() {
            let mut ok = true;
            for lc in ch.to_lowercase() {
                if q.get(k) == Some(&lc) {
                    k += 1;
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
            end += ch.len_utf8();
            if k == q.len() {
                out.push(b..end);
                skip_to = end;
                break;
            }
        }
    }
    out
}

/// `text` shortened from the left with "…" to at most `max` chars.
fn elide_start(text: &str, max: usize) -> String {
    let n = text.chars().count();
    if n <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut s = String::from("…");
    s.extend(text.chars().skip(n - keep));
    s
}

// =====================================================================
// The editor
// =====================================================================

/// A find match, in bytes (for replacing) and chars (for the cursor and highlights).
struct Match {
    bytes: Range<usize>,
    chars: Range<usize>,
}

#[derive(Default)]
struct Find {
    open: bool,
    replace: bool,
    query: String,
    repl: String,
    case: bool,
    matches: Vec<Match>,
    capped: bool,
    /// The current match.
    cur: Option<usize>,
    /// (text version, query, case) the matches were found for.
    key: Option<(u64, String, bool)>,
}

/// The review diff, cached for one (text, baseline) version pair.
struct Review {
    key: (u64, u64),
    rows: Vec<DiffRow>,
    base: Lines,
    added: usize,
    removed: usize,
    /// Longest shown line, in chars (for the horizontal scroll width).
    max_chars: usize,
}

/// Widget ids of one editor.
#[derive(Clone, Copy)]
struct Ids {
    text: Id,
    find: Id,
    repl: Id,
    goto: Id,
}

impl Ids {
    fn contains(&self, id: Id) -> bool {
        [self.text, self.find, self.repl, self.goto].contains(&id)
    }
}

/// Text-edit keys the editor handles itself.
#[derive(Clone, Copy)]
enum KeyEdit {
    Indent,
    Outdent,
    Newline,
}

/// One file open in the editor.
pub struct Editor {
    pub path: String,
    pub remote: bool,
    uid: u64,
    /// The text being edited (`\n` endings, no final newline).
    text: String,
    /// The last loaded or saved text.
    base: String,
    eol: Eol,
    base_eol: Eol,
    final_newline: bool,
    bom: bool,
    indent: Indent,
    /// Bumped on every text change.
    ver: u64,
    /// Bumped on every baseline change.
    base_ver: u64,
    /// (ver, base_ver) that `lines`, `marks` and `dirty` were computed for.
    seen: (u64, u64),
    lines: Lines,
    marks: Marks,
    dirty: bool,
    /// The text and ending of the save in flight.
    saving: Option<(String, Eol)>,
    error: Option<String>,
    wrap: bool,
    review: bool,
    review_cache: Option<Review>,
    find: Find,
    /// The go-to-line field, when open.
    goto: Option<String>,
    /// A selection (anchor, caret in chars) to give the text box before it draws.
    sel: Option<(usize, usize)>,
    /// A char to scroll into view after layout (centred when true).
    scroll_to: Option<(usize, bool)>,
    /// The last known selection (anchor, caret in chars).
    cursor: (usize, usize),
    /// Width of the unwrapped text last frame (the text box is made this wide).
    content_w: f32,
    /// One of the editor's widgets had focus at the end of last frame.
    mine_last: bool,
}

impl Editor {
    /// Err("…looks like a binary file…") when a NUL byte is in the first 8 KB; Err for invalid UTF-8 (never lossy: saving would corrupt the file).
    pub fn new(path: String, remote: bool, bytes: &[u8]) -> Result<Editor, String> {
        let d = decode(bytes)?;
        let mut ed = Editor {
            path,
            remote,
            uid: NEXT_UID.fetch_add(1, Ordering::Relaxed),
            indent: detect_indent(&d.text),
            base: d.text.clone(),
            text: d.text,
            eol: d.eol,
            base_eol: d.eol,
            final_newline: d.final_newline,
            bom: d.bom,
            ver: 1,
            base_ver: 1,
            seen: (0, 0),
            lines: Lines::default(),
            marks: Marks::default(),
            dirty: false,
            saving: None,
            error: None,
            wrap: false,
            review: false,
            review_cache: None,
            find: Find::default(),
            goto: None,
            sel: None,
            scroll_to: None,
            cursor: (0, 0),
            content_w: 0.0,
            mine_last: false,
        };
        ed.refresh();
        Ok(ed)
    }

    /// File name (last path segment, '/' or '\\' separated) for the tab label.
    pub fn name(&self) -> &str {
        self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path)
    }

    /// Text differs from the last loaded/saved text.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Starts a save from outside (e.g. "Save" in a close-tab prompt): the bytes to write, as `EditorAct::Save` would carry, and the editor enters its saving state. None when clean or a save is already in flight.
    pub fn request_save(&mut self) -> Option<Vec<u8>> {
        self.refresh();
        if !self.dirty || self.saving.is_some() {
            return None;
        }
        self.error = None;
        self.saving = Some((self.text.clone(), self.eol));
        Some(encode(&self.text, self.eol, self.final_newline, self.bom))
    }

    /// The write for the last `EditorAct::Save` succeeded: the text that was saved becomes the new baseline (if the person typed during the save it stays dirty).
    pub fn saved(&mut self) {
        if let Some((text, eol)) = self.saving.take() {
            self.base = text;
            self.base_eol = eol;
            self.base_ver += 1;
        }
        self.error = None;
        self.refresh();
    }

    /// The write failed: show `err` in the editor's status bar, keep the text.
    pub fn save_failed(&mut self, err: String) {
        self.saving = None;
        self.error = Some(err);
    }

    /// Replace the content from disk (after Reload) — becomes the baseline; Err like `new`.
    pub fn reload(&mut self, bytes: &[u8]) -> Result<(), String> {
        let d = decode(bytes)?;
        self.indent = detect_indent(&d.text);
        self.base = d.text.clone();
        self.text = d.text;
        (self.eol, self.base_eol) = (d.eol, d.eol);
        self.final_newline = d.final_newline;
        self.bom = d.bom;
        self.saving = None;
        self.error = None;
        self.ver += 1;
        self.base_ver += 1;
        self.refresh();
        self.sel = Some(self.cursor);
        Ok(())
    }

    /// Replaces the edited text (not the baseline), as if typed; for `--demo` screenshots.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.replace("\r\n", "\n");
        self.ver += 1;
        self.refresh();
        self.sel = Some(self.cursor);
    }

    /// Shows or hides the Review changes diff.
    pub fn set_review(&mut self, on: bool) {
        self.review = on;
    }

    /// Recomputes the line table, change markers, dirty flag and find matches
    /// when the text or the baseline changed since last time.
    fn refresh(&mut self) {
        if self.seen != (self.ver, self.base_ver) {
            self.seen = (self.ver, self.base_ver);
            self.lines = Lines::new(&self.text);
            self.marks = change_marks(&self.base, &self.text);
            self.update_dirty();
        }
        self.refresh_find();
    }

    fn update_dirty(&mut self) {
        self.dirty = self.eol != self.base_eol || self.text != self.base;
    }

    fn ids(&self) -> Ids {
        let b = Id::unique(("termai_editor", self.uid));
        Ids { text: b.with("text"), find: b.with("find"), repl: b.with("repl"), goto: b.with("goto") }
    }

    /// The text box's selection (anchor, caret in chars), clamped to the text.
    fn selection(&self, ctx: &egui::Context, id: Id) -> (usize, usize) {
        let (a, c) = self.sel.unwrap_or_else(|| TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range()).map_or(self.cursor, |r| (r.secondary.index.0, r.primary.index.0)));
        (a.min(self.lines.total), c.min(self.lines.total))
    }

    /// Selects anchor..caret (chars) and scrolls the caret into view.
    fn select(&mut self, anchor: usize, caret: usize, center: bool) {
        self.sel = Some((anchor, caret));
        self.cursor = (anchor, caret);
        self.scroll_to = Some((caret, center));
    }

    /// Applies an edit, then selects what it says.
    fn apply(&mut self, e: Edit) {
        let start = self.lines.char_of_byte(&self.text, e.range.start);
        e.apply(&mut self.text);
        let a = start + self.text[e.range.start..e.anchor].chars().count();
        let c = start + self.text[e.range.start..e.caret].chars().count();
        self.ver += 1;
        self.refresh();
        self.select(a, c, false);
    }

    fn key_edit(&mut self, ctx: &egui::Context, id: Id, k: KeyEdit) {
        let (a, c) = self.selection(ctx, id);
        let (ab, cb) = (self.lines.byte_of_char(&self.text, a), self.lines.byte_of_char(&self.text, c));
        let e = match k {
            KeyEdit::Indent => Some(tab_edit(&self.text, ab, cb, self.indent)),
            KeyEdit::Outdent => outdent_edit(&self.text, ab, cb, self.indent),
            KeyEdit::Newline => Some(newline_edit(&self.text, ab, cb, self.indent)),
        };
        if let Some(e) = e {
            self.apply(e);
        }
    }

    /// Tab, Shift+Tab, Enter and Backspace in the text box, taken before the
    /// text box sees them.
    fn text_keys(&mut self, ctx: &egui::Context, id: Id) {
        let plain = |m: &Modifiers, shift: bool| m.shift == shift && !m.alt && !m.ctrl && !m.command && !m.mac_cmd;
        let take = |key: Key, shift: bool| {
            ctx.input_mut(|i| {
                let mut n = 0;
                i.events.retain(|e| {
                    let hit = matches!(e, Event::Key { key: k, pressed: true, modifiers: m, .. } if *k == key && plain(m, shift));
                    n += usize::from(hit);
                    !hit
                });
                n
            })
        };
        for _ in 0..take(Key::Tab, true) {
            self.key_edit(ctx, id, KeyEdit::Outdent);
        }
        for _ in 0..take(Key::Tab, false) {
            self.key_edit(ctx, id, KeyEdit::Indent);
        }
        for _ in 0..take(Key::Enter, false) + take(Key::Enter, true) {
            self.key_edit(ctx, id, KeyEdit::Newline);
        }
        // Backspace is only taken when it removes back to an indent stop.
        let is_bs = |e: &Event| matches!(e, Event::Key { key: Key::Backspace, pressed: true, modifiers: m, .. } if plain(m, false));
        while ctx.input(|i| i.events.iter().any(is_bs)) {
            let (a, c) = self.selection(ctx, id);
            if a != c {
                break;
            }
            let Some(e) = backspace_edit(&self.text, self.lines.byte_of_char(&self.text, c), self.indent) else { break };
            ctx.input_mut(|i| {
                if let Some(k) = i.events.iter().position(is_bs) {
                    i.events.remove(k);
                }
            });
            self.apply(e);
        }
    }

    /// Hands a pending selection to the text box.
    fn apply_sel(&mut self, ctx: &egui::Context, id: Id) {
        if let Some((a, c)) = self.sel.take() {
            let (a, c) = (a.min(self.lines.total), c.min(self.lines.total));
            let mut st = TextEditState::load(ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(c))));
            st.store(ctx, id);
            self.cursor = (a, c);
        }
    }

    fn revert(&mut self) {
        self.text = self.base.clone();
        self.eol = self.base_eol;
        self.ver += 1;
        self.refresh();
        self.review = false;
        self.sel = Some(self.cursor);
    }

    fn open_find(&mut self, ctx: &egui::Context, ids: Ids, replace: bool) {
        self.review = false;
        self.find.open = true;
        self.find.replace |= replace;
        let (a, c) = self.selection(ctx, ids.text);
        if a != c {
            let (s, e) = (self.lines.byte_of_char(&self.text, a.min(c)), self.lines.byte_of_char(&self.text, a.max(c)));
            let picked = &self.text[s..e];
            if !picked.contains('\n') && picked.len() <= 200 {
                self.find.query = picked.to_owned();
            }
        }
        let mut st = TextEditState::load(ctx, ids.find).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::select_all_str(&self.find.query)));
        st.store(ctx, ids.find);
        ctx.memory_mut(|m| m.request_focus(ids.find));
    }

    fn close_find(&mut self) {
        self.find.open = false;
        self.find.matches.clear();
        self.find.cur = None;
        self.find.key = None;
    }

    /// Finds the matches again when the query or the text changed; a new query
    /// selects the first match at or after the cursor.
    fn refresh_find(&mut self) {
        let f = &self.find;
        if !f.open {
            return;
        }
        let (query_changed, text_changed) = match &f.key {
            None => (true, true),
            Some((v, q, c)) => (*q != f.query || *c != f.case, *v != self.ver),
        };
        if !query_changed && !text_changed {
            return;
        }
        self.compute_matches();
        let n = self.find.matches.len();
        if query_changed {
            let from = self.cursor.0.min(self.cursor.1);
            self.find.cur = (n > 0).then(|| self.find.matches.iter().position(|m| m.chars.start >= from).unwrap_or(0));
            if let Some(i) = self.find.cur {
                self.select_match(i);
            }
        } else {
            self.find.cur = self.find.cur.filter(|_| n > 0).map(|i| i.min(n - 1));
        }
    }

    fn compute_matches(&mut self) {
        let ranges = find_all(&self.text, &self.find.query, self.find.case, MAX_MATCHES + 1);
        self.find.capped = ranges.len() > MAX_MATCHES;
        // Byte → char offsets in one pass.
        let (mut b, mut c) = (0, 0);
        self.find.matches = ranges
            .into_iter()
            .take(MAX_MATCHES)
            .map(|r| {
                c += self.text[b..r.start].chars().count();
                let len = self.text[r.clone()].chars().count();
                b = r.end;
                let m = Match { chars: c..c + len, bytes: r };
                c += len;
                m
            })
            .collect();
        self.find.key = Some((self.ver, self.find.query.clone(), self.find.case));
    }

    fn select_match(&mut self, i: usize) {
        let r = self.find.matches[i].chars.clone();
        self.select(r.start, r.end, true);
    }

    /// Moves to the next (`forward`) or previous match.
    fn step(&mut self, forward: bool) {
        let n = self.find.matches.len();
        if n == 0 {
            return;
        }
        let i = match self.find.cur {
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None => 0,
        };
        self.find.cur = Some(i);
        self.select_match(i);
    }

    fn replace_one(&mut self) {
        let Some(i) = self.find.cur.filter(|&i| i < self.find.matches.len()) else { return };
        let r = self.find.matches[i].bytes.clone();
        let end = r.start + self.find.repl.len();
        self.apply(Edit { range: r, insert: self.find.repl.clone(), anchor: end, caret: end });
        self.compute_matches();
        let m = &self.find.matches;
        self.find.cur = (!m.is_empty()).then(|| m.iter().position(|x| x.bytes.start >= end).unwrap_or(0));
        if let Some(i) = self.find.cur {
            self.select_match(i);
        }
    }

    fn replace_all(&mut self) {
        let (Some(first), Some(last)) = (self.find.matches.first(), self.find.matches.last()) else { return };
        let span = first.bytes.start..last.bytes.end;
        let mut out = String::with_capacity(span.len());
        let mut at = span.start;
        for m in &self.find.matches {
            out.push_str(&self.text[at..m.bytes.start]);
            out.push_str(&self.find.repl);
            at = m.bytes.end;
        }
        let end = span.start + out.len();
        self.apply(Edit { range: span, insert: out, anchor: end, caret: end });
        self.compute_matches();
        self.find.cur = None;
    }

    fn goto_jump(&mut self, ctx: &egui::Context, ids: Ids) {
        let n = self.goto.take().and_then(|s| s.trim().parse::<usize>().ok());
        if let Some(n) = n {
            let l = n.clamp(1, self.lines.count()) - 1;
            let c = self.lines.chars[l];
            self.select(c, c, true);
        }
        ctx.memory_mut(|m| m.request_focus(ids.text));
    }

    /// Editor shortcuts; only called while the editor is the active widget.
    fn shortcuts(&mut self, ctx: &egui::Context, ids: Ids, focused: Option<Id>, act: &mut Option<EditorAct>) {
        let key = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if key(Modifiers::COMMAND, Key::S) {
            if let Some(b) = self.request_save() {
                *act = Some(EditorAct::Save(b));
            }
        }
        if key(Modifiers::COMMAND, Key::F) {
            self.open_find(ctx, ids, false);
        }
        if key(Modifiers::COMMAND, Key::H) {
            self.open_find(ctx, ids, true);
        }
        if key(Modifiers::COMMAND, Key::G) {
            self.review = false;
            self.goto = Some(String::new());
            ctx.memory_mut(|m| m.request_focus(ids.goto));
        }
        if self.find.open {
            if key(Modifiers::SHIFT, Key::F3) {
                self.step(false);
            }
            if key(Modifiers::NONE, Key::F3) {
                self.step(true);
            }
            if focused == Some(ids.find) {
                if key(Modifiers::SHIFT, Key::Enter) {
                    self.step(false);
                }
                if key(Modifiers::NONE, Key::Enter) {
                    self.step(true);
                }
            }
            if focused == Some(ids.repl) && key(Modifiers::NONE, Key::Enter) {
                self.replace_one();
            }
        }
        if focused == Some(ids.goto) && key(Modifiers::NONE, Key::Enter) {
            self.goto_jump(ctx, ids);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.goto.is_some() {
                self.goto = None;
                ctx.memory_mut(|m| m.request_focus(ids.text));
            } else if self.find.open {
                self.close_find();
                ctx.memory_mut(|m| m.request_focus(ids.text));
            }
        }
    }

    /// Draws the whole editor into the available space; returns an action when the person asked for one.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<EditorAct> {
        self.refresh();
        let ids = self.ids();
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        ui.advance_cursor_after_rect(rect);
        let mut act = None;

        let focused = ctx.memory(|m| m.focused());
        let mine = focused.is_some_and(|f| ids.contains(f));
        if mine || (focused.is_none() && (self.mine_last || ui.rect_contains_pointer(rect))) {
            self.shortcuts(&ctx, ids, focused, &mut act);
        }

        let uid = self.uid;
        let bar = move |ui: &mut Ui, r: Rect, salt: &str| {
            ui.painter().rect_filled(r, 0.0, style::bg_surface());
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, style::stroke_subtle());
            let mut child = ui.new_child(UiBuilder::new().id_salt((salt, uid)).max_rect(r.shrink2(vec2(style::SP_8, 0.0))).layout(Layout::left_to_right(Align::Center)));
            child.spacing_mut().item_spacing.x = style::SP_4;
            child
        };
        let mut top = rect.top();
        let tb = Rect::from_min_max(rect.min, pos2(rect.right(), top + BAR_H));
        self.toolbar(&mut bar(ui, tb, "editor_toolbar"), &ctx, ids, &mut act);
        top += BAR_H;
        if self.find.open && !self.review {
            let r = Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), top + BAR_H));
            self.find_bar(&mut bar(ui, r, "editor_find"), &ctx, ids);
            top += BAR_H;
        }
        if self.goto.is_some() && !self.review {
            let r = Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), top + BAR_H));
            self.goto_bar(&mut bar(ui, r, "editor_goto"), &ctx, ids);
            top += BAR_H;
        }
        let sb = Rect::from_min_max(pos2(rect.left(), (rect.bottom() - STATUS_H).max(top)), rect.max);
        let main = Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), sb.top()));
        if self.review {
            self.review_area(ui, main);
        } else {
            if ctx.memory(|m| m.has_focus(ids.text)) {
                self.text_keys(&ctx, ids.text);
            }
            self.apply_sel(&ctx, ids.text);
            self.code_area(ui, main, ids.text);
        }
        ui.painter().rect_filled(sb, 0.0, style::bg_surface());
        ui.painter().hline(sb.x_range(), sb.top() + 0.5, style::stroke_subtle());
        let mut st = ui.new_child(UiBuilder::new().id_salt(("editor_status", self.uid)).max_rect(sb.shrink2(vec2(style::SP_12, 0.0))).layout(Layout::left_to_right(Align::Center)));
        self.status_bar(&mut st);

        self.mine_last = ctx.memory(|m| m.focused()).is_some_and(|f| ids.contains(f));
        act
    }

    fn toolbar(&mut self, ui: &mut Ui, ctx: &egui::Context, ids: Ids, act: &mut Option<EditorAct>) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let saving = self.saving.is_some();
            let save = style::btn(Kind::Primary, if saving { "Saving…" } else { "Save" }).small().enabled(self.dirty && !saving).tip("Save (Ctrl+S)").ui(ui);
            if save.clicked() {
                if let Some(b) = self.request_save() {
                    *act = Some(EditorAct::Save(b));
                }
            }
            let reload = style::btn(Kind::Ghost, "Reload from disk").icon(Icon::Refresh).small().tip("Read the file again").ui(ui);
            if self.dirty {
                style::dropdown_menu(&reload, |ui| {
                    if style::menu_item(ui, Some(Icon::Refresh), "Discard changes and reload", "", true).clicked() {
                        *act = Some(EditorAct::Reload);
                    }
                });
            } else if reload.clicked() {
                *act = Some(EditorAct::Reload);
            }
            let revert = style::btn(Kind::Ghost, "Revert").small().enabled(self.dirty).tip("Discard your edits").ui(ui);
            let mut do_revert = false;
            style::dropdown_menu(&revert, |ui| {
                if style::menu_item(ui, Some(Icon::Trash), "Discard changes", "", true).clicked() {
                    do_revert = true;
                }
            });
            if do_revert {
                self.revert();
            }
            if toggle_btn(ui, self.review, Icon::Eye, "Review changes", "Show what changed since the last save", self.dirty || self.review) {
                self.review = !self.review;
            }
            if toggle_btn(ui, self.wrap, Icon::List, "Word wrap", "Wrap long lines", true) {
                self.wrap = !self.wrap;
            }
            if toggle_btn(ui, self.find.open, Icon::Search, "Find", "Find and replace (Ctrl+F)", true) {
                if self.find.open {
                    self.close_find();
                } else {
                    self.open_find(ctx, ids, false);
                }
            }
            ui.add_space(style::SP_8);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                style::icon(ui, Icon::File, 14.0, style::TEXT_TERTIARY);
                let font = style::mono(style::TS_SMALL);
                let cw = ctx.fonts_mut(|f| f.glyph_width(&font, 'M')).max(1.0);
                let max = ((ui.available_width() - 20.0) / cw).floor().max(4.0) as usize;
                ui.add(egui::Label::new(RichText::new(elide_start(&self.path, max)).font(font).color(style::TEXT_TERTIARY)).selectable(false)).on_hover_text(&self.path);
                if self.dirty {
                    let (r, resp) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, style::TEXT_SECONDARY);
                    resp.on_hover_text("Unsaved changes");
                }
            });
        });
    }

    fn find_bar(&mut self, ui: &mut Ui, ctx: &egui::Context, ids: Ids) {
        let chev = if self.find.replace { Icon::ChevronDown } else { Icon::ChevronRight };
        if style::btn(Kind::Ghost, "").icon(chev).small().tip("Toggle replace (Ctrl+H)").ui(ui).clicked() {
            self.find.replace = !self.find.replace;
        }
        ui.add(style::field(&mut self.find.query, "Find").id(ids.find).desired_width(220.0));
        if style::chip(ui, self.find.case, "Aa").on_hover_text("Match case").clicked() {
            self.find.case = !self.find.case;
        }
        self.refresh_find();
        let n = self.find.matches.len();
        let count = if self.find.query.is_empty() {
            String::new()
        } else if n == 0 {
            "No results".into()
        } else {
            let cur = self.find.cur.map_or("?".into(), |i| (i + 1).to_string());
            format!("{cur} of {n}{}", if self.find.capped { "+" } else { "" })
        };
        ui.add_sized(vec2(84.0, style::H_COMPACT), egui::Label::new(RichText::new(count).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).selectable(false));
        if style::btn(Kind::Ghost, "").icon(Icon::ChevronLeft).small().enabled(n > 0).tip("Previous match (Shift+Enter)").ui(ui).clicked() {
            self.step(false);
        }
        if style::btn(Kind::Ghost, "").icon(Icon::ChevronRight).small().enabled(n > 0).tip("Next match (Enter)").ui(ui).clicked() {
            self.step(true);
        }
        if self.find.replace {
            ui.add_space(style::SP_8);
            ui.add(style::field(&mut self.find.repl, "Replace").id(ids.repl).desired_width(180.0));
            if style::btn(Kind::Ghost, "Replace").small().enabled(self.find.cur.is_some()).tip("Replace this match (Enter)").ui(ui).clicked() {
                self.replace_one();
            }
            if style::btn(Kind::Ghost, "Replace all").small().enabled(n > 0).ui(ui).clicked() {
                self.replace_all();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if style::icon_btn(ui, Icon::Close, "Close (Esc)").clicked() {
                self.close_find();
                ctx.memory_mut(|m| m.request_focus(ids.text));
            }
        });
    }

    fn goto_bar(&mut self, ui: &mut Ui, ctx: &egui::Context, ids: Ids) {
        let total = self.lines.count();
        ui.label(RichText::new("Go to line").size(style::TS_SMALL).color(style::TEXT_SECONDARY));
        if let Some(s) = &mut self.goto {
            ui.add(style::field(s, &format!("1–{total}")).id(ids.goto).desired_width(100.0));
        }
        if style::btn(Kind::Ghost, "Go").small().ui(ui).clicked() {
            self.goto_jump(ctx, ids);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if style::icon_btn(ui, Icon::Close, "Close (Esc)").clicked() {
                self.goto = None;
            }
        });
    }

    fn code_area(&mut self, ui: &mut Ui, rect: Rect, text_id: Id) {
        let font = style::mono(FONT_SIZE);
        let cw = ui.ctx().fonts_mut(|f| f.glyph_width(&font, ' '));
        ui.painter().rect_filled(rect, 0.0, style::bg_input());
        let digits = self.lines.count().to_string().len().max(2);
        let gutter = Rect::from_min_max(rect.min, pos2(rect.left() + (digits as f32 * cw + 28.0).round(), rect.bottom()));
        let view = Rect::from_min_max(pos2(gutter.right(), rect.top()), rect.max);
        let gp = ui.painter_at(gutter);
        let mut child = ui.new_child(UiBuilder::new().id_salt(("editor_text", self.uid)).max_rect(view).layout(Layout::top_down(Align::Min)));
        let wrap = self.wrap;
        let min_w = if wrap { 0.0 } else { self.content_w };
        let area = if wrap { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
        area.id_salt(("editor_scroll", self.uid)).auto_shrink([false, false]).show(&mut child, |ui| {
            let under = ui.painter().add(Shape::Noop);
            let lay_font = font.clone();
            let mut layouter = move |ui: &Ui, buf: &dyn egui::TextBuffer, wrap_w: f32| {
                let mut job = LayoutJob::simple(buf.as_str().to_owned(), lay_font.clone(), style::TEXT_PRIMARY, if wrap { wrap_w } else { f32::INFINITY });
                job.keep_trailing_whitespace = true;
                ui.painter().layout_job(job)
            };
            let out = egui::TextEdit::multiline(&mut self.text)
                .id(text_id)
                .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 24, top: 4, bottom: 8 }))
                .font(font.clone())
                .desired_width(f32::INFINITY)
                .min_size(vec2(min_w, view.height()))
                .lock_focus(true)
                .cursor_at_end(false)
                .layouter(&mut layouter)
                .show(ui);
            if out.response.changed() {
                self.ver += 1;
                self.refresh();
            }
            if let Some(r) = out.cursor_range {
                self.cursor = (r.secondary.index.0, r.primary.index.0);
            }
            let galley = out.galley;
            let origin = out.galley_pos - vec2(galley.rect.left(), 0.0);
            let w = galley.size().x + 32.0;
            if !wrap && (w - self.content_w).abs() > 0.5 {
                self.content_w = w;
                ui.ctx().request_repaint();
            }
            if let Some((c, center)) = self.scroll_to.take() {
                let r = galley.pos_from_cursor(CCursor::new(c)).translate(origin.to_vec2());
                ui.scroll_to_rect(r.expand2(vec2(cw * 2.0, 0.0)), center.then_some(Align::Center));
            }
            let shapes = self.decorations(&galley, origin, view, &gp, gutter, cw, &font);
            ui.painter().set(under, Shape::Vec(shapes));
        });
    }

    /// Paints the gutter (line numbers, change markers) for the visible rows and
    /// returns what goes under the text: the current-line band, find highlights
    /// and indent guides.
    fn decorations(&self, galley: &Galley, origin: Pos2, view: Rect, gp: &Painter, gutter: Rect, cw: f32, font: &FontId) -> Vec<Shape> {
        let mut shapes = Vec::new();
        let rows = &galley.rows;
        let r0 = rows.partition_point(|r| origin.y + r.max_y() < view.top());
        let (mut line, mut ch) = rows[..r0].iter().fold((0usize, 0usize), |(l, c), r| (l + usize::from(r.ends_with_newline), c + r.char_count_including_newline().0));
        let cur_line = self.lines.line_of_char(self.cursor.1);
        let n_lines = self.lines.count();
        let unit = self.indent.width();
        let guide = Stroke::new(1.0, style::border_subtle());
        let matches: &[Match] = if self.find.open { &self.find.matches } else { &[] };
        let mut mi = matches.partition_point(|m| m.chars.end <= ch);
        let bar_x = gutter.right() - 5.0;
        let mut indent_cols = 0;
        let wedge = |y: f32| Shape::convex_polygon(vec![pos2(bar_x - 1.0, y - 4.0), pos2(bar_x + 4.0, y), pos2(bar_x - 1.0, y + 4.0)], style::DANGER_FG, Stroke::NONE);
        for (ri, pr) in rows.iter().enumerate().skip(r0) {
            let (y0, y1) = (origin.y + pr.min_y(), origin.y + pr.max_y());
            if y0 > view.bottom() {
                break;
            }
            let first = ri == 0 || rows[ri - 1].ends_with_newline;
            let x0 = origin.x + pr.pos.x;
            if line == cur_line {
                shapes.push(Shape::rect_filled(Rect::from_x_y_ranges(view.x_range(), y0..=y1), 0.0, style::BG_HOVER));
            }
            // Find highlights on this row.
            let nch = pr.row.char_count_excluding_newline().0;
            while mi < matches.len() && matches[mi].chars.end <= ch {
                mi += 1;
            }
            let mut j = mi;
            while j < matches.len() && matches[j].chars.start < ch + nch {
                let m = &matches[j].chars;
                let xa = x0 + pr.row.x_offset(CharIndex(m.start.max(ch) - ch));
                let xb = x0 + pr.row.x_offset(CharIndex(m.end.min(ch + nch) - ch));
                let col = if self.find.cur == Some(j) { style::WARNING.gamma_multiply(0.45) } else { style::warning_soft() };
                shapes.push(Shape::rect_filled(Rect::from_x_y_ranges(xa..=xb, y0..=y1), 2.0, col));
                j += 1;
            }
            // Indent guides.
            if first {
                indent_cols = self.guide_cols(line);
            }
            let mut c = 0;
            while c < indent_cols {
                let x = (x0 + c as f32 * cw).round() + 0.5;
                shapes.push(Shape::line_segment([pos2(x, y0), pos2(x, y1)], guide));
                c += unit;
            }
            // Gutter.
            if first {
                let col = if line == cur_line { style::TEXT_PRIMARY } else { style::TEXT_DISABLED };
                gp.text(pos2(gutter.right() - 12.0, (y0 + y1) / 2.0), Align2::RIGHT_CENTER, (line + 1).to_string(), font.clone(), col);
                if self.marks.deleted.binary_search(&line).is_ok() {
                    gp.add(wedge(y0));
                }
            }
            let mark = match self.marks.lines.get(line) {
                Some(Mark::Added) => Some(style::SUCCESS),
                Some(Mark::Modified) => Some(style::ACCENT_FG),
                _ => None,
            };
            if let Some(c) = mark {
                gp.rect_filled(Rect::from_x_y_ranges(bar_x..=bar_x + 3.0, y0..=y1), 0.0, c);
            }
            if ri + 1 == rows.len() && self.marks.deleted.last() == Some(&n_lines) {
                gp.add(wedge(y1));
            }
            ch += pr.char_count_including_newline().0;
            if pr.ends_with_newline {
                line += 1;
            }
        }
        shapes
    }

    /// Columns of indentation the guides of `line` cover; a blank line follows
    /// the shallower of its nearest non-blank neighbours.
    fn guide_cols(&self, line: usize) -> usize {
        let t = self.lines.line_text(&self.text, line);
        if !t.trim().is_empty() {
            return lead_cols(t);
        }
        let near = |it: &mut dyn Iterator<Item = usize>| it.take(GUIDE_SCAN).map(|l| self.lines.line_text(&self.text, l)).find(|t| !t.trim().is_empty()).map_or(0, lead_cols);
        let prev = near(&mut (0..line).rev());
        let next = near(&mut (line + 1..self.lines.count()));
        prev.min(next).max(lead_cols(t))
    }

    fn review_area(&mut self, ui: &mut Ui, rect: Rect) {
        let key = (self.ver, self.base_ver);
        if self.review_cache.as_ref().is_none_or(|r| r.key != key) {
            let (rows, added, removed) = diff_rows(&self.base, &self.text);
            let base = Lines::new(&self.base);
            let mut rv = Review { key, rows, base, added, removed, max_chars: 0 };
            let max_chars = rv.rows.iter().map(|r| self.row_text(&rv, r).chars().count()).max().unwrap_or(0);
            rv.max_chars = max_chars;
            self.review_cache = Some(rv);
        }
        let Some(rv) = self.review_cache.as_ref() else { return };
        let font = style::mono(FONT_SIZE);
        let (cw, fh) = ui.ctx().fonts_mut(|f| (f.glyph_width(&font, ' '), f.row_height(&font)));
        ui.painter().rect_filled(rect, 0.0, style::bg_input());

        // Header.
        let hr = Rect::from_min_max(rect.min, pos2(rect.right(), (rect.top() + BAR_H).min(rect.bottom())));
        ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, style::stroke_subtle());
        let mut back = false;
        let mut hdr = ui.new_child(UiBuilder::new().id_salt(("editor_review_hdr", self.uid)).max_rect(hr.shrink2(vec2(style::SP_12, 0.0))).layout(Layout::left_to_right(Align::Center)));
        hdr.spacing_mut().item_spacing.x = style::SP_8;
        hdr.label(RichText::new("Changes since the last save").size(style::TS_SMALL).color(style::TEXT_SECONDARY));
        hdr.label(RichText::new(format!("+{}", rv.added)).font(style::mono(style::TS_SMALL)).color(style::SUCCESS));
        hdr.label(RichText::new(format!("−{}", rv.removed)).font(style::mono(style::TS_SMALL)).color(style::DANGER_FG));
        hdr.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if style::btn(Kind::Ghost, "Back to editing").icon(Icon::Edit).small().ui(ui).clicked() {
                back = true;
            }
        });

        let body = Rect::from_min_max(pos2(rect.left(), hr.bottom()), rect.max);
        if rv.rows.is_empty() {
            ui.painter().text(body.center(), Align2::CENTER_CENTER, "No changes since the last save", style::ui_font(style::TS_BODY), style::TEXT_TERTIARY);
        } else {
            let digits = rv.base.count().max(self.lines.count()).to_string().len();
            let num_w = digits as f32 * cw + 16.0;
            let text_x = num_w * 2.0 + cw + 16.0;
            let row_h = (fh + 3.0).round();
            let width = (text_x + rv.max_chars as f32 * cw + 24.0).max(body.width());
            let mut child = ui.new_child(UiBuilder::new().id_salt(("editor_review", self.uid)).max_rect(body).layout(Layout::top_down(Align::Min)));
            child.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::both().id_salt(("editor_review_scroll", self.uid)).auto_shrink([false, false]).show_rows(&mut child, row_h, rv.rows.len(), |ui, range| {
                for row in &rv.rows[range] {
                    let (r, _) = ui.allocate_exact_size(vec2(width, row_h), Sense::hover());
                    let p = ui.painter();
                    let cy = r.center().y;
                    let num = |p: &Painter, x: f32, n: Option<usize>| {
                        if let Some(n) = n {
                            p.text(pos2(x, cy), Align2::RIGHT_CENTER, (n + 1).to_string(), font.clone(), style::TEXT_DISABLED);
                        }
                    };
                    let (bg, fg, sign, old, new) = match *row {
                        DiffRow::Hunk { .. } => (style::bg_surface(), style::TEXT_TERTIARY, "", None, None),
                        DiffRow::Same { old, new } => (Color32::TRANSPARENT, style::TEXT_SECONDARY, " ", Some(old), Some(new)),
                        DiffRow::Del { old } => (style::danger_soft_bg(), style::DANGER_FG, "-", Some(old), None),
                        DiffRow::Add { new } => (style::success_soft(), style::SUCCESS, "+", None, Some(new)),
                    };
                    p.rect_filled(r, 0.0, bg);
                    num(p, r.left() + num_w - 8.0, old);
                    num(p, r.left() + num_w * 2.0 - 8.0, new);
                    p.text(pos2(r.left() + num_w * 2.0 + 4.0, cy), Align2::LEFT_CENTER, sign, font.clone(), fg);
                    p.text(pos2(r.left() + text_x, cy), Align2::LEFT_CENTER, self.row_text(rv, row), font.clone(), fg);
                }
            });
        }
        if back {
            self.review = false;
        }
    }

    /// The text shown on a review row.
    fn row_text<'a>(&'a self, rv: &'a Review, row: &DiffRow) -> std::borrow::Cow<'a, str> {
        match *row {
            DiffRow::Hunk { old, old_len, new, new_len } => format!("@@ -{},{old_len} +{},{new_len} @@", old + 1, new + 1).into(),
            DiffRow::Del { old } => rv.base.line_text(&self.base, old).into(),
            DiffRow::Same { new, .. } | DiffRow::Add { new } => self.lines.line_text(&self.text, new).into(),
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = style::SP_12;
        let meta = |ui: &mut Ui, t: String| {
            ui.add(egui::Label::new(RichText::new(t).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).selectable(false));
        };
        let (a, c) = self.cursor;
        let (l, col) = self.lines.line_col(&self.text, c);
        meta(ui, format!("Ln {}, Col {}", l + 1, col + 1));
        if a != c {
            meta(ui, format!("({} selected)", a.abs_diff(c)));
        }
        let n = self.lines.count();
        meta(ui, format!("{n} line{}", if n == 1 { "" } else { "s" }));
        if let Some(e) = &self.error {
            style::icon(ui, Icon::Warning, 12.0, style::DANGER_FG);
            ui.add(egui::Label::new(RichText::new(e).size(style::TS_SMALL).color(style::DANGER_FG)).truncate()).on_hover_text(e);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = style::SP_4;
            meta(ui, if self.bom { "UTF-8 with BOM".into() } else { "UTF-8".into() });
            let mut eol = None;
            style::select((self.uid, "editor_eol"), self.eol.label()).quiet().tip("Line endings used when saving").show(ui, |ui| {
                for e in [Eol::Lf, Eol::Crlf] {
                    if style::select_option(ui, self.eol == e, e.label()).clicked() {
                        eol = Some(e);
                    }
                }
            });
            if let Some(e) = eol {
                self.eol = e;
                self.update_dirty();
            }
            let mut indent = None;
            style::select((self.uid, "editor_indent"), self.indent.label()).quiet().tip("What Tab inserts").show(ui, |ui| {
                for i in [Indent::Spaces(2), Indent::Spaces(4), Indent::Spaces(8), Indent::Tabs] {
                    let name = match i {
                        Indent::Tabs => "Tabs".to_string(),
                        Indent::Spaces(n) => format!("Spaces: {n}"),
                    };
                    if style::select_option(ui, self.indent == i, &name).clicked() {
                        indent = Some(i);
                    }
                }
            });
            if let Some(i) = indent {
                self.indent = i;
            }
            if self.dirty {
                let f = style::mono(style::TS_SMALL);
                ui.add_space(style::SP_8);
                ui.label(RichText::new(format!("−{}", self.marks.removed)).font(f.clone()).color(style::DANGER_FG));
                ui.label(RichText::new(format!("+{}", self.marks.added)).font(f).color(style::SUCCESS));
            }
        });
    }
}

/// A small ghost toolbar button that shows an accent background while `on`.
fn toggle_btn(ui: &mut Ui, on: bool, icon: Icon, label: &str, tip: &str, enabled: bool) -> bool {
    let bg = ui.painter().add(Shape::Noop);
    let r = style::btn(Kind::Ghost, label).icon(icon).small().tip(tip).enabled(enabled).ui(ui);
    if on {
        ui.painter().set(bg, Shape::rect_filled(r.rect, style::R_SM, style::accent_soft_bg()));
    }
    r.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies `e` to `text`, returning the new text with `|` at the caret (and `[` at a different anchor).
    fn run(text: &str, e: Edit) -> String {
        let mut t = text.to_string();
        e.apply(&mut t);
        if e.anchor != e.caret {
            let (a, c) = (e.anchor, e.caret);
            let (lo, hi) = (a.min(c), a.max(c));
            let (lm, hm) = if a < c { ("[", "|") } else { ("|", "[") };
            t.insert_str(hi, hm);
            t.insert_str(lo, lm);
        } else {
            t.insert(e.caret, '|');
        }
        t
    }

    #[test]
    fn detects_indentation() {
        assert_eq!(detect_indent("fn a() {\n\tx;\n\tif y {\n\t\tz;\n\t}\n}"), Indent::Tabs);
        assert_eq!(detect_indent("a:\n  b:\n    c: 1\n  d: 2\n"), Indent::Spaces(2));
        assert_eq!(detect_indent("def f():\n    if x:\n        y()\n    return 1\n"), Indent::Spaces(4));
        assert_eq!(detect_indent(""), Indent::Spaces(4));
        assert_eq!(detect_indent("no\nindent\n\n"), Indent::Spaces(4));
        // Mostly spaces with one tabbed line: spaces win.
        assert_eq!(detect_indent("a\n    b\n    c\n\td\n"), Indent::Spaces(4));
        // Doc-comment " * " lines (a delta of 1) don't vote.
        assert_eq!(detect_indent("/**\n * x\n */\nfn a() {\n  b\n}\n"), Indent::Spaces(2));
    }

    #[test]
    fn tab_inserts_to_next_stop() {
        assert_eq!(run("ab", tab_edit("ab", 1, 1, Indent::Spaces(4))), "a   |b");
        assert_eq!(run("ab", tab_edit("ab", 2, 2, Indent::Spaces(2))), "ab  |");
        assert_eq!(run("ab", tab_edit("ab", 0, 2, Indent::Tabs)), "\t|");
    }

    #[test]
    fn indents_and_outdents_lines() {
        let text = "a\n\n  b\nc";
        // Selection from inside line 0 to the end; the blank line stays empty.
        assert_eq!(run(text, tab_edit(text, 1, 8, Indent::Spaces(4))), "[    a\n\n      b\n    c|");
        assert_eq!(run(text, tab_edit(text, 0, 8, Indent::Tabs)), "[\ta\n\n\t  b\n\tc|");
        // A selection ending at the start of a line leaves that line alone.
        assert_eq!(run(text, tab_edit(text, 0, 2, Indent::Tabs)), "[\ta|\n\n  b\nc");
        // Outdent removes a tab, or up to one width of spaces (lines shorter than that lose what they have).
        let mixed = "\t\tx\n      y\n  z\n\nw";
        assert_eq!(run(mixed, outdent_edit(mixed, 0, mixed.len(), Indent::Spaces(4)).unwrap()), "[\tx\n  y\nz\n\nw|");
        assert_eq!(outdent_edit("a\nb", 0, 3, Indent::Tabs), None);
    }

    #[test]
    fn shift_tab_outdents_current_line() {
        let text = "x\n      foo";
        assert_eq!(run(text, outdent_edit(text, 10, 10, Indent::Spaces(4)).unwrap()), "x\n  fo|o");
        // A cursor inside the removed indentation lands at the line start.
        assert_eq!(run(text, outdent_edit(text, 3, 3, Indent::Spaces(4)).unwrap()), "x\n|  foo");
        assert_eq!(outdent_edit(text, 0, 0, Indent::Spaces(4)), None);
    }

    #[test]
    fn enter_keeps_and_adds_indent() {
        let t = "    let a = 1;";
        assert_eq!(run(t, newline_edit(t, t.len(), t.len(), Indent::Spaces(4))), "    let a = 1;\n    |");
        let t = "  fn f() {";
        assert_eq!(run(t, newline_edit(t, t.len(), t.len(), Indent::Spaces(2))), "  fn f() {\n    |");
        let t = "\tif x:";
        assert_eq!(run(t, newline_edit(t, t.len(), t.len(), Indent::Tabs)), "\tif x:\n\t\t|");
        // Between brackets the closer goes to its own line.
        let t = "  f({})";
        assert_eq!(run(t, newline_edit(t, 5, 5, Indent::Spaces(2))), "  f({\n    |\n  })");
        // Inside the leading whitespace only the part before the cursor is kept.
        let t = "    x";
        assert_eq!(run(t, newline_edit(t, 2, 2, Indent::Spaces(4))), "  \n  |  x");
    }

    #[test]
    fn backspace_to_previous_stop() {
        let t = "a\n      b";
        assert_eq!(run(t, backspace_edit(t, 8, Indent::Spaces(4)).unwrap()), "a\n    |b");
        assert_eq!(run(t, backspace_edit(t, 6, Indent::Spaces(4)).unwrap()), "a\n|  b");
        assert_eq!(run(t, backspace_edit(t, 8, Indent::Spaces(2)).unwrap()), "a\n    |b");
        assert_eq!(backspace_edit(t, 9, Indent::Spaces(4)), None);
        assert_eq!(backspace_edit(t, 2, Indent::Spaces(4)), None);
        assert_eq!(backspace_edit("\t\tx", 2, Indent::Tabs), None);
    }

    #[test]
    fn round_trips_bytes() {
        let cases: [&[u8]; 8] = [b"", b"\n", b"a\nb", b"a\nb\n", b"a\r\nb\r\n", b"a\r\n\r\n", b"\xEF\xBB\xBFx\r\ny", "h\u{e9}llo\n".as_bytes()];
        for bytes in cases {
            let d = decode(bytes).unwrap();
            assert_eq!(encode(&d.text, d.eol, d.final_newline, d.bom), bytes, "{bytes:?}");
        }
        let d = decode(b"\xEF\xBB\xBFa\r\nb\r\n").unwrap();
        assert_eq!(d, Decoded { text: "a\nb".into(), eol: Eol::Crlf, final_newline: true, bom: true });
        // Untouched editors save the same bytes.
        let mut ed = Editor::new("x/y.txt".into(), true, b"a\r\nb\r\n").unwrap();
        assert!(!ed.dirty());
        assert_eq!(ed.request_save(), None);
        ed.set_text("a\nc");
        assert_eq!(ed.request_save().unwrap(), b"a\r\nc\r\n");
        assert_eq!(ed.request_save(), None);
        ed.saved();
        assert!(!ed.dirty());
        assert_eq!(ed.name(), "y.txt");
    }

    #[test]
    fn rejects_binary_and_bad_utf8() {
        assert!(decode(b"ab\0cd").unwrap_err().contains("looks like a binary file"));
        assert!(decode(b"ok \xFF\xFE").is_err());
        let mut late = vec![b'a'; SNIFF_BYTES + 10];
        late[SNIFF_BYTES + 5] = 0;
        assert!(decode(&late).is_ok());
    }

    #[test]
    fn line_and_column() {
        let t = "ab\n\tx\n  \tyz\nh\u{e9}y";
        let l = Lines::new(t);
        assert_eq!(l.count(), 4);
        assert_eq!(l.line_col(t, 0), (0, 0));
        assert_eq!(l.line_col(t, 2), (0, 2));
        assert_eq!(l.line_col(t, 4), (1, 4)); // after the tab
        assert_eq!(l.line_col(t, 9), (2, 4)); // "  \t" reaches the stop at 4
        assert_eq!(l.line_col(t, 10), (2, 5));
        assert_eq!(l.line_col(t, 14), (3, 2)); // chars, not bytes
        assert_eq!(l.line_col(t, 99), (3, 3));
        assert_eq!(l.byte_of_char(t, 15), 16);
        assert_eq!(l.char_of_byte(t, 16), 15);
    }

    #[test]
    fn change_markers() {
        use Mark::{Added as A, Modified as M, None as N};
        // Pure add in the middle.
        let m = change_marks("a\nb", "a\nx\nb");
        assert_eq!((m.lines.as_slice(), m.deleted.as_slice(), m.added, m.removed), (&[N, A, N][..], &[][..], 1, 0));
        // Pure delete at the start, in the middle and at the end.
        assert_eq!(change_marks("a\nb\nc", "b\nc").deleted, [0]);
        assert_eq!(change_marks("a\nb\nc", "a\nc").deleted, [1]);
        let m = change_marks("a\nb\nc", "a\nb");
        assert_eq!((m.lines.as_slice(), m.deleted.as_slice(), m.removed), (&[N, N][..], &[2][..], 1));
        // Modify: a changed line, and a change that also adds a line.
        assert_eq!(change_marks("a\nb\nc", "a\nB\nc").lines, [N, M, N]);
        assert_eq!(change_marks("a\nb\nc", "a\nB\nB2\nc").lines, [N, M, A, N]);
        assert_eq!(change_marks("same", "same"), Marks { lines: vec![N], ..Default::default() });
    }

    #[test]
    fn review_hunks() {
        let base: String = (1..=20).map(|i| format!("{i}\n")).collect();
        let cur = base.replace("10\n", "ten\n");
        let (rows, added, removed) = diff_rows(&base, &cur);
        assert_eq!((added, removed), (1, 1));
        assert_eq!(rows[0], DiffRow::Hunk { old: 6, old_len: 7, new: 6, new_len: 7 });
        assert_eq!(rows.len(), 1 + 8);
        assert_eq!(rows[4], DiffRow::Del { old: 9 });
        assert_eq!(rows[5], DiffRow::Add { new: 9 });
    }

    #[test]
    fn finds_matches() {
        assert_eq!(find_all("aXa xa", "xa", false, 10), [1..3, 4..6]);
        assert_eq!(find_all("aXa xa", "xa", true, 10), vec![4..6]);
        assert_eq!(find_all("aaaa", "aa", true, 10), [0..2, 2..4]);
        assert_eq!(find_all("Éé e", "é", false, 10), [0..2, 2..4]);
        assert_eq!(find_all("abc", "", false, 10), Vec::<Range<usize>>::new());
        assert_eq!(find_all("aaaa", "a", false, 3).len(), 3);
    }
}
