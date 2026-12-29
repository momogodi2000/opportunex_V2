use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub feed: String,
    pub country: String,
    pub min_delay: u32,
}
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ConnectorError {
    #[error("signature invalide")]
    Signature,
    #[error("connecteur mal formé")]
    Format,
    #[error("version plus ancienne refusée")]
    Downgrade,
}
/// Un connecteur est une simple description signée ; il ne contient jamais de programme.
pub fn load(
    json: &[u8],
    sig: &[u8; 64],
    keys: &[VerifyingKey],
    installed: Option<u32>,
) -> Result<Connector, ConnectorError> {
    let sig = Signature::from_bytes(sig);
    if !keys.iter().any(|k| k.verify_strict(json, &sig).is_ok()) {
        return Err(ConnectorError::Signature);
    }
    let c: Connector = serde_json::from_slice(json).map_err(|_| ConnectorError::Format)?;
    crate::net::check_url(&c.feed).map_err(|_| ConnectorError::Format)?;
    if c.min_delay < 2 {
        return Err(ConnectorError::Format);
    }
    if installed.is_some_and(|v| c.version < v) {
        return Err(ConnectorError::Downgrade);
    }
    Ok(c)
}
