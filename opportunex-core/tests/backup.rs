use opportunex_core::{
    account::{AccountError, Accounts},
    backup::{rotate, Plan, Secret},
};

const NOW: u64 = 1_798_502_400;
const PASSWORD: &str = "une phrase assez longue";

#[test]
fn b01_sauvegarde_restauration_et_rotation() {
    let dir = std::env::temp_dir().join(format!("opx-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (profiles, folder) = (dir.join("profils"), dir.join("sauvegardes"));
    let accounts = Accounts::new(&profiles);
    let (session, phrase) = accounts.create("Essai", "a@exemple.org", PASSWORD).unwrap();
    session
        .store
        .add(
            "https://exemple.org/a",
            "Annonce à garder",
            "Source",
            "corps",
            None,
            1,
        )
        .unwrap();

    let file = accounts.backup(&session, &folder, NOW).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    // Rien en clair : ni la base ni le contenu.
    for clear in [&b"SQLite format 3"[..], b"Annonce", b"a@exemple.org"] {
        assert!(!bytes.windows(clear.len()).any(|w| w == clear));
    }
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert_eq!(accounts.list().unwrap().len(), 1);

    assert!(matches!(
        accounts.restore(&bytes, Secret::Password("un autre mot de passe")),
        Err(AccountError::Denied)
    ));
    let mut damaged = bytes.clone();
    *damaged.last_mut().unwrap() ^= 1;
    for broken in [&damaged[..], &bytes[..bytes.len() - 100], b"n'importe quoi"] {
        assert!(matches!(
            accounts.restore(broken, Secret::Password(PASSWORD)),
            Err(AccountError::Corrupt)
        ));
    }
    assert_eq!(accounts.list().unwrap().len(), 1);

    let restored = accounts
        .restore(&bytes, Secret::Password(PASSWORD))
        .unwrap();
    assert_eq!(
        (restored.name.as_str(), restored.email.as_str()),
        ("Essai (2)", "a@exemple.org")
    );
    assert_eq!(restored.store.search("garder", 5).unwrap().len(), 1);
    assert_ne!(restored.id, session.id);

    let again = accounts
        .restore(
            &bytes,
            Secret::Phrase {
                phrase: &phrase,
                new_password: "un tout nouveau secret",
            },
        )
        .unwrap();
    let id = again.id.clone();
    drop(again);
    assert!(accounts.unlock(&id, "un tout nouveau secret", NOW).is_ok());

    // La rotation ne supprime que les sauvegardes de ce profil.
    let other = folder.join("Opportunex-mes-notes.opxbackup");
    std::fs::write(&other, "à moi").unwrap();
    for day in 1..4 {
        accounts
            .backup(&session, &folder, NOW + day * 86_400)
            .unwrap();
    }
    rotate(&folder, &session.id, 2).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 3);
    assert!(other.exists() && !file.exists());

    let mut plan = Plan::load(&session.store).unwrap();
    assert!(!plan.due(NOW) && plan.keep == 5);
    plan.every_days = 7;
    plan.last_at = NOW;
    assert!(!plan.due(NOW + 6 * 86_400) && plan.due(NOW + 7 * 86_400));
    drop((session, restored));
    std::fs::remove_dir_all(dir).unwrap();
}
