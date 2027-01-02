use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAAMSURBVBhXY2CgHAAAAEQAAX05j8EAAAAASUVORK5CYII=";

pub(super) fn picture() -> Value {
    json!({"text":"identify the part","image":PNG,"mimeType":"image/png","detail":"high"})
}

#[tokio::test]
async fn pictures_are_one_shot_streamed_and_never_implicitly_replayed() {
    let mut engine = Engine::default();
    let mut f = Fixture::default();
    let events = RefCell::new(Vec::new());
    let capture = |v| {
        events.borrow_mut().push(v);
        Ok(())
    };
    let client = peer(&capture);
    let mut jpeg = picture();
    jpeg["image"] = json!(STANDARD.encode(include_bytes!("synthetic.jpg")));
    jpeg["mimeType"] = json!("image/jpeg");
    for pic in [picture(), jpeg] {
        let mut output = reply("a part");
        output.usage = Some(crate::stream::Tokens {
            input: 14,
            output: 2,
            cached: None,
        });
        f.out.push_back(output);
        let v = engine
            .isolated("inspectImage", pic.clone(), &mut f, &client)
            .await
            .unwrap();
        assert_eq!(v["text"], "a part");
        assert_eq!(v["usage"]["totals"]["totalTokens"], 16);
        assert!(v["usage"]["context"]["estimatedInputTokens"].is_null());
        let body = f.sent.last().unwrap();
        assert!(body.get("tools").is_none());
        let parts = &body["input"][0]["content"];
        assert_eq!(parts[0]["type"], "input_text");
        assert_eq!(parts[1]["type"], "input_image");
        assert_eq!(parts[1]["detail"], "high");
        assert_eq!(
            parts[1]["image_url"],
            format!(
                "data:{};base64,{}",
                pic["mimeType"].as_str().unwrap(),
                pic["image"].as_str().unwrap()
            )
        );
        assert!(engine.history.is_empty() && engine.memory_runs.is_empty());
    }
    assert_eq!(events.borrow()[0]["params"]["delta"], "a part");
    assert!(!json!(*events.borrow()).to_string().contains(PNG));
    f.out.push_back(reply("ok"));
    engine
        .turn(false, json!({"text":"next"}), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(
        f.sent.last().unwrap()["input"],
        json!([{"role":"user","content":"next"}])
    );
}

#[tokio::test]
async fn reject_bad_images_before_generation_and_respect_cancellation() {
    let mut engine = Engine::default();
    let mut f = Fixture::default();
    let client = peer(&|_| Ok(()));
    for (field, v, code) in [
        ("mimeType", json!("image/jpeg"), "invalid_image"),
        ("image", json!(&PNG[..PNG.len() - 8]), "invalid_image"),
        ("image", json!("!!!!"), "invalid_image"),
        ("image", json!("A".repeat(2800000)), "image_too_large"),
        ("detail", json!("not_a_mode"), "invalid_params"),
        ("tools", json!([]), "invalid_params"),
        ("maxTokens", json!(900000), "image_estimate_unknown"),
    ] {
        let mut params = picture();
        params[field] = v;
        let err = engine
            .isolated("inspectImage", params, &mut f, &client)
            .await
            .unwrap_err();
        assert_eq!(err.code, code);
        assert!(!err.frame(json!(1)).to_string().contains(PNG));
    }
    client.token.cancel();
    assert_eq!(
        engine
            .isolated("inspectImage", picture(), &mut f, &client)
            .await
            .unwrap_err()
            .code,
        "cancelled"
    );
    assert!(f.sent.is_empty());
}

pub(super) fn search() -> Output {
    turn(vec![
        json!({"type":"web_search_call","id":"ws_1","action":{"type":"search","sources":[{"url":"https://example.org/spec"}]},"status":"completed"}),
        json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":"✅ 42","annotations":[{"type":"url_citation","url":"https://example.org/spec","start_index":2,"end_index":4}]}]}),
    ])
}
#[tokio::test]
async fn isolated_search_requires_proof_and_rejects_local_calls() {
    let mut e = Engine::default();
    let mut f = Fixture::default();
    let client = peer(&|_| Ok(()));
    f.out.extend([
        reply("private"),
        search(),
        reply("guess"),
        turn(vec![call("attempt", 1)]),
        search(),
        reply("ok"),
    ]);
    e.turn(false, json!({"text":"first"}), &mut f, &client)
        .await
        .unwrap();
    let p = json!({"text":"public"});
    let out = e
        .isolated("searchWeb", p.clone(), &mut f, &client)
        .await
        .unwrap();
    assert_eq!(out["text"], "✅ 42");
    assert_eq!(out["searchPerformed"], true);
    assert_eq!(f.sent[1]["tools"], json!([{"type":"web_search"}]));
    assert!(!f.sent[1].to_string().contains("private"));
    for err in ["search_unconfirmed", "unknown_tool"] {
        assert_eq!(
            e.isolated("searchWeb", p.clone(), &mut f, &client)
                .await
                .unwrap_err()
                .code,
            err
        );
    }
    assert_eq!(
        e.isolated(
            "searchWeb",
            json!({"text":"no","webSearch":"off"}),
            &mut f,
            &client
        )
        .await
        .unwrap_err()
        .code,
        "unknown_tool"
    );
    assert!(f.sent.last().unwrap().get("tools").is_none());
    e.turn(false, json!({"text":"next"}), &mut f, &client)
        .await
        .unwrap();
    assert!(!f.sent.last().unwrap().to_string().contains("public"));
}

#[tokio::test]
async fn isolated_result_limit_includes_metadata_and_leaves_the_client_available() {
    let mut engine = Engine::default();
    let mut fixture = Fixture::default();
    let client = peer(&|_| Ok(()));
    fixture
        .out
        .push_back(turn(vec![json!({"type":"message","role":"assistant",
        "content":[{"type":"output_text","text":"z".repeat(LIMIT - 512)}]})]));
    let result = engine
        .isolated("inspectImage", picture(), &mut fixture, &client)
        .await;
    assert!(matches!(
        result,
        Err(Error {
            code: "message_too_large",
            ..
        })
    ));
    fixture.out.push_back(reply("small"));
    assert_eq!(
        engine
            .isolated("inspectImage", picture(), &mut fixture, &client)
            .await
            .unwrap()["text"],
        "small"
    );
    assert_eq!(fixture.sent.len(), 2);
}
