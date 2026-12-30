# Point de reprise — 2026-12-29 (version 4.0.0-dev)

## Dernière construction vérifiée
Windows x64, **debug**, `target\debug\opportunex-app.exe`
SHA-256 `02D3EAA1A4A6DB0C42074A28FDBFB85882A55D02985DEAA0033CB9E23AF45A4F`
Aucun installateur, aucune version release, rien sur Linux ni Android.
Preuves : `evidence/2026-12-29-windows-debug-v4-modules/` (69 tests réussis).

## Fait
Comptes et coffre chiffré, profil, collecte RSS/Atom, recherche, suivi, veille et rappels,
sauvegarde et restauration, import de CV, export, carnet, agenda (.ics), documents, analyse,
comparaison, statistiques, lettres, entretiens, IA facultative (réglée par `.env`).

## Non vérifié
Appel réel à une IA ; notification, zone de notification et démarrage automatique ; clavier
seul, lecteur d'écran, zoom 200 %, interface en anglais ; documents Word et .ics ouverts
ailleurs ; audit des dépendances ; CI jamais exécutée.

## Disque
`target/` 9,48 Gio : **seuil d'alerte de 8 Gio dépassé** ; rien supprimé sans accord.
Libre : C: 71,6 Gio, E: 46,6 Gio.

## Exigences (557)
- not_started : 375
- partial : 60
- verified_windows_debug : 35
- engine : 26
- implemented : 25
- engine_partial : 16
- blocked : 9
- service : 8
- data_only : 2
- external : 1

## Suite, dans l'ordre
1. Installateur Windows (release) : NSIS à télécharger, accord nécessaire.
2. Automatisation, synchronisation, portail, paiements, mises à jour signées, console
   d'administration : demandent serveurs, comptes et certificats du propriétaire.
3. Linux (.deb) puis Android (APK/AAB) : chaînes d'outils à télécharger, accord nécessaire.
4. Compléter les modules marqués `partial` et les exigences `engine` sans écran.

## Paiement (tranché le 2026-12-29)
GeniusPay est le seul moyen de paiement. Code : `opportunex-dons` (secrets dans le `.env` du
serveur) ; l'application ne lit que `OPX_DONS_URL` et `OPX_DONS_CLE_PUBLIQUE`. Aucun appel réel :
il faut le compte marchand, un serveur HTTPS et le webhook.

## Catalogue des sources (2026-12-29)
726 entrées dans `data/sources.tsv`, 169 flux. Sites joints ce jour ; conditions d'utilisation et
qualité des annonces non contrôlées. Relire les flux (réseau) :
`cargo test -p opportunex-core --test flux -- --ignored --nocapture`.

## Dernière vérification (Windows, debug)
clippy sans avertissement, 76 tests réussis, parcours `e2e/vault.mjs` réussi.
Ajouts : mode simple, travail indépendant (offres, devis, missions, fins de mission, prix,
missions suspectes, export Word). Preuves : `evidence/2026-12-29-windows-debug-freelance/`.
La matrice sous-estime encore des fonctions déjà présentes (modules 12, 15, 18, 19).

## Windows et dossier Documents
Sur ce poste, « l'accès contrôlé aux dossiers » bloque l'application dans Documents (événement
Defender 1123). Exports et sauvegardes vont alors dans Téléchargements\Opportunex. Le réglage
de sécurité n'a pas été modifié. À revérifier avec l'installateur signé.

`target` : 10,91 Gio (au-dessus du seuil d'alerte de 8 Gio ; aucun nettoyage sans accord).

## Recherche automatique (29/12/2026)
clippy sans avertissement, 78 tests réussis, parcours `e2e/vault.mjs` réussi (passage réel :
22 flux lus, 2 illisibles). Catalogue : 775 entrées. Preuves : `evidence/2026-12-29-windows-debug-autosearch/`.
Non observés : passage planifié et notification système. Quelques articles peuvent encore passer le filtre.

## CV, liens publics, lecture des sources (30/12/2026)
clippy sans avertissement, 84 tests réussis avant l'ajout de c04, parcours `e2e/vault.mjs` réussi.
Ajouts : nouveaux essais, cache HTTP, JSON-LD, CV principal, liens publics, clé d'API dans le
coffre, guides d'installation (`docs/install/`). Export corrigé (une lecture au lieu d'une par annonce).
`target` : 11,14 Gio (seuil d'alerte 8 Gio ; aucun nettoyage). C: 65,0 Gio, E: 44,9 Gio libres.
Non vérifiés : écrans liens publics et protection de clé, installateurs, Linux, Android.

## Accessibilité et économie de données (30/12/2026)
clippy sans avertissement, 86 tests réussis, parcours `e2e/vault.mjs` réussi, dont un contrôle
de chaque écran à 200 % (contrôles nommés, un titre, pas de défilement horizontal).
Non vérifiés : lecteurs d'écran, audit WCAG complet.

## Installateur Windows (30/12/2026)
`Opportunex_4.0.0-dev_x64-setup.exe`, 7 327 109 octets, dans `release/windows/` (non versionné),
SHA-256 2ef415c5faa312a0e054ca5b5b54a614a66e41e58bb40510a2587f9d93e0e6fc. Non signé, installation
non essayée. L'exécutable de livraison a réussi `e2e/vault.mjs`.
Disque : `target` 13,11 Gio après construction (alerte 8, action 15), E: 41,5 Gio libres ; rien nettoyé.
Linux et Android : non construits (aucune distribution WSL, aucun SDK Android sur ce poste).

## Pertinence, partage et textes hors ligne (30/12/2026)
Tri par pertinence, score et admissibilité dans la liste, poids réglables, partage d'une annonce
par fichier, liste des pièces à l'impression, confidentialité et conditions (projet de texte),
guide des premiers pas. clippy sans avertissement, 89 tests, parcours `e2e/vault.mjs` réussi.
Non vérifiés : page imprimée, guide des premiers pas. L'installateur du dossier `release/` date
d'avant ces ajouts.

## Résumé, support et rattrapage de la matrice (30/12/2026)
Résumé par phrases reprises, alerte à partager, choix du jour, recherches récentes, rappel de don
désactivé par défaut, rapport technique, liste des composants. clippy sans avertissement,
91 tests, parcours `e2e/vault.mjs` réussi. La matrice marquait « non commencés » des modules déjà
construits (suivi, recherches enregistrées) ; ils sont reclassés, avec ce qui reste à observer.
