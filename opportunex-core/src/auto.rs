//! Automatisation : prépare beaucoup, agit seulement dans un mandat clair et limité.
use crate::{scam::Level, score::Eligibility};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Manuel,
    Assiste,
    Autonome,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mandate {
    pub mode: Mode,
    pub paused: bool,
    pub max_per_day: u32,
    pub min_score: u32,
    pub categories: Vec<String>,
    pub expires_day: i64,
}
impl Default for Mandate {
    fn default() -> Self {
        Mandate {
            mode: Mode::Manuel,
            paused: false,
            max_per_day: 3,
            min_score: 80,
            categories: vec![],
            expires_day: 0,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Case {
    pub score: u32,
    pub eligibility: Eligibility,
    pub risk: Level,
    pub category: String,
    pub official_email: bool,
    pub reviewed: bool,
    pub already_sent: bool,
    pub days_left: Option<i64>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Action {
    Preparer,
    OuvrirPage,
    Envoyer,
    Arreter(&'static str),
}

/// L'envoi automatique demande que TOUTES les conditions soient vraies.
pub fn decide(m: &Mandate, c: &Case, sent_today: u32, today: i64) -> Action {
    use Action::*;
    if m.paused {
        return Arreter("automatisation en pause");
    }
    if c.already_sent {
        return Arreter("candidature déjà envoyée");
    }
    if c.days_left.is_some_and(|d| d < 0) {
        return Arreter("date limite dépassée");
    }
    if c.risk == Level::RisqueEleve {
        return Arreter("risque d'arnaque élevé");
    }
    match m.mode {
        Mode::Manuel => Preparer,
        Mode::Assiste => {
            if c.reviewed {
                OuvrirPage
            } else {
                Preparer
            }
        }
        Mode::Autonome => {
            let ok = today <= m.expires_day
                && sent_today < m.max_per_day.min(10)
                && c.score >= m.min_score.max(70)
                && c.eligibility == Eligibility::Compatible
                && c.risk == Level::AucunSignal
                && c.official_email
                && c.reviewed
                && c.days_left.is_some()
                && m.categories.contains(&c.category);
            if ok {
                Envoyer
            } else if c.reviewed {
                OuvrirPage
            } else {
                Preparer
            }
        }
    }
}
/// Rappels encore utiles avant une date limite.
pub fn reminders(deadline: i64, today: i64) -> Vec<i64> {
    [14, 7, 3, 1]
        .iter()
        .map(|d| deadline - d)
        .filter(|d| *d >= today)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub name: String,
    pub days_left: i64,
    pub hours: u32,
    pub value: u32,
}
/// Remplit la journée : d'abord les tâches qui risquent d'être en retard, puis les plus utiles.
pub fn day_plan(tasks: &[Task], hours: u32) -> Vec<&Task> {
    let mut v: Vec<&Task> = tasks
        .iter()
        .filter(|t| t.days_left >= 0 && t.hours > 0)
        .collect();
    v.sort_by(|a, b| {
        let late = |t: &Task| t.days_left <= (t.hours as i64).div_euclid(2) + 1;
        late(b)
            .cmp(&late(a))
            .then((b.value * a.hours).cmp(&(a.value * b.hours)))
            .then(a.days_left.cmp(&b.days_left))
            .then(a.name.cmp(&b.name))
    });
    let mut left = hours;
    v.into_iter()
        .filter(|t| {
            if t.hours <= left {
                left -= t.hours;
                true
            } else {
                false
            }
        })
        .collect()
}
/// Délai avant la prochaine visite d'une source, en heures : plus court si elle change, plus long sinon.
pub fn next_visit(current: u32, new_items: u32, failed: bool, minimum: u32) -> u32 {
    let n = if failed {
        current.saturating_mul(2)
    } else if new_items > 0 {
        current / 2
    } else {
        current + current / 2
    };
    n.clamp(minimum.max(6), 24 * 14)
}
