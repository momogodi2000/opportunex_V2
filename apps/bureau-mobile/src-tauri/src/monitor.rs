//! Exécution de la veille, notifications du système et options d'arrière-plan.
use crate::{work::same_session, work::session_id, work::with, App, Failure};
use opportunex_core::{
    autopilot, fetch, maincv, profile, usage,
    veille::{self, Source},
    watch::{self, Alert, Run, Settings, Watch},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, collections::HashMap, path::PathBuf, sync::Arc};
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
        let mut sources = watch::sources_to_read(&s.store, &watches, now)?;
        if only.is_none()
            && !usage::load(&s.store, now)
                .map_err(data)?
                .automatic_allowed()
        {
            sources.clear();
        }
        Ok((watches, sources))
    })?;
    let mut outcome: HashMap<i64, bool> = HashMap::new();
    for source in &sources {
        let prior = same_session(app, id, |s| Ok(veille::cache(&s.store, &source.url)?))?;
        let started = std::time::Instant::now();
        let read = fetch::discover_cached(&source.url, &prior)
            .map(|(url, items, kept)| ((url, items), kept));
        let ms = started.elapsed().as_millis();
        let (read, kept) = match read {
            Ok((found, kept)) => (Ok(found), Some(kept)),
            Err(e) => (Err(e), None),
        };
        same_session(app, id, |s| {
            if let Some(kept) = &kept {
                veille::save_cache(&s.store, &source.url, kept)?;
            }
            save_reading(&s.store, source, &read)?;
            veille::timing(&s.store, &source.url, ms)?;
            Ok(())
        })?;
        outcome.insert(source.id, read.is_ok());
    }
    same_session(app, id, |s| {
        usage::flush(&s.store, crate::now()).map_err(data)?;
        Ok(())
    })?;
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
                &maincv::search_profile(&s.store, profile::load(&s.store)?)
                    .map_err(opportunex_core::account::AccountError::from)?,
                w,
                (ok.len() as u32, failed.len() as u32),
                crate::now(),
            )?)
        })?;
    }
    Ok(found)
}

/// Un passage de la recherche automatique : lectures en parallèle, sans retenir la session,
/// et un seul flux à la fois par site.
fn discovery(app: &App, id: &str, forced: bool) -> Result<u32> {
    let _one = app.collecting.lock().unwrap_or_else(|e| e.into_inner());
    let started = crate::now();
    let (planned, saver): (Vec<opportunex_core::data::Source>, bool) =
        same_session(app, id, |s| {
            let data_use = usage::load(&s.store, started).map_err(data)?;
            let auto = autopilot::load(&s.store)?;
            let due =
                auto.enabled && auto.next_run <= started as i64 && data_use.automatic_allowed();
            if !forced && !due {
                return Ok((vec![], false));
            }
            let who = maincv::search_profile(&s.store, profile::load(&s.store)?)
                .map_err(opportunex_core::account::AccountError::from)?;
            let mut planned: Vec<_> = autopilot::plan(&app.data, &who, &auto, started)
                .into_iter()
                .cloned()
                .collect();
            if data_use.saver {
                planned.truncate(usage::SAVER_FEEDS);
            }
            Ok((planned, data_use.saver))
        })?;
    if planned.is_empty() && !forced {
        return Ok(0);
    }
    let priors: HashMap<&str, fetch::Cache> = same_session(app, id, |s| {
        planned
            .iter()
            .map(|p| Ok((p.url.as_str(), veille::cache(&s.store, &p.url)?)))
            .collect()
    })?;
    let priors = &priors;
    let mut hosts: BTreeMap<String, Vec<&opportunex_core::data::Source>> = BTreeMap::new();
    for source in &planned {
        let host = source.url.split('/').nth(2).unwrap_or_default().to_string();
        hosts.entry(host).or_default().push(source);
    }
    // En mode économie, un seul flux à la fois.
    let width = if saver { 1 } else { 6 };
    let mut lanes: Vec<Vec<_>> = (0..width).map(|_| vec![]).collect();
    for (n, group) in hosts.into_values().enumerate() {
        lanes[n % width].extend(group);
    }
    let reads: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = lanes
            .iter()
            .map(|lane| {
                scope.spawn(move || {
                    lane.iter()
                        .map(|source| {
                            let prior = &priors[source.url.as_str()];
                            (*source, fetch::discover_cached(&source.url, prior))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default())
            .collect()
    });
    let (mut read, mut failed) = (0, 0);
    for (source, result) in reads {
        let ok = same_session(app, id, |s| {
            let result = match &result {
                Ok((url, items, kept)) => {
                    veille::save_cache(&s.store, &source.url, kept)?;
                    Ok((url.clone(), items.clone()))
                }
                Err(e) => Err(e.code()),
            };
            Ok(autopilot::record(&s.store, source, result, crate::now())?)
        })?;
        if ok {
            read += 1;
        } else {
            failed += 1;
        }
    }
    same_session(app, id, |s| {
        usage::flush(&s.store, crate::now()).map_err(data)?;
        Ok(autopilot::finish(
            &s.store,
            &app.data,
            &maincv::search_profile(&s.store, profile::load(&s.store)?)
                .map_err(opportunex_core::account::AccountError::from)?,
            (read, failed),
            started,
            crate::now(),
        )?)
    })
}

fn data<E>(e: E) -> Failure
where
    opportunex_core::account::AccountError: From<E>,
{
    opportunex_core::account::AccountError::from(e).into()
}

#[tauri::command]
pub fn data_view(app: Shared<'_>) -> Result<usage::Usage> {
    with(&app, |s| usage::flush(&s.store, crate::now()).map_err(data))
}

#[tauri::command]
pub fn data_save(app: Shared<'_>, saver: bool, cap_mb: u32) -> Result<()> {
    with(&app, |s| {
        usage::configure(&s.store, saver, cap_mb, crate::now()).map_err(data)
    })
}

#[derive(Serialize)]
pub struct Found {
    #[serde(flatten)]
    item: veille::Item,
    score: Option<u32>,
}

#[derive(Serialize)]
pub struct AutoView {
    enabled: bool,
    every_hours: u32,
    min_score: u32,
    next_run: i64,
    last_run: i64,
    last_read: u32,
    last_failed: u32,
    last_found: u32,
    /// Flux du catalogue qui correspondent au profil.
    feeds: usize,
    goals: usize,
    matches: Vec<Found>,
}

#[tauri::command(async)]
pub fn autopilot_view(app: Shared<'_>) -> Result<AutoView> {
    with(&app, |s| {
        let now = crate::now();
        let auto = autopilot::load(&s.store)?;
        let who = maincv::search_profile(&s.store, profile::load(&s.store)?)
            .map_err(opportunex_core::account::AccountError::from)?;
        Ok(AutoView {
            enabled: auto.enabled,
            every_hours: auto.every_hours,
            min_score: auto.min_score,
            next_run: auto.next_run,
            last_run: auto.last_run,
            last_read: auto.last_read,
            last_failed: auto.last_failed,
            last_found: auto.last_found,
            feeds: autopilot::count(&app.data, &who, &auto),
            goals: who.goals.len(),
            matches: autopilot::matches(&s.store, &app.data, &who, now)?
                .into_iter()
                .map(|f| Found {
                    item: f.item,
                    score: f.score,
                })
                .collect(),
        })
    })
}

#[tauri::command]
pub fn autopilot_save(
    app: Shared<'_>,
    enabled: bool,
    every_hours: u32,
    min_score: u32,
) -> Result<()> {
    with(&app, |s| {
        Ok(autopilot::configure(
            &s.store,
            enabled,
            every_hours,
            min_score,
            crate::now(),
        )?)
    })
}

#[tauri::command]
pub async fn autopilot_run(app: Shared<'_>) -> Result<u32> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        discovery(a, &id, true)
    })
    .await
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
        Err(e) => veille::record_failure(store, source.id, e.code(), now)?,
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
        ("auto", false) => "Opportunité pour vous",
        ("auto", true) => "Opportunity for you",
        ("due", false) => "Clôture proche",
        ("due", true) => "Deadline approaching",
        ("changed", false) => "Annonce suivie modifiée",
        ("changed", true) => "Tracked notice changed",
        ("backup", false) => "Sauvegarde impossible",
        ("backup", true) => "Backup failed",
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
    discovery(app, &id, false)?;
    crate::vaultfile::automatic(app, handle, &id)?;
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

#[tauri::command(async)]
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
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let dir = match config {
        Some(config) => config,
        None => PathBuf::from(
            std::env::var_os("HOME").ok_or_else(|| std::io::Error::other("HOME absent"))?,
        )
        .join(".config"),
    }
    .join("autostart");
    let file = dir.join("opportunex.desktop");
    if enable {
        std::fs::create_dir_all(dir)?;
        // Dans une AppImage, l'exécutable courant est dans un montage temporaire :
        // il faut relancer le fichier .AppImage lui-même.
        let exe = match std::env::var_os("APPIMAGE") {
            Some(image) => PathBuf::from(image),
            None => std::env::current_exe()?,
        };
        std::fs::write(
            file,
            format!(
                "[Desktop Entry]\nType=Application\nName=Opportunex\nExec={} --reduit\n",
                exec_argument(&exe.display().to_string())
            ),
        )
    } else if file.exists() {
        std::fs::remove_file(file)
    } else {
        Ok(())
    }
}

/// Argument d'une ligne Exec (spécification Desktop Entry) : guillemets, puis les
/// caractères réservés échappés pour la ligne puis pour la valeur.
#[cfg(any(target_os = "linux", test))]
fn exec_argument(path: &str) -> String {
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_ligne_exec_echappe_les_caracteres_reserves() {
        assert_eq!(
            super::exec_argument("/opt/Mes Apps/o"),
            "\"/opt/Mes Apps/o\""
        );
        assert_eq!(super::exec_argument("/a$b%c"), "\"/a\\\\$b%%c\"");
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
