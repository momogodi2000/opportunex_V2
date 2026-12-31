# Export des données

- 2026-12-29, Windows 11 x64, construction **debug** 4.0.0-dev
- SHA-256 : `525FFEA9E4564A592EAD82C7B48F13F8EBED284DE179D858A1B0F27DD95DF348`
- `cargo test --workspace` : 65 réussis, 1 ignoré ; clippy `-D warnings` : réussi

```
ok  R01 coffre créé, 12 mots affichés
ok  R01 mots vérifiés, profil ouvert
ok  R04 profil sans CV rempli, adresse invalide refusée
ok  R02 réouverture par mot de passe
ok  R02 secours par la phrase
ok  R03 attente après cinq échecs
ok  R03 attente conservée après redémarrage
ok  nouveau mot de passe conservé après redémarrage
ok  R04 profil et validation conservés après redémarrage
ok  verrouillage après une minute d'inactivité, réglage conservé
ok  source publique réelle lue
ok  annonce ouverte, suivie et avancée d'une étape
ok  recherche locale et filtres
ok  message à risque expliqué
ok  parcours et CV tirés du profil saisi
ok  veille créée, exécutée, historisée et suspendue
ok  CV importé, champ corrigé, seule la ligne cochée ajoutée
ok  PDF endommagé refusé par le processus de lecture
ok  sauvegarde chiffrée créée
ok  données exportées en JSON et CSV
ok  profil supprimé puis restauré avec ses données
ok  profil d'essai supprimé
ok  aucune erreur de console
```

`tests/export.rs` : formules neutralisées dans le CSV, aucun fichier écrasé, export
complet avec copie de CV dont le nom ne sort pas du dossier.

**Non vérifié** : ouverture du CSV dans Excel, dossier proposé (Documents), export hors
réseau, Linux, Android. Format : `docs/export-format.md`.
