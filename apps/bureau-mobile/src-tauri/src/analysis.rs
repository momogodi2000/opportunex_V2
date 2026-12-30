//! Commandes d'analyse d'annonce, de comparaison et de statistiques.
use crate::{work::with, App, Failure};
use opportunex_core::{
    insight::{self, Analysis, Checked, Column, Stats},
    profile, veille,
};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

#[derive(Serialize)]
pub struct View {
    analysis: Analysis,
    checklist: Vec<Checked>,
}

#[tauri::command(async)]
pub fn insight_analyze(app: Shared<'_>, opportunity: i64) -> Result<View> {
    with(&app, |s| {
        let now = crate::now();
        let item = veille::item(&s.store, opportunity, now)?;
        let analysis = insight::analyze(&item.title, &item.body);
        let checklist = insight::checklist(&s.store, &analysis, now)?;
        Ok(View {
            analysis,
            checklist,
        })
    })
}

#[tauri::command(async)]
pub fn insight_plan(app: Shared<'_>, opportunity: i64, titles: Vec<String>) -> Result<u32> {
    with(&app, |s| {
        Ok(insight::plan_documents(
            &s.store,
            opportunity,
            &titles,
            crate::now(),
        )?)
    })
}

#[tauri::command(async)]
pub fn insight_compare(app: Shared<'_>, ids: Vec<i64>) -> Result<Vec<Column>> {
    with(&app, |s| {
        let profile = profile::load(&s.store)?;
        insight::compare(&s.store, &app.data, &profile, &ids, crate::now())
            .map_err(|_| Failure::code("compare"))
    })
}

#[tauri::command(async)]
pub fn insight_stats(app: Shared<'_>) -> Result<Stats> {
    with(&app, |s| Ok(insight::stats(&s.store, crate::now())?))
}
