# Audit findings (29 December 2026)

> Note (2026-12-31) : constat historique. Depuis, `opportunex-dons`, `pio-dons` et `infra/`
> ont été retirés ; les paiements relèvent du seul portail officiel.

Companion to `requirements.csv`. In the matrix, `engine` means the rule exists in
Rust but has no screen or persistence path yet; it does not mean the requirement
is met.

## Code base

- Active: Cargo members `opportunex-core` and `opportunex-dons`.
- `pio-core` and `pio-dons` are the earlier generation (no career, CV, automation,
  data or ranking modules). They are not built, and are left untouched.
- No Tauri project, no Next.js interface, no network client, no installer.
- The folder is not a Git repository. `.github/workflows/controle.yml` has
  therefore never run.
- `LICENSE` is missing although the manifests declare AGPL-3.0-only.

## Coverage checks

- D1 declares 32 modules and 309 functional requirements (199 M, 91 S, 19 C).
  The text contains exactly those numbers, with no duplicate identifier.

## Conflicts and resolutions

| Topic | Sources | Resolution |
|---|---|---|
| Database key | EF-18.04 says derived from the password; S02, D3 and the code use a random key wrapped by Argon2id | Keep the random wrapped key (S02) |
| Folder layout | D3 shows `apps/bureau-mobile` and `crates/`; the crates sit at the root | Keep the crates where they are; put the interface in `apps/bureau-mobile` |
| Donation checks | The brief lists G01-G08; D5 defines G01-G09 | Keep G09 (offline receipt check) |
| Score and deadline | EF-08.01 lists the deadline as a weighted criterion; D3 section 07 gives it no weight (it blocks and sorts) | Follow D3, as implemented |
| Windows package | D3 allows NSIS or MSI; the brief asks for a setup EXE | NSIS |
| Linux formats | The brief requires DEB; D1 deliverable 2 lists AppImage, DEB and RPM | All three |
| Currency | D3: GeniusPay documents XOF, Cameroon operators use XAF | Owner check with a real payment before opening donations |

## Decisions only the owner can take

- Licence: the public portal announces proprietary 2.1; version 3 is meant to be
  AGPL v3 (R20 in D1). Needed before any public release.
- Written legal opinion on donations (law 83/002) before production payments.
- Portal text linking support to an AI quota contradicts "same functions for all".
- Logo: the only approved-looking asset is the 400 px PNG extracted from D1; no
  vector original. `Opportunex_logo_modern_v1.png` is a proposal, not adopted.

## Needed from outside (cannot be produced in this repository)

GeniusPay merchant account; code-signing certificate (Windows); Android keystore
and developer identity; fictitious 2.1 export; 400 annotated real notices;
external security audit; user trials; physical Windows 10, Linux and Android
test devices.

## Décision à prendre : les 16 objectifs (EF-02.07)

Le cahier des charges annonce « 16 objectifs proposés » sans les nommer. La liste
utilisée est une **proposition**, dans `opportunex-core/src/profile.rs` (`GOALS`) :
emploi, stage, alternance, missions indépendantes, bourse, formation, concours,
subvention, financement de projet, incubateur, marchés publics, bénévolat,
mentorat, départ à l’étranger, événements, aide sociale.

## Décisions du propriétaire (2026-12-29)

- La version stable visée est la **4.0** (les dossiers parlent de 3.0).
- Toutes les interfaces sont refaites ; aucune donnée fictive dans l'application.

## Choix techniques à connaître

- La lecture des sources ignore le mandataire (proxy) du système, pour que le
  contrôle des adresses internes reste fiable.
- ReliefWeb refuse la lecture automatique (robots.txt) : respecté.
