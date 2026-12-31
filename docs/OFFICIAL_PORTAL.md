# Official portal integration

Downloads, release notices and donations belong to https://monthenetwork.com.
The implementation and deployment runbook live in the EtsmontheNetwork repository at
`docs/OFFICIAL_PORTAL.md`; `server/` is the official shared backend for both apps.

## Updates

The engine (`opportunex-core/src/update.rs`) asks
`GET /api/v1/releases/opportunex?platform=windows-x64|linux-x64&current=VERSION&channel=stable|preview`.
Only application, version, platform and channel are sent. Automatic checks (every six hours)
are opt-in; a manual check is always available; a failure never blocks offline use.

- In-app download is offered only when `manifest` carries a valid Ed25519 `signature` for the
  public key fixed at build time (`MONTHE_UPDATE_PUBKEY`, raw 32 bytes, base64). Version,
  platform, channel, file URL, size and SHA-256 come from the signed manifest only.
- Without a key or with an invalid signature the release is only announced, and the portal is
  opened in the browser.
- Downgrades, another application/platform/channel and pre-releases on `stable` are refused.
  Asset URLs must be relative to `https://monthenetwork.com`: a static path or
  `/api/v1/download?...`, which may answer 302 to object storage (HTTPS redirects only). The
  signature covers the manifest bytes exactly as received.
- Downloads resume with `Range`; size and SHA-256 are checked before the file gets its name
  and again before launching it.
- Nothing installs silently. After confirmation, Windows opens the visible installer and the
  app closes; on Linux the package folder is opened.

## Donations

The Support screen starts a donation with `POST /api/v1/dons` (random id, app, whole
amount, country, language, optional e-mail; the id is stored first and reused on retry), opens the returned HTTPS
checkout page after checking its host, and reads the real state with
`GET /api/v1/dons/:id`. A browser return is never proof. The portal's donation page remains
available. All payment processing and every secret stay on the portal. Donations are kept
in the local database and included in the data export. The old standalone donation service
was removed from this repository (it remains in the Git history). Keep any database or
`.env` it used on disk: past payments may need reconciliation.

## Support requests

`POST /api/v1/support/tickets` sends only what the person typed, the app version, the
system and the language. Diagnostics (version, system, architecture, language) are opt-in
and shown before sending. Optional attachments:
only files the person picks, listed before sending, at most 2 and 2 MB in total before
encoding, PNG, JPEG, PDF or UTF-8 text (checked against the content). The screen warns
against attaching CVs or personal documents.

## Packages

The checked-in 4.0.0-dev installer predates these changes. The current version is
4.0.0-dev.1 (preview). The `installateurs` workflow builds the Windows NSIS installer and the
Linux DEB and AppImage, each with `SHA256SUMS`, without publishing anything. RPM is not
produced: it has not been verified. Set the repository variable `MONTHE_UPDATE_PUBKEY`
before building packages meant for distribution, then register them with the portal release
script. Debian sorts `4.0.0-dev.1` after `4.0.0`: remove a development package before
installing the future stable `4.0.0` DEB.

FR : don et demande d'assistance depuis l'écran Soutenir ; aucun traitement ni secret de paiement dans
l'application. Le téléchargement dans l'application exige un manifeste signé ; rien ne
s'installe sans confirmation. Les fonctions locales restent utilisables hors ligne.
