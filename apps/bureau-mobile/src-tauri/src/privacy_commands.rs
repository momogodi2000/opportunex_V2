//! Commandes de confidentialité : inventaire, journal, effacement et reprise d'un export.
use crate::{work::with, App, Failure};
use opportunex_core::{
    portability::{self, Imported},
    privacy::{self, Log},
    security::{self, Check},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

const MAX_IMPORT: usize = 20 * 1024 * 1024;

#[derive(Serialize)]
pub struct View {
    counts: Vec<(&'static str, i64)>,
    erasable: &'static [&'static str],
    log: Log,
}

#[tauri::command]
pub fn privacy_view(app: Shared<'_>) -> Result<View> {
    with(&app, |s| {
        Ok(View {
            counts: privacy::counts(&s.store)?,
            erasable: &privacy::ERASABLE,
            log: privacy::log(&s.store)?,
        })
    })
}

#[tauri::command]
pub fn security_status(app: Shared<'_>) -> Result<Vec<Check>> {
    let lock_minutes = app
        .open()
        .as_ref()
        .map_or(crate::DEFAULT_LOCK_MINUTES, |o| o.lock_minutes);
    with(&app, |s| {
        Ok(security::status(&s.store, lock_minutes, crate::now())?)
    })
}

#[tauri::command]
pub fn privacy_erase(app: Shared<'_>, category: String) -> Result<()> {
    with(&app, |s| {
        Ok(privacy::erase(&s.store, &category, crate::now())?)
    })
}

#[tauri::command]
pub fn data_import(app: Shared<'_>, text: String) -> Result<Imported> {
    with(&app, |s| {
        if text.len() > MAX_IMPORT {
            return Err(Failure::code("importfile"));
        }
        let now = crate::now();
        let done = portability::import(&s.store, &text, now).map_err(Failure::code)?;
        let detail = format!("{} annonces, {} fiches", done.notices, done.records);
        privacy::record(&s.store, "import", &detail, now)?;
        Ok(done)
    })
}
