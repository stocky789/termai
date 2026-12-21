//! TermAI's design system: colour tokens, the type scale, spacing/radius/shadow
//! tokens, bundled fonts, the global egui style, hand-drawn icons and the shared
//! widgets (buttons, chips, tags, cards, menus, fields, section headers).
//!
//! Rules of thumb:
//! - Surfaces are neutral near-black: `bg_base()` (window, tab bar, terminal) <
//!   `bg_surface()` (sidebars, side panels) < `bg_elevated()` (cards, inputs) <
//!   `bg_overlay()` (menus, popovers, tooltips).
//! - One accent (blue) for navigation, selection and primary actions. Purple only
//!   on AI surfaces. Status colours never fill large areas: use a rail, dot or tag.
//! - Text: `TEXT_PRIMARY` for content, `TEXT_SECONDARY` for labels,
//!   `TEXT_TERTIARY` for meta/hints, `TEXT_DISABLED` only for disabled controls.
//! - Type: use the `TS_*` sizes; Medium (`.sb()`/`medium()`) for buttons, tabs and
//!   card titles, SemiBold (`.semibold()`) only for page/section titles.


use eframe::egui::{
    self, epaint, pos2, vec2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, Vec2,
};

// =====================================================================
// Colour tokens
// =====================================================================

const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
/// A white overlay with straight alpha `a` (premultiplied form, usable in consts).
const fn white_a(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

// ---- Surfaces and borders: runtime tokens. Solid themes get the opaque values;
// a glass theme (see [`set_glass`]) gets translucent overlays that sit on the
// window's one tint, so the blurred desktop shows through every layer.

/// The opaque base colour (what `bg_base()` is without glass).
pub const BG_BASE_SOLID: Color32 = hex(0x0F1013);

/// The glass window tint, packed `0xRRGGBBAA`; 0 = no glass.
static GLASS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Turns glass surfaces on (with the window's tint) or off. Call [`apply_visuals`] after.
pub fn set_glass(tint: Option<Color32>) {
    let v = tint.map(|c| {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        u32::from_be_bytes([r, g, b, a.max(1)])
    });
    GLASS.store(v.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
}
/// The glass window tint, when a glass theme is on.
pub fn glass_tint() -> Option<Color32> {
    match GLASS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => None,
        v => {
            let [r, g, b, a] = v.to_be_bytes();
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
    }
}
/// True when surfaces are glass.
pub fn glass() -> bool {
    GLASS.load(std::sync::atomic::Ordering::Relaxed) != 0
}
/// A black overlay with straight alpha `a`.
const fn black_a(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, a)
}
/// `c` at straight alpha `a` (0..1).
fn tinted(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0).round() as u8)
}
fn tok(solid: Color32, glass_c: Color32) -> Color32 {
    if glass() {
        glass_c
    } else {
        solid
    }
}
/// A nearly opaque colour for glass layers that float over content: the tint, lifted.
fn glass_solid(lift: f32) -> Color32 {
    let t = glass_tint().unwrap_or(BG_BASE_SOLID);
    let c = mix(Color32::from_rgb(t.r(), t.g(), t.b()), Color32::WHITE, lift);
    tinted(c, 0.96)
}

/// Window, tab bar and terminal: the one base surface (glass: the window tint shows).
pub fn bg_base() -> Color32 {
    tok(BG_BASE_SOLID, Color32::TRANSPARENT)
}
/// Side panels and cards on the base.
pub fn bg_surface() -> Color32 {
    tok(hex(0x16181D), white_a(8))
}
/// The sidebar (glass: a darker pane, like smoked glass beside the terminal).
pub fn bg_sidebar() -> Color32 {
    tok(hex(0x16181D), black_a(46))
}
/// Cards, command blocks, raised rows.
pub fn bg_elevated() -> Color32 {
    tok(hex(0x1C1F26), white_a(12))
}
/// Secondary buttons, icon tiles, kbd hints, selected segments.
pub fn bg_overlay() -> Color32 {
    tok(hex(0x23262E), white_a(20))
}
/// Hovered / pressed secondary button.
pub fn bg_overlay_hover() -> Color32 {
    tok(hex(0x2A2E37), white_a(30))
}
pub fn bg_overlay_active() -> Color32 {
    tok(hex(0x30343E), white_a(40))
}
/// Menus, the palette, popovers, tooltips, dialogs, toasts: they float over content,
/// so glass keeps them nearly opaque.
pub fn bg_popup() -> Color32 {
    if glass() {
        glass_solid(0.08)
    } else {
        hex(0x23262E)
    }
}
/// A sheet that slides over a page.
pub fn bg_sheet() -> Color32 {
    if glass() {
        glass_solid(0.035)
    } else {
        hex(0x16181D)
    }
}
/// A strip that hides terminal text scrolling under it (sticky headers).
pub fn bg_cover() -> Color32 {
    if glass() {
        glass_solid(0.0)
    } else {
        BG_BASE_SOLID
    }
}
/// Text fields, code blocks, the pinned editor.
pub fn bg_input() -> Color32 {
    tok(hex(0x121418), black_a(48))
}
/// Translucent hover overlay for rows and ghost buttons (white @ 4 %).
pub const BG_HOVER: Color32 = white_a(10);
/// Translucent pressed / selected overlay (white @ 7 %).
pub const BG_ACTIVE: Color32 = white_a(18);
/// Hover colour for elevated surfaces (cards, chips).
pub fn bg_elevated_hover() -> Color32 {
    tok(hex(0x22252D), white_a(20))
}

/// Card hairlines, panel separators, block separators.
pub fn border_subtle() -> Color32 {
    tok(hex(0x23262E), white_a(20))
}
/// Inputs, menus, outline buttons.
pub fn border_default() -> Color32 {
    tok(hex(0x2E323C), white_a(31))
}
/// Hovered inputs, focus-adjacent outlines.
pub fn border_strong() -> Color32 {
    tok(hex(0x3D4350), white_a(51))
}

/// Body text and titles (15.5:1 on base).
pub const TEXT_PRIMARY: Color32 = hex(0xE6E8EE);
/// Labels and descriptions (8.6:1 on base).
pub const TEXT_SECONDARY: Color32 = hex(0xA9AFBC);
/// Meta, hints, timestamps, placeholders (5.3:1 on base).
pub const TEXT_TERTIARY: Color32 = hex(0x808795);
/// Disabled controls only; never content (3.1:1).
pub const TEXT_DISABLED: Color32 = hex(0x5C6370);
/// Text on filled (accent/AI/danger) buttons.
pub const TEXT_ON_FILL: Color32 = Color32::WHITE;

/// Accent for links, focused borders, selected icons on dark (5.9:1 on base).
pub const ACCENT_FG: Color32 = hex(0x4C8DFF);
/// Accent fill for primary buttons and selection markers (white text 4.57:1).
pub const ACCENT_FILL: Color32 = hex(0x2F6FEB);
/// Accent tint for selected rows and chips (solid, ≈ accent @ 14 % on surface).
pub fn accent_soft_bg() -> Color32 {
    tok(hex(0x1D283C), tinted(ACCENT_FG, 0.16))
}

/// AI-only foreground: icons and labels on AI surfaces.
pub const AI_FG: Color32 = hex(0xA78BFA);
/// AI-only fill: send button, AI block rail (white text 4.35:1).
pub const AI_FILL: Color32 = hex(0x7C5CFF);
/// AI-only tinted background (solid, ≈ AI @ 12 % on surface).
pub fn ai_soft_bg() -> Color32 {
    tok(hex(0x22203A), tinted(AI_FG, 0.15))
}

/// Success foreground: exit-0 rail, "Connected" dot.
pub const SUCCESS: Color32 = hex(0x3FB950);
/// Success fill (white text 4.5:1). Never a button fill — status only.
pub const SUCCESS_FILL: Color32 = hex(0x1F883D);
/// Success tint background.
pub fn success_soft() -> Color32 {
    tok(hex(0x1B2B23), tinted(SUCCESS, 0.14))
}
/// Warning: running, connecting, still-running (7.5:1 on base).
pub const WARNING: Color32 = hex(0xD29922);
/// Warning tint background.
pub fn warning_soft() -> Color32 {
    tok(hex(0x2D281C), tinted(WARNING, 0.14))
}
/// Danger foreground: failed rail, destructive text/icons.
pub const DANGER_FG: Color32 = hex(0xF85149);
/// Danger fill for destructive buttons (white text 4.6:1).
pub const DANGER_FILL: Color32 = hex(0xDA3633);
/// Danger tint background (failed block, destructive warning).
pub fn danger_soft_bg() -> Color32 {
    tok(hex(0x311F22), tinted(DANGER_FG, 0.14))
}

/// Hover fill of the window Close caption button (the Windows 11 system red).
pub const CAPTION_CLOSE_HOVER: Color32 = hex(0xC42B1C);

/// Dim layer behind the command palette and modal dialogs (black @ 45 %).
pub const BG_BACKDROP: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 115);

/// Keyboard focus ring colour (2 px, drawn outside the control).
pub const FOCUS_RING: Color32 = ACCENT_FG;
/// Text selection highlight (accent @ 30 %).
pub const SELECTION: Color32 = Color32::from_rgba_premultiplied(23, 42, 77, 77);

/// Background tint of a failed terminal block: `mix(bg, DANGER_FG, DANGER_TINT)`.
pub const DANGER_TINT: f32 = 0.05;
/// Hover lift of a terminal block: `mix(bg, fg, BLOCK_HOVER_LIFT)`.
pub const BLOCK_HOVER_LIFT: f32 = 0.03;
/// Background of mono code blocks (chat, approvals, step output).
pub fn bg_code() -> Color32 {
    bg_input()
}

// AI cards in the terminal's timeline (ai_timeline.rs).
/// The person's prompt card: a blue-ish tint of the surface, and its border.
pub fn prompt_card_bg() -> Color32 {
    tok(hex(0x141A26), tinted(ACCENT_FG, 0.09))
}
pub fn prompt_card_border() -> Color32 {
    tok(hex(0x1F2A40), tinted(ACCENT_FG, 0.22))
}
/// The bright end of a skeleton line's shimmer (from `bg_elevated()`).
pub fn skeleton_hi() -> Color32 {
    tok(hex(0x2A2E38), white_a(36))
}
/// A card's drop shadow (black @ 60 %), deeper on hover (80 %).
pub const CARD_SHADOW: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 153);
pub const CARD_SHADOW_HOVER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 204);
/// The 1 px highlight along a card's top inner edge.
pub const CARD_HIGHLIGHT: Color32 = white_a(8);
/// A success dot's soft halo (SUCCESS @ 15 %).
pub const SUCCESS_HALO: Color32 = Color32::from_rgba_premultiplied(9, 28, 12, 38);
/// A failure dot's halo (DANGER_FG @ 15 %).
pub const DANGER_HALO: Color32 = Color32::from_rgba_premultiplied(37, 12, 11, 38);

// Shell syntax palette (chat code blocks and the pinned editor). Restrained on
// purpose: near-default text, only strings get a (muted) colour.
/// Command names (`sudo`, `du`, `sort`).
pub const SYN_COMMAND: Color32 = TEXT_PRIMARY;
/// Plain arguments and paths.
pub const SYN_ARG: Color32 = hex(0xCDD1D9);
/// Flags (`-rf`, `--max-depth=1`), `$VARS` and `NAME=value` assignments.
pub const SYN_FLAG: Color32 = TEXT_SECONDARY;
/// Operators and redirections (`|`, `&&`, `>`, `2>`).
pub const SYN_OP: Color32 = TEXT_TERTIARY;
/// Quoted strings: one muted sage.
pub const SYN_STRING: Color32 = hex(0xA9B79A);
/// `# comments`.
pub const SYN_COMMENT: Color32 = TEXT_DISABLED;

/// Linear blend from `a` to `b` by `t` (0..1), alpha included.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    // Interpolated as stored (premultiplied), so translucent colours blend correctly too.
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Semantic tone for tags, dots, rails and soft backgrounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Neutral,
    Ai,
    Success,
    Warning,
    Danger,
}

impl Tone {
    /// Foreground (text/icon/rail/dot) colour of the tone.
    pub fn fg(self) -> Color32 {
        match self {
            Tone::Neutral => TEXT_SECONDARY,
            Tone::Ai => AI_FG,
            Tone::Success => SUCCESS,
            Tone::Warning => WARNING,
            Tone::Danger => DANGER_FG,
        }
    }
    /// Soft tinted background of the tone (for tags, banners, selected rows).
    pub fn soft(self) -> Color32 {
        match self {
            Tone::Neutral => bg_overlay(),
            Tone::Ai => ai_soft_bg(),
            Tone::Success => success_soft(),
            Tone::Warning => warning_soft(),
            Tone::Danger => danger_soft_bg(),
        }
    }
}

// =====================================================================
// Spacing, sizes, radii, strokes, shadows
// =====================================================================

/// 4-pt spacing scale.
pub const SP_2: f32 = 2.0;
pub const SP_4: f32 = 4.0;
pub const SP_8: f32 = 8.0;
pub const SP_12: f32 = 12.0;
pub const SP_16: f32 = 16.0;
pub const SP_20: f32 = 20.0;
pub const SP_24: f32 = 24.0;
pub const SP_32: f32 = 32.0;
pub const SP_48: f32 = 48.0;
/// Page gutter (left/right padding of pages).
pub const PAGE_GUTTER: f32 = 24.0;
/// Inner padding of cards.
pub const CARD_PAD: f32 = 16.0;
/// Max content width for centred pages (CH-6).
pub const PAGE_MAX_W: f32 = 1200.0;

/// Control heights.
pub const H_COMPACT: f32 = 24.0;
pub const H_CONTROL: f32 = 28.0;
pub const H_LARGE: f32 = 32.0;
pub const H_ROW: f32 = 36.0;
/// Height of the top (tab + title) bar.
pub const H_TITLEBAR: f32 = 40.0;

/// Corner radii (u8, as egui wants them).
pub const R_XS: u8 = 4; // kbd, tags
pub const R_SM: u8 = 6; // buttons, inputs, chips, menu items
pub const R_MD: u8 = 8; // cards, blocks, menus
pub const R_LG: u8 = 12; // dialogs, palette, toasts

/// 1 px hairline in `border_subtle()` (cards, panels).
pub fn stroke_subtle() -> Stroke {
    Stroke::new(1.0, border_subtle())
}
/// 1 px border in `border_default()` (inputs, menus, outline buttons).
pub fn stroke_default() -> Stroke {
    Stroke::new(1.0, border_default())
}
/// 1 px border in `border_strong()` (hovered inputs).
pub fn stroke_strong() -> Stroke {
    Stroke::new(1.0, border_strong())
}

/// Shadow for menus and popovers (0 8 24 / 45 %).
pub const SHADOW_POPUP: epaint::Shadow = epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_rgba_premultiplied(0, 0, 0, 115) };
/// Shadow for dialogs, the palette and toasts (0 16 48 / 55 %).
pub const SHADOW_DIALOG: epaint::Shadow = epaint::Shadow { offset: [0, 16], blur: 48, spread: 0, color: Color32::from_rgba_premultiplied(0, 0, 0, 140) };

/// Hover-fade duration (seconds).
pub const ANIM_HOVER: f32 = 0.12;

// =====================================================================
// Type scale and fonts
// =====================================================================

/// 11 px: micro / meta / section labels.
pub const TS_MICRO: f32 = 11.0;
/// 12 px: secondary text, field labels, chips.
pub const TS_SMALL: f32 = 12.0;
/// 13 px: body and default UI text.
pub const TS_BODY: f32 = 13.0;
/// 15 px: card and section titles.
pub const TS_TITLE: f32 = 15.0;
/// 18 px: panel titles, empty-state titles.
pub const TS_PANEL: f32 = 18.0;
/// 22 px: page titles.
pub const TS_PAGE: f32 = 22.0;
/// Default terminal font size.
pub const TS_TERM: f32 = 14.0;

/// Named egui text styles registered by [`apply`] (use with `RichText::text_style`).
pub mod ts {
    use eframe::egui::TextStyle;
    /// 11 px meta text.
    pub fn micro() -> TextStyle {
        TextStyle::Name("micro".into())
    }
    /// 15 px Medium card/section title.
    pub fn title() -> TextStyle {
        TextStyle::Name("title".into())
    }
    /// 18 px SemiBold panel title.
    pub fn panel() -> TextStyle {
        TextStyle::Name("panel".into())
    }
    /// 22 px SemiBold page title.
    pub fn page() -> TextStyle {
        TextStyle::Name("page".into())
    }
}

/// Inter Medium (buttons, tabs, nav, card titles).
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
/// Inter SemiBold (page and section titles only).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
/// JetBrains Mono Bold.
pub fn mono_bold() -> FontFamily {
    FontFamily::Name("mono-bold".into())
}
/// JetBrains Mono Italic.
pub fn mono_italic() -> FontFamily {
    FontFamily::Name("mono-italic".into())
}
/// JetBrains Mono Bold Italic.
pub fn mono_bold_italic() -> FontFamily {
    FontFamily::Name("mono-bold-italic".into())
}

/// Regular UI font (Inter) at `size`.
pub fn ui_font(size: f32) -> FontId {
    FontId::proportional(size)
}
/// Strong UI font at `size`: Inter Medium (the weight for buttons, tabs, titles).
pub fn sb(size: f32) -> FontId {
    FontId::new(size, medium())
}
/// Mono font (JetBrains Mono) at `size`.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
/// Terminal face for a cell: picks the real bold / italic / bold-italic mono face.
pub fn term_font(size: f32, bold: bool, italic: bool) -> FontId {
    let fam = match (bold, italic) {
        (false, false) => FontFamily::Monospace,
        (true, false) => mono_bold(),
        (false, true) => mono_italic(),
        (true, true) => mono_bold_italic(),
    };
    FontId::new(size, fam)
}

/// Font weights on `RichText`.
pub trait RichExt {
    /// Strong UI weight (Inter Medium). Historical name: "semibold".
    fn sb(self) -> RichText;
    /// Inter Medium.
    fn medium(self) -> RichText;
    /// Inter SemiBold (page/section titles only).
    fn semibold(self) -> RichText;
}
impl RichExt for RichText {
    fn sb(self) -> RichText {
        self.family(medium())
    }
    fn medium(self) -> RichText {
        self.family(medium())
    }
    fn semibold(self) -> RichText {
        self.family(semibold())
    }
}

/// Installs fonts and the global egui style. Call once at start-up.
pub fn apply(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    set_fonts(ctx, &Default::default(), &Default::default());
    apply_visuals(ctx);
}

/// The global egui style from the colour tokens. Run again when glass turns on or off.
pub fn apply_visuals(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = bg_base();
    v.window_fill = bg_popup();
    v.window_stroke = stroke_default();
    v.window_shadow = SHADOW_DIALOG;
    v.popup_shadow = SHADOW_POPUP;
    v.window_highlight_topmost = false;
    v.extreme_bg_color = bg_input();
    v.text_edit_bg_color = Some(bg_input());
    v.faint_bg_color = tok(hex(0x14161A), white_a(6));
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER_FG;
    v.hyperlink_color = ACCENT_FG;
    v.weak_text_color = Some(TEXT_TERTIARY);
    v.selection.bg_fill = SELECTION;
    v.selection.stroke = Stroke::new(1.0, ACCENT_FG);
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT_FG);
    v.disabled_alpha = 0.5;

    // Static frames, separators, labels.
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = bg_elevated();
    w.noninteractive.weak_bg_fill = bg_elevated();
    w.noninteractive.bg_stroke = stroke_subtle();
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    // Resting controls: buttons, checkboxes, combo boxes, slider rails, scroll handles.
    w.inactive.bg_fill = border_default();
    w.inactive.weak_bg_fill = bg_overlay();
    w.inactive.bg_stroke = stroke_default();
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    // Hovered.
    w.hovered.bg_fill = border_strong();
    w.hovered.weak_bg_fill = bg_overlay_hover();
    w.hovered.bg_stroke = stroke_strong();
    w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    // Pressed / dragged.
    w.active.bg_fill = ACCENT_FILL;
    w.active.weak_bg_fill = bg_overlay_active();
    w.active.bg_stroke = Stroke::new(1.0, ACCENT_FG);
    w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    // A combo box or menu button whose popup is open.
    w.open.bg_fill = bg_overlay();
    w.open.weak_bg_fill = bg_overlay();
    w.open.bg_stroke = stroke_strong();
    w.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    for x in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.noninteractive, &mut w.open] {
        x.corner_radius = CornerRadius::same(R_SM);
        x.expansion = 0.0;
    }
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.menu_corner_radius = CornerRadius::same(R_MD);
    v.slider_trailing_fill = true;
    v.indent_has_left_vline = false;
    v.resize_corner_size = 10.0;

    let s = &mut style.spacing;
    s.item_spacing = Vec2::new(8.0, 8.0);
    s.button_padding = Vec2::new(12.0, 5.0);
    s.interact_size.y = H_CONTROL;
    s.icon_width = 16.0;
    s.icon_width_inner = 8.0;
    s.icon_spacing = 6.0;
    s.indent = 16.0;
    s.menu_margin = egui::Margin::same(6);
    s.window_margin = egui::Margin::same(16);
    s.combo_height = 300.0;
    s.tooltip_width = 360.0;
    s.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 4.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.7,
        interact_handle_opacity: 1.0,
        ..egui::style::ScrollStyle::floating()
    };
    style.interaction.tooltip_delay = 0.4;

    use egui::TextStyle as T;
    style.text_styles.insert(T::Body, FontId::proportional(TS_BODY));
    style.text_styles.insert(T::Button, FontId::new(TS_BODY, medium()));
    style.text_styles.insert(T::Small, FontId::proportional(TS_SMALL));
    style.text_styles.insert(T::Heading, FontId::new(TS_PANEL, semibold()));
    style.text_styles.insert(T::Monospace, FontId::monospace(12.5));
    style.text_styles.insert(ts::micro(), FontId::proportional(TS_MICRO));
    style.text_styles.insert(ts::title(), FontId::new(TS_TITLE, medium()));
    style.text_styles.insert(ts::panel(), FontId::new(TS_PANEL, semibold()));
    style.text_styles.insert(ts::page(), FontId::new(TS_PAGE, semibold()));
    ctx.set_global_style(style);
}

/// Bundled fonts (OFL, see assets/fonts): Inter for the UI and JetBrains Mono for
/// the terminal, each with real weight/style faces. A family picked in Settings ›
/// Appearance (`ui` / `term`) goes first, with the bundled faces and egui's
/// built-in fonts behind it as fallbacks for missing glyphs, emoji and symbols.
/// Returns false when a picked font could not be loaded (the bundled one is used).
pub fn set_fonts(ctx: &egui::Context, ui: &crate::fonts::FontChoice, term: &crate::fonts::FontChoice) -> bool {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
    };
    add("Inter-Regular", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    add("Inter-Medium", include_bytes!("../assets/fonts/Inter-Medium.ttf"));
    add("Inter-SemiBold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add("JBMono-Regular", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    add("JBMono-Bold", include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"));
    add("JBMono-Italic", include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf"));
    add("JBMono-BoldItalic", include_bytes!("../assets/fonts/JetBrainsMono-BoldItalic.ttf"));

    // egui's defaults: Proportional = [Ubuntu-Light, NotoEmoji, emoji-icon-font],
    // Monospace = [Hack, Ubuntu-Light, NotoEmoji, emoji-icon-font].
    let mut default_prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut default_mono = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    // The OS's symbol fonts last: ✔ ✘ ★, braille spinners and dingbats that CLI tools
    // print and no bundled font has (they drew as empty boxes).
    for (name, bytes) in crate::fonts::symbol_fallbacks() {
        fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_blob(bytes.clone(), 0)));
        default_prop.push(name.clone());
        default_mono.push(name.clone());
    }

    // Loads the picked family's face nearest `weight`/`italic`; returns its font_data key.
    let mut ok = true;
    let mut cache = std::collections::HashMap::new();
    let mut custom = |key: &str, choice: &crate::fonts::FontChoice, weight: u16, italic: bool| -> Option<String> {
        if choice.is_default() {
            return None;
        }
        let face = choice.pick(weight, italic)?;
        let Some(bytes) = crate::fonts::load(face, &mut cache) else {
            ok = false;
            return None;
        };
        let name = format!("user-{key}");
        fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_blob(bytes, face.index)));
        Some(name)
    };
    let ui_regular = custom("ui-regular", ui, 400, false);
    let ui_medium = custom("ui-medium", ui, 500, false);
    let ui_semibold = custom("ui-semibold", ui, 600, false);
    let mono_regular = custom("mono-regular", term, 400, false);
    let mono_b = custom("mono-bold", term, 700, false);
    let mono_i = custom("mono-italic", term, 400, true);
    let mono_bi = custom("mono-bold-italic", term, 700, true);

    let with = |user: &Option<String>, first: &str, rest: &[String]| -> Vec<String> {
        let mut v: Vec<String> = user.iter().cloned().collect();
        v.push(first.to_string());
        v.extend(rest.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, with(&ui_regular, "Inter-Regular", &default_prop));
    fonts.families.insert(medium(), with(&ui_medium, "Inter-Medium", &default_prop));
    fonts.families.insert(semibold(), with(&ui_semibold, "Inter-SemiBold", &default_prop));
    fonts.families.insert(FontFamily::Monospace, with(&mono_regular, "JBMono-Regular", &default_mono));
    fonts.families.insert(mono_bold(), with(&mono_b, "JBMono-Bold", &default_mono));
    fonts.families.insert(mono_italic(), with(&mono_i, "JBMono-Italic", &default_mono));
    fonts.families.insert(mono_bold_italic(), with(&mono_bi, "JBMono-BoldItalic", &default_mono));
    // The bundled faces on their own, for the "built-in" rows of the font pickers.
    fonts.families.insert(builtin_ui(), with(&None, "Inter-Regular", &default_prop));
    fonts.families.insert(builtin_mono(), with(&None, "JBMono-Regular", &default_mono));
    ctx.set_fonts(fonts);
    ok
}

/// Bundled Inter Regular, whatever interface font is picked.
pub fn builtin_ui() -> FontFamily {
    FontFamily::Name("builtin-ui".into())
}
/// Bundled JetBrains Mono Regular, whatever terminal font is picked.
pub fn builtin_mono() -> FontFamily {
    FontFamily::Name("builtin-mono".into())
}

// =====================================================================
// Icons
// =====================================================================

/// The hand-drawn icon set (16×16 design grid).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Menu,
    Server,
    Key,
    Forward,
    Braces,
    Shield,
    Clock,
    Gear,
    Terminal,
    Folder,
    File,
    Plus,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Search,
    Sparkle,
    Close,
    Check,
    Play,
    Copy,
    Insert,
    Refresh,
    Upload,
    Download,
    Trash,
    Edit,
    Palette,
    Bot,
    Chat,
    Warning,
    Grid,
    List,
    Plug,
    Stop,
    Send,
    Panel,
    Up,
    Vault,
    Logout,
    Lightning,
    Tool,
    Info,
    Minus,
    /// Magnifier with "+" / "−" (interface zoom).
    ZoomIn,
    ZoomOut,
    /// A large and a small "A" (terminal font size).
    TextSize,
    /// "↳" (a subcommand).
    SubArrow,
    /// A flag on a pole (a command option).
    Flag,
    /// "↗" (jump to a folder elsewhere).
    ArrowUpRight,
    /// A git branch.
    Branch,
    /// A box (container, image).
    Cube,
    /// A pulse line (a process).
    Pulse,
    /// A person (a user).
    User,
    /// An eye (show what a password field hides), and crossed out (hide it again).
    Eye,
    EyeOff,
    /// A padlock.
    Lock,
    /// A paperclip (attach a file).
    Attach,
}


/// Draws an icon from a 16×16 design grid into `rect` (1.5 px strokes at 16 px,
/// origin snapped to the pixel grid so lines stay crisp).
pub fn paint_icon(p: &Painter, rect: Rect, icon: Icon, col: Color32) {
    let k = rect.width().min(rect.height()) / 16.0;
    let ppp = p.pixels_per_point();
    let o0 = rect.center() - vec2(8.0 * k, 8.0 * k);
    let o = pos2((o0.x * ppp).round() / ppp, (o0.y * ppp).round() / ppp);
    let s = |x: f32, y: f32| pos2(o.x + x * k, o.y + y * k);
    let st = Stroke::new((1.5 * k).max(1.2), col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|(x, y)| s(*x, *y)).collect(), st));
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(s(x0, y0), s(x1, y1)), CornerRadius::same((r * k) as u8), st, egui::StrokeKind::Middle);
    };
    let frect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_filled(Rect::from_min_max(s(x0, y0), s(x1, y1)), CornerRadius::same((r * k) as u8), col);
    };
    let circle = |x: f32, y: f32, r: f32| {
        p.circle_stroke(s(x, y), r * k, st);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(s(x, y), r * k, col);
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| {
        let n = 18;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                s(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, st));
    };
    match icon {
        Icon::SubArrow => {
            line(&[(4.0, 2.8), (4.0, 9.8), (12.6, 9.8)]);
            line(&[(9.6, 6.8), (12.6, 9.8), (9.6, 12.8)]);
        }
        Icon::Flag => {
            line(&[(4.0, 14.0), (4.0, 2.2)]);
            line(&[(4.0, 2.8), (12.6, 2.8), (10.4, 5.8), (12.6, 8.8), (4.0, 8.8)]);
        }
        Icon::ArrowUpRight => {
            line(&[(3.8, 12.2), (12.0, 4.0)]);
            line(&[(5.6, 4.0), (12.0, 4.0), (12.0, 10.4)]);
        }
        Icon::Branch => {
            circle(4.6, 3.6, 1.7);
            circle(4.6, 12.4, 1.7);
            circle(11.4, 5.2, 1.7);
            line(&[(4.6, 5.3), (4.6, 10.7)]);
            line(&[(11.4, 6.9), (11.4, 7.6), (10.2, 9.0), (6.0, 10.6)]);
        }
        Icon::Cube => {
            line(&[(8.0, 1.8), (13.6, 4.9), (13.6, 11.1), (8.0, 14.2), (2.4, 11.1), (2.4, 4.9), (8.0, 1.8)]);
            line(&[(2.4, 4.9), (8.0, 8.0), (13.6, 4.9)]);
            line(&[(8.0, 8.0), (8.0, 14.2)]);
        }
        Icon::Pulse => {
            line(&[(1.6, 8.4), (4.6, 8.4), (6.4, 3.4), (9.4, 12.8), (11.2, 8.4), (14.4, 8.4)]);
        }
        Icon::User => {
            circle(8.0, 5.4, 2.8);
            arc(8.0, 15.4, 5.6, 200.0, 340.0);
        }
        Icon::Eye | Icon::EyeOff => {
            arc(8.0, 13.2, 8.2, 220.0, 320.0);
            arc(8.0, 2.8, 8.2, 40.0, 140.0);
            circle(8.0, 8.0, 2.1);
            if icon == Icon::EyeOff {
                line(&[(2.6, 2.6), (13.4, 13.4)]);
            }
        }
        Icon::Lock => {
            rrect(3.2, 7.2, 12.8, 14.0, 1.6);
            arc(8.0, 7.2, 3.0, 180.0, 360.0);
            line(&[(5.0, 7.2), (5.0, 6.8)]);
            line(&[(11.0, 7.2), (11.0, 6.8)]);
            dot(8.0, 10.6, 0.9);
        }
        Icon::Menu => {
            line(&[(2.5, 4.0), (13.5, 4.0)]);
            line(&[(2.5, 8.0), (13.5, 8.0)]);
            line(&[(2.5, 12.0), (13.5, 12.0)]);
        }
        Icon::Server => {
            rrect(2.0, 2.5, 14.0, 7.0, 1.5);
            rrect(2.0, 9.0, 14.0, 13.5, 1.5);
            dot(4.6, 4.75, 0.9);
            dot(4.6, 11.25, 0.9);
            line(&[(8.0, 4.75), (11.5, 4.75)]);
            line(&[(8.0, 11.25), (11.5, 11.25)]);
        }
        Icon::Vault => {
            rrect(2.0, 2.5, 14.0, 13.5, 2.0);
            circle(8.0, 8.0, 2.6);
            line(&[(8.0, 5.4), (8.0, 4.4)]);
            line(&[(10.6, 8.0), (11.6, 8.0)]);
        }
        Icon::Key => {
            circle(5.0, 10.8, 2.8);
            line(&[(7.0, 8.8), (13.2, 2.6)]);
            line(&[(11.0, 4.8), (12.8, 6.6)]);
            line(&[(9.6, 6.2), (11.0, 7.6)]);
        }
        Icon::Forward => {
            line(&[(2.5, 5.5), (12.5, 5.5)]);
            line(&[(10.0, 3.0), (12.5, 5.5), (10.0, 8.0)]);
            line(&[(13.5, 10.5), (3.5, 10.5)]);
            line(&[(6.0, 8.0), (3.5, 10.5), (6.0, 13.0)]);
        }
        Icon::Braces => {
            line(&[(5.5, 2.5), (4.3, 2.5), (3.8, 3.2), (3.8, 6.8), (2.6, 8.0), (3.8, 9.2), (3.8, 12.8), (4.3, 13.5), (5.5, 13.5)]);
            line(&[(10.5, 2.5), (11.7, 2.5), (12.2, 3.2), (12.2, 6.8), (13.4, 8.0), (12.2, 9.2), (12.2, 12.8), (11.7, 13.5), (10.5, 13.5)]);
        }
        Icon::Shield => {
            line(&[(8.0, 1.8), (13.0, 3.6), (13.0, 7.8), (12.2, 10.6), (8.0, 14.2), (3.8, 10.6), (3.0, 7.8), (3.0, 3.6), (8.0, 1.8)]);
            line(&[(5.6, 8.0), (7.3, 9.7), (10.6, 6.3)]);
        }
        Icon::Clock => {
            circle(8.0, 8.0, 5.8);
            line(&[(8.0, 4.6), (8.0, 8.0), (10.4, 9.4)]);
        }
        Icon::Gear => {
            circle(8.0, 8.0, 2.2);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                line(&[(8.0 + 4.3 * a.cos(), 8.0 + 4.3 * a.sin()), (8.0 + 6.1 * a.cos(), 8.0 + 6.1 * a.sin())]);
            }
            circle(8.0, 8.0, 4.4);
        }
        Icon::Terminal => {
            rrect(1.8, 2.8, 14.2, 13.2, 2.0);
            line(&[(4.6, 6.0), (6.8, 8.0), (4.6, 10.0)]);
            line(&[(8.2, 10.4), (11.4, 10.4)]);
        }
        Icon::Folder => {
            line(&[(2.0, 12.6), (2.0, 3.6), (6.2, 3.6), (7.6, 5.2), (14.0, 5.2), (14.0, 12.6), (2.0, 12.6)]);
        }
        Icon::File => {
            line(&[(3.5, 1.8), (9.5, 1.8), (12.5, 4.8), (12.5, 14.2), (3.5, 14.2), (3.5, 1.8)]);
            line(&[(9.5, 1.8), (9.5, 4.8), (12.5, 4.8)]);
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::ChevronDown => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::ChevronRight => line(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        Icon::ChevronLeft => line(&[(10.0, 4.0), (6.0, 8.0), (10.0, 12.0)]),
        Icon::Up => {
            line(&[(8.0, 13.0), (8.0, 3.0)]);
            line(&[(4.0, 7.0), (8.0, 3.0), (12.0, 7.0)]);
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.3);
            line(&[(10.2, 10.2), (13.6, 13.6)]);
        }
        Icon::Minus => line(&[(3.0, 8.0), (13.0, 8.0)]),
        Icon::ZoomIn | Icon::ZoomOut => {
            circle(7.0, 7.0, 4.8);
            line(&[(10.6, 10.6), (13.8, 13.8)]);
            line(&[(4.9, 7.0), (9.1, 7.0)]);
            if icon == Icon::ZoomIn {
                line(&[(7.0, 4.9), (7.0, 9.1)]);
            }
        }
        Icon::TextSize => {
            line(&[(1.8, 13.0), (5.6, 3.0), (9.4, 13.0)]);
            line(&[(3.2, 9.6), (8.0, 9.6)]);
            line(&[(9.6, 13.0), (11.9, 7.0), (14.2, 13.0)]);
        }
        Icon::Sparkle => {
            // Outline sparkle (Lucide-like): a four-point star with concave sides plus a small "+".
            let (cx, cy, r) = (7.0, 9.0, 5.8);
            let tips = [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)];
            let mut pts = vec![];
            for i in 0..4 {
                let (a, b) = (tips[i], tips[(i + 1) % 4]);
                let c = (cx + (a.0 + b.0 - 2.0 * cx) * 0.14, cy + (a.1 + b.1 - 2.0 * cy) * 0.14);
                for j in 0..8 {
                    let t = j as f32 / 8.0;
                    let u = 1.0 - t;
                    pts.push(s(u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1));
                }
            }
            p.add(Shape::closed_line(pts, st));
            line(&[(13.0, 1.6), (13.0, 5.2)]);
            line(&[(11.2, 3.4), (14.8, 3.4)]);
        }
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Check => line(&[(3.0, 8.4), (6.4, 11.6), (13.0, 4.6)]),
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![s(4.6, 2.8), s(13.0, 8.0), s(4.6, 13.2)], col, Stroke::NONE));
        }
        Icon::Stop => frect(4.0, 4.0, 12.0, 12.0, 1.5),
        Icon::Copy => {
            rrect(5.5, 5.5, 13.5, 13.5, 1.6);
            line(&[(10.5, 3.6), (10.5, 2.5), (2.5, 2.5), (2.5, 10.5), (3.6, 10.5)]);
        }
        Icon::Insert => {
            line(&[(2.5, 8.0), (10.0, 8.0)]);
            line(&[(7.2, 5.2), (10.0, 8.0), (7.2, 10.8)]);
            line(&[(13.5, 3.0), (13.5, 13.0)]);
        }
        Icon::Refresh => {
            arc(8.0, 8.0, 5.2, -60.0, 230.0);
            line(&[(10.6, 2.0), (10.8, 4.6), (13.4, 4.2)]);
        }
        Icon::Attach => {
            line(&[(11.2, 5.2), (11.2, 10.8), (10.2, 13.0), (8.0, 13.8), (5.8, 13.0), (4.8, 10.8), (4.8, 4.6), (5.5, 3.0), (7.0, 2.4), (8.5, 3.0), (9.2, 4.6), (9.2, 10.4), (8.8, 11.3), (8.0, 11.6), (7.2, 11.3), (6.9, 10.4), (6.9, 5.8)]);
        }
        Icon::Upload => {
            line(&[(8.0, 10.5), (8.0, 2.5)]);
            line(&[(4.8, 5.6), (8.0, 2.5), (11.2, 5.6)]);
            line(&[(2.5, 10.0), (2.5, 13.5), (13.5, 13.5), (13.5, 10.0)]);
        }
        Icon::Download => {
            line(&[(8.0, 2.5), (8.0, 10.5)]);
            line(&[(4.8, 7.4), (8.0, 10.5), (11.2, 7.4)]);
            line(&[(2.5, 10.0), (2.5, 13.5), (13.5, 13.5), (13.5, 10.0)]);
        }
        Icon::Trash => {
            line(&[(2.5, 4.2), (13.5, 4.2)]);
            line(&[(6.0, 4.2), (6.4, 2.2), (9.6, 2.2), (10.0, 4.2)]);
            line(&[(3.8, 4.2), (4.6, 13.8), (11.4, 13.8), (12.2, 4.2)]);
        }
        Icon::Edit => {
            line(&[(2.5, 13.5), (3.2, 10.6), (11.0, 2.8), (13.2, 5.0), (5.4, 12.8), (2.5, 13.5)]);
            line(&[(9.4, 4.4), (11.6, 6.6)]);
        }
        Icon::Palette => {
            arc(8.0, 8.0, 6.0, 20.0, 340.0);
            line(&[(13.6, 6.0), (11.0, 9.4), (13.0, 10.8)]);
            dot(5.0, 6.6, 1.0);
            dot(8.0, 4.6, 1.0);
            dot(5.4, 10.2, 1.0);
        }
        Icon::Bot => {
            rrect(2.5, 5.0, 13.5, 13.5, 2.5);
            line(&[(8.0, 5.0), (8.0, 2.6)]);
            dot(8.0, 2.2, 1.0);
            dot(5.8, 9.0, 1.1);
            dot(10.2, 9.0, 1.1);
            line(&[(6.2, 11.6), (9.8, 11.6)]);
        }
        Icon::Chat => {
            line(&[(4.0, 2.8), (12.0, 2.8), (13.6, 4.4), (13.6, 9.6), (12.0, 11.2), (7.4, 11.2), (4.2, 13.8), (4.2, 11.2), (4.0, 11.2), (2.4, 9.6), (2.4, 4.4), (4.0, 2.8)]);
        }
        Icon::Warning => {
            line(&[(8.0, 2.0), (14.6, 13.6), (1.4, 13.6), (8.0, 2.0)]);
            line(&[(8.0, 6.2), (8.0, 9.6)]);
            dot(8.0, 11.7, 0.9);
        }
        Icon::Info => {
            circle(8.0, 8.0, 6.0);
            line(&[(8.0, 7.2), (8.0, 11.4)]);
            dot(8.0, 4.9, 0.9);
        }
        Icon::Grid => {
            frect(2.5, 2.5, 7.0, 7.0, 1.2);
            frect(9.0, 2.5, 13.5, 7.0, 1.2);
            frect(2.5, 9.0, 7.0, 13.5, 1.2);
            frect(9.0, 9.0, 13.5, 13.5, 1.2);
        }
        Icon::List => {
            for y in [4.0, 8.0, 12.0] {
                dot(3.2, y, 1.0);
                line(&[(6.0, y), (13.5, y)]);
            }
        }
        Icon::Plug => {
            line(&[(5.5, 1.8), (5.5, 4.8)]);
            line(&[(10.5, 1.8), (10.5, 4.8)]);
            line(&[(3.2, 4.8), (12.8, 4.8), (12.8, 7.6), (10.6, 10.6), (5.4, 10.6), (3.2, 7.6), (3.2, 4.8)]);
            line(&[(8.0, 10.6), (8.0, 14.2)]);
        }
        Icon::Lightning => {
            line(&[(9.6, 1.6), (3.8, 9.0), (7.8, 9.0), (6.4, 14.4), (12.2, 7.0), (8.2, 7.0), (9.6, 1.6)]);
        }
        Icon::Send => {
            line(&[(2.2, 7.6), (13.8, 2.2), (9.6, 13.8), (7.6, 8.6), (2.2, 7.6)]);
            line(&[(7.6, 8.6), (13.8, 2.2)]);
        }
        Icon::Panel => {
            rrect(1.8, 2.6, 14.2, 13.4, 2.0);
            line(&[(9.6, 2.6), (9.6, 13.4)]);
        }
        Icon::Logout => {
            line(&[(6.5, 2.5), (2.5, 2.5), (2.5, 13.5), (6.5, 13.5)]);
            line(&[(6.0, 8.0), (13.5, 8.0)]);
            line(&[(10.6, 5.0), (13.5, 8.0), (10.6, 11.0)]);
        }
        Icon::Tool => {
            line(&[(2.6, 13.4), (8.4, 7.6)]);
            arc(10.6, 5.4, 3.2, 100.0, 400.0);
        }
    }
}

/// Allocates a `size`×`size` square and draws an icon in it.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, col: Color32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_icon(ui.painter(), r, icon, col);
    resp
}

// =====================================================================
// Interaction helpers
// =====================================================================

/// Animated 0..1 hover amount for a response (120 ms ease), for hover fades.
pub fn hover_t(ui: &Ui, resp: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(resp.id.with("hover_t"), resp.hovered(), ANIM_HOVER)
}

/// True when `resp` has focus that came from the keyboard (Tab), not a click.
pub fn has_keyboard_focus(resp: &Response) -> bool {
    matches!(resp.focused_via(), Some(d) if d != egui::FocusDirection::None)
}

/// Draws the 2 px accent focus ring around `rect` when `resp` has keyboard focus (AX-1).
pub fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: u8) {
    if has_keyboard_focus(resp) {
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(radius.saturating_add(2)), Stroke::new(2.0, FOCUS_RING), egui::StrokeKind::Outside);
    }
}

// =====================================================================
// Buttons
// =====================================================================

/// Button variants. One primary style (accent), AI fill only on AI surfaces.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Accent fill, white text: the main action of a view.
    Primary,
    /// Neutral filled: secondary actions.
    Secondary,
    /// No fill until hover: toolbars, icon buttons, tertiary actions.
    Ghost,
    /// Solid AI purple: only for sending to / starting the AI.
    Ai,
    /// Red fill: confirmed destructive actions.
    Danger,
    /// Red text, no fill until hover: a quiet destructive action ("Run" on a risky command).
    DangerText,
}

/// Builder for a styled button; finish with `.ui(ui)`.
pub struct Btn<'a> {
    kind: Kind,
    icon: Option<Icon>,
    text: &'a str,
    small: bool,
    enabled: bool,
    width: Option<f32>,
    tip: Option<&'a str>,
    corners: CornerRadius,
}

/// A button of `kind` with `text` (use `""` with `.icon()` for an icon-only button).
pub fn btn(kind: Kind, text: &str) -> Btn<'_> {
    Btn { kind, icon: None, text, small: false, enabled: true, width: None, tip: None, corners: CornerRadius::same(R_SM) }
}

impl<'a> Btn<'a> {
    /// Adds a leading icon.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Compact 24 px height, 12 px text.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    /// Enables or disables the button.
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    /// Fixed width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Hover tooltip.
    pub fn tip(mut self, t: &'a str) -> Self {
        self.tip = Some(t);
        self
    }

    /// The button's height and its icon/text layout: (height, icon size, gap, text, content width).
    fn layout(&self, ui: &Ui) -> (f32, f32, f32, std::sync::Arc<egui::Galley>, f32) {
        let h = if self.small { H_COMPACT } else { H_CONTROL };
        let font = sb(if self.small { TS_SMALL } else { TS_BODY });
        let isz = if self.small { 14.0 } else { 16.0 };
        let galley = ui.painter().layout_no_wrap(self.text.to_string(), font, Color32::WHITE);
        let gap = if self.icon.is_some() && !self.text.is_empty() { 6.0 } else { 0.0 };
        let content = galley.size().x + self.icon.map(|_| isz).unwrap_or(0.0) + gap;
        (h, isz, gap, galley, content)
    }

    fn size(&self, ui: &Ui) -> Vec2 {
        let (h, _, _, _, content) = self.layout(ui);
        let pad = if self.small { 8.0 } else { 12.0 };
        vec2(self.width.unwrap_or(if self.text.is_empty() { h } else { content + pad * 2.0 }), h)
    }

    /// Draws the button and returns its response.
    pub fn ui(self, ui: &mut Ui) -> Response {
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(self.size(ui), sense);
        self.paint(ui, rect, resp)
    }

    /// Paints the button in `rect` (already allocated, `resp` its interaction).
    fn paint(self, ui: &Ui, rect: Rect, resp: Response) -> Response {
        let (_, isz, gap, galley, content) = self.layout(ui);
        let cr = self.corners;
        if ui.is_rect_visible(rect) {
            let t = if self.enabled { hover_t(ui, &resp) } else { 0.0 };
            let down = self.enabled && resp.is_pointer_button_down_on();
            let filled = |base: Color32| (base, mix(base, Color32::WHITE, 0.10), mix(base, Color32::BLACK, 0.12));
            // (rest, hover, pressed) fills and foreground.
            let ((rest, hov, press), mut fg) = match self.kind {
                Kind::Primary => (filled(ACCENT_FILL), TEXT_ON_FILL),
                Kind::Secondary => ((bg_overlay(), bg_overlay_hover(), bg_overlay_active()), TEXT_PRIMARY),
                Kind::Ghost => ((Color32::TRANSPARENT, white_a(13), white_a(20)), if t > 0.5 { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                Kind::Ai => (filled(AI_FILL), TEXT_ON_FILL),
                Kind::Danger => (filled(DANGER_FILL), TEXT_ON_FILL),
                Kind::DangerText => ((Color32::TRANSPARENT, danger_soft_bg(), tok(hex(0x3D2326), tinted(DANGER_FG, 0.22))), DANGER_FG),
            };
            let mut fill = if down { press } else { mix(rest, hov, t) };
            if !self.enabled {
                fill = if fill.a() == 0 { fill } else { fill.gamma_multiply(0.45) };
                fg = if matches!(self.kind, Kind::Primary | Kind::Ai | Kind::Danger) { Color32::from_white_alpha(150) } else { TEXT_DISABLED };
            }
            let p = ui.painter();
            p.rect_filled(rect, cr, fill);
            let mut x = (rect.center().x - content / 2.0).round();
            if let Some(i) = self.icon {
                paint_icon(p, Rect::from_min_size(pos2(x, rect.center().y - isz / 2.0), Vec2::splat(isz)), i, fg);
                x += isz + gap;
            }
            if !self.text.is_empty() {
                p.galley_with_override_text_color(pos2(x, (rect.center().y - galley.size().y / 2.0).round()), galley, fg);
            }
            focus_ring(ui, &resp, rect, R_SM);
        }
        let label = if self.text.is_empty() { self.tip.unwrap_or("") } else { self.text };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, self.enabled, label));
        let resp = if self.enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        match self.tip {
            Some(t) => resp.on_hover_text(t),
            None => resp,
        }
    }
}

/// `main` with a ▾ segment on its right for a menu of alternatives ("Reconnect ▾"):
/// returns the main part's response and the chevron's (open the menu on that one).
pub fn split_btn(ui: &mut Ui, id: egui::Id, main: Btn<'_>, chevron_tip: &str) -> (Response, Response) {
    let size = main.size(ui);
    let chev_w = if main.small { 20.0 } else { 24.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(size.x + chev_w, size.y), Sense::hover());
    let (l, r) = rect.split_left_right_at_x(rect.left() + size.x);
    let sense = |enabled: bool| if enabled { Sense::click() } else { Sense::hover() };
    let round = CornerRadius::same(R_SM);
    let chev = Btn {
        kind: main.kind,
        icon: Some(Icon::ChevronDown),
        text: "",
        small: true,
        enabled: main.enabled,
        width: Some(chev_w),
        tip: Some(chevron_tip),
        corners: CornerRadius { nw: 0, sw: 0, ..round },
    };
    let main = Btn { corners: CornerRadius { ne: 0, se: 0, ..round }, ..main };
    let left = ui.interact(l, id.with("main"), sense(main.enabled));
    let left = main.paint(ui, l, left);
    let right = ui.interact(r, id.with("menu"), sense(chev.enabled));
    let right = chev.paint(ui, r, right);
    // The seam between the two parts.
    ui.painter().vline(r.left(), r.y_range().shrink(5.0), Stroke::new(1.0, Color32::from_black_alpha(70)));
    (left, right)
}

/// A square icon-only ghost button with a tooltip.
pub fn icon_btn(ui: &mut Ui, i: Icon, tip: &str) -> Response {
    btn(Kind::Ghost, "").icon(i).tip(tip).ui(ui)
}

/// A 32 px icon toggle: `tint` colours the icon and a soft background when selected.
pub fn icon_btn_sel(ui: &mut Ui, i: Icon, tip: &str, selected: bool, tint: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let t = hover_t(ui, &resp);
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(R_SM), tint.gamma_multiply(0.16));
    } else if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), white_a(13).gamma_multiply(t));
    }
    paint_icon(p, rect.shrink(8.0), i, if selected { tint } else { mix(TEXT_TERTIARY, TEXT_PRIMARY, t) });
    focus_ring(ui, &resp, rect, R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

// =====================================================================
// Toggles, chips, tags, segmented controls, menus
// =====================================================================

/// An on/off switch with a label to its right.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), ui_font(TS_BODY), TEXT_PRIMARY);
    let w = 32.0 + if label.is_empty() { 0.0 } else { 10.0 + galley.size().x };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, ANIM_HOVER);
    let h = hover_t(ui, &resp);
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(32.0, 18.0));
    let p = ui.painter();
    let off_col = mix(border_default(), border_strong(), h);
    p.rect_filled(track, CornerRadius::same(9), mix(off_col, ACCENT_FILL, t));
    let x = track.left() + 9.0 + t * 14.0;
    p.circle_filled(pos2(x, track.center().y), 6.5, mix(hex(0xC9CDD6), Color32::WHITE, t.max(h)));
    if !label.is_empty() {
        p.galley(pos2(track.right() + 10.0, rect.center().y - galley.size().y / 2.0), galley, TEXT_PRIMARY);
    }
    focus_ring(ui, &resp, track, 9);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small selectable chip (28 px, radius 6); returns its response.
pub fn chip(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), sb(TS_SMALL), TEXT_PRIMARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, H_CONTROL), Sense::click());
    let t = hover_t(ui, &resp);
    let p = ui.painter();
    let (fill, fg, stroke) = if selected {
        (accent_soft_bg(), TEXT_PRIMARY, ACCENT_FG.gamma_multiply(0.7))
    } else {
        (BG_HOVER.gamma_multiply(t), mix(TEXT_SECONDARY, TEXT_PRIMARY, t), mix(border_default(), border_strong(), t))
    };
    p.rect_filled(rect, CornerRadius::same(R_SM), fill);
    p.rect_stroke(rect, CornerRadius::same(R_SM), Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    p.galley_with_override_text_color((rect.center() - galley.size() / 2.0).round(), galley, fg);
    focus_ring(ui, &resp, rect, R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small non-interactive tag/badge (20 px, radius 4) in a semantic tone, e.g. "Destructive".
pub fn tag(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    tag_icon(ui, None, text, tone)
}

/// A tag with an optional leading icon.
pub fn tag_icon(ui: &mut Ui, i: Option<Icon>, text: &str, tone: Tone) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), sb(TS_MICRO), tone.fg());
    let iw = if i.is_some() { 16.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 14.0 + iw, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(R_XS), tone.soft());
    let mut x = rect.left() + 7.0;
    if let Some(i) = i {
        paint_icon(p, Rect::from_min_size(pos2(x - 1.0, rect.center().y - 6.0), Vec2::splat(12.0)), i, tone.fg());
        x += iw;
    }
    p.galley(pos2(x, (rect.center().y - galley.size().y / 2.0).round()), galley, tone.fg());
    resp
}

/// A keyboard-shortcut hint ("Ctrl+K") in a small bordered box.
pub fn kbd(ui: &mut Ui, keys: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(keys.to_string(), ui_font(TS_MICRO), TEXT_TERTIARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 10.0, 18.0), Sense::hover());
    paint_kbd(ui.painter(), rect, galley);
    resp
}

/// Paints a kbd box with an already laid-out galley into `rect`.
pub fn paint_kbd(p: &Painter, rect: Rect, galley: std::sync::Arc<egui::Galley>) {
    p.rect_filled(rect, CornerRadius::same(R_XS), bg_overlay());
    p.rect_stroke(rect, CornerRadius::same(R_XS), stroke_default(), egui::StrokeKind::Inside);
    p.galley((rect.center() - galley.size() / 2.0).round(), galley, TEXT_TERTIARY);
}

/// A status dot with a soft halo.
pub fn status_dot(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(c, 6.0, col.gamma_multiply(0.20));
    p.circle_filled(c, 3.5, col);
}

/// What a control chip shows at its left edge.
pub enum ChipMark {
    None,
    Icon(Icon),
    /// Effort bars: `filled` of 5, or an "A" for auto when 0.
    Bars(u8),
    /// A coloured dot.
    Dot(Color32),
    /// A coding agent's brand mark (agent_icons).
    Brand(crate::agent_icons::Brand),
}

/// A compact control under the AI input ("Effort: High ▾"): a 24 px chip with a
/// mark, a label and a chevron. `tint` colours it when the control is switched on.
pub fn control_chip(ui: &mut Ui, mark: ChipMark, text: &str, tint: Option<Color32>, chevron: bool) -> Response {
    let font = ui_font(TS_SMALL);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TEXT_PRIMARY);
    let mark_w = match mark {
        ChipMark::None => 0.0,
        ChipMark::Bars(_) => 16.0,
        _ => 14.0,
    };
    let gap = if mark_w > 0.0 && !text.is_empty() { 6.0 } else { 0.0 };
    let w = 8.0 + mark_w + gap + galley.size().x + if chevron { 16.0 } else { 0.0 } + if text.is_empty() && !chevron { 5.0 } else { 8.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, H_COMPACT), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &resp);
        let p = ui.painter();
        let (fill, fg) = match tint {
            Some(c) => (c.gamma_multiply(0.12 + 0.08 * t), mix(c, Color32::WHITE, 0.25)),
            None => (white_a(13).gamma_multiply(t), mix(TEXT_SECONDARY, TEXT_PRIMARY, t)),
        };
        p.rect_filled(rect, CornerRadius::same(R_SM), fill);
        let mut x = rect.left() + 8.0;
        let cy = rect.center().y;
        match mark {
            ChipMark::None => {}
            ChipMark::Icon(i) => paint_icon(p, Rect::from_min_size(pos2(x, cy - 7.0), Vec2::splat(14.0)), i, fg),
            ChipMark::Brand(b) => crate::agent_icons::paint(p, Rect::from_min_size(pos2(x, cy - 7.0), Vec2::splat(14.0)), b),
            ChipMark::Dot(c) => {
                p.circle_filled(pos2(x + 6.0, cy), 3.5, c);
            }
            ChipMark::Bars(n) => {
                if n == 0 {
                    p.text(pos2(x + 7.0, cy), egui::Align2::CENTER_CENTER, "A", sb(TS_MICRO), fg);
                } else {
                    for i in 0..5u8 {
                        let h = 4.0 + i as f32 * 2.0;
                        let r = Rect::from_min_max(pos2(x + i as f32 * 3.2, cy + 6.0 - h), pos2(x + i as f32 * 3.2 + 2.2, cy + 6.0));
                        p.rect_filled(r, 0.8, if i < n { fg } else { fg.gamma_multiply(0.25) });
                    }
                }
            }
        }
        x += mark_w + gap;
        p.galley_with_override_text_color(pos2(x, (cy - galley.size().y / 2.0).round()), galley.clone(), fg);
        if chevron {
            paint_icon(p, Rect::from_center_size(pos2(rect.right() - 13.0, cy), Vec2::splat(11.0)), Icon::ChevronDown, fg);
        }
        focus_ring(ui, &resp, rect, R_SM);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One row of a control chip's menu: a tick when chosen, the name and a short description.
pub fn menu_choice(ui: &mut Ui, selected: bool, name: &str, desc: &str) -> Response {
    let w = ui.available_width().max(240.0);
    let name_g = ui.painter().layout_no_wrap(name.to_string(), ui_font(TS_BODY), TEXT_PRIMARY);
    let desc_g = if desc.is_empty() { None } else { Some(ui.painter().layout(desc.to_string(), ui_font(TS_SMALL), TEXT_TERTIARY, w - 36.0)) };
    let h = 7.0 + name_g.size().y + desc_g.as_ref().map(|g| g.size().y + 1.0).unwrap_or(0.0) + 7.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    if resp.hovered() || has_keyboard_focus(&resp) {
        p.rect_filled(rect, CornerRadius::same(R_SM), BG_HOVER.gamma_multiply(1.6));
    }
    if selected {
        paint_icon(p, Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 8.0), Vec2::splat(14.0)), Icon::Check, ACCENT_FG);
    }
    let x = rect.left() + 30.0;
    let ny = rect.top() + 7.0;
    let nh = name_g.size().y;
    p.galley(pos2(x, ny), name_g, TEXT_PRIMARY);
    if let Some(g) = desc_g {
        p.galley(pos2(x, ny + nh + 1.0), g, TEXT_TERTIARY);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A context/popup menu row (CX-1): optional icon, label, right-aligned shortcut,
/// danger styling. 28 px tall, hover `BG_HOVER` with radius 6. Inside an egui
/// menu/popup a click closes the menu.
pub fn menu_item(ui: &mut Ui, i: Option<Icon>, text: &str, shortcut: &str, danger: bool) -> Response {
    menu_item_ex(ui, i, text, shortcut, danger, true)
}

/// [`menu_item`] that can be disabled (greyed out, not clickable).
pub fn menu_item_ex(ui: &mut Ui, i: Option<Icon>, text: &str, shortcut: &str, danger: bool, enabled: bool) -> Response {
    let label_w = ui.painter().layout_no_wrap(text.to_string(), ui_font(TS_BODY), TEXT_PRIMARY).size().x;
    let sc_w = if shortcut.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(shortcut.to_string(), ui_font(TS_SMALL), TEXT_TERTIARY).size().x + 24.0 };
    let need = 10.0 + if i.is_some() { 24.0 } else { 0.0 } + label_w + sc_w + 12.0;
    let w = if ui.is_sizing_pass() { need.max(180.0) } else { ui.available_width().max(need).max(180.0) };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, H_CONTROL), sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = enabled && (resp.hovered() || has_keyboard_focus(&resp));
        if hot {
            p.rect_filled(rect, CornerRadius::same(R_SM), if danger { danger_soft_bg() } else { BG_ACTIVE });
        }
        let (fg, ic) = if !enabled {
            (TEXT_DISABLED, TEXT_DISABLED)
        } else if danger {
            (DANGER_FG, DANGER_FG)
        } else {
            (TEXT_PRIMARY, if hot { TEXT_PRIMARY } else { TEXT_SECONDARY })
        };
        let mut x = rect.left() + 10.0;
        if let Some(i) = i {
            paint_icon(p, Rect::from_min_size(pos2(x, rect.center().y - 7.0), Vec2::splat(14.0)), i, ic);
            x += 24.0;
        }
        p.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, text, ui_font(TS_BODY), fg);
        if !shortcut.is_empty() {
            p.text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, shortcut, ui_font(TS_SMALL), TEXT_TERTIARY);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A hairline separator between menu groups (1 px `border_subtle()`, 4 px margins).
pub fn menu_separator(ui: &mut Ui) {
    let w = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (r, _) = ui.allocate_exact_size(vec2(w, 9.0), Sense::hover());
    ui.painter().hline(r.x_range().shrink(2.0), r.center().y.round() + 0.5, stroke_default());
}

/// A small uppercase group label inside a menu ("RECENT HOSTS").
pub fn menu_header(ui: &mut Ui, text: &str) {
    let w = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    ui.painter().text(
        pos2(r.left() + 10.0, r.center().y + 2.0),
        egui::Align2::LEFT_CENTER,
        text.to_uppercase(),
        sb(TS_MICRO),
        TEXT_TERTIARY,
    );
}

/// Opens a styled context menu (menu frame, 180 px min width) on right-click of `resp`.
/// Fill it with [`menu_item`], [`menu_separator`] and [`menu_header`].
pub fn context_menu(resp: &Response, contents: impl FnOnce(&mut Ui)) {
    egui::Popup::context_menu(resp).frame(menu_frame()).show(|ui| {
        ui.set_min_width(200.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        contents(ui);
    });
}

/// Opens a styled drop-down menu under `resp` when it is clicked (menu frame, 4 px gap).
pub fn dropdown_menu(resp: &Response, contents: impl FnOnce(&mut Ui)) {
    egui::Popup::menu(resp).frame(menu_frame()).gap(4.0).show(|ui| {
        ui.set_min_width(200.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        contents(ui);
    });
}

// ---------------------------------------------------------------------
// Select / combo box (ED-2, AP-2): replaces egui's ComboBox look.
// ---------------------------------------------------------------------

/// Builder for a custom select. Start with [`select`], finish with [`Select::show`].
///
/// ```ignore
/// style::select("group", current_name).width(240.0).show(ui, |ui| {
///     for g in groups {
///         if style::select_option(ui, g == current, g).clicked() { current = g.clone(); }
///     }
/// });
/// ```
pub struct Select {
    salt: egui::IdSalt,
    text: String,
    width: Option<f32>,
    quiet: bool,
    icon: Option<Icon>,
    enabled: bool,
    tip: Option<String>,
    placeholder: bool,
    keep_open: bool,
}

/// A select showing `text` (the current value). Default: a 28 px field-like button
/// (`bg_input()`, radius 6, 1 px border) with a small chevron; `.quiet()` gives a
/// borderless text button with a chevron for headers and toolbars.
pub fn select(id_salt: impl std::hash::Hash + std::fmt::Debug, text: impl Into<String>) -> Select {
    Select { salt: egui::IdSalt::new(("termai_select", id_salt)), text: text.into(), width: None, quiet: false, icon: None, enabled: true, tip: None, placeholder: false, keep_open: false }
}

impl Select {
    /// Fixed width of the button (the popup is at least this wide). Default: fits the text.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Borderless text button with a chevron for a header or toolbar.
    #[allow(dead_code)]
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
    /// Leading icon inside the button.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Enables/disables the select.
    #[allow(dead_code)]
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    /// Hover tooltip.
    #[allow(dead_code)]
    pub fn tip(mut self, t: impl Into<String>) -> Self {
        self.tip = Some(t.into());
        self
    }
    /// Clicks inside the popup do not close it (for a filter field); options call
    /// `ui.close()` themselves, and `contents` brings its own scroll area.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }
    /// Shows the text in the placeholder colour (nothing chosen yet).
    pub fn placeholder(mut self, p: bool) -> Self {
        self.placeholder = p;
        self
    }

    /// Draws the button and, when open, the popup filled by `contents`
    /// (use [`select_option`] / [`select_option_desc`] rows; a click closes it).
    /// Returns the button's response.
    pub fn show(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui)) -> Response {
        let font = if self.quiet { sb(TS_SMALL) } else { ui_font(TS_BODY) };
        let h = if self.quiet { H_COMPACT } else { H_CONTROL };
        let pad = if self.quiet { 8.0 } else { 10.0 };
        let icon_w = if self.icon.is_some() { 20.0 } else { 0.0 };
        let chevron_w = 18.0;
        let natural = ui.painter().layout_no_wrap(self.text.clone(), font.clone(), TEXT_PRIMARY).size().x;
        let w = self.width.unwrap_or(pad + icon_w + natural + 6.0 + chevron_w + pad - 6.0).min(ui.available_width().max(60.0));
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let rect = ui.allocate_space(vec2(w, h)).1;
        let resp = ui.interact(rect, ui.make_persistent_id(self.salt), sense);
        let popup_id = egui::Popup::default_response_id(&resp);
        // `--demo select`: open the first select drawn, for a screenshot.
        let demo_flag = egui::Id::unique("termai_demo_open_select");
        if ui.ctx().data_mut(|d| d.remove_temp::<bool>(demo_flag)).unwrap_or(false) {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        if ui.is_rect_visible(rect) {
            let t = if self.enabled { hover_t(ui, &resp) } else { 0.0 };
            let p = ui.painter();
            let cr = CornerRadius::same(R_SM);
            if self.quiet {
                let fill = if open { BG_ACTIVE } else { BG_HOVER.gamma_multiply(t * 1.4) };
                p.rect_filled(rect, cr, fill);
            } else {
                p.rect_filled(rect, cr, bg_input());
                let stroke = if open { Stroke::new(1.0, ACCENT_FG) } else { Stroke::new(1.0, mix(border_default(), border_strong(), t)) };
                p.rect_stroke(rect, cr, stroke, egui::StrokeKind::Inside);
            }
            let fg = if !self.enabled {
                TEXT_DISABLED
            } else if self.placeholder {
                TEXT_TERTIARY
            } else if self.quiet {
                mix(TEXT_SECONDARY, TEXT_PRIMARY, t.max(open as u8 as f32))
            } else {
                TEXT_PRIMARY
            };
            let mut x = rect.left() + pad;
            if let Some(i) = self.icon {
                paint_icon(p, Rect::from_min_size(pos2(x, rect.center().y - 7.0), Vec2::splat(14.0)), i, fg);
                x += icon_w;
            }
            let max_text = (rect.right() - pad - chevron_w - x).max(10.0);
            let shown = elide(ui, &self.text, font.clone(), max_text);
            p.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, shown, font, fg);
            let chev_col = if self.enabled { if open { TEXT_PRIMARY } else { mix(TEXT_TERTIARY, TEXT_SECONDARY, t) } } else { TEXT_DISABLED };
            paint_icon(p, Rect::from_center_size(pos2(rect.right() - pad - 5.0, rect.center().y), Vec2::splat(12.0)), Icon::ChevronDown, chev_col);
            focus_ring(ui, &resp, rect, R_SM);
        }
        let text = self.text.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, self.enabled, &text));
        let resp = if self.enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        let resp = match &self.tip {
            Some(t) if !open => resp.on_hover_text(t),
            _ => resp,
        };
        let min_w = rect.width();
        let keep_open = self.keep_open;
        let close = if keep_open { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
        egui::Popup::menu(&resp).frame(menu_frame()).gap(4.0).align(egui::RectAlign::BOTTOM_START).close_behavior(close).show(|ui| {
            // The frame adds 6 px a side; match the button's width exactly.
            ui.set_min_width((min_w - 12.0).max(148.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            if keep_open {
                contents(ui);
            } else {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, contents);
            }
        });
        resp
    }
}

/// One option row in a [`select`] popup: label on the left, a check mark on the
/// right when it is the current value.
pub fn select_option(ui: &mut Ui, selected: bool, text: &str) -> Response {
    select_option_desc(ui, selected, text, "")
}

/// A [`select`] option with a secondary description line under the label.
pub fn select_option_desc(ui: &mut Ui, selected: bool, text: &str, desc: &str) -> Response {
    let label_w = ui.painter().layout_no_wrap(text.to_string(), ui_font(TS_BODY), TEXT_PRIMARY).size().x;
    let w = if ui.is_sizing_pass() { label_w + 48.0 } else { ui.available_width().max(label_w + 48.0) };
    let desc_g = if desc.is_empty() { None } else { Some(ui.painter().layout(desc.to_string(), ui_font(TS_SMALL), TEXT_TERTIARY, (w - 44.0).max(80.0))) };
    let h = match &desc_g {
        Some(g) => (8.0 + 17.0 + g.size().y + 8.0).max(H_ROW),
        None => H_CONTROL,
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() || has_keyboard_focus(&resp) {
            p.rect_filled(rect, CornerRadius::same(R_SM), BG_ACTIVE);
        }
        let x = rect.left() + 10.0;
        match desc_g {
            Some(g) => {
                p.text(pos2(x, rect.top() + 8.0), egui::Align2::LEFT_TOP, text, ui_font(TS_BODY), TEXT_PRIMARY);
                p.galley(pos2(x, rect.top() + 8.0 + 17.0), g, TEXT_TERTIARY);
            }
            None => {
                p.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, text, ui_font(TS_BODY), if selected { TEXT_PRIMARY } else { TEXT_SECONDARY });
            }
        }
        if selected {
            let cy = if desc.is_empty() { rect.center().y } else { rect.top() + 16.0 };
            paint_icon(p, Rect::from_center_size(pos2(rect.right() - 16.0, cy), Vec2::splat(14.0)), Icon::Check, ACCENT_FG);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------------
// Toasts (AX-5)
// ---------------------------------------------------------------------

/// What a toast reports; picks its icon and colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

impl ToastKind {
    /// Guesses the kind from the message text (used by `App::toast`).
    pub fn guess(text: &str) -> Self {
        let l = text.to_lowercase();
        let bad = ["could not", "couldn't", "can't", "cannot", "failed", "error", "not saved", "needs ", "unable"];
        let good = ["copied", "saved", "imported", "sent ", "found ", "connected", "added", "deleted", "removed", "created", "generated", "started"];
        if bad.iter().any(|b| l.contains(b)) {
            ToastKind::Error
        } else if good.iter().any(|g| l.starts_with(g) || l.contains(&format!(" {g}"))) {
            ToastKind::Success
        } else {
            ToastKind::Info
        }
    }
    /// Icon of the kind.
    pub fn icon(self) -> Icon {
        match self {
            ToastKind::Info => Icon::Info,
            ToastKind::Success => Icon::Check,
            ToastKind::Error => Icon::Warning,
        }
    }
    /// Icon colour of the kind.
    pub fn color(self) -> Color32 {
        match self {
            ToastKind::Info => ACCENT_FG,
            ToastKind::Success => SUCCESS,
            ToastKind::Error => DANGER_FG,
        }
    }
}

/// A row of options inside one rounded track, the chosen one raised.
pub fn segmented<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, Option<Icon>, &str)]) -> bool {
    let font = sb(TS_SMALL);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, i, t)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), TEXT_PRIMARY).size().x + if i.is_some() { 20.0 } else { 0.0 } + 22.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, H_CONTROL), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(R_SM + 1), bg_input());
    ui.painter().rect_stroke(rect, CornerRadius::same(R_SM + 1), stroke_subtle(), egui::StrokeKind::Inside);
    let mut x = rect.left() + 2.0;
    let mut changed = false;
    for ((v, ic, t), w) in options.iter().zip(widths) {
        let r = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(w, H_CONTROL - 4.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", t)), Sense::click());
        let sel = v == value;
        let p = ui.painter();
        if sel {
            p.rect_filled(r, CornerRadius::same(R_SM - 1), bg_overlay());
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(R_SM - 1), BG_HOVER);
        }
        let fg = if sel { TEXT_PRIMARY } else if resp.hovered() { TEXT_SECONDARY } else { TEXT_TERTIARY };
        let g = p.layout_no_wrap(t.to_string(), font.clone(), fg);
        let content = g.size().x + if ic.is_some() { 20.0 } else { 0.0 };
        let mut cx = (r.center().x - content / 2.0).round();
        if let Some(i) = ic {
            paint_icon(p, Rect::from_min_size(pos2(cx, r.center().y - 7.0), Vec2::splat(14.0)), *i, if sel { if *i == Icon::Sparkle || *i == Icon::Bot { AI_FG } else { ACCENT_FG } } else { fg });
            cx += 20.0;
        }
        p.galley(pos2(cx, (r.center().y - g.size().y / 2.0).round()), g, fg);
        focus_ring(ui, &resp, r, R_SM - 1);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, *t));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !sel {
            *value = v.clone();
            changed = true;
        }
        x += w;
    }
    changed
}

/// A "−  value  +" stepper for small numbers.
pub fn stepper(ui: &mut Ui, value: &mut f32, step: f32, min: f32, max: f32, unit: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if btn(Kind::Secondary, "−").width(28.0).ui(ui).clicked() {
            *value = (*value - step).max(min);
            changed = true;
        }
        ui.add_sized([54.0, H_CONTROL], egui::Label::new(RichText::new(format!("{}{unit}", *value as i32)).color(TEXT_PRIMARY).sb()));
        if btn(Kind::Secondary, "+").width(28.0).ui(ui).clicked() {
            *value = (*value + step).min(max);
            changed = true;
        }
    });
    changed
}

/// A styled single-line field (28 px, tertiary placeholder).
pub fn field<'t>(text: &'t mut String, hint: &str) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(text).hint_text(RichText::new(hint).color(TEXT_TERTIARY)).margin(vec2(10.0, 6.0))
}

/// A styled single-line mono field (commands, paths, addresses).
pub fn field_mono<'t>(text: &'t mut String, hint: &str) -> egui::TextEdit<'t> {
    field(text, hint).font(mono(12.5))
}

// =====================================================================
// Cards, frames, headers
// =====================================================================

/// Avatar tile with an icon, flat fill.
pub fn icon_badge(painter: &Painter, center: Pos2, radius: f32, color: Color32, i: Icon) {
    let r = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    painter.rect_filled(r, CornerRadius::same((radius * 0.45) as u8), color);
    paint_icon(painter, r.shrink(radius * 0.5), i, Color32::WHITE);
}

/// A stable, muted avatar colour for `text` (white text passes AA on all of them).
pub fn color_for(text: &str) -> Color32 {
    const P: [Color32; 7] = [hex(0x3A5BA0), hex(0x9A4F2E), hex(0x2D7A5F), hex(0x6650B0), hex(0x9C3F68), hex(0x24708C), hex(0x86651F)];
    let h = text.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    P[(h as usize) % P.len()]
}

/// Shortens `text` with "…" so it fits `max_w` in `font`.
pub fn elide(ui: &Ui, text: &str, font: FontId, max_w: f32) -> String {
    let w = |s: &str| ui.ctx().fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), TEXT_PRIMARY).size().x);
    if w(text) <= max_w {
        return text.to_string();
    }
    // The longest prefix that fits with the "…", found by binary search: a prefix is never
    // wider than a longer one. Dropping one character at a time laid the text out once per
    // character, and every frame (a long agent command took seconds to show).
    let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let fits = |k: usize| w(&format!("{}…", &text[..starts[k]])) <= max_w;
    let (mut lo, mut hi) = (0, starts.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!("{}…", &text[..starts.get(lo).copied().unwrap_or(0)])
}

/// Section label: 11 px uppercase, letter-spaced, tertiary (TY-5).
pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(SP_12);
    ui.label(RichText::new(text.to_uppercase()).color(TEXT_TERTIARY).size(TS_MICRO).sb().extra_letter_spacing(0.6));
    ui.add_space(SP_2);
}

/// Section header with a title on the left and actions (`right`) right-aligned.
pub fn section_header(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui)) {
    ui.add_space(SP_12);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title.to_uppercase()).color(TEXT_TERTIARY).size(TS_MICRO).sb().extra_letter_spacing(0.6));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(SP_2);
}

/// Form field label: 12 px, secondary.
pub fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(TEXT_SECONDARY).size(TS_SMALL));
}

/// A plain frame with a fill and uniform margin (panels, bars).
pub fn frame(fill: Color32, margin: i8) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::same(margin))
}

/// A tinted callout frame (banners, AI blocks, warnings) in `tone`.
pub fn callout_frame(tone: Tone) -> egui::Frame {
    egui::Frame::new()
        .fill(tone.soft())
        .stroke(Stroke::new(1.0, tone.fg().gamma_multiply(0.28)))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(egui::Margin::symmetric(14, 10))
}

/// Menu / popover frame: overlay fill, default border, radius 8, popup shadow.
pub fn menu_frame() -> egui::Frame {
    egui::Frame::new().fill(bg_popup()).stroke(stroke_default()).corner_radius(CornerRadius::same(R_MD)).inner_margin(egui::Margin::same(6)).shadow(SHADOW_POPUP)
}

/// Dialog / palette / toast frame: overlay fill, default border, radius 12, dialog shadow.
pub fn dialog_frame() -> egui::Frame {
    egui::Frame::new().fill(bg_popup()).stroke(stroke_default()).corner_radius(CornerRadius::same(R_LG)).inner_margin(egui::Margin::same(16)).shadow(SHADOW_DIALOG)
}

/// Page heading (22 px SemiBold) with an optional secondary description.
pub fn heading(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).size(TS_PAGE).semibold().color(TEXT_PRIMARY));
    if !sub.is_empty() {
        ui.add_space(SP_2);
        ui.label(RichText::new(sub).color(TEXT_SECONDARY).size(TS_BODY));
    }
    ui.add_space(SP_16);
}

/// Centred empty state: icon tile, title and description.
pub fn empty_state(ui: &mut Ui, i: Icon, title: &str, text: &str) {
    ui.add_space(SP_32);
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(R_LG), bg_elevated());
        ui.painter().rect_stroke(r, CornerRadius::same(R_LG), stroke_subtle(), egui::StrokeKind::Inside);
        paint_icon(ui.painter(), r.shrink(14.0), i, TEXT_SECONDARY);
        ui.add_space(SP_12);
        ui.label(RichText::new(title).size(TS_TITLE).sb().color(TEXT_PRIMARY));
        ui.add_space(SP_2);
        ui.label(RichText::new(text).color(TEXT_TERTIARY));
    });
    ui.add_space(SP_24);
}

/// Lays out `add` in a column at most `max_w` wide, centred in the available
/// width (CH-6: pages use `PAGE_MAX_W`).
pub fn centered<R>(ui: &mut Ui, max_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_rect_before_wrap();
    let w = avail.width().min(max_w);
    let left = (avail.left() + (avail.width() - w) / 2.0).round();
    let rect = Rect::from_min_size(pos2(left, avail.top()), vec2(w, avail.height()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), add).inner
}

/// A thin horizontal divider in `border_subtle()`.
pub fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, stroke_subtle());
}

/// A thin vertical divider of `height` in `border_subtle()` (toolbars, tab bar).
pub fn divider_v(ui: &mut Ui, height: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, border_default()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elide_keeps_the_longest_prefix_that_fits() {
        let ctx = egui::Context::default();
        let font = mono(TS_SMALL);
        let texts = ["sudo midclt call iscsi.global.sessions | python3 -c \"import sys,json\"; echo ---DMESG---; sudo dmesg -T | tail -n 100", "short", "", "ünïcödé ✓ text — with wide glyphs 漢字かな"];
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let w = |s: &str| ui.ctx().fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), TEXT_PRIMARY).size().x);
            for text in texts {
                for max_w in [-1.0, 0.0, 5.0, 40.0, 123.0, 300.0, 5000.0] {
                    // What dropping one character at a time gives.
                    let mut chars: Vec<char> = text.chars().collect();
                    let mut want = if w(text) <= max_w { Some(text.to_string()) } else { None };
                    while want.is_none() && !chars.is_empty() {
                        chars.pop();
                        let s = chars.iter().collect::<String>() + "…";
                        if w(&s) <= max_w {
                            want = Some(s);
                        }
                    }
                    assert_eq!(elide(ui, text, font.clone(), max_w), want.unwrap_or_else(|| "…".into()), "{text:?} at {max_w}");
                }
            }
        });
        out.textures_delta.clear();
    }
}

