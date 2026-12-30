//! Choix du jour, inventaire des composants et rapport technique.
use crate::{exports, work::with, App, Failure};
use opportunex_core::{account::AccountError, diagnostics, maincv, profile, veille};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

/// Les trois annonces ouvertes et non suivies les plus proches du profil.
#[tauri::command(async)]
pub fn picks(app: Shared<'_>) -> Result<Vec<veille::Item>> {
    with(&app, |s| {
        let now = crate::now();
        let who = maincv::search_profile(&s.store, profile::load(&s.store)?)
            .map_err(AccountError::from)?;
        let mut scored = vec![];
        for item in veille::open_items(&s.store, now)? {
            if item.tracked.is_some() {
                continue;
            }
            let score = veille::evaluate_for(&s.store, &app.data, &who, &item, now)?.score;
            if score > 0 {
                scored.push((score, item));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.checked_at.cmp(&a.1.checked_at)));
        Ok(scored.into_iter().take(3).map(|(_, item)| item).collect())
    })
}

#[derive(Serialize)]
pub struct Component {
    name: String,
    version: String,
}

/// Lu dans les fichiers de verrouillage qui ont servi à construire cette version.
#[tauri::command]
pub fn components() -> Vec<Component> {
    let mut out = vec![];
    for block in include_str!("../../../../Cargo.lock")
        .split("[[package]]")
        .skip(1)
    {
        let value = |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(" = \""))
                .map(|v| v.trim_end_matches('"').to_string())
        };
        if let (Some(name), Some(version)) = (value("name"), value("version")) {
            out.push(Component { name, version });
        }
    }
    let lock: serde_json::Value =
        serde_json::from_str(include_str!("../../package-lock.json")).unwrap_or_default();
    for (path, entry) in lock["packages"].as_object().into_iter().flatten() {
        let Some(name) = path.rsplit_once("node_modules/").map(|(_, n)| n) else {
            continue;
        };
        if entry["dev"].as_bool() == Some(true) {
            continue;
        }
        out.push(Component {
            name: name.to_string(),
            version: entry["version"].as_str().unwrap_or_default().to_string(),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.version.cmp(&b.version)));
    out
}

#[tauri::command(async)]
pub fn diagnostic_export(app: Shared<'_>, handle: AppHandle) -> Result<String> {
    let default = exports::default_folder(&handle)?;
    with(&app, |s| {
        let now = crate::now();
        let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        let report = diagnostics::report(&s.store, env!("CARGO_PKG_VERSION"), &system, now)?;
        let folder = exports::folder(&s.store, default)?;
        let file = folder.join(format!("rapport-technique-{now}.txt"));
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&file, report))
            .map_err(|_| Failure::code("disk"))?;
        Ok(file.display().to_string())
    })
}
