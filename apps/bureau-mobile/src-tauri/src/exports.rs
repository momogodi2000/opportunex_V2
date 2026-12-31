//! Commandes d'export. Les fichiers sont écrits par le moteur, jamais par l'interface.
use crate::{work::with, App, Failure};
use opportunex_core::privacy;
use opportunex_core::{
    account::AccountError,
    export::{self, Format},
    store::Store,
};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};
use tauri::{AppHandle, Manager, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;
const KEY: &str = "export_folder";

/// Documents, sauf si l'écriture y est refusée (« accès contrôlé aux dossiers » de Windows) :
/// les fichiers vont alors dans Téléchargements, et leur chemin est toujours affiché.
pub(crate) fn home_folder(handle: &AppHandle) -> Result<PathBuf> {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    if let Some(found) = HOME.get() {
        return Ok(found.clone());
    }
    let disk = |_| Failure::code("disk");
    let documents = handle.path().document_dir().map_err(disk)?;
    let found = if writable(&documents.join("Opportunex")) {
        documents
    } else {
        handle.path().download_dir().map_err(disk)?
    };
    Ok(HOME.get_or_init(|| found).clone())
}

fn writable(folder: &std::path::Path) -> bool {
    let probe = folder.join(format!(".essai-{}", std::process::id()));
    let done = std::fs::create_dir_all(folder).is_ok() && std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    done
}

pub(crate) fn default_folder(handle: &AppHandle) -> Result<PathBuf> {
    Ok(home_folder(handle)?.join("Opportunex").join("Exports"))
}

fn chosen(store: &Store) -> Result<String> {
    Ok(store
        .setting(KEY)
        .map_err(AccountError::from)?
        .unwrap_or_default())
}

pub(crate) fn folder(store: &Store, default: PathBuf) -> Result<PathBuf> {
    let chosen = chosen(store)?;
    Ok(if chosen.is_empty() {
        default
    } else {
        PathBuf::from(chosen)
    })
}

#[derive(serde::Serialize)]
pub struct View {
    folder: String,
    default_folder: String,
}

#[tauri::command(async)]
pub fn export_view(app: Shared<'_>, handle: AppHandle) -> Result<View> {
    let default_folder = default_folder(&handle)?.display().to_string();
    with(&app, |s| {
        Ok(View {
            folder: chosen(&s.store)?,
            default_folder,
        })
    })
}

/// Écrit tout le profil ; le dossier choisi est retenu pour les exports suivants.
#[tauri::command(async)]
pub fn export_all(app: Shared<'_>, handle: AppHandle, folder_path: String) -> Result<String> {
    let wanted = folder_path.trim().to_string();
    if !wanted.is_empty() && !PathBuf::from(&wanted).is_absolute() {
        return Err(Failure::code("folder"));
    }
    let default = default_folder(&handle)?;
    with(&app, |s| {
        s.store
            .set_setting(KEY, &wanted)
            .map_err(AccountError::from)?;
        let target = export::everything(s, &folder(&s.store, default)?, crate::now())
            .map_err(|e| Failure::code(e.code()))?;
        privacy::record(
            &s.store,
            "export",
            "toutes les données, en clair",
            crate::now(),
        )?;
        Ok(target.display().to_string())
    })
}

/// Écrit une annonce dans un fichier à remettre à un autre appareil.
#[tauri::command(async)]
pub fn share_export(app: Shared<'_>, handle: AppHandle, opportunity: i64) -> Result<String> {
    let default = default_folder(&handle)?;
    with(&app, |s| {
        let item = opportunex_core::veille::item(&s.store, opportunity, crate::now())?;
        let folder = folder(&s.store, default)?;
        let file = folder.join(format!("annonce-{opportunity}-{}.json", crate::now()));
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&file, opportunex_core::share::write(&item)))
            .map_err(|_| Failure::code("disk"))?;
        Ok(file.display().to_string())
    })
}

#[tauri::command(async)]
pub fn export_selection(
    app: Shared<'_>,
    handle: AppHandle,
    ids: Vec<i64>,
    format: String,
) -> Result<String> {
    let default = default_folder(&handle)?;
    let format = match format.as_str() {
        "csv" => Format::Csv,
        "xlsx" => Format::Xlsx,
        "json" => Format::Json,
        _ => return Err(Failure::code("input")),
    };
    with(&app, |s| {
        let file = export::selection(
            &s.store,
            &ids,
            format,
            &folder(&s.store, default)?,
            crate::now(),
        )
        .map_err(|e| Failure::code(e.code()))?;
        privacy::record(
            &s.store,
            "export",
            &format!("{} annonces", ids.len()),
            crate::now(),
        )?;
        Ok(file.display().to_string())
    })
}

/// Écrit un fichier neuf dans le dossier d'export et rend son chemin.
pub(crate) fn write(
    folder: &std::path::Path,
    stem: &str,
    extension: &str,
    content: &[u8],
) -> Result<String> {
    let io = |_| Failure::code("disk");
    std::fs::create_dir_all(folder).map_err(io)?;
    let mut stem = export::safe_name(stem);
    if stem.is_empty() {
        stem = "document".into();
    }
    let path =
        export::create(folder, &stem, extension, content).map_err(|e| Failure::code(e.code()))?;
    Ok(path.display().to_string())
}
