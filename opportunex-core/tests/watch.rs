//! Essais avec des textes fabriqués pour le test seulement.
use opportunex_core::{
    account::Accounts,
    data::Data,
    extract::FeedItem,
    profile::UserProfile,
    tracking::Status,
    veille,
    watch::{self, Settings, Watch},
};

const NOW: u64 = 1_798_502_400; // 2026-12-29
const DAY: u64 = 86_400;
const FEED: &str = "https://exemple.org/feed";

fn item(path: &str, title: &str, text: &str) -> FeedItem {
    FeedItem {
        title: title.into(),
        link: format!("https://exemple.org/{path}"),
        description: text.into(),
    }
}

#[test]
fn w01_veille_rappels_modifications_et_pannes() {
    let dir = std::env::temp_dir().join(format!("opx-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;
    let data = Data::load().unwrap();
    let profile = UserProfile::default();

    veille::record(
        store,
        "Source",
        FEED,
        &[item("vieux", "Bourse ancienne", "")],
        NOW - DAY,
    )
    .unwrap();
    let rule = Watch {
        name: " Bourses ".into(),
        category: Some("bourse".into()),
        every_hours: 24,
        ..Default::default()
    };
    assert!(watch::save(
        store,
        Watch {
            every_hours: 0,
            ..rule.clone()
        },
        NOW
    )
    .is_err());
    let id = watch::save(store, rule, NOW).unwrap();
    let due = watch::due(store, NOW).unwrap();
    assert_eq!((due.len(), due[0].name.as_str()), (1, "Bourses"));
    assert_eq!(watch::sources_to_read(store, &due, NOW).unwrap().len(), 1);
    assert!(watch::sources_to_read(store, &due, NOW - DAY + 60)
        .unwrap()
        .is_empty());

    let fresh = [
        item(
            "a",
            "Bourse de master",
            "Date limite de dépôt : 8 janvier 2027.",
        ),
        item("b", "Stage à Douala", ""),
    ];
    veille::record(store, "Source", FEED, &fresh, NOW).unwrap();
    assert_eq!(
        watch::finish(store, &data, &profile, &due[0], (1, 0), NOW).unwrap(),
        1
    );
    assert_eq!(
        watch::finish(store, &data, &profile, &due[0], (1, 0), NOW).unwrap(),
        0
    );
    assert!(watch::due(store, NOW + DAY - 1).unwrap().is_empty());
    assert_eq!(watch::due(store, NOW + DAY).unwrap().len(), 1);
    watch::set_active(store, id, false, NOW).unwrap();
    assert!(watch::due(store, NOW + 10 * DAY).unwrap().is_empty());
    assert_eq!(watch::history(store).unwrap().len(), 2);

    let new = watch::take_unnotified(store).unwrap();
    assert_eq!((new.len(), new[0].kind.as_str()), (1, "new"));
    assert!(watch::take_unnotified(store).unwrap().is_empty());
    let notice = new[0].opportunity_id.unwrap();

    // 10 jours restants : palier J-14, une seule fois ; puis J-3.
    veille::follow(store, notice, NOW).unwrap();
    assert_eq!(watch::reminders(store, NOW).unwrap(), 1);
    assert_eq!(watch::reminders(store, NOW + DAY).unwrap(), 0);
    assert_eq!(watch::reminders(store, NOW + 7 * DAY).unwrap(), 1);
    // Une fois envoyée, plus de rappel.
    for to in [Status::EnPreparation, Status::Prete, Status::Soumise] {
        veille::advance(store, notice, to, NOW).unwrap();
    }
    assert_eq!(watch::reminders(store, NOW + 9 * DAY).unwrap(), 0);

    let moved = [item(
        "a",
        "Bourse de master",
        "Date limite de dépôt : 20 janvier 2027.",
    )];
    veille::record(store, "Source", FEED, &moved, NOW).unwrap();
    assert_eq!(
        veille::item(store, notice, NOW)
            .unwrap()
            .deadline
            .as_deref(),
        Some("2027-01-20")
    );
    assert_eq!(
        watch::take_unnotified(store)
            .unwrap()
            .iter()
            .filter(|a| a.kind == "changed")
            .count(),
        1
    );
    assert_eq!(store.search("janvier", 10).unwrap().len(), 1);

    let source = veille::sources(store).unwrap().remove(0);
    for _ in 0..2 {
        watch::source_result(store, &source, false, NOW).unwrap();
    }
    assert!(watch::take_unnotified(store).unwrap().is_empty());
    watch::source_result(store, &source, false, NOW).unwrap();
    watch::source_result(store, &source, false, NOW).unwrap();
    assert_eq!(watch::take_unnotified(store).unwrap()[0].kind, "source");

    assert!(watch::unseen(store).unwrap() > 0);
    watch::mark_seen(store).unwrap();
    assert_eq!(watch::unseen(store).unwrap(), 0);

    let off = Settings {
        reminders: vec![],
        notifications: false,
        lang: "en".into(),
    };
    watch::save_settings(store, off.clone()).unwrap();
    assert_eq!(watch::settings(store).unwrap(), off);
    assert!(watch::save_settings(
        store,
        Settings {
            reminders: vec![0],
            ..off
        }
    )
    .is_err());

    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}
