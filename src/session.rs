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

#[derive(Clone, Default)]
pub struct Auth {
    pub username: String,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub passphrase: Option<String>,
    /// Also try the keys the person's ssh-agent holds (see `agent_available`).
    pub use_agent: bool,
    /// Forward the local ssh-agent to the remote host (off by default; only enable for trusted hosts).
    pub forward_agent: bool,
}

/// Whether SSH agent forwarding should be requested and accepted for this session.
fn should_forward_agent(auth: &Auth, agent_ok: bool) -> bool {
    auth.forward_agent && agent_ok
}

impl Auth {
    /// Zeroes and drops all in-memory credential strings so secrets do not stay
    /// resident on the heap for the lifetime of the SSH session.
    pub fn wipe_secrets(&mut self) {
        if let Some(mut s) = self.password.take() {
            crate::credentials::wipe(&mut s);
        }
        if let Some(mut s) = self.private_key.take() {
            crate::credentials::wipe(&mut s);
        }
        if let Some(mut s) = self.passphrase.take() {
            crate::credentials::wipe(&mut s);
        }
    }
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

type RemoteForwards = Arc<Mutex<HashMap<(String, u32), (String, u16)>>>;

pub struct SshClient {
    fingerprint: Arc<Mutex<String>>,
    host: String,
    port: u16,
    known: Vec<KnownHost>,
    events: std::sync::mpsc::Sender<SessionEvent>,
    ctx: egui::Context,
    remote_forwards: RemoteForwards,
    allow_agent_forward: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum KnownHostCheck {
    Matched,
    Unknown,
    Mismatch(String),
    /// The host+port is known under a different key algorithm.
    OtherTypeKnown(String),
}

/// Checks whether `(host, port)` matches an OpenSSH `known_hosts` host pattern
/// (`host`, `[host]:port`, or `|1|salt_b64|hash_b64`).
fn openssh_host_pattern_matches(pattern: &str, host: &str, port: u16) -> bool {
    let pattern = pattern.trim();
    if pattern.is_empty() || pattern.starts_with('!') {
        return false;
    }
    if let Some(rest) = pattern.strip_prefix("|1|") {
        let Some((salt_b64, hash_b64)) = rest.split_once('|') else { return false };
        let Ok(salt) = data_encoding::BASE64.decode(salt_b64.as_bytes()) else { return false };
        let Ok(expected) = data_encoding::BASE64.decode(hash_b64.as_bytes()) else { return false };
        let candidate = if port == 22 {
            host.to_ascii_lowercase()
        } else {
            format!("[{}]:{}", host.to_ascii_lowercase(), port)
        };
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &salt);
        let tag = ring::hmac::sign(&key, candidate.as_bytes());
        return tag.as_ref() == expected.as_slice();
    }
    if let Some(rest) = pattern.strip_prefix('[') {
        if let Some((pat_host, port_part)) = rest.split_once("]:") {
            if let Ok(pat_port) = port_part.parse::<u16>() {
                return pat_host.eq_ignore_ascii_case(host) && pat_port == port;
            }
        }
        return false;
    }
    port == 22 && pattern.eq_ignore_ascii_case(host)
}

/// Searches OpenSSH `known_hosts` file text for a matching `(host, port, algorithm)`.
fn lookup_openssh_known_hosts(content: &str, host: &str, port: u16, algorithm: &str, fingerprint: &str) -> KnownHostCheck {
    let mut mismatch: Option<String> = None;
    let mut other_type: Option<String> = None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('@') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hosts_field), Some(_algo_field), Some(key_b64)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if !hosts_field.split(',').any(|p| openssh_host_pattern_matches(p, host, port)) {
            continue;
        }
        let Ok(pk) = russh::keys::parse_public_key_base64(key_b64) else {
            continue;
        };
        let pk_algo = pk.algorithm().to_string();
        let pk_fp = pk.fingerprint(HashAlg::Sha256).to_string();
        if !pk_algo.eq_ignore_ascii_case(algorithm) {
            if other_type.is_none() {
                other_type = Some(format!("{pk_algo} ({pk_fp})"));
            }
            continue;
        }
        if pk_fp == fingerprint {
            return KnownHostCheck::Matched;
        }
        if mismatch.is_none() {
            mismatch = Some(pk_fp);
        }
    }
    if let Some(prev) = mismatch {
        KnownHostCheck::Mismatch(prev)
    } else if let Some(other) = other_type {
        KnownHostCheck::OtherTypeKnown(other)
    } else {
        KnownHostCheck::Unknown
    }
}

/// Checks vault `known_hosts` by `(host, port, algorithm)` (keeping legacy empty-algorithm
/// records working) and falls back to OpenSSH `~/.ssh/known_hosts` text if provided.
fn check_known_hosts(
    known: &[KnownHost],
    openssh_content: Option<&str>,
    host: &str,
    port: u16,
    algorithm: &str,
    fingerprint: &str,
) -> KnownHostCheck {
    let mut exact_mismatch: Option<&str> = None;
    let mut legacy_mismatch: Option<&str> = None;
    let mut vault_other_type: Option<String> = None;
    for k in known.iter().filter(|k| k.host.eq_ignore_ascii_case(host) && k.port == port) {
        if k.algorithm.eq_ignore_ascii_case(algorithm) {
            if k.fingerprint == fingerprint {
                return KnownHostCheck::Matched;
            }
            if exact_mismatch.is_none() {
                exact_mismatch = Some(k.fingerprint.as_str());
            }
        } else if k.algorithm.is_empty() {
            if k.fingerprint == fingerprint {
                return KnownHostCheck::Matched;
            }
            if legacy_mismatch.is_none() {
                legacy_mismatch = Some(k.fingerprint.as_str());
            }
        } else if vault_other_type.is_none() {
            vault_other_type = Some(format!("{} ({})", k.algorithm, k.fingerprint));
        }
    }
    if let Some(prev) = exact_mismatch {
        return KnownHostCheck::Mismatch(prev.to_string());
    }
    let mut openssh_other_type: Option<String> = None;
    if let Some(content) = openssh_content {
        match lookup_openssh_known_hosts(content, host, port, algorithm, fingerprint) {
            KnownHostCheck::Matched => return KnownHostCheck::Matched,
            KnownHostCheck::Mismatch(prev) => return KnownHostCheck::Mismatch(prev),
            KnownHostCheck::OtherTypeKnown(other) => openssh_other_type = Some(other),
            KnownHostCheck::Unknown => {}
        }
    }
    if let Some(prev) = legacy_mismatch {
        return KnownHostCheck::Mismatch(prev.to_string());
    }
    if let Some(other) = vault_other_type.or(openssh_other_type) {
        return KnownHostCheck::OtherTypeKnown(other);
    }
    KnownHostCheck::Unknown
}

/// Formats `HostKeyPrompt.previous` for a non-matching host-key check.
fn host_key_previous(check: KnownHostCheck) -> Option<String> {
    match check {
        KnownHostCheck::Mismatch(prev) => Some(prev),
        KnownHostCheck::OtherTypeKnown(prev) => Some(format!("Different key type already known: {prev}")),
        KnownHostCheck::Matched | KnownHostCheck::Unknown => None,
    }
}

fn read_openssh_known_hosts() -> Option<String> {
    let path = directories::UserDirs::new()?.home_dir().join(".ssh").join("known_hosts");
    std::fs::read_to_string(path).ok()
}

fn normalize_bind_addr(addr: &str) -> String {
    let a = addr.trim().to_ascii_lowercase();
    if a == "*" { String::new() } else { a }
}

fn lookup_remote_forward(map: &HashMap<(String, u32), (String, u16)>, connected_address: &str, connected_port: u32) -> Option<(String, u16)> {
    let addr = normalize_bind_addr(connected_address);
    if let Some(dest) = map.get(&(addr.clone(), connected_port)) {
        return Some(dest.clone());
    }
    // Wildcard bind rules ("" / "0.0.0.0" / "::") match any incoming address on that port.
    for wild in ["", "0.0.0.0", "::"] {
        if let Some(dest) = map.get(&(wild.to_string(), connected_port)) {
            return Some(dest.clone());
        }
    }
    // Treat loopback aliases equivalently when sshd normalizes "localhost" <-> "127.0.0.1"/"::1".
    if matches!(addr.as_str(), "localhost" | "127.0.0.1" | "::1") {
        for lb in ["localhost", "127.0.0.1", "::1"] {
            if let Some(dest) = map.get(&(lb.to_string(), connected_port)) {
                return Some(dest.clone());
            }
        }
    }
    None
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
        let vault_check = check_known_hosts(&self.known, None, &self.host, self.port, &algorithm, &fingerprint);
        let final_check = match vault_check {
            KnownHostCheck::Matched | KnownHostCheck::Mismatch(_) => vault_check,
            KnownHostCheck::Unknown | KnownHostCheck::OtherTypeKnown(_) => {
                let openssh = read_openssh_known_hosts();
                check_known_hosts(&self.known, openssh.as_deref(), &self.host, self.port, &algorithm, &fingerprint)
            }
        };
        match &final_check {
            KnownHostCheck::Matched => {
                say(format!("Host [{}]:{} is known and matches", self.host, self.port));
                return Ok(true);
            }
            KnownHostCheck::Mismatch(_) => {
                say(format!("Host [{}]:{} doesn't match with a known record", self.host, self.port));
            }
            KnownHostCheck::OtherTypeKnown(prev) => {
                say(format!("Host [{}]:{} has a different key type already known: {prev}", self.host, self.port));
            }
            KnownHostCheck::Unknown => {
                say(format!("Host [{}]:{} is unknown", self.host, self.port));
            }
        }
        let previous = host_key_previous(final_check);
        let (tx, rx) = oneshot::channel();
        let _ = self.events.send(SessionEvent::HostKey(HostKeyPrompt {
            host: self.host.clone(),
            port: self.port,
            algorithm,
            fingerprint,
            previous,
            reply: Some(tx),
        }));
        self.ctx.request_repaint();
        Ok(rx.await.unwrap_or(false))
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<client::Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let dest = {
            let map = self.remote_forwards.lock().unwrap();
            lookup_remote_forward(&map, connected_address, connected_port)
        };
        let Some((host, port)) = dest else {
            reply.reject(russh::ChannelOpenFailure::AdministrativelyProhibited).await;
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

    async fn server_channel_open_agent_forward(
        &mut self,
        channel: russh::Channel<client::Msg>,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        if !self.allow_agent_forward || !agent_available() {
            reply.reject(russh::ChannelOpenFailure::AdministrativelyProhibited).await;
            return Ok(());
        }
        reply.accept().await;
        tokio::spawn(async move {
            let _ = forward_agent_channel(channel).await;
        });
        Ok(())
    }
}

pub type SshHandle = Arc<Connected>;

/// Bind recovery to the authenticated account and server, even after reconnecting.
pub struct Connected {
    handle: client::Handle<SshClient>,
    _jump: Option<client::Handle<SshClient>>,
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
    p: &mut ConnectParams,
    events: &std::sync::mpsc::Sender<SessionEvent>,
    ctx: &egui::Context,
    remote_forwards: RemoteForwards,
) -> anyhow::Result<Connected> {
    let say = |s: String| {
        let _ = events.send(SessionEvent::Status(s));
        ctx.request_repaint();
    };
    let fingerprint = Arc::new(Mutex::new(String::new()));
    let known = p.known_hosts.clone();
    let make_client = |host: &str, port: u16, fingerprint, allow_agent_forward| SshClient {
        fingerprint,
        host: host.to_string(),
        port,
        known: known.clone(),
        events: events.clone(),
        ctx: ctx.clone(),
        remote_forwards: remote_forwards.clone(),
        allow_agent_forward,
    };
    if p.target.host.trim().is_empty() {
        anyhow::bail!("Connection failed: the address is empty. Add the host's address.");
    }
    let target_host = p.target.host.clone();
    let target_port = p.target.port;
    let target_keepalive = p.target.keepalive_secs;
    let target_allow_agent = should_forward_agent(&p.target.auth, agent_available());

    let (mut handle, jump_handle) = if let Some(j) = p.jump.as_mut() {
        say(format!("Connecting to jump host {}:{}…", j.host, j.port));
        let mut jh = tokio::time::timeout(
            Duration::from_secs(15),
            client::connect(config(j.keepalive_secs), (j.host.as_str(), j.port), make_client(&j.host, j.port, Arc::default(), false)),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out reaching the jump host"))??;
        let auth_res = authenticate(&mut jh, &j.auth, events, ctx).await;
        j.auth.wipe_secrets();
        auth_res?;
        say(format!("Opening a tunnel to {}:{}…", target_host, target_port));
        let ch = tokio::time::timeout(
            Duration::from_secs(15),
            jh.channel_open_direct_tcpip(target_host.clone(), target_port as u32, "127.0.0.1", 0),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out opening tunnel to {}:{}", target_host, target_port))??;
        let h = tokio::time::timeout(
            Duration::from_secs(15),
            client::connect_stream(config(target_keepalive), ch.into_stream(), make_client(&target_host, target_port, fingerprint.clone(), target_allow_agent)),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out connecting to {}:{} through jump host", target_host, target_port))??;
        (h, Some(jh))
    } else {
        say(format!("Connecting to {}:{}…", target_host, target_port));
        let h = tokio::time::timeout(
            Duration::from_secs(15),
            client::connect(config(target_keepalive), (target_host.as_str(), target_port), make_client(&target_host, target_port, fingerprint.clone(), target_allow_agent)),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timed out after 15 s"))??;
        (h, None)
    };
    say("Authenticating…".into());
    let auth_res = authenticate(&mut handle, &p.target.auth, events, ctx).await;
    p.target.auth.wipe_secrets();
    if let Err(e) = auth_res {
        if let Some(jh) = jump_handle {
            let _ = jh.disconnect(russh::Disconnect::ByApplication, "", "en").await;
        }
        return Err(e);
    }
    let fingerprint = fingerprint.lock().unwrap().clone();
    Ok(Connected {
        handle,
        _jump: jump_handle,
        account: format!("{}@{}:{}", p.target.auth.username, target_host, target_port),
        fingerprint,
    })
}

pub fn start_ssh(mut p: ConnectParams, ctx: egui::Context) -> SessionHandle {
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
        let forward_agent = should_forward_agent(&p.target.auth, agent_available());
        let cols = p.cols;
        let rows = p.rows;
        let env = std::mem::take(&mut p.env);
        let startup = p.startup.take();
        let handle = match open_ssh(&mut p, &ev_tx, &ctx, rf).await {
            Ok(h) => Arc::new(h),
            Err(e) => {
                p.target.auth.wipe_secrets();
                if let Some(j) = p.jump.as_mut() {
                    j.auth.wipe_secrets();
                }
                send(SessionEvent::Closed(format!("{e}")));
                return;
            }
        };
        // Drop ConnectParams before entering the long-lived SSH session loop.
        drop(p);
        *shared2.lock().unwrap() = Some(handle.clone());
        let channel = match async {
            let ch = handle.channel_open_session().await?;
            // Best-effort COLORTERM=truecolor (ignored if sshd only accepts LANG/LC_*).
            if !env.iter().any(|(k, _)| k.eq_ignore_ascii_case("COLORTERM")) {
                let _ = ch.set_env(false, "COLORTERM", "truecolor").await;
            }
            for (k, v) in &env {
                let _ = ch.set_env(false, k.clone(), v.clone()).await;
            }
            if forward_agent {
                let _ = ch.agent_forward(false).await;
            }
            ch.request_pty(false, "xterm-256color", cols as u32, rows as u32, 0, 0, &[]).await?;
            ch.request_shell(true).await?;
            Ok::<_, russh::Error>(ch)
        }
        .await
        {
            Ok(c) => c,
            Err(e) => {
                let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
                if let Some(j) = &handle._jump {
                    let _ = j.disconnect(russh::Disconnect::ByApplication, "", "en").await;
                }
                *shared2.lock().unwrap() = None;
                send(SessionEvent::Closed(format!("Could not open a shell: {e}")));
                return;
            }
        };
        send(SessionEvent::Connected);
        if let Some(s) = startup.as_ref().filter(|s| !s.trim().is_empty()) {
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
        if let Some(j) = &handle._jump {
            let _ = j.disconnect(russh::Disconnect::ByApplication, "", "en").await;
        }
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
    let Some((program, args)) = parse_shell_command(shell) else {
        let _ = ev_tx.send(SessionEvent::Closed("No local shell is set".into()));
        return handle;
    };
    // A relative program is looked up on PATH first, and a missing one fails clearly
    // instead of opening an empty tab.
    let Some(resolved) = find_program(&program) else {
        let _ = ev_tx.send(SessionEvent::Closed(format!("File not found: {program}")));
        return handle;
    };
    // Shell integration (OSC 133 / OSC 7 hooks) for PowerShell, bash, zsh and fish.
    let (extra_args, extra_env) = crate::shell_integration::local_injection(&program, &args);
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
                        let key = (normalize_bind_addr(&rule.bind_address), port);
                        remote_forwards.lock().unwrap().insert(key.clone(), (rule.destination.clone(), rule.destination_port));
                        report(format!("Active: server port {} → {}:{}", port, rule.destination, rule.destination_port));
                        let _ = (&mut stop_rx).await;
                        let _ = ssh.cancel_tcpip_forward(rule.bind_address.clone(), port).await;
                        remote_forwards.lock().unwrap().remove(&key);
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
    let dynamic = rule.kind == ForwardKind::Dynamic;
    let (host, port) = if dynamic {
        tokio::time::timeout(Duration::from_secs(10), socks5_handshake(&mut sock))
            .await
            .map_err(|_| anyhow::anyhow!("SOCKS5 handshake timed out"))??
    } else {
        (rule.destination.clone(), rule.destination_port)
    };
    let ch = match ssh
        .channel_open_direct_tcpip(host, port as u32, peer.ip().to_string(), peer.port() as u32)
        .await
    {
        Ok(ch) => {
            if dynamic {
                socks5_reply(&mut sock, 0x00).await?;
            }
            ch
        }
        Err(e) => {
            if dynamic {
                let code = match &e {
                    russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::AdministrativelyProhibited) => 0x02,
                    russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::ConnectFailed) => 0x05,
                    _ => 0x04,
                };
                let _ = socks5_reply(&mut sock, code).await;
            }
            return Err(e.into());
        }
    };
    let mut stream = ch.into_stream();
    tokio::io::copy_bidirectional(&mut sock, &mut stream).await?;
    Ok(())
}

async fn socks5_reply(sock: &mut tokio::net::TcpStream, code: u8) -> std::io::Result<()> {
    sock.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

/// Minimal SOCKS5 (no authentication, CONNECT only) for dynamic forwarding.
/// Reads the client request and returns `(host, port)` WITHOUT sending the final
/// reply yet, so the caller can dial over SSH first and report success (`0x00`) or
/// an error (`0x04`/`0x05`) accurately.
async fn socks5_handshake(sock: &mut tokio::net::TcpStream) -> anyhow::Result<(String, u16)> {
    let mut head = [0u8; 2];
    sock.read_exact(&mut head).await?;
    anyhow::ensure!(head[0] == 5, "not SOCKS5");
    let mut methods = vec![0u8; head[1] as usize];
    sock.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        let _ = sock.write_all(&[5, 0xFF]).await;
        anyhow::bail!("no acceptable SOCKS5 auth method");
    }
    sock.write_all(&[5, 0]).await?;
    let mut req = [0u8; 4];
    sock.read_exact(&mut req).await?;
    anyhow::ensure!(req[0] == 5, "bad SOCKS5 request version");
    if req[1] != 1 {
        let _ = socks5_reply(sock, 0x07).await;
        anyhow::bail!("only CONNECT is supported");
    }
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
        _ => {
            let _ = socks5_reply(sock, 0x08).await;
            anyhow::bail!("bad address type");
        }
    };
    let mut p = [0u8; 2];
    sock.read_exact(&mut p).await?;
    Ok((host, u16::from_be_bytes(p)))
}

/// Parses a local shell command string into `(program, args)`, handling executable
/// paths that contain spaces (such as `C:\Program Files\PowerShell\7\pwsh.exe`) and
/// quoted programs/arguments.
pub(crate) fn parse_shell_command(shell: &str) -> Option<(String, Vec<String>)> {
    parse_shell_command_with(shell, |p| std::path::Path::new(p).is_file())
}

fn parse_shell_command_with(shell: &str, is_file: impl Fn(&str) -> bool) -> Option<(String, Vec<String>)> {
    let s = shell.trim();
    if s.is_empty() {
        return None;
    }
    // 1. Quoted program at the start: `"C:\Program Files\...\pwsh.exe" -NoLogo`.
    if let Some(q) = s.chars().next().filter(|&c| c == '"' || c == '\'') {
        let rest = &s[q.len_utf8()..];
        if let Some(end) = rest.find(q) {
            let prog = rest[..end].to_string();
            let tail = &rest[end + q.len_utf8()..];
            return (!prog.is_empty()).then(|| (prog, split_shell_args(tail)));
        }
    }
    // 2. The whole trimmed string is an existing executable file (e.g. Windows path with spaces).
    if is_file(s) {
        return Some((s.to_string(), vec![]));
    }
    // 3. Longest prefix before whitespace that looks like a path and exists on disk
    //    (e.g. `C:\Program Files\PowerShell\7\pwsh.exe -NoLogo`).
    if s.contains(['/', '\\']) {
        let bytes = s.as_bytes();
        let mut i = bytes.len();
        while i > 0 {
            i -= 1;
            if bytes[i].is_ascii_whitespace() {
                let prefix = s[..i].trim_end();
                if !prefix.is_empty() && prefix.contains(['/', '\\']) && is_file(prefix) {
                    return Some((prefix.to_string(), split_shell_args(&s[i..])));
                }
            }
        }
    }
    // 4. Standard token splitting (respecting single/double quotes for arguments).
    let mut tokens = split_shell_args(s);
    if tokens.is_empty() {
        return None;
    }
    let prog = tokens.remove(0);
    Some((prog, tokens))
}

/// Splits arguments by whitespace while respecting `'...'` and `"..."` quotes.
/// Backslashes are kept literal outside `\"` so Windows paths like `C:\Users\me` stay intact.
fn split_shell_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut it = s.chars().peekable();
    while let Some(ch) = it.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => {
                quote = None;
            }
            (Some('"'), '\\') if it.peek() == Some(&'"') => {
                cur.push(it.next().unwrap());
            }
            (Some(_), c) => {
                cur.push(c);
            }
            (None, '\'' | '"') => {
                quote = Some(ch);
                in_token = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_token {
                    out.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            (None, c) => {
                cur.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        out.push(cur);
    }
    out
}

/// Forwards an SSH agent channel (`auth-agent@openssh.com`) to the local ssh-agent.
async fn forward_agent_channel(channel: russh::Channel<client::Msg>) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        let sock_path = std::env::var_os("SSH_AUTH_SOCK")
            .filter(|p| !p.is_empty())
            .ok_or_else(|| anyhow::anyhow!("SSH_AUTH_SOCK is not set"))?;
        let mut local = tokio::net::UnixStream::connect(&sock_path).await?;
        let mut remote = channel.into_stream();
        let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
        Ok(())
    }
    #[cfg(windows)]
    {
        const ERROR_PIPE_BUSY: i32 = 231;
        let pipe = agent_pipe();
        let mut local = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                match tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe) {
                    Ok(c) => break Ok::<_, std::io::Error>(c),
                    Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    Err(e) => break Err(e),
                }
            }
        })
        .await
        .map_err(|_| anyhow::anyhow!("Timed out connecting to Windows ssh-agent pipe"))??;
        let mut remote = channel.into_stream();
        let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = channel;
        Ok(())
    }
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

    #[test]
    fn parse_shell_command_handles_windows_paths_with_spaces() {
        let pwsh = r"C:\Program Files\PowerShell\7\pwsh.exe";
        let exists = |p: &str| p == pwsh;
        assert_eq!(
            parse_shell_command_with(pwsh, exists),
            Some((pwsh.to_string(), vec![]))
        );
        assert_eq!(
            parse_shell_command_with(&format!("{pwsh} -NoLogo -NoProfile"), exists),
            Some((pwsh.to_string(), vec!["-NoLogo".into(), "-NoProfile".into()]))
        );
        assert_eq!(
            parse_shell_command_with(&format!("\"{pwsh}\" -NoLogo"), |_| false),
            Some((pwsh.to_string(), vec!["-NoLogo".into()]))
        );
        assert_eq!(
            parse_shell_command_with("sh -c 'echo TERMAI_OK; sleep 1'", |_| false),
            Some(("sh".into(), vec!["-c".into(), "echo TERMAI_OK; sleep 1".into()]))
        );
        assert_eq!(
            parse_shell_command_with("cmd.exe /q /k echo TERMAI_OK", |_| false),
            Some(("cmd.exe".into(), vec!["/q".into(), "/k".into(), "echo".into(), "TERMAI_OK".into()]))
        );
        assert_eq!(parse_shell_command_with("   ", |_| false), None);
    }

    #[test]
    fn multi_algorithm_and_openssh_known_hosts_matching() {
        let key1 = russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap();
        let pub1 = key1.public_key();
        let fp1 = pub1.fingerprint(HashAlg::Sha256).to_string();
        let b64_1 = pub1.to_openssh().unwrap();
        let b64_1_parts: Vec<&str> = b64_1.split_whitespace().collect();

        let key2 = russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap();
        let fp2 = key2.public_key().fingerprint(HashAlg::Sha256).to_string();

        // Vault has ssh-rsa for server; server negotiates ssh-ed25519 -> OtherTypeKnown
        // (warns user that a different key type is already known for this host+port).
        let vault_known = vec![KnownHost {
            host: "box.example.com".into(),
            port: 22,
            algorithm: "ssh-rsa".into(),
            fingerprint: "SHA256:oldrsafp".into(),
        }];
        let other = check_known_hosts(&vault_known, None, "box.example.com", 22, "ssh-ed25519", &fp1);
        assert_eq!(other, KnownHostCheck::OtherTypeKnown("ssh-rsa (SHA256:oldrsafp)".into()));
        assert_eq!(
            host_key_previous(other).as_deref(),
            Some("Different key type already known: ssh-rsa (SHA256:oldrsafp)")
        );
        // Same algorithm with different fingerprint -> Mismatch.
        assert_eq!(
            check_known_hosts(&vault_known, None, "box.example.com", 22, "ssh-rsa", "SHA256:other"),
            KnownHostCheck::Mismatch("SHA256:oldrsafp".into())
        );
        // Legacy empty-algorithm entry still matches.
        let legacy = vec![KnownHost {
            host: "127.0.0.1".into(),
            port: 2222,
            algorithm: String::new(),
            fingerprint: fp1.clone(),
        }];
        assert_eq!(
            check_known_hosts(&legacy, None, "127.0.0.1", 2222, "ssh-ed25519", &fp1),
            KnownHostCheck::Matched
        );
        // OpenSSH ~/.ssh/known_hosts fallback: plain host (port 22) and [host]:port.
        let openssh = format!(
            "# comment\nbox.example.com {} {}\n[custom.local]:2222 {} {}\n",
            b64_1_parts[0], b64_1_parts[1], b64_1_parts[0], b64_1_parts[1]
        );
        assert_eq!(
            check_known_hosts(&vault_known, Some(&openssh), "box.example.com", 22, "ssh-ed25519", &fp1),
            KnownHostCheck::Matched
        );
        // OpenSSH known_hosts has ssh-ed25519, server presents ssh-rsa -> OtherTypeKnown.
        assert_eq!(
            check_known_hosts(&[], Some(&openssh), "box.example.com", 22, "ssh-rsa", "SHA256:newrsa"),
            KnownHostCheck::OtherTypeKnown(format!("ssh-ed25519 ({fp1})"))
        );
        assert_eq!(
            check_known_hosts(&[], Some(&openssh), "custom.local", 2222, "ssh-ed25519", &fp1),
            KnownHostCheck::Matched
        );
        assert_eq!(
            check_known_hosts(&[], Some(&openssh), "custom.local", 2222, "ssh-ed25519", &fp2),
            KnownHostCheck::Mismatch(fp1.clone())
        );
        // Port 22 entry does NOT match port 2222.
        assert_eq!(
            check_known_hosts(&[], Some(&openssh), "box.example.com", 2222, "ssh-ed25519", &fp1),
            KnownHostCheck::Unknown
        );
    }

    #[test]
    fn remote_forward_lookup_checks_bind_address() {
        let mut map = HashMap::new();
        map.insert(("127.0.0.1".to_string(), 8080), ("127.0.0.1".to_string(), 3000));
        map.insert((String::new(), 9090), ("127.0.0.1".to_string(), 4000));
        assert_eq!(lookup_remote_forward(&map, "127.0.0.1", 8080), Some(("127.0.0.1".into(), 3000)));
        assert_eq!(lookup_remote_forward(&map, "localhost", 8080), Some(("127.0.0.1".into(), 3000)));
        assert_eq!(lookup_remote_forward(&map, "10.0.0.5", 8080), None);
        assert_eq!(lookup_remote_forward(&map, "10.0.0.5", 9090), Some(("127.0.0.1".into(), 4000)));
        assert_eq!(lookup_remote_forward(&map, "127.0.0.1", 9999), None);
    }

    #[test]
    fn auth_wipe_secrets_clears_credentials() {
        let mut auth = Auth {
            username: "deploy".into(),
            password: Some("hunter2".into()),
            private_key: Some("PRIVATE KEY".into()),
            passphrase: Some("pass".into()),
            use_agent: true,
            forward_agent: false,
        };
        auth.wipe_secrets();
        assert!(auth.password.is_none());
        assert!(auth.private_key.is_none());
        assert!(auth.passphrase.is_none());
        assert_eq!(auth.username, "deploy");
        assert!(auth.use_agent);
        assert!(!auth.forward_agent);
    }

    #[test]
    fn forward_agent_defaults_off_and_is_independent_of_use_agent() {
        let def = Auth::default();
        assert!(!def.forward_agent);
        assert!(!should_forward_agent(&def, true));

        // Agent authentication alone must NEVER enable agent forwarding.
        let auth_only = Auth {
            username: "deploy".into(),
            use_agent: true,
            forward_agent: false,
            ..Default::default()
        };
        assert!(!should_forward_agent(&auth_only, true));

        // Agent forwarding requires both explicit opt-in and an available agent.
        let fwd = Auth {
            username: "deploy".into(),
            use_agent: false,
            forward_agent: true,
            ..Default::default()
        };
        assert!(!should_forward_agent(&fwd, false));
        assert!(should_forward_agent(&fwd, true));
    }

    #[test]
    fn socks5_handshake_defers_reply_until_caller_dials() {
        let rt = runtime();
        rt.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut sock, _) = listener.accept().await.unwrap();
                let target = socks5_handshake(&mut sock).await.unwrap();
                assert_eq!(target, ("example.com".to_string(), 443));
                // Caller simulates dial failure and sends SOCKS5 connection refused (0x05).
                socks5_reply(&mut sock, 0x05).await.unwrap();
            });
            let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
            client.write_all(&[5, 1, 0]).await.unwrap();
            let mut greet = [0u8; 2];
            client.read_exact(&mut greet).await.unwrap();
            assert_eq!(greet, [5, 0]);
            let mut req = vec![5, 1, 0, 3, 11];
            req.extend_from_slice(b"example.com");
            req.extend_from_slice(&443u16.to_be_bytes());
            client.write_all(&req).await.unwrap();
            let mut rep = [0u8; 10];
            client.read_exact(&mut rep).await.unwrap();
            assert_eq!(rep[0], 5);
            assert_eq!(rep[1], 0x05);
            server.await.unwrap();
        });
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
