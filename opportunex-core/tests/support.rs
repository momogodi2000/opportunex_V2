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
fn s03_dons_en_francs_et_en_euros() {
    use opportunex_core::donation::{accepted, minor_units};
    assert!(accepted(200, "CM") && !accepted(199, "CM"));
    assert!(accepted(5, "FR") && !accepted(751, "FR") && !accepted(0, "FR"));
    assert!(!accepted(500, "US"));
    assert_eq!(minor_units(5, "EUR"), 500);
    assert_eq!(minor_units(5000, "XAF"), 5000);
}
