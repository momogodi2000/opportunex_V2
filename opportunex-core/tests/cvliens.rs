use opportunex_core::{
    data::Data, fetch, import, links, maincv, profile::UserProfile, store::Store, vault,
};

const CV: &str = "Awa Ndi\n\nExpérience\nDéveloppeuse, ONG Test, 2023 - 2025\n\nCompétences\nJavaScript, SQL, Gestion de projet\n";

#[test]
fn c01_un_bon_cv_sert_la_recherche_sans_changer_le_profil() {
    let data = Data::load().unwrap();
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    let proposal = import::propose(&data, CV);
    assert!(maincv::good(&proposal));
    assert!(!maincv::good(&import::propose(
        &data,
        "Bonjour, voici une lettre."
    )));
    maincv::set(&store, &data, "cv.txt", CV, &proposal, 1_800_000_000).unwrap();
    let seen = maincv::search_profile(&store, UserProfile::default()).unwrap();
    assert!(seen
        .skills
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case("sql")));
    assert!(opportunex_core::profile::load(&store)
        .unwrap()
        .skills
        .is_empty());
    maincv::clear(&store).unwrap();
    assert!(maincv::get(&store).unwrap().is_none());
}

#[test]
fn c02_liens_publics() {
    assert_eq!(
        links::github_user("https://github.com/octocat/x").as_deref(),
        Some("octocat")
    );
    for bad in [
        "https://evil.com/octocat",
        "https://github.com/",
        "https://github.com/a b",
        "octocat",
    ] {
        assert_eq!(links::github_user(bad), None, "{bad}");
    }
    let data = Data::load().unwrap();
    let mut found = vec![];
    links::suggest(
        &data,
        &UserProfile::default(),
        "https://api.github.com/users/x/repos",
        r#"[{"language":"Rust","fork":false,"topics":["tauri"]},{"language":"Go","fork":true}]"#,
        &mut found,
    );
    let names: Vec<_> = found.iter().map(|s| s.skill.as_str()).collect();
    assert_eq!(names, ["Rust", "tauri"]);
}

/// Réseau : `cargo test -p opportunex-core --test cvliens -- --ignored`.
#[test]
#[ignore = "contacte GitHub"]
fn c03_lit_l_api_publique_de_github() {
    let body = fetch::page("https://api.github.com/users/rust-lang/repos?per_page=30").unwrap();
    let mut found = vec![];
    links::suggest(
        &Data::load().unwrap(),
        &UserProfile::default(),
        "https://api.github.com/users/rust-lang/repos",
        &body,
        &mut found,
    );
    assert!(found.iter().any(|s| s.skill == "Rust"), "{found:?}");
}

#[test]
fn c04_la_cle_est_effacee_du_fichier_sans_toucher_au_reste() {
    let text = "# note\nANTHROPIC_API_KEY=sk-essai\n export ANTHROPIC_API_KEY = autre\nOLLAMA_MODEL=llama\n";
    let clean = opportunex_core::ai::without(text, "ANTHROPIC_API_KEY");
    assert!(!clean.contains("sk-essai") && !clean.contains("autre"));
    assert!(clean.contains("# note") && clean.contains("OLLAMA_MODEL=llama"));
    assert!(!opportunex_core::ai::parse_env(&clean).contains_key("ANTHROPIC_API_KEY"));
}
