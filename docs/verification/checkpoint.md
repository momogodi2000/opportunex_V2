# Point de reprise — 2026-12-31 (version 4.0.0-dev, branche v4-dev)

## Dernière construction vérifiée
- Windows x64, installateur NSIS : `release/windows/` avec `SHA256SUMS.txt`. 44 étapes de
  `e2e/vault.mjs` réussies sur l'exécutable release, dont un appel Gemini réel.
- Linux (deb, rpm, AppImage) : workflow GitHub `linux`, artefact `opportunex-linux`. Le
  paquet deb s'installe et l'application reste ouverte 20 s ; aucun essai à la main.
- Preuves : `evidence/2026-12-31-windows-release/`.

## Dons et IA
- Aucune clé GeniusPay dans l'application. Pages de paiement réelles créées (200 XAF, 5 EUR),
  aucun paiement effectué. Service de dons **non hébergé** : sans lui l'écran Soutenir
  indique que les dons ne sont pas ouverts.
- Clé Gemini intégrée à la compilation (`OPX_GEMINI_KEY`), brouillée mais extractible.
  La version Linux ne l'a que si le secret `OPX_GEMINI_KEY` est réglé sur GitHub.

## Suite
1. Héberger le service de dons (`infra/`), puis reconstruire avec `OPX_DONS_URL` et
   `OPX_DONS_CLE_PUBLIQUE`.
2. Effectuer un don réel et vérifier la réception et le reçu.
3. Remplacer la clé Gemini affichée dans le journal d'une session de travail.
4. Android, signature des installateurs, mises à jour.
