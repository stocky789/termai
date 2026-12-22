//! SFTP: a two-pane file manager (this computer on the left, the server on the
//! right). Breadcrumbs, back/forward, filtering, multi-select, copy/cut/paste,
//! drag and drop (between panes, into folders and from the desktop), folder
//! transfers, duplicate, move/copy to a path, permissions, a jobs drawer, and
//! editor tabs for text files (editor.rs). The work itself is in sftp_ops.rs.

use std::collections::HashSet;
use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui::{self, pos2, vec2, CornerRadius, Key, Rect, RichText, Sense, Stroke, UiBuilder};
use russh_sftp::client::SftpSession;
use tokio::sync::oneshot;

use crate::app::{Active, App, Status};
use crate::editor::{Editor, EditorAct, MAX_EDIT_BYTES};
use crate::session::{runtime, SshHandle};
use crate::sftp_ops::{self as ops, human_size, Entry, Fs, Policy, Progress, Spec};
use crate::style::{self, btn, Icon, Kind, RichExt};

const LOCAL: usize = 0;
const REMOTE: usize = 1;
const ROW_H: f32 = style::H_CONTROL;
const FOOT_H: f32 = 22.0;
const HISTORY_MAX: usize = 50;

/// How a listing moves through a pane's history.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Push,
    Back,
    Fwd,
    Stay,
}

/// Metadata snapshot of a file when opened, reloaded, or saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FileStamp {
    pub modified: Option<u64>,
    pub size: u64,
}

impl FileStamp {
    fn from_entry(e: &Entry) -> Self {
        Self { modified: e.modified, size: e.size }
    }
}

pub enum SftpEvent {
    Ready(u64, Arc<SftpSession>, String),
    Failed(u64, String),
    Listing { side: usize, gen: u64, nav: Nav, select: Option<String>, result: Result<(String, Vec<Entry>), String> },
    /// A single change finished (new folder, rename, permissions…): the message,
    /// the panes to list again and a name to select there.
    Done(Result<String, String>, [bool; 2], Option<(usize, String)>),
    JobAsk(u64, Vec<String>, oneshot::Sender<Policy>),
    JobDone(u64, Result<ops::Summary, String>),
    Opened { side: usize, path: String, stamp: Option<FileStamp>, result: Result<Vec<u8>, String> },
    Reloaded(u64, Option<FileStamp>, Result<Vec<u8>, String>),
    Saved(u64, Result<Option<FileStamp>, String>),
    SaveConflict { id: u64, current: FileStamp },
    Measured(u64, Result<(u64, u64, u64), String>),
}

/// One side's folder view.
struct Pane {
    dir: String,
    entries: Vec<Entry>,
    loading: bool,
    /// Bumped per listing request; older answers are dropped.
    gen: u64,
    sel: HashSet<String>,
    anchor: Option<String>,
    /// The keyboard row.
    cursor: Option<String>,
    filter: String,
    focus_filter: bool,
    back: Vec<String>,
    fwd: Vec<String>,
    /// (column, ascending): 0 name, 1 size, 2 modified, 3 permissions.
    sort: (u8, bool),
    path_edit: Option<String>,
    /// (folder?, name) being typed for a new item.
    new_item: Option<(bool, String)>,
    /// (old name, new name) being typed.
    rename: Option<(String, String)>,
    /// Scroll the cursor into view next frame.
    reveal: bool,
    /// The rows' scroll offset and visible height last frame.
    view: (f32, f32),
}

impl Pane {
    fn new(dir: String) -> Self {
        Self {
            dir,
            entries: vec![],
            loading: false,
            gen: 0,
            sel: HashSet::new(),
            anchor: None,
            cursor: None,
            filter: String::new(),
            focus_filter: false,
            back: vec![],
            fwd: vec![],
            sort: (0, true),
            path_edit: None,
            new_item: None,
            rename: None,
            reveal: false,
            view: (0.0, 0.0),
        }
    }

    fn sort_entries(&mut self) {
        let (col, asc) = self.sort;
        self.entries.sort_by(|a, b| {
            let o = match col {
                1 => a.size.cmp(&b.size),
                2 => a.modified.cmp(&b.modified),
                3 => a.perms.cmp(&b.perms),
                _ => std::cmp::Ordering::Equal,
            };
            let o = o.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            let o = if asc { o } else { o.reverse() };
            b.is_dir.cmp(&a.is_dir).then(o)
        });
    }

    /// Indices of the entries shown (hidden files and the filter applied).
    fn visible(&self, show_hidden: bool) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        (0..self.entries.len()).filter(|&i| (show_hidden || !self.entries[i].hidden) && (f.is_empty() || self.entries[i].name.to_lowercase().contains(&f))).collect()
    }

    /// The selected names, in display order.
    fn selected(&self) -> Vec<String> {
        self.entries.iter().filter(|e| self.sel.contains(&e.name)).map(|e| e.name.clone()).collect()
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    fn select_only(&mut self, name: &str) {
        self.sel.clear();
        self.sel.insert(name.to_string());
        self.anchor = Some(name.to_string());
        self.cursor = Some(name.to_string());
    }
}

/// Items copied or cut with Ctrl+C / Ctrl+X, waiting for a paste.
struct Clip {
    side: usize,
    dir: String,
    names: Vec<String>,
    cut: bool,
}

/// What is being dragged out of a pane.
struct Drag {
    side: usize,
    names: Vec<String>,
}

#[derive(Clone, PartialEq)]
enum JobState {
    Running,
    /// Waiting for the person: these names already exist.
    Asking(Vec<String>),
    Done(String),
    Failed(String),
    Cancelled,
}

/// A copy, move or delete in the jobs drawer.
struct Job {
    id: u64,
    spec: Spec,
    verb: &'static str,
    done_verb: &'static str,
    icon: Icon,
    /// The item's name, or "3 items".
    title: String,
    prog: Arc<Progress>,
    state: JobState,
    started: Instant,
    secs: f32,
    answer: Option<oneshot::Sender<Policy>>,
    /// Paste of a cut: clear the clipboard when it worked.
    clears_clip: bool,
}

/// The Properties dialog.
struct Props {
    side: usize,
    dir: String,
    names: Vec<String>,
    mode: u32,
    orig: Option<u32>,
    octal: String,
    measuring: Option<u64>,
    size: Option<Result<(u64, u64, u64), String>>,
}

/// "Move to…" / "Copy to…": a folder typed on the same side.
struct PathPrompt {
    side: usize,
    names: Vec<String>,
    kind: ops::Kind,
    path: String,
}

/// Non-blocking notice shown when a file changed externally before Save.
struct ExternalConflict {
    current: FileStamp,
}

/// An open editor tab.
struct Tab {
    id: u64,
    side: usize,
    ed: Editor,
    close_after_save: bool,
    stamp: Option<FileStamp>,
    conflict: Option<ExternalConflict>,
}

pub struct SftpView {
    pub session_id: u64,
    pub title: String,
    sftp: Option<Arc<SftpSession>>,
    /// New SSH session slot waiting to become ready after `rebind_session`.
    pending_ssh: Option<Arc<Mutex<Option<SshHandle>>>>,
    /// Incremented on every connection/rebind so stale Ready/Failed events are ignored.
    conn_gen: u64,
    /// Home folders (local, remote) for "~".
    home: [String; 2],
    panes: [Pane; 2],
    status: String,
    status_bad: bool,
    connecting: bool,
    /// Single changes in flight.
    busy: usize,
    jobs: Vec<Job>,
    next_id: u64,
    clip: Option<Clip>,
    /// The pane the keyboard acts on.
    active: usize,
    show_hidden: bool,
    confirm_delete: Option<(usize, Vec<String>)>,
    props: Option<Props>,
    prompt: Option<PathPrompt>,
    tabs: Vec<Tab>,
    /// In-flight `(side, path)` opens so double-clicking on a slow link never opens duplicates.
    opening: HashSet<(usize, String)>,
    /// The editor tab shown; None = the files.
    tab: Option<u64>,
    confirm_close: Option<u64>,
    /// Type-to-jump buffer and when it was last typed.
    typeahead: (String, f64),
    /// A folder to `cd` the session's shell to (App does it).
    cd: Option<String>,
    tx: std::sync::mpsc::Sender<SftpEvent>,
    rx: std::sync::mpsc::Receiver<SftpEvent>,
}

/// What the person did this frame (applied after drawing).
enum Act {
    Click { side: usize, name: String, ctrl: bool, shift: bool },
    ClearSel(usize),
    Open(usize, String),
    Edit(usize, String),
    Up(usize),
    Back(usize),
    Fwd(usize),
    Home(usize),
    Refresh(usize),
    Goto(usize, String),
    Sort(usize, u8),
    StartNew(usize, bool),
    CreateNew(usize, bool, String),
    StartRename(usize, String),
    Rename(usize, String, String),
    CancelEdit(usize),
    CopyPaths(usize, Vec<String>),
    AskDelete(usize, Vec<String>),
    /// Copy or move to the other pane's folder.
    Send(usize, Vec<String>, ops::Kind),
    Clip(usize, Vec<String>, bool),
    /// Paste into the pane's folder, or into a folder in it.
    Paste(usize, Option<String>),
    Duplicate(usize, Vec<String>),
    Prompt(usize, Vec<String>, ops::Kind),
    Props(usize, Vec<String>),
    Reveal(usize, String),
    OpenSystem(usize, String),
    Terminal(String),
    SelectAll(usize),
    /// `into`: a folder in the pane (a name), or anywhere on that side (a path, `abs`).
    Drop { from: usize, names: Vec<String>, to: usize, into: Option<String>, abs: bool, copy: bool },
    DropFiles(usize, Vec<PathBuf>),
    UploadPick(bool),
    DownloadTo(Vec<String>),
    ToggleHidden,
    Focus(usize),
    EditPath(usize),
    FocusFilter(usize),
    TypeAhead(String),
    Move(usize, i64, bool),
    MoveTo(usize, bool, bool),
}

impl SftpView {
    fn blank(session_id: u64, title: String) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let local_home = directories::UserDirs::new().map(|d| d.home_dir().to_string_lossy().into_owned()).unwrap_or_else(|| ".".into());
        Self {
            session_id,
            title,
            sftp: None,
            pending_ssh: None,
            conn_gen: 1,
            home: [local_home.clone(), String::new()],
            panes: [Pane::new(local_home), Pane::new(String::new())],
            status: "Opening SFTP…".into(),
            status_bad: false,
            connecting: true,
            busy: 0,
            jobs: vec![],
            next_id: 1,
            clip: None,
            active: REMOTE,
            show_hidden: true,
            confirm_delete: None,
            props: None,
            prompt: None,
            tabs: vec![],
            opening: HashSet::new(),
            tab: None,
            confirm_close: None,
            typeahead: (String::new(), 0.0),
            cd: None,
            tx,
            rx,
        }
    }

    fn spawn_sftp_connect(&mut self, ssh: SshHandle, ctx: egui::Context) {
        let gen = self.conn_gen;
        let tx = self.tx.clone();
        self.connecting = true;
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
                Ok((s, home)) => tx.send(SftpEvent::Ready(gen, s, home)),
                Err(e) => tx.send(SftpEvent::Failed(gen, format!("SFTP is not available: {e}"))),
            };
            ctx.request_repaint();
        });
    }

    pub fn open(session_id: u64, title: String, ssh: SshHandle, ctx: egui::Context) -> Self {
        let mut v = Self::blank(session_id, title);
        let home = v.home[LOCAL].clone();
        v.list(LOCAL, home, Nav::Stay, None, &ctx);
        v.spawn_sftp_connect(ssh, ctx);
        v
    }

    /// Rebinds this SFTP browser to a reconnected SSH session while preserving
    /// open editor tabs, unsaved edits, and pane directories.
    pub fn rebind_session(&mut self, new_session_id: u64, new_ssh: Arc<Mutex<Option<SshHandle>>>) {
        self.session_id = new_session_id;
        self.conn_gen += 1;
        self.sftp = None;
        self.pending_ssh = Some(new_ssh);
        self.connecting = true;
        self.opening.retain(|(side, _)| *side != REMOTE);
        self.cancel_all_jobs();
        self.say("Reconnecting SFTP…");
    }

    /// True when any open editor tab has unsaved changes.
    pub fn has_dirty_tabs(&self) -> bool {
        self.tabs.iter().any(|t| t.ed.dirty())
    }

    /// Requests cancellation on all active transfer/delete jobs immediately.
    pub fn cancel_all_jobs(&self) {
        for j in &self.jobs {
            if matches!(j.state, JobState::Running | JobState::Asking(_)) {
                j.prog.cancel();
            }
        }
    }

    /// Sample listings, a selection, a job and a changed editor tab for `--demo sftp`
    /// (`editor`: show the editor, `review`: with its diff; no server behind any).
    pub fn demo(session_id: u64, title: String, editor: bool, review: bool) -> Self {
        let mut v = Self::blank(session_id, title);
        let now = crate::vault::now_secs();
        let e = |name: &str, is_dir: bool, size: u64, ago: u64, perms: u32| Entry { name: name.into(), is_dir, link: false, hidden: name.starts_with('.'), size, modified: Some(now - ago), perms: Some(perms), owner: Some("deploy".into()) };
        let l = &mut v.panes[LOCAL];
        l.dir = if cfg!(windows) { r"C:\Users\you\Projects\shop-api".into() } else { "/home/you/Projects/shop-api".into() };
        l.entries = vec![
            e("deploy", true, 0, 3600 * 30, 0o40755),
            e("src", true, 0, 600, 0o40755),
            e(".env.production", false, 812, 86400 * 3, 0o100600),
            e("Cargo.toml", false, 1_240, 86400 * 2, 0o100644),
            e("README.md", false, 6_912, 86400 * 9, 0o100644),
            e("release-0.29.4.tar.gz", false, 48_213_004, 1800, 0o100644),
            e("run.sh", false, 433, 86400 * 40, 0o100755),
        ];
        l.sort_entries();
        let r = &mut v.panes[REMOTE];
        r.dir = "/home/deploy/apps/shop-api".into();
        r.back = vec!["/home/deploy".into()];
        let mut current = e("current", true, 0, 7200, 0o40755);
        current.link = true;
        r.entries = vec![
            current,
            e("logs", true, 0, 120, 0o40755),
            e("releases", true, 0, 7200, 0o40755),
            e("shared", true, 0, 86400 * 60, 0o40750),
            e("config.toml", false, 2_048, 86400, 0o100640),
            e("deploy_key.pem", false, 1_679, 86400 * 200, 0o100600),
            e("error.log", false, 3_481_201, 45, 0o100644),
            e("restart.sh", false, 289, 86400 * 12, 0o100755),
        ];
        r.sort_entries();
        r.sel = ["config.toml".to_string(), "error.log".to_string()].into_iter().collect();
        r.cursor = Some("error.log".into());
        r.anchor = Some("config.toml".into());
        v.clip = Some(Clip { side: LOCAL, dir: v.panes[LOCAL].dir.clone(), names: vec!["run.sh".into()], cut: true });
        v.status = "Connected".into();
        v.connecting = false;
        let job = |id: u64, title: &str, (verb, done_verb), icon, total: u64, done: u64, files: (u64, u64), state: JobState| {
            let prog = Arc::new(Progress::default());
            prog.bytes.store(done, Ordering::Relaxed);
            prog.bytes_total.store(total, Ordering::Relaxed);
            prog.files.store(files.0, Ordering::Relaxed);
            prog.files_total.store(files.1, Ordering::Relaxed);
            *prog.current.lock().unwrap() = "release-0.29.4/lib/libshop.so".into();
            Job {
                id,
                spec: Spec { kind: ops::Kind::Copy, src: Fs::Local, paths: vec![], dst: Fs::Local, dst_dir: "/home/deploy/apps/shop-api/releases".into() },
                verb,
                done_verb,
                icon,
                title: title.into(),
                prog,
                state,
                started: Instant::now() - std::time::Duration::from_secs(12),
                secs: 3.2,
                answer: None,
                clears_clip: false,
            }
        };
        v.jobs = vec![
            job(1, "release-0.29.4", ("Uploading", "Uploaded"), Icon::Upload, 48_213_004, 29_850_112, (37, 64), JobState::Running),
            job(2, "error.log", ("Downloading", "Downloaded"), Icon::Download, 3_481_201, 3_481_201, (1, 1), JobState::Done("Downloaded error.log".into())),
        ];
        v.next_id = 10;
        if editor {
            let path = "/home/deploy/apps/shop-api/config.toml".to_string();
            let old = "# shop-api settings\n[server]\nhost = \"0.0.0.0\"\nport = 8080\nworkers = 4\n\n[database]\nurl = \"postgres://shop@db-01/shop\"\npool = 10\ntimeout_secs = 5\n\n[cache]\nenabled = false\n";
            let new = "# shop-api settings\n[server]\nhost = \"0.0.0.0\"\nport = 8443\nworkers = 8\ntls = true\n\n[database]\nurl = \"postgres://shop@db-01/shop\"\npool = 10\n\n[cache]\nenabled = true\nttl_secs = 300";
            if let Ok(mut ed) = Editor::new(path, true, old.as_bytes()) {
                ed.set_text(new);
                ed.set_review(review);
                v.tabs.push(Tab { id: 3, side: REMOTE, ed, close_after_save: false, stamp: None, conflict: None });
                v.tab = Some(3);
            }
        }
        v
    }

    fn fs(&self, side: usize) -> Option<Fs> {
        if side == LOCAL {
            Some(Fs::Local)
        } else {
            self.sftp.clone().map(Fs::Remote)
        }
    }

    fn side_name(&self, side: usize) -> &str {
        if side == LOCAL {
            "this computer"
        } else {
            &self.title
        }
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_bad = false;
    }

    fn fail(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_bad = true;
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Lists `dir` in a pane ("~" is the home folder).
    fn list(&mut self, side: usize, dir: String, nav: Nav, select: Option<String>, ctx: &egui::Context) {
        let Some(fs) = self.fs(side) else { return };
        let home = &self.home[side];
        let dir = match dir.strip_prefix('~') {
            Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(['/', '\\'])) => format!("{home}{rest}"),
            _ => dir,
        };
        let p = &mut self.panes[side];
        p.gen += 1;
        p.loading = true;
        let (gen, tx, ctx) = (p.gen, self.tx.clone(), ctx.clone());
        runtime().spawn(async move {
            let result = async {
                let canon = match &fs {
                    Fs::Remote(s) => s.canonicalize(dir.as_str()).await?,
                    Fs::Local => local_canon(&dir)?,
                };
                let list = fs.read_dir(&canon).await?;
                anyhow::Ok((canon, list))
            }
            .await
            .map_err(|e| format!("Could not open {dir}: {e}"));
            let _ = tx.send(SftpEvent::Listing { side, gen, nav, select, result });
            ctx.request_repaint();
        });
    }

    fn refresh(&mut self, side: usize, select: Option<String>, ctx: &egui::Context) {
        let d = self.panes[side].dir.clone();
        if !d.is_empty() {
            self.list(side, d, Nav::Stay, select, ctx);
        }
    }

    fn go_up(&mut self, side: usize, ctx: &egui::Context) {
        let Some(fs) = self.fs(side) else { return };
        let dir = self.panes[side].dir.clone();
        if let Some(parent) = fs.parent(&dir) {
            let child = fs.name_of(&dir).to_string();
            self.list(side, parent, Nav::Push, Some(child), ctx);
        }
    }

    /// Runs one change in the background; lists `refresh` panes again after.
    fn run(&mut self, ctx: &egui::Context, label: String, refresh: [bool; 2], select: Option<(usize, String)>, job: impl Future<Output = anyhow::Result<String>> + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.busy += 1;
        self.say(label);
        runtime().spawn(async move {
            let r = job.await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(SftpEvent::Done(r, refresh, select));
            ctx.request_repaint();
        });
    }

    /// Starts a copy, move or delete in the jobs drawer.
    fn start_job(&mut self, spec: Spec, clears_clip: bool, ctx: &egui::Context) {
        if spec.paths.is_empty() {
            return;
        }
        let id = self.new_id();
        let (verb, done_verb, icon) = job_labels(&spec);
        let title = if spec.paths.len() == 1 { spec.src.name_of(&spec.paths[0]).to_string() } else { format!("{} items", spec.paths.len()) };
        let prog = Arc::new(Progress::default());
        self.jobs.push(Job { id, spec: spec.clone(), verb, done_verb, icon, title, prog: prog.clone(), state: JobState::Running, started: Instant::now(), secs: 0.0, answer: None, clears_clip });
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        runtime().spawn(async move {
            let (tx2, ctx2) = (tx.clone(), ctx.clone());
            let ask = move |names: Vec<String>| {
                let (s, r) = oneshot::channel();
                let _ = tx2.send(SftpEvent::JobAsk(id, names, s));
                ctx2.request_repaint();
                r
            };
            let r = ops::run(spec, prog, ask).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(SftpEvent::JobDone(id, r));
            ctx.request_repaint();
        });
    }

    fn paths(&self, side: usize, names: &[String]) -> Vec<String> {
        let Some(fs) = self.fs(side) else { return vec![] };
        names.iter().map(|n| fs.join(&self.panes[side].dir, n)).collect()
    }

    /// Copies or moves `names` from `from` into `dst_dir` on side `to`.
    fn transfer(&mut self, kind: ops::Kind, from: usize, names: &[String], to: usize, dst_dir: String, clears_clip: bool, ctx: &egui::Context) {
        let (Some(src), Some(dst)) = (self.fs(from), self.fs(to)) else {
            self.fail("Not connected to the server");
            return;
        };
        let paths = self.paths(from, names);
        self.start_job(Spec { kind, src, paths, dst, dst_dir }, clears_clip, ctx);
    }

    /// Opens a folder, edits a text file, or sends anything else to the other pane.
    fn open_entry(&mut self, side: usize, name: &str, ctx: &egui::Context) {
        let Some(e) = self.panes[side].entry(name).cloned() else { return };
        if e.is_dir {
            let Some(fs) = self.fs(side) else { return };
            let path = fs.join(&self.panes[side].dir, name);
            self.list(side, path, Nav::Push, None, ctx);
        } else if looks_binary_name(name) {
            let to = 1 - side;
            let dir = self.panes[to].dir.clone();
            self.transfer(ops::Kind::Copy, side, &[name.to_string()], to, dir, false, ctx);
        } else {
            self.edit(side, name, ctx);
        }
    }

    /// Opens a file in an editor tab (or shows the tab it is already in).
    fn edit(&mut self, side: usize, name: &str, ctx: &egui::Context) {
        let Some(fs) = self.fs(side) else { return };
        let path = fs.join(&self.panes[side].dir, name);
        if let Some(t) = self.tabs.iter().find(|t| t.side == side && t.ed.path == path) {
            self.tab = Some(t.id);
            return;
        }
        if self.panes[side].entry(name).is_some_and(|e| e.is_dir) {
            return;
        }
        let open_key = (side, path.clone());
        if !self.opening.insert(open_key) {
            return;
        }
        self.say(format!("Opening {name}…"));
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        runtime().spawn(async move {
            let stamp = fs.stat(&path).await.ok().map(|e| FileStamp::from_entry(&e));
            let result = fs.read_all(&path, MAX_EDIT_BYTES).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(SftpEvent::Opened { side, path, stamp, result });
            ctx.request_repaint();
        });
    }

    fn create(&mut self, side: usize, dir: bool, name: String, ctx: &egui::Context) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if let Err(e) = valid_name(&name) {
            self.fail(e);
            return;
        }
        let Some(fs) = self.fs(side) else { return };
        let path = fs.join(&self.panes[side].dir, &name);
        let refresh = [side == LOCAL, side == REMOTE];
        if dir {
            let n = name.clone();
            self.run(ctx, format!("Creating {name}…"), refresh, Some((side, name)), async move {
                fs.mkdir(&path).await?;
                Ok(format!("Created {n}"))
            });
            return;
        }
        // A new file opens in the editor straight away.
        let (tx, c) = (self.tx.clone(), ctx.clone());
        let n = name.clone();
        self.run(ctx, format!("Creating {name}…"), refresh, Some((side, name)), async move {
            if fs.lstat(&path).await?.is_some() {
                anyhow::bail!("{n} already exists");
            }
            fs.write_all(&path, b"").await?;
            let stamp = fs.stat(&path).await.ok().map(|e| FileStamp::from_entry(&e));
            let _ = tx.send(SftpEvent::Opened { side, path, stamp, result: Ok(vec![]) });
            c.request_repaint();
            Ok(format!("Created {n}"))
        });
    }

    fn rename(&mut self, side: usize, old: String, new: String, ctx: &egui::Context) {
        let new = new.trim().to_string();
        if new.is_empty() || new == old {
            return;
        }
        if let Err(e) = valid_name(&new) {
            self.fail(e);
            return;
        }
        let Some(fs) = self.fs(side) else { return };
        let dir = &self.panes[side].dir;
        let (from, to) = (fs.join(dir, &old), fs.join(dir, &new));
        let n = new.clone();
        let remote = fs.is_remote();
        self.run(ctx, format!("Renaming {old}…"), [side == LOCAL, side == REMOTE], Some((side, new)), async move {
            if fs.lstat(&to).await?.is_some() {
                let same = if remote {
                    false
                } else {
                    let (f, t, o, nn) = (from.clone(), to.clone(), old.clone(), n.clone());
                    tokio::task::spawn_blocking(move || rename_collision_ignored(false, &f, &t, &o, &nn))
                        .await
                        .unwrap_or(false)
                };
                if !same {
                    anyhow::bail!("{n} already exists");
                }
            }
            fs.rename(&from, &to).await?;
            Ok(format!("Renamed {old} to {n}"))
        });
    }

    fn paste(&mut self, side: usize, into: Option<String>, ctx: &egui::Context) {
        let Some(c) = self.clip.as_ref() else { return };
        let (Some(src), Some(fs)) = (self.fs(c.side), self.fs(side)) else { return };
        let dir = self.panes[side].dir.clone();
        let dst_dir = into.map(|n| fs.join(&dir, &n)).unwrap_or(dir);
        let paths = c.names.iter().map(|n| src.join(&c.dir, n)).collect();
        let kind = if c.cut { ops::Kind::Move } else { ops::Kind::Copy };
        let cut = c.cut;
        self.start_job(Spec { kind, src, paths, dst: fs, dst_dir }, cut, ctx);
    }

    fn set_clip(&mut self, side: usize, names: Vec<String>, cut: bool, ctx: &egui::Context) {
        if names.is_empty() {
            return;
        }
        let paths = self.paths(side, &names);
        // The paths go on the system clipboard too (and make Ctrl+V reach us).
        ctx.copy_text(paths.join("\n"));
        let n = names.len();
        let what = if n == 1 { names[0].clone() } else { format!("{n} items") };
        self.say(format!("{} {what}. Paste with Ctrl+V in either pane.", if cut { "Cut" } else { "Copied" }));
        self.clip = Some(Clip { side, dir: self.panes[side].dir.clone(), names, cut });
    }

    fn open_props(&mut self, side: usize, names: Vec<String>) {
        let p = &self.panes[side];
        let orig = names.first().and_then(|n| p.entry(n)).and_then(|e| e.perms);
        let mode = orig.unwrap_or(0o644) & 0o7777;
        self.props = Some(Props { side, dir: p.dir.clone(), names, mode, orig: orig.map(|m| m & 0o7777), octal: format!("{mode:o}"), measuring: None, size: None });
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.sftp.is_none() {
            if let Some(ssh) = self.pending_ssh.as_ref().and_then(|slot| slot.lock().ok()?.clone()) {
                self.pending_ssh = None;
                self.spawn_sftp_connect(ssh, ctx.clone());
            }
        }
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                SftpEvent::Ready(gen, s, home) => {
                    if gen != self.conn_gen {
                        continue;
                    }
                    self.sftp = Some(s);
                    self.connecting = false;
                    self.say("Connected");
                    self.home[REMOTE] = home.clone();
                    let target_dir = if self.panes[REMOTE].dir.is_empty() { home } else { self.panes[REMOTE].dir.clone() };
                    self.list(REMOTE, target_dir, Nav::Stay, None, ctx);
                }
                SftpEvent::Failed(gen, msg) => {
                    if gen != self.conn_gen {
                        continue;
                    }
                    self.connecting = false;
                    self.fail(msg);
                }
                SftpEvent::Listing { side, gen, nav, select, result } => {
                    if gen != self.panes[side].gen {
                        continue;
                    }
                    self.panes[side].loading = false;
                    match result {
                        Ok((dir, list)) => {
                            let p = &mut self.panes[side];
                            let moved = p.dir != dir;
                            if moved && !p.dir.is_empty() {
                                let old = std::mem::take(&mut p.dir);
                                match nav {
                                    Nav::Push => {
                                        p.back.push(old);
                                        p.fwd.clear();
                                    }
                                    Nav::Back => {
                                        p.back.pop();
                                        p.fwd.push(old);
                                    }
                                    Nav::Fwd => {
                                        p.fwd.pop();
                                        p.back.push(old);
                                    }
                                    Nav::Stay => {}
                                }
                                if p.back.len() > HISTORY_MAX {
                                    p.back.remove(0);
                                }
                            }
                            p.dir = dir;
                            p.entries = list;
                            p.sort_entries();
                            if moved {
                                p.sel.clear();
                                p.anchor = None;
                                p.cursor = None;
                                p.filter.clear();
                                p.rename = None;
                                p.new_item = None;
                                p.view.0 = 0.0;
                            } else {
                                let names: HashSet<&str> = p.entries.iter().map(|e| e.name.as_str()).collect();
                                p.sel.retain(|n| names.contains(n.as_str()));
                                if p.cursor.as_ref().is_some_and(|c| !names.contains(c.as_str())) {
                                    p.cursor = None;
                                }
                            }
                            if let Some(n) = select.filter(|n| p.entry(n).is_some()) {
                                p.select_only(&n);
                                p.reveal = true;
                            }
                        }
                        Err(e) => self.fail(e),
                    }
                }
                SftpEvent::Done(r, refresh, select) => {
                    self.busy = self.busy.saturating_sub(1);
                    match r {
                        Ok(m) => self.say(m),
                        Err(e) => self.fail(e),
                    }
                    for side in [LOCAL, REMOTE] {
                        if refresh[side] {
                            let sel = select.as_ref().filter(|(s, _)| *s == side).map(|(_, n)| n.clone());
                            self.refresh(side, sel, ctx);
                        }
                    }
                }
                SftpEvent::JobAsk(id, names, answer) => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                        j.state = JobState::Asking(names);
                        j.answer = Some(answer);
                    }
                }
                SftpEvent::JobDone(id, r) => {
                    let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) else { continue };
                    j.secs = j.started.elapsed().as_secs_f32();
                    j.answer = None;
                    let (src_remote, dst_remote, kind) = (j.spec.src.is_remote(), j.spec.dst.is_remote(), j.spec.kind);
                    let mut clear_clip = false;
                    let msg = match r {
                        Ok(s) => {
                            let mut m = format!("{} {}", j.done_verb, j.title);
                            if s.skipped > 0 {
                                m.push_str(&format!(" ({} skipped)", s.skipped));
                            }
                            if s.links > 0 {
                                m.push_str(&format!(" · {} link{} to folders not followed", s.links, if s.links == 1 { "" } else { "s" }));
                            }
                            j.state = JobState::Done(m.clone());
                            clear_clip = j.clears_clip;
                            Ok(m)
                        }
                        Err(e) if e == ops::CANCELLED => {
                            j.state = JobState::Cancelled;
                            Ok(format!("{} {}: cancelled", j.verb, j.title))
                        }
                        Err(e) => {
                            j.state = JobState::Failed(e.clone());
                            Err(e)
                        }
                    };
                    match msg {
                        Ok(m) => self.say(m),
                        Err(e) => self.fail(e),
                    }
                    if clear_clip {
                        self.clip = None;
                    }
                    let touched = |remote: bool| if remote { REMOTE } else { LOCAL };
                    let mut sides = vec![touched(src_remote)];
                    if kind != ops::Kind::Delete {
                        sides.push(touched(dst_remote));
                    }
                    sides.dedup();
                    for s in sides {
                        self.refresh(s, None, ctx);
                    }
                }
                SftpEvent::Opened { side, path, stamp, result } => {
                    self.opening.remove(&(side, path.clone()));
                    if let Some(existing) = self.tabs.iter().find(|t| t.side == side && t.ed.path == path) {
                        self.tab = Some(existing.id);
                        continue;
                    }
                    match result.and_then(|b| Editor::new(path.clone(), side == REMOTE, &b)) {
                        Ok(ed) => {
                            let id = self.new_id();
                            self.say(format!("Opened {}", ed.name()));
                            self.tabs.push(Tab { id, side, ed, close_after_save: false, stamp, conflict: None });
                            self.tab = Some(id);
                        }
                        Err(e) => self.fail(e),
                    }
                }
                SftpEvent::Reloaded(id, stamp, result) => {
                    let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else { continue };
                    match result.and_then(|b| t.ed.reload(&b)) {
                        Ok(()) => {
                            t.stamp = stamp;
                            t.conflict = None;
                            let m = format!("Reloaded {}", t.ed.name());
                            self.say(m);
                        }
                        Err(e) => self.fail(e),
                    }
                }
                SftpEvent::Saved(id, result) => {
                    let Some(k) = self.tabs.iter().position(|t| t.id == id) else { continue };
                    let side = self.tabs[k].side;
                    match result {
                        Ok(new_stamp) => {
                            self.tabs[k].ed.saved();
                            self.tabs[k].stamp = new_stamp;
                            self.tabs[k].conflict = None;
                            let m = format!("Saved {}", self.tabs[k].ed.name());
                            self.say(m);
                            if self.tabs[k].close_after_save && !self.tabs[k].ed.dirty() {
                                self.close_tab(id);
                            }
                            self.refresh(side, None, ctx);
                        }
                        Err(e) => {
                            self.tabs[k].close_after_save = false;
                            self.tabs[k].ed.save_failed(e.clone());
                            self.fail(e);
                        }
                    }
                }
                SftpEvent::SaveConflict { id, current } => {
                    let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else { continue };
                    t.close_after_save = false;
                    t.ed.cancel_saving();
                    t.conflict = Some(ExternalConflict { current });
                    let name = t.ed.name().to_string();
                    self.fail(format!("{name} changed on disk since it was opened"));
                }
                SftpEvent::Measured(token, r) => {
                    if let Some(p) = self.props.as_mut().filter(|p| p.measuring == Some(token)) {
                        p.measuring = None;
                        p.size = Some(r);
                    }
                }
            }
        }
    }

    fn save_tab(&mut self, id: u64, bytes: Vec<u8>, ctx: &egui::Context) {
        self.save_tab_inner(id, bytes, false, ctx);
    }

    fn save_tab_inner(&mut self, id: u64, bytes: Vec<u8>, force: bool, ctx: &egui::Context) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let Some(fs) = self.fs(t.side) else {
            self.fail("Not connected to the server");
            return;
        };
        let path = t.ed.path.clone();
        let expected_stamp = if force { None } else { t.stamp };
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        runtime().spawn(async move {
            // Best-effort optimistic concurrency check (SFTP has no conditional write).
            if let Some(exp) = expected_stamp {
                if let Ok(cur_entry) = fs.stat(&path).await {
                    let cur = FileStamp::from_entry(&cur_entry);
                    if cur != exp {
                        let _ = tx.send(SftpEvent::SaveConflict { id, current: cur });
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            let r = match fs.write_all(&path, &bytes).await {
                Ok(()) => Ok(fs.stat(&path).await.ok().map(|e| FileStamp::from_entry(&e))),
                Err(e) => Err(format!("Could not save {path}: {e:#}")),
            };
            let _ = tx.send(SftpEvent::Saved(id, r));
            ctx.request_repaint();
        });
    }

    /// Clears the external-conflict banner and starts a force-save only if the tab
    /// is still dirty (`request_save()` returns `Some`), keeping `ed.saving` and
    /// `ed.base` in sync.
    fn resolve_conflict_overwrite(&mut self, tid: u64) -> Option<Vec<u8>> {
        let t = self.tabs.iter_mut().find(|t| t.id == tid)?;
        t.conflict = None;
        t.ed.request_save()
    }

    fn reload_tab(&mut self, id: u64, ctx: &egui::Context) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let Some(fs) = self.fs(t.side) else { return };
        let path = t.ed.path.clone();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        runtime().spawn(async move {
            let stamp = fs.stat(&path).await.ok().map(|e| FileStamp::from_entry(&e));
            let r = fs.read_all(&path, MAX_EDIT_BYTES).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(SftpEvent::Reloaded(id, stamp, r));
            ctx.request_repaint();
        });
    }

    fn close_tab(&mut self, id: u64) {
        let k = self.tabs.iter().position(|t| t.id == id);
        self.tabs.retain(|t| t.id != id);
        if self.tab == Some(id) {
            // Show the neighbour, or the files.
            self.tab = k.and_then(|k| self.tabs.get(k.min(self.tabs.len().saturating_sub(1)))).map(|t| t.id);
        }
    }

    /// Asks before closing a changed tab.
    fn try_close_tab(&mut self, id: u64) {
        if self.tabs.iter().any(|t| t.id == id && t.ed.dirty()) {
            self.confirm_close = Some(id);
        } else {
            self.close_tab(id);
        }
    }

    /// Applies one action from the panes or the keyboard.
    fn apply(&mut self, act: Act, ctx: &egui::Context, copied: &mut Option<String>) {
        match act {
            Act::Focus(side) => self.active = side,
            Act::Click { side, name, ctrl, shift } => {
                self.active = side;
                let show_hidden = self.show_hidden;
                let p = &mut self.panes[side];
                if shift {
                    let vis = p.visible(show_hidden);
                    let pos = |n: &str| vis.iter().position(|&i| p.entries[i].name == n);
                    let a = p.anchor.as_deref().and_then(pos).unwrap_or(0);
                    if let Some(b) = pos(&name) {
                        let (lo, hi) = (a.min(b), a.max(b));
                        let range: Vec<String> = vis[lo..=hi].iter().map(|&i| p.entries[i].name.clone()).collect();
                        if !ctrl {
                            p.sel.clear();
                        }
                        p.sel.extend(range);
                        p.cursor = Some(name);
                    }
                } else if ctrl {
                    if !p.sel.remove(&name) {
                        p.sel.insert(name.clone());
                    }
                    p.anchor = Some(name.clone());
                    p.cursor = Some(name);
                } else {
                    p.select_only(&name);
                }
            }
            Act::ClearSel(side) => {
                self.active = side;
                self.panes[side].sel.clear();
            }
            Act::SelectAll(side) => {
                let p = &mut self.panes[side];
                let vis = p.visible(self.show_hidden);
                p.sel = vis.iter().map(|&i| p.entries[i].name.clone()).collect();
            }
            Act::Open(side, name) => {
                self.active = side;
                self.panes[side].select_only(&name);
                self.open_entry(side, &name, ctx);
            }
            Act::Edit(side, name) => self.edit(side, &name, ctx),
            Act::Up(side) => self.go_up(side, ctx),
            Act::Back(side) => {
                if let Some(d) = self.panes[side].back.last().cloned() {
                    self.list(side, d, Nav::Back, None, ctx);
                }
            }
            Act::Fwd(side) => {
                if let Some(d) = self.panes[side].fwd.last().cloned() {
                    self.list(side, d, Nav::Fwd, None, ctx);
                }
            }
            Act::Home(side) => {
                let h = self.home[side].clone();
                self.list(side, h, Nav::Push, None, ctx);
            }
            Act::Refresh(side) => self.refresh(side, None, ctx),
            Act::Goto(side, path) => {
                self.panes[side].path_edit = None;
                let path = path.trim().to_string();
                if !path.is_empty() {
                    // A relative path starts in the folder shown.
                    let fs = self.fs(side);
                    let abs = match &fs {
                        Some(Fs::Remote(_)) if !path.starts_with(['/', '~']) => fs.as_ref().map(|f| f.join(&self.panes[side].dir, &path)).unwrap_or(path),
                        Some(Fs::Local) if !path.starts_with('~') && Path::new(&path).is_relative() => Path::new(&self.panes[side].dir).join(&path).to_string_lossy().into_owned(),
                        _ => path,
                    };
                    self.list(side, abs, Nav::Push, None, ctx);
                }
            }
            Act::Sort(side, c) => {
                let p = &mut self.panes[side];
                p.sort = if p.sort.0 == c { (c, !p.sort.1) } else { (c, true) };
                p.sort_entries();
            }
            Act::StartNew(side, dir) => {
                self.active = side;
                self.panes[side].new_item = Some((dir, String::new()));
            }
            Act::CreateNew(side, dir, name) => {
                self.panes[side].new_item = None;
                self.create(side, dir, name, ctx);
            }
            Act::StartRename(side, name) => {
                self.panes[side].rename = Some((name.clone(), name));
            }
            Act::Rename(side, old, new) => {
                self.panes[side].rename = None;
                self.rename(side, old, new, ctx);
            }
            Act::CancelEdit(side) => {
                let p = &mut self.panes[side];
                p.path_edit = None;
                p.new_item = None;
                p.rename = None;
            }
            // No names: the folder's own path.
            Act::CopyPaths(side, names) if names.is_empty() => *copied = Some(self.panes[side].dir.clone()),
            Act::CopyPaths(side, names) => *copied = Some(self.paths(side, &names).join("\n")),
            Act::AskDelete(side, names) => {
                if !names.is_empty() && self.fs(side).is_some() {
                    self.confirm_delete = Some((side, names));
                }
            }
            Act::Send(side, names, kind) => {
                let to = 1 - side;
                let dir = self.panes[to].dir.clone();
                self.transfer(kind, side, &names, to, dir, false, ctx);
            }
            Act::Clip(side, names, cut) => self.set_clip(side, names, cut, ctx),
            Act::Paste(side, into) => self.paste(side, into, ctx),
            Act::Duplicate(side, names) => {
                let dir = self.panes[side].dir.clone();
                self.transfer(ops::Kind::Copy, side, &names, side, dir, false, ctx);
            }
            Act::Prompt(side, names, kind) => {
                let path = self.panes[side].dir.clone();
                self.prompt = Some(PathPrompt { side, names, kind, path });
            }
            Act::Props(side, names) => {
                if !names.is_empty() {
                    self.open_props(side, names);
                }
            }
            Act::Reveal(side, name) => {
                let p = Path::new(&self.panes[side].dir).join(&name);
                #[cfg(windows)]
                let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                #[cfg(not(windows))]
                let _ = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(p.parent().unwrap_or(&p)).spawn();
            }
            Act::OpenSystem(side, name) => {
                // An empty name opens the folder itself.
                let dir = Path::new(&self.panes[side].dir);
                let p = if name.is_empty() { dir.to_path_buf() } else { dir.join(&name) };
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                if let Err(e) = std::process::Command::new(opener).arg(&p).spawn() {
                    self.fail(format!("Could not open {}: {e}", p.display()));
                }
            }
            Act::Terminal(dir) => self.cd = Some(dir),
            Act::Drop { from, names, to, into, abs, copy } => {
                let Some(fs) = self.fs(to) else { return };
                let dir = self.panes[to].dir.clone();
                let dst = match into {
                    Some(p) if abs => p,
                    Some(n) => fs.join(&dir, &n),
                    None => dir,
                };
                if from == to && fs.same_path(&dst, &self.panes[from].dir) {
                    return;
                }
                let kind = if copy || from != to { ops::Kind::Copy } else { ops::Kind::Move };
                self.transfer(kind, from, &names, to, dst, false, ctx);
            }
            Act::DropFiles(side, files) => {
                let Some(dst) = self.fs(side) else {
                    self.fail("Not connected to the server");
                    return;
                };
                let paths = files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let dst_dir = self.panes[side].dir.clone();
                self.start_job(Spec { kind: ops::Kind::Copy, src: Fs::Local, paths, dst, dst_dir }, false, ctx);
            }
            Act::UploadPick(folder) => {
                let d = rfd::FileDialog::new().set_directory(&self.panes[LOCAL].dir);
                let picked = if folder { d.set_title("Upload a folder").pick_folder().map(|p| vec![p]) } else { d.set_title("Upload files").pick_files() };
                if let Some(files) = picked {
                    self.apply(Act::DropFiles(REMOTE, files), ctx, copied);
                }
            }
            Act::DownloadTo(names) => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Download to").set_directory(&self.panes[LOCAL].dir).pick_folder() {
                    self.transfer(ops::Kind::Copy, REMOTE, &names, LOCAL, dir.to_string_lossy().into_owned(), false, ctx);
                }
            }
            Act::ToggleHidden => self.show_hidden = !self.show_hidden,
            Act::EditPath(side) => {
                let d = self.panes[side].dir.clone();
                self.panes[side].path_edit = Some(d);
            }
            Act::FocusFilter(side) => self.panes[side].focus_filter = true,
            Act::TypeAhead(prefix) => {
                let side = self.active;
                let p = &mut self.panes[side];
                let pre = prefix.to_lowercase();
                let vis = p.visible(self.show_hidden);
                if let Some(&i) = vis.iter().find(|&&i| p.entries[i].name.to_lowercase().starts_with(&pre)) {
                    let n = p.entries[i].name.clone();
                    p.select_only(&n);
                    p.reveal = true;
                }
            }
            Act::Move(side, delta, extend) => {
                let p = &mut self.panes[side];
                let vis = p.visible(self.show_hidden);
                if vis.is_empty() {
                    return;
                }
                let cur = p.cursor.as_deref().and_then(|c| vis.iter().position(|&i| p.entries[i].name == c));
                let to = match cur {
                    Some(c) => (c as i64 + delta).clamp(0, vis.len() as i64 - 1) as usize,
                    None => 0,
                };
                move_cursor(p, &vis, to, extend);
            }
            Act::MoveTo(side, end, extend) => {
                let p = &mut self.panes[side];
                let vis = p.visible(self.show_hidden);
                if !vis.is_empty() {
                    move_cursor(p, &vis, if end { vis.len() - 1 } else { 0 }, extend);
                }
            }
        }
    }

    /// Keyboard shortcuts for the active pane (nothing focused, no dialog open).
    fn keys(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let side = self.active;
        let p = &self.panes[side];
        let page = ((p.view.1 / ROW_H) as i64 - 1).max(1);
        let cursor = p.cursor.clone();
        let sel = p.selected();
        let one = cursor.clone().filter(|c| sel.is_empty() || sel.contains(c)).or_else(|| (sel.len() == 1).then(|| sel[0].clone()));
        let targets = if sel.is_empty() { cursor.clone().into_iter().collect() } else { sel.clone() };
        let now = ctx.input(|i| i.time);
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Copy => acts.push(Act::Clip(side, targets.clone(), false)),
                egui::Event::Cut => acts.push(Act::Clip(side, targets.clone(), true)),
                egui::Event::Paste(_) if self.clip.is_some() => acts.push(Act::Paste(side, None)),
                egui::Event::Text(t) if !t.trim().is_empty() => {
                    if now - self.typeahead.1 > 1.0 {
                        self.typeahead.0.clear();
                    }
                    self.typeahead.0.push_str(&t);
                    self.typeahead.1 = now;
                    acts.push(Act::TypeAhead(self.typeahead.0.clone()));
                }
                egui::Event::Key { key, pressed: true, modifiers: m, .. } => {
                    let plain = !m.command && !m.alt;
                    match key {
                        Key::ArrowDown if plain => acts.push(Act::Move(side, 1, m.shift)),
                        Key::ArrowUp if plain => acts.push(Act::Move(side, -1, m.shift)),
                        Key::PageDown if plain => acts.push(Act::Move(side, page, m.shift)),
                        Key::PageUp if plain => acts.push(Act::Move(side, -page, m.shift)),
                        Key::Home if plain => acts.push(Act::MoveTo(side, false, m.shift)),
                        Key::End if plain => acts.push(Act::MoveTo(side, true, m.shift)),
                        Key::ArrowUp if m.alt => acts.push(Act::Up(side)),
                        Key::ArrowLeft if m.alt => acts.push(Act::Back(side)),
                        Key::ArrowRight if m.alt => acts.push(Act::Fwd(side)),
                        Key::Backspace if plain => acts.push(Act::Up(side)),
                        Key::Enter if m.alt => acts.push(Act::Props(side, targets.clone())),
                        Key::Enter if m.command => acts.push(Act::Send(side, targets.clone(), ops::Kind::Copy)),
                        Key::Enter if plain => {
                            if let Some(n) = one.clone() {
                                acts.push(Act::Open(side, n));
                            }
                        }
                        Key::A if m.command => acts.push(Act::SelectAll(side)),
                        Key::D if m.command => acts.push(Act::Duplicate(side, targets.clone())),
                        Key::F if m.command => acts.push(Act::FocusFilter(side)),
                        Key::L if m.command => acts.push(Act::EditPath(side)),
                        Key::N if m.command && !m.shift => acts.push(Act::StartNew(side, false)),
                        Key::R if m.command => acts.push(Act::Refresh(side)),
                        Key::F5 => acts.push(Act::Refresh(side)),
                        Key::F7 => acts.push(Act::StartNew(side, true)),
                        Key::Escape => acts.push(Act::ClearSel(side)),
                        Key::Delete => acts.push(Act::AskDelete(side, targets.clone())),
                        Key::F2 => {
                            if let Some(n) = one.clone() {
                                acts.push(Act::StartRename(side, n));
                            }
                        }
                        Key::F4 => {
                            if let Some(n) = one.clone() {
                                acts.push(Act::Edit(side, n));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

fn move_cursor(p: &mut Pane, vis: &[usize], to: usize, extend: bool) {
    let name = p.entries[vis[to]].name.clone();
    if extend {
        let pos = |n: &str| vis.iter().position(|&i| p.entries[i].name == n);
        let a = p.anchor.as_deref().and_then(pos).unwrap_or(to);
        let (lo, hi) = (a.min(to), a.max(to));
        p.sel = vis[lo..=hi].iter().map(|&i| p.entries[i].name.clone()).collect();
        p.cursor = Some(name);
    } else {
        p.select_only(&name);
    }
    p.reveal = true;
}

/// A folder path on this computer, made absolute (and without Windows' `\\?\`).
fn local_canon(dir: &str) -> anyhow::Result<String> {
    let p = Path::new(dir);
    let tidy = p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir));
    let p = if tidy { p.to_path_buf() } else { std::fs::canonicalize(p)? };
    if !p.is_dir() {
        anyhow::bail!("not a folder");
    }
    let s = p.to_string_lossy().into_owned();
    Ok(match s.strip_prefix(r"\\?\") {
        Some(r) if r.as_bytes().get(1) == Some(&b':') => r.to_string(),
        _ => s,
    })
}

fn valid_name(name: &str) -> Result<(), String> {
    if name == "." || name == ".." || name.contains('/') || (cfg!(windows) && name.contains('\\')) {
        Err(format!("\"{name}\" can't be used as a name"))
    } else {
        Ok(())
    }
}

/// True when `to` refers to the same local file as `from` on a case-insensitive
/// filesystem (Windows, or case-insensitive macOS/Unix volumes), so a case-only
/// rename (`foo` -> `Foo`) is not rejected as a collision. Remote SFTP panes always
/// return `false` because servers may be case-sensitive and SFTP v3 has no inodes.
fn rename_collision_ignored(remote: bool, from: &str, to: &str, old: &str, new: &str) -> bool {
    if remote || old.to_lowercase() != new.to_lowercase() {
        return false;
    }
    #[cfg(windows)]
    {
        let _ = (from, to);
        true
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::symlink_metadata(from), std::fs::symlink_metadata(to)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (from, to);
        false
    }
}

/// Detects a Windows remote path (`C:\...`, `C:/...`, `/C:/...`, or `\\server\share`)
/// and quotes `cd` cleanly for the target shell without mangling POSIX paths whose
/// filenames happen to contain backslashes.
fn cd_command(dir: &str) -> String {
    let b = dir.as_bytes();
    let slash_drive = b.len() >= 3
        && b[0] == b'/'
        && b[1].is_ascii_alphabetic()
        && b[2] == b':'
        && b.get(3).is_none_or(|&c| c == b'/' || c == b'\\');
    let drive = b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b.get(2).is_none_or(|&c| c == b'/' || c == b'\\');
    let unc = dir.starts_with(r"\\");
    if slash_drive || drive || unc {
        let trimmed = if slash_drive { &dir[1..] } else { dir };
        let win = trimmed.replace('/', "\\");
        format!("cd {}", crate::complete::quote(&win, crate::cmdspec::Shell::Cmd))
    } else {
        format!("cd {}", crate::complete::quote(dir, crate::cmdspec::Shell::Posix))
    }
}

/// (verb while running, verb when done, icon) for a job.
fn job_labels(spec: &Spec) -> (&'static str, &'static str, Icon) {
    match (spec.kind, spec.src.is_remote(), spec.dst.is_remote()) {
        (ops::Kind::Delete, ..) => ("Deleting", "Deleted", Icon::Trash),
        (ops::Kind::Copy, false, true) => ("Uploading", "Uploaded", Icon::Upload),
        (ops::Kind::Copy, true, false) => ("Downloading", "Downloaded", Icon::Download),
        (ops::Kind::Copy, ..) => ("Copying", "Copied", Icon::Copy),
        (ops::Kind::Move, false, true) => ("Moving to the server", "Moved", Icon::Upload),
        (ops::Kind::Move, true, false) => ("Moving to this computer", "Moved", Icon::Download),
        (ops::Kind::Move, ..) => ("Moving", "Moved", Icon::Forward),
    }
}

/// Files that open as a transfer, not in the editor.
fn looks_binary_name(name: &str) -> bool {
    const BIN: &[&str] = &[
        "zip", "gz", "tgz", "bz2", "xz", "zst", "7z", "rar", "tar", "jar", "war", "deb", "rpm", "apk", "dmg", "iso", "img", "exe", "dll", "so", "dylib", "bin", "o", "a", "class", "pyc", "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "psd", "mp3", "mp4", "mkv", "mov", "avi", "wav", "flac", "ogg", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "woff", "woff2", "ttf", "otf", "sqlite", "db", "p12", "pfx", "der",
    ];
    let lower = name.to_lowercase();
    lower.rsplit_once('.').is_some_and(|(_, ext)| BIN.contains(&ext))
}

/// "rwxr-xr-x" (with a leading d for folders, l for links) from Unix mode bits.
fn perm_string(mode: u32, is_dir: bool, link: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if link {
        'l'
    } else if is_dir {
        'd'
    } else {
        '-'
    });
    for shift in [6, 3, 0] {
        let b = (mode >> shift) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// (year, month, day) from days since the Unix epoch (Howard Hinnant's algorithm).
pub(crate) fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if month <= 2 { 1 } else { 0 }, month, day)
}

/// A short relative time, or a UTC date for older files.
fn when(secs: u64) -> String {
    let d = crate::vault::now_secs().saturating_sub(secs);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        86400..=2_591_999 => match d / 86400 {
            1 => "yesterday".into(),
            n => format!("{n} days ago"),
        },
        _ => {
            let (y, m, dd) = civil((secs / 86400) as i64);
            format!("{y}-{m:02}-{dd:02}")
        }
    }
}

/// "2026-12-19 14:05 UTC".
fn datetime(secs: u64) -> String {
    let (y, m, d) = civil((secs / 86400) as i64);
    let t = secs % 86400;
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", t / 3600, t % 3600 / 60)
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// An icon for a file by its name.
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

/// What a pane needs to know about the rest of the view.
struct PaneCx<'a> {
    side: usize,
    title: &'a str,
    connected: bool,
    /// SFTP is still opening.
    connecting: bool,
    has_modes: bool,
    active: bool,
    show_hidden: bool,
    /// Cut items in this pane's folder (drawn faded).
    cut: Option<&'a [String]>,
    can_paste: bool,
    drag: Option<Arc<Drag>>,
    /// Files from the desktop are hovering over the window (they upload into this pane).
    os_drag: bool,
}

/// Draws one pane into `rect`.
fn pane_ui(ui: &mut egui::Ui, rect: Rect, p: &mut Pane, cx: &PaneCx, acts: &mut Vec<Act>) {
    let side = cx.side;
    let remote = side == REMOTE;
    let pointer = ui.ctx().pointer_latest_pos();
    let drop_hover = cx.os_drag || (cx.drag.is_some() && pointer.is_some_and(|q| rect.contains(q)));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(style::R_MD), style::bg_surface());
    let border = if drop_hover {
        Stroke::new(1.5, style::ACCENT_FG)
    } else if cx.active {
        Stroke::new(1.0, style::border_strong())
    } else {
        style::stroke_subtle()
    };
    painter.rect_stroke(rect, CornerRadius::same(style::R_MD), border, egui::StrokeKind::Inside);
    // Clicking anywhere in the pane makes it the keyboard's.
    if ui.input(|i| i.pointer.any_pressed()) && pointer.is_some_and(|q| rect.contains(q)) && !cx.active {
        acts.push(Act::Focus(side));
    }
    let inner = rect.shrink2(vec2(12.0, 10.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = style::SP_8;
    let connected = cx.connected;
    let vis = p.visible(cx.show_hidden);
    let hidden_n = if cx.show_hidden { 0 } else { p.entries.iter().filter(|e| e.hidden).count() };

    // Title row and the pane's actions.
    ui.horizontal(|ui| {
        ui.set_height(style::H_CONTROL);
        style::icon(ui, if remote { Icon::Server } else { Icon::Panel }, 15.0, if cx.active { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY });
        ui.label(RichText::new(cx.title).size(style::TS_BODY).medium().color(style::TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = style::SP_2;
            let more = btn(Kind::Ghost, "").icon(Icon::Menu).tip("More").enabled(connected).ui(ui);
            style::dropdown_menu(&more, |ui| folder_menu(ui, p, cx, acts));
            if btn(Kind::Ghost, "").icon(Icon::Plus).tip("New folder (F7)").enabled(connected).ui(ui).clicked() {
                acts.push(Act::StartNew(side, true));
            }
            if btn(Kind::Ghost, "").icon(Icon::File).tip("New file (Ctrl+N)").enabled(connected).ui(ui).clicked() {
                acts.push(Act::StartNew(side, false));
            }
            if remote && btn(Kind::Ghost, "").icon(Icon::Upload).tip("Upload files from this computer…").enabled(connected).ui(ui).clicked() {
                acts.push(Act::UploadPick(false));
            }
            let (hi, tip) = if cx.show_hidden { (Icon::Eye, "Hide hidden files") } else { (Icon::EyeOff, "Show hidden files") };
            if btn(Kind::Ghost, "").icon(hi).tip(tip).ui(ui).clicked() {
                acts.push(Act::ToggleHidden);
            }
            if btn(Kind::Ghost, "").icon(Icon::Refresh).tip("Refresh (F5)").enabled(connected).ui(ui).clicked() {
                acts.push(Act::Refresh(side));
            }
        });
    });

    // Navigation: back, forward, up, the breadcrumbs (or the typed path) and the filter.
    ui.horizontal(|ui| {
        ui.set_height(style::H_CONTROL);
        ui.spacing_mut().item_spacing.x = style::SP_2;
        if btn(Kind::Ghost, "").icon(Icon::ChevronLeft).tip("Back (Alt+Left)").enabled(connected && !p.back.is_empty()).ui(ui).clicked() {
            acts.push(Act::Back(side));
        }
        if btn(Kind::Ghost, "").icon(Icon::ChevronRight).tip("Forward (Alt+Right)").enabled(connected && !p.fwd.is_empty()).ui(ui).clicked() {
            acts.push(Act::Fwd(side));
        }
        if btn(Kind::Ghost, "").icon(Icon::Up).tip("Up one folder (Backspace)").enabled(connected).ui(ui).clicked() {
            acts.push(Act::Up(side));
        }
        ui.add_space(style::SP_4);
        let filter_w = (ui.available_width() * 0.32).clamp(90.0, 170.0);
        let crumbs_w = ui.available_width() - filter_w - style::SP_8;
        let (crumbs_rect, _) = ui.allocate_exact_size(vec2(crumbs_w, style::H_CONTROL), Sense::hover());
        crumbs_ui(ui, crumbs_rect, p, cx, acts);
        ui.add_space(style::SP_4);
        let fid = ui.scope_id().with(("sftp_filter", side));
        let r = ui.add_sized([filter_w, style::H_CONTROL], style::field(&mut p.filter, "Filter (Ctrl+F)").id(fid));
        if std::mem::take(&mut p.focus_filter) {
            r.request_focus();
        }
        if r.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            p.filter.clear();
        }
    });

    // New folder / new file name.
    if let Some((dir, name)) = p.new_item.as_mut() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), style::H_CONTROL), Sense::hover());
        style::paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(14.0, 14.0)), if *dir { Icon::Folder } else { Icon::File }, style::ACCENT_FG);
        let fr = Rect::from_min_max(pos2(r.left() + 30.0, r.top()), pos2(r.right() - 8.0, r.bottom()));
        let mut cu = ui.new_child(UiBuilder::new().max_rect(fr));
        let t = cu.add(style::field(name, if *dir { "Folder name, then Enter" } else { "File name, then Enter (opens in the editor)" }).desired_width(fr.width()));
        if !t.has_focus() && !t.lost_focus() {
            t.request_focus();
        }
        if t.lost_focus() {
            if cu.input(|i| i.key_pressed(Key::Enter)) {
                acts.push(Act::CreateNew(side, *dir, name.clone()));
            } else {
                acts.push(Act::CancelEdit(side));
            }
        }
    }

    // Column headers.
    let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let xs = col_xs(hr);
    let (scol, sasc) = p.sort;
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
            acts.push(Act::Sort(side, i as u8));
        }
    }
    ui.painter().hline(hr.x_range(), hr.bottom(), style::stroke_subtle());

    // The rows. The background (behind the rows) takes clicks on empty space.
    let list = Rect::from_min_max(pos2(inner.left(), ui.cursor().top()), pos2(inner.right(), inner.bottom() - FOOT_H));
    let bg = ui.interact(list, ui.scope_id().with(("sftp_bg", side)), Sense::click());
    if bg.clicked() {
        acts.push(Act::ClearSel(side));
    }
    style::context_menu(&bg, |ui| folder_menu(ui, p, cx, acts));
    let mut rows = ui.new_child(UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut rows;
    let mut drop_into: Option<String> = None;
    if p.entries.is_empty() && (p.loading || !connected) {
        ui.add_space(style::SP_24);
        ui.vertical_centered(|ui| {
            if p.loading || cx.connecting {
                ui.spinner();
            }
            let msg = if cx.connecting {
                "Connecting…"
            } else if !connected {
                "Not connected"
            } else {
                "Loading…"
            };
            ui.label(RichText::new(msg).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        });
    } else if vis.is_empty() && p.new_item.is_none() {
        ui.add_space(style::SP_24);
        ui.vertical_centered(|ui| {
            style::icon(ui, Icon::Folder, 20.0, style::TEXT_DISABLED);
            let msg = if !p.filter.trim().is_empty() {
                "Nothing matches the filter"
            } else if hidden_n > 0 {
                "Only hidden files here"
            } else {
                "This folder is empty"
            };
            ui.label(RichText::new(msg).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        });
    } else {
        let mut sa = egui::ScrollArea::vertical().id_salt(("sftp_rows", side)).auto_shrink([false; 2]);
        if std::mem::take(&mut p.reveal) {
            if let Some(k) = p.cursor.as_deref().and_then(|c| vis.iter().position(|&i| p.entries[i].name == c)) {
                let (off, h) = p.view;
                let y = k as f32 * ROW_H;
                if y < off {
                    sa = sa.vertical_scroll_offset(y);
                } else if h > 0.0 && y + ROW_H > off + h {
                    sa = sa.vertical_scroll_offset(y + ROW_H - h);
                }
            }
        }
        let Pane { entries, sel, cursor, rename, .. } = p;
        let out = sa.show_rows(ui, ROW_H, vis.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in range {
                let i = vis[k];
                let e = &entries[i];
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
                let selected = sel.contains(&e.name);
                let dragged_self = cx.drag.as_ref().is_some_and(|d| d.side == side && d.names.contains(&e.name));
                let drop_here = e.is_dir && !dragged_self && cx.drag.is_some() && pointer.is_some_and(|q| r.contains(q));
                if drop_here {
                    drop_into = Some(e.name.clone());
                }
                let painter = ui.painter();
                if drop_here {
                    painter.rect_filled(r, CornerRadius::same(style::R_SM), style::accent_soft_bg());
                    painter.rect_stroke(r, CornerRadius::same(style::R_SM), Stroke::new(1.0, style::ACCENT_FG), egui::StrokeKind::Inside);
                } else if selected {
                    painter.rect_filled(r, CornerRadius::same(style::R_SM), style::accent_soft_bg());
                } else if resp.hovered() {
                    painter.rect_filled(r, CornerRadius::same(style::R_SM), style::BG_HOVER);
                }
                if cx.active && cursor.as_deref() == Some(e.name.as_str()) {
                    painter.rect_stroke(r, CornerRadius::same(style::R_SM), Stroke::new(1.0, style::ACCENT_FG.gamma_multiply(0.55)), egui::StrokeKind::Inside);
                }
                let faded = cx.cut.is_some_and(|c| c.contains(&e.name)) || dragged_self && cx.drag.is_some();
                let fade = |c: egui::Color32| if faded { c.gamma_multiply(0.45) } else { c };
                let xs = col_xs(r);
                let cy = r.center().y;
                let ir = Rect::from_center_size(pos2(xs[0] + 8.0, cy), vec2(14.0, 14.0));
                style::paint_icon(painter, ir, file_icon(&e.name, e.is_dir), fade(if e.is_dir { style::ACCENT_FG } else { style::TEXT_SECONDARY }));
                if e.link {
                    style::paint_icon(painter, Rect::from_center_size(ir.right_bottom() + vec2(0.0, -1.0), vec2(8.0, 8.0)), Icon::ArrowUpRight, fade(style::TEXT_PRIMARY));
                }
                let renaming = rename.as_ref().is_some_and(|(old, _)| *old == e.name);
                let name_w = xs[1] - xs[0] - 30.0;
                if !renaming {
                    let font = style::ui_font(style::TS_BODY);
                    painter.text(pos2(xs[0] + 24.0, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &e.name, font.clone(), name_w), font, fade(if e.hidden { style::TEXT_SECONDARY } else { style::TEXT_PRIMARY }));
                }
                let mf = style::mono(style::TS_SMALL);
                if !e.is_dir {
                    painter.text(pos2(xs[2] - 16.0, cy), egui::Align2::RIGHT_CENTER, human_size(e.size), mf.clone(), style::TEXT_TERTIARY);
                }
                if let Some(m) = e.modified {
                    painter.text(pos2(xs[2], cy), egui::Align2::LEFT_CENTER, when(m), style::ui_font(style::TS_SMALL), style::TEXT_TERTIARY);
                }
                painter.text(pos2(xs[3], cy), egui::Align2::LEFT_CENTER, e.perms.map(|m| perm_string(m, e.is_dir, e.link)).unwrap_or_else(|| "—".into()), mf, style::TEXT_TERTIARY);
                if renaming {
                    if let Some((old, text)) = rename.as_mut() {
                        let fr = Rect::from_min_max(pos2(xs[0] + 20.0, r.top() + 1.0), pos2(xs[1] - 8.0, r.bottom() - 1.0));
                        let mut cu = ui.new_child(UiBuilder::new().max_rect(fr));
                        let t = cu.add(style::field(text, "").desired_width(fr.width()).margin(vec2(6.0, 4.0)));
                        if !t.has_focus() && !t.lost_focus() {
                            t.request_focus();
                            // Select the name without its extension, like a file manager.
                            if let Some(mut st) = egui::TextEdit::load_state(cu.ctx(), t.id) {
                                let stem = if e.is_dir { text.chars().count() } else { text.rfind('.').filter(|&d| d > 0).map(|d| text[..d].chars().count()).unwrap_or(text.chars().count()) };
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
                                st.store(cu.ctx(), t.id);
                            }
                        }
                        if t.lost_focus() {
                            if cu.input(|k| k.key_pressed(Key::Enter)) {
                                acts.push(Act::Rename(side, old.clone(), text.clone()));
                            } else {
                                acts.push(Act::CancelEdit(side));
                            }
                        }
                    }
                }
                let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                if resp.double_clicked() {
                    acts.push(Act::Open(side, e.name.clone()));
                } else if resp.clicked() {
                    acts.push(Act::Click { side, name: e.name.clone(), ctrl, shift });
                } else if (resp.secondary_clicked() || resp.drag_started()) && !selected {
                    acts.push(Act::Click { side, name: e.name.clone(), ctrl: false, shift: false });
                }
                if resp.drag_started() {
                    let names = if selected { entries.iter().filter(|x| sel.contains(&x.name)).map(|x| x.name.clone()).collect() } else { vec![e.name.clone()] };
                    resp.dnd_set_drag_payload(Drag { side, names });
                }
                style::context_menu(&resp, |ui| {
                    let names: Vec<String> = if selected { entries.iter().filter(|x| sel.contains(&x.name)).map(|x| x.name.clone()).collect() } else { vec![e.name.clone()] };
                    row_menu(ui, e, names, cx, acts);
                });
            }
        });
        p.view = (out.state.clamped_offset().y, out.inner_rect.height());
    }
    if cx.os_drag {
        let msg = format!("Drop to upload to {}", p.dir);
        let painter = ui.painter_at(list);
        let font = style::sb(style::TS_BODY);
        let g = painter.layout_no_wrap(style::elide(ui, &msg, font.clone(), list.width() - 40.0), font, style::TEXT_PRIMARY);
        let r = Rect::from_center_size(list.center(), g.size() + vec2(28.0, 18.0));
        painter.rect(r, CornerRadius::same(style::R_MD), style::bg_popup(), Stroke::new(1.0, style::ACCENT_FG), egui::StrokeKind::Inside);
        painter.galley(r.min + vec2(14.0, 9.0), g, style::TEXT_PRIMARY);
    }

    // A drop from the other pane or this one.
    let released = ui.input(|i| i.pointer.any_released());
    if released && pointer.is_some_and(|q| list.contains(q)) {
        if let Some(d) = egui::DragAndDrop::take_payload::<Drag>(ui.ctx()) {
            let copy = ui.input(|i| i.modifiers.command);
            acts.push(Act::Drop { from: d.side, names: d.names.clone(), to: side, into: drop_into, abs: false, copy });
        }
    }

    // Footer: counts, the selection's size, the clipboard.
    let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - FOOT_H + 4.0), inner.max);
    let fp = ui.painter_at(foot);
    let n_sel = p.sel.len();
    let left = if n_sel > 0 {
        let bytes: u64 = p.entries.iter().filter(|e| p.sel.contains(&e.name) && !e.is_dir).map(|e| e.size).sum();
        format!("{n_sel} of {} selected · {}", vis.len(), human_size(bytes))
    } else {
        let mut s = count(vis.len(), "item");
        if hidden_n > 0 {
            s.push_str(&format!(" · {hidden_n} hidden"));
        }
        if !p.filter.trim().is_empty() {
            s.push_str(" · filtered");
        }
        s
    };
    fp.text(pos2(foot.left() + 2.0, foot.center().y), egui::Align2::LEFT_CENTER, left, style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
    if cx.can_paste {
        fp.text(pos2(foot.right() - 2.0, foot.center().y), egui::Align2::RIGHT_CENTER, "Ctrl+V pastes here", style::ui_font(style::TS_MICRO), style::TEXT_TERTIARY);
    }
}

/// The breadcrumbs, or the path as text while it is being typed.
fn crumbs_ui(ui: &mut egui::Ui, rect: Rect, p: &mut Pane, cx: &PaneCx, acts: &mut Vec<Act>) {
    let side = cx.side;
    let id = ui.scope_id().with(("path_edit", side));
    let focused = p.path_edit.is_some() && ui.ctx().memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, CornerRadius::same(style::R_SM), style::bg_input());
    ui.painter().rect_stroke(rect, CornerRadius::same(style::R_SM), Stroke::new(1.0, if focused { style::ACCENT_FG } else { style::border_default() }), egui::StrokeKind::Inside);
    let mut cu = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(4.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    cu.spacing_mut().item_spacing.x = 0.0;
    if let Some(text) = p.path_edit.as_mut() {
        let r = cu.add(egui::TextEdit::singleline(text).id(id).frame(egui::Frame::new()).font(style::mono(style::TS_SMALL)).desired_width(f32::INFINITY).margin(vec2(6.0, 6.0)));
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        if r.lost_focus() {
            if cu.input(|i| i.key_pressed(Key::Enter)) {
                acts.push(Act::Goto(side, text.clone()));
            } else {
                acts.push(Act::CancelEdit(side));
            }
        }
        return;
    }
    let crumbs = crumbs(&p.dir, side == REMOTE);
    // Keep the tail visible: drop leading segments that don't fit.
    let font = style::ui_font(style::TS_SMALL);
    let widths: Vec<f32> = crumbs.iter().map(|(l, _)| cu.painter().layout_no_wrap(l.clone(), font.clone(), style::TEXT_PRIMARY).size().x + 12.0 + 14.0).collect();
    let room = rect.width() - 40.0;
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
        // A crumb takes drops too.
        let drop = cx.drag.is_some() && !last && cu.ctx().pointer_latest_pos().is_some_and(|q| r.contains(q));
        if drop || h > 0.0 {
            cu.painter().rect_filled(r, CornerRadius::same(style::R_XS), if drop { style::accent_soft_bg() } else { style::BG_HOVER.gamma_multiply(1.5 * h) });
        }
        let col = if last { style::TEXT_PRIMARY } else { style::mix(style::TEXT_SECONDARY, style::TEXT_PRIMARY, h) };
        cu.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, col);
        if drop && cu.input(|i| i.pointer.any_released()) {
            if let Some(d) = egui::DragAndDrop::take_payload::<Drag>(cu.ctx()) {
                let copy = cu.input(|i| i.modifiers.command);
                acts.push(Act::Drop { from: d.side, names: d.names.clone(), to: side, into: Some(path.clone()), abs: true, copy });
            }
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(path).clicked() && !last {
            acts.push(Act::Goto(side, path.clone()));
        }
    }
    // Click the empty space (or the pencil) to type a path.
    let rest = cu.available_rect_before_wrap();
    let resp = cu.interact(rest, cu.scope_id().with(("crumb_rest", side)), Sense::click());
    let pr = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(12.0, 12.0));
    style::paint_icon(cu.painter(), pr, Icon::Edit, if resp.hovered() { style::TEXT_SECONDARY } else { style::TEXT_DISABLED });
    if resp.on_hover_cursor(egui::CursorIcon::Text).on_hover_text("Type a path (Ctrl+L)").clicked() && cx.connected {
        acts.push(Act::EditPath(side));
    }
}

/// Breadcrumb segments (label, path) for a folder.
fn crumbs(dir: &str, remote: bool) -> Vec<(String, String)> {
    if remote {
        let mut out = vec![("/".to_string(), "/".to_string())];
        let mut acc = String::new();
        for seg in dir.split('/').filter(|s| !s.is_empty()) {
            acc = format!("{acc}/{seg}");
            out.push((seg.to_string(), acc.clone()));
        }
        out
    } else {
        let mut out: Vec<(String, String)> = Path::new(dir)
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

/// The menu of a row (acting on `names`: the selection when the row is in it).
fn row_menu(ui: &mut egui::Ui, e: &Entry, names: Vec<String>, cx: &PaneCx, acts: &mut Vec<Act>) {
    let side = cx.side;
    let remote = side == REMOTE;
    let many = names.len() > 1;
    let ok = cx.connected;
    let item = |ui: &mut egui::Ui, icon: Icon, label: &str, key: &str, danger: bool, enabled: bool| style::menu_item_ex(ui, Some(icon), label, key, danger, enabled).clicked();
    if many {
        style::menu_header(ui, &format!("{} items", names.len()));
    }
    if e.is_dir && !many {
        if item(ui, Icon::Folder, "Open", "Enter", false, true) {
            acts.push(Act::Open(side, e.name.clone()));
        }
    } else if !many && item(ui, Icon::Edit, "Edit", "F4", false, ok) {
        acts.push(Act::Edit(side, e.name.clone()));
    }
    let (send, send_icon) = if remote { ("Download", Icon::Download) } else { ("Upload to the server", Icon::Upload) };
    if item(ui, send_icon, send, "Ctrl+Enter", false, ok) {
        acts.push(Act::Send(side, names.clone(), ops::Kind::Copy));
    }
    if item(ui, Icon::Forward, if remote { "Move to this computer" } else { "Move to the server" }, "", false, ok) {
        acts.push(Act::Send(side, names.clone(), ops::Kind::Move));
    }
    if remote && item(ui, Icon::Download, "Download to…", "", false, ok) {
        acts.push(Act::DownloadTo(names.clone()));
    }
    style::menu_separator(ui);
    if item(ui, Icon::Copy, "Copy", "Ctrl+C", false, ok) {
        acts.push(Act::Clip(side, names.clone(), false));
    }
    if item(ui, Icon::Minus, "Cut", "Ctrl+X", false, ok) {
        acts.push(Act::Clip(side, names.clone(), true));
    }
    if e.is_dir && !many && cx.can_paste && item(ui, Icon::Insert, "Paste into this folder", "", false, ok) {
        acts.push(Act::Paste(side, Some(e.name.clone())));
    }
    if item(ui, Icon::Copy, "Duplicate", "Ctrl+D", false, ok) {
        acts.push(Act::Duplicate(side, names.clone()));
    }
    if !many && item(ui, Icon::Edit, "Rename", "F2", false, ok) {
        acts.push(Act::StartRename(side, e.name.clone()));
    }
    if item(ui, Icon::ArrowUpRight, "Move to…", "", false, ok) {
        acts.push(Act::Prompt(side, names.clone(), ops::Kind::Move));
    }
    if item(ui, Icon::Copy, "Copy to…", "", false, ok) {
        acts.push(Act::Prompt(side, names.clone(), ops::Kind::Copy));
    }
    style::menu_separator(ui);
    if item(ui, Icon::Copy, if many { "Copy paths" } else { "Copy path" }, "", false, true) {
        acts.push(Act::CopyPaths(side, names.clone()));
    }
    if !remote && !many {
        if !e.is_dir && item(ui, Icon::ArrowUpRight, "Open with default app", "", false, true) {
            acts.push(Act::OpenSystem(side, e.name.clone()));
        }
        if item(ui, Icon::Folder, if cfg!(windows) { "Show in Explorer" } else { "Show in file manager" }, "", false, true) {
            acts.push(Act::Reveal(side, e.name.clone()));
        }
    }
    if item(ui, Icon::Info, if cx.has_modes { "Properties and permissions…" } else { "Properties…" }, "Alt+Enter", false, ok) {
        acts.push(Act::Props(side, names.clone()));
    }
    style::menu_separator(ui);
    if item(ui, Icon::Trash, if many { "Delete items…" } else { "Delete…" }, "Del", true, ok) {
        acts.push(Act::AskDelete(side, names));
    }
}

/// The menu for the folder itself (empty space, or the ⋯ button).
fn folder_menu(ui: &mut egui::Ui, p: &Pane, cx: &PaneCx, acts: &mut Vec<Act>) {
    let side = cx.side;
    let ok = cx.connected;
    let item = |ui: &mut egui::Ui, icon: Icon, label: &str, key: &str, enabled: bool| style::menu_item_ex(ui, Some(icon), label, key, false, enabled).clicked();
    if item(ui, Icon::Plus, "New folder", "F7", ok) {
        acts.push(Act::StartNew(side, true));
    }
    if item(ui, Icon::File, "New file", "Ctrl+N", ok) {
        acts.push(Act::StartNew(side, false));
    }
    if item(ui, Icon::Insert, "Paste", "Ctrl+V", ok && cx.can_paste) {
        acts.push(Act::Paste(side, None));
    }
    style::menu_separator(ui);
    if item(ui, Icon::Check, "Select all", "Ctrl+A", ok && !p.entries.is_empty()) {
        acts.push(Act::SelectAll(side));
    }
    if item(ui, Icon::Refresh, "Refresh", "F5", ok) {
        acts.push(Act::Refresh(side));
    }
    if item(ui, Icon::User, "Go to the home folder", "", ok) {
        acts.push(Act::Home(side));
    }
    if item(ui, Icon::Edit, "Type a path", "Ctrl+L", ok) {
        acts.push(Act::EditPath(side));
    }
    if item(ui, if cx.show_hidden { Icon::EyeOff } else { Icon::Eye }, if cx.show_hidden { "Hide hidden files" } else { "Show hidden files" }, "", true) {
        acts.push(Act::ToggleHidden);
    }
    style::menu_separator(ui);
    if side == REMOTE {
        if item(ui, Icon::Upload, "Upload files…", "", ok) {
            acts.push(Act::UploadPick(false));
        }
        if item(ui, Icon::Upload, "Upload a folder…", "", ok) {
            acts.push(Act::UploadPick(true));
        }
        if item(ui, Icon::Terminal, "Open the terminal here", "", ok) {
            acts.push(Act::Terminal(p.dir.clone()));
        }
    } else if item(ui, Icon::Folder, if cfg!(windows) { "Open in Explorer" } else { "Open in the file manager" }, "", true) {
        acts.push(Act::OpenSystem(side, String::new()));
    }
    if item(ui, Icon::Copy, "Copy the folder's path", "", true) {
        acts.push(Act::CopyPaths(side, vec![]));
    }
}

/// A tab in the strip over the files/editors; returns (clicked, close clicked).
fn tab_ui(ui: &mut egui::Ui, id: egui::Id, icon: Icon, label: &str, tip: &str, active: bool, dirty: bool, closable: bool) -> (bool, bool) {
    let font = style::sb(style::TS_SMALL);
    let g = ui.painter().layout_no_wrap(label.to_string(), font, style::TEXT_PRIMARY);
    let w = 12.0 + 14.0 + 6.0 + g.size().x + if closable { 26.0 } else { 12.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    let p = ui.painter();
    if active {
        p.rect_filled(r, CornerRadius { nw: style::R_SM, ne: style::R_SM, sw: 0, se: 0 }, style::bg_surface());
        p.hline(r.x_range().shrink(4.0), r.bottom() - 1.0, Stroke::new(2.0, style::ACCENT_FG));
    } else if resp.hovered() {
        p.rect_filled(r, CornerRadius::same(style::R_SM), style::BG_HOVER);
    }
    let col = if active { style::TEXT_PRIMARY } else { style::TEXT_SECONDARY };
    style::paint_icon(p, Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(13.0, 13.0)), icon, if active { style::ACCENT_FG } else { style::TEXT_TERTIARY });
    p.galley_with_override_text_color(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, col);
    let mut close = false;
    if closable {
        let cr = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(18.0, 18.0));
        let cresp = ui.interact(cr, id.with("close"), Sense::click());
        if cresp.hovered() {
            ui.painter().rect_filled(cr, CornerRadius::same(style::R_XS), style::BG_ACTIVE);
        }
        if dirty && !cresp.hovered() {
            ui.painter().circle_filled(cr.center(), 3.5, style::TEXT_SECONDARY);
        } else if dirty || resp.hovered() || cresp.hovered() || active {
            style::paint_icon(ui.painter(), cr.shrink(4.0), Icon::Close, if cresp.hovered() { style::TEXT_PRIMARY } else { style::TEXT_TERTIARY });
        }
        close = cresp.on_hover_text(if dirty { "Close (unsaved changes)" } else { "Close" }).clicked() || resp.middle_clicked();
    }
    (resp.clicked() && !close, close)
}

impl App {
    /// The SFTP tab: the files (two panes and a transfer strip) or an editor tab,
    /// the jobs drawer and the dialogs.
    pub fn sftp_ui(&mut self, ui: &mut egui::Ui, id: u64) {
        let ctx = ui.ctx().clone();
        let Some(f) = self.sftps.iter_mut().find(|f| f.session_id == id) else { return };
        let mut back = false;
        let mut copied: Option<String> = None;
        let mut acts: Vec<Act> = vec![];
        egui::Panel::top("sftp_bar")
            .exact_size(48.0)
            .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin::symmetric(style::PAGE_GUTTER as i8, 8)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    style::icon(ui, Icon::Folder, 16.0, style::TEXT_SECONDARY);
                    ui.label(RichText::new("SFTP").size(style::TS_TITLE).semibold().color(style::TEXT_PRIMARY));
                    ui.label(RichText::new(&f.title).font(style::mono(style::TS_SMALL)).color(style::TEXT_TERTIARY));
                    ui.add_space(style::SP_12);
                    if f.connecting || f.busy > 0 || f.panes.iter().any(|p| p.loading) {
                        ui.spinner();
                    } else {
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        style::status_dot(ui.painter(), r.center(), if f.sftp.is_some() { style::SUCCESS } else { style::TEXT_DISABLED });
                    }
                    let w = ui.available_width() - 170.0;
                    let font = style::ui_font(style::TS_SMALL);
                    ui.label(RichText::new(style::elide(ui, &f.status, font.clone(), w.max(60.0))).font(font).color(if f.status_bad { style::DANGER_FG } else { style::TEXT_SECONDARY })).on_hover_text(&f.status);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if btn(Kind::Ghost, "Back to terminal").icon(Icon::Terminal).small().ui(ui).clicked() {
                            back = true;
                        }
                    });
                });
            });
        // Tabs: the files, then one per open file.
        if !f.tabs.is_empty() {
            let mut pick: Option<Option<u64>> = None;
            let mut close = None;
            egui::Panel::top("sftp_tabs")
                .exact_size(32.0)
                .frame(egui::Frame::new().fill(style::bg_base()).inner_margin(egui::Margin { left: style::SP_12 as i8, right: style::SP_12 as i8, top: 2, bottom: 0 }))
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal().id_salt("sftp_tab_strip").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_2;
                            if tab_ui(ui, ui.scope_id().with("tab_files"), Icon::Folder, "Files", "", f.tab.is_none(), false, false).0 {
                                pick = Some(None);
                            }
                            for t in &f.tabs {
                                let tip = format!("{} on {}", t.ed.path, if t.ed.remote { f.title.as_str() } else { "this computer" });
                                let (c, x) = tab_ui(ui, ui.scope_id().with(("tab", t.id)), file_icon(t.ed.name(), false), t.ed.name(), &tip, f.tab == Some(t.id), t.ed.dirty(), true);
                                if c {
                                    pick = Some(Some(t.id));
                                }
                                if x {
                                    close = Some(t.id);
                                }
                            }
                        });
                    });
                });
            if let Some(p) = pick {
                f.tab = p;
            }
            if let Some(t) = close {
                f.try_close_tab(t);
            }
        }
        if !f.jobs.is_empty() {
            jobs_drawer(ui, f);
        }
        let mut editor_act = None;
        let mut force_save: Option<(u64, Vec<u8>)> = None;
        let mut panes_rects = [Rect::NOTHING; 2];
        if let Some(tid) = f.tab {
            let mut banner_act = 0u8; // 1 = reload, 2 = overwrite, 3 = dismiss
            if let Some((conflict_info, is_dirty)) = f.tabs.iter().find(|t| t.id == tid).and_then(|t| {
                t.conflict.as_ref().map(|c| {
                    let detail = match c.current.modified {
                        Some(m) => format!("Modified {}, {}", when(m), human_size(c.current.size)),
                        None => human_size(c.current.size),
                    };
                    (format!("This file changed on disk since you opened it ({detail})."), t.ed.dirty())
                })
            }) {
                egui::Panel::top("sftp_editor_conflict")
                    .exact_size(36.0)
                    .frame(egui::Frame::new().fill(style::warning_soft()).inner_margin(egui::Margin::symmetric(style::SP_12 as i8, 4)))
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = style::SP_8;
                            style::icon(ui, Icon::Warning, 14.0, style::WARNING);
                            ui.label(RichText::new(conflict_info).size(style::TS_SMALL).color(style::TEXT_PRIMARY));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = style::SP_4;
                                if style::icon_btn(ui, Icon::Close, "Dismiss").clicked() {
                                    banner_act = 3;
                                }
                                if btn(Kind::Danger, "Overwrite anyway").small().ui(ui).clicked() {
                                    banner_act = 2;
                                }
                                let reload = btn(Kind::Secondary, "Reload from disk").icon(Icon::Refresh).small().ui(ui);
                                if is_dirty {
                                    style::dropdown_menu(&reload, |ui| {
                                        if style::menu_item(ui, Some(Icon::Refresh), "Discard changes and reload", "", true).clicked() {
                                            banner_act = 1;
                                        }
                                    });
                                } else if reload.clicked() {
                                    banner_act = 1;
                                }
                            });
                        });
                    });
            }
            match banner_act {
                1 => {
                    if let Some(t) = f.tabs.iter_mut().find(|t| t.id == tid) {
                        t.conflict = None;
                    }
                    editor_act = Some((tid, EditorAct::Reload));
                }
                2 => {
                    if let Some(bytes) = f.resolve_conflict_overwrite(tid) {
                        force_save = Some((tid, bytes));
                    }
                }
                3 => {
                    if let Some(t) = f.tabs.iter_mut().find(|t| t.id == tid) {
                        t.conflict = None;
                    }
                }
                _ => {}
            }
            egui::CentralPanel::no_frame().frame(style::frame(style::bg_base(), 0)).show(ui, |ui| {
                if let Some(t) = f.tabs.iter_mut().find(|t| t.id == tid) {
                    if let Some(a) = t.ed.ui(ui) {
                        editor_act = Some((tid, a));
                    }
                }
            });
        } else {
            egui::CentralPanel::no_frame().frame(style::frame(style::bg_base(), style::SP_12 as i8)).show(ui, |ui| {
                let full = ui.available_rect_before_wrap();
                let mid_w = 56.0;
                let pw = ((full.width() - mid_w) / 2.0).floor();
                let left = Rect::from_min_size(full.min, vec2(pw, full.height()));
                let right = Rect::from_min_max(pos2(full.right() - pw, full.top()), full.max);
                let middle = Rect::from_min_max(pos2(left.right(), full.top()), pos2(right.left(), full.bottom()));
                panes_rects = [left, right];
                let drag = egui::DragAndDrop::payload::<Drag>(&ctx);
                let os_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
                let pointer = ctx.pointer_latest_pos();
                for (side, rect) in [(LOCAL, left), (REMOTE, right)] {
                    let clip_here = f.clip.as_ref().filter(|c| c.side == side && c.cut && c.dir == f.panes[side].dir).map(|c| c.names.clone());
                    let cx = PaneCx {
                        side,
                        title: if side == LOCAL { "This computer" } else { f.title.as_str() },
                        connected: f.fs(side).is_some(),
                        connecting: side == REMOTE && f.connecting,
                        has_modes: f.fs(side).is_some_and(|x| x.has_modes()),
                        active: f.active == side,
                        show_hidden: f.show_hidden,
                        cut: clip_here.as_deref(),
                        can_paste: f.clip.is_some(),
                        drag: drag.clone(),
                        os_drag: os_files && side == REMOTE && f.sftp.is_some(),
                    };
                    pane_ui(ui, rect, &mut f.panes[side], &cx, &mut acts);
                }
                // Transfer strip between the panes.
                let mut m = ui.new_child(UiBuilder::new().max_rect(middle).layout(egui::Layout::top_down(egui::Align::Center)));
                m.add_space((middle.height() / 2.0 - 40.0).max(0.0));
                m.spacing_mut().item_spacing.y = style::SP_8;
                let connected = f.sftp.is_some();
                let up = f.panes[LOCAL].selected();
                let down = f.panes[REMOTE].selected();
                let up_tip = if up.is_empty() { "Upload the selection to the server".to_string() } else { format!("Upload {} to {}", if up.len() == 1 { up[0].clone() } else { count(up.len(), "item") }, f.panes[REMOTE].dir) };
                let down_tip = if down.is_empty() { "Download the selection to this computer".to_string() } else { format!("Download {} to {}", if down.len() == 1 { down[0].clone() } else { count(down.len(), "item") }, f.panes[LOCAL].dir) };
                if btn(Kind::Secondary, "").icon(Icon::ChevronRight).enabled(connected && !up.is_empty()).tip(&up_tip).ui(&mut m).clicked() {
                    acts.push(Act::Send(LOCAL, up, ops::Kind::Copy));
                }
                if btn(Kind::Secondary, "").icon(Icon::ChevronLeft).enabled(connected && !down.is_empty()).tip(&down_tip).ui(&mut m).clicked() {
                    acts.push(Act::Send(REMOTE, down, ops::Kind::Copy));
                }
                ui.allocate_rect(full, Sense::hover());
                // What is being dragged, by the pointer.
                if let (Some(d), Some(q)) = (drag.as_ref(), pointer) {
                    let over = [LOCAL, REMOTE].into_iter().find(|&s| panes_rects[s].contains(q));
                    let copy = ctx.input(|i| i.modifiers.command);
                    let what = if d.names.len() == 1 { d.names[0].clone() } else { count(d.names.len(), "item") };
                    let text = match over {
                        Some(s) if s != d.side => format!("{} {what}", if s == REMOTE { "Upload" } else { "Download" }),
                        Some(_) if copy => format!("Copy {what}"),
                        Some(_) => format!("Move {what}  (Ctrl copies)"),
                        None => what,
                    };
                    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("sftp_drag")));
                    let g = painter.layout_no_wrap(text, style::ui_font(style::TS_SMALL), style::TEXT_PRIMARY);
                    let r = Rect::from_min_size(q + vec2(14.0, 10.0), g.size() + vec2(16.0, 10.0));
                    painter.rect(r, CornerRadius::same(style::R_SM), style::bg_popup(), style::stroke_default(), egui::StrokeKind::Inside);
                    painter.galley(r.min + vec2(8.0, 5.0), g, style::TEXT_PRIMARY);
                }
            });
            // Files dropped from the desktop upload into the server's folder (the pointer
            // isn't tracked during an OS drag, so there is one target).
            let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|d| d.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
            if !dropped.is_empty() {
                acts.push(Act::DropFiles(REMOTE, dropped));
            }
        }
        let modal = f.confirm_delete.is_some() || f.props.is_some() || f.prompt.is_some() || f.confirm_close.is_some() || f.jobs.iter().any(|j| matches!(j.state, JobState::Asking(_)));
        let typing = ctx.memory(|m| m.focused().is_some());
        if f.tab.is_none() && !typing && !modal && !f.panes.iter().any(|p| p.rename.is_some() || p.new_item.is_some() || p.path_edit.is_some()) {
            f.keys(&ctx, &mut acts);
        }
        for a in acts {
            f.apply(a, &ctx, &mut copied);
        }
        if let Some((tid, bytes)) = force_save {
            f.save_tab_inner(tid, bytes, true, &ctx);
        } else {
            match editor_act {
                Some((tid, EditorAct::Save(bytes))) => f.save_tab(tid, bytes, &ctx),
                Some((tid, EditorAct::Reload)) => f.reload_tab(tid, &ctx),
                None => {}
            }
        }
        conflict_dialog(&ctx, f);
        delete_dialog(&ctx, f);
        props_dialog(&ctx, f);
        prompt_dialog(&ctx, f);
        close_dialog(&ctx, f);
        if f.jobs.iter().any(|j| j.state == JobState::Running) {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let cd = f.cd.take();
        if let Some(p) = copied {
            let many = p.contains('\n');
            ctx.copy_text(p);
            self.toast(&ctx, if many { "Copied the paths" } else { "Copied the path" });
        }
        if let Some(dir) = cd {
            self.run_command(id, &cd_command(&dir));
            self.active = Active::Session(id);
        } else if back {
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
                    style::heading(ui, "SFTP", "Browse, edit, upload and download files on your servers.");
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
            self.open_sftp_for_host(h, &ctx);
        }
    }

    /// `--demo sftp` / `sftp-editor` / `sftp-review`: an SFTP tab with sample data.
    pub fn open_demo_sftp(&mut self, editor: bool, review: bool) {
        let title = self.vault.hosts.first().map(|h| h.title()).unwrap_or_else(|| "web-01".into());
        let id = 9_000;
        self.sftps.push(SftpView::demo(id, title, editor, review));
        self.active = Active::Sftp(id);
    }
}

fn modal(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) -> bool {
    egui::Modal::new(egui::Id::unique(id))
        .frame(style::dialog_frame())
        .backdrop_color(style::BG_BACKDROP)
        .show(ctx, |ui| {
            ui.set_width(width);
            add(ui);
        })
        .should_close()
}

fn dialog_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(style::TS_TITLE).semibold().color(style::TEXT_PRIMARY));
    ui.add_space(style::SP_8);
}

fn dialog_text(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(style::TEXT_SECONDARY)).wrap());
}

/// A few names, then "and N more".
fn name_list(names: &[String]) -> String {
    let mut s = names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 5 {
        s.push_str(&format!(" and {} more", names.len() - 5));
    }
    s
}

/// "These names already exist": Replace / Keep both / Skip / Cancel.
fn conflict_dialog(ctx: &egui::Context, f: &mut SftpView) {
    let Some(j) = f.jobs.iter_mut().find(|j| matches!(j.state, JobState::Asking(_))) else { return };
    let JobState::Asking(names) = j.state.clone() else { return };
    let dst = j.spec.dst_dir.clone();
    let mut answer: Option<Option<Policy>> = None;
    let closed = modal(ctx, "sftp_conflict", 420.0, |ui| {
        dialog_title(ui, &if names.len() == 1 { format!("{} already exists", names[0]) } else { format!("{} items already exist", names.len()) });
        dialog_text(ui, &format!("In {dst}: {}.", name_list(&names)));
        ui.add_space(style::SP_4);
        ui.label(RichText::new("Replace overwrites files and merges folders. Keep both gives the new ones numbered names.").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
        ui.add_space(style::SP_20);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if btn(Kind::Danger, "Replace").ui(ui).clicked() {
                answer = Some(Some(Policy::Replace));
            }
            if btn(Kind::Secondary, "Keep both").ui(ui).clicked() {
                answer = Some(Some(Policy::KeepBoth));
            }
            if btn(Kind::Secondary, "Skip these").ui(ui).clicked() {
                answer = Some(Some(Policy::Skip));
            }
            if btn(Kind::Ghost, "Cancel").ui(ui).clicked() {
                answer = Some(None);
            }
        });
    });
    if closed && answer.is_none() {
        answer = Some(None);
    }
    if let Some(a) = answer {
        j.state = JobState::Running;
        let tx = j.answer.take();
        if let (Some(tx), Some(p)) = (tx, a) {
            let _ = tx.send(p);
        }
        // A dropped sender cancels the job.
    }
}

fn delete_dialog(ctx: &egui::Context, f: &mut SftpView) {
    let Some((side, names)) = f.confirm_delete.clone() else { return };
    let dirs = names.iter().filter(|n| f.panes[side].entry(n).is_some_and(|e| e.is_dir && !e.link)).count();
    let mut answer = None;
    let where_ = f.side_name(side).to_string();
    let closed = modal(ctx, "sftp_confirm_delete", 400.0, |ui| {
        dialog_title(ui, &if names.len() == 1 { format!("Delete {}?", names[0]) } else { format!("Delete {} items?", names.len()) });
        let mut text = if names.len() > 1 { format!("{}. ", name_list(&names)) } else { String::new() };
        text.push_str(&format!("They will be removed from {where_}"));
        if dirs > 0 {
            text.push_str(", folders with everything in them");
        }
        text.push_str(". This can't be undone.");
        dialog_text(ui, &text);
        ui.add_space(style::SP_20);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if btn(Kind::Danger, "Delete").ui(ui).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(true);
            }
            if btn(Kind::Secondary, "Cancel").ui(ui).clicked() {
                answer = Some(false);
            }
        });
    });
    if closed && answer.is_none() {
        answer = Some(false);
    }
    if let Some(yes) = answer {
        f.confirm_delete = None;
        if yes {
            if let Some(fs) = f.fs(side) {
                let paths = f.paths(side, &names);
                f.start_job(Spec { kind: ops::Kind::Delete, src: fs.clone(), paths, dst: fs, dst_dir: String::new() }, false, ctx);
            }
        }
    }
}

fn props_dialog(ctx: &egui::Context, f: &mut SftpView) {
    let Some(p) = f.props.as_mut() else { return };
    let side = p.side;
    let pane = &f.panes[side];
    let entries: Vec<Entry> = p.names.iter().filter_map(|n| pane.entry(n).cloned()).collect();
    let Some(first) = entries.first().cloned() else {
        f.props = None;
        return;
    };
    let fs = if side == LOCAL { Some(Fs::Local) } else { f.sftp.clone().map(Fs::Remote) };
    let has_modes = fs.as_ref().is_some_and(|x| x.has_modes()) && p.orig.is_some();
    let many = entries.len() > 1;
    let mut close = false;
    let mut apply = false;
    let mut measure = false;
    let closed = modal(ctx, "sftp_props", 440.0, |ui| {
        dialog_title(ui, &if many { format!("{} items", entries.len()) } else { first.name.clone() });
        let row = |ui: &mut egui::Ui, k: &str, v: &str| {
            ui.horizontal(|ui| {
                ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new(k).size(style::TS_SMALL).color(style::TEXT_TERTIARY)));
                ui.add(egui::Label::new(RichText::new(v).size(style::TS_SMALL).color(style::TEXT_PRIMARY)).wrap());
            });
        };
        row(ui, "Location", &p.dir);
        if !many {
            let kind = match (first.is_dir, first.link) {
                (true, true) => "Link to a folder",
                (false, true) => "Link to a file",
                (true, false) => "Folder",
                (false, false) => "File",
            };
            row(ui, "Type", kind);
            if let Some(m) = first.modified {
                row(ui, "Modified", &datetime(m));
            }
            if let Some(o) = &first.owner {
                row(ui, "Owner", o);
            }
        }
        let any_dir = entries.iter().any(|e| e.is_dir);
        let files: u64 = entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
        ui.horizontal(|ui| {
            ui.add_sized([96.0, 18.0], egui::Label::new(RichText::new("Size").size(style::TS_SMALL).color(style::TEXT_TERTIARY)));
            let text = match &p.size {
                Some(Ok((nf, nd, b))) => format!("{} · {} in {}", human_size(*b), count(*nf as usize, "file"), count(*nd as usize, "folder")),
                Some(Err(e)) => e.clone(),
                None if any_dir => if files > 0 { format!("{} in files, folders not counted", human_size(files)) } else { "—".into() },
                None => human_size(files),
            };
            ui.label(RichText::new(text).size(style::TS_SMALL).color(style::TEXT_PRIMARY));
            if any_dir && p.size.is_none() {
                if p.measuring.is_some() {
                    ui.spinner();
                } else if btn(Kind::Ghost, "Calculate").small().ui(ui).clicked() {
                    measure = true;
                }
            }
        });
        if has_modes {
            ui.add_space(style::SP_12);
            style::section_title(ui, "Permissions");
            ui.add_space(style::SP_4);
            let mut mode = p.mode;
            egui::Grid::new("sftp_perm_grid").spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                ui.label("");
                for h in ["Read", "Write", "Run"] {
                    ui.label(RichText::new(h).size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                }
                ui.end_row();
                for (who, shift) in [("Owner", 6), ("Group", 3), ("Others", 0)] {
                    ui.label(RichText::new(who).size(style::TS_SMALL).color(style::TEXT_SECONDARY));
                    for bit in [4u32, 2, 1] {
                        let mask = bit << shift;
                        let mut on = mode & mask != 0;
                        if ui.checkbox(&mut on, "").changed() {
                            mode = if on { mode | mask } else { mode & !mask };
                        }
                    }
                    ui.end_row();
                }
            });
            if mode != p.mode {
                p.mode = mode;
                p.octal = format!("{mode:o}");
            }
            ui.add_space(style::SP_8);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Octal").size(style::TS_SMALL).color(style::TEXT_TERTIARY));
                let r = ui.add_sized([70.0, style::H_CONTROL], style::field_mono(&mut p.octal, "644"));
                if r.changed() {
                    if let Ok(m) = u32::from_str_radix(p.octal.trim(), 8) {
                        if m <= 0o7777 {
                            p.mode = m;
                        }
                    }
                }
                ui.label(RichText::new(perm_string(p.mode, first.is_dir, false)).font(style::mono(style::TS_SMALL)).color(style::TEXT_SECONDARY));
            });
            if many {
                ui.label(RichText::new(format!("Applies to all {} items (not to what is inside folders).", entries.len())).size(style::TS_MICRO).color(style::TEXT_TERTIARY));
            }
        }
        ui.add_space(style::SP_20);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if has_modes && btn(Kind::Primary, "Apply").enabled(Some(p.mode) != p.orig || many).ui(ui).clicked() {
                apply = true;
            }
            if btn(Kind::Secondary, "Close").ui(ui).clicked() {
                close = true;
            }
        });
    });
    if measure {
        if let Some(fs) = fs.clone() {
            let token = f.next_id + 1;
            f.next_id = token;
            let paths: Vec<String> = p.names.iter().map(|n| fs.join(&p.dir, n)).collect();
            p.measuring = Some(token);
            let (tx, c) = (f.tx.clone(), ctx.clone());
            runtime().spawn(async move {
                let r = ops::measure(fs, paths).await.map_err(|e| format!("{e:#}"));
                let _ = tx.send(SftpEvent::Measured(token, r));
                c.request_repaint();
            });
        }
    }
    if apply {
        if let Some(fs) = fs {
            let mode = p.mode;
            let paths: Vec<String> = p.names.iter().map(|n| fs.join(&p.dir, n)).collect();
            let label = format!("Setting permissions to {mode:o}…");
            f.props = None;
            f.run(ctx, label, [side == LOCAL, side == REMOTE], None, async move {
                for path in &paths {
                    fs.set_mode(path, mode).await.map_err(|e| anyhow::anyhow!("Could not change {path}: {e}"))?;
                }
                Ok(format!("Permissions set to {mode:o} ({})", &perm_string(mode, false, false)[1..]))
            });
            return;
        }
    }
    if close || closed {
        f.props = None;
    }
}

fn prompt_dialog(ctx: &egui::Context, f: &mut SftpView) {
    let Some(p) = f.prompt.as_mut() else { return };
    let mut go = false;
    let mut cancel = false;
    let verb = if p.kind == ops::Kind::Move { "Move" } else { "Copy" };
    let what = if p.names.len() == 1 { p.names[0].clone() } else { count(p.names.len(), "item") };
    let side_name = if p.side == LOCAL { "this computer".to_string() } else { f.title.clone() };
    let closed = modal(ctx, "sftp_prompt", 440.0, |ui| {
        dialog_title(ui, &format!("{verb} {what} to…"));
        dialog_text(ui, &format!("A folder on {side_name}. It must exist already."));
        ui.add_space(style::SP_8);
        let r = ui.add(style::field_mono(&mut p.path, "/path/to/folder").desired_width(f32::INFINITY));
        if !r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            go = true;
        }
        ui.add_space(style::SP_20);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if btn(Kind::Primary, verb).ui(ui).clicked() {
                go = true;
            }
            if btn(Kind::Secondary, "Cancel").ui(ui).clicked() {
                cancel = true;
            }
        });
    });
    if go {
        let PathPrompt { side, names, kind, path } = f.prompt.take().unwrap();
        let path = path.trim().to_string();
        let dir = &f.panes[side].dir;
        // "~" is home; a relative path starts in the folder shown.
        let path = match path.strip_prefix('~') {
            Some(rest) if !f.home[side].is_empty() => format!("{}{rest}", f.home[side]),
            _ if path.is_empty() => path,
            _ if side == REMOTE && !path.starts_with('/') => format!("{}/{path}", dir.trim_end_matches('/')),
            _ if side == LOCAL && Path::new(&path).is_relative() => Path::new(dir).join(&path).to_string_lossy().into_owned(),
            _ => path,
        };
        if !path.is_empty() {
            f.transfer(kind, side, &names, side, path, false, ctx);
        }
    } else if cancel || closed {
        f.prompt = None;
    }
}

fn close_dialog(ctx: &egui::Context, f: &mut SftpView) {
    let Some(id) = f.confirm_close else { return };
    let Some(name) = f.tabs.iter().find(|t| t.id == id).map(|t| t.ed.name().to_string()) else {
        f.confirm_close = None;
        return;
    };
    let mut answer = None;
    let closed = modal(ctx, "sftp_close_tab", 400.0, |ui| {
        dialog_title(ui, &format!("Save changes to {name}?"));
        dialog_text(ui, "Your changes are lost if you close without saving.");
        ui.add_space(style::SP_20);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if btn(Kind::Primary, "Save").ui(ui).clicked() {
                answer = Some(1);
            }
            if btn(Kind::Secondary, "Don't save").ui(ui).clicked() {
                answer = Some(2);
            }
            if btn(Kind::Ghost, "Cancel").ui(ui).clicked() {
                answer = Some(0);
            }
        });
    });
    if closed && answer.is_none() {
        answer = Some(0);
    }
    match answer {
        Some(1) => {
            f.confirm_close = None;
            let bytes = f.tabs.iter_mut().find(|t| t.id == id).and_then(|t| {
                t.close_after_save = true;
                t.ed.request_save()
            });
            // None: already saving, and it closes when that finishes.
            if let Some(b) = bytes {
                f.save_tab(id, b, ctx);
            }
        }
        Some(2) => {
            f.confirm_close = None;
            f.close_tab(id);
        }
        Some(_) => f.confirm_close = None,
        None => {}
    }
}

/// The jobs drawer at the bottom of the SFTP tab.
fn jobs_drawer(ui: &mut egui::Ui, f: &mut SftpView) {
    let mut clear = false;
    let mut cancel: Option<u64> = None;
    let mut retry: Option<u64> = None;
    const JOB_H: f32 = 38.0;
    // Sized to the rows (up to four, then it scrolls).
    let height = 8.0 + style::H_CONTROL + style::SP_4 + f.jobs.len().min(4) as f32 * JOB_H + 10.0;
    egui::Panel::bottom("sftp_transfers")
        .exact_size(height)
        .frame(egui::Frame::new().fill(style::bg_surface()).inner_margin(egui::Margin { left: style::PAGE_GUTTER as i8, right: style::PAGE_GUTTER as i8, top: 8, bottom: 10 }))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = style::SP_4;
            let running = f.jobs.iter().filter(|j| matches!(j.state, JobState::Running | JobState::Asking(_))).count();
            ui.horizontal(|ui| {
                ui.set_height(style::H_CONTROL);
                ui.label(RichText::new("TRANSFERS").size(style::TS_MICRO).medium().extra_letter_spacing(0.6).color(style::TEXT_TERTIARY));
                if running > 0 {
                    ui.label(RichText::new(format!("{running} running")).size(style::TS_MICRO).color(style::TEXT_SECONDARY));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if f.jobs.len() > running && btn(Kind::Ghost, "Clear finished").small().ui(ui).clicked() {
                        clear = true;
                    }
                });
            });
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for j in f.jobs.iter().rev() {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), JOB_H), Sense::hover());
                    let p = ui.painter();
                    let cy = r.center().y;
                    let pr = &j.prog;
                    let delete = j.spec.kind == ops::Kind::Delete;
                    let (done, total) = if delete { (pr.files.load(Ordering::Relaxed), pr.files_total.load(Ordering::Relaxed)) } else { (pr.bytes.load(Ordering::Relaxed), pr.bytes_total.load(Ordering::Relaxed)) };
                    let (files, files_total) = (pr.files.load(Ordering::Relaxed), pr.files_total.load(Ordering::Relaxed));
                    let finished = matches!(j.state, JobState::Done(_));
                    let frac = if finished {
                        1.0
                    } else if total == 0 {
                        0.0
                    } else {
                        done.min(total) as f32 / total as f32
                    };
                    let (col, icon_col) = match &j.state {
                        JobState::Running | JobState::Asking(_) => (style::ACCENT_FILL, style::TEXT_SECONDARY),
                        JobState::Done(_) => (style::SUCCESS_FILL, style::SUCCESS),
                        JobState::Failed(_) => (style::DANGER_FILL, style::DANGER_FG),
                        JobState::Cancelled => (style::TEXT_DISABLED, style::TEXT_TERTIARY),
                    };
                    style::paint_icon(p, Rect::from_center_size(pos2(r.left() + 8.0, cy), vec2(14.0, 14.0)), j.icon, icon_col);
                    let name_w = (r.width() * 0.28).max(140.0);
                    let nf = style::ui_font(style::TS_BODY);
                    p.text(pos2(r.left() + 26.0, cy - 7.0), egui::Align2::LEFT_CENTER, style::elide(ui, &j.title, nf.clone(), name_w - 34.0), nf, style::TEXT_PRIMARY);
                    let verb = if matches!(j.state, JobState::Done(_)) { j.done_verb } else { j.verb };
                    let sub = if delete { verb.to_string() } else { format!("{verb} → {}", j.spec.dst_dir) };
                    let sf = style::ui_font(style::TS_MICRO);
                    p.text(pos2(r.left() + 26.0, cy + 8.0), egui::Align2::LEFT_CENTER, style::elide(ui, &sub, sf.clone(), name_w - 34.0), sf, style::TEXT_TERTIARY);
                    let bar_x = r.left() + name_w;
                    let bar_w = (r.width() * 0.34).max(120.0);
                    let track = Rect::from_min_size(pos2(bar_x, cy - 2.0), vec2(bar_w, 4.0));
                    p.rect_filled(track, CornerRadius::same(2), style::border_default());
                    p.rect_filled(Rect::from_min_size(track.min, vec2(bar_w * frac, 4.0)), CornerRadius::same(2), col);
                    let secs = if j.state == JobState::Running { j.started.elapsed().as_secs_f32() } else { j.secs };
                    let info = match &j.state {
                        JobState::Running if total == 0 => "Preparing…".to_string(),
                        JobState::Running if delete => format!("{done} of {}", count(total as usize, "item")),
                        JobState::Running => {
                            let rate = if secs > 0.5 { done as f32 / secs } else { 0.0 };
                            let mut s = format!("{} of {}", human_size(done), human_size(total));
                            if rate > 0.0 {
                                s.push_str(&format!(" · {}/s", human_size(rate as u64)));
                                let left = (total.saturating_sub(done)) as f32 / rate;
                                if left >= 1.0 {
                                    s.push_str(&format!(" · {} left", short_secs(left)));
                                }
                            }
                            if files_total > 1 {
                                s.push_str(&format!(" · file {} of {files_total}", (files + 1).min(files_total)));
                            }
                            s
                        }
                        JobState::Asking(_) => "Waiting for your answer".into(),
                        JobState::Done(m) => format!("{m} · {}", short_secs(j.secs)),
                        JobState::Failed(e) => e.clone(),
                        JobState::Cancelled => "Cancelled".into(),
                    };
                    let info_x = bar_x + bar_w + 16.0;
                    let info_w = r.right() - info_x - 44.0;
                    let ifont = style::ui_font(style::TS_SMALL);
                    let icol = if matches!(j.state, JobState::Failed(_)) { style::DANGER_FG } else { style::TEXT_TERTIARY };
                    p.text(pos2(info_x, cy), egui::Align2::LEFT_CENTER, style::elide(ui, &info, ifont.clone(), info_w.max(40.0)), ifont, icol);
                    let resp = ui.interact(r, ui.scope_id().with(("job_row", j.id)), Sense::hover());
                    if let JobState::Failed(e) = &j.state {
                        resp.on_hover_text(e);
                    } else if j.state == JobState::Running {
                        if let Ok(c) = pr.current.lock() {
                            if !c.is_empty() {
                                resp.on_hover_text(c.as_str());
                            }
                        }
                    }
                    let br = Rect::from_center_size(pos2(r.right() - 14.0, cy), vec2(28.0, 28.0));
                    let mut cu = ui.new_child(UiBuilder::new().max_rect(br));
                    let button = match j.state {
                        JobState::Running => Some((Icon::Close, "Cancel", &mut cancel)),
                        JobState::Failed(_) | JobState::Cancelled => Some((Icon::Refresh, "Try again", &mut retry)),
                        _ => None,
                    };
                    if let Some((icon, tip, slot)) = button {
                        if style::icon_btn(&mut cu, icon, tip).clicked() {
                            *slot = Some(j.id);
                        }
                    }
                }
            });
        });
    if clear {
        f.jobs.retain(|j| matches!(j.state, JobState::Running | JobState::Asking(_)));
    }
    if let Some(id) = cancel {
        if let Some(j) = f.jobs.iter().find(|j| j.id == id) {
            j.prog.cancel();
        }
    }
    if let Some(id) = retry {
        if let Some(k) = f.jobs.iter().position(|j| j.id == id) {
            let j = f.jobs.remove(k);
            let ctx = ui.ctx().clone();
            f.start_job(j.spec, j.clears_clip, &ctx);
        }
    }
}

/// "45 s", "3 min", "1 h 5 min".
fn short_secs(s: f32) -> String {
    let s = s.round() as u64;
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min", (s + 30) / 60),
        _ => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: u64) -> Entry {
        Entry { name: name.into(), is_dir, link: false, hidden: name.starts_with('.'), size, modified: None, perms: None, owner: None }
    }

    #[test]
    fn sorting_keeps_folders_first() {
        let mut p = Pane::new("/".into());
        p.entries = vec![entry("b.txt", false, 5), entry("Zeta", true, 0), entry("a.txt", false, 50), entry("alpha", true, 0)];
        p.sort_entries();
        let names: Vec<_> = p.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Zeta", "a.txt", "b.txt"]);
        p.sort = (1, false);
        p.sort_entries();
        let names: Vec<_> = p.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Zeta", "alpha", "a.txt", "b.txt"]);
    }

    #[test]
    fn filter_hidden_and_range_selection() {
        let mut p = Pane::new("/".into());
        p.entries = vec![entry(".env", false, 1), entry("app.log", false, 1), entry("bin", true, 0), entry("config.toml", false, 1), entry("data.log", false, 1)];
        p.sort_entries();
        assert_eq!(p.visible(false).len(), 4);
        p.filter = "LOG".into();
        let vis = p.visible(true);
        assert_eq!(vis.iter().map(|&i| p.entries[i].name.as_str()).collect::<Vec<_>>(), ["app.log", "data.log"]);
        p.filter.clear();
        let vis = p.visible(true);
        p.select_only("app.log");
        move_cursor(&mut p, &vis, 3, true);
        // Folders first, then .env, app.log, config.toml, data.log; extending from app.log.
        assert_eq!(p.selected(), ["app.log", "config.toml"]);
        move_cursor(&mut p, &vis, 4, true);
        assert_eq!(p.selected(), ["app.log", "config.toml", "data.log"]);
        move_cursor(&mut p, &vis, 0, true);
        assert_eq!(p.selected(), ["bin", ".env", "app.log"], "the range pivots on the anchor");
    }

    #[test]
    fn dates_and_names() {
        assert_eq!(datetime(1_766_152_800), "2025-12-19 14:00 UTC");
        assert_eq!(perm_string(0o755, true, false), "drwxr-xr-x");
        assert_eq!(perm_string(0o777, false, true), "lrwxrwxrwx");
        assert!(looks_binary_name("release.TAR.GZ"));
        assert!(!looks_binary_name("nginx.conf") && !looks_binary_name("Makefile"));
        assert!(valid_name("a/b").is_err() && valid_name("..").is_err() && valid_name("ok.txt").is_ok());
        assert_eq!(crumbs("/var/log", true), [("/".to_string(), "/".to_string()), ("var".into(), "/var".into()), ("log".into(), "/var/log".into())]);
    }

    #[test]
    fn case_sensitive_remote_rename_and_cd_quoting() {
        let dir = std::env::temp_dir().join(format!("termai-sftp-ren-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("foo");
        let f2 = dir.join("bar");
        std::fs::write(&f1, "a").unwrap();
        std::fs::write(&f2, "b").unwrap();
        let (s1, s2) = (f1.to_string_lossy().into_owned(), f2.to_string_lossy().into_owned());

        // Remote Linux SFTP must NEVER treat `foo` -> `Foo` as a non-collision.
        assert!(!rename_collision_ignored(true, &s1, &s1, "foo", "Foo"));
        // Distinct names are never ignored.
        assert!(!rename_collision_ignored(false, &s1, &s2, "foo", "bar"));
        // Local same-inode case-only rename (`foo` -> `Foo`) is allowed on Windows and
        // case-insensitive Unix filesystems (e.g. macOS APFS).
        assert!(rename_collision_ignored(false, &s1, &s1, "foo", "Foo"));
        // On Unix, two distinct inodes are never treated as the same file even if names differ only by case.
        #[cfg(unix)]
        assert!(!rename_collision_ignored(false, &s1, &s2, "foo", "Foo"));
        let _ = std::fs::remove_dir_all(&dir);

        // POSIX paths (including Linux filenames containing backslashes or colons)
        assert_eq!(cd_command("/var/log"), "cd /var/log");
        assert_eq!(cd_command("/var/log/my app"), "cd '/var/log/my app'");
        assert_eq!(cd_command(r"/srv/a\b"), r"cd '/srv/a\b'");
        assert_eq!(cd_command(r"/home/me/foo\bar baz"), r"cd '/home/me/foo\bar baz'");
        assert_eq!(cd_command("/a:b"), "cd /a:b");
        // Windows remote paths (OpenSSH SFTP `/C:/...`, `C:\...`, UNC)
        assert_eq!(cd_command(r"C:\Users\Matt"), r"cd C:\Users\Matt");
        assert_eq!(cd_command(r"C:\Program Files\App"), r#"cd "C:\Program Files\App""#);
        assert_eq!(cd_command("/C:/Program Files/App"), r#"cd "C:\Program Files\App""#);
        assert_eq!(cd_command(r"\\server\my share"), r#"cd "\\server\my share""#);
    }

    #[test]
    fn save_conflict_overwrite_and_reload_flow() {
        let mut v = SftpView::demo(1, "web-01".into(), true, false);
        let ctx = egui::Context::default();
        let tid = v.tab.unwrap();
        let tab_idx = v.tabs.iter().position(|t| t.id == tid).unwrap();
        assert!(v.tabs[tab_idx].ed.dirty());

        // 1. Arm a save, then deliver a SaveConflict from the background worker.
        let bytes1 = v.tabs[tab_idx].ed.request_save().unwrap();
        assert!(!bytes1.is_empty());
        let external = FileStamp { modified: Some(2_000_000_000), size: 999 };
        let _ = v.tx.send(SftpEvent::SaveConflict { id: tid, current: external });
        v.poll(&ctx);
        assert!(v.tabs[tab_idx].conflict.is_some());
        assert!(v.tabs[tab_idx].ed.dirty());

        // 2. "Overwrite anyway" while dirty clears conflict, re-arms saving, and returns current bytes.
        let force_bytes = v.resolve_conflict_overwrite(tid).expect("dirty tab must produce bytes to force-save");
        assert!(v.tabs[tab_idx].conflict.is_none());
        let saved_stamp = FileStamp { modified: Some(2_000_000_005), size: force_bytes.len() as u64 };
        let _ = v.tx.send(SftpEvent::Saved(tid, Ok(Some(saved_stamp))));
        v.poll(&ctx);
        assert!(!v.tabs[tab_idx].ed.dirty(), "Saved must update editor baseline");
        assert_eq!(v.tabs[tab_idx].stamp, Some(saved_stamp));

        // 3. "Overwrite anyway" after the tab became clean must NOT write stale bytes.
        let _ = v.tx.send(SftpEvent::SaveConflict { id: tid, current: external });
        v.poll(&ctx);
        assert!(v.tabs[tab_idx].conflict.is_some());
        assert!(v.resolve_conflict_overwrite(tid).is_none(), "clean tab must not write stale bytes");
        assert!(v.tabs[tab_idx].conflict.is_none());

        // 4. Reload after a conflict on a dirty tab updates baseline, clears conflict,
        // and preserves the pre-reload edits on the undo stack for Ctrl+Z recovery.
        v.tabs[tab_idx].ed.set_text("my unsaved edits");
        assert!(v.tabs[tab_idx].ed.dirty());
        let _ = v.tx.send(SftpEvent::SaveConflict { id: tid, current: external });
        v.poll(&ctx);
        assert!(v.tabs[tab_idx].conflict.is_some());
        let _ = v.tx.send(SftpEvent::Reloaded(tid, Some(external), Ok(b"fresh from disk".to_vec())));
        v.poll(&ctx);
        assert!(v.tabs[tab_idx].conflict.is_none());
        assert_eq!(v.tabs[tab_idx].stamp, Some(external));
        assert!(!v.tabs[tab_idx].ed.dirty());
        assert!(v.tabs[tab_idx].ed.undo(), "undo after dirty reload must recover unsaved edits");
        assert!(v.tabs[tab_idx].ed.dirty());
    }

    #[test]
    fn rebind_dirty_tabs_and_cancel_all_jobs() {
        let mut v = SftpView::demo(1, "web-01".into(), true, false);
        assert!(v.has_dirty_tabs());
        let saved_dir = v.panes[REMOTE].dir.clone();
        let tab_count = v.tabs.len();

        let slot = Arc::new(Mutex::new(None));
        v.rebind_session(42, slot);
        assert_eq!(v.session_id, 42);
        assert!(v.connecting);
        assert!(v.has_dirty_tabs());
        assert_eq!(v.tabs.len(), tab_count);
        assert_eq!(v.panes[REMOTE].dir, saved_dir);
        // Running job must be cancelled immediately.
        assert!(v.jobs[0].prog.is_cancelled());
    }

    #[test]
    fn opening_guard_prevents_duplicate_tabs() {
        let mut v = SftpView::demo(1, "web-01".into(), false, false);
        let key = (REMOTE, "/etc/hosts".to_string());
        assert!(v.opening.insert(key.clone()));
        assert!(!v.opening.insert(key.clone()), "second double-click while opening must be deduplicated");
        // Delivering Opened twice should still produce only one tab.
        let _ = v.tx.send(SftpEvent::Opened { side: REMOTE, path: "/etc/hosts".into(), stamp: None, result: Ok(b"127.0.0.1 localhost\n".to_vec()) });
        let _ = v.tx.send(SftpEvent::Opened { side: REMOTE, path: "/etc/hosts".into(), stamp: None, result: Ok(b"127.0.0.1 localhost\n".to_vec()) });
        let ctx = egui::Context::default();
        v.poll(&ctx);
        assert!(!v.opening.contains(&key));
        assert_eq!(v.tabs.iter().filter(|t| t.ed.path == "/etc/hosts").count(), 1);
    }
}
