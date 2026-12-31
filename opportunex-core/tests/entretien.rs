use opportunex_core::{
    account::Accounts,
    data::Data,
    interview,
    profile::{Skill, UserProfile},
    records::{self, Record},
};

#[test]
fn t01_questions_suivent_l_annonce_et_le_profil() {
    let data = Data::load().unwrap();
    let profile = UserProfile {
        skills: vec![Skill {
            name: "Excel".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let found = interview::prepare(
        &data,
        &profile,
        "Assistant comptable",
        "",
        "Maîtrise d'Excel et de la comptabilité demandée.",
        "fr",
    );
    let text: Vec<&str> = found.iter().map(|p| p.question.as_str()).collect();
    assert!(
        text.iter().any(|q| q.contains("où vous l’avez utilisée")),
        "{text:?}"
    );
    assert!(
        text.iter().any(|q| q.contains("absente de votre profil")),
        "{text:?}"
    );
    assert!(text.iter().any(|q| q.contains("cet organisme")));
    // Sans expérience au profil, aucune question n'en suppose une.
    assert!(!text.iter().any(|q| q.contains("appris comme")));
    assert!(found.iter().all(|p| !p.hint.is_empty()));
}

#[test]
fn t02_remarques_de_clarte() {
    assert!(interview::clarity(["", "", "", ""], "fr").is_empty());
    assert_eq!(
        interview::clarity(["Stage", "", "On a rangé.", "Mieux."], "fr"),
        ["missing", "short_action", "no_figure", "collective"]
    );
    let good = "I sorted every invoice by supplier and then I checked each total against the bank.";
    assert!(interview::clarity(
        ["Internship", "Close the books", good, "2 days saved"],
        "en"
    )
    .is_empty());
    let long = "je ".repeat(301);
    assert!(interview::clarity([&long, "a", "b", "3"], "fr").contains(&"long"));
}

#[test]
fn t03_fiches_entretien_et_proposition() {
    let dir = std::env::temp_dir().join(format!("opx-entretien-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (session, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    for (kind, values) in [
        ("prep", vec![("date", "2027-01-12"), ("travel", "Taxi")]),
        ("offer", vec![("salary", "150000"), ("commute", "40")]),
    ] {
        records::save(
            &session.store,
            Record {
                kind: kind.into(),
                title: "Essai".into(),
                values: values
                    .into_iter()
                    .map(|(k, v)| (k.into(), v.into()))
                    .collect(),
                ..Default::default()
            },
            0,
        )
        .unwrap();
    }
    drop(session);
    std::fs::remove_dir_all(&dir).unwrap();
}
