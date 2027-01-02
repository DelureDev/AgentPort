//! Offline mixed workload. Extended mode is explicit; no account/provider I/O.
use super::*;
use std::cell::Cell;
use std::collections::BTreeSet;

fn measured(mut output: Output) -> Output {
    output.usage = Some(crate::stream::Tokens {
        input: 8,
        output: 2,
        cached: Some(4),
    });
    output
}

#[tokio::test]
async fn mixed_receipts_recover_without_duplicate_effects() {
    let turns: u64 = if std::env::var("AGENTPORT_EXTENDED_WORKLOAD").as_deref() == Ok("1") {
        500
    } else {
        14
    };
    let dir = tempfile::tempdir().unwrap();
    let mut engine = engine_at(dir.path(), "synthetic-workload");
    let mut provider = Fixture::default();
    let effects = RefCell::new(BTreeSet::new());
    let completed = Cell::new(0_u64);
    let tool_completed = Cell::new(0_u64);
    let mut client = peer(&|_| Ok(()));
    client.events = true;
    let pending = client.pending.clone();
    let send = |frame: Value| {
        if frame["method"] == "tool" {
            let x = frame["params"]["arguments"]["x"].as_i64().unwrap();
            assert!(effects.borrow_mut().insert(x), "duplicate synthetic effect");
            pending
                .borrow_mut()
                .remove(frame["id"].as_str().unwrap())
                .unwrap()
                .send(Ok(json!({"value":x * 2})))
                .unwrap();
        }
        if frame["method"] == "event" {
            match frame["params"]["type"].as_str() {
                Some("run.completed") => completed.set(completed.get() + 1),
                Some("tool.completed") => tool_completed.set(tool_completed.get() + 1),
                _ => {}
            }
        }
        Ok(())
    };
    client.send = &send;
    let session = engine
        .session(
            "createAgentSession",
            json!({"name":"Synthetic mixed workload","persist":true,"allowedTools":["local.double"]}),
            &mut provider,
            &client,
        )
        .await
        .unwrap();
    let id = &session["sessionId"];
    let start = Instant::now();
    let mut requests = 0_u64;
    let mut reported = 0_u64;
    let mut expected_effects = 0_usize;
    let mut recoveries = 0_u64;
    let mut recovery_us = 0_u128;
    let mut peak_snapshot = 0_usize;
    let mut compacted = 0_u64;
    for n in 0..turns {
        let observation = if n % 10 == 0 {
            provider
                .out
                .push_back(measured(reply("synthetic image observation")));
            let picture = engine
                .isolated("inspectImage", extended::picture(), &mut provider, &client)
                .await
                .unwrap();
            let image_body = provider.sent.pop().unwrap();
            assert_eq!(image_body["input"][0]["content"][1]["type"], "input_image");
            picture["text"].clone()
        } else {
            json!("explicit synthetic observation")
        };
        let budget = n % 7 == 3;
        let fail = !budget && n % 5 == 0;
        let turn_id = format!("work-{n}");
        let mut request = ask(
            id,
            &turn_id,
            n,
            &format!("synthetic task {n}: {}", "x".repeat(512)),
        );
        request["tools"] = params()["tools"].clone();
        request["toolIdentity"] = json!("workload-v1");
        request["observations"] = json!([observation]);
        request["autoCompact"] = json!(true);
        request["maxContextBytes"] = json!(4096);
        request["maxToolRounds"] = json!(if budget { 1 } else { 4 });
        provider.out.push_back(measured(turn(vec![call(
            &format!("effect-{n}"),
            (n * 2 + 1) as i64,
        )])));
        if budget {
            // A second round is planned after the first receipt has committed.
            provider.out.push_back(measured(turn(vec![call(
                &format!("extra-{n}"),
                (n * 2 + 2) as i64,
            )])));
        }
        // Fixture returns temporary when its script is exhausted: inject that
        // failure only after the first tool result has been durably recorded.
        if !fail && !budget {
            provider
                .out
                .push_back(measured(reply("synthetic complete")));
        }
        let first = engine
            .session("sendAgentTurn", request.clone(), &mut provider, &client)
            .await;
        let result = if fail || budget {
            let error = first.unwrap_err();
            if fail {
                assert_eq!(error.code, "temporary");
            } else {
                assert_eq!(error.details.unwrap()["reason"], "round_limit");
            }
            assert_eq!(effects.borrow().len(), expected_effects + 1);
            let recover_start = Instant::now();
            drop(engine);
            engine = engine_at(dir.path(), "synthetic-workload");
            let key = json!({"sessionId":id,"turnId":turn_id});
            let interrupted = engine
                .session("getAgentTurn", key, &mut provider, &client)
                .await
                .unwrap();
            assert_eq!(interrupted["calls"][0]["state"], "completed");
            provider
                .out
                .push_back(measured(reply("synthetic complete")));
            let recovered = engine
                .session(
                    "resumeAgentTurn",
                    json!({"sessionId":id,"turnId":turn_id,"tools":params()["tools"],"toolIdentity":"workload-v1","maxToolRounds":4}),
                    &mut provider,
                    &client,
                )
                .await
                .unwrap();
            recovery_us += recover_start.elapsed().as_micros();
            recoveries += 1;
            recovered
        } else {
            first.unwrap()
        };
        requests += if fail || budget { 3 } else { 2 };
        reported += if budget { 3 } else { 2 };
        expected_effects += if budget { 2 } else { 1 };
        assert_eq!(result["status"], "completed");
        assert_eq!(result["revision"], n + 1);
        assert_eq!(
            result["usage"]["totals"]["requests"],
            if fail || budget { 3 } else { 2 }
        );
        assert_eq!(
            result["usage"]["totals"]["reportedRequests"],
            if budget { 3 } else { 2 }
        );
        assert_eq!(
            result["usage"]["totals"]["totalTokens"],
            if budget { 30 } else { 20 }
        );
        compacted += result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| **v == "context_compacted")
            .count() as u64;
        let sent = provider.sent.len();
        assert_eq!(sent, if fail || budget { 3 } else { 2 });
        for body in provider.sent.drain(..) {
            let encoded = body.to_string();
            assert!(encoded.len() < 12000);
            assert!(!encoded.contains("data:image"));
        }
        // Reopening/repeating an already completed request must be inspection only.
        drop(engine);
        engine = engine_at(dir.path(), "synthetic-workload");
        assert_eq!(
            engine
                .session("sendAgentTurn", request, &mut provider, &client)
                .await
                .unwrap(),
            result
        );
        assert!(provider.sent.is_empty() && provider.out.is_empty());
        assert_eq!(effects.borrow().len(), expected_effects);
        let opened = engine
            .session(
                "openAgentSession",
                json!({"sessionId":id}),
                &mut provider,
                &client,
            )
            .await
            .unwrap();
        assert_eq!(opened["revision"], n + 1);
        assert_eq!(opened["usage"]["requests"], requests);
        assert_eq!(opened["usage"]["reportedRequests"], reported);
        assert_eq!(opened["usage"]["totalTokens"], reported * 10);
        let bytes = engine
            .files
            .as_ref()
            .unwrap()
            .sessions()
            .read(id.as_str().unwrap())
            .unwrap()
            .len();
        peak_snapshot = peak_snapshot.max(bytes);
        assert!(bytes < 20000 * (n + 1) as usize);
        assert!(engine.memory_runs.is_empty());
    }
    assert!(recoveries > 0 && compacted > 0);
    assert_eq!(completed.get(), turns);
    assert_eq!(tool_completed.get() as usize, expected_effects);
    eprintln!(
        "mixed_turns={turns} effects={} recoveries={recoveries} session_provider_requests={requests} compacted={compacted} peak_snapshot_bytes={peak_snapshot} recovery_us={recovery_us} elapsed_ms={}",
        effects.borrow().len(),
        start.elapsed().as_millis()
    );
}
