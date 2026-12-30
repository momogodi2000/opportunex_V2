use opportunex_core::{account::Accounts, backup::Plan, extract::FeedItem, security, veille};

const NOW: u64 = 1_798_502_400; // 2026-12-29
const DAY: u64 = 86_400;

#[test]
fn p02_etat_de_protection_et_journal_des_lectures() {
    let dir = std::env::temp_dir().join(format!("opx-protection-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let store = &s.store;

    let weak = |lock| {
        security::status(store, lock, NOW)
            .unwrap()
            .into_iter()
            .filter(|c| !c.ok)
            .map(|c| c.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(weak(60), ["lock", "backup", "schedule"]);
    let mut plan = Plan::load(store).unwrap();
    plan.every_days = 7;
    plan.last_at = NOW - 3 * DAY;
    plan.save(store).unwrap();
    assert!(weak(5).is_empty());
    plan.last_at = NOW - 31 * DAY;
    plan.save(store).unwrap();
    assert_eq!(weak(5), ["backup"]);

    let item = FeedItem {
        title: "Bourse de master".into(),
        link: "https://exemple.org/bourse".into(),
        description: "Ouverte.".into(),
    };
    let url = "https://exemple.org/feed";
    veille::record(store, "Exemple", url, &[item], NOW).unwrap();
    let id = veille::sources(store).unwrap()[0].id;
    veille::record_failure(store, id, "unreachable", NOW + DAY).unwrap();
    veille::timing(store, url, 420).unwrap();
    let source = &veille::sources(store).unwrap()[0];
    assert_eq!((source.reads, source.read_ok), (2, 1));
    let log = veille::readings(store, id).unwrap();
    assert_eq!(
        (log[0].code.as_deref(), log[0].ms, log[1].found),
        (Some("unreachable"), Some(420), 1)
    );
    for n in 0..40 {
        veille::record(store, "Exemple", url, &[], NOW + 2 * DAY + n).unwrap();
    }
    assert_eq!(veille::sources(store).unwrap()[0].reads, 30);
    veille::remove_source(store, id).unwrap();
    assert!(veille::readings(store, id).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
