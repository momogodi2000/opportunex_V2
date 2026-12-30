# Veille, rappels et notifications

- 2026-12-29, Windows 11 x64, construction **debug** 4.0.0-dev
- SHA-256 : `368768FE7472DCF09EBC263C2AE21310B7A13DE8046E3B3BDD1F3C654D3ABF53`
- `cargo test --workspace` : 60 réussis, 1 ignoré ; clippy `-D warnings` : réussi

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
ok  profil d'essai supprimé
ok  aucune erreur de console
```

Vérifié par le moteur seulement (`tests/watch.rs`, textes fabriqués pour le test) :
correspondances, rappels J-14 à J-1, annonce modifiée, source en échec répété.

**Non vérifié** : affichage d'une notification Windows, réduction dans la zone de
notification, lancement au démarrage, instance unique, passage planifié attendu
jusqu'au bout, Linux, Android.
