//! Volume de données lu sur les sites et mode économie (EF-22.04, EF-18.10).
use crate::{fetch, store::Store, veille};
use serde::{Deserialize, Serialize};

const KEY: &str = "data_usage";
/// Flux lus par passage automatique en mode économie.
pub const SAVER_FEEDS: usize = 6;
const MAX_CAP_MB: u32 = 100_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    /// Mois compté, `AAAA-MM`.
    pub month: String,
    pub bytes: u64,
    pub saver: bool,
    /// Au-delà de ce volume dans le mois, les lectures automatiques s'arrêtent ; 0 : sans limite.
    pub cap_mb: u32,
}

impl Usage {
    /// Les lectures demandées par la personne restent toujours possibles.
    pub fn automatic_allowed(&self) -> bool {
        self.cap_mb == 0 || self.bytes < u64::from(self.cap_mb) * 1_000_000
    }
}

/// Le compteur repart de zéro à chaque nouveau mois.
pub fn load(store: &Store, now: u64) -> rusqlite::Result<Usage> {
    let mut usage: Usage = store
        .setting(KEY)?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    let month = veille::date(now)[..7].to_string();
    if usage.month != month {
        (usage.month, usage.bytes) = (month, 0);
    }
    Ok(usage)
}

fn save(store: &Store, usage: &Usage) -> rusqlite::Result<()> {
    store.set_setting(KEY, &serde_json::to_string(usage).unwrap_or_default())
}

pub fn add(store: &Store, bytes: u64, now: u64) -> rusqlite::Result<Usage> {
    let mut usage = load(store, now)?;
    usage.bytes = usage.bytes.saturating_add(bytes);
    save(store, &usage)?;
    Ok(usage)
}

/// Ajoute au mois ce que le lecteur a reçu depuis le dernier relevé.
pub fn flush(store: &Store, now: u64) -> rusqlite::Result<Usage> {
    add(store, fetch::take_received(), now)
}

pub fn configure(store: &Store, saver: bool, cap_mb: u32, now: u64) -> rusqlite::Result<()> {
    let mut usage = load(store, now)?;
    (usage.saver, usage.cap_mb) = (saver, cap_mb.min(MAX_CAP_MB));
    save(store, &usage)
}
