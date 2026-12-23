//! The secure credential card (credentials.rs holds its model, cred_app.rs what it
//! does): a key badge and title, the program's prompt in muted mono, a masked field
//! (show/hide eye) or a plain one for usernames and codes, "Use saved password", the
//! "Remember for this host" switch, and Submit / Cancel / Type in terminal instead.
//!
//! What is typed lives only in the field's own buffer (`Secret`, zeroed when it is
//! taken or dropped). The field's undo history is cleared every frame and its state
//! removed when the card closes, so egui keeps no copy.

use eframe::egui::{self, pos2, vec2, CornerRadius, Key, Rect, RichText, Sense, Stroke};

use crate::cred_app::CredAct;
use crate::credentials::{Card, Kind, SECRET_CHARS};
use crate::style::{self as st, btn, Icon, Kind as BtnKind};
use crate::workspace::Act;

/// The text field of a card's `i`-th field.
pub fn field_id(sid: u64, card: u64, i: usize) -> egui::Id {
    egui::Id::unique(("cred_field", sid, card, i))
}

/// Forgets every field's egui state (cursor, undo history) of a card.
pub fn forget_fields(ctx: &egui::Context, sid: u64, card: &Card) {
    for i in 0..card.fields.len().max(1) + 1 {
        let id = field_id(sid, card.id, i);
        ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
    }
}

fn hint(kind: Kind) -> &'static str {
    match kind {
        Kind::Password => "Password",
        Kind::Passphrase => "Passphrase",
        Kind::Username => "Username",
        Kind::Otp => "Code",
        Kind::Token => "Token",
        Kind::Other => "Secret",
    }
}

/// Field width cap: a password needs no more.
const FIELD_MAX_W: f32 = 420.0;
/// The key badge (and the header row's height).
const BADGE: f32 = 22.0;
/// The eye button in a masked field.
const EYE: f32 = 24.0;

/// The card's content (inside the timeline's card frame or the bar's dock row).
/// `live`: drawn for real (else measured: nothing is focused or clicked).
///
/// Rhythm (no implicit item spacing, every gap is a token): header · 4 · prompt ·
/// 12 · fields (8 apart) · 8 · saved / remember (8 apart) · 16 · buttons · 12 · footer.
pub fn card(ui: &mut egui::Ui, sid: u64, c: &mut Card, live: bool, acts: &mut Vec<Act>) {
    let ctx = ui.ctx().clone();
    let now = ui.input(|i| i.time);
    ui.spacing_mut().item_spacing = vec2(st::SP_8, 0.0);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);

    header(ui, &c.title);
    if !c.prompt.trim().is_empty() {
        ui.add_space(st::SP_4);
        ui.add(egui::Label::new(RichText::new(c.prompt.trim()).font(st::mono(st::TS_SMALL)).color(st::TEXT_TERTIARY)).wrap());
    }
    if let Some(e) = &c.error {
        ui.add_space(st::SP_4);
        row(ui, st::H_COMPACT - 4.0, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            st::icon(ui, Icon::Warning, 12.0, st::WARNING);
            ui.label(RichText::new(e).size(st::TS_SMALL).color(st::WARNING));
        });
    }
    ui.add_space(st::SP_12);

    // A username was typed: the same card waits for the password prompt that follows.
    if c.awaiting.is_some() {
        row(ui, st::H_CONTROL, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            crate::ai_panel::spinner(ui.painter(), r.center(), 5.0, st::ACCENT_FG, now);
            ui.label(RichText::new("Waiting for the next prompt…").size(st::TS_SMALL).color(st::TEXT_SECONDARY));
        });
        if live {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        ui.add_space(st::SP_12);
        footer(ui, c);
        return;
    }

    // The fields: the current one (typing), or all of them (collecting).
    let range = c.visible();
    let last = range.end.saturating_sub(1);
    let mut submit = false;
    let mut focus_next: Option<usize> = None;
    // Asked for until the field really has the keyboard (a pane switch in the same
    // frames could take it away again).
    let want_focus = live && c.focus;
    let mut got_focus = false;
    // The field to type in first: collecting, the first empty one.
    let focus_at = if c.collect { range.clone().find(|&i| c.fields[i].value.is_empty()).unwrap_or(range.start) } else { c.step };
    for i in range.clone() {
        let id = if live { field_id(sid, c.id, i) } else { field_id(sid, c.id, i).with("measure") };
        let kind = c.fields[i].kind;
        if c.collect {
            if i > range.start {
                ui.add_space(st::SP_8);
            }
            ui.label(RichText::new(&c.fields[i].label).size(st::TS_SMALL).color(st::TEXT_SECONDARY));
            ui.add_space(st::SP_4);
        }
        let masked = kind.masked() && !c.show;
        let focused = ctx.memory(|m| m.has_focus(id));
        let w = ui.available_width().min(FIELD_MAX_W);
        let (rect, bg) = ui.allocate_exact_size(vec2(w, st::H_CONTROL), Sense::click());
        let stroke = if focused { st::ACCENT_FG.gamma_multiply(0.8) } else if bg.hovered() { st::border_strong() } else { st::border_default() };
        ui.painter().rect(rect, CornerRadius::same(st::R_SM), st::bg_input(), Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
        // The text sits on the field's centre line, as does the eye.
        let font = st::mono(st::TS_BODY);
        let line_h = ui.fonts_mut(|f| f.row_height(&font));
        let eye_w = if kind.masked() { EYE + 2.0 } else { 0.0 };
        let text_rect = Rect::from_min_max(pos2(rect.left() + 10.0, rect.center().y - line_h / 2.0), pos2(rect.right() - 6.0 - eye_w, rect.center().y + line_h / 2.0));
        if c.fields[i].value.is_empty() {
            ui.painter().text(pos2(text_rect.left(), rect.center().y), egui::Align2::LEFT_CENTER, hint(kind), st::ui_font(st::TS_BODY), st::TEXT_DISABLED);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("cred_text", i)).max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let te = egui::TextEdit::singleline(c.fields[i].value.buf())
            .id(id)
            .password(masked)
            .frame(egui::Frame::new())
            .font(font)
            .text_color(st::TEXT_PRIMARY)
            .char_limit(SECRET_CHARS)
            .desired_width(text_rect.width())
            .margin(vec2(0.0, 0.0));
        let r = child.add_enabled(live, te);
        // A click on the field's padding types in it too.
        if live && bg.clicked() {
            r.request_focus();
        }
        if want_focus && i == focus_at {
            if r.has_focus() {
                got_focus = true;
            } else {
                r.request_focus();
            }
        }
        // (A one-line field lets go of the keyboard on Enter.)
        if live && (r.has_focus() || r.lost_focus()) && ui.input(|inp| inp.key_pressed(Key::Enter)) {
            if c.collect && i < last {
                focus_next = Some(i + 1);
            } else {
                submit = true;
            }
        }
        // Keep no undo history of what is typed (egui keeps copies there).
        if let Some(mut s) = egui::TextEdit::load_state(&ctx, id) {
            s.clear_undoer();
            s.store(&ctx, id);
        }
        if kind.masked() {
            let er = Rect::from_center_size(pos2(rect.right() - 4.0 - EYE / 2.0, rect.center().y), vec2(EYE, EYE - 2.0));
            let resp = ui.interact(er, id.with("eye"), Sense::click());
            let t = st::hover_t(ui, &resp);
            if t > 0.0 {
                ui.painter().rect_filled(er, CornerRadius::same(st::R_XS), st::BG_HOVER.gamma_multiply(t));
            }
            let icon = if c.show { Icon::EyeOff } else { Icon::Eye };
            st::paint_icon(ui.painter(), Rect::from_center_size(er.center(), vec2(14.0, 14.0)), icon, st::mix(st::TEXT_TERTIARY, st::TEXT_PRIMARY, t));
            let tip = if c.show { "Hide" } else { "Show what you typed" };
            if live && resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                c.show = !c.show;
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
    }
    if got_focus {
        c.focus = false;
    }
    if let Some(n) = focus_next {
        ctx.memory_mut(|m| m.request_focus(field_id(sid, c.id, n)));
    }

    // A saved value for this prompt (keychain).
    if let Some(saved) = c.saved.clone().filter(|_| !c.collect) {
        ui.add_space(st::SP_8);
        if saved_chip(ui, &saved.label) && live {
            acts.push(Act::Cred(CredAct::UseSaved));
        }
    }
    if c.remember_as.is_some() {
        ui.add_space(st::SP_8);
        row(ui, st::H_COMPACT, |ui| {
            let mut on = c.remember;
            let r = st::toggle(ui, &mut on, "");
            if live && r.changed() {
                c.remember = on;
            }
            ui.label(RichText::new("Remember for this host").size(st::TS_SMALL).color(st::TEXT_SECONDARY));
            if c.remember {
                ui.label(RichText::new("·  Saved in your system keychain").size(st::TS_MICRO).color(st::TEXT_TERTIARY));
            }
        });
    }

    ui.add_space(st::SP_16);
    let ready = c.ready();
    row(ui, st::H_COMPACT, |ui| {
        let label = if c.collect { "Continue" } else { "Submit" };
        if btn(BtnKind::Primary, label).small().enabled(ready).ui(ui).clicked() && live {
            submit = true;
        }
        let cancel_tip = if c.collect { "Don't give these to the agent" } else { "Don't answer: stops the program (Ctrl+C)" };
        if btn(BtnKind::Ghost, "Cancel").small().tip(cancel_tip).ui(ui).clicked() && live {
            acts.push(Act::Cred(CredAct::Cancel));
        }
        if ready {
            ui.add_space(st::SP_4);
            st::kbd(ui, "Enter");
            ui.label(RichText::new(if c.collect { "to continue" } else { "to submit" }).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
        }
        let hidden_job = matches!(&c.deliver, crate::credentials::Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst));
        if !c.collect && !hidden_job {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if text_link(ui, "Type in terminal instead") && live {
                    acts.push(Act::Cred(CredAct::Terminal));
                }
            });
        }
    });
    if submit && ready && live {
        acts.push(Act::Cred(CredAct::Submit));
    }
    ui.add_space(st::SP_12);
    footer(ui, c);
}

/// The header: key badge, the title beside it and "Secure input" at the right, all on
/// the badge's centre line.
fn header(ui: &mut egui::Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BADGE), Sense::hover());
    let p = ui.painter();
    let badge = Rect::from_min_size(rect.min, vec2(BADGE, BADGE));
    p.rect_filled(badge, CornerRadius::same(st::R_SM), st::accent_soft_bg());
    st::paint_icon(p, Rect::from_center_size(badge.center(), vec2(13.0, 13.0)), Icon::Key, st::ACCENT_FG);
    let cy = rect.center().y;
    // Right: lock and "Secure input".
    let sf = st::ui_font(st::TS_MICRO);
    let sg = p.layout_no_wrap("Secure input".into(), sf, st::TEXT_TERTIARY);
    let sx = rect.right() - sg.size().x;
    let sw = sg.size().x + 16.0;
    p.galley(pos2(sx, cy - sg.size().y / 2.0), sg, st::TEXT_TERTIARY);
    st::paint_icon(p, Rect::from_center_size(pos2(sx - 10.0, cy), vec2(12.0, 12.0)), Icon::Lock, st::TEXT_TERTIARY);
    // The title, cut to the room between them.
    let tf = st::sb(st::TS_BODY);
    let room = (rect.width() - BADGE - st::SP_8 - sw - st::SP_16).max(40.0);
    let shown = st::elide(ui, title, tf.clone(), room);
    let p = ui.painter();
    let tg = p.layout_no_wrap(shown, tf, st::TEXT_PRIMARY);
    p.galley(pos2(badge.right() + st::SP_8, cy - tg.size().y / 2.0), tg, st::TEXT_PRIMARY);
}

/// A row `h` tall whose items sit on its centre line.
fn row(ui: &mut egui::Ui, h: f32, add: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(h);
        ui.spacing_mut().item_spacing.x = st::SP_8;
        add(ui);
    });
}

/// The reassurance line at the card's bottom.
fn footer(ui: &mut egui::Ui, c: &Card) {
    let text = if c.collect {
        "Kept in memory for this task only. The AI gets a handle, never what you typed."
    } else if c.current_kind() == Kind::Username {
        "Typed straight into the program."
    } else {
        "Typed straight into the program. The AI never sees it."
    };
    row(ui, 16.0, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        st::icon(ui, Icon::Shield, 11.0, st::TEXT_TERTIARY);
        ui.label(RichText::new(text).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
    });
}

/// "Use saved password for deploy@web-01" (key icon, accent outline on hover).
fn saved_chip(ui: &mut egui::Ui, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_string(), st::sb(st::TS_SMALL), st::TEXT_PRIMARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 36.0, st::H_COMPACT), Sense::click());
    let t = st::hover_t(ui, &resp);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(st::R_SM), st::mix(st::accent_soft_bg(), st::mix(st::accent_soft_bg(), st::ACCENT_FILL, 0.25), t));
    p.rect_stroke(rect, CornerRadius::same(st::R_SM), Stroke::new(1.0, st::ACCENT_FG.gamma_multiply(0.35 + 0.4 * t)), egui::StrokeKind::Inside);
    st::paint_icon(p, Rect::from_min_size(pos2(rect.left() + 9.0, rect.center().y - 7.0), vec2(14.0, 14.0)), Icon::Key, st::ACCENT_FG);
    p.galley(pos2(rect.left() + 28.0, rect.center().y - g.size().y / 2.0), g, st::TEXT_PRIMARY);
    st::focus_ring(ui, &resp, rect, st::R_SM);
    resp.on_hover_text("Types the password saved in your system keychain").on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A quiet text link.
fn text_link(ui: &mut egui::Ui, text: &str) -> bool {
    let g = ui.painter().layout_no_wrap(text.to_string(), st::ui_font(st::TS_SMALL), st::TEXT_TERTIARY);
    // As tall as the buttons beside it, the text on their centre line.
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, st::H_COMPACT), Sense::click());
    let t = st::hover_t(ui, &resp);
    let at = pos2(rect.left() + 4.0, rect.center().y - g.size().y / 2.0);
    ui.painter().galley_with_override_text_color(at, g, st::mix(st::TEXT_TERTIARY, st::TEXT_PRIMARY, t));
    resp.on_hover_text("Close this and type into the terminal yourself").on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
