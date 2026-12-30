//! Sauvegarde chiffrée d'un profil et restauration contrôlée (EF-18.05, EF-18.06).
//!
//! Le fichier contient l'en-tête du coffre, un manifeste scellé avec la clé de données et
//! une copie de la base, elle-même chiffrée. Il s'ouvre avec le mot de passe en vigueur
//! le jour de la sauvegarde, ou avec la phrase de 12 mots.
use crate::{
    account::{path_text, write_profile, AccountError, Accounts, ProfileFile, Session, DATABASE},
    store::Store,
    vault::{self, Header, Key},
    veille,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAGIC: &[u8] = b"OPXBACK1";
const CONTEXT: &[u8] = b"opportunex:sauvegarde:1";
pub const EXTENSION: &str = "opxbackup";
pub const MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Head {
    vault: Header,
    manifest: Vec<u8>,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    name: String,
    created_at: u64,
    database: String,
}

pub enum Secret<'a> {
    Password(&'a str),
    /// La phrase impose un nouveau mot de passe.
    Phrase {
        phrase: &'a str,
        new_password: &'a str,
    },
}

fn parse(bytes: &[u8]) -> Result<(Head, &[u8]), AccountError> {
    let parts = (|| {
        let rest = bytes.strip_prefix(MAGIC)?;
        let (length, rest) = rest.split_first_chunk::<4>()?;
        rest.split_at_checked(u32::from_le_bytes(*length) as usize)
    })();
    let (head, database) = parts.ok_or(AccountError::Corrupt)?;
    let head = serde_json::from_slice(head).map_err(|_| AccountError::Corrupt)?;
    Ok((head, database))
}

/// Le manifeste prouve que le nom, la date et la base n'ont pas été modifiés.
fn manifest(key: &Key, head: &Head, database: &[u8]) -> Result<Manifest, AccountError> {
    let clear = vault::open(key, &head.manifest, CONTEXT).map_err(|_| AccountError::Corrupt)?;
    let manifest: Manifest = serde_json::from_slice(&clear).map_err(|_| AccountError::Corrupt)?;
    if manifest.database != hex::encode(Sha256::digest(database)) {
        return Err(AccountError::Corrupt);
    }
    Ok(manifest)
}

/// Écrit la base dans un dossier neuf et vérifie qu'elle s'ouvre et qu'elle est saine.
fn unpack(directory: &Path, key: &Key, database: &[u8]) -> Result<(), AccountError> {
    let file = directory.join(DATABASE);
    fs::write(&file, database)?;
    let store = Store::open(&path_text(&file)?, key).map_err(|_| AccountError::Corrupt)?;
    let damaged_pages = store
        .c
        .prepare("PRAGMA cipher_integrity_check")?
        .query_map([], |_| Ok(()))?
        .count();
    let state: String = store
        .c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if damaged_pages > 0 || state != "ok" {
        return Err(AccountError::Corrupt);
    }
    Ok(())
}

fn random_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn prefix(id: &str) -> String {
    format!("Opportunex-{}-", &id[..8.min(id.len())])
}

fn file_name(id: &str, now: u64) -> String {
    let s = now % 86_400;
    format!(
        "{}{}-{:02}{:02}{:02}.{EXTENSION}",
        prefix(id),
        veille::date(now),
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

impl Accounts {
    /// Crée une sauvegarde dans `folder`, puis la relit et la vérifie avant de la garder.
    pub fn backup(
        &self,
        session: &Session,
        folder: &Path,
        now: u64,
    ) -> Result<PathBuf, AccountError> {
        fs::create_dir_all(folder)?;
        let profile = self.read(&session.id)?;
        let copy = folder.join(format!("{}.tmp", random_id()));
        let draft = folder.join(format!("{}.tmp", random_id()));
        let check = self.root().join(format!("{}.tmp", random_id()));
        let target = folder.join(file_name(&session.id, now));
        let written = (|| -> Result<(), AccountError> {
            session
                .store
                .c
                .execute("VACUUM INTO ?1", [path_text(&copy)?])?;
            let database = fs::read(&copy)?;
            let sealed = serde_json::to_vec(&Manifest {
                name: profile.name.clone(),
                created_at: now,
                database: hex::encode(Sha256::digest(&database)),
            })
            .map_err(|_| AccountError::Corrupt)?;
            let head = serde_json::to_vec(&Head {
                vault: profile.vault.clone(),
                manifest: vault::seal(&session.key, &sealed, CONTEXT),
            })
            .map_err(|_| AccountError::Corrupt)?;
            let mut bytes = MAGIC.to_vec();
            bytes.extend((head.len() as u32).to_le_bytes());
            bytes.extend(head);
            bytes.extend(database);
            fs::write(&draft, &bytes)?;
            fs::File::options().write(true).open(&draft)?.sync_all()?;
            // Relecture depuis le disque : seule une sauvegarde restaurable reste.
            let back = fs::read(&draft)?;
            let (head, database) = parse(&back)?;
            manifest(&session.key, &head, database)?;
            fs::create_dir_all(&check)?;
            unpack(&check, &session.key, database)?;
            fs::rename(&draft, &target)?;
            Ok(())
        })();
        for leftover in [&copy, &draft] {
            let _ = fs::remove_file(leftover);
        }
        let _ = fs::remove_dir_all(&check);
        written.map(|()| target)
    }

    /// Restaure dans un nouveau profil : aucun profil existant n'est remplacé.
    pub fn restore(&self, bytes: &[u8], secret: Secret) -> Result<Session, AccountError> {
        if bytes.len() > MAX_BYTES {
            return Err(AccountError::Corrupt);
        }
        let (head, database) = parse(bytes)?;
        let (header, key) = match secret {
            Secret::Password(p) => (head.vault.clone(), vault::unlock(&head.vault, p)?),
            Secret::Phrase {
                phrase,
                new_password,
            } => vault::recover(&head.vault, phrase, new_password)?,
        };
        let manifest = manifest(&key, &head, database)?;
        let taken: Vec<String> = self.list()?.into_iter().map(|s| s.name).collect();
        let mut name = manifest.name.clone();
        let mut n = 2;
        while taken.contains(&name) {
            name = format!("{} ({n})", manifest.name);
            n += 1;
        }
        let id = random_id();
        let draft = self.root().join(format!("{id}.tmp"));
        fs::create_dir_all(&draft)?;
        let built = (|| -> Result<(), AccountError> {
            unpack(&draft, &key, database)?;
            write_profile(
                &draft,
                &ProfileFile {
                    name: name.clone(),
                    vault: header,
                    failures: 0,
                    blocked_until: 0,
                },
            )?;
            fs::rename(&draft, self.root().join(&id))?;
            Ok(())
        })();
        if let Err(e) = built {
            let _ = fs::remove_dir_all(&draft);
            return Err(e);
        }
        self.open(&id, name, key)
    }
}

/// Ne garde que les `keep` sauvegardes les plus récentes de ce profil dans ce dossier.
/// Les autres fichiers ne sont jamais touchés.
pub fn rotate(folder: &Path, id: &str, keep: usize) -> std::io::Result<()> {
    let prefix = prefix(id);
    let suffix = format!(".{EXTENSION}");
    let mut mine: Vec<PathBuf> = fs::read_dir(folder)?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix(&prefix)?.strip_suffix(&suffix))
                // Exactement la date et l'heure écrites par `file_name`.
                .is_some_and(|stamp| {
                    stamp.len() == 17 && stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-')
                })
        })
        .collect();
    mine.sort();
    let excess = mine.len().saturating_sub(keep.max(1));
    for old in &mine[..excess] {
        fs::remove_file(old)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// Vide : le dossier proposé par l'application.
    pub folder: String,
    /// 0 : pas de sauvegarde automatique.
    pub every_days: u32,
    pub keep: u32,
    pub last_at: u64,
    pub last_file: String,
}

impl Plan {
    pub fn load(store: &Store) -> rusqlite::Result<Plan> {
        let mut plan: Plan = store
            .setting("backup")?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        if plan.keep == 0 {
            plan.keep = 5;
        }
        Ok(plan)
    }
    pub fn save(&self, store: &Store) -> rusqlite::Result<()> {
        let json = serde_json::to_string(self).unwrap_or_default();
        store.set_setting("backup", &json)
    }
    pub fn due(&self, now: u64) -> bool {
        self.every_days > 0 && now >= self.last_at + u64::from(self.every_days) * 86_400
    }
}
