//! The AI inside the terminal (Warp-style): one scrolling timeline where shell
//! blocks and the AI's cards follow each other in the order they happened — your
//! prompt, the AI's turn (its text and the commands it ran), an approval waiting for
//! you…
//!
//! How it fits together:
//! - Every chat item gets an anchor the first frame it exists (`anchor_items`): after
//!   the newest terminal block that has started (so it follows a running block's
//!   current end, and sits before the next prompt once that block finishes), or after
//!   the row above the prompt when the shell has no blocks. Items with the same
//!   anchor keep their chat order.
//! - Items become elevated cards (`segments`): your prompt; one card per AI turn (its
//!   text, steps and the commands it ran); and whatever waits for an answer.
//! - The commands the AI ran in the shell are drawn inside its card as mini-cards
//!   (`block_card`) once they finished; their rows then take no lines in the terminal
//!   (`Terminal::owned`). While one runs it stays in the terminal, live, so a password
//!   prompt or anything else interactive can be typed into; the card's text before it
//!   and after it are two cards until it finishes, then one again.
//! - A card is a whole number of terminal rows tall: its content is laid out at the
//!   column width, measured, cached per (card, width, content) and turned into rows
//!   (`prepare`); term.rs places those rows among the shell's rows, so scrolling,
//!   the wheel and "Jump to latest" work in rows as before. A visible card is measured
//!   again as it is drawn (`paint`); when its height changes (streamed text, a row
//!   opened) the next frame gets the new size.
//! - The cards are drawn with egui in the rects term.rs reports (`paint`), reusing
//!   ai_panel.rs's rendering (markdown, code blocks, steps, approvals, plans).

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke};

use crate::ai::Role;
use crate::ai_panel::{self as ap, PanelInfo, Shows};
use crate::app::{ItemKind, Session, StepState, TurnInfo};
use crate::style::{self as st, Icon};
use crate::term::{self, Anchor, Block};
use crate::workspace::Act;

/// A card never gets wider than this, so prose stays readable.
pub const COLUMN_MAX: f32 = 900.0;
/// A card's inner padding.
const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 12.0;
/// Space between cards (and between a card and the shell's rows).
const GAP: f32 = 10.0;
const RADIUS: u8 = 12;
/// Card header: avatar size and the space under it.
const AVATAR: f32 = 20.0;
const HEADER_GAP: f32 = 6.0;
/// Items of earlier conversations kept in the timeline.
const ARCHIVE_CAP: usize = 400;
/// Card keys of earlier conversations.
const ARCHIVED: u64 = 1 << 62;
/// Card keys of the secure credential card (cred_ui.rs).
const CREDENTIAL: u64 = 1 << 61;
/// Entrance: slide up and fade in, staggered for cards that appear together.
const ENTER_SECS: f64 = 0.45;
const ENTER_STAGGER: f64 = 0.12;
const ENTER_RISE: f32 = 8.0;

/// Gives every new chat item its place in the timeline, and forgets earlier
/// conversations' items whose rows left the terminal. Runs every frame.
pub fn anchor_items(s: &mut Session) {
    let now = s.term.anchor_now();
    for c in &mut s.chat {
        if c.anchor.is_none() {
            c.anchor = Some(now);
        }
    }
    let t = &s.term;
    s.chat_archive.retain(|c| c.anchor.is_some_and(|a| t.anchor_alive(a)));
}

/// New chat: the conversation moves into the timeline's history (still drawn, no
/// longer sent to the AI); whatever still waited for an answer is closed.
pub fn archive_chat(s: &mut Session) {
    let now = s.term.anchor_now();
    for mut c in std::mem::take(&mut s.chat) {
        if matches!(c.kind, ItemKind::Nudge) {
            continue;
        }
        match &mut c.kind {
            ItemKind::Step(st) if matches!(st.state, StepState::Approval | StepState::Working) => st.state = StepState::Skipped,
            ItemKind::Permission { answered: a @ None, .. } => *a = Some("Not answered".into()),
            _ => {}
        }
        c.anchor = c.anchor.or(Some(now));
        s.chat_archive.push(c);
    }
    if s.chat_archive.len() > ARCHIVE_CAP {
        let n = s.chat_archive.len() - ARCHIVE_CAP;
        s.chat_archive.drain(..n);
    }
}

fn is_prompt(c: &crate::app::ChatItem) -> bool {
    c.role == Role::User && c.is_message() && !c.is_output
}

/// Keeps each prompt's turn info: the model that answers it, and once the AI is done
/// with the latest one, how long it took and its tokens.
fn update_turns(s: &mut Session, info: &PanelInfo, now: f64) {
    let model = ap::picked_model(&ap::AgentView::of(s), info.engine, info.ai).2;
    let busy = crate::ai_bar::busy(s);
    let tokens = s.last_usage.as_ref().map(|u| u.0.input + u.0.output);
    let last = s.chat.iter().rposition(is_prompt);
    for (i, c) in s.chat.iter_mut().enumerate() {
        if !is_prompt(c) {
            continue;
        }
        let t = c.turn.get_or_insert_with(|| TurnInfo { model: model.clone(), ..Default::default() });
        if Some(i) != last || t.secs.is_some() {
            continue;
        }
        match t.started {
            None if busy => t.started = Some(now),
            Some(t0) if !busy => {
                t.secs = Some(now - t0);
                t.tokens = tokens;
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Kind {
    /// The person's prompt.
    Prompt,
    /// The AI's turn: text, steps, the commands it ran, notices.
    Reply,
    /// Waits for the person (an approval, a question).
    Attention,
    /// The AI is preparing its answer and nothing shows yet.
    Thinking,
    /// The secure credential card (a command waits for a password; cred_ui.rs).
    Credential,
    /// What another thread's agent did here (crosstalk.rs): dotted border.
    Remote,
}

/// One card of the timeline.
pub struct Seg {
    key: u64,
    /// Items of the live chat (else of an earlier conversation).
    live: bool,
    items: Vec<usize>,
    kind: Kind,
    anchor: Anchor,
    /// The AI's name in the header (the first card of a turn).
    header: Option<String>,
    /// The turn's prompt (an index into the same list).
    prompt: Option<usize>,
    /// The AI is still on this turn: progress sweep, "working" chip.
    working: bool,
}

/// The finished terminal blocks the AI's cards draw (their rows leave the grid).
fn owned_blocks(s: &Session) -> Vec<u64> {
    if s.ai_hidden {
        return vec![];
    }
    let mut out = vec![];
    for c in s.chat_archive.iter().chain(s.chat.iter()) {
        if c.anchor.is_none() {
            continue;
        }
        if let Shows::Block(b) = ap::timeline_shows(s, c) {
            if !out.contains(&b) {
                out.push(b);
            }
        }
    }
    out
}

/// Whether a card anchored at `b` continues the card anchored at `a`: the same place,
/// or only blocks its cards draw lie between them.
fn joins(s: &Session, owned: &[u64], a: Anchor, b: Anchor) -> bool {
    if a == b {
        return true;
    }
    let (Anchor::Block(x), Anchor::Block(y)) = (a, b) else { return false };
    let pos = |id: u64| s.term.blocks.iter().position(|k| k.id == id);
    let (Some(i), Some(j)) = (pos(x), pos(y)) else { return false };
    j > i && s.term.blocks[i + 1..=j].iter().all(|k| owned.contains(&k.id))
}

/// The timeline's cards, in chat order (earlier conversations first).
fn segments(s: &Session, info: &PanelInfo, owned: &[u64]) -> Vec<Seg> {
    let pending = crate::ai_bar::pending_approval(s);
    let name = ap::ai_name(s, info);
    let mut out: Vec<Seg> = vec![];
    for (live, list) in [(false, &s.chat_archive), (true, &s.chat)] {
        let mut prompt: Option<usize> = None;
        let mut turn_start = false;
        for (i, c) in list.iter().enumerate() {
            let Some(anchor) = c.anchor else { continue };
            if ap::timeline_shows(s, c) == Shows::No {
                continue;
            }
            let waits = live && pending == Some(i);
            if s.ai_hidden && !waits {
                continue;
            }
            let is_p = is_prompt(c);
            let peer = remote_peer(c);
            let kind = if is_p {
                Kind::Prompt
            } else if waits {
                Kind::Attention
            } else if peer.is_some() {
                Kind::Remote
            } else {
                Kind::Reply
            };
            if matches!(kind, Kind::Reply | Kind::Remote) {
                // One card per run of the AI's items, and per run of one visiting agent's.
                let same = |l: &Seg| l.kind == kind && l.live == live && joins(s, owned, l.anchor, anchor) && (kind == Kind::Reply || l.items.first().and_then(|j| remote_peer(&list[*j])) == peer);
                if let Some(l) = out.last_mut().filter(|l| same(l)) {
                    l.items.push(i);
                    l.anchor = anchor;
                    continue;
                }
            }
            if is_p {
                prompt = Some(i);
            }
            let header = (kind != Kind::Remote && !is_p && turn_start).then(|| name.clone());
            if kind != Kind::Remote {
                turn_start = is_p;
            }
            let key = if live { i as u64 } else { ARCHIVED | i as u64 };
            out.push(Seg { key, live, items: vec![i], kind, anchor, header, prompt: if is_p { None } else { prompt }, working: false });
        }
    }
    // The AI at work on the live turn: the turn's last card sweeps, or a card of
    // skeleton lines holds the place of what is coming.
    let waiting = s.agent.as_ref().is_some_and(|a| a.waiting_approval) || pending.is_some() || s.cred.is_some();
    if crate::ai_bar::busy(s) && !waiting && !s.ai_hidden {
        match out.last_mut().filter(|l| l.live) {
            Some(l) if l.kind == Kind::Reply => l.working = true,
            last => {
                let after_prompt = last.is_some_and(|l| l.kind == Kind::Prompt);
                let prompt = s.chat.iter().rposition(is_prompt);
                // Keyed as the item that will replace it, so the card doesn't enter twice.
                out.push(Seg {
                    key: s.chat.len() as u64,
                    live: true,
                    items: vec![],
                    kind: Kind::Thinking,
                    anchor: s.term.anchor_now(),
                    header: after_prompt.then(|| name.clone()),
                    prompt,
                    working: true,
                });
            }
        }
    }
    // A command waits for a password: the secure card, under the prompt line (shown
    // even when the AI's cards are hidden).
    if let Some(c) = s.cred.as_deref() {
        out.push(Seg {
            key: CREDENTIAL | c.id,
            live: true,
            items: vec![],
            kind: Kind::Credential,
            anchor: c.anchor.unwrap_or_else(|| s.term.anchor_now()),
            header: None,
            prompt: None,
            working: false,
        });
    }
    out
}

/// Who a chat item is from when another thread's agent did it here: (agent, thread).
fn remote_peer(c: &crate::app::ChatItem) -> Option<(&str, &str)> {
    match &c.kind {
        ItemKind::Remote(r) => Some((r.peer.agent.as_str(), r.peer.thread.as_str())),
        _ => None,
    }
}

/// The dotted border of a card another thread is behind: Some(marching) for what its
/// agent did here and for a prompt it sent; None for the thread's own cards.
fn visiting(s: &Session, seg: &Seg) -> Option<bool> {
    let list = if seg.live { &s.chat } else { &s.chat_archive };
    match seg.kind {
        Kind::Remote => Some(seg.live && seg.items.iter().any(|i| matches!(&list[*i].kind, ItemKind::Remote(r) if r.state == crate::crosstalk::RState::Working))),
        Kind::Prompt => {
            let i = *seg.items.first()?;
            list[i].via.as_ref()?;
            // Marching while the AI here is still on what it was asked.
            Some(seg.live && crate::ai_bar::busy(s) && s.chat.iter().rposition(is_prompt) == Some(i))
        }
        _ => None,
    }
}

/// What a card's measured height depends on besides its width.
fn signature(s: &Session, seg: &Seg) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (seg.kind, seg.header.is_some(), seg.items.len(), seg.working).hash(&mut h);
    if seg.kind == Kind::Credential {
        if let Some(c) = s.cred.as_deref() {
            (c.id, c.step, c.fields.len(), c.collect, c.awaiting.is_some(), c.error.as_deref(), c.saved.is_some(), c.remember_as.is_some(), c.remember, c.show).hash(&mut h);
            (c.title.as_str(), c.prompt.as_str()).hash(&mut h);
        }
        return h.finish();
    }
    let list = if seg.live { &s.chat } else { &s.chat_archive };
    for &i in &seg.items {
        let c = &list[i];
        (c.text.len(), ap::timeline_shows(s, c)).hash(&mut h);
        match &c.kind {
            ItemKind::Step(st) => (st.state as u8, st.output.len(), st.exit).hash(&mut h),
            ItemKind::Tool { status, detail, terminal, .. } => (status, detail.len(), terminal.is_some()).hash(&mut h),
            ItemKind::Permission { answered, .. } => answered.is_some().hash(&mut h),
            ItemKind::Plan(e) => e.hash(&mut h),
            ItemKind::Remote(r) => (r.state, r.output.len(), r.exit).hash(&mut h),
            _ => {}
        }
        c.via.is_some().hash(&mut h);
    }
    h.finish()
}

#[derive(Clone, Copy)]
struct Measured {
    w: f32,
    sig: u64,
    h: f32,
}

fn cache_id(sid: u64, key: u64) -> egui::Id {
    egui::Id::unique(("ai_card_h", sid, key))
}

/// A card's frame in the terminal `rect`: from just left of the terminal's text edge
/// (so the card's text lines up with the shell's), at most [`COLUMN_MAX`] wide.
fn column(rect: Rect) -> (f32, f32) {
    let left = rect.left() + term::TEXT_LEFT - PAD_X + 4.0;
    let right = (rect.right() - 28.0).min(left + COLUMN_MAX).max(left + 160.0);
    (left, right)
}

/// A card's content width for a frame from `left` to `right`.
fn inner_w(left: f32, right: f32) -> f32 {
    right - left - 2.0 * PAD_X
}

/// "now", "5 min ago", "2 h ago" for a card's time chip.
fn ago(at: Option<std::time::SystemTime>) -> Option<String> {
    let secs = at?.elapsed().ok()?.as_secs();
    Some(match secs {
        0..=59 => "now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86_400),
    })
}

/// The person's marker: their initial.
fn initial() -> String {
    let name = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "Y".into())
}

enum Avatar {
    Letter(String),
    Sparkle,
    Brand(crate::agent_icons::Brand),
}

/// The header of a card another thread's agent is behind: its avatar and name, then
/// "from ‹thread›", which goes to that thread.
fn peer_header(ui: &mut egui::Ui, peer: &crate::crosstalk::Peer, chips: &[String], live: bool, acts: &mut Vec<Act>) {
    let avatar = if peer.agent == "TermAI" { None } else { crate::agent_icons::for_text(&peer.agent) };
    let go = live && peer.sid != 0;
    if header_row_from(ui, avatar.map(Avatar::Brand).unwrap_or(Avatar::Sparkle), &peer.agent, chips, Some((&peer.thread, go))) {
        acts.push(Act::ShowThread(peer.sid));
    }
}

/// A card's header row: avatar, name, and quiet pill chips on the right.
fn header_row(ui: &mut egui::Ui, avatar: Avatar, name: &str, chips: &[String]) {
    header_row_from(ui, avatar, name, chips, None);
}

/// [`header_row`], with the thread it came from after the name (and whether a click
/// goes there); true when that was clicked.
fn header_row_from(ui: &mut egui::Ui, avatar: Avatar, name: &str, chips: &[String], from: Option<(&str, bool)>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), AVATAR), Sense::hover());
    let mut clicked = false;
    let mut from_w = 0.0;
    if let Some((thread, go)) = from {
        let font = st::ui_font(st::TS_SMALL);
        let name_w = ui.painter().layout_no_wrap(name.to_string(), st::ui_font(12.5), st::TEXT_SECONDARY).size().x;
        let x0 = rect.left() + AVATAR + 8.0 + name_w + 8.0;
        let room = (rect.right() - x0 - 90.0).clamp(40.0, 320.0);
        let label = st::elide(ui, &format!("from {thread}"), font.clone(), room - 16.0);
        let g = ui.painter().layout_no_wrap(label, font, st::AI_FG);
        let link = Rect::from_min_size(pos2(x0, rect.center().y - 9.0), vec2(g.size().x + 26.0, 18.0));
        from_w = link.width() + 8.0;
        let resp = ui.interact(link, ui.make_persistent_id("from_thread"), if go { Sense::click() } else { Sense::hover() });
        let t = if go { st::hover_t(ui, &resp) } else { 0.0 };
        let p = ui.painter();
        p.rect_filled(link, CornerRadius::same(9), st::mix(st::ai_soft_bg(), st::AI_FG.gamma_multiply(0.28), t));
        st::paint_icon(p, Rect::from_center_size(pos2(link.left() + 11.0, link.center().y), vec2(10.0, 10.0)), Icon::ArrowUpRight, st::AI_FG);
        p.galley(pos2(link.left() + 19.0, link.center().y - g.size().y / 2.0), g, st::AI_FG);
        if go {
            clicked = resp.on_hover_text(format!("Go to “{thread}”")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        }
    }
    let p = ui.painter();
    let av = Rect::from_min_size(rect.min, vec2(AVATAR, AVATAR));
    match avatar {
        Avatar::Letter(l) => {
            p.rect_filled(av, st::R_SM, st::accent_soft_bg());
            p.text(av.center(), egui::Align2::CENTER_CENTER, l, st::sb(10.5), st::ACCENT_FG);
        }
        Avatar::Sparkle => {
            p.rect_filled(av, st::R_SM, st::ai_soft_bg());
            st::paint_icon(p, Rect::from_center_size(av.center(), vec2(12.0, 12.0)), Icon::Sparkle, st::AI_FG);
        }
        Avatar::Brand(b) => {
            p.rect_filled(av, st::R_SM, st::bg_overlay());
            crate::agent_icons::paint(p, Rect::from_center_size(av.center(), vec2(13.0, 13.0)), b);
        }
    }
    let name_g = p.layout_no_wrap(name.to_string(), st::ui_font(12.5), st::TEXT_SECONDARY);
    let name_w = name_g.size().x;
    p.galley(pos2(av.right() + 8.0, rect.center().y - name_g.size().y / 2.0), name_g, st::TEXT_SECONDARY);
    let mut x = rect.right();
    let min_x = av.right() + 8.0 + name_w + 12.0 + from_w;
    for c in chips.iter().rev() {
        let g = p.layout_no_wrap(c.clone(), st::ui_font(st::TS_MICRO), st::TEXT_TERTIARY);
        let w = g.size().x + 14.0;
        if x - w < min_x {
            break;
        }
        let r = Rect::from_min_max(pos2(x - w, rect.center().y - 9.0), pos2(x, rect.center().y + 9.0));
        p.rect(r, CornerRadius::same(9), st::bg_elevated(), Stroke::new(1.0, st::border_subtle()), egui::StrokeKind::Inside);
        p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, st::TEXT_TERTIARY);
        x -= w + 6.0;
    }
    ui.add_space(HEADER_GAP);
    clicked
}

/// A horizontal gradient through `stops` (position 0..1, colour) over `rect`.
fn hgrad(p: &egui::Painter, rect: Rect, stops: &[(f32, Color32)]) {
    let mut mesh = egui::Mesh::default();
    for (k, (t, c)) in stops.iter().enumerate() {
        let x = rect.left() + rect.width() * t;
        mesh.colored_vertex(pos2(x, rect.top()), *c);
        mesh.colored_vertex(pos2(x, rect.bottom()), *c);
        if k > 0 {
            let b = (k as u32) * 2;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b, b + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A vertical gradient through `stops` over `rect`.
fn vgrad(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

/// Two shimmering skeleton lines while the AI's answer is on its way.
fn skeleton(ui: &mut egui::Ui, now: f64) {
    let w = ui.available_width();
    let phase = ((now % 1.4) / 1.4) as f32;
    for frac in [0.72, 0.54] {
        ui.add_space(3.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 9.0), Sense::hover());
        let bar = Rect::from_min_size(r.min, vec2(w * frac, 9.0));
        let p = ui.painter().with_clip_rect(bar.intersect(ui.clip_rect()));
        p.rect_filled(bar, 5, st::bg_elevated());
        // A bright band sweeping left to right (CSS: background-position 100% → -100%).
        let band = bar.width() * 0.6;
        let x = bar.left() - band + (bar.width() + band) * phase;
        let br = Rect::from_min_max(pos2(x, bar.top()), pos2(x + band, bar.bottom()));
        hgrad(&p, br, &[(0.0, st::bg_elevated()), (0.5, st::skeleton_hi()), (1.0, st::bg_elevated())]);
        ui.add_space(3.0);
    }
    ui.ctx().request_repaint_after(ap::SPIN_FRAME);
}

/// The indeterminate progress sweep at a working card's bottom.
fn sweep(ui: &mut egui::Ui, now: f64) {
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 1, st::border_subtle());
    let phase = ((now % 1.3) / 1.3) as f32;
    let eased = phase * phase * (3.0 - 2.0 * phase);
    let seg = r.width() * 0.35;
    let x = r.left() - seg + (r.width() + seg) * eased;
    let clear = Color32::TRANSPARENT;
    hgrad(&p, Rect::from_min_max(pos2(x, r.top()), pos2(x + seg, r.bottom())), &[(0.0, clear), (0.5, st::AI_FILL), (1.0, clear)]);
    ui.ctx().request_repaint_after(ap::SPIN_FRAME);
}

/// The header chips of an AI turn: working time while it runs, then model, time, tokens.
fn turn_chips(ui: &egui::Ui, s: &Session, seg: &Seg) -> Vec<String> {
    if seg.working {
        let now = ui.input(|i| i.time);
        let secs = crate::ai_bar::busy_secs(ui.ctx(), s, now).unwrap_or(0.0);
        return vec![format!("working · {}", crate::ai_bar::elapsed_label(secs))];
    }
    let list = if seg.live { &s.chat } else { &s.chat_archive };
    let Some(t) = seg.prompt.and_then(|p| list.get(p)).and_then(|c| c.turn.as_ref()) else { return vec![] };
    let mut out = vec![];
    // (A coding agent without a model choice names itself: that is the header already.)
    if !t.model.is_empty() && seg.header.as_deref() != Some(t.model.as_str()) {
        out.push(t.model.clone());
    }
    if let Some(x) = t.secs {
        out.push(crate::app::secs_label(x));
    }
    if let Some(n) = t.tokens.filter(|n| *n > 0) {
        out.push(format!("{} tok", ap::short_num(n)));
    }
    out
}

/// Draws a card's content (also for measuring, with nothing clickable).
fn content(ui: &mut egui::Ui, s: &Session, info: &PanelInfo, seg: &Seg, enter_approve: bool, acts: &mut Vec<Act>) {
    ui.spacing_mut().item_spacing.x = st::SP_8;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    let list = if seg.live { &s.chat } else { &s.chat_archive };
    let now = ui.input(|i| i.time);
    match seg.kind {
        Kind::Prompt => {
            let chip: Vec<String> = seg.items.first().and_then(|i| ago(list[*i].at)).into_iter().collect();
            match seg.items.first().and_then(|i| list[*i].via.as_ref()) {
                Some(peer) => peer_header(ui, peer, &chip, seg.live, acts),
                None => header_row(ui, Avatar::Letter(initial()), "You", &chip),
            }
            ap::card_items(ui, s, list, &seg.items, seg.live, None, info, false, acts);
        }
        Kind::Remote => {
            let first = seg.items.first().map(|i| &list[*i]);
            if let Some(ItemKind::Remote(r)) = first.map(|c| &c.kind) {
                let chip: Vec<String> = first.and_then(|c| ago(c.at)).into_iter().collect();
                peer_header(ui, &r.peer, &chip, seg.live, acts);
            }
            ap::card_items(ui, s, list, &seg.items, seg.live, None, info, false, acts);
        }
        _ => {
            if let Some(name) = &seg.header {
                let avatar = if name == "TermAI" { None } else { crate::agent_icons::for_text(name).or_else(|| ap::engine_brand(info.ai, info.engine)) };
                header_row(ui, avatar.map(Avatar::Brand).unwrap_or(Avatar::Sparkle), name, &turn_chips(ui, s, seg));
            }
            if seg.kind == Kind::Thinking {
                skeleton(ui, now);
            } else {
                ap::card_items(ui, s, list, &seg.items, seg.live, None, info, enter_approve, acts);
            }
            if seg.working {
                sweep(ui, now);
            }
        }
    }
}

/// Builds this frame's cards and hands their sizes to the terminal (before it draws).
/// `rect` is the terminal's, `rh` its row height.
pub fn prepare(ui: &mut egui::Ui, s: &mut Session, info: &PanelInfo, rect: Rect, rh: f32) -> Vec<Seg> {
    update_turns(s, info, ui.input(|i| i.time));
    let owned = owned_blocks(s);
    let segs = segments(s, info, &owned);
    s.term.owned = owned;
    let (left, right) = column(rect);
    let w = inner_w(left, right);
    let mut cards = Vec::with_capacity(segs.len());
    for seg in &segs {
        let sig = signature(s, seg);
        let id = cache_id(s.id, seg.key);
        let cached: Option<Measured> = ui.ctx().data(|d| d.get_temp(id));
        let h = match cached {
            Some(m) if (m.w - w).abs() < 0.5 && m.sig == sig => m.h,
            _ => {
                // Not measured at this width and content yet: lay it out unseen.
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("ai_measure", s.id, seg.key)).max_rect(Rect::from_min_size(pos2(left + PAD_X, rect.top()), vec2(w, 100_000.0))).layout(egui::Layout::top_down(egui::Align::Min)).invisible());
                if seg.kind == Kind::Credential {
                    // Measured with a copy that holds no secret.
                    if let Some(mut shape) = s.cred.as_ref().map(|c| c.shape()) {
                        crate::cred_ui::card(&mut child, s.id, &mut shape, false, &mut vec![]);
                    }
                } else {
                    content(&mut child, s, info, seg, false, &mut vec![]);
                }
                let h = child.min_rect().height();
                ui.ctx().data_mut(|d| d.insert_temp(id, Measured { w, sig, h }));
                h
            }
        };
        let rows = ((h + 2.0 * PAD_Y + GAP) / rh).ceil().max(1.0) as u16;
        cards.push(term::Card { key: seg.key, anchor: seg.anchor, rows });
    }
    s.term.cards = cards;
    segs
}

/// When a card first showed: its first item's time (the prompt's for the skeleton).
fn born(s: &Session, seg: &Seg) -> Option<std::time::SystemTime> {
    if !seg.live {
        return None;
    }
    let i = seg.items.first().copied().or(seg.prompt)?;
    let at = s.chat.get(i)?.at?;
    // The skeleton follows its prompt card.
    Some(if seg.items.is_empty() { at + std::time::Duration::from_millis((ENTER_STAGGER * 1000.0) as u64) } else { at })
}

/// Entrance progress 0..1 (eased) of a card `born` at that time, `nth` of those
/// appearing together.
fn entrance(born: Option<std::time::SystemTime>, nth: usize) -> f32 {
    let Some(age) = born.and_then(|b| b.elapsed().ok()).map(|d| d.as_secs_f64()) else { return 1.0 };
    let t = ((age - nth as f64 * ENTER_STAGGER) / ENTER_SECS).clamp(0.0, 1.0) as f32;
    // cubic-bezier(.2,.8,.2,1)-like ease-out.
    1.0 - (1.0 - t).powi(3)
}

/// Draws the cards term.rs placed (`shown`: key and full rect; `clip`: the terminal's
/// view). Enter in the AI input approves what waits even when its card is out of view.
#[allow(clippy::too_many_arguments)]
pub fn paint(ui: &mut egui::Ui, s: &mut Session, info: &PanelInfo, segs: &[Seg], shown: &[(u64, Rect)], clip: Rect, enter_approve: bool, acts: &mut Vec<Act>) {
    let mut rects = vec![];
    let mut painted_attention = false;
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let mut entering = 0usize;
    for (key, rect) in shown {
        let Some(seg) = segs.iter().find(|g| g.key == *key) else { continue };
        let vis = rect.intersect(clip);
        if vis.height() <= 0.0 {
            continue;
        }
        painted_attention |= seg.kind == Kind::Attention;
        // The frame: centred in the card's whole rows, lifted on hover, rising in when new.
        let (left, right) = column(*rect);
        let m: Option<Measured> = ui.ctx().data(|d| d.get_temp(cache_id(s.id, *key)));
        let h0 = m.map(|m| m.h).unwrap_or(0.0);
        let fh = (h0 + 2.0 * PAD_Y).min(rect.height() - 2.0);
        let top = rect.top() + ((rect.height() - fh) / 2.0).floor();
        let base = Rect::from_min_max(pos2(left, top), pos2(right, top + fh));
        let fresh = born(s, seg).is_some_and(|b| b.elapsed().map(|d| d.as_secs_f64() < ENTER_SECS + 1.0).unwrap_or(false));
        let e = entrance(born(s, seg), if fresh { entering } else { 0 });
        if fresh {
            entering += 1;
        }
        if e < 1.0 {
            ui.ctx().request_repaint();
        }
        let hov = pointer.is_some_and(|p| base.contains(p) && vis.contains(p));
        let ht = ui.ctx().animate_bool_with_time(egui::Id::unique(("ai_card_hover", s.id, *key)), hov, 0.18);
        let frame = base.translate(vec2(0.0, ENTER_RISE * (1.0 - e) - ht));
        rects.push(frame.intersect(clip));
        let mut p = ui.painter().with_clip_rect(vis);
        p.set_opacity(e);
        let (fill, border) = match seg.kind {
            Kind::Prompt => (st::prompt_card_bg(), st::prompt_card_border()),
            Kind::Attention => (st::bg_surface(), st::mix(st::border_default(), st::WARNING, 0.45)),
            Kind::Credential => (st::bg_surface(), st::mix(st::border_default(), st::ACCENT_FG, 0.5)),
            _ => (st::bg_surface(), st::mix(st::border_subtle(), st::border_default(), ht)),
        };
        // Soft drop shadow (CSS: 0 8px 24px -12px), deeper on hover (0 14px 30px -14px).
        let shadow_c = st::mix(st::CARD_SHADOW, st::CARD_SHADOW_HOVER, ht);
        let sh = egui::epaint::Shadow { offset: [0, 0], blur: (24.0 + 6.0 * ht) as u8, spread: 0, color: shadow_c };
        let srect = frame.shrink(12.0 + 2.0 * ht).translate(vec2(0.0, 8.0 + 6.0 * ht));
        // Glass is flat: a pane and a hairline, no shadow or highlight.
        let flat = st::glass();
        if srect.is_positive() && !flat {
            p.add(sh.as_shape(srect, CornerRadius::same(RADIUS)));
        }
        // A card another thread is behind: dots in place of the hairline.
        let dotted = visiting(s, seg);
        p.rect(frame, CornerRadius::same(RADIUS), fill, if dotted.is_some() { Stroke::NONE } else { Stroke::new(1.0, border) }, egui::StrokeKind::Inside);
        if let Some(marching) = dotted {
            crate::chrome::ants(&p, frame.shrink(1.0), RADIUS as f32 - 1.0, st::AI_FG, marching.then(|| ui.input(|i| i.time)));
        }
        if !flat {
            p.hline(frame.left() + RADIUS as f32..=frame.right() - RADIUS as f32, frame.top() + 1.5, Stroke::new(1.0, st::CARD_HIGHLIGHT));
        }
        // Clicks and drags on a card are the card's (not a terminal selection).
        ui.interact(frame.intersect(clip), egui::Id::unique(("ai_card_bg", s.id, key)), Sense::click_and_drag());
        let inner = frame.shrink2(vec2(PAD_X, PAD_Y));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("ai_card", s.id, *key)).max_rect(Rect::from_min_max(inner.min, pos2(inner.right(), inner.top() + 100_000.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(vis.intersect(frame));
        child.set_opacity(e);
        if seg.kind == Kind::Credential {
            let sid = s.id;
            if let Some(c) = s.cred.as_deref_mut() {
                crate::cred_ui::card(&mut child, sid, c, true, acts);
            }
        } else {
            content(&mut child, s, info, seg, enter_approve, acts);
        }
        let h = child.min_rect().height();
        // Kept for the next frame's `prepare` whenever the content changed, not only its
        // height: a card that changed and kept its height was otherwise laid out twice
        // every frame (unseen to measure it, then here).
        let sig = signature(s, seg);
        let grew = (h - h0).abs() > 0.5;
        if grew || m.is_none_or(|m| m.sig != sig || (m.w - inner.width()).abs() >= 0.5) {
            ui.ctx().data_mut(|d| d.insert_temp(cache_id(s.id, *key), Measured { w: inner.width(), sig, h }));
        }
        if grew {
            ui.ctx().request_repaint();
        }
    }
    s.term.view.card_rects = rects;
    if enter_approve && !painted_attention {
        approve_unseen(s, acts);
    }
}

/// A command the AI ran, drawn inside its card: status dot, the command, exit pill;
/// a faded two-line peek of the output; a click shows all of it.
pub fn block_card(ui: &mut egui::Ui, sid: u64, b: &Block, live: bool) {
    let open_id = egui::Id::unique(("ai_block_open", sid, b.id));
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let text = b.output_text.as_deref().unwrap_or("").trim_end();
    let peek: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(2).collect();
    ui.add_space(4.0);
    let w = ui.available_width();
    let resp = egui::Frame::new().fill(st::bg_input()).stroke(Stroke::new(1.0, st::border_subtle())).corner_radius(CornerRadius::same(9)).show(ui, |ui| {
        ui.set_width(w - 2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let (row, resp) = ui.allocate_exact_size(vec2(w - 2.0, 30.0), Sense::click());
        let p = ui.painter();
        let t = st::hover_t(ui, &resp);
        if t > 0.0 {
            p.rect_filled(row, CornerRadius { nw: 9, ne: 9, sw: if open || !peek.is_empty() { 0 } else { 9 }, se: if open || !peek.is_empty() { 0 } else { 9 } }, st::BG_HOVER.gamma_multiply(t));
        }
        let cy = row.center().y;
        let dot = pos2(row.left() + 13.5, cy);
        let now = ui.input(|i| i.time);
        if b.running() {
            crate::chrome::spinner(p, dot, 4.5, st::AI_FG, now);
        } else {
            let (c, halo) = if b.failed() { (st::DANGER_FG, st::DANGER_HALO) } else { (st::SUCCESS, st::SUCCESS_HALO) };
            p.circle_filled(dot, 6.5, halo);
            p.circle_filled(dot, 3.5, c);
        }
        // Right side: chevron, exit pill, duration.
        let mut x = row.right() - 10.0;
        st::paint_icon(p, Rect::from_center_size(pos2(x - 6.0, cy), vec2(12.0, 12.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, st::mix(st::TEXT_TERTIARY, st::TEXT_PRIMARY, t));
        x -= 20.0;
        if let Some(code) = b.exit.filter(|_| b.finished) {
            let (fg, bg) = if code == 0 { (st::SUCCESS, st::success_soft()) } else { (st::DANGER_FG, st::danger_soft_bg()) };
            let g = p.layout_no_wrap(format!("exit {code}"), st::ui_font(st::TS_MICRO), fg);
            let r = Rect::from_min_max(pos2(x - g.size().x - 14.0, cy - 9.0), pos2(x, cy + 9.0));
            p.rect_filled(r, 9, bg);
            p.galley(pos2(r.left() + 7.0, cy - g.size().y / 2.0), g, fg);
            x = r.left() - 8.0;
        }
        if let Some(d) = b.duration(now) {
            let label = if d < 1.0 { format!("{} ms", (d * 1000.0).round().max(1.0)) } else { crate::app::secs_label(d) };
            let g = p.layout_no_wrap(label, st::ui_font(st::TS_MICRO), st::TEXT_TERTIARY);
            p.galley(pos2(x - g.size().x, cy - g.size().y / 2.0), g.clone(), st::TEXT_TERTIARY);
            x -= g.size().x + 10.0;
        }
        // The first command (+N more), in bold mono, cut to the room left.
        let (head, more) = term::chain_head(&b.command);
        let cx = row.left() + 25.0;
        let more_g = (more > 0).then(|| p.layout_no_wrap(format!("+{more} more"), st::ui_font(st::TS_MICRO), st::TEXT_TERTIARY));
        let room = (x - cx - more_g.as_ref().map(|g| g.size().x + 8.0).unwrap_or(0.0)).max(20.0);
        let font = egui::FontId::new(12.5, st::mono_bold());
        let shown = st::elide(ui, &head, font.clone(), room);
        let g = p.layout_no_wrap(shown, font, st::TEXT_PRIMARY);
        let gw = g.size().x;
        p.galley(pos2(cx, cy - g.size().y / 2.0), g, st::TEXT_PRIMARY);
        if let Some(mg) = more_g {
            p.galley(pos2(cx + gw + 8.0, cy - mg.size().y / 2.0), mg, st::TEXT_TERTIARY);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&b.command);
        let _ = live;
        if resp.clicked() {
            ui.data_mut(|d| d.insert_temp(open_id, !open));
        }
        resp.context_menu(|ui| {
            if st::menu_item(ui, Some(Icon::Copy), "Copy command", "", false).clicked() {
                ui.ctx().copy_text(b.command.clone());
                ui.close();
            }
            if !text.is_empty() && st::menu_item(ui, Some(Icon::Copy), "Copy output", "", false).clicked() {
                ui.ctx().copy_text(text.to_string());
                ui.close();
            }
        });
        if open {
            egui::Frame::new().inner_margin(egui::Margin { left: 25, right: 10, top: 0, bottom: 8 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if text.trim().is_empty() {
                    ui.label(egui::RichText::new("No output").size(st::TS_SMALL).color(st::TEXT_DISABLED));
                } else {
                    ap::capped_output(ui, ("ai_block_out", b.id), text, st::TEXT_SECONDARY);
                }
            });
        } else if !peek.is_empty() {
            let font = st::mono(st::TS_SMALL);
            let line_h = ui.fonts_mut(|f| f.row_height(&font)) + 2.0;
            let (r, _) = ui.allocate_exact_size(vec2(w - 2.0, line_h * peek.len() as f32 + 8.0), Sense::hover());
            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            for (k, l) in peek.iter().enumerate() {
                let shown = st::elide(ui, l, font.clone(), r.width() - 35.0);
                p.text(pos2(r.left() + 25.0, r.top() + k as f32 * line_h), egui::Align2::LEFT_TOP, shown, font.clone(), st::TEXT_TERTIARY);
            }
            // Fades out towards the bottom (CSS mask: #000 30% → transparent).
            let fade_top = r.top() + r.height() * 0.3;
            vgrad(&p, Rect::from_min_max(pos2(r.left(), fade_top), r.right_bottom()), Color32::TRANSPARENT, st::bg_input());
        }
    });
    let _ = resp;
    ui.add_space(4.0);
}

/// Enter in the AI input while the waiting card is out of view: approve it, unless it
/// is destructive (that takes its own button).
fn approve_unseen(s: &Session, acts: &mut Vec<Act>) {
    let Some(i) = crate::ai_bar::pending_approval(s) else { return };
    match &s.chat[i].kind {
        ItemKind::Step(st) if st.state == StepState::Approval => {
            let risky = matches!(st.call.name.as_str(), "run_command" | "run_in_thread" | "run_in_threads")
                && crate::danger::assess(&st.subject()).is_some_and(|d| d.severity.needs_confirm());
            if !risky {
                acts.push(Act::StepRun(i));
            }
        }
        ItemKind::Permission { command, options, file, web, .. } => {
            let risky = ap::permission_risk(command, file.as_ref(), *web).is_some_and(|d| d.severity.needs_confirm());
            if let Some(o) = options.iter().find(|o| o.kind == "allow_once").filter(|_| !risky) {
                acts.push(Act::Permission(i, Some(o.id.clone())));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_is_capped_and_lines_text_up_with_the_shell() {
        let (l, r) = column(Rect::from_min_size(pos2(100.0, 0.0), vec2(3000.0, 500.0)));
        assert!(((l + PAD_X) - (100.0 + term::TEXT_LEFT)).abs() <= 4.0);
        assert_eq!(r - l, COLUMN_MAX);
        let (l, r) = column(Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 500.0)));
        assert!(r - l < 500.0 && r > l);
    }

    #[test]
    fn entrance_eases_in_and_staggers() {
        let now = std::time::SystemTime::now();
        assert_eq!(entrance(None, 0), 1.0);
        assert!(entrance(Some(now), 0) < 0.1);
        assert!(entrance(Some(now - std::time::Duration::from_secs(2)), 0) == 1.0);
        let a = entrance(Some(now - std::time::Duration::from_millis(200)), 0);
        let b = entrance(Some(now - std::time::Duration::from_millis(200)), 1);
        assert!(a > b);
    }

    #[test]
    fn approve_unseen_blocks_destructive_cross_thread_commands() {
        use crate::ai::ToolCall;
        use crate::app::{ChatItem, Step};
        use serde_json::json;

        for tool in ["run_command", "run_in_thread", "run_in_threads"] {
            let mut s = Session::new(1, "box".into(), None, String::new(), false, crate::app::dead_handle(), 100);
            let mut a1 = crate::app::AgentRun::new(String::new());
            a1.waiting_approval = true;
            s.agent = Some(a1);
            let mut st = Step::new(ToolCall { id: "c1".into(), name: tool.into(), args: json!({"command": "rm -rf /"}) });
            st.state = StepState::Approval;
            s.chat.push(ChatItem::of(ItemKind::Step(Box::new(st))));
            let mut acts = vec![];
            approve_unseen(&s, &mut acts);
            assert!(acts.is_empty(), "destructive {tool} must not be blindly approved by off-screen Enter");

            let mut s_ok = Session::new(2, "box".into(), None, String::new(), false, crate::app::dead_handle(), 100);
            let mut a2 = crate::app::AgentRun::new(String::new());
            a2.waiting_approval = true;
            s_ok.agent = Some(a2);
            let mut st_ok = Step::new(ToolCall { id: "c2".into(), name: tool.into(), args: json!({"command": "ls -la"}) });
            st_ok.state = StepState::Approval;
            s_ok.chat.push(ChatItem::of(ItemKind::Step(Box::new(st_ok))));
            let mut acts_ok = vec![];
            approve_unseen(&s_ok, &mut acts_ok);
            assert_eq!(acts_ok.len(), 1, "benign waiting {tool} should approve on Enter");
        }
    }
}
