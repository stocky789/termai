//! The bottom bar's AI side: AI mode (the input, slash commands, one controls row),
//! the live status on the bar's top line, New chat and the ⋯ menu, and the focus
//! helpers that move the keyboard between the bar's AI input and the shell. The
//! conversation itself shows in the terminal's timeline (ai_timeline.rs); termview.rs
//! lays the bar out.

use eframe::egui::{self, vec2, Color32, CornerRadius, Key, Modifiers, RichText, Sense, Stroke};

use crate::ai_panel::{self as ap, PanelInfo};
use crate::app::{App, ItemKind, Session, StepState};
use crate::focus::Pane;
use crate::style::{self, btn, Icon, Kind};
use crate::workspace::Act;

/// The bar's AI input.
pub fn chat_id(id: u64) -> egui::Id {
    egui::Id::unique(("chat", id))
}

/// Puts the bar in AI mode with the keyboard in its input (the AI pane).
pub fn focus_composer(s: &mut Session) {
    s.term.view.ai_mode = true;
    s.chat_focus = true;
    s.pane.active = Pane::Ai;
}

/// Back to the shell: the bar in Shell mode with the keyboard in its editor.
pub fn focus_shell(s: &mut Session) {
    s.term.view.ai_mode = false;
    s.term.view.focus = true;
    s.chat_focus = false;
    s.pane.active = Pane::Terminal;
}

/// Shows the AI in the timeline and puts the keyboard in the bar's AI input (Ask AI,
/// Explain, Fix and the palette's Ask).
pub fn open_conversation(s: &mut Session) {
    s.ai_hidden = false;
    focus_composer(s);
}

/// Ctrl+Shift+L and the palette: shows or hides the AI's cards in the terminal
/// timeline (what waits for an answer always shows).
pub fn toggle_ai_cards(ctx: &egui::Context, s: &mut Session) {
    s.ai_hidden = !s.ai_hidden;
    if !s.ai_hidden {
        focus_composer(s);
        crate::workspace::hand_over_focus(ctx, s, Pane::Ai);
    }
}

/// The item that waits for the person: a step to approve, a coding agent's
/// permission question, or the agent's own question.
pub fn pending_approval(s: &Session) -> Option<usize> {
    if let Some(p) = ap::pending_permission(s) {
        return Some(p);
    }
    let i = s.chat.iter().rposition(|c| matches!(c.kind, ItemKind::Step(_)))?;
    let ItemKind::Step(st) = &s.chat[i].kind else { return None };
    match st.state {
        StepState::Approval if s.agent.as_ref().is_some_and(|a| a.waiting_approval) => Some(i),
        StepState::Asked if s.agent.is_none() && !s.thinking => {
            let answered = s.chat[i + 1..].iter().any(|c| c.role == crate::ai::Role::User && matches!(c.kind, ItemKind::Message));
            (!answered).then_some(i)
        }
        _ => None,
    }
}

/// Enter in the empty AI input approves what waits (AG-5); read before anything is
/// drawn so the card in the timeline and the input agree.
pub fn enter_approves(ctx: &egui::Context, s: &Session) -> bool {
    let waiting = s.agent.as_ref().is_some_and(|a| a.waiting_approval) || ap::pending_permission(s).is_some();
    waiting && s.term.view.ai_mode && s.chat_input.trim().is_empty() && s.chat_attach.is_empty() && ctx.memory(|m| m.has_focus(chat_id(s.id))) && ctx.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift)
}

/// The AI is working on this session's conversation.
pub fn busy(s: &Session) -> bool {
    s.thinking || s.agent.is_some()
}

/// What the AI is doing right now, in a few words (None when it is idle).
pub fn live_status(s: &Session, now: f64) -> Option<String> {
    if let Some(c) = &s.cred {
        if c.collect {
            return Some("Sign-in details needed".into());
        }
        let word = c.current_kind().word();
        return Some(format!("{} needed", ap::cap_first(word)));
    }
    if s.agent.as_ref().is_some_and(|a| a.waiting_approval) || ap::pending_permission(s).is_some() {
        return Some("Waiting for your approval".into());
    }
    if s.agent.is_some() {
        return Some(ap::cap_first(&App::agent_status(s, now)));
    }
    if !s.thinking {
        return None;
    }
    let name = if s.acp.is_some() && !s.acp_name.is_empty() { s.acp_name.as_str() } else { "TermAI" };
    // A coding agent: its tool that is running now.
    let tool = s.chat.iter().rev().take(8).find_map(|c| match &c.kind {
        ItemKind::Tool { status, .. } if status == "in_progress" || status == "pending" => Some(c.text.clone()),
        _ => None,
    });
    Some(match tool {
        Some(t) => format!("{name} · {}", crate::app::one_line(&ap::command_summary(&t).0, 60)),
        None if s.acp.is_some() => format!("{name} is working…"),
        None => "Thinking…".into(),
    })
}

/// Seconds since the AI started on the current turn (kept in egui memory).
pub fn busy_secs(ctx: &egui::Context, s: &Session, now: f64) -> Option<f64> {
    let key = egui::Id::unique(("ai_busy_since", s.id));
    if !busy(s) {
        ctx.data_mut(|d| d.remove::<f64>(key));
        return None;
    }
    let t0 = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || now));
    Some(now - t0)
}

/// Demo: the AI has been working for `secs` already.
pub(crate) fn demo_busy_for(ctx: &egui::Context, sid: u64, secs: f64) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("ai_busy_since", sid)), now - secs));
}

/// "1m 12s" / "8 s".
pub fn elapsed_label(secs: f64) -> String {
    if secs >= 60.0 {
        format!("{}m {:02}s", (secs / 60.0) as u64, secs as u64 % 60)
    } else {
        format!("{} s", secs as u64)
    }
}

/// The live status at the start of the bar's top line (both modes) while the AI works
/// or waits: spinner (or shield) · what it does · time so far · Stop. False when idle.
pub fn bar_status(ui: &mut egui::Ui, s: &Session, max_w: f32, acts: &mut Vec<Act>) -> bool {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    if let Some(r) = s.remote.as_ref().filter(|_| s.cred.is_none()) {
        // Another thread's agent has this shell: who, what, how long, and Stop.
        let (m, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        ap::spinner(ui.painter(), m.center(), 5.0, style::AI_FG, now);
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let head = crate::term::chain_head(&r.command).0;
        let t = format!("{} from “{}”  ·  {}  ·  {}", r.peer.agent, r.peer.thread, head, elapsed_label(now - r.began));
        let w = (max_w - 70.0).max(40.0);
        let resp = ui.add(egui::Label::new(RichText::new(style::elide(ui, &t, style::ui_font(style::TS_MICRO), w)).size(style::TS_MICRO).color(style::TEXT_SECONDARY)).sense(Sense::click()));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Go to that thread").clicked() {
            acts.push(Act::ShowThread(r.peer.sid));
        }
        if quiet_link(ui, "Stop", "Stop this command").clicked() {
            acts.push(Act::StopRemote);
        }
        return true;
    }
    let Some(text) = live_status(s, now) else { return false };
    if s.cred.is_some() {
        // A command waits for a password: the key, and a click (or Enter in the AI
        // input) puts the keyboard in the secure card.
        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        style::paint_icon(ui.painter(), r, Icon::Key, style::ACCENT_FG);
        let mut t = format!("{text}  ·  Enter to type it securely");
        if !s.chat_queue.is_empty() {
            t = format!("{t}  ·  {} queued", s.chat_queue.len());
        }
        let w = (max_w - 70.0).max(40.0);
        let resp = ui.add(egui::Label::new(RichText::new(style::elide(ui, &t, style::ui_font(style::TS_MICRO), w)).size(style::TS_MICRO).color(style::ACCENT_FG)).sense(Sense::click()));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Show the secure prompt").clicked() {
            acts.push(Act::Cred(crate::cred_app::CredAct::Focus));
        }
        if busy(s) && quiet_link(ui, "Stop", "Stop the AI").clicked() {
            acts.push(Act::StopAgent);
        }
        return true;
    }
    let waiting = text.starts_with("Waiting");
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    if waiting {
        style::paint_icon(ui.painter(), r, Icon::Shield, style::WARNING);
    } else {
        ap::spinner(ui.painter(), r.center(), 5.0, style::AI_FG, now);
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    let who = if s.agent_mode { "Agent" } else { "AI" };
    let mut t = if waiting { format!("{who} waits for your approval  ·  Enter approves, or type to steer") } else { format!("{who}  ·  {text}") };
    if let Some(e) = busy_secs(&ctx, s, now).filter(|_| !waiting) {
        t = format!("{t}  ·  {}", elapsed_label(e));
    }
    if !s.chat_queue.is_empty() {
        t = format!("{t}  ·  {} queued", s.chat_queue.len());
    }
    let watching = s.agent.as_ref().is_some_and(|a| a.capturing.is_some()) || s.acp.as_ref().is_some_and(|c| c.watching());
    let w = (max_w - if watching { 145.0 } else { 70.0 }).max(40.0);
    ui.label(RichText::new(style::elide(ui, &t, style::ui_font(style::TS_MICRO), w)).size(style::TS_MICRO).color(if waiting { style::WARNING } else { style::TEXT_SECONDARY }));
    if busy(s) && quiet_link(ui, "Stop", "Stop the AI").clicked() {
        acts.push(Act::StopAgent);
    }
    if watching && quiet_link(ui, "Check now", "Send the output so far to the agent now").clicked() {
        acts.push(Act::CheckNow);
    }
    true
}

/// A small text button on the bar's top line.
fn quiet_link(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), style::sb(style::TS_MICRO), style::TEXT_SECONDARY);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(12.0, 6.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    if t > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(style::R_XS), style::BG_HOVER.gamma_multiply(t));
    }
    ui.painter().galley_with_override_text_color(rect.min + vec2(6.0, 3.0), g, style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Compact icon-only action button inside a queued-message pill.
fn queue_icon_btn(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    if t > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(style::R_XS), style::BG_HOVER.gamma_multiply(t));
    }
    let col = style::mix(style::TEXT_TERTIARY, style::TEXT_PRIMARY, t);
    style::paint_icon(ui.painter(), egui::Rect::from_center_size(rect.center(), vec2(12.0, 12.0)), icon, col);
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Sleek queued-messages tray shown inside the composer above attachments and the input
/// whenever follow-up messages are waiting to be sent.
fn queued_tray(ui: &mut egui::Ui, s: &Session, id: u64, is_busy: bool, acts: &mut Vec<Act>) {
    if s.chat_queue.is_empty() {
        return;
    }
    let count = s.chat_queue.len();
    let paused = s.chat_queue_paused;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (dot_rect, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
        let accent = if paused { style::WARNING } else { style::AI_FG };
        ui.painter().circle_filled(dot_rect.center(), 3.0, accent);
        let title = if paused {
            format!("Queued ({count}) · Paused")
        } else {
            format!("Queued ({count})")
        };
        let col = if paused { style::WARNING } else { style::TEXT_SECONDARY };
        ui.label(RichText::new(title).font(style::sb(style::TS_MICRO)).color(col));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if quiet_link(ui, "Clear", "Clear all queued messages").clicked() {
                acts.push(Act::QueueClear);
            }
            if paused && !is_busy && quiet_link(ui, "Send next", "Send the next queued message now").clicked() {
                acts.push(Act::QueueSendNow);
            }
        });
    });

    let draw_rows = |ui: &mut egui::Ui, acts: &mut Vec<Act>| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (i, q) in s.chat_queue.iter().enumerate() {
            egui::Frame::new()
                .fill(style::bg_elevated())
                .stroke(Stroke::new(1.0, style::border_subtle()))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin { left: 8, right: 6, top: 4, bottom: 4 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let badge_bg = if paused { style::warning_soft() } else { style::ai_soft_bg() };
                        let badge_fg = if paused { style::WARNING } else { style::AI_FG };
                        let (brect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        ui.painter().rect_filled(brect, CornerRadius::same(4), badge_bg);
                        ui.painter().text(brect.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), style::sb(style::TS_MICRO), badge_fg);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if queue_icon_btn(ui, Icon::Close, "Remove from queue").clicked() {
                                acts.push(Act::QueueRemove(i));
                            }
                            if quiet_link(ui, "Edit", "Move back to input to edit").clicked() {
                                acts.push(Act::QueueEdit(i));
                            }
                            if i > 0 && queue_icon_btn(ui, Icon::Up, "Move up in queue").clicked() {
                                acts.push(Act::QueueMoveUp(i));
                            }
                            if !q.files.is_empty() {
                                let n = q.files.len();
                                let chip_tip = if n == 1 { "1 attachment".to_string() } else { format!("{n} attachments") };
                                egui::Frame::new()
                                    .fill(style::bg_overlay())
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(egui::Margin::symmetric(5, 1))
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        let (ir, _) = ui.allocate_exact_size(vec2(10.0, 12.0), Sense::hover());
                                        style::paint_icon(ui.painter(), egui::Rect::from_center_size(ir.center(), vec2(10.0, 10.0)), Icon::Attach, style::TEXT_SECONDARY);
                                        ui.label(RichText::new(n.to_string()).size(style::TS_MICRO).color(style::TEXT_SECONDARY));
                                    })
                                    .response
                                    .on_hover_text(chip_tip);
                            }
                            let avail = (ui.available_width() - 4.0).max(24.0);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let raw = q.text.trim();
                                let one_line_preview = if raw.is_empty() {
                                    "(attachment)".to_string()
                                } else {
                                    raw.split_whitespace().collect::<Vec<_>>().join(" ")
                                };
                                let shown = style::elide(ui, &one_line_preview, style::ui_font(style::TS_SMALL), avail);
                                let lbl = ui.add(egui::Label::new(RichText::new(shown).size(style::TS_SMALL).color(style::TEXT_PRIMARY)).sense(Sense::hover()));
                                if !raw.is_empty() {
                                    lbl.on_hover_text(raw);
                                }
                            });
                        });
                    });
                });
        }
    };

    if count > 3 {
        egui::ScrollArea::vertical().id_salt(("chat_queue", id)).max_height(104.0).show(ui, |ui| {
            draw_rows(ui, acts);
        });
    } else {
        draw_rows(ui, acts);
    }
}

/// New chat and the ⋯ menu on the bar's top line (AI mode; right-to-left layout).
pub fn conversation_menu(ui: &mut egui::Ui, s: &Session, acts: &mut Vec<Act>) {
    let more = ap::dots_btn(ui, "More");
    style::dropdown_menu(&more, |ui| {
        if style::menu_item_ex(ui, Some(Icon::Plus), "New conversation", "/clear", false, !s.chat.is_empty()).clicked() {
            acts.push(Act::ClearChat);
        }
        if style::menu_item(ui, Some(Icon::Download), "Export transcript…", "/export", false).clicked() {
            acts.push(Act::ExportTranscript);
        }
        style::menu_separator(ui);
        if style::menu_item(ui, Some(Icon::Plug), "Set up providers…", "", false).clicked() {
            acts.push(Act::OpenSettings);
        }
        if style::menu_item(ui, Some(Icon::Gear), "AI settings…", "", false).clicked() {
            acts.push(Act::OpenSettings);
        }
    });
    if !s.chat.is_empty() && btn(Kind::Ghost, "New chat").icon(Icon::Plus).small().tip("Start a new conversation; the old one stays in the terminal (/clear)").ui(ui).clicked() {
        acts.push(Act::ClearChat);
    }
}

/// The bar's AI mode (AI-1…AI-5): the slash-command list, then one input frame with
/// the top line (status, New chat, ⋯, Shell / AI), the text field and one controls row
/// (Chat / Agent, model, effort, fast, permissions, more, usage, send / stop).
pub fn composer(ui: &mut egui::Ui, s: &mut Session, info: &PanelInfo, input_bg: Color32, acts: &mut Vec<Act>) {
    let id = info.id;
    let ctx = ui.ctx().clone();
    let cid = chat_id(id);
    let use_acp = s.agent_mode && info.engine != "builtin";
    let waiting = s.agent.as_ref().is_some_and(|a| a.waiting_approval) || ap::pending_permission(s).is_some();
    let focused = ctx.memory(|m| m.has_focus(cid));
    // The @ list of threads to mention (it takes ↑ ↓ Enter Tab Esc while open).
    if !info.mentions.is_empty() {
        crate::mentions::popup(ui, &mut s.chat_input, cid, info.mentions, &mut s.chat_mentions);
    }
    // Esc (before the text field sees it): close the slash list, then back to the shell.
    if focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        if s.chat_input.starts_with('/') && !s.chat_input.contains(char::is_whitespace) {
            s.chat_input.clear();
        } else {
            focus_shell(s);
        }
    }
    ap::slash_popup(ui, s, use_acp, id, acts);
    // An image pasted (Ctrl+V) or files dropped on the window go onto the next message.
    let incoming = crate::attach::intake(&ctx);
    if !incoming.is_empty() {
        acts.push(Act::Attach(incoming));
    }
    let stroke = if focused { style::AI_FG.gamma_multiply(0.6) } else { style::border_default() };
    let frame = egui::Frame::new().fill(input_bg).corner_radius(CornerRadius::same(style::R_MD)).stroke(Stroke::new(1.0, stroke)).inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 6 });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        let strip = if s.agent_mode {
            format!("Agent  ·  {} works in {}, step by step", info.engine_name, s.title)
        } else {
            format!("Chat  ·  sees the recent output of {}", s.title)
        };
        crate::termview::bar_strip(ui, s, true, &strip, None, acts);
        let is_busy = busy(s);
        let hint = if waiting {
            "Enter to approve, or type to steer the agent"
        } else if is_busy {
            "Queue a follow-up message (Enter)…"
        } else if s.agent_mode {
            "Give the agent a goal, or type / for commands"
        } else {
            "Ask about this session, or type / for commands"
        };
        queued_tray(ui, s, id, is_busy, acts);
        crate::attach::strip(ui, &mut s.chat_attach);
        let r = ui.add(
            egui::TextEdit::multiline(&mut s.chat_input)
                .id(cid)
                .frame(egui::Frame::new())
                .font(style::ui_font(style::TS_BODY))
                .text_color(style::TEXT_PRIMARY)
                .hint_text(RichText::new(hint).color(style::TEXT_TERTIARY))
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .lock_focus(true)
                .margin(vec2(0.0, 3.0)),
        );
        if s.chat_focus {
            r.request_focus();
            s.chat_focus = false;
        }
        let enter = r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        if enter && s.chat_input.trim().is_empty() {
            // Enter in the empty input while a command waits for a password: to the card.
            if let Some(c) = s.cred.as_mut() {
                c.focus = true;
                s.term.jump_to_live();
            }
        }
        if enter {
            // Drop the newline the Enter just typed.
            while s.chat_input.ends_with('\n') {
                s.chat_input.pop();
            }
        }
        ui.horizontal(|ui| {
            ui.set_height(style::H_CONTROL);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = style::SP_4;
                let can = !s.chat_input.trim().is_empty() || !s.chat_attach.is_empty();
                if is_busy {
                    if ap::round_btn(ui, Icon::Stop, false, "Stop the AI").clicked() {
                        acts.push(Act::StopAgent);
                    }
                    let tip = if waiting {
                        "Steer the agent (Enter)"
                    } else {
                        "Queue follow-up (Enter)"
                    };
                    if ap::round_btn(ui, Icon::Send, can, tip).clicked() && can {
                        acts.push(Act::SendChat);
                    }
                } else {
                    let tip = if s.agent_mode { "Start the agent (Enter)" } else { "Send (Enter)" };
                    if ap::round_btn(ui, Icon::Send, can, tip).clicked() && can {
                        acts.push(Act::SendChat);
                    }
                }
                // Sends now, or queues behind the running turn when busy (an empty Enter
                // while an approval waits approves it: enter_approves).
                if enter && (!s.chat_input.trim().is_empty() || !s.chat_attach.is_empty()) {
                    acts.push(Act::SendChat);
                }
                if crate::attach::button(ui) {
                    acts.push(Act::AttachPick);
                }
                ap::usage_meter(ui, s, use_acp);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_2;
                    style::segmented(ui, &mut s.agent_mode, &[(false, Some(Icon::Chat), "Chat"), (true, Some(Icon::Bot), "Agent")]);
                    ui.add_space(style::SP_4);
                    // One row: anything that doesn't fit scrolls sideways rather than wrapping.
                    egui::ScrollArea::horizontal().id_salt(("ai_controls", id)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_2;
                            let v = ap::AgentView::of(s);
                            if use_acp {
                                ap::acp_controls(ui, &v, info, acts);
                            } else {
                                ap::builtin_controls(ui, &v, info, acts);
                            }
                        });
                    });
                });
            });
        });
    });
}
