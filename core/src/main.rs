mod api;
mod auth;
mod engine;
#[cfg(feature = "mcp")]
mod mcp;
mod protocol;
mod search;
mod stream;

use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use tokio::sync::mpsc;

const LIMIT: usize = 8 * 1024 * 1024;
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
struct Error {
    code: &'static str,
    status: Option<u16>,
    usage: Option<stream::Tokens>,
    details: Option<Box<Value>>,
}
impl Error {
    const fn new(code: &'static str) -> Self {
        Self {
            code,
            status: None,
            usage: None,
            details: None,
        }
    }
    const fn http(code: &'static str, status: u16) -> Self {
        Self {
            code,
            status: Some(status),
            usage: None,
            details: None,
        }
    }
    fn frame(&self, id: Value) -> Value {
        let n = match self.code {
            "parse_error" => -32700,
            "invalid_request" => -32600,
            "method_not_found" => -32601,
            "invalid_params" => -32602,
            _ => -32000,
        };
        let mut data = self
            .details
            .as_deref()
            .cloned()
            .unwrap_or_else(|| json!({}));
        data["code"] = json!(self.code);
        if let Some(s) = self.status {
            data["status"] = json!(s);
        }
        json!({"jsonrpc":"2.0","id":id,"error":{"code":n,"message":self.code,"data":data}})
    }
}
fn read_frames(mut reader: impl BufRead, tx: mpsc::Sender<Result<Value>>) {
    let mut line = Vec::new();
    loop {
        line.clear();
        // One lookahead byte permits a final LF. Drop the pipe on an oversized frame.
        let mut bounded = std::io::Read::take(&mut reader, LIMIT as u64 + 1);
        match bounded.read_until(b'\n', &mut line) {
            Err(_) | Ok(0) => break,
            Ok(n) if n > LIMIT && line.last() != Some(&b'\n') => {
                let _ = tx.blocking_send(Err(Error::new("message_too_large")));
                break;
            }
            _ => {}
        }
        let input = serde_json::from_slice(&line).map_err(|_| Error::new("parse_error"));
        if tx.blocking_send(input).is_err() {
            break;
        }
    }
}
fn write_frame(frame: Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(&frame)?;
    if bytes.len() > LIMIT {
        bytes = serde_json::to_vec(&Error::new("message_too_large").frame(frame["id"].clone()))?;
    }
    bytes.push(b'\n');
    let mut out = io::stdout().lock();
    out.write_all(&bytes)?;
    out.flush()
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    // Panic diagnostics must never include a profile or the contents of an HTTP request.
    std::panic::set_hook(Box::new(|_| eprintln!("AgentPort internal failure")));
    if std::env::args_os().len() != 1 {
        std::process::exit(2)
    }
    let (tx, rx) = mpsc::channel(8);
    std::thread::spawn(move || read_frames(io::stdin().lock(), tx));
    if protocol::serve(rx, write_frame).await.is_err() {
        std::process::exit(1)
    }
}
