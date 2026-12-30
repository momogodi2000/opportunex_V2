use opportunex_core::{
    extract::{deadline, json_ld},
    fetch::{self, retry_delay, Cache, Cached},
    store::Store,
    vault, veille,
};

#[test]
fn l01_ne_retente_que_les_pannes_passageres() {
    assert!(retry_delay(None, None, 1).is_some());
    assert!(retry_delay(Some(503), None, 2) > retry_delay(Some(503), None, 1));
    assert_eq!(retry_delay(Some(503), None, 3), None);
    assert_eq!(retry_delay(Some(429), Some(5), 1).unwrap().as_secs(), 5);
    assert_eq!(retry_delay(Some(429), Some(3600), 1), None);
    for status in [200, 304, 403, 404, 500] {
        assert_eq!(retry_delay(Some(status), None, 1), None);
    }
}

#[test]
fn l02_lit_les_donnees_structurees_sans_rien_inventer() {
    let base = url::Url::parse("https://example.org/offres").unwrap();
    let html = r#"<html><head>
    <SCRIPT type="application/ld+json">{"@context":"https://schema.org","@graph":[
      {"@type":"JobPosting","title":"Comptable","url":"/offres/1","validThrough":"2027-02-15T23:59",
       "hiringOrganization":{"name":"ONG Test"},"jobLocation":[{"address":{"addressLocality":"Douala"}}]},
      {"@type":"EducationEvent","name":"Forum des bourses","url":"https://example.org/forum","startDate":"2027-03-01"},
      {"@type":"JobPosting","title":"Sans adresse"},
      {"@type":"Organization","name":"Pas une annonce"}]}</SCRIPT>
    <script type="application/ld+json">{ cassé </script></head></html>"#;
    let items = json_ld(html, &base);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].link, "https://example.org/offres/1");
    assert!(items[0].description.contains("ONG Test"));
    assert!(items[0].description.contains("Douala"));
    assert_eq!(
        deadline(&items[0].description).value.as_deref(),
        Some("2027-02-15")
    );
    // Le début d'un événement n'est pas une clôture.
    assert_eq!(deadline(&items[1].description).value, None);
    let one =
        r#"<script type="application/ld+json">{"@type":"Grant","name":"Subvention"}</script>"#;
    assert_eq!(json_ld(one, &base)[0].link, base.as_str());
}

#[test]
fn l03_garde_et_oublie_les_reponses() {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    let url = "https://example.org/feed";
    veille::record(&store, "Essai", url, &[], 1_800_000_000).unwrap();
    let mut cache = Cache::new();
    cache.insert(
        url.into(),
        Cached {
            etag: Some("\"a\"".into()),
            body: "<rss/>".into(),
            ..Cached::default()
        },
    );
    veille::save_cache(&store, url, &cache).unwrap();
    assert_eq!(veille::cache(&store, url).unwrap(), cache);
    let id = veille::sources(&store).unwrap()[0].id;
    veille::remove_source(&store, id).unwrap();
    assert!(veille::cache(&store, url).unwrap().is_empty());
}

#[test]
fn l05_charge_beaucoup_d_annonces_en_une_lecture() {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    let many: Vec<_> = (0..600)
        .map(|n| opportunex_core::extract::FeedItem {
            title: format!("Offre d'emploi {n}"),
            link: format!("https://example.org/{n}"),
            description: String::new(),
        })
        .collect();
    veille::record(
        &store,
        "Essai",
        "https://example.org/feed",
        &many,
        1_800_000_000,
    )
    .unwrap();
    let started = std::time::Instant::now();
    let all = veille::open_items(&store, 1_800_000_000).unwrap();
    let ids: Vec<i64> = all.iter().rev().map(|i| i.id).collect();
    let got = veille::items(&store, &ids, 1_800_000_000).unwrap();
    assert_eq!(got.iter().map(|i| i.id).collect::<Vec<_>>(), ids);
    assert!(veille::items(&store, &[0], 1_800_000_000).is_err());
    assert!(started.elapsed().as_secs() < 30);
}

/// Réseau : `cargo test -p opportunex-core --test lecture -- --ignored --nocapture`.
#[test]
#[ignore = "contacte des sites du catalogue"]
fn l04_un_flux_inchange_n_est_pas_retelecharge() {
    let feeds: Vec<&str> = include_str!("../../data/sources.tsv")
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            (f.len() == 8 && f[4] == "flux").then(|| f[5])
        })
        .take(40)
        .collect();
    let (mut kept_count, mut reused) = (0, 0);
    for url in feeds {
        let Ok((_, first, kept)) = fetch::discover_cached(url, &Cache::new()) else {
            continue;
        };
        if kept.is_empty() {
            continue;
        }
        kept_count += 1;
        let Ok((_, second, again)) = fetch::discover_cached(url, &kept) else {
            continue;
        };
        if again.values().any(|c| c.reused) {
            assert_eq!(first, second, "{url}");
            reused += 1;
        }
    }
    println!("avec validateur {kept_count} ; réutilisés {reused}");
    assert!(reused > 0);
}
