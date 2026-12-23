//! The Vault tab's pages: hosts and groups, keychain, port forwarding, snippets,
//! known hosts, history and settings, with their editors (a side sheet).
//! The sidebar itself lives in chrome.rs.

pub(crate) mod activity;

use std::collections::HashMap;

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, UiBuilder};

use crate::ai;
use crate::app::{AiPurpose, App, Page};
use crate::style::{self, btn, Icon, Kind, RichExt, Tone};
use crate::term;
use crate::vault::{self, ForwardKind, Host, PortForward, Snippet, SshKey};

/// Width of the side sheet that holds the editors.
const SHEET_W: f32 = 440.0;
/// Settings: label column and text-control widths (SE-2, SE-3).
const LABEL_W: f32 = 260.0;
const FIELD_W: f32 = 360.0;

/// Which side editor is open.
#[derive(Clone, Copy, PartialEq)]
enum Ed {
    Host,
    Key,
    Snippet,
    Forward,
}

/// What the editor's header and footer asked for this frame.
#[derive(Default)]
struct EdAct {
    save: bool,
    connect: bool,
    close: bool,
    delete: bool,
}

/// A destructive action waiting for the person's OK (shown as a dialog).
#[derive(Clone, PartialEq)]
enum Confirm {
    DeleteHost(String, String),
    DeleteGroup(String),
    DeleteKey(String, String),
    DeleteSnippet(String, String),
    DeleteRule(String, String),
    /// `(host, port, fingerprint)` — matched by value instead of a raw `Vec` index so
    /// concurrent additions while the modal is open can never remove the wrong entry.
    ForgetKnownHost(String, u16, String),
    /// Thread ids, and what the question calls them ("“Disk space”", "3 threads").
    DeleteThreads(Vec<String>, String),
    /// Closing a session tab that still has queued follow-up messages: `(session_id, title, queued_count)`.
    CloseSession(u64, String, usize),
    ClearHistory,
    /// Replacing a vault that was edited while the import was being decrypted (`VaultCryptoState::ready_import`).
    ReplaceVault,
}

/// What a thread row in History asked for.
enum ThreadAct {
    Resume(String),
    Copy(String),
    Export(String),
    Archive(String, bool),
    Delete(String, String),
}

/// What a click on a host card / row asked for.
enum HostAct {
    Select(String),
    Connect(Host),
    Sftp(Host),
    Edit(Host),
    Duplicate(Host),
    Delete(Host),
    Move(String, String),
    Copy(String, &'static str),
}

// ---------- small UI-state store (kept in egui memory, not in App) ----------

fn tid(key: &str) -> egui::Id {
    egui::Id::unique(("termai_pages", key))
}
fn tmp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &str) -> Option<T> {
    ctx.data(|d| d.get_temp(tid(key)))
}
fn set_tmp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &str, v: Option<T>) {
    ctx.data_mut(|d| match v {
        Some(v) => {
            d.insert_temp(tid(key), v);
        }
        None => {
            d.remove::<T>(tid(key));
        }
    });
}

fn host_password_field_id() -> egui::Id {
    tid("host_editor_password")
}

fn key_private_field_id() -> egui::Id {
    tid("key_editor_private")
}

fn key_passphrase_field_id() -> egui::Id {
    tid("key_editor_passphrase")
}

fn ai_key_field_id() -> egui::Id {
    tid("ai_key_input")
}

fn vault_export_pass_id() -> egui::Id {
    tid("vault_export_pass")
}

fn vault_import_pass_id() -> egui::Id {
    tid("vault_import_pass")
}

/// Drops egui's text-edit undo snapshots so typed secrets aren't retained in memory.
fn clear_secret_undoer(ctx: &egui::Context, id: egui::Id) {
    if let Some(mut s) = egui::TextEdit::load_state(ctx, id) {
        s.clear_undoer();
        s.store(ctx, id);
    }
}

/// Clears undo history and removes the stored `TextEditState` for a secret input.
fn forget_secret_field(ctx: &egui::Context, id: egui::Id) {
    clear_secret_undoer(ctx, id);
    ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
}

#[derive(Default)]
pub struct PendingEncryptedImport {
    pub raw: String,
    pub file_name: String,
    pub pass: String,
    pub error: Option<String>,
}

impl Drop for PendingEncryptedImport {
    fn drop(&mut self) {
        crate::credentials::wipe(&mut self.pass);
        crate::credentials::wipe(&mut self.raw);
    }
}

/// Encrypted vault export/import state kept on `App` (never cloned into egui `IdTypeMap`)
/// so passphrases are wiped on close/finish and PBKDF2 runs off the UI thread.
#[derive(Default)]
pub struct VaultCryptoState {
    pub export_open: bool,
    pub export_pass: String,
    pub export_job: Option<std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>>,
    pub pending_import: Option<PendingEncryptedImport>,
    pub import_job: Option<std::sync::mpsc::Receiver<Result<vault::Vault, String>>>,
    /// `Vault::revision` when the import started.
    pub import_base: Option<[u8; 32]>,
    /// A decrypted import that waits for the person's OK, as the vault changed meanwhile.
    pub ready_import: Option<vault::Vault>,
    pub message: Option<(bool, String)>,
}

impl Drop for VaultCryptoState {
    fn drop(&mut self) {
        crate::credentials::wipe(&mut self.export_pass);
        self.pending_import = None;
    }
}

/// Removes matching known-host entries by `(host, port, fingerprint)`.
fn forget_known_host(known_hosts: &mut Vec<vault::KnownHost>, host: &str, port: u16, fingerprint: &str) {
    known_hosts.retain(|k| !(k.host == host && k.port == port && k.fingerprint == fingerprint));
}

/// A centred page column of at most `max_w` that fills its width (CH-6).
fn page_col<R>(ui: &mut egui::Ui, max_w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    style::centered(ui, max_w, |ui| {
        ui.set_width(ui.max_rect().width());
        add(ui)
    })
}

/// Asks before deleting saved threads (the sidebar's Delete…, one or a selection).
pub(crate) fn ask_delete_threads(ctx: &egui::Context, ids: Vec<String>, what: String) {
    set_tmp(ctx, "confirm", Some(Confirm::DeleteThreads(ids, what)));
}

/// Asks before closing a session tab that still has queued follow-up messages.
pub(crate) fn ask_close_session(ctx: &egui::Context, sid: u64, title: String, queued: usize) {
    set_tmp(ctx, "confirm", Some(Confirm::CloseSession(sid, title, queued)));
}

/// Opens Settings on a section by key or title (also `--demo settings-<key>`, e.g. `settings-terminal`).
pub fn select_settings_section(ctx: &egui::Context, name: &str) {
    let i = SECTIONS.iter().position(|(_, n, key)| *key == name || n.eq_ignore_ascii_case(name)).unwrap_or(0);
    set_tmp(ctx, "settings_sec", Some(i));
}

impl App {
    pub fn vault_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let content = ui.available_rect_before_wrap();
        if self.page == Page::Hosts {
            self.hosts_toolbar(ui);
        }
        let editor = self.open_editor();
        let g = style::PAGE_GUTTER as i8;
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin { left: g, right: g, top: style::SP_20 as i8, bottom: 0 }))
            .show(ui, |ui| {
                if self.page == Page::Settings {
                    self.settings_page(ui);
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    page_col(ui, style::PAGE_MAX_W, |ui| match self.page {
                        Page::Hosts => self.hosts_page(ui),
                        Page::Keychain => self.keychain_page(ui),
                        Page::Forwarding => self.forwarding_page(ui),
                        Page::Snippets => self.snippets_page(ui),
                        Page::KnownHosts => self.known_hosts_page(ui),
                        Page::History => self.history_page(ui),
                        Page::Settings => {}
                    });
                    ui.add_space(style::SP_24);
                });
            });
        let t = ctx.animate_bool_with_time(tid("sheet_anim"), editor.is_some(), 0.16);
        if let Some(kind) = editor {
            self.editor_sheet(&ctx, content, kind, t);
        }
    }

    /// Each frame: finish an icon import for the open host editor, and once no host
    /// editor is open, delete images imported during it that weren't saved.
    pub(crate) fn host_icon_tick(&mut self, ctx: &egui::Context) {
        let st = &mut self.host_icon;
        let Some((h, _, _)) = self.host_editor.as_mut() else {
            if !st.staged.is_empty() {
                let hosts = &self.vault.hosts;
                for n in crate::host_icons::cancel_edit(&crate::host_icons::dir(), &mut st.staged, &|n| hosts.iter().any(|x| x.icon.as_deref() == Some(n))) {
                    crate::host_icons::forget(ctx, &n);
                }
            }
            if st.for_host.is_some() {
                *st = crate::host_icons::EditorState { staged: std::mem::take(&mut st.staged), ..Default::default() };
            }
            return;
        };
        if st.for_host.as_deref() != Some(h.id.as_str()) {
            *st = crate::host_icons::EditorState { staged: std::mem::take(&mut st.staged), for_host: Some(h.id.clone()), ..Default::default() };
        }
        let Some(res) = st.job.as_ref().and_then(|j| j.poll()) else { return };
        let for_this = st.job.as_ref().is_some_and(|j| j.host_id == h.id);
        st.job = None;
        if !for_this {
            return;
        }
        match res.and_then(|img| crate::host_icons::save(&crate::host_icons::dir(), &h.id, &img).map(|n| (n, img))) {
            Ok((name, img)) => {
                crate::host_icons::remember(ctx, &name, &img);
                if !st.staged.contains(&name) {
                    st.staged.push(name.clone());
                }
                h.icon = Some(name);
                st.url_open = false;
                st.url.clear();
                st.error = None;
            }
            Err(e) => st.error = Some(e),
        }
    }

    /// Polls background PBKDF2 vault export/import workers so the UI stays responsive.
    pub(crate) fn vault_crypto_tick(&mut self, ctx: &egui::Context) {
        let export_ev = self.vault_crypto.export_job.as_ref().map(|rx| rx.try_recv());
        if let Some(ev) = export_ev {
            match ev {
                Ok(res) => {
                    self.vault_crypto.export_job = None;
                    match res {
                        Ok(p) => {
                            self.vault_crypto.export_open = false;
                            crate::credentials::wipe(&mut self.vault_crypto.export_pass);
                            forget_secret_field(ctx, vault_export_pass_id());
                            let text = format!("Encrypted export saved to {}", p.display());
                            self.vault_crypto.message = Some((true, text.clone()));
                            self.toast(ctx, text);
                        }
                        Err(e) => {
                            let text = format!("Could not export: {e}");
                            self.vault_crypto.message = Some((false, text.clone()));
                            self.toast_error(ctx, text);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.vault_crypto.export_job = None;
                    let text = "Could not export: encryption worker stopped unexpectedly.".to_string();
                    self.vault_crypto.message = Some((false, text.clone()));
                    self.toast_error(ctx, text);
                }
            }
        }
        let import_ev = self.vault_crypto.import_job.as_ref().map(|rx| rx.try_recv());
        if let Some(ev) = import_ev {
            match ev {
                Ok(res) => {
                    self.vault_crypto.import_job = None;
                    match res {
                        Ok(v) => {
                            self.vault_crypto.pending_import = None;
                            forget_secret_field(ctx, vault_import_pass_id());
                            let base = self.vault_crypto.import_base.take();
                            if base.is_some() && base == self.vault.revision() {
                                self.finish_vault_import(ctx, v);
                            } else {
                                self.vault_crypto.ready_import = Some(v);
                            }
                        }
                        Err(e) => {
                            if let Some(pend) = self.vault_crypto.pending_import.as_mut() {
                                pend.error = Some(e);
                            } else {
                                let text = format!("Could not import: {e}");
                                self.vault_crypto.message = Some((false, text.clone()));
                                self.toast_error(ctx, text);
                            }
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.vault_crypto.import_job = None;
                    let text = "Could not import: decryption worker stopped unexpectedly.".to_string();
                    if let Some(pend) = self.vault_crypto.pending_import.as_mut() {
                        pend.error = Some(text);
                    } else {
                        self.vault_crypto.message = Some((false, text.clone()));
                        self.toast_error(ctx, text);
                    }
                }
            }
        }
        // Another question may be open; this one waits for its turn.
        if self.vault_crypto.ready_import.is_some() && tmp::<Confirm>(ctx, "confirm").is_none() {
            set_tmp(ctx, "confirm", Some(Confirm::ReplaceVault));
        }
    }

    /// Decrypts an encrypted export in the background; `vault_crypto_tick` picks it up.
    fn start_vault_import(&mut self, ctx: &egui::Context, mut raw: String, mut pass: String) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        self.vault_crypto.import_base = self.vault.revision();
        self.vault_crypto.import_job = Some(rx);
        std::thread::spawn(move || {
            let res = vault::Vault::import_json_or_encrypted(&raw, Some(&pass)).map_err(|e| e.to_string()).map(|mut v| {
                // Seals the keys for this computer; here too, off the UI thread.
                v.unseal_keys();
                v
            });
            crate::credentials::wipe(&mut pass);
            crate::credentials::wipe(&mut raw);
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    /// Puts a decrypted import in place of the vault.
    fn finish_vault_import(&mut self, ctx: &egui::Context, v: vault::Vault) {
        self.vault = v;
        let text = "Encrypted vault imported.".to_string();
        self.vault_crypto.message = Some((true, text.clone()));
        self.toast(ctx, text);
        self.mark_dirty(ctx);
    }

    fn run_ssh_config_import(&mut self, ctx: &egui::Context) -> (bool, String) {
        let (n, skipped_keys, seal_err) = import_ssh_config(&mut self.vault);
        if n > 0 {
            self.mark_dirty(ctx);
        }
        if skipped_keys > 0 {
            let reason = seal_err.unwrap_or_else(|| "the system credential store is unavailable".into());
            let warn = format!(
                "Imported {n} host(s) from ~/.ssh/config. Skipped {skipped_keys} private key(s) that could not be sealed ({reason})."
            );
            self.toast_error(ctx, warn.clone());
            (false, warn)
        } else {
            let ok = format!("Imported {n} host(s) from ~/.ssh/config");
            self.toast(ctx, ok.clone());
            (true, ok)
        }
    }

    fn close_editors(&mut self, ctx: &egui::Context) {
        if let Some((_, mut pw, _)) = self.host_editor.take() {
            crate::credentials::wipe(&mut pw);
        }
        if let Some((_, mut pass, _)) = self.key_editor.take() {
            crate::credentials::wipe(&mut pass);
        }
        self.snippet_editor = None;
        self.forward_editor = None;
        forget_secret_field(ctx, host_password_field_id());
        forget_secret_field(ctx, key_private_field_id());
        forget_secret_field(ctx, key_passphrase_field_id());
    }

    pub fn grid<T>(ui: &mut egui::Ui, items: &[T], mut draw: impl FnMut(&mut egui::Ui, f32, &T)) {
        let avail = ui.available_width();
        let gap = style::SP_12;
        let min_w = 260.0;
        let cols = ((avail + gap) / (min_w + gap)).floor().max(1.0) as usize;
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        for row in items.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for it in row {
                    draw(ui, w, it);
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
    }

    // ---------- Confirm dialog ----------

    /// A destructive action waiting for the person's OK (any screen can ask for one).
    pub(crate) fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(c) = tmp::<Confirm>(ctx, "confirm") else { return };
        let (title, body, action): (String, String, &str) = match &c {
            Confirm::DeleteHost(_, t) => (format!("Delete {t}?"), "The host and its saved password are removed from this computer.".into(), "Delete host"),
            Confirm::DeleteGroup(g) => (format!("Delete the group {g}?"), "Its hosts stay in your vault, without a group.".into(), "Delete group"),
            Confirm::DeleteKey(_, t) => (format!("Delete {t}?"), "Hosts that use this key will fall back to a password.".into(), "Delete key"),
            Confirm::DeleteSnippet(_, t) => (format!("Delete {t}?"), "This snippet will be removed.".into(), "Delete snippet"),
            Confirm::DeleteRule(_, t) => (format!("Delete {t}?"), "The tunnel stops and the rule is removed.".into(), "Delete rule"),
            Confirm::ForgetKnownHost(host, port, _) => (format!("Forget {host}:{port}?"), "You'll be asked to check the server's fingerprint again on the next connection.".into(), "Forget"),
            Confirm::DeleteThreads(ids, t) if ids.len() == 1 => (format!("Delete {t}?"), "Its conversation and saved terminal output are removed from this computer.".into(), "Delete thread"),
            Confirm::DeleteThreads(_, t) => (format!("Delete {t}?"), "Their conversations and saved terminal output are removed from this computer.".into(), "Delete threads"),
            Confirm::CloseSession(_, t, n) => (
                format!("Close {t}?"),
                if *n == 1 {
                    "This tab has 1 queued message waiting to be sent. Closing it will discard that message.".into()
                } else {
                    format!("This tab has {n} queued messages waiting to be sent. Closing it will discard them.")
                },
                "Close tab",
            ),
            Confirm::ClearHistory => ("Clear history?".to_string(), "Every thread (AI conversations and saved terminal output) and your list of recent connections are removed from this computer. Encrypted file backups are kept separately.".into(), "Clear history"),
            Confirm::ReplaceVault => ("Replace the vault?".to_string(), "The vault changed while the import was being decrypted. Importing discards those changes.".into(), "Replace vault"),
        };
        let mut answer = None;
        let m = egui::Modal::new(tid("confirm_modal")).frame(style::dialog_frame()).backdrop_color(style::BG_BACKDROP).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(&title).size(style::TS_TITLE).semibold().color(style::TEXT_PRIMARY));
            ui.add_space(style::SP_8);
            ui.add(egui::Label::new(RichText::new(body.as_str()).color(style::TEXT_SECONDARY)).wrap());
            ui.add_space(style::SP_20);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if btn(Kind::Danger, action).ui(ui).clicked() {
                        answer = Some(true);
                    }
                    if btn(Kind::Secondary, "Cancel").ui(ui).clicked() {
                        answer = Some(false);
                    }
                });
            });
        });
        if m.should_close() && answer.is_none() {
            answer = Some(false);
        }
        let Some(yes) = answer else { return };
        set_tmp::<Confirm>(ctx, "confirm", None);
        if !yes {
            if c == Confirm::ReplaceVault {
                self.vault_crypto.ready_import = None;
                self.vault_crypto.message = Some((true, "Import cancelled. The vault was not changed.".into()));
            }
            return;
        }
        match c {
            Confirm::DeleteHost(id, _) => {
                let icon = self.vault.hosts.iter().find(|x| x.id == id).and_then(|x| x.icon.clone());
                self.vault.hosts.retain(|x| x.id != id);
                if let Some(n) = icon.filter(|n| !self.vault.hosts.iter().any(|x| x.icon.as_deref() == Some(n.as_str()))) {
                    crate::host_icons::remove(&crate::host_icons::dir(), &n);
                    crate::host_icons::forget(ctx, &n);
                }
                if !self.demo {
                    let _ = vault::secret_set(&format!("host:{id}"), "");
                }
                if self.host_editor.as_ref().is_some_and(|(h, _, _)| h.id == id) {
                    if let Some((_, mut pw, _)) = self.host_editor.take() {
                        crate::credentials::wipe(&mut pw);
                    }
                    forget_secret_field(ctx, host_password_field_id());
                }
            }
            Confirm::DeleteGroup(g) => {
                self.vault.groups.retain(|x| x != &g);
                for h in &mut self.vault.hosts {
                    if h.group == g {
                        h.group.clear();
                    }
                }
                self.group_filter = None;
            }
            Confirm::DeleteKey(id, _) => {
                self.vault.keys.retain(|x| x.id != id);
                if !self.demo {
                    let _ = vault::secret_set(&format!("key:{id}"), "");
                }
                for h in &mut self.vault.hosts {
                    if h.key_id.as_deref() == Some(id.as_str()) {
                        h.key_id = None;
                    }
                }
                if self.key_editor.as_ref().is_some_and(|(k, _, _)| k.id == id) {
                    if let Some((_, mut pass, _)) = self.key_editor.take() {
                        crate::credentials::wipe(&mut pass);
                    }
                    forget_secret_field(ctx, key_private_field_id());
                    forget_secret_field(ctx, key_passphrase_field_id());
                }
            }
            Confirm::DeleteSnippet(id, _) => {
                self.vault.snippets.retain(|x| x.id != id);
                if self.snippet_editor.as_ref().is_some_and(|(s, _)| s.id == id) {
                    self.snippet_editor = None;
                }
            }
            Confirm::DeleteRule(id, _) => {
                self.stop_forward(&id);
                self.vault.forwards.retain(|x| x.id != id);
                if self.forward_editor.as_ref().is_some_and(|(r, _)| r.id == id) {
                    self.forward_editor = None;
                }
            }
            Confirm::ForgetKnownHost(host, port, fp) => {
                forget_known_host(&mut self.vault.known_hosts, &host, port, &fp);
            }
            Confirm::DeleteThreads(ids, _) => {
                self.delete_threads(&ids);
                activity::invalidate(ctx);
            }
            Confirm::CloseSession(id, _, _) => {
                self.close_session_now(id);
                return;
            }
            Confirm::ClearHistory => {
                self.clear_threads();
                activity::invalidate(ctx);
            }
            Confirm::ReplaceVault => {
                if let Some(v) = self.vault_crypto.ready_import.take() {
                    self.finish_vault_import(ctx, v);
                }
            }
        }
        self.mark_dirty(ctx);
    }

    // ---------- Hosts ----------

    /// One header row above the hosts: filter / quick connect on the left, actions on the right (CH-3, QC-1).
    fn hosts_toolbar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("hosts_header")
            .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin::symmetric(style::PAGE_GUTTER as i8, 12)))
            .show(ui, |ui| {
                page_col(ui, style::PAGE_MAX_W, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = style::SP_8;
                        self.quick_field(ui, &ctx);
                        if let Some(name) = self.new_group.as_mut() {
                            let r = ui.add(style::field(name, "Group name, then Enter").desired_width(200.0));
                            r.request_focus();
                            if r.lost_focus() {
                                let n = name.trim().to_string();
                                if !n.is_empty() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.vault.groups.contains(&n) {
                                    self.vault.groups.push(n);
                                    self.mark_dirty(&ctx);
                                }
                                self.new_group = None;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_2;
                            let more = btn(Kind::Secondary, "").icon(Icon::ChevronDown).tip("More actions").ui(ui);
                            style::dropdown_menu(&more, |ui| {
                                if style::menu_item(ui, Some(Icon::Folder), "New group…", "", false).clicked() {
                                    self.new_group = Some(String::new());
                                    ui.close();
                                }
                                if style::menu_item(ui, Some(Icon::File), "Import ~/.ssh/config", "", false).clicked() {
                                    self.run_ssh_config_import(&ctx);
                                    ui.close();
                                }
                                style::menu_separator(ui);
                                if style::menu_item(ui, Some(Icon::Terminal), "Open local terminal", "Ctrl+Shift+T", false).clicked() {
                                    self.open_local(&ctx);
                                    ui.close();
                                }
                                if style::menu_item(ui, Some(Icon::Folder), "Browse files (SFTP)", "", false).clicked() {
                                    self.active = crate::app::Active::SftpHome;
                                    ui.close();
                                }
                            });
                            if btn(Kind::Primary, "New host").icon(Icon::Plus).ui(ui).clicked() {
                                self.close_editors(&ctx);
                                let h = Host { group: self.group_filter.clone().unwrap_or_default(), ..Default::default() };
                                self.page = Page::Hosts;
                                self.host_editor = Some((h, String::new(), true));
                            }
                            ui.add_space(style::SP_12);
                            if style::icon_btn_sel(ui, Icon::List, "List view", self.host_list_view, style::ACCENT_FG).clicked() {
                                self.host_list_view = true;
                            }
                            if style::icon_btn_sel(ui, Icon::Grid, "Grid view", !self.host_list_view, style::ACCENT_FG).clicked() {
                                self.host_list_view = false;
                            }
                        });
                    });
                });
            });
    }

    /// The filter field; typing user@host turns it into quick connect (QC-1, QC-3).
    fn quick_field(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let q = self.search.trim().to_string();
        let quick = q.contains('@') || q.starts_with("ssh ");
        let fid = egui::Id::unique("quick_connect_field");
        let focused = ctx.memory(|m| m.has_focus(fid));
        let w = 460.0_f32.min(ui.available_width() * 0.55).max(220.0);
        egui::Frame::new()
            .fill(style::bg_input())
            .corner_radius(CornerRadius::same(style::R_SM))
            .stroke(Stroke::new(1.0, if focused { style::ACCENT_FG } else { style::border_default() }))
            .inner_margin(egui::Margin { left: 10, right: 3, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_width(w - 13.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_4;
                    style::icon(ui, if quick { Icon::Lightning } else { Icon::Search }, 14.0, if quick { style::ACCENT_FG } else { style::TEXT_TERTIARY });
                    let trailing = if quick { 96.0 } else if q.is_empty() { 4.0 } else { 34.0 };
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .id(fid)
                            .frame(egui::Frame::new())
                            .hint_text(RichText::new("Search hosts or type user@host to connect").color(style::TEXT_TERTIARY))
                            .desired_width(ui.available_width() - trailing)
                            .font(style::ui_font(style::TS_BODY))
                            .margin(vec2(4.0, 7.0))
                            .min_size(vec2(0.0, style::H_CONTROL + 2.0))
                            .align(egui::Align2::LEFT_CENTER),
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.search.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if quick {
                            let clicked = btn(Kind::Primary, "Connect ↵").small().ui(ui).clicked();
                            if enter || clicked {
                                if let Some(h) = crate::app::parse_quick(&q) {
                                    self.search.clear();
                                    self.connect_host(h, ctx);
                                }
                            }
                        } else if !q.is_empty() && style::icon_btn(ui, Icon::Close, "Clear").clicked() {
                            self.search.clear();
                        }
                    });
                });
            });
    }

    /// First run: no hosts yet. Type an address and continue into the host editor (HO-8).
    fn create_host_empty(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let id = egui::Id::unique("create_host_addr");
        let mut addr: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
        ui.add_space(empty_top(ui));
        ui.vertical_centered(|ui| {
            empty_tile(ui, Icon::Server);
            ui.add_space(style::SP_16);
            ui.label(RichText::new("Create your first host").size(style::TS_PANEL).semibold().color(style::TEXT_PRIMARY));
            ui.add_space(style::SP_4);
            ui.label(RichText::new("Save connection details once, then connect in one click.").color(style::TEXT_SECONDARY));
            ui.add_space(style::SP_20);
            let r = ui.add(style::field(&mut addr, "IP address or hostname").desired_width(360.0));
            ui.add_space(style::SP_8);
            let go = btn(Kind::Primary, "Continue").width(360.0).ui(ui).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if go && !addr.trim().is_empty() {
                self.host_editor = Some((Host { address: addr.trim().to_string(), label: addr.trim().to_string(), ..Default::default() }, String::new(), true));
                addr.clear();
            }
            ui.add_space(style::SP_16);
            ui.label(RichText::new("or").color(style::TEXT_TERTIARY).size(style::TS_SMALL));
            ui.add_space(style::SP_8);
            let w = 360.0;
            ui.allocate_ui_with_layout(vec2(w, style::H_CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = style::SP_8;
                let half = (w - style::SP_8) / 2.0;
                if btn(Kind::Secondary, "Import ~/.ssh/config").icon(Icon::File).width(half).ui(ui).clicked() {
                    self.run_ssh_config_import(&ctx);
                }
                if btn(Kind::Secondary, "Local terminal").icon(Icon::Terminal).width(half).ui(ui).clicked() {
                    self.open_local(&ctx);
                }
            });
            ui.add_space(style::SP_32);
            ui.horizontal(|ui| {
                let steps = [("1", "Add a host"), ("2", "Connect"), ("3", "Ask the AI for help")];
                let tw: f32 = 3.0 * 150.0;
                ui.add_space(((ui.available_width() - tw) / 2.0).max(0.0));
                for (n, t) in steps {
                    ui.allocate_ui_with_layout(vec2(150.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        ui.painter().circle_stroke(r.center(), 8.5, style::stroke_default());
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, style::sb(style::TS_MICRO), style::TEXT_TERTIARY);
                        ui.label(RichText::new(t).color(style::TEXT_TERTIARY).size(style::TS_SMALL));
                    });
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(id, addr));
    }

    fn hosts_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.vault.hosts.is_empty() && self.search.trim().is_empty() {
            self.create_host_empty(ui);
            return;
        }

        let q = self.search.trim().to_lowercase();
        let quick = q.contains('@') || q.starts_with("ssh ");
        let matches = |h: &Host| -> bool {
            q.is_empty()
                || quick
                || h.title().to_lowercase().contains(&q)
                || h.address.to_lowercase().contains(&q)
                || h.username.to_lowercase().contains(&q)
                || h.tags.iter().any(|t| t.to_lowercase().contains(&q))
        };

        // Groups as a filter-chip row (HO-1, HO-6, HO-7).
        let mut groups: Vec<String> = self.vault.groups.clone();
        for h in &self.vault.hosts {
            if !h.group.is_empty() && !groups.contains(&h.group) {
                groups.push(h.group.clone());
            }
        }
        if !groups.is_empty() {
            let counts: Vec<(String, usize)> = groups.iter().map(|g| (g.clone(), self.vault.hosts.iter().filter(|h| &h.group == g).count())).collect();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if count_chip(ui, self.group_filter.is_none(), "All hosts", self.vault.hosts.len()).clicked() {
                    self.group_filter = None;
                }
                for (g, n) in &counts {
                    let sel = self.group_filter.as_deref() == Some(g.as_str());
                    if count_chip(ui, sel, g, *n).clicked() {
                        self.group_filter = if sel { None } else { Some(g.clone()) };
                    }
                }
                if let Some(g) = self.group_filter.clone() {
                    let m = more_btn(ui, "Group actions");
                    style::dropdown_menu(&m, |ui| {
                        if style::menu_item(ui, Some(Icon::Plus), "New host in this group", "", false).clicked() {
                            self.close_editors(&ctx);
                            self.host_editor = Some((Host { group: g.clone(), ..Default::default() }, String::new(), true));
                            ui.close();
                        }
                        style::menu_separator(ui);
                        if style::menu_item(ui, Some(Icon::Trash), "Delete group…", "", true).clicked() {
                            set_tmp(&ctx, "confirm", Some(Confirm::DeleteGroup(g.clone())));
                            ui.close();
                        }
                    });
                }
            });
            ui.add_space(style::SP_8);
        }

        let gf = self.group_filter.clone();
        let hosts: Vec<Host> = self
            .vault
            .hosts
            .iter()
            .filter(|h| matches(h))
            .filter(|h| match &gf {
                Some(g) => &h.group == g,
                None => true,
            })
            .cloned()
            .collect();
        let heading = match &gf {
            Some(g) => format!("{g} · {}", hosts.len()),
            None => format!("Hosts · {}", hosts.len()),
        };
        style::section_header(ui, &heading, |ui| {
            ui.label(RichText::new("Double-click or Enter to connect").color(style::TEXT_TERTIARY).size(style::TS_MICRO));
        });
        ui.add_space(style::SP_4);
        if hosts.is_empty() {
            if empty_page(ui, Icon::Server, "No hosts match", "Try another search, or add a server with New host.", Some(("New host", Icon::Plus))) {
                self.close_editors(&ctx);
                self.host_editor = Some((Host::default(), String::new(), true));
            }
            return;
        }
        let selected: Option<String> = tmp(&ctx, "sel_host");
        let editing = self.host_editor.as_ref().map(|(h, _, _)| h.id.clone());
        let sel = editing.or(selected.clone());
        let live: Vec<(Option<String>, bool)> = self.sessions.iter().map(|s| (s.host_id.clone(), s.status == crate::app::Status::Connected)).collect();
        let live_of = |h: &Host| live.iter().find(|(id, _)| id.as_deref() == Some(h.id.as_str())).map(|(_, ok)| if *ok { style::SUCCESS } else { style::WARNING });
        let mut last_used: HashMap<String, u64> = HashMap::new();
        for e in &self.vault.history {
            let v = last_used.entry(e.host_id.clone()).or_insert(0);
            *v = (*v).max(e.when);
        }
        let mut act: Option<HostAct> = None;
        if self.host_list_view {
            hosts_table(ui, &hosts, sel.as_deref(), &live_of, &last_used, &groups, &mut act);
        } else {
            Self::grid(ui, &hosts, |ui, w, h| {
                host_card(ui, w, h, sel.as_deref() == Some(h.id.as_str()), live_of(h), &groups, &mut act);
            });
        }
        // Enter connects the selected host when nothing has keyboard focus.
        if act.is_none() && self.open_editor().is_none() && ctx.memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(h) = selected.and_then(|id| hosts.iter().find(|h| h.id == id).cloned()) {
                act = Some(HostAct::Connect(h));
            }
        }
        match act {
            Some(HostAct::Select(id)) => set_tmp(&ctx, "sel_host", Some(id)),
            Some(HostAct::Connect(h)) => self.connect_host(h, &ctx),
            Some(HostAct::Sftp(h)) => self.sftp_for_host(h, &ctx),
            Some(HostAct::Edit(h)) => {
                self.close_editors(&ctx);
                set_tmp(&ctx, "sel_host", Some(h.id.clone()));
                self.host_editor = Some((h, String::new(), false));
            }
            Some(HostAct::Duplicate(h)) => {
                let mut d = h.clone();
                d.id = Host::default().id;
                d.label = format!("{} copy", h.title());
                // The copy gets its own icon file (deleted again if the new host isn't saved).
                d.icon = h.icon.as_deref().and_then(|n| crate::host_icons::duplicate(&crate::host_icons::dir(), n, &d.id));
                self.close_editors(&ctx);
                self.host_icon.staged.extend(d.icon.clone());
                self.host_editor = Some((d, String::new(), true));
            }
            Some(HostAct::Delete(h)) => set_tmp(&ctx, "confirm", Some(Confirm::DeleteHost(h.id.clone(), h.title()))),
            Some(HostAct::Move(id, g)) => {
                if let Some(h) = self.vault.hosts.iter_mut().find(|h| h.id == id) {
                    h.group = g;
                }
                self.mark_dirty(&ctx);
            }
            Some(HostAct::Copy(text, what)) => {
                ctx.copy_text(text);
                self.toast(&ctx, format!("Copied the {what}"));
            }
            None => {}
        }
    }

    /// Opens SFTP for a saved host: reuses a connected session, or connects first.
    fn sftp_for_host(&mut self, h: Host, ctx: &egui::Context) {
        self.open_sftp_for_host(h, ctx);
    }

    // ---------- Editors (side sheet with a sticky footer: ED-1, ED-6) ----------

    fn open_editor(&self) -> Option<Ed> {
        if self.host_editor.is_some() {
            Some(Ed::Host)
        } else if self.key_editor.is_some() {
            Some(Ed::Key)
        } else if self.snippet_editor.is_some() {
            Some(Ed::Snippet)
        } else if self.forward_editor.is_some() {
            Some(Ed::Forward)
        } else {
            None
        }
    }

    fn editor_title(&self, kind: Ed) -> (&'static str, bool) {
        match kind {
            Ed::Host => {
                let n = self.host_editor.as_ref().is_some_and(|e| e.2);
                (if n { "New host" } else { "Edit host" }, n)
            }
            Ed::Key => {
                let n = self.key_editor.as_ref().is_some_and(|e| e.2);
                (if n { "New key" } else { "Key" }, n)
            }
            Ed::Snippet => {
                let n = self.snippet_editor.as_ref().is_some_and(|e| e.1);
                (if n { "New snippet" } else { "Edit snippet" }, n)
            }
            Ed::Forward => {
                let n = self.forward_editor.as_ref().is_some_and(|e| e.1);
                (if n { "New rule" } else { "Edit rule" }, n)
            }
        }
    }

    fn editor_sheet(&mut self, ctx: &egui::Context, content: Rect, kind: Ed, t: f32) {
        let w = SHEET_W.min(content.width());
        let (title, is_new) = self.editor_title(kind);
        let mut act = EdAct::default();
        egui::Area::new(tid("editor_sheet")).order(egui::Order::Middle).fixed_pos(content.min).constrain(false).movable(false).show(ctx, |ui| {
            // The backdrop takes the clicks meant for the page behind the sheet.
            let (bg, _) = ui.allocate_exact_size(content.size(), Sense::click());
            ui.painter().rect_filled(bg, 0.0, style::BG_BACKDROP.gamma_multiply(t));
            let x0 = content.right() - w * (0.25 + 0.75 * t);
            let sheet = Rect::from_min_size(pos2(x0, content.top()), vec2(w, content.height()));
            ui.painter().add(style::SHADOW_DIALOG.as_shape(sheet, CornerRadius::ZERO));
            ui.painter().rect_filled(sheet, 0.0, style::bg_sheet());
            ui.painter().vline(sheet.left(), sheet.y_range(), style::stroke_default());
            let header = Rect::from_min_size(sheet.min, vec2(w, 56.0));
            let footer = Rect::from_min_max(pos2(sheet.left(), sheet.bottom() - 60.0), sheet.max);
            let body = Rect::from_min_max(pos2(sheet.left() + 1.0, header.bottom()), pos2(sheet.right(), footer.top()));

            let mut hdr = ui.new_child(UiBuilder::new().max_rect(header.shrink2(vec2(20.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            hdr.label(RichText::new(title).size(style::TS_PANEL).semibold().color(style::TEXT_PRIMARY));
            hdr.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = style::SP_2;
                if style::icon_btn(ui, Icon::Close, "Close (Esc)").clicked() {
                    act.close = true;
                }
                if !is_new {
                    let m = more_btn(ui, "More");
                    style::dropdown_menu(&m, |ui| {
                        if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                            act.delete = true;
                            ui.close();
                        }
                    });
                }
            });
            ui.painter().hline(header.x_range(), header.bottom() - 0.5, style::stroke_subtle());

            let mut body_ui = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            body_ui.set_clip_rect(body);
            egui::ScrollArea::vertical().id_salt(("sheet_body", kind as u8)).auto_shrink([false; 2]).show(&mut body_ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 8, bottom: 20 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match kind {
                        Ed::Host => self.host_form(ui),
                        Ed::Key => self.key_form(ui),
                        Ed::Snippet => self.snippet_form(ui),
                        Ed::Forward => self.forward_form(ui),
                    }
                });
            });

            ui.painter().hline(footer.x_range(), footer.top() + 0.5, style::stroke_subtle());
            let mut f = ui.new_child(UiBuilder::new().max_rect(footer.shrink2(vec2(20.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            self.editor_footer(&mut f, kind, &mut act);
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) && tmp::<Confirm>(ctx, "confirm").is_none() {
            act.close = true;
        }
        self.apply_editor(ctx, kind, act);
    }

    fn editor_footer(&mut self, ui: &mut egui::Ui, kind: Ed, act: &mut EdAct) {
        ui.spacing_mut().item_spacing.x = style::SP_8;
        if btn(Kind::Ghost, "Cancel").ui(ui).clicked() {
            act.close = true;
        }
        if kind == Ed::Snippet {
            let sessions: Vec<(u64, String)> = self.sessions.iter().map(|s| (s.id, s.title.clone())).collect();
            let script = self.snippet_editor.as_ref().map(|s| s.0.script.clone()).unwrap_or_default();
            let mut run_in: Vec<u64> = vec![];
            let b = btn(Kind::Secondary, "Run in…").icon(Icon::Play).enabled(!sessions.is_empty() && !script.trim().is_empty()).tip("Run this script in an open session").ui(ui);
            style::dropdown_menu(&b, |ui| {
                for (id, t) in &sessions {
                    if style::menu_item(ui, Some(Icon::Terminal), t, "", false).clicked() {
                        run_in.push(*id);
                        ui.close();
                    }
                }
                style::menu_separator(ui);
                if style::menu_item(ui, Some(Icon::Play), "All open sessions", "", false).clicked() {
                    run_in = sessions.iter().map(|s| s.0).collect();
                    ui.close();
                }
            });
            for id in run_in {
                self.run_command(id, &script);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match kind {
            Ed::Host => {
                let ok = self.host_editor.as_ref().is_some_and(|(h, _, _)| !h.address.trim().is_empty());
                if btn(Kind::Primary, "Save").enabled(ok).ui(ui).clicked() {
                    act.save = true;
                }
                if btn(Kind::Secondary, "Save & connect").icon(Icon::Plug).enabled(ok).ui(ui).clicked() {
                    act.save = true;
                    act.connect = true;
                }
            }
            _ => {
                if btn(Kind::Primary, "Save").ui(ui).clicked() {
                    act.save = true;
                }
            }
        });
    }

    fn apply_editor(&mut self, ctx: &egui::Context, kind: Ed, act: EdAct) {
        if act.delete {
            let c = match kind {
                Ed::Host => self.host_editor.as_ref().map(|(h, _, _)| Confirm::DeleteHost(h.id.clone(), h.title())),
                Ed::Key => self.key_editor.as_ref().map(|(k, _, _)| Confirm::DeleteKey(k.id.clone(), k.label.clone())),
                Ed::Snippet => self.snippet_editor.as_ref().map(|(s, _)| Confirm::DeleteSnippet(s.id.clone(), s.label.clone())),
                Ed::Forward => self.forward_editor.as_ref().map(|(r, _)| Confirm::DeleteRule(r.id.clone(), if r.label.is_empty() { "this rule".into() } else { r.label.clone() })),
            };
            set_tmp(ctx, "confirm", c);
            return;
        }
        if act.save {
            match kind {
                Ed::Host => {
                    let Some((h, mut password, _)) = self.host_editor.take() else { return };
                    if !password.is_empty() && !self.demo {
                        if let Err(e) = vault::secret_set(&format!("host:{}", h.id), &password) {
                            self.toast(ctx, format!("Password not saved: {e}"));
                        }
                    }
                    crate::credentials::wipe(&mut password);
                    forget_secret_field(ctx, host_password_field_id());
                    if !h.group.is_empty() && !self.vault.groups.contains(&h.group) {
                        self.vault.groups.push(h.group.clone());
                    }
                    let old_icon = self.vault.hosts.iter().find(|x| x.id == h.id).and_then(|x| x.icon.clone());
                    match self.vault.hosts.iter_mut().find(|x| x.id == h.id) {
                        Some(x) => *x = h.clone(),
                        None => self.vault.hosts.push(h.clone()),
                    }
                    // A replaced or removed icon, and images tried but not kept, are deleted.
                    let hosts = &self.vault.hosts;
                    let in_use = |n: &str| hosts.iter().any(|x| x.icon.as_deref() == Some(n));
                    for n in crate::host_icons::finish_edit(&crate::host_icons::dir(), &mut self.host_icon.staged, old_icon.as_deref(), h.icon.as_deref(), &in_use) {
                        crate::host_icons::forget(ctx, &n);
                    }
                    self.mark_dirty(ctx);
                    if act.connect {
                        self.connect_host(h, ctx);
                    }
                }
                Ed::Key => {
                    let Some((mut k, mut pass, is_new)) = self.key_editor.take() else { return };
                    if !self.demo {
                        if !k.private_key.is_empty() {
                            // No new key reaches the vault file without the keychain.
                            match vault::seal(&k.private_key) {
                                Ok(enc) => {
                                    k.private_key_enc = enc;
                                    k.problem = None;
                                }
                                Err(e) => {
                                    self.toast(ctx, format!("Key not saved: {e}"));
                                    self.key_editor = Some((k, pass, is_new));
                                    return;
                                }
                            }
                        } else if k.problem.is_none() {
                            // The person removed the key text.
                            k.private_key_enc.clear();
                        }
                    }
                    if !pass.is_empty() && !self.demo {
                        if let Err(e) = vault::secret_set(&format!("key:{}", k.id), &pass) {
                            self.toast(ctx, format!("Passphrase not saved: {e}"));
                        }
                    }
                    crate::credentials::wipe(&mut pass);
                    forget_secret_field(ctx, key_private_field_id());
                    forget_secret_field(ctx, key_passphrase_field_id());
                    match self.vault.keys.iter_mut().find(|x| x.id == k.id) {
                        Some(x) => *x = k,
                        None => self.vault.keys.push(k),
                    }
                    self.mark_dirty(ctx);
                }
                Ed::Snippet => {
                    let Some((mut s, _)) = self.snippet_editor.take() else { return };
                    if s.label.trim().is_empty() {
                        s.label = s.script.lines().next().unwrap_or("Snippet").chars().take(40).collect();
                    }
                    match self.vault.snippets.iter_mut().find(|x| x.id == s.id) {
                        Some(x) => *x = s,
                        None => self.vault.snippets.push(s),
                    }
                    self.mark_dirty(ctx);
                }
                Ed::Forward => {
                    let Some((r, _)) = self.forward_editor.take() else { return };
                    match self.vault.forwards.iter_mut().find(|x| x.id == r.id) {
                        Some(x) => *x = r,
                        None => self.vault.forwards.push(r),
                    }
                    self.mark_dirty(ctx);
                }
            }
        } else if act.close {
            self.close_editors(ctx);
        }
    }

    fn host_form(&mut self, ui: &mut egui::Ui) {
        let groups = self.vault.groups.clone();
        let keys: Vec<(String, String)> = self.vault.keys.iter().map(|k| (k.id.clone(), k.label.clone())).collect();
        let hosts: Vec<(String, String)> = self.vault.hosts.iter().map(|h| (h.id.clone(), h.title())).collect();
        let snippets: Vec<(String, String)> = self.vault.snippets.iter().map(|s| (s.id.clone(), s.label.clone())).collect();
        let theme_names: Vec<&'static str> = term::themes().iter().map(|t| t.name).collect();
        let Some((h, password, is_new)) = self.host_editor.as_mut() else { return };
        let full = f32::INFINITY;

        // The icon first: it's what the host looks like everywhere else.
        form_section(ui, "Icon");
        icon_row(ui, h, &mut self.host_icon);
        ui.add_space(style::SP_16);

        form_section(ui, "Connection");
        form_row(ui, "Address", |ui| {
            ui.add(style::field_mono(&mut h.address, "IP or hostname").desired_width(full));
            if h.address.trim().is_empty() {
                helper(ui, "Required to save.", false);
            }
        });
        ui.columns(2, |c| {
            form_row(&mut c[0], "Port", |ui| {
                num_field(ui, "host_port", &mut h.port, 1, 65535, full);
            });
            form_row(&mut c[1], "Keep-alive (seconds)", |ui| {
                num_field(ui, "host_keepalive", &mut h.keepalive_secs, 0, 3600, full);
            });
        });
        form_row(ui, "Username", |ui| {
            ui.add(style::field_mono(&mut h.username, "root").desired_width(full));
        });
        form_row(ui, "Password", |ui| {
            ui.add(style::field(password, if *is_new { "Optional" } else { "•••••• (saved)" }).id(host_password_field_id()).password(true).desired_width(full));
            clear_secret_undoer(ui.ctx(), host_password_field_id());
            helper(ui, if *is_new { "Kept in the system's credential store, not in the vault file." } else { "Leave empty to keep the saved password." }, false);
        });
        form_row(ui, "Key", |ui| {
            let name = h.key_id.as_ref().and_then(|k| keys.iter().find(|x| &x.0 == k)).map(|x| x.1.clone()).unwrap_or_else(|| "No key".into());
            style::select("host_key", name).width(ui.available_width()).icon(Icon::Key).show(ui, |ui| {
                if style::select_option(ui, h.key_id.is_none(), "No key").clicked() {
                    h.key_id = None;
                }
                for (id, label) in &keys {
                    if style::select_option(ui, h.key_id.as_deref() == Some(id.as_str()), label).clicked() {
                        h.key_id = Some(id.clone());
                    }
                }
            });
        });
        form_row(ui, "Jump host", |ui| {
            let name = h.jump_host.as_ref().and_then(|k| hosts.iter().find(|x| &x.0 == k)).map(|x| x.1.clone()).unwrap_or_else(|| "Direct connection".into());
            let my_id = h.id.clone();
            style::select("host_jump", name).width(ui.available_width()).show(ui, |ui| {
                if style::select_option(ui, h.jump_host.is_none(), "Direct connection").clicked() {
                    h.jump_host = None;
                }
                for (id, label) in hosts.iter().filter(|x| x.0 != my_id) {
                    if style::select_option(ui, h.jump_host.as_deref() == Some(id.as_str()), label).clicked() {
                        h.jump_host = Some(id.clone());
                    }
                }
            });
        });
        style::toggle(ui, &mut h.forward_agent, "Forward SSH agent");
        helper(
            ui,
            "Lets programs on this server use your local SSH agent keys. Only enable for servers you fully trust.",
            false,
        );
        ui.add_space(style::SP_12);

        form_section(ui, "Details");
        form_row(ui, "Label", |ui| {
            ui.add(style::field(&mut h.label, "e.g. web-01").desired_width(full));
        });
        form_row(ui, "Group", |ui| {
            let name = if h.group.is_empty() { "No group".to_string() } else { h.group.clone() };
            style::select("host_group", name).width(ui.available_width()).icon(Icon::Folder).show(ui, |ui| {
                if style::select_option(ui, h.group.is_empty(), "No group").clicked() {
                    h.group.clear();
                }
                for g in &groups {
                    if style::select_option(ui, &h.group == g, g).clicked() {
                        h.group = g.clone();
                    }
                }
            });
        });
        form_row(ui, "Tags", |ui| {
            let mut tags = h.tags.join(", ");
            if ui.add(style::field(&mut tags, "web, production").desired_width(full)).changed() {
                h.tags = tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
            }
            helper(ui, "Separate tags with commas.", false);
        });

        form_section(ui, "Session");
        form_row(ui, "Startup snippet", |ui| {
            let name = h.startup_snippet.as_ref().and_then(|k| snippets.iter().find(|x| &x.0 == k)).map(|x| x.1.clone()).unwrap_or_else(|| "None".into());
            style::select("host_startup", name).width(ui.available_width()).icon(Icon::Braces).show(ui, |ui| {
                if style::select_option(ui, h.startup_snippet.is_none(), "None").clicked() {
                    h.startup_snippet = None;
                }
                for (id, label) in &snippets {
                    if style::select_option(ui, h.startup_snippet.as_deref() == Some(id.as_str()), label).clicked() {
                        h.startup_snippet = Some(id.clone());
                    }
                }
            });
        });
        form_row(ui, "Terminal theme", |ui| {
            let name = h.theme.clone().unwrap_or_else(|| "Default".into());
            style::select("host_theme", name).width(ui.available_width()).icon(Icon::Palette).show(ui, |ui| {
                if style::select_option(ui, h.theme.is_none(), "Default").clicked() {
                    h.theme = None;
                }
                for t in &theme_names {
                    if style::select_option(ui, h.theme.as_deref() == Some(*t), t).clicked() {
                        h.theme = Some(t.to_string());
                    }
                }
            });
        });
        form_row(ui, "Environment variables", |ui| {
            let mut env = h.env.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
            if ui.add(mono_area(&mut env, "KEY=value", 2)).changed() {
                h.env = env.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.to_string())).collect();
            }
            helper(ui, "One KEY=value per line.", false);
        });

        form_section(ui, "AI");
        form_row(ui, "Operating system", |ui| {
            ui.add(style::field(&mut h.os_hint, "ubuntu, debian, alpine, freebsd, windows…").desired_width(full));
            helper(ui, "Helps the AI pick the right commands.", false);
        });
        if crate::policy::get().disable_ai {
            let mut off = false;
            ui.add_enabled_ui(false, |ui| style::toggle(ui, &mut off, "AI assistant in this host's sessions"));
            helper(ui, crate::policy::MANAGED_HINT, false);
        } else {
            style::toggle(ui, &mut h.ai_enabled, "AI assistant in this host's sessions");
        }
        ui.add_space(style::SP_12);

        form_section(ui, "Notes");
        ui.add(egui::TextEdit::multiline(&mut h.notes).hint_text(RichText::new("Anything worth remembering about this server").color(style::TEXT_TERTIARY)).desired_rows(3).desired_width(full).margin(vec2(10.0, 7.0)));
    }

    // ---------- Keychain ----------

    fn keychain_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_heading(ui, "Keychain", "SSH keys for logging into your servers without passwords.", |ui| {
            let gen = btn(Kind::Primary, "Generate key").icon(Icon::Plus).ui(ui);
            let imp = btn(Kind::Secondary, "Import").icon(Icon::Upload).ui(ui);
            let mut pick: Option<&str> = None;
            style::dropdown_menu(&gen, |ui| {
                style::menu_header(ui, "Key type");
                if style::menu_item(ui, Some(Icon::Key), "Ed25519", "Recommended", false).clicked() {
                    pick = Some("ed25519");
                    ui.close();
                }
                if style::menu_item(ui, Some(Icon::Key), "RSA 4096", "Older servers", false).clicked() {
                    pick = Some("rsa");
                    ui.close();
                }
                if style::menu_item(ui, Some(Icon::Key), "ECDSA P-256", "", false).clicked() {
                    pick = Some("ecdsa");
                    ui.close();
                }
            });
            if let Some(alg) = pick {
                match generate_key(alg) {
                    Ok(k) => {
                        self.close_editors(&ctx);
                        self.key_editor = Some((k, String::new(), true));
                    }
                    Err(e) => self.toast(&ctx, format!("Could not generate: {e}")),
                }
            }
            style::dropdown_menu(&imp, |ui| {
                if style::menu_item(ui, Some(Icon::File), "From file…", "", false).clicked() {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new().set_title("Choose a private key").pick_file() {
                        match std::fs::read_to_string(&path) {
                            Ok(text) => {
                                let mut k = SshKey { label: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), private_key: text, ..Default::default() };
                                describe_key(&mut k, None);
                                self.close_editors(&ctx);
                                self.key_editor = Some((k, String::new(), true));
                            }
                            Err(e) => self.toast(&ctx, format!("Could not read the file: {e}")),
                        }
                    }
                }
                if style::menu_item(ui, Some(Icon::Copy), "Paste a key", "", false).clicked() {
                    self.close_editors(&ctx);
                    self.key_editor = Some((SshKey { label: "Imported key".into(), ..Default::default() }, String::new(), true));
                    ui.close();
                }
            });
        });
        if self.vault.keys.is_empty() {
            if empty_page(ui, Icon::Key, "No keys yet", "Generate a key, then copy its public part to your servers — or use “Install on host” with a session open.", Some(("Generate Ed25519 key", Icon::Plus))) {
                match generate_key("ed25519") {
                    Ok(k) => self.key_editor = Some((k, String::new(), true)),
                    Err(e) => self.toast(&ctx, format!("Could not generate: {e}")),
                }
            }
            return;
        }
        let mut problems = self.vault.keys.iter().filter_map(|k| k.problem.as_deref());
        if let Some(first) = problems.next() {
            let n = 1 + problems.count();
            callout(ui, Tone::Danger, &format!("{n} key(s) need the system keychain: {first}"));
            ui.add_space(style::SP_8);
        }
        style::section_header(ui, &format!("Keys · {}", self.vault.keys.len()), |_| {});
        ui.add_space(style::SP_4);
        let keys = self.vault.keys.clone();
        let editing = self.key_editor.as_ref().map(|(k, _, _)| k.id.clone());
        let mut open = None;
        let mut del = None;
        Self::grid(ui, &keys, |ui, w, k| {
            let fp = fingerprint(&k.public_key).map(|f| short_fp(&f)).unwrap_or_else(|| "no public key".into());
            let kind = k.kind.trim_start_matches("ssh-").to_string();
            let resp = item_card(ui, w, 64.0, Tile::Icon(Icon::Key), &k.label, &kind, &fp, editing.as_deref() == Some(k.id.as_str()), None, 0.0);
            if resp.clicked() {
                open = Some(k.clone());
            }
            style::context_menu(&resp, |ui| {
                if style::menu_item(ui, Some(Icon::Edit), "Open", "", false).clicked() {
                    open = Some(k.clone());
                    ui.close();
                }
                if style::menu_item_ex(ui, Some(Icon::Copy), "Copy public key", "", false, !k.public_key.is_empty()).clicked() {
                    ui.ctx().copy_text(k.public_key.clone());
                    ui.close();
                }
                style::menu_separator(ui);
                if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                    del = Some(Confirm::DeleteKey(k.id.clone(), k.label.clone()));
                    ui.close();
                }
            });
        });
        if let Some(k) = open {
            self.close_editors(&ctx);
            self.key_editor = Some((k, String::new(), false));
        }
        if del.is_some() {
            set_tmp(&ctx, "confirm", del);
        }
    }

    fn key_form(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let sessions: Vec<(u64, String)> = self.sessions.iter().filter(|s| !s.is_local).map(|s| (s.id, s.title.clone())).collect();
        let Some((k, pass, is_new)) = self.key_editor.as_mut() else { return };
        let mut install: Option<(u64, String)> = None;
        let full = f32::INFINITY;
        form_section(ui, "Key");
        form_row(ui, "Label", |ui| {
            ui.add(style::field(&mut k.label, "My laptop key").desired_width(full));
        });
        // The private key is masked unless revealed (ED-7).
        let reveal_key = format!("reveal_{}", k.id);
        let empty = k.private_key.trim().is_empty();
        let revealed = empty || tmp::<bool>(&ctx, &reveal_key).unwrap_or(false);
        ui.horizontal(|ui| {
            style::field_label(ui, "Private key");
            if !empty {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if btn(Kind::Ghost, if revealed { "Hide" } else { "Reveal" }).small().ui(ui).clicked() {
                        set_tmp(&ctx, &reveal_key, Some(!revealed));
                    }
                });
            }
        });
        ui.add_space(style::SP_2);
        let mut changed = false;
        if revealed {
            changed |= ui.add(mono_area(&mut k.private_key, "-----BEGIN OPENSSH PRIVATE KEY-----", 6).id(key_private_field_id())).changed();
            clear_secret_undoer(&ctx, key_private_field_id());
        } else {
            egui::Frame::new().fill(style::bg_input()).stroke(style::stroke_default()).corner_radius(CornerRadius::same(style::R_SM)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let lines = k.private_key.lines().count();
                ui.label(RichText::new("•••••••••••••••••••••••••••••••••").font(style::mono(style::TS_SMALL)).color(style::TEXT_TERTIARY));
                ui.label(RichText::new(format!("Hidden · {lines} lines")).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            });
        }
        if let Some(p) = &k.problem {
            helper(ui, p, true);
        }
        ui.add_space(style::SP_12);
        form_row(ui, "Passphrase", |ui| {
            changed |= ui.add(style::field(pass, "Only if the key has one").id(key_passphrase_field_id()).password(true).desired_width(full)).changed();
            clear_secret_undoer(&ctx, key_passphrase_field_id());
        });
        if changed {
            describe_key(k, Some(pass.as_str()).filter(|p| !p.is_empty()));
        }
        if !k.kind.is_empty() || !k.public_key.is_empty() {
            form_section(ui, "Public part");
            ui.horizontal(|ui| {
                if !k.kind.is_empty() {
                    style::tag(ui, &k.kind, Tone::Neutral);
                }
                if let Some(fp) = fingerprint(&k.public_key) {
                    ui.label(RichText::new(short_fp(&fp)).font(style::mono(style::TS_SMALL)).color(style::TEXT_SECONDARY)).on_hover_text(fp);
                }
            });
            ui.add_space(style::SP_8);
            let mut pubk = k.public_key.clone();
            ui.add(mono_area(&mut pubk, "", 3).interactive(false));
            ui.add_space(style::SP_8);
            ui.horizontal(|ui| {
                if btn(Kind::Secondary, "Copy public key").icon(Icon::Copy).small().enabled(!k.public_key.is_empty()).ui(ui).clicked() {
                    ui.ctx().copy_text(k.public_key.clone());
                }
                if !k.public_key.is_empty() {
                    let b = btn(Kind::Secondary, "Install on host").icon(Icon::ChevronDown).small().enabled(!sessions.is_empty()).tip(if sessions.is_empty() { "Open an SSH session first" } else { "Adds it to ~/.ssh/authorized_keys" }).ui(ui);
                    style::dropdown_menu(&b, |ui| {
                        style::menu_header(ui, "Open sessions");
                        for (id, t) in &sessions {
                            if style::menu_item(ui, Some(Icon::Terminal), t, "", false).clicked() {
                                install = Some((*id, k.public_key.clone()));
                                ui.close();
                            }
                        }
                    });
                }
            });
        } else if *is_new && !empty {
            helper(ui, "This doesn't look like a private key yet (or it needs its passphrase).", true);
        }
        if let Some((sid, pk)) = install {
            match install_pubkey_command(&pk) {
                Some(cmd) => {
                    self.run_command(sid, &cmd);
                    self.toast(&ctx, "Sent the install command to the session.");
                }
                None => {
                    self.toast_error(&ctx, "Public key is empty or contains invalid line breaks.");
                }
            }
        }
    }

    // ---------- Port forwarding ----------

    fn forwarding_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut new_rule = false;
        page_heading(ui, "Port forwarding", "Local: reach a server-side port from this computer. Remote: expose a local port on the server. Dynamic: a SOCKS5 proxy.", |ui| {
            new_rule = btn(Kind::Primary, "New rule").icon(Icon::Plus).ui(ui).clicked();
        });
        if self.vault.forwards.is_empty() {
            new_rule |= empty_page(ui, Icon::Forward, "No rules yet", "For example: local port 5433 → the database's port 5432, through your web server.", Some(("New rule", Icon::Plus)));
        } else {
            style::section_header(ui, &format!("Rules · {}", self.vault.forwards.len()), |_| {});
            ui.add_space(style::SP_4);
            let rules = self.vault.forwards.clone();
            let mut start = None;
            let mut stop = None;
            let mut edit = None;
            let mut del = None;
            list_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                for (n, r) in rules.iter().enumerate() {
                    if n > 0 {
                        style::divider(ui);
                    }
                    let host = self.vault.hosts.iter().find(|h| h.id == r.host_id).map(|h| h.title()).unwrap_or_else(|| "no host".into());
                    let running = self.forward_running(&r.id);
                    let status = self.forward_status.get(&r.id).cloned().unwrap_or_default();
                    let desc = match r.kind {
                        ForwardKind::Local => format!("{}:{} → {}:{}", r.bind_address, r.local_port, r.destination, r.destination_port),
                        ForwardKind::Remote => format!("server :{} → {}:{}", r.local_port, r.destination, r.destination_port),
                        ForwardKind::Dynamic => format!("SOCKS5 on {}:{}", r.bind_address, r.local_port),
                    };
                    let (title, sub) = if r.label.is_empty() { (desc.clone(), format!("{} · via {host}", r.kind.name())) } else { (r.label.clone(), format!("{} · {desc} · via {host}", r.kind.name())) };
                    let resp = list_row(ui, 56.0, |ui, rect| {
                        let p = ui.painter();
                        let dot = if running { style::SUCCESS } else if !status.is_empty() && !status.starts_with("Stopped") { style::WARNING } else { style::TEXT_DISABLED };
                        style::status_dot(p, pos2(rect.left() + 18.0, rect.center().y), dot);
                        let tx = rect.left() + 36.0;
                        let mw = rect.width() - 36.0 - 140.0;
                        p.text(pos2(tx, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, style::elide(ui, &title, style::sb(style::TS_BODY), mw), style::sb(style::TS_BODY), style::TEXT_PRIMARY);
                        let s = if status.is_empty() || running { sub.clone() } else { format!("{sub} · {status}") };
                        p.text(pos2(tx, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, style::elide(ui, &s, style::mono(style::TS_SMALL), mw), style::mono(style::TS_SMALL), style::TEXT_TERTIARY);
                    });
                    let actions = Rect::from_min_max(pos2(resp.rect.right() - 140.0, resp.rect.top()), pos2(resp.rect.right() - 12.0, resp.rect.bottom()));
                    let mut a = ui.new_child(UiBuilder::new().max_rect(actions).layout(egui::Layout::right_to_left(egui::Align::Center)));
                    a.spacing_mut().item_spacing.x = style::SP_8;
                    let m = more_btn(&mut a, "More");
                    let mut on = running;
                    if style::toggle(&mut a, &mut on, "").on_hover_text(if running { "Stop the tunnel" } else { "Start the tunnel" }).changed() {
                        if on {
                            start = Some(r.clone());
                        } else {
                            stop = Some(r.id.clone());
                        }
                    }
                    if resp.double_clicked() {
                        edit = Some(r.clone());
                    }
                    let items = |ui: &mut egui::Ui, edit: &mut Option<PortForward>, del: &mut Option<Confirm>| {
                        if style::menu_item(ui, Some(Icon::Edit), "Edit", "", false).clicked() {
                            *edit = Some(r.clone());
                            ui.close();
                        }
                        style::menu_separator(ui);
                        if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                            *del = Some(Confirm::DeleteRule(r.id.clone(), title.clone()));
                            ui.close();
                        }
                    };
                    style::dropdown_menu(&m, |ui| items(ui, &mut edit, &mut del));
                    style::context_menu(&resp, |ui| items(ui, &mut edit, &mut del));
                }
            });
            if let Some(r) = start {
                self.start_forward(r, &ctx);
            }
            if let Some(id) = stop {
                self.stop_forward(&id);
            }
            if let Some(r) = edit {
                self.close_editors(&ctx);
                self.forward_editor = Some((r, false));
            }
            if del.is_some() {
                set_tmp(&ctx, "confirm", del);
            }
        }
        if new_rule {
            self.close_editors(&ctx);
            let r = PortForward { host_id: self.vault.hosts.first().map(|h| h.id.clone()).unwrap_or_default(), ..Default::default() };
            self.forward_editor = Some((r, true));
        }
    }

    fn forward_form(&mut self, ui: &mut egui::Ui) {
        let hosts: Vec<(String, String)> = self.vault.hosts.iter().map(|h| (h.id.clone(), h.title())).collect();
        let Some((r, _)) = self.forward_editor.as_mut() else { return };
        let full = f32::INFINITY;
        form_section(ui, "Rule");
        form_row(ui, "Type", |ui| {
            style::segmented(ui, &mut r.kind, &[(ForwardKind::Local, None, "Local"), (ForwardKind::Remote, None, "Remote"), (ForwardKind::Dynamic, None, "Dynamic")]);
        });
        form_row(ui, "Label", |ui| {
            ui.add(style::field(&mut r.label, "e.g. Database tunnel").desired_width(full));
        });
        form_row(ui, "Through host", |ui| {
            let hn = hosts.iter().find(|h| h.0 == r.host_id).map(|h| h.1.clone());
            style::select("fw_host", hn.clone().unwrap_or_else(|| "Pick a host".into())).width(ui.available_width()).icon(Icon::Server).placeholder(hn.is_none()).show(ui, |ui| {
                for (id, t) in &hosts {
                    if style::select_option(ui, &r.host_id == id, t).clicked() {
                        r.host_id = id.clone();
                    }
                }
            });
        });
        form_section(ui, "Ports");
        form_row(ui, if r.kind == ForwardKind::Remote { "Server bind address and port" } else { "Local bind address and port" }, |ui| {
            ui.horizontal(|ui| {
                ui.add(style::field_mono(&mut r.bind_address, "127.0.0.1").desired_width(ui.available_width() - 110.0));
                num_field(ui, "fw_local_port", &mut r.local_port, 1, 65535, 100.0);
            });
        });
        if r.kind != ForwardKind::Dynamic {
            form_row(ui, if r.kind == ForwardKind::Remote { "Forward to (from this computer)" } else { "Destination (as seen from the server)" }, |ui| {
                ui.horizontal(|ui| {
                    ui.add(style::field_mono(&mut r.destination, "127.0.0.1").desired_width(ui.available_width() - 110.0));
                    num_field(ui, "fw_dest_port", &mut r.destination_port, 1, 65535, 100.0);
                });
            });
        }
    }

    // ---------- Snippets ----------

    fn snippets_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut new_snippet = false;
        page_heading(ui, "Snippets", "Saved commands you can run in any session, from the palette (Ctrl+Shift+K) or as a host's startup snippet.", |ui| {
            new_snippet = btn(Kind::Primary, "New snippet").icon(Icon::Plus).ui(ui).clicked();
        });
        if self.vault.snippets.is_empty() {
            new_snippet |= empty_page(ui, Icon::Braces, "Create snippets from your commands", "Store your most used commands to reuse them in one click, or describe one and let the AI write it.", Some(("New snippet", Icon::Plus)));
        } else {
            style::section_header(ui, &format!("Snippets · {}", self.vault.snippets.len()), |_| {});
            ui.add_space(style::SP_4);
            let snippets = self.vault.snippets.clone();
            let sessions: Vec<(u64, String)> = self.sessions.iter().map(|s| (s.id, s.title.clone())).collect();
            let editing = self.snippet_editor.as_ref().map(|(s, _)| s.id.clone());
            let mut open = None;
            let mut run: Option<(u64, String)> = None;
            let mut del = None;
            Self::grid(ui, &snippets, |ui, w, s| {
                let first = s.script.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
                let n = s.script.lines().filter(|l| !l.trim().is_empty()).count();
                let meta = if n > 1 { format!("{n} lines") } else { String::new() };
                let resp = item_card(ui, w, 64.0, Tile::Icon(Icon::Braces), &s.label, &meta, &first, editing.as_deref() == Some(s.id.as_str()), None, 72.0);
                let r = Rect::from_min_max(pos2(resp.rect.right() - 72.0, resp.rect.top()), pos2(resp.rect.right() - 10.0, resp.rect.bottom()));
                hover_actions(ui, resp.rect, r, ("snippet_card", &s.id), style::SP_2, |a| {
                    if style::icon_btn(a, Icon::Copy, "Copy the command").clicked() {
                        a.ctx().copy_text(s.script.clone());
                    }
                    let rb = btn(Kind::Ghost, "").icon(Icon::Play).enabled(!sessions.is_empty()).tip(if sessions.is_empty() { "Open a session to run it" } else { "Run in a session" }).ui(a);
                    style::dropdown_menu(&rb, |ui| {
                        style::menu_header(ui, "Run in");
                        for (id, t) in &sessions {
                            if style::menu_item(ui, Some(Icon::Terminal), t, "", false).clicked() {
                                run = Some((*id, s.script.clone()));
                                ui.close();
                            }
                        }
                    });
                    Some(rb)
                });
                if resp.clicked() {
                    open = Some(s.clone());
                }
                style::context_menu(&resp, |ui| {
                    if style::menu_item(ui, Some(Icon::Edit), "Edit", "", false).clicked() {
                        open = Some(s.clone());
                        ui.close();
                    }
                    if style::menu_item(ui, Some(Icon::Copy), "Copy command", "", false).clicked() {
                        ui.ctx().copy_text(s.script.clone());
                        ui.close();
                    }
                    style::menu_separator(ui);
                    if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                        del = Some(Confirm::DeleteSnippet(s.id.clone(), s.label.clone()));
                        ui.close();
                    }
                });
            });
            if let Some((id, script)) = run {
                self.run_command(id, &script);
                self.toast(&ctx, "Sent the snippet to the session.");
            }
            if let Some(s) = open {
                self.close_editors(&ctx);
                self.snippet_editor = Some((s, false));
            }
            if del.is_some() {
                set_tmp(&ctx, "confirm", del);
            }
        }
        if new_snippet {
            self.close_editors(&ctx);
            self.snippet_editor = Some((Snippet::default(), true));
        }
    }

    fn snippet_form(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let thinking = self.ai_jobs.values().any(|(_, p)| *p == AiPurpose::Snippet);
        let Some((s, _)) = self.snippet_editor.as_mut() else { return };
        let mut ask = None;
        form_section(ui, "Snippet");
        form_row(ui, "Name", |ui| {
            ui.add(style::field(&mut s.label, "e.g. Restart web stack").desired_width(f32::INFINITY));
        });
        form_row(ui, "Script", |ui| {
            ui.add(mono_area(&mut s.script, "sudo systemctl restart nginx", 8));
        });
        // Inline AI row (PG-7): AI surface, no border.
        egui::Frame::new().fill(style::ai_soft_bg()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin { left: 10, right: 4, top: 3, bottom: 3 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_4;
                style::icon(ui, Icon::Sparkle, 14.0, style::AI_FG);
                if thinking {
                    ui.add_space(style::SP_4);
                    ui.spinner();
                    ui.label(RichText::new("Writing…").color(style::TEXT_SECONDARY));
                } else {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.snippet_ai_prompt)
                            .frame(egui::Frame::new())
                            .hint_text(RichText::new("Describe what it should do… ↵").color(style::TEXT_TERTIARY))
                            .desired_width(ui.available_width() - 84.0)
                            .margin(vec2(4.0, 6.0))
                            .align(egui::Align2::LEFT_CENTER),
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let go = btn(Kind::Ai, "Generate").small().enabled(!self.snippet_ai_prompt.trim().is_empty()).ui(ui).clicked();
                        if (go || enter) && !self.snippet_ai_prompt.trim().is_empty() {
                            ask = Some(self.snippet_ai_prompt.trim().to_string());
                        }
                    });
                }
            });
        });
        ui.add_space(style::SP_4);
        helper(ui, "The AI replaces the script above; review it before you save or run it.", false);
        if let Some(q) = ask {
            self.ask_ai(0, ai::Mode::Command, vec![ai::Msg::user(q)], AiPurpose::Snippet, &ctx);
        }
    }

    // ---------- Known hosts & history ----------

    fn known_hosts_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_heading(ui, "Known hosts", "Server fingerprints you have trusted. TermAI warns you when a server's key changes.", |_| {});
        if self.vault.known_hosts.is_empty() {
            empty_page(ui, Icon::Shield, "Nothing here yet", "Fingerprints appear after your first connection to a server.", None);
            return;
        }
        style::section_header(ui, &format!("Fingerprints · {}", self.vault.known_hosts.len()), |_| {});
        ui.add_space(style::SP_4);
        let cols = [0.30, 0.18, 0.52];
        let mut forget = None;
        list_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            table_header(ui, &["Host", "Algorithm", "Fingerprint (SHA256)"], &cols, None);
            for k in &self.vault.known_hosts {
                style::divider(ui);
                let resp = list_row(ui, style::H_ROW, |ui, rect| {
                    let xs = col_xs(rect, &cols);
                    let p = ui.painter();
                    let cy = rect.center().y;
                    let w0 = xs[1] - xs[0] - 12.0;
                    p.text(pos2(xs[0], cy), egui::Align2::LEFT_CENTER, style::elide(ui, &format!("{}:{}", k.host, k.port), style::sb(style::TS_BODY), w0), style::sb(style::TS_BODY), style::TEXT_PRIMARY);
                    p.text(pos2(xs[1], cy), egui::Align2::LEFT_CENTER, &k.algorithm, style::mono(style::TS_SMALL), style::TEXT_SECONDARY);
                    let fw = rect.right() - xs[2] - 80.0;
                    p.text(pos2(xs[2], cy), egui::Align2::LEFT_CENTER, style::elide(ui, k.fingerprint.trim_start_matches("SHA256:"), style::mono(style::TS_SMALL), fw), style::mono(style::TS_SMALL), style::TEXT_TERTIARY);
                });
                let r = Rect::from_min_max(pos2(resp.rect.right() - 76.0, resp.rect.top()), pos2(resp.rect.right() - 8.0, resp.rect.bottom()));
                let mut a = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
                a.spacing_mut().item_spacing.x = style::SP_2;
                let m = more_btn(&mut a, "More");
                if style::icon_btn(&mut a, Icon::Copy, "Copy fingerprint").clicked() {
                    ctx.copy_text(k.fingerprint.clone());
                }
                let items = |ui: &mut egui::Ui, forget: &mut Option<Confirm>| {
                    if style::menu_item(ui, Some(Icon::Copy), "Copy fingerprint", "", false).clicked() {
                        ui.ctx().copy_text(k.fingerprint.clone());
                        ui.close();
                    }
                    style::menu_separator(ui);
                    if style::menu_item(ui, Some(Icon::Trash), "Forget…", "", true).clicked() {
                        *forget = Some(Confirm::ForgetKnownHost(k.host.clone(), k.port, k.fingerprint.clone()));
                        ui.close();
                    }
                };
                style::dropdown_menu(&m, |ui| items(ui, &mut forget));
                style::context_menu(&resp, |ui| items(ui, &mut forget));
                resp.on_hover_text(&k.fingerprint);
            }
        });
        if forget.is_some() {
            set_tmp(&ctx, "confirm", forget);
        }
    }

    /// History: the saved threads (threads.rs), newest first, to resume or copy.
    fn history_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let has = !self.threads.list.is_empty() || !self.vault.history.is_empty();
        let mut clear = false;
        page_heading(
            ui,
            "History",
            "Resume a saved thread, review agent activity or restore a file from a backup.",
            |ui| {
                if has {
                    clear = btn(Kind::Ghost, "Clear history").icon(Icon::Trash).ui(ui).clicked();
                }
            },
        );
        if clear {
            set_tmp(&ctx, "confirm", Some(Confirm::ClearHistory));
        }
        let mut tab = tmp(&ctx, "history_tab").unwrap_or(0);
        let changed = style::segmented(ui, &mut tab, &[(0, None, "Threads"), (1, None, "Agent activity"), (2, None, "Backups")]);
        set_tmp(&ctx, "history_tab", Some(tab));
        ui.add_space(style::SP_12);
        if tab != 0 {
            activity::show(self, ui, tab, changed);
            return;
        }
        if self.threads.list.is_empty() {
            empty_page(ui, Icon::Clock, "No threads yet", "Run a command or ask the AI in a session and it is kept here, ready to resume after you close the tab or TermAI.", None);
            return;
        }
        let mut q: String = tmp(&ctx, "history_q").unwrap_or_default();
        if ui.add(style::field(&mut q, "Search threads").desired_width(320.0)).changed() {
            set_tmp(&ctx, "history_q", Some(q.clone()));
        }
        ui.add_space(style::SP_12);
        let ql = q.trim().to_lowercase();
        let hit = |m: &crate::threads::Meta| ql.is_empty() || [&m.title, &m.host, &m.preview, &m.model].iter().any(|t| t.to_lowercase().contains(&ql));
        let shown: Vec<&crate::threads::Meta> = self.threads.list.iter().filter(|m| hit(m)).collect();
        style::section_header(ui, &format!("Threads · {}", shown.len()), |ui| {
            ui.label(RichText::new("Double-click to resume").color(style::TEXT_TERTIARY).size(style::TS_MICRO));
        });
        ui.add_space(style::SP_4);
        if shown.is_empty() {
            ui.label(RichText::new(format!("No threads match \u{201c}{}\u{201d}.", q.trim())).color(style::TEXT_TERTIARY));
            return;
        }
        let now = vault::now_secs();
        let mut act: Option<ThreadAct> = None;
        list_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            for (n, m) in shown.iter().enumerate() {
                if n > 0 {
                    style::divider(ui);
                }
                let open = self.thread_session(&m.id).is_some();
                let resp = list_row(ui, 56.0, |ui, rect| {
                    let p = ui.painter();
                    let cy = rect.center().y;
                    let icon = if m.prompts > 0 { Icon::Chat } else { Icon::Terminal };
                    style::paint_icon(p, Rect::from_center_size(pos2(rect.left() + 20.0, cy), vec2(14.0, 14.0)), icon, if open { style::ACCENT_FG } else { style::TEXT_TERTIARY });
                    let x = rect.left() + 40.0;
                    let right = rect.right() - 160.0;
                    let w = (right - x - 90.0).max(60.0);
                    let tf = style::sb(style::TS_BODY);
                    p.text(pos2(x, cy - 9.0), egui::Align2::LEFT_CENTER, style::elide(ui, &m.title, tf.clone(), w), tf, style::TEXT_PRIMARY);
                    let mut sub = vec![m.host.clone()];
                    if m.prompts > 0 {
                        sub.push(format!("{} {}", m.prompts, if m.prompts == 1 { "prompt" } else { "prompts" }));
                    }
                    if open {
                        sub.push("open".into());
                    }
                    if m.archived {
                        sub.push("archived".into());
                    }
                    if !m.preview.is_empty() {
                        sub.push(m.preview.clone());
                    }
                    let sf = style::ui_font(style::TS_SMALL);
                    p.text(pos2(x, cy + 10.0), egui::Align2::LEFT_CENTER, style::elide(ui, &sub.join("  ·  "), sf.clone(), right - x), sf.clone(), style::TEXT_TERTIARY);
                    p.text(pos2(right, cy - 9.0), egui::Align2::RIGHT_CENTER, ago(now.saturating_sub(m.updated)), sf, style::TEXT_TERTIARY);
                });
                let r = Rect::from_min_max(pos2(resp.rect.right() - 150.0, resp.rect.top()), pos2(resp.rect.right() - 8.0, resp.rect.bottom()));
                let mut a = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
                a.spacing_mut().item_spacing.x = style::SP_4;
                let more = more_btn(&mut a, "More");
                let label = if open { "Show" } else { "Resume" };
                if btn(Kind::Secondary, label).icon(if open { Icon::ChevronRight } else { Icon::Play }).small().ui(&mut a).clicked() || resp.double_clicked() {
                    act = Some(ThreadAct::Resume(m.id.clone()));
                }
                let items = |ui: &mut egui::Ui, act: &mut Option<ThreadAct>| {
                    if style::menu_item(ui, Some(Icon::Play), label, "", false).clicked() {
                        *act = Some(ThreadAct::Resume(m.id.clone()));
                        ui.close();
                    }
                    if style::menu_item(ui, Some(Icon::Copy), "Copy as Markdown", "", false).clicked() {
                        *act = Some(ThreadAct::Copy(m.id.clone()));
                        ui.close();
                    }
                    if style::menu_item(ui, Some(Icon::Download), "Export transcript…", "", false).clicked() {
                        *act = Some(ThreadAct::Export(m.id.clone()));
                        ui.close();
                    }
                    if style::menu_item(ui, Some(Icon::Vault), if m.archived { "Unarchive" } else { "Archive" }, "", false).clicked() {
                        *act = Some(ThreadAct::Archive(m.id.clone(), !m.archived));
                        ui.close();
                    }
                    style::menu_separator(ui);
                    if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
                        *act = Some(ThreadAct::Delete(m.id.clone(), m.title.clone()));
                        ui.close();
                    }
                };
                style::dropdown_menu(&more, |ui| items(ui, &mut act));
                style::context_menu(&resp, |ui| items(ui, &mut act));
            }
        });
        match act {
            Some(ThreadAct::Resume(id)) => self.resume_thread(&id, &ctx),
            Some(ThreadAct::Copy(id)) => self.copy_thread(&id, &ctx),
            Some(ThreadAct::Export(id)) => self.export_thread_transcript(&id, &ctx),
            Some(ThreadAct::Archive(id, on)) => self.archive_threads(&[id], on),
            Some(ThreadAct::Delete(id, title)) => ask_delete_threads(&ctx, vec![id], format!("\u{201c}{title}\u{201d}")),
            None => {}
        }
    }

    // ---------- Settings (SE-1…SE-10) ----------

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let before = self.vault.settings.clone();
        let mut sec: usize = tmp(&ctx, "settings_sec").unwrap_or(0).min(SECTIONS.len() - 1);
        page_col(ui, style::PAGE_MAX_W, |ui| {
            style::heading(ui, "Settings", "Everything stays on this computer. Bring your own AI keys or agents — no account, no subscription.");
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    ui.spacing_mut().item_spacing.y = style::SP_2;
                    for (i, (ic, name, _)) in SECTIONS.iter().enumerate() {
                        if sub_nav(ui, *ic, name, sec == i) {
                            sec = i;
                        }
                    }
                });
                ui.add_space(style::SP_24);
                ui.vertical(|ui| {
                    let w = ui.available_width().min(840.0);
                    ui.set_width(w);
                    egui::ScrollArea::vertical().id_salt(("settings_scroll", sec)).auto_shrink([false; 2]).show(ui, |ui| {
                        ui.set_width(w - 16.0);
                        match SECTIONS[sec].2 {
                            "ai" => self.settings_ai(ui),
                            "agents" => self.settings_agents(ui),
                            "safety" => self.settings_safety(ui),
                            "terminal" => self.settings_terminal(ui),
                            "appearance" => self.settings_appearance(ui),
                            "vault" => self.settings_vault(ui),
                            "updates" => self.settings_updates(ui),
                            _ => settings_keyboard(ui),
                        }
                        ui.add_space(style::SP_32);
                    });
                });
            });
        });
        set_tmp(&ctx, "settings_sec", Some(sec));
        if self.test_ai {
            self.test_ai = false;
            self.ask_ai(0, ai::Mode::Chat, vec![ai::Msg::user("Reply with the single word: ready")], AiPurpose::Test, &ctx);
        }
        if self.vault.settings != before {
            self.mark_dirty(&ctx);
        }
    }

    fn settings_ai(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let policy = crate::policy::get();
        if policy.disable_ai {
            section_head(ui, "AI model", "");
            callout(ui, Tone::Neutral, &format!("AI features are turned off. {}", crate::policy::MANAGED_HINT));
            return;
        }
        let testing = self.ai_jobs.values().any(|(_, p)| *p == AiPurpose::Test);
        #[cfg(target_os = "linux")]
        if let Some(rx) = &self.keyring_job {
            match rx.try_recv() {
                Ok(r) => {
                    self.keyring_job = None;
                    self.ai_key_state = None;
                    if let Err(e) = r {
                        self.toast_error(&ctx, e);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(250)),
                Err(_) => self.keyring_job = None,
            }
        }
        // The credential store is read once, not every frame.
        let key_state: Result<bool, String> =
            if self.demo { Ok(false) } else { self.ai_key_state.get_or_insert_with(|| vault::secret_get(ai::OPENAI_KEY).map(|k| k.is_some_and(|k| !k.is_empty()))).clone() };
        let has_key = !self.demo && (matches!(key_state, Ok(true)) || std::env::var("OPENAI_API_KEY").is_ok_and(|k| !k.is_empty()));
        let key_note = match &key_state {
            Err(e) => e.clone(),
            Ok(_) if has_key => "Saved in the system's credential store.".to_string(),
            Ok(_) => "Not needed for local models.".to_string(),
        };
        let mut url_editing = false;
        let mut detect = false;
        section_head(ui, "AI model", "Used for chat, the command bar, explanations and the TermAI agent. Any OpenAI-compatible service works.");
        group(ui, "Provider", |ui| {
            let ai = &mut self.vault.settings.ai;
            let locked = policy.endpoint.is_some();
            if !locked {
                ui.add_space(style::SP_12);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for (name, url, model) in PRESETS {
                        if style::chip(ui, ai.openai_base_url == *url, name).clicked() {
                            ai.use_service(url, model);
                        }
                    }
                });
                ui.add_space(style::SP_12);
                style::divider(ui);
            }
            let desc = if locked { crate::policy::MANAGED_HINT } else { "The service's OpenAI-compatible endpoint." };
            srow(ui, "Base URL", desc, |ui| match &policy.endpoint {
                Some(e) => {
                    ui.label(RichText::new(e).font(style::mono(style::TS_BODY)).color(style::TEXT_PRIMARY));
                }
                None => url_editing = ui.add(style::field_mono(&mut ai.openai_base_url, "https://…/v1").desired_width(FIELD_W)).has_focus(),
            });
        });
        group(ui, "Authentication", |ui| {
            srow(ui, "API key", &key_note, |ui| {
                // No default keyring: nothing can be saved until there is one.
                #[cfg(target_os = "linux")]
                if matches!(&key_state, Err(e) if crate::keychain::can_create(e)) {
                    if self.keyring_job.is_some() {
                        ui.spinner();
                        ui.label(RichText::new("Waiting for the keyring prompt…").color(style::TEXT_SECONDARY));
                    } else if btn(Kind::Secondary, "Create keyring").ui(ui).clicked() {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let c = ctx.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::keychain::create_keyring());
                            c.request_repaint();
                        });
                        self.keyring_job = Some(rx);
                    }
                    return;
                }
                let mut save = false;
                let mut forget = false;
                field_with_action_id(ui, ai_key_field_id(), &mut self.ai_key_input, if has_key { "Saved — type to replace" } else { "Paste your key" }, true, |ui, text| {
                    if has_key && text.is_empty() && btn(Kind::Ghost, "Forget").small().ui(ui).clicked() {
                        forget = true;
                    }
                    if !text.is_empty() && btn(Kind::Secondary, "Save").small().ui(ui).clicked() {
                        save = true;
                    }
                });
                if forget {
                    let _ = vault::secret_set(ai::OPENAI_KEY, "");
                    crate::credentials::wipe(&mut self.ai_key_input);
                    forget_secret_field(&ctx, ai_key_field_id());
                    self.ai_key_state = None;
                    self.ai_test_result = None;
                }
                if save {
                    // A failure shows in this row, where the key goes. The typed key
                    // stays so it can be saved once the keychain works.
                    match vault::secret_set(ai::OPENAI_KEY, self.ai_key_input.trim()) {
                        Ok(()) => {
                            crate::credentials::wipe(&mut self.ai_key_input);
                            forget_secret_field(&ctx, ai_key_field_id());
                            self.ai_key_state = None;
                            self.ai_test_result = Some("✔ Key saved in the system's credential store.".to_string());
                            // The key may be what the model list needed.
                            detect = true;
                        }
                        Err(e) => {
                            self.ai_key_state = Some(Err(e));
                            self.ai_test_result = None;
                        }
                    }
                }
            });
            style::divider(ui);
            srow(ui, "Check the connection", "Sends a one-word test request to the model.", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_8);
                    ui.horizontal(|ui| {
                        if testing {
                            ui.spinner();
                            ui.label(RichText::new("Testing…").color(style::TEXT_SECONDARY));
                        } else if btn(Kind::Secondary, "Test connection").icon(Icon::Plug).ui(ui).clicked() {
                            self.ai_test_result = None;
                            self.test_ai = true;
                        }
                        if let Some(r) = &self.ai_test_result {
                            let bad = r.starts_with('✖');
                            style::tag_icon(ui, Some(if bad { Icon::Warning } else { Icon::Check }), if bad { "Failed" } else { "OK" }, if bad { Tone::Danger } else { Tone::Success });
                        }
                    });
                    if let Some(r) = &self.ai_test_result {
                        let msg = r.trim_start_matches(['✖', '✔', ' ']);
                        ui.add(egui::Label::new(RichText::new(msg).size(style::TS_SMALL).color(if r.starts_with('✖') { style::DANGER_FG } else { style::TEXT_TERTIARY })).wrap());
                    }
                    ui.add_space(style::SP_8);
                });
            });
        });
        if let Some(model) = &policy.model {
            group(ui, "Models", |ui| {
                srow(ui, "Model", crate::policy::MANAGED_HINT, |ui| {
                    ui.label(RichText::new(model).font(style::mono(style::TS_BODY)).color(style::TEXT_PRIMARY));
                });
            });
        } else {
            detect |= self.settings_models(ui);
        }
        // Detect the models once per base URL on its own (when it isn't being typed).
        let url = policy.base_url(&self.vault.settings.ai);
        if !self.demo
            && !url_editing
            && self.models_fetch.is_none()
            && url.starts_with("http")
            && self.vault.settings.ai.known_models_url != url
            && tmp::<String>(&ctx, "models_auto").as_deref() != Some(url)
        {
            set_tmp(&ctx, "models_auto", Some(url.to_string()));
            detect = true;
        }
        if detect {
            self.refresh_models(&ctx);
        }
    }

    /// The Models card: the service's models as a checklist. Returns true when Detect was pressed.
    fn settings_models(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        let fetching = self.models_fetch.is_some();
        let mut detect = false;
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut use_model: Option<String> = None;
        let mut tick_all: Vec<String> = Vec::new();
        let mut untick_all = false;
        let mut add: Option<String> = None;
        let mut filter: String = tmp(&ctx, "model_filter").unwrap_or_default();
        let mut add_text: String = tmp(&ctx, "model_add").unwrap_or_default();
        let ai = &self.vault.settings.ai;
        let url = crate::policy::get().base_url(ai);
        let listed = ai.models_listed(url);
        let error = self.models_error.as_ref().filter(|(u, _)| u == url).map(|(_, e)| e.as_str());
        group(ui, "Models", |ui| {
            srow(ui, "Models to use", "Tick the models you want to switch between in the AI panel's model picker.", |ui| {
                if fetching {
                    ui.spinner();
                    ui.label(RichText::new("Detecting…").color(style::TEXT_SECONDARY));
                } else if btn(Kind::Secondary, "Detect models").icon(Icon::Refresh).ui(ui).on_hover_text(format!("Asks {url}/models which models it offers")).clicked() {
                    detect = true;
                }
                if listed {
                    let ticked = ai.enabled_models.iter().filter(|m| ai.known_models.contains(m)).count();
                    ui.label(RichText::new(format!("{} offered · {ticked} ticked", ai.known_models.len())).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                }
            });
            if let Some(e) = error {
                ui.add(egui::Label::new(RichText::new(format!("Couldn't list the models: {e}. Check the base URL and key, or add models by name below.")).size(style::TS_SMALL).color(style::DANGER_FG)).wrap());
                ui.add_space(style::SP_8);
            }
            style::divider(ui);
            // Ticked models the list doesn't have (added by name, or from before) first, then the list.
            let known: &[String] = if listed { &ai.known_models } else { &[] };
            let mut rows: Vec<&str> = ai.model_choices().into_iter().filter(|m| !known.iter().any(|k| k == m)).collect();
            rows.extend(known.iter().map(String::as_str));
            if rows.len() > 8 {
                ui.add_space(style::SP_8);
                ui.horizontal(|ui| {
                    ui.add(style::field(&mut filter, "Filter models").desired_width(FIELD_W - 40.0));
                    if btn(Kind::Ghost, "Tick all shown").small().ui(ui).clicked() {
                        let f = filter.to_lowercase();
                        tick_all = rows.iter().filter(|m| m.to_lowercase().contains(&f)).map(|m| m.to_string()).collect();
                    }
                    if btn(Kind::Ghost, "Untick all").small().ui(ui).on_hover_text("Keeps the model in use").clicked() {
                        untick_all = true;
                    }
                });
            }
            ui.add_space(style::SP_4);
            let f = filter.trim().to_lowercase();
            let ticked_n = ai.enabled_models.len();
            egui::ScrollArea::vertical().id_salt("settings_models").max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for m in rows.iter().filter(|m| f.is_empty() || m.to_lowercase().contains(&f)) {
                    let ticked = ai.enabled_models.iter().any(|x| x == m);
                    let note = if listed && !known.iter().any(|k| k == m) { "not offered by this service" } else { "" };
                    let (toggle, use_it) = model_row(ui, ticked, *m == ai.openai_model, ticked && ticked_n == 1, m, note);
                    if toggle {
                        toggles.push((m.to_string(), !ticked));
                    }
                    if use_it {
                        use_model = Some(m.to_string());
                    }
                }
            });
            if !listed && !fetching && error.is_none() {
                ui.add(egui::Label::new(RichText::new("Press Detect models to list what your service offers.").size(style::TS_SMALL).color(style::TEXT_TERTIARY)).wrap());
            }
            ui.add_space(style::SP_4);
            style::divider(ui);
            srow(ui, "Add a model by name", "For models the service doesn't list.", |ui| {
                ui.push_id("model_add", |ui| {
                    field_with_action(ui, &mut add_text, "model-id", false, |ui, text| {
                        if !text.trim().is_empty() && btn(Kind::Secondary, "Add").small().ui(ui).clicked() {
                            add = Some(text.trim().to_string());
                        }
                    });
                });
            });
        });
        let ai = &mut self.vault.settings.ai;
        for (m, on) in toggles {
            ai.tick_model(&m, on);
        }
        for m in &tick_all {
            ai.tick_model(m, true);
        }
        if untick_all {
            ai.untick_all_models();
        }
        if let Some(m) = use_model {
            ai.set_model(m);
        }
        if let Some(m) = add {
            ai.tick_model(&m, true);
            add_text.clear();
        }
        set_tmp(&ctx, "model_filter", Some(filter));
        set_tmp(&ctx, "model_add", Some(add_text));
        detect
    }

    fn settings_agents(&mut self, ui: &mut egui::Ui) {
        section_head(ui, "Agents", "Agents that speak the Agent Client Protocol (ACP) can work inside your sessions: they run commands and edit files on the server through TermAI, asking you before anything risky.");
        if crate::policy::get().disable_ai {
            callout(ui, Tone::Neutral, &format!("AI features are turned off. {}", crate::policy::MANAGED_HINT));
            return;
        }
        group(ui, "Default mode", |ui| {
            srow(ui, "Start in", "For new terminals and threads.", |ui| {
                let on = &mut self.vault.settings.ai.default_agent_mode;
                if style::segmented(ui, on, &[(false, Some(Icon::Chat), "Chat"), (true, Some(Icon::Bot), "Agent")]) {
                    // The New thread screen follows it again.
                    self.draft.mode = None;
                }
            });
        });
        // A locked endpoint or model: only TermAI's own agent, which uses it.
        let locked = crate::policy::get().agents_locked();
        if locked {
            callout(ui, Tone::Neutral, &format!("Coding agents are turned off. {}", crate::policy::MANAGED_HINT));
        }
        let mut shown = crate::policy::get().effective(&self.vault.settings.ai);
        let ai = if locked { &mut shown } else { &mut self.vault.settings.ai };
        ui.add_enabled_ui(!locked, |ui| {
            group(ui, "Engine for Agent mode", |ui| {
                let mut remove = None;
                let mut pick = None;
                if agent_row(ui, ai.agent_engine == "builtin", true, None, "TermAI agent", "Runs commands in your terminal with the model above. You approve each step.", None, &mut || {}) {
                    pick = Some("builtin".to_string());
                }
                for (i, a) in ai.acp_agents.iter_mut().enumerate() {
                    style::divider(ui);
                    let sel = ai.agent_engine == a.id;
                    let custom = crate::agent_detect::known(&a.id).is_none();
                    let note = a.note.clone();
                    let name = if a.name.is_empty() { "Custom agent".to_string() } else { a.name.clone() };
                    let mut del = false;
                    let status = crate::agent_detect::status_cached(a);
                    let brand = crate::agent_icons::for_agent(&a.id, &a.name, &a.command);
                    if agent_row(ui, sel, false, brand, &name, &note, Some((&mut a.command, &mut a.name, custom)), &mut || del = true) {
                        pick = Some(a.id.clone());
                    }
                    agent_status_line(ui, &status);
                    if del {
                        remove = Some(i);
                    }
                }
                if let Some(p) = pick {
                    ai.agent_engine = p;
                }
                if let Some(i) = remove {
                    let id = ai.acp_agents.remove(i).id;
                    if ai.agent_engine == id {
                        ai.agent_engine = "builtin".into();
                    }
                }
                style::divider(ui);
                ui.add_space(style::SP_8);
                ui.horizontal(|ui| {
                    if btn(Kind::Secondary, "Add custom agent").icon(Icon::Plus).small().ui(ui).clicked() {
                        ai.acp_agents.push(vault::AcpAgent { note: "Any program that speaks ACP over stdin/stdout.".into(), ..Default::default() });
                    }
                    if btn(Kind::Ghost, "Restore defaults").icon(Icon::Refresh).small().ui(ui).clicked() {
                        for d in vault::default_acp_agents() {
                            match ai.acp_agents.iter_mut().find(|a| a.id == d.id) {
                                Some(a) => *a = d,
                                None => ai.acp_agents.push(d),
                            }
                        }
                    }
                });
                ui.add_space(style::SP_8);
            });
            group(ui, "Credentials", |ui| {
                srow(ui, "Give agents my saved API key", "Passes it as OPENAI_API_KEY. Leave off to use the agent's own login.", |ui| {
                    style::toggle(ui, &mut ai.acp_pass_keys, "");
                });
            });
        });
    }

    fn settings_safety(&mut self, ui: &mut egui::Ui) {
        section_head(ui, "Safety & context", "How much the AI may do on its own, and what it is told about your servers.");
        let mut picked: Option<&str> = None;
        let cur_autonomy = self.vault.settings.ai.autonomy.clone();
        group(ui, "Permissions", |ui| {
            srow(ui, "Permissions", "What the AI may run without you pressing Run.", |ui| {
                let cur = vault::AUTONOMY.iter().find(|a| a.0 == cur_autonomy).map(|a| a.1).unwrap_or("Ask every time");
                style::select("set_autonomy", cur).width(FIELD_W).icon(Icon::Shield).show(ui, |ui| {
                    for (idv, name, desc) in vault::AUTONOMY {
                        if style::select_option_desc(ui, cur_autonomy == *idv, name, desc).clicked() {
                            picked = Some(idv);
                        }
                    }
                });
            });
        });
        if let Some(a) = picked {
            self.set_autonomy(a);
        }
        let ai = &mut self.vault.settings.ai;
        group(ui, "Model behaviour", |ui| {
            srow(ui, "Effort", "How hard the model thinks: reasoning effort (OpenAI-compatible), effort + adaptive thinking (Claude), or --effort for Claude Code.", |ui| {
                let cur = vault::EFFORTS.iter().find(|a| a.0 == ai.effort).map(|a| a.1).unwrap_or("Auto");
                style::select("set_effort", cur).width(FIELD_W).show(ui, |ui| {
                    for (idv, name, desc) in vault::EFFORTS {
                        if style::select_option_desc(ui, ai.effort == *idv, name, desc).clicked() {
                            ai.effort = idv.to_string();
                        }
                    }
                });
            });
            style::divider(ui);
            srow(ui, "Fast mode", "Asks for the service's priority / fast tier. Ignored where it isn't offered.", |ui| {
                style::toggle(ui, &mut ai.fast_mode, "");
            });
            style::divider(ui);
            srow(ui, "Show the model's reasoning", "When the service sends it, it appears folded above the answer.", |ui| {
                style::toggle(ui, &mut ai.show_thinking, "");
            });
        });
        group(ui, "Threads", |ui| {
            srow(ui, "Agents work across threads", "When you mention another thread or server, an agent can read it, run commands there and message its agent. Commands follow Permissions.", |ui| {
                style::toggle(ui, &mut ai.cross_threads, "");
            });
        });
        group(ui, "Privacy", |ui| {
            srow(ui, "Tell the AI the host's name", "Otherwise it only hears “a remote server”.", |ui| {
                style::toggle(ui, &mut ai.send_host_details, "");
            });
        });
    }

    fn settings_terminal(&mut self, ui: &mut egui::Ui) {
        section_head(ui, "Terminal", "How sessions look and behave.");
        #[cfg(windows)]
        let mut default_err = None;
        let st = &mut self.vault.settings;
        group(ui, "Text", |ui| {
            srow(ui, "Font size", "Also under Appearance. Ctrl+Alt+= / Ctrl+Alt+- anywhere, or Ctrl+wheel over the terminal.", |ui| {
                style::stepper(ui, &mut st.font_size, 1.0, crate::zoom::FONT_MIN, crate::zoom::FONT_MAX, " px");
            });
            style::divider(ui);
            srow(ui, "Line spacing", "Space between terminal lines.", |ui| {
                let mut v = if st.line_height < 1.27 { 0 } else if st.line_height < 1.42 { 1 } else { 2 };
                if style::segmented(ui, &mut v, &[(0, None, "Compact"), (1, None, "Comfortable"), (2, None, "Roomy")]) {
                    st.line_height = [1.2, 1.35, 1.5][v];
                }
            });
        });
        group(ui, "Behaviour", |ui| {
            srow(ui, "Scrollback", "Lines kept for scrolling back.", |ui| {
                num_field(ui, "set_scrollback", &mut st.scrollback, 100, 200_000, 120.0);
                ui.label(RichText::new("lines").color(style::TEXT_TERTIARY));
            });
            style::divider(ui);
            srow(ui, "Copy on select", "Selected text goes to the clipboard right away.", |ui| {
                style::toggle(ui, &mut st.copy_on_select, "");
            });
            style::divider(ui);
            srow(
                ui,
                "Allow terminal clipboard writes (OSC 52)",
                "Lets terminal programs and remote hosts copy text to your clipboard using OSC 52 escape sequences. Off by default to prevent untrusted output from overwriting your clipboard.",
                |ui| {
                    style::toggle(ui, &mut st.osc52_clipboard, "");
                },
            );
            style::divider(ui);
            srow(ui, "Blinking cursor", "", |ui| {
                style::toggle(ui, &mut st.cursor_blink, "");
            });
            style::divider(ui);
            srow(
                ui,
                "Detect password prompts",
                "When a command waits for a password, passphrase, username or 2FA code, TermAI shows a secure field and types your answer straight into it. The AI never sees what you enter.",
                |ui| {
                    style::toggle(ui, &mut st.detect_password_prompts, "");
                },
            );
            style::divider(ui);
            let known = format!("Suggests commands, options, folders and more above the input as you type ({} commands known). Tab or → accepts, Esc closes.", crate::cmdspec::commands().len());
            srow(ui, "Autocomplete", &known, |ui| {
                style::toggle(ui, &mut st.autocomplete, "");
            });
            style::divider(ui);
            srow(ui, "Show descriptions", "What each suggested command or option does, next to it in the list.", |ui| {
                ui.add_enabled_ui(st.autocomplete, |ui| style::toggle(ui, &mut st.complete_descriptions, ""));
            });
            style::divider(ui);
            srow(ui, "Open a terminal on launch", "Starting TermAI opens a local terminal tab straight away.", |ui| {
                style::toggle(ui, &mut st.open_terminal_on_launch, "");
            });
            style::divider(ui);
            srow(ui, "Local shell", "The program local terminal tabs start. Your shell profile loads as usual.", |ui| {
                ui.add(style::field_mono(&mut st.local_shell, if cfg!(windows) { "powershell.exe" } else { "/bin/bash" }).desired_width(FIELD_W));
            });
            #[cfg(windows)]
            {
                style::divider(ui);
                srow(
                    ui,
                    "Default terminal app",
                    "Console programs Windows starts, like cmd or a .bat file, open in a TermAI tab instead of a console window. Uses the console host of Windows Terminal, which comes with Windows 11.",
                    |ui| {
                        let ctx = ui.ctx().clone();
                        let (mut on, available) =
                            tmp(&ctx, "default_terminal").unwrap_or_else(|| (crate::handoff::is_default(), crate::handoff::can_be_default()));
                        if ui.add_enabled_ui(on || available, |ui| style::toggle(ui, &mut on, "")).inner.changed() {
                            if let Err(e) = crate::handoff::set_default(on) {
                                default_err = Some(e.to_string());
                                on = !on;
                            }
                        }
                        set_tmp(&ctx, "default_terminal", Some((on, available)));
                    },
                );
            }
        });
        #[cfg(windows)]
        if let Some(e) = default_err {
            self.toast_error(ui.ctx(), format!("Couldn't change the default terminal: {e}"));
        }
    }

    fn settings_appearance(&mut self, ui: &mut egui::Ui) {
        use crate::zoom::{self, Target, Zoom};
        section_head(ui, "Appearance", "Fonts, interface zoom, terminal text size and the terminal colour theme.");
        let ctx = ui.ctx().clone();
        let st = &mut self.vault.settings;
        group(ui, "Zoom and text size", |ui| {
            srow(ui, "Interface zoom", "Makes all of TermAI bigger or smaller. Ctrl+= / Ctrl+- / Ctrl+0, or Ctrl+wheel.", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_12);
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    // Presets: the current value is chosen only when it is one of them.
                    let mut pick = zoom::UI_PRESETS.iter().position(|p| (p - st.ui_scale).abs() < 0.004).unwrap_or(usize::MAX);
                    let labels: Vec<String> = zoom::UI_PRESETS.iter().map(|p| zoom::pct(*p)).collect();
                    let opts: Vec<(usize, Option<Icon>, &str)> = labels.iter().enumerate().map(|(i, l)| (i, None, l.as_str())).collect();
                    if style::segmented(ui, &mut pick, &opts) {
                        zoom::request(&ctx, Zoom::Set(Target::Ui, zoom::UI_PRESETS[pick]));
                    }
                    if let Some(z) = zoom::step_row(ui, Target::Ui, &zoom::pct(st.ui_scale), st.ui_scale) {
                        zoom::request(&ctx, z);
                    }
                    ui.add_space(style::SP_4);
                });
            });
            style::divider(ui);
            srow(ui, "Terminal font size", "The terminal, its input line and command blocks. Ctrl+Alt+= / Ctrl+Alt+- / Ctrl+Alt+0, or Ctrl+wheel over the terminal.", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_12);
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    if let Some(z) = zoom::step_row(ui, Target::Term, &format!("{} px", st.font_size as i32), st.font_size) {
                        zoom::request(&ctx, z);
                    }
                    // Live preview in the terminal's own font and theme.
                    let theme = term::theme_by_name(&st.theme);
                    let font = style::term_font(st.font_size, false, false);
                    let w = ui.available_width().min(FIELD_W + 40.0);
                    egui::Frame::new().fill(theme.bg).stroke(style::stroke_subtle()).corner_radius(CornerRadius::same(style::R_SM)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                        ui.set_width(w - 20.0);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.label(RichText::new("deploy@web-01").font(font.clone()).color(theme.ansi[2]));
                            ui.label(RichText::new(":").font(font.clone()).color(theme.fg));
                            ui.label(RichText::new("~").font(font.clone()).color(theme.ansi[4]));
                            ui.label(RichText::new("$ ls -la /etc/nginx").font(font.clone()).color(theme.fg));
                        });
                    });
                    ui.add_space(style::SP_4);
                });
            });
        });
        group(ui, "Fonts", |ui| {
            srow(ui, "Interface font", "Menus, buttons, settings and the AI bar. Any font installed on this computer.", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_12);
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    font_select(ui, "ui_font", &mut st.ui_font, "Inter", false);
                    ui.label(RichText::new("The quick brown fox jumps over the lazy dog").font(style::ui_font(style::TS_BODY)).color(style::TEXT_SECONDARY));
                    ui.add_space(style::SP_4);
                });
            });
            style::divider(ui);
            srow(ui, "Terminal font", "The terminal, its input line, command blocks and code in AI answers. Monospaced fonts only.", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_12);
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    font_select(ui, "term_font", &mut st.term_font, "JetBrains Mono", true);
                    ui.label(RichText::new("0Oo 1lI| => != {} [] ~$ λ").font(style::mono(style::TS_BODY)).color(style::TEXT_SECONDARY));
                    ui.add_space(style::SP_4);
                });
            });
        });
        style::section_title(ui, "Terminal theme");
        ui.add_space(style::SP_4);
        let themes = term::themes();
        let avail = ui.available_width();
        let gap = style::SP_12;
        let cols = ((avail + gap) / (200.0 + gap)).floor().max(1.0) as usize;
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        for row in themes.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for t in row {
                    if theme_card(ui, t, st.theme == t.name, vec2(w, 104.0)).clicked() {
                        st.theme = t.name.to_string();
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        helper(ui, "A host can use its own theme (Edit host › Session).", false);
    }

    fn settings_vault(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        section_head(ui, "Vault & data", "Hosts, keys, snippets and settings are saved in one file on this computer.");
        let path = vault::Vault::path();
        let mut dirty = false;
        group(ui, "Storage", |ui| {
            srow(ui, "Vault file", "Passwords, key passphrases and AI keys live in the system's credential store; SSH private keys in this file are encrypted with a key kept there.", |ui| {
                ui.vertical(|ui| {
                    // Top-aligned with the row title (the column fills the row height).
                    ui.add_space(style::SP_12);
                    ui.add(egui::Label::new(RichText::new(path.display().to_string()).font(style::mono(style::TS_SMALL)).color(style::TEXT_SECONDARY)).wrap());
                    if ui.link(RichText::new(if cfg!(windows) { "Show in Explorer" } else { "Show in file manager" }).size(style::TS_SMALL)).clicked() {
                        reveal_in_file_manager(&path);
                    }
                });
            });
        });
        group(ui, "Import and export", |ui| {
            srow(
                ui,
                "Back up",
                "Saves everything except passwords, passphrases and AI keys as JSON. Use Export encrypted… to protect SSH private keys with a passphrase.",
                |ui| {
                    ui.vertical(|ui| {
                        let export_busy = self.vault_crypto.export_job.is_some();
                        ui.add_space(style::SP_12);
                        ui.spacing_mut().item_spacing.y = style::SP_8;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_8;
                            if btn(Kind::Secondary, "Export vault…").icon(Icon::Download).enabled(!export_busy).ui(ui).clicked() {
                                if let Some(p) = rfd::FileDialog::new().set_file_name("termai-vault.json").save_file() {
                                    let r = self.vault.export_json().map_err(std::io::Error::other).and_then(|t| vault::write_private(&p, t.as_bytes()));
                                    self.vault_crypto.message = Some(match r {
                                        Ok(()) => (true, format!("Exported to {}", p.display())),
                                        Err(e) => (false, format!("Could not export: {e}")),
                                    });
                                }
                            }
                            if btn(if self.vault_crypto.export_open { Kind::Primary } else { Kind::Secondary }, "Export encrypted…")
                                .icon(Icon::Lock)
                                .enabled(!export_busy)
                                .ui(ui)
                                .clicked()
                            {
                                self.vault_crypto.export_open = !self.vault_crypto.export_open;
                                if !self.vault_crypto.export_open {
                                    crate::credentials::wipe(&mut self.vault_crypto.export_pass);
                                    forget_secret_field(&ctx, vault_export_pass_id());
                                }
                            }
                        });
                        if self.vault_crypto.export_open {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = style::SP_8;
                                let r = ui
                                    .add_enabled_ui(!export_busy, |ui| {
                                        ui.add(
                                            style::field(&mut self.vault_crypto.export_pass, "Passphrase to encrypt export")
                                                .id(vault_export_pass_id())
                                                .password(true)
                                                .desired_width(240.0),
                                        )
                                    })
                                    .inner;
                                clear_secret_undoer(&ctx, vault_export_pass_id());
                                let enter = !export_busy && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                let go = btn(Kind::Primary, if export_busy { "Encrypting…" } else { "Save…" })
                                    .small()
                                    .enabled(!export_busy && !self.vault_crypto.export_pass.is_empty())
                                    .ui(ui)
                                    .clicked();
                                if (go || enter) && !export_busy && !self.vault_crypto.export_pass.is_empty() {
                                    if let Some(p) = rfd::FileDialog::new().set_file_name("termai-vault-encrypted.json").save_file() {
                                        let mut vault_copy = self.vault.clone();
                                        let mut pass_copy = self.vault_crypto.export_pass.clone();
                                        let (tx, rx) = std::sync::mpsc::channel();
                                        let ctx2 = ctx.clone();
                                        self.vault_crypto.export_job = Some(rx);
                                        std::thread::spawn(move || {
                                            let res = vault_copy
                                                .export_encrypted_json(&pass_copy)
                                                .and_then(|t| vault::write_private(&p, t.as_bytes()).map_err(anyhow::Error::from))
                                                .map(|()| p)
                                                .map_err(|e| e.to_string());
                                            crate::credentials::wipe(&mut pass_copy);
                                            for k in &mut vault_copy.keys {
                                                crate::credentials::wipe(&mut k.private_key);
                                            }
                                            let _ = tx.send(res);
                                            ctx2.request_repaint();
                                        });
                                    }
                                }
                                if export_busy {
                                    ui.spinner();
                                } else if btn(Kind::Ghost, "Cancel").small().ui(ui).clicked() {
                                    self.vault_crypto.export_open = false;
                                    crate::credentials::wipe(&mut self.vault_crypto.export_pass);
                                    forget_secret_field(&ctx, vault_export_pass_id());
                                }
                            });
                        }
                        ui.add_space(style::SP_12);
                    });
                },
            );
            style::divider(ui);
            srow(ui, "Restore", "Replaces this vault with a plain or encrypted backup exported from TermAI.", |ui| {
                ui.vertical(|ui| {
                    let import_busy = self.vault_crypto.import_job.is_some();
                    ui.add_space(style::SP_12);
                    ui.spacing_mut().item_spacing.y = style::SP_8;
                    if btn(Kind::Secondary, "Import vault…").icon(Icon::Upload).enabled(!import_busy).ui(ui).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                            match std::fs::read_to_string(&p) {
                                Ok(raw) if vault::Vault::is_encrypted_export(&raw) => {
                                    let file_name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string());
                                    forget_secret_field(&ctx, vault_import_pass_id());
                                    self.vault_crypto.pending_import = Some(PendingEncryptedImport { raw, file_name, pass: String::new(), error: None });
                                }
                                Ok(raw) => {
                                    self.vault_crypto.pending_import = None;
                                    forget_secret_field(&ctx, vault_import_pass_id());
                                    self.vault_crypto.message = Some(match vault::Vault::import_json_or_encrypted(&raw, None) {
                                        Ok(v) => {
                                            self.vault = v;
                                            self.vault.migrate();
                                            self.vault.unseal_keys();
                                            dirty = true;
                                            (true, "Vault imported.".into())
                                        }
                                        Err(e) => (false, format!("Not a TermAI vault: {e}")),
                                    });
                                }
                                Err(e) => self.vault_crypto.message = Some((false, format!("Could not read the file: {e}"))),
                            }
                        }
                    }
                    let mut clear_pending = false;
                    let mut start_import: Option<(String, String)> = None;
                    if let Some(pend) = self.vault_crypto.pending_import.as_mut() {
                        ui.label(RichText::new(format!("Enter the passphrase for {}", pend.file_name)).size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_8;
                            let r = ui
                                .add_enabled_ui(!import_busy, |ui| {
                                    ui.add(
                                        style::field(&mut pend.pass, "Export passphrase")
                                            .id(vault_import_pass_id())
                                            .password(true)
                                            .desired_width(240.0),
                                    )
                                })
                                .inner;
                            clear_secret_undoer(&ctx, vault_import_pass_id());
                            let enter = !import_busy && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let go = btn(Kind::Primary, if import_busy { "Decrypting…" } else { "Decrypt & import" })
                                .small()
                                .enabled(!import_busy && !pend.pass.is_empty())
                                .ui(ui)
                                .clicked();
                            if (go || enter) && !import_busy && !pend.pass.is_empty() {
                                pend.error = None;
                                start_import = Some((pend.raw.clone(), pend.pass.clone()));
                            }
                            if import_busy {
                                ui.spinner();
                            } else if btn(Kind::Ghost, "Cancel").small().ui(ui).clicked() {
                                clear_pending = true;
                            }
                        });
                        if let Some(err) = &pend.error {
                            helper(ui, err, true);
                        }
                    }
                    if let Some((raw_copy, pass_copy)) = start_import {
                        self.start_vault_import(&ctx, raw_copy, pass_copy);
                    }
                    if clear_pending {
                        self.vault_crypto.pending_import = None;
                        forget_secret_field(&ctx, vault_import_pass_id());
                    }
                    ui.add_space(style::SP_12);
                });
            });
            style::divider(ui);
            srow(ui, "OpenSSH config", "Adds the Host entries from ~/.ssh/config.", |ui| {
                if btn(Kind::Secondary, "Import ~/.ssh/config").icon(Icon::File).ui(ui).clicked() {
                    let m = self.run_ssh_config_import(&ctx);
                    self.vault_crypto.message = Some(m);
                }
            });
            if let Some((ok, m)) = self.vault_crypto.message.as_ref() {
                ui.add_space(style::SP_8);
                callout(ui, if *ok { Tone::Success } else { Tone::Danger }, m);
                ui.add_space(style::SP_8);
            }
        });
        if dirty {
            self.mark_dirty(&ctx);
        }
    }
}

impl App {
    fn settings_updates(&mut self, ui: &mut egui::Ui) {
        use crate::update::{self, Busy, Light};
        use crate::update_ui as uu;
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        section_head(ui, "Updates", "");
        let blocked = crate::policy::get().updates_blocked();
        if let Some(hint) = &blocked {
            callout(ui, Tone::Neutral, hint);
            ui.add_space(style::SP_8);
        }
        let skip = self.vault.settings.update_skip.clone();
        let (light, status) = uu::status_text(&self.updater, &skip, self.vault.settings.update_check);
        let u = &self.updater;
        let rel = u.release.clone();
        let can = u.can_install();
        let busy = u.busy;
        let (frac, got, total) = u.fraction();
        let install = u.install.clone();
        let self_replace = install.as_ref().is_some_and(|i| i.self_replace());
        let waiting = u.install_when_ready;
        group(ui, "TermAI", |ui| {
            srow(ui, "Version", "", |ui| {
                ui.label(RichText::new(update::VERSION).font(style::mono(style::TS_BODY)).color(style::TEXT_PRIMARY));
                if update::build() > 0 {
                    style::tag(ui, &format!("build {}", update::build()), Tone::Neutral);
                }
            });
            style::divider(ui);
            srow(ui, "Status", "", |ui| {
                ui.vertical(|ui| {
                    ui.add_space(style::SP_12);
                    if let Some(hint) = &blocked {
                        uu::light_label(ui, Light::Off, hint, style::TEXT_SECONDARY);
                        ui.add_space(style::SP_8);
                        btn(Kind::Secondary, "Check now").icon(Icon::Refresh).enabled(false).ui(ui);
                    } else {
                        let col = if light == Light::Failed { style::DANGER_FG } else { style::TEXT_PRIMARY };
                        uu::light_label(ui, light, &status, col);
                        if busy == Busy::Downloading {
                            ui.horizontal(|ui| {
                                ui.add_space(20.0);
                                uu::progress_bar(ui, frac, 220.0);
                                let t = if total > 0 { format!("{} of {}", uu::size(got), uu::size(total)) } else { uu::size(got) };
                                ui.label(RichText::new(t).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                            });
                        }
                        ui.add_space(style::SP_8);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_8;
                            if let Some(r) = &rel {
                                if !can {
                                    if btn(Kind::Primary, "Download").icon(Icon::ArrowUpRight).ui(ui).clicked() {
                                        ctx.open_url(egui::OpenUrl::new_tab(r.page()));
                                    }
                                } else {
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
                                    if busy == Busy::Downloading && btn(Kind::Ghost, "Cancel").ui(ui).clicked() {
                                        self.updater.cancel();
                                    }
                                }
                            }
                            if busy == Busy::No && btn(if rel.is_some() { Kind::Ghost } else { Kind::Secondary }, "Check now").icon(Icon::Refresh).ui(ui).clicked() {
                                self.updater.check(now, true);
                            }
                        });
                    }
                    ui.add_space(style::SP_12);
                });
            });
            style::divider(ui);
            let path = install.as_ref().and_then(|i| i.path()).map(|p| p.display().to_string()).unwrap_or_default();
            srow(ui, "Installed as", &path, |ui| {
                let label = install.as_ref().map(|i| i.label()).unwrap_or("…");
                ui.label(RichText::new(label).color(style::TEXT_SECONDARY));
            });
        });
        let st = &mut self.vault.settings;
        let mut quit_on = false;
        let allow_auto = blocked.is_none();
        ui.add_enabled_ui(allow_auto, |ui| {
            group(ui, "Automatic", |ui| {
                srow(ui, "Check for updates", "At start and every 6 hours.", |ui| {
                    style::toggle(ui, &mut st.update_check, "");
                });
                style::divider(ui);
                srow(ui, "Download in the background", "So an update installs with one click.", |ui| {
                    ui.add_enabled_ui(allow_auto && can, |ui| style::toggle(ui, &mut st.update_download, ""));
                });
                style::divider(ui);
                srow(ui, "Install when TermAI closes", "The next start runs the new version.", |ui| {
                    let r = ui.add_enabled_ui(allow_auto && self_replace, |ui| style::toggle(ui, &mut st.update_on_quit, "")).inner;
                    quit_on = allow_auto && r.changed() && st.update_on_quit;
                });
                if !st.update_skip.is_empty() {
                    style::divider(ui);
                    let v = st.update_skip.split('+').next().unwrap_or("").to_string();
                    srow(ui, "Skipped", "", |ui| {
                        ui.label(RichText::new(v).font(style::mono(style::TS_BODY)).color(style::TEXT_SECONDARY));
                        if btn(Kind::Ghost, "Undo").small().ui(ui).clicked() {
                            st.update_skip.clear();
                        }
                    });
                }
            });
        });
        if quit_on {
            self.fetch_for_quit();
        }
        if let Some(r) = rel.as_ref().filter(|_| allow_auto) {
            let lines = r.note_lines();
            group(ui, &format!("What's new in {}", r.version), |ui| {
                ui.add_space(style::SP_12);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (head, t) in lines {
                    if head {
                        ui.add_space(4.0);
                        ui.label(RichText::new(t).sb().size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                    } else {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("•").color(style::ACCENT_FG));
                            ui.add(egui::Label::new(RichText::new(t).color(style::TEXT_PRIMARY)).wrap());
                        });
                    }
                }
                ui.add_space(style::SP_8);
                if ui.link(RichText::new("Release page ↗").size(style::TS_SMALL)).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(r.page()));
                }
                ui.add_space(style::SP_12);
            });
        }
    }
}

// ---------- Settings pieces ----------

/// Settings sections: icon, title, key (SE-1).
const SECTIONS: &[(Icon, &str, &str)] = &[
    (Icon::Sparkle, "AI model", "ai"),
    (Icon::Bot, "Agents", "agents"),
    (Icon::Shield, "Safety & context", "safety"),
    (Icon::Terminal, "Terminal", "terminal"),
    (Icon::Palette, "Appearance", "appearance"),
    (Icon::Vault, "Vault & data", "vault"),
    (Icon::Download, "Updates", "updates"),
    (Icon::Lightning, "Keyboard", "keyboard"),
];

const PRESETS: &[(&str, &str, &str)] = &[
    ("OpenAI", "https://api.openai.com/v1", "gpt-4o-mini"),
    ("Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-2.5-flash"),
    ("OpenRouter", "https://openrouter.ai/api/v1", "openai/gpt-4o-mini"),
    ("Groq", "https://api.groq.com/openai/v1", "llama-3.3-70b-versatile"),
    ("Mistral", "https://api.mistral.ai/v1", "mistral-large-latest"),
    ("DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat"),
    ("xAI Grok", "https://api.x.ai/v1", "grok-3-mini"),
    ("Ollama (local)", "http://localhost:11434/v1", "llama3.1"),
    ("LM Studio (local)", "http://localhost:1234/v1", "local-model"),
];

pub const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+Shift+K", "Command palette: hosts, snippets, quick connect, ask AI"),
    ("Ctrl+Space / Ctrl+Shift+I", "Open the AI panel and type (in a session)"),
    ("Ctrl+Shift+L", "Show or hide AI in the timeline"),
    ("Ctrl+`", "Move the keyboard between the terminal and the AI panel"),
    ("Ctrl+Shift+E", "Explain the selection (or the latest output) with AI"),
    ("Ctrl+Shift+T", "New local terminal"),
    ("Ctrl+Shift+N", "New thread"),
    ("Ctrl+Shift+S", "Open SFTP for this session"),
    ("Ctrl+C / Ctrl+X / Ctrl+V (SFTP)", "Copy, cut and paste files, between folders or between this computer and the server"),
    ("F2 / F4 / Del / Ctrl+Enter (SFTP)", "Rename, edit, delete, or send the selection to the other side"),
    ("Ctrl+S / Ctrl+F / Ctrl+H / Ctrl+G (editor)", "Save, find, replace, go to a line"),
    ("Ctrl+Shift+W", "Close the session tab"),
    ("Ctrl+Tab / Ctrl+Shift+Tab", "Next / previous tab"),
    ("Ctrl+F", "Find in terminal output"),
    ("Ctrl+C", "Copy the selection, or interrupt when nothing is selected"),
    ("Ctrl+V", "Paste"),
    ("Ctrl+Shift+C / Ctrl+Shift+V", "Copy / paste (terminal style)"),
    ("Shift+Insert / Ctrl+Insert", "Paste / copy (terminal style)"),
    ("Middle click", "Paste the last selected text (Linux)"),
    ("Ctrl+= / Ctrl+-", "Zoom the interface in / out (also Ctrl+wheel)"),
    ("Ctrl+0", "Reset the interface zoom to 100%"),
    ("Ctrl+Alt+= / Ctrl+Alt+-", "Bigger / smaller terminal font (also Ctrl+wheel over the terminal)"),
    ("Ctrl+Alt+0", "Reset the terminal font size"),
];

fn settings_keyboard(ui: &mut egui::Ui) {
    section_head(ui, "Keyboard", "Shortcuts available across TermAI.");
    group(ui, "Shortcuts", |ui| {
        for (n, (k, what)) in SHORTCUTS.iter().enumerate() {
            if n > 0 {
                style::divider(ui);
            }
            ui.horizontal(|ui| {
                ui.set_min_height(style::H_ROW + 4.0);
                ui.label(RichText::new(*what).color(style::TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = style::SP_4;
                    let parts: Vec<&str> = k.split(" / ").collect();
                    for (i, part) in parts.iter().enumerate().rev() {
                        let keys: Vec<&str> = part.split('+').collect();
                        for (j, key) in keys.iter().enumerate().rev() {
                            style::kbd(ui, key);
                            if j > 0 {
                                ui.label(RichText::new("+").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                            }
                        }
                        if i > 0 {
                            ui.label(RichText::new("or").size(style::TS_MICRO).color(style::TEXT_TERTIARY));
                        }
                    }
                });
            });
        }
    });
}

/// A section's title inside Settings (18 px) with a description.
fn section_head(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.label(RichText::new(title).size(style::TS_PANEL).semibold().color(style::TEXT_PRIMARY));
    if !desc.is_empty() {
        ui.add_space(style::SP_4);
        ui.add(egui::Label::new(RichText::new(desc).color(style::TEXT_SECONDARY)).wrap());
    }
    ui.add_space(style::SP_8);
}

/// A titled card of settings rows.
/// One row of a font picker: the family name drawn in that family (UI font while
/// it loads) over a small caption, with a check mark when it is the current one.
fn font_option(ui: &mut egui::Ui, name: &str, family: Option<egui::FontFamily>, caption: &str, selected: bool) -> egui::Response {
    let w = ui.available_width().max(240.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 44.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE);
        }
        let x = rect.left() + 10.0;
        let max_w = rect.width() - 44.0;
        let (font, col) = match family {
            Some(f) => (egui::FontId::new(16.0, f), style::TEXT_PRIMARY),
            None => (style::ui_font(style::TS_BODY), style::TEXT_TERTIARY),
        };
        let shown = style::elide(ui, name, font.clone(), max_w);
        p.with_clip_rect(rect.shrink2(vec2(0.0, 1.0))).text(pos2(x, rect.top() + 15.0), egui::Align2::LEFT_CENTER, shown, font, col);
        p.text(pos2(x, rect.top() + 33.0), egui::Align2::LEFT_CENTER, caption, style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
        if selected {
            style::paint_icon(p, egui::Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(14.0, 14.0)), Icon::Check, style::ACCENT_FG);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A searchable picker of installed font families for Settings › Appearance.
/// `default_name` is the bundled font (an empty choice); `mono` lists monospaced families only.
fn font_select(ui: &mut egui::Ui, id: &str, choice: &mut crate::fonts::FontChoice, default_name: &str, mono: bool) {
    let ctx = ui.ctx().clone();
    let shown = if choice.is_default() { format!("{default_name} (built-in)") } else { choice.family.clone() };
    let filter_id = egui::Id::unique(("font_filter", id));
    let field_id = egui::Id::unique(("font_filter_field", id));
    let resp = style::select(id, shown).width(FIELD_W.min(ui.available_width())).keep_open().show(ui, |ui| {
        let mut filter: String = ctx.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        let r = ui.add(style::field(&mut filter, "Search fonts").id(field_id).desired_width(f32::INFINITY));
        if !r.has_focus() && ctx.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        ui.add_space(style::SP_4);
        let q = filter.trim().to_lowercase();
        ctx.data_mut(|d| d.insert_temp(filter_id, filter));
        const ROW_H: f32 = 44.0;
        let builtin = format!("{default_name} (built-in)");
        let show_builtin = q.is_empty() || builtin.to_lowercase().contains(&q);
        match crate::fonts::families(&ctx) {
            None => {
                if show_builtin && font_option(ui, &builtin, Some(if mono { style::builtin_mono() } else { style::builtin_ui() }), "Bundled with TermAI", choice.is_default()).clicked() {
                    *choice = Default::default();
                    ui.close();
                }
                ui.add_space(style::SP_8);
                ui.label(RichText::new("Looking for installed fonts…").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Some(list) => {
                let rows: Vec<&crate::fonts::Family> = list.iter().filter(|f| (!mono || f.mono) && (q.is_empty() || f.name.to_lowercase().contains(&q))).collect();
                let n = rows.len() + show_builtin as usize;
                if n == 0 {
                    ui.add_space(style::SP_8);
                    ui.label(RichText::new("No matching fonts").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                }
                // Only the visible rows are drawn, so only their fonts get loaded.
                let h = (n as f32 * ROW_H).min(360.0);
                egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).show_rows(ui, ROW_H, n, |ui, range| {
                    for i in range {
                        if show_builtin && i == 0 {
                            if font_option(ui, &builtin, Some(if mono { style::builtin_mono() } else { style::builtin_ui() }), "Bundled with TermAI", choice.is_default()).clicked() {
                                *choice = Default::default();
                                ui.close();
                            }
                            continue;
                        }
                        let f = rows[i - show_builtin as usize];
                        let fam = crate::fonts::preview_family(&ctx, f);
                        if font_option(ui, &f.name, fam, &crate::fonts::styles_label(f), !choice.is_default() && choice.family == f.name).clicked() {
                            *choice = f.choice();
                            ui.close();
                        }
                    }
                });
            }
        }
    });
    // Start the scan as soon as the row is seen, so the list is ready on first open.
    let _ = crate::fonts::families(&ctx);
    if !egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp)) {
        ctx.data_mut(|d| d.remove_temp::<String>(filter_id));
    }
}

fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    style::section_title(ui, title);
    ui.add_space(style::SP_4);
    egui::Frame::new()
        .fill(style::bg_elevated())
        .stroke(style::stroke_subtle())
        .corner_radius(CornerRadius::same(style::R_MD))
        .inner_margin(egui::Margin::symmetric(style::CARD_PAD as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.add_space(style::SP_8);
}

/// One settings row: a fixed label column (title + description) and the control
/// left-aligned in a second column, both centred on the row (SE-2).
fn srow(ui: &mut egui::Ui, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let label = ui.allocate_ui_with_layout(vec2(LABEL_W, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(LABEL_W);
            ui.add_space(style::SP_12);
            ui.spacing_mut().item_spacing.y = style::SP_2;
            ui.label(RichText::new(title).color(style::TEXT_PRIMARY));
            if !desc.is_empty() {
                ui.add(egui::Label::new(RichText::new(desc).color(style::TEXT_TERTIARY).size(style::TS_SMALL)).wrap());
            }
            ui.add_space(style::SP_12);
        });
        let h = label.response.rect.height().max(52.0);
        ui.add_space(style::SP_16);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(h);
            ui.spacing_mut().item_spacing.x = style::SP_8;
            control(ui);
        });
    });
}

/// One model in Settings › AI model: a tick box, the id, a note, and "In use" or (on hover)
/// a Use button. `locked`: the last ticked model, which can't be unticked.
/// Returns (tick box toggled, Use clicked).
fn model_row(ui: &mut egui::Ui, ticked: bool, in_use: bool, locked: bool, name: &str, note: &str) -> (bool, bool) {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let use_rect = Rect::from_min_max(pos2(rect.right() - 52.0, rect.top() + 6.0), pos2(rect.right() - 4.0, rect.bottom() - 6.0));
    let use_resp = (!in_use).then(|| ui.interact(use_rect, resp.id.with("use"), Sense::click()));
    let hover = resp.contains_pointer();
    let cy = rect.center().y;
    let p = ui.painter();
    if hover {
        p.rect_filled(rect.expand2(vec2(8.0, 0.0)), CornerRadius::same(style::R_SM), style::BG_HOVER);
    }
    let b = Rect::from_center_size(pos2(rect.left() + 8.0, cy), vec2(16.0, 16.0));
    if ticked {
        p.rect_filled(b, CornerRadius::same(4), if locked { style::ACCENT_FILL.gamma_multiply(0.6) } else { style::ACCENT_FILL });
        style::paint_icon(p, b.shrink(2.5), Icon::Check, style::TEXT_ON_FILL);
    } else {
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.5, if hover { style::TEXT_TERTIARY } else { style::border_strong() }), egui::StrokeKind::Inside);
    }
    let x = rect.left() + 28.0;
    let note_g = (!note.is_empty()).then(|| p.layout_no_wrap(note.to_string(), style::ui_font(style::TS_SMALL), style::TEXT_TERTIARY));
    let note_w = note_g.as_ref().map(|g| g.size().x + 10.0).unwrap_or(0.0);
    let font = style::mono(12.5);
    let shown = style::elide(ui, name, font.clone(), (rect.right() - 72.0 - x - note_w).max(40.0));
    let col = if ticked { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY };
    let g = p.layout_no_wrap(shown, font, col);
    let gw = g.size().x;
    p.galley(pos2(x, cy - g.size().y / 2.0), g, col);
    if let Some(ng) = note_g {
        p.galley(pos2(x + gw + 10.0, cy - ng.size().y / 2.0), ng, style::TEXT_TERTIARY);
    }
    if in_use {
        let g = p.layout_no_wrap("In use".into(), style::sb(style::TS_MICRO), Tone::Ai.fg());
        let r = Rect::from_min_size(pos2(rect.right() - g.size().x - 18.0, cy - 10.0), vec2(g.size().x + 14.0, 20.0));
        p.rect_filled(r, CornerRadius::same(style::R_XS), Tone::Ai.soft());
        p.galley(pos2(r.left() + 7.0, cy - g.size().y / 2.0), g, Tone::Ai.fg());
    } else if let Some(u) = use_resp.as_ref().filter(|u| hover || u.contains_pointer()) {
        if u.hovered() {
            p.rect_filled(use_rect, CornerRadius::same(style::R_SM), style::BG_HOVER);
        }
        p.text(use_rect.center(), egui::Align2::CENTER_CENTER, "Use", style::sb(style::TS_SMALL), style::ACCENT_FG);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !locked, ticked, name));
    if locked {
        resp = resp.on_hover_text("The last ticked model stays ticked");
    }
    let used = use_resp.is_some_and(|u| u.on_hover_text("Use this model now").on_hover_cursor(egui::CursorIcon::PointingHand).clicked());
    (resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !locked, used)
}

/// A text field with trailing actions drawn inside its frame (SE-3).
fn field_with_action(ui: &mut egui::Ui, text: &mut String, hint: &str, password: bool, actions: impl FnOnce(&mut egui::Ui, &str)) {
    let id = ui.scope_id().with("field_with_action");
    field_with_action_id(ui, id, text, hint, password, actions);
}

fn field_with_action_id(ui: &mut egui::Ui, id: egui::Id, text: &mut String, hint: &str, password: bool, actions: impl FnOnce(&mut egui::Ui, &str)) {
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    egui::Frame::new()
        .fill(style::bg_input())
        .stroke(Stroke::new(1.0, if focused { style::ACCENT_FG } else { style::border_default() }))
        .corner_radius(CornerRadius::same(style::R_SM))
        .inner_margin(egui::Margin { left: 0, right: 3, top: 0, bottom: 0 })
        .show(ui, |ui| {
            ui.set_width(FIELD_W - 5.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_4;
                ui.add(egui::TextEdit::singleline(text).id(id).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 0))).password(password).hint_text(RichText::new(hint).color(style::TEXT_TERTIARY)).desired_width(FIELD_W - 90.0).margin(vec2(10.0, 7.0)).min_size(vec2(0.0, style::H_CONTROL + 2.0)).align(egui::Align2::LEFT_CENTER));
                if password {
                    clear_secret_undoer(ui.ctx(), id);
                }
                let t = text.clone();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| actions(ui, &t));
            });
        });
}

/// A selectable agent row with a radio mark (SE-5). Returns true when picked.
#[allow(clippy::too_many_arguments)]
fn agent_row(ui: &mut egui::Ui, selected: bool, builtin: bool, brand: Option<crate::agent_icons::Brand>, name: &str, note: &str, edit: Option<(&mut String, &mut String, bool)>, on_delete: &mut dyn FnMut()) -> bool {
    let custom = edit.as_ref().is_some_and(|e| e.2);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect.expand2(vec2(8.0, -4.0)), CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t));
    }
    let rc = pos2(rect.left() + 9.0, rect.center().y);
    if selected {
        p.circle_filled(rc, 8.0, style::ACCENT_FILL);
        p.circle_filled(rc, 3.0, style::TEXT_ON_FILL);
    } else {
        p.circle_stroke(rc, 7.5, Stroke::new(1.5, style::mix(style::border_strong(), style::TEXT_TERTIARY, t)));
    }
    let tile = Rect::from_center_size(pos2(rect.left() + 46.0, rect.center().y), vec2(32.0, 32.0));
    p.rect_filled(tile, CornerRadius::same(style::R_SM), if builtin { style::ai_soft_bg() } else { style::bg_overlay() });
    match brand {
        Some(b) => crate::agent_icons::paint(p, tile.shrink(7.0), b),
        None => style::paint_icon(p, tile.shrink(8.0), if builtin { Icon::Sparkle } else { Icon::Bot }, if builtin { style::AI_FG } else { style::TEXT_SECONDARY }),
    }
    let tx = tile.right() + 12.0;
    let mw = rect.right() - tx - 48.0;
    p.text(pos2(tx, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, style::elide(ui, name, style::sb(style::TS_BODY), mw), style::sb(style::TS_BODY), style::TEXT_PRIMARY);
    p.text(pos2(tx, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, style::elide(ui, note, style::ui_font(style::TS_SMALL), mw), style::ui_font(style::TS_SMALL), style::TEXT_TERTIARY);
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(note).clicked();
    if custom {
        let r = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(28.0, 28.0));
        let mut a = ui.new_child(UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if style::icon_btn(&mut a, Icon::Trash, "Remove this agent").clicked() {
            on_delete();
        }
    }
    if let Some((command, name, custom)) = edit {
        ui.horizontal(|ui| {
            ui.add_space(tx - rect.left() - 8.0);
            if custom {
                ui.add(style::field(name, "Name").desired_width(160.0));
            }
            let hint = if custom { "command" } else { "Automatic" };
            ui.add(style::field_mono(command, hint).desired_width(ui.available_width() - 4.0));
        });
    }
    clicked && !selected
}

/// Under an agent's command: how it will start on this machine (agent_detect).
fn agent_status_line(ui: &mut egui::Ui, status: &crate::agent_detect::Status) {
    use crate::agent_detect::Status;
    let (color, text, node_link) = match status {
        // Nothing to say when it works.
        Status::Installed(_) | Status::ViaNpx | Status::Custom { found: true, .. } => (style::SUCCESS, String::new(), false),
        Status::NeedsNode => (style::WARNING, "Needs Node.js".to_string(), true),
        Status::Custom { found: false, program } if program.is_empty() => (style::TEXT_TERTIARY, String::new(), false),
        Status::Custom { found: false, program } => {
            let node = matches!(program.as_str(), "npx" | "node" | "npm");
            (style::WARNING, format!("{program} not found"), node)
        }
    };
    if text.is_empty() {
        ui.add_space(style::SP_12);
        return;
    }
    ui.horizontal(|ui| {
        ui.add_space(70.0);
        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.5, color);
        let lbl = ui.add(egui::Label::new(RichText::new(&text).size(style::TS_SMALL).color(style::TEXT_TERTIARY)).truncate());
        lbl.on_hover_text(&text);
        if node_link {
            ui.hyperlink_to(RichText::new("Get Node.js").size(style::TS_SMALL), "https://nodejs.org/en/download");
        } else if matches!(status, Status::Custom { found: false, program } if std::path::Path::new(program).file_stem().is_some_and(|s| s.eq_ignore_ascii_case("agy"))) {
            ui.hyperlink_to(RichText::new("Get Antigravity").size(style::TS_SMALL), "https://antigravity.google");
        }
    });
    ui.add_space(style::SP_12);
}

/// Settings sub-navigation row (32 px).
fn sub_nav(ui: &mut egui::Ui, icon: Icon, text: &str, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_LARGE), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE);
    } else if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t));
    }
    let col = if active { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t) };
    style::paint_icon(p, Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(15.0, 15.0)), icon, if active { style::ACCENT_FG } else { col });
    p.text(rect.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, text, if active { style::sb(style::TS_BODY) } else { style::ui_font(style::TS_BODY) }, col);
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One terminal-theme preview card (TH-1): a prompt line, an output line, 8 ANSI
/// dots and the name; selected = accent ring and a check.
pub fn theme_card(ui: &mut egui::Ui, t: &term::Theme, selected: bool, size: egui::Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = style::hover_t(ui, &resp);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_MD);
    p.rect_filled(rect, cr, t.bg);
    let font = style::mono(style::TS_SMALL);
    let mut x = rect.left() + 12.0;
    let y1 = rect.top() + 20.0;
    for (s, c) in [("deploy@web", t.ansi[2]), (":", t.fg), ("~", t.ansi[4]), ("$ ", t.fg), ("ls", t.fg)] {
        let g = p.layout_no_wrap(s.to_string(), font.clone(), c);
        let w = g.size().x;
        p.galley(pos2(x, y1 - g.size().y / 2.0), g, c);
        x += w;
    }
    p.rect_filled(Rect::from_min_size(pos2(x + 1.0, y1 - 7.0), vec2(7.0, 14.0)), 1.0, t.cursor);
    let mut x = rect.left() + 12.0;
    let y2 = y1 + 18.0;
    for (s, c) in [("app.py  ", t.fg), ("logs/  ", t.ansi[4]), ("run.sh", t.ansi[2])] {
        let g = p.layout_no_wrap(s.to_string(), font.clone(), c);
        let w = g.size().x;
        p.galley(pos2(x, y2 - g.size().y / 2.0), g, c);
        x += w;
    }
    // Name strip with the palette.
    let strip = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 30.0), rect.max);
    p.rect_filled(strip, CornerRadius { nw: 0, ne: 0, sw: style::R_MD, se: style::R_MD }, style::bg_elevated());
    p.hline(strip.x_range(), strip.top(), style::stroke_subtle());
    p.text(pos2(strip.left() + 12.0, strip.center().y), egui::Align2::LEFT_CENTER, t.name, style::sb(style::TS_SMALL), if selected { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY });
    for i in 0..8usize {
        let c = t.ansi[if i == 7 { 9 } else { i + 1 }];
        p.circle_filled(pos2(strip.right() - 14.0 - (7 - i) as f32 * 11.0, strip.center().y), 3.5, c);
    }
    let stroke = if selected { Stroke::new(2.0, style::ACCENT_FG) } else { Stroke::new(1.0, style::mix(style::border_default(), style::border_strong(), h)) };
    p.rect_stroke(rect, cr, stroke, egui::StrokeKind::Inside);
    if selected {
        let c = pos2(rect.right() - 16.0, rect.top() + 16.0);
        p.circle_filled(c, 9.0, style::ACCENT_FILL);
        style::paint_icon(p, Rect::from_center_size(c, vec2(11.0, 11.0)), Icon::Check, style::TEXT_ON_FILL);
    }
    style::focus_ring(ui, &resp, rect, style::R_MD);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, t.name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------- Cards, rows and tables ----------

/// What a card's tile shows.
pub(crate) enum Tile<'a> {
    Letter(&'a str),
    Icon(Icon),
    /// A host's custom icon (host_icons.rs).
    Image(egui::TextureId),
}

/// A host's tile: its custom icon when it has one (and the file loads), else its letter.
pub(crate) fn host_tile<'a>(ctx: &egui::Context, h: &Host, letter: &'a str) -> Tile<'a> {
    match crate::host_icons::texture(ctx, h.icon.as_deref()) {
        Some(t) => Tile::Image(t),
        None => Tile::Letter(letter),
    }
}

/// A clickable card: neutral tile, title (+ meta), mono subtitle (TY-6, CO-8, HO-2).
/// `actions_w` is the room kept free on the right for hover actions.
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_card(ui: &mut egui::Ui, w: f32, h: f32, tile: Tile, title: &str, meta: &str, sub: &str, selected: bool, live: Option<Color32>, actions_w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hot = resp.hovered() || ui.rect_contains_pointer(rect);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hot"), hot, style::ANIM_HOVER);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_MD);
    let fill = style::mix(style::bg_elevated(), style::bg_elevated_hover(), t);
    p.rect_filled(rect, cr, fill);
    let stroke = if selected { Stroke::new(1.0, style::ACCENT_FG) } else { Stroke::new(1.0, style::mix(style::border_subtle(), style::border_default(), t)) };
    p.rect_stroke(rect, cr, stroke, egui::StrokeKind::Inside);
    let tile_r = Rect::from_center_size(pos2(rect.left() + 32.0, rect.center().y), vec2(32.0, 32.0));
    p.rect_filled(tile_r, CornerRadius::same(style::R_SM), style::bg_overlay());
    match tile {
        Tile::Image(t) => crate::host_icons::paint_tile(p, tile_r, t, style::R_SM, style::bg_overlay()),
        Tile::Letter(s) => {
            p.text(tile_r.center(), egui::Align2::CENTER_CENTER, s, style::sb(style::TS_TITLE), style::TEXT_SECONDARY);
        }
        Tile::Icon(i) => style::paint_icon(p, tile_r.shrink(8.0), i, style::TEXT_SECONDARY),
    }
    if let Some(c) = live {
        let dc = tile_r.right_bottom() - vec2(2.0, 2.0);
        p.circle_filled(dc, 5.5, fill);
        p.circle_filled(dc, 3.5, c);
    }
    let tx = tile_r.right() + 12.0;
    let max_w = rect.right() - tx - if hot && actions_w > 0.0 { actions_w } else { 12.0 };
    let tf = style::sb(style::TS_BODY);
    let title_s = style::elide(ui, title, tf.clone(), max_w);
    let g = p.layout_no_wrap(title_s, tf, style::TEXT_PRIMARY);
    let tw = g.size().x;
    let ty = rect.center().y - 9.0;
    p.galley(pos2(tx, ty - g.size().y / 2.0), g, style::TEXT_PRIMARY);
    if !meta.is_empty() {
        let room = max_w - tw - 8.0;
        if room > 30.0 {
            let mf = style::ui_font(style::TS_MICRO);
            p.text(pos2(tx + tw + 8.0, ty + 0.5), egui::Align2::LEFT_CENTER, style::elide(ui, meta, mf.clone(), room), mf, style::TEXT_TERTIARY);
        }
    }
    let sf = style::mono(style::TS_SMALL);
    p.text(pos2(tx, rect.center().y + 10.0), egui::Align2::LEFT_CENTER, style::elide(ui, sub, sf.clone(), max_w), sf, style::TEXT_TERTIARY);
    style::focus_ring(ui, &resp, rect, style::R_MD);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A host card: select on click, connect on double-click / hover button, menus (HO-3, HO-4, CX-3).
fn host_card(ui: &mut egui::Ui, w: f32, h: &Host, selected: bool, live: Option<Color32>, groups: &[String], act: &mut Option<HostAct>) {
    let title = h.title();
    let letter = crate::host_icons::letter(&title);
    let tile = host_tile(ui.ctx(), h, &letter);
    let resp = item_card(ui, w, 64.0, tile, &title, &h.os_hint, &h.target(), selected, live, 118.0);
    let r = Rect::from_min_max(pos2(resp.rect.right() - 118.0, resp.rect.top()), pos2(resp.rect.right() - 12.0, resp.rect.bottom()));
    hover_actions(ui, resp.rect, r, ("host_card", &h.id), style::SP_4, |a| {
        if btn(Kind::Primary, "Connect").small().ui(a).clicked() {
            *act = Some(HostAct::Connect(h.clone()));
        }
        let m = more_btn(a, "More");
        style::dropdown_menu(&m, |ui| host_menu_items(ui, h, groups, act));
        Some(m)
    });
    if resp.double_clicked() {
        *act = Some(HostAct::Connect(h.clone()));
    } else if resp.clicked() && act.is_none() {
        *act = Some(HostAct::Select(h.id.clone()));
    }
    style::context_menu(&resp, |ui| host_menu_items(ui, h, groups, act));
}

fn host_menu_items(ui: &mut egui::Ui, h: &Host, groups: &[String], act: &mut Option<HostAct>) {
    let mut pick = |ui: &mut egui::Ui, a: HostAct| {
        *act = Some(a);
        ui.close();
    };
    if style::menu_item(ui, Some(Icon::Plug), "Connect", "Enter", false).clicked() {
        pick(ui, HostAct::Connect(h.clone()));
    }
    if style::menu_item(ui, Some(Icon::Folder), "Open SFTP", "", false).clicked() {
        pick(ui, HostAct::Sftp(h.clone()));
    }
    style::menu_separator(ui);
    if style::menu_item(ui, Some(Icon::Edit), "Edit", "", false).clicked() {
        pick(ui, HostAct::Edit(h.clone()));
    }
    if style::menu_item(ui, Some(Icon::Plus), "Duplicate", "", false).clicked() {
        pick(ui, HostAct::Duplicate(h.clone()));
    }
    if style::menu_item(ui, Some(Icon::Copy), "Copy address", "", false).clicked() {
        pick(ui, HostAct::Copy(h.address.clone(), "address"));
    }
    if style::menu_item(ui, Some(Icon::Terminal), "Copy ssh command", "", false).clicked() {
        let user = if h.username.is_empty() { String::new() } else { format!("{}@", h.username) };
        let port = if h.port == 22 { String::new() } else { format!(" -p {}", h.port) };
        pick(ui, HostAct::Copy(format!("ssh {user}{}{port}", h.address), "ssh command"));
    }
    if !groups.is_empty() {
        style::menu_separator(ui);
        style::menu_header(ui, "Move to group");
        if style::menu_item(ui, if h.group.is_empty() { Some(Icon::Check) } else { None }, "No group", "", false).clicked() {
            pick(ui, HostAct::Move(h.id.clone(), String::new()));
        }
        for g in groups.iter().take(8) {
            if style::menu_item(ui, if &h.group == g { Some(Icon::Check) } else { None }, g, "", false).clicked() {
                pick(ui, HostAct::Move(h.id.clone(), g.clone()));
            }
        }
    }
    style::menu_separator(ui);
    if style::menu_item(ui, Some(Icon::Trash), "Delete…", "", true).clicked() {
        pick(ui, HostAct::Delete(h.clone()));
    }
}

/// The list view: a sortable table (HO-5).
fn hosts_table(ui: &mut egui::Ui, hosts: &[Host], sel: Option<&str>, live_of: &dyn Fn(&Host) -> Option<Color32>, last_used: &HashMap<String, u64>, groups: &[String], act: &mut Option<HostAct>) {
    let ctx = ui.ctx().clone();
    let (col, asc): (usize, bool) = tmp(&ctx, "host_sort").unwrap_or((0, true));
    let mut rows: Vec<&Host> = hosts.iter().collect();
    let key = |h: &Host| -> String {
        match col {
            1 => h.address.to_lowercase(),
            2 => h.username.to_lowercase(),
            3 => h.group.to_lowercase(),
            4 => h.tags.join(",").to_lowercase(),
            5 => format!("{:020}", u64::MAX - last_used.get(&h.id).copied().unwrap_or(0)),
            _ => h.title().to_lowercase(),
        }
    };
    rows.sort_by_key(|h| key(h));
    if !asc {
        rows.reverse();
    }
    let cols = [0.22, 0.22, 0.12, 0.13, 0.15, 0.16];
    let now = vault::now_secs();
    // With custom icons in the list, every row gets a small avatar (icon or letter) so names line up.
    let avatars = hosts.iter().any(|h| crate::host_icons::texture(&ctx, h.icon.as_deref()).is_some());
    list_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(c) = table_header(ui, &["Name", "Address", "User", "Group", "Tags", "Last used"], &cols, Some((col, asc))) {
            set_tmp(&ctx, "host_sort", Some(if c == col { (col, !asc) } else { (c, true) }));
        }
        for h in rows {
            style::divider(ui);
            let selected = sel == Some(h.id.as_str());
            let live = live_of(h);
            let resp = list_row(ui, style::H_ROW, |ui, rect| {
                let p = ui.painter();
                if selected {
                    p.rect_filled(rect, CornerRadius::same(style::R_SM), style::accent_soft_bg());
                }
                let xs = col_xs(rect, &cols);
                let cy = rect.center().y;
                let cw = |i: usize| if i + 1 < xs.len() { xs[i + 1] - xs[i] - 12.0 } else { rect.right() - xs[i] - 12.0 };
                let mut name_x = xs[0] + 14.0;
                p.circle_filled(pos2(xs[0] + 3.0, cy), 3.5, live.unwrap_or(style::border_strong()));
                if avatars {
                    let tr = Rect::from_min_size(pos2(name_x, cy - 10.0), vec2(20.0, 20.0));
                    match crate::host_icons::texture(ui.ctx(), h.icon.as_deref()) {
                        Some(t) => crate::host_icons::paint_tile(p, tr, t, 4, style::bg_overlay()),
                        None => {
                            p.rect_filled(tr, CornerRadius::same(4), style::bg_overlay());
                            p.text(tr.center(), egui::Align2::CENTER_CENTER, crate::host_icons::letter(&h.title()), style::sb(style::TS_MICRO), style::TEXT_SECONDARY);
                        }
                    }
                    name_x += 28.0;
                }
                let tf = style::sb(style::TS_BODY);
                p.text(pos2(name_x, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &h.title(), tf.clone(), cw(0) - (name_x - xs[0])), tf, style::TEXT_PRIMARY);
                let mf = style::mono(style::TS_SMALL);
                let addr = if h.port == 22 { h.address.clone() } else { format!("{}:{}", h.address, h.port) };
                p.text(pos2(xs[1], cy), egui::Align2::LEFT_CENTER, style::elide(ui, &addr, mf.clone(), cw(1)), mf.clone(), style::TEXT_SECONDARY);
                p.text(pos2(xs[2], cy), egui::Align2::LEFT_CENTER, style::elide(ui, &h.username, mf.clone(), cw(2)), mf, style::TEXT_SECONDARY);
                let sf = style::ui_font(style::TS_SMALL);
                p.text(pos2(xs[3], cy), egui::Align2::LEFT_CENTER, style::elide(ui, if h.group.is_empty() { "—" } else { &h.group }, sf.clone(), cw(3)), sf.clone(), style::TEXT_SECONDARY);
                p.text(pos2(xs[4], cy), egui::Align2::LEFT_CENTER, style::elide(ui, &h.tags.join(", "), sf.clone(), cw(4)), sf.clone(), style::TEXT_TERTIARY);
                let used = last_used.get(&h.id).map(|w| ago(now.saturating_sub(*w))).unwrap_or_else(|| "Never".into());
                p.text(pos2(xs[5], cy), egui::Align2::LEFT_CENTER, used, sf, style::TEXT_TERTIARY);
            });
            let r = Rect::from_min_max(pos2(resp.rect.right() - 118.0, resp.rect.top()), pos2(resp.rect.right() - 8.0, resp.rect.bottom()));
            hover_actions(ui, resp.rect, r, ("host_row", &h.id), style::SP_4, |a| {
                a.painter().rect_filled(r.expand2(vec2(8.0, -4.0)), CornerRadius::same(style::R_SM), style::bg_elevated_hover());
                if btn(Kind::Primary, "Connect").small().ui(a).clicked() {
                    *act = Some(HostAct::Connect(h.clone()));
                }
                let m = more_btn(a, "More");
                style::dropdown_menu(&m, |ui| host_menu_items(ui, h, groups, act));
                Some(m)
            });
            if resp.double_clicked() {
                *act = Some(HostAct::Connect(h.clone()));
            } else if resp.clicked() && act.is_none() {
                *act = Some(HostAct::Select(h.id.clone()));
            }
            style::context_menu(&resp, |ui| host_menu_items(ui, h, groups, act));
        }
    });
}

/// Column start positions for `fractions` of the row's width (12 px inset).
fn col_xs(rect: Rect, fractions: &[f32]) -> Vec<f32> {
    let inner = rect.width() - 24.0;
    let mut x = rect.left() + 12.0;
    fractions
        .iter()
        .map(|f| {
            let at = x;
            x += inner * f;
            at
        })
        .collect()
}

/// A table header row; with `sort` it is clickable and returns the clicked column.
fn table_header(ui: &mut egui::Ui, labels: &[&str], fractions: &[f32], sort: Option<(usize, bool)>) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let xs = col_xs(rect, fractions);
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let x1 = if i + 1 < xs.len() { xs[i + 1] } else { rect.right() };
        let r = Rect::from_min_max(pos2(xs[i] - 4.0, rect.top()), pos2(x1 - 4.0, rect.bottom()));
        let active = sort.is_some_and(|(c, _)| c == i);
        let hov = if sort.is_some() {
            let resp = ui.interact(r, ui.scope_id().with(("th", i)), Sense::click());
            if resp.clicked() {
                clicked = Some(i);
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand).hovered()
        } else {
            false
        };
        let col = if active || hov { style::TEXT_SECONDARY } else { style::TEXT_TERTIARY };
        let f = style::sb(style::TS_MICRO);
        let g = ui.painter().layout_no_wrap(l.to_uppercase(), f, col);
        let gw = g.size().x;
        ui.painter().galley(pos2(xs[i], rect.center().y - g.size().y / 2.0), g, col);
        if let Some((_, asc)) = sort.filter(|(c, _)| *c == i) {
            let ir = Rect::from_center_size(pos2(xs[i] + gw + 9.0, rect.center().y), vec2(10.0, 10.0));
            style::paint_icon(ui.painter(), ir, if asc { Icon::ChevronDown } else { Icon::Up }, col);
        }
    }
    clicked
}

/// A full-width clickable row with hover fill; `paint` draws its contents.
fn list_row(ui: &mut egui::Ui, h: f32, paint: impl FnOnce(&egui::Ui, Rect)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = resp.hovered() || ui.rect_contains_pointer(rect);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("hot"), hot, style::ANIM_HOVER);
        if t > 0.0 {
            ui.painter().rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t));
        }
        paint(ui, rect);
        style::focus_ring(ui, &resp, rect, style::R_SM);
    }
    resp
}

/// The frame around a list or table.
fn list_frame() -> egui::Frame {
    egui::Frame::new().fill(style::bg_elevated()).stroke(style::stroke_subtle()).corner_radius(CornerRadius::same(style::R_MD)).inner_margin(egui::Margin::same(4))
}

/// The buttons a card or row shows at its right while hovered (`actions`, laid out
/// right to left). They stay while the menu one of them opened (`add` returns its
/// button) is open: the pointer is then over the menu, not the card, and a menu whose
/// button is no longer drawn closes. Its own id keeps the menu's id the same whatever
/// other cards draw.
pub(crate) fn hover_actions(ui: &mut egui::Ui, card: Rect, actions: Rect, salt: impl std::hash::Hash + std::fmt::Debug, gap: f32, add: impl FnOnce(&mut egui::Ui) -> Option<egui::Response>) {
    let id = ui.scope_id().with(("hover_actions", salt));
    let open_id = id.with("menu_open");
    let menu_open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !menu_open && !ui.rect_contains_pointer(card) {
        return;
    }
    let mut a = ui.new_child(UiBuilder::new().id_salt(id).max_rect(actions).layout(egui::Layout::right_to_left(egui::Align::Center)));
    a.spacing_mut().item_spacing.x = gap;
    let anchor = add(&mut a);
    let open = anchor.is_some_and(|m| egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&m)));
    if open != menu_open {
        ui.data_mut(|d| d.insert_temp(open_id, open));
    }
}

/// A "⋯" icon button (opens a menu).
fn more_btn(ui: &mut egui::Ui, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(style::H_CONTROL, style::H_CONTROL), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    if open {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_ACTIVE);
    } else if t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(style::R_SM), style::BG_HOVER.gamma_multiply(t * 1.4));
    }
    let col = if open { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t) };
    for dx in [-5.0, 0.0, 5.0] {
        p.circle_filled(rect.center() + vec2(dx, 0.0), 1.4, col);
    }
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if open {
        resp
    } else {
        resp.on_hover_text(tip)
    }
}

/// A filter chip with a count ("Production  3").
fn count_chip(ui: &mut egui::Ui, selected: bool, text: &str, n: usize) -> egui::Response {
    let f = style::sb(style::TS_SMALL);
    let g = ui.painter().layout_no_wrap(text.to_string(), f, style::TEXT_PRIMARY);
    let ng = ui.painter().layout_no_wrap(n.to_string(), style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + ng.size().x + 30.0, style::H_CONTROL), Sense::click());
    let t = style::hover_t(ui, &resp);
    let p = ui.painter();
    let cr = CornerRadius::same(style::R_SM);
    let (fill, fg, stroke) = if selected {
        (style::accent_soft_bg(), style::TEXT_PRIMARY, style::ACCENT_FG.gamma_multiply(0.6))
    } else {
        (style::BG_HOVER.gamma_multiply(t), style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, t), style::mix(style::border_default(), style::border_strong(), t))
    };
    p.rect_filled(rect, cr, fill);
    p.rect_stroke(rect, cr, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    let gw = g.size().x;
    p.galley_with_override_text_color(pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, fg);
    p.galley_with_override_text_color(pos2(rect.left() + 18.0 + gw, rect.center().y - ng.size().y / 2.0), ng, if selected { style::ACCENT_FG } else { style::TEXT_TERTIARY });
    style::focus_ring(ui, &resp, rect, style::R_SM);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------- Page and form pieces ----------

/// Page title with a description on the left and actions on the right.
fn page_heading(ui: &mut egui::Ui, title: &str, sub: &str, actions: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let w = (ui.available_width() - 360.0).max(240.0);
        ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.label(RichText::new(title).size(style::TS_PAGE).semibold().color(style::TEXT_PRIMARY));
            if !sub.is_empty() {
                ui.add_space(style::SP_2);
                ui.add(egui::Label::new(RichText::new(sub).color(style::TEXT_SECONDARY)).wrap());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            actions(ui);
        });
    });
    ui.add_space(style::SP_12);
}

/// Space above an empty state so it sits in the upper third of the view (PG-2).
fn empty_top(ui: &egui::Ui) -> f32 {
    ((ui.clip_rect().bottom() - ui.cursor().top()) * 0.22).max(style::SP_48)
}

fn empty_tile(ui: &mut egui::Ui, i: Icon) {
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(style::R_LG), style::bg_elevated());
    ui.painter().rect_stroke(r, CornerRadius::same(style::R_LG), style::stroke_subtle(), egui::StrokeKind::Inside);
    style::paint_icon(ui.painter(), r.shrink(18.0), i, style::TEXT_SECONDARY);
}

/// A vertically placed empty state with an optional primary action (PG-2). Returns true when the action is clicked.
fn empty_page(ui: &mut egui::Ui, i: Icon, title: &str, text: &str, action: Option<(&str, Icon)>) -> bool {
    let mut clicked = false;
    ui.add_space(empty_top(ui));
    ui.vertical_centered(|ui| {
        empty_tile(ui, i);
        ui.add_space(style::SP_16);
        ui.label(RichText::new(title).size(style::TS_TITLE).sb().color(style::TEXT_PRIMARY));
        ui.add_space(style::SP_4);
        ui.allocate_ui_with_layout(vec2(420.0_f32.min(ui.available_width()), 0.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(text).color(style::TEXT_SECONDARY)).wrap());
        });
        if let Some((label, icon)) = action {
            ui.add_space(style::SP_16);
            clicked = btn(Kind::Primary, label).icon(icon).ui(ui).clicked();
        }
    });
    ui.add_space(style::SP_24);
    clicked
}

/// The host editor's Icon row: a 48 px preview, Choose image… / From URL… / Remove,
/// the URL field when open, and the import's progress or error. Dropping an image
/// file anywhere on the window while the editor is open sets it too.
fn icon_row(ui: &mut egui::Ui, h: &mut Host, st: &mut crate::host_icons::EditorState) {
    use crate::host_icons::{Job, Source};
    let ctx = ui.ctx().clone();
    let busy = st.job.is_some();
    let dragging = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let mut start: Option<Source> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = style::SP_12;
        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
        let p = ui.painter();
        match crate::host_icons::texture(&ctx, h.icon.as_deref()) {
            Some(t) => crate::host_icons::paint_tile(p, r, t, style::R_MD, style::bg_overlay()),
            None => {
                p.rect_filled(r, CornerRadius::same(style::R_MD), style::bg_overlay());
                let title = if h.title().trim().is_empty() { "?".to_string() } else { h.title() };
                p.text(r.center(), egui::Align2::CENTER_CENTER, crate::host_icons::letter(&title), style::sb(20.0), style::TEXT_SECONDARY);
            }
        }
        if busy {
            p.rect_filled(r, CornerRadius::same(style::R_MD), style::BG_BACKDROP);
            crate::chrome::spinner(p, r.center(), 8.0, style::TEXT_PRIMARY, ctx.input(|i| i.time));
            ctx.request_repaint();
        }
        if dragging {
            p.rect_stroke(r.expand(2.0), CornerRadius::same(style::R_MD + 2), Stroke::new(1.5, style::ACCENT_FG), egui::StrokeKind::Outside);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(style::SP_4, style::SP_4);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = style::SP_4;
                if btn(Kind::Secondary, "Choose image…").icon(Icon::Upload).small().enabled(!busy).ui(ui).clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_title("Choose an icon").add_filter("Images", crate::host_icons::EXTENSIONS).pick_file() {
                        start = Some(Source::File(path));
                    }
                }
                if btn(if st.url_open { Kind::Secondary } else { Kind::Ghost }, "From URL…").small().enabled(!busy).tip("Download an image (http or https)").ui(ui).clicked() {
                    st.url_open = !st.url_open;
                    st.error = None;
                }
                if btn(Kind::Ghost, "Remove").icon(Icon::Trash).small().enabled(!busy && h.icon.is_some()).tip("Use the letter again").ui(ui).clicked() {
                    h.icon = None;
                    st.error = None;
                }
            });
            let note = if dragging {
                "Drop the image to use it as this host's icon.".to_string()
            } else if let Some(j) = &st.job {
                j.label.to_string()
            } else {
                "PNG, JPEG, GIF, WebP, BMP, ICO or SVG up to 10 MB, or drop one here.".to_string()
            };
            ui.add(egui::Label::new(RichText::new(note).size(style::TS_SMALL).color(if dragging { style::ACCENT_FG } else { style::TEXT_TERTIARY })).wrap());
        });
    });
    if st.url_open {
        ui.add_space(style::SP_8);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = style::SP_8;
            let fetch_w = 64.0;
            let field = ui.add(style::field_mono(&mut st.url, "https://example.org/logo.svg").desired_width(ui.available_width() - fetch_w - style::SP_8));
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if field.changed() {
                st.error = None;
            }
            let go = btn(Kind::Secondary, "Fetch").width(fetch_w).enabled(!busy && !st.url.trim().is_empty()).ui(ui).clicked();
            if (go || enter) && !busy && !st.url.trim().is_empty() {
                // A pasted local path (Explorer's "Copy as path" adds quotes) is read as a file.
                let text = st.url.trim().trim_matches('"');
                let path = std::path::Path::new(text);
                if path.is_absolute() && path.is_file() {
                    start = Some(Source::File(path.to_path_buf()));
                } else {
                    match crate::host_icons::check_url(text) {
                        Ok(()) => start = Some(Source::Url(text.to_string())),
                        Err(e) => st.error = Some(e),
                    }
                }
            }
        });
    }
    if let Some(e) = &st.error {
        ui.add_space(style::SP_4);
        helper(ui, e, true);
    }
    // A dropped file (the first one; its content is checked like any other import).
    if !busy && start.is_none() {
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
            start = Some(Source::File(f));
        }
    }
    if let Some(src) = start {
        st.error = None;
        st.job = Some(Job::start(&ctx, &h.id, src));
    }
}

/// A form section label inside an editor (TY-5).
fn form_section(ui: &mut egui::Ui, title: &str) {
    style::section_title(ui, title);
    ui.add_space(style::SP_4);
}

/// Label above a control, then the standard gap.
fn form_row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    style::field_label(ui, label);
    ui.add_space(style::SP_2);
    add(ui);
    ui.add_space(style::SP_12);
}

/// Helper / error text under a field (12 px).
fn helper(ui: &mut egui::Ui, text: &str, error: bool) {
    ui.add(egui::Label::new(RichText::new(text).size(style::TS_SMALL).color(if error { style::DANGER_FG } else { style::TEXT_TERTIARY })).wrap());
}

/// A tinted message box.
fn callout(ui: &mut egui::Ui, tone: Tone, text: &str) {
    style::callout_frame(tone).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            style::icon(ui, if tone == Tone::Danger { Icon::Warning } else { Icon::Check }, 14.0, tone.fg());
            ui.add(egui::Label::new(RichText::new(text).color(style::TEXT_PRIMARY).size(style::TS_SMALL)).wrap());
        });
    });
}

/// A multi-line mono text area (scripts, keys, KEY=value) (ED-5).
fn mono_area<'t>(text: &'t mut String, hint: &str, rows: usize) -> egui::TextEdit<'t> {
    egui::TextEdit::multiline(text)
        .font(style::mono(style::TS_SMALL))
        .hint_text(RichText::new(hint).font(style::mono(style::TS_SMALL)).color(style::TEXT_TERTIARY))
        .desired_rows(rows)
        .desired_width(f32::INFINITY)
        .margin(vec2(10.0, 8.0))
}

/// A numeric text field (replaces drag-values; ED-3, SE-6). Out-of-range input is ignored.
fn num_field<T>(ui: &mut egui::Ui, id_salt: &str, value: &mut T, min: T, max: T, width: f32) -> egui::Response
where
    T: std::str::FromStr + std::fmt::Display + PartialOrd + Copy,
{
    let id = ui.scope_id().with(("num", id_salt));
    let buf_id = id.with("buf");
    let mut s: String = ui.data(|d| d.get_temp(buf_id)).unwrap_or_else(|| value.to_string());
    let r = ui.add(style::field(&mut s, "").id(id).desired_width(width).font(style::mono(style::TS_BODY)));
    if r.changed() {
        if let Ok(n) = s.trim().parse::<T>() {
            if n >= min && n <= max {
                *value = n;
            }
        }
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(buf_id, s));
    } else {
        ui.data_mut(|d| d.remove::<String>(buf_id));
    }
    r
}

pub(crate) fn ago(secs: u64) -> String {
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86399 => format!("{} h ago", secs / 3600),
        _ => match secs / 86400 { 1 => "yesterday".into(), n => format!("{n} days ago") },
    }
}

/// Opens the system file manager at `path`.
fn reveal_in_file_manager(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn();
}

/// SHA256 fingerprint of an OpenSSH public key line.
fn fingerprint(public: &str) -> Option<String> {
    use russh::keys::ssh_key::{HashAlg, PublicKey};
    PublicKey::from_openssh(public.trim()).ok().map(|p| p.fingerprint(HashAlg::Sha256).to_string())
}

/// "SHA256:abcdefghij…uvwxyz".
fn short_fp(fp: &str) -> String {
    let body = fp.trim_start_matches("SHA256:");
    if body.chars().count() > 16 {
        let head: String = body.chars().take(10).collect();
        let tail: String = body.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
        format!("SHA256:{head}…{tail}")
    } else {
        fp.to_string()
    }
}

/// Fills in a key's type and public part from its private text.
fn describe_key(k: &mut SshKey, pass: Option<&str>) {
    match russh::keys::decode_secret_key(&k.private_key, pass) {
        Ok(pk) => {
            k.kind = pk.algorithm().to_string();
            k.public_key = pk.public_key().to_openssh().unwrap_or_default();
        }
        Err(_) => {
            k.kind = if k.private_key.contains("ENCRYPTED") || k.private_key.contains("aes") { "encrypted — enter the passphrase".into() } else { String::new() };
            k.public_key.clear();
        }
    }
}

fn generate_key(alg: &str) -> anyhow::Result<SshKey> {
    use russh::keys::{Algorithm, EcdsaCurve, PrivateKey};
    let algorithm = match alg {
        "rsa" => Algorithm::Rsa { hash: None },
        "ecdsa" => Algorithm::Ecdsa { curve: EcdsaCurve::NistP256 },
        _ => Algorithm::Ed25519,
    };
    let mut key = PrivateKey::random(&mut rand::rng(), algorithm)?;
    let comment = format!("termai-{}", vault::now_secs());
    key.set_comment(comment.clone());
    let pem = key.to_openssh(russh::keys::ssh_key::LineEnding::LF)?.to_string();
    let public = key.public_key().to_openssh()?;
    Ok(SshKey {
        label: format!("{} key", match alg { "rsa" => "RSA 4096", "ecdsa" => "ECDSA P-256", _ => "Ed25519" }),
        kind: key.algorithm().to_string(),
        private_key: pem,
        public_key: public,
        ..Default::default()
    })
}

/// Builds the POSIX shell command to append a public key to `~/.ssh/authorized_keys`,
/// rejecting embedded line breaks / NUL bytes and safely single-quote escaping `'`.
fn install_pubkey_command(public_key: &str) -> Option<String> {
    let trimmed = public_key.trim();
    if trimmed.is_empty() || trimmed.contains(['\r', '\n', '\0']) {
        return None;
    }
    let escaped = trimmed.replace('\'', "'\\''");
    Some(format!(
        "mkdir -p ~/.ssh && chmod 700 ~/.ssh && printf '%s\\n' '{escaped}' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys"
    ))
}

const MAX_SSH_INCLUDE_DEPTH: usize = 4;
const MAX_SSH_INCLUDE_FILES: usize = 64;
const MAX_SSH_KEY_BYTES: u64 = 256 * 1024;

#[derive(Default)]
struct SshEntry {
    hostname: Option<String>,
    user: Option<String>,
    port: Option<u16>,
    proxy_jump: Option<String>,
    identity_files: Vec<String>,
}

impl SshEntry {
    fn apply_directive(&mut self, key: &str, val: &str) {
        let clean = val.trim().trim_matches('"');
        if clean.is_empty() {
            return;
        }
        match key {
            "hostname" => {
                self.hostname.get_or_insert_with(|| clean.to_string());
            }
            "user" => {
                self.user.get_or_insert_with(|| clean.to_string());
            }
            "port" => {
                if self.port.is_none() {
                    self.port = clean.parse::<u16>().ok().filter(|&p| p > 0);
                }
            }
            "proxyjump" => {
                if self.proxy_jump.is_none() {
                    self.proxy_jump = Some(if clean.eq_ignore_ascii_case("none") { String::new() } else { clean.to_string() });
                }
            }
            "identityfile" => {
                if !self.identity_files.iter().any(|x| x == clean) {
                    self.identity_files.push(clean.to_string());
                }
            }
            _ => {}
        }
    }
}

struct SshConfigAcc {
    order: Vec<String>,
    entries: HashMap<String, SshEntry>,
    defaults: SshEntry,
    active_default: bool,
    active_aliases: Vec<String>,
}

impl SshConfigAcc {
    fn new() -> Self {
        Self {
            order: Vec::new(),
            entries: HashMap::new(),
            defaults: SshEntry::default(),
            active_default: true,
            active_aliases: Vec::new(),
        }
    }
}

/// Splits whitespace-separated OpenSSH tokens, preserving quoted segments.
fn split_ssh_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in s.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Expands `~/` (against `home_dir`) and relative paths (against `ssh_dir`).
fn expand_ssh_path(raw: &str, ssh_dir: &std::path::Path, home_dir: &std::path::Path) -> std::path::PathBuf {
    let trimmed = raw.trim().trim_matches('"');
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        home_dir.join(rest)
    } else if trimmed == "~" {
        home_dir.to_path_buf()
    } else {
        let p = std::path::PathBuf::from(trimmed);
        if p.is_absolute() {
            p
        } else {
            ssh_dir.join(p)
        }
    }
}

/// Simple glob matcher supporting `*` and `?`.
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Expands an OpenSSH `Include` pattern into sorted matching files.
fn expand_include_paths(pattern: &str, ssh_dir: &std::path::Path, home_dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    use std::path::{Component, PathBuf};
    let expanded = expand_ssh_path(pattern, ssh_dir, home_dir);
    let lossy = expanded.to_string_lossy();
    if !lossy.contains('*') && !lossy.contains('?') {
        return if expanded.is_file() { vec![expanded] } else { Vec::new() };
    }
    let mut paths = vec![PathBuf::new()];
    for comp in expanded.components() {
        match comp {
            Component::Normal(os) => {
                let seg = os.to_string_lossy();
                if seg.contains('*') || seg.contains('?') {
                    let mut next = Vec::new();
                    for base in &paths {
                        let Ok(rd) = std::fs::read_dir(base) else { continue };
                        let mut entries: Vec<PathBuf> = rd
                            .filter_map(Result::ok)
                            .filter(|e| glob_match(&seg, &e.file_name().to_string_lossy()))
                            .map(|e| e.path())
                            .collect();
                        entries.sort();
                        next.extend(entries);
                    }
                    paths = next;
                } else {
                    for p in &mut paths {
                        p.push(os);
                    }
                }
            }
            other => {
                for p in &mut paths {
                    p.push(other.as_os_str());
                }
            }
        }
    }
    paths.retain(|p| p.is_file());
    paths.sort();
    paths
}

/// Extracts the jump host alias/address from `ProxyJump` values such as `bastion`,
/// `user@bastion:2222`, `[::1]:2222`, or `hop1,hop2`.
fn extract_jump_host_name(raw: &str) -> &str {
    let hop = raw
        .split(',')
        .rev()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .trim();
    let after_user = hop.rsplit_once('@').map(|(_, h)| h).unwrap_or(hop);
    if let Some(rest) = after_user.strip_prefix('[') {
        rest.split_once(']').map(|(h, _)| h).unwrap_or(rest)
    } else if let Some((h, port)) = after_user.rsplit_once(':') {
        if !h.contains(':') && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
            h
        } else {
            after_user
        }
    } else {
        after_user
    }
}

/// Loads a readable OpenSSH private key into `v.keys`, deduplicating against existing keys
/// and sealing it with `seal_fn` so plaintext private keys never reach the vault file.
fn load_or_dedup_identity_key(
    path: &std::path::Path,
    v: &mut vault::Vault,
    seal_fn: &mut impl FnMut(&str) -> Result<String, String>,
    skipped_keys: &mut std::collections::HashSet<std::path::PathBuf>,
    seal_err: &mut Option<String>,
) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SSH_KEY_BYTES {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    if !raw.contains("BEGIN ") || !raw.contains("PRIVATE KEY") {
        return None;
    }
    let mut candidate = SshKey {
        label: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Imported key".into()),
        private_key: raw,
        ..Default::default()
    };
    describe_key(&mut candidate, None);
    let raw_trimmed = candidate.private_key.trim();
    let pub_trimmed = candidate.public_key.trim();
    if let Some(existing) = v.keys.iter().find(|k| {
        (!raw_trimmed.is_empty() && k.private_key.trim() == raw_trimmed)
            || (!pub_trimmed.is_empty() && k.public_key.trim() == pub_trimmed)
    }) {
        crate::credentials::wipe(&mut candidate.private_key);
        return Some(existing.id.clone());
    }
    match seal_fn(&candidate.private_key) {
        Ok(enc) => {
            candidate.private_key_enc = enc;
            candidate.problem = None;
            let id = candidate.id.clone();
            v.keys.push(candidate);
            Some(id)
        }
        Err(e) => {
            crate::credentials::wipe(&mut candidate.private_key);
            skipped_keys.insert(path.to_path_buf());
            if seal_err.is_none() {
                *seal_err = Some(e);
            }
            None
        }
    }
}

fn parse_ssh_config_inner(
    text: &str,
    ssh_dir: &std::path::Path,
    home_dir: &std::path::Path,
    depth: usize,
    visited: &mut std::collections::HashSet<std::path::PathBuf>,
    acc: &mut SshConfigAcc,
) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, val) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (k.to_ascii_lowercase(), v.trim().trim_start_matches('=').trim().to_string()),
            None => continue,
        };
        match k.as_str() {
            "include" => {
                if depth >= MAX_SSH_INCLUDE_DEPTH {
                    continue;
                }
                let saved_default = acc.active_default;
                let saved_aliases = acc.active_aliases.clone();
                for pat in split_ssh_tokens(&val) {
                    for inc_path in expand_include_paths(&pat, ssh_dir, home_dir) {
                        if visited.len() >= MAX_SSH_INCLUDE_FILES {
                            break;
                        }
                        let canon = std::fs::canonicalize(&inc_path).unwrap_or_else(|_| inc_path.clone());
                        if !visited.insert(canon) {
                            continue;
                        }
                        if let Ok(inc_text) = std::fs::read_to_string(&inc_path) {
                            acc.active_default = saved_default;
                            acc.active_aliases = saved_aliases.clone();
                            parse_ssh_config_inner(&inc_text, ssh_dir, home_dir, depth + 1, visited, acc);
                        }
                    }
                }
                acc.active_default = saved_default;
                acc.active_aliases = saved_aliases;
            }
            "host" => {
                let tokens = split_ssh_tokens(&val);
                acc.active_default = tokens.iter().any(|t| t == "*");
                acc.active_aliases.clear();
                for tok in tokens {
                    if !tok.is_empty() && !tok.contains('*') && !tok.contains('?') && !tok.starts_with('!') {
                        acc.entries.entry(tok.clone()).or_insert_with(|| {
                            acc.order.push(tok.clone());
                            SshEntry::default()
                        });
                        if !acc.active_aliases.contains(&tok) {
                            acc.active_aliases.push(tok);
                        }
                    }
                }
            }
            "match" => {
                acc.active_default = false;
                acc.active_aliases.clear();
            }
            _ => {
                if acc.active_default {
                    acc.defaults.apply_directive(&k, &val);
                }
                for alias in &acc.active_aliases {
                    if let Some(entry) = acc.entries.get_mut(alias) {
                        entry.apply_directive(&k, &val);
                    }
                }
            }
        }
    }
}

/// Parses an OpenSSH config (supporting `Host *` defaults, multi-alias `Host`, `ProxyJump`,
/// `IdentityFile`, and `Include` with a recursion cap) and adds new hosts into `v`.
/// Returns `(hosts_added, skipped_unsealed_keys, first_seal_error)`.
fn parse_ssh_config_with_seal(
    text: &str,
    ssh_dir: &std::path::Path,
    home_dir: &std::path::Path,
    v: &mut vault::Vault,
    mut seal_fn: impl FnMut(&str) -> Result<String, String>,
) -> (usize, usize, Option<String>) {
    let mut visited = std::collections::HashSet::new();
    let root_cfg = ssh_dir.join("config");
    if root_cfg.is_file() {
        visited.insert(std::fs::canonicalize(&root_cfg).unwrap_or(root_cfg));
    }
    let mut acc = SshConfigAcc::new();
    parse_ssh_config_inner(text, ssh_dir, home_dir, 0, &mut visited, &mut acc);

    let mut added = 0;
    let mut skipped_keys = std::collections::HashSet::new();
    let mut seal_err = None;
    let mut pending_jumps: Vec<(usize, String)> = Vec::new();
    for alias in &acc.order {
        if v.hosts.iter().any(|x| x.label == *alias) {
            continue;
        }
        let entry = &acc.entries[alias];
        let address = entry
            .hostname
            .as_deref()
            .unwrap_or(alias.as_str())
            .replace("%h", alias);
        let username = entry
            .user
            .clone()
            .or_else(|| acc.defaults.user.clone())
            .unwrap_or_default();
        let port = entry.port.or(acc.defaults.port).unwrap_or(22);
        let proxy_jump_raw = match &entry.proxy_jump {
            Some(j) if j.is_empty() => None,
            Some(j) => Some(j.clone()),
            None => acc.defaults.proxy_jump.as_ref().filter(|j| !j.is_empty()).cloned(),
        };

        let mut key_id = None;
        let mut first_unloaded: Option<std::path::PathBuf> = None;
        for id_raw in entry.identity_files.iter().chain(acc.defaults.identity_files.iter()) {
            let path = expand_ssh_path(id_raw, ssh_dir, home_dir);
            let mut loaded = load_or_dedup_identity_key(&path, v, &mut seal_fn, &mut skipped_keys, &mut seal_err);
            if loaded.is_none() && path.extension().and_then(|e| e.to_str()) == Some("pub") {
                loaded = load_or_dedup_identity_key(&path.with_extension(""), v, &mut seal_fn, &mut skipped_keys, &mut seal_err);
            }
            if let Some(kid) = loaded {
                key_id = Some(kid);
                break;
            }
            first_unloaded.get_or_insert(path);
        }
        let notes = match (&key_id, first_unloaded) {
            (None, Some(p)) => format!("IdentityFile: {}", p.display()),
            _ => String::new(),
        };

        let idx = v.hosts.len();
        v.hosts.push(Host {
            label: alias.clone(),
            address,
            port,
            username,
            key_id,
            group: "SSH config".into(),
            notes,
            ..Default::default()
        });
        if let Some(j) = proxy_jump_raw {
            pending_jumps.push((idx, j));
        }
        added += 1;
    }

    // Second pass: resolve ProxyJump against both imported and pre-existing hosts.
    for (idx, raw_jump) in pending_jumps {
        let target_name = extract_jump_host_name(&raw_jump);
        if target_name.is_empty() {
            continue;
        }
        let my_id = v.hosts[idx].id.clone();
        let found_id = v
            .hosts
            .iter()
            .find(|h| h.id != my_id && h.label == target_name)
            .or_else(|| v.hosts.iter().find(|h| h.id != my_id && h.label.eq_ignore_ascii_case(target_name)))
            .or_else(|| v.hosts.iter().find(|h| h.id != my_id && h.address == target_name))
            .map(|h| h.id.clone());
        if let Some(jid) = found_id {
            v.hosts[idx].jump_host = Some(jid);
        }
    }

    if added > 0 && !v.groups.contains(&"SSH config".to_string()) {
        v.groups.push("SSH config".into());
    }
    (added, skipped_keys.len(), seal_err)
}

#[cfg(test)]
fn parse_ssh_config(text: &str, ssh_dir: &std::path::Path, home_dir: &std::path::Path, v: &mut vault::Vault) -> usize {
    parse_ssh_config_with_seal(text, ssh_dir, home_dir, v, vault::seal).0
}

/// Reads Host blocks from ~/.ssh/config (HostName, User, Port, ProxyJump, IdentityFile, Include).
fn import_ssh_config(v: &mut vault::Vault) -> (usize, usize, Option<String>) {
    let Some(home) = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf()) else { return (0, 0, None) };
    let ssh_dir = home.join(".ssh");
    let Ok(text) = std::fs::read_to_string(ssh_dir.join("config")) else { return (0, 0, None) };
    parse_ssh_config_with_seal(&text, &ssh_dir, &home, v, vault::seal)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(std::path::PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "termai-pages-{tag}-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// An app importing a backup (host "imported"), once the decryption has finished:
    /// `edit` runs while it is still going.
    fn import_with(edit: impl FnOnce(&mut App)) -> (App, egui::Context) {
        let ctx = egui::Context::default();
        let opts = crate::Options { demo: Some("test".into()), ..Default::default() };
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), opts);
        let backup = vault::Vault { hosts: vec![vault::Host { label: "imported".into(), ..Default::default() }], ..Default::default() };
        let raw = backup.export_encrypted_json("pw").unwrap();
        app.start_vault_import(&ctx, raw, "pw".into());
        edit(&mut app);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while app.vault_crypto.import_job.is_some() {
            assert!(std::time::Instant::now() < end, "the import never finished");
            app.vault_crypto_tick(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        (app, ctx)
    }

    /// One frame of the confirm dialog, answered with Escape when `cancel`.
    fn confirm_frame(app: &mut App, ctx: &egui::Context, cancel: bool) {
        let mut input = egui::RawInput::default();
        if cancel {
            input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        }
        let mut out = ctx.run_ui(input, |ui| app.confirm_dialog(&ui.ctx().clone()));
        out.textures_delta.clear();
    }

    #[test]
    fn import_replaces_an_unchanged_vault() {
        let (app, ctx) = import_with(|_| {});
        assert_eq!(app.vault.hosts.len(), 1);
        assert_eq!(app.vault.hosts[0].label, "imported");
        assert!(app.vault_crypto.ready_import.is_none() && tmp::<Confirm>(&ctx, "confirm").is_none());
    }

    #[test]
    fn import_asks_before_discarding_edits_made_meanwhile() {
        let edit = |app: &mut App| app.vault.hosts.push(vault::Host { label: "added meanwhile".into(), ..Default::default() });
        let kept = |app: &App| app.vault.hosts.iter().any(|h| h.label == "added meanwhile");
        let (mut app, ctx) = import_with(edit);
        assert!(kept(&app), "the edit must survive until the person decides");
        assert!(tmp::<Confirm>(&ctx, "confirm") == Some(Confirm::ReplaceVault));
        // Cancelled: the edit stays and the import is gone.
        confirm_frame(&mut app, &ctx, false);
        confirm_frame(&mut app, &ctx, true);
        assert!(kept(&app) && app.vault_crypto.ready_import.is_none());
        app.vault_crypto_tick(&ctx);
        assert!(tmp::<Confirm>(&ctx, "confirm").is_none(), "asked once");

        // A question that is already open isn't replaced.
        let (mut app, ctx) = import_with(|app| edit(app));
        set_tmp(&ctx, "confirm", Some(Confirm::ClearHistory));
        app.vault_crypto_tick(&ctx);
        assert!(tmp::<Confirm>(&ctx, "confirm") == Some(Confirm::ClearHistory));
    }

    #[test]
    fn forget_known_host_matches_by_identity_not_index() {
        let mut kh = vec![
            vault::KnownHost { host: "new-host".into(), port: 22, algorithm: "ssh-ed25519".into(), fingerprint: "SHA256:new".into() },
            vault::KnownHost { host: "web-01".into(), port: 22, algorithm: "ssh-ed25519".into(), fingerprint: "SHA256:aaa".into() },
            vault::KnownHost { host: "web-01".into(), port: 2222, algorithm: "ssh-ed25519".into(), fingerprint: "SHA256:bbb".into() },
        ];
        // Even though `new-host` was inserted at index 0 after the modal opened, forgetting
        // `web-01:22` removes only the exact `(host, port, fingerprint)` match.
        forget_known_host(&mut kh, "web-01", 22, "SHA256:aaa");
        assert_eq!(kh.len(), 2);
        assert_eq!(kh[0].host, "new-host");
        assert_eq!(kh[1].port, 2222);
    }

    #[test]
    fn install_pubkey_command_escapes_quotes_and_rejects_newlines() {
        let normal = install_pubkey_command("ssh-ed25519 AAAAC3Nza user@host\n").expect("valid key");
        assert!(normal.contains("'ssh-ed25519 AAAAC3Nza user@host'"));

        let quoted = install_pubkey_command("ssh-ed25519 AAAAC3Nza alice's laptop").expect("quoted comment");
        assert!(quoted.contains("alice'\\''s laptop"));
        assert!(!quoted.contains("alice's"));

        assert!(install_pubkey_command("ssh-ed25519 AAAAC3Nza\nrm -rf /").is_none());
        assert!(install_pubkey_command("ssh-ed25519 AAAAC3Nza\rid").is_none());
        assert!(install_pubkey_command("ssh-ed25519 AAAAC3Nza\0id").is_none());
        assert!(install_pubkey_command("   \n  ").is_none());
    }

    #[test]
    fn shortcuts_reflect_current_bindings() {
        assert!(SHORTCUTS.iter().any(|(k, d)| *k == "Ctrl+Shift+N" && *d == "New thread"));
        assert!(SHORTCUTS.iter().any(|(k, d)| *k == "Ctrl+Shift+L" && *d == "Show or hide AI in the timeline"));
        assert!(SHORTCUTS.iter().any(|(k, d)| *k == "Ctrl+F" && *d == "Find in terminal output"));
    }

    #[test]
    fn secret_undoer_is_cleared_and_forgotten() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let id = host_password_field_id();
        let mut pw = "hunter2".to_string();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
        let mut full = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.add(style::field(&mut pw, "Password").id(id).password(true));
                clear_secret_undoer(ui.ctx(), id);
            });
        });
        full.textures_delta.clear();
        assert!(egui::TextEdit::load_state(&ctx, id).is_some());
        forget_secret_field(&ctx, id);
        assert!(egui::TextEdit::load_state(&ctx, id).is_none());
    }

    #[test]
    fn parse_ssh_config_host_defaults_and_multi_alias() {
        let td = TestDir::new("defaults_multi");
        let ssh_dir = td.0.join(".ssh");
        std::fs::create_dir_all(&ssh_dir).unwrap();
        let cfg = r#"
# Global defaults can appear anywhere (here at the top)
Host *
    User ubuntu
    Port 2222

Host web1 web2 prod-* !web-skip
    HostName %h.internal.example.com

Host db
    HostName 10.0.2.20
    User postgres
    Port 5432
"#;
        let mut v = vault::Vault::default();
        let n = parse_ssh_config(cfg, &ssh_dir, &td.0, &mut v);
        assert_eq!(n, 3);
        assert!(v.groups.contains(&"SSH config".to_string()));
        assert!(!v.hosts.iter().any(|h| h.label == "*" || h.label.contains('*') || h.label.starts_with('!')));

        let web1 = v.hosts.iter().find(|h| h.label == "web1").unwrap();
        assert_eq!(web1.address, "web1.internal.example.com");
        assert_eq!(web1.username, "ubuntu");
        assert_eq!(web1.port, 2222);

        let web2 = v.hosts.iter().find(|h| h.label == "web2").unwrap();
        assert_eq!(web2.address, "web2.internal.example.com");
        assert_eq!(web2.username, "ubuntu");
        assert_eq!(web2.port, 2222);

        let db = v.hosts.iter().find(|h| h.label == "db").unwrap();
        assert_eq!(db.address, "10.0.2.20");
        assert_eq!(db.username, "postgres");
        assert_eq!(db.port, 5432);
    }

    #[test]
    fn parse_ssh_config_proxy_jump_forward_backward_and_none() {
        let td = TestDir::new("proxyjump");
        let ssh_dir = td.0.join(".ssh");
        std::fs::create_dir_all(&ssh_dir).unwrap();
        let cfg = r#"
Host app
    HostName 10.0.1.10
    ProxyJump admin@bastion:2200

Host direct
    HostName 10.0.1.20
    ProxyJump none

Host bastion
    HostName 198.51.100.5
    User ops

Host *
    ProxyJump bastion
"#;
        let mut v = vault::Vault::default();
        // Pre-existing host in vault referenced by ProxyJump
        v.hosts.push(Host { label: "existing-gw".into(), address: "198.51.100.9".into(), ..Default::default() });
        let n = parse_ssh_config(cfg, &ssh_dir, &td.0, &mut v);
        assert_eq!(n, 3);

        let bastion = v.hosts.iter().find(|h| h.label == "bastion").unwrap();
        let app = v.hosts.iter().find(|h| h.label == "app").unwrap();
        let direct = v.hosts.iter().find(|h| h.label == "direct").unwrap();

        assert_eq!(app.jump_host.as_deref(), Some(bastion.id.as_str()));
        assert_eq!(direct.jump_host, None, "ProxyJump none overrides Host *");
        assert_eq!(bastion.jump_host, None, "bastion must never jump to itself");
    }

    #[test]
    fn parse_ssh_config_identity_file_loads_dedups_and_notes_missing() {
        let td = TestDir::new("identity");
        let ssh_dir = td.0.join(".ssh");
        std::fs::create_dir_all(&ssh_dir).unwrap();
        let key = generate_key("ed25519").expect("generate ed25519 test key");
        let key_path = ssh_dir.join("id_deploy");
        std::fs::write(&key_path, &key.private_key).unwrap();

        let cfg = r#"
Host *
    IdentityFile ~/.ssh/id_deploy

Host alpha beta
    HostName 10.0.0.1

Host gamma
    HostName 10.0.0.2
    IdentityFile ~/.ssh/does_not_exist
"#;
        let mut v = vault::Vault::default();
        let n = parse_ssh_config(cfg, &ssh_dir, &td.0, &mut v);
        assert_eq!(n, 3);
        assert_eq!(v.keys.len(), 1, "shared IdentityFile must be deduplicated");
        assert!(!v.keys[0].private_key_enc.is_empty(), "imported private key must be sealed");

        let alpha = v.hosts.iter().find(|h| h.label == "alpha").unwrap();
        let beta = v.hosts.iter().find(|h| h.label == "beta").unwrap();
        let gamma = v.hosts.iter().find(|h| h.label == "gamma").unwrap();
        assert_eq!(alpha.key_id, Some(v.keys[0].id.clone()));
        assert_eq!(beta.key_id, alpha.key_id);
        // gamma falls back to Host *'s readable IdentityFile when its first one doesn't exist
        assert_eq!(gamma.key_id, alpha.key_id);

        // A host with ONLY a missing IdentityFile leaves key_id None and records a clean note.
        let cfg2 = r#"
Host lonely
    HostName 10.0.0.9
    IdentityFile ~/.ssh/missing_only_key
"#;
        let n2 = parse_ssh_config(cfg2, &ssh_dir, &td.0, &mut v);
        assert_eq!(n2, 1);
        let lonely = v.hosts.iter().find(|h| h.label == "lonely").unwrap();
        assert_eq!(lonely.key_id, None);
        assert!(lonely.notes.contains("missing_only_key"), "notes: {}", lonely.notes);
        assert_eq!(v.keys.len(), 1);
    }

    #[test]
    fn parse_ssh_config_skips_unsealable_private_keys() {
        let td = TestDir::new("unsealable");
        let ssh_dir = td.0.join(".ssh");
        std::fs::create_dir_all(&ssh_dir).unwrap();
        let key = generate_key("ed25519").expect("generate ed25519 test key");
        let key_path = ssh_dir.join("id_unsealable");
        std::fs::write(&key_path, &key.private_key).unwrap();

        let cfg = r#"
Host alpha beta
    HostName 10.0.0.10
    IdentityFile ~/.ssh/id_unsealable
"#;
        let mut v = vault::Vault::default();
        let (added, skipped, err) = parse_ssh_config_with_seal(cfg, &ssh_dir, &td.0, &mut v, |_| Err("system keychain unavailable".to_string()));
        assert_eq!(added, 2);
        assert_eq!(skipped, 1, "same unsealable key path should be counted once");
        assert_eq!(err.as_deref(), Some("system keychain unavailable"));
        assert!(v.keys.is_empty(), "unsealable private keys must never be stored in plaintext");
        for host in &v.hosts {
            assert_eq!(host.key_id, None);
            assert!(host.notes.contains("id_unsealable"), "notes: {}", host.notes);
        }
    }

    #[test]
    fn parse_ssh_config_include_globs_and_cycle_guard() {
        let td = TestDir::new("include");
        let ssh_dir = td.0.join(".ssh");
        let conf_d = ssh_dir.join("conf.d");
        std::fs::create_dir_all(&conf_d).unwrap();

        std::fs::write(
            conf_d.join("01-prod.conf"),
            "Host prod-a\n    HostName 10.1.0.1\nInclude conf.d/02-cycle.conf\n",
        )
        .unwrap();
        std::fs::write(
            conf_d.join("02-cycle.conf"),
            "Include conf.d/01-prod.conf\nHost prod-b\n    HostName 10.1.0.2\n",
        )
        .unwrap();
        // Deeper than MAX_SSH_INCLUDE_DEPTH (4): d1 -> d2 -> d3 -> d4 -> d5
        for i in 1..=5 {
            let next = if i < 5 { format!("Include deep{}.conf\n", i + 1) } else { String::new() };
            std::fs::write(
                ssh_dir.join(format!("deep{i}.conf")),
                format!("{next}Host depth-{i}\n    HostName 10.2.0.{i}\n"),
            )
            .unwrap();
        }

        let cfg = r#"
Include conf.d/*.conf
Include deep1.conf

Host *
    User deploy
"#;
        let mut v = vault::Vault::default();
        let n = parse_ssh_config(cfg, &ssh_dir, &td.0, &mut v);
        assert!(n >= 5);
        let prod_a = v.hosts.iter().find(|h| h.label == "prod-a").expect("prod-a from glob include");
        let prod_b = v.hosts.iter().find(|h| h.label == "prod-b").expect("prod-b from nested include");
        assert_eq!(prod_a.username, "deploy", "Host * at bottom applies to included hosts too");
        assert_eq!(prod_b.username, "deploy");
        assert!(v.hosts.iter().any(|h| h.label == "depth-4"), "depth 4 is within cap");
        assert!(!v.hosts.iter().any(|h| h.label == "depth-5"), "depth 5 exceeds recursion cap");
    }

    /// One frame of a card with hover actions ("Connect" and "•••" with a menu); returns
    /// (the ••• button's rect, the first menu item's rect if the menu showed, clicked items).
    fn card_frame(ctx: &egui::Context, events: Vec<egui::Event>, t: f64) -> (Rect, Option<Rect>, usize) {
        let mut out = (Rect::NOTHING, None, 0);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))), time: Some(t), events, ..Default::default() };
        let mut full = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let (card, _) = ui.allocate_exact_size(vec2(400.0, 64.0), Sense::click());
                let r = Rect::from_min_max(pos2(card.right() - 118.0, card.top()), pos2(card.right() - 12.0, card.bottom()));
                hover_actions(ui, card, r, "card", style::SP_4, |a| {
                    btn(Kind::Primary, "Connect").small().ui(a);
                    let m = more_btn(a, "More");
                    out.0 = m.rect;
                    style::dropdown_menu(&m, |ui| {
                        let first = style::menu_item(ui, Some(Icon::Plug), "Connect", "Enter", false);
                        out.1 = Some(first.rect);
                        if first.clicked() {
                            out.2 += 1;
                            ui.close();
                        }
                        for k in 0..8 {
                            style::menu_item(ui, None, &format!("Item {k}"), "", false);
                        }
                    });
                    Some(m)
                });
            });
        });
        full.textures_delta.clear();
        out
    }

    #[test]
    fn a_hover_menu_stays_open_while_the_pointer_moves_into_it() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let mut t = 0.0;
        let mut step = |ev: Vec<egui::Event>| {
            t += 0.05;
            card_frame(&ctx, ev, t)
        };
        let click = |p: egui::Pos2| {
            vec![
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() },
            ]
        };
        // Hover the card: the actions show; open the menu.
        let (more, item, _) = step(vec![egui::Event::PointerMoved(pos2(200.0, 40.0))]);
        assert!(more.is_positive() && item.is_none());
        step(vec![egui::Event::PointerMoved(more.center())]);
        step(click(more.center()));
        let (_, item, _) = step(vec![]);
        let item = item.expect("the menu is open");
        // Move down into the menu (off the card) over several frames: it stays open.
        let from = more.center();
        let mut last = None;
        for k in 1..=8 {
            let p = from + (item.center() - from) * (k as f32 / 8.0);
            last = step(vec![egui::Event::PointerMoved(p)]).1;
            assert!(last.is_some(), "the menu closed at step {k} ({p:?})");
        }
        // Clicking its item runs it and closes the menu.
        let (_, _, clicked) = step(click(last.unwrap().center()));
        assert_eq!(clicked, 1);
        let (_, item, _) = step(vec![egui::Event::PointerMoved(pos2(600.0, 500.0))]);
        assert!(item.is_none());
        // Open again; Esc closes it; a click outside does too.
        step(vec![egui::Event::PointerMoved(more.center())]);
        step(click(more.center()));
        assert!(step(vec![]).1.is_some());
        step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        assert!(step(vec![]).1.is_none(), "Esc closes it");
        step(click(more.center()));
        assert!(step(vec![]).1.is_some());
        step(click(pos2(700.0, 600.0)));
        assert!(step(vec![egui::Event::PointerMoved(pos2(700.0, 600.0))]).1.is_none(), "a click outside closes it");
    }
}
