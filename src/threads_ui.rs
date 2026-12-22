//! Thread-first navigation: the thread sidebar (live threads, then saved ones by
//! date, then the vault's pages), the New thread screen and the banner of a paused
//! thread. A thread is the conversation and its terminal (threads.rs); a session
//! (SSH or local shell) is what it is attached to while it is live.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, RichText, Sense};

use crate::app::{Active, App, Page, Session, Status};
use crate::style::{self, btn, Icon, Kind, RichExt};
use crate::threads::{DraftMode, Key, Meta};
use crate::workspace::Act;

const SIDEBAR_W: f32 = 264.0;
const RAIL_W: f32 = 56.0;
/// A row with one line (title), and with two (title, host).
const ROW_H: f32 = 30.0;
const ROW_H2: f32 = 40.0;
/// Saved threads listed in the sidebar (History has every one).
const SIDEBAR_SAVED: usize = 150;
/// Saved threads offered on the New thread screen.
const NEW_RECENT: usize = 4;
/// Host chips shown on the New thread screen before "More".
const NEW_HOSTS: usize = 6;

/// What a thread row shows before its title.
#[derive(Clone, Copy)]
enum Mark {
    /// The AI is working (spinner).
    Busy,
    /// Something waits for the person (an approval, a question).
    Attention,
    /// Connection status.
    Dot(Color32),
    /// Saved, not connected.
    Paused,
    /// Another thread's agent is working here (orbiting dots).
    Remote,
}

/// What the sidebar was asked to do this frame.
enum Nav {
    Show(Active),
    ShowSaved(String),
    NewThread,
    Close(u64),
    CloseFiles(u64),
    Reconnect(u64),
    Files(u64),
    Resume(String),
    Copy(String),
    Export(String),
    /// Ask before deleting these (ids, what the question calls them).
    Delete(Vec<String>, String),
    /// Archive (true) or bring back (false).
    Archive(Vec<String>, bool),
    ArchiveLive(u64),
    /// Ctrl+click: in or out of the selection.
    Toggle(String),
    /// Shift+click: the selection becomes this range.
    SetSel(Vec<String>),
    ClearSel,
    ToggleArchive,
    Rename(Key, String),
    RenameDone(Key, String),
    RenameCancel,
    Page(Page),
    SftpHome,
    Rail,
}

/// One row of the list: its key, name, the line under it (may be empty), a short note
/// at the right (how long ago), its mark and what its hover tells.
struct Row {
    key: Key,
    title: String,
    sub: String,
    meta: String,
    mark: Mark,
    selected: bool,
    /// Picked for a bulk action (a check in place of the mark).
    checked: bool,
    tip: String,
}

fn search_id() -> egui::Id {
    egui::Id::unique("thread_search")
}

fn composer_id() -> egui::Id {
    egui::Id::unique("new_thread_text")
}

/// Date groups for saved threads (by how long ago they were last used).
fn age_group(ago: u64) -> &'static str {
    match ago {
        0..=86_399 => "Today",
        86_400..=172_799 => "Yesterday",
        172_800..=604_799 => "This week",
        _ => "Earlier",
    }
}

/// A live session's row: its name over its host (just the host while nothing names
/// it). The mark tells the status; the words are in the hover.
fn live_row(s: &Session, active: Active) -> Row {
    let name = crate::threads::auto_title(s);
    let busy = s.thinking || s.agent.is_some() || s.bar_thinking;
    let waiting = crate::ai_bar::pending_approval(s).is_some();
    let (mark, state) = match &s.status {
        _ if waiting => (Mark::Attention, "Waiting for you".to_string()),
        _ if s.remote.is_some() => (Mark::Remote, s.remote.as_ref().map(|r| format!("{} is working here, from “{}”", r.peer.agent, r.peer.thread)).unwrap_or_default()),
        _ if busy => (Mark::Busy, "AI working".to_string()),
        Status::Connected => (Mark::Dot(style::SUCCESS), if s.is_local { "Local shell".to_string() } else { "Connected".to_string() }),
        Status::Connecting(_) => (Mark::Dot(style::WARNING), "Connecting…".to_string()),
        Status::Closed(_) => (Mark::Dot(style::DANGER_FG), "Disconnected".to_string()),
        Status::Paused => (Mark::Paused, "Paused".to_string()),
    };
    let (title, sub) = match name {
        Some(n) => (n, s.title.clone()),
        None => (s.title.clone(), String::new()),
    };
    let tip = format!("{} · {state}", s.title);
    Row { key: Key::Live(s.id), title, sub, meta: String::new(), mark, selected: active == Active::Session(s.id) || active == Active::Sftp(s.id), checked: false, tip }
}

/// "now", "5m", "3h", "2d", "6w": how long ago, for the right edge of a row.
fn short_ago(secs: u64) -> String {
    match secs {
        0..=59 => "now".into(),
        60..=3_599 => format!("{}m", secs / 60),
        3_600..=86_399 => format!("{}h", secs / 3_600),
        86_400..=604_799 => format!("{}d", secs / 86_400),
        _ => format!("{}w", secs / 604_800),
    }
}

/// A saved thread's row: its name over its host, and how long ago at the right.
fn saved_row(m: &Meta, now: u64, selected: bool, checked: bool) -> Row {
    let ago = now.saturating_sub(m.updated);
    let what = match m.prompts {
        0 => "shell only".to_string(),
        1 => "1 prompt".to_string(),
        n => format!("{n} prompts"),
    };
    let tip = format!("{} · {what} · {}\nClick to open, double-click to reconnect", m.host, crate::pages::ago(ago));
    Row { key: Key::Saved(m.id.clone()), title: m.title.clone(), sub: m.host.clone(), meta: short_ago(ago), mark: Mark::Paused, selected, checked, tip }
}

fn paint_mark(p: &egui::Painter, c: egui::Pos2, mark: Mark, now: f64) {
    match mark {
        Mark::Busy => crate::chrome::spinner(p, c, 5.0, style::AI_FG, now),
        Mark::Attention => {
            p.circle_filled(c, 4.0, style::WARNING);
        }
        Mark::Dot(col) => {
            p.circle_filled(c, 3.5, col);
        }
        Mark::Paused => {
            p.circle_stroke(c, 3.2, egui::Stroke::new(1.2, style::TEXT_TERTIARY));
        }
        Mark::Remote => {
            for k in 0..3 {
                let a = (now * 2.6) as f32 + k as f32 * std::f32::consts::TAU / 3.0;
                p.circle_filled(c + vec2(a.cos(), a.sin()) * 4.2, 1.35, style::AI_FG.gamma_multiply(1.0 - 0.28 * k as f32));
            }
        }
    }
}

/// Hover button shown on the right edge of a sidebar row (in place of its age note).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowAction {
    icon: Icon,
    tip: &'static str,
}

fn row_action(key: &Key, archived: bool) -> RowAction {
    match key {
        Key::Live(_) => RowAction { icon: Icon::Close, tip: "Close and archive this thread" },
        Key::Saved(_) if archived => RowAction { icon: Icon::Vault, tip: "Unarchive this thread" },
        Key::Saved(_) => RowAction { icon: Icon::Vault, tip: "Archive this thread" },
    }
}

/// A thread row: mark, title and (when there is one) the line under it, the short
/// note at the right; the selected one raised with an accent bar. `action`: a hover
/// button on the right (in place of the note). Returns (row, action clicked).
fn thread_row(ui: &mut egui::Ui, r: &Row, action: Option<RowAction>, reserve: f32, now: f64) -> (egui::Response, bool) {
    let two = !r.sub.is_empty();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if two { ROW_H2 } else { ROW_H }), Sense::click());
    let hot = resp.hovered() || ui.rect_contains_pointer(rect);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hover_t"), hot, style::ANIM_HOVER);
    let cr = CornerRadius::same(style::R_SM);
    let show_action = action.is_some() && hot;
    {
        let p = ui.painter();
        if r.checked {
            p.rect_filled(rect, cr, style::accent_soft_bg());
        } else if r.selected {
            p.rect_filled(rect, cr, style::BG_ACTIVE);
            let bar = Rect::from_min_max(pos2(rect.left(), rect.top() + 8.0), pos2(rect.left() + 2.0, rect.bottom() - 8.0));
            p.rect_filled(bar, CornerRadius::same(1), style::ACCENT_FG);
        } else if t > 0.0 {
            p.rect_filled(rect, cr, style::BG_HOVER.gamma_multiply(t * 1.4));
        }
        let ty = if two { rect.top() + 13.0 } else { rect.center().y };
        if r.checked {
            let b = Rect::from_center_size(pos2(rect.left() + 14.0, ty), vec2(13.0, 13.0));
            p.rect_filled(b, CornerRadius::same(3), style::ACCENT_FILL);
            style::paint_icon(p, b.shrink(1.5), Icon::Check, style::TEXT_ON_FILL);
        } else {
            paint_mark(p, pos2(rect.left() + 14.0, ty), r.mark, now);
        }
        let x = rect.left() + 28.0;
        let sf = style::ui_font(style::TS_SMALL);
        let mut right = rect.right() - reserve - 8.0;
        if show_action {
            right -= 22.0;
        } else if !r.meta.is_empty() {
            let g = p.layout_no_wrap(r.meta.clone(), sf.clone(), style::TEXT_TERTIARY);
            p.galley(pos2(right - g.size().x, ty - g.size().y / 2.0), g.clone(), style::TEXT_TERTIARY);
            right -= g.size().x + 8.0;
        }
        let tf = style::sb(style::TS_BODY);
        let fg = if r.selected { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t.max(0.6)) };
        p.text(pos2(x, ty), egui::Align2::LEFT_CENTER, style::elide(ui, &r.title, tf.clone(), right - x), tf, fg);
        if two {
            let sub_right = rect.right() - reserve - 8.0 - if show_action { 22.0 } else { 0.0 };
            p.text(pos2(x, rect.top() + 28.0), egui::Align2::LEFT_CENTER, style::elide(ui, &r.sub, sf.clone(), sub_right - x), sf, style::TEXT_TERTIARY);
        }
    }
    if matches!(r.mark, Mark::Busy | Mark::Remote) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    let mut act_clicked = false;
    if let (Some(act), true) = (action, show_action) {
        let cr_rect = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(20.0, 20.0));
        let cresp = ui.interact(cr_rect, resp.id.with("action"), Sense::click());
        let p = ui.painter();
        if cresp.hovered() {
            p.rect_filled(cr_rect, CornerRadius::same(style::R_XS), style::BG_ACTIVE);
        }
        let shrink = if act.icon == Icon::Close { 4.0 } else { 3.0 };
        style::paint_icon(p, cr_rect.shrink(shrink), act.icon, if cresp.hovered() { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY });
        act_clicked = cresp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(act.tip).clicked();
    }
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, r.selected, &r.title));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if r.tip.is_empty() { resp } else { resp.on_hover_text(&r.tip) };
    (resp, act_clicked)
}

/// The row being renamed: a text field in its place.
fn rename_row(ui: &mut egui::Ui, key: &Key, buf: &mut String, nav: &mut Option<Nav>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H2), Sense::hover());
    let field = Rect::from_min_max(pos2(rect.left() + 4.0, rect.top() + 5.0), pos2(rect.right() - 4.0, rect.bottom() - 5.0));
    ui.painter().rect_filled(field, CornerRadius::same(style::R_SM), style::bg_input());
    ui.painter().rect_stroke(field, CornerRadius::same(style::R_SM), egui::Stroke::new(1.0, style::ACCENT_FG), egui::StrokeKind::Inside);
    let r = ui.put(field.shrink2(vec2(10.0, 6.0)), egui::TextEdit::singleline(buf).frame(egui::Frame::new()).font(style::sb(style::TS_BODY)).margin(vec2(0.0, 2.0)));
    if r.lost_focus() {
        *nav = Some(if ui.input(|i| i.key_pressed(egui::Key::Escape)) { Nav::RenameCancel } else { Nav::RenameDone(key.clone(), buf.clone()) });
    } else if !r.has_focus() {
        r.request_focus();
    }
}

/// A small group heading in the list.
fn group_header(ui: &mut egui::Ui, text: &str) {
    ui.add_space(style::SP_8);
    crate::chrome::nav_header(ui, text);
}

/// A 30 px icon button in the sidebar's footer row; `on` when its page is showing.
fn foot_icon(ui: &mut egui::Ui, icon: Icon, tip: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE);
    } else if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t * 1.4));
    }
    let col = if on { style::ACCENT_FG } else { style::mix(style::TEXT_TERTIARY, style::TEXT_PRIMARY, t) };
    style::paint_icon(p, Rect::from_center_size(rect.center(), vec2(15.0, 15.0)), icon, col);
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A host chip on the New thread screen: status-free, the chosen one raised.
fn where_chip(ui: &mut egui::Ui, icon: Icon, text: &str, selected: bool) -> egui::Response {
    let f = style::sb(style::TS_SMALL);
    let g = ui.painter().layout_no_wrap(text.to_string(), f, style::TEXT_PRIMARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, style::H_CONTROL), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_SM);
    let (fill, fg, stroke) = if selected {
        (style::accent_soft_bg(), style::TEXT_PRIMARY, style::ACCENT_FG.gamma_multiply(0.7))
    } else {
        (style::BG_HOVER.gamma_multiply(t), style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t), style::mix(style::border_default(), style::border_strong(), t))
    };
    p.rect_filled(rect, cr, fill);
    p.rect_stroke(rect, cr, egui::Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    style::paint_icon(p, Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 7.0), vec2(14.0, 14.0)), icon, if selected { style::ACCENT_FG } else { style::TEXT_TERTIARY });
    p.galley_with_override_text_color(pos2(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, fg);
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl App {
    /// Shows the New thread screen with the keyboard in its composer.
    pub fn new_thread_screen(&mut self) {
        self.active = Active::NewThread;
        self.ctx.memory_mut(|m| m.request_focus(composer_id()));
    }

    /// History › Copy as Markdown, and the sidebar's menu (Export transcript… is the full one).
    pub fn copy_thread(&mut self, id: &str, ctx: &egui::Context) {
        match self.threads.load(id) {
            Some(t) => {
                ctx.copy_text(crate::threads::markdown(&t));
                self.toast_success(ctx, "Thread copied as Markdown");
            }
            None => self.toast_error(ctx, "Could not read this thread from disk."),
        }
    }

    /// The left sidebar: New thread and search, the live threads, the saved ones by
    /// date, and at the foot the vault's pages, the AI in use and Settings.
    pub(crate) fn thread_sidebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let now_s = crate::vault::now_secs();
        let collapsed = self.sidebar_collapsed;
        let mut nav: Option<Nav> = None;
        // The selection keeps saved threads only (one that went live, or away, drops out).
        let threads = &self.threads;
        let sessions = &self.sessions;
        self.thread_sel.retain(|id| threads.get(id).is_some() && !sessions.iter().any(|s| s.paused.is_none() && s.thread.id.as_ref() == Some(id)));
        egui::Panel::left("threads")
            .exact_size(if collapsed { RAIL_W } else { SIDEBAR_W })
            .resizable(false)
            .frame(egui::Frame::new().fill(style::bg_sidebar()).inner_margin(egui::Margin { left: 8, right: 8, top: 10, bottom: 8 }))
            .show(ui, |ui| {
                egui::Panel::bottom("threads_foot").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 6, bottom: 0 })).show(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, style::stroke_subtle());
                    ui.add_space(style::SP_4);
                    self.sidebar_foot(ui, collapsed, &mut nav);
                });
                ui.spacing_mut().item_spacing.y = 2.0;
                if collapsed {
                    self.sidebar_rail(ui, now, &mut nav);
                    return;
                }
                let side_h = ui.available_height();
                egui::Panel::bottom("threads_archive").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 4, bottom: 2 })).show(ui, |ui| {
                    self.archive_pane(ui, side_h, now, now_s, &mut nav);
                });
                // New thread, and the rail toggle.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_4;
                    if btn(Kind::Primary, "New thread").icon(Icon::Plus).width(ui.available_width() - 32.0).tip("Start a thread: ask the AI, or open a shell (Ctrl+Shift+N)").ui(ui).clicked() {
                        nav = Some(Nav::NewThread);
                    }
                    if style::icon_btn(ui, Icon::ChevronLeft, "Collapse sidebar").clicked() {
                        nav = Some(Nav::Rail);
                    }
                });
                ui.add_space(style::SP_8);
                let mut q: String = ctx.data(|d| d.get_temp(search_id())).unwrap_or_default();
                if ui.add(style::field(&mut q, "Search threads").desired_width(f32::INFINITY)).changed() {
                    ctx.data_mut(|d| d.insert_temp(search_id(), q.clone()));
                }
                let ql = q.trim().to_lowercase();
                let hit = |t: &str, h: &str, more: &str| ql.is_empty() || t.to_lowercase().contains(&ql) || h.to_lowercase().contains(&ql) || more.to_lowercase().contains(&ql);
                ui.add_space(style::SP_4);
                if !self.thread_sel.is_empty() {
                    self.selection_bar(ui, &mut nav);
                    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
                        nav = Some(Nav::ClearSel);
                    }
                }
                // The saved threads shown, in order (Shift+click picks a range of them).
                let order: Vec<String> = self
                    .threads
                    .list
                    .iter()
                    .filter(|m| !m.archived && self.thread_session(&m.id).is_none() && hit(&m.title, &m.host, &m.preview))
                    .take(SIDEBAR_SAVED)
                    .map(|m| m.id.clone())
                    .collect();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    // Live: every session with a connection (or trying to have one).
                    let live: Vec<(Row, bool)> = self
                        .sessions
                        .iter()
                        .filter(|s| s.paused.is_none())
                        .map(|s| (live_row(s, self.active), self.sftps.iter().any(|f| f.session_id == s.id)))
                        .filter(|(r, _)| hit(&r.title, &r.sub, ""))
                        .collect();
                    if !live.is_empty() {
                        group_header(ui, "Live");
                    }
                    for (row, files) in &live {
                        let Key::Live(sid) = row.key else { continue };
                        self.list_row(ui, row, &[], now, &mut nav);
                        if *files {
                            let r = Row { key: row.key.clone(), title: "Files".into(), sub: String::new(), meta: String::new(), mark: Mark::Dot(style::TEXT_TERTIARY), selected: self.active == Active::Sftp(sid), checked: false, tip: "Browsing files with SFTP".into() };
                            ui.indent(("files", sid), |ui| {
                                let (resp, closed) = thread_row(ui, &r, Some(RowAction { icon: Icon::Close, tip: "Close file browser" }), 0.0, now);
                                if closed {
                                    nav = Some(Nav::CloseFiles(sid));
                                } else if resp.clicked() {
                                    nav = Some(Nav::Show(Active::Sftp(sid)));
                                }
                            });
                        }
                    }
                    // Saved threads not live, newest first, under date headings.
                    let shown_paused = self.shown_paused();
                    let mut group = "";
                    for m in order.iter().filter_map(|id| self.threads.get(id)) {
                        let g = age_group(now_s.saturating_sub(m.updated));
                        if g != group {
                            group = g;
                            group_header(ui, g);
                        }
                        let row = saved_row(m, now_s, shown_paused.as_deref() == Some(m.id.as_str()), self.thread_sel.contains(&m.id));
                        self.list_row(ui, &row, &order, now, &mut nav);
                    }
                    let n = order.len();
                    if live.is_empty() && n == 0 {
                        ui.add_space(style::SP_16);
                        let text = if ql.is_empty() { "No threads yet. Start one, or open a terminal: everything you do is kept here." } else { "No threads match." };
                        ui.add(egui::Label::new(RichText::new(text).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
                    } else if n >= SIDEBAR_SAVED && ql.is_empty() {
                        ui.add_space(style::SP_4);
                        if btn(Kind::Ghost, "All threads in History").small().ui(ui).clicked() {
                            nav = Some(Nav::Page(Page::History));
                        }
                    }
                });
            });
        self.sidebar_act(nav, &ctx);
    }

    /// One list row with its rename field, menu and clicks.
    fn list_row(&self, ui: &mut egui::Ui, row: &Row, order: &[String], now: f64, nav: &mut Option<Nav>) {
        ui.push_id(&row.key, |ui| {
            if let Some((key, buf)) = &self.thread_rename {
                if *key == row.key {
                    let mut b = buf.clone();
                    rename_row(ui, key, &mut b, nav);
                    if nav.is_none() && b != *buf {
                        *nav = Some(Nav::Rename(key.clone(), b));
                    }
                    return;
                }
            }
            let archived = match &row.key {
                Key::Saved(id) => self.threads.get(id).is_some_and(|m| m.archived),
                Key::Live(_) => false,
            };
            let (resp, act_clicked) = thread_row(ui, row, Some(row_action(&row.key, archived)), 0.0, now);
            match &row.key {
                Key::Live(sid) => {
                    let sid = *sid;
                    if act_clicked || resp.middle_clicked() {
                        *nav = Some(Nav::ArchiveLive(sid));
                    } else if resp.clicked() {
                        *nav = Some(Nav::Show(Active::Session(sid)));
                    }
                    let s = self.sessions.iter().find(|s| s.id == sid);
                    let ssh = s.is_some_and(|s| !s.is_local && s.status == Status::Connected);
                    let can_reconnect = s.is_some_and(|s| (s.is_local && !s.handoff) || s.host_id.is_some());
                    let title = row.title.clone();
                    style::context_menu(&resp, |ui| {
                        ui.set_min_width(220.0);
                        if style::menu_item(ui, Some(Icon::Edit), "Rename…", "", false).clicked() {
                            *nav = Some(Nav::Rename(row.key.clone(), title.clone()));
                        }
                        if style::menu_item_ex(ui, Some(Icon::Refresh), "Reconnect", "", false, can_reconnect).clicked() {
                            *nav = Some(Nav::Reconnect(sid));
                        }
                        if ssh && style::menu_item(ui, Some(Icon::Folder), "Browse files (SFTP)", "Ctrl+Shift+S", false).clicked() {
                            *nav = Some(Nav::Files(sid));
                        }
                        style::menu_separator(ui);
                        if style::menu_item(ui, Some(Icon::Vault), "Close and archive", "", false).clicked() {
                            *nav = Some(Nav::ArchiveLive(sid));
                        }
                        if style::menu_item(ui, Some(Icon::Close), "Close and pause", "Ctrl+Shift+W", false).clicked() {
                            *nav = Some(Nav::Close(sid));
                        }
                    });
                }
                Key::Saved(id) => {
                    if act_clicked || (!archived && resp.middle_clicked()) {
                        *nav = Some(Nav::Archive(vec![id.clone()], !archived));
                    } else if resp.clicked() {
                        let m = ui.input(|i| i.modifiers);
                        *nav = Some(if m.shift && self.thread_anchor.is_some() {
                            // From the last picked row to this one, in the list's order.
                            let a = self.thread_anchor.as_ref().and_then(|x| order.iter().position(|o| o == x));
                            let b = order.iter().position(|o| o == id);
                            match (a, b) {
                                (Some(a), Some(b)) => Nav::SetSel(order[a.min(b)..=a.max(b)].to_vec()),
                                _ => Nav::Toggle(id.clone()),
                            }
                        } else if m.command {
                            Nav::Toggle(id.clone())
                        } else {
                            Nav::ShowSaved(id.clone())
                        });
                    } else if resp.double_clicked() {
                        *nav = Some(Nav::Resume(id.clone()));
                    }
                    let bulk = row.checked && self.thread_sel.len() > 1;
                    let sel = &self.thread_sel;
                    style::context_menu(&resp, |ui| {
                        ui.set_min_width(220.0);
                        if bulk {
                            let n = sel.len();
                            let all_archived = sel.iter().all(|x| self.threads.get(x).is_some_and(|m| m.archived));
                            let label = if all_archived { format!("Unarchive {n} threads") } else { format!("Archive {n} threads") };
                            if style::menu_item(ui, Some(Icon::Vault), &label, "", false).clicked() {
                                *nav = Some(Nav::Archive(sel.clone(), !all_archived));
                            }
                            if style::menu_item(ui, Some(Icon::Close), "Clear selection", "Esc", false).clicked() {
                                *nav = Some(Nav::ClearSel);
                            }
                            style::menu_separator(ui);
                            if style::menu_item(ui, Some(Icon::Trash), &format!("Delete {n} threads…"), "", true).clicked() {
                                *nav = Some(Nav::Delete(sel.clone(), format!("{n} threads")));
                            }
                            return;
                        }
                        if style::menu_item(ui, Some(Icon::Play), "Resume (reconnect)", "", false).clicked() {
                            *nav = Some(Nav::Resume(id.clone()));
                        }
                        if style::menu_item(ui, Some(Icon::Edit), "Rename…", "", false).clicked() {
                            *nav = Some(Nav::Rename(row.key.clone(), row.title.clone()));
                        }
                        if style::menu_item(ui, Some(Icon::Copy), "Copy as Markdown", "", false).clicked() {
                            *nav = Some(Nav::Copy(id.clone()));
                        }
                        if style::menu_item(ui, Some(Icon::Download), "Export transcript…", "", false).clicked() {
                            *nav = Some(Nav::Export(id.clone()));
                        }
                        if style::menu_item(ui, Some(Icon::Vault), if archived { "Unarchive" } else { "Archive" }, "", false).clicked() {
                            *nav = Some(Nav::Archive(vec![id.clone()], !archived));
                        }
                        if style::menu_item(ui, Some(Icon::Check), if row.checked { "Deselect" } else { "Select" }, "Ctrl+click", false).clicked() {
                            *nav = Some(Nav::Toggle(id.clone()));
                        }
                        style::menu_separator(ui);
                        if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                            *nav = Some(Nav::Delete(vec![id.clone()], format!("\u{201c}{}\u{201d}", row.title)));
                        }
                    });
                }
            }
        });
    }

    /// The saved thread shown paused right now (it is highlighted in the lists).
    fn shown_paused(&self) -> Option<String> {
        match self.active {
            Active::Session(sid) => self.sessions.iter().find(|s| s.id == sid && s.paused.is_some()).and_then(|s| s.thread.id.clone()),
            _ => None,
        }
    }

    /// Over the list while threads are picked: how many, Archive (or Unarchive), Delete.
    fn selection_bar(&self, ui: &mut egui::Ui, nav: &mut Option<Nav>) {
        let sel = &self.thread_sel;
        let n = sel.len();
        let all_archived = sel.iter().all(|x| self.threads.get(x).is_some_and(|m| m.archived));
        egui::Frame::new().fill(style::accent_soft_bg()).corner_radius(CornerRadius::same(style::R_SM)).inner_margin(egui::Margin { left: 10, right: 4, top: 2, bottom: 2 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{n} selected")).sb().size(style::TS_SMALL).color(style::TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if style::icon_btn(ui, Icon::Close, "Clear selection (Esc)").clicked() {
                        *nav = Some(Nav::ClearSel);
                    }
                    if style::icon_btn(ui, Icon::Trash, "Delete the selected threads").clicked() {
                        let what = if n == 1 { "this thread".to_string() } else { format!("{n} threads") };
                        *nav = Some(Nav::Delete(sel.clone(), what));
                    }
                    let tip = if all_archived { "Unarchive: bring them back to the list" } else { "Archive: move them to the Archive" };
                    if style::icon_btn(ui, Icon::Vault, tip).clicked() {
                        *nav = Some(Nav::Archive(sel.clone(), !all_archived));
                    }
                });
            });
        });
        ui.add_space(style::SP_4);
    }

    /// The Archive at the foot of the list: one quiet row that opens upwards into its own
    /// search and list (open, resume, unarchive, delete, pick several).
    fn archive_pane(&self, ui: &mut egui::Ui, side_h: f32, now: f64, now_s: u64, nav: &mut Option<Nav>) {
        let ctx = ui.ctx().clone();
        let count = self.threads.list.iter().filter(|m| m.archived).count();
        let open = self.archive_open;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let t = style::hover_t(ui, &resp);
        {
            let p = ui.painter();
            if open {
                p.hline(rect.x_range(), rect.top(), style::stroke_subtle());
            }
            if t > 0.0 {
                p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t * 1.4));
            }
            let col = style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t.max(if open { 1.0 } else { 0.0 }));
            style::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(14.0, 14.0)), Icon::Vault, col);
            let g = p.layout_no_wrap("Archive".into(), style::sb(style::TS_SMALL), col);
            let gw = g.size().x;
            p.galley(pos2(rect.left() + 28.0, rect.center().y - g.size().y / 2.0), g, col);
            if count > 0 {
                p.text(pos2(rect.left() + 36.0 + gw, rect.center().y), egui::Align2::LEFT_CENTER, count.to_string(), style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
            }
            style::paint_icon(p, Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(12.0, 12.0)), if open { Icon::ChevronDown } else { Icon::Up }, col);
        }
        if resp.on_hover_text(if open { "Close the Archive" } else { "Archived threads: search them, open or resume one" }).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *nav = Some(Nav::ToggleArchive);
        }
        if !open {
            return;
        }
        let id = egui::Id::unique("archive_search");
        let mut q: String = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        if count > 0 && ui.add(style::field(&mut q, "Search the archive").desired_width(f32::INFINITY)).changed() {
            ctx.data_mut(|d| d.insert_temp(id, q.clone()));
        }
        let ql = q.trim().to_lowercase();
        let order: Vec<String> = self
            .threads
            .list
            .iter()
            .filter(|m| m.archived && (ql.is_empty() || [&m.title, &m.host, &m.preview].iter().any(|x| x.to_lowercase().contains(&ql))))
            .map(|m| m.id.clone())
            .collect();
        ui.add_space(style::SP_2);
        if order.is_empty() {
            let text = if count == 0 { "Nothing archived. Right-click a thread › Archive, or pick several with Ctrl+click." } else { "No archived threads match." };
            ui.add(egui::Label::new(RichText::new(text).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
            ui.add_space(style::SP_4);
            return;
        }
        let shown_paused = self.shown_paused();
        egui::ScrollArea::vertical().id_salt("archive_list").max_height((side_h * 0.35).clamp(96.0, 320.0)).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for m in order.iter().filter_map(|x| self.threads.get(x)) {
                let row = saved_row(m, now_s, shown_paused.as_deref() == Some(m.id.as_str()), self.thread_sel.contains(&m.id));
                self.list_row(ui, &row, &order, now, nav);
            }
        });
    }

    /// The collapsed sidebar: New thread and one mark per live thread.
    fn sidebar_rail(&self, ui: &mut egui::Ui, now: f64, nav: &mut Option<Nav>) {
        ui.vertical_centered(|ui| {
            if crate::ai_panel::round_btn(ui, Icon::Plus, true, "New thread (Ctrl+Shift+N)").clicked() {
                *nav = Some(Nav::NewThread);
            }
            ui.add_space(style::SP_8);
            for s in self.sessions.iter().filter(|s| s.paused.is_none()) {
                let row = live_row(s, self.active);
                let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 36.0), Sense::click());
                let t = style::hover_t(ui, &resp);
                let p = ui.painter();
                if row.selected {
                    p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE);
                } else if t > 0.0 {
                    p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t * 1.4));
                }
                let icon = s.host_id.as_deref().and_then(|hid| self.vault.hosts.iter().find(|h| h.id == hid)).and_then(|h| crate::host_icons::texture(ui.ctx(), h.icon.as_deref()));
                if let Some(t) = icon {
                    crate::host_icons::paint_tile(p, Rect::from_center_size(rect.center() - vec2(4.0, 0.0), vec2(22.0, 22.0)), t, 5, style::bg_overlay());
                } else {
                    let initial = row.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                    p.text(rect.center() - vec2(4.0, 0.0), egui::Align2::CENTER_CENTER, initial, style::sb(style::TS_BODY), if row.selected { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY });
                }
                paint_mark(p, pos2(rect.right() - 9.0, rect.top() + 9.0), row.mark, now);
                if resp.on_hover_text(format!("{}\n{}", row.title, row.tip)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *nav = Some(Nav::Show(Active::Session(s.id)));
                }
            }
            ui.add_space(style::SP_8);
            if style::icon_btn(ui, Icon::ChevronRight, "Expand sidebar").clicked() {
                *nav = Some(Nav::Rail);
            }
        });
    }

    /// The foot of the sidebar: Hosts, the other vault pages as icons, the AI in use
    /// and Settings.
    fn sidebar_foot(&self, ui: &mut egui::Ui, collapsed: bool, nav: &mut Option<Nav>) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let on = |p: Page| self.active == Active::Vault && self.page == p;
        let pages = [
            (Page::Keychain, Icon::Key, "Keychain"),
            (Page::Snippets, Icon::Braces, "Snippets"),
            (Page::Forwarding, Icon::Forward, "Port forwarding"),
            (Page::KnownHosts, Icon::Shield, "Known hosts"),
            (Page::History, Icon::Clock, "History: every thread (Ctrl+Shift+H)"),
        ];
        if crate::chrome::nav_item(ui, Icon::Server, "Hosts", on(Page::Hosts), collapsed).clicked() {
            *nav = Some(Nav::Page(Page::Hosts));
        }
        let mut icons = |ui: &mut egui::Ui| {
            for (p, icon, tip) in pages {
                if foot_icon(ui, icon, tip, on(p)).clicked() {
                    *nav = Some(Nav::Page(p));
                }
            }
            if foot_icon(ui, Icon::Folder, "Files: browse a host with SFTP", self.active == Active::SftpHome).clicked() {
                *nav = Some(Nav::SftpHome);
            }
        };
        if collapsed {
            ui.vertical_centered(|ui| icons(ui));
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_space(4.0);
                icons(ui);
            });
        }
        let ai = &crate::policy::get().effective(&self.vault.settings.ai);
        let model = if ai.openai_model.trim().is_empty() { "No model set".to_string() } else { ai.openai_model.clone() };
        let agent = ai.acp_agents.iter().find(|a| a.id == ai.agent_engine).map(|a| a.name.clone()).unwrap_or_else(|| "TermAI".into());
        if crate::chrome::ai_status_row(ui, &model, collapsed).on_hover_text(format!("Chat: {model}\nAgent: {agent}\nYour own keys and agents, no subscription. Click to change.")).clicked() {
            *nav = Some(Nav::Page(Page::Settings));
        }
        if crate::chrome::nav_item(ui, Icon::Gear, "Settings", on(Page::Settings), collapsed).clicked() {
            *nav = Some(Nav::Page(Page::Settings));
        }
    }

    fn sidebar_act(&mut self, nav: Option<Nav>, ctx: &egui::Context) {
        let Some(nav) = nav else { return };
        match nav {
            Nav::Show(a) => self.active = a,
            Nav::ShowSaved(id) => {
                self.thread_sel.clear();
                self.thread_anchor = Some(id.clone());
                self.show_thread(&id, ctx);
            }
            Nav::Toggle(id) => {
                match self.thread_sel.iter().position(|x| *x == id) {
                    Some(i) => {
                        self.thread_sel.remove(i);
                    }
                    None => self.thread_sel.push(id.clone()),
                }
                self.thread_anchor = Some(id);
            }
            Nav::SetSel(ids) => self.thread_sel = ids,
            Nav::ClearSel => self.thread_sel.clear(),
            Nav::Archive(ids, on) => {
                let n = ids.len();
                self.archive_threads(&ids, on);
                let what = if n == 1 { "Thread".to_string() } else { format!("{n} threads") };
                self.toast_info(ctx, if on { format!("{what} moved to the Archive") } else { format!("{what} back in the list") });
            }
            Nav::ArchiveLive(sid) => {
                self.archive_live(sid);
                self.toast_info(ctx, "Thread closed and moved to the Archive");
            }
            Nav::ToggleArchive => self.archive_open = !self.archive_open,
            Nav::NewThread => self.new_thread_screen(),
            Nav::Close(sid) => self.close_session(sid),
            Nav::CloseFiles(sid) => {
                self.sftps.retain(|f| f.session_id != sid);
                if self.active == Active::Sftp(sid) {
                    self.active = Active::Session(sid);
                }
            }
            Nav::Reconnect(sid) => self.reconnect(sid, ctx),
            Nav::Files(sid) => self.open_sftp(sid, ctx),
            Nav::Resume(id) => self.resume_thread(&id, ctx),
            Nav::Copy(id) => self.copy_thread(&id, ctx),
            Nav::Export(id) => self.export_thread_transcript(&id, ctx),
            Nav::Delete(ids, what) => crate::pages::ask_delete_threads(ctx, ids, what),
            Nav::Rename(key, text) => self.thread_rename = Some((key, text)),
            Nav::RenameDone(key, text) => {
                self.thread_rename = None;
                self.rename_thread(key, &text);
            }
            Nav::RenameCancel => self.thread_rename = None,
            Nav::Page(p) => {
                self.active = Active::Vault;
                self.page = p;
                self.host_editor = None;
                self.key_editor = None;
                self.snippet_editor = None;
                self.forward_editor = None;
            }
            Nav::SftpHome => self.active = Active::SftpHome,
            Nav::Rail => self.sidebar_collapsed = !self.sidebar_collapsed,
        }
    }

    /// The New thread screen: what to do, where (this computer or a host, also picked
    /// with "@host" in the text), how (agent, chat or a shell command), and the latest
    /// threads to pick up again.
    pub(crate) fn new_thread_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now_s = crate::vault::now_secs();
        let mut start = false;
        let mut attach_errors: Vec<String> = vec![];
        let mut open: Option<(String, bool)> = None;
        // The AI controls set what the thread's session starts with.
        let mut ai_acts: Vec<crate::workspace::Act> = vec![];
        let ai = crate::policy::get().effective(&self.vault.settings.ai);
        let engine_name = ai.acp_agents.iter().find(|a| a.id == ai.agent_engine).map(|a| a.name.clone()).unwrap_or_else(|| "TermAI".to_string());
        let no_controls = crate::acp::Controls::default();
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(style::bg_base())).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                let width = 680.0_f32.min(ui.available_width() - style::SP_48);
                ui.add_space(((ui.available_height() - 520.0) * 0.35).max(style::SP_48));
                ui.vertical_centered(|ui| {
                    ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(width);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("What do you want to do?").size(style::TS_PAGE).sb().color(style::TEXT_PRIMARY));
                            ui.add_space(style::SP_4);
                            ui.label(RichText::new("Describe the goal and pick where it runs, or name a host with @. Shell gives you a plain terminal.").color(style::TEXT_SECONDARY));
                        });
                        ui.add_space(style::SP_20);
                        // The composer. An image pasted or files dropped go with the first message.
                        let keep = self.threads.enabled();
                        attach_errors.extend(crate::attach::add(&mut self.draft.files, crate::attach::intake(ui.ctx()), keep));
                        // The @ list: hosts to run on, and threads to mention (mentions.rs).
                        let mention_cands = if self.draft.text.contains('@') { self.mention_cands(None, true) } else { vec![] };
                        let mut mode = self.draft.mode(self.vault.settings.ai.default_agent_mode);
                        let d = &mut self.draft;
                        egui::Frame::new()
                            .fill(style::bg_elevated())
                            .stroke(style::stroke_default())
                            .corner_radius(CornerRadius::same(style::R_LG))
                            .inner_margin(egui::Margin { left: 14, right: 10, top: 12, bottom: 10 })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let hint = match mode {
                                    DraftMode::Shell => "A command to run, or leave empty for a prompt",
                                    DraftMode::Agent => "Describe the goal; the agent works on it, running commands",
                                    DraftMode::Chat => "Ask anything; it answers and suggests commands",
                                };
                                if !mention_cands.is_empty() {
                                    if let Some(p) = crate::mentions::popup(ui, &mut d.text, composer_id(), &mention_cands, &mut d.mentions) {
                                        if let crate::mentions::Target::Host(h) = p.target {
                                            d.host = Some(h);
                                        }
                                    }
                                }
                                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                                if mode != DraftMode::Shell {
                                    crate::attach::strip(ui, &mut d.files);
                                }
                                let r = ui.add(
                                    egui::TextEdit::multiline(&mut d.text)
                                        .id(composer_id())
                                        .frame(egui::Frame::new())
                                        .font(if mode == DraftMode::Shell { style::mono(style::TS_TITLE) } else { style::ui_font(style::TS_TITLE) })
                                        .hint_text(RichText::new(hint).size(style::TS_TITLE).color(style::TEXT_TERTIARY))
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter))),
                                );
                                if r.has_focus() && enter {
                                    start = true;
                                }
                                if r.changed() {
                                    // "@web-01" picks the host.
                                    let lower = d.text.to_lowercase();
                                    if let Some(h) = self.vault.hosts.iter().find(|h| lower.contains(&format!("@{}", h.title().to_lowercase()))) {
                                        d.host = Some(h.id.clone());
                                    }
                                }
                                ui.add_space(style::SP_8);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = style::SP_8;
                                    if style::segmented(ui, &mut mode, &[(DraftMode::Agent, Some(Icon::Bot), "Agent"), (DraftMode::Chat, Some(Icon::Sparkle), "Chat"), (DraftMode::Shell, Some(Icon::Terminal), "Shell")]) {
                                        d.mode = Some(mode);
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let tip = if mode == DraftMode::Shell { "Open the shell (Enter)" } else { "Start the thread (Enter)" };
                                        if crate::ai_panel::round_btn(ui, if mode == DraftMode::Shell { Icon::Terminal } else { Icon::Send }, true, tip).clicked() {
                                            start = true;
                                        }
                                        if mode != DraftMode::Shell && crate::attach::button(ui) {
                                            attach_errors.extend(crate::attach::add(&mut d.files, crate::attach::pick(), keep));
                                        }
                                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                            if mode == DraftMode::Shell {
                                                ui.label(RichText::new("Opens the shell, runs this").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                                                return;
                                            }
                                            // The same controls as the thread's AI input, before it starts.
                                            let agent = mode == DraftMode::Agent;
                                            let info = crate::ai_panel::PanelInfo { model_loads: &self.model_loads, id: 0, engine: &ai.agent_engine, engine_name: &engine_name, ai: &ai, mentions: &[] };
                                            let v = crate::ai_panel::AgentView::idle(agent, &no_controls);
                                            egui::ScrollArea::horizontal().id_salt("new_thread_ai_controls").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = style::SP_2;
                                                    if agent && ai.agent_engine != "builtin" {
                                                        crate::ai_panel::acp_controls(ui, &v, &info, &mut ai_acts);
                                                    } else {
                                                        crate::ai_panel::builtin_controls(ui, &v, &info, &mut ai_acts);
                                                    }
                                                });
                                            });
                                        });
                                    });
                                });
                            });
                        // Where it runs.
                        ui.add_space(style::SP_16);
                        ui.label(RichText::new("WHERE").sb().size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                        ui.add_space(style::SP_4);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(style::SP_4, style::SP_4);
                            let d = &mut self.draft;
                            if where_chip(ui, Icon::Terminal, "This computer", d.host.is_none()).clicked() {
                                d.host = None;
                            }
                            // Recently used hosts first, then the rest.
                            let mut hosts: Vec<&crate::vault::Host> = self.vault.hosts.iter().collect();
                            hosts.sort_by_key(|h| std::cmp::Reverse(h.last_connected.unwrap_or(0)));
                            let chosen_hidden = d.host.as_ref().is_some_and(|id| hosts.iter().skip(NEW_HOSTS).any(|h| &h.id == id));
                            for h in hosts.iter().take(NEW_HOSTS) {
                                if where_chip(ui, Icon::Server, &h.title(), d.host.as_deref() == Some(h.id.as_str())).clicked() {
                                    d.host = Some(h.id.clone());
                                }
                            }
                            if chosen_hidden {
                                if let Some(h) = hosts.iter().find(|h| d.host.as_deref() == Some(h.id.as_str())) {
                                    where_chip(ui, Icon::Server, &h.title(), true);
                                }
                            }
                            if hosts.len() > NEW_HOSTS {
                                let more = btn(Kind::Ghost, &format!("{} more", hosts.len() - NEW_HOSTS)).icon(Icon::ChevronDown).small().ui(ui);
                                style::dropdown_menu(&more, |ui| {
                                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                        for h in hosts.iter().skip(NEW_HOSTS) {
                                            if style::menu_item(ui, Some(Icon::Server), &h.title(), "", false).clicked() {
                                                d.host = Some(h.id.clone());
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                            }
                            if btn(Kind::Ghost, "Add a host").icon(Icon::Plus).small().ui(ui).clicked() {
                                open = Some((String::new(), false));
                            }
                        });
                        // Pick up where you left off.
                        let recent: Vec<&Meta> = self.threads.list.iter().filter(|m| !m.archived && self.thread_session(&m.id).is_none()).take(NEW_RECENT).collect();
                        if !recent.is_empty() {
                            ui.add_space(style::SP_24);
                            ui.label(RichText::new("PICK UP WHERE YOU LEFT OFF").sb().size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                            ui.add_space(style::SP_4);
                            egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_subtle()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 0.0;
                                for m in recent {
                                    let mut row = saved_row(m, now_s, false, false);
                                    if !m.preview.is_empty() {
                                        row.sub = format!("{} · {}", row.sub, m.preview);
                                    }
                                    let (resp, _) = thread_row(ui, &row, None, 104.0, 0.0);
                                    let r = Rect::from_min_max(pos2(resp.rect.right() - 104.0, resp.rect.top()), pos2(resp.rect.right() - 8.0, resp.rect.bottom()));
                                    let mut a = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
                                    if btn(Kind::Secondary, "Resume").icon(Icon::Play).small().ui(&mut a).clicked() {
                                        open = Some((m.id.clone(), true));
                                    } else if resp.clicked() {
                                        open = Some((m.id.clone(), false));
                                    }
                                }
                            });
                        }
                    });
                });
                ui.add_space(style::SP_32);
            });
        });
        for a in ai_acts {
            self.draft_ai_act(a, &ctx);
        }
        for e in attach_errors {
            self.toast_error(&ctx, e);
        }
        if start {
            self.start_thread(&ctx);
        }
        match open {
            Some((id, _)) if id.is_empty() => {
                self.active = Active::Vault;
                self.page = Page::Hosts;
                self.host_editor = Some((crate::vault::Host::default(), String::new(), true));
            }
            Some((id, true)) => self.resume_thread(&id, &ctx),
            Some((id, false)) => self.show_thread(&id, &ctx),
            None => {}
        }
    }
}

/// Under a paused thread's header: where it was, and Reconnect.
pub(crate) fn paused_banner(ui: &mut egui::Ui, s: &Session, choices: Option<&ReconnectChoices>, acts: &mut Vec<Act>) {
    let when = s.paused.as_ref().map(|t| crate::pages::ago(crate::vault::now_secs().saturating_sub(t.meta.updated))).unwrap_or_default();
    let place = if s.is_local { "this computer".to_string() } else { s.title.clone() };
    egui::Panel::top(("paused_banner", s.id)).frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 8 })).show(ui, |ui| {
        egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_default()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                style::icon(ui, Icon::Clock, 16.0, style::TEXT_SECONDARY);
                let text_w = (ui.available_width() - 140.0).max(120.0);
                ui.allocate_ui_with_layout(vec2(text_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(format!("Paused · last active {when} on {place}")).sb().color(style::TEXT_PRIMARY));
                    let more = if s.is_local { "The shell it used has closed" } else { "The shell on the server has ended" };
                    ui.add(egui::Label::new(RichText::new(format!("The conversation is all here. {more}; sending a message or a command reconnects and carries on.")).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    reconnect_button(ui, s.id, false, choices, |to| acts.push(to.map_or(Act::Reconnect, Act::ReconnectTo)));
                });
            });
        });
    });
}

/// What Reconnect ▾ offers an SSH thread: its host's address to change, and the other
/// saved hosts to carry it on instead.
pub(crate) struct ReconnectChoices {
    /// The host's address as it is typed in the field ("10.0.0.194", "web:2222"); None
    /// when the host is gone from the vault.
    address: Option<String>,
    /// The other hosts: id, title, user@address.
    others: Vec<(String, String, String)>,
}

impl ReconnectChoices {
    /// None when there is nowhere else to go.
    pub(crate) fn new(hosts: &[crate::vault::Host], current: Option<&str>) -> Option<Self> {
        let address = current.and_then(|id| hosts.iter().find(|h| h.id == id)).map(|h| {
            let a = h.address.trim();
            match h.port {
                22 => a.to_string(),
                p if a.contains(':') => format!("[{a}]:{p}"),
                p => format!("{a}:{p}"),
            }
        });
        let others: Vec<_> = hosts.iter().filter(|h| Some(h.id.as_str()) != current).map(|h| (h.id.clone(), h.title(), h.target())).collect();
        (address.is_some() || !others.is_empty()).then_some(ReconnectChoices { address, others })
    }
}

/// "host", "host:port", "[v6]:port" or a bare IPv6 address → (address, port).
fn parse_address(text: &str) -> Option<(String, Option<u16>)> {
    let t = text.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    if let Some(rest) = t.strip_prefix('[') {
        let (a, tail) = rest.split_once(']')?;
        let port = match tail {
            "" => None,
            _ => Some(tail.strip_prefix(':')?.parse::<u16>().ok().filter(|&p| p != 0)?),
        };
        return (!a.is_empty()).then(|| (a.to_string(), port));
    }
    match t.split_once(':') {
        // Two colons or more: a bare IPv6 address.
        Some((_, rest)) if rest.contains(':') => Some((t.to_string(), None)),
        Some((a, p)) if !a.is_empty() => Some((a.to_string(), Some(p.parse::<u16>().ok().filter(|&p| p != 0)?))),
        Some(_) => None,
        None => Some((t.to_string(), None)),
    }
}

/// Reconnect, with a ▾ beside it when there are `choices`: carry the thread on at a new
/// address (a VM that came back with another IP) or on another saved host.
/// `pick(None)` is a plain reconnect.
pub(crate) fn reconnect_button(ui: &mut egui::Ui, sid: u64, small: bool, choices: Option<&ReconnectChoices>, mut pick: impl FnMut(Option<crate::app::ReconnectTo>)) {
    use crate::app::ReconnectTo;
    let mut b = btn(Kind::Primary, "Reconnect").icon(Icon::Refresh);
    if small {
        b = b.small();
    }
    let Some(c) = choices else {
        if b.ui(ui).clicked() {
            pick(None);
        }
        return;
    };
    let (main, chev) = style::split_btn(ui, egui::Id::unique(("reconnect", sid)), b, "Reconnect at another address, or on another host");
    if main.clicked() {
        pick(None);
    }
    let pid = egui::Id::unique(("reconnect_menu", sid));
    // The address being typed and the Save switch, while the menu is open.
    let state_id = pid.with("state");
    if !egui::Popup::is_id_open(ui.ctx(), pid) {
        ui.data_mut(|d| d.remove::<(String, bool)>(state_id));
    }
    egui::Popup::menu(&chev)
        .id(pid)
        .frame(style::menu_frame())
        .gap(4.0)
        .align(egui::RectAlign::BOTTOM_END)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(addr) = &c.address {
                let stored = ui.data(|d| d.get_temp::<(String, bool)>(state_id));
                let first = stored.is_none();
                let (mut text, mut save) = stored.unwrap_or_else(|| (addr.clone(), true));
                style::menu_header(ui, "Connect at another address");
                egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 6 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    let mut out = style::field_mono(&mut text, "10.0.0.12 or host:2222").desired_width(f32::INFINITY).show(ui);
                    if first {
                        // Opened with the old address selected: typing replaces it.
                        out.response.request_focus();
                        out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
                        out.state.store(ui.ctx(), out.response.id);
                    }
                    let enter = out.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    style::toggle(ui, &mut save, "Save as this host's address");
                    let parsed = parse_address(&text);
                    let go = btn(Kind::Primary, "Connect").enabled(parsed.is_some()).ui(ui).clicked() || enter;
                    if let (true, Some((address, port))) = (go, parsed) {
                        pick(Some(ReconnectTo::Address { address, port, save }));
                        ui.close();
                    }
                });
                ui.data_mut(|d| d.insert_temp(state_id, (text, save)));
            }
            if !c.others.is_empty() {
                if c.address.is_some() {
                    style::menu_separator(ui);
                }
                style::menu_header(ui, "Or move the thread to another host");
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for (id, title, target) in &c.others {
                        if style::menu_item(ui, Some(Icon::Server), title, target, false).clicked() {
                            pick(Some(ReconnectTo::Host(id.clone())));
                            ui.close();
                        }
                    }
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reconnect_addresses() {
        let p = |s: &str| parse_address(s);
        assert_eq!(p(" 192.168.1.192 "), Some(("192.168.1.192".into(), None)));
        assert_eq!(p("vm.lan:2222"), Some(("vm.lan".into(), Some(2222))));
        assert_eq!(p("fe80::1"), Some(("fe80::1".into(), None)));
        assert_eq!(p("[fe80::1]:2200"), Some(("fe80::1".into(), Some(2200))));
        assert_eq!(p("[fe80::1]"), Some(("fe80::1".into(), None)));
        for bad in ["", "  ", "a b", "host:", "host:0", "host:99999", ":22", "[]:22", "[::1]x"] {
            assert_eq!(p(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn sidebar_row_actions_cover_live_saved_and_archived() {
        assert_eq!(row_action(&Key::Live(1), false), RowAction { icon: Icon::Close, tip: "Close and archive this thread" });
        assert_eq!(row_action(&Key::Saved("t1".into()), false), RowAction { icon: Icon::Vault, tip: "Archive this thread" });
        assert_eq!(row_action(&Key::Saved("t1".into()), true), RowAction { icon: Icon::Vault, tip: "Unarchive this thread" });
    }

    #[test]
    fn saved_row_hover_button_can_be_clicked_without_selecting_row() {
        let ctx = egui::Context::default();
        let row = Row {
            key: Key::Saved("t1".into()),
            title: "ping google.com -t".into(),
            sub: "Local · powershell".into(),
            meta: "10h".into(),
            mark: Mark::Paused,
            selected: false,
            checked: false,
            tip: "Local · shell only · 10h ago".into(),
        };
        let action = Some(row_action(&row.key, false));
        let mut row_rect = Rect::NOTHING;

        let run = |events: Vec<egui::Event>, row_rect: &mut Rect| -> (bool, bool) {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(264.0, 200.0))),
                events,
                ..Default::default()
            };
            input.time = Some(1.0);
            let mut clicked_row = false;
            let mut clicked_act = false;
            let mut out = ctx.run_ui(input, |ui| {
                egui::Panel::left("test_sidebar").exact_size(264.0).show(ui, |ui| {
                    let (resp, act) = thread_row(ui, &row, action, 0.0, 1.0);
                    *row_rect = resp.rect;
                    clicked_row = resp.clicked();
                    clicked_act = act;
                });
            });
            out.textures_delta.clear();
            (clicked_row, clicked_act)
        };

        // Frame 1: lay out row.
        let _ = run(vec![], &mut row_rect);
        let btn_pos = pos2(row_rect.right() - 15.0, row_rect.center().y);

        // Frame 2: hover over the row's action button area so it appears.
        let (r, a) = run(vec![egui::Event::PointerMoved(btn_pos)], &mut row_rect);
        assert!(!r && !a);

        // Frame 3: press and release on the action button.
        let _ = run(
            vec![
                egui::Event::PointerMoved(btn_pos),
                egui::Event::PointerButton { pos: btn_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
            ],
            &mut row_rect,
        );
        let (r, a) = run(
            vec![
                egui::Event::PointerMoved(btn_pos),
                egui::Event::PointerButton { pos: btn_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() },
            ],
            &mut row_rect,
        );
        assert!(a, "clicking the right-edge hover button on a saved row should trigger its archive action");
        assert!(!r, "clicking the action button should not also count as clicking the row");
    }
}
