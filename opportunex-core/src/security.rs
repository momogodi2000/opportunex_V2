//! État de protection du profil : chaque point faible vient avec l'action qui le corrige.
use crate::{backup::Plan, privacy, store::Store, veille::VeilleError};
use serde::Serialize;

type Result<T> = std::result::Result<T, VeilleError>;

/// Au-delà, le verrouillage automatique est jugé trop lent.
pub const LOCK_MINUTES: u32 = 15;
/// Au-delà, la dernière sauvegarde est jugée trop ancienne.
pub const BACKUP_DAYS: u64 = 30;

#[derive(Debug, Serialize, PartialEq)]
pub struct Check {
    pub code: &'static str,
    pub ok: bool,
    /// Minutes, jours ou autre mesure affichée ; -1 quand il n'y en a pas.
    pub value: i64,
}

pub fn status(store: &Store, lock_minutes: u32, now: u64) -> Result<Vec<Check>> {
    let check = |code, ok, value| Check { code, ok, value };
    let plan = Plan::load(store)?;
    let age = (plan.last_at > 0).then(|| now.saturating_sub(plan.last_at) / 86_400);
    Ok(vec![
        // La base ne s'ouvre qu'avec sa clé : être ici suffit à le constater.
        check("encrypted", true, -1),
        check("lock", lock_minutes <= LOCK_MINUTES, lock_minutes.into()),
        check(
            "backup",
            age.is_some_and(|d| d <= BACKUP_DAYS),
            age.map_or(-1, |d| d as i64),
        ),
        check("schedule", plan.every_days > 0, plan.every_days.into()),
        check("journal", privacy::log(store)?.intact, -1),
    ])
}
