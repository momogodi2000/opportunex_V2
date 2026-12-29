# Point de reprise — 2026-12-29 (version 4.0.0-dev)

## Dernière construction vérifiée
Windows x64, **debug**, `target\debug\opportunex-app.exe`
SHA-256 `C25AE731FCF11A146398C43AE58995301A47FF070815567B543DEA523ED7DCDD`
Aucun installateur, aucune version release, rien sur Linux ni Android.

## Fait
Interfaces refaites. Écrans : entrée, accueil, recherche, fiche, suivi,
vérification, parcours, CV, sources, profil, réglages. Collecte RSS/Atom réelle.

## Contrôles
- fmt, clippy `-D warnings` : réussis ; `cargo test --workspace` : 59 réussis,
  1 ignoré (lecture réseau à la demande)
- Essai dans l'application : `evidence/2026-12-29-windows-debug-modules/`
- Non faits : audit des dépendances, `--locked`, CI jamais exécutée, clavier
  seul, lecteur d'écran, zoom 200 %, interface en anglais, export Word,
  ouverture d'une source, ajout manuel par l'écran, changement de mot de passe

## Disque
`target/` 4,79 Go (alerte à 8 Go). Libre : C: 68,5 Go, E: 51,3 Go.

## Exigences (535)
- not_started : 399
- partial : 32
- engine : 26
- verified_windows_debug : 22
- implemented : 19
- engine_partial : 17
- blocked : 9
- service : 8
- data_only : 2
- external : 1

## Suite, dans l'ordre
1. Veille planifiée, rappels d'échéance et notifications (M13).
2. Import de CV (M03), documents générés, calendrier, export iCalendar.
3. Sauvegarde et restauration chiffrées (M18).
4. Installateur Windows (release), puis Linux et Android : le téléchargement des
   outils demande l'accord du propriétaire.
5. IA au choix de l'utilisateur, synchronisation, dons GeniusPay, organisations,
   portail, mises à jour signées : plusieurs exigent des comptes et des clés que
   seul le propriétaire peut fournir (voir `findings.md`).
