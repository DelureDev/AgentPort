#[cfg(test)]
pub(crate) fn upgrade_profile(root: &std::path::Path, phase: &str) -> RunFiles {
    let mut vault = Vault::synthetic(root);
    let mut record = if phase == "create" {
        assert!(!vault.path.exists());
        let mut r = Record::empty();
        r.subject = Some("fixture-owner".into());
        r.notes.insert("stock".into(), "17".into());
        r
    } else {
        let encrypted = fs::read(&vault.path).unwrap();
        let r = decrypt(vault.key.as_ref().unwrap(), &encrypted).unwrap();
        assert_eq!(r.subject.as_deref(), Some("fixture-owner"));
        assert_eq!(r.notes["stock"], "17");
        assert!(r.grant.is_none());
        r
    };
    if phase == "upgrade" {
        record.notes.insert("review".into(), "done".into());
    }
    if phase != "create" {
        assert_eq!(record.notes["review"], "done");
    }
    assert!(vault.save(&record).unwrap());
    assert!(
        vault
            .run_files(&record.host, "other-owner")
            .unwrap()
            .ids()
            .unwrap()
            .is_empty()
    );
    vault.run_files(&record.host, "fixture-owner").unwrap()
}
