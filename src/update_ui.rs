//! The updater's interface: a chip in the title bar with a status light (shown only when
//! there is an update or one is on its way), its popover, and the pieces Settings › Updates
//! shares with it. The work itself is in update.rs.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, RichText, Sense, Stroke};

use crate::app::App;
use crate::style::{self, btn, Icon, Kind, RichExt};
use crate::update::{self, Busy, Light, Updater};

const POPUP: &str = "termai_update_popup";

/// The status light's colour.
pub fn light_color(l: Light) -> Color32 {
    match l {
        Light::Off => style::TEXT_DISABLED,
        Light::Busy | Light::Available => style::ACCENT_FG,
        Light::UpToDate | Light::Ready => style::SUCCESS,
        Light::Failed => style::DANGER_FG,
    }
}

/// A status light: a dot with a soft halo; busy ones breathe.
pub fn paint_light(p: &egui::Painter, c: egui::Pos2, l: Light, time: f64) {
    let col = light_color(l);
    if l == Light::Busy {
        let t = ((time * 2.4).sin() * 0.5 + 0.5) as f32;
        p.circle_filled(c, 4.5 + 2.5 * t, col.gamma_multiply(0.28 * (1.0 - t) + 0.06));
        p.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else {
        p.circle_filled(c, 6.0, col.gamma_multiply(0.20));
    }
    p.circle_filled(c, 3.5, col);
}

/// A light and a line of text, sized to fit.
pub fn light_label(ui: &mut egui::Ui, l: Light, text: &str, col: Color32) {
    let time = ui.input(|i| i.time);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = style::SP_8;
        let (r, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
        paint_light(ui.painter(), r.center(), l, time);
        ui.add(egui::Label::new(RichText::new(text).color(col)).wrap());
    });
}

/// "18.4 MB".
pub fn size(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1_000_000.0)
    } else {
        format!("{} KB", n.div_ceil(1000))
    }
}

/// A slim progress bar.
pub fn progress_bar(ui: &mut egui::Ui, frac: f32, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(2), style::bg_overlay_hover());
    if frac > 0.0 {
        p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * frac).max(4.0), r.height())), CornerRadius::same(2), style::ACCENT_FG);
    }
}

/// One line saying where things stand (Settings › Updates and the popover).
pub fn status_text(u: &Updater, skipped: &str, checks_on: bool) -> (Light, String) {
    let l = u.light();
    let v = u.release.as_ref().map(|r| r.version.clone()).unwrap_or_default();
    let rebuild = u.release.as_ref().is_some_and(|r| r.rebuild());
    let what = if rebuild { format!("A new build of {v}") } else { format!("TermAI {v}") };
    let text = match (u.busy, l) {
        (Busy::Checking, _) => "Checking for updates…".into(),
        (Busy::Downloading, _) => format!("Downloading {v}…"),
        (Busy::Installing, _) => format!("Installing {v}…"),
        (_, Light::Failed) => u.error.clone().unwrap_or_default(),
        (_, Light::Ready) => format!("{what} is ready to install"),
        (_, Light::Available) if u.release.as_ref().is_some_and(|r| r.key() == skipped) => format!("{what} is available (skipped)"),
        (_, Light::Available) => format!("{what} is available"),
        (_, Light::UpToDate) => format!("Up to date · checked {}", crate::pages::ago(crate::vault::now_secs().saturating_sub(u.checked_at.unwrap_or(0)))),
        _ if !checks_on => "Automatic checks are off".into(),
        _ => "Not checked yet".into(),
    };
    (l, text)
}

impl App {
    /// Each frame: the updater's results and automatic checks (update.rs).
    pub(crate) fn update_tick(&mut self, ctx: &egui::Context) {
        if crate::policy::get().disable_updates {
            return;
        }
        let now = ctx.input(|i| i.time);
        let st = &self.vault.settings;
        let skip = st.update_skip.clone();
        if let Some((ok, msg)) = self.updater.tick(now, st.update_check, st.update_download, &skip) {
            if ok {
                self.toast_success(ctx, msg);
            } else {
                self.toast_error(ctx, msg);
            }
        }
    }

    /// Once at start: "Updated to …" after an update, and forget a skip that's now behind us.
    pub(crate) fn after_update(&mut self, ctx: &egui::Context) {
        if self.demo {
            return;
        }
        // An unreadable vault is never written over, so nothing to note here.
        if self.vault.load_failed {
            self.toast_error(ctx, format!("Could not read {}; changes won't be saved", crate::vault::Vault::path().display()));
            return;
        }
        let st = &mut self.vault.settings;
        if st.last_version == update::VERSION {
            return;
        }
        let was = std::mem::replace(&mut st.last_version, update::VERSION.to_string());
        if update::newer(update::VERSION, 0, &was, 0) {
            self.toast_success(ctx, format!("Updated to TermAI {}", update::VERSION));
        }
        let skip_v = self.vault.settings.update_skip.split('+').next().unwrap_or("").to_string();
        if !skip_v.is_empty() && !update::newer(&skip_v, 0, update::VERSION, 0) {
            self.vault.settings.update_skip.clear();
        }
        self.mark_dirty(ctx);
    }

    /// "Install when TermAI closes" was just turned on: closing then needs the file, so
    /// fetch it now (unless it's here, on its way, or skipped).
    pub(crate) fn fetch_for_quit(&mut self) {
        if crate::policy::get().disable_updates {
            return;
        }
        let u = &self.updater;
        let skipped = u.release.as_ref().is_some_and(|r| r.key() == self.vault.settings.update_skip);
        if u.release.is_some() && !skipped && u.staged.is_none() && u.busy == Busy::No {
            self.updater.download(true);
        }
    }

    /// Settings › Updates, checking now (unless managed updates are disabled by policy).
    pub(crate) fn open_updates(&mut self, ctx: &egui::Context) {
        self.active = crate::app::Active::Vault;
        self.page = crate::app::Page::Settings;
        crate::pages::select_settings_section(ctx, "updates");
        if !crate::policy::get().disable_updates && self.updater.busy == Busy::No && self.updater.staged.is_none() {
            self.updater.check(ctx.input(|i| i.time), true);
        }
    }

    /// The title bar chip: only there when an update is available, on its way or failed.
    pub(crate) fn update_chip(&mut self, ui: &mut egui::Ui) {
        if crate::policy::get().disable_updates {
            return;
        }
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let id = egui::Id::unique(POPUP);
        let open = egui::Popup::is_id_open(&ctx, id);
        let demo = self.demo_open.as_deref() == Some("update");
        let u = &self.updater;
        let skipped = u.release.as_ref().is_some_and(|r| r.key() == self.vault.settings.update_skip);
        let doing = matches!(u.busy, Busy::Installing) || (u.busy == Busy::Downloading && (u.asked || u.install_when_ready));
        let show = open || demo || doing || (u.release.is_some() && !skipped && !u.snoozed(now));
        if !show {
            return;
        }
        let light = u.light();
        let (frac, _, _) = u.fraction();
        let text = match (u.busy, light) {
            (Busy::Downloading, _) => format!("{}%", (frac * 100.0).round() as i32),
            (Busy::Installing, _) => "Updating…".into(),
            (Busy::Checking, _) => "Checking…".into(),
            (_, Light::Ready) if u.can_install() => "Restart to update".into(),
            (_, Light::Failed) => "Update failed".into(),
            _ => "Update".into(),
        };
        let tip = match &u.release {
            Some(r) => format!("TermAI {} is available (you have {})", r.version, update::VERSION),
            None => "Updates".into(),
        };
        let col = light_color(light);
        let g = ui.painter().layout_no_wrap(text.clone(), style::sb(style::TS_SMALL), col);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, style::H_COMPACT), Sense::click());
        let t = if open { 1.0 } else { style::hover_t(ui, &resp) };
        let p = ui.painter();
        let cr = CornerRadius::same(12);
        let soft = match light {
            Light::Ready | Light::UpToDate => style::success_soft(),
            Light::Failed => style::danger_soft_bg(),
            _ => style::accent_soft_bg(),
        };
        p.rect_filled(rect, cr, style::mix(soft, col.gamma_multiply(0.30), t * 0.5));
        p.rect_stroke(rect, cr, Stroke::new(1.0, col.gamma_multiply(0.25 + 0.25 * t)), egui::StrokeKind::Inside);
        let mark = pos2(rect.left() + 13.0, rect.center().y);
        match u.busy {
            Busy::Downloading => {
                // A ring that fills with the download.
                p.circle_stroke(mark, 5.0, Stroke::new(1.6, col.gamma_multiply(0.25)));
                let pts: Vec<egui::Pos2> = (0..=24).map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU * i as f32 / 24.0;
                    mark + vec2(a.cos(), a.sin()) * 5.0
                }).collect();
                p.add(egui::Shape::line(pts, Stroke::new(1.6, col)));
            }
            Busy::Installing | Busy::Checking => crate::chrome::spinner(p, mark, 5.0, col, now),
            Busy::No => paint_light(p, mark, light, now),
        }
        p.galley(pos2(rect.left() + 24.0, (rect.center().y - g.size().y / 2.0).round()), g, col);
        style::focus_ring(ui, &resp, rect, 12);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = if open { resp } else { resp.on_hover_text(&tip) };
        if demo && self.frames == 2 {
            egui::Popup::open_id(&ctx, id);
        }
        egui::Popup::menu(&resp)
            .id(id)
            .frame(style::menu_frame().inner_margin(egui::Margin::same(14)))
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.update_panel(ui, now));
    }

    /// The chip's popover: version, state, what's new, and the actions.
    fn update_panel(&mut self, ui: &mut egui::Ui, now: f64) {
        ui.set_width(330.0);
        ui.spacing_mut().item_spacing.y = style::SP_8;
        if let Some(hint) = crate::policy::get().updates_blocked() {
            light_label(ui, Light::Off, &hint, style::TEXT_SECONDARY);
            return;
        }
        let skip = self.vault.settings.update_skip.clone();
        let (light, status) = status_text(&self.updater, &skip, self.vault.settings.update_check);
        let u = &self.updater;
        let rel = u.release.clone();
        let can = u.can_install();
        let self_replace = u.install.as_ref().is_some_and(|i| i.self_replace());
        let package = matches!(u.install, Some(update::Install::Package(..)));
        let asset_size = u.asset().map(|a| a.size).unwrap_or(0);
        let busy = u.busy;
        let (frac, got, total) = u.fraction();
        let waiting = u.install_when_ready;

        // Header: light, version, where things stand.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 34.0), Sense::hover());
            paint_light(ui.painter(), pos2(r.center().x, r.top() + 11.0), light, now);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let title = match &rel {
                    Some(r) if r.rebuild() => format!("TermAI {} · new build", r.version),
                    Some(r) => format!("TermAI {}", r.version),
                    None => format!("TermAI {}", update::VERSION),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).sb().size(style::TS_TITLE).color(style::TEXT_PRIMARY));
                    if asset_size > 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(size(asset_size)).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                        });
                    }
                });
                let sub = match busy {
                    Busy::Downloading if total > 0 => format!("{} of {}", size(got), size(total)),
                    Busy::Installing if package => "Waiting for the system password prompt…".into(),
                    _ if light == Light::Failed => status.clone(),
                    _ => format!("You have {}", update::VERSION),
                };
                let col = if light == Light::Failed { style::DANGER_FG } else { style::TEXT_TERTIARY };
                ui.add(egui::Label::new(RichText::new(sub).size(style::TS_SMALL).color(col)).wrap());
            });
        });
        if busy == Busy::Downloading {
            ui.horizontal(|ui| {
                progress_bar(ui, frac, ui.available_width() - 64.0);
                if btn(Kind::Ghost, "Cancel").small().ui(ui).clicked() {
                    self.updater.cancel();
                }
            });
        }

        // What's new.
        if let Some(r) = &rel {
            let lines = r.note_lines();
            if !lines.is_empty() {
                style::menu_separator(ui);
                egui::ScrollArea::vertical().max_height(170.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (head, t) in lines {
                        if head {
                            ui.add_space(2.0);
                            ui.label(RichText::new(t.to_uppercase()).size(style::TS_MICRO).sb().color(style::TEXT_TERTIARY).extra_letter_spacing(0.5));
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new("•").size(style::TS_SMALL).color(style::ACCENT_FG));
                                ui.add(egui::Label::new(RichText::new(t).size(style::TS_SMALL).color(style::TEXT_SECONDARY)).wrap());
                            });
                        }
                    }
                });
            }
        }
        style::menu_separator(ui);

        // Actions.
        let open_sessions = self.sessions.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            if rel.is_some() && !can {
                if btn(Kind::Primary, "Download").icon(Icon::ArrowUpRight).ui(ui).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(rel.as_ref().map(|r| r.page()).unwrap_or(update::RELEASES_URL)));
                }
            } else if rel.is_some() {
                let (label, enabled) = match busy {
                    Busy::Installing => ("Updating…", false),
                    Busy::Downloading if waiting => ("Restarting when done", false),
                    Busy::Downloading => ("Restart when done", true),
                    _ if light == Light::Failed => ("Try again", true),
                    _ => ("Restart & update", true),
                };
                if btn(Kind::Primary, label).icon(Icon::Refresh).enabled(enabled).ui(ui).clicked() {
                    self.updater.update_now();
                }
            } else if btn(Kind::Secondary, "Check now").icon(Icon::Refresh).enabled(busy == Busy::No).ui(ui).clicked() {
                self.updater.check(now, true);
            }
            if rel.is_some() && busy != Busy::Installing && btn(Kind::Ghost, "Later").tip("Hide this for a day").ui(ui).clicked() {
                self.updater.snooze(now);
                egui::Popup::close_id(ui.ctx(), egui::Id::unique(POPUP));
            }
        });
        if can && rel.is_some() && open_sessions > 0 && busy != Busy::Installing {
            let n = if open_sessions == 1 { "1 open session".to_string() } else { format!("{open_sessions} open sessions") };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                style::icon(ui, Icon::Info, 12.0, style::TEXT_TERTIARY);
                ui.label(RichText::new(format!("Restarting closes {n}; threads are kept.")).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
            });
        }
        if self_replace && rel.is_some() {
            ui.horizontal(|ui| {
                let mut on = self.vault.settings.update_on_quit;
                if style::toggle(ui, &mut on, "Install when TermAI closes").changed() {
                    self.vault.settings.update_on_quit = on;
                    if on {
                        self.fetch_for_quit();
                    }
                    let ctx = ui.ctx().clone();
                    self.mark_dirty(&ctx);
                }
            });
        }
        if let Some(r) = &rel {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_12;
                if ui.link(RichText::new("Release notes ↗").size(style::TS_SMALL)).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(r.page()));
                }
                if busy == Busy::No && ui.link(RichText::new("Skip this version").size(style::TS_SMALL).color(style::TEXT_TERTIARY)).clicked() {
                    self.vault.settings.update_skip = r.key();
                    // Not installed on quit either.
                    self.updater.staged = None;
                    let ctx = ui.ctx().clone();
                    self.mark_dirty(&ctx);
                    egui::Popup::close_id(&ctx, egui::Id::unique(POPUP));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.link(RichText::new("Settings").size(style::TS_SMALL).color(style::TEXT_TERTIARY)).clicked() {
                        let ctx = ui.ctx().clone();
                        egui::Popup::close_id(&ctx, egui::Id::unique(POPUP));
                        self.active = crate::app::Active::Vault;
                        self.page = crate::app::Page::Settings;
                        crate::pages::select_settings_section(&ctx, "updates");
                    }
                });
            });
        }
    }
}
