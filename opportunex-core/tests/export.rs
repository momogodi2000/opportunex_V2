use opportunex_core::{
    account::Accounts,
    export::{self, ExportError, Format, SCHEMA},
    import, veille,
};

const NOW: u64 = 1_798_502_400;

#[test]
fn x01_exports_complets_et_sans_formule() {
    let dir = std::env::temp_dir().join(format!("opx-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(dir.join("profils"))
        .create("Essai", "a@exemple.org", "une phrase assez longue")
        .unwrap();
    let out = dir.join("exports");
    let id = veille::add_manual(
        &s.store,
        "https://exemple.org/a",
        "=HYPERLINK(\"x\") Bourse, à \"saisir\"",
        "Organisme",
        "Texte de l'annonce",
        NOW,
    )
    .unwrap();
    veille::follow(&s.store, id, NOW).unwrap();
    veille::note(&s.store, id, "@relancer lundi").unwrap();
    import::keep(&s.store, "..\\..\\mon:cv.txt", b"contenu du cv", NOW).unwrap();

    assert!(matches!(
        export::selection(&s.store, &[], Format::Csv, &out, NOW),
        Err(ExportError::Empty)
    ));
    let first = export::selection(&s.store, &[id], Format::Csv, &out, NOW).unwrap();
    let text = std::fs::read_to_string(&first).unwrap();
    assert!(text.starts_with('\u{feff}'));
    assert!(
        text.contains("\"'=HYPERLINK(\"\"x\"\") Bourse, à \"\"saisir\"\"\""),
        "{text}"
    );
    assert!(text.contains("\"'@relancer lundi\""), "{text}");
    // Aucun export précédent n'est écrasé.
    let second = export::selection(&s.store, &[id], Format::Csv, &out, NOW).unwrap();
    assert_ne!(first, second);
    let json = export::selection(&s.store, &[id], Format::Json, &out, NOW).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(json).unwrap()).unwrap();
    assert_eq!(
        (value["schema"].as_str(), value["version"].as_u64()),
        (Some(SCHEMA), Some(1))
    );
    assert_eq!(value["notices"][0]["note"], "@relancer lundi");

    let folder = export::everything(&s, &out, NOW).unwrap();
    assert_ne!(folder, export::everything(&s, &out, NOW).unwrap());
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("donnees.json")).unwrap()).unwrap();
    assert_eq!(value["account"]["email"], "a@exemple.org");
    assert_eq!(value["notices"][0]["tracking"], "AExaminer");
    for key in [
        "profile",
        "sources",
        "watches",
        "watch_history",
        "alerts",
        "settings",
    ] {
        assert!(!value[key].is_null(), "{key}");
    }
    // Le nom du fichier gardé ne sort pas du dossier d'export.
    let kept = folder.join(value["cv_files"][0]["file"].as_str().unwrap());
    assert_eq!(kept.parent().unwrap(), folder.join("cv"));
    assert_eq!(std::fs::read(kept).unwrap(), b"contenu du cv");
    assert!(folder.join("annonces.csv").is_file());
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}
