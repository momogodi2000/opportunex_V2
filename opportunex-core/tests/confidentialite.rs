use opportunex_core::{account::Accounts, ai, export, portability, privacy, records, veille};

const NOW: u64 = 1_798_502_400; // 2026-12-29

#[test]
fn p01_journal_effacement_tableur_import_et_masquage() {
    let dir = std::env::temp_dir().join(format!("opx-conf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let accounts = Accounts::new(dir.join("profils"));
    let (a, _) = accounts
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let id = veille::add_manual(
        &a.store,
        "https://exemple.org/a",
        "=Stage <comptable>",
        "Cabinet",
        "texte",
        NOW,
    )
    .unwrap();
    veille::follow(&a.store, id, NOW).unwrap();
    records::save(
        &a.store,
        records::Record {
            id: 0,
            kind: "note".into(),
            title: "À garder".into(),
            opportunity_id: Some(id),
            values: Default::default(),
            updated_at: 0,
        },
        NOW,
    )
    .unwrap();

    let book =
        portability::xlsx(&veille::search(&a.store, &Default::default(), NOW).unwrap()).unwrap();
    assert!(book.starts_with(b"PK"));
    let out = dir.join("export");
    let json = export::selection(&a.store, &[id], export::Format::Json, &out, NOW).unwrap();
    let all = export::everything(&a, &out, NOW).unwrap();

    let (b, _) = accounts
        .create("Autre", "", "une phrase assez longue")
        .unwrap();
    let full = std::fs::read_to_string(all.join("donnees.json")).unwrap();
    let done = portability::import(&b.store, &full, NOW).unwrap();
    assert_eq!((done.notices, done.records, done.skipped), (1, 1, 0));
    assert_eq!(veille::tracked(&b.store, NOW).unwrap().len(), 1);
    assert_eq!(
        portability::import(&b.store, &full, NOW).unwrap(),
        Default::default()
    );
    assert_eq!(
        portability::import(&b.store, &std::fs::read_to_string(json).unwrap(), NOW)
            .unwrap()
            .notices,
        0
    );
    assert!(portability::import(&b.store, "{}", NOW).is_err());

    privacy::record(&a.store, "export", "vers moi@exemple.org", NOW).unwrap();
    privacy::erase(&a.store, "records", NOW).unwrap();
    assert!(privacy::erase(&a.store, "journal", NOW).is_err());
    assert!(records::list(&a.store, "", "").unwrap().is_empty());
    let log = privacy::log(&a.store).unwrap();
    assert!(log.intact && log.entries.len() == 2);
    assert!(!log.entries[1].detail.contains("moi@exemple.org"));
    a.store
        .c
        .execute(
            "DELETE FROM journal WHERE seq=(SELECT max(seq) FROM journal)",
            [],
        )
        .unwrap();
    assert!(!privacy::log(&a.store).unwrap().intact);

    let text = "Awa Ndongo, awa@exemple.org, +237 6 99 00 11 22, promotion 2024.";
    let (sent, hidden) = ai::scrub(text, &["Awa Ndongo", ""]);
    for secret in ["Awa Ndongo", "awa@exemple.org", "99 00 11 22"] {
        assert!(!sent.contains(secret), "{sent}");
    }
    assert!(sent.contains("2024"));
    assert_eq!(ai::restore(&sent, &hidden), text);
    drop((a, b));
    std::fs::remove_dir_all(dir).unwrap();
}
