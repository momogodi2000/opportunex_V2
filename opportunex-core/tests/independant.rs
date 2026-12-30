use opportunex_core::{
    account::Accounts,
    data::Data,
    freelance,
    records::{self, Record},
};

const NOW: u64 = 1_798_502_400; // 2026-12-29

#[test]
fn f01_prix_missions_et_alertes() {
    let p = freelance::price(10.0, 5_000.0, 2_500.0, 10.0).unwrap();
    assert_eq!(
        (p.work, p.expenses, p.tax, p.total),
        (50_000.0, 2_500.0, 5_250.0, 57_750.0)
    );
    assert!(freelance::price(-1.0, 1.0, 0.0, 0.0).is_none());
    assert!(freelance::price(1.0, f64::NAN, 0.0, 0.0).is_none());
    assert!(freelance::price(1.0, 1.0, 0.0, 101.0).is_none());

    let data = Data::load().unwrap();
    let bad = freelance::check(&data, "Commencez par un essai non payé de deux semaines.");
    assert!(bad.unpaid);
    let fee = freelance::check(
        &data,
        "Versez 5 000 FCFA de frais d'inscription par Orange Money.",
    );
    assert!(!fee.unpaid && !fee.risk.signals.is_empty());
    assert!(!freelance::check(&data, "Mission payée à la livraison.").unpaid);

    let dir = std::env::temp_dir().join(format!("opx-libre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let mut mission = Record {
        kind: "mission".into(),
        title: "Site vitrine".into(),
        ..Default::default()
    };
    mission.values.insert("due".into(), "2027-01-10".into());
    mission.values.insert("stage".into(), "active".into());
    mission.id = records::save(&s.store, mission.clone(), NOW).unwrap();
    let dated = || records::agenda(&s.store, "2027-01-01", "2027-01-31", NOW).unwrap();
    assert_eq!(dated()[0].kind, "mission");
    mission.values.insert("stage".into(), "delivered".into());
    records::save(&s.store, mission, NOW).unwrap();
    assert!(dated().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
