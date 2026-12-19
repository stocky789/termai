//! Custom window chrome (CH-1, CH-2): on Windows and Linux the native title bar is removed
//! and the app's own top bar becomes the title bar. This module provides the
//! pieces: a drag region (with double-click to maximise), minimise / maximise /
//! close caption buttons, edge-and-corner resizing, and the window icon.
//! Elsewhere the native decorations stay (macOS keeps its traffic lights).

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, CursorIcon, Rect, ResizeDirection, Sense, Stroke, ViewportCommand};

use crate::style;

/// True when the app draws its own title bar (native decorations off).
pub const CUSTOM_TITLE_BAR: bool = cfg!(any(windows, target_os = "linux"));

/// Width of one caption button (Windows 11 uses 46 px).
const CAPTION_W: f32 = 46.0;
/// Thickness of the invisible resize border.
const EDGE: f32 = 5.0;

fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false))
}

/// Makes the empty parts of `rect` drag the window; double-click toggles maximise.
/// Call this *before* adding the bar's widgets so they keep priority over it.
pub fn drag_region(ui: &mut egui::Ui, rect: Rect) {
    if !CUSTOM_TITLE_BAR {
        return;
    }
    let resp = ui.interact(rect, ui.scope_id().with("window_drag"), Sense::click_and_drag());
    if resp.double_clicked() {
        let max = is_maximized(ui.ctx());
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
    } else if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Draws minimise, maximise/restore and close buttons, right to left, at full bar
/// height. Call inside a right-to-left layout at the right end of the title bar.
pub fn window_controls(ui: &mut egui::Ui, height: f32) {
    if !CUSTOM_TITLE_BAR {
        return;
    }
    let ctx = ui.ctx().clone();
    ui.spacing_mut().item_spacing.x = 0.0;
    let maxed = is_maximized(&ctx);
    if caption_button(ui, height, Caption::Close, "Close").clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    let (kind, tip) = if maxed { (Caption::Restore, "Restore down") } else { (Caption::Maximize, "Maximize") };
    if caption_button(ui, height, kind, tip).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maxed));
    }
    if caption_button(ui, height, Caption::Minimize, "Minimize").clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Caption {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn caption_button(ui: &mut egui::Ui, height: f32, kind: Caption, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(CAPTION_W, height), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let close = kind == Caption::Close;
    if t > 0.0 {
        let fill = if close { style::CAPTION_CLOSE_HOVER } else { style::BG_HOVER.gamma_multiply(2.0) };
        p.rect_filled(rect, CornerRadius::ZERO, fill.gamma_multiply(t));
    }
    let col = if close && t > 0.5 { style::TEXT_ON_FILL } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t) };
    let st = Stroke::new(1.0, col);
    let c = rect.center().round() + vec2(0.5, 0.5);
    match kind {
        Caption::Minimize => {
            p.hline(c.x - 5.0..=c.x + 5.0, c.y, st);
        }
        Caption::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 1.5, st, egui::StrokeKind::Middle);
        }
        Caption::Restore => {
            p.rect_stroke(Rect::from_min_size(pos2(c.x - 5.0, c.y - 3.0), vec2(8.0, 8.0)), 1.5, st, egui::StrokeKind::Middle);
            p.line(vec![pos2(c.x - 3.0, c.y - 5.0), pos2(c.x + 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 3.0)], st);
        }
        Caption::Close => {
            p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], st);
            p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], st);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip)
}

/// Lets the borderless window be resized from its edges and corners. Call once per
/// frame: it lays four thin interactive strips along the window edges on the
/// foreground layer, so a press there starts an OS resize and is *consumed* — the
/// widgets underneath (tabs, caption buttons, scroll bars) never see it, and a
/// stationary click in the top-right corner can no longer hit Close.
pub fn resize_edges(ctx: &egui::Context) {
    if !CUSTOM_TITLE_BAR || is_maximized(ctx) {
        return;
    }
    let s = ctx.content_rect();
    // The grab border keeps the same size on screen at any interface zoom.
    let z = ctx.zoom_factor().max(0.1);
    let edge = EDGE / z;
    let strips = [
        ("n", Rect::from_min_max(s.min, pos2(s.right(), s.top() + edge))),
        ("s", Rect::from_min_max(pos2(s.left(), s.bottom() - edge), s.max)),
        ("w", Rect::from_min_max(s.min, pos2(s.left() + edge, s.bottom()))),
        ("e", Rect::from_min_max(pos2(s.right() - edge, s.top()), s.max)),
    ];
    for (name, strip) in strips {
        egui::Area::new(egui::Id::unique(("window_resize_edge", name)))
            .order(egui::Order::Foreground)
            .fixed_pos(strip.min)
            .constrain(false)
            .interactable(true)
            .show(ctx, |ui| {
                let resp = ui.allocate_rect(strip, Sense::click_and_drag());
                let Some(pos) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) else { return };
                let dir = resize_dir(s, pos, edge, 12.0 / z);
                ctx.set_cursor_icon(match dir {
                    ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
                    ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
                    ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
                    ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
                });
                if resp.hovered() && ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            });
    }
}

/// Which edge or corner of `screen` the pointer at `pos` (inside an edge strip) grabs.
fn resize_dir(screen: Rect, pos: egui::Pos2, edge: f32, corner: f32) -> ResizeDirection {
    let l = pos.x - screen.left() < edge;
    let r = screen.right() - pos.x < edge;
    let t = pos.y - screen.top() < edge;
    let b = screen.bottom() - pos.y < edge;
    let lc = pos.x - screen.left() < corner;
    let rc = screen.right() - pos.x < corner;
    let tc = pos.y - screen.top() < corner;
    let bc = screen.bottom() - pos.y < corner;
    if (t && lc) || (l && tc) {
        ResizeDirection::NorthWest
    } else if (t && rc) || (r && tc) {
        ResizeDirection::NorthEast
    } else if (b && lc) || (l && bc) {
        ResizeDirection::SouthWest
    } else if (b && rc) || (r && bc) {
        ResizeDirection::SouthEast
    } else if t {
        ResizeDirection::North
    } else if b {
        ResizeDirection::South
    } else if l {
        ResizeDirection::West
    } else {
        ResizeDirection::East
    }
}

/// The window/taskbar icon: the robot-terminal from assets/icon/termai.svg (the same
/// artwork build.rs embeds in the exe).
pub fn app_icon() -> egui::IconData {
    const N: u32 = 256;
    let svg = include_bytes!("../assets/icon/termai.svg");
    let rendered = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default(), &Default::default()).ok().and_then(|tree| {
        let scale = N as f32 / tree.size().width().max(tree.size().height());
        let mut pm = resvg::tiny_skia::Pixmap::new(N, N)?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
        // Window icons want straight (not premultiplied) alpha.
        Some(pm.pixels().iter().flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        }).collect::<Vec<u8>>())
    });
    egui::IconData { rgba: rendered.unwrap_or_else(|| vec![0; (N * N * 4) as usize]), width: N, height: N }
}

// =====================================================================
// Top-bar pieces
// =====================================================================

/// The compact palette launcher at the right of the top bar (TB-6): a search icon,
/// "Search" and the shortcut as a kbd hint.
pub fn palette_button(ui: &mut egui::Ui) -> egui::Response {
    let label = "Search";
    let keys = "Ctrl+Shift+K";
    let lg = ui.painter().layout_no_wrap(label.into(), style::ui_font(style::TS_BODY), style::TEXT_TERTIARY);
    let kg = ui.painter().layout_no_wrap(keys.into(), style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
    let w = 10.0 + 14.0 + 8.0 + lg.size().x + 16.0 + kg.size().x + 10.0 + 6.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, style::H_CONTROL), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_SM);
    p.rect_filled(rect, cr, style::mix(style::bg_surface(), style::bg_elevated(), t));
    p.rect_stroke(rect, cr, Stroke::new(1.0, style::mix(style::border_subtle(), style::border_default(), t)), egui::StrokeKind::Inside);
    let fg = style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t);
    style::paint_icon(p, Rect::from_center_size(rect.left_center() + vec2(17.0, 0.0), vec2(14.0, 14.0)), style::Icon::Search, fg);
    p.galley_with_override_text_color(pos2(rect.left() + 32.0, rect.center().y - lg.size().y / 2.0), lg, fg);
    let kw = kg.size().x + 10.0;
    let kr = Rect::from_min_size(pos2(rect.right() - 6.0 - kw, rect.center().y - 9.0), vec2(kw, 18.0));
    style::paint_kbd(p, kr, kg);
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Command palette"));
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Command palette: hosts, snippets, actions, quick connect")
}

/// A small rotating ring (AI busy indicator on tabs, TB-7). Request repaints yourself.
pub fn spinner(p: &egui::Painter, center: egui::Pos2, r: f32, col: Color32, time: f64) {
    p.circle_stroke(center, r, Stroke::new(1.5, col.gamma_multiply(0.25)));
    let a0 = (time * 5.0) as f32;
    let pts: Vec<egui::Pos2> = (0..=12).map(|i| {
        let a = a0 + i as f32 / 12.0 * 1.6 * std::f32::consts::PI * 0.6;
        center + vec2(a.cos(), a.sin()) * r
    }).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.5, col)));
}

/// A border of small dots around `rect`: what another thread's agent does here
/// (crosstalk.rs). While it works (`live`: the time) the dots march clockwise and a soft
/// glow travels round with them; afterwards they stand still and quiet.
pub fn ants(p: &egui::Painter, rect: Rect, radius: f32, col: Color32, live: Option<f64>) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.01);
    let (w, h) = (rect.width() - 2.0 * r, rect.height() - 2.0 * r);
    if w < 0.0 || h < 0.0 {
        return;
    }
    let arc = FRAC_PI_2 * r;
    let perim = 2.0 * (w + h) + 4.0 * arc;
    // A whole number of dots, so the loop has no seam.
    let n = ((perim / 6.0).round() as usize).clamp(4, 2000);
    let step = perim / n as f32;
    let (l, t, rt, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    // The point `d` along the border, clockwise from the top edge's start.
    let at = |mut d: f32| {
        if d < w {
            return pos2(l + r + d, t);
        }
        d -= w;
        if d < arc {
            let a = -FRAC_PI_2 + d / r;
            return pos2(rt - r + r * a.cos(), t + r + r * a.sin());
        }
        d -= arc;
        if d < h {
            return pos2(rt, t + r + d);
        }
        d -= h;
        if d < arc {
            let a = d / r;
            return pos2(rt - r + r * a.cos(), b - r + r * a.sin());
        }
        d -= arc;
        if d < w {
            return pos2(rt - r - d, b);
        }
        d -= w;
        if d < arc {
            let a = FRAC_PI_2 + d / r;
            return pos2(l + r + r * a.cos(), b - r + r * a.sin());
        }
        d -= arc;
        if d < h {
            return pos2(l, b - r - d);
        }
        let a = PI + (d - h) / r;
        pos2(l + r + r * a.cos(), t + r + r * a.sin())
    };
    let shift = live.map(|t| ((t * 9.0) % step as f64) as f32).unwrap_or(0.0);
    // Where the glow's head is, as a part of the way round.
    let head = live.map(|t| ((t * 0.16) % 1.0) as f32);
    let vis = p.clip_rect().expand(2.0);
    for k in 0..n {
        let d = (k as f32 * step + shift) % perim;
        let c = at(d);
        if !vis.contains(c) {
            continue;
        }
        let glow = match head {
            // Brightest at the head, fading along the tail behind it.
            Some(hd) => (1.0 - (hd - d / perim).rem_euclid(1.0)).powi(5),
            None => 0.0,
        };
        let alpha = if live.is_some() { 0.34 + 0.66 * glow } else { 0.4 };
        p.circle_filled(c, 0.95 + 0.4 * glow, col.gamma_multiply(alpha));
    }
    if live.is_some() {
        p.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

// =====================================================================
// Sidebar pieces (the thread sidebar itself is in threads_ui.rs)
// =====================================================================

pub(crate) fn nav_header(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, text.to_uppercase(), style::sb(style::TS_MICRO), style::TEXT_TERTIARY);
}

/// A 32 px navigation row (SB-2): regular 13 px label, hover fade; the active row
/// gets `BG_ACTIVE`, primary text, an accent icon and a 2 px accent bar at the left.
/// Collapsed: icon only, centred, with the label as tooltip.
pub(crate) fn nav_item(ui: &mut egui::Ui, icon: style::Icon, text: &str, active: bool, collapsed: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_SM);
    if active {
        p.rect_filled(rect, cr, style::BG_ACTIVE);
        let bar = Rect::from_min_max(pos2(rect.left(), rect.top() + 8.0), pos2(rect.left() + 2.0, rect.bottom() - 8.0));
        p.rect_filled(bar, CornerRadius::same(1), style::ACCENT_FG);
    } else if t > 0.0 {
        p.rect_filled(rect, cr, style::BG_HOVER.gamma_multiply(t * 1.4));
    }
    let fg = if active { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t) };
    let ic = if active { style::ACCENT_FG } else { style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t) };
    if collapsed {
        style::paint_icon(p, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon, ic);
    } else {
        style::paint_icon(p, Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 8.0), vec2(16.0, 16.0)), icon, ic);
        p.text(pos2(rect.left() + 36.0, rect.center().y), egui::Align2::LEFT_CENTER, text, style::ui_font(style::TS_BODY), fg);
    }
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, active, text));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed {
        resp.on_hover_text(text)
    } else {
        resp
    }
}

/// "✦ model" status line at the bottom of the sidebar.
pub(crate) fn ai_status_row(ui: &mut egui::Ui, model: &str, collapsed: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t * 1.4));
    }
    if collapsed {
        style::paint_icon(p, Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), style::Icon::Sparkle, style::AI_FG);
    } else {
        style::paint_icon(p, Rect::from_min_size(pos2(rect.left() + 11.0, rect.center().y - 7.0), vec2(14.0, 14.0)), style::Icon::Sparkle, style::AI_FG);
        let max = rect.right() - rect.left() - 46.0;
        let m = style::elide(ui, model, style::ui_font(style::TS_SMALL), max);
        p.text(pos2(rect.left() + 36.0, rect.center().y), egui::Align2::LEFT_CENTER, m, style::ui_font(style::TS_SMALL), style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
