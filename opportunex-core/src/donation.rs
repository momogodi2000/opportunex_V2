use crate::store::Store;
use ed25519_dalek::{Signature, VerifyingKey};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock, time::Duration};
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
pub struct Intent {
    pub id: String,
    pub amount: u32,
    pub state: State,
}
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum DonationError {
    #[error("montant hors limites")]
    Amount,
    #[error("reçu non authentique")]
    Receipt,
    #[error("enregistrement impossible")]
    Storage,
}
pub const MIN: u32 = 200;
pub const MAX: u32 = 500_000;
/// Bornes d'un don dans sa monnaie, en unités entières.
pub fn limits(currency: &str) -> (u32, u32) {
    if currency == "EUR" {
        (1, 750)
    } else {
        (MIN, MAX)
    }
}
/// Montant tel que GeniusPay le compte : le franc CFA n'a pas de centime, l'euro en a cent.
pub fn minor_units(amount: u32, currency: &str) -> u64 {
    u64::from(amount) * if currency == "EUR" { 100 } else { 1 }
}
/// Montant admis pour ce pays.
pub fn accepted(amount: u32, country: &str) -> bool {
    currency(country).is_some_and(|c| {
        let (min, max) = limits(c);
        (min..=max).contains(&amount)
    })
}
/// Pays proposés et leur monnaie. La carte bancaire se choisit sur la page GeniusPay.
pub const COUNTRIES: [(&str, &str); 18] = [
    ("CM", "XAF"),
    ("GA", "XAF"),
    ("CG", "XAF"),
    ("TD", "XAF"),
    ("CF", "XAF"),
    ("GQ", "XAF"),
    ("CI", "XOF"),
    ("SN", "XOF"),
    ("BF", "XOF"),
    ("ML", "XOF"),
    ("BJ", "XOF"),
    ("TG", "XOF"),
    ("FR", "EUR"),
    ("BE", "EUR"),
    ("DE", "EUR"),
    ("IT", "EUR"),
    ("ES", "EUR"),
    ("LU", "EUR"),
];
pub fn currency(country: &str) -> Option<&'static str> {
    COUNTRIES
        .iter()
        .find(|(c, _)| *c == country)
        .map(|(_, m)| *m)
}
impl Intent {
    pub fn new(id: &str, amount: u32, online: bool) -> Result<Self, DonationError> {
        if !(MIN..=MAX).contains(&amount) {
            return Err(DonationError::Amount);
        }
        Ok(Intent {
            id: id.into(),
            amount,
            state: if online {
                State::APayer
            } else {
                State::EnAttenteReseau
            },
        })
    }
    /// Au retour du réseau, l'application propose de reprendre ; elle ne débite jamais seule.
    pub fn network_back(&mut self) -> bool {
        if self.state == State::EnAttenteReseau {
            self.state = State::APayer;
            true
        } else {
            false
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub donation: String,
    pub amount: u32,
    pub currency: String,
    pub paid_at: i64,
    pub beneficiary: String,
}
impl Receipt {
    pub fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("reçu simple")
    }
    pub fn verify(&self, sig: &[u8; 64], key: &VerifyingKey) -> Result<(), DonationError> {
        key.verify_strict(&self.bytes(), &Signature::from_bytes(sig))
            .map_err(|_| DonationError::Receipt)
    }
}

/// Accès au service de dons. L'application ne connaît aucune clé GeniusPay : seulement
/// l'adresse du service et la clé publique qui signe les reçus.
pub struct Service {
    url: String,
    key: VerifyingKey,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ServiceError {
    #[error("service injoignable")]
    Unreachable,
    #[error("demande refusée")]
    Refused,
    #[error("reçu non authentique")]
    Receipt,
}

impl Service {
    /// Rien n'est proposé tant que les deux réglages ne sont pas présents et valides.
    pub fn from_env(env: &HashMap<String, String>) -> Option<Self> {
        let url = env
            .get("OPX_DONS_URL")
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("https://monthenetwork.com/api")
            .trim_end_matches('/');
        let parsed = url::Url::parse(url).ok()?;
        let local = cfg!(debug_assertions)
            && parsed.scheme() == "http"
            && parsed.host_str() == Some("127.0.0.1")
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_none()
            && parsed.fragment().is_none();
        if url != "https://monthenetwork.com/api" && !local {
            return None;
        }
        let key: [u8; 32] = hex::decode(env.get("OPX_DONS_CLE_PUBLIQUE")?)
            .ok()?
            .try_into()
            .ok()?;
        Some(Service {
            url: url.into(),
            key: VerifyingKey::from_bytes(&key).ok()?,
        })
    }

    fn client() -> Result<&'static reqwest::blocking::Client, ServiceError> {
        static CLIENT: OnceLock<Result<reqwest::blocking::Client, ()>> = OnceLock::new();
        CLIENT
            .get_or_init(|| {
                reqwest::blocking::Client::builder()
                    .timeout(Duration::from_secs(25))
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .map_err(|_| ())
            })
            .as_ref()
            .map_err(|_| ServiceError::Unreachable)
    }

    fn json(reply: reqwest::Result<reqwest::blocking::Response>) -> Result<Value, ServiceError> {
        let reply = reply.map_err(|_| ServiceError::Unreachable)?;
        match reply.status().as_u16() {
            200..=299 => {}
            400..=499 => return Err(ServiceError::Refused),
            _ => return Err(ServiceError::Unreachable),
        }
        let text = reply.text().map_err(|_| ServiceError::Unreachable)?;
        serde_json::from_str(&text).map_err(|_| ServiceError::Unreachable)
    }

    /// Rend l'adresse de la page de paiement à ouvrir, si le don n'est pas déjà clos.
    pub fn start(
        &self,
        id: &str,
        amount: u32,
        country: &str,
    ) -> Result<Option<String>, ServiceError> {
        let body = serde_json::json!({ "id": id, "app": "opportunex", "montant": amount, "pays": country });
        let v = Self::json(
            Self::client()?
                .post(format!("{}/v1/dons", self.url))
                .header("content-type", "application/json")
                .body(body.to_string())
                .send(),
        )?;
        match v["lien"].as_str() {
            Some(link) if link.starts_with("https://") => Ok(Some(link.into())),
            Some(_) => Err(ServiceError::Refused),
            None => Ok(None),
        }
    }

    /// État lu au service ; « reçu » n'est admis qu'avec un reçu signé qui correspond.
    pub fn check(&self, gift: &Gift) -> Result<(State, Option<(String, String)>), ServiceError> {
        let v = Self::json(
            Self::client()?
                .get(format!("{}/v1/dons/{}", self.url, gift.id))
                .send(),
        )?;
        let state: State =
            serde_json::from_value(v["etat"].clone()).map_err(|_| ServiceError::Unreachable)?;
        if state != State::Recu {
            return Ok((state, None));
        }
        let receipt: Receipt =
            serde_json::from_value(v["recu"]["recu"].clone()).map_err(|_| ServiceError::Receipt)?;
        let signature = v["recu"]["signature"].as_str().unwrap_or_default();
        let bytes: [u8; 64] = hex::decode(signature)
            .ok()
            .and_then(|b| b.try_into().ok())
            .ok_or(ServiceError::Receipt)?;
        receipt
            .verify(&bytes, &self.key)
            .map_err(|_| ServiceError::Receipt)?;
        if receipt.donation != gift.id
            || receipt.amount != gift.amount
            || Some(receipt.currency.as_str()) != currency(&gift.country)
        {
            return Err(ServiceError::Receipt);
        }
        let text = serde_json::to_string(&receipt).map_err(|_| ServiceError::Receipt)?;
        Ok((state, Some((text, signature.into()))))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Gift {
    pub id: String,
    pub amount: u32,
    pub country: String,
    pub state: State,
    pub created_at: i64,
    pub receipt: Option<Receipt>,
}

pub fn add(
    store: &Store,
    id: &str,
    amount: u32,
    country: &str,
    now: u64,
) -> Result<(), DonationError> {
    if !accepted(amount, country) {
        return Err(DonationError::Amount);
    }
    store
        .c
        .execute(
            "INSERT INTO gift(id,amount,country,state,created_at) VALUES(?1,?2,?3,'a_payer',?4)",
            params![id, amount, country, now as i64],
        )
        .map_err(|_| DonationError::Storage)?;
    Ok(())
}

pub fn record(
    store: &Store,
    id: &str,
    state: State,
    receipt: Option<(String, String)>,
) -> Result<(), DonationError> {
    let state = serde_json::to_value(state).map_err(|_| DonationError::Storage)?;
    let (receipt, signature) = receipt.unzip();
    store
        .c
        .execute(
            "UPDATE gift SET state=?2, receipt=coalesce(?3,receipt), signature=coalesce(?4,signature) WHERE id=?1",
            params![id, state.as_str(), receipt, signature],
        )
        .map_err(|_| DonationError::Storage)?;
    Ok(())
}

pub fn list(store: &Store) -> Result<Vec<Gift>, DonationError> {
    let read = || -> rusqlite::Result<Vec<Gift>> {
        let mut q = store.c.prepare(
            "SELECT id,amount,country,state,created_at,receipt FROM gift ORDER BY created_at DESC, id",
        )?;
        let rows = q.query_map([], |r| {
            let state: String = r.get(3)?;
            let receipt: Option<String> = r.get(5)?;
            Ok(Gift {
                id: r.get(0)?,
                amount: r.get(1)?,
                country: r.get(2)?,
                state: serde_json::from_value(Value::String(state)).unwrap_or(State::AVerifier),
                created_at: r.get(4)?,
                receipt: receipt.and_then(|t| serde_json::from_str(&t).ok()),
            })
        })?;
        rows.collect()
    };
    read().map_err(|_| DonationError::Storage)
}
