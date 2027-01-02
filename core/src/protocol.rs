use crate::{Error, Result, api::Live, engine::Engine};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, io, rc::Rc};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
struct Init {
    protocol: u32,
    #[serde(rename = "agentEvents", default)]
    events: bool,
    #[serde(rename = "appName")]
    name: String,
    #[serde(default = "default_profile")]
    profile: String,
}
fn default_profile() -> String {
    "default".to_owned()
}
struct Runtime {
    live: Live,
    engine: Engine,
    events: bool,
}

type ResponseSlot = Rc<RefCell<std::collections::BTreeMap<String, oneshot::Sender<Result<Value>>>>>;
#[derive(Default)]
pub struct Progress {
    pub view: Value,
    pub session: Value,
    pub seq: u64,
    pub pause: bool,
    pub disconnected: bool,
}
pub fn timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub struct Peer<'a> {
    pub id: u64,
    pub progress: RefCell<Progress>,
    pub events: bool,
    pub token: CancellationToken,
    pub send: &'a dyn Fn(Value) -> io::Result<()>,
    pub pending: ResponseSlot,
}
impl Peer<'_> {
    pub fn event(&self, kind: &str, mut fields: Value) -> Result<()> {
        let mut p = self.progress.borrow_mut();
        if !self.events || !p.view.is_object() {
            return Ok(());
        }
        p.seq += 1;
        let view = &p.view;
        let now = timestamp();
        for k in ["runId", "round", "budget", "status", "startedAtMs"] {
            fields[k] = view[k].clone()
        }
        if view.get("sessionId").is_some() {
            for k in ["sessionId", "turnId", "revision"] {
                fields[k] = view[k].clone()
            }
        }
        fields["requestId"] = json!(self.id);
        fields["type"] = json!(kind);
        fields["seq"] = json!(p.seq);
        fields["timestampMs"] = json!(now);
        if fields.get("durationMs").is_none() {
            fields["durationMs"] =
                json!(now.saturating_sub(view["startedAtMs"].as_u64().unwrap_or(now)))
        }
        drop(p);
        (self.send)(json!({"jsonrpc":"2.0","method":"event","params":fields}))
            .map_err(|_| Error::new("closed"))
    }
    pub(crate) fn control(&self, msg: &Value) -> Result<Value> {
        if msg["method"] == "getActivity" {
            return activity(
                msg.get("params"),
                Some((self.id, self.token.is_cancelled())),
            );
        }
        let mut p = self.progress.borrow_mut();
        let session = p.view.get("sessionId").is_some();
        if msg["method"] == "getAgentSession"
            && p.session.is_object()
            && msg["params"].as_object().is_some_and(|o| o.len() == 1)
            && p.session["sessionId"] == msg["params"]["sessionId"]
        {
            let mut state = p.session.clone();
            if self.token.is_cancelled() {
                state["status"] = json!("cancelling")
            } else if p.pause {
                state["status"] = json!("pausing")
            }
            return Ok(state);
        }
        let scoped = msg["method"]
            .as_str()
            .is_some_and(|s| s.ends_with("AgentTurn"));
        if !p.view.is_object()
            || session != scoped
            || (session
                && (msg["params"]["sessionId"] != p.view["sessionId"]
                    || msg["params"]["turnId"] != p.view["turnId"]))
            || (!session && msg["params"]["runId"] != p.view["runId"])
            || msg["params"]
                .as_object()
                .is_none_or(|o| o.len() != if session { 2 } else { 1 })
        {
            return Err(Error::new("run_not_active"));
        }
        let status = match msg["method"].as_str() {
            Some("getRun" | "getAgentTurn") => return Ok(p.view.clone()),
            Some("pauseRun" | "pauseAgentTurn") => {
                p.pause = true;
                "pausing"
            }
            Some("cancelRun" | "cancelAgentTurn") => {
                self.token.cancel();
                "cancelling"
            }
            _ => return Err(Error::new("busy")),
        };
        if session {
            return Ok(
                json!({"sessionId":p.view["sessionId"],"turnId":p.view["turnId"],"status":status}),
            );
        }
        Ok(json!({"runId":p.view["runId"],"status":status}))
    }
    pub fn text(&self, delta: &str) -> Result<()> {
        self.check()?;
        self.event("model.text_delta", json!({"delta":delta}))?;
        (self.send)(
            json!({"jsonrpc":"2.0","method":"text","params":{"requestId":self.id,"delta":delta}}),
        )
        .map_err(|_| Error::new("closed"))
    }
    pub fn check(&self) -> Result<()> {
        if self.token.is_cancelled() {
            Err(Error::new("cancelled"))
        } else {
            Ok(())
        }
    }
    pub async fn tool(
        &self,
        name: &str,
        args: Value,
        call_id: &str,
        round: u32,
        agent: Option<&str>,
    ) -> Result<Value> {
        let mut fields = json!({"requestId":self.id,"name":name,"arguments":args,"callId":call_id,"round":round});
        if let Some(agent) = agent {
            fields["agent"] = json!(agent);
        }
        self.reverse("tool", fields).await
    }
    pub async fn approve(
        &self,
        server: &str,
        name: &str,
        args: &Value,
        call_id: Option<&str>,
        agent: Option<&str>,
    ) -> Result<()> {
        let mut fields = json!({"requestId":self.id,"server":server,"name":name,"arguments":args,"provider":"chatgpt"});
        if let Some(id) = call_id {
            fields["callId"] = json!(id);
        }
        if let Some(agent) = agent {
            fields["agent"] = json!(agent);
        }
        let response = self.reverse("approve", fields).await?;
        if response == true {
            Ok(())
        } else {
            Err(Error::new("permission_denied"))
        }
    }
    async fn reverse(&self, method: &str, params: Value) -> Result<Value> {
        self.check()?;
        let (tx, rx) = oneshot::channel();
        let id = format!("{method}-{}", uuid::Uuid::new_v4());
        self.pending.borrow_mut().insert(id.clone(), tx);
        (self.send)(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .map_err(|_| Error::new("closed"))?;
        tokio::select! {
            biased;
            _=self.token.cancelled()=>Err(Error::new("cancelled")),
            reply=rx=>reply.map_err(|_|Error::new("tool_failed"))?,
        }
    }
}
fn accept_reply(pending: &ResponseSlot, msg: &Value) {
    let mut slot = pending.borrow_mut();
    if msg["jsonrpc"] != "2.0" || msg.get("method").is_some() {
        return;
    }
    if let Some(tx) = msg["id"].as_str().and_then(|id| slot.remove(id)) {
        let result = if msg.get("error").is_some() {
            Err(Error::new("tool_failed"))
        } else {
            msg.get("result").cloned().ok_or(Error::new("tool_output"))
        };
        let _ = tx.send(result);
    }
}
fn is_request(m: &Value) -> bool {
    m["jsonrpc"] == "2.0"
        && m["method"].is_string()
        && m["id"]
            .as_u64()
            .is_some_and(|id| id > 0 && id <= 9_007_199_254_740_991)
}
fn notification(m: &Value) -> bool {
    m["jsonrpc"] == "2.0" && m["method"].is_string() && m.get("id").is_none()
}
// Only describe this pipe's current operation. No tool catalog, profile or provider access.
fn activity(params: Option<&Value>, active: Option<(u64, bool)>) -> Result<Value> {
    if params.is_some_and(|p| p.as_object().is_none_or(|o| !o.is_empty())) {
        return Err(Error::new("invalid_params"));
    }
    Ok(match active {
        None => json!({"status":"idle"}),
        Some((id, cancelling)) => json!({
            "status": if cancelling { "cancelling" } else { "busy" },
            "requestId":id
        }),
    })
}

async fn dispatch(
    runtime: &mut Option<Runtime>,
    method: &str,
    params: Value,
    peer: &Peer<'_>,
) -> Result<Value> {
    if !params.is_object() {
        return Err(Error::new("invalid_params"));
    }
    if method == "initialize" {
        if runtime.is_some() {
            return Err(Error::new("already_initialized"));
        }
        let init: Init =
            serde_json::from_value(params).map_err(|_| Error::new("invalid_params"))?;
        if init.protocol != 1 {
            return Err(Error::new("protocol_mismatch"));
        }
        if [&init.name, &init.profile].iter().any(|s| {
            s.trim().is_empty()
                || s.len() > 128
                || s.chars().any(char::is_control)
                || s.trim() != s.as_str()
        }) {
            return Err(Error::new("invalid_params"));
        }
        let live = Live::open(&init.name, &init.profile).await?;
        *runtime = Some(Runtime {
            live,
            engine: Engine::default(),
            events: init.events,
        });
        return Ok(
            json!({"protocol":1,"version":env!("CARGO_PKG_VERSION"),"capabilities":{"activity":true,"vision":true,"webSearch":true,"agentSessions":true,"agentRuns":true,"agentTeams":true,"agentTeamControls":true,"reasoningEffort":true,"longRuns":true,"ultra":true,"tokenUsage":true,"chatStorage":true,"mcp":cfg!(feature="mcp"),"memory":cfg!(feature="memory")}}),
        );
    }
    let Runtime { live, engine, .. } = runtime.as_mut().ok_or(Error::new("not_initialized"))?;
    if method == "getActivity" {
        return activity(Some(&params), None);
    }
    engine.bind_owner(live.auth.run_owner());
    engine.files = live.auth.run_files();
    let result = match method {
        "getSession" => live.auth.session().await,
        "signIn" => {
            let s = live.auth.sign_in(peer.token.clone()).await?;
            engine.bind_owner(live.auth.run_owner());
            engine.clear();
            engine.resume();
            Ok(s)
        }
        "signOut" => {
            engine.sign_out().await;
            live.auth.sign_out().await
        }
        "listModels" => engine.catalog(live, peer).await,
        "configure" => engine.configure(params, peer).await,
        "listTools" => Ok(engine.list_tools()),
        "callTool" => engine.direct(params, peer).await,
        "remember" | "recall" | "forget" => {
            if !engine.memory_enabled() {
                return Err(Error::new("memory_disabled"));
            }
            live.auth.memory(method, params)
        }
        "saveChat" | "listChats" | "restoreChat" | "deleteChat" => {
            engine.manage_chat(method, params)
        }
        "createAgentSession" | "listAgentSessions" | "getAgentSession" | "openAgentSession"
        | "closeAgentSession" | "deleteAgentSession" | "updateAgentSession" | "sendAgentTurn"
        | "getAgentTurn" | "resumeAgentTurn" | "pauseAgentTurn" | "cancelAgentTurn"
        | "resolveAgentTurn" => {
            if !live.auth.has_plan() {
                return Err(Error::new("reauth_required"));
            }
            engine.session(method, params, live, peer).await
        }
        "getUsage" => engine.get_usage(params),
        "resumeRun" => engine.resume_run(params, live, peer).await,
        "getRun" | "listRuns" | "resolveRun" | "deleteRun" | "cancelRun" | "pauseRun" => {
            engine.manage(method, params)
        }
        "inspectImage" | "searchWeb" => engine.isolated(method, params, live, peer).await,
        "chat" | "run" => {
            let mut params = params;
            let keys = params.as_object_mut().unwrap().remove("memoryKeys");
            let notes = if let Some(keys) = keys.clone() {
                if !engine.memory_enabled() {
                    return Err(Error::new("memory_disabled"));
                }
                live.auth.select_notes(keys)?
            } else {
                None
            };
            engine.selected_keys = keys.unwrap_or(Value::Null);
            engine
                .turn_with_memory(method == "run", params, live, peer, notes)
                .await
        }
        "clear" => {
            engine.clear();
            Ok(Value::Null)
        }
        "resumeAfterLimit" => {
            engine.resume();
            Ok(Value::Null)
        }
        _ => Err(Error::new("method_not_found")),
    };
    if let Err(e) = &result {
        if e.code == "limit" {
            engine.pause();
        }
        if matches!(
            e.code,
            "unauthorized" | "reauth_required" | "invalid_identity"
        ) {
            engine.clear();
        }
        if e.code == "unauthorized" {
            live.auth.invalidate().await?;
        }
    }
    result
}
pub async fn serve(
    rx: mpsc::Receiver<Result<Value>>,
    send: impl Fn(Value) -> io::Result<()>,
) -> io::Result<()> {
    let mut runtime = None;
    let result = serve_loop(&mut runtime, rx, send).await;
    if let Some(mut runtime) = runtime {
        runtime.engine.disconnect().await;
    }
    result
}

async fn serve_loop(
    runtime: &mut Option<Runtime>,
    mut rx: mpsc::Receiver<Result<Value>>,
    send: impl Fn(Value) -> io::Result<()>,
) -> io::Result<()> {
    let mut queued = None;
    loop {
        let next = if let Some(v) = queued.take() {
            Some(Ok(v))
        } else {
            rx.recv().await
        };
        let m = match next {
            None => break,
            Some(Err(e)) => {
                send(e.frame(Value::Null))?;
                continue;
            }
            Some(Ok(v)) => v,
        };
        if notification(&m) || (m["id"].is_string() && m.get("method").is_none()) {
            continue;
        }
        if !is_request(&m) {
            send(Error::new("invalid_request").frame(Value::Null))?;
            continue;
        }
        let id = m["id"].as_u64().unwrap();
        let peer = Peer {
            id,
            progress: Default::default(),
            events: runtime.as_ref().is_some_and(|r| r.events),
            token: CancellationToken::new(),
            send: &send,
            pending: Default::default(),
        };
        let params = m.get("params").cloned().unwrap_or_else(|| json!({}));
        let initialized = runtime.is_some();
        let work = dispatch(runtime, m["method"].as_str().unwrap(), params, &peer);
        tokio::pin!(work);
        // Keep reading while a model is streaming or awaiting a tool. Only sign-out
        // is queued, so it can retire the latest grant after cancelling a turn.
        let response = loop {
            tokio::select! {
                biased;
                result=&mut work=>break result,
                message=rx.recv()=>match message{
                    None=>{peer.progress.borrow_mut().disconnected=true;peer.token.cancel();break work.await},
                    Some(Err(e))=>send(e.frame(Value::Null))?,
                    Some(Ok(msg)) if notification(&msg)=>{
                        if msg["method"]=="cancel" && msg["params"]["id"]==id {peer.token.cancel();}
                    }
                    Some(Ok(msg)) if is_request(&msg)=>{
                        if msg["method"]=="signOut" && queued.is_none() && msg["id"]!=id{
                            peer.token.cancel();
                            queued=Some(msg);
                        }else if msg["id"] != id && ((initialized && msg["method"] == "getActivity") ||
                            matches!(msg["method"].as_str(),Some("pauseRun"|"cancelRun"|"getRun"|"getAgentSession"|"getAgentTurn"|"cancelAgentTurn"|"pauseAgentTurn"))) {
                            let reply=match peer.control(&msg){
                                Ok(v)=>json!({"jsonrpc":"2.0","id":msg["id"],"result":v}),
                                Err(e)=>e.frame(msg["id"].clone()),
                            };
                            send(reply)?;
                        }else {send(Error::new("busy").frame(msg["id"].clone()))?;}
                    }
                    Some(Ok(msg)) if msg["id"].is_string()=>accept_reply(&peer.pending,&msg),
                    Some(Ok(_))=>send(Error::new("invalid_request").frame(Value::Null))?,
                }
            }
        };
        send(match response {
            Ok(v) => json!({"jsonrpc":"2.0","id":id,"result":v}),
            Err(e) => e.frame(json!(id)),
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_acknowledgement_is_not_idle() {
        let peer = Peer {
            id: 21,
            progress: Default::default(),
            events: false,
            token: CancellationToken::new(),
            send: &|_| Ok(()),
            pending: Default::default(),
        };
        let request = json!({"method":"getActivity","params":{}});
        peer.token.cancel();
        assert_eq!(
            peer.control(&request).unwrap(),
            json!({"status":"cancelling","requestId":21})
        );
        assert!(
            peer.control(&json!({"method":"getActivity","params":null}))
                .is_err()
        );
    }
}
