//! SFTP: a two-pane file browser (this computer on the left, the server on the
//! right) with breadcrumbs, sortable columns, row menus and a transfers drawer.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, pos2, vec2, CornerRadius, Rect, RichText, Sense, Stroke, UiBuilder};
use russh_sftp::client::SftpSession;

use crate::app::{Active, App, Status};
use crate::session::{runtime, SshHandle};
use crate::style::{self, btn, Icon, Kind, RichExt};

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Last modification, seconds since the Unix epoch.
    pub modified: Option<u64>,
    /// Unix permission bits, when known.
    pub perms: Option<u32>,
}

pub enum SftpEvent {
    Ready(Arc<SftpSession>, String),
    Listing(String, Vec<Entry>),
    Done(String),
    Failed(String),
    /// A transfer finished: its id and the result message.
    TransferDone(u64, Result<String, String>),
}

/// Where a transfer stands.
#[derive(Clone, PartialEq)]
pub enum TransferState {
    Running,
    Done,
    Failed(String),
}

/// One upload or download, shown in the transfers drawer (SF-5).
pub struct Transfer {
    pub id: u64,
    pub name: String,
    pub upload: bool,
    pub total: u64,
    pub done: Arc<AtomicU64>,
    pub cancel: Arc<AtomicBool>,
    pub state: TransferState,
    pub started: Instant,
    pub secs: f32,
}

pub struct SftpView {
    pub session_id: u64,
    pub title: String,
    pub sftp: Option<Arc<SftpSession>>,
    pub remote_dir: String,
    pub remote: Vec<Entry>,
    pub local_dir: PathBuf,
    pub local: Vec<Entry>,
    pub sel_remote: Option<usize>,
    pub sel_local: Option<usize>,
    pub status: String,
    pub busy: bool,
    pub transfers: Vec<Transfer>,
    next_transfer: u64,
    /// Per pane (0 = this computer, 1 = server): the path being typed, a new folder's name, the sort.
    path_edit: [Option<String>; 2],
    new_folder: [Option<String>; 2],
    sort: [(u8, bool); 2],
    /// (remote pane, index, new name).
    rename: Option<(bool, usize, String)>,
    /// (remote pane, index) waiting for the person's OK.
    confirm_delete: Option<(bool, usize)>,
    /// Which pane was clicked last (keyboard shortcuts act on it).
    active_remote: bool,
    tx: std::sync::mpsc::Sender<SftpEvent>,
    rx: std::sync::mpsc::Receiver<SftpEvent>,
}

impl SftpView {
    fn blank(session_id: u64, title: String) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let local_dir = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        Self {
            session_id,
            title,
            sftp: None,
            remote_dir: String::new(),
            remote: vec![],
            local_dir,
            local: vec![],
            sel_remote: None,
            sel_local: None,
            status: "Opening SFTP…".into(),
            busy: true,
            transfers: vec![],
            next_transfer: 1,
            path_edit: [None, None],
            new_folder: [None, None],
            sort: [(0, true), (0, true)],
            rename: None,
            confirm_delete: None,
            active_remote: true,
            tx,
            rx,
        }
    }

    pub fn open(session_id: u64, title: String, ssh: SshHandle, ctx: egui::Context) -> Self {
        let mut v = Self::blank(session_id, title);
        v.refresh_local();
        let tx = v.tx.clone();
        runtime().spawn(async move {
            let res = async {
                let ch = ssh.channel_open_session().await?;
                ch.request_subsystem(true, "sftp").await?;
                let s = SftpSession::new(ch.into_stream()).await?;
                let home = s.canonicalize(".").await?;
                anyhow::Ok((Arc::new(s), home))
            }
            .await;
            let _ = match res {
                Ok((s, home)) => tx.send(SftpEvent::Ready(s, home)),
                Err(e) => tx.send(SftpEvent::Failed(format!("SFTP is not available: {e}"))),
            };
            ctx.request_repaint();
        });
        v
    }

    /// Sample listings and transfers for `--demo sftp` (no server behind it).
    pub fn demo(session_id: u64, title: String) -> Self {
        let mut v = Self::blank(session_id, title);
        let now = crate::vault::now_secs();
        let e = |name: &str, is_dir: bool, size: u64, ago: u64, perms: u32| Entry { name: name.into(), is_dir, size, modified: Some(now - ago), perms: Some(perms) };
        v.local_dir = PathBuf::from(if cfg!(windows) { r"C:\Users\you\Projects\shop-api" } else { "/home/you/Projects/shop-api" });
        v.local = vec![
            e("deploy", true, 0, 3600 * 30, 0o40755),
            e("src", true, 0, 600, 0o40755),
            e(".env.production", false, 812, 86400 * 3, 0o100600),
            e("Cargo.toml", false, 1_240, 86400 * 2, 0o100644),
            e("README.md", false, 6_912, 86400 * 9, 0o100644),
            e("release-0.29.4.tar.gz", false, 48_213_004, 1800, 0o100644),
            e("run.sh", false, 433, 86400 * 40, 0o100755),
        ];
        v.remote_dir = "/home/deploy/apps/shop-api".into();
        v.remote = vec![
            e("current", true, 0, 7200, 0o40755),
            e("logs", true, 0, 120, 0o40755),
            e("releases", true, 0, 7200, 0o40755),
            e("shared", true, 0, 86400 * 60, 0o40750),
            e("config.toml", false, 2_048, 86400, 0o100640),
            e("deploy_key.pem", false, 1_679, 86400 * 200, 0o100600),
            e("error.log", false, 3_481_201, 45, 0o100644),
            e("restart.sh", false, 289, 86400 * 12, 0o100755),
        ];
        v.sel_remote = Some(6);
        v.status = "Connected".into();
        v.busy = false;
        let t = |id: u64, name: &str, upload: bool, total: u64, done: u64, state: TransferState| Transfer {
            id,
            name: name.into(),
            upload,
            total,
            done: Arc::new(AtomicU64::new(done)),
            cancel: Arc::new(AtomicBool::new(false)),
            state,
            started: Instant::now() - std::time::Duration::from_secs(12),
            secs: 3.2,
        };
        v.transfers = vec![
            t(1, "release-0.29.4.tar.gz", true, 48_213_004, 29_850_112, TransferState::Running),
            t(2, "error.log", false, 3_481_201, 3_481_201, TransferState::Done),
        ];
        v.next_transfer = 3;
        v
    }

    pub fn refresh_local(&mut self) {
        let mut list = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.local_dir) {
            for e in rd.flatten() {
                let md = e.metadata().ok();
                let modified = md.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
                list.push(Entry {
                    name: e.file_name().to_string_lossy().to_string(),
                    is_dir: md.as_ref().map(|m| m.is_dir()).unwrap_or(false),
                    size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified,
                    perms: md.as_ref().and_then(local_mode),
                });
            }
        }
        sort(&mut list);
        self.local = list;
        self.sel_local = None;
    }

    pub fn list_remote(&mut self, dir: String, ctx: &egui::Context) {
        let Some(s) = self.sftp.clone() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        runtime().spawn(async move {
            let res = async {
                let canon = s.canonicalize(dir.as_str()).await?;
                let mut list = vec![];
                for e in s.read_dir(canon.as_str()).await? {
                    let name = e.file_name();
                    if name == "." || name == ".." {
                        continue;
                    }
                    let md = e.metadata();
                    list.push(Entry { name, is_dir: md.is_dir(), size: md.size.unwrap_or(0), modified: md.mtime.map(|t| t as u64), perms: md.permissions });
                }
                anyhow::Ok((canon, list))
            }
            .await;
            let _ = match res {
                Ok((d, mut l)) => {
                    sort(&mut l);
                    tx.send(SftpEvent::Listing(d, l))
                }
                Err(e) => tx.send(SftpEvent::Failed(format!("Could not list {dir}: {e}"))),
            };
            ctx.request_repaint();
        });
    }

    fn remote_path(&self, name: &str) -> String {
        if self.remote_dir.ends_with('/') {
            format!("{}{}", self.remote_dir, name)
        } else {
            format!("{}/{}", self.remote_dir, name)
        }
    }

    fn run(&mut self, ctx: &egui::Context, label: String, job: impl std::future::Future<Output = anyhow::Result<String>> + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status = label;
        runtime().spawn(async move {
            let _ = match job.await {
                Ok(msg) => tx.send(SftpEvent::Done(msg)),
                Err(e) => tx.send(SftpEvent::Failed(e.to_string())),
            };
            ctx.request_repaint();
        });
    }

    /// Starts a tracked, cancellable transfer.
    fn start_transfer<F, Fut>(&mut self, ctx: &egui::Context, name: String, upload: bool, total: u64, job: F)
    where
        F: FnOnce(Arc<AtomicU64>, Arc<AtomicBool>, egui::Context) -> Fut,
        Fut: std::future::Future<Output = anyhow::Result<String>> + Send + 'static,
    {
        let id = self.next_transfer;
        self.next_transfer += 1;
        let done = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        self.transfers.push(Transfer { id, name, upload, total, done: done.clone(), cancel: cancel.clone(), state: TransferState::Running, started: Instant::now(), secs: 0.0 });
        let fut = job(done, cancel, ctx.clone());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        runtime().spawn(async move {
            let r = fut.await.map_err(|e| e.to_string());
            let _ = tx.send(SftpEvent::TransferDone(id, r));
            ctx.request_repaint();
        });
    }

    /// Downloads the remote entry at `i` into the local folder.
    pub fn download_at(&mut self, i: usize, ctx: &egui::Context) {
        let (Some(e), Some(s)) = (self.remote.get(i).cloned(), self.sftp.clone()) else { return };
        if e.is_dir {
            self.status = "Folders can't be copied yet; pick a file.".into();
            return;
        }
        let from = self.remote_path(&e.name);
        let to = self.local_dir.join(&e.name);
        self.start_transfer(ctx, e.name.clone(), false, e.size, move |done, cancel, ctx| async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut f = s.open(from.as_str()).await?;
            let mut out = tokio::fs::File::create(&to).await?;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(out);
                    let _ = tokio::fs::remove_file(&to).await;
                    anyhow::bail!("Cancelled");
                }
                let n = f.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n]).await?;
                done.fetch_add(n as u64, Ordering::Relaxed);
                ctx.request_repaint();
            }
            out.flush().await?;
            Ok(format!("Downloaded {}", e.name))
        });
    }

    /// Uploads the local entry at `i` into the remote folder.
    pub fn upload_at(&mut self, i: usize, ctx: &egui::Context) {
        let (Some(e), Some(s)) = (self.local.get(i).cloned(), self.sftp.clone()) else { return };
        if e.is_dir {
            self.status = "Folders can't be copied yet; pick a file.".into();
            return;
        }
        let from = self.local_dir.join(&e.name);
        let to = self.remote_path(&e.name);
        self.start_transfer(ctx, e.name.clone(), true, e.size, move |done, cancel, ctx| async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut src = tokio::fs::File::open(&from).await?;
            let mut f = s.create(to.as_str()).await?;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(f);
                    let _ = s.remove_file(to.as_str()).await;
                    anyhow::bail!("Cancelled");
                }
                let n = src.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                f.write_all(&buf[..n]).await?;
                done.fetch_add(n as u64, Ordering::Relaxed);
                ctx.request_repaint();
            }
            f.shutdown().await?;
            Ok(format!("Uploaded {}", e.name))
        });
    }

    fn delete_at(&mut self, remote: bool, i: usize, ctx: &egui::Context) {
        if remote {
            let (Some(e), Some(s)) = (self.remote.get(i).cloned(), self.sftp.clone()) else { return };
            let path = self.remote_path(&e.name);
            self.run(ctx, format!("Deleting {}…", e.name), async move {
                if e.is_dir {
                    s.remove_dir(path.as_str()).await?;
                } else {
                    s.remove_file(path.as_str()).await?;
                }
                Ok(format!("Deleted {}", e.name))
            });
        } else if let Some(e) = self.local.get(i).cloned() {
            let p = self.local_dir.join(&e.name);
            let r = if e.is_dir { std::fs::remove_dir(&p) } else { std::fs::remove_file(&p) };
            self.status = match r {
                Ok(()) => format!("Deleted {}", e.name),
                Err(err) => format!("Could not delete {}: {err}", e.name),
            };
            self.refresh_local();
        }
    }

    fn mkdir(&mut self, remote: bool, name: String, ctx: &egui::Context) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if remote {
            let Some(s) = self.sftp.clone() else { return };
            let path = self.remote_path(&name);
            self.run(ctx, format!("Creating {name}…"), async move {
                s.create_dir(path.as_str()).await?;
                Ok(format!("Created {name}"))
            });
        } else {
            self.status = match std::fs::create_dir(self.local_dir.join(&name)) {
                Ok(()) => format!("Created {name}"),
                Err(e) => format!("Could not create {name}: {e}"),
            };
            self.refresh_local();
        }
    }

    fn rename_at(&mut self, remote: bool, i: usize, new: String, ctx: &egui::Context) {
        let new = new.trim().to_string();
        let list = if remote { &self.remote } else { &self.local };
        let Some(e) = list.get(i).cloned() else { return };
        if new.is_empty() || new == e.name {
            return;
        }
        if remote {
            let Some(s) = self.sftp.clone() else { return };
            let (from, to) = (self.remote_path(&e.name), self.remote_path(&new));
            self.run(ctx, format!("Renaming {}…", e.name), async move {
                s.rename(from.as_str(), to.as_str()).await?;
                Ok(format!("Renamed to {new}"))
            });
        } else {
            self.status = match std::fs::rename(self.local_dir.join(&e.name), self.local_dir.join(&new)) {
                Ok(()) => format!("Renamed to {new}"),
                Err(err) => format!("Could not rename: {err}"),
            };
            self.refresh_local();
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                SftpEvent::Ready(s, home) => {
                    self.sftp = Some(s);
                    self.status = "Connected".into();
                    self.list_remote(home, ctx);
                }
                SftpEvent::Listing(d, l) => {
                    self.remote_dir = d;
                    self.remote = l;
                    self.sel_remote = None;
                    self.busy = false;
                }
                SftpEvent::Done(msg) => {
                    self.status = msg;
                    self.busy = false;
                    self.refresh_local();
                    let d = self.remote_dir.clone();
                    self.list_remote(d, ctx);
                }
                SftpEvent::Failed(msg) => {
                    self.status = msg;
                    self.busy = false;
                }
                SftpEvent::TransferDone(id, r) => {
                    if let Some(t) = self.transfers.iter_mut().find(|t| t.id == id) {
                        t.secs = t.started.elapsed().as_secs_f32();
                        t.state = match &r {
                            Ok(_) => TransferState::Done,
                            Err(e) => TransferState::Failed(e.clone()),
                        };
                    }
                    self.status = match r {
                        Ok(m) => m,
                        Err(e) => e,
                    };
                    self.refresh_local();
                    let d = self.remote_dir.clone();
                    self.list_remote(d, ctx);
                }
            }
        }
    }

    pub fn go_remote(&mut self, name: &str, ctx: &egui::Context) {
        let p = if name == ".." { format!("{}/..", self.remote_dir) } else { self.remote_path(name) };
        self.list_remote(p, ctx);
    }

    fn entries(&self, remote: bool) -> &[Entry] {
        if remote {
            &self.remote
        } else {
            &self.local
        }
    }

    fn selected(&self, remote: bool) -> Option<usize> {
        if remote {
            self.sel_remote
        } else {
            self.sel_local
        }
    }

    fn set_selected(&mut self, remote: bool, i: Option<usize>) {
        if remote {
            self.sel_remote = i;
        } else {
            self.sel_local = i;
        }
        self.active_remote = remote;
    }

    fn full_path(&self, remote: bool, name: &str) -> String {
        if remote {
            self.remote_path(name)
        } else {
            self.local_dir.join(name).display().to_string()
        }
    }

    /// Breadcrumb segments (label, path) for a pane (SF-3).
    fn crumbs(&self, remote: bool) -> Vec<(String, String)> {
        if remote {
            let mut out = vec![("/".to_string(), "/".to_string())];
            let mut acc = String::new();
            for seg in self.remote_dir.split('/').filter(|s| !s.is_empty()) {
                acc = format!("{acc}/{seg}");
                out.push((seg.to_string(), acc.clone()));
            }
            out
        } else {
            let mut out: Vec<(String, String)> = self
                .local_dir
                .ancestors()
                .map(|p| {
                    let label = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string().trim_end_matches(['\\', '/']).to_string());
                    (if label.is_empty() { "/".into() } else { label }, p.display().to_string())
                })
                .collect();
            out.reverse();
            out
        }
    }
}

#[cfg(unix)]
fn local_mode(m: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(m.permissions().mode())
}
#[cfg(not(unix))]
fn local_mode(_m: &std::fs::Metadata) -> Option<u32> {
    None
}

fn sort(list: &mut [Entry]) {
    list.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

pub fn human_size(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// "rwxr-xr-x" (with a leading d for folders) from Unix mode bits.
fn perm_string(mode: u32, is_dir: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if is_dir { 'd' } else { '-' });
    for shift in [6, 3, 0] {
        let b = (mode >> shift) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// A short relative time, or a UTC date for older files.
fn when(secs: u64) -> String {
    let now = crate::vault::now_secs();
    let d = now.saturating_sub(secs);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        86400..=2_591_999 => match d / 86400 { 1 => "yesterday".into(), n => format!("{n} days ago") },
        _ => {
            // Civil date from days since the epoch (Howard Hinnant's algorithm).
            let z = (secs / 86400) as i64 + 719_468;
            let era = z.div_euclid(146_097);
            let doe = z - era * 146_097;
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let day = doy - (153 * mp + 2) / 5 + 1;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
            format!("{year}-{month:02}-{day:02}")
        }
    }
}

/// An icon for a file by its name (SF: file icons).
fn file_icon(name: &str, is_dir: bool) -> Icon {
    if is_dir {
        return Icon::Folder;
    }
    let lower = name.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    if lower.starts_with("id_") || ["pem", "key", "pub", "crt", "cer", "p12"].contains(&ext) {
        Icon::Key
    } else if ["sh", "bash", "zsh", "ps1", "bat", "cmd", "fish"].contains(&ext) {
        Icon::Terminal
    } else if ["json", "yaml", "yml", "toml", "conf", "ini", "rs", "py", "js", "ts", "go", "rb", "php", "c", "h", "cpp", "java", "xml", "html", "css", "env", "production"].contains(&ext) {
        Icon::Braces
    } else if ["log", "txt", "md", "csv"].contains(&ext) {
        Icon::List
    } else {
        Icon::File
    }
}

/// What happened in a pane this frame.
enum PaneEv {
    Select(usize),
    Open(usize),
    Up,
    Refresh,
    Goto(String),
    Sort(u8),
    StartNewFolder,
    NewFolder(String),
    StartRename(usize),
    Rename(usize, String),
    CancelEdit,
    CopyPath(usize),
    AskDelete(usize),
    Transfer(usize),
    Reveal(usize),
}

const COLS: [f32; 4] = [0.50, 0.14, 0.17, 0.19];

fn col_xs(rect: Rect) -> [f32; 4] {
    let inner = rect.width() - 16.0;
    let mut x = rect.left() + 8.0;
    let mut out = [0.0; 4];
    for (i, f) in COLS.iter().enumerate() {
        out[i] = x;
        x += inner * f;
    }
    out
}

/// Draws one pane into `rect` and returns what the person did.
fn pane(ui: &mut egui::Ui, rect: Rect, f: &mut SftpView, remote: bool) -> Vec<PaneEv> {
    let mut ev = vec![];
    let side = remote as usize;
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(style::R_MD), style::bg_surface());
    p.rect_stroke(rect, CornerRadius::same(style::R_MD), style::stroke_subtle(), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(12.0, 10.0));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut ui;
    ui.spacing_mut().item_spacing.y = style::SP_8;
    let connected = !remote || f.sftp.is_some();

    // Title row with the pane's actions.
    ui.horizontal(|ui| {
        ui.set_height(style::H_CONTROL);
        style::icon(ui, if remote { Icon::Server } else { Icon::Panel }, 15.0, style::TEXT_SECONDARY);
        ui.label(RichText::new(if remote { f.title.as_str() } else { "This computer" }).size(style::TS_BODY).medium().color(style::TEXT_PRIMARY));
        let n = f.entries(remote).len();
        ui.label(RichText::new(format!("{n} item{}", if n == 1 { "" } else { "s" })).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = style::SP_2;
            if btn(Kind::Ghost, "").icon(Icon::Plus).tip("New folder").enabled(connected).ui(ui).clicked() {
                ev.push(PaneEv::StartNewFolder);
            }
            if btn(Kind::Ghost, "").icon(Icon::Refresh).tip("Refresh").enabled(connected).ui(ui).clicked() {
                ev.push(PaneEv::Refresh);
            }
            if btn(Kind::Ghost, "").icon(Icon::Up).tip("Up one folder").enabled(connected).ui(ui).clicked() {
                ev.push(PaneEv::Up);
            }
        });
    });

    // Breadcrumbs, or the path as text while editing (SF-3).
    let crumbs_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), style::H_CONTROL));
    ui.allocate_rect(crumbs_rect, Sense::hover());
    let editing = f.path_edit[side].is_some();
    let focused_edit = editing && ui.ctx().memory(|m| m.has_focus(ui.scope_id().with(("path_edit", side))));
    ui.painter().rect_filled(crumbs_rect, CornerRadius::same(style::R_SM), style::bg_input());
    ui.painter().rect_stroke(crumbs_rect, CornerRadius::same(style::R_SM), Stroke::new(1.0, if focused_edit { style::ACCENT_FG } else { style::border_default() }), egui::StrokeKind::Inside);
    let mut cu = ui.new_child(UiBuilder::new().max_rect(crumbs_rect.shrink2(vec2(4.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    cu.spacing_mut().item_spacing.x = 0.0;
    if let Some(text) = f.path_edit[side].as_mut() {
        let id = cu.scope_id().with(("path_edit", side));
        let r = cu.add(egui::TextEdit::singleline(text).id(id).frame(egui::Frame::new()).font(style::mono(style::TS_SMALL)).desired_width(f32::INFINITY).margin(vec2(6.0, 6.0)));
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        if r.lost_focus() {
            if cu.input(|i| i.key_pressed(egui::Key::Enter)) {
                ev.push(PaneEv::Goto(text.trim().to_string()));
            } else {
                ev.push(PaneEv::CancelEdit);
            }
        }
    } else {
        let crumbs = f.crumbs(remote);
        // Keep the tail visible: drop leading segments that don't fit.
        let font = style::ui_font(style::TS_SMALL);
        let widths: Vec<f32> = crumbs.iter().map(|(l, _)| cu.painter().layout_no_wrap(l.clone(), font.clone(), style::TEXT_PRIMARY).size().x + 12.0 + 14.0).collect();
        let room = crumbs_rect.width() - 40.0;
        let mut start = 0;
        while start + 1 < crumbs.len() && widths[start..].iter().sum::<f32>() > room {
            start += 1;
        }
        if start > 0 {
            cu.label(RichText::new(" … ").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        }
        for (k, (label, path)) in crumbs.iter().enumerate().skip(start) {
            let last = k + 1 == crumbs.len();
            if k > start {
                style::icon(&mut cu, Icon::ChevronRight, 10.0, style::TEXT_DISABLED);
            }
            let g = cu.painter().layout_no_wrap(label.clone(), font.clone(), style::TEXT_PRIMARY);
            let (r, resp) = cu.allocate_exact_size(vec2(g.size().x + 12.0, style::H_COMPACT - 2.0), Sense::click());
            let h = style::hover_t(&cu, &resp);
            if h > 0.0 {
                cu.painter().rect_filled(r, CornerRadius::same(style::R_XS), style::BG_HOVER.gamma_multiply(1.5 * h));
            }
            let col = if last { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, h) };
            cu.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, col);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(path).clicked() && !last {
                ev.push(PaneEv::Goto(path.clone()));
            }
        }
        // Click the empty space (or the pencil) to type a path.
        let rest = cu.available_rect_before_wrap();
        let resp = cu.interact(rest, cu.scope_id().with(("crumb_rest", side)), Sense::click());
        let pr = Rect::from_center_size(pos2(crumbs_rect.right() - 16.0, crumbs_rect.center().y), vec2(12.0, 12.0));
        style::paint_icon(cu.painter(), pr, Icon::Edit, if resp.hovered() { style::TEXT_SECONDARY } else { style::TEXT_DISABLED });
        if resp.on_hover_cursor(egui::CursorIcon::Text).on_hover_text("Type a path").clicked() && connected {
            f.path_edit[side] = Some(if remote { f.remote_dir.clone() } else { f.local_dir.display().to_string() });
        }
    }

    // Column headers (SF-2).
    let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let xs = col_xs(hr);
    let (scol, sasc) = f.sort[side];
    for (i, l) in ["Name", "Size", "Modified", "Permissions"].iter().enumerate() {
        let x1 = if i < 3 { xs[i + 1] } else { hr.right() };
        let r = Rect::from_min_max(pos2(xs[i] - 4.0, hr.top()), pos2(x1 - 4.0, hr.bottom()));
        let resp = ui.interact(r, ui.scope_id().with(("sftp_th", side, i)), Sense::click());
        let active = scol as usize == i;
        let col = if active || resp.hovered() { style::TEXT_SECONDARY } else { style::TEXT_TERTIARY };
        let g = ui.painter().layout_no_wrap(l.to_uppercase(), style::sb(style::TS_MICRO), col);
        let gw = g.size().x;
        let gx = if i == 1 { x1 - 16.0 - gw } else { xs[i] };
        ui.painter().galley(pos2(gx, hr.center().y - g.size().y / 2.0), g, col);
        if active {
            let ix = if i == 1 { gx - 10.0 } else { gx + gw + 9.0 };
            style::paint_icon(ui.painter(), Rect::from_center_size(pos2(ix, hr.center().y), vec2(9.0, 9.0)), if sasc { Icon::ChevronDown } else { Icon::Up }, col);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ev.push(PaneEv::Sort(i as u8));
        }
    }
    ui.painter().hline(hr.x_range(), hr.bottom(), style::stroke_subtle());

    // Rows.
    let entries = f.entries(remote).to_vec();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| {
        let (ea, eb) = (&entries[a], &entries[b]);
        let o = match scol {
            1 => ea.size.cmp(&eb.size),
            2 => ea.modified.cmp(&eb.modified),
            3 => ea.perms.cmp(&eb.perms),
            _ => ea.name.to_lowercase().cmp(&eb.name.to_lowercase()),
        };
        let o = if sasc { o } else { o.reverse() };
        eb.is_dir.cmp(&ea.is_dir).then(o)
    });
    let sel = f.selected(remote);
    let busy = remote && f.busy && f.remote.is_empty();
    egui::ScrollArea::vertical().id_salt(("sftp_rows", side)).auto_shrink([false; 2]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(name) = f.new_folder[side].as_mut() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_CONTROL), Sense::hover());
            style::paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(14.0, 14.0)), Icon::Folder, style::ACCENT_FG);
            let fr = Rect::from_min_max(pos2(r.left() + 30.0, r.top() + 1.0), pos2(r.right() - 8.0, r.bottom() - 1.0));
            let mut cu = ui.new_child(UiBuilder::new().max_rect(fr));
            let t = cu.add(style::field(name, "Folder name, then Enter").desired_width(fr.width()));
            if !t.has_focus() && !t.lost_focus() {
                t.request_focus();
            }
            if t.lost_focus() {
                if cu.input(|i| i.key_pressed(egui::Key::Enter)) {
                    ev.push(PaneEv::NewFolder(name.clone()));
                } else {
                    ev.push(PaneEv::CancelEdit);
                }
            }
        }
        if busy {
            ui.add_space(style::SP_24);
            ui.vertical_centered(|ui| {
                ui.spinner();
                ui.label(RichText::new(&f.status).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
            });
        } else if entries.is_empty() && f.new_folder[side].is_none() {
            ui.add_space(style::SP_24);
            ui.vertical_centered(|ui| {
                style::icon(ui, Icon::Folder, 20.0, style::TEXT_DISABLED);
                ui.label(RichText::new(if remote && f.sftp.is_none() { "Not connected" } else { "This folder is empty" }).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
            });
        }
        for &i in &order {
            let e = &entries[i];
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_CONTROL), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let selected = sel == Some(i);
            let hot = resp.hovered();
            let p = ui.painter();
            if selected {
                p.rect_filled(r, CornerRadius::same(style::R_SM), style::accent_soft_bg());
            } else if hot {
                p.rect_filled(r, CornerRadius::same(style::R_SM), style::BG_HOVER);
            }
            let xs = col_xs(r);
            let cy = r.center().y;
            let icon = file_icon(&e.name, e.is_dir);
            style::paint_icon(p, Rect::from_center_size(pos2(xs[0] + 8.0, cy), vec2(14.0, 14.0)), icon, if e.is_dir { style::ACCENT_FG } else { style::TEXT_SECONDARY });
            let renaming = matches!(&f.rename, Some((rr, ri, _)) if *rr == remote && *ri == i);
            let name_w = xs[1] - xs[0] - 30.0;
            if !renaming {
                let font = style::ui_font(style::TS_BODY);
                p.text(pos2(xs[0] + 24.0, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &e.name, font.clone(), name_w), font, if e.name.starts_with('.') { style::TEXT_SECONDARY } else { style::TEXT_PRIMARY });
            }
            let mf = style::mono(style::TS_SMALL);
            if !e.is_dir {
                p.text(pos2(xs[2] - 16.0, cy), egui::Align2::RIGHT_CENTER, human_size(e.size), mf.clone(), style::TEXT_TERTIARY);
            }
            if let Some(m) = e.modified {
                p.text(pos2(xs[2], cy), egui::Align2::LEFT_CENTER, when(m), style::ui_font(style::TS_SMALL), style::TEXT_TERTIARY);
            }
            p.text(pos2(xs[3], cy), egui::Align2::LEFT_CENTER, e.perms.map(|m| perm_string(m, e.is_dir)).unwrap_or_else(|| "—".into()), mf, style::TEXT_TERTIARY);
            if renaming {
                if let Some((_, _, text)) = f.rename.as_mut() {
                    let fr = Rect::from_min_max(pos2(xs[0] + 20.0, r.top() + 1.0), pos2(xs[1] - 8.0, r.bottom() - 1.0));
                    let mut cu = ui.new_child(UiBuilder::new().max_rect(fr));
                    let t = cu.add(style::field(text, "").desired_width(fr.width()).margin(vec2(6.0, 4.0)));
                    if !t.has_focus() && !t.lost_focus() {
                        t.request_focus();
                    }
                    if t.lost_focus() {
                        if cu.input(|k| k.key_pressed(egui::Key::Enter)) {
                            ev.push(PaneEv::Rename(i, text.clone()));
                        } else {
                            ev.push(PaneEv::CancelEdit);
                        }
                    }
                }
            }
            if resp.double_clicked() {
                ev.push(PaneEv::Open(i));
            } else if resp.clicked() || resp.secondary_clicked() {
                ev.push(PaneEv::Select(i));
            }
            let can_transfer = !e.is_dir && f.sftp.is_some();
            style::context_menu(&resp, |ui| {
                if e.is_dir {
                    if style::menu_item(ui, Some(Icon::Folder), "Open", "Enter", false).clicked() {
                        ev.push(PaneEv::Open(i));
                        ui.close();
                    }
                } else if style::menu_item_ex(ui, Some(if remote { Icon::Download } else { Icon::Upload }), if remote { "Download" } else { "Upload to server" }, "Enter", false, can_transfer).clicked() {
                    ev.push(PaneEv::Transfer(i));
                    ui.close();
                }
                style::menu_separator(ui);
                if style::menu_item_ex(ui, Some(Icon::Edit), "Rename", "F2", false, connected).clicked() {
                    ev.push(PaneEv::StartRename(i));
                    ui.close();
                }
                if style::menu_item(ui, Some(Icon::Copy), "Copy path", "", false).clicked() {
                    ev.push(PaneEv::CopyPath(i));
                    ui.close();
                }
                if !remote && style::menu_item(ui, Some(Icon::Folder), if cfg!(windows) { "Show in Explorer" } else { "Show in file manager" }, "", false).clicked() {
                    ev.push(PaneEv::Reveal(i));
                    ui.close();
                }
                style::menu_separator(ui);
                if style::menu_item_ex(ui, Some(Icon::Trash), "Delete…", "Del", true, connected).clicked() {
                    ev.push(PaneEv::AskDelete(i));
                    ui.close();
                }
            });
        }
    });
    ev
}

impl App {
    /// The SFTP tab: two panes, a transfer strip between them and a transfers drawer.
    pub fn sftp_ui(&mut self, ui: &mut egui::Ui, id: u64) {
        let ctx = ui.ctx().clone();
        let Some(f) = self.sftps.iter_mut().find(|f| f.session_id == id) else { return };
        let mut back = false;
        let mut copied = None;
        egui::Panel::top("sftp_bar")
            .exact_size(48.0)
            .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin::symmetric(style::PAGE_GUTTER as i8, 8)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    style::icon(ui, Icon::Folder, 16.0, style::TEXT_SECONDARY);
                    ui.label(RichText::new("SFTP").size(style::TS_TITLE).semibold().color(style::TEXT_PRIMARY));
                    ui.label(RichText::new(&f.title).font(style::mono(style::TS_SMALL)).color(style::TEXT_TERTIARY));
                    ui.add_space(style::SP_12);
                    if f.busy {
                        ui.spinner();
                    } else {
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        style::status_dot(ui.painter(), r.center(), if f.sftp.is_some() { style::SUCCESS } else { style::TEXT_DISABLED });
                    }
                    let bad = f.status.starts_with("Could not") || f.status.starts_with("SFTP is not");
                    ui.label(RichText::new(&f.status).size(style::TS_SMALL).color(if bad { style::DANGER_FG } else { style::TEXT_SECONDARY }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if btn(Kind::Ghost, "Back to terminal").icon(Icon::Terminal).small().ui(ui).clicked() {
                            back = true;
                        }
                    });
                });
            });
        if !f.transfers.is_empty() {
            transfers_drawer(ui, f);
        }
        let mut evs: Vec<(bool, PaneEv)> = vec![];
        let mut mid: Option<bool> = None;
        egui::CentralPanel::no_frame().frame(style::frame(style::bg_base(), style::SP_12 as i8)).show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let mid_w = 56.0;
            let pw = ((full.width() - mid_w) / 2.0).floor();
            let left = Rect::from_min_size(full.min, vec2(pw, full.height()));
            let right = Rect::from_min_max(pos2(full.right() - pw, full.top()), full.max);
            let middle = Rect::from_min_max(pos2(left.right(), full.top()), pos2(right.left(), full.bottom()));
            evs.extend(pane(ui, left, f, false).into_iter().map(|e| (false, e)));
            evs.extend(pane(ui, right, f, true).into_iter().map(|e| (true, e)));
            // Transfer strip between the panes.
            let mut m = ui.new_child(UiBuilder::new().max_rect(middle).layout(egui::Layout::top_down(egui::Align::Center)));
            m.add_space((middle.height() / 2.0 - 40.0).max(0.0));
            m.spacing_mut().item_spacing.y = style::SP_8;
            let up_ok = f.sftp.is_some() && f.sel_local.and_then(|i| f.local.get(i)).is_some_and(|e| !e.is_dir);
            let down_ok = f.sftp.is_some() && f.sel_remote.and_then(|i| f.remote.get(i)).is_some_and(|e| !e.is_dir);
            if btn(Kind::Secondary, "").icon(Icon::ChevronRight).enabled(up_ok).tip("Upload the selected file to the server").ui(&mut m).clicked() {
                mid = Some(false);
            }
            if btn(Kind::Secondary, "").icon(Icon::ChevronLeft).enabled(down_ok).tip("Download the selected file to this computer").ui(&mut m).clicked() {
                mid = Some(true);
            }
            ui.allocate_rect(full, Sense::hover());
        });
        // Keyboard: Enter opens, F2 renames, Delete asks — on the pane clicked last.
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && f.rename.is_none() && f.confirm_delete.is_none() {
            let r = f.active_remote;
            if let Some(i) = f.selected(r) {
                ctx.input(|inp| {
                    if inp.key_pressed(egui::Key::Enter) {
                        evs.push((r, PaneEv::Open(i)));
                    } else if inp.key_pressed(egui::Key::F2) {
                        evs.push((r, PaneEv::StartRename(i)));
                    } else if inp.key_pressed(egui::Key::Delete) {
                        evs.push((r, PaneEv::AskDelete(i)));
                    }
                });
            }
        }
        if let Some(remote) = mid {
            match (remote, f.sel_remote, f.sel_local) {
                (true, Some(i), _) => f.download_at(i, &ctx),
                (false, _, Some(i)) => f.upload_at(i, &ctx),
                _ => {}
            }
        }
        for (remote, e) in evs {
            let side = remote as usize;
            match e {
                PaneEv::Select(i) => f.set_selected(remote, Some(i)),
                PaneEv::Open(i) => {
                    f.set_selected(remote, Some(i));
                    let Some(en) = f.entries(remote).get(i).cloned() else { continue };
                    if en.is_dir {
                        if remote {
                            f.go_remote(&en.name, &ctx);
                        } else {
                            f.local_dir = f.local_dir.join(&en.name);
                            f.refresh_local();
                        }
                    } else if remote {
                        f.download_at(i, &ctx);
                    } else {
                        f.upload_at(i, &ctx);
                    }
                }
                PaneEv::Transfer(i) => {
                    if remote {
                        f.download_at(i, &ctx);
                    } else {
                        f.upload_at(i, &ctx);
                    }
                }
                PaneEv::Up => {
                    if remote {
                        f.go_remote("..", &ctx);
                    } else if let Some(p) = f.local_dir.parent() {
                        f.local_dir = p.to_path_buf();
                        f.refresh_local();
                    }
                }
                PaneEv::Refresh => {
                    if remote {
                        let d = f.remote_dir.clone();
                        f.list_remote(d, &ctx);
                    } else {
                        f.refresh_local();
                    }
                }
                PaneEv::Goto(path) => {
                    f.path_edit[side] = None;
                    if remote {
                        f.list_remote(path, &ctx);
                    } else {
                        let p = PathBuf::from(&path);
                        if p.is_dir() {
                            f.local_dir = p;
                            f.refresh_local();
                        } else {
                            f.status = format!("Could not open {path}: no such folder");
                        }
                    }
                }
                PaneEv::Sort(c) => {
                    let (col, asc) = f.sort[side];
                    f.sort[side] = if col == c { (c, !asc) } else { (c, true) };
                }
                PaneEv::StartNewFolder => f.new_folder[side] = Some(String::new()),
                PaneEv::NewFolder(name) => {
                    f.new_folder[side] = None;
                    f.mkdir(remote, name, &ctx);
                }
                PaneEv::StartRename(i) => {
                    if let Some(en) = f.entries(remote).get(i) {
                        f.rename = Some((remote, i, en.name.clone()));
                    }
                }
                PaneEv::Rename(i, name) => {
                    f.rename = None;
                    f.rename_at(remote, i, name, &ctx);
                }
                PaneEv::CancelEdit => {
                    f.path_edit[side] = None;
                    f.new_folder[side] = None;
                    f.rename = None;
                }
                PaneEv::CopyPath(i) => {
                    if let Some(en) = f.entries(remote).get(i) {
                        copied = Some(f.full_path(remote, &en.name));
                    }
                }
                PaneEv::AskDelete(i) => f.confirm_delete = Some((remote, i)),
                PaneEv::Reveal(i) => {
                    if let Some(en) = f.local.get(i) {
                        let p = f.local_dir.join(&en.name);
                        #[cfg(windows)]
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                        #[cfg(not(windows))]
                        let _ = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(f.local_dir.as_os_str()).spawn();
                        let _ = p;
                    }
                }
            }
        }
        // Delete confirmation (CX-5).
        if let Some((remote, i)) = f.confirm_delete {
            let name = f.entries(remote).get(i).map(|e| (e.name.clone(), e.is_dir));
            match name {
                None => f.confirm_delete = None,
                Some((name, is_dir)) => {
                    let mut answer = None;
                    let m = egui::Modal::new(egui::Id::unique("sftp_confirm_delete")).frame(style::dialog_frame()).backdrop_color(style::BG_BACKDROP).show(&ctx, |ui| {
                        ui.set_width(380.0);
                        ui.label(RichText::new(format!("Delete {name}?")).size(style::TS_TITLE).semibold().color(style::TEXT_PRIMARY));
                        ui.add_space(style::SP_8);
                        let where_ = if remote { format!("on {}", f.title) } else { "on this computer".to_string() };
                        let what = if is_dir { "The folder must be empty." } else { "This can't be undone." };
                        ui.add(egui::Label::new(RichText::new(format!("It will be removed {where_}. {what}")).color(style::TEXT_SECONDARY)).wrap());
                        ui.add_space(style::SP_20);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(Kind::Danger, "Delete").ui(ui).clicked() {
                                answer = Some(true);
                            }
                            if btn(Kind::Secondary, "Cancel").ui(ui).clicked() {
                                answer = Some(false);
                            }
                        });
                    });
                    if m.should_close() && answer.is_none() {
                        answer = Some(false);
                    }
                    if let Some(yes) = answer {
                        f.confirm_delete = None;
                        if yes {
                            f.delete_at(remote, i, &ctx);
                        }
                    }
                }
            }
        }
        if f.transfers.iter().any(|t| t.state == TransferState::Running) {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if let Some(p) = copied {
            ctx.copy_text(p);
            self.toast(&ctx, "Copied the path");
        }
        if back {
            self.active = Active::Session(id);
        }
    }

    /// The SFTP home: pick an open SSH session, or connect to a saved host, to browse its files.
    pub fn sftp_home_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut open = None;
        let mut connect = None;
        let g = style::PAGE_GUTTER as i8;
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin { left: g, right: g, top: style::SP_20 as i8, bottom: 0 })).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                style::centered(ui, style::PAGE_MAX_W, |ui| {
                    ui.set_width(ui.max_rect().width());
                    style::heading(ui, "SFTP", "Browse, upload and download files on your servers.");
                    let live: Vec<(u64, String, String)> = self
                        .sessions
                        .iter()
                        .filter(|s| !s.is_local && s.status == Status::Connected)
                        .map(|s| (s.id, s.title.clone(), s.address.clone()))
                        .collect();
                    style::section_header(ui, &format!("Connected · {}", live.len()), |_| {});
                    ui.add_space(style::SP_4);
                    if live.is_empty() {
                        style::callout_frame(style::Tone::Neutral).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                style::icon(ui, Icon::Info, 14.0, style::TEXT_SECONDARY);
                                ui.label(RichText::new("No SSH sessions are open. Pick a host below to connect and browse its files.").color(style::TEXT_SECONDARY));
                            });
                        });
                    }
                    App::grid(ui, &live, |ui, w, (id, t, addr)| {
                        if crate::pages::item_card(ui, w, 64.0, crate::pages::Tile::Icon(Icon::Folder), t, "connected", addr, false, Some(style::SUCCESS), 0.0).on_hover_text("Browse files").clicked() {
                            open = Some(*id);
                        }
                    });
                    ui.add_space(style::SP_12);
                    style::section_header(ui, &format!("Hosts · {}", self.vault.hosts.len()), |_| {});
                    ui.add_space(style::SP_4);
                    let hosts = self.vault.hosts.clone();
                    App::grid(ui, &hosts, |ui, w, h| {
                        if crate::pages::item_card(ui, w, 64.0, crate::host_icons::texture(ui.ctx(), h.icon.as_deref()).map(crate::pages::Tile::Image).unwrap_or(crate::pages::Tile::Icon(Icon::Server)), &h.title(), &h.os_hint, &h.target(), false, None, 0.0).on_hover_text("Connect and browse").clicked() {
                            connect = Some(h.clone());
                        }
                    });
                    ui.add_space(style::SP_24);
                });
            });
        });
        if let Some(id) = open {
            self.open_sftp(id, &ctx);
        }
        if let Some(h) = connect {
            let before = self.sessions.len();
            self.connect_host(h, &ctx);
            if self.sessions.len() > before {
                let s = self.sessions.last().unwrap();
                if !self.pending_sftp.contains(&s.id) {
                    self.pending_sftp.push(s.id);
                }
            }
        }
    }

    /// `--demo sftp`: an SFTP tab with sample listings and transfers.
    pub fn open_demo_sftp(&mut self) {
        let title = self.vault.hosts.first().map(|h| h.title()).unwrap_or_else(|| "web-01".into());
        let id = 9_000;
        self.sftps.push(SftpView::demo(id, title));
        self.active = Active::Sftp(id);
    }
}

/// The transfers drawer at the bottom of the SFTP tab (SF-5).
fn transfers_drawer(ui: &mut egui::Ui, f: &mut SftpView) {
    let mut clear = false;
    let mut cancel: Option<u64> = None;
    egui::Panel::bottom("sftp_transfers")
        .frame(egui::Frame::new().fill(style::bg_surface()).inner_margin(egui::Margin { left: style::PAGE_GUTTER as i8, right: style::PAGE_GUTTER as i8, top: 8, bottom: 10 }))
        .show(ui, |ui| {
            let running = f.transfers.iter().filter(|t| t.state == TransferState::Running).count();
            ui.horizontal(|ui| {
                ui.set_height(style::H_CONTROL);
                ui.label(RichText::new("TRANSFERS").size(style::TS_MICRO).medium().extra_letter_spacing(0.6).color(style::TEXT_TERTIARY));
                if running > 0 {
                    ui.label(RichText::new(format!("{running} running")).size(style::TS_MICRO).color(style::TEXT_SECONDARY));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if f.transfers.len() > running && btn(Kind::Ghost, "Clear finished").small().ui(ui).clicked() {
                        clear = true;
                    }
                });
            });
            egui::ScrollArea::vertical().max_height(4.0 * 34.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for t in f.transfers.iter().rev() {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                    let p = ui.painter();
                    let cy = r.center().y;
                    let done = t.done.load(Ordering::Relaxed).min(t.total.max(1));
                    let frac = if t.total == 0 { 1.0 } else { done as f32 / t.total as f32 };
                    let (col, icon_col) = match &t.state {
                        TransferState::Running => (style::ACCENT_FILL, style::TEXT_SECONDARY),
                        TransferState::Done => (style::SUCCESS_FILL, style::SUCCESS),
                        TransferState::Failed(_) => (style::DANGER_FILL, style::DANGER_FG),
                    };
                    style::paint_icon(p, Rect::from_center_size(pos2(r.left() + 8.0, cy), vec2(14.0, 14.0)), if t.upload { Icon::Upload } else { Icon::Download }, icon_col);
                    let name_w = (r.width() * 0.28).max(140.0);
                    let nf = style::ui_font(style::TS_BODY);
                    p.text(pos2(r.left() + 26.0, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &t.name, nf.clone(), name_w - 34.0), nf, style::TEXT_PRIMARY);
                    let bar_x = r.left() + name_w;
                    let bar_w = (r.width() * 0.38).max(120.0);
                    let track = Rect::from_min_size(pos2(bar_x, cy - 2.0), vec2(bar_w, 4.0));
                    p.rect_filled(track, CornerRadius::same(2), style::border_default());
                    p.rect_filled(Rect::from_min_size(track.min, vec2(bar_w * frac, 4.0)), CornerRadius::same(2), col);
                    let secs = if t.state == TransferState::Running { t.started.elapsed().as_secs_f32() } else { t.secs };
                    let info = match &t.state {
                        TransferState::Running => {
                            let speed = if secs > 0.2 { format!(" · {}/s", human_size((done as f32 / secs) as u64)) } else { String::new() };
                            format!("{} of {}{speed}", human_size(done), human_size(t.total))
                        }
                        TransferState::Done => format!("Done · {}", human_size(t.total)),
                        TransferState::Failed(e) => e.clone(),
                    };
                    let info_x = bar_x + bar_w + 16.0;
                    let info_w = r.right() - info_x - 40.0;
                    let ifont = style::ui_font(style::TS_SMALL);
                    let icol = if matches!(t.state, TransferState::Failed(_)) { style::DANGER_FG } else { style::TEXT_TERTIARY };
                    p.text(pos2(info_x, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &info, ifont.clone(), info_w.max(40.0)), ifont, icol);
                    if t.state == TransferState::Running {
                        let br = Rect::from_center_size(pos2(r.right() - 14.0, cy), vec2(28.0, 28.0));
                        let mut cu = ui.new_child(UiBuilder::new().max_rect(br));
                        if style::icon_btn(&mut cu, Icon::Close, "Cancel").clicked() {
                            cancel = Some(t.id);
                        }
                    }
                }
            });
        });
    if clear {
        f.transfers.retain(|t| t.state == TransferState::Running);
    }
    if let Some(id) = cancel {
        if let Some(t) = f.transfers.iter().find(|t| t.id == id) {
            t.cancel.store(true, Ordering::Relaxed);
        }
    }
}
