//! Exercise the real process through normal reconfiguration, sign-out and EOF.
use super::{Pipe, Value, json};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

#[derive(Default)]
struct Log {
    deleted: Vec<String>,
    calls: usize,
    redirects: usize,
}
struct Server {
    url: String,
    log: Arc<Mutex<Log>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Log::default()));
        let records = log.clone();
        let task = tokio::spawn(async move {
            loop {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut head = String::new();
                socket.read_line(&mut head).await.unwrap();
                let mut words = head.split_whitespace();
                let method = words.next().unwrap();
                let id = words.next().unwrap().trim_start_matches('/');
                let mut length = 0;
                let mut sessions = Vec::new();
                let mut version = false;
                loop {
                    let mut line = String::new();
                    assert!(socket.read_line(&mut line).await.unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    let (key, value) = line.trim().split_once(':').unwrap();
                    let value = value.trim();
                    match key.to_ascii_lowercase().as_str() {
                        "content-length" => length = value.parse().unwrap(),
                        "mcp-session-id" => sessions.push(value.to_string()),
                        "mcp-protocol-version" => version = value == "2025-11-25",
                        "authorization" => panic!("unexpected credential"),
                        _ => (),
                    }
                }
                if id == "elsewhere" {
                    records.lock().unwrap().redirects += 1;
                    continue;
                }
                if method == "DELETE" {
                    assert!(version);
                    assert_eq!(length, 0);
                    assert_eq!(sessions, [id]);
                    records.lock().unwrap().deleted.push(id.into());
                    if id == "slow" {
                        tokio::spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                            drop(socket);
                        });
                        continue;
                    }
                    let status = match id {
                        "redirect" => "307 Temporary Redirect\r\nLocation: /elsewhere",
                        "unsupported" => "405 Method Not Allowed",
                        _ => "204 No Content",
                    };
                    socket.write_all(format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").as_bytes()).await.unwrap();
                    continue;
                }
                assert_eq!(method, "POST");
                let mut bytes = vec![0; length];
                socket.read_exact(&mut bytes).await.unwrap();
                let request: Value = serde_json::from_slice(&bytes).unwrap();
                let init = request["method"] == "initialize";
                if init || id == "stateless" {
                    assert!(sessions.is_empty());
                } else {
                    assert_eq!(sessions, [id]);
                }
                assert_eq!(version, !init);
                let result = match request["method"].as_str().unwrap() {
                    "initialize" => {
                        json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"fixture","version":"1"}})
                    }
                    "notifications/initialized" => {
                        socket.write_all(b"HTTP/1.1 202 Accepted\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").await.unwrap();
                        continue;
                    }
                    "tools/list" if id == "invalid" => {
                        json!({"tools":[{"name":"bad name","inputSchema":{}}]})
                    }
                    "tools/list" => {
                        json!({"tools":[{"name":"read","inputSchema":{"type":"object"}}]})
                    }
                    "tools/call" => {
                        records.lock().unwrap().calls += 1;
                        json!({"content":[]})
                    }
                    _ => panic!("unexpected method"),
                };
                let body = json!({"jsonrpc":"2.0","id":request["id"],"result":result}).to_string();
                let session = match id {
                    "stateless" => String::new(),
                    "duplicate" => "MCP-Session-Id: duplicate\r\nMCP-Session-Id: other\r\n".into(),
                    _ => format!("MCP-Session-Id: {id}\r\n"),
                };
                socket.write_all(format!("HTTP/1.1 200 OK\r\n{session}Content-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        });
        Self { url, log, task }
    }

    fn config(&self, ids: &[&str]) -> Value {
        let mut cfg = json!({"mcpServers":{}});
        for (i, id) in ids.iter().enumerate() {
            cfg["mcpServers"][format!("s{i}")] = json!({"url":format!("{}/{id}",self.url)});
        }
        cfg
    }
    fn check(&self, expected: &[&str]) {
        assert!(!self.task.is_finished());
        let log = self.log.lock().unwrap();
        let mut actual = log.deleted.clone();
        actual.sort();
        assert_eq!(actual, expected);
        assert_eq!((log.calls, log.redirects), (0, 0));
    }
}

fn open() -> Pipe {
    let mut pipe = Pipe::open();
    let init = pipe.call("initialize",json!({"appName":"AgentPort lifecycle test","profile":uuid::Uuid::new_v4().to_string(),"protocol":1}));
    assert_eq!(init["result"]["capabilities"]["mcp"], true);
    pipe
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replacement_signout_and_eof_close_only_retired_sessions() {
    let server = Server::start().await;
    let mut pipe = open();
    for ids in [
        &["first", "first", "stateless"][..],
        &["first"],
        &["second"],
    ] {
        assert!(pipe.call("configure", server.config(ids))["result"].is_object());
    }
    server.check(&["first"]);
    assert!(pipe.call("signOut", json!({})).get("result").is_some());
    server.check(&["first", "second"]);
    assert!(pipe.call("configure", server.config(&["last", "last"]))["result"].is_object());
    drop(pipe);
    server.check(&["first", "last", "second"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_discovery_preserves_live_session_and_retires_partial_catalog() {
    let server = Server::start().await;
    let mut pipe = open();
    let old = pipe.call("configure", server.config(&["old"]))["result"]["tools"].clone();
    assert_eq!(old[0]["name"], "s0.read");
    assert!(pipe.call("configure", server.config(&["old", "new", "invalid"]))["error"].is_object());
    assert_eq!(pipe.call("listTools", json!({}))["result"], old);
    server.check(&["invalid", "new"]);
    drop(pipe);
    server.check(&["invalid", "new", "old"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conflicting_session_headers_fail_closed() {
    let server = Server::start().await;
    let mut pipe = open();
    assert_eq!(
        pipe.call("configure", server.config(&["duplicate"]))["error"]["data"]["code"],
        "mcp_protocol_error"
    );
    drop(pipe);
    server.check(&[]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cleanup_is_bounded_and_never_redirects_or_retries() {
    let server = Server::start().await;
    let mut pipe = open();
    assert!(
        pipe.call(
            "configure",
            server.config(&["slow", "unsupported", "redirect"])
        )["result"]
            .is_object()
    );
    let start = std::time::Instant::now();
    assert_eq!(
        pipe.call("configure", json!({}))["result"]["tools"],
        json!([])
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(4));
    drop(pipe);
    server.check(&["redirect", "slow", "unsupported"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn activity_tracks_a_pending_approval_and_settled_cancellation() {
    let server = Server::start().await;
    let mut pipe = open();
    assert!(pipe.call("configure", server.config(&["pending"]))["result"].is_object());
    let approve = pipe.raw(&json!({"jsonrpc":"2.0","id":13,"method":"callTool","params":{"name":"s0.read","arguments":{}}}).to_string());
    assert_eq!(approve["method"], "approve");
    assert_eq!(
        pipe.call("getActivity", json!({}))["result"],
        json!({"status":"busy","requestId":13})
    );
    assert_eq!(
        pipe.call("getActivity", json!({"extra":true}))["error"]["data"]["code"],
        "invalid_params"
    );
    assert_eq!(
        pipe.call("listTools", json!({}))["error"]["data"]["code"],
        "busy"
    );
    let cancelled =
        pipe.raw(&json!({"jsonrpc":"2.0","method":"cancel","params":{"id":13}}).to_string());
    assert_eq!(cancelled["id"], 13);
    assert_eq!(cancelled["error"]["data"]["code"], "cancelled");
    // A tardy approval cannot start the tool on the next request.
    let idle = pipe.raw(&format!(
        "{}\n{}",
        json!({"jsonrpc":"2.0","id":approve["id"],"result":true}),
        json!({"jsonrpc":"2.0","id":14,"method":"getActivity"})
    ));
    assert_eq!(idle["id"], 14);
    assert_eq!(idle["result"], json!({"status":"idle"}));
    assert_eq!(
        pipe.call("listTools", json!({}))["result"][0]["name"],
        "s0.read"
    );
    drop(pipe);
    server.check(&["pending"]);
}
