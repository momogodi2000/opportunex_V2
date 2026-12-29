# Coffre et profil : essai sur la vraie application

- Date : 2026-12-29 · Windows 11 Pro 10.0.26200 x64 · WebView2 159.0.4402.78
- Construction : `npx tauri build --debug --no-bundle` (3.0.0-dev), `target\debug\opportunex-app.exe`
- SHA-256 : voir `docs/verification/checkpoint.md`
- Commande : `node apps/bureau-mobile/e2e/vault.mjs <exe> [dossier des captures]` (code 0)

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
ok  profil d'essai supprimé
ok  aucune erreur de console
```

Deux passages précédents ont échoué à l'étape du verrouillage automatique ; le
second a compté 81 saisies réelles reçues par la fenêtre. L'essai arrête
désormais la souris et le clavier du poste pendant cette attente : il prouve le
verrouillage, pas son report par l'activité.

Ne prouve rien pour : la version release, l'installateur, Linux, Android.
