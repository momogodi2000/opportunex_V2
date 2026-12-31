# Modules hors ligne — Windows x64 debug, 2026-12-29

Exécutable SHA-256 `02D3EAA1A4A6DB0C42074A28FDBFB85882A55D02985DEAA0033CB9E23AF45A4F`.

- `cargo test --offline --workspace` : 69 réussis, 1 ignoré (lecture réseau à la demande)
- `cargo clippy --offline --workspace --all-targets -- -D warnings` : réussi
- `node apps/bureau-mobile/e2e/vault.mjs` sur l'application construite : toutes les étapes
  réussies, aucune erreur de console (carnet, agenda, coffre de documents, statistiques,
  comparaison, analyse, lettre, entretien, IA éteinte sans réglage, sauvegarde, export,
  restauration)

Non vérifié : appel réel à un fournisseur d'IA (aucune clé ; le connecteur n'est essayé que
contre un serveur d'essai local, `opportunex-core/tests/ia.rs`), export .ics ouvert dans un
agenda, lettre Word ouverte dans Word, interface en anglais, Linux, Android, installateur.
