//! Confidentialité : ce qui est stocké, journal chaîné des actions sensibles (envois,
//! exports, effacements) et effacement par catégorie.
use crate::{
    audit::{Entry, Journal},
    store::Store,
    veille::VeilleError,
};
use rusqlite::params;
use serde::Serialize;

type Result<T> = std::result::Result<T, VeilleError>;
const HEAD: &str = "journal_head";

fn entries(store: &Store) -> Result<Vec<Entry>> {
    let mut q = store
        .c
        .prepare("SELECT seq,at,action,detail,prev,hash FROM journal ORDER BY seq")?;
    let rows = q.query_map([], |r| {
        Ok(Entry {
            seq: r.get::<_, i64>(0)? as u64,
            at: r.get(1)?,
            action: r.get(2)?,
            detail: r.get(3)?,
            prev: r.get(4)?,
            hash: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Ajoute une ligne ; le détail est expurgé des courriels, numéros et clés.
pub fn record(store: &Store, action: &str, detail: &str, now: u64) -> Result<()> {
    let mut journal = Journal {
        entries: entries(store)?,
    };
    let e = journal.add(now as i64, action, detail);
    store.c.execute(
        "INSERT INTO journal(seq,at,action,detail,prev,hash) VALUES(?1,?2,?3,?4,?5,?6)",
        params![e.seq as i64, e.at, e.action, e.detail, e.prev, e.hash],
    )?;
    store
        .set_setting(HEAD, &e.hash)
        .map_err(|_| VeilleError::Invalid)
}

#[derive(Debug, Serialize)]
pub struct Log {
    /// Faux si une ligne a été modifiée, retirée ou coupée en fin de journal.
    pub intact: bool,
    pub entries: Vec<Entry>,
}

/// Les lignes les plus récentes d'abord.
pub fn log(store: &Store) -> Result<Log> {
    let journal = Journal {
        entries: entries(store)?,
    };
    let anchor = store.setting(HEAD).map_err(|_| VeilleError::Invalid)?;
    let intact = journal.verify(anchor.as_deref()).is_ok();
    let mut entries = journal.entries;
    entries.reverse();
    entries.truncate(200);
    Ok(Log { intact, entries })
}

/// (catégorie, table comptée) ; le journal n'est pas effaçable séparément.
const TABLES: [(&str, &str); 9] = [
    ("notices", "opportunity"),
    ("tracked", "tracked"),
    ("records", "record"),
    ("documents", "document"),
    ("cvfiles", "cv_file"),
    ("searches", "search"),
    ("history", "search_history"),
    ("alerts", "alert"),
    ("sources", "source"),
];

pub fn counts(store: &Store) -> Result<Vec<(&'static str, i64)>> {
    TABLES
        .iter()
        .map(|(name, table)| {
            let n = store
                .c
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
            Ok((*name, n))
        })
        .collect()
}

pub const ERASABLE: [&str; 6] = [
    "notices",
    "records",
    "documents",
    "cvfiles",
    "searches",
    "alerts",
];

/// Efface définitivement une catégorie. Les annonces suivies sont gardées avec « notices ».
pub fn erase(store: &Store, category: &str, now: u64) -> Result<()> {
    let sql = match category {
        "notices" => {
            "DELETE FROM opportunity WHERE id NOT IN (SELECT opportunity_id FROM tracked);"
        }
        "records" => "DELETE FROM record_fts; DELETE FROM record;",
        "documents" => "DELETE FROM document_fts; DELETE FROM document;",
        "cvfiles" => "DELETE FROM cv_file;",
        "searches" => "DELETE FROM search; DELETE FROM search_history;",
        "alerts" => "DELETE FROM alert; DELETE FROM watch_run;",
        _ => return Err(VeilleError::Invalid),
    };
    store.c.execute_batch("PRAGMA secure_delete=ON")?;
    let tx = store.c.unchecked_transaction()?;
    tx.execute_batch(sql)?;
    tx.commit()?;
    record(store, "erase", category, now)
}
