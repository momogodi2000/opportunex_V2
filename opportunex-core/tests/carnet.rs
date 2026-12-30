use opportunex_core::{
    account::Accounts,
    records::{self, Record},
    vaultdocs::{self, New},
    watch,
};

const NOW: u64 = 1_798_502_400; // 2026-12-29

fn record(kind: &str, title: &str, values: &[(&str, &str)]) -> Record {
    Record {
        kind: kind.into(),
        title: title.into(),
        values: values
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect(),
        ..Default::default()
    }
}

#[test]
fn c01_carnet_agenda_documents() {
    let dir = std::env::temp_dir().join(format!("opx-carnet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;

    for bad in [
        record("inconnu", "x", &[]),
        record("task", "  ", &[]),
        record("task", "x", &[("due", "2027-02-30")]),
        record("task", "x", &[("priority", "urgente")]),
        record("task", "x", &[("autre", "1")]),
        record("contact", "x", &[("details", &"a".repeat(20_001))]),
        record("achievement", "x", &[("link", "javascript:alert(1)")]),
    ] {
        assert!(records::save(store, bad.clone(), NOW).is_err(), "{bad:?}");
    }
    let id = records::save(
        store,
        record(
            "note",
            "Entretien",
            &[("body", "Préparer les références comptables")],
        ),
        NOW,
    )
    .unwrap();
    // Recherche sans accents et par début de mot.
    assert_eq!(records::list(store, "", "referen").unwrap()[0].id, id);
    let mut edited = records::get(store, id).unwrap();
    edited.values.insert("body".into(), "Rien à voir".into());
    records::save(store, edited, NOW).unwrap();
    assert!(records::list(store, "note", "referen").unwrap().is_empty());
    assert_eq!(records::list(store, "note", "voir").unwrap().len(), 1);

    records::save(
        store,
        record(
            "event",
            "Cours d'anglais",
            &[
                ("date", "2026-12-31"),
                ("time", "18:30"),
                ("repeat", "monthly"),
            ],
        ),
        NOW,
    )
    .unwrap();
    records::save(
        store,
        record("task", "Envoyer le dossier, vite", &[("due", "2026-12-30")]),
        NOW,
    )
    .unwrap();
    records::save(
        store,
        record(
            "task",
            "Déjà fait",
            &[("due", "2026-12-30"), ("done", "yes")],
        ),
        NOW,
    )
    .unwrap();
    vaultdocs::add(
        store,
        New {
            title: "Passeport",
            category: "identity",
            file_name: "passeport.pdf",
            expires: Some("2027-01-20"),
            content: b"v1",
            text: "numero zebre",
        },
        NOW,
    )
    .unwrap();

    let agenda = records::agenda(store, "2026-12-29", "2027-03-31", NOW).unwrap();
    let dates: Vec<_> = agenda
        .iter()
        .map(|e| (e.date.as_str(), e.kind.as_str()))
        .collect();
    // Pas de 31 en février : l'occurrence est sautée, jamais déplacée.
    assert_eq!(
        dates,
        [
            ("2026-12-30", "task"),
            ("2026-12-31", "event"),
            ("2027-01-20", "document"),
            ("2027-01-31", "event"),
            ("2027-03-31", "event")
        ]
    );
    let ics = records::ics(&agenda, NOW);
    assert!(
        ics.contains("DTSTART:20261231T183000")
            && ics.contains("SUMMARY:Envoyer le dossier\\, vite")
    );
    assert!(ics.split("\r\n").all(|l| l.len() <= 75));

    assert_eq!(watch::reminders(store, NOW).unwrap(), 2);
    assert_eq!(watch::reminders(store, NOW).unwrap(), 0);

    let v2 = vaultdocs::add(
        store,
        New {
            title: "Passeport",
            category: "identity",
            file_name: "neuf.pdf",
            expires: None,
            content: b"v2",
            text: "",
        },
        NOW,
    )
    .unwrap();
    let found = vaultdocs::list(store, "zebre").unwrap();
    assert_eq!((found.len(), found[0].version), (1, 1));
    assert_eq!(vaultdocs::list(store, "").unwrap()[0].version, 2);
    assert_eq!(
        vaultdocs::content(store, v2).unwrap(),
        ("neuf.pdf".to_string(), b"v2".to_vec())
    );
    vaultdocs::remove(store, found[0].id).unwrap();
    assert!(vaultdocs::list(store, "zebre").unwrap().is_empty());
    records::remove(store, id).unwrap();
    assert!(records::list(store, "note", "").unwrap().is_empty());
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}
