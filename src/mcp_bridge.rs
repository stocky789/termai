//! TermAI's tools for coding agents that can't take them over the ACP connection
//! (Antigravity, custom agents), and for Codex, whose settings for a tool server only
//! apply to one named in its own configuration.
//!
//! Every agent can start an MCP server as a program, so it starts `termai --mcp-bridge`:
//! a small process that passes each line between the agent (stdin/stdout) and the TermAI
//! window that runs the agent (a loopback socket). The address and a one-time token come
//! in the environment. What the tools do, and what needs the person's OK, is decided in
//! the window (acp.rs), whoever is on the other end.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

pub const ARG: &str = "--mcp-bridge";
pub const ENV: &str = "TERMAI_BRIDGE";
const TOKEN_LEN: usize = 64;
const MAX_CONNS: usize = 8;
const MAX_CALLS: usize = 32;
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// `termai --mcp-bridge`: carries MCP until either side closes. None for a normal start.
pub fn startup() -> Option<i32> {
    if std::env::args().nth(1).as_deref() != Some(ARG) {
        return None;
    }
    let addr = std::env::var(ENV).unwrap_or_default();
    Some(match connect(&addr) {
        Ok(s) => {
            carry(s, std::io::stdin(), std::io::stdout());
            0
        }
        Err(e) => {
            eprintln!("TermAI isn't reachable: {e}");
            1
        }
    })
}

/// Connects to the window: `addr` is "port:token".
fn connect(addr: &str) -> Result<TcpStream, String> {
    let (port, token) = addr.split_once(':').ok_or("no address")?;
    let port: u16 = port.parse().map_err(|_| "bad address")?;
    if token.len() != TOKEN_LEN {
        return Err("bad token".into());
    }
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    let _ = s.set_nodelay(true);
    s.write_all(token.as_bytes()).map_err(|e| e.to_string())?;
    Ok(s)
}

fn copy(mut from: impl Read, mut to: impl Write) {
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        if to.write_all(&buf[..n]).is_err() {
            break;
        }
        loop {
            match to.flush() {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return,
            }
        }
    }
}

fn carry(s: TcpStream, input: impl Read + Send + 'static, output: impl Write) {
    let Ok(up) = s.try_clone() else { return };
    std::thread::spawn(move || {
        copy(input, &up);
        // The agent closed its end: the other direction ends with it.
        let _ = up.shutdown(Shutdown::Both);
    });
    copy(s, output);
}

/// Answers one MCP request: (method, params) → `{"result": …}` or `{"error": …}`.
pub type Handler = Arc<dyn Fn(&str, &Value) -> Value + Send + Sync>;

/// Handle to a running [`Bridge`]; closing or dropping it stops accepting new
/// connections and shuts down active client sockets.
pub struct BridgeHandle {
    port: u16,
    closed: Arc<AtomicBool>,
    active: Arc<Mutex<HashMap<u64, TcpStream>>>,
}

impl BridgeHandle {
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let streams: Vec<TcpStream> = {
            let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
            map.drain().map(|(_, s)| s).collect()
        };
        for s in streams {
            let _ = s.shutdown(Shutdown::Both);
        }
        wake(self.port);
    }
}

impl Drop for BridgeHandle {
    fn drop(&mut self) {
        self.close();
    }
}

struct CountGuard(Arc<AtomicUsize>);

impl Drop for CountGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct StreamGuard {
    active: Arc<Mutex<HashMap<u64, TcpStream>>>,
    id: u64,
}

impl Drop for StreamGuard {
    fn drop(&mut self) {
        self.active.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.id);
    }
}

fn try_acquire(counter: &AtomicUsize, max: usize) -> bool {
    let mut n = counter.load(Ordering::SeqCst);
    loop {
        if n >= max {
            return false;
        }
        match counter.compare_exchange_weak(n, n + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(cur) => n = cur,
        }
    }
}

/// The window's end, for one agent.
pub struct Bridge {
    listener: TcpListener,
    port: u16,
    token: String,
    single_use: bool,
}

impl Bridge {
    pub fn bind() -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
        Ok(Self { listener, port, token, single_use: false })
    }

    /// Consumes the token on the first valid auth so subsequent connections are rejected.
    pub fn single_use(mut self) -> Self {
        self.single_use = true;
        self
    }

    /// The program an agent starts.
    pub fn program() -> Result<String, String> {
        #[cfg(test)]
        {
            // The tests' own program has no bridge: the built app next to it does.
            if let Some(exe) = option_env!("CARGO_BIN_EXE_termai") {
                return Ok(exe.to_string());
            }
            let name = format!("termai{}", std::env::consts::EXE_SUFFIX);
            if let Ok(cur) = std::env::current_exe() {
                if let Some(dir) = cur.parent() {
                    let profile_dir = if dir.file_name().and_then(|n| n.to_str()) == Some("deps") {
                        dir.parent().unwrap_or(dir)
                    } else {
                        dir
                    };
                    let cand = profile_dir.join(&name);
                    if cand.exists() {
                        return Ok(cand.to_string_lossy().into_owned());
                    }
                }
            }
            let exe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug").join(name);
            Ok(exe.to_string_lossy().into_owned())
        }
        #[cfg(not(test))]
        std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
    }

    /// What `ENV` holds for the program.
    pub fn address(&self) -> String {
        format!("{}:{}", self.port, self.token)
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Serves the agent's connections until the returned [`BridgeHandle`] is closed or dropped.
    pub fn serve(self, handler: Handler) -> BridgeHandle {
        let closed = Arc::new(AtomicBool::new(false));
        let active: Arc<Mutex<HashMap<u64, TcpStream>>> = Arc::new(Mutex::new(HashMap::new()));
        let handle = BridgeHandle {
            port: self.port,
            closed: closed.clone(),
            active: active.clone(),
        };
        let active_conns = Arc::new(AtomicUsize::new(0));
        let active_calls = Arc::new(AtomicUsize::new(0));
        let next_conn = Arc::new(AtomicU64::new(1));
        let token_used = self.single_use.then(|| Arc::new(AtomicBool::new(false)));
        std::thread::spawn(move || {
            for s in self.listener.incoming() {
                if closed.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(s) = s else { continue };
                if !try_acquire(&active_conns, MAX_CONNS) {
                    drop(s);
                    continue;
                }
                let conn_guard = CountGuard(active_conns.clone());
                let Ok(tracked) = s.try_clone() else {
                    drop(s);
                    continue;
                };
                let conn_id = next_conn.fetch_add(1, Ordering::SeqCst);
                {
                    let mut map = active.lock().unwrap_or_else(|e| e.into_inner());
                    if closed.load(Ordering::SeqCst) {
                        drop(map);
                        drop(tracked);
                        drop(s);
                        break;
                    }
                    map.insert(conn_id, tracked);
                }
                let stream_guard = StreamGuard { active: active.clone(), id: conn_id };
                let (token, handler, closed, active_calls, token_used) = (
                    self.token.clone(),
                    handler.clone(),
                    closed.clone(),
                    active_calls.clone(),
                    token_used.clone(),
                );
                std::thread::spawn(move || {
                    let _conn_guard = conn_guard;
                    let _stream_guard = stream_guard;
                    let _ = connection(s, &token, token_used.as_deref(), &closed, &active_calls, handler);
                });
            }
        });
        handle
    }
}

/// Lets a listener whose agent is gone notice it.
pub fn wake(port: u16) {
    let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(200));
}

#[derive(Debug, PartialEq, Eq)]
enum ReadLine {
    Line(String),
    Eof,
    TooLong,
}

fn read_line_bounded(reader: &mut impl BufRead, max: usize) -> std::io::Result<ReadLine> {
    let mut buf = Vec::new();
    loop {
        let avail = match reader.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if avail.is_empty() {
            if buf.is_empty() {
                return Ok(ReadLine::Eof);
            }
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            return String::from_utf8(buf)
                .map(ReadLine::Line)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e));
        }
        if let Some(pos) = avail.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if buf.len() + take > max {
                reader.consume(take);
                return Ok(ReadLine::TooLong);
            }
            buf.extend_from_slice(&avail[..pos]);
            reader.consume(take);
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            return String::from_utf8(buf)
                .map(ReadLine::Line)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e));
        }
        let len = avail.len();
        if buf.len() + len > max {
            return Ok(ReadLine::TooLong);
        }
        buf.extend_from_slice(avail);
        reader.consume(len);
    }
}

fn connection(
    mut s: TcpStream,
    token: &str,
    token_used: Option<&AtomicBool>,
    closed: &AtomicBool,
    active_calls: &Arc<AtomicUsize>,
    handler: Handler,
) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut got = [0u8; TOKEN_LEN];
    s.read_exact(&mut got)?;
    // (Compared in full, whatever differs.)
    if token.len() != TOKEN_LEN || got.iter().zip(token.as_bytes()).fold(0, |d, (a, b)| d | (a ^ b)) != 0 {
        return Ok(());
    }
    if let Some(used) = token_used {
        if used.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
    }
    if closed.load(Ordering::SeqCst) {
        return Ok(());
    }
    s.set_read_timeout(None)?;
    let _ = s.set_nodelay(true);
    let out = Arc::new(Mutex::new(s.try_clone()?));
    let reply = |out: &Mutex<TcpStream>, id: Value, mut answer: Value| {
        answer["jsonrpc"] = "2.0".into();
        answer["id"] = id;
        let mut w = out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = w.write_all(format!("{answer}\n").as_bytes());
    };
    let mut reader = BufReader::new(s);
    loop {
        if closed.load(Ordering::SeqCst) {
            break;
        }
        let line = match read_line_bounded(&mut reader, MAX_LINE_BYTES)? {
            ReadLine::Line(line) => line,
            ReadLine::Eof | ReadLine::TooLong => break,
        };
        if closed.load(Ordering::SeqCst) {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            reply(&out, Value::Null, json!({"error": {"code": -32700, "message": "Parse error"}}));
            continue;
        };
        let Some(obj) = msg.as_object() else {
            reply(&out, Value::Null, json!({"error": {"code": -32600, "message": "Invalid Request"}}));
            continue;
        };
        let id = obj.get("id").filter(|i| !i.is_null());
        let method = obj.get("method").and_then(Value::as_str);
        // Notifications (no id) need nothing; an object with id and missing/non-string method is invalid.
        let (Some(method), Some(id)) = (method, id) else {
            if let Some(id) = id {
                reply(&out, id.clone(), json!({"error": {"code": -32600, "message": "Invalid Request"}}));
            }
            continue;
        };
        let (method, id, params) = (method.to_string(), id.clone(), obj.get("params").cloned().unwrap_or(Value::Null));
        if method == "tools/call" {
            if try_acquire(active_calls, MAX_CALLS) {
                let guard = CountGuard(active_calls.clone());
                // Commands can take minutes, and the person's answers too.
                let (out, handler) = (out.clone(), handler.clone());
                std::thread::spawn(move || {
                    let _guard = guard;
                    reply(&out, id, handler(&method, &params));
                });
            } else {
                reply(&out, id, json!({"error": {"code": -32000, "message": "Too many concurrent tool calls"}}));
            }
        } else {
            reply(&out, id, handler(&method, &params));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo() -> Handler {
        Arc::new(|m, p| json!({"result": {"method": m, "params": p}}))
    }

    #[test]
    fn carries_requests_and_answers() {
        let b = Bridge::bind().unwrap();
        let addr = b.address();
        let handle = b.serve(echo());
        let s = connect(&addr).unwrap();
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let input = std::io::Cursor::new(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/list\",\"params\":{\"a\":1}}\n".to_vec());
        // (The agent keeps its end open until it has the answer.)
        let (hold, held) = std::io::pipe().unwrap();
        let mut out = std::io::pipe().unwrap();
        let w = out.1;
        std::thread::spawn(move || carry(s, input.chain(hold), w));
        let mut line = String::new();
        BufReader::new(&mut out.0).read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v, json!({"jsonrpc": "2.0", "id": 7, "result": {"method": "tools/list", "params": {"a": 1}}}));
        drop(held);
        handle.close();
    }

    #[test]
    fn refuses_a_wrong_token() {
        let b = Bridge::bind().unwrap();
        let port = b.port();
        let handle = b.serve(echo());
        let mut s = connect(&format!("{port}:{}", "0".repeat(TOKEN_LEN))).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let _ = s.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n");
        let mut got = vec![];
        let _ = s.read_to_end(&mut got);
        assert!(got.is_empty());
        handle.close();
    }

    #[test]
    fn single_use_token_rejects_second_connection() {
        let b = Bridge::bind().unwrap().single_use();
        let port = b.port();
        let addr = b.address();
        let handle = b.serve(echo());

        // A wrong token must not consume the single-use token.
        let mut wrong = connect(&format!("{port}:{}", "0".repeat(TOKEN_LEN))).unwrap();
        wrong.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut discarded = vec![];
        let _ = wrong.read_to_end(&mut discarded);
        assert!(discarded.is_empty());

        // First valid connection succeeds.
        let mut first = connect(&addr).unwrap();
        first.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        writeln!(first, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).unwrap();
        let mut line = String::new();
        BufReader::new(first.try_clone().unwrap()).read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], 1);

        // Second connection with the same token is rejected.
        let mut second = connect(&addr).unwrap();
        second.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let _ = writeln!(second, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
        let mut got = vec![];
        let _ = second.read_to_end(&mut got);
        assert!(got.is_empty(), "second connection should be closed without a reply");

        handle.close();
    }

    #[test]
    fn close_tears_down_active_idle_connection_promptly() {
        let b = Bridge::bind().unwrap();
        let addr = b.address();
        let handle = b.serve(echo());

        let mut s = connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        // Verify the connection is authenticated and active.
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["id"], 1);

        // Close the bridge while the client sits idle; the socket must tear down promptly.
        let started = std::time::Instant::now();
        let closer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            handle.close();
        });
        let mut buf = [0u8; 16];
        let res = s.read(&mut buf);
        closer.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2), "close took {:?}", started.elapsed());
        assert!(
            !matches!(&res, Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)),
            "read timed out instead of tearing down: {res:?}"
        );
        assert!(matches!(res, Ok(0) | Err(_)), "expected EOF or socket reset, got {res:?}");
    }

    #[test]
    fn malformed_json_invalid_requests_and_bad_token_length() {
        // Bad token length fails in connect() before connecting.
        assert!(connect("12345:short").is_err());
        assert!(connect(&format!("12345:{}", "a".repeat(TOKEN_LEN + 1))).is_err());

        let b = Bridge::bind().unwrap();
        let addr = b.address();
        let handle = b.serve(echo());
        let mut s = connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());
        let mut next = || {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };

        // Malformed JSON -> -32700 Parse error.
        writeln!(s, "{{not json").unwrap();
        let v = next();
        assert_eq!(v["error"]["code"], -32700);
        assert_eq!(v["id"], Value::Null);

        // Object with non-null id and missing method -> -32600 Invalid Request.
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 42})).unwrap();
        let v = next();
        assert_eq!(v["error"]["code"], -32600);
        assert_eq!(v["id"], 42);

        // Object with non-null id and non-string method -> -32600 Invalid Request.
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": "req-2", "method": 99})).unwrap();
        let v = next();
        assert_eq!(v["error"]["code"], -32600);
        assert_eq!(v["id"], "req-2");

        // JSON array batch -> -32600 Invalid Request.
        writeln!(s, "[{}]", json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"})).unwrap();
        let v = next();
        assert_eq!(v["error"]["code"], -32600);
        assert_eq!(v["id"], Value::Null);

        // Connection stays usable after errors.
        writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 9, "method": "ping"})).unwrap();
        let v = next();
        assert_eq!(v["id"], 9);
        assert_eq!(v["result"]["method"], "ping");

        handle.close();
    }

    #[test]
    fn concurrent_tools_call_preserves_jsonl_framing() {
        let b = Bridge::bind().unwrap();
        let addr = b.address();
        let handler: Handler = Arc::new(|_m, p| {
            let i = p["i"].as_u64().unwrap_or(0);
            std::thread::sleep(Duration::from_millis((i % 5) * 5));
            json!({"result": {"i": i, "payload": "x".repeat(512)}})
        });
        let handle = b.serve(handler);
        let mut s = connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());

        const N: u64 = 16;
        for i in 0..N {
            writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"i": i}})).unwrap();
        }
        let mut seen = std::collections::HashSet::new();
        for _ in 0..N {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            let id = v["id"].as_u64().unwrap();
            assert_eq!(v["result"]["i"].as_u64(), Some(id));
            assert_eq!(v["result"]["payload"].as_str().map(str::len), Some(512));
            assert!(seen.insert(id), "duplicate id {id}");
        }
        assert_eq!(seen.len() as u64, N);
        handle.close();
    }

    #[test]
    fn bounded_line_reader_rejects_oversized_lines() {
        let mut r = BufReader::new(std::io::Cursor::new(b"short\n0123456789abcdef\n"));
        assert_eq!(read_line_bounded(&mut r, 10).unwrap(), ReadLine::Line("short".into()));
        assert_eq!(read_line_bounded(&mut r, 10).unwrap(), ReadLine::TooLong);
    }
}
