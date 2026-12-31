# Opportunex

Auteur : **ING Momo Godi Yvan**, ETS Monthe Network. Licence : AGPL-3.0-only.

| Dossier | Contenu |
|---|---|
| `opportunex-core` | Moteur commun : recherche, score, orientation, CV, automatisation, bouclier, coffre, journal, base chiffrée |
| `opportunex-dons` | Service de dons GeniusPay |
| `data` | 48 métiers, 96 projets, 195 synonymes, 110 sources et ESCO (données : CC BY-SA 4.0, conditions des sources à respecter) |
| `exemples` | Profil fictif pour créer un CV |
| `infra` | Conteneur, HTTPS, sauvegarde et restauration |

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

Portail officiel : monthenetwork.com

## État

Le moteur et le service de dons sont testés sous Linux. L'orientation, le CV Word et les règles d'automatisation sont testés ; aucun courriel n'est encore envoyé. Dans `sources.tsv`, une source « à vérifier » ne doit pas être activée. Les écrans Tauri et Next.js, la collecte réseau complète et les paquets Windows, Linux et Android restent à produire. GeniusPay a été simulé : aucun paiement réel n'a été effectué.

Avant publication, ajouter le texte officiel complet de l'AGPL v3 dans un fichier `LICENSE`.
