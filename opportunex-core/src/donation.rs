//! Historique local des dons, pour l'affichage, la reprise d'un essai et l'export. Le
//! paiement lui-même se fait entièrement chez le portail officiel (voir `portal`).
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    EnAttenteReseau,
    APayer,
    EnCours,
    AVerifier,
    Recu,
    Echoue,
    Annule,
    Expire,
    Rembourse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub donation: String,
    pub amount: u32,
    pub currency: String,
    pub paid_at: i64,
    pub beneficiary: String,
}

/// Le portail ne recrée pas un paiement après ce délai.
const RETRY_WINDOW: i64 = 23 * 3600;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum HistoryError {
    #[error("historique illisible")]
    Storage,
    #[error("montant ou pays refusé")]
    Invalid,
}

/// Monnaie des pays qui étaient proposés.
pub fn currency(country: &str) -> &'static str {
    match country {
        "CM" | "GA" | "CG" | "TD" | "CF" | "GQ" => "XAF",
        "CI" | "SN" | "BF" | "ML" | "BJ" | "TG" => "XOF",
        "FR" | "BE" | "DE" | "IT" | "ES" | "LU" => "EUR",
        _ => "",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Gift {
    pub id: String,
    pub amount: u32,
    pub country: String,
    pub currency: &'static str,
    pub state: State,
    pub created_at: i64,
    pub receipt: Option<Receipt>,
}

pub fn list(store: &Store) -> Result<Vec<Gift>, HistoryError> {
    let read = || -> rusqlite::Result<Vec<Gift>> {
        let mut q = store.c.prepare(
            "SELECT id,amount,country,state,created_at,receipt FROM gift ORDER BY created_at DESC, id",
        )?;
        let rows = q.query_map([], |r| {
            let state: String = r.get(3)?;
            let country: String = r.get(2)?;
            let receipt: Option<String> = r.get(5)?;
            Ok(Gift {
                id: r.get(0)?,
                amount: r.get(1)?,
                currency: currency(&country),
                country,
                state: serde_json::from_value(Value::String(state)).unwrap_or(State::AVerifier),
                created_at: r.get(4)?,
                receipt: receipt.and_then(|t| serde_json::from_str(&t).ok()),
            })
        })?;
        rows.collect()
    };
    read().map_err(|_| HistoryError::Storage)
}

pub fn find(store: &Store, id: &str) -> Result<Option<Gift>, HistoryError> {
    Ok(list(store)?.into_iter().find(|g| g.id == id))
}

/// Identifiant à envoyer : celui de l'essai encore ouvert pour le même montant et le même
/// pays, sinon `new_id`, enregistré avant tout envoi. Un double clic ou une coupure ne
/// crée ainsi qu'un seul paiement.
pub fn prepare(
    store: &Store,
    amount: u32,
    country: &str,
    new_id: &str,
    now: i64,
) -> Result<String, HistoryError> {
    if !crate::portal::limits(country).is_some_and(|(min, max)| (min..=max).contains(&amount)) {
        return Err(HistoryError::Invalid);
    }
    let open = list(store)?.into_iter().find(|g| {
        g.amount == amount
            && g.country == country
            && now - g.created_at < RETRY_WINDOW
            && matches!(
                g.state,
                State::EnAttenteReseau | State::APayer | State::EnCours | State::AVerifier
            )
    });
    if let Some(gift) = open {
        return Ok(gift.id);
    }
    store
        .c
        .execute(
            "INSERT INTO gift(id,amount,country,state,created_at) VALUES(?1,?2,?3,'en_attente_reseau',?4)",
            rusqlite::params![new_id, amount, country, now],
        )
        .map_err(|_| HistoryError::Storage)?;
    Ok(new_id.into())
}

/// Recopie l'état annoncé par le portail.
pub fn update(
    store: &Store,
    id: &str,
    state: State,
    receipt: Option<&Receipt>,
) -> Result<(), HistoryError> {
    let state = serde_json::to_value(state).map_err(|_| HistoryError::Storage)?;
    let receipt = receipt
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| HistoryError::Storage)?;
    store
        .c
        .execute(
            "UPDATE gift SET state=?2, receipt=coalesce(?3,receipt) WHERE id=?1",
            rusqlite::params![id, state.as_str(), receipt],
        )
        .map_err(|_| HistoryError::Storage)?;
    Ok(())
}
