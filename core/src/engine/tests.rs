use super::*;
mod extended;
mod sessions;
use crate::stream::Output;
use std::{cell::RefCell, collections::VecDeque};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct Fixture {
    sent: Vec<Value>,
    out: VecDeque<Output>,
}
impl Provider for Fixture {
    async fn catalog(&mut self, _: &Peer<'_>, _: Instant) -> Result<Value> {
        Ok(json!([{"slug":"fixture","display_name":"Fixture"}]))
    }
    async fn respond(&mut self, body: Value, p: &Peer<'_>, _: Instant) -> Result<Output> {
        assert_eq!(body["model"], "fixture");
        assert_eq!(body["store"], false);
        assert_eq!(body["stream"], true);
        self.sent.push(body);
        let result = self.out.pop_front().ok_or(Error::new("temporary"))?;
        if !result.text.is_empty() {
            p.text(&result.text)?;
        }
        Ok(result)
    }
}
fn peer(send: &dyn Fn(Value) -> std::io::Result<()>) -> Peer<'_> {
    Peer {
        id: 7,
        progress: Default::default(),
        events: false,
        token: CancellationToken::new(),
        pending: Default::default(),
        send,
    }
}
fn call(id: &str, x: i64) -> Value {
    json!({"type":"function_call","namespace":"local","name":"double","arguments":json!({"x":x}).to_string(),"call_id":id,"status":"completed"})
}
fn params() -> Value {
    json!({"text":"double 3","tools":[{"name":"double","description":"Double an integer","parameters":{"type":"object","properties":{"x":{"type":"integer","minimum":1}},"required":["x"]}}]})
}
fn turn(calls: Vec<Value>) -> Output {
    Output {
        usage: None,
        text: String::new(),
        items: calls,
    }
}
fn reply(s: &str) -> Output {
    Output {
        usage: None,
        text: s.into(),
        items: vec![],
    }
}
#[tokio::test]
async fn complete_turns_only_are_replayed_and_clear_works() {
    let mut engine = Engine::default();
    let mut fixture = Fixture::default();
    fixture.out.push_back(reply("37"));
    let events = RefCell::new(Vec::new());
    let capture = |v| {
        events.borrow_mut().push(v);
        Ok(())
    };
    let client = peer(&capture);
    let p = json!({"text":"test"});
    assert_eq!(
        engine
            .turn(false, p.clone(), &mut fixture, &client)
            .await
            .unwrap(),
        "37"
    );
    assert_eq!(events.borrow()[0]["params"]["delta"], "37");
    assert!(
        engine
            .turn(false, p.clone(), &mut fixture, &client)
            .await
            .is_err()
    );
    fixture.out.push_back(reply("42"));
    engine
        .turn(false, p.clone(), &mut fixture, &client)
        .await
        .unwrap();
    assert_eq!(fixture.sent[2]["input"].as_array().unwrap().len(), 3);
    assert_eq!(fixture.sent[2]["input"][1]["content"], "37");
    engine.clear();
    assert!(engine.history.is_empty());
    engine.pause();
    assert_eq!(
        engine
            .turn(false, p.clone(), &mut fixture, &client)
            .await
            .unwrap_err()
            .code,
        "limit"
    );
    engine.resume();
    assert!(!engine.paused);
}
#[tokio::test]
async fn tool_chain_preserves_call_ids_and_reasoning() {
    let mut engine = Engine::default();
    let mut fixture = Fixture::default();
    fixture.out.push_back(turn(vec![
        json!({"type":"reasoning","encrypted_content":"opaque"}),
        call("a", 3),
    ]));
    fixture.out.push_back(reply("6"));
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let capture = |v: Value| {
        if v["method"] == "tool" {
            assert_eq!(v["params"]["callId"], "a");
            assert_eq!(v["params"]["arguments"]["x"], 3);
            let (id, tx) = pending.borrow_mut().pop_first().unwrap();
            assert_eq!(id, v["id"]);
            tx.send(Ok(json!({"value":6}))).unwrap();
        }
        Ok(())
    };
    client.send = &capture;
    let r = engine
        .turn(true, params(), &mut fixture, &client)
        .await
        .unwrap();
    assert_eq!(r, "6");
    assert!(engine.history.is_empty());
    assert_eq!(fixture.sent[0]["tools"][0]["type"], "namespace");
    assert_eq!(
        fixture.sent[0]["tools"][0]["tools"][0]["parameters"]["additionalProperties"],
        false
    );
    assert_eq!(fixture.sent[1]["input"][1]["encrypted_content"], "opaque");
    assert_eq!(fixture.sent[1]["input"][3]["call_id"], "a");
    assert_eq!(fixture.sent[1]["input"][3]["output"], r#"{"value":6}"#);
}
#[tokio::test]
async fn whole_batch_validates_before_first_invocation() {
    let mut bad = call("b", 3);
    bad["arguments"] = json!(r#"{"x":3,"other":true}"#);
    for (second, code) in [
        (call("a", 5), "duplicate"),
        (call("b", -1), "arguments"),
        (bad, "arguments"),
        (json!({"type":"weird_call"}), "unknown_tool"),
        (
            json!({"type":"function_call","status":"incomplete"}),
            "incomplete",
        ),
    ] {
        let mut fixture = Fixture::default();
        fixture.out.push_back(turn(vec![call("a", 3), second]));
        let result = Engine::default()
            .turn(
                true,
                params(),
                &mut fixture,
                &peer(&|_| panic!("premature callback")),
            )
            .await
            .unwrap_err();
        assert_eq!(result.code, code);
    }
}
#[tokio::test]
async fn cancellation_interrupts_waiting_for_host() {
    let mut fixture = Fixture::default();
    fixture.out.push_back(turn(vec![call("a", 3)]));
    let mut client = peer(&|_| Ok(()));
    let token = client.token.clone();
    let abort = |_| {
        token.cancel();
        Ok(())
    };
    client.send = &abort;
    assert_eq!(
        Engine::default()
            .turn(true, params(), &mut fixture, &client)
            .await
            .unwrap_err()
            .code,
        "cancelled"
    );
    assert_eq!(fixture.sent.len(), 1);
}
#[tokio::test]
async fn schemas_and_secrets_stop_before_network() {
    let mut fixture = Fixture::default();
    let mut reference = params();
    reference["tools"][0]["parameters"]["properties"]["x"] = json!({"$ref":"file:///not-allowed"});
    let mut invalid_required = params();
    invalid_required["tools"][0]["parameters"]["required"] = json!([]);
    for p in [
        reference,
        invalid_required,
        json!({"text":"access_token=synthetic"}),
        json!({"text":"http://127.0.0.1:1234/auth/callback?test"}),
        json!({"text":"hello","instructions":"refresh_token=synthetic"}),
        json!({"text":"test","timeoutMs":0}),
    ] {
        assert!(
            Engine::default()
                .turn(true, p, &mut fixture, &peer(&|_| Ok(())))
                .await
                .is_err()
        );
    }
    assert!(fixture.sent.is_empty());
}
#[tokio::test]
async fn output_and_round_budgets_are_hard_limits() {
    for (output, expected, count) in [
        (json!({"access_token":"synthetic"}), "sensitive_input", 1),
        (
            json!([{"x":{"refresh_token":"synthetic"}}]),
            "sensitive_input",
            1,
        ),
        (json!({"id_token":"synthetic"}), "sensitive_input", 1),
        (json!({"code_verifier":"synthetic"}), "sensitive_input", 1),
        (json!({"id_token_hint":"synthetic"}), "sensitive_input", 1),
        (json!("z".repeat(1024 * 1024)), "budget", 1),
        (json!(2), "budget", 4),
    ] {
        let mut fixture = Fixture::default();
        for n in 1..=4 {
            fixture.out.push_back(turn(vec![call(&n.to_string(), 3)]))
        }
        let mut client = peer(&|_| Ok(()));
        let pending = client.pending.clone();
        let reply = |_| {
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(output.clone()))
                .unwrap();
            Ok(())
        };
        client.send = &reply;
        assert_eq!(
            Engine::default()
                .turn(true, params(), &mut fixture, &client)
                .await
                .unwrap_err()
                .code,
            expected
        );
        assert_eq!(fixture.sent.len(), count);
    }
}

#[tokio::test]
async fn host_permission_denies_before_dispatch_and_rejects_non_boolean_confirmation() {
    let mut engine = Engine::default();
    let mut fixture = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let sent = RefCell::new(Vec::new());
    let capture = |v: Value| {
        assert_eq!(v["method"], "approve");
        assert_eq!(v["params"]["name"], "local.double");
        sent.borrow_mut().push(v);
        pending
            .borrow_mut()
            .pop_first()
            .unwrap()
            .1
            .send(Ok(json!("yes")))
            .unwrap();
        Ok(())
    };
    client.send = &capture;
    for (permission, error) in [("deny", "unknown_tool"), ("ask", "permission_denied")] {
        engine
            .configure(json!({"permissions":{"local.double":permission}}), &client)
            .await
            .unwrap();
        engine.sign_out().await;
        engine.clear();
        engine.resume();
        fixture.out.push_back(turn(vec![call("one", 3)]));
        assert_eq!(
            engine
                .turn(true, params(), &mut fixture, &client)
                .await
                .unwrap_err()
                .code,
            error
        );
    }
    assert!(fixture.sent[0].get("tools").is_none());
    assert_eq!(sent.borrow().len(), 1);
    assert!(
        engine
            .configure(json!({"permissions":{"local.double":"Allow"}}), &client)
            .await
            .is_err()
    );
    assert!(
        engine
            .configure(json!({"provider":"unconfigured"}), &client)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn selected_context_is_per_request_only() {
    let mut engine = Engine::default();
    let mut fixture = Fixture::default();
    let client = peer(&|_| Ok(()));
    fixture.out.push_back(reply("first"));
    fixture.out.push_back(reply("second"));
    engine
        .turn_with_memory(
            false,
            json!({"text":"test"}),
            &mut fixture,
            &client,
            Some("isolated-note".into()),
        )
        .await
        .unwrap();
    engine
        .turn(false, json!({"text":"another"}), &mut fixture, &client)
        .await
        .unwrap();
    assert!(fixture.sent[0].to_string().contains("isolated-note"));
    assert!(!fixture.sent[1].to_string().contains("isolated-note"));
}

#[cfg(feature = "mcp")]
#[tokio::test]
async fn discovery_through_approval_and_followup_uses_real_http_mcp() {
    let (cfg, server) = crate::mcp::tests::mock_http(true, false).await;
    let mut engine = Engine::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let sent = RefCell::new(Vec::new());
    let capture = |v: Value| {
        if v["method"] == "approve" {
            assert_eq!(
                v["params"],
                json!({"requestId":7,"server":"demo","name":"demo.echo","arguments":{},"provider":"chatgpt"})
            );
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(true)))
                .unwrap();
        }
        sent.borrow_mut().push(v);
        Ok(())
    };
    client.send = &capture;
    let configured = engine
        .configure(json!({"mcpServers":{"demo":{"url":cfg.url}}}), &client)
        .await
        .unwrap();
    assert_eq!(configured["tools"][0]["permission"], "ask");
    assert_eq!(configured["tools"][0]["name"], "demo.echo");
    assert!(
        engine
            .configure(
                json!({"mcpServers":{"local":{"command":"forbidden"}}}),
                &client
            )
            .await
            .is_err()
    );
    assert_eq!(engine.list_tools(), configured["tools"]);
    assert_eq!(
        engine
            .direct(json!({"name":"demo.echo","arguments":{"bad":1}}), &client)
            .await
            .unwrap_err()
            .code,
        "arguments"
    );
    assert!(sent.borrow().is_empty());
    let mut fixture = Fixture::default();
    let wire = registry::alias("demo.echo");
    fixture.out.push_back(turn(vec![json!({"type":"function_call","namespace":"local","name":wire,"arguments":"{}","call_id":"c1","status":"completed"})]));
    fixture.out.push_back(reply("complete"));
    let result = engine
        .turn(true, json!({"text":"try it"}), &mut fixture, &client)
        .await
        .unwrap();
    assert_eq!(result, "complete");
    assert_eq!(fixture.sent[0]["tools"][0]["tools"][0]["name"], wire);
    assert!(
        fixture.sent[1]["input"][2]["output"]
            .as_str()
            .unwrap()
            .contains("synthetic")
    );
    assert_eq!(
        sent.borrow()
            .iter()
            .filter(|v| v["method"] == "approve")
            .count(),
        1
    );
    server.await.unwrap();
    engine.configure(json!({}), &client).await.unwrap();
    assert_eq!(engine.list_tools(), json!([]));
}

#[cfg(feature = "mcp")]
#[tokio::test]
async fn disconnected_mcp_requires_explicit_discovery_before_new_approval() {
    let (cfg, failed) = crate::mcp::tests::mock_http(false, false).await;
    let mut engine = Engine::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let approvals = std::cell::Cell::new(0);
    let approve = |v: Value| {
        if v["method"] == "approve" {
            approvals.set(approvals.get() + 1);
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(true)))
                .unwrap();
        }
        Ok(())
    };
    client.send = &approve;
    let config = |url| json!({"mcpServers":{"demo":{"url":url}}});
    engine.configure(config(cfg.url), &client).await.unwrap();
    failed.abort();
    assert!(failed.await.unwrap_err().is_cancelled());
    let call = json!({"name":"demo.echo","arguments":{}});
    assert!(engine.direct(call.clone(), &client).await.is_err());
    assert_eq!(approvals.get(), 1);
    let error = engine.direct(call.clone(), &client).await.unwrap_err();
    assert_eq!(error.code, "mcp_disconnected");
    assert_eq!(approvals.get(), 1);
    let (cfg, restored) = crate::mcp::tests::mock_http(false, false).await;
    engine.configure(config(cfg.url), &client).await.unwrap();
    assert_eq!(approvals.get(), 1);
    assert_eq!(
        engine.direct(call, &client).await.unwrap()["structuredContent"]["ok"],
        true
    );
    assert_eq!(approvals.get(), 2);
    restored.await.unwrap();
}

#[cfg(feature = "mcp")]
#[tokio::test]
async fn direct_tool_denial_never_calls_server() {
    let (cfg, server) = crate::mcp::tests::mock_http(false, false).await;
    let mut engine = Engine::default();
    let client = peer(&|_| panic!("denied tool requested consent"));
    engine
        .configure(
            json!({"mcpServers":{"demo":{"url":cfg.url}},"permissions":{"demo.echo":"deny"}}),
            &client,
        )
        .await
        .unwrap();
    let err = engine
        .direct(json!({"name":"demo.echo","arguments":{}}), &client)
        .await
        .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(!server.is_finished());
    server.abort();
}

#[tokio::test]
async fn opted_in_long_run() {
    for (tools, calls, outcome) in [(20, 64, "ok"), (21, 64, "budget"), (17, 16, "budget")] {
        let mut fixture = Fixture::default();
        for n in 1..=tools {
            fixture.out.push_back(turn(vec![call(&n.to_string(), 3)]));
        }
        fixture.out.push_back(reply("done"));
        let mut client = peer(&|_| Ok(()));
        let pending = client.pending.clone();
        let reply = |_| {
            if let Some((_, tx)) = pending.borrow_mut().pop_first() {
                tx.send(Ok(json!(6))).unwrap();
            }
            Ok(())
        };
        client.send = &reply;
        let mut p = params();
        // Exercise the configured budget even for deliberately identical calls.
        p["maxStagnantRounds"] = json!(0);
        p["maxToolRounds"] = json!(20);
        p["maxToolCalls"] = json!(calls);
        let result = Engine::default().turn(true, p, &mut fixture, &client).await;
        if outcome == "ok" {
            assert_eq!(result.unwrap(), "done");
            assert_eq!(fixture.sent.len(), 21);
            assert_eq!(
                fixture.sent.last().unwrap()["input"]
                    .as_array()
                    .unwrap()
                    .len(),
                41
            );
        } else {
            assert_eq!(result.unwrap_err().code, outcome);
        }
    }
}

mod agent;
mod effort;
mod modes;
mod teams;
mod usage;
