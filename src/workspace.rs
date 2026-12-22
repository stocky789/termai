//! A session tab: toolbar, the full-height terminal whose timeline interleaves shell
//! blocks with the AI's cards (chat, built-in agent and ACP coding agents), and the
//! bottom bar (one input for the shell and the AI). The SFTP tabs live in sftp.rs.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Key, Rect, RichText, Stroke};

use crate::app::{Active, App, Status};
use crate::style::{self, btn, Icon, Kind, RichExt};
use crate::term;

pub(crate) enum Act {
    Insert(String),
    RunChat(usize, usize),
    StopAgent,
    /// Built-in agent: run / skip a step that waits for the person's OK.
    StepRun(usize),
    StepSkip(usize),
    /// Built-in agent: report the watched command's output now.
    CheckNow,
    SendChat,
    /// Images or files pasted or dropped onto the AI input.
    Attach(Vec<crate::attach::Incoming>),
    /// The paperclip: pick files to attach.
    AttachPick,
    /// The × on a sent attachment (chat item, attachment id): take it out of the conversation.
    Unattach(usize, String),
    Reconnect,
    /// Reconnect ▾: at another address or on another host.
    ReconnectTo(crate::app::ReconnectTo),
    Close,
    ClearChat,
    /// Save the session's full transcript to a file.
    ExportTranscript,
    Copied,
    HostKey(Option<bool>),
    EditHost,
    AuthAnswer(bool),
    Permission(usize, Option<String>),
    OpenSettings,
    SetEffort(String),
    SetFast(bool),
    SetModel(String),
    /// Open Settings › AI model to tick which models the picker offers.
    ManageModels,
    SetAutonomy(String),
    /// A coding agent's control: "mode", "model" or "opt:<id>", and the value.
    AcpChoose(String, String),
    /// The model picker: a harness ("builtin" or a coding agent's id) and one of its
    /// models (empty: that agent with its own default).
    PickModel { engine: String, model: String },
    /// The model picker: ask this coding agent for its models.
    LoadModels(String),
    StartAgent,
    SlashPick(String),
    SetShowThinking(bool),
    /// "Show in terminal" on an agent step: the chat item.
    RevealStep(usize),
    /// The secure credential card (cred_app.rs).
    Cred(crate::cred_app::CredAct),
    /// Go to the thread on the other side of a cross-thread action (its session).
    ShowThread(u64),
    /// Stop what another thread's agent runs in this one.
    StopRemote,
    /// Queued follow-up message actions (ai_bar.rs).
    QueueRemove(usize),
    QueueEdit(usize),
    QueueMoveUp(usize),
    QueueClear,
    QueueSendNow,
}

/// Feeds the pointer to the pane router, hands egui focus over when the active pane
/// changes, and returns whether the terminal may read keys this frame.
fn route_panes(ctx: &egui::Context, s: &mut crate::app::Session, overlay: bool, demo: Option<crate::focus::Pane>) -> bool {
    use crate::focus::{self, Pane, PointerSample};
    // The AI pane is the bar in AI mode (its rectangle may still be last frame's, or none
    // on the frame it appears).
    let ai = if s.term.view.ai_mode { s.pane_rects.1.or(Some(Rect::NOTHING)) } else { None };
    // While the bar is in AI mode, only a live terminal without the pinned editor
    // (a running user program or classic shell, when the AI isn't busy) can take
    // keyboard focus from a click in the terminal. Clicking blocks, margins or cards
    // keeps AI active instead of flicking back to Shell.
    let at_prompt = s.term.at_prompt() && s.status == Status::Connected && !s.term.view.classic;
    let term_takes_keys = !s.term.view.ai_mode || (s.status == Status::Connected && !at_prompt && !crate::ai_bar::busy(s));
    let changed = if let Some(p) = demo {
        (s.pane.active != p).then(|| {
            s.pane.active = p;
            p
        })
    } else if s.term.view.ai_mode && !term_takes_keys {
        (!overlay && s.pane.active != Pane::Ai).then(|| {
            s.pane.active = Pane::Ai;
            Pane::Ai
        })
    } else {
        // A press on an AI card in the timeline (its buttons, its text) leaves the
        // keyboard where it was.
        let mut sample = ctx.input(|i| PointerSample { pos: i.pointer.interact_pos(), pressed: i.pointer.any_pressed() });
        if sample.pos.is_some_and(|p| s.term.view.card_rects.iter().any(|r| r.contains(p))) {
            sample.pressed = false;
        }
        focus::follow_pointer(&mut s.pane, sample, s.pane_rects.0, ai, overlay)
    };
    if let Some(p) = changed {
        hand_over_focus(ctx, s, p);
    }
    // The AI pane with nothing focused (e.g. after a click on chat text or a closed menu):
    // typing goes to the bar's AI input.
    if s.pane.active == Pane::Ai && !overlay && ctx.memory(|m| m.focused().is_none()) {
        crate::ai_bar::focus_composer(s);
    }
    focus::key_target(&s.pane, overlay) == Some(Pane::Terminal)
}

/// Moves egui focus to match the newly active pane: the terminal takes it from any AI
/// widget; the AI pane puts it in the bar's AI input unless one of its widgets has it.
pub(crate) fn hand_over_focus(ctx: &egui::Context, s: &mut crate::app::Session, p: crate::focus::Pane) {
    let term = [crate::termview::terminal_id(s.id), crate::termview::editor_id(s.id)];
    let f = ctx.memory(|m| m.focused());
    match p {
        crate::focus::Pane::Ai => {
            if f.is_none_or(|f| term.contains(&f)) {
                if let Some(f) = f {
                    ctx.memory_mut(|m| m.surrender_focus(f));
                }
                crate::ai_bar::focus_composer(s);
            }
        }
        crate::focus::Pane::Terminal => {
            s.chat_focus = false;
            if let Some(f) = f.filter(|f| !term.contains(f)) {
                ctx.memory_mut(|m| m.surrender_focus(f));
            }
        }
    }
}

/// Moves keyboard focus to `p` from the keyboard (Ctrl+`, Ctrl+Space, Ctrl+Shift+I):
/// the AI pane puts the bar in AI mode, the terminal puts it back in Shell mode.
pub(crate) fn activate_pane(ctx: &egui::Context, s: &mut crate::app::Session, p: crate::focus::Pane) {
    match p {
        crate::focus::Pane::Ai => crate::ai_bar::focus_composer(s),
        crate::focus::Pane::Terminal => crate::ai_bar::focus_shell(s),
    }
    hand_over_focus(ctx, s, p);
}

impl App {
    pub fn session_ui(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(sidx) = self.sessions.iter().position(|s| s.id == id) else { return };
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let theme = {
            let name = self.sessions[sidx]
                .host_id
                .as_deref()
                .and_then(|h| self.vault.hosts.iter().find(|x| x.id == h))
                .and_then(|h| h.theme.as_deref())
                .unwrap_or(&self.vault.settings.theme);
            term::theme_by_name(name)
        };
        // Snippets are only shown in the Shell bar; skip cloning them in AI mode.
        let snippets: Vec<(String, String)> = if !self.sessions[sidx].term.view.ai_mode && !self.vault.snippets.is_empty() {
            self.vault.snippets.iter().map(|s| (s.label.clone(), s.script.clone())).collect()
        } else {
            Vec::new()
        };
        // Shown as the organization's policy enforces them (never saved that way).
        let ai_settings = crate::policy::get().effective(&self.vault.settings.ai);
        let engine = ai_settings.agent_engine.clone();
        let engine_name = ai_settings.acp_agents.iter().find(|a| a.id == engine).map(|a| a.name.clone()).unwrap_or_else(|| "TermAI".to_string());
        let mut acts: Vec<Act> = vec![];
        // Which pane gets the keyboard this frame (focus.rs).
        let overlay = self.overlay_open(&ctx);
        let demo_pane = if self.demo { crate::focus::demo_pane() } else { None };
        let keys_to_term = route_panes(&ctx, &mut self.sessions[sidx], overlay, demo_pane);
        let mut tenv = crate::termview::TermEnv::from_app(self, id, &theme, &snippets, now);
        // The @ list's threads, once an "@" is typed in the AI input (mentions.rs).
        let mention_cands = if self.sessions[sidx].chat_input.contains('@') { self.mention_cands(Some(id), false) } else { vec![] };
        tenv.keys = keys_to_term;
        let mut tacts: Vec<crate::termview::TAct> = vec![];
        let prompt = self.host_keys.iter().find(|(sid, _)| *sid == id).map(|(_, p)| (p.algorithm.clone(), p.fingerprint.clone(), p.previous.clone()));
        let s = &mut self.sessions[sidx];
        // A thread that came back with a conversation keeps showing it while it connects.
        let show_card = !s.is_local && s.paused.is_none() && (prompt.is_some() || s.auth_prompt.is_some() || (!s.ever_connected && !s.thread.restored));

        // The thread's header (src/termview.rs), and what a paused thread offers.
        crate::termview::toolbar(ui, s, &tenv, &mut tacts);
        if s.paused.is_some() {
            crate::threads_ui::paused_banner(ui, s, tenv.reconnect.as_ref(), &mut acts);
        }

        // Connection screen until the shell is ready.
        if show_card {
            s.pane_rects = (None, None);
            egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(style::bg_base())).show(ui, |ui| {
                let icon = crate::host_icons::texture(ui.ctx(), tenv.host_icon.as_deref());
                connection_card(ui, s, icon, prompt.as_ref(), &mut acts);
            });
        } else {
            // The terminal timeline (blocks and AI cards) and the bottom bar (src/termview.rs).
            let info = crate::ai_panel::PanelInfo { model_loads: &self.model_loads, id, engine: &engine, engine_name: &engine_name, ai: &ai_settings, mentions: &mention_cands };
            egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(theme.fill())).show(ui, |ui| {
                crate::termview::terminal_area(ui, s, &tenv, &info, &mut tacts, &mut acts);
            });
        }

        // Apply what the person did.
        for a in acts {
            match a {
                Act::Insert(cmd) => tacts.push(crate::termview::TAct::Insert(cmd)),
                Act::RunChat(item, c) => self.run_chat_command(id, item, c, &ctx),
                Act::StopAgent => self.stop_agent(id),
                Act::StepRun(i) => self.approve_step(id, i, &ctx),
                Act::StepSkip(i) => self.skip_step(id, i, &ctx),
                Act::CheckNow => self.check_now(id, &ctx),
                Act::SendChat => {
                    let text = self.session_mut(id).map(|s| std::mem::take(&mut s.chat_input)).unwrap_or_default();
                    self.send_chat_input(id, text, &ctx);
                }
                Act::Attach(incoming) => self.attach(id, incoming, &ctx),
                Act::AttachPick => self.attach(id, crate::attach::pick(), &ctx),
                Act::Unattach(item, a) => self.unattach(id, item, &a),
                Act::Reconnect => self.reconnect(id, &ctx),
                Act::ReconnectTo(to) => self.reconnect_to(id, to, &ctx),
                Act::Close => self.close_session(id),
                Act::ClearChat => {
                    self.new_chat(id);
                    self.clear_chat_queue(id);
                }
                Act::ExportTranscript => self.export_session_transcript(id, &ctx),
                Act::Copied => self.toast(&ctx, "Copied to the clipboard"),
                Act::HostKey(d) => self.answer_host_key(id, d, &ctx),
                Act::AuthAnswer(ok) => {
                    if let Some(s) = self.session_mut(id) {
                        if let Some((mut ap, answers)) = s.auth_prompt.take() {
                            if let Some(r) = ap.reply.take() {
                                let _ = r.send(if ok { Some(answers) } else { None });
                            }
                        }
                    }
                }
                Act::EditHost => {
                    let host = self.sessions.iter().find(|s| s.id == id).and_then(|s| s.host_id.clone()).and_then(|h| self.vault.hosts.iter().find(|x| x.id == h).cloned());
                    self.close_session(id);
                    if let Some(h) = host {
                        self.active = Active::Vault;
                        self.page = crate::app::Page::Hosts;
                        self.host_editor = Some((h, String::new(), false));
                    }
                }
                Act::Permission(item, opt) => self.answer_permission(id, item, opt),
                a @ (Act::OpenSettings | Act::SetModel(_) | Act::ManageModels | Act::LoadModels(_) | Act::SetAutonomy(_) | Act::SetShowThinking(_)) => self.ai_setting_act(a, &ctx),
                Act::SetEffort(e) => self.set_effort(id, &e, &ctx),
                Act::SetFast(on) => self.set_fast(id, on, &ctx),
                Act::AcpChoose(what, value) => self.acp_choose(id, &what, value, &ctx),
                Act::PickModel { engine, model } => self.pick_model(id, engine, model, &ctx),
                Act::StartAgent => self.start_acp_now(id, &ctx),
                Act::SlashPick(name) => {
                    if let Some(s) = self.session_mut(id) {
                        s.chat_input = format!("/{name} ");
                        s.chat_focus = true;
                        s.slash_sel = 0;
                    }
                }
                Act::RevealStep(i) => self.reveal_step(id, i, &ctx),
                Act::Cred(a) => self.cred_act(id, a, &ctx),
                Act::ShowThread(sid) => {
                    if self.sessions.iter().any(|s| s.id == sid) {
                        self.active = Active::Session(sid);
                    }
                }
                Act::StopRemote => self.cross_stop_in(id, &ctx),
                Act::QueueRemove(i) => self.queue_remove(id, i),
                Act::QueueEdit(i) => self.queue_edit(id, i),
                Act::QueueMoveUp(i) => self.queue_move_up(id, i),
                Act::QueueClear => self.clear_chat_queue(id),
                Act::QueueSendNow => self.queue_send_now(id, &ctx),
            }
        }
        self.apply_term_acts(id, tacts, &ctx);
    }

    /// Sets the terminal theme: the host's own when it has one, the app's otherwise.
    pub(crate) fn set_session_theme(&mut self, id: u64, name: String, ctx: &egui::Context) {
        let host_theme = self.sessions.iter().find(|s| s.id == id).and_then(|s| s.host_id.clone()).and_then(|h| self.vault.hosts.iter_mut().find(|x| x.id == h));
        match host_theme {
            Some(h) if h.theme.is_some() => h.theme = Some(name),
            _ => self.vault.settings.theme = name,
        }
        self.mark_dirty(ctx);
    }

    /// "Show in terminal" on an agent step: the terminal block its command made.
    fn reveal_step(&mut self, id: u64, item: usize, ctx: &egui::Context) {
        let Some(s) = self.session_mut(id) else { return };
        let cmd = match s.chat.get(item).map(|c| &c.kind) {
            Some(crate::app::ItemKind::Step(st)) => st.call.str("command"),
            Some(crate::app::ItemKind::Command { command, terminal, .. }) => s
                .acp
                .as_ref()
                .and_then(|a| a.job(terminal).or_else(|| a.job(&format!("released-{terminal}"))))
                .map(|j| j.command.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| command.clone()),
            _ => return,
        };
        let want = cmd.trim();
        let block = s.term.blocks.iter().rev().find(|b| !want.is_empty() && (b.command.trim() == want || b.command.contains(want))).map(|b| b.id);
        match block {
            Some(b) => {
                s.term.reveal_block(b);
            }
            None => self.toast(ctx, "No block for this command in the terminal (blocks are off, or it was cleared)"),
        }
    }
}

impl App {
    /// The model picker's choice: switches Agent mode to that harness and model. A coding
    /// agent that isn't running in this session starts now, so its controls load.
    fn pick_model(&mut self, id: u64, engine: String, model: String, ctx: &egui::Context) {
        let Some(agent) = self.remember_model(&engine, &model, ctx) else { return };
        let running = self.sessions.iter().find(|s| s.id == id).is_some_and(|s| s.acp.is_some() && s.acp_engine == engine);
        let starting = running && self.sessions.iter().any(|s| s.id == id && s.acp.as_ref().is_some_and(|c| !c.started()));
        if starting {
            // Its session isn't open yet: it opens with this model.
            if let Some(c) = self.sessions.iter().find(|s| s.id == id).and_then(|s| s.acp.as_ref()).filter(|_| !model.is_empty()) {
                c.set_start_model(Some(model.clone()));
            }
        } else if running {
            if !model.is_empty() {
                let (_, _, opt) = self.sessions.iter().find(|s| s.id == id).map(|s| crate::app::agent_models(&s.acp_controls)).unwrap_or_default();
                match opt {
                    Some(o) => self.acp_choose(id, &format!("opt:{o}"), model.clone(), ctx),
                    None => self.acp_choose(id, "model", model.clone(), ctx),
                }
            }
        } else if let Err(e) = self.start_acp(id, &agent, ctx) {
            if let Some(s) = self.session_mut(id) {
                s.chat.push(crate::app::ChatItem::notice(e));
            }
        }
        if model.is_empty() {
            return;
        }
        let name = self
            .sessions
            .iter()
            .find(|s| s.id == id && s.acp_engine == engine)
            .and_then(|s| crate::app::agent_models(&s.acp_controls).0.into_iter().find(|m| m.id == model).map(|m| m.name))
            .or_else(|| self.vault.settings.ai.acp_models.get(&engine).and_then(|l| l.iter().find(|m| m.0 == model)).map(|m| m.1.clone()))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| model.clone());
        self.toast(ctx, format!("Model: {} · {name}", agent.name));
    }

    /// Saves the model picker's choice: the harness and its model. Returns the coding
    /// agent picked (None for TermAI's own, which is fully set here).
    fn remember_model(&mut self, engine: &str, model: &str, ctx: &egui::Context) -> Option<crate::vault::AcpAgent> {
        // Under a policy the saved choices stay the person's own; the policy's apply per request.
        let policy = crate::policy::get();
        if policy.agents_locked() {
            if engine == "builtin" && policy.model.is_none() {
                self.vault.settings.ai.set_model(model.to_string());
                self.mark_dirty(ctx);
                self.toast(ctx, format!("Model: {model}"));
            }
            return None;
        }
        self.vault.settings.ai.agent_engine = engine.to_string();
        if engine == "builtin" {
            self.vault.settings.ai.set_model(model.to_string());
            self.mark_dirty(ctx);
            self.toast(ctx, format!("Model: {model}"));
            return None;
        }
        let agent = self.vault.settings.ai.acp_agents.iter().find(|a| a.id == engine).cloned()?;
        if !model.is_empty() {
            self.vault.settings.ai.acp_choices.insert(format!("{engine}/model"), model.to_string());
        }
        self.mark_dirty(ctx);
        Some(agent)
    }

    /// The AI controls' choices that only change settings, whatever the session.
    fn ai_setting_act(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::OpenSettings => {
                self.active = Active::Vault;
                self.page = crate::app::Page::Settings;
            }
            Act::SetModel(m) => {
                if crate::policy::get().model.is_none() {
                    self.vault.settings.ai.set_model(m.clone());
                    self.mark_dirty(ctx);
                    self.toast(ctx, format!("Model: {m}"));
                }
            }
            Act::ManageModels => {
                self.active = Active::Vault;
                self.page = crate::app::Page::Settings;
                crate::pages::select_settings_section(ctx, "ai");
            }
            Act::LoadModels(engine) => self.load_agent_models(&engine, ctx),
            Act::SetAutonomy(a) => {
                self.set_autonomy(&a);
                self.mark_dirty(ctx);
                let label = crate::vault::AUTONOMY.iter().find(|x| x.0 == a).map(|x| x.1).unwrap_or("");
                self.toast(ctx, format!("Permissions: {label}"));
            }
            Act::SetShowThinking(b) => {
                self.vault.settings.ai.show_thinking = b;
                self.mark_dirty(ctx);
            }
            _ => {}
        }
    }

    /// The New thread screen's AI controls: what the thread's session starts with.
    /// (Agent-only acts need a session, so they can't come from there.)
    pub(crate) fn draft_ai_act(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::SetEffort(e) => {
                let label = crate::vault::EFFORTS.iter().find(|x| x.0 == e).map(|x| x.1).unwrap_or("");
                self.toast(ctx, format!("Effort: {label}"));
                self.vault.settings.ai.effort = e;
                self.mark_dirty(ctx);
            }
            Act::SetFast(on) => {
                self.vault.settings.ai.fast_mode = on;
                self.mark_dirty(ctx);
                self.toast(ctx, if on { "Fast mode on" } else { "Fast mode off" });
            }
            Act::PickModel { engine, model } => {
                if let Some(agent) = self.remember_model(&engine, &model, ctx) {
                    let name = self.vault.settings.ai.acp_models.get(&engine).and_then(|l| l.iter().find(|m| m.0 == model)).map(|m| m.1.clone()).filter(|n| !n.is_empty()).unwrap_or(model);
                    self.toast(ctx, if name.is_empty() { format!("Agent: {}", agent.name) } else { format!("Model: {} · {name}", agent.name) });
                }
            }
            a => self.ai_setting_act(a, ctx),
        }
    }
}

/// The page shown while connecting: host, a labelled three-step track
/// (Connect → Verify → Shell), the server-key question and the logs.
/// Centred vertically; the logs scroll inside a 200 px region (CN-2..CN-5).
fn connection_card(ui: &mut egui::Ui, s: &mut crate::app::Session, icon: Option<egui::TextureId>, prompt: Option<&(String, String, Option<String>)>, acts: &mut Vec<Act>) {
    let failed = matches!(s.status, Status::Closed(_));
    let step = if s.log.iter().any(|l| l.starts_with("Authenticating")) || prompt.is_some() { 1 } else { 0 };
    let width = 440.0_f32.min(ui.available_width() - style::SP_48);
    // Centre vertically using last frame's measured height (CN-5).
    let h_id = ui.make_persistent_id("conn_card_h");
    let last_h: f32 = ui.ctx().data(|d| d.get_temp(h_id)).unwrap_or(360.0);
    let top = ((ui.available_height() - last_h) * 0.42).max(style::SP_48);
    let ack_id = ui.make_persistent_id(("conn_key_ack", s.address.as_str()));
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(top);
        ui.vertical_centered(|ui| {
            let inner = ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover());
                    match icon {
                        Some(t) => crate::host_icons::paint_tile(ui.painter(), r, t, style::R_MD, style::bg_overlay()),
                        None => style::icon_badge(ui.painter(), r.center(), 20.0, style::ACCENT_FILL, Icon::Server),
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = style::SP_2;
                        ui.label(RichText::new(&s.title).sb().size(style::TS_TITLE).color(style::TEXT_PRIMARY));
                        ui.label(RichText::new(format!("ssh {}", s.address)).font(style::mono(style::TS_SMALL)).color(style::TEXT_TERTIARY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if btn(Kind::Ghost, if s.show_logs { "Hide logs" } else { "Show logs" }).icon(Icon::List).small().ui(ui).clicked() {
                            s.show_logs = !s.show_logs;
                        }
                    });
                });
                ui.add_space(style::SP_20);
                // Progress track with labels (CN-2).
                let (r, _) = ui.allocate_exact_size(vec2(width, 44.0), egui::Sense::hover());
                let p = ui.painter();
                let xs = [r.left() + 28.0, r.center().x, r.right() - 28.0];
                let y = r.top() + 12.0;
                let done_col = if failed { style::DANGER_FG } else { style::ACCENT_FG };
                p.line_segment([pos2(xs[0], y), pos2(xs[2], y)], Stroke::new(2.0, style::border_default()));
                p.line_segment([pos2(xs[0], y), pos2(xs[step], y)], Stroke::new(2.0, done_col));
                let labels = ["Connect", "Verify", "Shell"];
                for (i, (x, icon)) in xs.iter().zip([Icon::Lightning, Icon::Shield, Icon::Terminal]).enumerate() {
                    let on = i <= step;
                    let c = pos2(*x, y);
                    if i == step && !failed {
                        p.circle_filled(c, 15.0, done_col.gamma_multiply(0.2));
                    }
                    p.circle_filled(c, 11.0, if on { done_col } else { style::bg_elevated() });
                    if !on {
                        p.circle_stroke(c, 11.0, Stroke::new(1.0, style::border_default()));
                    }
                    style::paint_icon(p, Rect::from_center_size(c, vec2(12.0, 12.0)), icon, if on { style::TEXT_ON_FILL } else { style::TEXT_TERTIARY });
                    let lc = if i == step { style::TEXT_PRIMARY } else if on { style::TEXT_SECONDARY } else { style::TEXT_TERTIARY };
                    p.text(pos2(*x, y + 18.0), egui::Align2::CENTER_TOP, labels[i], style::ui_font(style::TS_MICRO), lc);
                }
                ui.add_space(style::SP_16);
                if let Some((alg, fp, previous)) = prompt {
                    let fp_box = |ui: &mut egui::Ui, label: &str, fp: &str, tone: Color32| {
                        ui.label(RichText::new(label).size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                        ui.add_space(style::SP_4);
                        // Mono on bg.input, no wrapping, with a copy button (CN-3).
                        egui::Frame::new()
                            .fill(style::bg_input())
                            .stroke(style::stroke_subtle())
                            .corner_radius(CornerRadius::same(style::R_SM))
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let copy_w = 32.0;
                                    egui::ScrollArea::horizontal().id_salt(label).max_width(ui.available_width() - copy_w).show(ui, |ui| {
                                        ui.add(egui::Label::new(RichText::new(fp.trim_start_matches("SHA256:")).font(style::mono(style::TS_SMALL)).color(tone)).extend());
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if style::icon_btn(ui, Icon::Copy, "Copy fingerprint").clicked() {
                                            ui.ctx().copy_text(fp.to_string());
                                        }
                                    });
                                });
                            });
                    };
                    if let Some(prev) = previous {
                        // Key changed: a framed danger callout with both fingerprints (CN-4).
                        style::callout_frame(style::Tone::Danger).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                style::icon(ui, Icon::Warning, 16.0, style::DANGER_FG);
                                ui.label(RichText::new("The server's key has changed").sb().size(style::TS_TITLE).color(style::DANGER_FG));
                            });
                            ui.add_space(style::SP_4);
                            ui.add(egui::Label::new(RichText::new("Someone could be intercepting this connection. Only continue if you changed the server's key yourself.").color(style::TEXT_PRIMARY)).wrap());
                        });
                        ui.add_space(style::SP_12);
                        fp_box(ui, "Saved key (SHA256)", prev, style::TEXT_SECONDARY);
                        ui.add_space(style::SP_8);
                        fp_box(ui, &format!("New {alg} key (SHA256)"), fp, style::TEXT_PRIMARY);
                        ui.add_space(style::SP_12);
                        let mut ack: bool = ui.ctx().data(|d| d.get_temp(ack_id)).unwrap_or(false);
                        if style::toggle(ui, &mut ack, "I changed this server's key myself").changed() {
                            ui.ctx().data_mut(|d| d.insert_temp(ack_id, ack));
                        }
                        ui.add_space(style::SP_16);
                        ui.horizontal(|ui| {
                            if btn(Kind::Secondary, "Close").ui(ui).clicked() {
                                acts.push(Act::HostKey(None));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let r = ui.add_enabled_ui(ack, |ui| btn(Kind::Danger, "Replace key and continue").ui(ui)).inner;
                                if r.clicked() {
                                    acts.push(Act::HostKey(Some(true)));
                                }
                            });
                        });
                    } else {
                        ui.label(RichText::new("Is this the right server?").size(style::TS_PANEL).sb().color(style::TEXT_PRIMARY));
                        ui.add_space(style::SP_8);
                        ui.add(egui::Label::new(RichText::new(format!("This is the first time you're connecting to {}. Check the fingerprint matches the server before you trust it.", s.address)).color(style::TEXT_SECONDARY)).wrap());
                        ui.add_space(style::SP_12);
                        fp_box(ui, &format!("{alg} key fingerprint (SHA256)"), fp, style::TEXT_PRIMARY);
                        ui.add_space(style::SP_20);
                        ui.horizontal(|ui| {
                            if btn(Kind::Secondary, "Close").ui(ui).clicked() {
                                acts.push(Act::HostKey(None));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if btn(Kind::Primary, "Trust and continue").tip("Save the key to Known hosts and connect").ui(ui).clicked() {
                                    acts.push(Act::HostKey(Some(true)));
                                }
                                if btn(Kind::Ghost, "Connect once").tip("Connect this time without saving the key").ui(ui).clicked() {
                                    acts.push(Act::HostKey(Some(false)));
                                }
                            });
                        });
                    }
                } else if let Some((ap, answers)) = s.auth_prompt.as_mut() {
                    ui.label(RichText::new("The server asks").size(style::TS_PANEL).sb().color(style::TEXT_PRIMARY));
                    if !ap.instructions.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&ap.instructions).color(style::TEXT_TERTIARY)).wrap());
                    }
                    ui.add_space(style::SP_8);
                    let mut enter = false;
                    for (i, (q, echo)) in ap.prompts.iter().enumerate() {
                        ui.label(RichText::new(q).size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                        let r = ui.add(style::field(&mut answers[i], "").password(!*echo).desired_width(f32::INFINITY));
                        if i == 0 {
                            r.request_focus();
                        }
                        enter |= r.lost_focus() && ui.input(|inp| inp.key_pressed(Key::Enter));
                        ui.add_space(style::SP_4);
                    }
                    ui.add_space(style::SP_12);
                    ui.horizontal(|ui| {
                        if btn(Kind::Secondary, "Close").ui(ui).clicked() {
                            acts.push(Act::AuthAnswer(false));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(Kind::Primary, "Continue").ui(ui).clicked() || enter {
                                acts.push(Act::AuthAnswer(true));
                            }
                        });
                    });
                } else if let Status::Closed(msg) = &s.status {
                    ui.label(RichText::new("Couldn't connect").size(style::TS_PANEL).sb().color(style::TEXT_PRIMARY));
                    ui.add_space(style::SP_8);
                    style::callout_frame(style::Tone::Danger).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            style::icon(ui, Icon::Warning, 14.0, style::DANGER_FG);
                            ui.add(egui::Label::new(RichText::new(msg).color(style::TEXT_PRIMARY)).wrap());
                        });
                    });
                    ui.add_space(style::SP_16);
                    ui.horizontal(|ui| {
                        if btn(Kind::Secondary, "Close").ui(ui).clicked() {
                            acts.push(Act::Close);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(Kind::Primary, "Retry").icon(Icon::Refresh).ui(ui).clicked() {
                                acts.push(Act::Reconnect);
                            }
                            if btn(Kind::Secondary, "Edit host").icon(Icon::Edit).ui(ui).clicked() {
                                acts.push(Act::EditHost);
                            }
                        });
                    });
                } else {
                    let msg = if let Status::Connecting(m) = &s.status { m.clone() } else { String::new() };
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(msg).color(style::TEXT_PRIMARY));
                    });
                    ui.add_space(style::SP_12);
                    if btn(Kind::Secondary, "Cancel").ui(ui).clicked() {
                        acts.push(Act::Close);
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                }
                if s.show_logs {
                    ui.add_space(style::SP_16);
                    egui::Frame::new()
                        .fill(style::bg_input())
                        .stroke(style::stroke_subtle())
                        .corner_radius(CornerRadius::same(style::R_MD))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical().id_salt("conn_logs").max_height(200.0).stick_to_bottom(true).show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = style::SP_2;
                                for l in &s.log {
                                    ui.add(egui::Label::new(RichText::new(l).font(style::mono(style::TS_MICRO)).color(style::TEXT_TERTIARY)).wrap());
                                }
                            });
                        });
                }
            });
            let h = inner.response.rect.height();
            if (h - last_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(h_id, h));
                ui.ctx().request_repaint();
            }
        });
        ui.add_space(style::SP_32);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use crate::focus::Pane;

    #[test]
    fn ai_mode_sticks_while_agent_runs_and_when_clicking_terminal() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let mut s = Session::new(1, "srv".into(), None, "linux".into(), false, crate::app::dead_handle(), 100);
        s.status = Status::Connected;
        s.agent_mode = true;
        s.thinking = true;
        crate::ai_bar::focus_composer(&mut s);
        // Shell integration active, currently running a command (not at prompt).
        s.term.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07sleep 5\r\n\x1b]133;C\x07working...\r\n", 1.0);
        assert!(!s.term.at_prompt());

        let theme = term::theme_by_name(term::DEFAULT_THEME);
        let ai_settings = crate::vault::AiSettings::default();
        let info = crate::ai_panel::PanelInfo { model_loads: &Default::default(), id: 1, engine: "builtin", engine_name: "TermAI", ai: &ai_settings, mentions: &[] };
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));

        let step = |s: &mut Session, events: Vec<egui::Event>, t: f64| {
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                let keys = route_panes(&ctx, s, false, None);
                let env = crate::termview::TermEnv {
                    id: 1,
                    theme: &theme,
                    font_size: 14.0,
                    line_height: 1.2,
                    blink: false,
                    copy_on_select: false,
                    osc52_clipboard: false,
                    now: t,
                    snippets: &[],
                    host_blocks: None,
                    keys,
                    autocomplete: false,
                    descriptions: false,
                    shell: crate::cmdspec::Shell::Posix,
                    host_icon: None,
                    reconnect: None,
                };
                egui::CentralPanel::no_frame().show(ui, |ui| {
                    let (mut tacts, mut aacts) = (Vec::new(), Vec::new());
                    crate::termview::terminal_area(ui, s, &env, &info, &mut tacts, &mut aacts);
                });
            });
            out.textures_delta.clear();
        };
        let click_at = |p: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
            ]
        };
        let release_at = |p: egui::Pos2| {
            vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]
        };

        step(&mut s, vec![], 1.1);
        let term_pt = pos2(200.0, 120.0);

        // 1. Click in the terminal while the agent runs a command: stays in AI mode.
        step(&mut s, click_at(term_pt), 1.2);
        step(&mut s, release_at(term_pt), 1.25);
        assert!(s.term.view.ai_mode);
        assert_eq!(s.pane.active, Pane::Ai);

        // 2. Agent's command finishes and returns to prompt: must NOT flick to Shell.
        s.term.feed(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07", 1.3);
        assert!(s.term.at_prompt());
        step(&mut s, vec![], 1.35);
        step(&mut s, vec![], 1.4);
        assert!(s.term.view.ai_mode, "finishing an agent command must not flick back to Shell");
        assert_eq!(s.pane.active, Pane::Ai);

        // 3. Agent finishes (idle at prompt); clicking the terminal still keeps AI mode.
        s.thinking = false;
        step(&mut s, click_at(term_pt), 1.5);
        step(&mut s, release_at(term_pt), 1.55);
        step(&mut s, vec![], 1.6);
        assert!(s.term.view.ai_mode, "clicking the terminal at a prompt must not flick back to Shell");
        assert_eq!(s.pane.active, Pane::Ai);

        // 4. User program running (not busy, not at prompt): clicking terminal routes keys to
        //    terminal without flicking ai_mode to Shell; exiting back to prompt restores Pane::Ai.
        s.term.feed(b"vim\r\n\x1b]133;C\x07", 1.7);
        assert!(!s.term.at_prompt());
        step(&mut s, click_at(term_pt), 1.75);
        step(&mut s, release_at(term_pt), 1.8);
        assert!(s.term.view.ai_mode, "clicking a running program keeps the bar in AI mode");
        assert_eq!(s.pane.active, Pane::Terminal);
        s.term.feed(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07", 1.85);
        step(&mut s, vec![], 1.9);
        assert!(s.term.view.ai_mode, "program exit must not flick back to Shell");
        assert_eq!(s.pane.active, Pane::Ai);

        // 5. Explicit switch to Shell while an agent runs stays in Shell.
        s.thinking = true;
        crate::ai_bar::focus_shell(&mut s);
        step(&mut s, vec![], 2.0);
        assert!(!s.term.view.ai_mode);
        assert_eq!(s.pane.active, Pane::Terminal);
    }
}
