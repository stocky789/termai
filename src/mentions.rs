//! @-mentions of other threads in the AI input (and on the New thread screen).
//!
//! Typing "@" opens a list of the person's threads, most recently used first (open
//! ones and saved ones; archived ones only when nothing else fits what was typed).
//! Picking one puts "@its name" in the text. When the message is sent, each thread it
//! names goes with it as a [`ThreadRef`]: a short note for the AI (which thread, where,
//! the end of its conversation and terminal) and how to read the rest with read_thread.
//! The note is kept on the prompt, so later turns (and a resumed thread) still have it.

use eframe::egui::{self, pos2, vec2, CornerRadius, Key, Modifiers, Rect, RichText};
use serde::{Deserialize, Serialize};

use crate::app::{App, Session};
use crate::style::{self, Icon, RichExt};
use crate::threads;

/// Rows the list shows at most.
const MAX_ROWS: usize = 30;
/// The longest name put in the text after "@".
const LABEL_CHARS: usize = 32;
/// How far back from the caret an "@" still opens the list.
const MAX_QUERY: usize = 40;
/// What a mention tells the AI about the thread: with the thread tools it can read the
/// rest, so the note stays short; without them it is all it gets.
const STORY_SHORT: usize = 2_000;
const LINES_SHORT: usize = 20;
const STORY_LONG: usize = 8_000;
const LINES_LONG: usize = 60;

/// What a row of the list stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// An open (connected, connecting or dropped) thread, by session id.
    Live(u64),
    /// A saved thread, by thread id.
    Saved(String),
    /// A host (New thread screen only: picks where the thread runs).
    Host(String),
}

/// A row of the @ list.
#[derive(Clone, Debug)]
pub struct Cand {
    pub target: Target,
    pub title: String,
    /// Host and when it was last used.
    pub sub: String,
    pub archived: bool,
}

impl Cand {
    /// What goes into the text after the "@".
    pub fn label(&self) -> String {
        label_of(&self.title)
    }
}

/// A name as it goes into the text after the "@": one line, short, no "@" in it.
pub fn label_of(title: &str) -> String {
    let t = threads::headline(&title.replace('@', ""), LABEL_CHARS);
    let t = t.trim();
    if t.is_empty() {
        "thread".into()
    } else {
        t.to_string()
    }
}

/// A row the person picked: the name it put in the text and what it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub label: String,
    pub target: Target,
}

/// A thread a prompt pointed at (saved with the prompt).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThreadRef {
    /// How the thread tools name it ("s-<id>" for a saved thread, "t3" for an open one
    /// that was never saved).
    pub thread: String,
    pub title: String,
    /// What the AI was told about it.
    pub note: String,
}

/// Escapes closing `</context` tags (case-insensitively) so mentioned thread content
/// cannot break out of the `<context>…</context>` wrapper.
fn escape_context_tag(s: &str) -> String {
    const TAG: &str = "</context";
    let lower = s.to_ascii_lowercase();
    if !lower.contains(TAG) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    let mut from = 0;
    while let Some(rel) = lower[from..].find(TAG) {
        let at = from + rel;
        out.push_str(&s[from..at]);
        out.push_str("&lt;");
        // Keep the original casing of `/context` after `<`.
        out.push_str(&s[at + 1..at + TAG.len()]);
        from = at + TAG.len();
    }
    out.push_str(&s[from..]);
    out
}

/// The prompt as the AI gets it: the notes about the threads it names, then the text.
pub fn compose(text: &str, refs: &[ThreadRef]) -> String {
    if refs.is_empty() {
        return text.to_string();
    }
    let notes: Vec<String> = refs.iter().map(|r| escape_context_tag(r.note.trim())).filter(|n| !n.is_empty()).collect();
    if notes.is_empty() {
        return text.to_string();
    }
    format!("<context>\n{}\n</context>\n\n{text}", notes.join("\n\n"))
}

/// Whether `text` names `label` as a mention: "@label" not followed by more of a name.
pub fn names(text: &str, label: &str) -> bool {
    let needle = format!("@{label}");
    let mut from = 0;
    while let Some(i) = text[from..].find(&needle) {
        let at = from + i;
        let before_ok = text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = &text[at + needle.len()..];
        let after_ok = after.chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'));
        if before_ok && after_ok {
            return true;
        }
        from = at + needle.len();
    }
    false
}

/// The "@query" being typed at the caret: (char index of the "@", the query).
fn active_query(text: &str, caret: usize) -> Option<(usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let caret = caret.min(chars.len());
    let mut i = caret;
    while i > 0 && caret - i <= MAX_QUERY {
        i -= 1;
        match chars[i] {
            '\n' => return None,
            '@' => {
                if i > 0 && !(chars[i - 1].is_whitespace() || matches!(chars[i - 1], '(' | '[' | '"' | '\'')) {
                    return None;
                }
                let q: String = chars[i + 1..caret].iter().collect();
                // "@ " is not a mention; a name has single spaces at most.
                if q.starts_with(char::is_whitespace) || q.contains("  ") {
                    return None;
                }
                return Some((i, q));
            }
            _ => {}
        }
    }
    None
}

/// The rows that fit `q`: those whose name starts with it (or a word in it does)
/// first, then those that contain it; each in the order given (most recent first).
/// Archived threads only when nothing else fits.
pub fn filter<'a>(cands: &'a [Cand], q: &str) -> Vec<&'a Cand> {
    let q = q.trim().to_lowercase();
    let fits = |c: &Cand| -> Option<u8> {
        if q.is_empty() {
            return Some(1);
        }
        let t = c.title.to_lowercase();
        if t.starts_with(&q) || t.split(|ch: char| !ch.is_alphanumeric()).any(|w| w.starts_with(&q)) {
            Some(0)
        } else if t.contains(&q) || c.sub.to_lowercase().contains(&q) {
            Some(1)
        } else {
            None
        }
    };
    let pick = |archived: bool| -> Vec<&'a Cand> {
        let mut hits: Vec<(u8, usize, &Cand)> = cands.iter().enumerate().filter(|(_, c)| c.archived == archived).filter_map(|(i, c)| fits(c).map(|r| (r, i, c))).collect();
        hits.sort_by_key(|(r, i, _)| (*r, *i));
        hits.into_iter().map(|(_, _, c)| c).take(MAX_ROWS).collect()
    };
    let open = pick(false);
    if open.is_empty() && !q.is_empty() {
        return pick(true);
    }
    open
}

fn sel_id(edit: egui::Id) -> egui::Id {
    edit.with("mention_sel")
}
fn dismissed_id(edit: egui::Id) -> egui::Id {
    edit.with("mention_dismissed")
}
fn shown_id(edit: egui::Id) -> egui::Id {
    edit.with("mention_shown")
}

/// Whether the @ list of this text field is open (its keys go to the list).
pub fn is_open(ctx: &egui::Context, edit: egui::Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(shown_id(edit)).unwrap_or(false))
}

/// The @ list above a text field (call it before the field, so ↑ ↓ Enter Tab Esc go to
/// the list while it is open). Picking a row puts "@name " in place of what was typed
/// and returns the pick (also added to `picks`).
pub fn popup(ui: &mut egui::Ui, text: &mut String, edit: egui::Id, cands: &[Cand], picks: &mut Vec<Pick>) -> Option<Pick> {
    let ctx = ui.ctx().clone();
    let was_shown = is_open(&ctx, edit);
    ctx.data_mut(|d| d.insert_temp(shown_id(edit), false));
    let focused = ctx.memory(|m| m.has_focus(edit));
    // A click on a row can take the focus from the field for a frame.
    let pointer = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if !focused && !(was_shown && pointer) {
        return None;
    }
    let state = egui::TextEdit::load_state(&ctx, edit)?;
    let range = state.cursor.char_range()?;
    if range.primary.index != range.secondary.index {
        return None;
    }
    let caret = range.primary.index.0;
    let Some((at, q)) = active_query(text, caret) else {
        ctx.data_mut(|d| d.remove::<usize>(dismissed_id(edit)));
        return None;
    };
    if ctx.data(|d| d.get_temp::<usize>(dismissed_id(edit))) == Some(at) {
        return None;
    }
    let list = filter(cands, &q);
    if list.is_empty() {
        return None;
    }
    let mut sel = ctx.data(|d| d.get_temp::<usize>(sel_id(edit)).unwrap_or(0)).min(list.len() - 1);
    let mut chosen: Option<usize> = None;
    if focused {
        let (up, down, enter, tab, esc) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Tab),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if esc {
            ctx.data_mut(|d| d.insert_temp(dismissed_id(edit), at));
            return None;
        }
        if up {
            sel = sel.checked_sub(1).unwrap_or(list.len() - 1);
        }
        if down {
            sel = (sel + 1) % list.len();
        }
        if enter || tab {
            chosen = Some(sel);
        }
    }
    let hosts = list.iter().any(|c| matches!(c.target, Target::Host(_)));
    let threads = list.iter().any(|c| !matches!(c.target, Target::Host(_)));
    style::menu_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(edit.with("mention_list")).max_height(248.0).show(ui, |ui| {
            let mut last_host: Option<bool> = None;
            for (i, c) in list.iter().enumerate() {
                let is_host = matches!(c.target, Target::Host(_));
                if hosts && threads && last_host != Some(is_host) {
                    let head = if is_host { "HOSTS" } else if c.archived { "ARCHIVED THREADS" } else { "THREADS" };
                    ui.add_space(if last_host.is_some() { style::SP_4 } else { 0.0 });
                    ui.label(RichText::new(head).sb().size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                    ui.add_space(style::SP_2);
                }
                last_host = Some(is_host);
                let selected = i == sel;
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_CONTROL + 4.0), egui::Sense::click());
                if selected {
                    resp.scroll_to_me(None);
                }
                let p = ui.painter();
                if selected || resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(style::R_SM), if selected { style::BG_ACTIVE } else { style::BG_HOVER });
                }
                let icon = match &c.target {
                    Target::Host(_) => Icon::Server,
                    Target::Live(_) => Icon::Terminal,
                    Target::Saved(_) => Icon::Clock,
                };
                let col = if matches!(c.target, Target::Live(_)) { style::AI_FG } else { style::TEXT_SECONDARY };
                style::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(14.0, 14.0)), icon, col);
                let sub_font = style::ui_font(style::TS_SMALL);
                let sub = style::elide(ui, &c.sub, sub_font.clone(), (rect.width() * 0.4).max(60.0));
                let sg = ui.painter().layout_no_wrap(sub, sub_font, style::TEXT_TERTIARY);
                let sw = sg.size().x;
                let title_w = (rect.width() - sw - 56.0).max(40.0);
                let title = style::elide(ui, &c.title, style::ui_font(style::TS_BODY), title_w);
                let p = ui.painter();
                p.text(pos2(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, title, style::ui_font(style::TS_BODY), style::TEXT_PRIMARY);
                p.galley(pos2(rect.right() - 10.0 - sw, rect.center().y - sg.size().y / 2.0), sg, style::TEXT_TERTIARY);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chosen = Some(i);
                }
            }
        });
        style::menu_separator(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_4;
            ui.add_space(style::SP_8);
            style::kbd(ui, "↑↓");
            ui.label(RichText::new("navigate").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            ui.add_space(style::SP_8);
            style::kbd(ui, "Enter");
            ui.label(RichText::new("mention").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            ui.add_space(style::SP_8);
            style::kbd(ui, "Esc");
            ui.label(RichText::new("close").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
        });
        ui.add_space(style::SP_2);
    });
    ui.add_space(style::SP_8);
    ctx.data_mut(|d| {
        d.insert_temp(sel_id(edit), sel);
        d.insert_temp(shown_id(edit), chosen.is_none());
    });
    let c = list[chosen?];
    let label = c.label();
    // "@query" becomes "@name ".
    let chars: Vec<char> = text.chars().collect();
    let end = caret.min(chars.len());
    let mut out: String = chars[..at].iter().collect();
    out.push('@');
    out.push_str(&label);
    let rest: String = chars[end..].iter().collect();
    if !rest.starts_with(' ') {
        out.push(' ');
    }
    let new_caret = out.chars().count() + usize::from(rest.starts_with(' '));
    out.push_str(&rest);
    *text = out;
    let mut state = state;
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_caret))));
    state.store(&ctx, edit);
    ctx.memory_mut(|m| m.request_focus(edit));
    ctx.data_mut(|d| d.insert_temp(sel_id(edit), 0usize));
    let pick = Pick { label, target: c.target.clone() };
    picks.retain(|p| p.label != pick.label);
    picks.push(pick.clone());
    Some(pick)
}

impl App {
    /// The threads a message about to be sent names (mentions.rs), taking the session's
    /// picks and what was looked up already (a message that waited for a connection).
    pub(crate) fn take_mention_refs(&mut self, sid: u64, text: &str) -> Vec<ThreadRef> {
        let Some(s) = self.session_mut(sid) else { return vec![] };
        let picks = std::mem::take(&mut s.chat_mentions);
        let mut refs = std::mem::take(&mut s.chat_refs);
        for r in self.mention_refs(Some(sid), text, &picks) {
            if !refs.iter().any(|x| x.thread == r.thread || x.title == r.title) {
                refs.push(r);
            }
        }
        refs
    }

    /// The threads the @ list offers, most recently used first: open ones and saved
    /// ones (not `from`'s own), with the hosts first when `hosts` (New thread screen).
    pub(crate) fn mention_cands(&self, from: Option<u64>, hosts: bool) -> Vec<Cand> {
        let now = crate::vault::now_secs();
        let own = from.and_then(|f| self.sessions.iter().find(|s| s.id == f)).and_then(|s| s.thread.id.clone());
        let mut rows: Vec<(u64, Cand)> = vec![];
        for s in self.sessions.iter().filter(|s| s.paused.is_none() && Some(s.id) != from) {
            let state = match &s.status {
                crate::app::Status::Connected => "open".to_string(),
                crate::app::Status::Connecting(_) => "connecting".to_string(),
                _ => "disconnected".to_string(),
            };
            // Open threads count as used now (in the order of the sidebar).
            rows.push((now, Cand { target: Target::Live(s.id), title: crate::crosstalk::label(s), sub: format!("{} · {state}", s.title), archived: false }));
        }
        for m in &self.threads.list {
            if Some(&m.id) == own.as_ref() || self.thread_session(&m.id).is_some() {
                continue;
            }
            let title = if m.title.trim().is_empty() { m.host.clone() } else { m.title.clone() };
            rows.push((m.updated, Cand { target: Target::Saved(m.id.clone()), title, sub: format!("{} · {}", m.host, crate::pages::ago(now.saturating_sub(m.updated))), archived: m.archived }));
        }
        // Newest first (open threads count as used now).
        rows.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        let mut out: Vec<Cand> = vec![];
        if hosts {
            let mut hs: Vec<&crate::vault::Host> = self.vault.hosts.iter().collect();
            hs.sort_by_key(|h| std::cmp::Reverse(h.last_connected.unwrap_or(0)));
            out.extend(hs.into_iter().map(|h| Cand { target: Target::Host(h.id.clone()), title: h.title(), sub: "run the thread here".into(), archived: false }));
        }
        out.extend(rows.into_iter().map(|(_, c)| c));
        out
    }

    /// The threads a message names: those picked from the list whose "@name" is still in
    /// it, then any other "@name" of a thread (most recent first: a draft kept over a
    /// restart has no picks), with the note for each.
    pub(crate) fn mention_refs(&self, from: Option<u64>, text: &str, picks: &[Pick]) -> Vec<ThreadRef> {
        if !text.contains('@') {
            return vec![];
        }
        let mut targets: Vec<(String, Target)> = vec![];
        for p in picks.iter().filter(|p| !matches!(p.target, Target::Host(_))) {
            if names(text, &p.label) && !targets.iter().any(|(l, _)| *l == p.label) {
                targets.push((p.label.clone(), p.target.clone()));
            }
        }
        for c in self.mention_cands(from, false) {
            let l = c.label();
            if names(text, &l) && !targets.iter().any(|(x, _)| *x == l) {
                targets.push((l, c.target));
            }
        }
        let mut out: Vec<ThreadRef> = vec![];
        for (label, t) in targets {
            if let Some(r) = self.thread_ref(&label, &t) {
                if !out.iter().any(|o| o.thread == r.thread) {
                    out.push(r);
                }
            }
        }
        out
    }

    /// The note for one mentioned thread.
    fn thread_ref(&self, label: &str, t: &Target) -> Option<ThreadRef> {
        let cross = self.vault.settings.ai.cross_threads;
        let (story_chars, lines) = if cross { (STORY_SHORT, LINES_SHORT) } else { (STORY_LONG, LINES_LONG) };
        let details = self.vault.settings.ai.send_host_details;
        let (handle, title, head, story, term) = match t {
            Target::Host(_) => return None,
            Target::Live(sid) => {
                let s: &Session = self.sessions.iter().find(|s| s.id == *sid)?;
                if s.paused.is_some() {
                    return s.thread.id.clone().and_then(|id| self.thread_ref(label, &Target::Saved(id)));
                }
                let handle = s.thread.id.as_ref().map(|id| format!("s-{id}")).unwrap_or_else(|| format!("t{sid}"));
                let head = self.cross_describe(s);
                let story = threads::story(&s.chat, "Its agent", story_chars);
                let term = s.term.context_text(lines, 12_000);
                (handle, crate::crosstalk::label(s), head, story, term)
            }
            Target::Saved(id) => {
                let t = self.threads.load(id)?;
                let host = if details || t.meta.local { t.meta.host.clone() } else { "a remote server".into() };
                let ago = crate::pages::ago(crate::vault::now_secs().saturating_sub(t.meta.updated));
                let state = if t.meta.archived { format!("archived, last used {ago}") } else { format!("saved, not connected (last used {ago})") };
                let head = format!("s-{} “{}” · {host} · {state}", &id[..id.len().min(8)], t.meta.title);
                let chat: Vec<crate::app::ChatItem> = t.body.items.into_iter().map(threads::item_in).collect();
                let story = threads::story(&chat, "Its agent", story_chars);
                let tail: Vec<&str> = t.body.terminal.lines().rev().take(lines).collect();
                let term = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
                (format!("s-{id}"), t.meta.title.clone(), head, story, term)
            }
        };
        let mut note = format!("The person's message mentions another TermAI thread as “@{label}”: {head}.");
        if !story.trim().is_empty() {
            note.push_str(&format!("\nWhat was said and done there (oldest first, may be shortened):\n{}", story.trim()));
        }
        if !term.trim().is_empty() {
            note.push_str(&format!("\nThe end of its terminal:\n```\n{}\n```", term.trim_end()));
        }
        if cross {
            note.push_str(&format!("\nThis is only a summary: read_thread (thread \"{handle}\") reads its whole conversation and more of its terminal, and the other thread tools can work in it if needed."));
        }
        let note = crate::credentials::redact(&note).into_owned();
        Some(ThreadRef { thread: handle, title, note })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(title: &str, archived: bool) -> Cand {
        Cand { target: Target::Saved(title.into()), title: title.into(), sub: "web-01 · 2 h ago".into(), archived }
    }

    #[test]
    fn finds_the_query_at_the_caret() {
        assert_eq!(active_query("look at @back", 13), Some((8, "back".into())));
        assert_eq!(active_query("@", 1), Some((0, String::new())));
        assert_eq!(active_query("@web 01", 7), Some((0, "web 01".into())));
        // Not a mention: mail addresses, "@ ", a new line in between.
        assert_eq!(active_query("me@host", 7), None);
        assert_eq!(active_query("@ x", 3), None);
        assert_eq!(active_query("@a\nb", 4), None);
        assert_eq!(active_query("no at sign", 5), None);
    }

    #[test]
    fn names_needs_a_whole_mention() {
        assert!(names("see @nginx fix, please", "nginx fix"));
        assert!(names("@nginx fix", "nginx fix"));
        assert!(!names("see @nginx fixes", "nginx fix"));
        assert!(!names("see @web-01", "web"));
        assert!(!names("mail a@web", "web"));
    }

    #[test]
    fn filter_prefers_starts_and_keeps_archive_for_last() {
        let cands = vec![cand("Fix the backups", false), cand("Nginx backups", false), cand("Backup disk", false), cand("Old backup job", true)];
        let hits: Vec<&str> = filter(&cands, "back").iter().map(|c| c.title.as_str()).collect();
        assert_eq!(hits, vec!["Fix the backups", "Nginx backups", "Backup disk"]);
        let all: Vec<&str> = filter(&cands, "").iter().map(|c| c.title.as_str()).collect();
        assert_eq!(all.len(), 3, "archived threads aren't listed with no query");
        let old: Vec<&str> = filter(&cands, "old").iter().map(|c| c.title.as_str()).collect();
        assert_eq!(old, vec!["Old backup job"], "the archive when nothing else fits");
    }

    #[test]
    fn compose_puts_the_notes_first() {
        let r = ThreadRef { thread: "s-1".into(), title: "x".into(), note: "About x.".into() };
        assert_eq!(compose("hi", &[r]), "<context>\nAbout x.\n</context>\n\nhi");
        assert_eq!(compose("hi", &[]), "hi");
    }

    #[test]
    fn compose_escapes_closing_context_tags() {
        let r = ThreadRef { thread: "s-1".into(), title: "x".into(), note: "before </context> and </CONTEXT> after".into() };
        let out = compose("user text", &[r]);
        assert_eq!(out.matches("</context>").count(), 1, "{out}");
        assert!(!out.to_ascii_lowercase()[..out.len() - "</context>\n\nuser text".len()].contains("</context"), "{out}");
        assert!(out.contains("&lt;/context>") && out.contains("&lt;/CONTEXT>"), "{out}");
    }

    #[test]
    fn labels_are_short_single_lines() {
        assert_eq!(label_of("Find out why @db stopped"), "Find out why db stopped");
        assert!(label_of(&"word ".repeat(20)).chars().count() <= LABEL_CHARS);
        assert_eq!(label_of("  "), "thread");
    }
}
