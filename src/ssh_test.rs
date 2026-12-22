//! End-to-end test: a small SSH server inside the test process, then TermAI's
//! client connects with a password, accepts the host key, opens a shell, sends
//! data and runs a local port-forward through it.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use russh::server::{self, Msg, Server as _, Session};
use russh::{Channel, ChannelId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::session::{self, SessionCmd, SessionEvent};

#[derive(Clone, Default)]
struct TestServer {
    shell: Option<ChannelId>,
}

impl server::Server for TestServer {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        Self::default()
    }
}

impl server::Handler for TestServer {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<server::Auth, Self::Error> {
        Ok(if user == "tester" && password == "secret" { server::Auth::Accept } else { server::Auth::reject() })
    }

    async fn auth_publickey(&mut self, user: &str, _key: server::VerifiedPublicKey<'_>) -> Result<server::Auth, Self::Error> {
        Ok(if user == "keyuser" { server::Auth::Accept } else { server::Auth::reject() })
    }

    async fn auth_keyboard_interactive<'a>(&'a mut self, user: &str, _sub: &str, response: Option<server::Response<'a>>) -> Result<server::Auth, Self::Error> {
        if user != "otpuser" {
            return Ok(server::Auth::reject());
        }
        match response {
            None => Ok(server::Auth::Partial {
                name: "".into(),
                instructions: "Two-step sign-in".into(),
                prompts: vec![("Verification code: ".into(), true)].into(),
            }),
            Some(mut r) => Ok(if r.next().as_deref() == Some(b"123456".as_slice()) { server::Auth::Accept } else { server::Auth::reject() }),
        }
    }

    async fn channel_open_session(&mut self, _c: Channel<Msg>, reply: server::ChannelOpenHandle, _s: &mut Session) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        self.shell = Some(channel);
        session.data(channel, b"WELCOME\r\n$ ".to_vec())?;
        Ok(())
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
        if self.shell != Some(channel) {
            return Ok(());
        }
        let mut out = b"echo:".to_vec();
        out.extend_from_slice(data);
        session.data(channel, out)?;
        Ok(())
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _oa: &str,
        _op: u32,
        reply: server::ChannelOpenHandle,
        _s: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        let host = host.to_string();
        tokio::spawn(async move {
            if let Ok(mut sock) = tokio::net::TcpStream::connect((host.as_str(), port as u16)).await {
                let mut stream = channel.into_stream();
                let _ = tokio::io::copy_bidirectional(&mut sock, &mut stream).await;
            }
        });
        Ok(())
    }
}

/// A server whose only use is SFTP, for one connection.
struct SftpOnly {
    srv: Option<crate::sftp_ops::tests::server::Srv>,
    channel: Option<Channel<Msg>>,
}

impl server::Handler for SftpOnly {
    type Error = russh::Error;

    async fn auth_password(&mut self, _user: &str, _password: &str) -> Result<server::Auth, Self::Error> {
        Ok(server::Auth::Accept)
    }

    async fn channel_open_session(&mut self, c: Channel<Msg>, reply: server::ChannelOpenHandle, _s: &mut Session) -> Result<(), Self::Error> {
        self.channel = Some(c);
        reply.accept().await;
        Ok(())
    }

    async fn subsystem_request(&mut self, channel: ChannelId, name: &str, session: &mut Session) -> Result<(), Self::Error> {
        match (name, self.channel.take(), self.srv.take()) {
            ("sftp", Some(c), Some(srv)) => {
                session.channel_success(channel)?;
                russh_sftp::server::run(c.into_stream(), srv).await;
            }
            _ => session.channel_failure(channel)?,
        }
        Ok(())
    }
}

/// Connects TermAI's own client to an SSH server that serves files with `srv`.
/// The connection lasts as long as the returned session.
pub(crate) fn connect_sftp(srv: crate::sftp_ops::tests::server::Srv) -> (session::SessionHandle, session::SshHandle) {
    let rt = session::runtime();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = Arc::new(server::Config {
        keys: vec![russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap()],
        ..Default::default()
    });
    rt.spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        if let Ok(running) = server::run_stream(config, sock, SftpOnly { srv: Some(srv), channel: None }).await {
            let _ = running.await;
        }
    });
    let params = session::ConnectParams {
        target: session::SshTarget {
            host: "127.0.0.1".into(),
            port,
            auth: session::Auth { username: "tester".into(), password: Some("secret".into()), private_key: None, passphrase: None, use_agent: false, forward_agent: false },
            keepalive_secs: 0,
        },
        jump: None,
        cols: 80,
        rows: 24,
        known_hosts: vec![],
        env: vec![],
        startup: None,
    };
    let h = session::start_ssh(params, egui::Context::default());
    let mut ssh = None;
    assert!(
        wait_for(&h, 20, |ev| {
            match ev {
                SessionEvent::HostKey(mut p) => {
                    let _ = p.reply.take().unwrap().send(true);
                }
                SessionEvent::Closed(m) => panic!("closed early: {m}"),
                _ => {}
            }
            ssh = h.ssh.lock().unwrap().clone();
            ssh.is_some()
        }),
        "not connected"
    );
    (h, ssh.unwrap())
}

fn wait_for(h: &session::SessionHandle, secs: u64, mut f: impl FnMut(SessionEvent) -> bool) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(secs);
    while std::time::Instant::now() < deadline {
        if let Ok(ev) = h.events.recv_timeout(Duration::from_millis(100)) {
            if f(ev) {
                return true;
            }
        }
    }
    false
}

#[test]
fn ssh_password_shell_and_local_forward() {
    let rt = session::runtime();
    // SSH server on a free port.
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let ssh_port = listener.local_addr().unwrap().port();
    let config = Arc::new(server::Config {
        keys: vec![russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap()],
        auth_rejection_time: Duration::from_millis(10),
        auth_rejection_time_initial: Some(Duration::from_millis(0)),
        ..Default::default()
    });
    rt.spawn(async move {
        let mut s = TestServer::default();
        let _ = s.run_on_socket(config, &listener).await;
    });
    // A TCP echo service to forward to.
    let echo = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let echo_port = echo.local_addr().unwrap().port();
    rt.spawn(async move {
        while let Ok((mut sock, _)) = echo.accept().await {
            tokio::spawn(async move {
                let mut buf = [0u8; 64];
                while let Ok(n) = sock.read(&mut buf).await {
                    if n == 0 || sock.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });

    let ctx = egui::Context::default();
    let params = session::ConnectParams {
        target: session::SshTarget {
            host: "127.0.0.1".into(),
            port: ssh_port,
            auth: session::Auth { username: "tester".into(), password: Some("secret".into()), private_key: None, passphrase: None, use_agent: false, forward_agent: false },
            keepalive_secs: 30,
        },
        jump: None,
        cols: 80,
        rows: 24,
        known_hosts: vec![],
        env: vec![],
        startup: None,
    };
    let h = session::start_ssh(params, ctx.clone());

    // 1. Unknown host key: the client asks; we trust it.
    let mut fingerprint = String::new();
    assert!(
        wait_for(&h, 10, |ev| match ev {
            SessionEvent::HostKey(mut p) => {
                fingerprint = p.fingerprint.clone();
                let _ = p.reply.take().unwrap().send(true);
                true
            }
            SessionEvent::Closed(m) => panic!("closed early: {m}"),
            _ => false,
        }),
        "no host-key prompt"
    );
    assert!(fingerprint.starts_with("SHA256:"), "fingerprint {fingerprint}");

    // 2. Connected and the shell greets us.
    let mut out = String::new();
    assert!(wait_for(&h, 10, |ev| {
        match ev {
            SessionEvent::Output(b) => out.push_str(&String::from_utf8_lossy(&b)),
            SessionEvent::Closed(m) => panic!("closed: {m}"),
            _ => {}
        }
        out.contains("WELCOME")
    }));

    // 3. Typing reaches the server.
    h.cmd.send(SessionCmd::Data(b"ls\r".to_vec())).unwrap();
    assert!(wait_for(&h, 10, |ev| {
        if let SessionEvent::Output(b) = ev {
            out.push_str(&String::from_utf8_lossy(&b));
        }
        out.contains("echo:ls")
    }));

    // 4. Local port forwarding through the SSH connection.
    let ssh = h.ssh.lock().unwrap().clone().expect("ssh handle");
    let fwd_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let fwd_port = fwd_listener.local_addr().unwrap().port();
    drop(fwd_listener);
    let rule = crate::vault::PortForward { local_port: fwd_port, destination: "127.0.0.1".into(), destination_port: echo_port, ..Default::default() };
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = session::start_forward(ssh, h.remote_forwards.clone(), rule, tx, ctx);
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(SessionEvent::ForwardStatus(_, m)) => assert!(m.starts_with("Active"), "{m}"),
        _ => panic!("no forward status"),
    }
    let reply = rt.block_on(async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", fwd_port)).await.unwrap();
        s.write_all(b"ping").await.unwrap();
        let mut buf = [0u8; 4];
        tokio::time::timeout(Duration::from_secs(5), s.read_exact(&mut buf)).await.unwrap().unwrap();
        buf
    });
    assert_eq!(&reply, b"ping");
    let _ = stop.send(());

    // 5. Wrong password is refused with a clear message.
    let bad = session::ConnectParams {
        target: session::SshTarget {
            host: "127.0.0.1".into(),
            port: ssh_port,
            auth: session::Auth { username: "tester".into(), password: Some("nope".into()), private_key: None, passphrase: None, use_agent: false, forward_agent: false },
            keepalive_secs: 0,
        },
        jump: None,
        cols: 80,
        rows: 24,
        known_hosts: vec![crate::vault::KnownHost { host: "127.0.0.1".into(), port: ssh_port, algorithm: String::new(), fingerprint: fingerprint.clone() }],
        env: vec![],
        startup: None,
    };
    let h2 = session::start_ssh(bad, egui::Context::default());
    let mut closed = String::new();
    assert!(wait_for(&h2, 10, |ev| match ev {
        SessionEvent::HostKey(_) => panic!("saved key should be trusted without asking"),
        SessionEvent::Closed(m) => {
            closed = m;
            true
        }
        _ => false,
    }));
    assert!(closed.contains("Authentication failed"), "{closed}");
    // 6. Key login with a freshly generated Ed25519 key (OpenSSH format, like the Keychain makes).
    let key = russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap();
    let pem = key.to_openssh(russh::keys::ssh_key::LineEnding::LF).unwrap().to_string();
    let kp = session::ConnectParams {
        target: session::SshTarget {
            host: "127.0.0.1".into(),
            port: ssh_port,
            auth: session::Auth { username: "keyuser".into(), password: None, private_key: Some(pem), passphrase: None, use_agent: false, forward_agent: false },
            keepalive_secs: 0,
        },
        jump: None,
        cols: 80,
        rows: 24,
        known_hosts: vec![crate::vault::KnownHost { host: "127.0.0.1".into(), port: ssh_port, algorithm: String::new(), fingerprint: fingerprint.clone() }],
        env: vec![],
        startup: None,
    };
    let h3 = session::start_ssh(kp, egui::Context::default());
    assert!(wait_for(&h3, 10, |ev| match ev {
        SessionEvent::Connected => true,
        SessionEvent::Closed(m) => panic!("key login failed: {m}"),
        _ => false,
    }));
    let _ = h3.cmd.send(SessionCmd::Close);

    // 8. Keyboard-interactive: the server asks for a code; the person answers on screen.
    let kp = session::ConnectParams {
        target: session::SshTarget {
            host: "127.0.0.1".into(),
            port: ssh_port,
            auth: session::Auth { username: "otpuser".into(), password: None, private_key: None, passphrase: None, use_agent: false, forward_agent: false },
            keepalive_secs: 0,
        },
        jump: None,
        cols: 80,
        rows: 24,
        known_hosts: vec![crate::vault::KnownHost { host: "127.0.0.1".into(), port: ssh_port, algorithm: String::new(), fingerprint: fingerprint.clone() }],
        env: vec![],
        startup: None,
    };
    let h5 = session::start_ssh(kp, egui::Context::default());
    let mut asked = false;
    let mut log = vec![];
    assert!(wait_for(&h5, 10, |ev| match ev {
        SessionEvent::Prompts(mut p) => {
            assert_eq!(p.prompts[0].0, "Verification code: ");
            assert!(p.instructions.contains("Two-step"));
            asked = true;
            let _ = p.reply.take().unwrap().send(Some(vec!["123456".into()]));
            false
        }
        SessionEvent::Status(m) => {
            log.push(m);
            false
        }
        SessionEvent::Connected => true,
        SessionEvent::Closed(m) => panic!("keyboard-interactive failed: {m}"),
        _ => false,
    }));
    assert!(asked);
    assert!(log.iter().any(|l| l.ends_with("is known and matches")), "{log:?}");
    let _ = h5.cmd.send(SessionCmd::Close);

    // 7. Through a jump host (the same test server tunnels to itself).
    let pw = session::Auth { username: "tester".into(), password: Some("secret".into()), private_key: None, passphrase: None, use_agent: false, forward_agent: false };
    let hop = session::SshTarget { host: "127.0.0.1".into(), port: ssh_port, auth: pw.clone(), keepalive_secs: 0 };
    let jp = session::ConnectParams {
        target: hop.clone(),
        jump: Some(hop),
        cols: 80,
        rows: 24,
        known_hosts: vec![crate::vault::KnownHost { host: "127.0.0.1".into(), port: ssh_port, algorithm: String::new(), fingerprint: fingerprint.clone() }],
        env: vec![],
        startup: None,
    };
    let h4 = session::start_ssh(jp, egui::Context::default());
    let mut jout = String::new();
    assert!(wait_for(&h4, 10, |ev| match ev {
        SessionEvent::Output(b) => {
            jout.push_str(&String::from_utf8_lossy(&b));
            jout.contains("WELCOME")
        }
        SessionEvent::Closed(m) => panic!("jump failed: {m}"),
        _ => false,
    }));
    let _ = h4.cmd.send(SessionCmd::Close);
    let _ = h.cmd.send(SessionCmd::Close);
}
