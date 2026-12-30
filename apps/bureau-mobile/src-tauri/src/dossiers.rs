//! Commandes du dossier de candidature et des recherches enregistrées.
use crate::{work::with, App, Failure};
use opportunex_core::{
    dossier::{self, View},
    query::Filters,
    searches::{self, Past, Run, Saved},
    veille::{self, Item, VeilleError},
};
use std::sync::Arc;
use tauri::State;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

fn input(e: VeilleError) -> Failure {
    match e {
        VeilleError::Invalid => Failure::code("input"),
        other => other.into(),
    }
}

#[tauri::command(async)]
pub fn dossier_view(app: Shared<'_>, opportunity: i64) -> Result<View> {
    with(&app, |s| Ok(dossier::view(&s.store, opportunity)?))
}

#[tauri::command(async)]
pub fn dossier_dates(
    app: Shared<'_>,
    opportunity: i64,
    submitted: String,
    due: String,
) -> Result<()> {
    with(&app, |s| {
        dossier::set_dates(&s.store, opportunity, &submitted, &due, crate::now()).map_err(input)
    })
}

#[tauri::command(async)]
pub fn dossier_verdict(
    app: Shared<'_>,
    opportunity: i64,
    verdict: String,
    reason: String,
) -> Result<()> {
    with(&app, |s| {
        dossier::set_verdict(&s.store, opportunity, &verdict, &reason, crate::now()).map_err(input)
    })
}

#[tauri::command(async)]
pub fn dossier_attach(
    app: Shared<'_>,
    opportunity: i64,
    document: i64,
    attach: bool,
) -> Result<()> {
    with(&app, |s| {
        if attach {
            Ok(dossier::attach(
                &s.store,
                opportunity,
                document,
                crate::now(),
            )?)
        } else {
            Ok(dossier::detach(&s.store, opportunity, document)?)
        }
    })
}

/// Annonces écartées, pour pouvoir les reprendre.
#[tauri::command(async)]
pub fn dossier_hidden(app: Shared<'_>) -> Result<Vec<Item>> {
    with(&app, |s| {
        let mut out = vec![];
        for id in dossier::hidden(&s.store)? {
            out.push(veille::item(&s.store, id, crate::now())?);
        }
        out.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(out)
    })
}

#[tauri::command(async)]
pub fn archive_days(app: Shared<'_>) -> Result<u32> {
    with(&app, |s| Ok(dossier::archive_days(&s.store)?))
}

#[tauri::command(async)]
pub fn set_archive_days(app: Shared<'_>, days: u32) -> Result<()> {
    with(&app, |s| {
        dossier::set_archive_days(&s.store, days).map_err(input)?;
        dossier::archive_closed(&s.store, crate::now())?;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn saved_list(app: Shared<'_>) -> Result<Vec<Saved>> {
    with(&app, |s| Ok(searches::list(&s.store)?))
}

#[tauri::command(async)]
pub fn saved_save(
    app: Shared<'_>,
    search: i64,
    name: String,
    note: String,
    filters: Filters,
) -> Result<i64> {
    with(&app, |s| {
        searches::save(&s.store, search, &name, &note, &filters, crate::now()).map_err(input)
    })
}

#[tauri::command(async)]
pub fn saved_run(app: Shared<'_>, search: i64) -> Result<Run> {
    with(&app, |s| Ok(searches::run(&s.store, search, crate::now())?))
}

#[tauri::command(async)]
pub fn saved_archive(app: Shared<'_>, search: i64, archived: bool) -> Result<()> {
    with(&app, |s| Ok(searches::archive(&s.store, search, archived)?))
}

#[tauri::command(async)]
pub fn saved_remove(app: Shared<'_>, search: i64) -> Result<()> {
    with(&app, |s| Ok(searches::remove(&s.store, search)?))
}

#[tauri::command(async)]
pub fn history_list(app: Shared<'_>) -> Result<Vec<Past>> {
    with(&app, |s| Ok(searches::history(&s.store)?))
}

#[tauri::command(async)]
pub fn history_clear(app: Shared<'_>) -> Result<()> {
    with(&app, |s| Ok(searches::clear_history(&s.store)?))
}
