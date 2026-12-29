//! Moteur de la PIO : identique sous Windows, Linux et Android.
#![forbid(unsafe_code)]
pub mod audit;
pub mod connector;
pub mod dedup;
pub mod donation;
pub mod extract;
pub mod net;
pub mod query;
pub mod scam;
pub mod score;
pub mod store;
pub mod text;
pub mod tracking;
pub mod vault;
