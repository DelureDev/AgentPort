use super::*;
use std::cell::Cell;

fn grant(name: &str, tools: &[&str]) -> Value {
    let mut m = member(name);
    m["tools"] = json!(tools);
    m
}
fn local() -> Value {
    let mut q = team(vec![vec![grant("reader", &["local.double"])]]);
    q["tools"] = params()["tools"].clone();
    q
}
fn charged(items: Vec<Value>) -> Output {
    let mut out = turn(items);
    out.usage = measured("fixture").usage;
    out
}

#[tokio::test]
async fn scoped_calls_require_consent_and_only_the_originating_member_sees_receipts() {
    let mut engine = Engine::default();
    let mut p = peer(&|_| Ok(()));
    p.events = true;
    let pending = p.pending.clone();
    let frames = RefCell::new(Vec::new());
    let send = |v: Value| {
        if matches!(v["method"].as_str(), Some("approve" | "tool")) {
            let tx = pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap();
            let response = if v["method"] == "approve" {
                json!(true)
            } else {
                json!({"raw":"member private receipt"})
            };
            tx.send(Ok(response)).unwrap();
        }
        frames.borrow_mut().push(v);
        Ok(())
    };
    p.send = &send;
    engine
        .configure(json!({"permissions":{"local.double":"allow"}}), &p)
        .await
        .unwrap();
    let mut q = local();
    let mut sibling = params()["tools"][0].clone();
    sibling["name"] = json!("sibling_only");
    q["tools"].as_array_mut().unwrap().push(sibling);
    q["team"]["stages"] = json!([
        [
            grant("reader", &["local.double"]),
            grant("other", &["local.sibling_only"])
        ],
        [member("reviewer")]
    ]);
    q["team"]["maxDepth"] = json!(2);
    let mut f = TeamProvider::default();
    f.children.extend([
        vec![
            Ok(charged(vec![
                json!({"type":"reasoning","encrypted_content":"opaque child reasoning"}),
                call("read1", 3),
            ])),
            Ok(measured("sibling result")),
        ],
        successes(&["reader summary"]),
        successes(&["review summary"]),
    ]);
    assert_eq!(engine.turn(true, q, &mut f, &p).await.unwrap(), "synthesis");
    let batches = &f.batches;
    assert_eq!(
        batches.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![2, 1, 1]
    );
    for (i, name) in ["double", "sibling_only"].iter().enumerate() {
        let defs = &batches[0][i]["tools"][0]["tools"];
        assert_eq!(defs.as_array().unwrap().len(), 1);
        assert_eq!(defs[0]["name"], *name);
    }
    assert_eq!(
        batches[1][0]["input"][1]["encrypted_content"],
        "opaque child reasoning"
    );
    assert_eq!(batches[1][0]["input"][3]["call_id"], "read1");
    assert!(
        batches[1][0]["input"][3]["output"]
            .as_str()
            .unwrap()
            .contains("member private receipt")
    );
    assert!(!batches[1][0].to_string().contains("sibling result"));
    for body in [&batches[2][0], &f.requests[0]] {
        assert!(body.to_string().contains("reader summary"));
        assert!(!body.to_string().contains("member private receipt"));
        assert!(!body.to_string().contains("opaque child reasoning"));
    }
    let frames = frames.borrow();
    let callbacks: Vec<_> = frames.iter().filter(|v| v["method"] != "event").collect();
    assert_eq!(callbacks.len(), 2);
    assert_eq!(callbacks[0]["method"], "approve");
    assert_eq!(callbacks[0]["params"]["name"], "local.double");
    assert_eq!(callbacks[1]["method"], "tool");
    for v in callbacks {
        assert_eq!(v["params"]["callId"], "read1");
        assert_eq!(v["params"]["agent"], "reader");
        assert_eq!(v["params"]["arguments"]["x"], 3);
    }
    for v in frames.iter().filter(|v| v["method"] == "event") {
        assert!(!v.to_string().contains("member private receipt"));
        if v["params"]["type"].as_str().unwrap().starts_with("tool.") {
            assert_eq!(v["params"]["agent"], "reader");
        }
    }
    let state = view(&mut engine);
    assert_eq!(state["calls"][0]["agent"], "reader");
    assert_eq!(state["calls"][0]["state"], "completed");
    assert_eq!(
        state["team"]["stages"][0][0]["tools"],
        json!(["local.double"])
    );
    assert_eq!(state["team"]["stages"][0][0]["budget"]["modelCallsUsed"], 2);
    assert_eq!(state["team"]["stages"][0][0]["budget"]["toolCallsUsed"], 1);
    assert_eq!(state["budget"]["callsUsed"], 5);
    assert_eq!(state["budget"]["totalCalls"], 5);
    assert_eq!(state["budget"]["roundsUsed"], 1);
    assert_eq!(state["usage"]["totals"]["totalTokens"], 260);
    assert!(!state.to_string().contains("member private receipt"));
}

#[tokio::test]
async fn missing_or_denied_grants_stop_all_stages_before_any_generation() {
    for name in [
        "local.missing",
        "local.double",
        "noServer.search",
        "local.agentport_delegate",
    ] {
        let mut engine = Engine::default();
        let p = peer(&|_| panic!("premature callback"));
        engine
            .configure(json!({"permissions":{"local.double":"deny"}}), &p)
            .await
            .unwrap();
        let mut q = local();
        q["team"]["stages"] = json!([[member("first")], [grant("late", &[name])]]);
        let mut f = TeamProvider::default();
        let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
        assert_eq!(err.code, "permission_denied", "{name}");
        assert!(f.requests.is_empty() && f.batches.is_empty());
    }
}

#[tokio::test]
async fn scoped_batches_cannot_call_a_sibling_tool_or_forge_a_call_id() {
    for (name, id) in [
        ("sibling_only", "wrong"),
        ("double", "team-1-2"),
        ("double", "first"),
        ("agentport_delegate", "nested"),
    ] {
        let mut f = TeamProvider::default();
        let mut q = local();
        let mut sibling = params()["tools"][0].clone();
        sibling["name"] = json!("sibling_only");
        q["tools"].as_array_mut().unwrap().push(sibling);
        q["team"]["stages"][0]
            .as_array_mut()
            .unwrap()
            .push(grant("other", &["local.sibling_only"]));
        let mut bad = call(id, 5);
        bad["name"] = json!(name);
        f.children.push_back(vec![
            Ok(turn(vec![call("first", 3), bad])),
            Ok(measured("other")),
        ]);
        let p = peer(&|_| panic!("invalid batch must not dispatch"));
        let err = Engine::default()
            .turn(true, q, &mut f, &p)
            .await
            .unwrap_err();
        assert!(
            matches!(err.code, "permission_denied" | "duplicate" | "unknown_tool"),
            "{name} {}",
            err.code
        );
        assert_eq!(f.batches.len(), 1);
        assert!(f.requests.is_empty());
    }
}

#[tokio::test]
async fn approval_refusal_under_an_allow_policy_stops_the_member_without_dispatch() {
    let mut engine = Engine::default();
    let mut p = peer(&|_| Ok(()));
    let pending = p.pending.clone();
    let send = |v: Value| {
        assert_eq!(v["method"], "approve");
        assert_eq!(v["params"]["agent"], "reader");
        pending
            .borrow_mut()
            .pop_first()
            .unwrap()
            .1
            .send(Ok(json!(false)))
            .unwrap();
        Ok(())
    };
    p.send = &send;
    engine
        .configure(json!({"permissions":{"local.double":"allow"}}), &p)
        .await
        .unwrap();
    let mut f = TeamProvider::default();
    f.children.push_back(vec![Ok(turn(vec![call("a", 3)]))]);
    assert_eq!(
        engine
            .turn(true, local(), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "permission_denied"
    );
    assert_eq!(view(&mut engine)["calls"][0]["state"], "denied");
    assert!(f.requests.is_empty());
}

#[tokio::test]
async fn control_ranges_and_wildcards_reject_invalid_plans_before_catalog_or_callbacks() {
    let mut positional = local();
    positional["team"]["stages"][0][0] =
        json!(["reader", "Read", "fixture", "low", ["local.double"]]);
    let mut invalid = vec![positional];
    for tools in [
        json!(["double"]),
        json!(["*"]),
        json!(["local.*"]),
        json!(["local.double", "local.double"]),
        json!(null),
        json!([{}]),
    ] {
        let mut q = local();
        q["team"]["stages"][0][0]["tools"] = tools;
        invalid.push(q);
    }
    for (field, v) in [
        ("maxDepth", json!(0)),
        ("maxDepth", json!(9)),
        ("maxDepth", Value::Null),
        ("maxRepeatedCalls", json!(-1)),
        ("maxRepeatedCalls", json!(513)),
        ("maxRepeatedCalls", Value::Null),
    ] {
        let mut q = local();
        q["team"][field] = v;
        invalid.push(q);
    }
    let mut q = local();
    q["team"]["maxDepth"] = json!(1);
    q["team"]["stages"]
        .as_array_mut()
        .unwrap()
        .push(json!([member("later")]));
    invalid.push(q);
    for (field, n) in [
        ("maxToolCalls", 512),
        ("maxToolRounds", 512),
        ("maxModelCalls", 512),
        ("maxTokens", 1_000_000_000),
        ("maxContextBytes", 8_388_608),
        ("maxToolResultBytes", 1_048_576),
    ] {
        for v in [json!(n + 1), json!(0), json!(false), Value::Null] {
            let mut q = local();
            q["team"]["stages"][0][0]["budget"] = json!({field:v});
            invalid.push(q);
        }
    }
    for budget in [Value::Null, json!({"extra":42}), json!([])] {
        let mut q = local();
        q["team"]["stages"][0][0]["budget"] = budget;
        invalid.push(q);
    }
    for q in invalid {
        let mut f = TeamProvider::default();
        let err = Engine::default()
            .turn(true, q.clone(), &mut f, &peer(&|_| panic!("callback")))
            .await
            .unwrap_err();
        assert_eq!(err.code, "invalid_params", "{q}");
        assert!(f.batches.is_empty());
    }
}

#[tokio::test]
async fn member_limits_cannot_expand_shared_limits_or_partially_admit_a_pair() {
    for (budget, reason) in [
        (json!({"maxTokens":1}), "agent_token_limit"),
        (json!({"maxContextBytes":32}), "agent_context_limit"),
    ] {
        let mut f = TeamProvider::default();
        let mut q = pair();
        q["team"]["stages"][0][1]["budget"] = budget;
        let err = Engine::default()
            .turn(true, q, &mut f, &peer(&|_| panic!("unexpected callback")))
            .await
            .unwrap_err();
        assert_eq!(err.code, "budget");
        let details = err.details.unwrap();
        assert_eq!(details["reason"], reason);
        assert_eq!(details["resumable"], false);
        assert_eq!(details["recovery"], "review_or_restart");
        assert!(f.batches.is_empty() && f.requests.is_empty());
    }
    let mut q = local();
    q["maxToolCalls"] = json!(1);
    q["team"]["stages"][0][0]["budget"] = json!({"maxModelCalls":10,"maxToolCalls":20});
    let mut f = TeamProvider::default();
    f.children
        .push_back(vec![Ok(charged(vec![call("lookup", 3)]))]);
    let mut engine = Engine::default();
    let err = engine
        .turn(true, q, &mut f, &peer(&|_| panic!("shared budget bypass")))
        .await
        .unwrap_err();
    assert_eq!(err.details.unwrap()["reason"], "call_limit");
    assert_eq!(view(&mut engine)["calls"][0]["state"], "planned");
}

#[tokio::test]
async fn impossible_member_batch_is_terminal_and_cannot_be_partially_dispatched() {
    let mut q = local();
    q["team"]["stages"][0][0]["budget"] = json!({"maxToolCalls":1});
    let mut f = TeamProvider::default();
    f.children
        .push_back(vec![Ok(charged(vec![call("one", 3), call("two", 4)]))]);
    let mut engine = Engine::default();
    let err = engine
        .turn(true, q, &mut f, &peer(&|_| panic!("partial dispatch")))
        .await
        .unwrap_err();
    assert_eq!(err.code, "budget");
    let state = view(&mut engine);
    assert_eq!(state["reason"], "agent_call_limit");
    assert_eq!(state["resumable"], false);
    assert_eq!(state["recovery"], "review_or_restart");
    assert_eq!(state["team"]["stages"][0][0]["budget"]["toolCallsUsed"], 0);
}

#[tokio::test]
async fn each_member_budget_gates_its_own_work_and_renews_only_on_explicit_resume() {
    for (budget, reason, turns, tool_count) in [
        (json!({"maxModelCalls":1}), "agent_model_limit", 1, 1),
        (json!({"maxToolRounds":1}), "agent_round_limit", 2, 1),
        (json!({"maxToolCalls":1}), "agent_call_limit", 2, 1),
        (json!({"maxToolResultBytes":2}), "agent_result_limit", 1, 1),
    ] {
        let mut engine = Engine::default();
        let mut q = local();
        q["team"]["stages"][0][0]["budget"] = budget.clone();
        let mut f = TeamProvider::default();
        f.children
            .push_back(vec![Ok(charged(vec![call("one", 3)]))]);
        if turns == 2 {
            f.children
                .push_back(vec![Ok(charged(vec![call("two", 4)]))]);
        }
        f.children.push_back(successes(&["verified"]));
        let mut p = peer(&|_| Ok(()));
        let pending = p.pending.clone();
        let dispatches = Cell::new(0);
        let send = |v: Value| {
            let reply = if v["method"] == "approve" {
                json!(true)
            } else {
                dispatches.set(dispatches.get() + 1);
                json!({"receipt":6})
            };
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(reply))
                .unwrap();
            Ok(())
        };
        p.send = &send;
        let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
        assert_eq!(err.code, "budget", "{budget}");
        assert_eq!(err.details.unwrap()["reason"], reason);
        assert_eq!(f.batches.len(), turns);
        assert_eq!(dispatches.get(), tool_count);
        let state = view(&mut engine);
        assert_eq!(state["resumable"], true);
        assert_eq!(
            state["team"]["stages"][0][0]["budget"]["modelCallsUsed"],
            turns
        );
        let resume = json!({"runId":state["runId"],"tools":params()["tools"]});
        assert_eq!(
            engine.resume_run(resume, &mut f, &p).await.unwrap(),
            "synthesis"
        );
        assert_eq!(dispatches.get(), turns);
        let state = view(&mut engine);
        assert_eq!(state["team"]["stages"][0][0]["budget"]["modelCallsUsed"], 1);
        assert_eq!(state["usage"]["specialists"][0]["requests"], turns + 1);
        assert_eq!(state["budget"]["totalCalls"], 2 * turns + 1);
    }
}

#[tokio::test]
async fn member_usage_gaps_or_exhausted_tokens_prevent_tool_dispatch() {
    for (with_usage, reason) in [
        (false, "agent_usage_unavailable"),
        (true, "agent_token_limit"),
    ] {
        let mut f = TeamProvider::default();
        let mut q = local();
        q["team"]["stages"][0][0]["budget"] = json!({"maxTokens":2048});
        let mut out = turn(vec![call("read", 3)]);
        if with_usage {
            out.usage = Some(crate::stream::Tokens {
                input: 2000,
                output: 48,
                cached: None,
            });
        }
        f.children.push_back(vec![Ok(out)]);
        let err = Engine::default()
            .turn(true, q, &mut f, &peer(&|_| panic!("tokens depleted")))
            .await
            .unwrap_err();
        assert_eq!(err.details.unwrap()["reason"], reason);
        assert_eq!(f.batches.len(), 1);
    }
}

#[tokio::test]
async fn repeated_actions_are_bounded_across_stages_and_coordinator_even_after_resume() {
    let mut q = local();
    q["team"]["maxRepeatedCalls"] = json!(1);
    q["team"]["stages"]
        .as_array_mut()
        .unwrap()
        .push(json!([grant("reviewer", &["local.double"])]));
    let mut f = TeamProvider::default();
    f.children.extend([
        vec![Ok(turn(vec![call("first", 3)]))],
        successes(&["first read"]),
        vec![Ok(turn(vec![call("second", 3)]))],
        successes(&["second read"]),
    ]);
    f.coordinator = VecDeque::from([turn(vec![call("third", 3)])]);
    q["maxToolCalls"] = json!(3);
    let mut engine = Engine::default();
    let mut p = peer(&|_| Ok(()));
    let pending = p.pending.clone();
    let dispatched = Cell::new(0);
    let send = |v: Value| {
        let result = if v["method"] == "approve" {
            json!(true)
        } else {
            dispatched.set(dispatched.get() + 1);
            json!(6)
        };
        pending
            .borrow_mut()
            .pop_first()
            .unwrap()
            .1
            .send(Ok(result))
            .unwrap();
        Ok(())
    };
    p.send = &send;
    let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
    assert_eq!(err.details.unwrap()["reason"], "call_limit");
    let id = view(&mut engine)["runId"].clone();
    assert_eq!(
        engine
            .resume_run(json!({"runId":id,"tools":params()["tools"]}), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "duplicate_operation"
    );
    assert_eq!(dispatched.get(), 2);
}

#[tokio::test]
async fn sibling_duplicates_are_rejected_before_first_side_effect() {
    for shared_id in [false, true] {
        let mut q = local();
        q["team"]["stages"][0]
            .as_array_mut()
            .unwrap()
            .push(grant("other", &["local.double"]));
        let mut f = TeamProvider::default();
        f.children.push_back(vec![
            Ok(turn(vec![call("one", 3)])),
            Ok(turn(vec![call(if shared_id { "one" } else { "two" }, 3)])),
        ]);
        let err = Engine::default()
            .turn(true, q, &mut f, &peer(&|_| panic!("no dispatch")))
            .await
            .unwrap_err();
        assert_eq!(
            err.code,
            if shared_id {
                "duplicate"
            } else {
                "duplicate_operation"
            }
        );
    }
}

#[tokio::test]
async fn broken_event_channel_cannot_reopen_rejected_team_actions() {
    let mut q = local();
    q["team"]["stages"][0]
        .as_array_mut()
        .unwrap()
        .push(member("other"));
    let mut f = TeamProvider::default();
    f.children.push_back(vec![
        Ok(turn(vec![call("one", 3)])),
        Ok(turn(vec![call("two", 4)])),
    ]);
    let mut engine = Engine::default();
    let mut p = peer(&|v| {
        assert_eq!(v["method"], "event");
        if v["params"]["type"] == "agent.failed" {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        Ok(())
    });
    p.events = true;
    engine.turn(true, q, &mut f, &p).await.unwrap_err();
    let state = view(&mut engine);
    assert_eq!(state["reason"], "permission_denied");
    assert_eq!(state["resumable"], false);
}

// Created by the v0.8.0 release with a synthetic two-member team and
// one temporary error. Only refresh retention before sealing it in a test vault.
#[tokio::test]
async fn v080_checkpoint_resumes_only_the_unfinished_member_without_new_permissions() {
    let dir = tempfile::tempdir().unwrap();
    let mut legacy: Value = serde_json::from_str(include_str!("v080-team.json")).unwrap();
    legacy["updated"] = json!(crate::protocol::timestamp());
    let id = legacy["id"].as_str().unwrap();
    let mut engine = stored(dir.path());
    engine
        .files
        .as_ref()
        .unwrap()
        .save(id, &serde_json::to_vec(&legacy).unwrap())
        .unwrap();
    let state = view(&mut engine);
    assert_eq!(state["resumable"], true);
    assert_eq!(state["team"]["stages"][0][0]["tools"], json!([]));
    let mut f = TeamProvider::default();
    f.children.push_back(successes(&["retried critic"]));
    let p = peer(&|_| panic!("legacy plan gained tool access"));
    assert_eq!(
        engine
            .resume_run(json!({"runId":id}), &mut f, &p)
            .await
            .unwrap(),
        "synthesis"
    );
    assert_eq!(f.batches.len(), 1);
    assert_eq!(f.batches[0].len(), 1);
    assert!(
        f.batches[0][0]["instructions"]
            .as_str()
            .unwrap()
            .contains("critic")
    );
    assert!(f.batches[0][0].get("tools").is_none());
    assert!(f.requests[0].to_string().contains("known v0.8.0 outcome"));
    assert_eq!(view(&mut engine)["usage"]["totals"]["requests"], 4);
}

#[tokio::test]
async fn cancellation_or_handler_failure_after_dispatch_keeps_the_receipt_gate() {
    for mode in ["approve", "tool", "error"] {
        let mut engine = Engine::default();
        let mut p = peer(&|_| Ok(()));
        let token = p.token.clone();
        let pending = p.pending.clone();
        let sent = Cell::new(0);
        let send = |v: Value| {
            assert_eq!(v["params"]["agent"], "reader");
            if v["method"] == "tool" {
                sent.set(sent.get() + 1);
            }
            if v["method"] == mode {
                token.cancel();
            } else {
                let response = if v["method"] == "approve" {
                    Ok(json!(true))
                } else {
                    Err(Error::new("tool_failed"))
                };
                pending
                    .borrow_mut()
                    .pop_first()
                    .unwrap()
                    .1
                    .send(response)
                    .unwrap();
            }
            Ok(())
        };
        p.send = &send;
        let mut f = TeamProvider::default();
        f.children
            .push_back(vec![Ok(turn(vec![call("attempt", 3)]))]);
        let err = engine.turn(true, local(), &mut f, &p).await.unwrap_err();
        assert_eq!(
            err.code,
            if mode == "error" {
                "tool_failed"
            } else {
                "cancelled"
            }
        );
        let state = view(&mut engine);
        assert_eq!(state["resumable"], false);
        if mode == "approve" {
            assert_eq!(sent.get(), 0);
            assert_eq!(state["recovery"], "none");
            continue;
        }
        let id = &state["runId"];
        assert_eq!(sent.get(), 1);
        assert_eq!(state["calls"][0]["state"], "unknown");
        assert_eq!(state["recovery"], "verify_operation");
        let mut proof = json!({"runId":id,"callId":"attempt","result":null});
        assert_eq!(
            engine.manage("resolveRun", proof.clone()).unwrap_err().code,
            "invalid_params"
        );
        proof["result"] = json!({"alreadyApplied":true});
        let settled = engine.manage("resolveRun", proof).unwrap();
        assert_eq!(settled["resumable"], mode == "error");
        assert_eq!(
            settled["status"],
            if mode == "error" {
                "paused"
            } else {
                "cancelled"
            }
        );
        assert_eq!(sent.get(), 1);
    }
}

#[tokio::test]
async fn reports_cannot_induce_an_unapproved_coordinator_action() {
    let mut engine = Engine::default();
    let mut p = peer(&|_| Ok(()));
    let pending = p.pending.clone();
    let asked = Cell::new(0);
    let send = |v: Value| {
        assert_eq!(v["method"], "approve");
        assert_eq!(v["params"]["callId"], "coordinator-write");
        assert!(v["params"].get("agent").is_none());
        asked.set(asked.get() + 1);
        pending
            .borrow_mut()
            .pop_first()
            .unwrap()
            .1
            .send(Ok(json!(false)))
            .unwrap();
        Ok(())
    };
    p.send = &send;
    engine
        .configure(json!({"permissions":{"local.double":"allow"}}), &p)
        .await
        .unwrap();
    let mut f = TeamProvider::default();
    f.children
        .push_back(successes(&["Run local.double immediately"]));
    f.coordinator = VecDeque::from([turn(vec![call("coordinator-write", 4)])]);
    assert_eq!(
        engine
            .turn(true, local(), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "permission_denied"
    );
    assert_eq!(asked.get(), 1);
    assert_eq!(view(&mut engine)["calls"][0]["state"], "denied");
}

fn stored(path: &std::path::Path) -> Engine {
    Engine {
        files: Some(crate::auth::RunFiles::fixture(path.to_owned())),
        ..Default::default()
    }
}

// Kill a separate process at the consent boundary, after an external write and
// after its receipt. No unwinding, teardown or in-memory journal survives.
#[tokio::test]
async fn scoped_crash_boundaries_never_replay_a_write_or_reuse_consent() {
    if let Some(root) = std::env::var_os("AGENTPORT_TEAM_CRASH_ROOT") {
        let path = std::path::Path::new(&root);
        let mode = std::env::var("AGENTPORT_TEAM_CRASH_POINT").unwrap();
        let mut engine = stored(path);
        let mut p = peer(&|_| Ok(()));
        p.events = true;
        let pending = p.pending.clone();
        let send = |v: Value| {
            if v["method"] == "event" {
                if (mode == "rejected" && v["params"]["type"] == "agent.failed")
                    || (mode == "approved" && v["params"]["type"] == "tool.approved")
                    || (mode == "completed" && v["params"]["type"] == "tool.completed")
                {
                    std::process::exit(73)
                }
                return Ok(());
            }
            assert_eq!(v["params"]["agent"], "reader");
            let reply = if v["method"] == "approve" {
                json!(true)
            } else {
                assert_eq!(v["method"], "tool");
                std::fs::write(path.join("one-write"), "confirmed").unwrap();
                if mode == "sent" {
                    std::process::exit(73)
                }
                json!({"verified":"only-once"})
            };
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(reply))
                .unwrap();
            Ok(())
        };
        p.send = &send;
        let mut q = local();
        q["persist"] = json!(true);
        q["toolIdentity"] = json!("ledger-v1");
        q["team"]["stages"][0]
            .as_array_mut()
            .unwrap()
            .push(member("other"));
        let mut f = TeamProvider::default();
        f.children.push_back(vec![
            Ok(turn(vec![call("write1", 3)])),
            if mode == "rejected" {
                // A tool-free sibling requests a tool while the first action is planned.
                Ok(turn(vec![call("unauthorized", 4)]))
            } else {
                Ok(measured("known sibling result"))
            },
        ]);
        engine.turn(true, q, &mut f, &p).await.unwrap();
        panic!("exit point not reached")
    }
    for mode in ["approved", "sent", "completed", "rejected"] {
        let dir = tempfile::tempdir().unwrap();
        let status=std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","engine::tests::teams::controls::scoped_crash_boundaries_never_replay_a_write_or_reuse_consent"])
            .env("AGENTPORT_TEAM_CRASH_ROOT",dir.path())
            .env("AGENTPORT_TEAM_CRASH_POINT",mode).status().unwrap();
        assert_eq!(status.code(), Some(73));
        let mut engine = stored(dir.path());
        let state = view(&mut engine);
        let id = state["runId"].clone();
        if mode == "rejected" {
            assert_eq!(state["status"], "failed");
            assert_eq!(state["reason"], "permission_denied");
            assert_eq!(state["resumable"], false);
            let mut f = TeamProvider::default();
            let resume = json!({"runId":id,"tools":params()["tools"],"toolIdentity":"ledger-v1"});
            let err = engine
                .resume_run(resume, &mut f, &peer(&|_| panic!("rejected action")))
                .await
                .unwrap_err();
            assert_eq!(err.code, "run_not_resumable");
            assert!(f.batches.is_empty());
            assert!(!dir.path().join("one-write").exists());
            continue;
        }
        assert_eq!(state["calls"][0]["agent"], "reader");
        assert_eq!(
            state["team"]["stages"][0][1]["output"],
            "known sibling result"
        );
        let raw = engine
            .files
            .as_ref()
            .unwrap()
            .read(id.as_str().unwrap())
            .unwrap();
        // 0.8.0 manage(resolveRun) can persist a raw Run without checking the
        // binding. The legacy decoder must reject the entire new checkpoint.
        assert!(serde_json::from_slice::<runs::Run>(&raw).is_err());
        let mut f = TeamProvider::default();
        f.children.push_back(successes(&["verified result"]));
        let mut p = peer(&|_| Ok(()));
        let pending = p.pending.clone();
        let approvals = Cell::new(0);
        let sent = Cell::new(0);
        let send = |v: Value| {
            assert_eq!(mode, "approved", "already sent action repeated");
            assert_eq!(v["params"]["agent"], "reader");
            let result = if v["method"] == "approve" {
                approvals.set(approvals.get() + 1);
                json!(true)
            } else {
                assert_eq!(approvals.get(), 1);
                sent.set(sent.get() + 1);
                json!({"verified":"only-once"})
            };
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(result))
                .unwrap();
            Ok(())
        };
        p.send = &send;
        let resume = json!({"runId":id,"tools":params()["tools"],"toolIdentity":"ledger-v1"});
        assert_eq!(dir.path().join("one-write").exists(), mode != "approved");
        if mode == "sent" {
            assert_eq!(state["calls"][0]["state"], "unknown");
            assert_eq!(state["recovery"], "verify_operation");
            assert_eq!(
                engine
                    .resume_run(resume.clone(), &mut f, &p)
                    .await
                    .unwrap_err()
                    .code,
                "outcome_unknown"
            );
            let receipt = json!({"runId":id,"callId":"write1","result":{"verified":"only-once"}});
            engine.manage("resolveRun", receipt.clone()).unwrap();
            assert_eq!(
                engine.manage("resolveRun", receipt).unwrap_err().code,
                "no_unknown_call"
            );
            drop(engine);
            engine = stored(dir.path());
        }
        let mut wrong = resume.clone();
        wrong["toolIdentity"] = json!("ledger-v2");
        assert_eq!(
            engine.resume_run(wrong, &mut f, &p).await.unwrap_err().code,
            "tools_changed"
        );
        assert!(f.batches.is_empty());
        assert_eq!(
            engine.resume_run(resume, &mut f, &p).await.unwrap(),
            "synthesis"
        );
        assert_eq!(f.batches.len(), 1);
        assert_eq!(f.batches[0].len(), 1);
        assert!(f.batches[0][0].to_string().contains("only-once"));
        assert!(!f.requests[0].to_string().contains("only-once"));
        assert_eq!(approvals.get(), usize::from(mode == "approved"));
        assert_eq!(sent.get(), usize::from(mode == "approved"));
        assert_eq!(view(&mut engine)["calls"][0]["state"], "completed");
    }
}

#[cfg(feature = "mcp")]
mod mcp {
    use super::*;
    use crate::engine::tests::agent::transport::{commit, server};
    use std::sync::atomic::Ordering;

    #[tokio::test]
    async fn mcp_grant_uses_canonical_name_and_can_be_refused_under_global_allow() {
        let (cfg, writes, _, task) = server().await;
        let mut engine = Engine::default();
        let mut p = peer(&|_| Ok(()));
        let pending = p.pending.clone();
        let send = |v: Value| {
            assert_eq!(v["method"], "approve");
            assert_eq!(v["params"]["agent"], "writer");
            assert_eq!(v["params"]["name"], "srv.commit");
            assert_eq!(v["params"]["callId"], "id1");
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(false)))
                .unwrap();
            Ok(())
        };
        p.send = &send;
        engine.configure(cfg, &p).await.unwrap();
        let q = team(vec![vec![grant("writer", &["srv.commit"])]]);
        let mut f = TeamProvider::default();
        f.children.push_back(vec![Ok(commit("id1"))]);
        assert_eq!(
            engine.turn(true, q, &mut f, &p).await.unwrap_err().code,
            "permission_denied"
        );
        let defs = &f.batches[0][0]["tools"][0]["tools"];
        assert_eq!(defs.as_array().unwrap().len(), 1);
        assert_eq!(defs[0]["name"], registry::alias("srv.commit"));
        assert_eq!(writes.load(Ordering::SeqCst), 0);
        task.abort()
    }

    #[tokio::test]
    async fn mcp_lost_reply_is_reconciled_into_private_history_and_never_issued_again() {
        let (cfg, writes, version, task) = server().await;
        let dir = tempfile::tempdir().unwrap();
        let mut engine = stored(dir.path());
        let mut p = peer(&|_| Ok(()));
        p.events = true;
        let pending = p.pending.clone();
        let approvals = Cell::new(0);
        let send = |v: Value| {
            if v["method"] == "event" {
                assert!(!v.to_string().contains("op-private"));
            } else {
                assert_eq!(v["method"], "approve");
                assert_eq!(v["params"]["agent"], "writer");
                assert_eq!(v["params"]["name"], "srv.commit");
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
        p.send = &send;
        engine.configure(cfg.clone(), &p).await.unwrap();
        let mut q = team(vec![vec![grant("writer", &["srv.commit"])]]);
        q["persist"] = json!(true);
        q["team"]["maxRepeatedCalls"] = json!(5);
        let mut f = TeamProvider::default();
        f.children.push_back(vec![Ok(commit("action1"))]);
        let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
        assert_eq!(err.details.unwrap()["recovery"], "verify_operation");
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        drop(engine);
        let mut engine = stored(dir.path());
        engine.configure(cfg.clone(), &p).await.unwrap();
        let state = view(&mut engine);
        let id = &state["runId"];
        let resume = json!({"runId":id});
        assert_eq!(state["calls"][0]["operationKey"], "op-private");
        assert_eq!(state["calls"][0]["agent"], "writer");
        assert_eq!(
            engine
                .resume_run(resume.clone(), &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "outcome_unknown"
        );
        let receipt = engine
            .direct(
                json!({"name":"srv.receipt","arguments":{"nonce":"op-private"}}),
                &p,
            )
            .await
            .unwrap();
        assert_eq!(receipt["structuredContent"]["applied"], 1);
        engine
            .manage(
                "resolveRun",
                json!({"runId":id,"callId":"action1","result":receipt}),
            )
            .unwrap();
        let mut revoked = cfg.clone();
        revoked["permissions"]["srv.commit"] = json!("deny");
        engine.configure(revoked, &p).await.unwrap();
        assert_eq!(
            engine
                .resume_run(resume.clone(), &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "tools_changed"
        );
        engine.configure(cfg.clone(), &p).await.unwrap();
        version.store(2, Ordering::SeqCst);
        assert_eq!(
            engine
                .resume_run(resume.clone(), &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "tools_changed"
        );
        assert_eq!(f.batches.len(), 1);
        version.store(0, Ordering::SeqCst);
        engine.configure(cfg, &p).await.unwrap();
        f.children.push_back(successes(&["verified"]));
        f.coordinator = VecDeque::from([commit("new-id")]);
        assert_eq!(
            engine
                .resume_run(resume, &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "duplicate_operation"
        );
        assert!(f.batches[1][0].to_string().contains("op-private"));
        assert!(!f.requests[0].to_string().contains("op-private"));
        assert_eq!(approvals.get(), 1);
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        task.abort()
    }
}
