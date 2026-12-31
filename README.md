# Opportunex

Auteur : **ING Momo Godi Yvan**, ETS Monthe Network. Licence : AGPL-3.0-only.

| Dossier | Contenu |
|---|---|
| `opportunex-core` | Moteur commun : recherche, score, orientation, CV, automatisation, bouclier, coffre, journal, base chiffrée |
| `apps/bureau-mobile` | Application Windows/Linux (Tauri, Next.js) |
| `data` | 48 métiers, 96 projets, 195 synonymes, 110 sources et ESCO (données : CC BY-SA 4.0, conditions des sources à respecter) |
| `exemples` | Profil fictif pour créer un CV |

## Construire sous Windows

Il faut Rust, Node.js, les outils C++ de Visual Studio et Strawberry Perl (pour SQLCipher).

    . .\scripts\build-env.ps1
    cd apps\bureau-mobile
    npm ci
    npx tauri build --debug --no-bundle
    node e2e\vault.mjs ..\..\target\debug\opportunex-app.exe
    cd ..\..
    cargo test --workspace

L'interface doit être construite (`npm run build`) avant `cargo test`. L'état
exigence par exigence est dans `docs/verification/requirements.csv`.

## Essayer

    cargo test --workspace
    cargo run --release -p opportunex-core -- comprendre "bourses de master en cybersécurité"
    cargo run --release -p opportunex-core -- verifier "Envoyez 15 000 FCFA de frais de dossier par Orange Money"
    cargo run --release -p opportunex-core -- orienter "Excel, statistiques" données
    cargo run --release -p opportunex-core -- cv exemples/profil_fictif.json cv.docx "Stage : Excel, SQL, Python"

Portail officiel : https://monthenetwork.com (téléchargements, mises à jour, dons). Voir
`docs/OFFICIAL_PORTAL.md`. Installation : `docs/install/`.

## Installateur

Signature (seulement avec un certificat configuré) : `docs/install/signing.md`. Licences des
composants tiers : `THIRD_PARTY_NOTICES.txt`, à régénérer avec
`node scripts/third-party-notices.mjs` après tout changement de dépendances (vérifié en CI).

    . .\scripts\build-env.ps1
    cd apps\bureau-mobile
    npm ci
    $env:MONTHE_UPDATE_PUBKEY = "<clé publique du portail, base64>"   # facultatif
    npx tauri build --bundles nsis

Linux : flux GitHub `installateurs` (ou les mêmes commandes sous Linux avec
`--bundles deb,appimage`).

## État

4.0.0-dev.1, préversion. Le moteur est testé par `cargo test --workspace`. Restent à faire :
signature des installateurs, essais manuels sous Linux, Android, envoi de courriels (les
règles d'automatisation n'en envoient pas). Dans `sources.tsv`, une source « à vérifier » ne
doit pas être activée. L'état exigence par exigence : `docs/verification/requirements.csv`.
