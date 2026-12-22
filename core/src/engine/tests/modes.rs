use super::*;
use crate::api::within;
use std::cell::Cell;

#[derive(Default)]
struct Modes {
    requests: Vec<Value>,
    out: std::collections::VecDeque<Output>,
    children: Vec<Vec<Value>>,
    fail_child: bool,
    wait: bool,
}
impl Provider for Modes {
    async fn catalog(&mut self, _: &Peer<'_>, _: Instant) -> Result<Value> {
        Ok(json!([{"slug":"fixture","reasoningEfforts":["max","ultra"]}]))
    }
    async fn respond(&mut self, body: Value, p: &Peer<'_>, end: Instant) -> Result<Output> {
        self.requests.push(body);
        if self.wait {
            return within(p, end, std::future::pending()).await;
        }
        self.out.pop_front().ok_or(Error::new("temporary"))
    }
    async fn delegate(
        &mut self,
        bodies: Vec<Value>,
        _: &Peer<'_>,
        _: Instant,
    ) -> Result<Vec<Result<Output>>> {
        let n = bodies.len();
        self.children.push(bodies);
        Ok((0..n)
            .map(|i| {
                if i == 1 && self.fail_child {
                    Err(Error::new("temporary"))
                } else {
                    let mut out = reply("private specialist text");
                    out.usage = Some(crate::stream::Tokens {
                        input: 40,
                        output: 12,
                        cached: Some(8),
                    });
                    Ok(out)
                }
            })
            .collect())
    }
}
fn request(mode: &str) -> Value {
    json!({"model":"fixture","text":"synthetic coordinator context","reasoningEffort":mode})
}
fn delegate(id: &str) -> Value {
    json!({"type":"function_call","namespace":"local","name":"agentport_delegate","call_id":id,"arguments":json!({"task":id}).to_string()})
}
fn tool_peer<'a>(
    p: &Peer<'_>,
    n: &'a Cell<u32>,
) -> impl Fn(Value) -> std::io::Result<()> + use<'a> {
    let pending = p.pending.clone();
    move |v| {
        if v["method"] == "tool" {
            n.set(n.get() + 1);
            pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!(4)))
                .unwrap();
        }
        Ok(())
    }
}
#[tokio::test]
async fn ultra_scopes_and_joins_specialists_without_streaming_their_text() {
    for run in [true, false] {
        let mut f = Modes::default();
        f.out
            .extend([turn(vec![delegate("a"), delegate("b")]), reply("final")]);
        let events = RefCell::new(Vec::new());
        let send = |v: Value| {
            assert_ne!(v["method"], "tool");
            assert!(!v.to_string().contains("private specialist"));
            events.borrow_mut().push(v);
            Ok(())
        };
        let mut p = peer(&send);
        p.events = true;
        let mut engine = Engine::default();
        assert_eq!(
            engine
                .turn(run, request("ultra"), &mut f, &p)
                .await
                .unwrap(),
            "final"
        );
        let usage = engine.get_usage(json!({})).unwrap();
        assert_eq!(usage["totals"]["totalTokens"], 104);
        assert_eq!(usage["totals"]["requests"], 4);
        assert_eq!(usage["specialists"][0]["callId"], "a");
        assert_eq!(usage["specialists"][1]["totalTokens"], 52);
        assert_eq!(usage["coordinator"]["requests"], 2);
        assert_eq!(f.requests.len(), 2);
        for b in &f.requests {
            assert_eq!(b["reasoning"], json!({"effort":"max"}));
            assert_eq!(b["tools"][0]["tools"][0]["name"], "agentport_delegate");
            assert!(b.get("multi_agent").is_none());
        }
        assert_eq!(f.children.len(), 1);
        assert_eq!(f.children[0].len(), 2);
        for b in &f.children[0] {
            assert!(b.get("tools").is_none());
            assert_eq!(b["store"], false);
            assert!(!b.to_string().contains("synthetic coordinator"));
        }
        assert_eq!(f.requests[1]["input"][3]["call_id"], "a");
        assert_eq!(f.requests[1]["input"][4]["call_id"], "b");
        assert_eq!(
            events
                .borrow()
                .iter()
                .filter(|v| v["params"]["type"] == "agent.completed")
                .count(),
            if run { 2 } else { 0 }
        );
        if !run {
            f.out.push_back(reply("next"));
            engine
                .turn(false, json!({"text":"next"}), &mut f, &p)
                .await
                .unwrap();
            assert!(
                f.requests[2].get("tools").is_none() && f.requests[2].get("reasoning").is_none()
            );
        }
    }
}
#[tokio::test]
async fn ultra_rechecks_limits_and_only_retries_lost_read_only_child_on_explicit_resume() {
    let mut f = Modes::default();
    let mut q = request("ultra");
    q["maxToolCalls"] = json!(1);
    f.out
        .extend([turn(vec![delegate("a"), delegate("b")]), reply("done")]);
    let p = peer(&|_| Ok(()));
    let mut e = Engine::default();
    let err = e.turn(true, q, &mut f, &p).await.unwrap_err();
    let d = err.details.unwrap();
    assert_eq!(d["reason"], "call_limit");
    assert!(f.children.is_empty());
    let res = json!({"runId":d["runId"],"maxToolCalls":2});
    f.fail_child = true;
    assert_eq!(
        e.resume_run(res.clone(), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "temporary"
    );
    f.fail_child = false;
    assert_eq!(e.resume_run(res, &mut f, &p).await.unwrap(), "done");
    assert_eq!(f.children[1].len(), 1);
    assert_eq!(f.children[1][0]["input"][0]["content"], "b");
    assert_eq!(f.requests[1]["input"].as_array().unwrap().len(), 5);
}
#[tokio::test]
async fn repeated_receipts_stop_before_fourth_dispatch_and_resume_explicitly() {
    let mut f = Modes::default();
    for i in 1..=4 {
        f.out.push_back(turn(vec![call(&i.to_string(), 2)]));
    }
    f.out.push_back(reply("done"));
    let mut p = peer(&|_| Ok(()));
    let n = Cell::new(0);
    let send = tool_peer(&p, &n);
    p.send = &send;
    let mut e = Engine::default();
    let mut q = params();
    q["maxToolRounds"] = json!(100);
    let err = e.turn(true, q, &mut f, &p).await.unwrap_err();
    let d = err.details.unwrap();
    assert_eq!(d["reason"], "no_progress");
    assert_eq!(n.get(), 3);
    assert_eq!(
        e.resume_run(
            json!({"runId":d["runId"],"tools":params()["tools"]}),
            &mut f,
            &p
        )
        .await
        .unwrap(),
        "done"
    );
    assert_eq!(n.get(), 4);
}
#[tokio::test]
async fn long_segment_distinguishes_changed_actions_and_per_request_timeouts() {
    let mut f = Modes::default();
    for i in 1..=70 {
        f.out.push_back(turn(vec![call(&i.to_string(), i)]));
    }
    f.out.push_back(reply("done"));
    let mut p = peer(&|_| Ok(()));
    let n = Cell::new(0);
    let send = tool_peer(&p, &n);
    p.send = &send;
    let mut q = params();
    q["maxToolRounds"] = json!(512);
    q["maxToolCalls"] = json!(512);
    q["timeoutMs"] = json!(86400000);
    assert_eq!(
        Engine::default().turn(true, q, &mut f, &p).await.unwrap(),
        "done"
    );
    assert_eq!(n.get(), 70);
    f.wait = true;
    for (segment, model, expected) in [(5000, 10, "model_timeout"), (10, 5000, "timeout")] {
        let q = json!({"text":"test","modelTimeoutMs":model,"timeoutMs":segment});
        let err = Engine::default()
            .turn(true, q, &mut f, &p)
            .await
            .unwrap_err();
        assert_eq!(err.code, expected);
        assert_eq!(err.details.unwrap()["resumable"], true);
    }
    for value in [json!(-1), json!(513), json!(true)] {
        let q = json!({"text":"test","maxStagnantRounds":value});
        assert_eq!(
            Engine::default()
                .turn(true, q, &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "invalid_params"
        );
    }
}
#[tokio::test]
async fn unavailable_modes_and_ultra_name_collisions_fail_before_generation() {
    let mut f = Modes::default();
    let mut engine = Engine::default();
    let p = peer(&|_| Ok(()));
    for run in [false, true] {
        assert_eq!(
            engine
                .turn(run, request("persistent"), &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "unsupported_reasoning_effort"
        );
        let mut req = request("ultra");
        req["tools"] = json!([{"name":"agentport_delegate","description":"Conflicting tool","parameters":{"type":"object","properties":{},"additionalProperties":false}}]);
        assert_eq!(
            engine.turn(run, req, &mut f, &p).await.unwrap_err().code,
            if run { "duplicate" } else { "invalid_params" }
        );
    }
    assert!(f.requests.is_empty());
    assert!(f.children.is_empty());
}

#[tokio::test]
async fn crash_during_dispatch_preserves_missing_counts_for_both_roles() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Engine {
        files: Some(crate::auth::RunFiles::fixture(dir.path().to_owned())),
        ..Default::default()
    };
    let seen = Cell::new(0);
    let send = |v: Value| {
        if let Some(kind @ ("model.started" | "agent.started")) = v["params"]["type"].as_str() {
            let mut reopened = open();
            let saved = reopened
                .manage("getRun", json!({"runId":v["params"]["runId"]}))
                .unwrap();
            assert_eq!(saved["reason"], "connection_lost");
            let meter = &saved["usage"];
            assert!(
                meter["warnings"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("usage_unavailable"))
            );
            let count = seen.get();
            if count == 0 {
                assert_eq!(kind, "model.started");
                assert_eq!(meter["coordinator"]["requests"], 1);
                assert_eq!(meter["coordinator"]["reportedRequests"], 0);
            } else if kind == "agent.started" {
                assert_eq!(meter["specialists"].as_array().unwrap().len(), 2);
                assert_eq!(meter["totals"]["requests"], 3);
                assert_eq!(meter["totals"]["reportedRequests"], 1);
            }
            seen.set(count + 1);
        }
        Ok(())
    };
    let mut p = peer(&send);
    p.events = true;
    let mut f = Modes::default();
    let mut first = turn(vec![delegate("a"), delegate("b")]);
    first.usage = Some(crate::stream::Tokens {
        input: 100,
        output: 50,
        cached: None,
    });
    f.out.extend([first, reply("final")]);
    let mut q = request("ultra");
    q["persist"] = json!(true);
    let mut engine = open();
    engine.turn(true, q, &mut f, &p).await.unwrap();
    assert_eq!(seen.get(), 4);
    assert_eq!(engine.last_usage["totals"]["requests"], 4);
    assert_eq!(engine.last_usage["totals"]["reportedRequests"], 3);
}

#[tokio::test]
async fn specialist_pair_must_fit_together_before_either_is_sent() {
    let mut f = Modes::default();
    let mut first = turn(vec![delegate("a"), delegate("b")]);
    first.usage = Some(crate::stream::Tokens {
        input: 890,
        output: 10,
        cached: None,
    });
    f.out.push_back(first);
    let mut q = request("ultra");
    q["maxTokens"] = json!(1050);
    let p = peer(&|_| Ok(()));
    let mut engine = Engine::default();
    let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
    assert_eq!(err.details.unwrap()["reason"], "token_limit");
    assert!(f.children.is_empty());
    assert_eq!(engine.last_usage["segment"]["requests"], 1);
}
