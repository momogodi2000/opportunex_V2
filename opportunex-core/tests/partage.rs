use opportunex_core::{
    data::Data, profile::UserProfile, score, share, store::Store, vault, veille,
};

const NOW: u64 = 1_800_000_000;

fn store() -> Store {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    Store::open(":memory:", &key).unwrap()
}

#[test]
fn p01_une_annonce_passe_d_un_appareil_a_l_autre() {
    let (a, b) = (store(), store());
    let id = veille::add_manual(
        &a,
        "https://example.org/avis",
        "Bourse de master",
        "Fondation",
        "Dossier à déposer.",
        NOW,
    )
    .unwrap();
    veille::keep_deadline(&a, id, "2027-06-30", NOW).unwrap();
    let file = share::write(&veille::item(&a, id, NOW).unwrap());
    let copy = veille::item(&b, share::read(&b, &file, NOW).unwrap(), NOW).unwrap();
    assert_eq!(copy.title, "Bourse de master");
    assert_eq!(copy.deadline.as_deref(), Some("2027-06-30"));
}

#[test]
fn p02_un_fichier_inconnu_ou_une_adresse_privee_sont_refuses() {
    let s = store();
    assert!(share::read(&s, "{}", NOW).is_err());
    let bad = r#"{"format":"opportunex-annonce-1","url":"http://127.0.0.1/x","title":"t","organisation":"","body":""}"#;
    assert!(share::read(&s, bad, NOW).is_err());
    assert!(share::read(&s, &"x".repeat(200_000), NOW).is_err());
}

#[test]
fn p03_les_poids_choisis_changent_le_score() {
    let s = store();
    assert_eq!(veille::weights(&s).unwrap(), score::WEIGHTS);
    let id = veille::add_manual(
        &s,
        "https://example.org/poste",
        "Emploi au Cameroun",
        "",
        "Master exigé.",
        NOW,
    )
    .unwrap();
    let item = veille::item(&s, id, NOW).unwrap();
    let who = UserProfile {
        country: "Cameroun".into(),
        ..Default::default()
    };
    let data = Data::load().unwrap();
    let before = veille::evaluate_for(&s, &data, &who, &item, NOW)
        .unwrap()
        .score;
    veille::set_weights(&s, [0, 0, 0, 100, 0, 0]).unwrap();
    let after = veille::evaluate_for(&s, &data, &who, &item, NOW).unwrap();
    assert_eq!(after.score, 100);
    assert!(before < after.score);
    assert!(veille::set_weights(&s, [0; 6]).is_err());
    assert!(veille::set_weights(&s, [101, 0, 0, 0, 0, 0]).is_err());
}
