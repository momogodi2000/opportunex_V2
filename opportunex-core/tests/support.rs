use opportunex_core::{diagnostics, store::Store, summary, vault, veille};

#[test]
fn s01_le_resume_reprend_des_phrases_du_texte() {
    assert!(summary::summarize("Annonce courte.").is_empty());
    let filler = "La fondation poursuit son action auprès des communautés depuis longtemps. ";
    let body = format!(
        "La Fondation lance un programme de bourses de master. {} La date limite est le 30 juin 2027. {} Le dossier comprend un passeport et un CV.",
        filler.repeat(6),
        filler.repeat(4)
    );
    let lines = summary::summarize(&body);
    assert!(lines.len() <= 5 && lines.iter().all(|l| body.contains(l.as_str())));
    assert!(lines[0].starts_with("La Fondation lance"));
    assert!(lines.iter().any(|l| l.contains("date limite")));
    assert!(lines.iter().any(|l| l.contains("passeport")));
}

#[test]
fn s02_le_rapport_technique_ne_contient_pas_les_contenus() {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    veille::add_manual(
        &store,
        "https://example.org/a",
        "Titre confidentiel",
        "Organisme secret",
        "Texte privé",
        1_800_000_000,
    )
    .unwrap();
    let report = diagnostics::report(&store, "4.0.0", "windows x86_64", 1_800_000_000).unwrap();
    assert!(report.contains("Annonces ouvertes : 1") && report.contains("4.0.0"));
    for secret in ["confidentiel", "secret", "privé", "example.org/a"] {
        assert!(!report.contains(secret), "{secret}");
    }
}

#[test]
fn s03_l_historique_des_dons_reste_lisible() {
    use opportunex_core::donation::{list, State};
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    // Ligne écrite par une version précédente.
    store
        .c
        .execute(
            "INSERT INTO gift(id,amount,country,state,created_at,receipt) VALUES('a',500,'CM','recu',1,?1)",
            [r#"{"donation":"a","amount":500,"currency":"XAF","paid_at":2,"beneficiary":"ETS"}"#],
        )
        .unwrap();
    let gifts = list(&store).unwrap();
    assert_eq!(
        (gifts.len(), gifts[0].currency, gifts[0].state),
        (1, "XAF", State::Recu)
    );
    assert_eq!(gifts[0].receipt.as_ref().unwrap().beneficiary, "ETS");
}
