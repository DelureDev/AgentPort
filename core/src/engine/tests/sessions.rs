use super::*;
use std::path::Path;

fn engine_at(path: &Path, owner: &str) -> Engine {
    let mut e = Engine::default();
    e.bind_owner(Some(owner.into()));
    e.files = Some(crate::auth::RunFiles::fixture(path.into()));
    e
}
fn ask(id: &Value, turn: &str, rev: u64, text: &str) -> Value {
    json!({"sessionId":id,"turnId":turn,"expectedRevision":rev,"text":text})
}

#[tokio::test]
async fn session_tool_history_search_and_dedup_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let invoked = RefCell::new(0);
    let send = |v: Value| {
        if v["method"] == "tool" {
            *invoked.borrow_mut() += 1;
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!({"value":6})))
                .unwrap();
        }
        Ok(())
    };
    client.send = &send;
    let s = e
        .session(
            "createAgentSession",
            json!({"name":"Parts","persist":true,"allowedTools":["local.double"]}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    assert_eq!(s["revision"], 0);
    let mut p = ask(id, "a", 0, "calculate");
    p["tools"] = params()["tools"].clone();
    p["toolIdentity"] = json!("parts-v1");
    f.out.extend([
        reply("4 GB"),
        turn(vec![call("read", 3)]),
        reply("6"),
        extended::search(),
        reply("upgrade"),
    ]);
    let observation = e
        .isolated("inspectImage", extended::picture(), &mut f, &client)
        .await
        .unwrap();
    p["observations"] = json!([observation["text"]]);
    let one = e
        .session("sendAgentTurn", p.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(one["text"], "6");
    assert_eq!(one["revision"], 1);
    e.clear();
    drop(e);
    let mut other = engine_at(dir.path(), "bob");
    let key = json!({"sessionId":id});
    assert!(
        other
            .session("getAgentSession", key.clone(), &mut f, &client)
            .await
            .is_err()
    );
    let mut e = engine_at(dir.path(), "alice");
    let opened = e
        .session("openAgentSession", key.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(opened["usage"]["requests"], 2);
    assert_eq!(
        e.session("sendAgentTurn", p.clone(), &mut f, &client)
            .await
            .unwrap(),
        one
    );
    let mut q = p.clone();
    q["text"] = json!("different");
    assert_eq!(
        e.session("sendAgentTurn", q, &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "turn_conflict"
    );
    let mut q = p.clone();
    q["turnId"] = json!("b");
    assert_eq!(
        e.session("sendAgentTurn", q.clone(), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "revision_conflict"
    );
    q["expectedRevision"] = json!(1);
    q["webSearch"] = json!("required");
    q["text"] = json!("specifications");
    let result = e
        .session("sendAgentTurn", q.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(result["searchPerformed"], true);
    assert_eq!(result["citations"][0]["startIndex"], 2);
    assert_eq!(f.sent[3]["tools"][1]["type"], "web_search");
    assert!(f.sent[3].to_string().contains("function_call_output"));
    assert!(f.sent[3].to_string().contains("4 GB"));
    q["expectedRevision"] = json!(2);
    q["turnId"] = json!("c");
    q["text"] = json!("compare");
    q["webSearch"] = json!("off");
    let result = e
        .session("sendAgentTurn", q, &mut f, &client)
        .await
        .unwrap();
    assert_eq!(result["text"], "upgrade");
    assert!(f.sent[4].to_string().contains("✅ 42"));
    assert!(!f.sent[4].to_string().contains("web_search"));
    assert_eq!(
        e.session("sendAgentTurn", p, &mut f, &client)
            .await
            .unwrap(),
        one
    );
    assert_eq!(f.sent.len(), 5);
    assert_eq!(*invoked.borrow(), 1);
    assert!(
        f.sent
            .iter()
            .skip(1)
            .all(|v| !v.to_string().contains("data:image"))
    );
    assert!(e.memory_runs.is_empty() && e.files.as_ref().unwrap().ids().unwrap().is_empty());
    assert_eq!(
        e.session("deleteAgentSession", key, &mut f, &client)
            .await
            .unwrap(),
        Value::Null
    );
}

#[tokio::test]
async fn uncertain_dispatch_blocks_even_after_cancellation_and_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    let pending = client.pending.clone();
    let send = |v: Value| {
        if v["method"] == "tool" {
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Err(Error::new("closed")))
                .unwrap();
        }
        Ok(())
    };
    client.send = &send;
    let s = e
        .session(
            "createAgentSession",
            json!({"name":"test","persist":true,"allowedTools":["local.double"]}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let mut p = ask(id, "1", 0, "act");
    p["tools"] = params()["tools"].clone();
    p["toolIdentity"] = json!("v1");
    f.out.push_back(turn(vec![call("write", 3)]));
    assert!(
        e.session("sendAgentTurn", p, &mut f, &client)
            .await
            .is_err()
    );
    drop(e);
    let mut e = engine_at(dir.path(), "alice");
    let key = json!({"sessionId":id,"turnId":"1"});
    let got = e
        .session("getAgentTurn", key.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(got["status"], "needs_resolution");
    e.session("cancelAgentTurn", key.clone(), &mut f, &client)
        .await
        .unwrap();
    assert!(
        e.session(
            "deleteAgentSession",
            json!({"sessionId":id}),
            &mut f,
            &client
        )
        .await
        .is_err()
    );
    assert!(
        e.session(
            "sendAgentTurn",
            ask(id, "2", 1, "try again"),
            &mut f,
            &client
        )
        .await
        .is_err()
    );
    let resolved = e
        .session(
            "resolveAgentTurn",
            json!({"sessionId":id,"turnId":"1","callId":"write","result":{"confirmed":true}}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(resolved["status"], "cancelled");
    assert!(
        e.session("resumeAgentTurn", key, &mut f, &client)
            .await
            .is_err()
    );
    assert_eq!(f.sent.len(), 1);
}

#[tokio::test]
async fn process_exit_between_dispatch_and_reply_or_after_commit() {
    const ROOT: &str = "AGENTPORT_SESSION_CRASH_FIXTURE";
    if let Some(root) = std::env::var_os(ROOT) {
        let dir = Path::new(&root);
        let mut engine = engine_at(dir, "alice");
        let mut client = peer(&|_| Ok(()));
        client.events = true;
        let pending = client.pending.clone();
        let send = |v: Value| {
            if v["method"] == "tool" {
                std::fs::write(dir.join("receipt"), "saved").unwrap();
                if dir.join("interrupt").exists() {
                    std::process::exit(76)
                }
                pending
                    .borrow_mut()
                    .pop_first()
                    .unwrap()
                    .1
                    .send(Ok(json!({"result":"saved"})))
                    .unwrap();
            }
            if v["params"]["type"] == "run.completed" {
                std::process::exit(77)
            }
            Ok(())
        };
        client.send = &send;
        let mut f = Fixture::default();
        f.out
            .extend([turn(vec![call("external", 3)]), reply("answer")]);
        let s = engine
            .session(
                "createAgentSession",
                json!({"name":"Crash fixture","allowedTools":["local.double"],"persist":true}),
                &mut f,
                &client,
            )
            .await
            .unwrap();
        let mut p = ask(&s["sessionId"], "command", 0, "write");
        p["tools"] = params()["tools"].clone();
        p["toolIdentity"] = json!("v1");
        engine
            .session("sendAgentTurn", p, &mut f, &client)
            .await
            .unwrap();
        panic!("exit point not reached")
    }
    for interrupt in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        if interrupt {
            std::fs::write(dir.path().join("interrupt"), "sent").unwrap()
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "engine::tests::sessions::process_exit_between_dispatch_and_reply_or_after_commit",
            ])
            .env(ROOT, dir.path())
            .status()
            .unwrap();
        assert_eq!(result.code(), Some(if interrupt { 76 } else { 77 }));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("receipt")).unwrap(),
            "saved"
        );
        let mut engine = engine_at(dir.path(), "alice");
        let mut f = Fixture::default();
        let client = peer(&|v| {
            assert_ne!(v["method"], "tool", "replayed an external action");
            Ok(())
        });
        let list = engine
            .session("listAgentSessions", json!({}), &mut f, &client)
            .await
            .unwrap();
        let id = &list[0]["sessionId"];
        let key = json!({"sessionId":id,"turnId":"command"});
        let got = engine
            .session("getAgentTurn", key.clone(), &mut f, &client)
            .await
            .unwrap();
        assert!(f.sent.is_empty());
        let mut resume = json!({"sessionId":id,"turnId":"command","tools":params()["tools"],"toolIdentity":"v1"});
        assert!(
            engine
                .session("resumeAgentTurn", resume.clone(), &mut f, &client)
                .await
                .is_err()
        );
        if interrupt {
            assert_eq!(got["status"], "needs_resolution");
            assert_eq!(got["calls"][0]["state"], "unknown");
            engine.session("resolveAgentTurn",json!({"sessionId":id,"turnId":"command","callId":"external","result":{"result":"saved"}}),&mut f,&client).await.unwrap();
            resume["toolIdentity"] = json!("changed");
            assert_eq!(
                engine
                    .session("resumeAgentTurn", resume.clone(), &mut f, &client)
                    .await
                    .unwrap_err()
                    .code,
                "tools_changed"
            );
            resume["toolIdentity"] = json!("v1");
            f.out.push_back(reply("answer"));
            let recovered = engine
                .session("resumeAgentTurn", resume, &mut f, &client)
                .await
                .unwrap();
            assert_eq!(recovered["text"], "answer");
            assert_eq!(f.sent.len(), 1);
            assert!(f.sent[0].to_string().contains("saved"));
        } else {
            assert_eq!(got["status"], "completed");
            assert_eq!(got["text"], "answer");
            assert!(f.sent.is_empty());
        }
    }
}

#[tokio::test]
async fn only_complete_turns_enter_projection_corruption_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let client = peer(&|_| Ok(()));
    let s = e
        .session(
            "createAgentSession",
            json!({"name":"Archive","persist":true}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    f.out.extend([reply("old answer"), reply("new answer")]);
    let mut p = ask(id, "a", 0, &"X".repeat(4096));
    p["tools"] = params()["tools"].clone();
    e.session("sendAgentTurn", p, &mut f, &client)
        .await
        .unwrap();
    assert!(f.sent[0].get("tools").is_none());
    let update = json!({"sessionId":id,"expectedRevision":1,"summary":"host-reviewed summary","name":"renamed"});
    let updated = e
        .session("updateAgentSession", update.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(updated["revision"], 2);
    assert_eq!(
        e.session("updateAgentSession", update, &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "revision_conflict"
    );
    let mut q = ask(id, "b", 2, "current");
    q["maxContextBytes"] = json!(1000);
    q["autoCompact"] = json!(true);
    let result = e
        .session("sendAgentTurn", q, &mut f, &client)
        .await
        .unwrap();
    assert_eq!(
        result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| **v == "context_compacted")
            .count(),
        1
    );
    assert_eq!(
        f.sent[1]["input"],
        json!([{"role":"user","content":"current"}])
    );
    assert!(
        f.sent[1]["instructions"]
            .as_str()
            .unwrap()
            .contains("host-reviewed summary")
    );
    let old = e
        .session(
            "getAgentTurn",
            json!({"sessionId":id,"turnId":"a"}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(old["text"], "old answer");
    let files = e.files.as_ref().unwrap().sessions();
    files.save(id.as_str().unwrap(), b"malformed").unwrap();
    assert_eq!(
        e.session("sendAgentTurn", ask(id, "c", 3, "no"), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "session_storage"
    );
    assert_eq!(files.read(id.as_str().unwrap()).unwrap(), b"malformed");
    assert_eq!(f.sent.len(), 2);
}

#[tokio::test]
async fn bounded_session_workload() {
    // Exercise incremental serialization and context projection without keeping
    // a test-side copy of every provider body. Increase the count in release QA.
    let count = if std::env::var_os("AGENTPORT_EXTENDED_WORKLOAD").is_some() {
        250
    } else {
        10
    };
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let client = peer(&|_| Ok(()));
    let s = e
        .session(
            "createAgentSession",
            json!({"name":"Load","persist":true}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let start = Instant::now();
    for n in 0..count {
        if n % 5 == 0 {
            f.out.push_back(reply("picture"));
            e.isolated("inspectImage", extended::picture(), &mut f, &client)
                .await
                .unwrap();
            assert_eq!(
                f.sent.pop().unwrap()["input"][0]["content"][1]["type"],
                "input_image"
            );
            let cancelled = peer(&|_| Ok(()));
            cancelled.token.cancel();
            assert_eq!(
                e.isolated("inspectImage", extended::picture(), &mut f, &cancelled)
                    .await
                    .unwrap_err()
                    .code,
                "cancelled"
            );
        }
        let mut p = ask(id, &format!("t{n}"), n, "compare synthetic components");
        p["autoCompact"] = json!(true);
        p["contextWindowTokens"] = json!(512);
        f.out.push_back(reply("synthetic answer"));
        let result = e
            .session("sendAgentTurn", p, &mut f, &client)
            .await
            .unwrap();
        assert_eq!(result["revision"], n + 1);
        let body = f.sent.pop().unwrap().to_string();
        assert!(body.len() < 1536 && !body.contains("image_url"));
        if n % 10 == 9 {
            e = engine_at(dir.path(), "alice")
        }
    }
    let bytes = e
        .files
        .as_ref()
        .unwrap()
        .sessions()
        .read(id.as_str().unwrap())
        .unwrap()
        .len();
    assert!(bytes < 8192 * count as usize);
    eprintln!(
        "turns={count} snapshot_bytes={bytes} elapsed_ms={}",
        start.elapsed().as_millis()
    );
}

#[tokio::test]
async fn lifecycle_permission_changes_and_live_controls_are_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = engine_at(dir.path(), "alice");
    let mut f = Fixture::default();
    let mut client = peer(&|_| Ok(()));
    client.events = true;
    let s = e
        .session(
            "createAgentSession",
            json!({"name":"Local","allowedTools":["local.double"]}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    let id = &s["sessionId"];
    let key = json!({"sessionId":id});
    let closed = e
        .session("closeAgentSession", key.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(closed["status"], "closed");
    assert_eq!(
        e.session("sendAgentTurn", ask(id, "a", 0, "act"), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "session_busy"
    );
    let reopened = e
        .session("openAgentSession", key, &mut f, &client)
        .await
        .unwrap();
    assert_eq!(reopened["revision"], s["revision"]);
    let mut p = ask(id, "a", 0, "act");
    p["tools"] = params()["tools"].clone();
    f.out.push_back(turn(vec![call("request", 3)]));
    let pending = client.pending.clone();
    let inspector = Peer {
        id: client.id,
        progress: Default::default(),
        token: client.token.clone(),
        events: true,
        pending: pending.clone(),
        send: &|_| Ok(()),
    };
    let approval = RefCell::new(0);
    let send = |v: Value| {
        if v["method"] == "approve" {
            *approval.borrow_mut() += 1;
            pending
                .borrow_mut()
                .pop_first()
                .unwrap()
                .1
                .send(Ok(json!(false)))
                .unwrap();
        }
        if v["method"] == "event" {
            assert_eq!(v["params"]["sessionId"], *id);
            assert_eq!(v["params"]["turnId"], "a");
            if v["params"]["type"] == "tool.requested" {
                inspector.progress.borrow_mut().view = v["params"].clone();
                assert!(
                    inspector
                        .control(
                            &json!({"method":"cancelRun","params":{"runId":v["params"]["runId"]}})
                        )
                        .is_err()
                );
                assert!(inspector.control(&json!({"method":"pauseAgentTurn","params":{"sessionId":id,"turnId":"wrong"}})).is_err());
                assert_eq!(
                    inspector
                        .control(
                            &json!({"method":"getAgentTurn","params":{"sessionId":id,"turnId":"a"}})
                        )
                        .unwrap()["status"],
                    "running"
                );
            }
        }
        assert_ne!(v["method"], "tool", "rejected action ran");
        Ok(())
    };
    client.send = &send;
    e.configure(json!({"permissions":{"local.double":"ask"}}), &client)
        .await
        .unwrap();
    assert_eq!(
        e.session("sendAgentTurn", p, &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "permission_denied"
    );
    assert_eq!(*approval.borrow(), 1);
    let mut client = peer(&|_| Ok(()));
    f.out.push_back(turn(vec![call("other", 4)]));
    let mut q = ask(id, "b", 1, "use tool");
    q["tools"] = params()["tools"].clone();
    let cancel = client.token.clone();
    let pause = |v: Value| {
        if v["params"]["type"] == "tool.requested" {
            cancel.cancel();
        }
        Ok(())
    };
    client.events = true;
    client.send = &pause;
    assert_eq!(
        e.session("sendAgentTurn", q, &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "cancelled"
    );
    assert!(
        e.files
            .as_ref()
            .unwrap()
            .sessions()
            .ids()
            .unwrap()
            .is_empty()
    );
    let client = peer(&|_| Ok(()));
    let state = e
        .session(
            "getAgentTurn",
            json!({"sessionId":id,"turnId":"b"}),
            &mut f,
            &client,
        )
        .await
        .unwrap();
    assert_eq!(state["status"], "cancelled");
    assert_eq!(state["text"], "");
    e.bind_owner(Some("bob".into()));
    assert_eq!(
        e.session("listAgentSessions", json!({}), &mut f, &client)
            .await
            .unwrap(),
        json!([])
    );
}

mod reliability;
mod workload;
