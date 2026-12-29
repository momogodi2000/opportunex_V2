//! Parcours R01 à R03 : créer, rouvrir par mot de passe puis par phrase, attendre après cinq échecs.
use opportunex_core::account::{AccountError, Accounts};
use std::path::PathBuf;

const PASSWORD: &str = "une phrase longue 2026";
const NEW_PASSWORD: &str = "une autre phrase 2027";

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("opx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a01_creer_puis_rouvrir_apres_redemarrage() {
    let folder = Folder::new("a01");
    let (session, phrase) = Accounts::new(&folder.0)
        .create("  Amélie Test ", "amelie@example.org", PASSWORD)
        .unwrap();
    assert_eq!(phrase.split_whitespace().count(), 12);
    let id = session.id.clone();
    drop(session);

    let accounts = Accounts::new(&folder.0);
    let list = accounts.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Amélie Test");
    let session = accounts.unlock(&id, PASSWORD, 1_000).unwrap();
    assert_eq!(session.email, "amelie@example.org");
}

#[test]
fn a02_aucun_secret_lisible_sur_le_disque() {
    let folder = Folder::new("a02");
    let (session, phrase) = Accounts::new(&folder.0)
        .create("Paul", "paul@example.org", PASSWORD)
        .unwrap();
    let directory = folder.0.join(&session.id);
    drop(session);
    for entry in std::fs::read_dir(directory).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        for secret in [PASSWORD, phrase.as_str(), "paul@example.org"] {
            assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()));
        }
    }
}

#[test]
fn a03_secours_par_la_phrase() {
    let folder = Folder::new("a03");
    let accounts = Accounts::new(&folder.0);
    let (session, phrase) = accounts.create("Moussa", "", PASSWORD).unwrap();
    let id = session.id.clone();
    drop(session);
    drop(accounts.recover(&id, &phrase, NEW_PASSWORD, 10).unwrap());
    assert!(matches!(
        accounts.unlock(&id, PASSWORD, 20),
        Err(AccountError::Denied)
    ));
    assert!(accounts.unlock(&id, NEW_PASSWORD, 30).is_ok());
}

#[test]
fn a04_attente_conservee_apres_redemarrage() {
    let folder = Folder::new("a04");
    let (session, _) = Accounts::new(&folder.0)
        .create("Clarisse", "", PASSWORD)
        .unwrap();
    let id = session.id.clone();
    drop(session);
    for _ in 0..4 {
        assert!(matches!(
            Accounts::new(&folder.0).unlock(&id, "mauvais mot de passe", 100),
            Err(AccountError::Denied)
        ));
    }
    assert!(matches!(
        Accounts::new(&folder.0).unlock(&id, "mauvais mot de passe", 100),
        Err(AccountError::Wait(30))
    ));
    // Même le bon mot de passe attend ; une horloge reculée n'allonge pas l'attente.
    for now in [110, 0] {
        assert!(matches!(
            Accounts::new(&folder.0).unlock(&id, PASSWORD, now),
            Err(AccountError::Wait(_))
        ));
    }
    assert!(Accounts::new(&folder.0).unlock(&id, PASSWORD, 130).is_ok());
}

#[test]
fn a05_profils_isoles_et_suppression() {
    let folder = Folder::new("a05");
    let accounts = Accounts::new(&folder.0);
    let (first, _) = accounts.create("A", "", PASSWORD).unwrap();
    let (second, _) = accounts.create("B", "", NEW_PASSWORD).unwrap();
    first.store.set_setting("note", "à A seulement").unwrap();
    assert_eq!(second.store.setting("note").unwrap(), None);
    let (a, b) = (first.id.clone(), second.id.clone());
    drop((first, second));
    assert!(accounts.unlock(&a, NEW_PASSWORD, 1).is_err());
    accounts.delete(&a, PASSWORD, 2).unwrap();
    let list = accounts.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, b);
}

#[test]
fn a06_saisies_refusees_et_base_perdue() {
    let folder = Folder::new("a06");
    let accounts = Accounts::new(&folder.0);
    assert!(matches!(
        accounts.create(" ", "", PASSWORD),
        Err(AccountError::Name)
    ));
    assert!(matches!(
        accounts.create("A", "pas-une-adresse", PASSWORD),
        Err(AccountError::Email)
    ));
    assert!(matches!(
        accounts.create("A", "", "court"),
        Err(AccountError::Weak)
    ));
    assert!(matches!(
        accounts.unlock("../ailleurs", PASSWORD, 0),
        Err(AccountError::Unknown)
    ));
    let (session, _) = accounts.create("A", "", PASSWORD).unwrap();
    let id = session.id.clone();
    drop(session);
    std::fs::remove_file(folder.0.join(&id).join("donnees.db")).unwrap();
    assert!(matches!(
        accounts.unlock(&id, PASSWORD, 0),
        Err(AccountError::Corrupt)
    ));
}

/// Windows refuse de toucher un fichier ouvert : rien ne doit alors disparaître.
#[cfg(windows)]
#[test]
fn a07_suppression_refusee_tant_que_la_base_est_ouverte() {
    let folder = Folder::new("a07");
    let accounts = Accounts::new(&folder.0);
    let (session, _) = accounts.create("A", "", PASSWORD).unwrap();
    let id = session.id.clone();
    assert!(accounts.delete(&id, PASSWORD, 1).is_err());
    drop(session);
    assert!(accounts.unlock(&id, PASSWORD, 2).is_ok());
    accounts.delete(&id, PASSWORD, 3).unwrap();
    assert!(accounts.list().unwrap().is_empty());
}
