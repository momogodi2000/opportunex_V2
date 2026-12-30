//! Annonces inventées pour l'essai seulement.
use opportunex_core::{
    account::Accounts, data::Data, insight, profile::UserProfile, records, vaultdocs, veille,
};

const NOW: u64 = 1_798_502_400;
const BODY: &str = "Les candidats doivent être titulaires d'une licence. Âge : 30 ans au plus.\n\
Une allocation de 150 000 FCFA est versée chaque mois.\n\
Pièces à fournir : curriculum vitae, lettre de motivation et copie du passeport.\n\
Envoyez votre dossier à stages@exemple.org.\n\
Date limite de dépôt : 20 janvier 2027.";

#[test]
fn a01_analyse_comparaison_statistiques() {
    let a = insight::analyze("Stage", BODY);
    assert_eq!(a.deadline.as_deref(), Some("2027-01-20"));
    assert!(a.eligibility[0].contains("licence"));
    assert!(a.benefits[0].contains("150 000 FCFA"));
    let pieces: Vec<_> = a.documents.iter().map(|d| d.category).collect();
    assert_eq!(pieces, ["cv", "letter", "identity"]);
    assert_eq!(a.contacts, ["stages@exemple.org"]);
    assert!(a.missing.is_empty(), "{:?}", a.missing);
    let empty = insight::analyze("Annonce", "Un message sans précision. Stage à pourvoir.");
    assert!(
        empty.eligibility.is_empty() && empty.missing.len() == 6,
        "{empty:?}"
    );

    let dir = std::env::temp_dir().join(format!("opx-analyse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;
    let data = Data::load().unwrap();
    let one = veille::add_manual(
        store,
        "https://exemple.org/a",
        "Stage comptable",
        "Cabinet",
        BODY,
        NOW,
    )
    .unwrap();
    let two =
        veille::add_manual(store, "https://exemple.org/b", "Bourse", "Cabinet", "", NOW).unwrap();

    let held = |store| {
        insight::checklist(store, &a, NOW)
            .unwrap()
            .iter()
            .filter(|p| p.held)
            .count()
    };
    assert_eq!(held(store), 0);
    vaultdocs::add(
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
    vaultdocs::add(
        store,
        vaultdocs::New {
            title: "Passeport",
            category: "identity",
            file_name: "p.pdf",
            expires: Some("2026-01-01"),
            content: b"x",
            text: "",
        },
        NOW,
    )
    .unwrap();
    // Le passeport expiré ne compte pas.
    assert_eq!(held(store), 1);

    let titles = vec![
        "Préparer : CV".to_string(),
        "Préparer : passeport".to_string(),
    ];
    assert_eq!(
        insight::plan_documents(store, one, &titles, NOW).unwrap(),
        2
    );
    assert_eq!(
        insight::plan_documents(store, one, &titles, NOW).unwrap(),
        0
    );
    assert_eq!(
        records::list(store, "task", "").unwrap()[0].get("due"),
        "2027-01-20"
    );

    let profile = UserProfile::default();
    assert!(insight::compare(store, &data, &profile, &[one], NOW).is_err());
    let columns = insight::compare(store, &data, &profile, &[one, two], NOW).unwrap();
    assert_eq!(columns.len(), 2);
    let first = columns.iter().find(|c| c.id == one).unwrap();
    assert_eq!((first.documents_needed, first.documents_held), (3, 1));

    veille::follow(store, one, NOW).unwrap();
    let stats = insight::stats(store, NOW).unwrap();
    assert_eq!(
        (stats.notices, stats.open_notices, stats.closing_30_days),
        (2, 2, 1)
    );
    assert_eq!(stats.by_organisation, [("Cabinet".to_string(), 2)]);
    assert_eq!(stats.success_percent, None);
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a02_lettres_sans_invention() {
    use opportunex_core::letters::{self, Target};
    let mut profile = UserProfile::default();
    let empty = letters::draft("job", "fr", &profile, "Essai", None).unwrap();
    assert!(empty.contains("[vos études ou diplômes]") && empty.contains("[intitulé de l’offre]"));
    assert!(letters::draft("poeme", "fr", &profile, "Essai", None).is_none());
    profile.name = "Personne Essai".into();
    for kind in letters::TYPES {
        for lang in ["fr", "en"] {
            let text = letters::draft(
                kind,
                lang,
                &profile,
                "x",
                Some(Target {
                    title: "Poste A",
                    organisation: "Cabinet B",
                }),
            )
            .unwrap();
            assert!(
                text.contains("Poste A")
                    && text.contains("Cabinet B")
                    && text.contains("Personne Essai"),
                "{kind} {lang}"
            );
        }
    }
    let data = Data::load().unwrap();
    assert!(!data
        .skills_in("son dispositif de collecte")
        .contains(&"Son".to_string()));
}
