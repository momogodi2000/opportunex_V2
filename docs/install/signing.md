# Signature du code / Code signing

Aucun certificat n'existe aujourd'hui : les paquets sortent **non signés** et Windows
affiche un avertissement SmartScreen. Ne publiez jamais avec un certificat auto-signé.

No certificate exists yet: packages are built **unsigned** and Windows shows a SmartScreen
warning. Never ship a self-signed certificate.

## Obtenir un certificat / Getting a certificate

Check prices and eligibility with the provider; these offers change.

1. A code signing certificate (OV or EV) from a certificate authority, for example
   Certum, Sectigo, DigiCert or SSL.com. They verify the identity of ETS Monthe Network
   (registration documents, address, phone). Since June 2023 the private key of a newly
   issued certificate lives on a hardware token or in the provider's cloud HSM, so it
   usually **cannot** be exported as a `.pfx` file.
2. Or a Microsoft signing service (Azure Artifact Signing, formerly Trusted Signing), if
   the company is eligible in its country.

A certificate does not remove the SmartScreen warning at once: reputation builds with
downloads.

## Configurer / Configure

`scripts/build-windows.ps1` signs when one of these is set (first match wins), then checks
that the installer's signature is `Valid`, otherwise it fails.

| Case | Variables |
|---|---|
| Cloud signing service or token tool | `OPX_SIGN_COMMAND`: JSON `{"cmd":"…","args":["…","%1"]}`, `%1` is the file to sign |
| Certificate in the Windows user store (token plugged in) | `OPX_SIGN_THUMBPRINT`, `OPX_SIGN_TIMESTAMP_URL` |
| Exportable `.pfx` (older certificates) | `WINDOWS_CERTIFICATE` (base64), `WINDOWS_CERTIFICATE_PASSWORD`, `OPX_SIGN_TIMESTAMP_URL` |

The timestamp address is given by the certificate provider (RFC 3161).

Local build, in PowerShell:

```powershell
. .\scripts\build-env.ps1
.\scripts\build-windows.ps1 -DryRun   # shows the signing setting, builds nothing
.\scripts\build-windows.ps1
```

GitHub Actions (workflow `installateurs`): add the values as repository **secrets** with the
same names, under Settings → Secrets and variables → Actions. A cloud signing tool also
needs its own installation and login steps in the workflow. A USB token cannot be used on a
hosted runner.

Never commit a certificate, a password or a token to the repository.

## Linux

`.deb` and AppImage files are not signed individually. When the secrets
`LINUX_GPG_PRIVATE_KEY` (armored) and `LINUX_GPG_PASSPHRASE` are set, the workflow signs
`SHA256SUMS` (`SHA256SUMS.asc`). Create the key on your own computer
(`gpg --full-generate-key`), keep a backup, publish the public key on the portal. Users
check with `gpg --verify SHA256SUMS.asc SHA256SUMS && sha256sum -c SHA256SUMS`.

## Mises à jour / Updates

The update manifest signature (`MONTHE_UPDATE_PUBKEY`) is separate from code signing and
does not replace it.
