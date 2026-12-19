//! The completion list above the bar's shell input (Warp/Fig style), the bar's
//! folder breadcrumb with its recent-folders menu, and the `--demo complete-*`
//! screens. The engine is complete.rs; its caches and fetches are completer.rs.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense};

use crate::app::Session;
use crate::cmdspec::Shell;
use crate::complete::{self, Entry, Kind, Want};
use crate::style::{self as st, Icon};
use crate::termview::{TermEnv, ViewState};

/// Row height and the most rows shown before the list scrolls.
const ROW_H: f32 = 26.0;
const ROWS: usize = 8;
/// Icon column: the item text lines up with the word being typed.
const ICON_COL: f32 = 30.0;
const FOOTER_H: f32 = 26.0;

fn icon_for(k: Kind) -> Icon {
    match k {
        Kind::Command => Icon::Terminal,
        Kind::Subcommand => Icon::SubArrow,
        Kind::Option => Icon::Flag,
        Kind::Value => Icon::List,
        Kind::Dir => Icon::Folder,
        Kind::File => Icon::File,
        Kind::Jump => Icon::ArrowUpRight,
        Kind::History => Icon::Clock,
        Kind::Host => Icon::Server,
        Kind::Branch => Icon::Branch,
        Kind::Remote => Icon::Forward,
        Kind::Service => Icon::Gear,
        Kind::Container | Kind::Image => Icon::Cube,
        Kind::Process => Icon::Pulse,
        Kind::Signal => Icon::Lightning,
        Kind::User => Icon::User,
        Kind::Interface => Icon::Plug,
    }
}

fn icon_tint(k: Kind) -> Color32 {
    match k {
        Kind::Dir | Kind::Jump => st::ACCENT_FG,
        Kind::Branch | Kind::Remote => st::SUCCESS,
        _ => st::TEXT_TERTIARY,
    }
}

fn byte_at(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

/// Puts the editor's caret at char index `ci`.
pub fn set_cursor(ctx: &egui::Context, id: egui::Id, ci: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(ci))));
    state.store(ctx, id);
}

/// Whether the editor's caret is at the end of its text.
pub fn caret_at_end(ctx: &egui::Context, id: egui::Id, text: &str) -> bool {
    egui::TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| r.primary == r.secondary && r.primary.index.0 >= text.chars().count())
        .unwrap_or(true)
}

/// Accepts row `idx`: replaces the word (or the whole line for history) and puts
/// the caret after it. A folder keeps the list open for its contents.
pub fn accept(ctx: &egui::Context, id: egui::Id, v: &mut ViewState, idx: usize) -> bool {
    let Some(it) = v.comp.result.items.get(idx).cloned() else { return false };
    let r = if it.whole_line { 0..v.input.len() } else { v.comp.result.replace.clone() };
    if r.end > v.input.len() || !v.input.is_char_boundary(r.start) || !v.input.is_char_boundary(r.end) {
        return false;
    }
    let mut ins = it.insert;
    let mut skip = 0;
    if ins.ends_with(' ') && v.input[r.end..].starts_with(' ') {
        ins.pop();
        skip = 1;
    }
    v.input.replace_range(r.clone(), &ins);
    let caret = r.start + ins.len() + skip;
    set_cursor(ctx, id, v.input[..caret].chars().count());
    v.comp.reset();
    v.comp.quiet = false;
    v.hist_idx = None;
    true
}

/// What the editor drew this frame (for anchoring the list and the ghost text).
pub struct EditorGeom {
    pub galley: Arc<egui::Galley>,
    pub galley_pos: egui::Pos2,
    /// The bar's frame.
    pub frame: Rect,
    pub caret: Option<usize>,
    pub font_size: f32,
}

/// After the editor ran: recompute the completion, draw the list above the bar and
/// the ghost text (the top suggestion's rest, else the history's).
pub fn after_edit(ui: &mut egui::Ui, s: &mut Session, env: &TermEnv, g: &EditorGeom, focused: bool, ed_id: egui::Id) {
    let ctx = ui.ctx().clone();
    let local = s.is_local;
    let v = &mut s.term.view;
    // A press on the list takes the focus from the editor before the click lands: keep the
    // list (and treat the editor as focused) while the pointer is on it.
    let on_list = v.comp.open
        && v.comp.rect.is_some_and(|r| {
            ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| r.contains(p)) || i.pointer.press_origin().is_some_and(|p| r.contains(p)))
        });
    let focused = focused || on_list || (v.comp.is_demo() && !v.ai_mode);
    let nchars = v.input.chars().count();
    // Demo screens start with the caret at the end of their text.
    let caret_ci = if v.comp.is_demo() { nchars } else { g.caret.unwrap_or(nchars).min(nchars) };
    let caret = byte_at(&v.input, caret_ci);
    // Another popup (a menu from the bar) covers it.
    let show = env.autocomplete && focused && !v.ai_mode && !v.input.contains('\n') && !ctx.any_popup_open();
    let mut open = false;
    if show {
        let cenv = crate::completer::Env { shell: env.shell, local, ssh: &s.handle.ssh, cwd: s.term.cwd.as_deref(), history: &v.history, hosts: &v.comp_hosts, now: env.now };
        v.comp.update(&v.input, caret, &cenv, &ctx);
        open = v.comp.wants_open();
    }
    v.comp.open = open;
    if !open {
        v.comp.rect = None;
    }
    if !focused {
        return;
    }
    // Ghost text after the caret, when it is at the end.
    let at_end = caret_ci == nchars;
    let ghost = if open {
        let c = &v.comp.result;
        c.items.get(v.comp.sel).and_then(|it| {
            if it.whole_line {
                it.insert.strip_prefix(v.input.as_str()).map(|r| r.trim_end().to_string())
            } else if c.replace.end == v.input.len() {
                it.insert.strip_prefix(c.typed.as_str()).map(|r| r.trim_end().to_string())
            } else {
                None
            }
        })
    } else {
        crate::termview::history_ghost(&v.history, &v.input)
    };
    if let Some(gh) = ghost.filter(|g| at_end && !g.is_empty()) {
        let at = g.galley_pos + g.galley.pos_from_cursor(egui::text::CCursor::new(nchars)).min.to_vec2();
        ui.painter().text(at, egui::Align2::LEFT_TOP, gh, st::mono(g.font_size), st::TEXT_DISABLED);
    }
    if open {
        let start_ci = v.input[..v.comp.result.replace.start.min(v.input.len())].chars().count();
        let anchor_x = g.galley_pos.x + g.galley.pos_from_cursor(egui::text::CCursor::new(start_ci)).min.x;
        if let Some(i) = popup(ui, v, env, anchor_x, g.frame) {
            accept(&ctx, ed_id, v, i);
            v.focus = true;
            ctx.memory_mut(|m| m.request_focus(ed_id));
        }
    }
}

/// The list itself; returns the row clicked.
fn popup(ui: &mut egui::Ui, v: &mut ViewState, env: &TermEnv, anchor_x: f32, bar: Rect) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let items = &v.comp.result.items;
    let name_font = st::mono(st::TS_BODY);
    let desc_font = st::ui_font(st::TS_SMALL);
    // Width from the content: names, then descriptions (capped), within the bar.
    let (name_w, desc_w) = *v.comp.widths.get_or_insert_with(|| {
        let (mut name_w, mut desc_w) = (0.0f32, 0.0f32);
        for it in items.iter().take(60) {
            name_w = name_w.max(ctx.fonts_mut(|f| f.layout_no_wrap(it.display.clone(), name_font.clone(), Color32::WHITE).size().x));
            if !it.desc.is_empty() {
                desc_w = desc_w.max(ctx.fonts_mut(|f| f.layout_no_wrap(it.desc.clone(), desc_font.clone(), Color32::WHITE).size().x));
            }
        }
        (name_w, desc_w)
    });
    let desc_w = if env.descriptions { desc_w } else { 0.0 };
    let max_w = (bar.width() - 8.0).min(680.0);
    let w = (ICON_COL + name_w.min(420.0) + if desc_w > 0.0 { 28.0 + desc_w.min(300.0) } else { 0.0 } + 14.0).clamp(260.0, max_w.max(260.0));
    // Frame margin (6) so the item text starts right under the word.
    let mut left = anchor_x - ICON_COL - 6.0;
    left = left.min(bar.right() - w - 12.0).max(bar.left());
    let bottom = bar.top() - 6.0;
    let rows = items.len().min(ROWS);
    let sel = v.comp.sel;
    let scroll = std::mem::take(&mut v.comp.scroll_to_sel);
    let mut clicked = None;
    let hover_color = st::BG_HOVER;
    let area = egui::Area::new(egui::Id::unique(("termai_complete", env.id)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, bottom))
        .pivot(egui::Align2::LEFT_BOTTOM)
        .constrain(false)
        .show(&ctx, |ui| {
            st::menu_frame().inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                egui::ScrollArea::vertical()
                    .id_salt(("termai_complete_scroll", env.id))
                    .max_height(rows as f32 * ROW_H)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, it) in items.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
                            if i == sel && scroll {
                                ui.scroll_to_rect(rect, None);
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let p = ui.painter();
                            let is_sel = i == sel;
                            if is_sel {
                                p.rect_filled(rect, st::R_SM, st::BG_ACTIVE);
                            } else if resp.hovered() {
                                p.rect_filled(rect, st::R_SM, hover_color);
                            }
                            let tint = icon_tint(it.kind);
                            let ic = if is_sel { st::mix(tint, st::TEXT_PRIMARY, 0.25) } else { tint };
                            st::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(14.0, 14.0)), icon_for(it.kind), ic);
                            // Name with the matched characters in the accent colour.
                            let x = rect.left() + ICON_COL;
                            let avail = rect.right() - 10.0 - x;
                            let base = if is_sel { st::TEXT_PRIMARY } else { st::TEXT_SECONDARY };
                            let mut job = egui::text::LayoutJob::default();
                            let chars: Vec<char> = it.display.chars().collect();
                            let fmt = |c: Color32| egui::text::TextFormat::simple(name_font.clone(), c);
                            for (ci, ch) in chars.iter().enumerate() {
                                let c = if it.hl.contains(&ci) { st::ACCENT_FG } else { base };
                                job.append(&ch.to_string(), 0.0, fmt(c));
                            }
                            job.wrap = egui::text::TextWrapping::truncate_at_width(avail);
                            let name = p.layout_job(job);
                            let nw = name.size().x;
                            p.galley(pos2(x, rect.center().y - name.size().y / 2.0), name, base);
                            if env.descriptions && !it.desc.is_empty() {
                                let room = rect.right() - 10.0 - (x + nw + 24.0);
                                if room > 36.0 {
                                    let d = st::elide(ui, &it.desc, desc_font.clone(), room);
                                    p.text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, d, desc_font.clone(), if is_sel { st::TEXT_SECONDARY } else { st::TEXT_TERTIARY });
                                }
                            }
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                clicked = Some(i);
                            }
                        }
                    });
                // Footer: the keys.
                let (fr, _) = ui.allocate_exact_size(vec2(w, FOOTER_H), Sense::hover());
                let p = ui.painter();
                p.hline(fr.x_range(), fr.top() + 0.5, st::stroke_subtle());
                let mut x = fr.left() + 8.0;
                let cy = fr.center().y + 1.0;
                for (k, what) in [("Tab", "complete"), ("↑↓", "select"), ("Esc", "close")] {
                    let kg = p.layout_no_wrap(k.to_string(), st::ui_font(st::TS_MICRO), st::TEXT_TERTIARY);
                    let kr = Rect::from_min_size(pos2(x, cy - 8.0), vec2(kg.size().x + 10.0, 16.0));
                    st::paint_kbd(p, kr, kg);
                    x = kr.right() + 5.0;
                    let r = p.text(pos2(x, cy), egui::Align2::LEFT_CENTER, what, st::ui_font(st::TS_MICRO), st::TEXT_TERTIARY);
                    x = r.right() + 12.0;
                }
                if items.len() > rows {
                    // Only when it fits after the key hints.
                    let count = p.layout_no_wrap(format!("{} / {}", sel + 1, items.len()), st::ui_font(st::TS_MICRO), st::TEXT_DISABLED);
                    if x + count.size().x + 8.0 <= fr.right() - 8.0 {
                        p.galley(pos2(fr.right() - 8.0 - count.size().x, cy - count.size().y / 2.0), count, st::TEXT_DISABLED);
                    }
                }
            });
        });
    v.comp.rect = Some(area.response.rect);
    clicked
}

// =====================================================================
// Breadcrumb: host · ~ / apps / shop-api ▾ in the bar's top line.
// =====================================================================

/// The folder as clickable parts; returns a folder to go to (a part, or one from the
/// recent-folders menu).
pub fn crumbs(ui: &mut egui::Ui, s: &Session, max_w: f32) -> Option<String> {
    let cwd = s.term.cwd.as_deref()?;
    let home = s.term.view.comp.home(s.is_local);
    let norm = cwd.replace('\\', "/");
    let mut segs: Vec<(String, String)> = vec![];
    let rest: String;
    match home.as_deref().map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty() && (norm == *h || norm.starts_with(&format!("{h}/")))) {
        Some(h) => {
            segs.push(("~".into(), h.to_string()));
            rest = norm[h.len()..].to_string();
        }
        None if norm.as_bytes().get(1) == Some(&b':') => {
            segs.push((norm[..2].to_string(), format!("{}/", &norm[..2])));
            rest = norm[2..].to_string();
        }
        None => {
            segs.push(("/".into(), "/".into()));
            rest = norm.clone();
        }
    }
    let mut acc = segs[0].1.trim_end_matches('/').to_string();
    for part in rest.split('/').filter(|p| !p.is_empty()) {
        acc = format!("{acc}/{part}");
        segs.push((part.to_string(), acc.clone()));
    }
    let font = st::ui_font(st::TS_MICRO);
    let width = |t: &str| ui.ctx().fonts_mut(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x);
    // Too long: keep the root and the last parts around a "…".
    let total: f32 = segs.iter().map(|(l, _)| width(l) + 14.0).sum();
    let mut shown: Vec<Option<usize>> = (0..segs.len()).map(Some).collect();
    if total > max_w - 20.0 && segs.len() > 3 {
        let mut keep_tail = segs.len() - 1;
        let mut w = width(&segs[0].0) + 30.0 + width(&segs[segs.len() - 1].0);
        while keep_tail > 1 && w + width(&segs[keep_tail - 1].0) + 14.0 < max_w - 40.0 {
            keep_tail -= 1;
            w += width(&segs[keep_tail].0) + 14.0;
        }
        shown = std::iter::once(Some(0)).chain(std::iter::once(None)).chain((keep_tail.max(2)..segs.len()).map(Some)).collect();
    }
    let mut go = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let n = shown.len();
        for (k, ix) in shown.iter().enumerate() {
            let last = k + 1 == n;
            match ix {
                Some(i) => {
                    let (label, path) = &segs[*i];
                    let g = ui.painter().layout_no_wrap(label.clone(), font.clone(), st::TEXT_TERTIARY);
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 18.0), if last { Sense::hover() } else { Sense::click() });
                    let hot = !last && resp.hovered();
                    if hot {
                        ui.painter().rect_filled(r, st::R_XS, st::BG_HOVER);
                    }
                    let col = if last { st::TEXT_SECONDARY } else if hot { st::TEXT_PRIMARY } else { st::TEXT_TERTIARY };
                    ui.painter().galley_with_override_text_color(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, col);
                    if !last {
                        let resp = resp.on_hover_text(format!("Go to {path}")).on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() {
                            go = Some(path.clone());
                        }
                    }
                }
                None => {
                    ui.label(egui::RichText::new("…").font(font.clone()).color(st::TEXT_DISABLED));
                }
            }
            // "/" between parts (not after the "/" root).
            let root_slash = matches!(ix, Some(0)) && segs[0].0 == "/";
            if !last && !root_slash {
                ui.label(egui::RichText::new("/").font(font.clone()).color(st::TEXT_DISABLED));
            }
        }
        // ▾ Recent folders.
        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
        let t = st::hover_t(ui, &resp);
        if t > 0.0 {
            ui.painter().rect_filled(r, st::R_XS, st::BG_HOVER.gamma_multiply(t));
        }
        st::paint_icon(ui.painter(), Rect::from_center_size(r.center(), vec2(10.0, 10.0)), Icon::ChevronDown, if t > 0.5 { st::TEXT_PRIMARY } else { st::TEXT_TERTIARY });
        let resp = resp.on_hover_text("Recent folders").on_hover_cursor(egui::CursorIcon::PointingHand);
        if ui.ctx().data_mut(|d| d.remove_temp::<bool>(crate::termview::demo_open_id("recent-dirs"))).unwrap_or(false) {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&resp));
        }
        let recent = complete::by_frecency(&s.term.view.comp.recent, crate::vault::now_secs());
        st::dropdown_menu(&resp, |ui| {
            ui.set_min_width(280.0);
            st::menu_header(ui, "Recent folders");
            let mut any = false;
            for d in recent.into_iter().filter(|d| d.path != norm).take(12) {
                any = true;
                let shown = complete::tilde(&d.path, home.as_deref());
                if st::menu_item(ui, Some(Icon::Folder), &shown, &format!("{}×", d.count), false).clicked() {
                    go = Some(d.path.clone());
                    ui.close();
                }
            }
            if !any {
                st::menu_item_ex(ui, Some(Icon::Folder), "Folders you visit show up here", "", false, false);
            }
        });
    });
    go
}

/// The command that changes the shell's folder to `path`, in its own syntax.
pub fn cd_command(path: &str, shell: Shell) -> String {
    match shell {
        Shell::Posix => format!("cd {}", complete::quote(path, Shell::Posix)),
        Shell::PowerShell => format!("Set-Location -LiteralPath '{}'", path.replace('\'', "''")),
        Shell::Cmd => format!("cd /d \"{}\"", path.replace('/', "\\")),
    }
}

// =====================================================================
// Demo screens (--demo complete-git | complete-cd | complete-flags | complete-pwsh)
// =====================================================================

pub fn demo(app: &mut crate::app::App, ctx: &egui::Context, variant: &str) {
    app.open_demo_session(ctx);
    let now = crate::vault::now_secs();
    let rd = |p: &str, count: u32, ago: u64| crate::vault::RecentDir { path: p.into(), count, last: now - ago };
    let pwsh = variant == "complete-pwsh";
    let key = if pwsh { "local".to_string() } else { app.vault.hosts[0].id.clone() };
    let recent = if pwsh {
        vec![rd("C:/Users/matt/Projects/TermAI", 40, 300), rd("C:/Users/matt/Downloads", 6, 7200), rd("C:/Windows/System32/drivers/etc", 3, 200_000)]
    } else {
        vec![
            rd("/srv/app/current", 34, 120),
            rd("/var/log/nginx", 12, 1800),
            rd("/etc/nginx/sites-enabled", 9, 5400),
            rd("/home/deploy/apps/shop-api", 7, 90_000),
            rd("/opt/xo-proxy", 3, 400_000),
        ]
    };
    app.vault.dirs.insert(key, recent);
    let Some(s) = app.sessions.last_mut() else { return };
    s.error_hint = None;
    s.suggestion = None;
    // Just the shell: no AI conversation waiting in the timeline.
    s.chat.clear();
    s.agent_mode = false;
    s.term.view.focus = true;
    let e = |n: &str, dir: bool| Entry { name: n.into(), dir, hidden: false };
    if pwsh {
        s.title = "Local · pwsh".into();
        s.is_local = true;
        s.host_id = None;
        s.os_hint = "windows".into();
        s.chat.clear();
        s.term = crate::term::Terminal::new(120, 32, 1000);
        let cwd = "\x1b]7719;pwsh\x07\x1b]7;file://PC/C:/Users/matt/Projects\x07";
        let p = "\x1b]133;A\x07PS C:\\Users\\matt\\Projects> \x1b]133;B\x07";
        let t = &mut s.term;
        t.feed(b"PowerShell 7.5.0\r\n\r\n", 0.0);
        t.feed(format!("{cwd}{p}").as_bytes(), 1.0);
        t.feed(b"git -C TermAI status --short\r\n\x1b]133;C\x07 M src/termview.rs\r\n?? src/complete.rs\r\n\x1b]133;D;0\x07", 1.5);
        t.feed(format!("{cwd}{p}").as_bytes(), 2.0);
        t.view.history = vec!["git -C TermAI status --short".into(), "Get-Service -Name sshd".into(), "Set-Location C:\\Users\\matt\\Projects".into()];
        t.view.input = "Get-Ser".into();
        t.view.focus = true;
        t.view.comp.seed_demo(
            vec![("C:/Users/matt/Projects".into(), vec![e("TermAI", true), e("homelab", true), e("notes.md", false)])],
            vec![(Want::Dyn(complete::Dyn::Service, None), complete::parse_dyn(complete::Dyn::Service, "sshd|Running|OpenSSH SSH Server\nSpooler|Running|Print Spooler\nW32Time|Stopped|Windows Time\n"))],
            "C:/Users/matt",
        );
        return;
    }
    let t = &mut s.term;
    t.view.history = vec![
        "git checkout develop".into(),
        "docker run --rm -it ubuntu:24.04 bash".into(),
        "cd /srv/app/current".into(),
        "git checkout -b fix/proxy-timeouts".into(),
        "sudo nginx -t".into(),
    ];
    t.view.input = match variant {
        "complete-cd" => "cd ",
        "complete-flags" => "docker run --",
        _ => "git ch",
    }
    .into();
    t.view.comp.seed_demo(
        vec![
            (
                "/home/deploy".into(),
                vec![e("apps", true), e("backups", true), e("logs", true), e("my notes", true), e("scripts", true), e(".ssh", true), e("deploy.sh", false), e("docker-compose.yml", false), e("README.md", false), e(".bashrc", false)],
            ),
            ("/home/deploy/apps".into(), vec![e("shop-api", true), e("web", true)]),
        ],
        vec![(
            Want::Dyn(complete::Dyn::GitBranch, Some("/home/deploy".into())),
            complete::parse_dyn(complete::Dyn::GitBranch, "refs/heads/main\nrefs/heads/develop\nrefs/heads/fix/proxy-timeouts\nrefs/remotes/origin/main\n"),
        )],
        "/home/deploy",
    );
}
