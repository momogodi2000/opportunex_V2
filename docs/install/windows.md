# Installer Opportunex sous Windows / Install on Windows

> **État / Status :** l'installateur est produit mais **non signé**, et l'installation elle-même
> n'a pas été essayée. L'application construite a réussi le parcours automatique. / The installer
> is built but **unsigned**, and installing it has not been tested. The built app passed the
> automated check.

## Français
1. Windows 10 ou 11, 64 bits. L'application utilise WebView2, présent sur Windows 11.
2. Ouvrez `Opportunex_<version>_x64-setup.exe`. Tant qu'il n'est pas signé, Windows affiche
   « éditeur inconnu ». Avant de continuer, comparez l'empreinte SHA-256 du fichier avec celle
   de `SHA256SUMS.txt` obtenue auprès d'ETS Monthe Network :
   `Get-FileHash .\Opportunex_<version>_x64-setup.exe`
3. L'installation se fait pour votre compte, sans droits d'administrateur. Choisissez la langue.
4. Au premier lancement, créez un profil : un nom et un mot de passe de 12 caractères au moins.
5. Écrivez les 12 mots de secours sur papier. Sans eux et sans le mot de passe, les données
   sont perdues.
6. Facultatif : importez ou écrivez votre CV, ajoutez une source, activez la recherche automatique.
- **Sans Internet :** tout ce qui est enregistré reste utilisable ; seules les lectures de sites attendent.
- **Fichiers :** exports et sauvegardes vont dans `Documents\Opportunex`, ou dans
  `Téléchargements\Opportunex` si Windows protège Documents (« accès contrôlé aux dossiers »).
- **Mettre à jour :** sauvegardez, puis lancez le nouvel installateur.
- **Désinstaller :** Paramètres > Applications. Les données restent dans
  `%LOCALAPPDATA%\com.monthenetwork.opportunex` ; supprimez ce dossier pour les effacer.

## English
1. Windows 10 or 11, 64-bit. The app uses WebView2, which Windows 11 includes.
2. Open `Opportunex_<version>_x64-setup.exe`. Until it is signed, Windows shows
   "unknown publisher". Before continuing, compare the file's SHA-256 with the one in
   `SHA256SUMS.txt` obtained from ETS Monthe Network:
   `Get-FileHash .\Opportunex_<version>_x64-setup.exe`
3. It installs for your account only, without administrator rights. Choose your language.
4. On first launch, create a profile: a name and a password of at least 12 characters.
5. Write the 12 recovery words on paper. Without them and the password, the data is lost.
6. Optional: import or write your CV, add a source, turn on automatic search.
- **Offline:** everything saved stays usable; only reading websites waits.
- **Files:** exports and backups go to `Documents\Opportunex`, or `Downloads\Opportunex` when
  Windows protects Documents ("Controlled folder access").
- **Update:** back up, then run the new installer.
- **Uninstall:** Settings > Apps. Data stays in `%LOCALAPPDATA%\com.monthenetwork.opportunex`;
  delete that folder to erase it.

## Dons / Donations

L'application ne contient aucune clé de paiement. Les dons passent par le service de dons,
qui seul détient les clés GeniusPay.
The application holds no payment key. Donations go through the donation service, the only
holder of the GeniusPay keys.

- **Sur ce PC / on this PC :** `.\scripts\dons-local.ps1`, puis Soutenir / Support.
- **Pour tous / for everyone :** déployer `infra/compose.yaml` sur un serveur avec un nom de
  domaine (`infra/.env` : clés GeniusPay et `OPX_DOMAINE`), puis reconstruire l'application
  avec `OPX_DONS_URL` et `OPX_DONS_CLE_PUBLIQUE`.
