//! Connections: SSH sessions (with host-key checks, jump hosts, keep-alive,
//! port forwarding and SFTP) and local shells. Each session runs on a shared
//! tokio runtime and talks to the window through channels.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use eframe::egui;
use russh::client;
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::ChannelMsg;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};

use crate::vault::KnownHost;

pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

pub enum SessionEvent {
    Output(Vec<u8>),
    Status(String),
    Connected,
    Closed(String),
    HostKey(HostKeyPrompt),
    /// Keyboard-interactive questions from the server (e.g. a one-time code).
    Prompts(AuthPrompts),
    ForwardStatus(String, String),
}

pub struct AuthPrompts {
    pub instructions: String,
    /// (question, show what is typed)
    pub prompts: Vec<(String, bool)>,
    pub reply: Option<oneshot::Sender<Option<Vec<String>>>>,
}

pub struct HostKeyPrompt {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
    /// The fingerprint we saved before, when the server's key has changed.
    pub previous: Option<String>,
    pub reply: Option<oneshot::Sender<bool>>,
}

pub enum SessionCmd {
    Data(Vec<u8>),
    /// A secret the person typed into a credential card (credentials.rs): written like
    /// keystrokes, then the buffer is zeroed (best effort; the transport may copy it).
    Secret(Vec<u8>),
    Resize(u16, u16),
    Close,
}

#[derive(Clone)]
pub struct Auth {
    pub username: String,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub passphrase: Option<String>,
    /// Also try the keys the person's ssh-agent holds (see `agent_available`).
    pub use_agent: bool,
}

#[derive(Clone)]
pub struct SshTarget {
    pub host: String,
    pub port: u16,
    pub auth: Auth,
    pub keepalive_secs: u64,
}

#[derive(Clone)]
pub struct ConnectParams {
    pub target: SshTarget,
    pub jump: Option<SshTarget>,
    pub cols: u16,
    pub rows: u16,
    pub known_hosts: Vec<KnownHost>,
    pub env: Vec<(String, String)>,
    pub startup: Option<String>,
}

type RemoteForwards = Arc<Mutex<HashMap<u32, (String, u16)>>>;

pub struct SshClient {
    fingerprint: Arc<Mutex<String>>,
    host: String,
    port: u16,
    known: Vec<KnownHost>,
    events: std::sync::mpsc::Sender<SessionEvent>,
    ctx: egui::Context,
    remote_forwards: RemoteForwards,
}

impl client::Handler for SshClient {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let (algorithm, fingerprint) = match key {
            PublicKeyOrCertificate::PublicKey { key, .. } => {
                (key.algorithm().to_string(), key.fingerprint(HashAlg::Sha256).to_string())
            }
            PublicKeyOrCertificate::Certificate(cert) => {
                (cert.algorithm().to_string(), cert.public_key().fingerprint(HashAlg::Sha256).to_string())
            }
        };
        *self.fingerprint.lock().unwrap() = fingerprint.clone();
        // SHA-256 fingerprint; a known, matching key continues silently, an unknown or changed one asks the person.
        let say = |m: String| {
            let _ = self.events.send(SessionEvent::Status(m));
        };
        say(format!("Checking host key: {fingerprint}"));
        let saved = self
            .known
            .iter()
            .find(|k| k.host.eq_ignore_ascii_case(&self.host) && k.port == self.port);
        if let Some(saved) = saved {
            if saved.fingerprint == fingerprint {
                say(format!("Host [{}]:{} is known and matches", self.host, self.port));
                return Ok(true);
            }
            say(format!("Host [{}]:{} doesn't match with a known record", self.host, self.port));
        } else {
            say(format!("Host [{}]:{} is unknown", self.host, self.port));
        }
        let (tx, rx) = oneshot::channel();
        let _ = self.events.send(SessionEvent::HostKey(HostKeyPrompt {
            host: self.host.clone(),
            port: self.port,
            algorithm,
            fingerprint,
            previous: saved.map(|s| s.fingerprint.clone()),
            reply: Some(tx),
        }));
        self.ctx.request_repaint();
        Ok(rx.await.unwrap_or(false))
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<client::Msg>,
        _connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let dest = self.remote_forwards.lock().unwrap().get(&connected_port).cloned();
        let Some((host, port)) = dest else {
            return Ok(());
        };
        reply.accept().await;
        tokio::spawn(async move {
            if let Ok(mut sock) = tokio::net::TcpStream::connect((host.as_str(), port)).await {
                let mut stream = channel.into_stream();
                let _ = tokio::io::copy_bidirectional(&mut sock, &mut stream).await;
            }
        });
        Ok(())
    }
}

pub type SshHandle = Arc<Connected>;

/// Bind recovery to the authenticated account and server, even after reconnecting.
pub struct Connected {
    handle: client::Handle<SshClient>,
    pub account: String,
    pub fingerprint: String,
}

impl std::ops::Deref for Connected {
    type Target = client::Handle<SshClient>;
    fn deref(&self) -> &Self::Target {
        &self.handle
    }
}

/// A running terminal session (SSH or local) seen from the window.
pub struct SessionHandle {
    pub cmd: mpsc::UnboundedSender<SessionCmd>,
    pub events: std::sync::mpsc::Receiver<SessionEvent>,
    pub ssh: Arc<Mutex<Option<SshHandle>>>,
    pub remote_forwards: RemoteForwards,
}

fn config(keepalive: u64) -> Arc<client::Config> {
    Arc::new(client::Config {
        keepalive_interval: if keepalive > 0 { Some(Duration::from_secs(keepalive)) } else { None },
        // Keep-alives don't wait for replies, so unanswered ones never drop the connection.
        keepalive_max: KEEPALIVE_MAX_UNANSWERED,
        inactivity_timeout: None,
        // Compression stays off; it rarely helps an interactive session.
        preferred: russh::Preferred {
            compression: std::borrow::Cow::Borrowed(&[russh::compression::NONE]),
            ..Default::default()
        },
        ..Default::default()
    })
}

async fn authenticate(
    handle: &mut client::Handle<SshClient>,
    auth: &Auth,
    events: &std::sync::mpsc::Sender<SessionEvent>,
    ctx: &egui::Context,
) -> anyhow::Result<()> {
    if let Some(pem) = auth.private_key.as_ref().filter(|p| !p.trim().is_empty()) {
        let key = russh::keys::decode_secret_key(pem, auth.passphrase.as_deref().filter(|p| !p.is_empty()))
            .map_err(|e| anyhow::anyhow!("Could not read the private key: {e}"))?;
        let hash = handle.best_supported_rsa_hash().await.ok().flatten().flatten();
        let res = handle
            .authenticate_publickey(auth.username.clone(), PrivateKeyWithHashAlg::new(Arc::new(key), hash))
            .await?;
        if res.success() {
            return Ok(());
        }
    }
    if auth.use_agent && agent_auth(handle, &auth.username).await {
        return Ok(());
    }
    if let Some(pw) = auth.password.as_ref() {
        let res = handle.authenticate_password(auth.username.clone(), pw.clone()).await?;
        if res.success() {
            return Ok(());
        }
    }
    // keyboard-interactive: password-like
    // questions are answered with the saved password once; anything else is asked on screen.
    if keyboard_interactive(handle, auth, events, ctx).await? {
        return Ok(());
    }
    // The agent was the only thing to try and the server refused its keys: ask for a
    // password on screen, so password-only servers stay reachable.
    if auth.use_agent && auth.password.is_none() {
        let (tx, rx) = oneshot::channel();
        let _ = events.send(SessionEvent::Prompts(AuthPrompts {
            instructions: "The server didn't accept the SSH agent's keys.".into(),
            prompts: vec![("Password:".into(), false)],
            reply: Some(tx),
        }));
        ctx.request_repaint();
        match rx.await {
            Ok(Some(a)) => {
                let pw = a.into_iter().next().unwrap_or_default();
                if handle.authenticate_password(auth.username.clone(), pw).await?.success() {
                    return Ok(());
                }
            }
            _ => anyhow::bail!("Server login cancelled"),
        }
    }
    anyhow::bail!("Authentication failed for {}", auth.username)
}

async fn open_ssh(
    p: &ConnectParams,
    events: &std::sync::mpsc::Sender<SessionEvent>,
    ctx: &egui::Context,
    remote_forwards: RemoteForwards,
) -> anyhow::Result<Connected> {
    let say = |s: String| {
        let _ = events.send(SessionEvent::Status(s));
        ctx.request_repaint();
    };
    let fingerprint = Arc::new(Mutex::new(String::new()));
    let make_client = |host: &str, port: u16, fingerprint| SshClient {
        fingerprint,
        host: host.to_string(),
        port,
        known: p.known_hosts.clone(),
        events: events.clone(),
        ctx: ctx.clone(),
        remote_forwards: remote_forwards.clone(),
    };
    let t = &p.target;
    if t.host.trim().is_empty() {
        anyhow::bail!("Connection failed: the address is empty. Add the host's address.");
    }
    let mut handle = if let Some(j) = &p.jump {
        say(format!("Connecting to jump host {}:{}…", j.host, j.port));
        let mut jh = tokio::time::timeout(
            Duration::from_secs(15),
            client::connect(config(j.keepalive_secs), (j.host.as_str(), j.port), make_client(&j.host, j.port, Arc::default())),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out reaching the jump host"))??;
        authenticate(&mut jh, &j.auth, events, ctx).await?;
        say(format!("Opening a tunnel to {}:{}…", t.host, t.port));
        let ch = jh.channel_open_direct_tcpip(t.host.clone(), t.port as u32, "127.0.0.1", 0).await?;
        let h = client::connect_stream(config(t.keepalive_secs), ch.into_stream(), make_client(&t.host, t.port, fingerprint.clone())).await?;
        // Keep the jump connection alive for as long as the inner one runs.
        std::mem::forget(jh);
        h
    } else {
        say(format!("Connecting to {}:{}…", t.host, t.port));
        tokio::time::timeout(
            Duration::from_secs(15),
            client::connect(config(t.keepalive_secs), (t.host.as_str(), t.port), make_client(&t.host, t.port, fingerprint.clone())),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out after 15 s"))??
    };
    say("Authenticating…".into());
    authenticate(&mut handle, &t.auth, events, ctx).await?;
    let fingerprint = fingerprint.lock().unwrap().clone();
    Ok(Connected { handle, account: format!("{}@{}:{}", t.auth.username, t.host, t.port), fingerprint })
}

pub fn start_ssh(p: ConnectParams, ctx: egui::Context) -> SessionHandle {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<SessionCmd>();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel();
    let shared: Arc<Mutex<Option<SshHandle>>> = Arc::new(Mutex::new(None));
    let remote_forwards: RemoteForwards = Arc::new(Mutex::new(HashMap::new()));
    let shared2 = shared.clone();
    let rf = remote_forwards.clone();
    runtime().spawn(async move {
        let send = |e: SessionEvent| {
            let _ = ev_tx.send(e);
            ctx.request_repaint();
        };
        let handle = match open_ssh(&p, &ev_tx, &ctx, rf).await {
            Ok(h) => Arc::new(h),
            Err(e) => {
                send(SessionEvent::Closed(format!("{e}")));
                return;
            }
        };
        *shared2.lock().unwrap() = Some(handle.clone());
        let channel = match async {
            let ch = handle.channel_open_session().await?;
            for (k, v) in &p.env {
                let _ = ch.set_env(false, k.clone(), v.clone()).await;
            }
            ch.request_pty(false, "xterm-256color", p.cols as u32, p.rows as u32, 0, 0, &[]).await?;
            ch.request_shell(true).await?;
            Ok::<_, russh::Error>(ch)
        }
        .await
        {
            Ok(c) => c,
            Err(e) => {
                send(SessionEvent::Closed(format!("Could not open a shell: {e}")));
                return;
            }
        };
        send(SessionEvent::Connected);
        if let Some(s) = p.startup.as_ref().filter(|s| !s.trim().is_empty()) {
            let mut line = s.clone();
            if !line.ends_with('\n') {
                line.push('\n');
            }
            let _ = channel.data_bytes(line.into_bytes()).await;
        }
        let (mut read, write) = channel.split();
        let reason = loop {
            tokio::select! {
                msg = read.wait() => match msg {
                    Some(ChannelMsg::Data { data }) => send(SessionEvent::Output(data.to_vec())),
                    Some(ChannelMsg::ExtendedData { data, .. }) => send(SessionEvent::Output(data.to_vec())),
                    Some(ChannelMsg::ExitStatus { exit_status }) => break format!("The shell exited with code {exit_status}"),
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break "Connection closed".to_string(),
                    _ => {}
                },
                cmd = cmd_rx.recv() => match cmd {
                    Some(SessionCmd::Data(d)) => { let _ = write.data_bytes(d).await; }
                    Some(SessionCmd::Secret(mut d)) => {
                        let _ = write.data(&d[..]).await;
                        crate::credentials::wipe_bytes(&mut d);
                    }
                    Some(SessionCmd::Resize(c, r)) => { let _ = write.window_change(c as u32, r as u32, 0, 0).await; }
                    Some(SessionCmd::Close) | None => {
                        let _ = write.close().await;
                        break "Disconnected".to_string();
                    }
                }
            }
        };
        let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
        *shared2.lock().unwrap() = None;
        send(SessionEvent::Closed(reason));
    });
    SessionHandle { cmd: cmd_tx, events: ev_rx, ssh: shared, remote_forwards }
}

/// A local shell (PowerShell on Windows, $SHELL elsewhere) through the system's pseudo-terminal,
/// started in `cwd` (the home folder when None).
pub fn start_local(shell: &str, cwd: Option<&std::path::Path>, cols: u16, rows: u16, ctx: egui::Context) -> SessionHandle {
    use portable_pty::{native_pty_system, CommandBuilder, PtySize};
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<SessionCmd>();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel();
    let handle = SessionHandle {
        cmd: cmd_tx,
        events: ev_rx,
        ssh: Arc::new(Mutex::new(None)),
        remote_forwards: Arc::new(Mutex::new(HashMap::new())),
    };
    let size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };
    let pair = match native_pty_system().openpty(size) {
        Ok(p) => p,
        Err(e) => {
            let _ = ev_tx.send(SessionEvent::Closed(format!("Could not open a terminal: {e}")));
            return handle;
        }
    };
    let fallback;
    let shell = if shell.trim().is_empty() {
        fallback = crate::vault::default_shell();
        fallback.as_str()
    } else {
        shell
    };
    let mut parts = shell.split_whitespace();
    let Some(program) = parts.next() else {
        let _ = ev_tx.send(SessionEvent::Closed("No local shell is set".into()));
        return handle;
    };
    // A relative program is looked up on PATH first, and a missing one fails clearly
    // instead of opening an empty tab.
    let Some(resolved) = find_program(program) else {
        let _ = ev_tx.send(SessionEvent::Closed(format!("File not found: {program}")));
        return handle;
    };
    let args: Vec<String> = parts.map(str::to_string).collect();
    // Shell integration (OSC 133 / OSC 7 hooks) for PowerShell, bash, zsh and fish.
    let (extra_args, extra_env) = crate::shell_integration::local_injection(program, &args);
    let mut cmd = CommandBuilder::new(resolved);
    for a in args.iter().chain(extra_args.iter()) {
        cmd.arg(a);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    if let Some(dir) = cwd {
        cmd.cwd(dir);
    } else if let Some(home) = directories::UserDirs::new() {
        cmd.cwd(home.home_dir());
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    let child = match pair.slave.spawn_command(cmd) {
        Ok(c) => c,
        Err(e) => {
            let _ = ev_tx.send(SessionEvent::Closed(format!("Could not start {shell}: {e}")));
            return handle;
        }
    };
    drop(pair.slave);
    let mut reader = match pair.master.try_clone_reader() {
        Ok(r) => r,
        Err(e) => {
            let _ = ev_tx.send(SessionEvent::Closed(format!("{e}")));
            return handle;
        }
    };
    let mut writer = pair.master.take_writer().ok();
    let _ = ev_tx.send(SessionEvent::Connected);
    let ev2 = ev_tx.clone();
    let ctx2 = ctx.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        loop {
            match std::io::Read::read(&mut reader, &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let _ = ev2.send(SessionEvent::Output(buf[..n].to_vec()));
                    ctx2.request_repaint();
                }
            }
        }
        let _ = ev2.send(SessionEvent::Closed("The shell exited".into()));
        ctx2.request_repaint();
    });
    let master = pair.master;
    std::thread::spawn(move || {
        let mut child = child;
        while let Some(cmd) = cmd_rx.blocking_recv() {
            match cmd {
                SessionCmd::Data(d) => {
                    if let Some(w) = writer.as_mut() {
                        let _ = std::io::Write::write_all(w, &d);
                        let _ = std::io::Write::flush(w);
                    }
                }
                SessionCmd::Secret(mut d) => {
                    if let Some(w) = writer.as_mut() {
                        let _ = std::io::Write::write_all(w, &d);
                        let _ = std::io::Write::flush(w);
                    }
                    crate::credentials::wipe_bytes(&mut d);
                }
                SessionCmd::Resize(c, r) => {
                    let _ = master.resize(PtySize { rows: r, cols: c, pixel_width: 0, pixel_height: 0 });
                }
                SessionCmd::Close => break,
            }
        }
        let _ = child.kill();
    });
    handle
}

/// Starts a port-forwarding rule over an open SSH connection. Returns a stop switch.
pub fn start_forward(
    ssh: SshHandle,
    remote_forwards: RemoteForwards,
    rule: crate::vault::PortForward,
    events: std::sync::mpsc::Sender<SessionEvent>,
    ctx: egui::Context,
) -> oneshot::Sender<()> {
    use crate::vault::ForwardKind;
    let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
    runtime().spawn(async move {
        let id = rule.id.clone();
        let report = |s: String| {
            let _ = events.send(SessionEvent::ForwardStatus(id.clone(), s));
            ctx.request_repaint();
        };
        match rule.kind {
            ForwardKind::Remote => {
                match ssh.tcpip_forward(rule.bind_address.clone(), rule.local_port as u32).await {
                    Ok(port) => {
                        let port = if port == 0 { rule.local_port as u32 } else { port };
                        remote_forwards.lock().unwrap().insert(port, (rule.destination.clone(), rule.destination_port));
                        report(format!("Active: server port {} → {}:{}", port, rule.destination, rule.destination_port));
                        let _ = (&mut stop_rx).await;
                        let _ = ssh.cancel_tcpip_forward(rule.bind_address.clone(), port).await;
                        remote_forwards.lock().unwrap().remove(&port);
                    }
                    Err(e) => report(format!("Failed: {e}")),
                }
            }
            ForwardKind::Local | ForwardKind::Dynamic => {
                let listener = match tokio::net::TcpListener::bind((rule.bind_address.as_str(), rule.local_port)).await {
                    Ok(l) => l,
                    Err(e) => {
                        report(format!("Failed to listen on {}:{}: {e}", rule.bind_address, rule.local_port));
                        return;
                    }
                };
                report(format!("Active on {}:{}", rule.bind_address, rule.local_port));
                loop {
                    tokio::select! {
                        _ = &mut stop_rx => break,
                        acc = listener.accept() => {
                            let Ok((sock, peer)) = acc else { continue };
                            let ssh = ssh.clone();
                            let rule = rule.clone();
                            tokio::spawn(async move {
                                let _ = forward_one(ssh, sock, peer, rule).await;
                            });
                        }
                    }
                }
            }
        }
        report("Stopped".into());
    });
    stop_tx
}

async fn forward_one(
    ssh: SshHandle,
    mut sock: tokio::net::TcpStream,
    peer: std::net::SocketAddr,
    rule: crate::vault::PortForward,
) -> anyhow::Result<()> {
    use crate::vault::ForwardKind;
    let (host, port) = if rule.kind == ForwardKind::Dynamic {
        socks5_handshake(&mut sock).await?
    } else {
        (rule.destination.clone(), rule.destination_port)
    };
    let ch = ssh
        .channel_open_direct_tcpip(host, port as u32, peer.ip().to_string(), peer.port() as u32)
        .await?;
    let mut stream = ch.into_stream();
    tokio::io::copy_bidirectional(&mut sock, &mut stream).await?;
    Ok(())
}

/// Minimal SOCKS5 (no authentication, CONNECT only) for dynamic forwarding.
async fn socks5_handshake(sock: &mut tokio::net::TcpStream) -> anyhow::Result<(String, u16)> {
    let mut head = [0u8; 2];
    sock.read_exact(&mut head).await?;
    anyhow::ensure!(head[0] == 5, "not SOCKS5");
    let mut methods = vec![0u8; head[1] as usize];
    sock.read_exact(&mut methods).await?;
    sock.write_all(&[5, 0]).await?;
    let mut req = [0u8; 4];
    sock.read_exact(&mut req).await?;
    anyhow::ensure!(req[1] == 1, "only CONNECT is supported");
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            sock.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            sock.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            sock.read_exact(&mut name).await?;
            String::from_utf8_lossy(&name).to_string()
        }
        4 => {
            let mut a = [0u8; 16];
            sock.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => anyhow::bail!("bad address type"),
    };
    let mut p = [0u8; 2];
    sock.read_exact(&mut p).await?;
    sock.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok((host, u16::from_be_bytes(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_shell_is_reported() {
        let h = start_local("no-such-shell-xyz", None, 80, 24, egui::Context::default());
        match h.events.recv_timeout(Duration::from_secs(2)) {
            Ok(SessionEvent::Closed(m)) => assert_eq!(m, "File not found: no-such-shell-xyz"),
            _ => panic!("expected a File not found message"),
        }
    }

    #[test]
    fn local_shell_runs_and_prints() {
        let ctx = egui::Context::default();
        let shell = if cfg!(windows) { "cmd.exe /q /k echo TERMAI_OK" } else { "sh -c 'echo TERMAI_OK; sleep 1'" };
        let h = start_local(shell, None, 80, 24, ctx);
        let mut seen = String::new();
        let mut term = crate::term::Terminal::new(80, 24, 100);
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while std::time::Instant::now() < deadline && !seen.contains("TERMAI_OK") {
            if let Ok(SessionEvent::Output(b)) = h.events.recv_timeout(Duration::from_millis(200)) {
                term.feed(&b, 0.0);
                if !term.replies.is_empty() {
                    let _ = h.cmd.send(SessionCmd::Data(std::mem::take(&mut term.replies)));
                }
                seen.push_str(&String::from_utf8_lossy(&b));
            }
        }
        let _ = h.cmd.send(SessionCmd::Close);
        assert!(seen.contains("TERMAI_OK"), "got: {seen:?}");
    }
}

/// 0 = never drop the connection for unanswered keep-alives (see config()).
pub const KEEPALIVE_MAX_UNANSWERED: usize = 0;
/// Rounds of keyboard-interactive questions before giving up.
pub const KBD_INTERACTIVE_MAX_ROUNDS: usize = 5;

/// Whether an ssh-agent is reachable (unix: `SSH_AUTH_SOCK` names an existing socket;
/// Windows: the named pipe `agent_pipe` names exists).
pub fn agent_available() -> bool {
    #[cfg(unix)]
    {
        std::env::var_os("SSH_AUTH_SOCK").is_some_and(|p| !p.is_empty() && std::path::Path::new(&p).exists())
    }
    #[cfg(windows)]
    {
        let pipe = agent_pipe();
        // agent_pipe matches the prefix in any case; it's ASCII, so its length is a char boundary.
        let Some(name) = pipe.get(PIPE_PREFIX.len()..) else { return false };
        // Listing the pipes doesn't connect to (and use up) one of the agent's instances.
        std::fs::read_dir(PIPE_PREFIX).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))))
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

#[cfg(windows)]
const PIPE_PREFIX: &str = r"\\.\pipe\";

/// The agent's named pipe: `SSH_AUTH_SOCK` when it names a pipe, else the Windows
/// OpenSSH agent's `\\.\pipe\openssh-ssh-agent`.
#[cfg(windows)]
fn agent_pipe() -> String {
    std::env::var("SSH_AUTH_SOCK")
        .ok()
        .filter(|p| p.len() > PIPE_PREFIX.len() && p.get(..PIPE_PREFIX.len()).is_some_and(|s| s.eq_ignore_ascii_case(PIPE_PREFIX)))
        .unwrap_or_else(|| format!("{PIPE_PREFIX}openssh-ssh-agent"))
}

/// Agent keys offered per login; it keeps the server's default `MaxAuthTries = 6` free for one password try.
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
const AGENT_MAX_KEYS: usize = 5;

/// Logs in with a key the person's ssh-agent holds. False when there is no agent or
/// the server accepts none of its keys.
async fn agent_auth(handle: &mut client::Handle<SshClient>, user: &str) -> bool {
    #[cfg(unix)]
    {
        match russh::keys::agent::client::AgentClient::<tokio::net::UnixStream>::connect_env().await {
            Ok(agent) => agent_try_keys(handle, user, agent).await,
            Err(_) => false,
        }
    }
    #[cfg(windows)]
    {
        // A busy pipe is retried by russh; give up rather than stall the login.
        let connect = russh::keys::agent::client::AgentClient::connect_named_pipe(agent_pipe());
        match tokio::time::timeout(std::time::Duration::from_secs(3), connect).await {
            Ok(Ok(agent)) => agent_try_keys(handle, user, agent).await,
            _ => false,
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (handle, user);
        false
    }
}

/// Offers the agent's first plain public keys (certificates are skipped) to the server.
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
async fn agent_try_keys<S>(
    handle: &mut client::Handle<SshClient>,
    user: &str,
    mut agent: russh::keys::agent::client::AgentClient<S>,
) -> bool
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send,
{
    use russh::keys::agent::AgentIdentity;
    let Ok(identities) = agent.request_identities().await else { return false };
    let hash = handle.best_supported_rsa_hash().await.ok().flatten().flatten();
    for identity in identities.into_iter().take(AGENT_MAX_KEYS) {
        let AgentIdentity::PublicKey { key, .. } = identity else { continue };
        // A signer error (the agent declines) leaves the handle usable: try the next key.
        if let Ok(r) = handle.authenticate_publickey_with(user, key, hash, &mut agent).await {
            if r.success() {
                return true;
            }
        }
    }
    false
}

/// Compile-time check (for every agent stream): the login future can be spawned.
#[cfg(test)]
#[allow(dead_code)]
fn agent_future_is_send(
    handle: &mut client::Handle<SshClient>,
    agent: russh::keys::agent::client::AgentClient<tokio::io::DuplexStream>,
) {
    fn is_send<T: Send>(_: &T) {}
    is_send(&agent_try_keys(handle, "user", agent));
}

async fn keyboard_interactive(
    handle: &mut client::Handle<SshClient>,
    auth: &Auth,
    events: &std::sync::mpsc::Sender<SessionEvent>,
    ctx: &egui::Context,
) -> anyhow::Result<bool> {
    use client::KeyboardInteractiveAuthResponse as R;
    let mut res = match handle.authenticate_keyboard_interactive_start(auth.username.clone(), None::<String>).await {
        Ok(r) => r,
        Err(_) => return Ok(false),
    };
    let mut password_used = false;
    for _ in 0..KBD_INTERACTIVE_MAX_ROUNDS {
        match res {
            R::Success => return Ok(true),
            R::Failure { .. } => return Ok(false),
            R::InfoRequest { name, instructions, prompts } => {
                let answers = if prompts.is_empty() {
                    vec![]
                } else if !password_used
                    && auth.password.is_some()
                    && prompts.iter().all(|p| !p.echo && p.prompt.to_lowercase().contains("password"))
                {
                    password_used = true;
                    prompts.iter().map(|_| auth.password.clone().unwrap_or_default()).collect()
                } else {
                    let (tx, rx) = oneshot::channel();
                    let text = [name, instructions].iter().filter(|s| !s.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n");
                    let _ = events.send(SessionEvent::Prompts(AuthPrompts {
                        instructions: text,
                        prompts: prompts.iter().map(|p| (p.prompt.clone(), p.echo)).collect(),
                        reply: Some(tx),
                    }));
                    ctx.request_repaint();
                    match rx.await {
                        Ok(Some(a)) => a,
                        _ => anyhow::bail!("Server login cancelled"),
                    }
                };
                res = handle.authenticate_keyboard_interactive_respond(answers).await?;
            }
        }
    }
    Ok(false)
}

/// Finds a shell program: absolute paths must exist; bare names are searched on PATH
/// (with .exe/.cmd/.bat added on Windows).
pub fn find_program(name: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(name);
    if p.is_absolute() || name.contains('/') || name.contains('\\') {
        return p.exists().then(|| p.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    find_in_dirs(name, &std::env::split_paths(&path).collect::<Vec<_>>())
}

/// Looks for a bare program name in these folders. On Windows a bare name must not match
/// an extensionless file: npm puts a POSIX shell script called `npx` (or
/// `claude-agent-acp`, …) next to `npx.cmd`, and CreateProcess rejects it with "not a
/// valid Win32 application" (os error 193). The name is taken as-is only when it already
/// carries a runnable extension.
pub fn find_in_dirs(name: &str, dirs: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    let has_ext = {
        let lower = name.to_ascii_lowercase();
        [".exe", ".cmd", ".bat", ".com"].iter().any(|e| lower.ends_with(e))
    };
    let exts: &[&str] = if !cfg!(windows) || has_ext { &[""] } else { &[".exe", ".cmd", ".bat", ".com"] };
    for dir in dirs {
        for ext in exts {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
