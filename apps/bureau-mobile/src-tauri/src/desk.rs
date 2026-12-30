//! Commandes du carnet, de l'agenda et du coffre de documents.
use crate::{cvimport, exports, work::with, App, Failure};
use opportunex_core::freelance::{self, Offer, Price};
use opportunex_core::{
    cv::{self, Kind as Line},
    interview, letters, profile,
    records::{self, Entry, Kind, Record},
    vaultdocs::{self, Document},
    veille::{self, VeilleError},
};
use std::collections::BTreeMap;
use std::{sync::Arc, sync::MutexGuard};
use tauri::{AppHandle, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

/// Dans le carnet, « refusé » désigne la saisie, pas une adresse de site.
fn input(e: VeilleError) -> Failure {
    match e {
        VeilleError::Invalid => Failure::code("input"),
        other => other.into(),
    }
}

#[tauri::command]
pub fn record_kinds() -> Vec<Kind> {
    records::KINDS.to_vec()
}

#[tauri::command]
pub fn record_list(app: Shared<'_>, kind: String, query: String) -> Result<Vec<Record>> {
    with(&app, |s| Ok(records::list(&s.store, &kind, &query)?))
}

#[tauri::command]
pub fn record_save(app: Shared<'_>, record: Record) -> Result<i64> {
    with(&app, |s| {
        records::save(&s.store, record, crate::now()).map_err(input)
    })
}

#[tauri::command]
pub fn record_remove(app: Shared<'_>, record: i64) -> Result<()> {
    with(&app, |s| Ok(records::remove(&s.store, record)?))
}

/// Fiche écrite en document Word ; les intitulés viennent de l'écran, dans sa langue.
#[tauri::command]
pub fn record_export(
    app: Shared<'_>,
    handle: AppHandle,
    record: i64,
    labels: BTreeMap<String, String>,
) -> Result<String> {
    let default = exports::default_folder(&handle)?;
    with(&app, |s| {
        let found = records::get(&s.store, record)?;
        let kind = records::kind(&found.kind).ok_or_else(|| Failure::code("input"))?;
        let label = |key: String| labels.get(&key).cloned().unwrap_or(key);
        let mut lines = vec![(Line::Name, found.title.clone())];
        for &(name, field) in kind.fields {
            let value = found.get(name);
            if value.is_empty() {
                continue;
            }
            lines.push((Line::Heading, label(format!("f_{name}"))));
            if matches!(field, records::Field::Choice(_)) {
                lines.push((Line::Text, label(format!("o_{value}"))));
            } else {
                lines.extend(value.lines().map(|l| (Line::Text, l.to_string())));
            }
        }
        let bytes = cv::docx(lines).map_err(|_| Failure::code("internal"))?;
        exports::write(
            &exports::folder(&s.store, default)?,
            &found.title,
            ".docx",
            &bytes,
        )
    })
}

#[tauri::command]
pub fn freelance_price(hours: f64, rate: f64, expenses: f64, tax: f64) -> Result<Price> {
    freelance::price(hours, rate, expenses, tax).ok_or_else(|| Failure::code("input"))
}

#[tauri::command]
pub fn freelance_check(app: Shared<'_>, text: String) -> Result<Offer> {
    if text.len() > 80_000 {
        return Err(Failure::code("input"));
    }
    Ok(freelance::check(&app.data, &text))
}

#[tauri::command]
pub fn agenda_view(app: Shared<'_>, from: String, to: String) -> Result<Vec<Entry>> {
    with(&app, |s| {
        records::agenda(&s.store, &from, &to, crate::now()).map_err(input)
    })
}

/// Écrit un fichier .ics des douze prochains mois dans le dossier d'export.
#[tauri::command]
pub fn agenda_export(app: Shared<'_>, handle: AppHandle) -> Result<String> {
    let default = exports::default_folder(&handle)?;
    with(&app, |s| {
        let now = crate::now();
        let entries = records::agenda(
            &s.store,
            &veille::date(now),
            &veille::date(now + 365 * 86_400),
            now,
        )
        .map_err(input)?;
        exports::write(
            &exports::folder(&s.store, default)?,
            "agenda",
            ".ics",
            records::ics(&entries, now).as_bytes(),
        )
    })
}

#[tauri::command]
pub fn doc_list(app: Shared<'_>, query: String) -> Result<Vec<Document>> {
    with(&app, |s| Ok(vaultdocs::list(&s.store, &query)?))
}

#[tauri::command]
pub async fn doc_add(
    app: Shared<'_>,
    title: String,
    category: String,
    file_name: String,
    expires: Option<String>,
    file: Vec<u8>,
) -> Result<()> {
    crate::blocking(app, move |a| {
        with(a, |_| Ok(()))?;
        if file.len() > vaultdocs::MAX_BYTES {
            return Err(Failure::code("cvsize"));
        }
        // Un fichier sans texte lisible (image…) est gardé, sans recherche dans le contenu.
        let text = cvimport::read_text(file.clone()).unwrap_or_default();
        // Un seul écrivain pendant la lecture du fichier suivant.
        let _one: MutexGuard<'_, ()> = a.collecting.lock().unwrap_or_else(|e| e.into_inner());
        with(a, |s| {
            vaultdocs::add(
                &s.store,
                vaultdocs::New {
                    title: &title,
                    category: &category,
                    file_name: &file_name,
                    expires: expires.as_deref(),
                    content: &file,
                    text: &text,
                },
                crate::now(),
            )
            .map_err(input)?;
            Ok(())
        })
    })
    .await
}

/// Copie un document hors du coffre, dans le dossier d'export, sans rien écraser.
#[tauri::command]
pub fn doc_copy(app: Shared<'_>, handle: AppHandle, document: i64) -> Result<String> {
    let default = exports::default_folder(&handle)?;
    with(&app, |s| {
        let (name, content) = vaultdocs::content(&s.store, document)?;
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, ext))
                if ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
            {
                (stem.to_string(), format!(".{ext}"))
            }
            _ => (name.clone(), String::new()),
        };
        exports::write(
            &exports::folder(&s.store, default)?,
            &stem,
            &extension,
            &content,
        )
    })
}

#[tauri::command]
pub fn doc_remove(app: Shared<'_>, document: i64) -> Result<()> {
    with(&app, |s| Ok(vaultdocs::remove(&s.store, document)?))
}

/// Questions probables pour l'annonce choisie, sur l'appareil.
#[tauri::command(async)]
pub fn interview_prepare(
    app: Shared<'_>,
    lang: String,
    opportunity: i64,
) -> Result<Vec<interview::Prepared>> {
    with(&app, |s| {
        let item = veille::item(&s.store, opportunity, crate::now())?;
        Ok(interview::prepare(
            &app.data,
            &profile::load(&s.store)?,
            &item.title,
            &item.organisation,
            &item.body,
            &lang,
        ))
    })
}

#[tauri::command]
pub fn interview_clarity(parts: [String; 4], lang: String) -> Result<Vec<&'static str>> {
    if parts.iter().any(|p| p.len() > 80_000) {
        return Err(Failure::code("input"));
    }
    let [a, b, c, d] = &parts;
    Ok(interview::clarity([a, b, c, d], &lang))
}

/// Brouillon à corriger : profil et annonce choisie, rien d'inventé.
#[tauri::command(async)]
pub fn letter_draft(
    app: Shared<'_>,
    kind: String,
    lang: String,
    opportunity: Option<i64>,
) -> Result<String> {
    with(&app, |s| {
        let item = opportunity
            .map(|id| veille::item(&s.store, id, crate::now()))
            .transpose()?;
        let target = item.as_ref().map(|i| letters::Target {
            title: &i.title,
            organisation: &i.organisation,
        });
        letters::draft(&kind, &lang, &profile::load(&s.store)?, &s.name, target)
            .ok_or_else(|| Failure::code("input"))
    })
}

#[tauri::command]
pub fn letter_export(app: Shared<'_>, handle: AppHandle, record: i64) -> Result<String> {
    let default = exports::default_folder(&handle)?;
    with(&app, |s| {
        let letter = records::get(&s.store, record)?;
        let lines = letter
            .get("body")
            .lines()
            .map(|l| (Line::Text, l.to_string()))
            .collect();
        let bytes = cv::docx(lines).map_err(|_| Failure::code("internal"))?;
        exports::write(
            &exports::folder(&s.store, default)?,
            &letter.title,
            ".docx",
            &bytes,
        )
    })
}
