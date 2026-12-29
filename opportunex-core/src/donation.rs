use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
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
}
pub const MIN: u32 = 200;
pub const MAX: u32 = 500_000;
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
