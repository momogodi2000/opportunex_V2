//! Commandes d'aide IA. La session doit être ouverte ; rien ne part sans demande explicite.
use crate::{work::with, App, Failure};
use opportunex_core::{
    account::AccountError,
    ai::{self, Provider, Task},
    privacy, profile,
    store::Store,
};
use serde::Serialize;
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Manager, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

pub(crate) fn file(handle: &AppHandle) -> Result<PathBuf> {
    Ok(handle
        .path()
        .app_local_data_dir()
        .map_err(|_| Failure::code("disk"))?
        .join(".env"))
}

/// Relu à chaque demande : la personne peut modifier le fichier à tout moment.
fn providers(app: &App, handle: &AppHandle) -> Result<Vec<Provider>> {
    let text = std::fs::read_to_string(file(handle)?).unwrap_or_default();
    let mut env = ai::parse_env(&text);
    // La clé rangée dans le coffre sert quand le fichier n'en donne pas.
    if !env.contains_key(KEY_NAME) {
        if let Some(key) = with(app, |s| {
            Ok(s.store.setting(SEALED).map_err(AccountError::from)?)
        })?
        .filter(|k| !k.is_empty())
        {
            env.insert(KEY_NAME.into(), key);
        }
    }
    Ok(ai::providers(&env))
}

const KEY_NAME: &str = "ANTHROPIC_API_KEY";
const SEALED: &str = "secret_ai_key";

/// Range la clé du fichier .env dans le coffre chiffré, puis l'efface du fichier.
#[tauri::command]
pub fn ai_key_protect(app: Shared<'_>, handle: AppHandle) -> Result<()> {
    let path = file(&handle)?;
    let text = std::fs::read_to_string(&path).map_err(|_| Failure::code("disk"))?;
    let key = ai::parse_env(&text)
        .remove(KEY_NAME)
        .ok_or(Failure::code("input"))?;
    with(&app, |s| {
        s.store
            .set_setting(SEALED, &key)
            .map_err(AccountError::from)?;
        privacy::record(&s.store, "ai_key", "protected", crate::now())?;
        Ok(())
    })?;
    // La clé n'est retirée du fichier qu'une fois écrite dans le coffre.
    std::fs::write(&path, ai::without(&text, KEY_NAME)).map_err(|_| Failure::code("disk"))
}

#[tauri::command]
pub fn ai_key_forget(app: Shared<'_>) -> Result<()> {
    with(&app, |s| {
        s.store
            .c
            .execute_batch("PRAGMA secure_delete=ON")
            .map_err(AccountError::from)?;
        s.store
            .set_setting(SEALED, "")
            .map_err(AccountError::from)?;
        Ok(())
    })
}

const OFF: &str = "ai_off";

fn switched_off(store: &Store) -> Result<bool> {
    Ok(store.setting(OFF).map_err(AccountError::from)?.as_deref() == Some("1"))
}

/// Coupe ou rétablit tout envoi à une IA, quel que soit le fichier .env.
#[tauri::command]
pub fn ai_switch(app: Shared<'_>, off: bool) -> Result<()> {
    with(&app, |s| {
        s.store
            .set_setting(OFF, if off { "1" } else { "0" })
            .map_err(AccountError::from)?;
        privacy::record(
            &s.store,
            "ai_switch",
            if off { "off" } else { "on" },
            crate::now(),
        )?;
        Ok(())
    })
}

#[derive(Serialize)]
pub struct Status {
    off: bool,
    providers: Vec<String>,
    path: String,
    /// La clé est lisible dans le fichier .env.
    exposed: bool,
    /// Une clé est rangée dans le coffre chiffré.
    sealed: bool,
}

#[tauri::command]
pub fn ai_status(app: Shared<'_>, handle: AppHandle) -> Result<Status> {
    let off = with(&app, |s| switched_off(&s.store))?;
    let found = if off {
        vec![]
    } else {
        providers(&app, &handle)?
    };
    let exposed = ai::parse_env(&std::fs::read_to_string(file(&handle)?).unwrap_or_default())
        .contains_key(KEY_NAME);
    let sealed = with(&app, |s| {
        Ok(s.store.setting(SEALED).map_err(AccountError::from)?)
    })?
    .is_some_and(|k| !k.is_empty());
    Ok(Status {
        off,
        providers: found.iter().map(Provider::name).collect(),
        path: file(&handle)?.display().to_string(),
        exposed,
        sealed,
    })
}

#[derive(Serialize)]
pub struct Reply {
    text: String,
    by: String,
}

#[tauri::command]
pub async fn ai_assist(
    app: Shared<'_>,
    handle: AppHandle,
    task: String,
    lang: String,
    text: String,
) -> Result<Reply> {
    let providers = providers(&app, &handle)?;
    crate::blocking(app, move |a| {
        let task_name = task;
        let task = Task::from_id(&task_name).ok_or_else(|| Failure::code("input"))?;
        // La session n'est pas tenue pendant l'appel réseau.
        let (sent, hidden) = with(a, |s| {
            if switched_off(&s.store)? {
                return Err(Failure::code("ainone"));
            }
            let owner = profile::load(&s.store)?.name;
            let (sent, hidden) = ai::scrub(&text, &[&s.name, &owner]);
            // L'envoi est inscrit avant de partir.
            let to = providers
                .iter()
                .map(Provider::name)
                .collect::<Vec<_>>()
                .join(", ");
            let detail = format!("{to} ; {task_name} ; {} caractères", sent.chars().count());
            privacy::record(&s.store, "ai_send", &detail, crate::now())?;
            Ok((sent, hidden))
        })?;
        let (text, by) =
            ai::assist(&providers, task, &lang, &sent).map_err(|e| Failure::code(e.code()))?;
        Ok(Reply {
            text: ai::restore(&text, &hidden),
            by,
        })
    })
    .await
}
