#[tokio::test]
async fn previous_storage_roundtrip() {
    let dir = std::path::PathBuf::from(std::env::var_os("AGENTPORT_UPGRADE_DIR").unwrap());
    let phase = std::env::var("AGENTPORT_PHASE").unwrap();
    match phase.as_str() {
        "create" | "previous" => assert!(PREVIOUS_SOURCE),
        "upgrade" | "reopen" => assert!(!PREVIOUS_SOURCE),
        _ => panic!("unexpected phase"),
    }
    let mut e = Engine::default();
    e.bind_owner(Some("fixture-owner".into()));
    e.files = Some(crate::auth::upgrade_profile(&dir, &phase));
    let client = peer(&|_| Ok(()));
    let chat = json!({"chatId":"catalog"});
    let history = vec![
        json!({"role":"user","content":"synthetic catalog"}),
        json!({"type":"message","role":"assistant","content":[]}),
    ];
    if phase == "create" {
        e.history = history;
        e.manage_chat("saveChat", chat).unwrap();
        let error = e
            .turn(
                true,
                json!({"text":"test","model":"fixture","persist":true}),
                &mut Fixture::default(),
                &client,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, "temporary");
        return;
    }
    e.manage_chat("restoreChat", chat.clone()).unwrap();
    assert_eq!(e.history, history);
    let list = e.manage("listRuns", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    let key = json!({"runId":list[0]["runId"]});
    if phase == "upgrade" {
        let mut f = scripted(vec![reply("completed on upgrade")]);
        assert_eq!(
            e.resume_run(key.clone(), &mut f, &client).await.unwrap(),
            "completed on upgrade"
        );
        assert_eq!(f.sent.len(), 1);
        e.manage_chat("saveChat", chat).unwrap();
    }
    assert_eq!(
        e.manage("getRun", key).unwrap()["answer"],
        "completed on upgrade"
    );
    new_namespace(&mut e, &client, &phase).await;
    assert_eq!(e.history, history);
}
