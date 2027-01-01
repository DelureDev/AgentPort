#[cfg(feature = "mcp")]
#[path = "protocol/mcp_http.rs"]
mod mcp_http;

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
fn activity_is_negotiated_and_does_not_require_authentication() {
    let mut pipe = Pipe::open();
    assert_eq!(
        pipe.call("getActivity", json!({}))["error"]["data"]["code"],
        "not_initialized"
    );
    let init = pipe.call("initialize",json!({"appName":"AgentPort activity","profile":uuid::Uuid::new_v4().to_string(),"protocol":1}));
    assert_eq!(init["result"]["capabilities"]["activity"], true);
    assert_eq!(
        pipe.call("getActivity", json!({"requestId":1}))["error"]["data"]["code"],
        "invalid_params"
    );
    assert_eq!(
        pipe.call("getActivity", json!({}))["result"],
        json!({"status":"idle"})
    );
    assert_eq!(
        pipe.call("getSession", json!({}))["result"]["state"],
        "signed-out"
    );
}

#[test]
fn real_process_isolation_and_lock_release() {
    let args = json!({"appName":"AgentPort isolated test","profile":uuid::Uuid::new_v4().to_string(),"protocol":1});
    let mut p = Pipe::open();
    let init = p.call("initialize", args.clone());
    assert_eq!(init["result"]["protocol"], 1);
    assert_eq!(init["result"]["capabilities"]["agentTeams"], true);
    assert_eq!(init["result"]["capabilities"]["agentTeamControls"], true);
    assert_eq!(init["result"]["capabilities"]["vision"], true);
    assert_eq!(
        p.call(
            "inspectImage",
            json!({"image":"bad","mimeType":"image/png","text":"test"})
        )["error"]["data"]["code"],
        "invalid_image"
    );
    assert_eq!(init["result"]["capabilities"]["webSearch"], true);
    assert_eq!(
        p.call(
            "searchWeb",
            json!({"webSearch":"required","text":"test","filters":{}})
        )["error"]["data"]["code"],
        "invalid_params"
    );
    assert_eq!(init["result"]["capabilities"]["agentSessions"], true);
    assert_eq!(
        p.call("createAgentSession", json!({"name":"test"}))["error"]["data"]["code"],
        "reauth_required"
    );
    let agent = json!({"name":"tester","instructions":"Test","tools":["local.unregistered"]});
    assert_eq!(
        p.call("run", json!({"text":"test","team":{"stages":[[agent]]}}))["error"]["data"]["code"],
        "permission_denied"
    );
    assert_eq!(p.call("run",json!({"text":"test","team":{"maxDepth":1,"stages":[[{"name":"a","instructions":"A"}],[{"name":"b","instructions":"B"}]]}}))["error"]["data"]["code"], "invalid_params");
    assert_eq!(
        p.call("run", json!({"text":"test","team":{"stages":[]}}))["error"]["data"]["code"],
        "invalid_params"
    );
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

#[test]
fn agent_progress_is_negotiated_and_profiles_are_exclusive() {
    let mut p = Pipe::open();
    let profile = uuid::Uuid::new_v4().to_string();
    let args =
        json!({"appName":"AgentPort agent test","profile":profile,"protocol":1,"agentEvents":true});
    let init = p.call("initialize", args.clone());
    assert_eq!(init["result"]["capabilities"]["agentRuns"], true);
    assert_eq!(init["result"]["capabilities"]["reasoningEffort"], true);
    for cap in ["longRuns", "ultra", "tokenUsage", "chatStorage"] {
        assert_eq!(init["result"]["capabilities"][cap], true);
    }
    assert_eq!(
        p.call("getUsage", json!({})).get("result"),
        Some(&Value::Null)
    );
    assert_eq!(
        p.call("listChats", json!({}))["error"]["data"]["code"],
        "chat_storage_unavailable"
    );
    assert_eq!(
        p.call("saveChat", json!({"chatId":"../bad"}))["error"]["data"]["code"],
        "invalid_params"
    );
    for method in ["run", "chat"] {
        assert_eq!(
            p.call(method, json!({"text":"test","reasoningEffort":"high"}))["error"]["data"]["code"],
            "invalid_params"
        );
        assert_eq!(
            p.call(
                method,
                json!({"text":"test","model":"offline","reasoningEffort":"auto"})
            )["error"]["data"]["code"],
            "unsupported_reasoning_effort"
        );
    }
    let params = json!({"text":"test","model":"offline","maxContextBytes":1});
    let started = p.call_event("run", params.clone());
    let id = started["runId"].clone();
    assert_eq!(started["type"], "run.started");
    assert_eq!(p.receive()["params"]["type"], "run.paused");
    let err = p.receive();
    assert_eq!(err["error"]["data"]["reason"], "context_limit");
    let key = json!({"runId":id});
    assert_eq!(p.call("getRun", key.clone())["result"]["status"], "paused");
    let mut locked = Pipe::open();
    assert_eq!(
        locked.call("initialize", args.clone())["error"]["data"]["code"],
        "profile_locked"
    );
    for separate in [
        json!({"protocol":1,"appName":"Another agent app","profile":profile}),
        json!({"protocol":1,"appName":"AgentPort agent test","profile":format!("{profile}-b")}),
    ] {
        let mut q = Pipe::open();
        assert_eq!(q.call("initialize", separate)["result"]["protocol"], 1);
        assert_eq!(
            q.call("getRun", key.clone())["error"]["data"]["code"],
            "run_not_found"
        );
        // Legacy clients do not receive a new notification method.
        assert_eq!(
            q.call("run", params.clone())["error"]["data"]["code"],
            "budget"
        );
    }
    assert_eq!(
        p.call("cancelRun", key.clone())["result"]["status"],
        "cancelled"
    );
    assert_eq!(p.call("deleteRun", key.clone())["result"], Value::Null);
    assert_eq!(p.call("listRuns", json!({}))["result"], json!([]));
}
impl Pipe {
    fn call_event(&mut self, method: &str, params: Value) -> Value {
        self.raw(&json!({"jsonrpc":"2.0","id":27,"method":method,"params":params}).to_string())["params"].clone()
    }
    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.buf.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
}
