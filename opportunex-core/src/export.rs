//! Export en CSV et JSON (EF-16). Les fichiers produits sont en clair : ils sont faits
//! pour être lus ailleurs. Le format est décrit dans `docs/export-format.md`.
use crate::{
    account::Session,
    import, profile,
    store::Store,
    veille::{self, Item},
    watch,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const SCHEMA: &str = "opportunex.export";
pub const VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("rien à exporter")]
    Empty,
    #[error("erreur d'accès au disque : {0}")]
    Io(#[from] std::io::Error),
    #[error("données illisibles")]
    Data,
}
impl ExportError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "noexport",
            Self::Io(_) => "disk",
            Self::Data => "database",
        }
    }
}
fn data<E>(_: E) -> ExportError {
    ExportError::Data
}

type Result<T> = std::result::Result<T, ExportError>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Csv,
    Json,
    Xlsx,
}

/// Une cellule qui commence comme une formule est neutralisée : les titres viennent
/// d'Internet et un tableur les exécuterait.
fn cell(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

fn note(store: &Store, id: i64) -> String {
    store
        .c
        .query_row(
            "SELECT note FROM tracked WHERE opportunity_id=?",
            [id],
            |r| r.get(0),
        )
        .unwrap_or_default()
}

fn status(item: &Item) -> String {
    item.tracked
        .and_then(|s| serde_json::to_value(s).ok())
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// UTF-8 avec BOM pour Excel.
fn csv(store: &Store, items: &[Item]) -> String {
    let mut out = String::from("\u{feff}");
    let header = [
        "titre",
        "organisme",
        "categorie",
        "date_limite",
        "adresse",
        "lu_le",
        "suivi",
        "notes",
    ];
    out.push_str(&header.join(","));
    out.push_str("\r\n");
    for i in items {
        let row = [
            i.title.as_str(),
            &i.organisation,
            i.category.as_deref().unwrap_or_default(),
            i.deadline.as_deref().unwrap_or_default(),
            &i.url,
            &veille::date(i.checked_at.max(0) as u64),
            &status(i),
            &note(store, i.id),
        ]
        .map(cell);
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

fn notice(store: &Store, i: &Item) -> Value {
    json!({
        "id": i.id, "url": i.url, "title": i.title, "organisation": i.organisation,
        "body": i.body, "deadline": i.deadline, "category": i.category,
        "read_at": i.checked_at, "tracking": i.tracked, "note": note(store, i.id),
    })
}

fn envelope(now: u64, content: Value) -> Result<String> {
    let mut all = json!({ "schema": SCHEMA, "version": VERSION, "exported_at": now });
    if let (Some(all), Value::Object(content)) = (all.as_object_mut(), content) {
        all.extend(content);
    }
    serde_json::to_string_pretty(&all).map_err(data)
}

fn all_items(store: &Store, now: u64) -> Result<Vec<Item>> {
    let ids: Vec<i64> = store
        .c
        .prepare("SELECT id FROM opportunity ORDER BY id")
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .map_err(data)?;
    veille::items(store, &ids, now).map_err(data)
}

/// N'écrit jamais par-dessus un fichier existant.
pub fn create(folder: &Path, stem: &str, extension: &str, content: &[u8]) -> Result<PathBuf> {
    for n in 1..1000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let path = folder.join(format!("{stem}{suffix}{extension}"));
        match fs::File::options().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(content)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into())
}

/// Exporte les annonces choisies, dans l'ordre affiché.
pub fn selection(
    store: &Store,
    ids: &[i64],
    format: Format,
    folder: &Path,
    now: u64,
) -> Result<PathBuf> {
    if ids.is_empty() {
        return Err(ExportError::Empty);
    }
    let items = veille::items(store, ids, now).map_err(data)?;
    fs::create_dir_all(folder)?;
    let stem = format!("annonces-{}", veille::date(now));
    match format {
        Format::Csv => create(folder, &stem, ".csv", csv(store, &items).as_bytes()),
        Format::Xlsx => {
            let book = crate::portability::xlsx(&items).map_err(data)?;
            create(folder, &stem, ".xlsx", &book)
        }
        Format::Json => {
            let notices: Vec<Value> = items.iter().map(|i| notice(store, i)).collect();
            let text = envelope(now, json!({ "notices": notices }))?;
            create(folder, &stem, ".json", text.as_bytes())
        }
    }
}

/// Garde les lettres, chiffres et quelques signes : un nom venu d'ailleurs ne choisit
/// jamais un dossier.
pub fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " .-_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    clean.trim_matches([' ', '.']).to_string()
}

fn setting_json(store: &Store, key: &str) -> Value {
    store
        .setting(key)
        .ok()
        .flatten()
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or(Value::Null)
}

/// Toutes les données du profil, dans un dossier neuf (portabilité, EF-16.07).
pub fn everything(session: &Session, folder: &Path, now: u64) -> Result<PathBuf> {
    let store = &session.store;
    let items = all_items(store, now)?;
    let notices: Vec<Value> = items.iter().map(|i| notice(store, i)).collect();
    let files = import::files(store).map_err(data)?;

    fs::create_dir_all(folder)?;
    let stem = format!("Opportunex-export-{}", veille::date(now));
    let mut target = folder.join(&stem);
    let mut n = 2;
    while target.exists() {
        target = folder.join(format!("{stem}-{n}"));
        n += 1;
    }
    fs::create_dir(&target)?;

    let mut kept = vec![];
    for f in &files {
        let content: Vec<u8> = store
            .c
            .query_row("SELECT content FROM cv_file WHERE id=?", [f.id], |r| {
                r.get(0)
            })
            .map_err(data)?;
        let path = format!("cv/{}-{}", f.id, safe_name(&f.name));
        fs::create_dir_all(target.join("cv"))?;
        fs::write(target.join(&path), content)?;
        kept.push(json!({ "name": f.name, "added_at": f.added_at, "file": path }));
    }
    let mut documents = vec![];
    for d in crate::vaultdocs::list(store, "").map_err(data)? {
        let (name, content) = crate::vaultdocs::content(store, d.id).map_err(data)?;
        let path = format!("documents/{}-{}", d.id, safe_name(&name));
        fs::create_dir_all(target.join("documents"))?;
        fs::write(target.join(&path), content)?;
        documents.push(json!({
            "title": d.title, "category": d.category, "version": d.version,
            "added_at": d.added_at, "expires": d.expires, "file": path,
        }));
    }
    let mut dossiers = vec![];
    for i in &items {
        let view = crate::dossier::view(store, i.id).map_err(data)?;
        if view.info != Default::default() || !view.events.is_empty() {
            dossiers.push(json!({
                "notice": i.id, "info": view.info, "history": view.events,
                "documents": view.documents.iter().map(|d| &d.title).collect::<Vec<_>>(),
            }));
        }
    }
    let content = json!({
        "dossiers": dossiers,
        "donations": crate::donation::list(store).map_err(data)?,
        "searches": crate::searches::list(store).map_err(data)?,
        "search_history": crate::searches::history(store).map_err(data)?,
        "journal": crate::privacy::log(store).map_err(data)?.entries,
        "account": { "name": session.name, "email": session.email },
        "profile": profile::load(store).map_err(data)?,
        "cv": setting_json(store, "cv"),
        "cv_files": kept,
        "sources": veille::sources(store).map_err(data)?,
        "notices": notices,
        "records": crate::records::list(store, "", "").map_err(data)?,
        "documents": documents,
        "watches": watch::list(store).map_err(data)?,
        "watch_history": watch::history(store).map_err(data)?,
        "alerts": watch::all_alerts(store).map_err(data)?,
        "settings": {
            "lock_minutes": setting_json(store, "lock_minutes"),
            "watch": watch::settings(store).map_err(data)?,
        },
    });
    fs::write(target.join("donnees.json"), envelope(now, content)?)?;
    fs::write(target.join("annonces.csv"), csv(store, &items))?;
    Ok(target)
}
