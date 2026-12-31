//! Essais avec des textes fabriqués pour le test seulement ; l'application n'en contient aucun.
use opportunex_core::{
    account::Accounts,
    data::Data,
    extract::rss,
    fetch,
    profile::UserProfile,
    query::interpret,
    tracking::Status,
    veille::{self, VeilleError},
};

const NOW: u64 = 1_798_502_400; // 2026-12-29
const FEED: &str = r#"<?xml version="1.0"?><rss><channel>
<item><title>Bourse de master au Canada</title><link>https://exemple.org/a?utm_source=x</link>
<description><![CDATA[<p>Date limite de dépôt : 31 mars 2027.</p>]]></description></item>
<item><title>Stage développeur à Douala, Cameroun</title><link>https://exemple.org/b</link>
<description>Clôture des candidatures le 2 janvier 2020.</description></item>
</channel></rss>"#;

#[test]
fn v01_dates() {
    assert_eq!(veille::date(0), "1970-01-01");
    assert_eq!(veille::date(NOW), "2026-12-29");
    assert_eq!(veille::date(1_709_164_800), "2024-02-29");
}

#[test]
fn v02_flux_recherche_suivi() {
    let dir = std::env::temp_dir().join(format!("opx-veille-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;
    let items = rss(FEED).unwrap();
    let url = "https://exemple.org/feed";
    assert_eq!(
        veille::record(store, "Source d'essai", url, &items, NOW).unwrap(),
        2
    );
    assert_eq!(
        veille::record(store, "Source d'essai", url, &items, NOW).unwrap(),
        0
    );
    assert_eq!(veille::sources(store).unwrap().len(), 1);

    let found = veille::search(store, &interpret("bourse master au Canada"), NOW).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].url, "https://exemple.org/a");
    assert_eq!(found[0].deadline.as_deref(), Some("2027-03-31"));
    assert_eq!(found[0].days_left, Some(92));
    assert!(!found[0].body.contains('<'));
    let old = veille::search(store, &interpret("stage Cameroun"), NOW).unwrap();
    assert!(old[0].expired);

    let data = Data::load().unwrap();
    let m = veille::evaluate(&data, &UserProfile::default(), &old[0], NOW);
    assert_eq!(m.score, 0, "une annonce expirée ne vaut rien");

    let id = found[0].id;
    veille::follow(store, id, NOW).unwrap();
    assert!(matches!(
        veille::advance(store, id, Status::Soumise, NOW),
        Err(VeilleError::Step)
    ));
    veille::advance(store, id, Status::EnPreparation, NOW).unwrap();
    veille::note(store, id, "préparer le relevé").unwrap();
    let t = veille::tracked(store, NOW).unwrap();
    assert_eq!(t[0].item.tracked, Some(Status::EnPreparation));
    assert_eq!(t[0].note, "préparer le relevé");
    assert!(t[0].next.contains(&Status::Prete));

    assert!(veille::add_manual(store, "http://127.0.0.1/x", "Titre", "", "", NOW).is_err());
    let manual =
        veille::add_manual(store, "https://exemple.org/c", "Concours", "", "", NOW).unwrap();
    assert_eq!(veille::item(store, manual, NOW).unwrap().deadline, None);

    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn v06_entites_et_critere_non_publie() {
    assert_eq!(
        veille::plain("<p>Fin&#46;&#x2e; &#8217; &#zz; A&amp;B</p>"),
        "Fin.. ’ &#zz; A&B"
    );
    let p = opportunex_core::score::Profile {
        goals: vec!["emploi".into()],
        ..Default::default()
    };
    let m = opportunex_core::score::compare(&p, &Default::default());
    assert!(m
        .lines
        .iter()
        .all(|l| l.criterion != "Objectifs" || l.percent.is_none()));
}

#[test]
fn v03_atom_et_liens_de_flux() {
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>Appel</title>
<link rel="self" href="https://exemple.org/self"/><link href="https://exemple.org/appel"/>
<summary>Texte</summary></entry></feed>"#;
    let items = rss(atom).unwrap();
    assert_eq!(items[0].link, "https://exemple.org/appel");
    let base = url::Url::parse("https://exemple.org/page").unwrap();
    let html = r#"<head><link rel="alternate" type="application/rss+xml" href="/feed/">
<link rel="alternate" type="application/rss+xml" href="/comments/feed/">
<link rel="alternate" type="application/rss+xml" href="http://192.168.0.1/feed"></head>"#;
    let links = fetch::feed_links(&base, html);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].as_str(), "https://exemple.org/feed/");
}

#[test]
fn v04_adresses_internes_refusees_avant_tout_acces() {
    for bad in [
        "http://127.0.0.1/",
        "file:///etc/passwd",
        "http://localhost/feed",
    ] {
        assert_eq!(fetch::discover(bad).unwrap_err().code(), "address");
    }
    // Un nom public en apparence mais qui désigne la machine locale est arrêté au DNS.
    assert_eq!(
        fetch::discover("http://127.0.0.1.nip.io/")
            .unwrap_err()
            .code(),
        "unreachable"
    );
}

/// Lecture d'un vrai flux public ; lancé à la demande : `cargo test -- --ignored`.
#[test]
#[ignore = "accès au réseau"]
fn v05_vrai_flux() {
    let address = std::env::var("OPX_FEED").expect("OPX_FEED");
    let (feed, items) = fetch::discover(&address).unwrap();
    println!(
        "{feed} : {} annonces ; première : {}",
        items.len(),
        items[0].title
    );
}

#[test]
fn v99_des_milliers_d_annonces_restent_rapides() {
    use opportunex_core::{account::Accounts, query::Filters, veille};
    let dir = std::env::temp_dir().join(format!("opx-masse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let body = "Offre d'emploi au Cameroun. Licence demandée, maîtrise d'Excel. ".repeat(10);
    s.store.c.execute_batch("BEGIN").unwrap();
    for n in 0..3000 {
        veille::add_manual(
            &s.store,
            &format!("https://example.org/{n}"),
            &format!("Recrutement d'un assistant {n}"),
            "Essai",
            &body,
            1_798_502_400,
        )
        .unwrap();
    }
    s.store.c.execute_batch("COMMIT").unwrap();
    let start = std::time::Instant::now();
    let all = veille::search(&s.store, &Filters::default(), 1_798_502_400).unwrap();
    assert_eq!(all.len(), 200);
    for i in all.iter().take(20) {
        veille::item(&s.store, i.id, 1_798_502_400).unwrap();
    }
    let spent = start.elapsed();
    // Large marge pour une machine lente en version de développement.
    assert!(spent.as_secs() < 20, "{spent:?}");
    println!("recherche et 20 fiches sur 3000 annonces : {spent:?}");
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}
