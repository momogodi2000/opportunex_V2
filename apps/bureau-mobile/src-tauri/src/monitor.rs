//! Exécution de la veille, notifications du système et options d'arrière-plan.
use crate::{work::same_session, work::session_id, work::with, App, Failure};
use opportunex_core::{
    fetch, profile,
    veille::{self, Source},
    watch::{self, Alert, Run, Settings, Watch},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, State,
};
use tauri_plugin_notification::NotificationExt;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;
const TRAY: &str = "main";

/// Lit les sources des veilles dues (ou de celle demandée) puis signale les nouveautés.
/// Le réseau est lu sans retenir la session.
fn collect(app: &App, id: &str, only: Option<i64>) -> Result<u32> {
    let _one = app.collecting.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::now();
    let (watches, sources) = same_session(app, id, |s| {
        let watches: Vec<Watch> = match only {
            Some(w) => watch::list(&s.store)?
                .into_iter()
                .filter(|x| x.id == w)
                .collect(),
            None => watch::due(&s.store, now)?,
        };
        let sources = watch::sources_to_read(&s.store, &watches, now)?;
        Ok((watches, sources))
    })?;
    let mut outcome: HashMap<i64, bool> = HashMap::new();
    for source in &sources {
        let read = fetch::discover(&source.url);
        same_session(app, id, |s| {
            save_reading(&s.store, source, &read)?;
            Ok(())
        })?;
        outcome.insert(source.id, read.is_ok());
    }
    let mut found = 0;
    for w in &watches {
        let mine = outcome
            .iter()
            .filter(|(source, _)| w.sources.is_empty() || w.sources.contains(source));
        let (ok, failed): (Vec<_>, Vec<_>) = mine.partition(|(_, ok)| **ok);
        found += same_session(app, id, |s| {
            Ok(watch::finish(
                &s.store,
                &app.data,
                &profile::load(&s.store)?,
                w,
                (ok.len() as u32, failed.len() as u32),
                crate::now(),
            )?)
        })?;
    }
    Ok(found)
}

fn save_reading(
    store: &opportunex_core::store::Store,
    source: &Source,
    read: &std::result::Result<
        (String, Vec<opportunex_core::extract::FeedItem>),
        fetch::FetchError,
    >,
) -> Result<()> {
    let now = crate::now();
    match read {
        Ok((_, items)) => {
            veille::record(store, &source.name, &source.url, items, now)?;
        }
        Err(e) => veille::record_failure(store, source.id, e.code())?,
    }
    watch::source_result(store, source, read.is_ok(), now)?;
    Ok(())
}

fn message(alerts: &[Alert], lang: &str) -> Option<(String, String)> {
    let english = lang == "en";
    let first = alerts.first()?;
    if alerts.len() > 1 {
        let title = if english {
            format!("{} new alerts", alerts.len())
        } else {
            format!("{} nouvelles alertes", alerts.len())
        };
        return Some((title, first.title.clone()));
    }
    let title = match (first.kind.as_str(), english) {
        ("new", false) => "Nouvelle annonce",
        ("new", true) => "New notice",
        ("due", false) => "Clôture proche",
        ("due", true) => "Deadline approaching",
        ("changed", false) => "Annonce suivie modifiée",
        ("changed", true) => "Tracked notice changed",
        (_, false) => "Source en échec",
        (_, true) => "Source failing",
    };
    let body = if first.kind == "due" {
        format!("{} ({})", first.title, first.detail)
    } else {
        first.title.clone()
    };
    Some((title.into(), body))
}

/// Un passage complet : veilles dues, rappels, notifications.
pub fn tick(app: &App, handle: &AppHandle) -> Result<()> {
    let id = session_id(app)?;
    collect(app, &id, None)?;
    let (alerts, settings) = same_session(app, &id, |s| {
        watch::reminders(&s.store, crate::now())?;
        let settings = watch::settings(&s.store)?;
        Ok((watch::take_unnotified(&s.store)?, settings))
    })?;
    if settings.notifications {
        if let Some((title, body)) = message(&alerts, &settings.lang) {
            handle
                .notification()
                .builder()
                .title(title)
                .body(body)
                .show()
                .map_err(|_| Failure::code("internal"))?;
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct View {
    alerts: Vec<Alert>,
    watches: Vec<Watch>,
    history: Vec<Run>,
    settings: Settings,
    sources: Vec<Source>,
}

#[tauri::command]
pub fn watch_view(app: Shared<'_>) -> Result<View> {
    with(&app, |s| {
        watch::reminders(&s.store, crate::now())?;
        Ok(View {
            alerts: watch::alerts(&s.store)?,
            watches: watch::list(&s.store)?,
            history: watch::history(&s.store)?,
            settings: watch::settings(&s.store)?,
            sources: veille::sources(&s.store)?,
        })
    })
}

#[tauri::command]
pub fn watch_save(app: Shared<'_>, rule: Watch) -> Result<i64> {
    with(&app, |s| Ok(watch::save(&s.store, rule, crate::now())?))
}

#[tauri::command]
pub fn watch_toggle(app: Shared<'_>, watch: i64, active: bool) -> Result<()> {
    with(&app, |s| {
        Ok(watch::set_active(&s.store, watch, active, crate::now())?)
    })
}

#[tauri::command]
pub fn watch_remove(app: Shared<'_>, watch: i64) -> Result<()> {
    with(&app, |s| Ok(watch::remove(&s.store, watch)?))
}

#[tauri::command]
pub async fn watch_run(app: Shared<'_>, watch: i64) -> Result<u32> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        collect(a, &id, Some(watch))
    })
    .await
}

#[tauri::command]
pub fn watch_settings(app: Shared<'_>, settings: Settings) -> Result<()> {
    with(&app, |s| Ok(watch::save_settings(&s.store, settings)?))
}

/// Les notifications suivent la langue affichée.
#[tauri::command]
pub fn watch_language(app: Shared<'_>, lang: String) -> Result<()> {
    with(&app, |s| {
        let mut settings = watch::settings(&s.store)?;
        settings.lang = lang;
        Ok(watch::save_settings(&s.store, settings)?)
    })
}

#[tauri::command]
pub fn alerts_seen(app: Shared<'_>) -> Result<()> {
    with(&app, |s| Ok(watch::mark_seen(&s.store)?))
}

#[tauri::command]
pub fn alerts_unseen(app: Shared<'_>) -> Result<u32> {
    with(&app, |s| Ok(watch::unseen(&s.store)?))
}

/// Options de l'application, communes aux profils et lisibles avant déverrouillage.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Fermer la fenêtre la réduit dans la zone de notification.
    pub background: bool,
    /// Lancer Opportunex à l'ouverture de la session du système.
    pub autostart: bool,
}

fn options_file(handle: &AppHandle) -> Option<PathBuf> {
    Some(
        handle
            .path()
            .app_local_data_dir()
            .ok()?
            .join("options.json"),
    )
}

pub fn options(handle: &AppHandle) -> Options {
    options_file(handle)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
fn autostart(enable: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = std::process::Command::new("reg");
    command.creation_flags(0x0800_0000); // sans fenêtre de console
    if enable {
        let value = format!("\"{}\" --reduit", std::env::current_exe()?.display());
        command.args([
            "add",
            KEY,
            "/v",
            "Opportunex",
            "/t",
            "REG_SZ",
            "/d",
            &value,
            "/f",
        ]);
    } else {
        command.args(["delete", KEY, "/v", "Opportunex", "/f"]);
    }
    let done = command.status()?.success();
    // Supprimer une valeur absente échoue : le résultat voulu est déjà là.
    if done || !enable {
        Ok(())
    } else {
        Err(std::io::Error::other("registre"))
    }
}

#[cfg(target_os = "linux")]
fn autostart(enable: bool) -> std::io::Result<()> {
    let home = std::env::var("HOME").map_err(std::io::Error::other)?;
    let dir = PathBuf::from(home).join(".config/autostart");
    let file = dir.join("opportunex.desktop");
    if enable {
        std::fs::create_dir_all(dir)?;
        let exe = std::env::current_exe()?;
        std::fs::write(
            file,
            format!(
                "[Desktop Entry]\nType=Application\nName=Opportunex\nExec=\"{}\" --reduit\n",
                exe.display()
            ),
        )
    } else if file.exists() {
        std::fs::remove_file(file)
    } else {
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn autostart(_: bool) -> std::io::Result<()> {
    Err(std::io::Error::other("non pris en charge"))
}

/// Affiche ou retire l'icône de la zone de notification.
pub fn apply_tray(handle: &AppHandle, on: bool) -> tauri::Result<()> {
    if !on {
        handle.remove_tray_by_id(TRAY);
        return Ok(());
    }
    if handle.tray_by_id(TRAY).is_some() {
        return Ok(());
    }
    let open = MenuItem::with_id(handle, "open", "Opportunex", true, None::<&str>)?;
    let quit = MenuItem::with_id(handle, "quit", "Quitter / Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Opportunex")
        .menu(&Menu::with_items(handle, &[&open, &quit])?)
        .on_menu_event(|handle, event| match event.id().as_ref() {
            "open" => show(handle),
            "quit" => handle.exit(0),
            _ => {}
        });
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(handle)?;
    Ok(())
}

pub fn show(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn options_load(handle: AppHandle) -> Options {
    options(&handle)
}

#[tauri::command]
pub fn options_save(handle: AppHandle, app: Shared<'_>, value: Options) -> Result<()> {
    // Réglage réservé à une personne qui a ouvert un profil.
    with(&app, |_| Ok(()))?;
    let disk = |_| Failure::code("disk");
    if value.autostart != options(&handle).autostart {
        autostart(value.autostart).map_err(disk)?;
    }
    apply_tray(&handle, value.background).map_err(|_| Failure::code("platform"))?;
    let file = options_file(&handle).ok_or(Failure::code("disk"))?;
    let json = serde_json::to_vec(&value).map_err(|_| Failure::code("internal"))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(disk)?;
    }
    std::fs::write(file, json).map_err(disk)
}
