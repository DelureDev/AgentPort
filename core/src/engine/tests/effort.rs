use super::*;
use std::cell::Cell;

struct Account {
    catalog: Value,
    lookups: usize,
    model: Fixture,
    cancel_on_lookup: bool,
    refuse: bool,
}
impl Account {
    fn new(levels: &[&str]) -> Self {
        Self {
            catalog: json!([{"slug":"fixture","display_name":"Fixture","reasoningEfforts":levels}]),
            lookups: 0,
            model: Fixture::default(),
            cancel_on_lookup: false,
            refuse: false,
        }
    }
}
impl Provider for Account {
    async fn catalog(&mut self, peer: &Peer<'_>, _: Instant) -> Result<Value> {
        self.lookups += 1;
        if self.cancel_on_lookup {
            peer.token.cancel()
        }
        Ok(self.catalog.clone())
    }
    async fn respond(&mut self, body: Value, peer: &Peer<'_>, end: Instant) -> Result<Output> {
        if self.refuse {
            self.model.sent.push(body);
            return Err(crate::api::refusal(
                400,
                &json!({"error":{"param":"reasoning.effort","code":"unsupported_value"}}),
            ));
        }
        self.model.respond(body, peer, end).await
    }
}
fn selected() -> Value {
    json!({"text":"test","model":"fixture","reasoningEffort":"high"})
}

#[tokio::test]
async fn profile_scoped_choices_and_stale_catalog_fail_before_inference() {
    let client = peer(&|_| Ok(()));
    let mut engine = Engine::default();
    let mut a = Account::new(&["low", "high"]);
    let mut b = Account::new(&["low"]);
    assert_eq!(
        engine.catalog(&mut a, &client).await.unwrap()[0]["reasoningEfforts"],
        json!(["low", "high"])
    );
    assert_eq!(
        engine.catalog(&mut b, &client).await.unwrap()[0]["reasoningEfforts"],
        json!(["low"])
    );
    for agent in [true, false] {
        for p in [
            json!({"text":"test","reasoningEffort":"low"}),
            json!({"text":"test","model":"fixture","reasoningEffort":1}),
            json!({"text":"test","model":"fixture","reasoningEffort":null}),
        ] {
            let err = engine.turn(agent, p, &mut b, &client).await.unwrap_err();
            assert_eq!(
                err.frame(json!(1))["error"]["data"]["code"],
                "invalid_params"
            );
        }
        for level in ["high", "Low", "auto", " low", ""] {
            let mut p = selected();
            p["reasoningEffort"] = json!(level);
            let err = engine.turn(agent, p, &mut b, &client).await.unwrap_err();
            assert_eq!(
                err.frame(json!(1))["error"]["data"]["code"],
                "unsupported_reasoning_effort"
            );
        }
        a.catalog = json!([{"slug":"fixture","reasoningEfforts":[]}]);
        assert_eq!(
            engine
                .turn(agent, selected(), &mut a, &client)
                .await
                .unwrap_err()
                .code,
            "unsupported_reasoning_effort"
        );
        a.catalog = json!([{"slug":"another","reasoningEfforts":["high"]}]);
        for p in [selected(), json!({"text":"test","model":"fixture"})] {
            let err = engine.turn(agent, p, &mut a, &client).await.unwrap_err();
            assert_eq!(
                err.frame(json!(1))["error"]["data"]["code"],
                "model_unavailable"
            );
        }
    }
    assert!(a.model.sent.is_empty() && b.model.sent.is_empty());
}

#[tokio::test]
async fn chat_effort_is_per_turn_and_automatic_requests_keep_their_shape() {
    let client = peer(&|_| Ok(()));
    let mut engine = Engine::default();
    let mut a = Account::new(&["high"]);
    a.model
        .out
        .extend([reply("one"), reply("two"), reply("three"), reply("four")]);
    engine
        .turn(false, selected(), &mut a, &client)
        .await
        .unwrap();
    a.catalog[0]["reasoningEfforts"] = json!([]);
    for (agent, p) in [
        (false, json!({"text":"next","model":"fixture"})),
        (false, json!({"text":"auto"})),
        (true, json!({"text":"auto"})),
    ] {
        engine.turn(agent, p, &mut a, &client).await.unwrap();
    }
    assert_eq!(a.model.sent[0]["reasoning"], json!({"effort":"high"}));
    assert_eq!(a.model.sent[1]["input"][1]["content"], "one");
    for body in &a.model.sent[1..] {
        assert!(body.get("reasoning").is_none());
        assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    }
}

#[tokio::test]
async fn one_selection_covers_tool_rounds_final_answer_and_events() {
    let mut engine = Engine::default();
    let mut a = Account::new(&["low", "high"]);
    a.model.out.extend([
        turn(vec![call("one", 1)]),
        turn(vec![call("two", 2)]),
        reply("answer"),
    ]);
    let mut client = peer(&|_| Ok(()));
    client.events = true;
    let pending = client.pending.clone();
    let starts = RefCell::new(Vec::new());
    let capture = |v: Value| {
        if v["method"] == "tool" {
            pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!(4)))
                .unwrap();
        } else if v["params"]["type"] == "model.started" {
            starts.borrow_mut().push(v["params"].clone());
        }
        Ok(())
    };
    client.send = &capture;
    let mut p = selected();
    p["tools"] = params()["tools"].clone();
    p["maxToolRounds"] = json!(2);
    assert_eq!(
        engine.turn(true, p, &mut a, &client).await.unwrap(),
        "answer"
    );
    assert_eq!(a.lookups, 1);
    assert_eq!(a.model.sent.len(), 3);
    for body in &a.model.sent {
        assert_eq!(body["model"], "fixture");
        assert_eq!(body["reasoning"], json!({"effort":"high"}));
    }
    assert_eq!(starts.borrow().len(), 3);
    for event in starts.borrow().iter() {
        assert_eq!(event["reasoningEffort"], "high");
        assert_eq!(event["model"], "fixture");
    }
    let id = starts.borrow()[0]["runId"].clone();
    assert_eq!(
        engine.manage("getRun", json!({"runId":id})).unwrap()["reasoningEffort"],
        "high"
    );
}

#[tokio::test]
async fn checkpoint_keeps_effort_and_rechecks_before_pending_side_effects() {
    let root = tempfile::tempdir().unwrap();
    let make = || Engine {
        files: Some(crate::auth::RunFiles::fixture(root.path().to_owned())),
        ..Default::default()
    };
    let mut a = Account::new(&["high"]);
    a.model
        .out
        .extend([turn(vec![call("one", 1), call("two", 2)]), reply("answer")]);
    let count = Cell::new(0);
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let capture = |v: Value| {
        if v["method"] == "tool" {
            count.set(count.get() + 1);
            pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!(4)))
                .unwrap();
        }
        Ok(())
    };
    client.send = &capture;
    let mut p = selected();
    p["persist"] = json!(true);
    p["tools"] = params()["tools"].clone();
    p["toolIdentity"] = json!("fixture-v1");
    p["maxToolCalls"] = json!(1);
    let err = make().turn(true, p, &mut a, &client).await.unwrap_err();
    assert_eq!(err.code, "budget");
    let id = err.details.unwrap()["runId"].clone();
    let resume =
        json!({"runId":id,"toolIdentity":"fixture-v1","tools":params()["tools"],"maxToolCalls":3});
    for field in ["model", "reasoningEffort"] {
        let mut override_params = resume.clone();
        override_params[field] = json!("other");
        assert_eq!(
            make()
                .resume_run(override_params, &mut a, &client)
                .await
                .unwrap_err()
                .code,
            "invalid_params"
        );
    }
    for (catalog, code) in [
        (
            json!([{"slug":"fixture","reasoningEfforts":["low"]}]),
            "unsupported_reasoning_effort",
        ),
        (json!([{"slug":"other"}]), "model_unavailable"),
    ] {
        a.catalog = catalog;
        let err = make()
            .resume_run(resume.clone(), &mut a, &client)
            .await
            .unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err.details.unwrap()["resumable"], true);
        assert_eq!(count.get(), 0);
        assert_eq!(a.model.sent.len(), 1);
        let view = make().manage("getRun", json!({"runId":id})).unwrap();
        assert_eq!(view["status"], "paused");
        assert_eq!(view["reasoningEffort"], "high");
    }
    a.catalog = json!([{"slug":"fixture","reasoningEfforts":["high"]}]);
    assert_eq!(
        make().resume_run(resume, &mut a, &client).await.unwrap(),
        "answer"
    );
    assert_eq!(count.get(), 2);
    assert_eq!(a.model.sent[1]["reasoning"]["effort"], "high");
}

#[tokio::test]
async fn cancellation_and_provider_refusal_never_retry() {
    for cancel in [false, true] {
        let mut a = Account::new(&["high"]);
        a.cancel_on_lookup = cancel;
        a.refuse = !cancel;
        let client = peer(&|_| Ok(()));
        let err = Engine::default()
            .turn(true, selected(), &mut a, &client)
            .await
            .unwrap_err();
        assert_eq!(
            err.code,
            if cancel {
                "cancelled"
            } else {
                "unsupported_reasoning_effort"
            }
        );
        assert_eq!(a.model.sent.len(), usize::from(!cancel));
    }
}

#[tokio::test]
async fn context_catalog_is_effective_even_with_a_larger_override() {
    let mut account = Account::new(&[]);
    account.catalog[0]["contextWindowTokens"] = json!(256);
    let mut e = Engine::default();
    let p = peer(&|_| Ok(()));
    for override_window in [None, Some(10000)] {
        let mut q = json!({"model":"fixture","text":"z".repeat(900)});
        if let Some(window) = override_window {
            q["contextWindowTokens"] = json!(window);
        }
        let err = e.turn(true, q, &mut account, &p).await.unwrap_err();
        assert_eq!(err.details.unwrap()["reason"], "context_limit");
        assert_eq!(e.last_usage["context"]["windowTokens"], 256);
        assert_eq!(e.last_usage["context"]["source"], "catalog");
    }
    assert!(account.model.sent.is_empty());
}
