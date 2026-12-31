# Official portal integration

Downloads, release notices and GeniusPay donations belong to https://monthenetwork.com.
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

New donations are made on the hosted portal page; the desktop holds no merchant key and no
webhook secret, and never marks a payment as received by itself. Existing receipt history is
kept. The older receipt screen appears only when a pinned receipt public key
(`OPX_DONS_CLE_PUBLIQUE`) is built in; it talks to `https://monthenetwork.com/api` only
(loopback in debug builds) and accepts "received" only with a matching signed receipt.

`opportunex-dons`, `pio-dons`, `pio-core` and `infra/` are historical standalone
implementations. Do not deploy them; `opportunex-dons` now refuses to start without
`OPX_SERVICE_HISTORIQUE=oui`. Do not delete their databases or secrets: existing payment
history may need reconciliation.

## Packages

The checked-in 4.0.0-dev installer predates these changes. The current version is
4.0.0-dev.1 (preview). The `installateurs` workflow builds the Windows NSIS installer and the
Linux DEB and AppImage, each with `SHA256SUMS`, without publishing anything. RPM is not
produced: it has not been verified. Set the repository variable `MONTHE_UPDATE_PUBKEY`
before building packages meant for distribution, then register them with the portal release
script. Debian sorts `4.0.0-dev.1` after `4.0.0`: remove a development package before
installing the future stable `4.0.0` DEB.

FR : dons sur le portail seulement, aucun secret de paiement sur le poste. Le téléchargement
dans l'application exige un manifeste signé ; rien ne s'installe sans confirmation. Les
fonctions locales restent utilisables hors ligne.
