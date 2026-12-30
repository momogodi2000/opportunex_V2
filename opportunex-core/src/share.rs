//! Partage d'une annonce entre deux appareils par fichier, sans Internet (EF-22.05).
use crate::{
    store::Store,
    veille::{self, Item, VeilleError},
};
use serde::{Deserialize, Serialize};

const FORMAT: &str = "opportunex-annonce-1";
const MAX_FILE: usize = 100_000;

#[derive(Serialize, Deserialize)]
struct Notice {
    format: String,
    url: String,
    title: String,
    organisation: String,
    body: String,
    deadline: Option<String>,
}

fn cut(text: &str, max: usize) -> String {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// Seule l'annonce part : ni suivi, ni notes, ni profil.
pub fn write(item: &Item) -> String {
    let notice = Notice {
        format: FORMAT.into(),
        url: item.url.clone(),
        title: cut(&item.title, 300),
        organisation: cut(&item.organisation, 200),
        body: cut(&item.body, 20_000),
        deadline: item.deadline.clone(),
    };
    serde_json::to_string_pretty(&notice).unwrap_or_default()
}

/// Un fichier reçu passe les mêmes contrôles qu'une annonce saisie à la main.
pub fn read(store: &Store, text: &str, now: u64) -> Result<i64, VeilleError> {
    if text.len() > MAX_FILE {
        return Err(VeilleError::Invalid);
    }
    let n: Notice = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| VeilleError::Invalid)?;
    if n.format != FORMAT {
        return Err(VeilleError::Invalid);
    }
    let id = veille::add_manual(store, &n.url, &n.title, &n.organisation, &n.body, now)?;
    if let Some(limit) = n.deadline.filter(|d| veille::is_date(d)) {
        veille::keep_deadline(store, id, &limit, now)?;
    }
    Ok(id)
}
