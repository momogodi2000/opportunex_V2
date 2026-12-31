//! Mises à jour : l'interface ne fournit ni adresse ni fichier. Tout vient du manifeste
//! signé vérifié par le moteur, et l'installation attend une confirmation.
use crate::Failure;
use opportunex_core::update::{self, Asset, Query, Trust, UpdateError};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};
use tauri::{AppHandle, Manager, State};

type Result<T> = std::result::Result<T, Failure>;

/// Clé publique du portail, fixée à la compilation.
const KEY: Option<&str> = option_env!("MONTHE_UPDATE_PUBKEY");

#[derive(Default)]
struct Found {
    asset: Option<Asset>,
    file: Option<PathBuf>,
}

#[derive(Default)]
pub struct Updates {
    found: Mutex<Found>,
    /// Un seul téléchargement à la fois.
    busy: Mutex<()>,
    received: AtomicU64,
}
impl Updates {
    fn found(&self) -> MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(|e| e.into_inner())
    }
}
type Shared<'a> = State<'a, Arc<Updates>>;

fn failed(e: UpdateError) -> Failure {
    Failure::code(e.code())
}

#[derive(Serialize)]
pub struct Offer {
    version: String,
    notes: String,
    mandatory: bool,
    trust: Trust,
    /// Un paquet signé convient à ce poste.
    downloadable: bool,
    size: u64,
}

#[derive(Serialize)]
pub struct View {
    current: &'static str,
    available: bool,
    update: Option<Offer>,
}

#[tauri::command]
pub async fn update_check(updates: Shared<'_>, channel: String) -> Result<View> {
    let updates = updates.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !matches!(channel.as_str(), "stable" | "preview") {
            return Err(Failure::code("input"));
        }
        let platform = update::platform().ok_or_else(|| Failure::code("platform"))?;
        let current = env!("CARGO_PKG_VERSION");
        let query = Query {
            platform,
            current,
            channel: &channel,
        };
        let check = update::check(query, update::public_key(KEY).as_ref()).map_err(failed)?;
        let mut chosen = None;
        let offer = check.update.map(|u| {
            chosen = update::package_kind()
                .and_then(|kind| update::pick(&u.assets, kind))
                .cloned();
            Offer {
                downloadable: chosen.is_some(),
                size: chosen.as_ref().map_or(0, |a| a.size),
                version: u.version,
                notes: u.notes,
                mandatory: u.mandatory,
                trust: u.trust,
            }
        });
        let mut found = updates.found();
        if found.asset != chosen {
            found.file = None;
            found.asset = chosen;
        }
        Ok(View {
            current,
            available: check.available,
            update: offer,
        })
    })
    .await
    .map_err(|_| crate::INTERNAL)?
}

#[tauri::command]
pub fn update_progress(updates: Shared<'_>) -> u64 {
    updates.received.load(Ordering::Relaxed)
}

/// Télécharge et vérifie le paquet du dernier contrôle ; rend son chemin.
#[tauri::command]
pub async fn update_download(updates: Shared<'_>, handle: AppHandle) -> Result<String> {
    let updates = updates.inner().clone();
    let folder = handle
        .path()
        .app_cache_dir()
        .map_err(|_| Failure::code("disk"))?
        .join("mises-a-jour");
    tauri::async_runtime::spawn_blocking(move || {
        let _one = updates
            .busy
            .try_lock()
            .map_err(|_| Failure::code("updatebusy"))?;
        let asset = updates.found().asset.clone();
        let asset = asset.ok_or_else(|| Failure::code("input"))?;
        let origin = update::ORIGIN
            .parse()
            .map_err(|_| Failure::code("internal"))?;
        updates.received.store(0, Ordering::Relaxed);
        let file = update::download(&origin, &asset, &folder, &|n| {
            updates.received.store(n, Ordering::Relaxed)
        })
        .map_err(failed)?;
        let text = file.display().to_string();
        updates.found().file = Some(file);
        Ok(text)
    })
    .await
    .map_err(|_| crate::INTERNAL)?
}

/// Appelée après confirmation. Sous Windows, lance l'installateur (visible) et quitte ;
/// sous Linux, ouvre le dossier du paquet : l'installation reste entre les mains de la
/// personne.
#[tauri::command]
pub fn update_install(updates: Shared<'_>, handle: AppHandle) -> Result<()> {
    let found = updates.found();
    let (Some(asset), Some(file)) = (&found.asset, &found.file) else {
        return Err(Failure::code("input"));
    };
    // Revérifié juste avant : le fichier a pu changer depuis le téléchargement.
    if !update::verified(file, asset) {
        return Err(failed(UpdateError::Mismatch));
    }
    #[cfg(windows)]
    {
        std::process::Command::new(file)
            .spawn()
            .map_err(|_| Failure::code("disk"))?;
        handle.exit(0);
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = handle;
        let folder = file.parent().ok_or_else(|| Failure::code("disk"))?;
        std::process::Command::new("xdg-open")
            .arg(folder)
            .spawn()
            .map(|_| ())
            .map_err(|_| Failure::code("disk"))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = handle;
        Err(Failure::code("platform"))
    }
}
