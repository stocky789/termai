//! The AI conversation's rendering (Agent C, phase 2): the chat / agent
//! conversation (messages, code blocks, agent steps, approvals, plans, tool calls),
//! the AI input's slash-command popup and its single controls row. ai_timeline.rs
//! puts the conversation into the terminal's timeline as cards between the shell's
//! blocks; ai_bar.rs puts the input and controls in the bottom bar's AI mode.
//!
//! QA findings addressed here: AP-1…AP-5, CM-1…CM-8, AG-1…AG-9, AI-1…AI-7,
//! DG-2…DG-4 (visual QA IDs).

use std::ops::Range;

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Key, Rect, RichText, Stroke};

use crate::ai::{self, Role, Segment};
use crate::app::{App, ItemKind, Session};
use crate::danger::{self, DangerInfo, Severity};
use crate::style::{self, btn, Icon, Kind, RichExt, Tone};
use crate::workspace::Act;

/// What the AI views need from the app besides the session.
pub struct PanelInfo<'a> {
    pub model_loads: &'a ModelLoads,
    pub id: u64,
    pub engine: &'a str,
    /// The Agent-mode harness by name ("TermAI", "Claude Code"…).
    pub engine_name: &'a str,
    pub ai: &'a crate::vault::AiSettings,
    /// What the AI input's @ list offers (empty until an "@" is typed; mentions.rs).
    pub mentions: &'a [crate::mentions::Cand],
}

/// Where loading a coding agent's models without a session stands (app::load_agent_models).
/// Loaded models go to the settings (`acp_models`) and leave no entry.
#[derive(Clone, PartialEq)]
pub enum ModelLoad {
    Loading,
    /// The agent works but has no models to pick from.
    NoModels,
    Failed(String),
}

/// By agent id.
pub type ModelLoads = std::collections::BTreeMap<String, ModelLoad>;

/// TermAI's own slash commands (shown when the input starts with "/").
const BUILTIN_SLASH: &[(&str, &str)] = &[
    ("clear", "Start a new conversation"),
    ("compact", "Compact older conversation history to free up context"),
    ("model", "Show or change the model: /model <name>"),
    ("effort", "Thinking effort: auto, low, medium, high, xhigh, max"),
    ("fast", "Turn fast mode on or off"),
    ("mode", "Permissions: ask, read_only, safe, full, plan"),
    ("plan", "Plan only: commands are proposed, nothing runs"),
    ("explain", "Explain the latest terminal output"),
    ("cmd", "Suggest one shell command: /cmd <what to do>"),
    ("export", "Save the full transcript (conversation, tool calls, errors, terminal) to a file"),
    ("help", "List the commands"),
];

/// How long a destructive Run stays armed for its confirming second click (DG-4).
const CONFIRM_SECS: f64 = 4.0;
/// Command output and code blocks show this many lines before "Show all".
const FOLD_LINES: usize = 12;
/// Diff lines shown before "Show all".
const DIFF_LINES: usize = 24;

/// A 28 px ghost button with a "⋯" glyph (no such icon in the set).
pub(crate) fn dots_btn(ui: &mut egui::Ui, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(style::H_CONTROL, style::H_CONTROL), egui::Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE.gamma_multiply(t));
    }
    let col = style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t);
    for dx in [-5.0, 0.0, 5.0] {
        p.circle_filled(rect.center() + vec2(dx, 0.0), 1.4, col);
    }
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

// =====================================================================
// Input controls row, slash commands
// =====================================================================

pub(crate) fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The slash-command list above the input (AI-6), styled like a menu.
pub(crate) fn slash_popup(ui: &mut egui::Ui, s: &mut Session, use_acp: bool, id: u64, acts: &mut Vec<Act>) {
    let typing_slash = s.chat_input.starts_with('/') && !s.chat_input.contains(char::is_whitespace);
    if !typing_slash {
        return;
    }
    let q = s.chat_input.trim_start_matches('/').to_lowercase();
    let mut list: Vec<(String, String, bool)> = vec![];
    if use_acp {
        for c in &s.acp_commands {
            list.push((c.name.clone(), if c.hint.is_empty() { c.description.clone() } else { format!("{} · {}", c.description, c.hint) }, true));
        }
    }
    for (n, d) in BUILTIN_SLASH {
        if !list.iter().any(|x| x.0 == *n) {
            list.push((n.to_string(), d.to_string(), false));
        }
    }
    list.retain(|x| x.0.to_lowercase().starts_with(&q) || (q.len() > 1 && x.0.to_lowercase().contains(&q)));
    if list.is_empty() {
        return;
    }
    s.slash_sel = s.slash_sel.min(list.len() - 1);
    let (up, down, tab) = ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Tab)));
    if up {
        s.slash_sel = s.slash_sel.saturating_sub(1);
    }
    if down {
        s.slash_sel = (s.slash_sel + 1).min(list.len() - 1);
    }
    if tab {
        acts.push(Act::SlashPick(list[s.slash_sel].0.clone()));
    }
    style::menu_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(("slash", id)).max_height(232.0).show(ui, |ui| {
            for (i, (n, d, from_agent)) in list.iter().enumerate() {
                let sel = i == s.slash_sel;
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_CONTROL + 4.0), egui::Sense::click());
                let p = ui.painter();
                if sel || resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(style::R_SM), if sel { style::BG_ACTIVE } else { style::BG_HOVER });
                }
                let g = p.layout_no_wrap(format!("/{n}"), style::mono(style::TS_SMALL), style::TEXT_PRIMARY);
                let nw = g.size().x;
                p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, style::TEXT_PRIMARY);
                // Source as a tiny badge.
                let tag = if *from_agent { "agent" } else { "TermAI" };
                let tone = if *from_agent { Tone::Ai } else { Tone::Neutral };
                let tg = p.layout_no_wrap(tag.to_string(), style::sb(style::TS_MICRO), tone.fg());
                let tw = tg.size().x + 10.0;
                let tr = Rect::from_center_size(pos2(rect.right() - 8.0 - tw / 2.0, rect.center().y), vec2(tw, 16.0));
                p.rect_filled(tr, CornerRadius::same(style::R_XS), tone.soft());
                p.galley(tr.center() - tg.size() / 2.0, tg, tone.fg());
                let dw = (rect.width() - nw - tw - 44.0).max(20.0);
                let dtext = style::elide(ui, d, style::ui_font(style::TS_SMALL), dw);
                ui.painter().text(pos2(rect.left() + 22.0 + nw, rect.center().y), egui::Align2::LEFT_CENTER, dtext, style::ui_font(style::TS_SMALL), style::TEXT_TERTIARY);
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    acts.push(Act::SlashPick(n.clone()));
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
            style::kbd(ui, "Tab");
            ui.label(RichText::new("insert").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
        });
        ui.add_space(style::SP_2);
    });
    ui.add_space(style::SP_8);
}

/// A 28 px round icon button: AI fill when `primary`, neutral otherwise (AI-5).
pub(crate) fn round_btn(ui: &mut egui::Ui, icon: Icon, primary: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(style::H_CONTROL, style::H_CONTROL), egui::Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let (fill, fg) = if primary {
        (style::mix(style::AI_FILL, Color32::WHITE, 0.10 * t), style::TEXT_ON_FILL)
    } else if icon == Icon::Stop {
        (style::mix(style::bg_overlay(), style::bg_elevated_hover(), t), style::TEXT_PRIMARY)
    } else {
        (style::bg_overlay(), style::TEXT_DISABLED)
    };
    p.circle_filled(rect.center(), style::H_CONTROL / 2.0, fill);
    let isz = if icon == Icon::Stop { 12.0 } else { 14.0 };
    style::paint_icon(p, Rect::from_center_size(rect.center(), vec2(isz, isz)), icon, fg);
    style::focus_ring(ui, &resp, rect, 14);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

/// Context ring (agents) or a quiet token count (built-in), numbers in the tooltip (AI-4).
pub(crate) fn usage_meter(ui: &mut egui::Ui, s: &Session, acp: bool) {
    if acp {
        if let Some((used, size, cost)) = &s.acp_usage {
            if *size > 0 {
                let frac = (*used as f32 / *size as f32).clamp(0.0, 1.0);
                let mut tip = format!("Context {}% · {} of {} tokens", used * 100 / size, short_num(*used), short_num(*size));
                if let Some(c) = cost {
                    tip.push_str(&format!(" · {c}"));
                    ui.label(RichText::new(c).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                }
                let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                let p = ui.painter();
                let c = rect.center();
                p.circle_stroke(c, 6.0, Stroke::new(2.0, style::border_default()));
                let col = if frac > 0.85 { style::DANGER_FG } else if frac > 0.6 { style::WARNING } else { style::TEXT_SECONDARY };
                arc(p, c, 6.0, -std::f32::consts::FRAC_PI_2, frac * std::f32::consts::TAU, Stroke::new(2.0, col));
                resp.on_hover_text(tip);
            }
        }
        return;
    }
    if let Some((u, secs)) = &s.last_usage {
        let mut tip = format!("Last answer: {} in · {} out", short_num(u.input), short_num(u.output));
        if u.cached_tokens > 0 {
            tip.push_str(&format!(" ({} cached)", short_num(u.cached_tokens)));
        }
        if u.reasoning > 0 {
            tip.push_str(&format!(" ({} thinking)", short_num(u.reasoning)));
        }
        if *secs > 0.0 {
            tip.push_str(&format!(" · {secs:.1} s"));
        }
        let label = if u.cached_tokens > 0 {
            format!("{} tok · {} cached", short_num(u.input + u.output), short_num(u.cached_tokens))
        } else {
            format!("{} tok", short_num(u.input + u.output))
        };
        ui.label(RichText::new(label).size(style::TS_MICRO).color(style::TEXT_TERTIARY)).on_hover_text(tip);
    }
}

pub(crate) fn short_num(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn effort_bars(e: &str) -> u8 {
    match e {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        "xhigh" => 4,
        "max" => 5,
        _ => 0,
    }
}

/// Menu popover for a control chip.
fn chip_menu(r: &egui::Response, title: &str, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    chip_menu_ex(r, title, width, egui::PopupCloseBehavior::CloseOnClick, contents);
}

fn chip_menu_ex(r: &egui::Response, title: &str, width: f32, close: egui::PopupCloseBehavior, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(r).close_behavior(close).frame(style::menu_frame()).gap(4.0).align(egui::RectAlign::TOP_START).show(|ui| {
        ui.set_min_width(width);
        ui.set_max_width(width + 40.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        if !title.is_empty() {
            style::menu_header(ui, title);
        }
        contents(ui);
    });
}

/// Permissions chip: icon only while it asks first; a word (tinted only for the
/// risky / special modes) otherwise (AI-1, AI-2).
/// The Permissions chip: the one place that decides what the AI may do on its own.
/// A coding agent's own mode follows it (app::sync_agent_permissions).
fn autonomy_chip(ui: &mut egui::Ui, ai: &crate::vault::AiSettings, acts: &mut Vec<Act>) {
    let cur = crate::vault::AUTONOMY.iter().find(|a| a.0 == ai.autonomy).unwrap_or(&crate::vault::AUTONOMY[0]);
    let (short, tint) = match cur.0 {
        "ask" | "read_only" => ("", None),
        "safe" => ("Auto", None),
        "full" => ("Full auto", Some(style::WARNING)),
        _ => ("Plan", Some(style::ACCENT_FG)),
    };
    let r = style::control_chip(ui, style::ChipMark::Icon(Icon::Shield), short, tint, false).on_hover_text(format!("Permissions: {}", cur.1));
    chip_menu(&r, "Permissions", 300.0, |ui| {
        for (idv, name, desc) in crate::vault::AUTONOMY {
            if style::menu_choice(ui, ai.autonomy == *idv, name, desc).clicked() {
                acts.push(Act::SetAutonomy(idv.to_string()));
                ui.close();
            }
        }
    });
}

fn effort_chip(ui: &mut egui::Ui, effort: &str, note: &str, acts: &mut Vec<Act>) {
    let label = crate::vault::EFFORTS.iter().find(|e| e.0 == effort).map(|e| e.1).unwrap_or("Auto");
    let r = style::control_chip(ui, style::ChipMark::Bars(effort_bars(effort)), "", None, false).on_hover_text(format!("Effort: {label} — how hard the model thinks before answering"));
    chip_menu(&r, "Effort", 280.0, |ui| {
        for (idv, name, desc) in crate::vault::EFFORTS {
            if style::menu_choice(ui, effort == *idv, name, desc).clicked() {
                acts.push(Act::SetEffort(idv.to_string()));
                ui.close();
            }
        }
        if !note.is_empty() {
            ui.add_space(style::SP_4);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(note).size(style::TS_MICRO).color(style::TEXT_TERTIARY)).wrap());
            });
        }
    });
}

/// Fast-mode toggle: the only chip that lights up, and only when on (AI-2).
fn fast_chip(ui: &mut egui::Ui, on: bool, tip: &str) -> egui::Response {
    style::control_chip(ui, style::ChipMark::Icon(Icon::Lightning), "", if on { Some(style::ACCENT_FG) } else { None }, false)
        .on_hover_text(format!("{tip}{}", if on { " (on)" } else { "" }))
}

/// The name shown for TermAI's own harness: "TermAI · <endpoint host>".
pub fn termai_group_name(ai: &crate::vault::AiSettings) -> String {
    format!("TermAI · {}", crate::vault::endpoint_label(&ai.openai_base_url))
}

/// What the AI controls read of a session's coding agent. `idle`: no session yet
/// (the New thread screen), so the choices only set what the session starts with.
pub struct AgentView<'a> {
    pub agent_mode: bool,
    /// There is a session to start an agent in.
    pub in_session: bool,
    /// The agent the session runs ("" for none).
    pub engine: &'a str,
    pub name: &'a str,
    pub client: Option<&'a crate::acp::AcpClient>,
    pub controls: &'a crate::acp::Controls,
    pub commands: &'a [crate::acp::SlashCommand],
}

impl<'a> AgentView<'a> {
    pub fn of(s: &'a Session) -> Self {
        Self { agent_mode: s.agent_mode, in_session: true, engine: &s.acp_engine, name: &s.acp_name, client: s.acp.as_ref(), controls: &s.acp_controls, commands: &s.acp_commands }
    }

    pub fn idle(agent_mode: bool, controls: &'a crate::acp::Controls) -> Self {
        Self { agent_mode, in_session: false, engine: "", name: "", client: None, controls, commands: &[] }
    }
}

/// What the model picker has selected: (engine, model id, model name, harness name).
/// Chat always uses TermAI's own model; Agent mode uses the chosen engine.
pub fn picked_model(v: &AgentView, engine: &str, ai: &crate::vault::AiSettings) -> (String, String, String, String) {
    let builtin = || ("builtin".to_string(), ai.current_model().to_string(), ai.current_model().to_string(), "TermAI".to_string());
    if !v.agent_mode || engine == "builtin" {
        return builtin();
    }
    let Some(agent) = ai.acp_agents.iter().find(|a| a.id == engine) else { return builtin() };
    let cache = ai.acp_models.get(engine);
    let (live, live_cur, _) = if v.engine == engine { crate::app::agent_models(v.controls) } else { (vec![], String::new(), None) };
    let id = if !live.is_empty() { live_cur } else { ai.acp_choices.get(&format!("{engine}/model")).cloned().unwrap_or_default() };
    let name = live
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.name.clone())
        .or_else(|| cache.and_then(|c| c.iter().find(|m| m.0 == id)).map(|m| m.1.clone()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| if id.is_empty() { agent.name.clone() } else { id.clone() });
    (engine.to_string(), id, name, agent.name.clone())
}

/// A harness group's heading in the model picker: (brand mark,) name, then a quiet subtitle.
fn picker_group(ui: &mut egui::Ui, brand: Option<crate::agent_icons::Brand>, title: &str, subtitle: &str) {
    egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 2 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(b) = brand {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                crate::agent_icons::paint(ui.painter(), r, b);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(title).sb().size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                ui.label(RichText::new(subtitle).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            });
        });
    });
}

/// The brand mark of the agent engine `engine` (None for TermAI's own).
pub fn engine_brand(ai: &crate::vault::AiSettings, engine: &str) -> Option<crate::agent_icons::Brand> {
    ai.acp_agents.iter().find(|a| a.id == engine).and_then(|a| crate::agent_icons::for_agent(&a.id, &a.name, &a.command))
}

/// The one model picker: models grouped by harness (TermAI's own loop on your
/// API endpoint, then each coding agent). Chat lists only TermAI's models.
fn model_picker(ui: &mut egui::Ui, v: &AgentView, info: &PanelInfo, acts: &mut Vec<Act>) {
    let ai = info.ai;
    let agent_mode = v.agent_mode;
    let (cur_engine, cur_id, cur_name, harness) = picked_model(v, info.engine, ai);
    let others = 4.0 * 31.0;
    let max_w = (ui.clip_rect().width() - others - 60.0).clamp(60.0, 160.0);
    let shown = style::elide(ui, &cur_name, style::ui_font(style::TS_SMALL), max_w);
    let mark = match engine_brand(ai, &cur_engine) {
        Some(b) if cur_engine != "builtin" => style::ChipMark::Brand(b),
        _ => style::ChipMark::Icon(Icon::Sparkle),
    };
    let r = style::control_chip(ui, mark, &shown, None, true).on_hover_text(format!("Model: {harness} · {cur_name}"));
    // Stays open while an agent's models load; the choices close it themselves.
    chip_menu_ex(&r, "", 320.0, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            // TermAI's own harness.
            let model = ai.current_model().to_string();
            picker_group(ui, None, &termai_group_name(ai), "Runs in your terminal");
            // The models ticked in Settings › AI model (and the one in use).
            let list = ai.model_choices();
            for m in &list {
                if style::menu_choice(ui, cur_engine == "builtin" && *m == model, m, "").clicked() {
                    // Chat keeps the agent's engine as it is.
                    acts.push(if agent_mode { Act::PickModel { engine: "builtin".into(), model: m.to_string() } } else { Act::SetModel(m.to_string()) });
                    ui.close();
                }
            }
            if list.len() < 2 {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new("Tick the models your service offers under Choose models to switch between them here, or type /model <name>.").size(style::TS_MICRO).color(style::TEXT_TERTIARY)).wrap());
                });
            }
            if style::menu_item(ui, Some(Icon::Gear), "Choose models…", "", false).clicked() {
                acts.push(Act::ManageModels);
                ui.close();
            }
            // Coding agents (Agent mode only).
            if agent_mode {
                for a in &ai.acp_agents {
                    style::menu_separator(ui);
                    picker_group(ui, crate::agent_icons::for_agent(&a.id, &a.name, &a.command), &a.name, "Coding agent");
                    let live: Vec<(String, String, String)> = if v.engine == a.id {
                        crate::app::agent_models(v.controls).0.into_iter().map(|m| (m.id, m.name, m.description)).collect()
                    } else {
                        vec![]
                    };
                    let running = !live.is_empty();
                    let models = if running { live } else { ai.acp_models.get(&a.id).cloned().unwrap_or_default() };
                    if models.is_empty() {
                        let starting = cur_engine == a.id && v.engine == a.id && v.client.is_some_and(|c| !c.started());
                        let load = info.model_loads.get(&a.id);
                        if starting || load == Some(&ModelLoad::Loading) {
                            style::menu_item_ex(ui, Some(Icon::Refresh), "Loading models…", "", false, false);
                            continue;
                        }
                        if let Some(ModelLoad::Failed(e)) = load {
                            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(e).size(style::TS_MICRO).color(style::WARNING)).wrap());
                            });
                        }
                        if load != Some(&ModelLoad::NoModels) {
                            let text = if load.is_some() { "Try again" } else { "Show models" };
                            if style::menu_item(ui, Some(Icon::Refresh), text, "", false).clicked() {
                                acts.push(Act::LoadModels(a.id.clone()));
                            }
                        }
                        // Without a list the agent can still be used, with its own default model.
                        if load.is_some() && style::menu_choice(ui, cur_engine == a.id, "Default model", "").clicked() {
                            acts.push(Act::PickModel { engine: a.id.clone(), model: String::new() });
                            ui.close();
                        }
                        continue;
                    }
                    for (mid, name, desc) in &models {
                        let label = if name.is_empty() { mid } else { name };
                        if style::menu_choice(ui, cur_engine == a.id && cur_id == *mid, label, desc).clicked() {
                            acts.push(Act::PickModel { engine: a.id.clone(), model: mid.clone() });
                            ui.close();
                        }
                    }
                    // A saved list can be out of date; a running agent's own list isn't.
                    if !running {
                        let load = info.model_loads.get(&a.id);
                        if load == Some(&ModelLoad::Loading) {
                            style::menu_item_ex(ui, Some(Icon::Refresh), "Loading models…", "", false, false);
                            continue;
                        }
                        if let Some(ModelLoad::Failed(e)) = load {
                            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(e).size(style::TS_MICRO).color(style::WARNING)).wrap());
                            });
                        }
                        if style::menu_item(ui, Some(Icon::Refresh), "Refresh models", "", false).clicked() {
                            acts.push(Act::LoadModels(a.id.clone()));
                        }
                    }
                }
            }
        });
        style::menu_separator(ui);
        if style::menu_item(ui, Some(Icon::Plug), "Set up providers…", "", false).clicked() {
            acts.push(Act::OpenSettings);
            ui.close();
        }
    });
}

/// The controls under the input for TermAI's own AI.
pub(crate) fn builtin_controls(ui: &mut egui::Ui, v: &AgentView, info: &PanelInfo, acts: &mut Vec<Act>) {
    let ai = info.ai;
    // Model first: the only chip with a text value.
    model_picker(ui, v, info, acts);
    effort_chip(ui, &ai.effort, "Sent to your service as reasoning effort (Max goes as the highest level it knows, xhigh). If the service refuses it, TermAI asks again without it and tells you.", acts);
    if fast_chip(ui, ai.fast_mode, "Fast mode: ask the service for its priority / fast tier (may cost more)").clicked() {
        acts.push(Act::SetFast(!ai.fast_mode));
    }
    autonomy_chip(ui, ai, acts);
    more_chip(ui, ai, acts);
}

/// Reasoning display and a link to all AI settings. (A coding agent's own modes aren't
/// offered anywhere: the Permissions chip sets them.)
fn more_chip(ui: &mut egui::Ui, ai: &crate::vault::AiSettings, acts: &mut Vec<Act>) {
    let r = style::control_chip(ui, style::ChipMark::Icon(Icon::Gear), "", None, false).on_hover_text("More AI options");
    chip_menu(&r, "More options", 280.0, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            let mut show = ai.show_thinking;
            if style::toggle(ui, &mut show, "Show the model's reasoning").changed() {
                acts.push(Act::SetShowThinking(show));
            }
        });
        style::menu_separator(ui);
        if style::menu_item(ui, Some(Icon::Gear), "All AI settings…", "", false).clicked() {
            acts.push(Act::OpenSettings);
            ui.close();
        }
    });
}

/// The controls under the input for a coding agent: whatever it offers. Its model
/// is in the shared model picker; its own modes follow the Permissions chip.
pub(crate) fn acp_controls(ui: &mut egui::Ui, v: &AgentView, info: &PanelInfo, acts: &mut Vec<Act>) {
    let (engine, ai) = (info.engine, info.ai);
    model_picker(ui, v, info, acts);
    // The session's agent may still be another one (until the chosen one starts).
    let mine = v.engine == engine;
    let empty = crate::acp::Controls::default();
    let ctl = if mine { v.controls } else { &empty };
    let live = mine && (v.client.is_some_and(|c| c.started()) || !ctl.modes.is_empty() || !ctl.models.is_empty());
    let starting = mine && v.client.is_some_and(|c| !c.started());
    // Before there's a session the agent starts with the thread.
    if !live && v.in_session {
        if starting {
            style::control_chip(ui, style::ChipMark::Dot(style::WARNING), &format!("Starting {}…", v.name), None, false);
        } else if style::control_chip(ui, style::ChipMark::Icon(Icon::Play), "Start agent", None, false)
            .on_hover_text("Start the agent now to see its models, options and commands")
            .clicked()
        {
            acts.push(Act::StartAgent);
        }
    }
    let mut has_effort_option = false;
    let mut has_fast_option = false;
    for o in &ctl.options {
        // The model is in the model picker; the mode follows Permissions.
        if o.category == "mode" || o.category == "model" {
            continue;
        }
        let tip = if o.description.is_empty() { o.name.clone() } else { o.description.clone() };
        // An on/off speed setting (Claude Code's "Fast mode") is a one-click toggle.
        if o.category == "speed" && crate::app::switch_value(o, true).is_some() {
            has_fast_option = true;
            let on = crate::app::switch_is_on(o);
            if fast_chip(ui, on, &tip).clicked() {
                if let Some(v) = crate::app::switch_value(o, !on) {
                    acts.push(Act::AcpChoose(format!("opt:{}", o.id), v));
                }
            }
            continue;
        }
        let cur = o.choices.iter().find(|c| c.id == o.current).map(|c| c.name.clone()).unwrap_or_else(|| o.current.clone());
        let (mark, text) = match o.category.as_str() {
            "thought_level" => {
                has_effort_option = true;
                (style::ChipMark::Bars(effort_bars(&o.current.to_lowercase()).max(1)), String::new())
            }
            _ => (style::ChipMark::Icon(Icon::Gear), cur.clone()),
        };
        let r = style::control_chip(ui, mark, &text, None, !text.is_empty()).on_hover_text(format!("{}: {cur}", o.name));
        chip_menu(&r, &o.name, 280.0, |ui| {
            for c in &o.choices {
                if style::menu_choice(ui, c.id == o.current, &c.name, &c.description).clicked() {
                    acts.push(Act::AcpChoose(format!("opt:{}", o.id), c.id.clone()));
                    ui.close();
                }
            }
        });
    }
    // Claude Code takes an effort level when it starts.
    if !has_effort_option && engine == "claude-code" {
        effort_chip(ui, &ai.effort, "Claude Code reads this effort level when it starts. Once it's running, its own Effort setting appears here instead.", acts);
    }
    if !has_fast_option && mine && v.commands.iter().any(|c| c.name == "fast") && fast_chip(ui, ai.fast_mode, "Sends the agent's own /fast command").clicked() {
        acts.push(Act::SetFast(!ai.fast_mode));
    }
    autonomy_chip(ui, ai, acts);
    more_chip(ui, ai, acts);
    if mine && !v.commands.is_empty() {
        let r = style::control_chip(ui, style::ChipMark::None, "/", None, false).on_hover_text(format!("{} agent commands", v.commands.len()));
        chip_menu(&r, "Agent commands", 300.0, |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for c in v.commands {
                    if style::menu_choice(ui, false, &format!("/{}", c.name), &c.description).clicked() {
                        acts.push(Act::SlashPick(c.name.clone()));
                        ui.close();
                    }
                }
            });
        });
    }
}

// =====================================================================
// Conversation
// =====================================================================

/// Per-item context for drawing the conversation.
struct ItemCx<'a> {
    i: usize,
    /// This is the newest item and the agent waits on it.
    awaiting: bool,
    agent_mode: bool,
    acp: Option<&'a crate::acp::AcpClient>,
    name: &'a str,
    /// Enter was pressed in the empty input: approve the waiting item (AG-5).
    enter_approve: bool,
    /// Neighbouring items are steps / tool rows (draw the timeline connector).
    link_up: bool,
    link_down: bool,
    /// The step's note was already shown (above its group row).
    hide_note: bool,
    /// A coding agent's tool calls that went to another thread (by tool call id).
    cross: Option<&'a std::collections::HashMap<String, crate::crosstalk::Peer>>,
}

/// Index of the ACP permission that still waits for an answer, if any.
pub(crate) fn pending_permission(s: &Session) -> Option<usize> {
    s.chat.iter().rposition(|c| matches!(&c.kind, ItemKind::Permission { answered: None, .. }))
}

fn is_row_item(item: &crate::app::ChatItem) -> bool {
    match &item.kind {
        ItemKind::Step(st) => !matches!(st.state, crate::app::StepState::Approval | crate::app::StepState::Asked),
        ItemKind::Tool { .. } | ItemKind::Command { .. } | ItemKind::Remote(_) => true,
        _ => false,
    }
}

/// A step / tool row that has finished (may fold into a group row).
fn finished_row(item: &crate::app::ChatItem, acp: Option<&crate::acp::AcpClient>) -> bool {
    use crate::app::StepState as S;
    match &item.kind {
        ItemKind::Step(st) => matches!(st.state, S::Done | S::Failed | S::Skipped),
        ItemKind::Tool { status, .. } => status == "completed" || status == "failed",
        ItemKind::Command { terminal, .. } => match acp.and_then(|a| a.job(terminal).or_else(|| a.job(&format!("released-{terminal}")))) {
            Some(j) => j.exit.lock().unwrap().is_some(),
            None => true,
        },
        ItemKind::Remote(r) => r.state != crate::crosstalk::RState::Working,
        _ => false,
    }
}

/// The model wrote a note with this step (shown above it).
fn has_note(item: &crate::app::ChatItem) -> bool {
    matches!(item.kind, ItemKind::Step(_)) && !item.text.trim().is_empty()
}

/// What one entry of the conversation draws.
enum Draw {
    One(usize),
    /// Consecutive finished steps, folded into one "Ran 3 commands" row.
    Group(Vec<usize>),
}

/// Folds runs of two or more finished steps (the running step and anything that
/// needs an answer always stay on their own).
fn plan_draws(items: &[crate::app::ChatItem], acp: Option<&crate::acp::AcpClient>, visible: &[usize], row: &dyn Fn(usize) -> bool) -> Vec<Draw> {
    let mut out = vec![];
    let mut k = 0;
    while k < visible.len() {
        let i = visible[k];
        if row(i) && finished_row(&items[i], acp) {
            let mut run = vec![i];
            while k + run.len() < visible.len() {
                let j = visible[k + run.len()];
                if row(j) && finished_row(&items[j], acp) && !has_note(&items[j]) {
                    run.push(j);
                } else {
                    break;
                }
            }
            k += run.len();
            if run.len() >= 2 {
                out.push(Draw::Group(run));
            } else {
                out.push(Draw::One(i));
            }
        } else {
            out.push(Draw::One(i));
            k += 1;
        }
    }
    out
}

/// "Ran 3 commands", "Ran 2 commands · edited 1 file", and the group's time / failures.
fn group_summary(chat: &[crate::app::ChatItem], items: &[usize]) -> (String, String, bool) {
    let (mut cmds, mut read, mut changed, mut other, mut failed, mut secs) = (0, 0, 0, 0, 0, 0.0);
    for &i in items {
        match &chat[i].kind {
            ItemKind::Step(st) => {
                match st.call.name.as_str() {
                    "run_command" | "run_in_thread" | "run_in_threads" => cmds += 1,
                    "read_file" | "web_search" => read += 1,
                    "edit_file" | "write_file" => changed += 1,
                    _ => other += 1,
                }
                if st.state == crate::app::StepState::Failed || st.exit.is_some_and(|c| c != 0) {
                    failed += 1;
                }
                secs += st.secs;
            }
            ItemKind::Tool { tool, status, .. } => {
                match tool.as_str() {
                    "execute" => cmds += 1,
                    "read" | "search" | "fetch" => read += 1,
                    "edit" | "delete" | "move" => changed += 1,
                    _ => other += 1,
                }
                if status == "failed" {
                    failed += 1;
                }
            }
            ItemKind::Command { .. } => cmds += 1,
            ItemKind::Remote(r) => {
                match r.what {
                    crate::crosstalk::What::Run => cmds += 1,
                    _ => other += 1,
                }
                if r.state == crate::crosstalk::RState::Failed {
                    failed += 1;
                }
                secs += r.secs;
            }
            _ => other += 1,
        }
    }
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = vec![];
    if cmds > 0 {
        parts.push(format!("ran {}", plural(cmds, "command", "commands")));
    }
    if read > 0 {
        parts.push(format!("read {}", plural(read, "file", "files")));
    }
    if changed > 0 {
        parts.push(format!("edited {}", plural(changed, "file", "files")));
    }
    if other > 0 {
        parts.push(plural(other, "other step", "other steps"));
    }
    let label = cap_first(&parts.join(" · "));
    let mut meta = vec![];
    if failed > 0 {
        meta.push(format!("{failed} failed"));
    }
    if secs > 0.0 {
        meta.push(crate::app::secs_label(secs));
    }
    (label, meta.join(" · "), failed > 0)
}

/// How a chat item shows in the terminal's timeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Shows {
    No,
    /// Only the text the model wrote with it: the command itself is the AI block in
    /// the terminal right after it (while it runs, or once its rows are gone).
    NoteOnly,
    /// Its text, then its finished terminal block drawn inside the card (the block
    /// takes no rows in the terminal: see `Terminal::owned`).
    Block(u64),
    Yes,
}

/// Whether `item` draws in the timeline: nudges never, and a command that ran in the
/// live shell is its terminal block (not a step row as well).
pub(crate) fn timeline_shows(s: &Session, item: &crate::app::ChatItem) -> Shows {
    // Its block: drawn in the card once finished; while running it stays in the
    // terminal (live output, typing into it); scrolled away, only the note is left.
    let shell = |b: u64, note: bool| match s.term.blocks.iter().find(|x| x.id == b && x.output.is_some()) {
        Some(x) if x.finished => Some(Shows::Block(b)),
        Some(_) => Some(if note { Shows::NoteOnly } else { Shows::No }),
        None if s.term.blocks.first().is_some_and(|f| b < f.id) => Some(if note { Shows::NoteOnly } else { Shows::No }),
        None => None,
    };
    let note = !item.text.trim().is_empty();
    let found = match &item.kind {
        ItemKind::Nudge => return Shows::No,
        ItemKind::Step(st) if st.call.name == "run_command" && st.state != crate::app::StepState::Approval => item.block.and_then(|b| shell(b, note)),
        ItemKind::Tool { terminal: Some(t), tool, .. } if tool == "execute" => s.acp_shell_blocks.get(t).and_then(|b| shell(*b, false)),
        ItemKind::Command { terminal, .. } => s.acp_shell_blocks.get(terminal).and_then(|b| shell(*b, false)),
        // Another thread's command: its card's header stands over the block while it
        // runs; a block that scrolled away leaves the row with what it printed.
        ItemKind::Remote(_) => item.block.and_then(|b| s.term.blocks.iter().find(|x| x.id == b && x.output.is_some())).map(|x| if x.finished { Shows::Block(x.id) } else { Shows::NoteOnly }),
        _ => None,
    };
    found.unwrap_or(Shows::Yes)
}

/// The AI's name in this session ("TermAI", or the coding agent's).
pub(crate) fn ai_name(s: &Session, info: &PanelInfo) -> String {
    if !s.acp_name.is_empty() && (s.acp.is_some() || (s.agent_mode && info.engine != "builtin")) {
        s.acp_name.clone()
    } else if s.agent_mode && info.engine != "builtin" && !info.engine_name.is_empty() {
        // The agent hasn't introduced itself yet (still starting, or it couldn't start).
        info.engine_name.to_string()
    } else {
        "TermAI".to_string()
    }
}

/// Whether the spinners of the items being drawn turn: only while their session's AI
/// works. A turn that ended with a tool or plan step still "in progress" leaves a still
/// spinner, not a window repainting at full speed for as long as the card shows.
fn animate_id() -> egui::Id {
    egui::Id::unique("ai_items_animate")
}

/// How often a turning spinner repaints (about 30 fps).
pub(crate) const SPIN_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// One card of the timeline: the chat items `idx` of `items` (the live chat when
/// `live`, else an earlier conversation, whose buttons do nothing). `header` names the
/// AI above the first reply of a turn.
#[allow(clippy::too_many_arguments)]
pub(crate) fn card_items(ui: &mut egui::Ui, s: &Session, items: &[crate::app::ChatItem], idx: &[usize], live: bool, header: Option<&str>, info: &PanelInfo, enter_approve: bool, acts: &mut Vec<Act>) {
    ui.data_mut(|d| d.insert_temp(animate_id(), live && crate::ai_bar::busy(s)));
    let waiting = live && s.agent.as_ref().map(|a| a.waiting_approval).unwrap_or(false);
    let last = items.len().saturating_sub(1);
    let pending_perm = if live { pending_permission(s) } else { None };
    let name = ai_name(s, info);
    let acp = if live { s.acp.as_ref() } else { None };
    let mut scratch = vec![];
    let acts: &mut Vec<Act> = if live { acts } else { &mut scratch };
    let draws = plan_draws(items, acp, idx, &|i| timeline_shows(s, &items[i]) == Shows::Yes);
    let is_row = |d: &Draw| match d {
        Draw::One(i) => is_row_item(&items[*i]) && timeline_shows(s, &items[*i]) == Shows::Yes,
        Draw::Group(_) => true,
    };
    let cx_for = |i: usize, link_up: bool, link_down: bool, hide_note: bool| ItemCx {
        i,
        awaiting: (waiting && i == last) || pending_perm == Some(i),
        agent_mode: s.agent_mode,
        acp,
        name: &name,
        enter_approve: live && enter_approve,
        link_up,
        link_down,
        hide_note,
        cross: live.then_some(&s.cross_calls),
    };
    if let Some(h) = header {
        turn_header(ui, h);
    }
    let mut drawn: Vec<u64> = vec![];
    for (di, d) in draws.iter().enumerate() {
        let row = is_row(d);
        let link_up = row && di > 0 && is_row(&draws[di - 1]);
        let link_down = row && di + 1 < draws.len() && is_row(&draws[di + 1]);
        match d {
            Draw::One(i) => {
                let item = &items[*i];
                match timeline_shows(s, item) {
                    Shows::No => {}
                    Shows::NoteOnly if item.text.trim().is_empty() => {}
                    Shows::NoteOnly => step_note(ui, &item.text),
                    Shows::Block(b) => {
                        if !item.text.trim().is_empty() {
                            step_note(ui, &item.text);
                        }
                        // A coding agent's tool call and its command share one block.
                        if let Some(b) = s.term.blocks.iter().find(|x| x.id == b).filter(|_| !drawn.contains(&b)) {
                            drawn.push(b.id);
                            crate::ai_timeline::block_card(ui, s.id, b, live);
                        }
                    }
                    Shows::Yes if item.role == Role::User && item.is_message() && !item.is_output => {
                        if !item.text.trim().is_empty() || item.files.is_empty() {
                            prompt_body(ui, &item.text, egui::Id::unique(("prompt_all", s.id, live, *i)));
                        }
                        if !item.files.is_empty() {
                            ui.add_space(style::SP_4);
                            // (Not while the AI works: it is reading them.)
                            if let Some(a) = crate::attach::sent_strip(ui, &item.files, live && !crate::ai_bar::busy(s)) {
                                acts.push(Act::Unattach(*i, a));
                            }
                        }
                    }
                    Shows::Yes => chat_item(ui, item, &cx_for(*i, link_up, link_down, false), acts),
                }
            }
            Draw::Group(g) => {
                let item = &items[g[0]];
                if has_note(item) {
                    step_note(ui, &item.text);
                }
                let (label, meta, failed) = group_summary(items, g);
                let row = StepRow {
                    status: if failed { RowStatus::Failed } else { RowStatus::Done },
                    verb: "",
                    prefix: None,
                    text: label,
                    suffix: String::new(),
                    mono: false,
                    meta,
                    meta_tone: if failed { Tone::Danger } else { Tone::Neutral },
                    expandable: true,
                    link_up,
                    link_down,
                    reveal: None,
                    tag: None,
                };
                if step_line(ui, ("group", g[0]), &row, "", acts) {
                    for (n, &i) in g.iter().enumerate() {
                        let down = n + 1 < g.len() || link_down;
                        chat_item(ui, &items[i], &cx_for(i, true, down, n == 0), acts);
                    }
                }
            }
        }
    }
}

/// A prompt longer than this many lines folds (a pasted log, a stack trace).
const PROMPT_FOLD_LINES: usize = 25;
/// What a folded prompt shows: its first lines, and at most this many characters.
const PROMPT_PEEK_LINES: usize = 16;
const PROMPT_PEEK_CHARS: usize = 2_000;

/// The part of a long prompt shown while it is folded (None: it is short, all shows).
fn prompt_peek(text: &str) -> Option<String> {
    let lines = text.lines().count();
    let chars = text.chars().count();
    if lines <= PROMPT_FOLD_LINES && chars <= PROMPT_PEEK_CHARS * 2 {
        return None;
    }
    let head: String = text.lines().take(PROMPT_PEEK_LINES).collect::<Vec<_>>().join("\n");
    let head: String = head.chars().take(PROMPT_PEEK_CHARS).collect();
    Some(format!("{}…", head.trim_end()))
}

/// The person's prompt in the timeline. A huge paste folds to its first lines with
/// "Show all N lines" (`open_id` keeps that choice; the AI always gets all of it).
fn prompt_body(ui: &mut egui::Ui, text: &str, open_id: egui::Id) {
    let text = text.trim();
    let shown = if text.starts_with("Explain this:") { "Explain this output" } else { text };
    let peek = prompt_peek(shown);
    let all = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let body = match &peek {
        Some(p) if !all => p.as_str(),
        _ => shown,
    };
    ui.add(egui::Label::new(RichText::new(body).size(style::TS_BODY).color(style::TEXT_PRIMARY)).wrap());
    if peek.is_some() {
        let n = shown.lines().count();
        let label = if all { "Show less".to_string() } else { format!("Show all {n} lines") };
        ui.add_space(style::SP_4);
        if more_link(ui, &label) {
            ui.data_mut(|d| d.insert_temp(open_id, !all));
        }
    }
}

/// The text the model wrote with a step, above its row.
fn step_note(ui: &mut egui::Ui, note: &str) {
    ui.add_space(style::SP_4);
    md_inline_label(ui, note.trim(), style::TS_BODY, false, ui.available_width(), style::TEXT_PRIMARY);
    ui.add_space(style::SP_4);
}

/// The assistant's name in plain medium text, once per turn.
fn turn_header(ui: &mut egui::Ui, name: &str) {
    ui.label(RichText::new(name).sb().size(style::TS_SMALL).color(style::TEXT_SECONDARY));
    ui.add_space(style::SP_4);
}

fn chat_item(ui: &mut egui::Ui, item: &crate::app::ChatItem, cx: &ItemCx, acts: &mut Vec<Act>) {
    let i = cx.i;
    match &item.kind {
        ItemKind::Notice => {
            // CM-7: a quiet inline callout.
            egui::Frame::new().fill(style::bg_elevated()).corner_radius(CornerRadius::same(style::R_SM)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_8;
                    style::icon(ui, Icon::Info, 13.0, style::TEXT_TERTIARY);
                    ui.add(egui::Label::new(RichText::new(&item.text).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
                });
            });
            ui.add_space(style::SP_8);
            return;
        }
        ItemKind::Nudge => return,
        ItemKind::Step(st) => {
            step_item(ui, &item.text, st, cx, acts);
            return;
        }
        ItemKind::Thought => {
            // CM-4: custom disclosure, quoted body.
            let words = item.text.split_whitespace().count();
            let open = disclosure(ui, ("thought", i), &format!("Thought · {words} words"));
            if open {
                quote(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(&item.text).italics().size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
                });
            }
            ui.add_space(style::SP_4);
            return;
        }
        ItemKind::Plan(entries) => {
            plan_card(ui, entries, ui.ctx().input(|x| x.time));
            ui.add_space(style::SP_8);
            return;
        }
        ItemKind::Remote(r) => {
            remote_item(ui, r, cx, acts);
            return;
        }
        ItemKind::Tool { id, tool, status, detail, terminal } => {
            // AG-7: the same compact, expandable row as built-in steps.
            let st = match status.as_str() {
                "completed" => RowStatus::Done,
                "failed" => RowStatus::Failed,
                "in_progress" => RowStatus::Working,
                _ => RowStatus::Pending,
            };
            let meta = match status.as_str() {
                "failed" => "failed",
                "pending" => "waiting",
                _ => "",
            };
            // A long command chain as its title: the first command and "+N more".
            let (text, more) = if tool == "execute" { command_summary(&item.text) } else { (item.text.clone(), 0) };
            let has_body = terminal.is_some() || !detail.trim().is_empty() || more > 0;
            let row = StepRow { status: st, verb: "", prefix: Some(tool_icon(tool)), text, suffix: more_suffix(more), mono: false, meta: meta.to_string(), meta_tone: if st == RowStatus::Failed { Tone::Danger } else { Tone::Neutral }, expandable: has_body, link_up: cx.link_up, link_down: cx.link_down, reveal: None, tag: cx.cross.and_then(|m| m.get(id)).and_then(thread_tag) };
            if step_line(ui, ("tool", i), &row, &item.text, acts) {
                row_body(ui, |ui| {
                    if more > 0 {
                        full_command(ui, &item.text);
                    }
                    match terminal {
                        Some(t) => job_output(ui, cx.acp, t, ("tool_out", i)),
                        None => capped_output(ui, ("tool_out", i), detail, style::TEXT_SECONDARY),
                    }
                });
            }
            return;
        }
        ItemKind::Command { terminal, command } => {
            let job = cx.acp.and_then(|a| a.job(terminal).or_else(|| a.job(&format!("released-{terminal}"))));
            let (st, meta, tone) = match job.as_ref().map(|j| j.exit.lock().unwrap().clone()) {
                Some(Some((Some(0), _))) => (RowStatus::Done, String::new(), Tone::Neutral),
                Some(Some((c, sig))) => (RowStatus::Failed, format!("exit {}", c.map(|c| c.to_string()).or(sig).unwrap_or_else(|| "?".into())), Tone::Danger),
                Some(None) => (RowStatus::Working, String::new(), Tone::Neutral),
                None => (RowStatus::Done, String::new(), Tone::Neutral),
            };
            let cmd = job.as_ref().map(|j| j.command.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| command.clone());
            let (text, more) = if cmd.is_empty() { ("Ran a command".to_string(), 0) } else { command_summary(&cmd) };
            let row = StepRow { status: st, verb: "", prefix: None, text, suffix: more_suffix(more), mono: !cmd.is_empty(), meta, meta_tone: tone, expandable: job.is_some(), link_up: cx.link_up, link_down: cx.link_down, reveal: (!cmd.is_empty()).then_some(i), tag: None };
            if step_line(ui, ("cmd", i), &row, &cmd, acts) {
                row_body(ui, |ui| job_output(ui, cx.acp, terminal, ("cmd_out", i)));
            }
            return;
        }
        ItemKind::Permission { title, command, options, answered, file, web, .. } => {
            permission_card(ui, cx, title, command, options, answered.as_deref(), file.as_ref(), *web, acts);
            return;
        }
        ItemKind::Message => {}
    }
    if item.is_output {
        let first = item.text.lines().next().unwrap_or("Output").trim_end_matches(':').to_string();
        let open = disclosure(ui, ("out", i), &first);
        if open {
            let body = item.text.lines().skip(1).collect::<Vec<_>>().join("\n");
            let body = body.trim_start_matches("```").trim_end_matches("```").trim();
            row_body(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(body).font(style::mono(style::TS_MICRO)).color(style::TEXT_SECONDARY)).wrap());
            });
        }
        ui.add_space(style::SP_4);
        return;
    }
    match item.role {
        Role::User => {
            // CM-1: a quiet elevated card, right-aligned.
            ui.add_space(style::SP_4);
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                egui::Frame::new()
                    .fill(style::bg_elevated())
                    .stroke(style::stroke_subtle())
                    .corner_radius(CornerRadius::same(style::R_MD))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width() * 0.85);
                        let text = item.text.trim();
                        let shown = if text.starts_with("Explain this:") { "Explain this output".to_string() } else { text.to_string() };
                        ui.add(egui::Label::new(RichText::new(shown).size(style::TS_BODY).color(style::TEXT_PRIMARY)).wrap());
                    });
            });
            ui.add_space(style::SP_12);
        }
        Role::Assistant => {
            let langs = fence_langs(&item.text);
            let mut k = 0;
            for seg in ai::segments(&item.text) {
                match seg {
                    Segment::Text(t) => {
                        md_text(ui, &t, i);
                        ui.add_space(style::SP_4);
                    }
                    Segment::Code { code, command } => {
                        let lang = langs.get(k).cloned().unwrap_or_default();
                        k += 1;
                        ui.add_space(style::SP_4);
                        code_block(ui, item, cx, &code, command, &lang, k, acts);
                        ui.add_space(style::SP_8);
                    }
                }
            }
            ui.add_space(style::SP_12);
        }
    }
}

// ---------------------------------------------------------------------
// Code blocks (CM-3, DG-2, DG-4)
// ---------------------------------------------------------------------

/// Languages of the non-empty fenced blocks in `text`, in order (matches `ai::segments`).
fn fence_langs(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut open: Option<(String, bool)> = None;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            match open.take() {
                None => open = Some((t.trim_start_matches('`').trim().to_lowercase(), false)),
                Some((lang, has)) => {
                    if has {
                        out.push(lang);
                    }
                }
            }
        } else if let Some((_, has)) = open.as_mut() {
            if !line.trim().is_empty() {
                *has = true;
            }
        }
    }
    if let Some((lang, true)) = open {
        out.push(lang);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn code_block(ui: &mut egui::Ui, item: &crate::app::ChatItem, cx: &ItemCx, code: &str, command: Option<usize>, _lang: &str, k: usize, acts: &mut Vec<Act>) {
    let i = cx.i;
    let shell = command.is_some();
    let risk = if shell { danger::assess(code) } else { None };
    let ran = command.is_some_and(|c| item.ran.get(c).copied().unwrap_or(false));
    // The agent waits on this block: its actions are the step's main decision, so
    // they sit under the code and stay visible.
    let step = command.filter(|_| !ran && cx.agent_mode && cx.awaiting);
    let actions_id = ui.make_persistent_id(("code_actions", i, k));
    let destructive_run = risk.as_ref().is_some_and(|d| d.severity.needs_confirm()) && command.is_some() && step.is_none() && !ran;
    let n_icons = 1 + if command.is_some() && step.is_none() && !ran { if destructive_run { 1 } else { 2 } } else { 0 };
    let w = style::H_COMPACT * n_icons as f32 + if destructive_run { 44.0 } else { 0.0 } + if ran { 36.0 } else { 0.0 };
    // Long blocks are folded to their first lines (Copy and Run still use all of it).
    let n_lines = code.lines().count();
    let fold_id = ui.make_persistent_id(("code_more", i, k));
    let unfolded = ui.data(|d| d.get_temp::<bool>(fold_id)).unwrap_or(false);
    let folded = n_lines > FOLD_LINES && !unfolded;
    let shown_code = if folded { code.lines().take(FOLD_LINES).collect::<Vec<_>>().join("\n") } else { code.to_string() };
    let resp = code_frame(ui, |ui| {
        let code = shown_code.as_str();
        // Keep a one-line command clear of the hover actions.
        let reserve = if code.contains('\n') { 0.0 } else { w + 4.0 };
        let wrap = (ui.available_width() - reserve).max(60.0);
        let job = if shell {
            shell_job(code, style::TS_SMALL, wrap)
        } else {
            let mut j = egui::text::LayoutJob::single_section(code.to_string(), egui::TextFormat { font_id: style::mono(style::TS_SMALL), color: style::SYN_ARG, ..Default::default() });
            j.wrap.max_width = wrap;
            j
        };
        ui.add(egui::Label::new(job).wrap());
    });
    let rect = resp.rect;
    // Hover actions in the top-right corner: icon-only ghost buttons. They are
    // always laid out (so Tab reaches them) but only painted while the block is
    // hovered, one of them has focus, or a destructive Run waits for its confirm.
    let focus_within = ui.data(|d| d.get_temp::<bool>(actions_id)).unwrap_or(false);
    let armed = command.is_some_and(|_| is_armed(ui, ("code_run", i, k)));
    let hovered = ui.rect_contains_pointer(rect);
    let shown = hovered || focus_within || armed || demo_show_code_actions();
    let t = ui.ctx().animate_bool_with_time(actions_id.with("t"), shown, style::ANIM_HOVER);
    let mut any_focus = false;
    let bar = Rect::from_min_size(pos2(rect.right() - w - 6.0, rect.top() + 5.0), vec2(w, style::H_COMPACT));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.multiply_opacity(t);
    // Backdrop so long lines don't show through; sized once the buttons are laid out.
    let backdrop = child.painter().add(egui::Shape::Noop);
    child.spacing_mut().item_spacing.x = 0.0;
    let r = btn(Kind::Ghost, "").icon(Icon::Copy).small().tip("Copy").ui(&mut child);
    any_focus |= r.has_focus();
    if r.clicked() {
        child.ctx().copy_text(code.to_string());
        acts.push(Act::Copied);
    }
    if let Some(c) = command {
        if ran {
            child.add_space(style::SP_4);
            child.label(RichText::new("Ran").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        } else if step.is_none() {
            let r = btn(Kind::Ghost, "").icon(Icon::Insert).small().tip("Insert into the terminal without running").ui(&mut child);
            any_focus |= r.has_focus();
            if r.clicked() {
                acts.push(Act::Insert(code.to_string()));
            }
            let (run, f) = run_button(&mut child, ("code_run", i, k), "Run", risk.as_ref(), true);
            any_focus |= f;
            if run {
                acts.push(Act::RunChat(i, c));
            }
        }
    }
    if t > 0.0 {
        let r = child.min_rect().expand2(vec2(4.0, 1.0));
        child.painter().set(backdrop, egui::Shape::rect_filled(r, CornerRadius::same(style::R_SM), style::bg_code()));
    }
    if any_focus != focus_within {
        ui.data_mut(|d| d.insert_temp(actions_id, any_focus));
    }
    if n_lines > FOLD_LINES && more_link(ui, &if folded { format!("Show {} more lines", n_lines - FOLD_LINES) } else { "Show less".to_string() }) {
        ui.data_mut(|d| d.insert_temp(fold_id, folded));
    }
    if let Some(d) = &risk {
        ui.add_space(style::SP_4);
        risk_line(ui, d);
    }
    if let Some(c) = step {
        ui.add_space(style::SP_8);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            if run_button(ui, ("code_run", i, k), "Run step", risk.as_ref(), false).0 {
                acts.push(Act::RunChat(i, c));
            }
            if btn(Kind::Ghost, "Stop").small().tip("Stop the agent").ui(ui).clicked() {
                acts.push(Act::StopAgent);
            }
        });
    }
}

/// Demo/screenshot: TERMAI_DEMO_CODE=hover shows every code block's hover actions.
fn demo_show_code_actions() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("TERMAI_DEMO_CODE").is_ok_and(|v| v == "hover"))
}

/// A plain mono block: code background, 1 px subtle border, small radius.
fn code_frame(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    egui::Frame::new()
        .fill(style::bg_code())
        .stroke(style::stroke_subtle())
        .corner_radius(CornerRadius::same(style::R_SM))
        .inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // A frame's content takes the layout of where it is: inside a row (an
            // expanded step's body is indented with `horizontal_top`) its lines would go
            // side by side, and a wrapped output after the one-line command got the
            // last few pixels of width: one character per line.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
        })
        .response
}

/// "Destructive · recursively force-deletes /x" (or "Caution · …") and its colour.
pub(crate) fn risk_text(d: &DangerInfo) -> (String, Color32) {
    let mut reason = d.reason.trim().to_string();
    if let Some(f) = reason.chars().next() {
        // Lower-case the first word unless it looks like a name (e.g. "Docker", "SSH").
        let second_upper = reason.chars().nth(1).is_some_and(|c| c.is_uppercase());
        if !second_upper {
            reason = f.to_lowercase().collect::<String>() + &reason[f.len_utf8()..];
        }
    }
    let col = if d.severity == Severity::Caution { style::WARNING } else { style::DANGER_FG };
    (format!("{} · {reason}", d.severity.label()), col)
}

/// One quiet line under a risky command (DG-2, DG-3).
fn risk_line(ui: &mut egui::Ui, d: &DangerInfo) {
    let (text, col) = risk_text(d);
    ui.add(egui::Label::new(RichText::new(text).size(style::TS_SMALL).color(col)).wrap()).on_hover_text(danger::CAPTION);
}

fn is_armed(ui: &egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug) -> bool {
    let id = ui.make_persistent_id(salt);
    let now = ui.input(|i| i.time);
    ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < CONFIRM_SECS)
}

/// Run button with confirm-to-run for destructive commands (DG-4): the first click
/// arms it ("Confirm run"), a second click within a few seconds runs. `icon` makes
/// the safe variant an icon-only ghost button (code-block corner); otherwise it is
/// the primary text button. Returns (run now, has keyboard focus).
fn run_button(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, label: &str, risk: Option<&DangerInfo>, icon: bool) -> (bool, bool) {
    let id = ui.make_persistent_id(salt);
    let destructive = risk.is_some_and(|d| d.severity.needs_confirm());
    if !destructive {
        let r = if icon { btn(Kind::Ghost, "").icon(Icon::Play).small().tip(label).ui(ui) } else { btn(Kind::Primary, label).small().ui(ui) };
        return (r.clicked(), r.has_focus());
    }
    let now = ui.input(|i| i.time);
    let armed = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < CONFIRM_SECS);
    if armed {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        let r = btn(Kind::Danger, "Confirm run").small().tip("Click again to run this destructive command").ui(ui);
        if r.clicked() {
            ui.data_mut(|d| d.remove::<f64>(id));
            return (true, true);
        }
        (false, r.has_focus())
    } else {
        let r = btn(Kind::DangerText, label).small().tip("Destructive: you'll be asked to confirm").ui(ui);
        if r.clicked() {
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        (false, r.has_focus())
    }
}

/// [`run_button`] as a text button.
pub(crate) fn confirm_run(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, label: &str, risk: Option<&DangerInfo>) -> bool {
    run_button(ui, salt, label, risk, false).0
}

/// Shell highlighting for a code block, in the restrained shared palette
/// (`style::SYN_*`): plain text for commands and arguments, dimmer flags and
/// operators, one muted colour for strings.
pub(crate) fn shell_job(code: &str, size: f32, wrap: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let font = style::mono(size);
    for (r, col) in shell_spans(code) {
        if r.start < r.end {
            job.append(&code[r], 0.0, egui::TextFormat { font_id: font.clone(), color: col, ..Default::default() });
        }
    }
    job
}

/// Splits a shell command into coloured spans that cover all of `code`.
pub(crate) fn shell_spans(code: &str) -> Vec<(Range<usize>, Color32)> {
    let b = code.as_bytes();
    let mut out: Vec<(Range<usize>, Color32)> = vec![];
    let mut i = 0;
    let mut expect_cmd = true;
    while i < b.len() {
        let c = b[i];
        let start = i;
        if c == b'\n' {
            i += 1;
            expect_cmd = true;
            out.push((start..i, style::SYN_ARG));
        } else if c.is_ascii_whitespace() {
            while i < b.len() && b[i].is_ascii_whitespace() && b[i] != b'\n' {
                i += 1;
            }
            out.push((start..i, style::SYN_ARG));
        } else if c == b'#' && (start == 0 || b[start - 1].is_ascii_whitespace()) {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            out.push((start..i, style::SYN_COMMENT));
        } else if c == b'\'' || c == b'"' {
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == b'\\' && c == b'"' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(b.len());
            out.push((start..i, style::SYN_STRING));
            expect_cmd = false;
        } else if matches!(c, b'|' | b'&' | b';' | b'>' | b'<' | b'(' | b')') || (c.is_ascii_digit() && matches!(b.get(i + 1), Some(b'>' | b'<')) && (start == 0 || b[start - 1].is_ascii_whitespace())) {
            // Operators and redirections, including fd redirections such as `2>`.
            if c.is_ascii_digit() {
                i += 1;
            }
            while i < b.len() && matches!(b[i], b'|' | b'&' | b';' | b'>' | b'<') {
                i += 1;
            }
            if i == start {
                i += 1;
            }
            let op = &code[start..i];
            expect_cmd = !op.contains('>') && !op.contains('<');
            out.push((start..i, style::SYN_OP));
        } else {
            while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'|' | b';' | b'&' | b'>' | b'<' | b'\'' | b'"' | b'(' | b')') {
                i += 1;
            }
            // Keep a quoted tail (e.g. --format='x') with its own colour on the next round.
            let w = &code[start..i];
            let col = if w.starts_with('$') || (expect_cmd && w.contains('=') && !w.starts_with('=')) {
                style::SYN_FLAG
            } else if expect_cmd {
                if !matches!(w, "sudo" | "env" | "nohup" | "time" | "doas") {
                    expect_cmd = false;
                }
                style::SYN_COMMAND
            } else if w.starts_with('-') {
                style::SYN_FLAG
            } else {
                style::SYN_ARG
            };
            out.push((start..i, col));
        }
    }
    out
}

// ---------------------------------------------------------------------
// Markdown (CM-5, CM-6)
// ---------------------------------------------------------------------

/// Light Markdown for AI answers: headings, bullets, numbered lists, quotes,
/// tables (as a grid), **bold**, *italic*, `code` and links.
fn md_text(ui: &mut egui::Ui, text: &str, item: usize) {
    let body = style::TS_BODY;
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    ui.spacing_mut().item_spacing.y = 3.0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        let t = line.trim_start();
        if t.is_empty() {
            ui.add_space(style::SP_4);
            i += 1;
            continue;
        }
        // A table: consecutive lines starting with '|'.
        if t.starts_with('|') {
            let mut rows: Vec<Vec<String>> = vec![];
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                let r = lines[i].trim().trim_matches('|');
                let cells: Vec<String> = r.split('|').map(|c| c.trim().replace("**", "").replace('`', "")).collect();
                if !cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')) {
                    rows.push(cells);
                }
                i += 1;
            }
            md_table(ui, &rows, (item, i));
            continue;
        }
        // A quote.
        if let Some(q) = t.strip_prefix("> ").or_else(|| (t == ">").then_some("")) {
            let w = ui.available_width() - 14.0;
            quote(ui, |ui| {
                md_inline_label(ui, q, body, false, w, style::TEXT_SECONDARY);
            });
            i += 1;
            continue;
        }
        let (size, strong, rest, bullet, top) = if let Some(h) = t.strip_prefix("# ") {
            (style::TS_TITLE, true, h, None, style::SP_8)
        } else if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("#### ")) {
            (body, true, h, None, style::SP_4)
        } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("• ")) {
            (body, false, b, Some("•".to_string()), 0.0)
        } else if let Some((n, b)) = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())) {
            (body, false, b, Some(format!("{n}.")), 0.0)
        } else {
            (body, false, t, None, 0.0)
        };
        if top > 0.0 && i > 0 {
            ui.add_space(top);
        }
        let indent = (line.len() - t.len()).min(8) as f32 * 4.0;
        let bullet_w = if bullet.is_some() { 16.0 } else { 0.0 };
        let wrap_w = ui.available_width() - indent - bullet_w;
        if let Some(b) = bullet {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent + 2.0);
                let (r, _) = ui.allocate_exact_size(vec2(bullet_w, 18.0), egui::Sense::hover());
                ui.painter().text(pos2(r.left(), r.top() + 1.0), egui::Align2::LEFT_TOP, b, style::ui_font(size), style::TEXT_TERTIARY);
                md_inline_label(ui, rest, size, strong, wrap_w, style::TEXT_PRIMARY);
            });
        } else {
            md_inline_label(ui, rest, size, strong, wrap_w, style::TEXT_PRIMARY);
        }
        i += 1;
    }
}

fn md_table(ui: &mut egui::Ui, rows: &[Vec<String>], salt: (usize, usize)) {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return;
    }
    egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_subtle()).corner_radius(CornerRadius::same(style::R_SM)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::horizontal().id_salt(("md_table", salt)).show(ui, |ui| {
            egui::Grid::new(("md_grid", salt)).num_columns(cols).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
                for (n, r) in rows.iter().enumerate() {
                    for c in 0..cols {
                        let cell = r.get(c).cloned().unwrap_or_default();
                        let rt = if n == 0 { RichText::new(cell).sb().size(style::TS_SMALL).color(style::TEXT_PRIMARY) } else { RichText::new(cell).size(style::TS_SMALL).color(style::TEXT_SECONDARY) };
                        ui.add(egui::Label::new(rt).extend());
                    }
                    ui.end_row();
                }
            });
        });
    });
    ui.add_space(style::SP_4);
}

/// One line of Markdown text with **bold**, *italic*, `code` spans and links.
/// Byte ranges of IPv4 addresses (with a /prefix or :port) and IPv6 addresses in
/// prose, highlighted as key facts.
pub(crate) fn key_facts(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let boundary = |k: usize| k == 0 || !(b[k - 1].is_ascii_alphanumeric() || b[k - 1] == b'.' || b[k - 1] == b':' || b[k - 1] == b'_');
    while i < b.len() {
        if !boundary(i) || !b[i].is_ascii_hexdigit() {
            i += 1;
            continue;
        }
        // The longest run of address characters from here.
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_hexdigit() || b[j] == b'.' || b[j] == b':' || b[j] == b'/') {
            j += 1;
        }
        let mut tok = &text[i..j];
        // Sentence punctuation isn't part of it.
        while tok.ends_with(['.', ':', '/']) {
            tok = &tok[..tok.len() - 1];
        }
        let end = i + tok.len();
        let after_ok = end >= b.len() || !(b[end].is_ascii_alphanumeric() || b[end] == b'_');
        if after_ok && (is_ipv4ish(tok) || is_ipv6ish(tok)) {
            out.push((i, end));
            i = end;
        } else {
            i = j.max(i + 1);
        }
    }
    out
}

fn is_ipv4ish(tok: &str) -> bool {
    let (addr, rest) = match tok.find(['/', ':']) {
        Some(p) => (&tok[..p], &tok[p + 1..]),
        None => (tok, ""),
    };
    let parts: Vec<&str> = addr.split('.').collect();
    let quad = parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|c| c.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n <= 255));
    quad && (tok.len() == addr.len() || (!rest.is_empty() && rest.len() <= 5 && rest.bytes().all(|c| c.is_ascii_digit())))
}

fn is_ipv6ish(tok: &str) -> bool {
    let addr = tok.split('/').next().unwrap_or("");
    let groups: Vec<&str> = addr.split(':').collect();
    // Not a time of day (09:13:49): it needs a "::" or a hex letter.
    let hexy = addr.contains("::") || groups.iter().any(|g| g.bytes().any(|c| c.is_ascii_alphabetic()));
    hexy && (3..=8).contains(&groups.len())
        && addr.contains("::") == groups.iter().any(|g| g.is_empty())
        && groups.iter().all(|g| g.len() <= 4 && g.bytes().all(|c| c.is_ascii_hexdigit()))
        && groups.iter().filter(|g| !g.is_empty()).count() >= 2
}

fn is_web_url(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("https://") || u.starts_with("http://")
}

/// Renders one inline Markdown line, making `[label](url)` and bare `http(s)://…` links
/// clickable with a pointer cursor and URL tooltip on hover.
fn md_inline_label(ui: &mut egui::Ui, text: &str, size: f32, strong: bool, wrap_width: f32, color: Color32) {
    let (job, links) = md_inline(text, size, strong, wrap_width, color);
    if links.is_empty() {
        ui.add(egui::Label::new(job).wrap());
        return;
    }
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    ui.painter().galley(rect.min, galley.clone(), color);
    let hovered_url = resp.hover_pos().and_then(|pos| {
        let rel = pos - rect.min;
        if !galley.rows.iter().any(|row| row.rect().contains(rel.to_pos2())) {
            return None;
        }
        let c = galley.cursor_from_pos(rel).index.0;
        links
            .iter()
            .find(|(r, _)| {
                r.contains(&c)
                    || (c == r.end && c > r.start && {
                        let end_x = galley.pos_from_cursor(egui::text::CCursor::new(r.end)).max.x;
                        let prev_x = galley.pos_from_cursor(egui::text::CCursor::new(r.end - 1)).min.x;
                        rel.x >= prev_x && rel.x <= end_x
                    })
            })
            .map(|(_, u)| u.as_str())
    });
    if let Some(url) = hovered_url {
        let url_owned = url.to_string();
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url_owned.clone()));
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url_owned);
    }
}

fn md_inline(text: &str, size: f32, strong: bool, wrap_width: f32, color: Color32) -> (egui::text::LayoutJob, Vec<(Range<usize>, String)>) {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width.max(40.0);
    let mut links: Vec<(Range<usize>, String)> = vec![];
    let text_fmt = |bold: bool, italic: bool| TextFormat {
        font_id: if bold { style::sb(size) } else { style::ui_font(size) },
        color,
        italics: italic,
        ..Default::default()
    };
    let link_fmt = || TextFormat { font_id: style::ui_font(size), color: style::ACCENT_FG, underline: Stroke::new(1.0, style::ACCENT_FG.gamma_multiply(0.5)), ..Default::default() };
    let fact_fmt = || TextFormat { font_id: style::sb(size), color: style::ACCENT_FG, ..Default::default() };
    let append_plain = |job: &mut LayoutJob, chunk: &str, bold: bool, italic: bool| {
        let mut at = 0;
        for (from, to) in key_facts(chunk) {
            job.append(&chunk[at..from], 0.0, text_fmt(bold, italic));
            job.append(&chunk[from..to], 0.0, fact_fmt());
            at = to;
        }
        job.append(&chunk[at..], 0.0, text_fmt(bold, italic));
    };
    let next_url = |s: &str| match (s.find("https://"), s.find("http://")) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let flush = |job: &mut LayoutJob, links: &mut Vec<(Range<usize>, String)>, buf: &mut String, bold: bool, italic: bool, code: bool| {
        if buf.is_empty() {
            return;
        }
        if code {
            // CM-6: thin-space padding so the background doesn't hug the glyphs.
            let fmt = TextFormat { font_id: style::mono(size - 1.0), color: style::TEXT_PRIMARY, background: style::BG_HOVER, ..Default::default() };
            job.append(&format!("\u{2009}{buf}\u{2009}"), 0.0, fmt);
        } else {
            // Bare links.
            let mut rest = buf.as_str();
            while let Some(p) = next_url(rest) {
                append_plain(job, &rest[..p], bold, italic);
                let end = rest[p..].find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | ']' | '"' | '\'')).map(|e| p + e).unwrap_or(rest.len());
                let mut url_end = end;
                while url_end > p && rest[..url_end].ends_with(['.', ',', ';', ':']) {
                    url_end -= 1;
                }
                let url = &rest[p..url_end];
                let start_ch = job.text.chars().count();
                job.append(url, 0.0, link_fmt());
                let end_ch = job.text.chars().count();
                if end_ch > start_ch {
                    links.push((start_ch..end_ch, url.to_string()));
                }
                rest = &rest[url_end..];
            }
            // Key facts (addresses) stand out in the prose.
            append_plain(job, rest, bold, italic);
        }
        buf.clear();
    };
    let mut bold = strong;
    let mut italic = false;
    let mut code = false;
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    // Byte offset of each char, so a "[" looks at the text after it in place (copying the
    // rest of the line at every "[" made long bracket-heavy lines quadratic).
    let at: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let last_link = text.rfind("](");
    let mut k = 0;
    while k < chars.len() {
        let c = chars[k];
        if c == '`' {
            flush(&mut job, &mut links, &mut buf, bold, italic, code);
            code = !code;
        } else if !code && c == '*' && chars.get(k + 1) == Some(&'*') {
            k += 1;
            flush(&mut job, &mut links, &mut buf, bold, italic, code);
            bold = if strong { true } else { !bold };
        } else if !code && c == '*' && (italic || chars.get(k + 1).is_some_and(|n| !n.is_whitespace())) {
            flush(&mut job, &mut links, &mut buf, bold, italic, code);
            italic = !italic;
        } else if !code && c == '[' && last_link.is_some_and(|l| l > at[k]) {
            // [label](url)
            let rest = &text[at[k]..];
            if let Some(close) = rest.find("](") {
                if let Some(end) = rest[close..].find(')') {
                    flush(&mut job, &mut links, &mut buf, bold, italic, code);
                    let label = &rest[1..close];
                    let url = rest[close + 2..close + end].trim();
                    let start_ch = job.text.chars().count();
                    job.append(label, 0.0, if is_web_url(url) { link_fmt() } else { text_fmt(bold, italic) });
                    let end_ch = job.text.chars().count();
                    if is_web_url(url) && end_ch > start_ch {
                        links.push((start_ch..end_ch, url.to_string()));
                    }
                    k += rest[..close + end + 1].chars().count();
                    continue;
                }
            }
            buf.push(c);
        } else {
            buf.push(c);
        }
        k += 1;
    }
    flush(&mut job, &mut links, &mut buf, bold, italic, code);
    (job, links)
}

/// A left-ruled quote block (2 px `border_default()`).
fn quote(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let r = egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 0, top: 2, bottom: 2 }).show(ui, add).response.rect;
    ui.painter().rect_filled(Rect::from_min_size(r.left_top() + vec2(2.0, 0.0), vec2(2.0, r.height())), CornerRadius::same(1), style::border_default());
}

/// A chevron + label disclosure row; returns whether it is open.
fn disclosure(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, label: &str) -> bool {
    let id = ui.make_persistent_id(salt);
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let font = style::ui_font(style::TS_SMALL);
    let shown = style::elide(ui, label, font.clone(), (ui.available_width() - 30.0).max(40.0));
    let w = ui.painter().layout_no_wrap(shown.clone(), font.clone(), style::TEXT_TERTIARY).size().x + 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, style::H_COMPACT), egui::Sense::click());
    let t = style::hover_t(ui, &resp);
    let col = style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t);
    let p = ui.painter();
    style::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 7.0, rect.center().y), vec2(11.0, 11.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, col);
    p.text(pos2(rect.left() + 20.0, rect.center().y), egui::Align2::LEFT_CENTER, shown, font, col);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open
}

// ---------------------------------------------------------------------
// Agent steps, tool calls, plans, approvals (AG-1…AG-9)
// ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowStatus {
    Done,
    Failed,
    Working,
    StillRunning,
    Pending,
    Skipped,
}

struct StepRow {
    status: RowStatus,
    verb: &'static str,
    /// Icon before the text (tool kind); `None` and `mono` draws a `$`.
    prefix: Option<Icon>,
    text: String,
    /// Quiet text after it ("+3 more").
    suffix: String,
    mono: bool,
    meta: String,
    meta_tone: Tone,
    expandable: bool,
    link_up: bool,
    link_down: bool,
    /// "Show in terminal" for this chat item's command (on hover).
    reveal: Option<usize>,
    /// The other thread this row acted in: its name and session, as a pill that goes there.
    tag: Option<(String, u64)>,
}

/// The pill of a row that reached into another thread (none for a call without one).
fn thread_tag(p: &crate::crosstalk::Peer) -> Option<(String, u64)> {
    (!p.thread.is_empty()).then(|| (p.thread.clone(), p.sid))
}

/// The widest a thread pill's name gets.
const TAG_MAX: f32 = 150.0;

const ROW_H: f32 = 28.0;
/// Width reserved for the right-hand meta column (AG-1).
const META_MIN: f32 = 72.0;

/// Outline status icon (AG-2): ✓ green, ✕ red, spinner, ring.
fn status_icon(p: &egui::Painter, c: egui::Pos2, st: RowStatus, now: f64) {
    let r = Rect::from_center_size(c, vec2(14.0, 14.0));
    match st {
        RowStatus::Done => style::paint_icon(p, r, Icon::Check, style::SUCCESS),
        RowStatus::Failed => style::paint_icon(p, r.shrink(1.0), Icon::Close, style::DANGER_FG),
        RowStatus::Working => spinner(p, c, 5.5, style::AI_FG, now),
        RowStatus::StillRunning => {
            p.circle_stroke(c, 5.5, Stroke::new(1.5, style::WARNING));
            p.circle_filled(c, 2.0, style::WARNING);
        }
        RowStatus::Pending => {
            p.circle_stroke(c, 5.5, Stroke::new(1.5, style::TEXT_TERTIARY));
        }
        RowStatus::Skipped => {
            p.circle_stroke(c, 5.5, Stroke::new(1.5, style::TEXT_DISABLED));
            p.line_segment([c - vec2(3.0, 0.0), c + vec2(3.0, 0.0)], Stroke::new(1.5, style::TEXT_DISABLED));
        }
    }
}

/// One compact timeline row; returns whether it is expanded. A row with `reveal` gets a
/// "Show in terminal" button while hovered.
fn step_line(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, row: &StepRow, hover: &str, acts: &mut Vec<Act>) -> bool {
    let id = ui.make_persistent_id(salt);
    let mut open = ui.data(|d| d.get_temp::<bool>(id).or_else(|| d.get_temp::<bool>(demo_rows_open_id()))).unwrap_or(false);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), if row.expandable { egui::Sense::click() } else { egui::Sense::hover() });
    let now = ui.input(|x| x.time);
    let t = if row.expandable { style::hover_t(ui, &resp) } else { 0.0 };
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t));
    }
    let ic = pos2(rect.left() + 10.0, rect.center().y);
    // Timeline connector between consecutive rows.
    let line = Stroke::new(1.0, style::border_default());
    if row.link_up {
        p.vline(ic.x, rect.top()..=ic.y - 9.0, line);
    }
    if row.link_down || (open && row.expandable) {
        p.vline(ic.x, ic.y + 9.0..=rect.bottom(), line);
    }
    let animate = ui.data(|d| d.get_temp::<bool>(animate_id())).unwrap_or(true);
    status_icon(p, ic, row.status, if animate { now } else { 0.0 });
    if animate && row.status == RowStatus::Working {
        ui.ctx().request_repaint_after(SPIN_FRAME);
    }
    let meta_font = style::ui_font(style::TS_MICRO);
    let meta_w = if row.meta.is_empty() { 0.0 } else { p.layout_no_wrap(row.meta.clone(), meta_font.clone(), style::TEXT_TERTIARY).size().x.max(META_MIN - 8.0) + 8.0 };
    let chevron = if row.expandable { 18.0 } else { 0.0 };
    let reveal_w = if row.reveal.is_some() { 26.0 } else { 0.0 };
    let tag_font = style::ui_font(style::TS_MICRO);
    let tag_name = row.tag.as_ref().map(|(n, _)| style::elide(ui, n, tag_font.clone(), TAG_MAX));
    let tag_w = tag_name.as_ref().map(|n| ui.painter().layout_no_wrap(n.clone(), tag_font.clone(), style::AI_FG).size().x + 28.0 + 8.0).unwrap_or(0.0);
    let mut x = rect.left() + 24.0;
    if !row.verb.is_empty() {
        let g = p.layout_no_wrap(row.verb.to_string(), style::ui_font(style::TS_SMALL), style::TEXT_SECONDARY);
        let w = g.size().x;
        p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, style::TEXT_SECONDARY);
        x += w + 6.0;
    } else if let Some(i) = row.prefix {
        style::paint_icon(p, Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(13.0, 13.0)), i, style::TEXT_TERTIARY);
        x += 18.0;
    } else if row.mono {
        let g = p.layout_no_wrap("$".to_string(), style::mono(style::TS_SMALL), style::TEXT_TERTIARY);
        let w = g.size().x;
        p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, style::TEXT_TERTIARY);
        x += w + 6.0;
    }
    let font = if row.mono { style::mono(style::TS_SMALL) } else { style::ui_font(style::TS_SMALL) };
    let suffix_font = style::ui_font(style::TS_SMALL);
    let suffix_w = if row.suffix.is_empty() { 0.0 } else { p.layout_no_wrap(row.suffix.clone(), suffix_font.clone(), style::TEXT_TERTIARY).size().x + 8.0 };
    let avail = (rect.right() - x - meta_w - chevron - reveal_w - tag_w - suffix_w - 8.0).max(30.0);
    let one = row.text.lines().next().unwrap_or("").to_string() + if row.text.lines().count() > 1 { " …" } else { "" };
    let text = style::elide(ui, &one, font.clone(), avail);
    let col = if row.status == RowStatus::Skipped { style::TEXT_TERTIARY } else { style::TEXT_PRIMARY };
    let p = ui.painter();
    let r = p.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, text, font, col);
    if !row.suffix.is_empty() {
        p.text(pos2(r.right() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &row.suffix, suffix_font, style::TEXT_TERTIARY);
    }
    if !row.meta.is_empty() {
        let mcol = if row.meta_tone == Tone::Neutral { style::TEXT_TERTIARY } else { row.meta_tone.fg() };
        p.text(pos2(rect.right() - chevron - 4.0, rect.center().y), egui::Align2::RIGHT_CENTER, &row.meta, meta_font, mcol);
    }
    if row.expandable {
        let cr = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(11.0, 11.0));
        style::paint_icon(p, cr, if open { Icon::ChevronDown } else { Icon::ChevronRight }, style::mix(style::TEXT_TERTIARY, style::TEXT_SECONDARY, t));
    }
    let resp = if !hover.is_empty() && (row.mono || hover.len() > 40 || !row.suffix.is_empty()) { resp.on_hover_text(hover) } else { resp };
    if let (Some((full, sid)), Some(name)) = (&row.tag, tag_name) {
        // "↗ thread": where this row acted; a click goes there.
        let right = rect.right() - chevron - meta_w - reveal_w - 4.0;
        let pill = Rect::from_min_max(pos2(right - (tag_w - 8.0), rect.center().y - 9.0), pos2(right, rect.center().y + 9.0));
        let b = ui.interact(pill, id.with("thread"), if *sid != 0 { egui::Sense::click() } else { egui::Sense::hover() });
        let bt = if *sid != 0 { style::hover_t(ui, &b) } else { 0.0 };
        let p = ui.painter();
        p.rect_filled(pill, CornerRadius::same(9), style::mix(style::ai_soft_bg(), style::AI_FG.gamma_multiply(0.28), bt));
        style::paint_icon(p, Rect::from_center_size(pos2(pill.left() + 12.0, pill.center().y), vec2(10.0, 10.0)), Icon::ArrowUpRight, style::AI_FG);
        p.text(pos2(pill.left() + 20.0, pill.center().y), egui::Align2::LEFT_CENTER, name, tag_font, style::AI_FG);
        if *sid != 0 && b.on_hover_text(format!("Go to “{full}”")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::ShowThread(*sid));
            return open && row.expandable;
        }
    }
    if let Some(item) = row.reveal {
        // "Show in terminal": the block this command made.
        let br = Rect::from_center_size(pos2(rect.right() - chevron - meta_w - tag_w - 4.0 - 11.0, rect.center().y), vec2(22.0, 22.0));
        let shown = ui.rect_contains_pointer(rect) || demo_show_code_actions();
        let b = ui.interact(br, id.with("reveal"), egui::Sense::click());
        if shown {
            let bt = style::hover_t(ui, &b);
            let p = ui.painter();
            p.rect_filled(br, CornerRadius::same(style::R_SM), style::mix(style::bg_elevated(), style::BG_ACTIVE, bt));
            style::paint_icon(p, Rect::from_center_size(br.center(), vec2(12.0, 12.0)), Icon::Terminal, style::mix(style::TEXT_TERTIARY, style::TEXT_PRIMARY, bt));
        }
        if shown && b.on_hover_text("Show in terminal").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::RevealStep(item));
            return open && row.expandable;
        }
    }
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open && row.expandable
}

/// Screenshots: every step row starts expanded (`--demo ai-rows-open`).
fn demo_rows_open_id() -> egui::Id {
    egui::Id::unique("demo_rows_open")
}

/// "+3 more" after a summarised command chain.
fn more_suffix(more: usize) -> String {
    if more == 0 {
        String::new()
    } else {
        format!("+{more} more")
    }
}

/// A command line as a one-line summary: the first command of a chain (`;`, `&&`,
/// `||`, newlines; pipes stay together) and how many more follow.
pub(crate) fn command_summary(cmd: &str) -> (String, usize) {
    let parts = split_chain(cmd);
    match parts.split_first() {
        Some((first, rest)) => (first.to_string(), rest.len()),
        None => (cmd.trim().to_string(), 0),
    }
}

/// Splits a command line at `;`, `&&`, `||` and newlines outside quotes.
fn split_chain(cmd: &str) -> Vec<&str> {
    let b = cmd.as_bytes();
    let mut out = vec![];
    let (mut start, mut i, mut quote) = (0, 0, None::<u8>);
    fn push<'a>(cmd: &'a str, a: usize, z: usize, out: &mut Vec<&'a str>) {
        let p = cmd[a..z].trim();
        if !p.is_empty() {
            out.push(p);
        }
    }
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) => {
                if c == b'\\' && q == b'"' {
                    i += 1;
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                b'\'' | b'"' => quote = Some(c),
                b'\\' => i += 1,
                b';' | b'\n' => {
                    push(cmd, start, i, &mut out);
                    start = i + 1;
                }
                b'&' | b'|' if b.get(i + 1) == Some(&c) => {
                    push(cmd, start, i, &mut out);
                    i += 1;
                    start = i + 1;
                }
                _ => {}
            },
        }
        i += 1;
    }
    push(cmd, start, b.len().max(start), &mut out);
    out
}

/// The full command, shell-highlighted, at the top of an expanded row.
fn full_command(ui: &mut egui::Ui, command: &str) {
    if command.trim().is_empty() {
        return;
    }
    let mut job = egui::text::LayoutJob::single_section("$ ".into(), egui::TextFormat { font_id: style::mono(style::TS_MICRO), color: style::TEXT_TERTIARY, ..Default::default() });
    for (r, col) in shell_spans(command) {
        job.append(&command[r], 0.0, egui::TextFormat { font_id: style::mono(style::TS_MICRO), color: col, ..Default::default() });
    }
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap());
    ui.add_space(style::SP_4);
}

/// Output in mono: its last [`FOLD_LINES`] lines until "Show all" (no scroll box
/// inside the terminal's timeline, so the wheel always scrolls the timeline).
pub(crate) fn capped_output(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, text: &str, color: Color32) {
    let text = text.trim_end();
    if text.trim().is_empty() {
        return;
    }
    // Lines without walking them twice: the text doesn't end in a newline.
    let n = text.bytes().filter(|b| *b == b'\n').count() + 1;
    let id = ui.make_persistent_id(salt);
    let all = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let font = style::mono(style::TS_MICRO);
    let shown = if n <= FOLD_LINES || all {
        text.to_string()
    } else {
        // The last lines, found from the end (outputs run to megabytes).
        let from = text.rmatch_indices('\n').nth(FOLD_LINES - 1).map_or(0, |(i, _)| i + 1);
        text[from..].lines().collect::<Vec<_>>().join("\n")
    };
    if n > FOLD_LINES && !all {
        ui.label(RichText::new(format!("… {} earlier lines", n - FOLD_LINES)).font(font.clone()).color(style::TEXT_DISABLED));
    }
    ui.add(egui::Label::new(RichText::new(shown).font(font).color(color)).wrap());
    if n > FOLD_LINES && more_link(ui, &if all { "Show less".to_string() } else { format!("Show all {n} lines") }) {
        ui.data_mut(|d| d.insert_temp(id, !all));
    }
}

/// A quiet text link ("Show all 40 lines"); true when clicked.
fn more_link(ui: &mut egui::Ui, text: &str) -> bool {
    let font = style::ui_font(style::TS_SMALL);
    let g = ui.painter().layout_no_wrap(text.to_string(), font, style::TEXT_TERTIARY);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(4.0, 4.0), egui::Sense::click());
    let t = style::hover_t(ui, &resp);
    ui.painter().galley_with_override_text_color(rect.min + vec2(2.0, 2.0), g, style::mix(style::TEXT_TERTIARY, style::ACCENT_FG, t));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The expanded body under a row, indented to the text column.
fn row_body(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.add_space(24.0);
        code_frame(ui, add);
    });
    ui.add_space(style::SP_4);
}

fn tool_icon(kind: &str) -> Icon {
    match kind {
        "execute" => Icon::Terminal,
        "read" => Icon::File,
        "edit" | "delete" | "move" => Icon::Edit,
        "search" => Icon::Search,
        "fetch" => Icon::Download,
        "think" => Icon::Sparkle,
        _ => Icon::Tool,
    }
}

/// Output of a command the agent ran, read live from its job.
fn job_output(ui: &mut egui::Ui, acp: Option<&crate::acp::AcpClient>, terminal: &str, salt: impl std::hash::Hash + std::fmt::Debug) {
    let Some(job) = acp.and_then(|a| a.job(terminal).or_else(|| a.job(&format!("released-{terminal}")))) else { return };
    let exit = job.exit.lock().unwrap().clone();
    ui.spacing_mut().item_spacing.y = style::SP_4;
    full_command(ui, &job.command);
    // Read in place: copying the whole output every frame cost as much as it is long.
    capped_output(ui, salt, &job.output.lock().unwrap(), style::TEXT_SECONDARY);
    match exit {
        Some((Some(0), _)) => {
            ui.label(RichText::new("exit 0").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
        }
        Some((c, sig)) => {
            ui.label(RichText::new(format!("exit {}", c.map(|c| c.to_string()).or(sig).unwrap_or_else(|| "?".into()))).size(style::TS_MICRO).color(style::DANGER_FG));
        }
        None => {
            ui.label(RichText::new("running…").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
        }
    }
}

/// One step of the built-in agent: a timeline row (click to see the output), an
/// approval card when it waits for the person, or the agent's question.
fn step_item(ui: &mut egui::Ui, note: &str, st: &crate::app::Step, cx: &ItemCx, acts: &mut Vec<Act>) {
    use crate::app::StepState as S;
    let i = cx.i;
    let subject = st.subject();
    if !note.trim().is_empty() && st.state != S::Asked && !cx.hide_note {
        step_note(ui, note);
    }
    let file_tool = crate::agent_files::is_file_tool(&st.call.name);
    match st.state {
        S::Approval if file_tool => {
            file_approval_card(ui, st, cx, acts);
            ui.add_space(style::SP_8);
        }
        S::Approval => {
            let typing = st.call.name == "send_input";
            let there = st.cross.as_ref().map(|p| p.thread.as_str()).filter(|t| !t.is_empty());
            let risk = if matches!(st.call.name.as_str(), "run_command" | "run_in_thread" | "run_in_threads") { danger::assess(&subject) } else { None };
            let (title, run_label) = match (st.call.name.as_str(), there) {
                ("run_in_thread", Some(t)) => (format!("Run this in “{t}”?"), "Run"),
                ("run_in_thread", None) => ("Run this in the other thread?".to_string(), "Run"),
                ("send_to_thread", Some(t)) => (format!("Type this into “{t}”?"), "Send"),
                ("send_to_thread", None) => ("Type this into the other thread?".to_string(), "Send"),
                ("message_thread", Some(t)) => (format!("Send this to the agent in “{t}”?"), "Send"),
                ("message_thread", None) => ("Send this to the other thread's agent?".to_string(), "Send"),
                ("open_thread", _) => ("Open this thread?".to_string(), "Open"),
                // ("3 threads", "all threads", or the one thread's name.)
                ("run_in_threads", Some(t)) => (format!("Run this in {t}?"), "Run"),
                ("run_in_threads", None) => ("Run this in several threads?".to_string(), "Run"),
                ("copy_between_threads", _) => ("Copy this file?".to_string(), "Copy"),
                ("stop_thread", Some(t)) => (format!("Stop the agent in “{t}”?"), "Stop it"),
                ("stop_thread", None) => ("Stop the other thread's agent?".to_string(), "Stop it"),
                ("web_search", _) => ("Search the web?".to_string(), "Search"),
                _ if typing => ("Type this into the running program?".to_string(), "Send"),
                _ => ("Run this command?".to_string(), "Run"),
            };
            let stop = approval_card(ui, &title, "", &subject, risk.as_ref(), |ui, risk| {
                let mut run = confirm_run(ui, ("step_run", i), run_label, risk);
                if cx.awaiting && cx.enter_approve && !risk.is_some_and(|d| d.severity.needs_confirm()) {
                    run = true;
                }
                if run {
                    acts.push(Act::StepRun(i));
                }
                if btn(Kind::Ghost, "Skip").small().tip("Don't run it; the agent tries another way").ui(ui).clicked() {
                    acts.push(Act::StepSkip(i));
                }
                if cx.awaiting && !risk.is_some_and(|d| d.severity.needs_confirm()) {
                    enter_hint(ui, "to run");
                }
            });
            if stop {
                acts.push(Act::StopAgent);
            }
            ui.add_space(style::SP_8);
        }
        S::Asked => {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    style::icon(ui, Icon::Chat, 14.0, style::TEXT_TERTIARY);
                    ui.label(RichText::new("Needs your answer").sb().size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                });
                ui.add_space(style::SP_4);
                if !note.trim().is_empty() {
                    ui.add(egui::Label::new(RichText::new(note.trim()).color(style::TEXT_SECONDARY)).wrap());
                }
                ui.add(egui::Label::new(RichText::new(&subject).color(style::TEXT_PRIMARY)).wrap());
            });
            ui.add_space(style::SP_8);
        }
        _ => {
            let status = match st.state {
                S::Done => RowStatus::Done,
                S::Failed => RowStatus::Failed,
                S::Working => RowStatus::Working,
                S::StillRunning => RowStatus::StillRunning,
                S::Skipped => RowStatus::Skipped,
                _ => RowStatus::Pending,
            };
            let (verb, mono) = match st.call.name.as_str() {
                "run_command" => ("", true),
                "wait" => (if st.state == S::Working { "Watching" } else { "Waited" }, false),
                "send_input" if !st.call.str("key").is_empty() => ("Pressed", false),
                "send_input" => ("Typed", true),
                "read_file" => (if st.state == S::Working { "Reading" } else { "Read" }, true),
                "edit_file" => (if st.state == S::Working { "Editing" } else { "Edited" }, true),
                "write_file" => (if st.state == S::Working { "Writing" } else { "Wrote" }, true),
                "web_search" => (if st.state == S::Working { "Searching" } else { "Searched" }, false),
                "ask_secret" => (if st.state == S::Working { "Asking for" } else { "Asked for" }, false),
                "request_credentials" => (if st.state == S::Working { "Collecting" } else { "Collected" }, false),
                "send_secret" => ("Typed", false),
                t if crate::crosstalk::is_tool(t) => {
                    let b = crate::crosstalk::brief(t, &st.call.args, st.state != S::Working);
                    (b.verb, b.mono)
                }
                _ => ("", false),
            };
            let cred_tool = matches!(st.call.name.as_str(), "ask_secret" | "request_credentials" | "send_secret");
            let changes = crate::agent_files::changes_files(&st.call.name);
            let (meta, tone) = match (st.state, st.exit) {
                (S::Working, _) if cred_tool => ("waiting for you".to_string(), Tone::Neutral),
                (S::Working, _) => (String::new(), Tone::Neutral),
                _ if cred_tool => cred_meta(st.result.as_deref()),
                (S::Skipped, _) => ("skipped".to_string(), Tone::Neutral),
                (S::Failed, _) if file_tool || st.call.name == "web_search" => (format!("failed · {}", crate::app::secs_label(st.secs)), Tone::Danger),
                (S::Done, _) if changes && !st.output.is_empty() => {
                    let (add, del) = crate::agent_files::diff_stat(&st.output);
                    (format!("+{add} −{del} · {}", crate::app::secs_label(st.secs)), Tone::Neutral)
                }
                (S::StillRunning, _) => (format!("still running · {}", crate::app::secs_label(st.secs)), Tone::Warning),
                (_, Some(c)) if c != 0 => (format!("exit {c} · {}", crate::app::secs_label(st.secs)), Tone::Danger),
                _ if st.call.name == "wait" => (String::new(), Tone::Neutral),
                _ => (crate::app::secs_label(st.secs), Tone::Neutral),
            };
            let text = if st.call.name == "wait" && st.state != S::Working { crate::app::secs_label(st.secs) } else { subject.clone() };
            // Warp-style: one line per step. A command chain shows its first command and
            // "+N more" (or the model's short description); the rest is in the expanded row.
            let is_cmd = matches!(st.call.name.as_str(), "run_command" | "run_in_thread" | "run_in_threads");
            let desc = if st.call.name == "run_command" { st.call.str("description").trim().to_string() } else { String::new() };
            let (text, more, prefix, mono) = if cred_tool {
                (text, 0, Some(Icon::Key), false)
            } else if st.call.name == "web_search" {
                (text, 0, Some(Icon::Search), false)
            } else if !desc.is_empty() {
                (desc, 0, Some(Icon::Terminal), false)
            } else if is_cmd {
                let (first, more) = command_summary(&text);
                (first, more, None, mono)
            } else {
                (text, 0, None, mono)
            };
            let summarised = is_cmd && (more > 0 || prefix.is_some() || subject.contains('\n'));
            let working = matches!(st.state, S::Working | S::StillRunning);
            let has_output = !st.output.trim().is_empty();
            let row = StepRow {
                status,
                verb,
                prefix,
                text,
                suffix: more_suffix(more),
                mono,
                meta,
                meta_tone: tone,
                expandable: has_output || summarised || (is_cmd && working),
                link_up: cx.link_up,
                link_down: cx.link_down,
                reveal: (st.call.name == "run_command").then_some(i),
                tag: st.cross.as_ref().and_then(thread_tag),
            };
            if step_line(ui, ("step_open", i), &row, &subject, acts) {
                row_body(ui, |ui| {
                    if summarised || (is_cmd && !has_output) {
                        full_command(ui, &subject);
                    }
                    if changes && st.state == S::Done {
                        diff_view(ui, &st.output);
                    } else if has_output {
                        capped_output(ui, ("step_out", i), &st.output, style::TEXT_SECONDARY);
                    } else if working {
                        ui.label(RichText::new("Waiting for output…").size(style::TS_SMALL).color(style::TEXT_DISABLED));
                    }
                });
            }
        }
    }
}

/// What another thread's agent did in this one, as a row (its card names the agent).
fn remote_item(ui: &mut egui::Ui, r: &crate::crosstalk::Remote, cx: &ItemCx, acts: &mut Vec<Act>) {
    use crate::crosstalk::{RState, What};
    let status = match r.state {
        RState::Working => RowStatus::Working,
        RState::Done => RowStatus::Done,
        RState::Failed => RowStatus::Failed,
        RState::StillRunning => RowStatus::StillRunning,
        RState::Stopped => RowStatus::Skipped,
    };
    let (verb, text, more, mono) = match r.what {
        What::Run => {
            let (first, more) = command_summary(&r.text);
            ("", first, more, true)
        }
        What::Input => ("Sent", r.text.clone(), 0, true),
        What::Read => ("Read", "this thread".to_string(), 0, false),
        What::Copy => (if r.state == RState::Working { "Copying" } else { "Copied" }, r.text.clone(), 0, false),
    };
    let (meta, tone) = match (r.state, r.exit) {
        _ if r.what == What::Read => (String::new(), Tone::Neutral),
        (RState::Working, _) => (String::new(), Tone::Neutral),
        (RState::Stopped, _) => ("stopped".to_string(), Tone::Neutral),
        (RState::Failed, None) => ("failed".to_string(), Tone::Danger),
        (RState::StillRunning, _) => (format!("still running · {}", crate::app::secs_label(r.secs)), Tone::Warning),
        (_, Some(c)) if c != 0 => (format!("exit {c} · {}", crate::app::secs_label(r.secs)), Tone::Danger),
        _ if r.what == What::Input => (String::new(), Tone::Neutral),
        _ => (crate::app::secs_label(r.secs), Tone::Neutral),
    };
    let summarised = r.what == What::Run && (more > 0 || r.text.contains('\n'));
    let working = r.state == RState::Working;
    let has_output = !r.output.trim().is_empty();
    let row = StepRow { status, verb, prefix: None, text, suffix: more_suffix(more), mono, meta, meta_tone: tone, expandable: has_output || summarised || (r.what == What::Run && working), link_up: cx.link_up, link_down: cx.link_down, reveal: None, tag: None };
    if step_line(ui, ("remote", cx.i), &row, &r.text, acts) {
        row_body(ui, |ui| {
            if summarised || (r.what == What::Run && !has_output) {
                full_command(ui, &r.text);
            }
            if has_output {
                capped_output(ui, ("remote_out", cx.i), &r.output, style::TEXT_SECONDARY);
            } else if working {
                ui.label(RichText::new("Waiting for output…").size(style::TS_SMALL).color(style::TEXT_DISABLED));
            }
        });
    }
}

/// A credential tool's row meta: entered / declined / sent… (from its JSON status).
fn cred_meta(result: Option<&str>) -> (String, Tone) {
    let status = result.and_then(|r| r.lines().next()).and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()).and_then(|v| v["status"].as_str().map(str::to_string)).unwrap_or_default();
    match status.as_str() {
        "entered" => ("entered".into(), Tone::Neutral),
        "collected" => ("ready".into(), Tone::Neutral),
        "sent" => ("typed".into(), Tone::Neutral),
        "declined" => ("declined".into(), Tone::Warning),
        "typed_in_terminal" => ("typed in the terminal".into(), Tone::Neutral),
        "no_running_command" => ("nothing running".into(), Tone::Danger),
        _ if !status.is_empty() => ("failed".into(), Tone::Danger),
        _ => (String::new(), Tone::Neutral),
    }
}

/// The approval card for a file step: the path, and for edits and writes the
/// diff of what will change (worked out against the current file in the background).
fn file_approval_card(ui: &mut egui::Ui, st: &crate::app::Step, cx: &ItemCx, acts: &mut Vec<Act>) {
    let i = cx.i;
    let name = st.call.name.as_str();
    let path = st.call.str("path");
    let preview = crate::agent_files::changes_files(name)
        .then(|| crate::agent_files::preview_for(&st.call.id, &path).or_else(|| crate::agent_files::preview(&st.call.id)))
        .flatten();
    let new_file = preview.as_ref().and_then(|p| p.note.as_deref()).is_some_and(|n| n.starts_with("New file"));
    let (title, run_label, what) = match name {
        "read_file" => ("Read this file?", "Read", "to read"),
        "edit_file" => ("Apply this edit?", "Apply", "to apply"),
        _ if new_file => ("Create this file?", "Create", "to create"),
        _ => ("Overwrite this file?", "Write", "to write"),
    };
    let mut stop = false;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_height(style::H_COMPACT);
            ui.spacing_mut().item_spacing.x = style::SP_8;
            style::icon(ui, Icon::Shield, 14.0, style::TEXT_TERTIARY);
            ui.label(RichText::new(title).sb().size(style::TS_BODY).color(style::TEXT_PRIMARY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Stop agent") {
                    stop = true;
                }
            });
        });
        ui.add_space(style::SP_8);
        code_frame(ui, |ui| {
            let mut path = st.call.str("path");
            if name == "read_file" {
                if let Some(o) = st.call.num("offset") {
                    path.push_str(&format!("  (from line {o})"));
                }
            }
            ui.add(egui::Label::new(RichText::new(path).font(style::mono(style::TS_SMALL)).color(style::TEXT_PRIMARY)).wrap());
        });
        if crate::agent_files::changes_files(name) {
            let (diff, note, tone) = match &preview {
                Some(p) => {
                    let warn = p.note.as_deref().is_some_and(|n| !n.starts_with("New file") && !n.starts_with("Same as"));
                    (p.diff.clone(), p.note.clone(), if warn { style::WARNING } else { style::TEXT_TERTIARY })
                }
                None => (crate::agent_files::fragment_diff(&st.call), Some("Reading the current file…".to_string()), style::TEXT_TERTIARY),
            };
            if let Some(n) = note {
                ui.add_space(style::SP_4);
                ui.add(egui::Label::new(RichText::new(n).size(style::TS_SMALL).color(tone)).wrap());
            }
            if !diff.is_empty() {
                ui.add_space(style::SP_4);
                code_frame(ui, |ui| diff_view(ui, &diff));
            }
        }
        ui.add_space(style::SP_12);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            let mut run = confirm_run(ui, ("step_run", i), run_label, None);
            if cx.awaiting && cx.enter_approve {
                run = true;
            }
            if run {
                acts.push(Act::StepRun(i));
            }
            if btn(Kind::Ghost, "Skip").small().tip("Don't do it; the agent tries another way").ui(ui).clicked() {
                acts.push(Act::StepSkip(i));
            }
            if cx.awaiting {
                enter_hint(ui, what);
            }
        });
    });
    if stop {
        acts.push(Act::StopAgent);
    }
}

/// A unified diff with removed lines in red and added lines in green, scrolled
/// when long.
fn diff_view(ui: &mut egui::Ui, diff: &str) {
    let font = style::mono(style::TS_MICRO);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    // Long diffs fold to their first lines (no scroll box inside the terminal's timeline).
    let n = diff.lines().count();
    let id = ui.make_persistent_id(("diff_all", diff.len(), diff.lines().next().unwrap_or("")));
    let all = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let shown = if all { n } else { n.min(DIFF_LINES) };
    for line in diff.lines().take(shown) {
        let (color, background) = if line.starts_with("@@") {
            (style::TEXT_TERTIARY, Color32::TRANSPARENT)
        } else if line.starts_with('+') {
            (style::SUCCESS, style::success_soft())
        } else if line.starts_with('-') {
            (style::DANGER_FG, style::danger_soft_bg())
        } else {
            (style::TEXT_SECONDARY, Color32::TRANSPARENT)
        };
        job.append(&format!("{line}\n"), 0.0, egui::TextFormat { font_id: font.clone(), color, background, ..Default::default() });
    }
    ui.add(egui::Label::new(job).wrap());
    if n > DIFF_LINES && more_link(ui, &if all { "Show less".to_string() } else { format!("Show all {n} lines") }) {
        ui.data_mut(|d| d.insert_temp(id, !all));
    }
}

/// "↵ to run" hint after approval buttons.
fn enter_hint(ui: &mut egui::Ui, what: &str) {
    ui.add_space(style::SP_4);
    style::kbd(ui, "Enter");
    ui.label(RichText::new(what).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
}

/// A neutral card with a 1 px border for approvals and questions.
fn card_frame() -> egui::Frame {
    egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_default()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 12 })
}

/// The approval card (AG-3, AG-4, DG-2): a neutral bordered card with the title,
/// the command as a plain code block, one risk line when it is risky, and the
/// buttons.
fn approval_card(ui: &mut egui::Ui, title: &str, subtitle: &str, command: &str, risk: Option<&DangerInfo>, buttons: impl FnOnce(&mut egui::Ui, Option<&DangerInfo>)) -> bool {
    let mut stop = false;
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_height(style::H_COMPACT);
            ui.spacing_mut().item_spacing.x = style::SP_8;
            style::icon(ui, Icon::Shield, 14.0, style::TEXT_TERTIARY);
            ui.label(RichText::new(title).sb().size(style::TS_BODY).color(style::TEXT_PRIMARY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Stop agent") {
                    stop = true;
                }
            });
        });
        if !subtitle.is_empty() {
            ui.add(egui::Label::new(RichText::new(subtitle).size(style::TS_SMALL).color(style::TEXT_SECONDARY)).wrap());
        }
        ui.add_space(style::SP_8);
        code_frame(ui, |ui| {
            let job = shell_job(command, style::TS_SMALL, ui.available_width());
            ui.add(egui::Label::new(job).wrap());
        });
        if let Some(d) = risk {
            ui.add_space(style::SP_4);
            risk_line(ui, d);
        }
        ui.add_space(style::SP_12);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            buttons(ui, risk);
        });
    });
    stop
}

/// A small text link (tertiary, brightens on hover).
fn link(ui: &mut egui::Ui, text: &str) -> bool {
    let font = style::ui_font(style::TS_SMALL);
    let g = ui.painter().layout_no_wrap(text.to_string(), font, style::TEXT_TERTIARY);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(4.0, 4.0), egui::Sense::click());
    let t = style::hover_t(ui, &resp);
    let col = style::mix(style::TEXT_TERTIARY, style::DANGER_FG, t);
    ui.painter().galley_with_override_text_color(rect.min + vec2(2.0, 2.0), g, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Both the visible approval card and its offscreen shortcut must distinguish
/// shell commands from file paths, search queries and URLs.
pub(crate) fn permission_risk(command: &str, file: Option<&crate::ai::ToolCall>, web: bool) -> Option<DangerInfo> {
    if command.is_empty() || file.is_some() || web { None } else { danger::assess(command) }
}

/// A coding agent's permission question (ACP).
#[allow(clippy::too_many_arguments)]
fn permission_card(ui: &mut egui::Ui, cx: &ItemCx, title: &str, command: &str, options: &[crate::acp::PermOption], answered: Option<&str>, file: Option<&crate::ai::ToolCall>, web: bool, acts: &mut Vec<Act>) {
    let i = cx.i;
    let risk = permission_risk(command, file, web);
    if let Some(a) = answered {
        // AG-9: answered → one line.
        let al = a.to_lowercase();
        let ok = al.starts_with("allow") || al.starts_with("yes") || al.starts_with("always");
        let what = if command.is_empty() { title.to_string() } else { command.to_string() };
        let row = StepRow {
            status: if ok { RowStatus::Done } else { RowStatus::Skipped },
            verb: if ok { "Allowed" } else { "Denied" },
            prefix: None,
            text: what.clone(),
            suffix: String::new(),
            mono: !command.is_empty(),
            meta: if ok { String::new() } else { a.to_string() },
            meta_tone: Tone::Neutral,
            expandable: false,
            link_up: false,
            link_down: false,
            reveal: None,
            tag: None,
        };
        step_line(ui, ("perm", i), &row, &what, acts);
        ui.add_space(style::SP_4);
        return;
    }
    let header = format!("{} asks to continue", cx.name);
    let body = if command.is_empty() { title.to_string() } else { command.to_string() };
    let mut stop = false;
    if let Some(call) = file {
        // A file on the server: the path and, for edits and writes, the diff of what
        // will change (worked out against the current file in the background).
        let changes = crate::agent_files::changes_files(&call.name);
        let path = call.str("path");
        let preview = changes
            .then(|| crate::agent_files::preview_for(&call.id, &path).or_else(|| crate::agent_files::preview(&call.id)))
            .flatten();
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_height(style::H_COMPACT);
                ui.spacing_mut().item_spacing.x = style::SP_8;
                style::icon(ui, Icon::Shield, 14.0, style::TEXT_TERTIARY);
                ui.label(RichText::new(&header).sb().size(style::TS_BODY).color(style::TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if link(ui, "Stop agent") {
                        stop = true;
                    }
                });
            });
            let what = match call.name.as_str() {
                "read_file" => "Read this file on the server",
                "edit_file" => "Edit this file on the server",
                _ => "Write this file on the server",
            };
            ui.add(egui::Label::new(RichText::new(what).size(style::TS_SMALL).color(style::TEXT_SECONDARY)).wrap());
            ui.add_space(style::SP_8);
            code_frame(ui, |ui| {
                let mut path = call.str("path");
                if let Some(o) = call.num("offset").filter(|_| call.name == "read_file") {
                    path.push_str(&format!("  (from line {o})"));
                }
                ui.add(egui::Label::new(RichText::new(path).font(style::mono(style::TS_SMALL)).color(style::TEXT_PRIMARY)).wrap());
            });
            if changes {
                let (diff, note, tone) = match &preview {
                    Some(p) => {
                        let warn = p.note.as_deref().is_some_and(|n| !n.starts_with("New file") && !n.starts_with("Same as"));
                        (p.diff.clone(), p.note.clone(), if warn { style::WARNING } else { style::TEXT_TERTIARY })
                    }
                    None => (crate::agent_files::fragment_diff(call), Some("Reading the current file…".to_string()), style::TEXT_TERTIARY),
                };
                if let Some(n) = note {
                    ui.add_space(style::SP_4);
                    ui.add(egui::Label::new(RichText::new(n).size(style::TS_SMALL).color(tone)).wrap());
                }
                if !diff.is_empty() {
                    ui.add_space(style::SP_4);
                    code_frame(ui, |ui| diff_view(ui, &diff));
                }
            }
            ui.add_space(style::SP_12);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_8;
                permission_buttons(ui, cx, options, None, acts);
            });
        });
    } else if command.is_empty() {
        // Not a command: title only, no code box.
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_height(style::H_COMPACT);
                ui.spacing_mut().item_spacing.x = style::SP_8;
                style::icon(ui, Icon::Shield, 14.0, style::TEXT_TERTIARY);
                ui.label(RichText::new(&header).sb().size(style::TS_BODY).color(style::TEXT_PRIMARY));
            });
            ui.add(egui::Label::new(RichText::new(&body).size(style::TS_SMALL).color(style::TEXT_SECONDARY)).wrap());
            ui.add_space(style::SP_8);
            ui.horizontal_wrapped(|ui| permission_buttons(ui, cx, options, None, acts));
        });
    } else {
        let sub = if title != command { title } else { "" };
        stop = approval_card(ui, &header, sub, command, risk.as_ref(), |ui, risk| {
            permission_buttons(ui, cx, options, risk, acts);
        });
    }
    if stop {
        acts.push(Act::StopAgent);
    }
    ui.add_space(style::SP_8);
}

/// Allow (primary, confirm when destructive) · Always allow (secondary) · Deny (ghost).
fn permission_buttons(ui: &mut egui::Ui, cx: &ItemCx, options: &[crate::acp::PermOption], risk: Option<&DangerInfo>, acts: &mut Vec<Act>) {
    let i = cx.i;
    let destructive = risk.is_some_and(|d| d.severity.needs_confirm());
    let mut order: Vec<&crate::acp::PermOption> = options.iter().collect();
    let rank = |k: &str| match k {
        "allow_once" => 0,
        "allow_always" => 1,
        _ => 2,
    };
    order.sort_by_key(|o| rank(&o.kind));
    for (n, o) in order.iter().enumerate() {
        let clicked = match o.kind.as_str() {
            "allow_once" => {
                let mut c = confirm_run(ui, ("perm_allow", i, n), &o.name, risk);
                if cx.awaiting && cx.enter_approve && !destructive {
                    c = true;
                }
                c
            }
            "allow_always" => btn(Kind::Secondary, &o.name).small().enabled(!destructive).tip(if destructive { "Not offered for destructive commands: allow it once instead" } else { "Allow this kind of action from now on" }).ui(ui).clicked(),
            _ => btn(Kind::Ghost, &o.name).small().ui(ui).clicked(),
        };
        if clicked {
            acts.push(Act::Permission(i, Some(o.id.clone())));
        }
    }
    if cx.awaiting && !destructive && options.iter().any(|o| o.kind == "allow_once") {
        enter_hint(ui, "to allow");
    }
}

/// A plan as a checklist with progress (AG-6).
fn plan_card(ui: &mut egui::Ui, entries: &[(String, String)], now: f64) {
    let done = entries.iter().filter(|e| e.1 == "completed").count();
    egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_subtle()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            style::icon(ui, Icon::List, 14.0, style::TEXT_SECONDARY);
            ui.label(RichText::new("Plan").sb().size(style::TS_BODY).color(style::TEXT_PRIMARY));
            ui.label(RichText::new(format!("{done} of {}", entries.len())).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        });
        ui.add_space(style::SP_8);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, CornerRadius::same(1), style::border_default());
        if !entries.is_empty() {
            let w = bar.width() * done as f32 / entries.len() as f32;
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(w, 2.0)), CornerRadius::same(1), style::SUCCESS);
        }
        ui.add_space(style::SP_8);
        ui.spacing_mut().item_spacing.y = style::SP_4;
        for (text, status) in entries {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_8;
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), egui::Sense::hover());
                let b = Rect::from_center_size(pos2(r.center().x, r.top() + 9.0), vec2(13.0, 13.0));
                let p = ui.painter();
                match status.as_str() {
                    "completed" => {
                        p.rect_filled(b, CornerRadius::same(3), style::SUCCESS_FILL);
                        style::paint_icon(p, b.shrink(2.0), Icon::Check, style::TEXT_ON_FILL);
                    }
                    "in_progress" => {
                        let animate = ui.data(|d| d.get_temp::<bool>(animate_id())).unwrap_or(true);
                        spinner(p, b.center(), 5.5, style::AI_FG, if animate { now } else { 0.0 });
                        if animate {
                            ui.ctx().request_repaint_after(SPIN_FRAME);
                        }
                    }
                    _ => {
                        p.rect_stroke(b, CornerRadius::same(3), Stroke::new(1.0, style::border_strong()), egui::StrokeKind::Inside);
                    }
                }
                let rt = match status.as_str() {
                    "completed" => RichText::new(text).strikethrough().color(style::TEXT_TERTIARY),
                    "in_progress" => RichText::new(text).color(style::TEXT_PRIMARY),
                    _ => RichText::new(text).color(style::TEXT_SECONDARY),
                };
                ui.add(egui::Label::new(rt.size(style::TS_SMALL + 0.5)).wrap());
            });
        }
    });
}

// ---------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------

/// An arc from `start` radians spanning `sweep`.
fn arc(p: &egui::Painter, c: egui::Pos2, r: f32, start: f32, sweep: f32, stroke: Stroke) {
    if sweep <= 0.0 {
        return;
    }
    let n = ((sweep / std::f32::consts::TAU) * 32.0).ceil().max(2.0) as usize;
    let pts: Vec<egui::Pos2> = (0..=n).map(|k| {
        let a = start + sweep * k as f32 / n as f32;
        c + vec2(a.cos(), a.sin()) * r
    }).collect();
    p.add(egui::Shape::line(pts, stroke));
}

/// A rotating arc spinner.
pub(crate) fn spinner(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32, now: f64) {
    p.circle_stroke(c, r, Stroke::new(1.5, col.gamma_multiply(0.25)));
    arc(p, c, r, (now * 5.0) as f32, 1.6, Stroke::new(1.6, col));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_queries_do_not_require_destructive_command_confirmation() {
        let text = "rm -rf /";
        assert!(permission_risk(text, None, true).is_none());
        assert!(permission_risk(text, None, false).is_some_and(|d| d.severity.needs_confirm()));
    }

    #[test]
    fn addresses_in_prose_are_key_facts() {
        let facts = |t: &str| key_facts(t).into_iter().map(|(a, b)| t[a..b].to_string()).collect::<Vec<_>>();
        assert_eq!(facts("Outbound traffic leaves as 103.96.7.90; the VM has 172.16.4.6/24."), vec!["103.96.7.90", "172.16.4.6/24"]);
        assert_eq!(facts("listens on 0.0.0.0:8443 and fe80::5054:ff:fe12:3456/64, ::1 too"), vec!["0.0.0.0:8443", "fe80::5054:ff:fe12:3456/64"]);
        // Not addresses: versions, times, too-big numbers.
        assert!(facts("nginx 1.24.0 at 09:13:49 on 999.1.1.1 and v1.2.3.4x").is_empty());
    }

    #[test]
    fn fence_langs_match_segments() {
        let t = "Try:\n```bash\nls -la\n```\nthen\n```\n```\n```python\nprint(1)\n```";
        assert_eq!(fence_langs(t), vec!["bash".to_string(), "python".to_string()]);
        let codes = ai::segments(t).into_iter().filter(|s| matches!(s, Segment::Code { .. })).count();
        assert_eq!(codes, 2);
    }

    /// Lays `add` out headless in a 700-point-wide column; returns the height it took.
    fn laid_out_height(add: impl Fn(&mut egui::Ui)) -> f32 {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        let mut h = 0.0;
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 4000.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    h = ui.vertical(|ui| add(ui)).response.rect.height();
                });
            });
            out.textures_delta.clear();
        }
        h
    }

    #[test]
    fn an_expanded_rows_command_and_output_stack_instead_of_squeezing() {
        // The agent's command chain row opened: the whole (wrapped) command, then the
        // output under it, at the column's width (not one character per line).
        let cmd = "sudo DEBIAN_FRONTEND=noninteractive apt-get update && sudo DEBIAN_FRONTEND=noninteractive apt-get -y -o Dpkg::Options::=--force-confold full-upgrade && sudo apt-get -y autoremove && df -hT";
        let out = "Filesystem     Type   Size  Used Avail Use% Mounted on\n/dev/sda1      ext4    39G   34G  5.0G  87% /\ngitlab:/srv    nfs4   886G     0  886G   0% /mnt/gitlab-backups\n";
        let h = laid_out_height(|ui| {
            row_body(ui, |ui| {
                full_command(ui, cmd);
                capped_output(ui, "out", out, style::TEXT_SECONDARY);
            })
        });
        assert!(h < 200.0, "the body is {h} points tall");
        // The same for a coding agent's job output (command, output, exit line).
        let h = laid_out_height(|ui| row_body(ui, |ui| {
            full_command(ui, cmd);
            capped_output(ui, "out", out, style::TEXT_SECONDARY);
            ui.label("exit 0");
        }));
        assert!(h < 220.0, "the body is {h} points tall");
    }

    #[test]
    fn a_long_pasted_prompt_folds() {
        let short = "Why is the disk full?";
        assert_eq!(prompt_peek(short), None);
        let paste: String = (1..=80).map(|i| format!("    at frame{i} (/opt/xo/x.mjs:{i}:7)\n")).collect();
        let peek = prompt_peek(&paste).expect("folds");
        assert_eq!(peek.lines().count(), PROMPT_PEEK_LINES);
        assert!(peek.ends_with('…'));
        // One endless line folds too.
        assert!(prompt_peek(&"x".repeat(10_000)).is_some_and(|p| p.chars().count() <= PROMPT_PEEK_CHARS + 1));
        // Folded, the card is far shorter than the paste.
        let id = egui::Id::unique("p");
        let folded = laid_out_height(|ui| prompt_body(ui, &paste, id));
        let one = laid_out_height(|ui| prompt_body(ui, short, id));
        assert!(folded < one * (PROMPT_PEEK_LINES as f32 + 4.0), "{folded} vs one line {one}");
    }

    #[test]
    fn shell_spans_cover_everything() {
        let c = "sudo rm -rf /tmp/x && echo \"done\" | tee log # note";
        let spans = shell_spans(c);
        let mut pos = 0;
        for (r, _) in &spans {
            assert_eq!(r.start, pos);
            pos = r.end;
        }
        assert_eq!(pos, c.len());
    }

    #[test]
    fn md_inline_extracts_clickable_web_links() {
        let (job, links) = md_inline(
            "See [nginx docs](https://nginx.org/en/docs/) and http://example.com/a, then [bad](javascript:alert(1)).",
            style::TS_BODY,
            false,
            600.0,
            style::TEXT_PRIMARY,
        );
        assert_eq!(links.len(), 2, "{links:?}");
        let chars: Vec<char> = job.text.chars().collect();
        let text_of = |r: &Range<usize>| chars[r.clone()].iter().collect::<String>();
        assert_eq!(text_of(&links[0].0), "nginx docs");
        assert_eq!(links[0].1, "https://nginx.org/en/docs/");
        assert_eq!(text_of(&links[1].0), "http://example.com/a");
        assert_eq!(links[1].1, "http://example.com/a");
        // Headless layout with clickable links succeeds without panicking.
        let h = laid_out_height(|ui| {
            md_inline_label(ui, "Docs: [Rust](https://www.rust-lang.org) and https://docs.rs.", style::TS_BODY, false, 600.0, style::TEXT_PRIMARY);
        });
        assert!(h > 0.0);
    }
}

// =====================================================================
// Demo states for screenshots (`--demo ai-empty | ai-chat | ai-slash | ai-danger |
// ai-agent | ai-working | ai-approval | ai-needs-you | ai-snippets | ai-themes |
// ai-cross | ai-cross-out`)
// =====================================================================

/// Feeds a demo terminal: commands become blocks (the AI's fold to one line).
pub(crate) struct DemoTerm<'a> {
    pub t: &'a mut crate::term::Terminal,
    pub clock: f64,
}

impl DemoTerm<'_> {
    const PROMPT: &'static str = "\x1b]7;file://web-01/home/deploy\x07\x1b]133;A\x07\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ \x1b]133;B\x07";

    /// A finished command; returns its block.
    pub fn run(&mut self, cmd: &str, out: &str, code: i32, secs: f64, ai: bool) -> u64 {
        let id = self.start(cmd, out, ai);
        self.clock += secs;
        self.t.feed(format!("\x1b]133;D;{code}\x07").as_bytes(), self.clock);
        self.clock += 0.5;
        id
    }

    /// A command that is still running (its output so far); returns its block.
    pub fn start(&mut self, cmd: &str, out: &str, ai: bool) -> u64 {
        self.t.next_is_ai = ai;
        self.t.feed(Self::PROMPT.as_bytes(), self.clock);
        self.clock += 0.3;
        self.t.feed(format!("{cmd}\r\n\x1b]133;C\x07").as_bytes(), self.clock);
        self.t.feed(out.replace('\n', "\r\n").as_bytes(), self.clock);
        self.t.blocks.last().map(|b| b.id).unwrap_or(0)
    }

    /// The shell back at its prompt.
    pub fn prompt(&mut self) {
        self.t.feed(Self::PROMPT.as_bytes(), self.clock);
    }
}

pub fn demo(app: &mut App, ctx: &egui::Context, which: &str) {
    use crate::app::{AgentRun, Capture, ChatItem, Running, Step, StepState};
    use crate::term::Anchor;
    app.open_demo_session(ctx);
    app.vault.settings.ai.agent_engine = "builtin".into();
    app.vault.settings.ai.openai_model = "claude-opus-5-5".into();
    app.vault.settings.ai.autonomy = "ask".into();
    let now = ctx.input(|i| i.time);
    let Some(s) = app.sessions.last_mut() else { return };
    s.error_hint = None;
    s.suggestion = None;
    s.chat.clear();
    s.acp = None;
    s.acp_name.clear();
    // A fresh terminal: the person's own commands, then whatever the demo adds.
    let history = std::mem::take(&mut s.term.view.history);
    s.term = crate::term::Terminal::new(120, 32, 1000);
    s.term.view.history = history;
    let mut d = DemoTerm { t: &mut s.term, clock: 1.0 };
    d.t.feed(b"Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)\r\n\r\n  System load:  0.42               Processes:             141\r\n  Usage of /:   87.3% of 38.58GB   Users logged in:       1\r\n  Memory usage: 61%                IPv4 address for eth0: 10.0.1.11\r\n\r\n", 0.0);
    let df = d.run("df -h /", "Filesystem      Size  Used Avail Use% Mounted on\n/dev/sda1        39G   34G  5.0G  87% /\n", 0, 0.04, false);
    // The bar in AI mode with the keyboard in it.
    crate::ai_bar::open_conversation(s);
    let at = |item: ChatItem, b: u64| ChatItem { anchor: Some(Anchor::Block(b)), ..item };
    let step = |id: &str, args: serde_json::Value, state: StepState, exit: Option<i32>, secs: f64, out: &str| {
        let mut st = Step::new(ai::ToolCall { id: id.into(), name: "run_command".into(), args });
        st.state = state;
        st.exit = exit;
        st.secs = secs;
        st.output = out.into();
        ChatItem::of(ItemKind::Step(Box::new(st)))
    };
    use serde_json::json;
    // A firewall job: the prompt, a note, three commands the agent ran (folded AI blocks).
    let firewall = |s: &mut Session| -> u64 {
        s.agent_mode = true;
        let mut d = DemoTerm { t: &mut s.term, clock: 4.0 };
        let git = d.run("git -C /srv/app pull --ff-only", "Already up to date.\n", 0, 0.8, false);
        s.chat.push(at(ChatItem::user("Open port 8443 for the new admin UI, but only from the office network".into()), git));
        let mut d = DemoTerm { t: &mut s.term, clock: 6.0 };
        let net = "lo               UNKNOWN        127.0.0.1/8 ::1/128\neth0             UP             10.0.1.11/24 fe80::5054:ff:fe12:3456/64\ndefault via 10.0.1.1 dev eth0 proto dhcp src 10.0.1.11 metric 100\n10.0.1.0/24 dev eth0 proto kernel scope link src 10.0.1.11\nStatus: active\nLogging: on (low)\nDefault: deny (incoming), allow (outgoing), disabled (routed)\n\nTo                         Action      From\n--                         ------      ----\n22/tcp                     ALLOW IN    Anywhere\n80,443/tcp (Nginx Full)    ALLOW IN    Anywhere\ntable inet filter {\n\tchain input {\n\t\ttype filter hook input priority filter; policy accept;\n\t}\n}\n";
        let cmd1 = "ip -br addr; ip route; sudo ufw status verbose 2>&1; sudo nft list ruleset | head -n 60";
        let b1 = d.run(cmd1, net, 0, 0.5, true);
        let b2 = d.run("ss -ltnp 'sport = :8443'", "State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process\nLISTEN 0      511          0.0.0.0:8443      0.0.0.0:*     users:((\"node\",pid=2231,fd=19))\n", 0, 0.1, true);
        let b3 = d.run("grep -rn 8443 /etc/nginx/sites-enabled/ || true", "", 0, 0.4, true);
        let mut first = at(step("f1", json!({"command": cmd1}), StepState::Done, Some(0), 0.5, ""), git);
        first.text = "I'll look at the interfaces and the current firewall rules first.".into();
        first.block = Some(b1);
        s.chat.push(first);
        s.chat.push(ChatItem { block: Some(b2), ..at(step("f2", json!({"command": "ss -ltnp 'sport = :8443'"}), StepState::Done, Some(0), 0.1, ""), b1) });
        s.chat.push(ChatItem { block: Some(b3), ..at(step("f3", json!({"command": "grep -rn 8443 /etc/nginx/sites-enabled/ || true", "description": "Check nginx doesn't already proxy 8443"}), StepState::Done, Some(0), 0.4, ""), b2) });
        b3
    };
    match which {
        "ai-chat" | "ai-slash" => {
            s.agent_mode = false;
            s.chat.push(at(ChatItem::user("The disk on web-01 is almost full. What's using the space?".into()), df));
            let mut th = ChatItem::of(ItemKind::Thought);
            th.text = "Usage of / is 87%. Check the big directories first, then logs and the journal.".into();
            s.chat.push(at(th, df));
            s.chat.push(at(ChatItem::assistant(
                "The root filesystem is **87% full**. The usual suspects on a web host are *logs*, the systemd journal and old Docker images. Start with a summary of the top-level directories:\n\n```bash\nsudo du -xh --max-depth=1 / 2>/dev/null | sort -rh | head -n 10\n```\n\n| Path | Typical size | Safe to clean? |\n|---|---|---|\n| /var/log/journal | 1–4 GB | Yes, with `journalctl --vacuum-size` |\n| /var/lib/docker | 5–40 GB | Only unused images |\n| /home/deploy/.cache | < 1 GB | Yes |\n\nTo shrink the journal to 500 MB:\n\n```bash\nsudo journalctl --vacuum-size=500M\n```\n\nIf you're sure nothing needs the old journal files you can delete them outright, but that is destructive:\n\n```bash\nsudo rm -rf /var/log/journal/*\n```".into(),
            ), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 9.0 };
            d.prompt();
            s.last_usage = Some((ai::Usage { input: 2310, output: 486, reasoning: 0, cached_tokens: 0 }, 3.1));
            if which == "ai-slash" {
                s.chat_input = "/".into();
            }
        }
        "ai-danger" => {
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("Docker is eating the disk. Clean it up.".into()), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 4.0 };
            let b1 = d.run("docker system df", "TYPE            TOTAL     ACTIVE    SIZE      RECLAIMABLE\nImages          41        6         38.2GB    31.9GB (83%)\nContainers      6         6         112MB     0B (0%)\nLocal Volumes   9         4         2.4GB     1.1GB (45%)\n", 0, 0.6, true);
            let b2 = d.run("docker image prune -f", "Deleted Images:\nuntagged: app:2024-11-02\nTotal reclaimed space: 2.1GB\n", 0, 4.2, true);
            d.prompt();
            s.chat.push(ChatItem { block: Some(b1), ..at(step("d1", json!({ "command": "docker system df" }), StepState::Done, Some(0), 0.6, ""), df) });
            s.chat.push(ChatItem { block: Some(b2), ..at(step("d2", json!({ "command": "docker image prune -f" }), StepState::Done, Some(0), 4.2, ""), b1) });
            let mut item = at(step("d-live", json!({ "command": "sudo systemctl stop docker && sudo rm -rf /var/lib/docker" }), StepState::Approval, None, 0.0, ""), b2);
            item.text = "Pruning only freed 2.1 GB: most of the space is old image layers that running containers still reference. The fastest way to get it all back is to wipe Docker's data directory.".into();
            s.chat.push(item);
            s.agent = Some(AgentRun { steps: 3, waiting_approval: true, ..AgentRun::new(String::new()) });
        }
        "ai-agent" => {
            // A finished run: prompt, note, folded AI blocks, the answer with a long code block.
            let b3 = firewall(s);
            let mut d = DemoTerm { t: &mut s.term, clock: 9.0 };
            let b4 = d.run("sudo ufw allow from 10.20.0.0/16 to any port 8443 proto tcp comment 'admin UI (office)'", "Rule added\n", 0, 0.6, true);
            let b5 = d.run("sudo ufw status numbered | grep 8443", "[ 5] 8443/tcp                   ALLOW IN    10.20.0.0/16               # admin UI (office)\n", 0, 0.2, true);
            d.prompt();
            let mut a = at(ChatItem::assistant("Nothing else listens on 8443 and nginx doesn't proxy it, so I'll open it for the office network only.".into()), b3);
            a.anchor = Some(Anchor::Block(b3));
            s.chat.push(a);
            s.chat.push(ChatItem { block: Some(b4), ..at(step("f4", json!({"command": "sudo ufw allow from 10.20.0.0/16 to any port 8443 proto tcp comment 'admin UI (office)'"}), StepState::Done, Some(0), 0.6, ""), b3) });
            s.chat.push(ChatItem { block: Some(b5), ..at(step("f5", json!({"command": "sudo ufw status numbered | grep 8443"}), StepState::Done, Some(0), 0.2, ""), b4) });
            s.chat.push(at(ChatItem::assistant("Done: **8443/tcp** is open, but only from the office network `10.20.0.0/16`; everything else still hits the default *deny*. The admin UI (node, pid 2231) already listens on all interfaces, so nothing else needed changing.\n\nIf you'd rather manage it with nftables directly, this is the equivalent rule set:\n\n```bash\nsudo nft add table inet termai\nsudo nft add chain inet termai input '{ type filter hook input priority 0; policy accept; }'\nsudo nft add set inet termai office '{ type ipv4_addr; flags interval; }'\nsudo nft add element inet termai office '{ 10.20.0.0/16 }'\nsudo nft add rule inet termai input tcp dport 8443 ip saddr @office accept\nsudo nft add rule inet termai input tcp dport 8443 drop\nsudo nft list table inet termai\nsudo sh -c 'nft list ruleset > /etc/nftables.conf'\nsudo systemctl enable --now nftables\nsudo systemctl status nftables --no-pager\nsudo nft list chain inet termai input\nsudo nft monitor trace\nsudo journalctl -u nftables -n 20 --no-pager\nsudo ss -ltnp 'sport = :8443'\n```".into()), b5));
            s.last_usage = Some((ai::Usage { input: 36_200, output: 912, reasoning: 0, cached_tokens: 0 }, 6.4));
        }
        "ai-working" | "ai-approval" | "ai-needs-you" => {
            // The agent at work in the shell / waiting for an OK; the bar in Shell mode.
            if which == "ai-needs-you" {
                // Enough of the person's own output that the approval is out of view once scrolled back.
                let log: String = (0..48).map(|i| format!("Dec 18 09:{:02}:{:02} web-01 nginx[1187]: 10.20.4.{} - - \"GET /healthz HTTP/1.1\" 200 2 \"-\" \"kube-probe/1.31\"\n", 12 + i / 6, (i * 7) % 60, 20 + i % 9)).collect();
                DemoTerm { t: &mut s.term, clock: 2.0 }.run("sudo journalctl -u nginx -n 48 --no-pager", &log, 0, 0.3, false);
            }
            let b3 = firewall(s);
            crate::ai_bar::focus_shell(s);
            s.term.view.input.clear();
            if which == "ai-working" {
                let cmd = "sudo apt-get install -y nftables && sudo systemctl enable --now nftables";
                // Started ten seconds ago (in app time), so its header counts up like a real one.
                let mut d = DemoTerm { t: &mut s.term, clock: now - 10.0 };
                let out: String = (1..=14).map(|i| format!("Get:{i} http://archive.ubuntu.com/ubuntu noble/main amd64 libnftables1 1.0.9-1build{i} [{} kB]\n", 300 + i * 7)).collect();
                let b = d.start(cmd, &out, true);
                let mut item = at(step("w1", json!({"command": cmd, "wait_seconds": 120}), StepState::Working, None, 0.0, ""), b3);
                item.text = "nftables isn't installed yet; installing it so the rule survives reboots.".into();
                item.block = Some(b);
                s.chat.push(item);
                let item = s.chat.len() - 1;
                s.agent = Some(AgentRun {
                    steps: 4,
                    capturing: Some(Capture { mark: s.term.mark(), began: now - 9.0, until: now + 111.0, item }),
                    running: Some(Running { command: cmd.into(), exits: s.term.exits, marker: true, began: now - 9.0 }),
                    ..AgentRun::new(String::new())
                });
                crate::ai_bar::demo_busy_for(ctx, s.id, 42.0);
            } else {
                DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
                let mut item = at(step("a1", json!({"command": "sudo ufw allow from 10.20.0.0/16 to any port 8443 proto tcp comment 'admin UI (office)'"}), StepState::Approval, None, 0.0, ""), b3);
                item.text = "Nothing else listens on 8443, so I'll open it for the office network only.".into();
                s.chat.push(item);
                s.agent = Some(AgentRun { steps: 3, waiting_approval: true, ..AgentRun::new(String::new()) });
                if which == "ai-needs-you" {
                    // Scrolled back to the person's own commands: the pill points down to it.
                    s.term.view.demo_scroll = 24;
                }
            }
        }
        "ai-wan" | "ai-wan-open" => {
            // The person's own session: a quick question, one command, the answer.
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("can u tell me what wan ip it uses".into()), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 4.0 };
            let cmd = "for u in https://ifconfig.me https://api.ipify.org https://icanhazip.com; do echo \"$u: $(curl -4 -s -m 5 $u)\"; done; ip -4 route show default; ip -4 -br addr";
            let out = "https://ifconfig.me: 103.96.7.90\nhttps://api.ipify.org: 103.96.7.90\nhttps://icanhazip.com: 103.96.7.90\ndefault via 172.16.4.1 dev enX0 proto static\nlo               UNKNOWN        127.0.0.1/8\nenX0             UP             172.16.4.6/24\n";
            let b = d.run(cmd, out, 0, 1.4, true);
            d.prompt();
            s.chat.push(ChatItem { block: Some(b), ..at(step("w1", json!({ "command": cmd }), StepState::Done, Some(0), 1.4, ""), df) });
            s.chat.push(at(ChatItem::assistant("Outbound traffic leaves as 103.96.7.90. All three lookups agree. The VM itself only has 172.16.4.6 and routes out through `172.16.4.1`, so 103.96.7.90 is the NAT gateway's address.".into()), b));
            s.last_usage = Some((ai::Usage { input: 1_920, output: 214, reasoning: 0, cached_tokens: 0 }, 1.4));
            if which == "ai-wan-open" {
                // The command's card opened: all of its output.
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("ai_block_open", s.id, b)), true));
            }
        }
        "ai-rows-open" => {
            // Commands the agent ran whose shell blocks are gone (another channel, or
            // scrolled out of the history): step rows, opened to show their output.
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("can you update this vm with all the latest packages".into()), df));
            let cmd = "sudo DEBIAN_FRONTEND=noninteractive apt-get update && sudo DEBIAN_FRONTEND=noninteractive apt-get -y -o Dpkg::Options::=--force-confold full-upgrade && df -hT";
            let out = "Hit:1 http://archive.ubuntu.com/ubuntu noble InRelease\nReading package lists...\n0 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.\nFilesystem                 Type   Size  Used Avail Use% Mounted on\n/dev/sda1                  ext4    39G   34G  5.0G  87% /\ngitlab:/srv/gitlab-backups nfs4   886G     0  886G   0% /mnt/gitlab-backups\n";
            let mut item = at(step("r1", json!({ "command": cmd }), StepState::Done, Some(0), 6.2, out), df);
            item.text = "I'll refresh the package lists, upgrade everything and check the disks.".into();
            s.chat.push(item);
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
            ctx.data_mut(|d| d.insert_temp(demo_rows_open_id(), true));
        }
        "ai-paste" | "ai-paste-top" => {
            // A new session and one huge pasted prompt (folded), then the AI's reply.
            s.agent_mode = false;
            s.term = crate::term::Terminal::new(120, 32, 1000);
            s.term.feed(b"\x1b[1;32mmatt@xo\x1b[0m:\x1b[1;34m~\x1b[0m$ ", 0.0);
            let mut paste = String::from("this is xen orchestra can you figure out why this backup job here is failing?\n\nbackup VM 0mxswftxu-4fm8wyayenh\nTask type: backup\n\n");
            for k in 0..6 {
                paste.push_str(&format!("Message\nRetry the VM backup due to an error (attempt {})\n\n", k + 1));
            }
            paste.push_str("Error: no XAPI associated to c50283c8-7818-cca7-97f3-203f2f65f1a1\n");
            for (f, l) in [("BackupWorker.getConnectedRecord", 60), ("getConnectedRecord.next", 0), ("wrapCall", 7), ("loop", 96), ("Array.handleVm", 242), ("wrapCall", 5), ("new Promise", 0)] {
                paste.push_str(&format!("    at {f} (/opt/xo/xo-builds/xen-orchestra-202612180358/@xen-orchestra/backups/_backupWorker.mjs:{l}:17)\n"));
            }
            paste.push_str("Properties\nOther properties\n{\n  \"id\": \"c50283c8-7818-cca7-97f3-203f2f65f1a1\"\n}");
            let anchor = s.term.anchor_now();
            s.chat.push(ChatItem { anchor: Some(anchor), ..ChatItem::user(paste) });
            s.chat.push(ChatItem { anchor: Some(anchor), ..ChatItem::assistant("The job fails before it touches the VM: **no XAPI associated to c50283c8…** means Xen Orchestra has no live connection to the pool that owns this VM. Check *Settings → Servers*: the pool's server entry is probably disconnected or was removed.".into()) });
            if which == "ai-paste-top" {
                // Opened in full and scrolled to the very top.
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("prompt_all", s.id, true, 0usize)), true));
                s.term.view.demo_scroll = 400;
            }
        }
        "ai-attach" => {
            // A prompt with a picture, a text file and one the model couldn't read; two
            // more wait on the next message.
            s.agent_mode = false;
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
            let picture = |name: &str, rgb: [u8; 3]| {
                let img = image::RgbImage::from_fn(320, 200, |x, y| image::Rgb([rgb[0].wrapping_add((x / 3) as u8), rgb[1].wrapping_add((y / 2) as u8), rgb[2]]));
                let mut out = Vec::new();
                let _ = image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png);
                crate::attach::Attachment::build(name.into(), out, false)
            };
            let mut gone = crate::attach::Attachment::build("capture.heic".into(), vec![0, 0, 0, 24, 102, 116, 121, 112], false);
            gone.dropped = Some(crate::attach::UNREADABLE.into());
            let mut prompt = at(ChatItem::user("the dashboard shows this after the deploy, and this is the config it loads. what's wrong?".into()), df);
            prompt.files = vec![picture("dashboard.png", [30, 60, 120]), crate::attach::Attachment::build("app.conf".into(), b"listen = 0.0.0.0:8443\nupstream = 127.0.0.1:9000\n".to_vec(), false), gone];
            s.chat.push(prompt);
            s.chat.push(at(ChatItem::notice("capture.heic couldn't be read by claude-opus-5-5 and was removed from this conversation."), df));
            s.chat.push(at(ChatItem::assistant("The screenshot shows **502 Bad Gateway** from nginx, and `app.conf` points the upstream at `127.0.0.1:9000`, but nothing listens there after the deploy:\n```sh\nss -ltnp 'sport = :9000'\n```".into()), df));
            s.chat_attach = vec![picture("pasted-image.png", [120, 40, 40]), crate::attach::Attachment::build("deploy.log".into(), b"starting\n".to_vec(), false)];
        }
        "ai-thinking" => {
            // Just asked: the AI's card holds the place with skeleton lines.
            s.agent_mode = false;
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
            s.chat.push(at(ChatItem::user("Why is the load average so high on this box?".into()), df));
            s.thinking = true;
            crate::ai_bar::demo_busy_for(ctx, s.id, 3.0);
        }
        "ai-cross" => {
            // Another thread's agent at work here: what it ran (a card with its name and a
            // dotted border), the command it runs now, and a message it sent to the AI here.
            use crate::crosstalk::{Peer, RState, Remote, RemoteRun, What};
            s.agent_mode = true;
            let peer = Peer { sid: 0, thread: "Roll out the new API build".into(), agent: "Claude Code".into() };
            let remote = |what: What, text: &str, state: RState, exit: Option<i32>, secs: f64| ChatItem::of(ItemKind::Remote(Box::new(Remote { op: 0, peer: peer.clone(), what, text: text.into(), state, output: String::new(), exit, secs })));
            s.chat.push(at(remote(What::Read, "", RState::Done, None, 0.0), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 4.0 };
            let b1 = d.run("systemctl is-active nginx && sudo nginx -t", "active\nnginx: the configuration file /etc/nginx/nginx.conf syntax is ok\nnginx: configuration file /etc/nginx/nginx.conf test is successful\n", 0, 0.3, true);
            s.chat.push(ChatItem { block: Some(b1), ..at(remote(What::Run, "systemctl is-active nginx && sudo nginx -t", RState::Done, Some(0), 0.3), df) });
            let mut via = at(ChatItem::user("The API moves to port 9001 with this release. Point the `api` upstream at 127.0.0.1:9001 and reload nginx once I say the build is up.".into()), b1);
            via.via = Some(peer.clone());
            s.chat.push(via);
            s.chat.push(at(ChatItem::assistant("The `api` upstream in `/etc/nginx/conf.d/api.conf` still points at `127.0.0.1:9000`. I've prepared the change and will reload as soon as the build is up.".into()), b1));
            let cmd = "curl -fsS --retry 30 --retry-delay 2 http://127.0.0.1:9001/healthz";
            let mut d = DemoTerm { t: &mut s.term, clock: now - 12.0 };
            let b2 = d.start(cmd, "curl: (7) Failed to connect to 127.0.0.1 port 9001 after 0 ms: Connection refused\nWarning: Problem : connection refused. Will retry in 2 seconds. 27 retries left.\n", true);
            s.chat.push(ChatItem { block: Some(b2), ..at(remote(What::Run, cmd, RState::Working, None, 0.0), b1) });
            s.remote = Some(RemoteRun::demo(peer, cmd, now - 12.0, Some(b2)));
        }
        "ai-cross-out" => {
            // The agent of this thread reaching into two others: its rows carry the thread.
            use crate::crosstalk::Peer;
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("Roll out the new API build, then get web-01's nginx pointed at it".into()), df));
            let cross = |id: &str, name: &str, args: serde_json::Value, state: StepState, secs: f64, out: &str, thread: Option<&str>| {
                let mut st = Step::new(ai::ToolCall { id: id.into(), name: name.into(), args });
                st.state = state;
                st.secs = secs;
                st.output = out.into();
                st.exit = (name == "run_in_thread" && state == StepState::Done).then_some(0);
                st.cross = thread.map(|t| Peer { sid: 0, thread: t.into(), agent: "TermAI".into() });
                at(ChatItem::of(ItemKind::Step(Box::new(st))), df)
            };
            let mut first = cross("c1", "list_threads", json!({}), StepState::Done, 0.0, "", None);
            first.text = "The build runs on api-01 and nginx is in your other thread, so I'll work across both.".into();
            s.chat.push(first);
            s.chat.push(cross("c2", "read_thread", json!({"thread": "t2"}), StepState::Done, 0.0, "", Some("api-01 · build")));
            s.chat.push(cross("c3", "run_in_thread", json!({"thread": "t2", "command": "cd /srv/api && git pull --ff-only && make release"}), StepState::Done, 48.0, "Already up to date.\nbuilt release/api-2026.12.19\n", Some("api-01 · build")));
            let mut ask = cross("c4", "message_thread", json!({"thread": "t3", "message": "The API moves to port 9001 with this release. Point the api upstream at 127.0.0.1:9001 and reload nginx once I say the build is up."}), StepState::Done, 9.0, "", Some("web-01 · nginx"));
            ask.text = "The build is out. Its agent knows that nginx config, so I'll hand it the change.".into();
            s.chat.push(ask);
            s.chat.push(cross("c5", "copy_between_threads", json!({"from_thread": "t2", "from_path": "release/api-2026.12.19.tar.gz", "to_thread": "t3", "to_path": "/srv/releases/"}), StepState::Done, 3.4, "", Some("web-01 · nginx")));
            let mut wait = cross("c6", "wait_for_thread", json!({"thread": "t3", "text": "listening on :9001"}), StepState::Done, 21.0, "", Some("web-01 · nginx"));
            wait.text = "The release is on web-01 and its agent has reloaded nginx. Checking every web server answers on the new port.".into();
            s.chat.push(wait);
            s.chat.push(cross("c7", "run_in_threads", json!({"threads": ["t3", "t4", "t5"], "command": "curl -fsS --retry 30 --retry-delay 2 http://127.0.0.1:9001/healthz"}), StepState::Working, 0.0, "", Some("3 threads")));
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
            s.agent = Some(AgentRun { steps: 5, ..AgentRun::new(String::new()) });
            crate::ai_bar::demo_busy_for(ctx, s.id, 71.0);
        }
        "ai-snippets" | "ai-themes" => {
            s.agent_mode = false;
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
            crate::ai_bar::focus_shell(s);
            let what = if which == "ai-snippets" { "snippets" } else { "themes" };
            ctx.data_mut(|d| d.insert_temp(crate::termview::demo_open_id(what), true));
        }
        _ => {
            s.agent_mode = false;
            DemoTerm { t: &mut s.term, clock: 9.0 }.prompt();
        }
    }
    // A conversation from a couple of minutes ago (no entrance animation); finished
    // turns carry their model, time and tokens.
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(150);
    let (secs, tokens) = match which {
        "ai-chat" | "ai-slash" => (Some(3.1), Some(2_796)),
        "ai-agent" => (Some(14.2), Some(37_112)),
        "ai-wan" | "ai-wan-open" => (Some(6.8), Some(2_134)),
        _ => (None, None),
    };
    for c in &mut s.chat {
        c.at = Some(then);
        if c.role == ai::Role::User && c.is_message() {
            c.turn = Some(crate::app::TurnInfo { model: "claude-opus-5-5".into(), started: None, secs, tokens });
        }
    }
}

