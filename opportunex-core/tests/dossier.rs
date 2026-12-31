use opportunex_core::{
    account::Accounts, dossier, query::Filters, records, searches, tracking::Status, vaultdocs,
    veille,
};

const NOW: u64 = 1_798_502_400; // 2026-12-29
const DAY: u64 = 86_400;

#[test]
fn d01_dossier_et_recherches() {
    let dir = std::env::temp_dir().join(format!("opx-dossier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;
    let one = veille::add_manual(
        store,
        "https://exemple.org/a",
        "Stage comptable",
        "Cabinet",
        "texte",
        NOW,
    )
    .unwrap();

    veille::follow(store, one, NOW).unwrap();
    veille::follow(store, one, NOW).unwrap();
    dossier::set_dates(store, one, "", "2027-01-05", NOW).unwrap();
    assert!(dossier::set_dates(store, one, "2027-02-30", "", NOW).is_err());
    let agenda = records::agenda(store, "2027-01-01", "2027-01-31", NOW).unwrap();
    assert_eq!(
        agenda.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(),
        ["personal"]
    );
    for step in [Status::EnPreparation, Status::Prete, Status::Soumise] {
        veille::advance(store, one, step, NOW).unwrap();
    }
    assert_eq!(dossier::info(store, one).unwrap().submitted, "2026-12-29");
    // Une fois envoyé, l'échéance personnelle n'est plus rappelée.
    assert!(records::agenda(store, "2027-01-01", "2027-01-31", NOW)
        .unwrap()
        .is_empty());

    let doc = vaultdocs::add(
        store,
        vaultdocs::New {
            title: "CV",
            category: "cv",
            file_name: "cv.pdf",
            expires: None,
            content: b"x",
            text: "",
        },
        NOW,
    )
    .unwrap();
    dossier::attach(store, one, doc, NOW).unwrap();
    dossier::attach(store, one, doc, NOW).unwrap();
    assert!(dossier::attach(store, one, 999, NOW).is_err());
    let view = dossier::view(store, one).unwrap();
    assert_eq!(view.documents.len(), 1);
    let kinds: Vec<_> = view
        .events
        .iter()
        .map(|e| (e.kind.as_str(), e.detail.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("status", "AExaminer"),
            ("status", "EnPreparation"),
            ("status", "Prete"),
            ("status", "Soumise"),
            ("attached", "CV")
        ]
    );
    vaultdocs::remove(store, doc).unwrap();
    assert!(dossier::attached(store, one).unwrap().is_empty());

    veille::advance(store, one, Status::Refusee, NOW).unwrap();
    assert_eq!(dossier::archive_closed(store, NOW + 40 * DAY).unwrap(), 0);
    dossier::set_archive_days(store, 30).unwrap();
    assert_eq!(dossier::archive_closed(store, NOW + 29 * DAY).unwrap(), 0);
    assert_eq!(dossier::archive_closed(store, NOW + 31 * DAY).unwrap(), 1);
    assert_eq!(
        veille::item(store, one, NOW).unwrap().tracked,
        Some(Status::Archivee)
    );

    // Recherche enregistrée : nouveau, modifié, disparu.
    let filters = Filters {
        keywords: vec!["stage".into()],
        ..Default::default()
    };
    let id = searches::save(store, 0, "Stages", "", &filters, NOW).unwrap();
    assert!(searches::save(store, 0, " ", "", &filters, NOW).is_err());
    let first = searches::run(store, id, NOW).unwrap();
    assert!(first.first && first.items.len() == 1 && first.new.is_empty());
    let two = veille::add_manual(
        store,
        "https://exemple.org/b",
        "Stage logistique",
        "Port",
        "",
        NOW,
    )
    .unwrap();
    store
        .c
        .execute(
            "UPDATE opportunity SET body='autre texte' WHERE id=?",
            [one],
        )
        .unwrap();
    let next = searches::run(store, id, NOW).unwrap();
    assert_eq!(
        (next.new, next.changed, next.gone.len()),
        (vec![two], vec![one], 0)
    );
    dossier::set_verdict(store, two, "dismissed", "trop loin", NOW).unwrap();
    assert!(dossier::set_verdict(store, two, "autre", "", NOW).is_err());
    let last = searches::run(store, id, NOW).unwrap();
    assert_eq!(last.gone, ["Stage logistique"]);
    assert_eq!(
        searches::find(store, &Filters::default(), NOW)
            .unwrap()
            .len(),
        1
    );

    searches::remember(store, &Filters::default(), 3, NOW).unwrap();
    searches::remember(store, &filters, 1, NOW).unwrap();
    searches::remember(store, &filters, 1, NOW).unwrap();
    assert_eq!(searches::history(store).unwrap().len(), 1);
    searches::clear_history(store).unwrap();
    assert!(searches::history(store).unwrap().is_empty());
    searches::archive(store, id, true).unwrap();
    assert!(searches::list(store).unwrap()[0].archived);
    searches::remove(store, id).unwrap();
    assert!(searches::list(store).unwrap().is_empty());
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}
