//! Coffre de documents : fichiers gardés dans la base chiffrée, avec leurs versions,
//! leur date d'expiration et leur texte pour la recherche hors ligne.
use crate::{
    store::Store,
    veille::{self, VeilleError},
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

type Result<T> = std::result::Result<T, VeilleError>;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const CATEGORIES: [&str; 10] = [
    "cv",
    "letter",
    "transcript",
    "diploma",
    "identity",
    "reference",
    "portfolio",
    "research",
    "plan",
    "other",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub file_name: String,
    pub size: i64,
    pub version: i64,
    pub added_at: i64,
    pub expires: Option<String>,
}

pub struct New<'a> {
    pub title: &'a str,
    pub category: &'a str,
    pub file_name: &'a str,
    pub expires: Option<&'a str>,
    pub content: &'a [u8],
    /// Texte lu dans le fichier ; vide s'il n'est pas lisible (image, par exemple).
    pub text: &'a str,
}

/// Un nouveau fichier au même titre et dans la même catégorie devient la version suivante.
pub fn add(store: &Store, new: New, now: u64) -> Result<i64> {
    let title = new.title.trim();
    let expires = new.expires.filter(|e| !e.is_empty());
    let ok = !title.is_empty()
        && title.chars().count() <= 200
        && CATEGORIES.contains(&new.category)
        && !new.content.is_empty()
        && new.content.len() <= MAX_BYTES
        && expires.is_none_or(|e| veille::day_number(e).is_some());
    if !ok {
        return Err(VeilleError::Invalid);
    }
    let name: String = new.file_name.chars().take(200).collect();
    let tx = store.c.unchecked_transaction()?;
    let version: i64 = tx.query_row(
        "SELECT coalesce(max(version),0)+1 FROM document WHERE title=?1 AND category=?2",
        [title, new.category],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO document(title,category,file_name,version,added_at,expires,content)
         VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            title,
            new.category,
            name,
            version,
            now as i64,
            expires,
            new.content
        ],
    )?;
    let id = tx.last_insert_rowid();
    let body: String = new.text.chars().take(200_000).collect();
    tx.execute(
        "INSERT INTO document_fts(rowid,title,body) VALUES(?1,?2,?3)",
        params![id, format!("{title} {name}"), body],
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn list(store: &Store, query: &str) -> Result<Vec<Document>> {
    let words = crate::text::words(query)
        .iter()
        .map(|w| format!("\"{w}\"*"))
        .collect::<Vec<_>>()
        .join(" ");
    const COLUMNS: &str =
        "document.id,document.title,category,file_name,length(content),version,added_at,expires";
    let sql = if words.is_empty() {
        format!("SELECT {COLUMNS} FROM document WHERE ?1='' ORDER BY category,title,version DESC")
    } else {
        format!("SELECT {COLUMNS} FROM document_fts JOIN document ON document.id=document_fts.rowid WHERE document_fts MATCH ?1 ORDER BY rank")
    };
    let mut q = store.c.prepare(&sql)?;
    let rows = q.query_map([words], |r| {
        Ok(Document {
            id: r.get(0)?,
            title: r.get(1)?,
            category: r.get(2)?,
            file_name: r.get(3)?,
            size: r.get(4)?,
            version: r.get(5)?,
            added_at: r.get(6)?,
            expires: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Nom d'origine et contenu, pour enregistrer une copie hors du coffre.
pub fn content(store: &Store, id: i64) -> Result<(String, Vec<u8>)> {
    store
        .c
        .query_row(
            "SELECT file_name,content FROM document WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(VeilleError::Missing)
}

pub fn remove(store: &Store, id: i64) -> Result<()> {
    // La page effacée est réécrite : le contenu ne reste pas dans la base.
    store.c.execute_batch("PRAGMA secure_delete=ON")?;
    let tx = store.c.unchecked_transaction()?;
    tx.execute("DELETE FROM document_fts WHERE rowid=?", [id])?;
    tx.execute("DELETE FROM document WHERE id=?", [id])?;
    tx.commit()?;
    Ok(())
}
