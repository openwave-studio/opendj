//! Loopback-only, stateless Streamable HTTP for the live deck tools.

use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const MAX_HEADERS: usize = 8192;
const MAX_BODY: usize = 8192;
const TIMEOUT: Duration = Duration::from_secs(2);
const BAD_REQUEST: &str = "400 Bad Request";

pub enum Action {
    State,
    Load { deck: usize, track_id: usize },
}

pub type ToolResult = Result<Value, String>;
pub type Dispatch = (Action, Instant, SyncSender<ToolResult>);

pub struct Server {
    pub address: SocketAddr,
    pub token: String,
    pub requests: Receiver<Dispatch>,
    stop: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
}

impl Server {
    pub fn start() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let bearer = format!("Bearer {token}");
        let host = address.to_string();
        let (send, requests) = mpsc::sync_channel::<Dispatch>(1);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let connected = Arc::new(AtomicBool::new(false));
        let client = connected.clone();
        std::thread::Builder::new()
            .name("live-mcp".into())
            .spawn(move || {
                while !stopping.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            // Accepted Windows sockets may inherit the listener's
                            // nonblocking mode; per-request deadlines require a
                            // blocking stream, not an immediate WouldBlock reset.
                            if stream.set_nonblocking(false).is_err() {
                                continue;
                            }
                            let reply =
                                read_request(&mut stream, &host, &bearer).and_then(|body| {
                                    if stopping.load(Ordering::Acquire) {
                                        return Err("503 Service Unavailable");
                                    }
                                    client.store(true, Ordering::Release);
                                    Ok(rpc(&body, |action| {
                                        if stopping.load(Ordering::Acquire) {
                                            return Err("Live MCP is disabled.".into());
                                        }
                                        let (reply, result) = mpsc::sync_channel(1);
                                        send.try_send((action, Instant::now() + TIMEOUT, reply))
                                            .map_err(|_| {
                                                "The app cannot accept a request.".to_string()
                                            })?;
                                        result
                                            .recv_timeout(TIMEOUT)
                                            .map_err(|_| "The app did not respond.".to_string())?
                                    }))
                                });
                            let _ = write_reply(&mut stream, reply);
                            client.store(false, Ordering::Release);
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            address,
            token,
            requests,
            stop,
            connected,
        })
    }

    /// Stateless HTTP has no persistent connection; this means an
    /// authenticated request is currently being served, not a paired client.
    pub fn connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn read_request(stream: &mut TcpStream, host: &str, bearer: &str) -> Result<Vec<u8>, &'static str> {
    let deadline = Instant::now() + TIMEOUT;
    let mut buffer = Vec::new();
    let (header_len, body_len) = loop {
        let mut slots = [httparse::EMPTY_HEADER; 32];
        let mut request = httparse::Request::new(&mut slots);
        match request.parse(&buffer).map_err(|_| BAD_REQUEST)? {
            httparse::Status::Complete(n) => {
                if n > MAX_HEADERS || request.version != Some(1) {
                    return Err(BAD_REQUEST);
                }
                let header = |name: &str| {
                    let mut values = request
                        .headers
                        .iter()
                        .filter(|h| h.name.eq_ignore_ascii_case(name));
                    let value = values.next().map(|h| h.value);
                    if values.next().is_some() {
                        Err(BAD_REQUEST)
                    } else {
                        Ok(value)
                    }
                };
                let utf8 = |value| std::str::from_utf8(value).map_err(|_| BAD_REQUEST);
                let rejection =
                    if header("Host")? != Some(host.as_bytes()) || header("Origin")?.is_some() {
                        Some("403 Forbidden")
                    } else if header("Authorization")? != Some(bearer.as_bytes()) {
                        Some("401 Unauthorized")
                    } else if request.path != Some("/mcp") {
                        Some("404 Not Found")
                    } else if request.method != Some("POST") {
                        Some("405 Method Not Allowed")
                    } else if header("Transfer-Encoding")?.is_some() {
                        Some(BAD_REQUEST)
                    } else if header("MCP-Protocol-Version")?.is_some_and(|v| {
                        !std::str::from_utf8(v).is_ok_and(|v| VERSIONS.contains(&v))
                    }) {
                        Some(BAD_REQUEST)
                    } else if !header("Content-Type")?
                        .and_then(|v| std::str::from_utf8(v).ok())
                        .and_then(|s| s.split(';').next())
                        .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"))
                    {
                        Some("415 Unsupported Media Type")
                    } else {
                        None
                    };
                if let Some(status) = rejection {
                    // A client may send headers and body separately. Drain only a
                    // valid, bounded Content-Length within the original timeout,
                    // never parse or dispatch rejected input. Closing with unread
                    // bytes on Windows can reset the socket before its 4xx arrives.
                    let len = header("Content-Length")?
                        .and_then(|v| std::str::from_utf8(v).ok())
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|&v| v <= MAX_BODY);
                    if header("Transfer-Encoding")?.is_none() {
                        if let Some(len) = len {
                            while buffer.len() < n + len {
                                if read_more(stream, &mut buffer, deadline).is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    return Err(status);
                }
                let len = utf8(header("Content-Length")?.ok_or(BAD_REQUEST)?)?
                    .parse::<usize>()
                    .map_err(|_| BAD_REQUEST)?;
                if len == 0 || len > MAX_BODY {
                    return Err("413 Content Too Large");
                }
                break (n, len);
            }
            httparse::Status::Partial if buffer.len() < MAX_HEADERS => {
                read_more(stream, &mut buffer, deadline)?
            }
            httparse::Status::Partial => return Err(BAD_REQUEST),
        }
    };
    let end = header_len + body_len;
    while buffer.len() < end {
        read_more(stream, &mut buffer, deadline)?;
    }
    if buffer.len() != end {
        return Err(BAD_REQUEST);
    }
    Ok(buffer.split_off(header_len))
}

fn read_more(
    stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
    deadline: Instant,
) -> Result<(), &'static str> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err("408 Request Timeout");
    }
    stream
        .set_read_timeout(Some(remaining))
        .map_err(|_| BAD_REQUEST)?;
    let mut chunk = [0; 1024];
    let n = stream.read(&mut chunk).map_err(|_| BAD_REQUEST)?;
    if n == 0 {
        return Err(BAD_REQUEST);
    }
    buffer.extend_from_slice(&chunk[..n]);
    Ok(())
}

fn write_reply(
    stream: &mut TcpStream,
    reply: Result<Option<Value>, &'static str>,
) -> io::Result<()> {
    let (status, body) = match reply {
        Ok(Some(reply)) => ("200 OK", reply.to_string()),
        Ok(None) => ("202 Accepted", String::new()),
        Err(status) => (status, String::new()),
    };
    let allowed = if status.starts_with("405") {
        "Allow: POST\r\n"
    } else {
        ""
    };
    let auth = if status.starts_with("401") {
        "WWW-Authenticate: Bearer\r\n"
    } else {
        ""
    };
    stream.set_write_timeout(Some(TIMEOUT))?;
    write!(stream, "HTTP/1.1 {status}\r\n{allowed}{auth}Content-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn rpc(body: &[u8], dispatch: impl FnOnce(Action) -> ToolResult) -> Option<Value> {
    let error = |id: Value, code, message: &str| {
        Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
    };
    let Ok(request) = serde_json::from_slice::<Value>(body) else {
        return error(Value::Null, -32700, "Parse error");
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = request["method"]
        .as_str()
        .filter(|_| request["jsonrpc"] == "2.0")
    else {
        return error(id, -32600, "Invalid request");
    };
    if request.get("id").is_none() {
        return None;
    }
    if !id.is_string() && id.as_u64().is_none() && id.as_i64().is_none() {
        return error(Value::Null, -32600, "Invalid request ID");
    }
    let params = &request["params"];
    let result = match method {
        "initialize" => {
            let version = params["protocolVersion"]
                .as_str()
                .filter(|v| VERSIONS.contains(v))
                .unwrap_or(VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "opendj-live", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Read deck state or stage a local library track on a stopped deck. Never alter playing or unknown decks. Poll pending loads for the committed receipt; do not retry an uncertain mutation."
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": [
            {"name": "deck_state", "description": "Read live deck state, including load status and cue.",
             "inputSchema": {"type": "object", "additionalProperties": false},
             "annotations": {"readOnlyHint": true}},
            {"name": "deck_load", "description": "Stage a local library track at its cue on a stopped deck. Poll deck_state for completion.",
             "inputSchema": {"type": "object", "additionalProperties": false,
                "properties": {"deck": {"type": "integer", "minimum": 1, "maximum": 4},
                    "track_id": {"type": "integer", "minimum": 1}},
                "required": ["deck", "track_id"]},
             "annotations": {"openWorldHint": false}},
        ]}),
        "tools/call" => {
            let args = &params["arguments"];
            let action = match params["name"].as_str() {
                Some("deck_state")
                    if args.is_null() || args.as_object().is_some_and(|o| o.is_empty()) =>
                {
                    Action::State
                }
                Some("deck_load") => {
                    let number =
                        |name: &str| args[name].as_u64().and_then(|n| usize::try_from(n).ok());
                    let valid_shape = args.as_object().is_some_and(|o| o.len() == 2);
                    let (Some(deck @ 1..=4), Some(track_id @ 1..)) =
                        (number("deck"), number("track_id"))
                    else {
                        return error(
                            id,
                            -32602,
                            "Expected deck (1-4) and positive library track_id.",
                        );
                    };
                    if !valid_shape {
                        return error(id, -32602, "Unexpected load argument.");
                    }
                    Action::Load {
                        deck: deck - 1,
                        track_id,
                    }
                }
                _ => return error(id, -32602, "Unknown tool or invalid arguments."),
            };
            match dispatch(action) {
                Ok(value) => json!({"content": [{"type": "text", "text": value.to_string()}],
                    "structuredContent": value, "isError": false}),
                Err(message) => {
                    json!({"content": [{"type": "text", "text": message}], "isError": true})
                }
            }
        }
        _ => return error(id, -32601, "Method not found"),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

#[cfg(test)]
#[path = "live_http_tests.rs"]
mod tests;
