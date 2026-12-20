use crate::{Error, Result, api::Live, engine::Engine};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, io, rc::Rc};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
struct Init {
    protocol: u32,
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
}

type ResponseSlot = Rc<RefCell<Option<(String, oneshot::Sender<Result<Value>>)>>>;
pub struct Peer<'a> {
    pub id: u64,
    pub token: CancellationToken,
    pub send: &'a dyn Fn(Value) -> io::Result<()>,
    pub pending: ResponseSlot,
}
impl Peer<'_> {
    pub fn text(&self, delta: &str) -> Result<()> {
        self.check()?;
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
    pub async fn tool(&self, name: &str, args: Value, call_id: &str, round: u32) -> Result<Value> {
        self.reverse("tool",json!({"requestId":self.id,"name":name,"arguments":args,"callId":call_id,"round":round})).await
    }
    pub async fn approve(&self, server: &str, name: &str, args: &Value) -> Result<()> {
        let response = self.reverse("approve",json!({"requestId":self.id,"server":server,"name":name,"arguments":args,"provider":"chatgpt"})).await?;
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
        *self.pending.borrow_mut() = Some((id.clone(), tx));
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
    let Some((id, _)) = slot.as_ref() else { return };
    if msg["jsonrpc"] != "2.0" || msg.get("method").is_some() || msg["id"] != *id {
        return;
    }
    if let Some((_, tx)) = slot.take() {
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
        });
        return Ok(
            json!({"protocol":1,"version":env!("CARGO_PKG_VERSION"),"capabilities":{"mcp":cfg!(feature="mcp"),"memory":cfg!(feature="memory")}}),
        );
    }
    let Runtime { live, engine } = runtime.as_mut().ok_or(Error::new("not_initialized"))?;
    let result = match method {
        "getSession" => live.auth.session().await,
        "signIn" => {
            let s = live.auth.sign_in(peer.token.clone()).await?;
            engine.clear();
            engine.resume();
            Ok(s)
        }
        "signOut" => {
            engine.sign_out();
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
        "chat" | "run" => {
            let mut params = params;
            let keys = params.as_object_mut().unwrap().remove("memoryKeys");
            let notes = if let Some(keys) = keys {
                if !engine.memory_enabled() {
                    return Err(Error::new("memory_disabled"));
                }
                live.auth.select_notes(keys)?
            } else {
                None
            };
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
    mut rx: mpsc::Receiver<Result<Value>>,
    send: impl Fn(Value) -> io::Result<()>,
) -> io::Result<()> {
    let mut runtime = None;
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
            token: CancellationToken::new(),
            send: &send,
            pending: Default::default(),
        };
        let params = m.get("params").cloned().unwrap_or_else(|| json!({}));
        let work = dispatch(&mut runtime, m["method"].as_str().unwrap(), params, &peer);
        tokio::pin!(work);
        // Keep reading while a model is streaming or awaiting a tool. Only sign-out
        // is queued, so it can retire the latest grant after cancelling a turn.
        let response = loop {
            tokio::select! {
                biased;
                result=&mut work=>break result,
                message=rx.recv()=>match message{
                    None=>{peer.token.cancel();break work.await},
                    Some(Err(e))=>send(e.frame(Value::Null))?,
                    Some(Ok(msg)) if notification(&msg)=>{
                        if msg["method"]=="cancel" && msg["params"]["id"]==id {peer.token.cancel();}
                    }
                    Some(Ok(msg)) if is_request(&msg)=>{
                        if msg["method"]=="signOut" && queued.is_none() && msg["id"]!=id{
                            peer.token.cancel();
                            queued=Some(msg);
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
