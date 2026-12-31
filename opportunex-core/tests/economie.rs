use opportunex_core::{store::Store, usage, vault};

#[test]
fn e01_compte_par_mois_et_arrete_les_lectures_automatiques() {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    let january = 1_800_000_000;
    usage::configure(&store, true, 1, january).unwrap();
    let u = usage::add(&store, 999_999, january).unwrap();
    assert!(u.saver && u.automatic_allowed());
    assert!(!usage::add(&store, 1, january).unwrap().automatic_allowed());
    // Un mois plus tard, le compteur repart et les réglages restent.
    let next = usage::load(&store, january + 40 * 86_400).unwrap();
    assert_eq!((next.bytes, next.saver, next.cap_mb), (0, true, 1));
    usage::configure(&store, false, 0, january).unwrap();
    assert!(usage::load(&store, january).unwrap().automatic_allowed());
}
