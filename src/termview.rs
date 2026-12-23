//! The session's terminal area, Warp-style: a quiet session toolbar, the terminal
//! (term.rs) whose one timeline interleaves command blocks with the AI's cards
//! (ai_timeline.rs), and the bottom bar — the one input for the shell and the AI
//! (Shell mode: the pinned editor; AI mode: ai_bar::composer) — plus inline Explain /
//! Fix it on failed blocks, the shell hooks for SSH hosts and nested shells, and the
//! terminal's context menu.

use eframe::egui::{self, pos2, vec2, Color32, Key, Modifiers, Rect, RichText, Sense};

use crate::ai_panel::PanelInfo;
use crate::app::{App, Session, Status};
use crate::style::{self as st, btn, Icon, Kind, RichExt};
use crate::term::{self, BlockAction};
use crate::workspace::Act;

/// Per-session view state (lives in `Terminal::view`).
#[derive(Default)]
pub struct ViewState {
    /// Pinned editor text.
    pub input: String,
    /// Commands run from the editor (newest last).
    pub history: Vec<String>,
    pub(crate) hist_idx: Option<usize>,
    draft: String,
    /// The bar is in AI mode (Ctrl+Space, `#` or the AI chip): it is the AI input.
    pub ai_mode: bool,
    /// Put the keyboard in the editor next frame.
    pub focus: bool,
    /// A dangerous suggestion waits for a second Enter / click.
    armed: bool,
    /// Height of the editor dock last frame (the grid scrolls above it).
    dock_h: f32,
    /// Shell hooks were typed into this session.
    pub bootstrap_sent: bool,
    /// When the hooks were typed in (the egui clock).
    pub bootstrap_at: f64,
    /// The hooks were typed in but no markers came back (not bash, zsh or fish): the
    /// session stays a plain terminal and they aren't typed in again on their own.
    pub blocks_failed: bool,
    /// When a queued first message started waiting for the blocks (threads.rs).
    pub queued_since: Option<f64>,
    /// Classic terminal view: no block chrome and no pinned editor, keys straight to the
    /// shell. The hooks stay on, so the AI still sees each command and its output.
    pub classic: bool,
    /// The hooks were typed into the nested shell this block opened (once per block).
    nested_tried: Option<u64>,
    /// Block under the pointer when the context menu opened.
    menu_block: Option<u64>,
    /// Demo/screenshot: draw this block as hovered.
    pub demo_hover: Option<u64>,
    /// Where the AI cards were drawn last frame (a press there keeps the keyboard where it is).
    pub card_rects: Vec<Rect>,
    /// Demo/screenshot: scroll back this many lines once the view has its size.
    pub demo_scroll: i32,
    /// Live completion for the shell input (completer.rs, complete_ui.rs).
    pub comp: crate::completer::Completer,
    /// The vault's hosts, for host completion (refreshed by the app with the recent folders).
    pub comp_hosts: Vec<crate::vault::Host>,
}

/// What the terminal area asks the app to do.
pub enum TAct {
    Send(Vec<u8>),
    Resize(u16, u16),
    Run { cmd: String, ai: bool },
    Insert(String),
    Explain(String),
    FixError(String),
    Block(u64, BlockAction),
    Copied,
    /// Terminal copied text via OSC 52 (shown with a distinct toast).
    Osc52Copied,
    Sftp,
    /// Save the session's full transcript to a file (threads::transcript).
    ExportTranscript,
    Reconnect,
    /// Reconnect ▾: at another address or on another host.
    ReconnectTo(crate::app::ReconnectTo),
    Close,
    NewSnippet,
    NewTab,
    Clear,
    EnableBlocks,
    /// Type the hooks into the shell a running command opened (ssh, su, sudo -i, …).
    EnableNestedBlocks,
    /// Blocks ⇄ classic terminal view.
    ToggleBlocks,
    HostBlocks(Option<bool>),
    AskAiSelection(String),
    SetTheme(String),
    /// Go to this folder (breadcrumb, recent folders): typed and run at the prompt.
    Cd(String),
    /// The shell reported a new folder (OSC 7): remember it for this host.
    CwdChanged(String),
    /// Load this host's recent folders (first frame of the session).
    LoadDirs,
}

/// Settings and data the terminal area needs (read from the vault before borrowing the session).
pub struct TermEnv<'a> {
    pub id: u64,
    pub theme: &'a term::Theme,
    pub font_size: f32,
    pub line_height: f32,
    pub blink: bool,
    pub copy_on_select: bool,
    /// Allow terminal applications to write to the system clipboard via OSC 52.
    pub osc52_clipboard: bool,
    pub now: f64,
    pub snippets: &'a [(String, String)],
    /// The host's "blocks" choice (see vault::Host::blocks).
    pub host_blocks: Option<bool>,
    /// The terminal is the active pane and no overlay is open: it may read keys.
    pub keys: bool,
    /// Settings › Terminal: live completions, with descriptions.
    pub autocomplete: bool,
    pub descriptions: bool,
    /// The shell the command line is for (completion, `cd` syntax).
    pub shell: crate::cmdspec::Shell,
    /// The host's custom icon file (host_icons.rs), shown in the header.
    pub host_icon: Option<String>,
    /// Reconnect ▾ (an SSH thread that is closed or paused).
    pub reconnect: Option<crate::threads_ui::ReconnectChoices>,
}

impl<'a> TermEnv<'a> {
    pub fn from_app(app: &App, id: u64, theme: &'a term::Theme, snippets: &'a [(String, String)], now: f64) -> Self {
        let st = &app.vault.settings;
        let sess = app.sessions.iter().find(|s| s.id == id);
        let host_blocks = sess.and_then(|s| s.host_id.as_ref()).and_then(|h| app.vault.hosts.iter().find(|x| &x.id == h)).and_then(|h| h.blocks);
        let shell = sess.map(|s| crate::completer::detect_shell(s.is_local, s.term.shell.as_deref(), &s.os_hint, &st.local_shell)).unwrap_or(crate::cmdspec::Shell::Posix);
        TermEnv {
            id,
            theme,
            font_size: st.font_size,
            line_height: st.line_height,
            blink: st.cursor_blink,
            copy_on_select: st.copy_on_select,
            osc52_clipboard: st.osc52_clipboard,
            now,
            snippets,
            host_blocks,
            keys: true,
            autocomplete: st.autocomplete,
            descriptions: st.complete_descriptions,
            shell,
            host_icon: sess.and_then(|s| s.host_id.as_deref()).and_then(|hid| app.vault.hosts.iter().find(|h| h.id == hid)).and_then(|h| h.icon.clone()),
            reconnect: sess
                .filter(|s| !s.is_local && (s.paused.is_some() || matches!(s.status, Status::Closed(_))))
                .and_then(|s| crate::threads_ui::ReconnectChoices::new(&app.vault.hosts, s.host_id.as_deref())),
        }
    }
}

pub fn editor_id(id: u64) -> egui::Id {
    egui::Id::unique(("term_editor", id))
}
pub fn terminal_id(id: u64) -> egui::Id {
    egui::Id::unique(("terminal", id))
}

// =====================================================================
// Session toolbar (ST-1…ST-4): 32 px, no fill or border, quiet icon group.
// =====================================================================

pub fn toolbar(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, acts: &mut Vec<TAct>) {
    // The thread's header: its name, then where it runs (host, status, folder).
    egui::Panel::top(("session_bar", env.id))
        .exact_size(40.0)
        .frame(egui::Frame::new().fill(env.theme.fill()).inner_margin(egui::Margin { left: 16, right: 8, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot, detail) = match &s.status {
                    Status::Connected => (st::SUCCESS, if s.is_local { "Local shell".to_string() } else { s.address.clone() }),
                    Status::Connecting(m) => (st::WARNING, m.clone()),
                    Status::Closed(m) => (st::DANGER_FG, m.clone()),
                    Status::Paused => (st::TEXT_TERTIARY, "Paused".to_string()),
                };
                let name = crate::threads::auto_title(s);
                let w = (ui.available_width() - 360.0).max(80.0);
                if let Some(n) = &name {
                    let f = st::sb(st::TS_BODY);
                    ui.label(RichText::new(st::elide(ui, n, f.clone(), w * 0.6)).font(f).color(st::TEXT_PRIMARY)).on_hover_text(n);
                    ui.add_space(4.0);
                }
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                if s.status == Status::Paused {
                    ui.painter().circle_stroke(r.center(), 3.0, egui::Stroke::new(1.2, dot));
                } else {
                    ui.painter().circle_filled(r.center(), 3.5, dot);
                }
                if let Some(t) = crate::host_icons::texture(ui.ctx(), env.host_icon.as_deref()) {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    crate::host_icons::paint_tile(ui.painter(), r, t, 4, st::bg_overlay());
                }
                let host_col = if name.is_some() { st::TEXT_SECONDARY } else { st::TEXT_PRIMARY };
                ui.label(RichText::new(&s.title).sb().size(if name.is_some() { st::TS_SMALL } else { st::TS_BODY }).color(host_col));
                let cwd = s.term.cwd.as_deref().map(short_path);
                let mut text = detail;
                if let Some(c) = cwd {
                    text = format!("{text}  ·  {c}");
                }
                let w = (ui.available_width() - 330.0).max(40.0);
                ui.label(RichText::new(st::elide(ui, &text, st::ui_font(st::TS_SMALL), w)).size(st::TS_SMALL).color(st::TEXT_TERTIARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let connecting = matches!(s.status, Status::Connecting(_));
                    if s.status == Status::Paused {
                        // Reconnect is in the paused banner under the header.
                    } else if matches!(s.status, Status::Closed(_)) {
                        crate::threads_ui::reconnect_button(ui, s.id, true, env.reconnect.as_ref(), |to| acts.push(to.map_or(TAct::Reconnect, TAct::ReconnectTo)));
                    } else if connecting {
                        // While connecting only cancelling makes sense (CN-1/CO-3).
                        if btn(Kind::Ghost, "Cancel").icon(Icon::Close).small().tip("Stop connecting and close this tab (Ctrl+Shift+W)").ui(ui).clicked() {
                            acts.push(TAct::Close);
                        }
                    } else if small_icon(ui, Icon::Logout, "Disconnect and pause this thread (Ctrl+Shift+W)").clicked() {
                        acts.push(TAct::Close);
                    }
                    if !s.is_local && s.status == Status::Connected && small_icon(ui, Icon::Folder, "Browse files with SFTP (Ctrl+Shift+S)").clicked() {
                        acts.push(TAct::Sftp);
                    }
                    if small_icon(ui, Icon::Download, "Export transcript: the conversation, tool calls, errors and terminal output as a Markdown file (/export)").clicked() {
                        acts.push(TAct::ExportTranscript);
                    }
                    let find_tip = if cfg!(target_os = "macos") { "Find in output (Cmd+F)" } else { "Find in output (Ctrl+Shift+F)" };
                    if !connecting && small_icon(ui, Icon::Search, find_tip).clicked() {
                        s.term.open_search();
                    }
                    themes_button(ui, env, acts);
                    if let Some(sel) = s.term.selection_text().filter(|_| !connecting) {
                        // Only with a selection (ST-3).
                        if btn(Kind::Ghost, "Explain").small().tip("Explain the selected text with AI (Ctrl+Shift+E)").ui(ui).clicked() {
                            acts.push(TAct::Explain(sel));
                        }
                    }
                    ui.add_space(6.0);
                    blocks_indicator(ui, s, env, acts);
                });
            });
        });
}

/// Whether the terminal shows blocks: hooks on (or being typed in) and not the classic view.
pub fn blocks_shown(s: &Session) -> bool {
    (s.term.integration || s.term.view.bootstrap_sent) && !s.term.view.classic
}

/// Blocks are the default on every SSH host: the hooks are typed in once the first
/// prompt settles, unless the host is set not to use them or they were tried here and
/// no markers came back (an old Windows console that drops them, a shell that isn't
/// bash, zsh, fish, PowerShell or cmd). Local shells start with them.
/// The Terminal switch only changes the view; it doesn't take the hooks out.
pub fn wants_blocks(s: &Session, host_blocks: Option<bool>) -> bool {
    !s.is_local && host_blocks != Some(false) && !s.term.view.blocks_failed
}

/// The shell of a remote Windows host, from its prompt (or the host's OS): None for a
/// POSIX shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WinShell {
    Cmd,
    PowerShell,
}

fn remote_windows(s: &Session) -> Option<WinShell> {
    let last = s.term.recent_text(2);
    let line = last.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if windows_prompt(line) {
        return Some(if line.starts_with("PS ") { WinShell::PowerShell } else { WinShell::Cmd });
    }
    // Windows' OpenSSH server starts cmd unless its DefaultShell says otherwise.
    s.os_hint.to_lowercase().contains("windows").then_some(WinShell::Cmd)
}

/// A cmd or PowerShell prompt: "PS C:\x>", "C:\x>", or the "user@HOST C:\x>" that
/// Windows' OpenSSH server gives cmd.
pub(crate) fn windows_prompt(line: &str) -> bool {
    let line = line.trim_end();
    if !line.ends_with('>') || line.ends_with(">>") {
        return false;
    }
    if line.starts_with("PS ") {
        return true;
    }
    line.as_bytes().windows(3).any(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && w[2] == b'\\')
}

/// Whether blocks are still being set up in this session (the hooks are due, or typed
/// in and their first marker hasn't come back): what waits for them (the first message
/// of a new thread) holds on until this is false.
pub fn blocks_pending(s: &Session, host_blocks: Option<bool>) -> bool {
    s.status == Status::Connected && !s.term.integration && wants_blocks(s, host_blocks)
}

/// Blocks ⇄ classic terminal (also Ctrl+Shift+B). Blocks without the hooks types them
/// in first; Terminal only changes the view. Right-click: the host's setting.
fn blocks_indicator(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, acts: &mut Vec<TAct>) {
    if s.status != Status::Connected || s.handoff {
        return;
    }
    // Right to left: the options chevron, then the switch.
    let has_options = !s.is_local || s.term.integration;
    let more = has_options.then(|| small_icon(ui, Icon::ChevronDown, "Blocks options"));
    let mut on = blocks_shown(s);
    let before = on;
    let label = if on && !s.term.integration { "Enabling…" } else { "Blocks" };
    ui.scope(|ui| {
        st::segmented(ui, &mut on, &[(false, Some(Icon::Terminal), "Terminal"), (true, Some(Icon::List), label)]);
    })
    .response
    .on_hover_text("Blocks: each command is its own block, typed in a pinned editor.\nTerminal: a plain terminal, keys straight to the shell.\nCtrl+Shift+B switches.");
    if on != before {
        acts.push(TAct::ToggleBlocks);
    }
    let Some(r) = more else { return };
    st::dropdown_menu(&r, |ui| {
        st::menu_header(ui, "Blocks");
        if !s.is_local {
            let on = env.host_blocks != Some(false);
            if st::menu_item(ui, Some(if on { Icon::Check } else { Icon::Lightning }), "Use blocks on this host", "", false).clicked() {
                acts.push(TAct::HostBlocks(if on { Some(false) } else { None }));
                ui.close();
            }
        }
        if s.term.integration && st::menu_item(ui, Some(Icon::Trash), "Clear blocks", "Ctrl+L", false).clicked() {
            acts.push(TAct::Clear);
            ui.close();
        }
    });
}

/// A 24 px ghost icon button.
fn small_icon(ui: &mut egui::Ui, i: Icon, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let t = st::hover_t(ui, &resp);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect, st::R_SM, st::BG_HOVER.gamma_multiply(t));
    }
    let col = if t > 0.5 { st::TEXT_PRIMARY } else { st::TEXT_TERTIARY };
    st::paint_icon(p, Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), i, col);
    st::focus_ring(ui, &resp, rect, st::R_SM);
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The terminal theme picker (palette icon in the toolbar): swatches in a popover.
fn themes_button(ui: &mut egui::Ui, env: &TermEnv, acts: &mut Vec<TAct>) {
    let r = small_icon(ui, Icon::Palette, "Terminal theme");
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(demo_open_id("themes"))).unwrap_or(false) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
    }
    egui::Popup::menu(&r).frame(st::menu_frame()).gap(4.0).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.set_width(300.0);
        st::menu_header(ui, "Terminal theme");
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
                for t in term::themes_slice() {
                    let sel = env.theme.name == t.name;
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
                    theme_swatch(ui.painter(), rect, t, sel, resp.hovered());
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acts.push(TAct::SetTheme(t.name.to_string()));
                    }
                    ui.add_space(6.0);
                }
            });
        });
    });
}

fn theme_swatch(p: &egui::Painter, rect: Rect, t: &term::Theme, sel: bool, hov: bool) {
    p.rect_filled(rect, egui::CornerRadius::same(st::R_MD), t.bg);
    let stroke = if sel {
        egui::Stroke::new(2.0, st::ACCENT_FG)
    } else if hov {
        st::stroke_strong()
    } else {
        st::stroke_default()
    };
    p.rect_stroke(rect, egui::CornerRadius::same(st::R_MD), stroke, egui::StrokeKind::Inside);
    p.text(rect.left_top() + vec2(12.0, 10.0), egui::Align2::LEFT_TOP, "$ ls -la", st::mono(st::TS_SMALL), t.fg);
    p.text(rect.right_top() + vec2(-12.0, 10.0), egui::Align2::RIGHT_TOP, t.name, st::sb(st::TS_SMALL), t.fg.gamma_multiply(0.85));
    for i in 0..8 {
        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(12.0 + i as f32 * 16.0, 33.0), vec2(12.0, 10.0)), egui::CornerRadius::same(3), t.ansi[(i % 7) + 1]);
    }
    if sel {
        let c = pos2(rect.right() - 18.0, rect.bottom() - 14.0);
        p.circle_filled(c, 8.0, st::ACCENT_FILL);
        st::paint_icon(p, Rect::from_center_size(c, vec2(10.0, 10.0)), Icon::Check, st::TEXT_ON_FILL);
    }
}

/// Demo/screenshot flags that open a popover on the first frame it is drawn.
pub(crate) fn demo_open_id(what: &str) -> egui::Id {
    egui::Id::unique(("termai_demo_open", what.to_string()))
}

/// "/home/me/x" → "~/x" is left to the shell; just keep the last parts of long paths.
fn short_path(p: &str) -> String {
    let parts: Vec<&str> = p.split(['/', '\\']).filter(|x| !x.is_empty()).collect();
    if parts.len() > 3 {
        format!("…/{}", parts[parts.len() - 2..].join("/"))
    } else {
        p.to_string()
    }
}

// =====================================================================
// Terminal area: the timeline (blocks and AI cards) + the bottom bar.
// =====================================================================

/// Consumes the terminal find shortcut: Ctrl+Shift+F everywhere, plus Cmd+F on macOS.
/// Plain Ctrl+F is intentionally NOT consumed so shells (readline/fish/zsh) keep forward-char.
pub(crate) fn consume_search_shortcut(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::F)
            || (cfg!(target_os = "macos") && i.consume_key(Modifiers::COMMAND, Key::F))
    })
}

/// The terminal at full height — its timeline interleaves shell blocks with the AI's
/// cards (ai_timeline.rs) — and the bottom bar over its foot.
pub fn terminal_area(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, info: &PanelInfo, acts: &mut Vec<TAct>, aacts: &mut Vec<Act>) {
    let ctx = ui.ctx().clone();
    let id = env.id;
    let full = ui.available_rect_before_wrap();
    let term_id = terminal_id(id);
    let ed_id = editor_id(id);
    let alt = s.term.parser.screen().alternate_screen();
    // The classic view has no pinned editor: keys go straight to the shell's own prompt.
    let at_prompt = s.term.at_prompt() && s.status == Status::Connected && !s.term.view.classic;
    let ai_bar = s.term.view.ai_mode;
    let show_dock = ai_bar || crate::ai_bar::busy(s) || crate::ai_bar::pending_approval(s).is_some() || s.cred.is_some() || (!alt && (at_prompt || s.suggestion.is_some() || s.bar_thinking || (s.error_hint.is_some() && !s.term.integration)));
    // The shell editor shows in Shell mode at a prompt; typing in the terminal then goes to it.
    let keys_to_editor = !alt && at_prompt;
    let editor_on = keys_to_editor && !ai_bar;
    if !show_dock {
        s.term.view.dock_h = 0.0;
    }
    let dock_h = s.term.view.dock_h;
    let (term_rect, reserve) = if alt && show_dock {
        // Full-screen programs keep all their rows: the bar sits under them.
        (full.with_max_y(full.bottom() - dock_h), 0.0)
    } else {
        (full, dock_h)
    };
    s.pane_rects.0 = Some(if show_dock { full.with_max_y((full.bottom() - dock_h).max(full.top())) } else { full });
    if !env.keys {
        // Not the active pane (or an overlay is open): the terminal and its editor let go
        // of the keyboard, so nothing typed reaches the shell.
        ctx.memory_mut(|m| {
            for i in [term_id, ed_id] {
                m.surrender_focus(i);
            }
        });
    } else if ctx.memory(|m| m.focused().is_none()) && !ctx.any_popup_open() && !s.term.search_open {
        ctx.memory_mut(|m| m.request_focus(if editor_on { ed_id } else { term_id }));
    }
    if env.keys && consume_search_shortcut(&ctx) {
        s.term.open_search();
    }
    // Shell hooks on every SSH host (wants_blocks): once the first prompt has settled
    // (a prompt that doesn't look like a shell's gets longer, in case it is still
    // printing). No markers back in 8 s: not a shell that can have blocks.
    if blocks_pending(s, env.host_blocks) {
        if !s.term.view.bootstrap_sent {
            let last = s.term.recent_text(2);
            let line = last.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
            let settle = if crate::app::is_shell_prompt(line) { 0.8 } else { 2.5 };
            // Never typed into a command the AI is running (it would read them as input).
            let ai_running = s.agent.as_ref().is_some_and(|a| a.running.is_some() || a.capturing.is_some());
            if s.term.last_output > 0.0 && env.now - s.term.last_output > settle && !ai_running {
                acts.push(TAct::EnableBlocks);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        } else if env.now - s.term.view.bootstrap_at > 8.0 {
            s.term.view.bootstrap_sent = false;
            s.term.view.blocks_failed = true;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
    }
    // Recent folders per host: loaded once, and every new folder (OSC 7) is a visit.
    if !s.term.view.comp.recent_loaded {
        s.term.view.comp.recent_loaded = true;
        acts.push(TAct::LoadDirs);
    }
    if s.term.cwd != s.term.view.comp.last_cwd {
        s.term.view.comp.last_cwd = s.term.cwd.clone();
        if let Some(c) = s.term.cwd.clone() {
            acts.push(TAct::CwdChanged(c));
        }
    }
    // Coding agents run their commands in the shell's current folder (OSC 7).
    if let Some(c) = s.acp.as_ref() {
        c.set_shell_cwd(s.term.cwd.clone());
    }
    if let Some((_, t)) = s.term.hide_from {
        if env.now - t > 4.0 {
            s.term.hide_from = None;
        }
    }

    // The AI's cards: built and sized before the terminal lays out its rows.
    let rh = term::row_height(&ctx, env.font_size, env.line_height);
    let segs = crate::ai_timeline::prepare(ui, s, info, term_rect, rh);
    if s.term.view.demo_scroll != 0 && ctx.cumulative_frame_nr() >= 3 {
        let n = std::mem::take(&mut s.term.view.demo_scroll);
        s.term.scroll_lines(n);
    }
    let waiting = crate::ai_bar::pending_approval(s).is_some();
    let cred_waits = s.cred.is_some();
    let error_hint = s.error_hint.clone();
    let opts = term::ViewOpts {
        theme: env.theme,
        font_size: env.font_size,
        line_height: env.line_height,
        blink: env.blink,
        now: env.now,
        reserve_bottom: reserve,
        hide_live_prompt: at_prompt,
        keys_to_editor,
        error_hint: error_hint.as_deref(),
        force_hover: s.term.view.demo_hover,
        active: env.keys,
        osc52_clipboard: env.osc52_clipboard,
        attention: if cred_waits {
            Some("Password needed  ·  Jump to it")
        } else {
            waiting.then_some("AI needs you  ·  Jump to the approval")
        },
        ai: s.term.view.ai_mode,
        remote_block: s.remote.as_ref().and_then(|r| r.block()),
    };
    crate::zoom::note_terminal(&ctx, term_rect);
    let out = s.term.show(ui, term_id, term_rect, &opts);
    if !out.send.is_empty() {
        acts.push(TAct::Send(out.send));
    }
    if let Some((c, r)) = out.resized {
        acts.push(TAct::Resize(c, r));
    }
    if out.copied {
        acts.push(TAct::Copied);
    }
    if out.osc52_copied {
        acts.push(TAct::Osc52Copied);
    }
    if let Some(t) = out.selection_finished {
        // The PRIMARY selection on X11 / Wayland (middle-click paste); nothing elsewhere.
        ctx.send_cmd(egui::OutputCommand::TextSelectionSettled(t.clone()));
        if env.copy_on_select {
            ctx.copy_text(t);
            acts.push(TAct::Copied);
        }
    }
    if let Some((b, a)) = out.block_action {
        acts.push(TAct::Block(b, a));
    }
    if out.focus_editor && !ai_bar {
        // Typing in the terminal at a prompt goes to the shell editor (Shell mode only).
        s.term.view.input.push_str(&out.typed);
        s.term.view.focus = true;
    }
    // Enter in the empty AI input approves what waits (read before the cards draw).
    let enter_approve = crate::ai_bar::enter_approves(&ctx, s);
    crate::ai_timeline::paint(ui, s, info, &segs, &out.cards, out.clip.unwrap_or(term_rect), enter_approve, aacts);
    if let Some(resp) = out.response.as_ref() {
        let allow_menu = !s.term.mouse_reporting() || ui.input(|i| i.modifiers.shift);
        if allow_menu {
            if resp.secondary_clicked() {
                s.term.view.menu_block = out.hovered_block.or(s.term.blocks.iter().rev().find(|b| b.finished).map(|b| b.id));
            }
            context_menu(resp, s, acts);
        }
    }
    if let Status::Connecting(m) = &s.status {
        // A quiet status pill instead of text over the grid (TE-11).
        let g = ui.painter().layout_no_wrap(m.clone(), st::ui_font(st::TS_SMALL), st::TEXT_SECONDARY);
        let pill = Rect::from_center_size(pos2(term_rect.center().x, term_rect.top() + 28.0), vec2(g.size().x + 44.0, 28.0));
        let p = ui.painter();
        p.rect_filled(pill, 14.0, st::bg_popup());
        p.rect_stroke(pill, 14.0, st::stroke_default(), egui::StrokeKind::Inside);
        let sp = Rect::from_center_size(pos2(pill.left() + 16.0, pill.center().y), vec2(12.0, 12.0));
        ui.put(sp, egui::Spinner::new().size(12.0).color(st::TEXT_TERTIARY));
        ui.painter().galley(pos2(pill.left() + 30.0, pill.center().y - g.size().y / 2.0), g, st::TEXT_SECONDARY);
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    nested_blocks(&ctx, s, env, acts);
    let dock_rect = if show_dock { Some(dock(ui, s, env, info, full, editor_on, at_prompt, acts, aacts)) } else { None };
    // The AI pane: the bar while it is in AI mode.
    s.pane_rects.1 = if s.term.view.ai_mode { dock_rect } else { None };
}

/// A command opened another shell (ssh, su, sudo -i, docker exec) that prints no
/// markers: in the blocks view its hooks are typed in too, once its prompt has settled
/// (once per command; the plain terminal view leaves it alone).
fn nested_blocks(ctx: &egui::Context, s: &mut Session, env: &TermEnv, acts: &mut Vec<TAct>) {
    if !blocks_shown(s) {
        return;
    }
    let Some(b) = s.term.running_block() else { return };
    let (bid, started) = (b.id, b.started_at.unwrap_or(env.now));
    if !crate::shell_integration::opens_nested_shell(&b.command) || s.term.view.nested_tried == Some(bid) || s.term.last_mark_at > started + 0.01 {
        return;
    }
    // Never typed into a command the AI is running (it would read them as input).
    if s.agent.as_ref().is_some_and(|a| a.running.is_some() || a.capturing.is_some()) || s.acp_shell.is_some() {
        return;
    }
    let last = s.term.recent_text(3);
    let line = last.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    if !crate::app::is_shell_prompt(line) || windows_prompt(line) {
        // Still logging in (password, banner) or not a POSIX shell: output wakes us again.
        return;
    }
    if env.now - started < 1.0 || env.now - s.term.last_output < 0.5 {
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        return;
    }
    s.term.view.nested_tried = Some(bid);
    acts.push(TAct::EnableNestedBlocks);
}

fn context_menu(resp: &egui::Response, s: &mut Session, acts: &mut Vec<TAct>) {
    let sel = s.term.selection_text();
    let block = s.term.view.menu_block;
    let integration = s.term.integration;
    let local = s.is_local;
    st::context_menu(resp, |ui| {
        if let Some(t) = &sel {
            if st::menu_item(ui, Some(Icon::Copy), "Copy", "Ctrl+Shift+C", false).clicked() {
                ui.ctx().copy_text(t.clone());
                acts.push(TAct::Copied);
                ui.close();
            }
        }
        if st::menu_item(ui, Some(Icon::Insert), "Paste", "Ctrl+Shift+V", false).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.close();
        }
        if st::menu_item(ui, Some(Icon::Grid), "Select all", "", false).clicked() {
            s.term.select_all();
            ui.close();
        }
        let find_key = if cfg!(target_os = "macos") { "Cmd+F" } else { "Ctrl+Shift+F" };
        if st::menu_item(ui, Some(Icon::Search), "Find…", find_key, false).clicked() {
            s.term.open_search();
            ui.close();
        }
        if let Some(b) = block {
            st::menu_separator(ui);
            st::menu_header(ui, "Block");
            if st::menu_item(ui, Some(Icon::Copy), "Copy command", "", false).clicked() {
                acts.push(TAct::Block(b, BlockAction::CopyCommand));
                ui.close();
            }
            if st::menu_item(ui, Some(Icon::File), "Copy output", "", false).clicked() {
                acts.push(TAct::Block(b, BlockAction::CopyOutput));
                ui.close();
            }
            if st::menu_item(ui, Some(Icon::Refresh), "Run again", "", false).clicked() {
                acts.push(TAct::Block(b, BlockAction::Rerun));
                ui.close();
            }
        }
        st::menu_separator(ui);
        if let Some(t) = &sel {
            if st::menu_item(ui, Some(Icon::Chat), "Ask AI about selection", "", false).clicked() {
                acts.push(TAct::AskAiSelection(t.clone()));
                ui.close();
            }
        }
        if st::menu_item(ui, Some(Icon::Chat), "Explain output", "Ctrl+Shift+E", false).clicked() {
            match block {
                Some(b) => acts.push(TAct::Block(b, BlockAction::Explain)),
                None => acts.push(TAct::Explain(s.term.recent_text(30))),
            }
            ui.close();
        }
        st::menu_separator(ui);
        // Zoom: terminal font (Ctrl+Alt) on one compact row of the menu.
        {
            use crate::zoom::{request, Target, Zoom};
            if st::menu_item(ui, Some(Icon::ZoomIn), "Larger text", "Ctrl+Alt+=", false).clicked() {
                request(ui.ctx(), Zoom::In(Target::Term));
            }
            if st::menu_item(ui, Some(Icon::ZoomOut), "Smaller text", "Ctrl+Alt+-", false).clicked() {
                request(ui.ctx(), Zoom::Out(Target::Term));
            }
            if st::menu_item(ui, Some(Icon::Refresh), "Reset text size", "Ctrl+Alt+0", false).clicked() {
                request(ui.ctx(), Zoom::Reset(Target::Term));
                ui.close();
            }
        }
        st::menu_separator(ui);
        if st::menu_item(ui, Some(Icon::Trash), "Clear", "Ctrl+L", false).clicked() {
            acts.push(TAct::Clear);
            ui.close();
        }
        if !integration && !local && st::menu_item(ui, Some(Icon::Lightning), "Enable blocks", "", false).clicked() {
            acts.push(TAct::EnableBlocks);
            ui.close();
        }
        if st::menu_item(ui, Some(Icon::Plus), "New local tab", "Ctrl+Shift+T", false).clicked() {
            acts.push(TAct::NewTab);
            ui.close();
        }
    });
}

// =====================================================================
// The bottom bar (§4.5, EW-2, EW-3): one input for the shell and the AI.
// =====================================================================

/// Draws the bar at the bottom of `full` (rows above it: error line, a suggested
/// command); returns its rectangle.
#[allow(clippy::too_many_arguments)]
fn dock(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, info: &PanelInfo, full: Rect, editor_on: bool, at_prompt: bool, acts: &mut Vec<TAct>, aacts: &mut Vec<Act>) -> Rect {
    let ed_id = editor_id(env.id);
    let prev_h = if s.term.view.dock_h > 0.0 { s.term.view.dock_h } else { 64.0 };
    let area = Rect::from_min_max(pos2(full.left(), full.bottom() - prev_h), full.max);
    let default_theme = env.theme.tokens();
    let input_bg = if default_theme { st::bg_input() } else { st::mix(env.theme.bg, Color32::BLACK, 0.15) };
    // Backdrop so the grid doesn't show through.
    ui.painter().rect_filled(area, 0.0, env.theme.fill());
    let ai = s.term.view.ai_mode;
    let used = ui
        .scope_builder(egui::UiBuilder::new().max_rect(area.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            // A full-screen program hides the timeline: the credential card sits here.
            if s.term.parser.screen().alternate_screen() {
                let sid = s.id;
                if let Some(c) = s.cred.as_deref_mut() {
                    egui::Frame::new()
                        .fill(st::bg_surface())
                        .corner_radius(st::R_MD)
                        .stroke(egui::Stroke::new(1.0, st::mix(st::border_default(), st::ACCENT_FG, 0.5)))
                        .inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 10 })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().min(crate::ai_timeline::COLUMN_MAX));
                            crate::cred_ui::card(ui, sid, c, true, aacts);
                        });
                }
            }
            if !ai {
                // Error line when there are no blocks to attach it to (EW-1 fallback).
                if let (Some(err), false) = (s.error_hint.clone(), s.term.integration) {
                    error_row(ui, &err, s, acts);
                }
                // `/cmd`: one suggested command (Run · Insert · Explain).
                if s.bar_thinking {
                    dock_row_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(12.0).color(st::TEXT_TERTIARY));
                            ui.label(RichText::new("Finding a command…").size(st::TS_SMALL).color(st::TEXT_SECONDARY));
                        });
                    });
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                } else if let Some(sug) = s.suggestion.clone() {
                    suggestion_row(ui, s, &sug, editor_on, acts);
                }
            }
            if ai {
                crate::ai_bar::composer(ui, s, info, input_bg, aacts);
            } else if editor_on {
                editor(ui, s, env, input_bg, at_prompt, acts, aacts);
            } else {
                // A command runs while the AI works or waits: just the bar's top line.
                bar_frame(input_bg, st::border_default()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    bar_strip(ui, s, false, "typing goes to the running program", None, aacts);
                });
            }
            ui.add_space(8.0);
        })
        .response
        .rect;
    let h = used.height().ceil();
    if (h - s.term.view.dock_h).abs() > 0.5 {
        s.term.view.dock_h = h;
        ui.ctx().request_repaint();
    }
    if s.term.view.focus && env.keys {
        s.term.view.focus = false;
        ui.ctx().memory_mut(|m| m.request_focus(ed_id));
    }
    Rect::from_min_max(pos2(full.left(), full.bottom() - h), full.max)
}

/// The bar's frame (both modes).
fn bar_frame(fill: Color32, stroke: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).corner_radius(st::R_MD).stroke(egui::Stroke::new(1.0, stroke)).inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 8 })
}

/// The bar's top line (both modes): what the AI is doing while it works (else host and
/// folder in Shell mode, or what the AI sees in AI mode), then New chat and ⋯ (AI
/// mode), Snippets (Shell mode) and the Shell / AI switch.
pub(crate) fn bar_strip(ui: &mut egui::Ui, s: &mut Session, ai: bool, text: &str, snippets: Option<(&[(String, String)], &mut Vec<TAct>)>, aacts: &mut Vec<Act>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let right = if ai { 250.0 } else { 160.0 };
        let w = (ui.available_width() - right).max(60.0);
        let mut go = None;
        if !crate::ai_bar::bar_status(ui, s, w, aacts) {
            st::icon(ui, if ai { Icon::Sparkle } else { Icon::Terminal }, 12.0, if ai { st::AI_FG } else { st::TEXT_TERTIARY });
            if !ai && snippets.is_some() && s.term.cwd.is_some() {
                // Shell input: host · clickable folder breadcrumb ▾ · then `text`.
                let start = ui.cursor().left();
                let title = st::elide(ui, &s.title, st::ui_font(st::TS_MICRO), (w * 0.3).max(60.0));
                ui.label(RichText::new(title).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
                ui.label(RichText::new("·").size(st::TS_MICRO).color(st::TEXT_DISABLED));
                let left = w - (ui.cursor().left() - start);
                go = crate::complete_ui::crumbs(ui, s, left * 0.75);
                if !text.is_empty() {
                    let left = w - (ui.cursor().left() - start);
                    ui.label(RichText::new(st::elide(ui, &format!("·  {text}"), st::ui_font(st::TS_MICRO), left.max(20.0))).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
                }
            } else {
                ui.label(RichText::new(st::elide(ui, text, st::ui_font(st::TS_MICRO), w)).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if mode_chip(ui, "AI", Some(Icon::Sparkle), ai, st::AI_FG).on_hover_text("Ask the AI (Ctrl+Space, or start with #)").clicked() && !ai {
                crate::ai_bar::focus_composer(s);
            }
            if mode_chip(ui, "Shell", None, !ai, st::TEXT_PRIMARY).on_hover_text("Type shell commands (Ctrl+Space)").clicked() && ai {
                crate::ai_bar::focus_shell(s);
            }
            if let Some((list, acts)) = snippets {
                ui.add_space(4.0);
                snippets_button(ui, list, acts);
                if let Some(p) = go.take() {
                    acts.push(TAct::Cd(p));
                }
            }
            if ai {
                ui.add_space(4.0);
                crate::ai_bar::conversation_menu(ui, s, aacts);
            }
        });
    });
}

/// Snippets (from the vault) in a popover from the bar: Insert puts one in the editor,
/// Run runs it.
fn snippets_button(ui: &mut egui::Ui, snippets: &[(String, String)], acts: &mut Vec<TAct>) {
    let r = mode_chip(ui, "Snippets", Some(Icon::Braces), false, st::TEXT_PRIMARY).on_hover_text("Snippets: your saved commands");
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(demo_open_id("snippets"))).unwrap_or(false) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
    }
    egui::Popup::menu(&r).frame(st::menu_frame()).gap(6.0).align(egui::RectAlign::TOP_END).show(|ui| {
        ui.set_width(360.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        st::menu_header(ui, "Snippets");
        if snippets.is_empty() {
            st::empty_state(ui, Icon::Braces, "Create snippets from your commands", "Store your most used commands to reuse them in one click.");
        }
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = st::SP_2;
            for (label, script) in snippets {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                if resp.hovered() || ui.rect_contains_pointer(rect) {
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(st::R_SM), st::BG_HOVER);
                }
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if btn(Kind::Ghost, "").icon(Icon::Play).small().tip("Run").ui(&mut child).clicked() {
                    acts.push(TAct::Run { cmd: script.clone(), ai: false });
                    ui.close();
                }
                if btn(Kind::Ghost, "").icon(Icon::Insert).small().tip("Put it in the input without running").ui(&mut child).clicked() {
                    acts.push(TAct::Insert(script.clone()));
                    ui.close();
                }
                let text_w = (child.available_width() - 8.0).max(40.0);
                let p = ui.painter();
                let x = rect.left() + 10.0;
                p.text(pos2(x, rect.top() + 13.0), egui::Align2::LEFT_CENTER, st::elide(ui, label, st::sb(st::TS_SMALL), text_w), st::sb(st::TS_SMALL), st::TEXT_PRIMARY);
                let first = script.lines().next().unwrap_or("");
                p.text(pos2(x, rect.top() + 29.0), egui::Align2::LEFT_CENTER, st::elide(ui, first, st::mono(st::TS_MICRO), text_w), st::mono(st::TS_MICRO), st::TEXT_TERTIARY);
            }
        });
        st::menu_separator(ui);
        if st::menu_item(ui, Some(Icon::Plus), "New snippet…", "", false).clicked() {
            acts.push(TAct::NewSnippet);
            ui.close();
        }
    });
}

/// The neutral row above the editor (AI suggestion, "finding a command", error line).
fn dock_row_frame() -> egui::Frame {
    egui::Frame::new().fill(st::bg_surface()).corner_radius(st::R_MD).stroke(st::stroke_subtle()).inner_margin(egui::Margin { left: 12, right: 6, top: 6, bottom: 8 })
}

fn error_row(ui: &mut egui::Ui, err: &str, s: &mut Session, acts: &mut Vec<TAct>) {
    dock_row_frame().inner_margin(egui::Margin { left: 12, right: 6, top: 4, bottom: 4 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 160.0).max(60.0);
            ui.label(RichText::new(st::elide(ui, err, st::ui_font(st::TS_SMALL), w)).size(st::TS_SMALL).color(st::DANGER_FG));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if small_icon(ui, Icon::Close, "Dismiss").clicked() {
                    s.error_hint = None;
                }
                if btn(Kind::Ghost, "Fix").small().tip("Let the agent find the cause and fix it").ui(ui).clicked() {
                    acts.push(TAct::FixError(err.to_string()));
                }
                if btn(Kind::Ghost, "Explain").small().tip("Explain this error with AI").ui(ui).clicked() {
                    acts.push(TAct::Explain(s.term.recent_text(25)));
                }
            });
        });
    });
}

/// The AI's suggested command as a neutral preview row: the command, Run · Insert ·
/// Explain, and below it what it was for (or its risk) and the key hints.
fn suggestion_row(ui: &mut egui::Ui, s: &mut Session, sug: &crate::app::Suggestion, editor_on: bool, acts: &mut Vec<TAct>) {
    let danger = crate::danger::assess(&sug.command);
    let needs_confirm = danger.as_ref().map(|d| d.severity.needs_confirm()).unwrap_or(false);
    let armed = s.term.view.armed;
    dock_row_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 230.0).max(80.0);
            let job = highlight(&sug.command, st::TS_TERM - 1.0, w);
            ui.add(egui::Label::new(job).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if small_icon(ui, Icon::Close, "Dismiss (Esc)").clicked() {
                    s.suggestion = None;
                    s.term.view.armed = false;
                }
                if btn(Kind::Ghost, "Explain").small().ui(ui).clicked() {
                    acts.push(TAct::Explain(sug.command.clone()));
                }
                if btn(Kind::Ghost, "Insert").small().tip("Put it in the input to edit (Tab)").ui(ui).clicked() {
                    acts.push(TAct::Insert(sug.command.clone()));
                }
                let (kind, label) = match (needs_confirm, armed) {
                    (true, true) => (Kind::Danger, "Confirm run"),
                    (true, false) => (Kind::DangerText, "Run"),
                    _ => (Kind::Primary, "Run"),
                };
                if btn(kind, label).small().tip(if needs_confirm { "Destructive: click again to run" } else { "Run it (Enter)" }).ui(ui).clicked() {
                    if needs_confirm && !armed {
                        s.term.view.armed = true;
                    } else {
                        acts.push(TAct::Run { cmd: sug.command.clone(), ai: true });
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some(d) = &danger {
                let (text, col) = crate::ai_panel::risk_text(d);
                ui.label(RichText::new(text).size(st::TS_SMALL).color(col)).on_hover_text(crate::danger::CAPTION);
            } else if !sug.prompt.is_empty() {
                ui.label(RichText::new(format!("for “{}”", sug.prompt)).size(st::TS_SMALL).color(st::TEXT_TERTIARY));
            }
            if editor_on {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(6.0);
                    hint(ui, "Esc", "dismiss");
                    hint(ui, "Tab", "insert");
                    hint(ui, "Enter", if needs_confirm && !armed { "run (asks again)" } else { "run" });
                });
            }
        });
    });
}

fn hint(ui: &mut egui::Ui, key: &str, what: &str) {
    ui.label(RichText::new(what).size(st::TS_MICRO).color(st::TEXT_TERTIARY));
    st::kbd(ui, key);
    ui.add_space(6.0);
}

/// The bar in Shell mode: the pinned shell editor (history, ghost text, risk label).
/// Starting a line with `#` moves it to the bar's AI mode.
fn editor(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, input_bg: Color32, at_prompt: bool, acts: &mut Vec<TAct>, aacts: &mut Vec<Act>) {
    let ed_id = editor_id(env.id);
    let focused = env.keys && ui.ctx().memory(|m| m.has_focus(ed_id));
    // The editor follows the terminal's font size (the zoom range keeps it sane).
    let size = crate::zoom::clamp_font(env.font_size);

    // Keys the editor handles itself (before the TextEdit sees them).
    if focused {
        let single = !s.term.view.input.contains('\n');
        // The completion list was open last frame: Tab / → / ↑ ↓ / Esc / click go to it.
        let list_open = env.autocomplete && s.term.view.comp.open;
        let at_end = crate::complete_ui::caret_at_end(ui.ctx(), ed_id, &s.term.view.input);
        let consume = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        let right = at_end && (list_open || ghost(&s.term.view.history, &s.term.view.input).is_some()) && consume(Modifiers::NONE, Key::ArrowRight);
        let enter = consume(Modifiers::NONE, Key::Enter);
        let up = single && consume(Modifiers::NONE, Key::ArrowUp);
        let down = single && consume(Modifiers::NONE, Key::ArrowDown);
        let tab = consume(Modifiers::NONE, Key::Tab);
        let esc = consume(Modifiers::NONE, Key::Escape);
        let clear = consume(Modifiers::CTRL, Key::L);
        let eof = s.term.view.input.is_empty() && consume(Modifiers::CTRL, Key::D);
        let interrupt = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) && !has_text_selection(ui, ed_id) && !term::label_selected(ui.ctx());
        let v = &mut s.term.view;
        if interrupt {
            if v.input.is_empty() {
                acts.push(TAct::Send(vec![0x03]));
            } else {
                v.input.clear();
                v.hist_idx = None;
            }
        }
        if eof {
            acts.push(TAct::Send(vec![0x04]));
        }
        if clear {
            acts.push(TAct::Clear);
        }
        if esc {
            if list_open {
                v.comp.dismiss();
            } else if s.suggestion.is_some() {
                s.suggestion = None;
                v.armed = false;
            } else {
                v.input.clear();
                v.hist_idx = None;
            }
        }
        if tab {
            if list_open {
                let sel = v.comp.sel;
                crate::complete_ui::accept(ui.ctx(), ed_id, v, sel);
            } else if let Some(sug) = s.suggestion.take() {
                v.input = sug.command;
                v.armed = false;
                v.comp.quiet = true;
                set_cursor_end(ui, ed_id, &v.input);
            } else if let Some(g) = ghost(&v.history, &v.input) {
                v.input.push_str(&g);
                set_cursor_end(ui, ed_id, &v.input);
            } else if env.autocomplete && !v.input.trim().is_empty() && !v.comp.result.items.is_empty() {
                // Closed (Esc) or not offered on its own: Tab takes the best one.
                crate::complete_ui::accept(ui.ctx(), ed_id, v, 0);
            }
        }
        if right {
            if list_open {
                let sel = v.comp.sel;
                crate::complete_ui::accept(ui.ctx(), ed_id, v, sel);
            } else if let Some(g) = ghost(&v.history, &v.input) {
                v.input.push_str(&g);
                set_cursor_end(ui, ed_id, &v.input);
            }
        }
        if up || down {
            if list_open && !v.input.is_empty() {
                v.comp.step(up);
            } else {
                history_step(v, up);
                // A recalled command doesn't open the list until it's edited.
                v.comp.quiet = true;
                set_cursor_end(ui, ed_id, &v.input);
            }
        }
        if enter {
            let text = v.input.trim().to_string();
            if text.is_empty() {
                if let Some(sug) = s.suggestion.clone() {
                    let confirm = crate::danger::assess(&sug.command).map(|d| d.severity.needs_confirm()).unwrap_or(false);
                    if confirm && !v.armed {
                        v.armed = true;
                    } else {
                        acts.push(TAct::Run { cmd: sug.command, ai: true });
                    }
                } else if at_prompt {
                    acts.push(TAct::Send(b"\r".to_vec()));
                }
            } else if at_prompt {
                v.input.clear();
                v.hist_idx = None;
                acts.push(TAct::Run { cmd: text, ai: false });
            } else {
                // Not at a prompt (no shell integration): type it into the running program.
                v.input.clear();
                acts.push(TAct::Insert(text));
            }
        }
    }

    let danger = crate::danger::assess(&s.term.view.input);
    let stroke_col = if danger.as_ref().map(|d| d.severity.needs_confirm()).unwrap_or(false) {
        st::DANGER_FG.gamma_multiply(0.45)
    } else if focused {
        st::border_strong()
    } else {
        st::border_default()
    };
    let resp = bar_frame(input_bg, stroke_col).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        // Context strip: host · folder breadcrumb (and a risky command's label), then the switches.
        let mut extra: Vec<String> = vec![];
        if !at_prompt {
            extra.push("typing goes to the running program".into());
        }
        if let Some(d) = &danger {
            extra.push(format!("{}: {}", d.severity.label().to_lowercase(), d.reason));
        }
        let ctx_text = if s.term.cwd.is_some() {
            extra.join("  ·  ")
        } else {
            std::iter::once(s.title.clone()).chain(extra).collect::<Vec<_>>().join("  ·  ")
        };
        bar_strip(ui, s, false, &ctx_text, Some((env.snippets, acts)), aacts);
        let hint_text = "Type a command  ·  Shift+Enter new line  ·  ↑ history  ·  # or Ctrl+Space asks the AI";
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| ui.painter().layout_job(highlight(buf.as_str(), size, wrap));
        let te = egui::TextEdit::multiline(&mut s.term.view.input)
            .id(ed_id)
            .frame(egui::Frame::NONE)
            .font(st::mono(size))
            .hint_text(RichText::new(hint_text).font(st::mono(size)).color(st::TEXT_DISABLED))
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .lock_focus(true)
            .margin(vec2(0.0, 2.0))
            .layouter(&mut layouter);
        let out = te.show(ui);
        (out.response, out.galley, out.galley_pos, out.cursor_range.map(|r| r.primary.index.0))
    });
    let (te_resp, galley, galley_pos, caret) = resp.inner;
    if te_resp.changed() {
        s.term.view.armed = false;
        s.term.view.comp.quiet = false;
        // `#` asks the AI: the rest of the line moves to the bar's AI input.
        if let Some(rest) = s.term.view.input.strip_prefix('#') {
            let rest = rest.trim_start().to_string();
            s.term.view.input.clear();
            s.term.view.hist_idx = None;
            if !rest.is_empty() {
                s.chat_input = rest;
            }
            crate::ai_bar::focus_composer(s);
        }
    }
    // Live completion above the bar, and the ghost text (complete_ui.rs).
    let focused = env.keys && te_resp.has_focus();
    let geom = crate::complete_ui::EditorGeom { galley, galley_pos, frame: resp.response.rect, caret, font_size: size };
    crate::complete_ui::after_edit(ui, s, env, &geom, focused, ed_id);
}

pub(crate) fn mode_chip(ui: &mut egui::Ui, text: &str, icon: Option<Icon>, on: bool, tint: Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), st::sb(st::TS_MICRO), st::TEXT_SECONDARY);
    let iw = if icon.is_some() { 14.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0 + iw, 20.0), Sense::click());
    let t = st::hover_t(ui, &resp);
    let p = ui.painter();
    if on {
        p.rect_filled(rect, st::R_XS, if tint == st::AI_FG { st::ai_soft_bg() } else { st::BG_ACTIVE });
    } else if t > 0.0 {
        p.rect_filled(rect, st::R_XS, st::BG_HOVER.gamma_multiply(t));
    }
    let col = if on { tint } else { st::TEXT_TERTIARY };
    let mut x = rect.left() + 7.0;
    if let Some(i) = icon {
        st::paint_icon(p, Rect::from_min_size(pos2(x, rect.center().y - 5.5), vec2(11.0, 11.0)), i, col);
        x += iw;
    }
    p.galley_with_override_text_color(pos2(x, rect.center().y - g.size().y / 2.0), g, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn has_text_selection(ui: &egui::Ui, id: egui::Id) -> bool {
    egui::TextEdit::load_state(ui.ctx(), id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| r.primary != r.secondary)
        .unwrap_or(false)
}

fn set_cursor_end(ui: &egui::Ui, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
        let end = egui::text::CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ui.ctx(), id);
    }
}

fn history_step(v: &mut ViewState, up: bool) {
    if v.history.is_empty() {
        return;
    }
    let n = v.history.len();
    match (v.hist_idx, up) {
        (None, true) => {
            v.draft = v.input.clone();
            v.hist_idx = Some(n - 1);
        }
        (Some(i), true) => v.hist_idx = Some(i.saturating_sub(1)),
        (Some(i), false) if i + 1 < n => v.hist_idx = Some(i + 1),
        (Some(_), false) => {
            v.hist_idx = None;
            v.input = std::mem::take(&mut v.draft);
            return;
        }
        (None, false) => return,
    }
    if let Some(i) = v.hist_idx {
        v.input = v.history[i].clone();
    }
}

/// The rest of the newest history entry that starts with `input` (fish-style ghost text).
pub(crate) fn history_ghost(history: &[String], input: &str) -> Option<String> {
    ghost(history, input)
}

fn ghost(history: &[String], input: &str) -> Option<String> {
    if input.trim().is_empty() || input.contains('\n') {
        return None;
    }
    history.iter().rev().find(|h| h.starts_with(input) && h.len() > input.len()).map(|h| h[input.len()..].to_string())
}

/// The pinned editor's highlighting: the same restrained shell palette as the
/// chat's code blocks (`style::SYN_*`).
pub fn highlight(text: &str, size: f32, wrap: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let font = st::mono(size);
    for (r, c) in crate::ai_panel::shell_spans(text) {
        if r.start < r.end {
            job.append(&text[r], 0.0, egui::text::TextFormat::simple(font.clone(), c));
        }
    }
    job
}

// =====================================================================
// Applying the actions.
// =====================================================================

impl App {
    pub(crate) fn apply_term_acts(&mut self, id: u64, acts: Vec<TAct>, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        for a in acts {
            match a {
                TAct::Send(b) => {
                    if let Some(s) = self.session_mut(id) {
                        s.term.last_input = now;
                    }
                    self.send_to(id, b)
                }
                TAct::Resize(c, r) => {
                    if let Some(s) = self.session_mut(id) {
                        let _ = s.handle.cmd.send(crate::session::SessionCmd::Resize(c, r));
                    }
                }
                TAct::Run { cmd, ai } => {
                    if let Some(s) = self.session_mut(id) {
                        s.suggestion = None;
                        s.term.view.armed = false;
                        s.term.view.ai_mode = false;
                        s.pane.active = crate::focus::Pane::Terminal;
                        s.term.next_is_ai = ai;
                        s.term.last_input = now;
                        if s.term.at_prompt() {
                            s.term.submitted = Some(now);
                        }
                        let v = &mut s.term.view;
                        if !cmd.trim().is_empty() && v.history.last() != Some(&cmd) {
                            v.history.push(cmd.clone());
                            if v.history.len() > 500 {
                                v.history.remove(0);
                            }
                        }
                        v.hist_idx = None;
                    }
                    self.run_command(id, &cmd);
                    ctx.memory_mut(|m| m.request_focus(terminal_id(id)));
                }
                TAct::Insert(cmd) => {
                    // Into the bar's shell editor (Shell mode) when the shell is at a prompt.
                    let to_editor = self.session_mut(id).map(|s| {
                        s.suggestion = None;
                        crate::ai_bar::focus_shell(s);
                        s.term.at_prompt()
                    });
                    if to_editor == Some(true) {
                        if let Some(s) = self.session_mut(id) {
                            s.term.view.input = cmd;
                            s.term.view.comp.quiet = true;
                        }
                    } else {
                        self.send_to(id, cmd.into_bytes());
                        ctx.memory_mut(|m| m.request_focus(terminal_id(id)));
                    }
                }
                TAct::Explain(t) => self.explain(id, t, ctx),
                TAct::FixError(err) => {
                    let c = self.session_mut(id).map(|s| s.term.recent_text(25)).unwrap_or_default();
                    self.fix_with_agent(id, format!("The last command failed with: {err}\n\nRecent terminal output:\n```\n{}\n```", c.trim()), ctx);
                }
                TAct::AskAiSelection(t) => {
                    if let Some(s) = self.session_mut(id) {
                        crate::ai_bar::open_conversation(s);
                        s.agent_mode = false;
                        s.chat_input = format!("About this:\n```\n{}\n```\n", t.trim());
                    }
                }
                TAct::Block(bid, act) => self.block_action(id, bid, act, ctx),
                TAct::SetTheme(name) => self.set_session_theme(id, name, ctx),
                TAct::Copied => self.toast(ctx, "Copied to the clipboard"),
                TAct::Osc52Copied => self.toast(ctx, "Terminal copied to clipboard (OSC 52)"),
                TAct::Sftp => self.open_sftp(id, ctx),
                TAct::ExportTranscript => self.export_session_transcript(id, ctx),
                TAct::Reconnect => self.reconnect(id, ctx),
                TAct::ReconnectTo(to) => self.reconnect_to(id, to, ctx),
                TAct::Close => self.close_session(id),
                TAct::NewSnippet => {
                    self.active = crate::app::Active::Vault;
                    self.page = crate::app::Page::Snippets;
                    self.snippet_editor = Some((crate::vault::Snippet::default(), true));
                }
                TAct::NewTab => {
                    self.open_local(ctx);
                }
                TAct::Clear => {
                    let at_prompt = self.session_mut(id).map(|s| {
                        s.term.clear_view();
                        s.error_hint = None;
                        s.term.at_prompt()
                    });
                    if at_prompt == Some(true) {
                        // Ask the shell to redraw its prompt at the top.
                        self.send_to(id, vec![0x0c]);
                    }
                }
                TAct::EnableBlocks => self.enable_blocks(id, now, false),
                TAct::EnableNestedBlocks => self.enable_blocks(id, now, true),
                TAct::ToggleBlocks => self.toggle_blocks(ctx, id, now),
                TAct::Cd(path) => {
                    let local_shell = self.vault.settings.local_shell.clone();
                    let Some(s) = self.session_mut(id) else { continue };
                    if !s.term.at_prompt() {
                        continue;
                    }
                    let shell = crate::completer::detect_shell(s.is_local, s.term.shell.as_deref(), &s.os_hint, &local_shell);
                    let cmd = crate::complete_ui::cd_command(&path, shell);
                    // Run it, but keep it out of the input's history.
                    let n = s.term.view.history.len();
                    self.apply_term_acts(id, vec![TAct::Run { cmd, ai: false }], ctx);
                    if let Some(s) = self.session_mut(id) {
                        s.term.view.history.truncate(n);
                    }
                }
                TAct::CwdChanged(path) => {
                    let key = self.dirs_key(id);
                    let list = self.vault.dirs.entry(key).or_default();
                    crate::complete::visit(list, &path, crate::vault::now_secs());
                    let list = list.clone();
                    let hosts = self.vault.hosts.clone();
                    if let Some(s) = self.session_mut(id) {
                        s.term.view.comp.set_context(list);
                        s.term.view.comp_hosts = hosts;
                    }
                    self.mark_dirty(ctx);
                }
                TAct::LoadDirs => {
                    let key = self.dirs_key(id);
                    let list = self.vault.dirs.get(&key).cloned().unwrap_or_default();
                    let hosts = self.vault.hosts.clone();
                    if let Some(s) = self.session_mut(id) {
                        s.term.view.comp.set_context(list);
                        s.term.view.comp_hosts = hosts;
                    }
                }
                TAct::HostBlocks(v) => {
                    let host = self.session_mut(id).and_then(|s| s.host_id.clone());
                    if let Some(h) = host.and_then(|h| self.vault.hosts.iter_mut().find(|x| x.id == h)) {
                        h.blocks = v;
                    }
                    self.mark_dirty(ctx);
                    match v {
                        Some(false) => {
                            // This session goes to the plain terminal too (the hooks already
                            // in it stay, so the AI still sees each command end).
                            if let Some(s) = self.session_mut(id) {
                                s.term.view.classic = true;
                            }
                            self.toast(ctx, "This host opens as a plain terminal from now on");
                        }
                        _ => {
                            let on = self.session_mut(id).map(|s| {
                                s.term.view.classic = false;
                                s.term.view.blocks_failed = false;
                                s.term.integration || s.term.view.bootstrap_sent
                            });
                            if on == Some(false) {
                                self.enable_blocks(id, now, false);
                            }
                            self.toast(ctx, "This host opens with blocks again");
                        }
                    }
                }
            }
        }
    }

    /// Where a session's recent folders are kept: its host's id, or "local".
    fn dirs_key(&self, id: u64) -> String {
        self.sessions.iter().find(|s| s.id == id).and_then(|s| s.host_id.clone()).unwrap_or_else(|| "local".into())
    }

    /// Blocks ⇄ classic terminal (the header's switch, Ctrl+Shift+B). Blocks on a shell
    /// without the hooks types them in.
    pub(crate) fn toggle_blocks(&mut self, ctx: &egui::Context, id: u64, now: f64) {
        let Some(s) = self.session_mut(id) else { return };
        if s.handoff {
            return;
        }
        if blocks_shown(s) {
            // The plain terminal is a Shell-mode view: the AI bar goes with it (only
            // the AI's own work — a running agent, an approval, a password — still shows).
            s.term.view.classic = true;
            s.term.view.ai_mode = false;
            s.chat_focus = false;
            s.pane.active = crate::focus::Pane::Terminal;
            crate::workspace::hand_over_focus(ctx, s, crate::focus::Pane::Terminal);
            ctx.memory_mut(|m| m.request_focus(terminal_id(id)));
            return;
        }
        s.term.view.classic = false;
        if !s.term.integration && !s.term.view.bootstrap_sent && s.status == Status::Connected {
            self.enable_blocks(id, now, false);
        }
    }

    /// Types the shell hooks into this session (with a leading space, out of view).
    /// `nested`: into a POSIX shell a running command opened (ssh from a local
    /// PowerShell still gets the POSIX line).
    fn enable_blocks(&mut self, id: u64, now: f64, nested: bool) {
        let Some(s) = self.session_mut(id) else { return };
        // A handed-over console program (cmd, a .bat, …) takes no shell hooks.
        if s.handoff {
            return;
        }
        let (_, col) = s.term.parser.screen().cursor_position();
        let win = if nested || s.is_local { None } else { remote_windows(s) };
        let lines: Vec<String> = if let Some(w) = win {
            // A Windows host over SSH: its own shell's hooks, typed in (the hooks file is
            // on this PC). cmd's take two lines.
            match w {
                WinShell::PowerShell => vec![crate::shell_integration::pwsh_bootstrap_line(col, s.term.cols)],
                WinShell::Cmd => crate::shell_integration::cmd_bootstrap_lines(),
            }
        } else if !nested && (s.term.shell.as_deref() == Some("pwsh") || (s.is_local && cfg!(windows))) {
            // A local PowerShell started with its own arguments: load the hooks file,
            // then move up over the echoed line and clear it.
            let Some(p) = crate::shell_integration::write_hook_file("termai.ps1", crate::shell_integration::PS_HOOKS) else { return };
            let escaped = crate::shell_integration::ps_single_quote(&p.display().to_string());
            vec![format!(" . '{escaped}'; [Console]::Write(\"$([char]27)[1A`r$([char]27)[J\")")]
        } else {
            vec![crate::shell_integration::bootstrap_line(col, s.term.cols)]
        };
        s.term.view.bootstrap_sent = true;
        s.term.view.bootstrap_at = now;
        s.term.view.blocks_failed = false;
        s.term.hide_from = Some((s.term.cursor_abs(), now));
        let mut b = Vec::new();
        for line in lines {
            b.extend_from_slice(line.as_bytes());
            b.push(b'\r');
        }
        let _ = s.handle.cmd.send(crate::session::SessionCmd::Data(b));
    }

    /// Fix on a failed command: the agent (Agent mode) gets it as a goal, finds the
    /// cause and fixes it, asking before each command as the permissions say.
    /// (Explain stays a chat answer.)
    fn fix_with_agent(&mut self, id: u64, failure: String, ctx: &egui::Context) {
        let Some(s) = self.session_mut(id) else { return };
        s.error_hint = None;
        crate::ai_bar::open_conversation(s);
        s.agent_mode = true;
        self.send_chat(id, format!("{failure}\n\nFind out why it failed and fix it, then check that it works."), ctx);
    }

    fn block_action(&mut self, id: u64, bid: u64, act: BlockAction, ctx: &egui::Context) {
        let Some(s) = self.session_mut(id) else { return };
        let Some(b) = s.term.blocks.iter().find(|b| b.id == bid).cloned() else { return };
        match act {
            BlockAction::CopyCommand => {
                ctx.copy_text(b.command.clone());
                self.toast(ctx, "Command copied");
            }
            BlockAction::CopyOutput => {
                let out = s.term.block_output(bid);
                ctx.copy_text(out);
                self.toast(ctx, "Output copied");
            }
            BlockAction::AskAi => {
                let c = s.term.block_context(bid, crate::vault::CONTEXT_MAX_CHARS);
                crate::ai_bar::open_conversation(s);
                s.agent_mode = false;
                s.chat_input = format!("About this command:\n```\n{c}\n```\n");
            }
            BlockAction::Rerun => {
                let cmd = b.command.clone();
                self.apply_term_acts(id, vec![TAct::Run { cmd, ai: false }], ctx);
            }
            BlockAction::Explain => {
                let c = s.term.block_context(bid, crate::vault::CONTEXT_MAX_CHARS);
                self.explain(id, c, ctx);
            }
            BlockAction::Fix => {
                let c = s.term.block_context(bid, crate::vault::CONTEXT_MAX_CHARS);
                if let Some(b) = s.term.blocks.iter_mut().find(|b| b.id == bid) {
                    b.dismissed = true;
                }
                self.fix_with_agent(id, format!("This command failed:\n```\n{c}\n```"), ctx);
            }
            BlockAction::ToggleRaw => {
                if let Some(b) = s.term.blocks.iter_mut().find(|b| b.id == bid) {
                    b.raw = !b.raw;
                }
            }
            BlockAction::Dismiss => {
                s.error_hint = None;
                if let Some(b) = s.term.blocks.iter_mut().find(|b| b.id == bid) {
                    b.dismissed = true;
                }
            }
        }
    }
}

// =====================================================================
// Demo (--demo session): sample blocks so screenshots show the Warp look.
// =====================================================================

/// Feeds the demo session: MOTD, three finished blocks (one failed), and the shell
/// waiting at its prompt with the pinned editor. TERMAI_DEMO_TERM=hover|ai|plain
/// picks variants for screenshots.
pub fn demo_session(s: &mut Session) {
    let variant = std::env::var("TERMAI_DEMO_TERM").unwrap_or_default();
    let p = "\x1b]133;A\x07\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ \x1b]133;B\x07";
    let cwd = "\x1b]7;file://web-01/home/deploy\x07";
    let t = &mut s.term;
    if variant == "plain" {
        let out = "Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)\r\n\r\n\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ sudo systemctl restart nginx\r\nJob for nginx.service failed because the control process exited with error code.\r\nSee \"systemctl status nginx.service\" and \"journalctl -xeu nginx.service\" for details.\r\n\x1b[1;32mdeploy@web-01\x1b[0m:\x1b[1;34m~\x1b[0m$ ";
        t.feed(out.as_bytes(), 0.0);
        s.error_hint = Some("Job for nginx.service failed because the control process exited with error code.".into());
        return;
    }
    t.feed(b"Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)\r\n\r\n  System load:  0.42               Processes:             141\r\n  Usage of /:   87.3% of 38.58GB   Users logged in:       1\r\n  Memory usage: 61%                IPv4 address for eth0: 10.0.1.11\r\n\r\n", 0.0);
    let run = |t: &mut term::Terminal, cmd: &str, out: &str, code: i32, t0: f64, secs: f64| {
        t.feed(format!("{cwd}{p}").as_bytes(), t0);
        t.feed(format!("{cmd}\r\n\x1b]133;C\x07").as_bytes(), t0 + 0.5);
        t.feed(format!("{out}\x1b]133;D;{code}\x07").as_bytes(), t0 + 0.5 + secs);
    };
    if variant == "docker" {
        // Table output, compose's symbols and a box-drawn table (blockfmt.rs, box drawing).
        run(
            t,
            "sudo docker ps -a",
            "CONTAINER ID   IMAGE                          COMMAND                  CREATED       STATUS                         PORTS                                                                          NAMES\r\n9f1c2ab3d4e5   gitlab/gitlab-ce:17.6.1-ce.0   \"/assets/wrapper\"        2 hours ago   Up 2 hours (healthy)           0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:2222->22/tcp, [::]:2222->22/tcp   gitlab\r\n4b7e0c1d2f3a   jellyfin/jellyfin:latest       \"/jellyfin/jellyfin\"     3 days ago    Up 3 days (health: starting)   0.0.0.0:8096->8096/tcp                                                         jellyfin\r\n0f9e8d7c6b5a   postgres:16                    \"docker-entrypoint.s…\"   5 days ago    Exited (1) 5 days ago                                                                                         db\r\n",
            0,
            1.0,
            0.21,
        );
        run(
            t,
            "sudo docker compose up -d",
            "[+] Running 3/3\r\n \x1b[32m✔\x1b[0m Network gitlab_default  \x1b[32mCreated\x1b[0m   0.1s\r\n \x1b[32m✔\x1b[0m Container gitlab        \x1b[32mStarted\x1b[0m   1.4s\r\n ⠿ Container runner        Starting  0.9s\r\n",
            0,
            3.0,
            1.6,
        );
        run(
            t,
            "duf --only local",
            "╭──────────────────────────────────────────────────────╮\r\n│ 1 local device                                       │\r\n├────────────┬────────┬───────┬───────┬────────────────┤\r\n│ MOUNTED ON │   SIZE │  USED │ AVAIL │ USE%           │\r\n├────────────┼────────┼───────┼───────┼────────────────┤\r\n│ /          │  38.6G │ 33.7G │  4.9G │ \x1b[33m████████████▒░\x1b[0m │\r\n╰────────────┴────────┴───────┴───────┴────────────────╯\r\n",
            0,
            5.0,
            0.05,
        );
        t.feed(format!("{cwd}{p}").as_bytes(), 9.0);
        t.view.input = "docker logs -f gitlab".into();
        return;
    }
    run(t, "df -h /", "Filesystem      Size  Used Avail Use% Mounted on\r\n/dev/sda1        39G   34G  5.0G  87% /\r\n", 0, 1.0, 0.04);
    run(
        t,
        "git -C /srv/app pull --ff-only",
        "remote: Enumerating objects: 12, done.\r\nUpdating 4f1c2ab..9e0d7c3\r\nFast-forward\r\n src/server.ts   | 14 \x1b[32m++++++++\x1b[31m------\x1b[0m\r\n nginx/app.conf  |  2 \x1b[32m+\x1b[31m-\x1b[0m\r\n 2 files changed, 9 insertions(+), 7 deletions(-)\r\n",
        0,
        3.0,
        1.84,
    );
    // Two commands the AI ran: they fold to one header row each.
    let mut net = String::from("lo               UNKNOWN        127.0.0.1/8 ::1/128\r\neth0             UP             10.0.1.11/24 fe80::5054:ff:fe12:3456/64\r\ndocker0          DOWN           172.17.0.1/16\r\ndefault via 10.0.1.1 dev eth0 proto dhcp src 10.0.1.11 metric 100\r\n10.0.1.0/24 dev eth0 proto kernel scope link src 10.0.1.11\r\n172.17.0.0/16 dev docker0 proto kernel scope link src 172.17.0.1 linkdown\r\nStatus: active\r\nLogging: on (low)\r\nDefault: deny (incoming), allow (outgoing), disabled (routed)\r\n\r\nTo                         Action      From\r\n--                         ------      ----\r\n22/tcp                     ALLOW IN    Anywhere\r\n80,443/tcp                 ALLOW IN    Anywhere\r\n\r\ntable inet filter {\r\n");
    for (chain, hook) in [("input", "input"), ("forward", "forward"), ("output", "output")] {
        net.push_str(&format!("\tchain {chain} {{\r\n\t\ttype filter hook {hook} priority filter; policy accept;\r\n\t\tct state established,related accept\r\n\t\tiif \"lo\" accept\r\n\t\ttcp dport {{ 22, 80, 443 }} accept\r\n\t\tcounter packets 0 bytes 0 drop\r\n\t}}\r\n"));
    }
    net.push_str("}\r\n");
    t.next_is_ai = true;
    run(t, "ip -br addr; ip route; sudo ufw status verbose; sudo nft list ruleset", &net, 0, 5.0, 0.42);
    if variant == "ai-running" {
        // An AI command still running: its header plus a live tail.
        t.next_is_ai = true;
        t.feed(format!("{cwd}{p}").as_bytes(), 6.0);
        t.feed(b"sudo apt-get install -y nginx-extras\r\n\x1b]133;C\x07", 6.5);
        for i in 1..=24 {
            t.feed(format!("Get:{i} http://archive.ubuntu.com/ubuntu noble/main amd64 libnginx-mod-{i} 1.24.0 [{} kB]\r\n", 20 + i * 3).as_bytes(), 7.0);
        }
        t.view.input = String::new();
        return;
    }
    t.next_is_ai = true;
    run(t, "sudo ss -tlnp | grep -E ':(80|443)\\b'", "LISTEN 0      511          0.0.0.0:80        0.0.0.0:*    users:((\"nginx\",pid=1123,fd=6))\r\n", 0, 6.5, 0.03);
    run(
        t,
        "sudo systemctl restart nginx",
        "Job for nginx.service failed because the control process exited with error code.\r\nSee \"systemctl status nginx.service\" and \"journalctl -xeu nginx.service\" for details.\r\n",
        1,
        8.0,
        0.31,
    );
    t.feed(format!("{cwd}{p}").as_bytes(), 9.0);
    s.error_hint = Some("Job for nginx.service failed because the control process exited with error code.".into());
    t.view.history = vec!["df -h /".into(), "git -C /srv/app pull --ff-only".into(), "sudo systemctl restart nginx".into(), "sudo nginx -t".into()];
    match variant.as_str() {
        "hover" => {
            t.view.demo_hover = t.blocks.get(1).map(|b| b.id);
            t.view.input = "sudo nginx -t && sudo systemctl reload nginx".into();
        }
        "ai" => {
            t.view.ai_mode = true;
            s.chat_input = "what is using my disk".into();
        }
        "danger" => {
            t.view.input = "sudo rm -rf /var/lib/docker".into();
        }
        "ai-hover" => {
            t.view.demo_hover = t.blocks.iter().find(|b| b.ai).map(|b| b.id);
            t.view.input = "sudo nginx -t".into();
        }
        "ai-expanded" => {
            if let Some(id) = t.blocks.iter().find(|b| b.ai).map(|b| b.id) {
                t.set_block_collapsed(id, false);
            }
            t.view.input = "sudo nginx -t".into();
        }
        _ => {
            t.view.input = "sudo nginx -t".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clicking a row of the completion list accepts it. Pressing on the list takes the
    /// keyboard focus from the editor (egui surrenders focus on a press elsewhere), and the
    /// list used to vanish before the click landed: it blinked and nothing happened.
    #[test]
    fn clicking_a_completion_row_accepts_it() {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        let mut s = Session::new(1, "t".into(), None, "linux".into(), false, crate::app::dead_handle(), 100);
        s.status = Status::Connected;
        s.term.view.input = "git ch".into();
        let theme = term::theme_by_name(term::DEFAULT_THEME);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));
        let frame = |s: &mut Session, events: Vec<egui::Event>, t: f64| {
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let env = TermEnv {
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
                        keys: true,
                        autocomplete: true,
                        descriptions: true,
                        shell: crate::cmdspec::Shell::Posix,
                        host_icon: None,
                        reconnect: None,
                    };
                    ui.add_space(500.0);
                    let (mut a, mut b) = (Vec::new(), Vec::new());
                    editor(ui, s, &env, st::bg_input(), true, &mut a, &mut b);
                });
            });
            out.textures_delta.clear();
        };
        ctx.memory_mut(|m| m.request_focus(editor_id(1)));
        // A few frames: focus lands, the list is computed past its debounce and drawn.
        for i in 0..6 {
            frame(&mut s, vec![], i as f64 * 0.2);
        }
        let rect = s.term.view.comp.rect.expect("the completion list is open");
        let first = s.term.view.comp.result.items.first().expect("an item").insert.clone();
        // The first row, just inside the list's frame.
        let at = pos2(rect.left() + 40.0, rect.top() + 4.0 + 13.0);
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&mut s, vec![egui::Event::PointerMoved(at)], 1.3);
        frame(&mut s, vec![press(true)], 1.4);
        frame(&mut s, vec![press(false)], 1.45);
        frame(&mut s, vec![], 1.5);
        assert!(s.term.view.input.starts_with(&format!("git {}", first.trim_end())), "input after click: {:?} (first item {:?})", s.term.view.input, first);
        assert!(ctx.memory(|m| m.has_focus(editor_id(1))), "the editor keeps the keyboard");
    }
    /// Blocks are the default on SSH hosts; only the host's "off" setting, a Windows
    /// shell or hooks that never answered keep a plain terminal. Ready once markers come.
    #[test]
    fn blocks_are_the_default_on_ssh_hosts() {
        let mut s = crate::app::Session::new(7, "box".into(), Some("h".into()), "linux".into(), false, crate::app::dead_handle(), 1000);
        s.status = Status::Connected;
        s.term.feed(b"me@box:~$ ", 1.0);
        assert!(wants_blocks(&s, None) && wants_blocks(&s, Some(true)));
        assert!(!wants_blocks(&s, Some(false)), "host set to a plain terminal");
        assert!(blocks_pending(&s, None));
        s.term.feed(b"\x1b]133;A\x07me@box:~$ \x1b]133;B\x07", 2.0);
        assert!(!blocks_pending(&s, None), "markers came back");
        assert!(blocks_shown(&s));
        s.term.view.classic = true;
        assert!(!blocks_shown(&s), "the Terminal switch is only the view");

        // Windows hosts get blocks too, with their own shell's hooks.
        let mut w = crate::app::Session::new(8, "win".into(), Some("w".into()), String::new(), false, crate::app::dead_handle(), 1000);
        w.status = Status::Connected;
        w.term.feed(b"PS C:\\Users\\me> ", 1.0);
        assert!(wants_blocks(&w, None), "remote PowerShell");
        assert_eq!(remote_windows(&w), Some(WinShell::PowerShell));
        let mut c = crate::app::Session::new(9, "cmd".into(), Some("c".into()), String::new(), false, crate::app::dead_handle(), 1000);
        c.term.feed(b"administrator@JELLYFIN C:\\Users\\Administrator>", 1.0);
        assert!(wants_blocks(&c, None), "remote cmd");
        assert_eq!(remote_windows(&c), Some(WinShell::Cmd));
        assert_eq!(remote_windows(&s), None, "bash");
        assert!(windows_prompt("C:\\Users\\me>") && !windows_prompt("me@box:~$") && !windows_prompt(">>"));
        let mut f = crate::app::Session::new(10, "router".into(), Some("r".into()), String::new(), false, crate::app::dead_handle(), 1000);
        f.term.view.blocks_failed = true;
        assert!(!wants_blocks(&f, None), "hooks never answered");
    }

    #[test]
    fn ctrl_f_goes_to_shell_and_ctrl_shift_f_opens_search() {
        let ctx = egui::Context::default();
        let run_key = |modifiers: Modifiers| {
            let mut opened = false;
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: Key::F,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                opened = consume_search_shortcut(ui.ctx());
            });
            out.textures_delta.clear();
            opened
        };
        // Plain Ctrl+F must NOT be intercepted so shells (readline/fish/zsh) keep forward-char.
        assert!(!run_key(Modifiers::CTRL));
        assert_eq!(term::key_bytes(Key::F, Modifiers::CTRL, false), Some(vec![0x06]));
        // Ctrl+Shift+F opens terminal search.
        assert!(run_key(Modifiers::CTRL | Modifiers::SHIFT));
    }
}
