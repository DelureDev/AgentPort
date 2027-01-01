async fn new_namespace(e: &mut Engine, peer: &Peer<'_>, phase: &str) {
    let mut f = Fixture::default();
    let list = e
        .session("listAgentSessions", json!({}), &mut f, peer)
        .await
        .unwrap();
    if phase == "upgrade" {
        assert_eq!(list, json!([]));
        e.session(
            "createAgentSession",
            json!({"persist":true,"name":"catalog"}),
            &mut f,
            peer,
        )
        .await
        .unwrap();
    } else {
        assert_eq!(phase, "reopen");
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["name"], "catalog");
    }
    assert!(f.sent.is_empty());
}
