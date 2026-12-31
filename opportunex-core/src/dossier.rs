//! Dossier de candidature : avis de la personne, dates, historique daté, pièces jointes
//! du coffre et classement automatique des dossiers clos.
use crate::{
    records::{self, Record},
    store::Store,
    tracking::Status,
    vaultdocs::{self, Document},
    veille::{self, VeilleError},
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::HashSet;

type Result<T> = std::result::Result<T, VeilleError>;

/// Vide, intéressante, inéligible ou écartée (masquée des résultats).
pub const VERDICTS: [&str; 4] = ["", "interesting", "ineligible", "dismissed"];
const ARCHIVE_SETTING: &str = "archive_days";

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Info {
    pub submitted: String,
    /// Échéance que la personne se fixe, distincte de la date limite officielle.
    pub due: String,
    pub verdict: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub at: i64,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub info: Info,
    pub events: Vec<Event>,
    pub documents: Vec<Document>,
    pub records: Vec<Record>,
}

pub fn log(store: &Store, opportunity: i64, kind: &str, detail: &str, now: u64) -> Result<()> {
    store.c.execute(
        "INSERT INTO dossier_event(opportunity_id,at,kind,detail) VALUES(?1,?2,?3,?4)",
        params![opportunity, now as i64, kind, detail],
    )?;
    Ok(())
}

pub fn events(store: &Store, opportunity: i64) -> Result<Vec<Event>> {
    let mut q = store.c.prepare(
        "SELECT at,kind,detail FROM dossier_event WHERE opportunity_id=? ORDER BY at,id",
    )?;
    let rows = q.query_map([opportunity], |r| {
        Ok(Event {
            at: r.get(0)?,
            kind: r.get(1)?,
            detail: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn info(store: &Store, opportunity: i64) -> Result<Info> {
    Ok(store
        .c
        .query_row(
            "SELECT submitted,due,verdict,reason FROM dossier WHERE opportunity_id=?",
            [opportunity],
            |r| {
                Ok(Info {
                    submitted: r.get(0)?,
                    due: r.get(1)?,
                    verdict: r.get(2)?,
                    reason: r.get(3)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

fn write(store: &Store, opportunity: i64, i: &Info) -> Result<()> {
    store.c.execute(
        "INSERT INTO dossier(opportunity_id,submitted,due,verdict,reason) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(opportunity_id) DO UPDATE SET submitted=?2, due=?3, verdict=?4, reason=?5",
        params![opportunity, i.submitted, i.due, i.verdict, i.reason],
    )?;
    Ok(())
}

fn date_or_empty(value: &str) -> bool {
    value.is_empty()
        || veille::day_number(value).is_some_and(|d| veille::date(d as u64 * 86_400) == value)
}

pub fn set_dates(
    store: &Store,
    opportunity: i64,
    submitted: &str,
    due: &str,
    now: u64,
) -> Result<()> {
    veille::item(store, opportunity, now)?;
    if !date_or_empty(submitted) || !date_or_empty(due) {
        return Err(VeilleError::Invalid);
    }
    let mut i = info(store, opportunity)?;
    i.submitted = submitted.into();
    i.due = due.into();
    write(store, opportunity, &i)
}

pub fn set_verdict(
    store: &Store,
    opportunity: i64,
    verdict: &str,
    reason: &str,
    now: u64,
) -> Result<()> {
    veille::item(store, opportunity, now)?;
    let reason = reason.trim();
    if !VERDICTS.contains(&verdict) || reason.chars().count() > 500 {
        return Err(VeilleError::Invalid);
    }
    let mut i = info(store, opportunity)?;
    i.verdict = verdict.into();
    i.reason = if verdict.is_empty() {
        String::new()
    } else {
        reason.into()
    };
    write(store, opportunity, &i)?;
    log(store, opportunity, "verdict", verdict, now)
}

/// Annonces écartées : elles ne sont plus proposées dans la recherche.
pub fn hidden(store: &Store) -> Result<HashSet<i64>> {
    let mut q = store
        .c
        .prepare("SELECT opportunity_id FROM dossier WHERE verdict='dismissed'")?;
    let rows = q.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Échéances personnelles des dossiers ouverts : (annonce, titre, date).
pub fn dues(store: &Store) -> Result<Vec<(i64, String, String)>> {
    let mut q = store.c.prepare(
        "SELECT o.id,o.title,d.due FROM dossier d JOIN opportunity o ON o.id=d.opportunity_id
         WHERE d.due<>'' AND d.submitted='' AND d.verdict<>'dismissed'",
    )?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn attach(store: &Store, opportunity: i64, document: i64, now: u64) -> Result<()> {
    veille::item(store, opportunity, now)?;
    let title: String = store
        .c
        .query_row("SELECT title FROM document WHERE id=?", [document], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or(VeilleError::Missing)?;
    let added = store.c.execute(
        "INSERT OR IGNORE INTO attachment(opportunity_id,document_id) VALUES(?1,?2)",
        [opportunity, document],
    )?;
    if added == 1 {
        log(store, opportunity, "attached", &title, now)?;
    }
    Ok(())
}

pub fn detach(store: &Store, opportunity: i64, document: i64) -> Result<()> {
    store.c.execute(
        "DELETE FROM attachment WHERE opportunity_id=?1 AND document_id=?2",
        [opportunity, document],
    )?;
    Ok(())
}

pub fn attached(store: &Store, opportunity: i64) -> Result<Vec<Document>> {
    let mut q = store
        .c
        .prepare("SELECT document_id FROM attachment WHERE opportunity_id=?")?;
    let ids: HashSet<i64> = q
        .query_map([opportunity], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut all = vaultdocs::list(store, "")?;
    all.retain(|d| ids.contains(&d.id));
    Ok(all)
}

pub fn view(store: &Store, opportunity: i64) -> Result<View> {
    let mut records = records::list(store, "", "")?;
    records.retain(|r| r.opportunity_id == Some(opportunity));
    Ok(View {
        info: info(store, opportunity)?,
        events: events(store, opportunity)?,
        documents: attached(store, opportunity)?,
        records,
    })
}

pub fn archive_days(store: &Store) -> Result<u32> {
    Ok(store
        .setting(ARCHIVE_SETTING)
        .map_err(|_| VeilleError::Invalid)?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0))
}

/// Zéro désactive le classement automatique.
pub fn set_archive_days(store: &Store, days: u32) -> Result<()> {
    if days > 3650 {
        return Err(VeilleError::Invalid);
    }
    store
        .set_setting(ARCHIVE_SETTING, &days.to_string())
        .map_err(|_| VeilleError::Invalid)
}

/// Archive les dossiers clos depuis le délai choisi par la personne.
pub fn archive_closed(store: &Store, now: u64) -> Result<u32> {
    let days = archive_days(store)?;
    if days == 0 {
        return Ok(0);
    }
    let limit = now as i64 - i64::from(days) * 86_400;
    let mut n = 0;
    for t in veille::tracked(store, now)? {
        let closed = matches!(
            t.item.tracked,
            Some(Status::Acceptee | Status::Refusee | Status::Retiree | Status::Expiree)
        );
        let updated: i64 = store.c.query_row(
            "SELECT updated_at FROM tracked WHERE opportunity_id=?",
            [t.item.id],
            |r| r.get(0),
        )?;
        if closed && updated <= limit {
            veille::advance(store, t.item.id, Status::Archivee, now)?;
            n += 1;
        }
    }
    Ok(n)
}
