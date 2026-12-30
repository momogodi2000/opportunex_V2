use opportunex_core::{
    autopilot, data::Data, extract::FeedItem, profile::UserProfile, store::Store, vault, watch,
};

const NOW: u64 = 1_800_000_000;

/// Base chiffrée en mémoire.
fn memory() -> Store {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    Store::open(":memory:", &key).unwrap()
}

fn profile(goals: &[&str]) -> UserProfile {
    UserProfile {
        country: "Cameroun".into(),
        goals: goals.iter().map(|g| g.to_string()).collect(),
        ..UserProfile::default()
    }
}

fn item(n: u32, title: &str) -> FeedItem {
    FeedItem {
        title: title.into(),
        link: format!("https://example.org/{n}"),
        description: String::new(),
    }
}

#[test]
fn a01_choisit_les_flux_utiles_au_profil_puis_tourne() {
    let data = Data::load().unwrap();
    let store = memory();
    let mut auto = autopilot::load(&store).unwrap();
    assert!(!auto.enabled, "éteinte par défaut");
    let who = profile(&["emploi"]);
    let first = autopilot::plan(&data, &who, &auto, NOW);
    assert_eq!(first.len(), autopilot::PER_RUN);
    assert!(first.iter().all(|s| s.access == "flux"
        && ["emploi", "volontariat", "presse"].contains(&s.category.as_str())));
    // Le deuxième passage commence par d'autres flux.
    for s in &first {
        autopilot::record(&store, s, Err("unreachable"), NOW).unwrap();
    }
    auto = autopilot::load(&store).unwrap();
    let second = autopilot::plan(&data, &who, &auto, NOW + 7200);
    assert!(!second.is_empty());
    assert!(
        second.iter().all(|s| !first.iter().any(|f| f.url == s.url))
            || second.len() < autopilot::PER_RUN
    );
    autopilot::exclude(&store, &second[0].url).unwrap();
    let auto = autopilot::load(&store).unwrap();
    assert!(autopilot::plan(&data, &who, &auto, NOW + 7200)
        .iter()
        .all(|s| s.url != second[0].url));
}

#[test]
fn a02_signale_seulement_ce_qui_repond_aux_objectifs() {
    let data = Data::load().unwrap();
    let store = memory();
    autopilot::configure(&store, true, 24, 0, NOW).unwrap();
    assert!(autopilot::configure(&store, true, 1, 0, NOW).is_err());
    let mut press = data
        .sources
        .iter()
        .find(|s| s.access == "flux")
        .unwrap()
        .clone();
    press.category = "presse".into();
    let items = vec![
        item(1, "Bourse de master 2027"),
        item(2, "Offre d'emploi : comptable"),
        item(
            3,
            "Emploi des femmes : la loi de finances mise sur les diplômées",
        ),
    ];
    autopilot::record(&store, &press, Ok((press.url.clone(), items)), NOW).unwrap();
    let who = profile(&["bourse"]);
    let kept = autopilot::matches(&store, &data, &who, NOW).unwrap();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].item.title.starts_with("Bourse"));
    assert_eq!(
        autopilot::finish(&store, &data, &who, (1, 0), NOW, NOW).unwrap(),
        1
    );
    assert_eq!(
        autopilot::finish(&store, &data, &who, (1, 0), NOW, NOW).unwrap(),
        0
    );
    assert_eq!(watch::alerts(&store).unwrap()[0].kind, "auto");
    // La presse sans rapport avec une opportunité n'est pas gardée.
    assert_eq!(
        autopilot::matches(&store, &data, &profile(&[]), NOW)
            .unwrap()
            .len(),
        2
    );
}
