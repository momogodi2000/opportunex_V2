//! Veilles planifiées, rappels d'échéance, alertes et historique (M13).
//! Tout vit dans la base chiffrée : rien ne tourne tant que le profil est verrouillé,
//! et ce qui était dû est rattrapé à l'ouverture suivante.
use crate::{
    data::Data,
    profile::UserProfile,
    query::Filters,
    store::Store,
    tracking::Status,
    veille::{self, Source, VeilleError},
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, VeilleError>;

/// Une source n'est pas relue plus d'une fois par heure, quel que soit le nombre de veilles.
pub const MIN_HOURS: u32 = 1;
const MAX_HOURS: u32 = 24 * 30;
const FAILURES_BEFORE_ALERT: i64 = 3;
pub const DEFAULT_REMINDERS: [i64; 4] = [14, 7, 3, 1];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Watch {
    pub id: i64,
    pub name: String,
    pub category: Option<String>,
    pub country: Option<String>,
    pub keywords: Vec<String>,
    pub min_score: u32,
    pub every_hours: u32,
    pub active: bool,
    /// Vide : toutes les sources.
    pub sources: Vec<i64>,
    pub created_at: i64,
    pub next_run: i64,
}

impl Watch {
    fn filters(&self) -> Filters {
        Filters {
            category: self.category.clone(),
            countries: self.country.clone().into_iter().collect(),
            keywords: self.keywords.clone(),
            ..Filters::default()
        }
    }
}

pub fn list(store: &Store) -> Result<Vec<Watch>> {
    let mut q = store
        .c
        .prepare("SELECT id,rule,active,created_at,next_run FROM watch ORDER BY id")?;
    let rows = q.query_map([], |r| {
        let rule: String = r.get(1)?;
        Ok(Watch {
            id: r.get(0)?,
            active: r.get(2)?,
            created_at: r.get(3)?,
            next_run: r.get(4)?,
            ..serde_json::from_str(&rule).unwrap_or_default()
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Crée (`id` nul) ou modifie une veille ; la prochaine exécution est immédiate.
pub fn save(store: &Store, mut w: Watch, now: u64) -> Result<i64> {
    w.name = w.name.trim().to_string();
    w.keywords = w
        .keywords
        .iter()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    let valid = !w.name.is_empty()
        && w.name.chars().count() <= 100
        && w.keywords.len() <= 20
        && w.keywords.iter().all(|k| k.len() <= 60)
        && w.min_score <= 100
        && (MIN_HOURS..=MAX_HOURS).contains(&w.every_hours);
    if !valid {
        return Err(VeilleError::Invalid);
    }
    let rule = serde_json::to_string(&w).map_err(|_| VeilleError::Invalid)?;
    let now = now as i64;
    if w.id == 0 {
        store.c.execute(
            "INSERT INTO watch(rule,active,created_at,next_run) VALUES(?1,1,?2,?2)",
            params![rule, now],
        )?;
        Ok(store.c.last_insert_rowid())
    } else {
        let n = store.c.execute(
            "UPDATE watch SET rule=?2, next_run=?3 WHERE id=?1",
            params![w.id, rule, now],
        )?;
        (n == 1).then_some(w.id).ok_or(VeilleError::Missing)
    }
}

pub fn set_active(store: &Store, id: i64, active: bool, now: u64) -> Result<()> {
    store.c.execute(
        "UPDATE watch SET active=?2, next_run=?3 WHERE id=?1",
        params![id, active, now as i64],
    )?;
    Ok(())
}

pub fn remove(store: &Store, id: i64) -> Result<()> {
    store.c.execute("DELETE FROM watch WHERE id=?", [id])?;
    Ok(())
}

pub fn due(store: &Store, now: u64) -> Result<Vec<Watch>> {
    Ok(list(store)?
        .into_iter()
        .filter(|w| w.active && w.next_run <= now as i64)
        .collect())
}

/// Sources à relire pour ces veilles, sans relire une source lue dans l'heure.
pub fn sources_to_read(store: &Store, watches: &[Watch], now: u64) -> Result<Vec<Source>> {
    Ok(veille::sources(store)?
        .into_iter()
        .filter(|s| {
            watches
                .iter()
                .any(|w| w.sources.is_empty() || w.sources.contains(&s.id))
                && s.checked_at
                    .is_none_or(|at| now as i64 - at >= i64::from(MIN_HOURS) * 3600)
        })
        .collect())
}

pub(crate) fn alert(
    store: &Store,
    key: &str,
    kind: &str,
    opportunity: Option<i64>,
    title: &str,
    detail: &str,
    now: u64,
) -> Result<bool> {
    let n = store.c.execute(
        "INSERT OR IGNORE INTO alert(key,kind,opportunity_id,title,detail,created_at)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![key, kind, opportunity, title, detail, now as i64],
    )?;
    Ok(n == 1)
}

/// Compte les échecs consécutifs ; au troisième, la personne est prévenue.
pub fn source_result(store: &Store, source: &Source, ok: bool, now: u64) -> Result<()> {
    if ok {
        store
            .c
            .execute("DELETE FROM source_health WHERE source_id=?", [source.id])?;
        return Ok(());
    }
    store.c.execute(
        "INSERT INTO source_health(source_id,failures) VALUES(?1,1)
         ON CONFLICT(source_id) DO UPDATE SET failures=failures+1",
        [source.id],
    )?;
    let failures: i64 = store.c.query_row(
        "SELECT failures FROM source_health WHERE source_id=?",
        [source.id],
        |r| r.get(0),
    )?;
    if failures >= FAILURES_BEFORE_ALERT {
        let key = format!("source:{}:{}", source.id, veille::date(now));
        alert(store, &key, "source", None, &source.name, &source.url, now)?;
    }
    Ok(())
}

/// Clôt l'exécution d'une veille : alertes pour les nouveautés qui correspondent,
/// ligne d'historique et prochaine échéance.
pub fn finish(
    store: &Store,
    data: &Data,
    profile: &UserProfile,
    watch: &Watch,
    (read, failed): (u32, u32),
    now: u64,
) -> Result<u32> {
    let mut found = 0;
    for item in veille::search(store, &watch.filters(), now)? {
        if item.expired || item.checked_at < watch.created_at {
            continue;
        }
        if watch.min_score > 0
            && veille::evaluate_for(store, data, profile, &item, now)?.score < watch.min_score
        {
            continue;
        }
        let key = format!("new:{}:{}", watch.id, item.id);
        found += u32::from(alert(
            store,
            &key,
            "new",
            Some(item.id),
            &item.title,
            &watch.name,
            now,
        )?);
    }
    store.c.execute(
        "INSERT INTO watch_run(name,at,sources_read,sources_failed,found) VALUES(?1,?2,?3,?4,?5)",
        params![watch.name, now as i64, read, failed, found],
    )?;
    store.c.execute(
        "DELETE FROM watch_run WHERE id <= (SELECT max(id) FROM watch_run) - 200",
        [],
    )?;
    store.c.execute(
        "UPDATE watch SET next_run=?2 WHERE id=?1",
        params![watch.id, now as i64 + i64::from(watch.every_hours) * 3600],
    )?;
    Ok(found)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Jours avant la clôture ; vide pour n'avoir aucun rappel.
    pub reminders: Vec<i64>,
    pub notifications: bool,
    /// Langue des notifications.
    pub lang: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            reminders: DEFAULT_REMINDERS.to_vec(),
            notifications: true,
            lang: "fr".into(),
        }
    }
}

pub fn settings(store: &Store) -> Result<Settings> {
    Ok(store
        .setting("watch")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

pub fn save_settings(store: &Store, mut s: Settings) -> Result<()> {
    s.reminders.sort_unstable_by(|a, b| b.cmp(a));
    s.reminders.dedup();
    if s.reminders.len() > 8
        || s.reminders.iter().any(|d| !(1..=90).contains(d))
        || !["fr", "en"].contains(&s.lang.as_str())
    {
        return Err(VeilleError::Invalid);
    }
    let json = serde_json::to_string(&s).map_err(|_| VeilleError::Invalid)?;
    store.set_setting("watch", &json)?;
    Ok(())
}

/// Un rappel par palier et par annonce suivie, tant que rien n'a été envoyé. Après une
/// absence, seul le palier courant est signalé.
pub fn reminders(store: &Store, now: u64) -> Result<u32> {
    let steps = settings(store)?.reminders;
    let mut made = 0;
    for t in veille::tracked(store, now)? {
        let pending = matches!(
            t.item.tracked,
            Some(Status::AExaminer | Status::EnPreparation | Status::Prete)
        );
        let (Some(days), Some(limit)) = (t.item.days_left, t.item.deadline.as_deref()) else {
            continue;
        };
        let step = steps.iter().copied().filter(|s| days <= *s).min();
        if let (true, Some(step), true) = (pending, step, days >= 0) {
            let key = format!("due:{}:{limit}:{step}", t.item.id);
            made += u32::from(alert(
                store,
                &key,
                "due",
                Some(t.item.id),
                &t.item.title,
                limit,
                now,
            )?);
        }
    }
    Ok(made + agenda_reminders(store, now)?)
}

/// Rendez-vous et tâches d'aujourd'hui et de demain ; expirations sous 30 jours.
fn agenda_reminders(store: &Store, now: u64) -> Result<u32> {
    let today = veille::date(now);
    let until = veille::date(now + 30 * 86_400);
    let tomorrow = veille::date(now + 86_400);
    let mut made = 0;
    for e in crate::records::agenda(store, &today, &until, now)? {
        let expiry = matches!(e.kind.as_str(), "certification" | "document");
        // Les clôtures d'annonces suivies ont déjà leurs rappels à paliers.
        if e.kind == "closing" || (!expiry && e.date > tomorrow) {
            continue;
        }
        let key = format!("agenda:{}:{}:{}", e.kind, e.title, e.date);
        made += u32::from(alert(
            store,
            &key,
            "agenda",
            e.opportunity_id,
            &e.title,
            &e.date,
            now,
        )?);
    }
    Ok(made)
}

#[derive(Debug, Clone, Serialize)]
pub struct Alert {
    pub id: i64,
    pub kind: String,
    pub opportunity_id: Option<i64>,
    pub title: String,
    pub detail: String,
    pub created_at: i64,
    pub seen: bool,
}

fn read_alerts(store: &Store, clause: &str, limit: i64) -> Result<Vec<Alert>> {
    let mut q = store.c.prepare(&format!(
        "SELECT id,kind,opportunity_id,title,detail,created_at,seen FROM alert {clause}
         ORDER BY id DESC LIMIT {limit}"
    ))?;
    let rows = q.query_map([], |r| {
        Ok(Alert {
            id: r.get(0)?,
            kind: r.get(1)?,
            opportunity_id: r.get(2)?,
            title: r.get(3)?,
            detail: r.get(4)?,
            created_at: r.get(5)?,
            seen: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn alerts(store: &Store) -> Result<Vec<Alert>> {
    read_alerts(store, "", 100)
}

pub fn all_alerts(store: &Store) -> Result<Vec<Alert>> {
    read_alerts(store, "", -1)
}

pub fn unseen(store: &Store) -> Result<u32> {
    Ok(store
        .c
        .query_row("SELECT count(*) FROM alert WHERE seen=0", [], |r| r.get(0))?)
}

pub fn mark_seen(store: &Store) -> Result<()> {
    store.c.execute("UPDATE alert SET seen=1", [])?;
    Ok(())
}

/// Alertes pas encore envoyées au système ; chacune n'est rendue qu'une fois.
pub fn take_unnotified(store: &Store) -> Result<Vec<Alert>> {
    let found = read_alerts(store, "WHERE notified=0", 100)?;
    store.c.execute("UPDATE alert SET notified=1", [])?;
    Ok(found)
}

#[derive(Debug, Serialize)]
pub struct Run {
    pub name: String,
    pub at: i64,
    pub sources_read: u32,
    pub sources_failed: u32,
    pub found: u32,
}

pub fn history(store: &Store) -> Result<Vec<Run>> {
    let mut q = store.c.prepare(
        "SELECT name,at,sources_read,sources_failed,found FROM watch_run ORDER BY id DESC LIMIT 30",
    )?;
    let rows = q.query_map([], |r| {
        Ok(Run {
            name: r.get(0)?,
            at: r.get(1)?,
            sources_read: r.get(2)?,
            sources_failed: r.get(3)?,
            found: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Une annonce suivie a changé à la source : la personne est prévenue.
pub(crate) fn changed(store: &Store, id: i64, title: &str, body: &str, now: u64) -> Result<()> {
    let tracked = store
        .c
        .query_row("SELECT 1 FROM tracked WHERE opportunity_id=?", [id], |_| {
            Ok(())
        })
        .optional()?
        .is_some();
    if tracked {
        use sha2::{Digest, Sha256};
        let mark = hex::encode(&Sha256::digest(format!("{title}\n{body}").as_bytes())[..8]);
        let key = format!("changed:{id}:{mark}");
        alert(store, &key, "changed", Some(id), title, "", now)?;
    }
    Ok(())
}

/// La sauvegarde automatique a échoué : une alerte par jour au plus.
pub fn backup_failed(store: &Store, folder: &str, now: u64) -> Result<()> {
    let key = format!("backup:{}", veille::date(now));
    alert(store, &key, "backup", None, folder, "", now)?;
    Ok(())
}
