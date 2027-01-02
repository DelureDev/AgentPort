use crate::{Error, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path, process::Stdio};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

const MAX: usize = 8 * 1024 * 1024;
const VERSION: &str = "2025-11-25";
fn err() -> Error {
    Error::new("mcp_protocol_error")
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerConfig {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    pub(crate) url: Option<String>,
    token_env: Option<String>,
}
impl ServerConfig {
    pub fn validate(&self) -> Result<()> {
        match (&self.command, &self.url) {
            (Some(command), None) if self.token_env.is_none() => {
                let p = Path::new(command);
                if !p.is_absolute() || !p.is_file() || command.contains('\0') {
                    return Err(err());
                }
                let ext = p
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "bat" || ext == "cmd" || (cfg!(windows) && ext != "exe") {
                    return Err(err());
                }
                if self.args.len() > 256
                    || self
                        .args
                        .iter()
                        .any(|a| a.len() > 32768 || a.contains('\0'))
                {
                    return Err(err());
                }
            }
            (None, Some(raw)) if self.args.is_empty() => {
                let u = url::Url::parse(raw).map_err(|_| err())?;
                let loopback = match u.host() {
                    Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                    Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                    _ => false,
                };
                if !(u.scheme() == "https" || (u.scheme() == "http" && loopback))
                    || u.host().is_none()
                    || !u.username().is_empty()
                    || u.password().is_some()
                    || u.fragment().is_some()
                {
                    return Err(err());
                }
                if let Some(key) = &self.token_env
                    && (u.scheme() != "https"
                        || !key.starts_with("AGENTPORT_MCP_")
                        || key.len() <= "AGENTPORT_MCP_".len()
                        || !key
                            .bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
                {
                    return Err(err());
                }
            }
            _ => return Err(err()),
        }
        Ok(())
    }
}

enum Transport {
    Stdio {
        _child: Box<tokio::process::Child>,
        input: tokio::process::ChildStdin,
        output: BufReader<tokio::process::ChildStdout>,
        _cwd: tempfile::TempDir,
    },
    Http {
        client: reqwest::Client,
        url: String,
        token: Option<reqwest::header::HeaderValue>,
        session: Option<String>,
    },
}
pub struct Client {
    transport: Transport,
    pub(crate) identity: Value,
    next: u64,
    ready: bool,
    failed: bool,
}
impl Client {
    pub async fn connect(config: &ServerConfig) -> Result<Self> {
        config.validate()?;
        let transport = if let Some(command) = &config.command {
            let cwd = tempfile::tempdir().map_err(|_| err())?;
            let mut cmd = tokio::process::Command::new(command);
            cmd.args(&config.args)
                .env_clear()
                .current_dir(cwd.path())
                .kill_on_drop(true)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            // Deliberately omit PATH, home directories, proxy settings and credentials.
            for key in ["SystemRoot", "WINDIR", "SystemDrive"] {
                if let Some(value) = std::env::var_os(key) {
                    cmd.env(key, value);
                }
            }
            cmd.env("TEMP", cwd.path())
                .env("TMP", cwd.path())
                .env("TMPDIR", cwd.path());
            #[cfg(windows)]
            cmd.creation_flags(0x08000000);
            let mut child = cmd.spawn().map_err(|_| Error::new("mcp_spawn_failed"))?;
            let input = child.stdin.take().ok_or_else(err)?;
            let output = BufReader::new(child.stdout.take().ok_or_else(err)?);
            Transport::Stdio {
                _child: Box::new(child),
                input,
                output,
                _cwd: cwd,
            }
        } else {
            let token = config
                .token_env
                .as_ref()
                .map(|key| {
                    let raw =
                        std::env::var(key).map_err(|_| Error::new("mcp_token_unavailable"))?;
                    if raw.is_empty()
                        || !raw
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
                    {
                        return Err(err());
                    }
                    let mut h = reqwest::header::HeaderValue::from_str(&format!("Bearer {raw}"))
                        .map_err(|_| err())?;
                    h.set_sensitive(true);
                    Ok(h)
                })
                .transpose()?;
            let client = reqwest::Client::builder()
                .no_proxy()
                .retry(reqwest::retry::never())
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|_| err())?;
            Transport::Http {
                client,
                url: config.url.clone().ok_or_else(err)?,
                token,
                session: None,
            }
        };
        let mut this = Self {
            transport,
            identity: Value::Null,
            next: 0,
            ready: false,
            failed: false,
        };
        let init = this.request("initialize", json!({"protocolVersion":VERSION,"capabilities":{},"clientInfo":{"name":"AgentPort","version":env!("CARGO_PKG_VERSION")}})).await?;
        if init.get("protocolVersion").and_then(Value::as_str) != Some(VERSION)
            || !init
                .get("capabilities")
                .and_then(|v| v.get("tools"))
                .is_some_and(Value::is_object)
            || !init.get("serverInfo").is_some_and(Value::is_object)
        {
            return Err(err());
        }
        this.identity = init["serverInfo"].clone();
        this.ready = true;
        this.exchange(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            None,
        )
        .await?;
        Ok(this)
    }
    // A replacement may reuse an identifier even at another path on the
    // same origin. Prefer leaving it to expire over closing an active grant.
    pub(crate) fn session_key(&self) -> Option<(String, String)> {
        if let Transport::Http {
            url,
            session: Some(id),
            ..
        } = &self.transport
            && self.ready
            && !self.failed
        {
            return Some((
                url::Url::parse(url).ok()?.origin().ascii_serialization(),
                id.clone(),
            ));
        }
        None
    }

    pub(crate) async fn close(self) {
        if let Transport::Http {
            client,
            url,
            token,
            session: Some(id),
        } = self.transport
            && self.ready
            && !self.failed
        {
            let mut request = client
                .delete(url)
                .header("MCP-Session-Id", id)
                .header("MCP-Protocol-Version", VERSION);
            if let Some(token) = token {
                request = request.header(reqwest::header::AUTHORIZATION, token);
            }
            // No retries, redirects or response bodies. A 405 is permitted.
            let _ = request.send().await;
        }
    }

    pub async fn list(&mut self) -> Result<Vec<Value>> {
        let mut tools = Vec::new();
        let mut total_bytes = 0;
        let mut cursor = None;
        let mut seen = HashSet::new();
        for _ in 0..128 {
            let params = cursor
                .as_ref()
                .map(|c| json!({"cursor":c}))
                .unwrap_or(json!({}));
            let page = self.request("tools/list", params).await?;
            let items = page
                .get("tools")
                .and_then(Value::as_array)
                .ok_or_else(err)?;
            if tools.len() + items.len() > 10000 {
                return Err(err());
            }
            total_bytes += serde_json::to_vec(items).map_err(|_| err())?.len();
            if total_bytes > MAX {
                return Err(err());
            }
            tools.extend(items.iter().cloned());
            match page.get("nextCursor") {
                None => return Ok(tools),
                Some(Value::String(c))
                    if !c.is_empty() && c.len() <= 8192 && seen.insert(c.clone()) =>
                {
                    cursor = Some(c.clone())
                }
                _ => return Err(err()),
            }
        }
        Err(err())
    }
    pub async fn call(&mut self, name: &str, arguments: Value) -> Result<Value> {
        if name.is_empty() || !arguments.is_object() {
            return Err(err());
        }
        let result = self
            .request("tools/call", json!({"name":name,"arguments":arguments}))
            .await?;
        if result.get("isError").is_some_and(|v| v != false) {
            return Err(Error::new("mcp_tool_error"));
        }
        if !result.is_object() {
            return Err(err());
        }
        Ok(result)
    }
    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        self.exchange(
            json!({"jsonrpc":"2.0","id":self.next,"method":method,"params":params}),
            Some(self.next),
        )
        .await?
        .ok_or_else(err)
    }
    async fn exchange(&mut self, message: Value, id: Option<u64>) -> Result<Option<Value>> {
        if self.failed {
            return Err(err());
        }
        // Cancellation leaves the connection poisoned; responses must never be reassociated.
        self.failed = true;
        let result = self.exchange_inner(message, id).await;
        if result.is_ok() {
            self.failed = false;
        }
        result
    }
    async fn exchange_inner(&mut self, message: Value, id: Option<u64>) -> Result<Option<Value>> {
        let mut bytes = serde_json::to_vec(&message).map_err(|_| err())?;
        if bytes.len() > MAX {
            return Err(err());
        }
        match &mut self.transport {
            Transport::Stdio { input, output, .. } => {
                bytes.push(b'\n');
                input.write_all(&bytes).await.map_err(|_| err())?;
                input.flush().await.map_err(|_| err())?;
                let Some(id) = id else { return Ok(None) };
                for _ in 0..128 {
                    let mut line = Vec::new();
                    let n = output
                        .take((MAX + 1) as u64)
                        .read_until(b'\n', &mut line)
                        .await
                        .map_err(|_| err())?;
                    if n == 0 || n > MAX || line.last() != Some(&b'\n') {
                        return Err(err());
                    }
                    if let Some(v) =
                        response(serde_json::from_slice(&line).map_err(|_| err())?, id)?
                    {
                        return Ok(Some(v));
                    }
                }
                Err(err())
            }
            Transport::Http {
                client,
                url,
                token,
                session,
            } => {
                let mut req = client
                    .post(url.as_str())
                    .header("Accept", "application/json, text/event-stream")
                    .header("Content-Type", "application/json");
                if self.ready {
                    req = req.header("MCP-Protocol-Version", VERSION);
                }
                if let Some(s) = session.as_ref() {
                    req = req.header("MCP-Session-Id", s);
                }
                if let Some(t) = token {
                    req = req.header(reqwest::header::AUTHORIZATION, t.clone());
                }
                let mut res = req
                    .body(bytes)
                    .send()
                    .await
                    .map_err(|_| Error::new("mcp_transport_error"))?;
                if !res.status().is_success() {
                    return Err(Error::new("mcp_http_error"));
                }
                let mut ids = res.headers().get_all("MCP-Session-Id").iter();
                if let Some(s) = ids.next() {
                    if ids.next().is_some() {
                        return Err(err());
                    }
                    let s = s.to_str().map_err(|_| err())?;
                    if s.is_empty()
                        || s.len() > 1024
                        || !s.bytes().all(|b| (0x21..=0x7e).contains(&b))
                        || (self.ready && session.as_deref() != Some(s))
                    {
                        return Err(err());
                    }
                    *session = Some(s.to_owned());
                }
                let Some(id) = id else {
                    return if res.status() == 202 {
                        Ok(None)
                    } else {
                        Err(err())
                    };
                };
                let kind = res
                    .headers()
                    .get("Content-Type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                if kind != "application/json" && kind != "text/event-stream" {
                    return Err(err());
                }
                let mut buf = Vec::new();
                let mut total = 0;
                let mut events = Events::default();
                while let Some(chunk) = res.chunk().await.map_err(|_| err())? {
                    total += chunk.len();
                    if total > MAX {
                        return Err(err());
                    }
                    if kind == "application/json" {
                        buf.extend_from_slice(&chunk);
                    } else if let Some(v) = events.push(&chunk, id)? {
                        return Ok(Some(v));
                    }
                }
                if kind == "application/json" {
                    return response(serde_json::from_slice(&buf).map_err(|_| err())?, id)?
                        .map(Some)
                        .ok_or_else(err);
                }
                Err(err())
            }
        }
    }
}
fn response(v: Value, id: u64) -> Result<Option<Value>> {
    if v.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || !v.is_object() {
        return Err(err());
    }
    if let Some(method) = v.get("method") {
        if v.get("id").is_some()
            || !matches!(
                method.as_str(),
                Some(
                    "notifications/message"
                        | "notifications/progress"
                        | "notifications/tools/list_changed"
                )
            )
            || v.get("result").is_some()
            || v.get("error").is_some()
        {
            return Err(err());
        }
        return Ok(None);
    }
    if v.get("id").and_then(Value::as_u64) != Some(id)
        || v.get("result").is_some() == v.get("error").is_some()
    {
        return Err(err());
    }
    if v.get("error").is_some() {
        return Err(Error::new("mcp_remote_error"));
    }
    Ok(v.get("result").cloned())
}
#[derive(Default)]
struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
    cr: bool,
}
impl Events {
    fn push(&mut self, chunk: &[u8], id: u64) -> Result<Option<Value>> {
        for &b in chunk {
            if self.cr && b == b'\n' {
                self.cr = false;
                continue;
            }
            self.cr = b == b'\r';
            if !self.cr && b != b'\n' {
                self.line.push(b);
                continue;
            }
            if self.line.is_empty() {
                if self.data.is_empty() {
                    continue;
                }
                let msg = serde_json::from_slice(&self.data).map_err(|_| err())?;
                self.data.clear();
                if let Some(result) = response(msg, id)? {
                    return Ok(Some(result));
                }
            } else {
                let line = std::str::from_utf8(&self.line)
                    .map_err(|_| err())?
                    .trim_start_matches('\u{feff}');
                if let Some(data) = line.strip_prefix("data:") {
                    if !self.data.is_empty() {
                        self.data.push(b'\n');
                    }
                    self.data
                        .extend_from_slice(data.strip_prefix(' ').unwrap_or(data).as_bytes())
                }
                self.line.clear();
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    fn sse_response(buf: &[u8], id: u64) -> Result<Option<Value>> {
        let mut events = Events::default();
        for piece in buf.chunks(3) {
            if let Some(v) = events.push(piece, id)? {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }
    use super::*;
    #[test]
    fn config_policy() {
        for v in [
            json!({"url":"http://localhost/mcp"}),
            json!({"url":"https://u:p@example.com"}),
            json!({"url":"https://example.com/#x"}),
            json!({"url":"http://127.0.0.1/mcp","tokenEnv":"AGENTPORT_MCP_TEST"}),
            json!({"url":"https://example.com","tokenEnv":"CHATGPT_TOKEN"}),
            json!({"command":"cmd.exe"}),
            json!({"url":"https://example.com","headers":{}}),
        ] {
            assert!(
                serde_json::from_value::<ServerConfig>(v)
                    .map(|c| c.validate().is_err())
                    .unwrap_or(true)
            );
        }
        for u in [
            "https://example.com/mcp",
            "http://127.0.0.1/mcp",
            "http://[::1]/mcp",
        ] {
            assert!(
                serde_json::from_value::<ServerConfig>(json!({"url":u}))
                    .unwrap()
                    .validate()
                    .is_ok()
            );
        }
    }
    #[test]
    fn protocol_rejects_unsolicited_requests_and_wrong_ids() {
        for v in [
            json!({"jsonrpc":"2.0","id":1,"method":"sampling/createMessage"}),
            json!({"jsonrpc":"2.0","id":2,"result":{}}),
            json!({"jsonrpc":"2.0","id":1,"result":{},"error":{}}),
            json!([]),
        ] {
            assert!(response(v, 1).is_err());
        }
        assert!(
            response(
                json!({"jsonrpc":"2.0","id":1,"error":{"message":"secret"}}),
                1
            )
            .is_err()
        );
    }
    #[test]
    fn sse_handles_crlf_multiline_and_partial_events() {
        let event = b": comment\r\nid: a\r\ndata: {\"jsonrpc\":\"2.0\",\r\ndata: \"id\":1,\"result\":{\"ok\":true}}\r\n\r\n";
        assert_eq!(sse_response(event, 1).unwrap(), Some(json!({"ok":true})));
        assert!(
            sse_response(&event[..event.len() - 2], 1)
                .unwrap()
                .is_none()
        );
        assert!(sse_response(b"data: invalid\n\n", 1).is_err());
    }
    pub(crate) async fn mock_http(
        sse: bool,
        wrong_id: bool,
    ) -> (ServerConfig, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            for step in 0..5 {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut first = String::new();
                socket.read_line(&mut first).await.unwrap();
                assert!(first.starts_with("POST "));
                let mut len = 0;
                let mut session = false;
                let mut version = false;
                loop {
                    let mut line = String::new();
                    socket.read_line(&mut line).await.unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    let line = line.to_ascii_lowercase();
                    if let Some(v) = line.strip_prefix("content-length:") {
                        len = v.trim().parse::<usize>().unwrap();
                    }
                    assert!(!line.starts_with("authorization:"));
                    session |= line == "mcp-session-id: synthetic-session\r\n";
                    version |= line == format!("mcp-protocol-version: {VERSION}\r\n");
                }
                let mut bytes = vec![0; len];
                socket.read_exact(&mut bytes).await.unwrap();
                let v: Value = serde_json::from_slice(&bytes).unwrap();
                if step > 0 {
                    assert!(session && version);
                }
                let result = match step {
                    0 => {
                        json!({"protocolVersion":VERSION,"capabilities":{"tools":{}},"serverInfo":{"name":"fixture","version":"1"}})
                    }
                    1 => {
                        assert_eq!(v["method"], "notifications/initialized");
                        socket.write_all(b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                        continue;
                    }
                    2 => {
                        json!({"tools":[{"name":"echo","inputSchema":{"type":"object"}}],"nextCursor":"next"})
                    }
                    3 => {
                        assert_eq!(v["params"]["cursor"], "next");
                        json!({"tools":[]})
                    }
                    _ => {
                        json!({"content":[{"type":"text","text":"synthetic"}],"structuredContent":{"ok":true}})
                    }
                };
                let reply = json!({"jsonrpc":"2.0","id":if wrong_id {json!(999)} else {v["id"].clone()},"result":result});
                let body = if sse {
                    format!("event: message\ndata: {reply}\n\n")
                } else {
                    reply.to_string()
                };
                let kind = if sse {
                    "text/event-stream"
                } else {
                    "application/json"
                };
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nMCP-Session-Id: synthetic-session\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                if wrong_id {
                    break;
                }
            }
        });
        (
            serde_json::from_value(json!({"url":format!("http://{address}/mcp")})).unwrap(),
            task,
        )
    }
    #[tokio::test]
    async fn http_json_and_sse_lifecycle_pagination_call() {
        for sse in [false, true] {
            let (config, task) = mock_http(sse, false).await;
            let mut client = Client::connect(&config).await.unwrap();
            assert_eq!(client.list().await.unwrap().len(), 1);
            assert_eq!(
                client.call("echo", json!({})).await.unwrap()["structuredContent"]["ok"],
                true
            );
            task.await.unwrap();
        }
    }
    #[tokio::test]
    async fn http_wrong_response_id_fails_closed() {
        let (config, task) = mock_http(false, true).await;
        assert!(Client::connect(&config).await.is_err());
        task.await.unwrap();
    }
}
