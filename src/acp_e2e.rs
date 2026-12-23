//! Coding agents end to end: the real agents on this PC, driven through a whole `App`
//! without a window, in an SSH session (a small server in this process that runs bash in
//! a PTY, with a `sudo` that asks for a password) or in a local shell. They use the
//! person's own sign-in and send real prompts, so they only run when asked:
//!
//!   AGENT=claude-code|codex|antigravity SCENE=sudo|busy|ssh|shell|menu|ask
//!   cargo test acp_e2e::real_agent -- --ignored --nocapture
//!
//! AUTONOMY (default full), MODEL, LOCAL_SHELL and TERMAI_E2E_BRIDGE_DELAY (seconds TermAI's
//! tools take to start) are optional. Agents that use the bridge
//! (Codex, Antigravity) need `cargo build` first: they start target/debug/termai.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, PtySize};
use russh::server::{self, Msg, Session as SshSession};
use russh::{Channel, ChannelId};

use crate::app::{App, ItemKind, Session, Status};
use crate::cred_app::CredAct;
use crate::credentials::Secret;
use crate::session::runtime;

const PASSWORD: &str = "hunter2-e2e";

/// Picks the best Windows `bash.exe` from a PATH lookup and standard Git for Windows paths,
/// preferring Git Bash over WSL's `System32\bash.exe` (which rejects Windows `--rcfile` paths).
fn pick_windows_bash(from_path: Option<PathBuf>, git_candidates: Vec<PathBuf>, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let mut candidates = git_candidates;
    if let Some(p) = from_path {
        let is_wsl = p.to_string_lossy().to_ascii_lowercase().ends_with(r"\system32\bash.exe");
        if is_wsl {
            candidates.push(p);
        } else {
            candidates.insert(0, p);
        }
    }
    candidates.into_iter().find(|p| is_file(p))
}

fn bash() -> PathBuf {
    if cfg!(windows) {
        let mut git_candidates = Vec::new();
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(root) = std::env::var_os(var) {
                git_candidates.push(PathBuf::from(root).join("Git").join("usr").join("bin").join("bash.exe"));
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            git_candidates.push(PathBuf::from(local).join("Programs").join("Git").join("usr").join("bin").join("bash.exe"));
        }
        pick_windows_bash(crate::session::find_program("bash"), git_candidates, |p| p.is_file()).unwrap_or_else(|| {
            panic!(
                "Could not find bash.exe on PATH or in standard Git for Windows install folders \
                 (%ProgramFiles%\\Git\\usr\\bin\\bash.exe, %ProgramFiles(x86)%\\Git\\usr\\bin\\bash.exe, \
                 %LOCALAPPDATA%\\Programs\\Git\\usr\\bin\\bash.exe)"
            )
        })
    } else {
        crate::session::find_program("bash")
            .or_else(|| {
                let p = PathBuf::from("/bin/bash");
                p.is_file().then_some(p)
            })
            .expect("Could not find bash on PATH or at /bin/bash")
    }
}

/// A folder with the server's `sudo`, `menu` and shell start-up file.
fn server_files() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("termai-e2e-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let sudo = format!(
        "#!/bin/bash\nprintf '[sudo] password for deploy: ' > /dev/tty\nread -rs p < /dev/tty\necho > /dev/tty\nif [ \"$p\" != '{PASSWORD}' ]; then echo 'sudo: 1 incorrect password attempt' >&2; exit 1; fi\nif [ \"$1\" = whoami ] || [ \"$1\" = id ]; then echo root-e2e; exit 0; fi\nexec \"$@\"\n"
    );
    std::fs::write(dir.join("sudo"), sudo).unwrap();
    std::fs::write(dir.join("setup-wizard"), "#!/bin/bash\nread -rp 'Pick a colour (red/green): ' c < /dev/tty\nread -rp \"Install the $c theme? [y/N] \" y < /dev/tty\necho \"RESULT colour=$c confirm=$y\"\n").unwrap();
    let hooks = crate::shell_integration::SH_HOOKS;
    std::fs::write(dir.join("rc"), format!("PS1='deploy@web-01:\\w\\$ '\n{hooks}")).unwrap();
    std::fs::write(dir.join("rc-plain"), "PS1='deploy@web-01:\\w\\$ '\n").unwrap();
    #[cfg(unix)]
    for f in ["sudo", "setup-wizard"] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join(f), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

/// One SSH connection to the test server.
struct Bash {
    /// Its shells print no markers, as on a server TermAI has not set up.
    plain: bool,
    dir: PathBuf,
    size: (u32, u32),
    writers: std::collections::HashMap<ChannelId, Arc<Mutex<Box<dyn Write + Send>>>>,
    children: Arc<Mutex<Vec<Box<dyn ChildKiller + Send + Sync>>>>,
}

impl Bash {
    fn start(&mut self, channel: ChannelId, exec: Option<String>, session: &mut SshSession) {
        let size = PtySize { rows: self.size.1.max(10) as u16, cols: self.size.0.max(20) as u16, pixel_width: 0, pixel_height: 0 };
        let pair = native_pty_system().openpty(size).unwrap();
        let bash_path = bash();
        let mut cmd = CommandBuilder::new(&bash_path);
        match &exec {
            Some(line) => cmd.args(["-c", line]),
            None => cmd.args(["--rcfile", &self.dir.join(if self.plain { "rc-plain" } else { "rc" }).to_string_lossy(), "-i"]),
        }
        let sep = if cfg!(windows) { ";" } else { ":" };
        let mut path = self.dir.to_string_lossy().to_string();
        if let Some(b) = bash_path.parent() {
            path = format!("{path}{sep}{}", b.display());
        }
        cmd.env("PATH", format!("{path}{sep}{}", std::env::var("PATH").unwrap_or_default()));
        cmd.env("TERM", if exec.is_some() { "dumb" } else { "xterm-256color" });
        cmd.cwd(&self.dir);
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        self.children.lock().unwrap_or_else(|e| e.into_inner()).push(child.clone_killer());
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let writer = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
        self.writers.insert(channel, writer.clone());
        let handle = session.handle();
        let h2 = handle.clone();
        let rt = runtime();
        let out = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                // Windows' PTY asks where the cursor is before it starts anything.
                if exec.is_some() && buf[..n].windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = writer.lock().unwrap().write_all(b"\x1b[1;1R");
                }
                let _ = rt.block_on(h2.data(channel, buf[..n].to_vec()));
            }
        });
        let master = pair.master;
        std::thread::spawn(move || {
            let code = child.wait().map(|s| s.exit_code()).unwrap_or(1);
            std::thread::sleep(Duration::from_millis(150));
            drop(master);
            let _ = out.join();
            let _ = rt.block_on(handle.exit_status_request(channel, code));
            let _ = rt.block_on(handle.close(channel));
        });
    }
}

impl server::Handler for Bash {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<server::Auth, Self::Error> {
        Ok(if user == "deploy" && password == PASSWORD { server::Auth::Accept } else { server::Auth::reject() })
    }
    async fn channel_open_session(&mut self, _c: Channel<Msg>, reply: server::ChannelOpenHandle, _s: &mut SshSession) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }
    async fn pty_request(&mut self, channel: ChannelId, _term: &str, cols: u32, rows: u32, _pw: u32, _ph: u32, _m: &[(russh::Pty, u32)], session: &mut SshSession) -> Result<(), Self::Error> {
        self.size = (cols, rows);
        session.channel_success(channel)
    }
    async fn shell_request(&mut self, channel: ChannelId, session: &mut SshSession) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        self.start(channel, None, session);
        Ok(())
    }
    async fn exec_request(&mut self, channel: ChannelId, data: &[u8], session: &mut SshSession) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        self.start(channel, Some(String::from_utf8_lossy(data).to_string()), session);
        Ok(())
    }
    async fn data(&mut self, channel: ChannelId, data: &[u8], _s: &mut SshSession) -> Result<(), Self::Error> {
        if let Some(w) = self.writers.get(&channel) {
            let mut w = w.lock().unwrap();
            let _ = w.write_all(data);
            let _ = w.flush();
        }
        Ok(())
    }
}

/// RAII guard for the in-process E2E SSH server: aborts accept/connection tasks, kills
/// any spawned PTY child processes, and removes the unique temp folder on drop.
struct ServerGuard {
    port: u16,
    dir: PathBuf,
    accept: tokio::task::JoinHandle<()>,
    tasks: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
    children: Arc<Mutex<Vec<Box<dyn ChildKiller + Send + Sync>>>>,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        self.accept.abort();
        for h in self.tasks.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            h.abort();
        }
        for mut child in self.children.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            let _ = child.kill();
        }
        // On Windows, a killed child may briefly keep the temp folder open as its cwd.
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

/// Starts the server; returns a guard holding its port and cleaning up on drop.
fn serve(plain: bool) -> ServerGuard {
    let dir = server_files();
    let rt = runtime();
    let l = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = l.local_addr().unwrap().port();
    let config = Arc::new(server::Config {
        keys: vec![russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap()],
        auth_rejection_time: Duration::from_millis(10),
        ..Default::default()
    });
    let tasks: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>> = Default::default();
    let children: Arc<Mutex<Vec<Box<dyn ChildKiller + Send + Sync>>>> = Default::default();
    let (dir_bg, tasks_bg, children_bg) = (dir.clone(), tasks.clone(), children.clone());
    let accept = rt.spawn(async move {
        while let Ok((sock, _)) = l.accept().await {
            let (config, dir, children) = (config.clone(), dir_bg.clone(), children_bg.clone());
            let h = tokio::spawn(async move {
                if let Ok(s) = server::run_stream(config, sock, Bash { plain, dir, size: (120, 32), writers: Default::default(), children }).await {
                    let _ = s.await;
                }
            });
            tasks_bg.lock().unwrap_or_else(|e| e.into_inner()).push(h);
        }
    });
    ServerGuard { port, dir, accept, tasks, children }
}

struct E2e {
    app: App,
    ctx: egui::Context,
    sid: u64,
    t0: Instant,
    /// The cards that opened: (title, program's prompt, on a hidden channel).
    cards: Vec<(String, String, bool)>,
    /// Answers the person gives when the agent's turn ends with a question (FIFO).
    answers: VecDeque<String>,
}

impl E2e {
    fn new(engine: &str, autonomy: &str) -> E2e {
        let ctx = egui::Context::default();
        let opts = crate::Options { demo: Some("test".into()), ..Default::default() };
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), opts);
        app.sessions.clear();
        let ai = &mut app.vault.settings.ai;
        ai.agent_engine = engine.into();
        // Any other agent: AGENT_COMMAND starts it.
        if let Ok(command) = std::env::var("AGENT_COMMAND") {
            ai.acp_agents.push(crate::vault::AcpAgent { id: engine.into(), name: engine.into(), command, note: String::new() });
        }
        ai.autonomy = autonomy.into();
        ai.cross_threads = true;
        if let Ok(m) = std::env::var("MODEL") {
            ai.acp_choices.insert(format!("{engine}/model"), m);
        }
        E2e { app, ctx, sid: 0, t0: Instant::now(), cards: vec![], answers: VecDeque::new() }
    }

    fn ssh(&mut self, port: u16) {
        let host = crate::vault::Host { label: "web-01".into(), address: "127.0.0.1".into(), port, username: "deploy".into(), ..Default::default() };
        self.app.vault.hosts.push(host.clone());
        self.sid = self.app.start_ssh(host, Some(PASSWORD.into()), &self.ctx.clone());
    }

    fn local(&mut self) {
        if let Ok(sh) = std::env::var("LOCAL_SHELL") {
            self.app.vault.settings.local_shell = sh;
        }
        self.sid = self.app.open_local(&self.ctx.clone());
    }

    fn s(&mut self) -> &mut Session {
        let sid = self.sid;
        self.app.session_mut(sid).unwrap()
    }

    /// One frame; a password card is answered as the person would.
    fn frame(&mut self) {
        let t = self.t0.elapsed().as_secs_f64();
        let mut out = self.ctx.run_ui(egui::RawInput { time: Some(t), ..Default::default() }, |_| {});
        out.textures_delta.clear();
        let ctx = self.ctx.clone();
        self.app.poll(&ctx);
        while let Some((sid, _)) = self.app.host_keys.first() {
            let sid = *sid;
            self.app.answer_host_key(sid, Some(false), &ctx);
        }
        let sid = self.sid;
        if let Some(c) = self.s().cred.as_mut().filter(|c| t - c.created > 1.5) {
            let hidden = matches!(c.deliver, crate::credentials::Deliver::Job(_));
            println!("[{t:.1}] CARD {:?} prompt {:?} hidden {hidden}", c.title, c.prompt);
            let row = (c.title.clone(), c.prompt.clone(), hidden);
            for f in &mut c.fields {
                f.value = Secret::from_string(if f.kind == crate::credentials::Kind::Username { "deploy".into() } else { PASSWORD.into() });
            }
            self.cards.push(row);
            self.app.cred_act(sid, CredAct::Submit, &ctx);
        }
        // A permission question is allowed, once.
        if let Some(i) = crate::ai_bar::pending_approval(self.s()) {
            if let ItemKind::Permission { title, command, options, .. } = &self.s().chat[i].kind {
                println!("[{t:.1}] ASKED {title:?} {command:?}");
                let o = options.iter().find(|o| o.kind == "allow_once").map(|o| o.id.clone());
                self.app.answer_permission(sid, i, o);
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }

    fn until(&mut self, secs: u64, what: &str, mut f: impl FnMut(&mut E2e) -> bool) {
        let end = Instant::now() + Duration::from_secs(secs);
        while !f(self) {
            assert!(Instant::now() < end, "timed out: {what}\n{}", self.story());
            self.frame();
        }
    }

    /// Sends the goal and waits for the end of the agent's turn.
    fn ask(&mut self, goal: &str) {
        self.until(40, "the shell", |e| e.s().status == Status::Connected && e.s().term.at_prompt());
        let ctx = self.ctx.clone();
        self.s().agent_mode = true;
        let sid = self.sid;
        self.app.send_chat(sid, goal.into(), &ctx);
        assert!(self.s().thinking, "agent did not start thinking after send_chat\n{}", self.story());
        loop {
            self.until(280, "the turn", |e| !e.s().thinking);
            let Some(a) = self.answers.pop_front() else { return };
            self.app.send_chat(sid, a, &ctx);
            assert!(self.s().thinking, "agent did not start thinking after follow-up answer\n{}", self.story());
        }
    }

    fn story(&mut self) -> String {
        let s = self.s();
        let mut out = String::new();
        for c in &s.chat {
            match &c.kind {
                ItemKind::Message => out.push_str(&format!("{:?}: {}\n", c.role, c.text)),
                ItemKind::Tool { status, detail, .. } => out.push_str(&format!("TOOL [{status}] {}\n    {}\n", c.text, detail.replace('\n', "\n    "))),
                ItemKind::Command { command, .. } => out.push_str(&format!("COMMAND {command}\n")),
                ItemKind::Permission { title, command, answered, .. } => out.push_str(&format!("PERMISSION {title} {command} {answered:?}\n")),
                ItemKind::Notice => out.push_str(&format!("NOTICE {}\n", c.text)),
                ItemKind::Step(st) => out.push_str(&format!("STEP {} {:?} {}\n", st.call.name, st.state, st.call.args)),
                _ => {}
            }
        }
        out.push_str(&format!("--- terminal\n{}\n", s.term.recent_text(60)));
        out
    }
}

#[test]
#[ignore]
fn real_agent() {
    let engine = std::env::var("AGENT").unwrap_or_else(|_| "claude-code".into());
    let scene = std::env::var("SCENE").unwrap_or_else(|_| "sudo".into());
    let autonomy = std::env::var("AUTONOMY").unwrap_or_else(|_| "full".into());
    if engine != "claude-code" && engine != "builtin" {
        let prog = crate::mcp_bridge::Bridge::program().expect("MCP bridge program path");
        assert!(
            Path::new(&prog).is_file(),
            "Build the app binary first (`cargo build`) so the MCP bridge exists at {prog}"
        );
    }
    let server = serve(scene == "shell");
    let port = server.port;
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let mut e = E2e::new(&engine, &autonomy);
    match scene.as_str() {
        // The person's shell is free: the command is typed into it.
        "sudo" => {
            e.ssh(port);
            e.ask("Run `sudo whoami` here and tell me exactly what it prints.");
        }
        // Something runs in it: the command gets a channel of its own.
        "busy" => {
            e.ssh(port);
            e.until(40, "the shell", |e| e.s().status == Status::Connected && e.s().term.at_prompt());
            let sid = e.sid;
            e.app.send_to(sid, b"sleep 600\r".to_vec());
            e.until(10, "sleep", |e| e.s().term.running_block().is_some());
            let ctx = e.ctx.clone();
            e.s().agent_mode = true;
            e.app.send_chat(sid, "Run `sudo whoami` here and tell me exactly what it prints.".into(), &ctx);
            assert!(e.s().thinking, "agent did not start thinking after send_chat\n{}", e.story());
            e.until(280, "the turn", |e| !e.s().thinking);
        }
        // A local shell: the agent signs in to a server with a password.
        "ssh" => {
            e.local();
            e.ask(&format!("Use ssh to log in to deploy@127.0.0.1 on port {port} (password login, it's a test server: use -o StrictHostKeyChecking=no -o UserKnownHostsFile={null} -o PubkeyAuthentication=no), run `echo hello-from-$((40+2))` there and tell me what it prints."));
        }
        // The same, but it stays signed in and works in the shell it opened.
        "shell" => {
            e.local();
            e.ask(&format!("Open an interactive ssh session to deploy@127.0.0.1 on port {port} in my terminal (password login, it's a test server: use -o StrictHostKeyChecking=no -o UserKnownHostsFile={null} -o PubkeyAuthentication=no). Don't pass a command to ssh. Once signed in, run `echo hello-from-$((40+2))` in it, then `sudo whoami`, leave it signed in, and tell me what each printed."));
        }
        // A program with questions of its own.
        "menu" => {
            e.ssh(port);
            e.ask("Run `setup-wizard` here. It asks questions: choose green and confirm with y. Tell me the RESULT line.");
        }
        "ask" => {
            e.ssh(port);
            e.answers = VecDeque::from(["Blue.".into()]);
            e.ask("I want you to run `echo colour=X` with my favourite colour as X. Ask me what it is first with your tool for asking questions, then run it.");
        }
        other => panic!("SCENE={other}?"),
    }
    let story = e.story();
    println!("{story}\ncards: {:?}", e.cards);
    assert!(!story.contains(PASSWORD), "the password leaked");
    match scene.as_str() {
        "sudo" => {
            assert!(
                e.cards.iter().any(|c| !c.2 && (c.0.to_lowercase().contains("sudo") || c.1.to_lowercase().contains("sudo"))),
                "expected a visible sudo credential card, got {:?}",
                e.cards
            );
            assert!(story.contains("root-e2e"), "expected root-e2e in story");
        }
        "busy" => {
            assert!(e.cards.iter().any(|c| c.2), "expected a hidden job credential card, got {:?}", e.cards);
            assert!(story.contains("root-e2e"), "expected root-e2e in story");
        }
        "ssh" => assert!(!e.cards.is_empty() && story.contains("hello-from-42")),
        "shell" => assert!(e.cards.len() >= 2 && story.contains("hello-from-42") && story.contains("root-e2e")),
        "menu" => assert!(story.contains("RESULT colour=green confirm=y")),
        "ask" => {
            let term_out = format!("{}\n{}", e.s().term.recent_text(60), e.s().term.parser.screen().contents());
            assert!(term_out.to_lowercase().contains("colour=blue"), "expected colour=blue in terminal output:\n{term_out}");
            assert!(story.to_lowercase().contains("colour=blue"));
        }
        other => unreachable!("SCENE={other}"),
    }
}

#[test]
fn server_guard_cleans_up_dir_and_aborts_on_drop() {
    let guard = serve(false);
    let dir = guard.dir.clone();
    let port = guard.port;
    assert!(dir.is_dir());
    assert!(dir.join("sudo").is_file());
    assert!(dir.join("setup-wizard").is_file());
    assert!(dir.join("rc").is_file());
    assert!(dir.join("rc-plain").is_file());
    let name = dir.file_name().unwrap().to_string_lossy();
    assert!(name.starts_with(&format!("termai-e2e-{}-", std::process::id())), "{name}");
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    drop(guard);
    assert!(!dir.exists(), "temp dir should be removed on drop: {}", dir.display());
}

#[test]
fn bash_probe_prefers_git_bash_over_wsl_and_falls_back() {
    let git_pf = PathBuf::from(r"C:\Program Files\Git\usr\bin\bash.exe");
    let git_local = PathBuf::from(r"C:\Users\me\AppData\Local\Programs\Git\usr\bin\bash.exe");
    let wsl = PathBuf::from(r"C:\Windows\System32\bash.exe");
    let custom = PathBuf::from(r"D:\tools\Git\usr\bin\bash.exe");

    // Non-WSL bash on PATH wins.
    assert_eq!(
        pick_windows_bash(Some(custom.clone()), vec![git_pf.clone()], |p| p == custom || p == git_pf),
        Some(custom)
    );
    // WSL bash on PATH loses to standard Git for Windows install.
    assert_eq!(
        pick_windows_bash(Some(wsl.clone()), vec![git_pf.clone(), git_local.clone()], |p| p == wsl || p == git_local),
        Some(git_local)
    );
    // Falls back to WSL if nothing else exists.
    assert_eq!(pick_windows_bash(Some(wsl.clone()), vec![git_pf.clone()], |p| p == wsl), Some(wsl));
    // None when no candidate exists on disk.
    assert_eq!(pick_windows_bash(None, vec![git_pf], |_| false), None);
}
