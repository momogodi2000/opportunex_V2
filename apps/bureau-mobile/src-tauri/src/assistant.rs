//! Commandes d'aide IA. La session doit être ouverte ; rien ne part sans demande explicite.
use crate::{work::with, App, Failure};
use opportunex_core::{
    account::AccountError,
    ai::{self, Provider, Task},
    privacy, profile,
    store::Store,
};
use serde::Serialize;
use std::collections::HashMap;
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

/// Clé Gemini fixée à la compilation, hors de git, et brouillée pour ne pas figurer en
/// clair dans le fichier distribué. Ce n'est pas un secret : qui analyse le programme la
/// retrouve et peut consommer son quota. Aucune clé de paiement n'est jamais intégrée.
const GEMINI: &str = match option_env!("OPX_GEMINI_KEY") {
    Some(key) => key,
    None => "",
};
const HIDDEN: [u8; GEMINI.len()] = scramble(GEMINI.as_bytes());

const fn scramble<const N: usize>(plain: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = plain[i] ^ (0x5a ^ (i as u8).wrapping_mul(31));
        i += 1;
    }
    out
}

/// Ce que la personne écrit dans son fichier l'emporte sur les valeurs livrées.
pub(crate) fn with_built_in(mut env: HashMap<String, String>) -> HashMap<String, String> {
    let key = String::from_utf8(scramble::<{ HIDDEN.len() }>(&HIDDEN).to_vec());
    // L'adresse et la clé publique du service de dons ne sont pas confidentielles.
    for (name, value) in [
        ("GEMINI_API_KEY", key.ok().as_deref()),
        ("OPX_DONS_URL", option_env!("OPX_DONS_URL")),
        (
            "OPX_DONS_CLE_PUBLIQUE",
            option_env!("OPX_DONS_CLE_PUBLIQUE"),
        ),
    ] {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            env.entry(name.into()).or_insert_with(|| value.into());
        }
    }
    env
}

/// Relu à chaque demande : la personne peut modifier le fichier à tout moment.
fn providers(app: &App, handle: &AppHandle) -> Result<Vec<Provider>> {
    let text = std::fs::read_to_string(file(handle)?).unwrap_or_default();
    let mut env = ai::parse_env(&text);
    // Une clé rangée dans le coffre sert quand le fichier n'en donne pas.
    for (name, sealed) in KEYS {
        if !env.contains_key(name) {
            if let Some(key) = stored(app, sealed)? {
                env.insert(name.into(), key);
            }
        }
    }
    Ok(ai::providers(&with_built_in(env)))
}

/// Clés lues dans le fichier .env, et leur place dans le coffre chiffré.
const KEYS: [(&str, &str); 3] = [
    ("ANTHROPIC_API_KEY", "secret_ai_key"),
    ("GEMINI_API_KEY", "secret_gemini_key"),
    ("OPENAI_API_KEY", "secret_openai_key"),
];

fn stored(app: &App, sealed: &str) -> Result<Option<String>> {
    with(app, |s| {
        Ok(s.store.setting(sealed).map_err(AccountError::from)?)
    })
    .map(|v| v.filter(|k| !k.is_empty()))
}

/// Range les clés du fichier .env dans le coffre chiffré, puis les efface du fichier.
#[tauri::command]
pub fn ai_key_protect(app: Shared<'_>, handle: AppHandle) -> Result<()> {
    let path = file(&handle)?;
    let mut text = std::fs::read_to_string(&path).map_err(|_| Failure::code("disk"))?;
    let mut env = ai::parse_env(&text);
    let found: Vec<(&str, &str, String)> = KEYS
        .iter()
        .filter_map(|&(name, sealed)| env.remove(name).map(|key| (name, sealed, key)))
        .collect();
    if found.is_empty() {
        return Err(Failure::code("input"));
    }
    with(&app, |s| {
        for (_, sealed, key) in &found {
            s.store
                .set_setting(sealed, key)
                .map_err(AccountError::from)?;
        }
        privacy::record(&s.store, "ai_key", "protected", crate::now())?;
        Ok(())
    })?;
    // Une clé n'est retirée du fichier qu'une fois écrite dans le coffre.
    for (name, ..) in &found {
        text = ai::without(&text, name);
    }
    std::fs::write(&path, text).map_err(|_| Failure::code("disk"))
}

#[tauri::command]
pub fn ai_key_forget(app: Shared<'_>) -> Result<()> {
    with(&app, |s| {
        s.store
            .c
            .execute_batch("PRAGMA secure_delete=ON")
            .map_err(AccountError::from)?;
        for (_, sealed) in KEYS {
            s.store
                .set_setting(sealed, "")
                .map_err(AccountError::from)?;
        }
        Ok(())
    })
}

const OFF: &str = "ai_off";
const USAGE: &str = "ai_usage";

/// Compte une demande avant qu'elle parte ; refuse au-delà des limites.
fn spend(s: &crate::Session, daily: Option<&str>) -> Result<()> {
    let state = s
        .store
        .setting(USAGE)
        .map_err(AccountError::from)?
        .unwrap_or_default();
    let next = ai::count(&state, crate::now(), daily).map_err(|e| Failure::code(e.code()))?;
    s.store
        .set_setting(USAGE, &next)
        .map_err(AccountError::from)?;
    Ok(())
}

fn daily_limit(handle: &AppHandle) -> Result<Option<String>> {
    Ok(
        ai::parse_env(&std::fs::read_to_string(file(handle)?).unwrap_or_default())
            .remove("AI_DAILY_LIMIT"),
    )
}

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
    let written = ai::parse_env(&std::fs::read_to_string(file(&handle)?).unwrap_or_default());
    let exposed = KEYS.iter().any(|(name, _)| written.contains_key(*name));
    let mut sealed = false;
    for (_, place) in KEYS {
        sealed |= stored(&app, place)?.is_some();
    }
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

#[derive(Serialize)]
pub struct Probe {
    name: String,
    /// Vide si la liaison fonctionne, sinon le code de l'erreur.
    error: &'static str,
}

/// Essaie chaque fournisseur réglé avec un mot fixe.
#[tauri::command]
pub async fn ai_test(app: Shared<'_>, handle: AppHandle) -> Result<Vec<Probe>> {
    let providers = providers(&app, &handle)?;
    let daily = daily_limit(&handle)?;
    crate::blocking(app, move |a| {
        with(a, |s| {
            if switched_off(&s.store)? {
                return Err(Failure::code("ainone"));
            }
            spend(s, daily.as_deref())?;
            privacy::record(&s.store, "ai_test", "OK", crate::now())?;
            Ok(())
        })?;
        Ok(providers
            .iter()
            .map(|p| Probe {
                name: p.name(),
                error: ai::probe(p).err().map_or("", |e| e.code()),
            })
            .collect())
    })
    .await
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
    let daily = daily_limit(&handle)?;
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
            spend(s, daily.as_deref())?;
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
