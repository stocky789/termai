//! Interface zoom and terminal font size: the two zooms, their shortcuts and
//! Ctrl+wheel, the floating zoom HUD and the title-bar chip with its popover.
//!
//! * Interface zoom (`Settings::ui_scale`) scales the whole app through egui's zoom
//!   factor. It is applied once per frame from `App::ui` before anything is drawn,
//!   and on the very first frame through `App::new`.
//! * Terminal font size (`Settings::font_size`) sizes the terminal grid, the pinned
//!   input editor and the command blocks.
//!
//! Anything can ask for a change with [`request`]; the app applies it at the start
//! or end of the frame, so menus, the palette, the HUD and Settings all share one path.

use eframe::egui::{self, pos2, vec2, CornerRadius, Event, Key, Modifiers, MouseWheelUnit, Rect, RichText, Sense, Stroke};

use crate::app::App;
use crate::style::{self, btn, Icon, Kind, RichExt};

/// Interface zoom steps, as browsers offer them.
pub const UI_STEPS: [f32; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
/// The quick choices in Settings › Appearance.
pub const UI_PRESETS: [f32; 5] = [0.9, 1.0, 1.1, 1.25, 1.5];
pub const UI_MIN: f32 = 0.5;
pub const UI_MAX: f32 = 3.0;
pub const FONT_MIN: f32 = 8.0;
pub const FONT_MAX: f32 = 40.0;
pub const FONT_DEFAULT: f32 = style::TS_TERM;
/// How long the HUD stays after the last change (it stays while hovered).
const HUD_SECS: f64 = 1.5;

/// Which of the two zooms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Ui,
    Term,
}

/// A zoom change asked for by a shortcut, menu, palette entry, HUD or popover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zoom {
    In(Target),
    Out(Target),
    Reset(Target),
    Set(Target, f32),
}

/// Per-app zoom state (lives in `App::zoom`).
#[derive(Default)]
pub struct ZoomState {
    /// The HUD: what it shows and when it was last changed or hovered.
    hud: Option<(Target, f64)>,
    /// Values seen at the end of the last frame (to notice changes from anywhere).
    seen: Option<(f32, f32)>,
    /// Ctrl+wheel notches not yet turned into a step.
    wheel: f32,
}

pub fn clamp_ui(z: f32) -> f32 {
    if z.is_finite() {
        z.clamp(UI_MIN, UI_MAX)
    } else {
        1.0
    }
}

pub fn clamp_font(f: f32) -> f32 {
    if f.is_finite() {
        f.round().clamp(FONT_MIN, FONT_MAX)
    } else {
        FONT_DEFAULT
    }
}

/// The next interface zoom step above (`up`) or below the current value.
pub fn ui_step(cur: f32, up: bool) -> f32 {
    if up {
        UI_STEPS.iter().copied().find(|s| *s > cur + 0.004).unwrap_or(UI_MAX)
    } else {
        UI_STEPS.iter().rev().copied().find(|s| *s < cur - 0.004).unwrap_or(UI_MIN)
    }
}

/// "125%".
pub fn pct(z: f32) -> String {
    format!("{}%", (z * 100.0).round() as i32)
}

fn is_default(t: Target, v: f32) -> bool {
    match t {
        Target::Ui => (v - 1.0).abs() < 0.004,
        Target::Term => (v - FONT_DEFAULT).abs() < 0.5,
    }
}

fn queue_id() -> egui::Id {
    egui::Id::unique("termai_zoom_requests")
}

/// Asks for a zoom change (applied by the app this frame or the next).
pub fn request(ctx: &egui::Context, z: Zoom) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Zoom>>(queue_id()).push(z));
}

fn term_rect_id() -> egui::Id {
    egui::Id::unique("termai_zoom_term_rect")
}

/// The terminal records where it is each frame, so Ctrl+wheel over it changes the font.
pub fn note_terminal(ctx: &egui::Context, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(term_rect_id(), (rect, pass)));
}

/// Applies one change to the settings.
fn apply(st: &mut crate::vault::Settings, z: Zoom) {
    match z {
        Zoom::In(Target::Ui) => st.ui_scale = ui_step(st.ui_scale, true),
        Zoom::Out(Target::Ui) => st.ui_scale = ui_step(st.ui_scale, false),
        Zoom::Reset(Target::Ui) => st.ui_scale = 1.0,
        Zoom::Set(Target::Ui, v) => st.ui_scale = clamp_ui(v),
        Zoom::In(Target::Term) => st.font_size = clamp_font(st.font_size + 1.0),
        Zoom::Out(Target::Term) => st.font_size = clamp_font(st.font_size - 1.0),
        Zoom::Reset(Target::Term) => st.font_size = FONT_DEFAULT,
        Zoom::Set(Target::Term, v) => st.font_size = clamp_font(v),
    }
}

/// Shortcuts: Ctrl+= / Ctrl++ / numpad + zoom in, Ctrl+- out, Ctrl+0 resets; with Alt
/// they change the terminal font instead. They are consumed here, before any widget
/// or the terminal sees them, so they work in text fields and never reach the shell.
fn keys(ctx: &egui::Context) -> Vec<Zoom> {
    let mut out = vec![];
    ctx.input_mut(|i| {
        let ca = Modifiers::COMMAND | Modifiers::ALT;
        // Ctrl+Alt first: plain Ctrl matching ignores an extra Alt.
        for (m, t) in [(ca, Target::Term), (Modifiers::COMMAND, Target::Ui)] {
            let n = i.count_and_consume_key(m, Key::Equals) + i.count_and_consume_key(m, Key::Plus);
            out.extend(std::iter::repeat_n(Zoom::In(t), n));
            let n = i.count_and_consume_key(m, Key::Minus);
            out.extend(std::iter::repeat_n(Zoom::Out(t), n));
            if i.count_and_consume_key(m, Key::Num0) > 0 {
                out.push(Zoom::Reset(t));
            }
        }
    });
    out
}

impl App {
    /// Start of every frame, before anything is drawn: zoom shortcuts, Ctrl+wheel,
    /// queued requests; then the zoom factor for this frame.
    pub fn zoom_begin(&mut self, ctx: &egui::Context) {
        let mut zs = keys(ctx);
        zs.extend(self.zoom_wheel(ctx));
        self.zoom_settle(ctx, zs);
    }

    /// End of every frame: requests made while drawing, change detection (HUD, save)
    /// and the HUD itself.
    pub fn zoom_end(&mut self, ctx: &egui::Context) {
        self.zoom_settle(ctx, vec![]);
        self.zoom_hud(ctx);
    }

    fn zoom_settle(&mut self, ctx: &egui::Context, mut zs: Vec<Zoom>) {
        zs.extend(ctx.data_mut(|d| d.remove_temp::<Vec<Zoom>>(queue_id())).unwrap_or_default());
        let st = &mut self.vault.settings;
        for z in zs {
            apply(st, z);
        }
        // Old or hand-edited vaults may hold anything.
        st.ui_scale = clamp_ui(st.ui_scale);
        st.font_size = clamp_font(st.font_size);
        let now = (st.ui_scale, st.font_size);
        if (ctx.zoom_factor() - now.0).abs() > 1e-4 {
            ctx.set_zoom_factor(now.0);
        }
        match self.zoom.seen {
            Some(seen) if seen != now => {
                let t = if seen.0 != now.0 { Target::Ui } else { Target::Term };
                self.zoom.hud = Some((t, ctx.input(|i| i.time)));
                self.mark_dirty(ctx);
            }
            _ => {}
        }
        self.zoom.seen = Some(now);
    }

    /// Ctrl+wheel: over the terminal it changes the font, anywhere else the interface.
    /// Whole wheel notches make one step each (smooth touchpads add up to one).
    fn zoom_wheel(&mut self, ctx: &egui::Context) -> Vec<Zoom> {
        let (delta, held) = ctx.input(|i| {
            let mut d = 0.0;
            for e in &i.events {
                match e {
                    Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.command => {
                        d += match unit {
                            MouseWheelUnit::Point => delta.y / 50.0,
                            MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y,
                        };
                    }
                    // Touchpad pinch.
                    Event::Zoom(f) if *f > 0.0 => d += f.ln() / 0.15,
                    _ => {}
                }
            }
            (d, i.modifiers.command)
        });
        if !held {
            self.zoom.wheel = 0.0;
        }
        self.zoom.wheel += delta;
        if self.zoom.wheel.abs() < 1.0 {
            return vec![];
        }
        let pos = ctx.pointer_hover_pos();
        let over_term = ctx.data(|d| d.get_temp::<(Rect, u64)>(term_rect_id())).is_some_and(|(r, pass)| {
            pass + 1 >= ctx.cumulative_pass_nr()
                && pos.is_some_and(|p| r.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background))
        });
        let t = if over_term { Target::Term } else { Target::Ui };
        let mut out = vec![];
        while self.zoom.wheel >= 1.0 {
            self.zoom.wheel -= 1.0;
            out.push(Zoom::In(t));
        }
        while self.zoom.wheel <= -1.0 {
            self.zoom.wheel += 1.0;
            out.push(Zoom::Out(t));
        }
        out
    }

    /// The floating zoom HUD near the top centre, like a browser's: value, −, + and
    /// Reset. Hides itself about 1.5 s after the last change unless hovered.
    fn zoom_hud(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.demo_open.as_deref() == Some("zoom-hud") {
            self.zoom.hud = Some((Target::Ui, now - 0.5));
        }
        let Some((t, at)) = self.zoom.hud else { return };
        let age = now - at;
        if age > HUD_SECS {
            self.zoom.hud = None;
            return;
        }
        let appear = (age / 0.12).clamp(0.0, 1.0) as f32;
        let fade = ((HUD_SECS - age) / 0.25).clamp(0.0, 1.0) as f32;
        let st = &self.vault.settings;
        let (label, value) = match t {
            Target::Ui => ("Interface", pct(st.ui_scale)),
            Target::Term => ("Terminal font", format!("{} px", st.font_size as i32)),
        };
        let v = if t == Target::Ui { st.ui_scale } else { st.font_size };
        let (can_out, can_in) = match t {
            Target::Ui => (v > UI_MIN + 0.004, v < UI_MAX - 0.004),
            Target::Term => (v > FONT_MIN, v < FONT_MAX),
        };
        let screen = ctx.content_rect();
        let top = screen.top() + style::H_TITLEBAR + style::SP_8 - (1.0 - appear) * 6.0;
        let resp = egui::Area::new(egui::Id::unique("termai_zoom_hud"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, [0.0, top - screen.top()])
            .show(ctx, |ui| {
                ui.set_opacity(appear.min(fade));
                style::menu_frame().inner_margin(egui::Margin { left: 12, right: 6, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = style::SP_4;
                        style::icon(ui, if t == Target::Ui { Icon::ZoomIn } else { Icon::TextSize }, 14.0, style::TEXT_TERTIARY);
                        ui.add_space(style::SP_2);
                        ui.label(RichText::new(label).size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                        ui.add_sized([56.0, style::H_COMPACT], egui::Label::new(RichText::new(value).sb().size(style::TS_BODY).color(style::TEXT_PRIMARY)));
                        if btn(Kind::Ghost, "").icon(Icon::Minus).small().enabled(can_out).tip("Smaller").ui(ui).clicked() {
                            request(ui.ctx(), Zoom::Out(t));
                        }
                        if btn(Kind::Ghost, "").icon(Icon::Plus).small().enabled(can_in).tip("Bigger").ui(ui).clicked() {
                            request(ui.ctx(), Zoom::In(t));
                        }
                        style::divider_v(ui, 16.0);
                        if btn(Kind::Ghost, "Reset").small().enabled(!is_default(t, v)).ui(ui).clicked() {
                            request(ui.ctx(), Zoom::Reset(t));
                        }
                    });
                });
            });
        if resp.response.contains_pointer() {
            // Hovering holds it open.
            self.zoom.hud = Some((t, at.max(now - 0.3)));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }

    /// The quiet "125%" chip in the title bar (shown when the interface zoom isn't
    /// 100 %); its popover has − / value / + and Reset for both zooms.
    pub fn zoom_chip(&mut self, ui: &mut egui::Ui) {
        let z = self.vault.settings.ui_scale;
        let id = egui::Id::unique("termai_zoom_chip_popup");
        let demo = self.demo_open.as_deref() == Some("zoom-chip");
        if is_default(Target::Ui, z) && !demo && !egui::Popup::is_id_open(ui.ctx(), id) {
            return;
        }
        let text = pct(z);
        let g = ui.painter().layout_no_wrap(text.clone(), style::sb(style::TS_SMALL), style::TEXT_TERTIARY);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, style::H_COMPACT), Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        let t = if open { 1.0 } else { style::hover_t(ui, &resp) };
        let p = ui.painter();
        let cr = CornerRadius::same(style::R_SM);
        p.rect_filled(rect, cr, style::BG_HOVER.gamma_multiply(0.6 + 0.8 * t));
        p.rect_stroke(rect, cr, Stroke::new(1.0, style::mix(style::border_subtle(), style::border_default(), t)), egui::StrokeKind::Inside);
        let fg = style::mix(style::TEXT_TERTIARY, style::TEXT_PRIMARY, t);
        style::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(12.0, 12.0)), Icon::ZoomIn, fg);
        p.galley_with_override_text_color(pos2(rect.left() + 23.0, (rect.center().y - g.size().y / 2.0).round()), g, fg);
        style::focus_ring(ui, &resp, rect, style::R_SM);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Zoom {text}")));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = if open { resp } else { resp.on_hover_text("Interface zoom (Ctrl+= / Ctrl+- / Ctrl+0)") };
        if demo && self.frames == 2 {
            egui::Popup::open_id(ui.ctx(), id);
        }
        let ui_scale = z;
        let font = self.vault.settings.font_size;
        egui::Popup::menu(&resp)
            .id(id)
            .frame(style::menu_frame().inner_margin(egui::Margin::same(10)))
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| zoom_panel(ui, ui_scale, font));
    }
}

/// − / value / + and Reset for both zooms (the chip's popover).
pub fn zoom_panel(ui: &mut egui::Ui, ui_scale: f32, font: f32) {
    ui.set_width(276.0);
    ui.spacing_mut().item_spacing.y = style::SP_4;
    for t in [Target::Ui, Target::Term] {
        let (title, keys, value, v) = match t {
            Target::Ui => ("Interface zoom", "Ctrl+= / Ctrl+- / Ctrl+0", pct(ui_scale), ui_scale),
            Target::Term => ("Terminal font", "Ctrl+Alt+= / - / 0", format!("{} px", font as i32), font),
        };
        if t == Target::Term {
            ui.add_space(style::SP_4);
            style::menu_separator(ui);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).sb().size(style::TS_SMALL).color(style::TEXT_SECONDARY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(keys).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            });
        });
        if let Some(z) = step_row(ui, t, &value, v) {
            request(ui.ctx(), z);
        }
    }
}

/// "−  value  +   Reset" for one zoom; returns the change asked for.
pub fn step_row(ui: &mut egui::Ui, t: Target, value: &str, v: f32) -> Option<Zoom> {
    let (can_out, can_in) = match t {
        Target::Ui => (v > UI_MIN + 0.004, v < UI_MAX - 0.004),
        Target::Term => (v > FONT_MIN, v < FONT_MAX),
    };
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = style::SP_4;
        let what = if t == Target::Ui { "interface" } else { "terminal font" };
        if btn(Kind::Secondary, "").icon(Icon::Minus).enabled(can_out).tip(if t == Target::Ui { "Zoom out" } else { "Smaller terminal font" }).ui(ui).clicked() {
            out = Some(Zoom::Out(t));
        }
        let r = ui.add_sized([64.0, style::H_CONTROL], egui::Label::new(RichText::new(value).sb().color(style::TEXT_PRIMARY)));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{what} {value}")));
        if btn(Kind::Secondary, "").icon(Icon::Plus).enabled(can_in).tip(if t == Target::Ui { "Zoom in" } else { "Larger terminal font" }).ui(ui).clicked() {
            out = Some(Zoom::In(t));
        }
        ui.add_space(style::SP_4);
        if btn(Kind::Ghost, "Reset").icon(Icon::Refresh).small().enabled(!is_default(t, v)).ui(ui).clicked() {
            out = Some(Zoom::Reset(t));
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_steps_walk_the_list() {
        assert_eq!(ui_step(1.0, true), 1.1);
        assert_eq!(ui_step(1.0, false), 0.9);
        assert_eq!(ui_step(0.5, false), 0.5);
        assert_eq!(ui_step(3.0, true), 3.0);
        // Off-list values go to the neighbouring step.
        assert_eq!(ui_step(1.3, true), 1.5);
        assert_eq!(ui_step(1.3, false), 1.25);
        assert_eq!(ui_step(0.67, true), 0.75);
    }

    #[test]
    fn apply_clamps() {
        let mut st = crate::vault::Settings { font_size: 40.0, ..Default::default() };
        apply(&mut st, Zoom::In(Target::Term));
        assert_eq!(st.font_size, 40.0);
        apply(&mut st, Zoom::Set(Target::Term, 2.0));
        assert_eq!(st.font_size, FONT_MIN);
        apply(&mut st, Zoom::Reset(Target::Term));
        assert_eq!(st.font_size, 14.0);
        apply(&mut st, Zoom::Set(Target::Ui, 9.0));
        assert_eq!(st.ui_scale, UI_MAX);
        apply(&mut st, Zoom::Reset(Target::Ui));
        assert_eq!(st.ui_scale, 1.0);
        assert_eq!(clamp_ui(f32::NAN), 1.0);
    }
}
