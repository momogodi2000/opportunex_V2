use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub seq: u64,
    pub at: i64,
    pub action: String,
    pub detail: String,
    pub prev: String,
    pub hash: String,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Journal {
    pub entries: Vec<Entry>,
}
fn digest(e: &Entry) -> String {
    let mut h = Sha256::new();
    h.update(e.seq.to_be_bytes());
    h.update(e.at.to_be_bytes());
    for s in [&e.action, &e.detail, &e.prev] {
        h.update((s.len() as u64).to_be_bytes());
        h.update(s.as_bytes());
    }
    hex::encode(h.finalize())
}
impl Journal {
    /// Chaque ligne contient l'empreinte de la précédente.
    pub fn add(&mut self, at: i64, action: &str, detail: &str) -> &Entry {
        let prev = self.head();
        let mut e = Entry {
            seq: self.entries.len() as u64 + 1,
            at,
            action: action.into(),
            detail: redact(detail),
            prev,
            hash: String::new(),
        };
        e.hash = digest(&e);
        self.entries.push(e);
        self.entries.last().expect("ligne ajoutée")
    }
    pub fn head(&self) -> String {
        self.entries
            .last()
            .map_or_else(|| "0".repeat(64), |e| e.hash.clone())
    }
    /// `anchor` est la dernière empreinte conservée hors du journal ; elle révèle une fin coupée.
    pub fn verify(&self, anchor: Option<&str>) -> Result<(), u64> {
        let mut prev = "0".repeat(64);
        for (i, e) in self.entries.iter().enumerate() {
            if e.seq != i as u64 + 1 || e.prev != prev || digest(e) != e.hash {
                return Err(i as u64 + 1);
            }
            prev = e.hash.clone();
        }
        if anchor.is_some_and(|a| a != prev) {
            return Err(self.entries.len() as u64 + 1);
        }
        Ok(())
    }
}
/// Masque courriels, numéros et clés avant toute écriture.
pub fn redact(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let digits = w.chars().filter(char::is_ascii_digit).count();
            let key = ["sk_", "pk_", "whsec_", "sk-"]
                .iter()
                .any(|p| w.contains(p));
            if w.contains('@') {
                "[courriel]"
            } else if key {
                "[clé]"
            } else if digits >= 8 {
                "[numéro]"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
