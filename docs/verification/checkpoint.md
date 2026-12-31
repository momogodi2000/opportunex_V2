# Point de reprise — 2026-12-31 (version 4.0.0-dev, branche v4-dev)

## Dernière construction vérifiée
- Windows x64, installateur NSIS : `release/windows/` avec `SHA256SUMS.txt`. 44 étapes de
  `e2e/vault.mjs` réussies sur l'exécutable release, dont un appel Gemini réel.
- Linux (deb, rpm, AppImage) : workflow GitHub `linux`, artefact `opportunex-linux`. Le
  paquet deb s'installe et l'application reste ouverte 20 s ; aucun essai à la main.
- Preuves : `evidence/2026-12-31-windows-release/`.

## Dons et IA
- Don et assistance depuis l'application via monthenetwork.com/api/v1 (essais sur serveur
  local seulement, jamais sur le portail réel). Aucune clé de paiement ; l'ancien service
  de dons est retiré du dépôt.
- Clé Gemini intégrée à la compilation (`OPX_GEMINI_KEY`), brouillée mais extractible.
  La version Linux ne l'a que si le secret `OPX_GEMINI_KEY` est réglé sur GitHub.

## Suite
1. Activer et vérifier les dons côté portail (voir le dépôt du portail).
2. Remplacer la clé Gemini affichée dans le journal d'une session de travail.
3. Android, signature des installateurs ; générer la clé des mises à jour.
