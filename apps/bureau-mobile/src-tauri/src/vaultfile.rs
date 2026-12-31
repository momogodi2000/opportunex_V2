//! Commandes de sauvegarde et de restauration, et sauvegarde automatique.
use crate::{work::same_session, work::session_id, work::with, App, Failure, Status};
use opportunex_core::{
    account::AccountError,
    backup::{self, Plan, Secret},
    watch,
};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

fn default_folder(handle: &AppHandle) -> Result<PathBuf> {
    Ok(crate::exports::home_folder(handle)?
        .join("Opportunex")
        .join("Sauvegardes"))
}

fn folder_of(handle: &AppHandle, plan: &Plan) -> Result<PathBuf> {
    if plan.folder.is_empty() {
        return default_folder(handle);
    }
    let folder = PathBuf::from(&plan.folder);
    if folder.is_absolute() {
        Ok(folder)
    } else {
        Err(Failure::code("folder"))
    }
}

/// Sauvegarde maintenant, puis retire les plus anciennes au-delà du nombre voulu.
fn run(app: &App, handle: &AppHandle, id: &str) -> Result<String> {
    same_session(app, id, |s| {
        let mut plan = Plan::load(&s.store).map_err(AccountError::from)?;
        let folder = folder_of(handle, &plan)?;
        let now = crate::now();
        let file = app.accounts.backup(s, &folder, now)?;
        plan.last_at = now;
        plan.last_file = file.display().to_string();
        plan.save(&s.store).map_err(AccountError::from)?;
        // La sauvegarde neuve est faite : un ancien fichier bloqué n'est pas un échec.
        let _ = backup::rotate(&folder, &s.id, plan.keep as usize);
        Ok(plan.last_file)
    })
}

/// Appelée par la veille : une sauvegarde due mais impossible est signalée.
pub fn automatic(app: &App, handle: &AppHandle, id: &str) -> Result<()> {
    let plan = same_session(app, id, |s| {
        Ok(Plan::load(&s.store).map_err(AccountError::from)?)
    })?;
    if plan.due(crate::now()) && run(app, handle, id).is_err() {
        let folder = folder_of(handle, &plan).unwrap_or_default();
        same_session(app, id, |s| {
            Ok(watch::backup_failed(
                &s.store,
                &folder.display().to_string(),
                crate::now(),
            )?)
        })?;
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct View {
    plan: Plan,
    default_folder: String,
}

#[tauri::command]
pub fn backup_view(app: Shared<'_>, handle: AppHandle) -> Result<View> {
    let default_folder = default_folder(&handle)?.display().to_string();
    with(&app, |s| {
        Ok(View {
            plan: Plan::load(&s.store).map_err(AccountError::from)?,
            default_folder,
        })
    })
}

#[tauri::command]
pub fn backup_settings(app: Shared<'_>, folder: String, every_days: u32, keep: u32) -> Result<()> {
    let folder = folder.trim().to_string();
    if !folder.is_empty() && !PathBuf::from(&folder).is_absolute() {
        return Err(Failure::code("folder"));
    }
    with(&app, |s| {
        let mut plan = Plan::load(&s.store).map_err(AccountError::from)?;
        plan.folder = folder;
        plan.every_days = every_days.min(90);
        plan.keep = keep.clamp(1, 50);
        Ok(plan.save(&s.store).map_err(AccountError::from)?)
    })
}

#[tauri::command]
pub async fn backup_now(app: Shared<'_>, handle: AppHandle) -> Result<String> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        let done = run(a, &handle, &id)?;
        crate::work::with(a, |s| {
            opportunex_core::privacy::record(
                &s.store,
                "backup",
                "sauvegarde chiffrée",
                crate::now(),
            )?;
            Ok(())
        })?;
        Ok(done)
    })
    .await
}

/// Restaure dans un nouveau profil et l'ouvre. Avec une phrase, `password` devient le
/// nouveau mot de passe.
#[tauri::command]
pub async fn vault_restore(
    app: Shared<'_>,
    file: Vec<u8>,
    phrase: Option<String>,
    password: String,
) -> Result<Status> {
    crate::blocking(app, move |a| {
        let secret = match &phrase {
            Some(phrase) => Secret::Phrase {
                phrase,
                new_password: &password,
            },
            None => Secret::Password(&password),
        };
        // Ici, « endommagé » désigne le fichier choisi, pas un profil.
        let session = a.accounts.restore(&file, secret).map_err(|e| match e {
            AccountError::Corrupt => Failure::code("backup"),
            other => other.into(),
        })?;
        a.start(session)
    })
    .await
}
