use super::*;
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
        text: String::new(),
        items: calls,
    }
}
fn reply(s: &str) -> Output {
    Output {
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
            let (id, tx) = pending.borrow_mut().take().unwrap();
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
                .take()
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
