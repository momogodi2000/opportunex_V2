//! Profils locaux isolés : création, déverrouillage, secours et attente après échecs.
//!
//! Chaque profil a son dossier : `profil.json` (nom affiché, en-tête du coffre,
//! compteur d'échecs) et `donnees.db`, chiffrée. Le courriel reste dans la base.
use crate::{
    store::Store,
    vault::{self, Header, Key, VaultError},
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PROFILE: &str = "profil.json";
pub(crate) const DATABASE: &str = "donnees.db";

#[derive(Debug, thiserror::Error)]
pub enum AccountError {
    #[error("nom manquant ou trop long")]
    Name,
    #[error("adresse électronique invalide")]
    Email,
    #[error("mot de passe trop court")]
    Weak,
    #[error("mot de passe ou phrase incorrects")]
    Denied,
    #[error("trop d'essais : attendre {0} secondes")]
    Wait(u64),
    #[error("profil introuvable")]
    Unknown,
    #[error("profil illisible ou endommagé")]
    Corrupt,
    #[error("erreur d'accès au disque : {0}")]
    Io(#[from] std::io::Error),
    #[error("erreur de la base : {0}")]
    Database(#[from] rusqlite::Error),
}
impl AccountError {
    /// Code stable, traduit par l'interface.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Email => "email",
            Self::Weak => "weak",
            Self::Denied => "denied",
            Self::Wait(_) => "wait",
            Self::Unknown => "unknown",
            Self::Corrupt => "corrupt",
            Self::Io(_) => "disk",
            Self::Database(_) => "database",
        }
    }
}
impl From<VaultError> for AccountError {
    fn from(e: VaultError) -> Self {
        match e {
            VaultError::Weak => Self::Weak,
            VaultError::Denied => Self::Denied,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ProfileFile {
    pub(crate) name: String,
    pub(crate) vault: Header,
    pub(crate) failures: u32,
    pub(crate) blocked_until: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub id: String,
    pub name: String,
}

/// Profil ouvert. La clé est effacée de la mémoire quand la session est détruite.
pub struct Session {
    pub id: String,
    pub name: String,
    pub email: String,
    pub store: Store,
    pub key: Key,
}

pub struct Accounts {
    root: PathBuf,
}

impl Accounts {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Accounts { root: root.into() }
    }

    pub fn list(&self) -> Result<Vec<Summary>, AccountError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        let mut out = vec![];
        for entry in entries {
            let id = entry?.file_name().to_string_lossy().into_owned();
            // Un profil endommagé ne doit pas masquer les autres.
            if let Ok(profile) = self.read(&id) {
                out.push(Summary {
                    id,
                    name: profile.name,
                });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    /// Renvoie la session et la phrase de 12 mots, montrée une seule fois.
    pub fn create(
        &self,
        name: &str,
        email: &str,
        password: &str,
    ) -> Result<(Session, String), AccountError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(AccountError::Name);
        }
        // Le courriel est facultatif : on peut chercher sans adresse (EF-22.06).
        let email = email.trim();
        if !email.is_empty() && !plausible_email(email) {
            return Err(AccountError::Email);
        }
        let (header, key, phrase) = vault::create(password)?;
        let mut bytes = [0u8; 16];
        OsRng.fill_bytes(&mut bytes);
        let id = hex::encode(bytes);
        // Préparé à côté puis renommé : une coupure ne laisse pas de demi-profil.
        let draft = self.root.join(format!("{id}.tmp"));
        fs::create_dir_all(&draft)?;
        let built = (|| -> Result<(), AccountError> {
            let store = Store::open(&path_text(&draft.join(DATABASE))?, &key)?;
            store.set_setting("email", email)?;
            drop(store);
            write_profile(
                &draft,
                &ProfileFile {
                    name: name.into(),
                    vault: header,
                    failures: 0,
                    blocked_until: 0,
                },
            )?;
            fs::rename(&draft, self.root.join(&id))?;
            Ok(())
        })();
        if let Err(e) = built {
            let _ = fs::remove_dir_all(&draft);
            return Err(e);
        }
        Ok((self.open(&id, name.into(), key)?, phrase))
    }

    pub fn unlock(&self, id: &str, password: &str, now: u64) -> Result<Session, AccountError> {
        let mut profile = self.read(id)?;
        let key = self.attempt(id, &mut profile, now, |p| vault::unlock(&p.vault, password))?;
        self.open(id, profile.name, key)
    }

    /// La phrase de secours impose un nouveau mot de passe.
    pub fn recover(
        &self,
        id: &str,
        phrase: &str,
        new_password: &str,
        now: u64,
    ) -> Result<Session, AccountError> {
        if new_password.chars().count() < 12 {
            return Err(AccountError::Weak);
        }
        let mut profile = self.read(id)?;
        let (header, key) = self.attempt(id, &mut profile, now, |p| {
            vault::recover(&p.vault, phrase, new_password)
        })?;
        profile.vault = header;
        write_profile(&self.directory(id)?, &profile)?;
        self.open(id, profile.name, key)
    }

    pub fn change_password(
        &self,
        id: &str,
        old: &str,
        new: &str,
        now: u64,
    ) -> Result<(), AccountError> {
        if new.chars().count() < 12 {
            return Err(AccountError::Weak);
        }
        let mut profile = self.read(id)?;
        let key = self.attempt(id, &mut profile, now, |p| vault::unlock(&p.vault, old))?;
        profile.vault = vault::set_password(&profile.vault, &key, new)?;
        write_profile(&self.directory(id)?, &profile)
    }

    /// Vérifie le mot de passe sans ouvrir la base, avec la même attente après échecs.
    pub fn check_password(&self, id: &str, password: &str, now: u64) -> Result<(), AccountError> {
        let mut profile = self.read(id)?;
        self.attempt(id, &mut profile, now, |p| vault::unlock(&p.vault, password))?;
        Ok(())
    }

    /// Efface le profil et toutes ses données locales. La session doit être fermée.
    pub fn delete(&self, id: &str, password: &str, now: u64) -> Result<(), AccountError> {
        self.check_password(id, password, now)?;
        // Renommer d'abord : Windows refuse si un fichier est encore ouvert, et rien
        // n'est alors effacé. Jamais de profil à moitié supprimé dans la liste.
        let doomed = self.root.join(format!("{id}.deleted"));
        fs::rename(self.directory(id)?, &doomed)?;
        fs::remove_dir_all(&doomed)?;
        Ok(())
    }

    /// Un essai protégé : refusé pendant l'attente, compté s'il échoue.
    fn attempt<T>(
        &self,
        id: &str,
        profile: &mut ProfileFile,
        now: u64,
        secret: impl FnOnce(&ProfileFile) -> Result<T, VaultError>,
    ) -> Result<T, AccountError> {
        // Borné par la règle, pour qu'une horloge reculée ne bloque pas sans fin.
        let left = profile
            .blocked_until
            .saturating_sub(now)
            .min(vault::wait_seconds(profile.failures));
        if left > 0 {
            return Err(AccountError::Wait(left));
        }
        match secret(profile) {
            Ok(value) => {
                if profile.failures != 0 {
                    profile.failures = 0;
                    profile.blocked_until = 0;
                    write_profile(&self.directory(id)?, profile)?;
                }
                Ok(value)
            }
            Err(VaultError::Denied) => {
                profile.failures = profile.failures.saturating_add(1);
                let wait = vault::wait_seconds(profile.failures);
                profile.blocked_until = now.saturating_add(wait);
                write_profile(&self.directory(id)?, profile)?;
                Err(if wait > 0 {
                    AccountError::Wait(wait)
                } else {
                    AccountError::Denied
                })
            }
            Err(e) => Err(e.into()),
        }
    }

    /// L'identifiant vient de l'interface : seul le format produit ici est accepté.
    fn directory(&self, id: &str) -> Result<PathBuf, AccountError> {
        let valid = id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !valid {
            return Err(AccountError::Unknown);
        }
        Ok(self.root.join(id))
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn read(&self, id: &str) -> Result<ProfileFile, AccountError> {
        let text = fs::read(self.directory(id)?.join(PROFILE)).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AccountError::Unknown
            } else {
                e.into()
            }
        })?;
        serde_json::from_slice(&text).map_err(|_| AccountError::Corrupt)
    }

    pub(crate) fn open(&self, id: &str, name: String, key: Key) -> Result<Session, AccountError> {
        let database = self.directory(id)?.join(DATABASE);
        // Sans ce contrôle, une base perdue serait remplacée en silence par une base vide.
        if !database.is_file() {
            return Err(AccountError::Corrupt);
        }
        let store = Store::open(&path_text(&database)?, &key)?;
        let email = store.setting("email")?.unwrap_or_default();
        Ok(Session {
            id: id.into(),
            name,
            email,
            store,
            key,
        })
    }
}

fn plausible_email(s: &str) -> bool {
    s.len() <= 254
        && !s.contains(char::is_whitespace)
        && s.split_once('@')
            .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'))
}

pub(crate) fn path_text(path: &Path) -> Result<String, AccountError> {
    path.to_str()
        .map(str::to_string)
        .ok_or(AccountError::Corrupt)
}

pub(crate) fn write_profile(directory: &Path, profile: &ProfileFile) -> Result<(), AccountError> {
    use std::io::Write;
    let bytes = serde_json::to_vec(profile).map_err(|_| AccountError::Corrupt)?;
    let draft = directory.join("profil.json.tmp");
    let mut file = fs::File::create(&draft)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(draft, directory.join(PROFILE))?;
    Ok(())
}
