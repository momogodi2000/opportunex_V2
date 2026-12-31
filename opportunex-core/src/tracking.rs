use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Status {
    Decouverte,
    AExaminer,
    EnPreparation,
    Prete,
    Soumise,
    Entretien,
    Acceptee,
    Refusee,
    Retiree,
    Expiree,
    Archivee,
}
use Status::*;
pub const ALL: [Status; 11] = [
    Decouverte,
    AExaminer,
    EnPreparation,
    Prete,
    Soumise,
    Entretien,
    Acceptee,
    Refusee,
    Retiree,
    Expiree,
    Archivee,
];
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum MoveError {
    #[error("changement de statut interdit")]
    Forbidden,
    #[error("seul l'utilisateur peut confirmer le dépôt")]
    NeedsUser,
}
/// Opportunex ne déclare jamais elle-même qu'une candidature a été déposée.
pub fn change(from: Status, to: Status, by_user: bool) -> Result<Status, MoveError> {
    let ok = matches!(
        (from, to),
        (Decouverte, AExaminer)
            | (AExaminer, EnPreparation | Archivee | Expiree)
            | (EnPreparation, Prete | Retiree | Expiree)
            | (Prete, Soumise | Expiree | EnPreparation | Retiree)
            | (Soumise, Entretien | Acceptee | Refusee | Retiree)
            | (Entretien, Acceptee | Refusee | Retiree)
            | (Acceptee | Refusee | Expiree | Retiree, Archivee)
    );
    if !ok {
        return Err(MoveError::Forbidden);
    }
    if !by_user && to != Expiree {
        return Err(MoveError::NeedsUser);
    }
    Ok(to)
}
