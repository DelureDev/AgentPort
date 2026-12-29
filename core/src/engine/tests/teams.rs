use super::*;

mod controls;

struct TeamProvider {
    cancel_on_delegate: bool,
    catalog: Value,
    requests: Vec<Value>,
    batches: Vec<Vec<Value>>,
    children: VecDeque<Vec<Result<Output>>>,
    coordinator: VecDeque<Output>,
}
impl Default for TeamProvider {
    fn default() -> Self {
        Self {
            cancel_on_delegate: false,
            catalog: json!([
                {"slug":"fixture","reasoningEfforts":["low","high","max","ultra"]},
                {"slug":"worker","reasoningEfforts":["low","high"],"contextWindowTokens":100000}
            ]),
            requests: vec![],
            batches: vec![],
            children: VecDeque::new(),
            coordinator: VecDeque::from([measured("synthesis")]),
        }
    }
}
impl Provider for TeamProvider {
    async fn catalog(&mut self, _: &Peer<'_>, _: Instant) -> Result<Value> {
        Ok(self.catalog.clone())
    }
    async fn respond(&mut self, body: Value, _: &Peer<'_>, _: Instant) -> Result<Output> {
        self.requests.push(body);
        self.coordinator.pop_front().ok_or(Error::new("temporary"))
    }
    async fn delegate(
        &mut self,
        bodies: Vec<Value>,
        peer: &Peer<'_>,
        _: Instant,
    ) -> Result<Vec<Result<Output>>> {
        self.batches.push(bodies);
        if self.cancel_on_delegate {
            peer.token.cancel();
        }
        self.children.pop_front().ok_or(Error::new("temporary"))
    }
}
fn measured(text: &str) -> Output {
    let mut out = reply(text);
    out.usage = Some(crate::stream::Tokens {
        input: 40,
        output: 12,
        cached: Some(8),
    });
    out
}
fn member(name: &str) -> Value {
    json!({"name":name,"instructions":format!("private instructions for {name}")})
}
fn team(stages: Vec<Vec<Value>>) -> Value {
    json!({"model":"fixture","text":"original task marker","team":{"stages":stages}})
}
fn pair() -> Value {
    team(vec![vec![member("analyst"), member("critic")]])
}
fn successes(texts: &[&str]) -> Vec<Result<Output>> {
    texts.iter().map(|text| Ok(measured(text))).collect()
}
fn view(engine: &mut Engine) -> Value {
    let list = engine.manage("listRuns", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    engine
        .manage("getRun", json!({"runId":list[0]["runId"]}))
        .unwrap()
}

#[tokio::test]
async fn ordered_stages_batch_siblings_and_isolate_inputs_before_synthesis() {
    let mut f = TeamProvider::default();
    f.children.extend([
        successes(&["analyst private result", "critic private result"]),
        successes(&["reviewer private result"]),
    ]);
    let mut q = team(vec![
        vec![member("analyst"), member("critic")],
        vec![member("reviewer")],
    ]);
    q["instructions"] = json!("coordinator secret policy");
    q["tools"] = params()["tools"].clone();
    let p = peer(&|v| {
        assert_ne!(v["method"], "tool");
        Ok(())
    });
    let result = Engine::default()
        .turn_with_memory(
            true,
            q,
            &mut f,
            &p,
            Some("coordinator selected notes".into()),
        )
        .await
        .unwrap();
    assert_eq!(result, "synthesis");
    assert_eq!(
        f.batches.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![2, 1]
    );
    assert_eq!(f.requests.len(), 1);
    for (stage, batch) in f.batches.iter().enumerate() {
        for body in batch {
            let text = body.to_string();
            assert_eq!(body["input"][0]["content"], "original task marker");
            assert_eq!(body["store"], false);
            assert!(body.get("tools").is_none());
            assert!(body.get("team").is_none());
            assert!(!text.contains("coordinator secret policy"));
            assert!(!text.contains("coordinator selected notes"));
            assert!(!text.contains("reviewer private result"));
            for previous in ["analyst private result", "critic private result"] {
                assert_eq!(text.contains(previous), stage == 1);
            }
        }
    }
    let synthesis = f.requests[0].to_string();
    for output in [
        "analyst private result",
        "critic private result",
        "reviewer private result",
    ] {
        assert!(synthesis.contains(output));
    }
    assert!(synthesis.contains("coordinator selected notes"));
    assert!(f.requests[0].get("tools").is_some());
}

#[tokio::test]
async fn mixed_models_efforts_results_usage_and_private_events_are_inspectable() {
    let mut f = TeamProvider::default();
    f.children
        .push_back(successes(&["unstreamed alpha", "unstreamed beta"]));
    let mut q = pair();
    q["team"]["stages"][0][0]["model"] = json!("worker");
    q["team"]["stages"][0][0]["reasoningEffort"] = json!("low");
    q["reasoningEffort"] = json!("high");
    let events = RefCell::new(Vec::new());
    let send = |v: Value| {
        assert_ne!(v["method"], "tool");
        assert!(!v.to_string().contains("unstreamed"));
        events.borrow_mut().push(v);
        Ok(())
    };
    let mut p = peer(&send);
    p.events = true;
    let mut engine = Engine::default();
    assert_eq!(engine.turn(true, q, &mut f, &p).await.unwrap(), "synthesis");
    assert_eq!(f.batches[0][0]["model"], "worker");
    assert_eq!(f.batches[0][0]["reasoning"]["effort"], "low");
    assert_eq!(f.batches[0][1]["model"], "fixture");
    assert!(f.batches[0][1].get("reasoning").is_none());
    assert_eq!(f.requests[0]["reasoning"]["effort"], "high");
    let saved = view(&mut engine);
    for (i, (name, model, output)) in [
        ("analyst", "worker", "unstreamed alpha"),
        ("critic", "fixture", "unstreamed beta"),
    ]
    .iter()
    .enumerate()
    {
        let entry = &saved["team"]["stages"][0][i];
        assert_eq!(entry["name"], *name);
        assert_eq!(entry["model"], *model);
        assert_eq!(entry["stage"], 1);
        assert_eq!(entry["state"], "completed");
        assert_eq!(entry["output"], *output);
        let usage = &saved["usage"]["specialists"][i];
        assert_eq!(usage["name"], *name);
        assert_eq!(usage["model"], *model);
        assert_eq!(usage["stage"], 1);
        assert_eq!(usage["totalTokens"], 52);
        assert!(usage["callId"].as_str().is_some_and(|s| !s.is_empty()));
        for kind in ["agent.started", "agent.completed"] {
            let records = events.borrow();
            let matches: Vec<_> = records
                .iter()
                .filter(|v| v["params"]["type"] == kind && v["params"]["name"] == *name)
                .collect();
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0]["params"]["stage"], 1);
            assert_eq!(matches[0]["params"]["model"], *model);
            assert_eq!(matches[0]["params"]["callId"], usage["callId"]);
            if i == 0 {
                assert_eq!(matches[0]["params"]["reasoningEffort"], "low");
            }
        }
    }
    let usage = engine.get_usage(json!({})).unwrap();
    assert_eq!(usage["totals"]["requests"], 3);
    assert_eq!(usage["totals"]["totalTokens"], 156);
    assert_eq!(usage["coordinator"]["requests"], 1);
    let models = usage["byModel"].as_array().unwrap();
    assert_eq!(
        models.iter().find(|m| m["model"] == "worker").unwrap()["totalTokens"],
        52
    );
    assert_eq!(
        models.iter().find(|m| m["model"] == "fixture").unwrap()["totalTokens"],
        104
    );
}

#[tokio::test]
async fn later_stage_model_and_effort_are_preflighted_before_any_generation() {
    for (field, value, code) in [
        ("model", "missing", "model_unavailable"),
        ("reasoningEffort", "max", "unsupported_reasoning_effort"),
    ] {
        let mut f = TeamProvider::default();
        let mut late = member("later");
        late["model"] = json!("worker");
        late[field] = json!(value);
        let q = team(vec![vec![member("first")], vec![late]]);
        let err = Engine::default()
            .turn(true, q, &mut f, &peer(&|_| Ok(())))
            .await
            .unwrap_err();
        assert_eq!(err.code, code);
        assert!(f.batches.is_empty() && f.requests.is_empty());
    }
}

#[tokio::test]
async fn malformed_team_shapes_and_member_boundaries_never_generate() {
    let mut invalid = vec![
        json!(null),
        json!([]),
        json!({}),
        json!({"stages":[]}),
        json!({"stages":[[]]}),
        json!({"stages":[[member("a"),member("b"),member("c")]]}),
        json!({"stages":[[member("same")],[member("same")]]}),
        json!({"stages":[member("flat")]}),
        json!({"stages":[[member("a")]],"other":true}),
    ];
    for name in ["", "1starts", "bad name", "é", "a.b", &"a".repeat(65)] {
        invalid.push(json!({"stages":[[member(name)]]}));
    }
    for (field, value) in [
        ("instructions", json!(" \n\t")),
        ("instructions", json!("é".repeat(16001))),
        ("instructions", json!(null)),
        ("model", json!(" ")),
        ("model", json!("é".repeat(129))),
        ("model", json!(true)),
        ("extra", json!(1)),
        ("team", json!({"stages":[[member("nested")]]})),
    ] {
        let mut m = member("valid");
        m[field] = value;
        invalid.push(json!({"stages":[[m]]}));
    }
    invalid.push(
        json!({"stages":(0..9).map(|i| vec![member(&format!("agent{i}"))]).collect::<Vec<_>>()}),
    );
    for malformed in invalid {
        let mut f = TeamProvider::default();
        let mut q = pair();
        q["team"] = malformed.clone();
        let err = Engine::default()
            .turn(true, q, &mut f, &peer(&|_| Ok(())))
            .await
            .unwrap_err();
        assert_eq!(err.code, "invalid_params", "{malformed}");
        assert!(f.batches.is_empty() && f.requests.is_empty());
    }
}

#[tokio::test]
async fn case_sensitive_names_and_eight_stages_are_accepted() {
    let mut stages = vec![vec![member("Agent"), member("agent")]];
    stages.extend((1..8).map(|i| vec![member(&format!("a_{i}-x"))]));
    let mut f = TeamProvider::default();
    f.children.push_back(successes(&["upper", "lower"]));
    for _ in 1..8 {
        f.children.push_back(successes(&["next"]));
    }
    assert_eq!(
        Engine::default()
            .turn(true, team(stages), &mut f, &peer(&|_| Ok(())))
            .await
            .unwrap(),
        "synthesis"
    );
    assert_eq!(f.batches.len(), 8);
}

#[tokio::test]
async fn team_is_run_only_and_cannot_combine_with_ultra_or_nested_efforts() {
    let p = peer(&|_| Ok(()));
    let mut f = TeamProvider::default();
    assert_eq!(
        Engine::default()
            .turn(false, pair(), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "invalid_params"
    );
    let mut q = pair();
    q["reasoningEffort"] = json!("ultra");
    assert_eq!(
        Engine::default()
            .turn(true, q, &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "invalid_params"
    );
    for effort in ["ultra", "persistent", "auto"] {
        let mut q = pair();
        q["team"]["stages"][0][1]["reasoningEffort"] = json!(effort);
        assert_eq!(
            Engine::default()
                .turn(true, q, &mut f, &p)
                .await
                .unwrap_err()
                .code,
            "unsupported_reasoning_effort"
        );
    }
    assert!(f.batches.is_empty() && f.requests.is_empty());
}

#[tokio::test]
async fn child_tool_output_is_rejected_without_host_dispatch_or_synthesis() {
    let mut f = TeamProvider::default();
    f.children.push_back(vec![
        Ok(turn(vec![call("forbidden", 3)])),
        Ok(measured("safe sibling")),
    ]);
    let mut q = pair();
    q["tools"] = params()["tools"].clone();
    let p = peer(&|v| {
        assert_ne!(v["method"], "tool");
        Ok(())
    });
    assert!(Engine::default().turn(true, q, &mut f, &p).await.is_err());
    assert_eq!(f.batches.len(), 1);
    assert!(f.requests.is_empty());
}

#[tokio::test]
async fn pair_is_jointly_admitted_and_call_budget_resumes_without_tool_rounds() {
    let mut f = TeamProvider::default();
    f.children.push_back(successes(&["one", "two"]));
    let mut q = pair();
    q["maxToolCalls"] = json!(1);
    q["maxToolRounds"] = json!(1);
    let mut e = Engine::default();
    let p = peer(&|_| Ok(()));
    let err = e.turn(true, q, &mut f, &p).await.unwrap_err();
    let details = err.details.unwrap();
    assert_eq!(details["reason"], "call_limit");
    assert!(f.batches.is_empty() && f.requests.is_empty());
    assert_eq!(
        e.resume_run(
            json!({"runId":details["runId"],"maxToolCalls":2}),
            &mut f,
            &p
        )
        .await
        .unwrap(),
        "synthesis"
    );
    assert_eq!(f.batches.len(), 1);
    assert_eq!(f.batches[0].len(), 2);
}

#[tokio::test]
async fn token_budget_admits_whole_stage_before_any_child() {
    let mut q = pair();
    for i in 0..2 {
        q["team"]["stages"][0][i]["instructions"] = json!("x".repeat(600));
    }
    q["maxTokens"] = json!(400);
    let mut f = TeamProvider::default();
    let err = Engine::default()
        .turn(true, q, &mut f, &peer(&|_| Ok(())))
        .await
        .unwrap_err();
    assert_eq!(err.details.unwrap()["reason"], "token_limit");
    assert!(f.batches.is_empty() && f.requests.is_empty());
}

#[tokio::test]
async fn child_catalog_window_blocks_whole_stage_before_any_child() {
    let mut q = pair();
    q["team"]["stages"][0][1]["model"] = json!("worker");
    q["team"]["stages"][0][1]["instructions"] = json!("x".repeat(2000));
    let mut f = TeamProvider::default();
    f.catalog[1]["contextWindowTokens"] = json!(256);
    let err = Engine::default()
        .turn(true, q, &mut f, &peer(&|_| Ok(())))
        .await
        .unwrap_err();
    assert_eq!(err.details.unwrap()["reason"], "context_limit");
    assert!(f.batches.is_empty() && f.requests.is_empty());
}

#[tokio::test]
async fn explicit_resume_retries_only_missing_sibling_then_advances_stage() {
    let mut f = TeamProvider::default();
    f.children.extend([
        vec![
            Ok(measured("retained success")),
            Err(Error::new("temporary")),
        ],
        successes(&["retried success"]),
        successes(&["later success"]),
    ]);
    let q = team(vec![
        vec![member("analyst"), member("critic")],
        vec![member("reviewer")],
    ]);
    let mut engine = Engine::default();
    let p = peer(&|_| Ok(()));
    let err = engine.turn(true, q, &mut f, &p).await.unwrap_err();
    assert_eq!(err.code, "temporary");
    assert_eq!(f.batches.len(), 1);
    assert!(f.requests.is_empty());
    let saved = view(&mut engine);
    assert_eq!(saved["team"]["stages"][0][0]["output"], "retained success");
    let id = saved["runId"].clone();
    assert_eq!(
        engine
            .resume_run(json!({"runId":id,"team":pair()["team"]}), &mut f, &p)
            .await
            .unwrap_err()
            .code,
        "invalid_params"
    );
    assert_eq!(f.batches.len(), 1);
    assert_eq!(
        engine
            .resume_run(json!({"runId":id}), &mut f, &p)
            .await
            .unwrap(),
        "synthesis"
    );
    assert_eq!(
        f.batches.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![2, 1, 1]
    );
    assert!(
        f.batches[1][0]
            .to_string()
            .contains("private instructions for critic")
    );
    assert!(!f.batches[1][0].to_string().contains("retained success"));
    for text in ["retained success", "retried success"] {
        assert!(f.batches[2][0].to_string().contains(text));
    }
}

#[tokio::test]
async fn encrypted_restart_keeps_completed_sibling_and_requires_explicit_resume() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Engine {
        files: Some(crate::auth::RunFiles::fixture(dir.path().to_owned())),
        ..Default::default()
    };
    let mut f = TeamProvider::default();
    f.children.push_back(vec![
        Ok(measured("retained protected result")),
        Err(Error::new("temporary")),
    ]);
    let mut q = pair();
    q["persist"] = json!(true);
    let p = peer(&|_| Ok(()));
    let mut original = open();
    original.turn(true, q, &mut f, &p).await.unwrap_err();
    let saved = view(&mut original);
    let id = saved["runId"].clone();
    drop(original);
    let bytes = std::fs::read(dir.path().join(format!("{}.enc", id.as_str().unwrap()))).unwrap();
    let plaintext = String::from_utf8_lossy(&bytes);
    for private in [
        "retained protected result",
        "private instructions for analyst",
        "original task marker",
    ] {
        assert!(!plaintext.contains(private));
    }
    let mut reopened = open();
    assert_eq!(
        view(&mut reopened)["team"]["stages"][0][0]["output"],
        "retained protected result"
    );
    let mut next = TeamProvider::default();
    assert!(next.batches.is_empty() && next.requests.is_empty());
    next.children.push_back(successes(&["recovered sibling"]));
    assert_eq!(
        reopened
            .resume_run(json!({"runId":id}), &mut next, &p)
            .await
            .unwrap(),
        "synthesis"
    );
    assert_eq!(next.batches.len(), 1);
    assert_eq!(next.batches[0].len(), 1);
    assert!(
        next.batches[0][0]
            .to_string()
            .contains("private instructions for critic")
    );
    assert!(
        next.requests[0]
            .to_string()
            .contains("retained protected result")
    );
}

#[tokio::test]
async fn coordinator_can_use_one_host_tool_round_after_children_without_spending_another() {
    let mut f = TeamProvider::default();
    f.children
        .push_back(successes(&["advice one", "advice two"]));
    f.coordinator = VecDeque::from([
        turn(vec![call("coordinator-action", 3)]),
        measured("final six"),
    ]);
    let mut q = pair();
    q["tools"] = params()["tools"].clone();
    q["maxToolCalls"] = json!(3);
    q["maxToolRounds"] = json!(1);
    let mut p = peer(&|_| Ok(()));
    let pending = p.pending.clone();
    let dispatches = std::cell::Cell::new(0);
    let send = |v: Value| {
        if v["method"] == "tool" {
            dispatches.set(dispatches.get() + 1);
            assert_eq!(v["params"]["callId"], "coordinator-action");
            pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!(6)))
                .unwrap();
        }
        Ok(())
    };
    p.send = &send;
    assert_eq!(
        Engine::default().turn(true, q, &mut f, &p).await.unwrap(),
        "final six"
    );
    assert_eq!(dispatches.get(), 1);
    assert_eq!(f.requests.len(), 2);
    assert_eq!(f.batches.len(), 1);
    assert!(f.requests[1].to_string().contains("coordinator-action"));
}

#[tokio::test]
async fn team_cancellation_wins_over_concurrent_errors_and_preserves_known_work() {
    for results in [
        vec![Err(Error::new("limit")), Err(Error::new("cancelled"))],
        vec![Err(Error::new("cancelled")), Err(Error::new("limit"))],
        vec![Ok(measured("retained")), Err(Error::new("cancelled"))],
    ] {
        let retained = results[0].is_ok();
        let mut provider = TeamProvider {
            cancel_on_delegate: true,
            ..Default::default()
        };
        provider.children.push_back(results);
        let mut engine = Engine::default();
        let events = RefCell::new(Vec::new());
        let send = |v: Value| {
            events.borrow_mut().push(v["params"]["type"].clone());
            Ok(())
        };
        let mut p = peer(&send);
        p.events = true;
        let err = engine
            .turn(true, pair(), &mut provider, &p)
            .await
            .unwrap_err();
        assert_eq!(err.code, "cancelled");
        let saved = view(&mut engine);
        assert_eq!(saved["status"], "cancelled");
        assert_eq!(saved["resumable"], false);
        assert_eq!(events.borrow().last(), Some(&json!("run.cancelled")));
        assert!(provider.requests.is_empty());
        if retained {
            assert_eq!(saved["team"]["stages"][0][0]["output"], "retained");
            assert_eq!(saved["usage"]["totals"]["totalTokens"], 52);
        }
    }
}

#[tokio::test]
async fn stage_rechecks_pending_access_without_erasing_previous_progress() {
    let mut f = TeamProvider::default();
    let mut q = pair();
    q["team"]["stages"][0][1]["model"] = json!("worker");
    f.children
        .push_back(vec![Ok(measured("done")), Err(Error::new("temporary"))]);
    let p = peer(&|_| Ok(()));
    let mut e = Engine::default();
    e.turn(true, q, &mut f, &p).await.unwrap_err();
    let original = view(&mut e);
    let params = json!({"runId":original["runId"]});
    let worker = f.catalog.as_array_mut().unwrap().pop().unwrap();
    let err = e.resume_run(params.clone(), &mut f, &p).await.unwrap_err();
    assert_eq!(err.code, "model_unavailable");
    assert_eq!(view(&mut e), original);
    assert_eq!(f.batches.len(), 1);
    f.catalog.as_array_mut().unwrap().push(worker);
    f.children.push_back(successes(&["recovered"]));
    e.resume_run(params, &mut f, &p).await.unwrap();
    let report = e.get_usage(json!({})).unwrap();
    assert_eq!(report["totals"]["requests"], 4);
    assert_eq!(report["segment"]["requests"], 2);
    assert_eq!(report["byModel"][0]["requests"], 2);
    assert_eq!(report["byModel"][1]["requests"], 2);
}

#[tokio::test]
async fn teams_reject_supplied_results_null_options_and_credentials() {
    for (field, value, code) in [
        ("output", json!("unearned"), "invalid_params"),
        ("model", Value::Null, "invalid_params"),
        ("reasoningEffort", Value::Null, "invalid_params"),
        (
            "instructions",
            json!("access_token=synthetic"),
            "sensitive_input",
        ),
        ("tools", json!([]), "invalid_params"),
    ] {
        let mut provider = TeamProvider::default();
        let mut q = pair();
        q["team"]["stages"][0][1][field] = value;
        assert_eq!(
            Engine::default()
                .turn(true, q, &mut provider, &peer(&|_| Ok(())))
                .await
                .unwrap_err()
                .code,
            code
        );
        assert!(provider.batches.is_empty() && provider.requests.is_empty());
    }
}
