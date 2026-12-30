# Sauvegarde et restauration

- 2026-12-29, Windows 11 x64, construction **debug** 4.0.0-dev
- SHA-256 : `E0814A2D2D4E44AE91C1AB2C33A2CDB0C07587C65282585007DCB410F5CF07CF`
- `cargo test --workspace` : 61 réussis, 1 ignoré ; clippy `-D warnings` : réussi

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
ok  sauvegarde chiffrée créée
ok  profil supprimé puis restauré avec ses données
ok  profil d'essai supprimé
ok  aucune erreur de console
```

`tests/backup.rs` : rien en clair dans le fichier, mauvais mot de passe refusé, fichier
altéré ou tronqué refusé sans créer de profil, restauration par mot de passe et par
phrase sans remplacer l'existant, rotation limitée aux sauvegardes du profil.

**Non vérifié** : sauvegarde automatique planifiée dans l'application, dossier proposé
(Documents), restauration sur un autre ordinateur, disque plein, Linux, Android.
