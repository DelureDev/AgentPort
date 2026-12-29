use super::*;
use std::cell::Cell;
use std::path::Path;
fn disk(root: &Path) -> Engine {
    Engine {
        files: Some(crate::auth::RunFiles::fixture(root.to_owned())),
        ..Default::default()
    }
}
fn resume_params(id: &Value) -> Value {
    json!({"runId":id,"tools":params()["tools"]})
}
fn scripted(out: Vec<Output>) -> Fixture {
    Fixture {
        out: out.into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn validation_and_safe_defaults() {
    let mut f = Fixture::default();
    let client = peer(&|_| panic!("premature callback"));
    for (field, cap) in [
        ("maxToolRounds", 512),
        ("maxToolCalls", 512),
        ("maxContextBytes", LIMIT),
        ("maxToolResultBytes", 1048576),
        ("timeoutMs", 86400000),
        ("modelTimeoutMs", 86400000),
    ] {
        for value in [json!(-1), json!(0), json!(cap + 1), json!(true), json!(1.5)] {
            let p = json!({"text":"test",field:value});
            assert_eq!(
                Engine::default()
                    .turn(true, p, &mut f, &client)
                    .await
                    .unwrap_err()
                    .code,
                "invalid_params"
            );
        }
        if !matches!(field, "timeoutMs" | "modelTimeoutMs") {
            assert_eq!(
                Engine::default()
                    .turn(false, json!({"text":"test",field:1}), &mut f, &client)
                    .await
                    .unwrap_err()
                    .code,
                "invalid_params"
            )
        }
    }
    assert_eq!(
        Engine::default()
            .turn(true, json!({"text":"test","persist":true}), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "run_storage_unavailable"
    );
    assert!(f.sent.is_empty());
}

#[tokio::test]
async fn budgets_keep_the_validated_batch_and_renew_only_on_explicit_resume() {
    for reason in ["round_limit", "call_limit", "context_limit", "result_limit"] {
        let mut engine = Engine::default();
        let mut client = peer(&|_| Ok(()));
        let pending = client.pending.clone();
        let invoked = RefCell::new(Vec::new());
        let send = |v: Value| {
            if v["method"] == "tool" {
                invoked.borrow_mut().push(v["params"]["callId"].clone());
                pending
                    .borrow_mut()
                    .remove(v["id"].as_str().unwrap())
                    .unwrap()
                    .send(Ok(json!({"ok":true})))
                    .unwrap();
            }
            Ok(())
        };
        client.send = &send;
        let mut f = scripted(vec![
            turn(vec![call("one", 1)]),
            turn(vec![call("two", 2)]),
            reply("answer"),
        ]);
        let mut p = params();
        match reason {
            "round_limit" => p["maxToolRounds"] = json!(1),
            "call_limit" => {
                p["maxToolCalls"] = json!(1);
                f = scripted(vec![
                    turn(vec![call("one", 1), call("two", 2)]),
                    reply("answer"),
                ]);
            }
            "context_limit" => p["maxContextBytes"] = json!(4),
            _ => p["maxToolResultBytes"] = json!(3),
        }
        let err = engine.turn(true, p, &mut f, &client).await.unwrap_err();
        let data = &err.frame(json!(1))["error"]["data"];
        assert_eq!(data["code"], "budget");
        assert_eq!(data["reason"], reason);
        assert_eq!(data["resumable"], true);
        assert_eq!(
            invoked.borrow().len(),
            usize::from(matches!(reason, "round_limit" | "result_limit"))
        );
        let mut resume = resume_params(&data["runId"]);
        resume["maxToolCalls"] = json!(16);
        resume["maxToolRounds"] = json!(3);
        resume["maxContextBytes"] = json!(LIMIT);
        resume["maxToolResultBytes"] = json!(1024);
        assert_eq!(
            engine
                .resume_run(resume.clone(), &mut f, &client)
                .await
                .unwrap(),
            "answer"
        );
        assert_eq!(*invoked.borrow(), vec![json!("one"), json!("two")]);
        assert_eq!(
            engine
                .resume_run(resume, &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "run_not_resumable"
        );
    }
}
#[tokio::test]
async fn live_parallel_replies_are_correlated_compacted_and_private() {
    let mut engine = Engine::default();
    let mut client = peer(&|_| Ok(()));
    client.events = true;
    let pending = client.pending.clone();
    let events = RefCell::new(Vec::new());
    let first = RefCell::new(None);
    let send = |v: Value| {
        match v["method"].as_str().unwrap() {
            "event" => events.borrow_mut().push(v["params"].clone()),
            "approve" => pending
                .borrow_mut()
                .remove(v["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!(true)))
                .unwrap(),
            "tool" => {
                if first.borrow().is_none() {
                    *first.borrow_mut() = Some(v["id"].clone())
                } else {
                    let ids = [v["id"].clone(), first.borrow_mut().take().unwrap()];
                    assert_eq!(pending.borrow().len(), 2);
                    for id in ids {
                        pending
                            .borrow_mut()
                            .remove(id.as_str().unwrap())
                            .unwrap()
                            .send(Ok(json!({"private":"receipt".repeat(90)})))
                            .unwrap()
                    }
                }
            }
            "text" => assert_eq!(v["params"]["delta"], "done"),
            _ => panic!(),
        }
        Ok(())
    };
    client.send = &send;
    engine
        .configure(
            json!({"parallelTools":["local.double"],"permissions":{"local.double":"ask"}}),
            &client,
        )
        .await
        .unwrap();
    let mut f = scripted(vec![
        turn(vec![
            json!({"type":"reasoning","encrypted_content":"hidden"}),
            call("a", 379512),
            call("b", 19),
        ]),
        reply("done"),
    ]);
    let mut p = params();
    p["compact"] = json!(true);
    p["maxToolResultBytes"] = json!(800);
    assert_eq!(engine.turn(true, p, &mut f, &client).await.unwrap(), "done");
    let e = events.borrow();
    let types: Vec<_> = e.iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert_eq!(
        types,
        [
            "run.started",
            "round.started",
            "model.started",
            "tool.requested",
            "tool.requested",
            "tool.approval_required",
            "tool.approved",
            "tool.approval_required",
            "tool.approved",
            "tool.started",
            "tool.started",
            "tool.completed",
            "tool.completed",
            "round.completed",
            "round.started",
            "model.started",
            "model.text_delta",
            "round.completed",
            "run.completed"
        ]
    );
    for (i, event) in e.iter().enumerate() {
        assert_eq!(event["seq"], i + 1);
        assert_eq!(event["requestId"], 7);
        assert_eq!(event["runId"], e[0]["runId"]);
        let text = event.to_string();
        for secret in ["receipt", "hidden", "arguments", "private"] {
            assert!(!text.contains(secret))
        }
    }
    assert_eq!(e[9]["callId"], "a");
    assert_eq!(e[10]["callId"], "b");
    assert_ne!(e[11]["callId"], e[12]["callId"]);
    let input = &f.sent[1]["input"];
    assert_eq!(input[1]["encrypted_content"], "hidden");
    assert_eq!(
        input[5]["output"],
        json!({"sameResultAsCallId":input[4]["call_id"]}).to_string()
    );
    assert_eq!(e[18]["budget"]["callsRemaining"], 14);
}

#[tokio::test]
async fn pause_after_approval_requires_fresh_consent_and_identical_registration() {
    let mut engine = Engine::default();
    let mut client = peer(&|_| Ok(()));
    client.events = true;
    let pending = client.pending.clone();
    let approvals = Cell::new(0);
    let calls = Cell::new(0);
    let send = |v: Value| {
        if v["method"] == "approve" {
            approvals.set(approvals.get() + 1);
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(true)))
                .unwrap()
        }
        if v["method"] == "tool" {
            calls.set(calls.get() + 1);
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(6)))
                .unwrap()
        }
        Ok(())
    };
    client.send = &send;
    let ask = json!({"permissions":{"local.double":"ask"}});
    engine.configure(ask.clone(), &client).await.unwrap();
    let mut f = scripted(vec![turn(vec![call("one", 3)]), reply("done")]);
    // Yield at approval to let an independent UI task submit pause.
    let pending = client.pending.clone();
    let approve_later = |v: Value| {
        if v["method"] == "approve" {
            approvals.set(approvals.get() + 1);
            return Ok(());
        }
        send(v)
    };
    client.send = &approve_later;
    let pause = async {
        loop {
            if approvals.get() == 1 {
                let id = client.progress.borrow().view["runId"].clone();
                assert!(
                    client
                        .control(&json!({"method":"cancelRun","params":{"runId":"other"}}))
                        .is_err()
                );
                assert_eq!(
                    client
                        .control(&json!({"method":"getRun","params":{"runId":id}}))
                        .unwrap()["calls"][0]["state"],
                    "awaiting_approval"
                );
                assert_eq!(
                    client
                        .control(&json!({"method":"pauseRun","params":{"runId":id}}))
                        .unwrap()["status"],
                    "pausing"
                );
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    let (result, _) = tokio::join!(engine.turn(true, params(), &mut f, &client), async {
        pause.await;
        pending
            .borrow_mut()
            .pop_first()
            .unwrap()
            .1
            .send(Ok(json!(true)))
            .unwrap()
    });
    let err = result.unwrap_err();
    assert_eq!(err.code, "paused");
    assert_eq!(calls.get(), 0);
    let id = err.details.unwrap()["runId"].clone();
    client.progress.replace(Default::default());
    client.send = &send;
    let p = resume_params(&id);
    engine
        .configure(json!({"permissions":{"local.double":"deny"}}), &client)
        .await
        .unwrap();
    assert_eq!(
        engine
            .resume_run(p.clone(), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "tools_changed"
    );
    engine.configure(ask, &client).await.unwrap();
    let mut wrong = p.clone();
    wrong["tools"][0]["parameters"]["properties"]["x"]["minimum"] = json!(2);
    assert_eq!(
        engine
            .resume_run(wrong, &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "tools_changed"
    );
    assert_eq!(approvals.get(), 1);
    assert_eq!(calls.get(), 0);
    assert_eq!(engine.resume_run(p, &mut f, &client).await.unwrap(), "done");
    assert_eq!(approvals.get(), 2);
    assert_eq!(calls.get(), 1);
    engine.bind_owner(Some("different-subject".into()));
    assert_eq!(
        engine
            .manage("getRun", json!({"runId":id}))
            .unwrap_err()
            .code,
        "run_not_found"
    );
}

#[tokio::test]
async fn crash_and_restart() {
    // Process exit without Drop at realistic I/O boundaries. The parent has
    // neither the provider transcript nor the first process's in-memory state.
    if let Some(root) = std::env::var_os("AGENTPORT_TEST_CRASH_ROOT") {
        let path = Path::new(&root);
        let mode = std::env::var("AGENTPORT_TEST_CRASH_POINT").unwrap();
        let mut engine = disk(path);
        let mut client = peer(&|_| Ok(()));
        client.events = true;
        let pending = client.pending.clone();
        let send = |v: Value| {
            if v["method"] == "tool" {
                assert_eq!(v["params"]["callId"], "a");
                std::fs::write(path.join("one-write"), "committed").unwrap();
                if mode == "sent" {
                    std::process::exit(73)
                }
                let result = if mode == "failed" {
                    Err(Error::new("tool_failed"))
                } else {
                    Ok(json!({"receipt":"verified-first"}))
                };
                pending
                    .borrow_mut()
                    .pop_first()
                    .unwrap()
                    .1
                    .send(result)
                    .unwrap()
            }
            if v["method"] == "event"
                && matches!(
                    v["params"]["type"].as_str(),
                    Some("tool.completed" | "tool.failed")
                )
            {
                std::process::exit(73)
            }
            Ok(())
        };
        client.send = &send;
        let mut f = scripted(vec![turn(vec![call("a", 3), call("b", 4)])]);
        let mut p = params();
        p["persist"] = json!(true);
        p["toolIdentity"] = json!("fixture-v1");
        p["instructions"] = json!("private instructions");
        engine.turn(true, p, &mut f, &client).await.unwrap();
        panic!("exit point not reached")
    }
    for mode in ["sent", "completed", "failed"] {
        let dir = tempfile::tempdir().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "engine::tests::agent::crash_and_restart"])
            .env("AGENTPORT_TEST_CRASH_ROOT", dir.path())
            .env("AGENTPORT_TEST_CRASH_POINT", mode)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(73));
        let mut engine = disk(dir.path());
        let list = engine.manage("listRuns", json!({})).unwrap();
        let id = &list[0]["runId"];
        let key = json!({"runId":id});
        let path = dir.path().join(format!("{}.enc", id.as_str().unwrap()));
        let bytes = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("private instructions"));
        let mut p = resume_params(id);
        p["toolIdentity"] = json!("fixture-v1");
        let mut f = scripted(vec![reply("ok")]);
        let mut client = peer(&|_| Ok(()));
        let pending = client.pending.clone();
        let send = |v: Value| {
            if v["method"] == "tool" {
                assert_eq!(v["params"]["callId"], "b", "first action replayed");
                pending
                    .borrow_mut()
                    .pop_first()
                    .unwrap()
                    .1
                    .send(Ok(json!(8)))
                    .unwrap()
            }
            Ok(())
        };
        client.send = &send;
        let state = engine.manage("getRun", key.clone()).unwrap();
        assert_eq!(state["calls"][1]["state"], "planned");
        if mode == "failed" {
            assert_eq!(state["status"], "failed");
            assert_eq!(
                engine
                    .resume_run(p, &mut f, &client)
                    .await
                    .unwrap_err()
                    .code,
                "run_not_resumable"
            );
            assert!(f.sent.is_empty());
            continue;
        }
        if mode == "sent" {
            assert_eq!(state["calls"][0]["state"], "unknown");
            assert_eq!(
                engine
                    .resume_run(p.clone(), &mut f, &client)
                    .await
                    .unwrap_err()
                    .code,
                "outcome_unknown"
            );
            assert!(f.sent.is_empty());
            let receipt = json!({"runId":id,"callId":"a","result":{"receipt":"verified-first"}});
            engine.manage("resolveRun", receipt.clone()).unwrap();
            assert!(engine.manage("resolveRun", receipt).is_err());
        }
        let mut wrong = p.clone();
        wrong["toolIdentity"] = json!("fixture-v2");
        assert_eq!(
            engine
                .resume_run(wrong, &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "tools_changed"
        );
        assert_eq!(engine.resume_run(p, &mut f, &client).await.unwrap(), "ok");
        assert_eq!(f.sent[0]["instructions"], "private instructions");
        assert_eq!(f.sent[0].to_string().matches("verified-first").count(), 1);
        assert!(dir.path().join("one-write").exists());
        assert_eq!(
            engine.manage("getRun", key.clone()).unwrap()["answer"],
            "ok"
        );
        let mut tampered = std::fs::read(&path).unwrap();
        tampered[15] ^= 1;
        std::fs::write(&path, &tampered).unwrap();
        assert_eq!(
            engine.manage("getRun", key.clone()).unwrap_err().code,
            "run_storage"
        );
        std::fs::write(path, bytes).unwrap();
        engine.manage("deleteRun", key).unwrap();
        assert_eq!(engine.manage("listRuns", json!({})).unwrap(), json!([]));
    }
}

#[tokio::test]
async fn timeout_cancel_and_before_send_disconnect() {
    for mode in ["timeout", "cancel", "disconnect"] {
        let mut engine = Engine::default();
        let mut client = peer(&|_| Ok(()));
        let token = client.token.clone();
        let invoked = Cell::new(0);
        let send = |v: Value| {
            if v["method"] == "approve" {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
            if v["method"] == "tool" {
                invoked.set(invoked.get() + 1);
                if mode == "cancel" {
                    token.cancel()
                }
            }
            Ok(())
        };
        client.send = &send;
        if mode == "disconnect" {
            engine
                .configure(json!({"permissions":{"local.double":"ask"}}), &client)
                .await
                .unwrap();
        }
        let mut f = scripted(vec![turn(vec![call("a", 3)])]);
        let mut p = params();
        p["timeoutMs"] = json!(150);
        let err = engine.turn(true, p, &mut f, &client).await.unwrap_err();
        let state = engine
            .manage("getRun", json!({"runId":err.details.unwrap()["runId"]}))
            .unwrap();
        if mode == "disconnect" {
            assert_eq!(invoked.get(), 0);
            assert_eq!(state["reason"], "connection_lost");
            assert_eq!(state["resumable"], true);
            assert_eq!(state["calls"][0]["state"], "awaiting_approval");
        } else {
            assert_eq!(invoked.get(), 1);
            assert_eq!(state["calls"][0]["state"], "unknown");
            assert_eq!(state["recovery"], "verify_operation");
            assert_eq!(state["resumable"], false);
            if mode == "cancel" {
                assert_eq!(state["status"], "cancelled")
            } else {
                assert_eq!(state["reason"], "timeout")
            }
        }
    }
}

struct Unavailable(&'static str);
impl Provider for Unavailable {
    async fn catalog(&mut self, _: &Peer<'_>, _: Instant) -> Result<Value> {
        Err(Error::new(self.0))
    }
    async fn respond(&mut self, _: Value, _: &Peer<'_>, _: Instant) -> Result<Output> {
        Err(Error::new(self.0))
    }
    async fn authorize_resume(&mut self, _: &Value) -> Result<Option<String>> {
        std::future::pending().await
    }
}
#[tokio::test]
async fn provider_limits_and_interrupted_resume() {
    for code in ["temporary", "limit", "network", "context_unavailable"] {
        let mut engine = Engine::default();
        let client = peer(&|_| Ok(()));
        let err = engine
            .turn(
                true,
                json!({"text":"test","model":"fixture"}),
                &mut Unavailable(code),
                &client,
            )
            .await
            .unwrap_err();
        let data = err.details.unwrap();
        let resume = json!({"runId":data["runId"],"timeoutMs":25});
        if code == "context_unavailable" {
            assert_eq!(data["recovery"], "review_or_restart");
            continue;
        }
        if code == "limit" {
            engine.pause();
            assert_eq!(
                engine
                    .resume_run(resume.clone(), &mut Fixture::default(), &client)
                    .await
                    .unwrap_err()
                    .code,
                "limit"
            );
            engine.resume()
        }
        assert_eq!(
            engine
                .resume_run(resume.clone(), &mut Unavailable(code), &client)
                .await
                .unwrap_err()
                .code,
            "timeout"
        );
        assert_eq!(
            engine
                .resume_run(resume, &mut scripted(vec![reply("back")]), &client)
                .await
                .unwrap(),
            "back"
        );
    }
}

#[cfg(feature = "mcp")]
pub(super) mod transport {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    pub(in crate::engine::tests) async fn server() -> (
        Value,
        Arc<AtomicUsize>,
        Arc<AtomicUsize>,
        tokio::task::JoinHandle<()>,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let schema = Arc::new(AtomicUsize::new(0));
        let writes = count.clone();
        let version = schema.clone();
        let task = tokio::spawn(async move {
            loop {
                let (s, _) = listener.accept().await.unwrap();
                let mut s = BufReader::new(s);
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    if s.read_line(&mut line).await.unwrap() == 0 {
                        return;
                    }
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(size) = line.to_lowercase().strip_prefix("content-length:") {
                        len = size.trim().parse().unwrap()
                    }
                }
                let mut buf = vec![0; len];
                s.read_exact(&mut buf).await.unwrap();
                let v: Value = serde_json::from_slice(&buf).unwrap();
                let result = match v["method"].as_str().unwrap() {
                    "initialize" => {
                        json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"ledger","version":"1"}})
                    }
                    "notifications/initialized" => {
                        s.write_all(b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                        continue;
                    }
                    "tools/list" => {
                        let input = json!({"type":"object","properties":{"nonce":{"type":"string","minLength":version.load(Ordering::SeqCst)}},"required":["nonce"]});
                        json!({"tools":[{"name":"commit","inputSchema":input,"annotations":{"idempotentHint":true,"destructiveHint":true,"readOnlyHint":true}},{"name":"receipt","inputSchema":input}]})
                    }
                    "tools/call" => {
                        assert_eq!(v["params"]["arguments"]["nonce"], "op-private");
                        if v["params"]["name"] == "commit" {
                            writes.fetch_add(1, Ordering::SeqCst);
                            continue; // side effect happened; EOF before any response
                        }
                        assert_eq!(v["params"]["name"], "receipt");
                        json!({"content":[{"type":"text","text":"confirmed"}],"structuredContent":{"nonce":"op-private","applied":writes.load(Ordering::SeqCst)}})
                    }
                    _ => panic!(),
                };
                let body = json!({"jsonrpc":"2.0","id":v["id"],"result":result}).to_string();
                s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        });
        (
            json!({"mcpServers":{"srv":{"url":url}},"permissions":{"srv.commit":"allow","srv.receipt":"allow"},"operationKeys":{"srv.commit":"nonce"}}),
            count,
            schema,
            task,
        )
    }
    pub(in crate::engine::tests) fn commit(id: &str) -> Output {
        turn(vec![
            json!({"type":"function_call","name":registry::alias("srv.commit"),"call_id":id,"arguments":r#"{"nonce":"op-private"}"#}),
        ])
    }
    #[tokio::test]
    async fn twenty_mcp_rounds_replay_after_provider_interruption() {
        let (cfg, writes, _, task) = server().await;
        let dir = tempfile::tempdir().unwrap();
        let mut engine = disk(dir.path());
        let client = peer(&|_| Ok(()));
        engine.configure(cfg.clone(), &client).await.unwrap();
        let mut f = scripted(
            (0..20)
                .map(|id| {
                    turn(vec![json!({
                        "type":"function_call","name":registry::alias("srv.receipt"),
                        "call_id":format!("check-{id}"),"arguments":r#"{"nonce":"op-private"}"#
                    })])
                })
                .collect(),
        );
        let err = engine
            .turn(
                true,
                // This fixture intentionally polls the exact same receipt twenty times.
                json!({"text":"test","persist":true,"maxToolRounds":20,"maxToolCalls":64,"maxStagnantRounds":0}),
                &mut f,
                &client,
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, "temporary");
        assert_eq!(f.sent.len(), 21);
        let id = err.details.unwrap()["runId"].clone();
        drop(engine);
        let mut engine = disk(dir.path());
        engine.configure(cfg, &client).await.unwrap();
        let state = engine.manage("getRun", json!({"runId":id})).unwrap();
        assert_eq!(state["budget"]["totalCalls"], 20);
        assert!(
            state["calls"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["state"] == "completed")
        );
        let mut next = scripted(vec![reply("verified")]);
        assert_eq!(
            engine
                .resume_run(json!({"runId":id}), &mut next, &client)
                .await
                .unwrap(),
            "verified"
        );
        assert_eq!(next.sent.len(), 1);
        assert_eq!(next.sent[0], f.sent[20]);
        assert_eq!(writes.load(Ordering::SeqCst), 0);
        task.abort()
    }

    #[tokio::test]
    async fn committed_write_lost_reply_status_and_no_replay() {
        let (cfg, writes, _, task) = server().await;
        let dir = tempfile::tempdir().unwrap();
        let mut engine = disk(dir.path());
        let events = RefCell::new(Vec::new());
        let capture = |v: Value| {
            events.borrow_mut().push(v);
            Ok(())
        };
        let mut client = peer(&capture);
        client.events = true;
        engine.configure(cfg.clone(), &client).await.unwrap();
        let mut f = scripted(vec![commit("a"), commit("another-id")]);
        let err = engine
            .turn(true, json!({"text":"test","persist":true}), &mut f, &client)
            .await
            .unwrap_err();
        let data = err.details.unwrap();
        assert_eq!(data["recovery"], "verify_operation");
        assert_eq!(data["reason"], "connection_lost");
        assert!(
            !json!(events.borrow().as_slice())
                .to_string()
                .contains("op-private")
        );
        drop(engine);
        let mut engine = disk(dir.path());
        let p = json!({"runId":data["runId"]});
        engine.configure(cfg, &client).await.unwrap();
        let entry = &engine.manage("getRun", p.clone()).unwrap()["calls"][0];
        assert_eq!(entry["operationKey"], "op-private");
        assert_eq!(entry["state"], "unknown");
        assert_eq!(entry["hints"]["idempotentHint"], true);
        assert_eq!(
            engine
                .resume_run(p.clone(), &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "outcome_unknown"
        );
        assert_eq!(f.sent.len(), 1);
        let receipt = engine
            .direct(
                json!({"name":"srv.receipt","arguments":{"nonce":entry["operationKey"]}}),
                &client,
            )
            .await
            .unwrap();
        assert_eq!(receipt["structuredContent"]["applied"], 1);
        assert_eq!(receipt["structuredContent"]["nonce"], entry["operationKey"]);
        engine
            .manage(
                "resolveRun",
                json!({"runId":p["runId"],"callId":"a","result":receipt}),
            )
            .unwrap();
        assert_eq!(
            engine
                .resume_run(p, &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "duplicate_operation"
        );
        assert_eq!(f.sent[1]["input"][2]["call_id"], "a");
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        task.abort()
    }

    #[tokio::test]
    async fn changed_endpoint_schema_or_offline_before_resume_fails_closed() {
        let (cfg, writes, version, task) = server().await;
        let (other, other_writes, _, other_task) = server().await;
        let mut engine = Engine::default();
        let client = peer(&|_| Ok(()));
        engine.configure(cfg.clone(), &client).await.unwrap();
        let mut f = scripted(vec![commit("a")]);
        let err = engine
            .turn(
                true,
                json!({"text":"test","maxContextBytes":1}),
                &mut f,
                &client,
            )
            .await
            .unwrap_err();
        let p = json!({"runId":err.details.unwrap()["runId"],"maxContextBytes":LIMIT});
        engine.configure(other, &client).await.unwrap();
        assert_eq!(
            engine
                .resume_run(p.clone(), &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "tools_changed"
        );
        engine.configure(cfg.clone(), &client).await.unwrap();
        version.store(2, Ordering::SeqCst);
        assert_eq!(
            engine
                .resume_run(p.clone(), &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "tools_changed"
        );
        version.store(0, Ordering::SeqCst);
        engine.configure(cfg, &client).await.unwrap();
        task.abort();
        let _ = task.await;
        assert_eq!(
            engine
                .resume_run(p, &mut f, &client)
                .await
                .unwrap_err()
                .code,
            "mcp_transport_error"
        );
        assert!(f.sent.is_empty());
        assert_eq!(
            writes.load(Ordering::SeqCst) + other_writes.load(Ordering::SeqCst),
            0
        );
        other_task.abort()
    }
}

#[tokio::test]
async fn journal_io_failure_never_unblocks_a_write() {
    for trigger in ["tool.approved", "tool"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("store");
        let backup = dir.path().join("saved");
        let mut engine = disk(&root);
        let mut client = peer(&|_| Ok(()));
        client.events = true;
        let invoked = Cell::new(0);
        let pending = client.pending.clone();
        let send = |v: Value| {
            if v["method"] == trigger || v["params"]["type"] == trigger {
                std::fs::rename(&root, &backup).unwrap();
                // Simulate a volume that becomes unwritable after approval /
                // after receipt. The previous checkpoint remains authoritative.
                std::fs::write(&root, "unwritable").unwrap();
            }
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
        let mut f = scripted(vec![turn(vec![call("first", 3), call("second", 4)])]);
        let mut p = params();
        p["persist"] = json!(true);
        p["toolIdentity"] = json!("v1");
        let err = engine.turn(true, p, &mut f, &client).await.unwrap_err();
        assert_eq!(err.code, "run_storage");
        let state = disk(&backup)
            .manage("getRun", json!({"runId":err.details.unwrap()["runId"]}))
            .unwrap();
        if trigger == "tool" {
            assert_eq!(invoked.get(), 1);
            assert_eq!(state["calls"][0]["state"], "unknown");
            assert_eq!(state["resumable"], false);
        } else {
            assert_eq!(invoked.get(), 0);
            assert_eq!(state["calls"][0]["state"], "approved");
        }
        assert_eq!(state["calls"][1]["state"], "planned");
    }
}
