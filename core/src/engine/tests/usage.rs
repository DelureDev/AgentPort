use super::*;
use crate::stream::{Parser, Tokens};
use std::cell::Cell;

fn metered(mut out: Output, input: u64, output: u64) -> Output {
    out.usage = Some(Tokens {
        input,
        output,
        cached: Some(input / 2),
    });
    out
}

#[test]
fn terminal_metering_is_optional_validated_and_not_double_counted() {
    fn parse(kind: &str, u: Value) -> Result<Output> {
        let v = json!({"type":kind,"response":{"usage":u}});
        Parser::default()
            .push(format!("data: {v}\n\n").as_bytes(), |_| Ok(()))?
            .ok_or(Error::new("missing"))
    }
    let valid = json!({"input_tokens":123,"input_tokens_details":{"cached_tokens":100},"output_tokens":5,"total_tokens":128});
    let counts = Some(Tokens {
        input: 123,
        output: 5,
        cached: Some(100),
    });
    assert_eq!(
        parse("response.completed", valid.clone()).unwrap().usage,
        counts
    );
    assert_eq!(
        parse("response.incomplete", valid).unwrap_err().usage,
        counts
    );
    for v in [
        Value::Null,
        json!({"input_tokens":2}),
        json!({"input_tokens":3,"output_tokens":-1}),
        json!({"input_tokens":4,"output_tokens":1,"total_tokens":9}),
        json!({"input_tokens":u64::MAX,"output_tokens":1}),
    ] {
        assert_eq!(parse("response.completed", v).unwrap().usage, None);
    }
    let bad =
        json!({"input_tokens":2,"output_tokens":5,"input_tokens_details":{"cached_tokens":12}});
    assert_eq!(
        parse("response.completed", bad)
            .unwrap()
            .usage
            .unwrap()
            .cached,
        None
    );
}

#[tokio::test]
async fn usage_keeps_counts_separate_across_calls_and_accounts() {
    let mut e = Engine::default();
    let mut f = Fixture::default();
    f.out.extend([
        metered(reply("a"), 80, 20),
        metered(reply("b"), 60, 30),
        reply("missing"),
    ]);
    let p = peer(&|_| Ok(()));
    assert_eq!(e.get_usage(json!({})).unwrap(), Value::Null);
    for s in ["a", "b", "missing"] {
        e.turn(false, json!({"text":"x","maxTokens":500}), &mut f, &p)
            .await
            .unwrap();
        let usage = e.get_usage(json!({})).unwrap();
        assert_eq!(usage["runId"], Value::Null);
        assert!(usage["context"]["percent"].is_null());
        match s {
            "a" => {
                assert_eq!(usage["totals"]["totalTokens"], 100);
                assert_eq!(usage["totals"]["cachedInputTokens"], 40);
                assert_eq!(usage["remainingTokens"], 400);
            }
            "b" => {
                assert_eq!(usage["segment"]["totalTokens"], 90);
                assert_eq!(usage["byModel"][0]["totalTokens"], 190);
            }
            _ => {
                assert_eq!(usage["byModel"][0]["reportedRequests"], 2);
                assert_eq!(usage["byModel"][0]["requests"], 3);
                assert!(usage["remainingTokens"].is_null());
                assert!(usage["byModel"][0]["cachedInputTokens"].is_null());
                assert_eq!(usage["warnings"], json!(["usage_unavailable"]));
            }
        }
    }
    e.bind_owner(Some("a different owner".into()));
    assert!(e.model_usage.is_empty());
    assert!(e.get_usage(json!({})).unwrap().is_null());
}

#[tokio::test]
async fn limits_are_checked_before_inference_and_explicit_null_is_invalid() {
    let mut e = Engine::default();
    let mut f = Fixture::default();
    let p = peer(&|_| Ok(()));
    for (field, v) in [
        ("maxTokens", json!(0)),
        ("maxTokens", json!(1_000_000_001)),
        ("maxTokens", Value::Null),
        ("contextWindowTokens", json!(255)),
        ("contextWindowTokens", json!(100_000_001)),
        ("autoCompact", json!("true")),
        ("autoCompact", Value::Null),
    ] {
        let mut q = json!({"text":"x"});
        q[field] = v;
        assert_eq!(
            e.turn(false, q, &mut f, &p).await.unwrap_err().code,
            "invalid_params"
        );
    }
    for (q, reason) in [
        (json!({"text":"x","maxTokens":1}), "token_limit"),
        (
            json!({"text":"y".repeat(900),"contextWindowTokens":256}),
            "context_limit",
        ),
    ] {
        let err = e.turn(true, q, &mut f, &p).await.unwrap_err();
        assert_eq!(err.code, "budget");
        assert_eq!(err.details.unwrap()["reason"], reason);
        assert_eq!(e.last_usage["warnings"][0], reason);
    }
    assert!(f.sent.is_empty());
}

#[tokio::test]
async fn token_pause_precedes_tools_and_resume_renews_only_segment() {
    for reported in [true, false] {
        let mut f = Fixture::default();
        let out = turn(vec![call("one", 3)]);
        f.out.extend([
            if reported { metered(out, 950, 60) } else { out },
            metered(reply("done"), 50, 10),
        ]);
        let mut p = peer(&|_| Ok(()));
        let sent = Cell::new(0);
        let pending = p.pending.clone();
        let send = |v: Value| {
            if v["method"] == "tool" {
                sent.set(sent.get() + 1);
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
        let temp = tempfile::tempdir().unwrap();
        let open = || Engine {
            files: Some(crate::auth::RunFiles::fixture(temp.path().to_owned())),
            ..Default::default()
        };
        let mut e = open();
        let mut q = params();
        q["persist"] = json!(true);
        q["toolIdentity"] = json!("v1");
        q["maxTokens"] = json!(1000);
        let err = e.turn(true, q, &mut f, &p).await.unwrap_err();
        let info = err.details.unwrap();
        assert_eq!(
            info["reason"],
            if reported {
                "token_limit"
            } else {
                "usage_unavailable"
            }
        );
        assert_eq!(sent.get(), 0);
        assert_eq!(info["resumable"], true);
        let id = &info["runId"];
        drop(e);
        let mut e = open();
        let args = json!({"runId":id,"tools":params()["tools"],"toolIdentity":"v1"});
        assert_eq!(e.resume_run(args, &mut f, &p).await.unwrap(), "done");
        assert_eq!(sent.get(), 1);
        let usage = e.get_usage(json!({})).unwrap();
        assert_eq!(
            usage["totals"]["totalTokens"],
            if reported { 1070 } else { 60 }
        );
        assert_eq!(usage["segment"]["totalTokens"], 60);
        assert_eq!(usage["byModel"][0]["totalTokens"], 60);
        assert_eq!(usage["remainingTokens"], 940);
        let saved = e.manage("getRun", json!({"runId":id})).unwrap();
        assert_eq!(saved["usage"]["totals"], usage["totals"]);
    }
}

#[tokio::test]
async fn compaction_keeps_current_prompt_notes_and_only_commits_on_success() {
    let mut e = Engine::default();
    let mut f = Fixture::default();
    f.out.extend([reply("old answer"), reply("new answer")]);
    let p = peer(&|_| Ok(()));
    e.turn(false, json!({"text":"old".repeat(800)}), &mut f, &p)
        .await
        .unwrap();
    let before = e.history.clone();
    let q = json!({"text":"new","contextWindowTokens":256,"autoCompact":true});
    let mut blocked = q.clone();
    blocked["autoCompact"] = json!(false);
    assert!(e.turn(false, blocked, &mut f, &p).await.is_err());
    let mut too_big = q.clone();
    too_big["text"] = json!("a".repeat(900));
    assert!(e.turn(false, too_big, &mut f, &p).await.is_err());
    assert_eq!(before, e.history);
    e.turn_with_memory(false, q, &mut f, &p, Some("note".into()))
        .await
        .unwrap();
    assert_eq!(
        f.sent[1]["input"],
        json!([{"role":"user","content":"note"},{"role":"user","content":"new"}])
    );
    assert_eq!(e.history.len(), 2);
    assert_eq!(e.history[0]["content"], "new");
    assert_eq!(e.last_usage["compactions"], 1);
    assert_eq!(e.last_usage["context"]["source"], "override");
    assert!(
        e.last_usage["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("context_compacted"))
    );
}

#[tokio::test]
async fn warning_thresholds_and_stored_ultra_outputs_are_safe() {
    let repeated = "data".repeat(80);
    let mut e = Engine {
        history: vec![
            json!({"role":"user","content":"old"}),
            json!({"type":"function_call_output","call_id":"1","output":repeated}),
            json!({"type":"function_call_output","call_id":"2","output":repeated}),
            json!({"role":"assistant","content":"done"}),
        ],
        ..Default::default()
    };
    let mut f = Fixture::default();
    f.out
        .extend([metered(reply("a"), 700, 100), metered(reply("b"), 900, 200)]);
    let p = peer(&|_| Ok(()));
    e.turn(
        false,
        json!({"text":"x","maxTokens":1000,"autoCompact":true,"contextWindowTokens":5000}),
        &mut f,
        &p,
    )
    .await
    .unwrap();
    assert_eq!(e.last_usage["warnings"], json!(["tokens_near_limit"]));
    assert_eq!(f.sent[0]["input"][2]["output"], repeated);
    e.clear();
    let result = e
        .turn(
            false,
            json!({"text":"y".repeat(510),"maxTokens":1000,"contextWindowTokens":256}),
            &mut f,
            &p,
        )
        .await
        .unwrap();
    assert_eq!(result, "b");
    assert_eq!(
        e.last_usage["warnings"],
        json!(["context_near_limit", "token_limit"])
    );
    assert_eq!(e.last_usage["remainingTokens"], 0);
}
