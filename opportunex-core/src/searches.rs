//! Recherches enregistrées, historique consultable et effaçable, et comparaison entre deux
//! exécutions : annonces nouvelles, disparues ou modifiées.
use crate::{
    dossier,
    query::Filters,
    store::Store,
    veille::{self, Item, VeilleError},
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, VeilleError>;
/// Annonce vue : empreinte du contenu et titre.
type Seen = BTreeMap<i64, (String, String)>;

const HISTORY: u32 = 100;

#[derive(Debug, Serialize)]
pub struct Saved {
    pub id: i64,
    pub name: String,
    pub note: String,
    pub filters: Filters,
    pub archived: bool,
    pub last_run: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Past {
    pub at: i64,
    pub filters: Filters,
    pub found: i64,
}

#[derive(Debug, Serialize)]
pub struct Run {
    pub items: Vec<Item>,
    pub new: Vec<i64>,
    pub changed: Vec<i64>,
    /// Titres des annonces qui ne ressortent plus.
    pub gone: Vec<String>,
    pub first: bool,
}

fn json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| VeilleError::Invalid)
}

/// Recherche sans les annonces que la personne a écartées.
pub fn find(store: &Store, filters: &Filters, now: u64) -> Result<Vec<Item>> {
    let hidden = dossier::hidden(store)?;
    let mut items = veille::search(store, filters, now)?;
    items.retain(|i| !hidden.contains(&i.id));
    Ok(items)
}

/// La recherche vide et la répétition immédiate ne sont pas notées.
pub fn remember(store: &Store, filters: &Filters, found: usize, now: u64) -> Result<()> {
    if *filters == Filters::default() {
        return Ok(());
    }
    let text = json(filters)?;
    let last: Option<String> = store
        .c
        .query_row(
            "SELECT filters FROM search_history ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if last.as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    store.c.execute(
        "INSERT INTO search_history(at,filters,found) VALUES(?1,?2,?3)",
        params![now as i64, text, found as i64],
    )?;
    store.c.execute(
        "DELETE FROM search_history WHERE id <= (SELECT max(id) FROM search_history) - ?1",
        [HISTORY],
    )?;
    Ok(())
}

pub fn history(store: &Store) -> Result<Vec<Past>> {
    let mut q = store
        .c
        .prepare("SELECT at,filters,found FROM search_history ORDER BY id DESC")?;
    let rows = q.query_map([], |r| {
        let filters: String = r.get(1)?;
        Ok(Past {
            at: r.get(0)?,
            filters: serde_json::from_str(&filters).unwrap_or_default(),
            found: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn clear_history(store: &Store) -> Result<()> {
    store.c.execute("DELETE FROM search_history", [])?;
    Ok(())
}

/// Crée (`id` nul) ou renomme ; les résultats déjà vus sont gardés.
pub fn save(
    store: &Store,
    id: i64,
    name: &str,
    note: &str,
    filters: &Filters,
    now: u64,
) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || note.chars().count() > 2000 {
        return Err(VeilleError::Invalid);
    }
    let text = json(filters)?;
    if id == 0 {
        store.c.execute(
            "INSERT INTO search(name,note,filters,created_at) VALUES(?1,?2,?3,?4)",
            params![name, note, text, now as i64],
        )?;
        return Ok(store.c.last_insert_rowid());
    }
    let n = store.c.execute(
        "UPDATE search SET name=?2, note=?3, filters=?4 WHERE id=?1",
        params![id, name, note, text],
    )?;
    (n == 1).then_some(id).ok_or(VeilleError::Missing)
}

pub fn list(store: &Store) -> Result<Vec<Saved>> {
    let mut q = store.c.prepare(
        "SELECT id,name,note,filters,archived,last_run FROM search ORDER BY archived,name",
    )?;
    let rows = q.query_map([], |r| {
        let filters: String = r.get(3)?;
        Ok(Saved {
            id: r.get(0)?,
            name: r.get(1)?,
            note: r.get(2)?,
            filters: serde_json::from_str(&filters).unwrap_or_default(),
            archived: r.get(4)?,
            last_run: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn archive(store: &Store, id: i64, archived: bool) -> Result<()> {
    store.c.execute(
        "UPDATE search SET archived=?2 WHERE id=?1",
        params![id, archived],
    )?;
    Ok(())
}

pub fn remove(store: &Store, id: i64) -> Result<()> {
    store.c.execute("DELETE FROM search WHERE id=?", [id])?;
    Ok(())
}

fn print(item: &Item) -> String {
    let mut h = Sha256::new();
    for part in [
        &item.title,
        &item.body,
        item.deadline.as_deref().unwrap_or(""),
    ] {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    hex::encode(h.finalize())
}

/// Relance une recherche et dit ce qui a changé depuis la fois précédente.
pub fn run(store: &Store, id: i64, now: u64) -> Result<Run> {
    let (filters, seen): (String, Option<String>) = store
        .c
        .query_row("SELECT filters,seen FROM search WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
        .ok_or(VeilleError::Missing)?;
    let filters: Filters = serde_json::from_str(&filters).map_err(|_| VeilleError::Invalid)?;
    let first = seen.is_none();
    let before: Seen = seen
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let items = find(store, &filters, now)?;
    let after: Seen = items
        .iter()
        .map(|i| (i.id, (print(i), i.title.clone())))
        .collect();
    let new = after
        .keys()
        .filter(|id| !first && !before.contains_key(id))
        .copied()
        .collect();
    let changed = after
        .iter()
        .filter(|(id, (hash, _))| before.get(id).is_some_and(|(old, _)| old != hash))
        .map(|(id, _)| *id)
        .collect();
    let gone = before
        .iter()
        .filter(|(id, _)| !after.contains_key(id))
        .map(|(_, (_, title))| title.clone())
        .collect();
    store.c.execute(
        "UPDATE search SET seen=?2, last_run=?3 WHERE id=?1",
        params![id, json(&after)?, now as i64],
    )?;
    Ok(Run {
        items,
        new,
        changed,
        gone,
        first,
    })
}
