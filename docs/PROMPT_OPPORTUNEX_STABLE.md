# Opportunex implementation brief for coding agents

Work in `E:\IT Project\opportunex`. Act as the lead engineer responsible for delivering the complete stable application on Windows, Linux and Android. Start now. Read the project evidence, then proceed directly to implementation, integration, verification and packaging. Keep working through the entire documented roadmap, including the durable release described as 3.3. An MVP, a prototype, a written plan or a successful build alone cannot satisfy this assignment.

## 1. Establish the actual starting point

Read `docs/RUST-ESPACE-DISQUE.md` first and apply it throughout. Before heavy builds or SDK downloads, report measured free space on every affected volume, including C: and E:, Rust and Cargo versions, toolchains, targets, effective workspace and cache paths, installed SDKs and expected peak storage. Observe the note’s thresholds, monitoring, cleanup permissions and preservation rules. Keep release artifacts separate from disposable build outputs.

Read all pages, tables, diagrams, appendices and acceptance forms in these files relative to the project root.

- `docs/Opportunex_1_Cahier_des_charges.pdf`
- `docs/Opportunex_2_Dossier_d_analyse.pdf`
- `docs/Opportunex_3_Dossier_de_conception.pdf`
- `docs/Opportunex_4_Dossier_de_realisation.pdf`
- `docs/Opportunex_5_Rapport_de_deploiement.pdf`
- `docs/Opportunex_6_Rapport_du_projet.pdf`

Inspect `docs/output/` recursively, including its archives, visual identity, redesigned logo, fonts, original mockups, interactive prototype, communication kits, guides and editable sources. Compare duplicates by content. Treat simulated screens and example data as design references. Confirm which assets are approved, preserve originals and keep the logo replaceable from one shared asset source. Do not treat a design proposal as formal brand approval.

Inspect the entire working project, including applicable instructions, local changes, manifests, lockfiles, Rust modules, tests, data, migrations, examples, infrastructure, CI, security policy, licensing and source archives. Compare the root Cargo members `opportunex-core` and `opportunex-dons` with `pio-core` and `pio-dons`. Determine which code is active before merging or changing anything. Preserve user work, credentials, keys, databases and backups. Never overwrite the working tree with an archive. Verify current behavior by running the appropriate baseline checks. Historical test results provide context only.

## 2. Turn every requirement into verified behavior

Maintain a compact, machine-readable traceability matrix in `docs/verification/requirements.csv`. Record source and page, ID, required behavior, applicable platforms, implementation path, test, evidence, status and any blocker. Reconcile the declared 32 modules and 309 functional requirements against the actual text. Include every priority level, business rule, nonfunctional target, use case, guide workflow, architecture decision, deployment check, acceptance scenario and release condition. Assign IDs to unnumbered requirements. Identify omissions, duplicates and conflicts explicitly.

Use the requirements for scope, the analysis for business rules, the design for architecture and the last three reports for evidence, missing work and acceptance. Where they disagree, record the conflict and the reason for your resolution. Resolve routine engineering choices independently. Escalate only decisions that genuinely require the owner, such as conflicting licensing terms or payment authorization. Continue unrelated work immediately.

After the initial audit, implement the first incomplete end-to-end workflow in the same session. Repeat until the matrix is complete. For each workflow, connect the interface, Rust logic, persistent storage, permissions, integrations and recovery paths. Run tests, fix failures and verify the user-visible result after restart where relevant. If several agents are available, assign separate areas and a single integration owner. Share evidence and avoid conflicting edits and redundant builds.

## 3. Complete the product

Follow the documented architecture of shared Rust business logic, Tauri 2 and a locally bundled static Next.js interface. Keep privileged decisions in Rust. Use the existing implementation where it works. Cover all requirements, including the following groups.

- **M01–M06** — Local accounts, recovery, isolated profiles, guided onboarding, optional CV import, editable natural-language searches, real authorized collection, source registry, provenance, caching and offline recovery.
- **M07–M12** — Optional AI with evidence and consent, explained matching, eligibility, deduplication, results, source-backed opportunity details, application preparation, dashboard, document storage, Kanban, calendar and tracking.
- **M13–M18** — Monitoring, reminders, AI provider controls, workspaces, exports, organization permissions, encrypted synchronization, settings, privacy, maintenance, backup, restore and deletion.
- **M19–M24** — Optional GeniusPay donations, receipts, reconciliation and transparency, scam warnings with reasons and safe actions, security center, accessible low-data mode, Android integration and offline security lessons.
- **M25–M32** — First-career guidance, evidence-based CVs and exports, projects, portfolios, controlled automation, datasets, interviews, freelance missions, protected mentoring, official portal, signed updates and migration from 2.1.

Build the required backend services, administration and deployment procedures, including service recovery, monitoring and rollback. Implement French and English throughout. Validate the source catalog and permissions individually. Never count an unverified source as operational. Every production action must work with real data and reflect actual success, failure, cancellation and retry states. Keep mocks and fixtures confined to tests and clearly separate demonstrations. Never ship hardcoded results, fabricated opportunities, simulated payments or sends, false success messages, placeholder controls or unfinished production paths.

Keep manual mode as the default. Enforce explicit, revocable consent, least privilege and the documented automation limits. Block uncertain or unsafe sends. Keep match score, eligibility and scam risk separate. Show missing information honestly. Never invent CV facts. Use established security libraries, protect secrets and verify backups and restores. Use controlled test accounts and provider sandboxes for development. Production payments, real applications, public deployment and third-party messages require appropriate authorization. Record required live checks separately from simulated tests.

## 4. Design installation and onboarding for each platform

Provide three distinct installation guides and adaptive first-run flows in French and English. Detect the actual platform, installation channel, locale, device capabilities, permission state and new-install versus upgrade context. Keep help available offline. Let users resume setup, revisit help and skip optional steps. Test declined permissions, interrupted setup, limited connectivity, upgrades and recovery.

| Platform | Installation and first use |
| --- | --- |
| Windows | Provide a signed x64 setup EXE. Guide the user through publisher verification, WebView2 prerequisites, per-user installation, shortcuts, launch, existing 2.1 migration, update, repair and uninstall. Support keyboard and screen readers. |
| Linux | Provide an installable amd64 Debian package. Declare dependencies and verify WebKitGTK and secret storage. Explain graphical and terminal installation, missing dependencies, desktop launcher, upgrades and removal. Test on supported distributions and supply other documented Linux formats where required. |
| Android | Provide a signed release APK for supported devices. Use the Android system installer and channel-specific instructions. Build a touch-first onboarding flow with large controls, Android back navigation, Keystore, sharing, contextual permission requests, notification preferences and battery or background limitations. Explain denied permissions and retry paths. Omit desktop paths, shortcuts and desktop installer pages. |

Guide each user through local protection, recovery phrase handling, optional profile creation, first search, source verification and saving a first opportunity. Use the appropriate platform navigation and accessibility tools. Do not require a CV or a portal account to begin. The Android SDK and NDK are build tools. The APK is the direct installation file. Supply an AAB separately for the documented store channel.

## 5. Prove readiness on the installed applications

Run formatting, linting, dependency and license checks, unit, integration, migration, service, UI and end-to-end tests. Verify fresh installation, upgrades with preserved data, uninstall, restart, offline use, failures, rollback and backup restoration. Test production builds on the supported Windows, Linux and Android targets using real machines, suitable runners or emulators as appropriate. Record OS, architecture, device, app version, build identifier, test result and evidence. Identify emulator-only results and complete required physical-device tests separately.

Execute R01–R40 from D6 on each applicable platform, I01–I15 and G01–G08 from D5, plus every other required check. Explain each inapplicable case. Measure performance, storage, accessibility, translation coverage, user outcomes, source quality and security against the documented thresholds. Include keyboard, screen readers, 200% zoom, touch targets and low-resource Android devices. Verify the required real-world scam evaluation, independent review, user trials, migration evidence and authorized payment checks. Never infer a pass from an empty form, a mock, a synthetic corpus or a different platform.

## 6. Package and verify the release

Create reproducible build and packaging commands and CI jobs for all three platforms. Use one consistent approved stable version across manifests, installers, application UI, portal and release notes. Preserve earlier releases. Place verified deliverables under the repository’s top-level `release/` folder, using the actual version and architectures in filenames.

    release/
      windows/Opportunex-<version>-x64-Setup.exe
      linux/opportunex_<version>_amd64.deb
      android/Opportunex-<version>-arm64-v8a.apk
      android/Opportunex-<version>-play.aab
      guides/{windows,linux,android}/
      evidence/
      SHA256SUMS
      SBOM.cdx.json
      RELEASE-NOTES.fr.md
      RELEASE-NOTES.en.md

Include any other required architectures, AppImage and RPM packages, signatures, corresponding source snapshot, license notices, service deployment materials and recovery instructions. Keep private keys and secrets out of the release. Verify each package’s real format, version, architecture, signature and checksum. Install and launch the exact packaged files, then run the acceptance checks against those installations. Retain logs tied to the final artifact hashes. Keep unverified candidates in a separate staging area. Never rename binaries to imitate installers.

## 7. Continue until completion and report accurately

Do not stop after the audit, a milestone, the first platform or a documentation update. Fix defects and rerun affected checks. When a dependency is unavailable, try supported alternatives, complete every independent task and record the precise external action needed. If interrupted, preserve the matrix and a short checkpoint with the last verified build, open issues and next executable task. On resumption, inspect the current state and continue from that task.

Declare the release stable only when the complete required scope works, all applicable gates pass, required external approvals and audits are evidenced, and the installers are verified. Otherwise report the exact remaining work and distinguish implemented, tested, blocked and unverified items. Never invent signatures, approvals, results or release dates. The final report must link to the actual installers, platform guides, evidence, hashes, release notes and coverage matrix.

Also propose additional capabilities after checking for overlap with existing requirements. Rank them by user benefit, effort, privacy impact and operational cost. Consider a personal application expense tracker, an optional document-expiry reminder system and a low-bandwidth diagnostic tool that estimates download size before collection. Keep genuinely new ideas separate from the required release unless approved. Deliver the documented product first.
