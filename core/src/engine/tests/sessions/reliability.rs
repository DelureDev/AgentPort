use super::*;

#[tokio::test]
async fn resume_requires_space_for_the_journal_before_any_dispatch() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let invoked = std::cell::Cell::new(0);
    let send = |v: Value| {
        if v["method"] == "tool" {
            invoked.set(invoked.get() + 1);
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(6)))
                .unwrap();
        }
        Ok(())
    };
    client.send = &send;
    let s = engine
        .session(
            "createAgentSession",
            json!({
                "name":"work","allowedTools":["local.double"]
            }),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let mut p = ask(id, "action", 0, "calculate");
    p["tools"] = params()["tools"].clone();
    p["maxToolCalls"] = json!(1);
    f.out
        .extend([turn(vec![call("one", 1), call("two", 2)]), reply("done")]);
    let failure = engine
        .session("sendAgentTurn", p, &mut f, &client)
        .await
        .unwrap_err();
    assert_eq!(failure.details.unwrap()["reason"], "call_limit");
    assert_eq!(invoked.get(), 0);

    // Only the aggregate byte count of the four other records matters here.
    for i in 0..4 {
        engine
            .sessions
            .get_mut()
            .insert(format!("reserved-{i}"), vec![0; 25 * 1024 * 1024]);
    }
    let retry =
        json!({"sessionId":id, "turnId":"action", "tools":params()["tools"], "maxToolCalls":2});
    let blocked = engine
        .session("resumeAgentTurn", retry.clone(), &mut f, &client)
        .await;
    assert_eq!(invoked.get(), 0, "tools ran before capacity admission");
    assert_eq!(blocked.unwrap_err().code, "session_limit");
    assert_eq!(f.sent.len(), 1);
    engine.sessions.get_mut().remove("reserved-0");
    let complete = engine
        .session("resumeAgentTurn", retry.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(complete["text"], "done");
    assert_eq!(invoked.get(), 2);
    assert!(
        engine
            .session("resumeAgentTurn", retry, &mut f, &client)
            .await
            .is_err()
    );
    assert_eq!(invoked.get(), 2);
}

#[tokio::test]
async fn dropping_a_memory_turn_keeps_the_receipt_and_unknown_dispatch() {
    let mut engine = Engine::default();
    engine.bind_owner(Some("alice".into()));
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let dispatched = tokio::sync::Notify::new();
    let invoked = std::cell::Cell::new(0);
    let send = |v: Value| {
        if v["method"] == "tool" {
            invoked.set(invoked.get() + 1);
            if invoked.get() == 1 {
                pending
                    .borrow_mut()
                    .pop_first()
                    .unwrap()
                    .1
                    .send(Ok(json!(6)))
                    .unwrap();
            } else {
                dispatched.notify_one();
            }
        }
        Ok(())
    };
    client.send = &send;
    let s = engine
        .session(
            "createAgentSession",
            json!({
                "name":"work","allowedTools":["local.double"]
            }),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let mut p = ask(id, "action", 0, "calculate");
    p["tools"] = params()["tools"].clone();
    f.out.push_back(turn(vec![call("one", 3), call("two", 4)]));
    tokio::select! {
        _ = dispatched.notified() => {},
        result = engine.session("sendAgentTurn", p.clone(), &mut f, &client) => panic!("unexpected completion {result:?}"),
    }
    let check = peer(&|_| panic!("must not redispatch"));
    let key = json!({"sessionId":id,"turnId":"action"});
    let turn = engine
        .session("getAgentTurn", key, &mut f, &check)
        .await
        .unwrap();
    assert_eq!(turn["status"], "needs_resolution");
    assert_eq!(turn["calls"][0]["state"], "completed");
    assert_eq!(turn["calls"][1]["state"], "unknown");
    assert_eq!(
        engine
            .session("sendAgentTurn", p, &mut f, &check)
            .await
            .unwrap(),
        turn
    );
    assert_eq!(invoked.get(), 2);
}

#[tokio::test]
async fn near_frame_reply_cannot_be_committed_as_an_unreadable_success() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let client = peer(&|_| Ok(()));
    let s = engine
        .session(
            "createAgentSession",
            json!({"name":"test","persist":true}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let p = ask(id, "big", 0, "test");
    f.out
        .push_back(turn(vec![json!({"type":"message","role":"assistant",
        "content":[{"type":"output_text","text":"z".repeat(LIMIT - 512)}]})]));
    let result = engine
        .session("sendAgentTurn", p.clone(), &mut f, &client)
        .await;
    assert!(matches!(
        result,
        Err(Error {
            code: "message_too_large",
            ..
        })
    ));
    drop(engine);
    let mut engine = engine_at(dir.path(), "alice");
    let got = engine
        .session(
            "getAgentTurn",
            json!({"sessionId":id,"turnId":"big"}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(got["status"], "failed");
    assert_eq!(got["reason"], "message_too_large");
    assert!(got.to_string().len() < 4096);
    assert_eq!(
        engine
            .session("sendAgentTurn", p, &mut f, &client)
            .await
            .unwrap(),
        got
    );
    assert_eq!(f.sent.len(), 1);
    f.out.push_back(reply("next"));
    let next = engine
        .session(
            "sendAgentTurn",
            ask(id, "next", 1, "try small"),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(next["text"], "next");
    assert_eq!(f.sent[1]["input"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn compact_projection_cannot_spend_space_reserved_for_a_receipt() {
    check_receipt_capacity(false).await;
    check_receipt_capacity(true).await;
}

async fn check_receipt_capacity(paired: bool) {
    // All reads return identical data. Projection can reference the first
    // result, but the recovery journal must retain every original receipt.
    let mut engine = Engine::default();
    engine.bind_owner(Some("alice".into()));
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let invoked = std::cell::Cell::new(0);
    let send = |v: Value| {
        if v["method"] == "tool" {
            invoked.set(invoked.get() + 1);
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!("z".repeat(1024 * 1024 - 4096))))
                .unwrap();
        }
        Ok(())
    };
    client.send = &send;
    let s = engine
        .session(
            "createAgentSession",
            json!({
                "name":"reads","allowedTools":["local.double"]
            }),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let mut p = ask(id, "full", 0, "calculate");
    p["tools"] = params()["tools"].clone();
    p["maxToolRounds"] = json!(12);
    p["maxToolCalls"] = json!(12);
    p["maxStagnantRounds"] = json!(0);
    p["compact"] = json!(true);
    let allowed = if paired { 7 } else { 8 };
    for n in 1..=allowed {
        f.out
            .push_back(turn(vec![call(&format!("read-{n}"), n as i64)]));
    }
    if paired {
        engine
            .configure(json!({"parallelTools":["local.double"]}), &client)
            .await
            .unwrap();
        f.out
            .push_back(turn(vec![call("first", 8), call("second", 9)]));
    } else {
        f.out.push_back(turn(vec![call("last", 9)]));
    }
    let failure = engine
        .session("sendAgentTurn", p, &mut f, &client)
        .await
        .unwrap_err();
    assert_eq!(invoked.get(), allowed);
    assert_eq!(failure.code, "session_limit");
    let state = engine
        .session(
            "getAgentTurn",
            json!({"sessionId":id,"turnId":"full"}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(state["status"], "failed");
    assert_eq!(state["recovery"], "review_or_restart");
    assert_eq!(state["calls"][allowed - 1]["state"], "completed");
    if paired {
        assert_eq!(state["calls"][allowed]["state"], "planned");
        assert_eq!(state["calls"][allowed + 1]["state"], "planned");
    } else {
        assert_eq!(state["calls"].as_array().unwrap().len(), allowed);
    }
}
