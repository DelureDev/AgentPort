use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
};

struct Pipe {
    child: Child,
    buf: BufReader<std::process::ChildStdout>,
}
impl Pipe {
    fn open() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_agentport-core"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let buf = BufReader::new(child.stdout.take().unwrap());
        Self { child, buf }
    }
    fn raw(&mut self, line: &str) -> Value {
        writeln!(self.child.stdin.as_mut().unwrap(), "{line}").unwrap();
        let mut data = String::new();
        self.buf.read_line(&mut data).unwrap();
        let v: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(v["jsonrpc"], "2.0");
        v
    }
    fn call(&mut self, method: &str, params: Value) -> Value {
        let v =
            self.raw(&json!({"jsonrpc":"2.0","id":9,"method":method,"params":params}).to_string());
        assert_eq!(v["id"], 9);
        v
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}
#[test]
fn handshake_and_frame_errors_are_sanitized() {
    let mut p = Pipe::open();
    assert_eq!(p.raw("bad")["error"]["code"], -32700);
    assert_eq!(
        p.call("getSession", json!({}))["error"]["data"]["code"],
        "not_initialized"
    );
    assert_eq!(
        p.call("initialize", json!({"appName":"Example","protocol":3}))["error"]["data"]["code"],
        "protocol_mismatch"
    );
    assert_eq!(
        p.call("initialize", json!({"appName":" ","protocol":1}))["error"]["data"]["code"],
        "invalid_params"
    );
}
#[test]
fn real_process_isolation_and_lock_release() {
    let args = json!({"appName":"AgentPort isolated test","profile":uuid::Uuid::new_v4().to_string(),"protocol":1});
    let mut p = Pipe::open();
    assert_eq!(p.call("initialize", args.clone())["result"]["protocol"], 1);
    assert_eq!(
        p.call("getSession", json!({}))["result"]["state"],
        "signed-out"
    );
    assert_eq!(
        p.call("listModels", json!({}))["error"]["data"]["code"],
        "reauth_required"
    );
    assert_eq!(p.call("getAccessToken", json!({}))["error"]["code"], -32601);
    let mut p2 = Pipe::open();
    assert_eq!(
        p2.call("initialize", args.clone())["error"]["data"]["code"],
        "profile_locked"
    );
    drop(p);
    assert_eq!(p2.call("initialize", args)["result"]["protocol"], 1);
    assert_eq!(p2.call("clear", json!({}))["result"], Value::Null);
}
