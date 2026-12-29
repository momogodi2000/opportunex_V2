use crate::vault::Key;
use rusqlite::{params, Connection, Result};
pub struct Store {
    pub c: Connection,
}
const SCHEMA: &str = include_str!("schema.sql");
impl Store {
    pub fn open(path: &str, key: &Key) -> Result<Self> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "key", format!("x'{}'", key.hex().as_str()))?;
        c.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.execute_batch(SCHEMA)?;
        Ok(Store { c })
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.c.execute(
            "INSERT INTO setting(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
            [key, value],
        )?;
        Ok(())
    }
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        self.c
            .query_row("SELECT value FROM setting WHERE key=?", [key], |r| r.get(0))
            .optional()
    }
    /// Refuse toute annonce sans adresse source (règle R01).
    pub fn add(
        &self,
        url: &str,
        title: &str,
        organisation: &str,
        body: &str,
        deadline: Option<&str>,
        checked_at: i64,
    ) -> Result<bool> {
        let canon = crate::dedup::canonical_url(url).ok_or(rusqlite::Error::InvalidQuery)?;
        let n = self.c.prepare_cached("INSERT INTO opportunity(url,title,organisation,body,deadline,checked_at) VALUES(?,?,?,?,?,?) ON CONFLICT(url) DO NOTHING")?
            .execute(params![canon, title, organisation, body, deadline, checked_at])?;
        Ok(n == 1)
    }
    pub fn search(&self, text: &str, limit: u32) -> Result<Vec<(i64, String)>> {
        let q = crate::text::words(text)
            .iter()
            .map(|w| format!("\"{w}\""))
            .collect::<Vec<_>>()
            .join(" ");
        if q.is_empty() {
            return Ok(vec![]);
        }
        let mut s = self.c.prepare_cached("SELECT rowid,title FROM opportunity_fts WHERE opportunity_fts MATCH ? ORDER BY rank LIMIT ?")?;
        let r = s
            .query_map(params![q, limit], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect();
        r
    }
    pub fn expire(&self, today: &str) -> Result<usize> {
        self.c.execute(
            "UPDATE opportunity SET status='expiree' WHERE deadline < ? AND status='active'",
            [today],
        )
    }
}
