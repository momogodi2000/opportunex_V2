# Installer Opportunex sous Windows / Install on Windows

> **État / Status :** 4.0.0-dev.1 est une **préversion**, installateur **non signé**.
> 4.0.0-dev.1 is a **preview**, the installer is **unsigned**.

## Français
1. Windows 10 ou 11, 64 bits. L'application utilise WebView2, présent sur Windows 11.
2. Ouvrez `Opportunex_<version>_x64-setup.exe`. Tant qu'il n'est pas signé, Windows affiche
   « éditeur inconnu ». Avant de continuer, comparez l'empreinte SHA-256 du fichier avec celle
   de `SHA256SUMS.txt` obtenue auprès d'ETS Monthe Network :
   `Get-FileHash .\Opportunex_<version>_x64-setup.exe`
3. L'installation se fait pour votre compte, sans droits d'administrateur. Choisissez la langue
   et acceptez la licence AGPL-3.0.
4. Au premier lancement, créez un profil : un nom et un mot de passe de 12 caractères au moins.
5. Écrivez les 12 mots de secours sur papier. Sans eux et sans le mot de passe, les données
   sont perdues.
6. Facultatif : importez ou écrivez votre CV, ajoutez une source, activez la recherche automatique.
- **Sans Internet :** tout ce qui est enregistré reste utilisable ; seules les lectures de sites attendent.
- **Fichiers :** exports et sauvegardes vont dans `Documents\Opportunex`, ou dans
  `Téléchargements\Opportunex` si Windows protège Documents (« accès contrôlé aux dossiers »).
- **Mettre à jour :** sauvegardez, puis lancez le nouvel installateur par-dessus : les données
  sont conservées. Opportunex peut aussi le télécharger et le vérifier (manifeste signé requis).
- **Désinstaller :** Paramètres > Applications. Les données restent dans
  `%LOCALAPPDATA%\com.monthenetwork.opportunex` ; supprimez ce dossier pour les effacer.

## English
1. Windows 10 or 11, 64-bit. The app uses WebView2, which Windows 11 includes.
2. Open `Opportunex_<version>_x64-setup.exe`. Until it is signed, Windows shows
   "unknown publisher". Before continuing, compare the file's SHA-256 with the one in
   `SHA256SUMS.txt` obtained from ETS Monthe Network:
   `Get-FileHash .\Opportunex_<version>_x64-setup.exe`
3. It installs for your account only, without administrator rights. Choose your language and
   accept the AGPL-3.0 licence.
4. On first launch, create a profile: a name and a password of at least 12 characters.
5. Write the 12 recovery words on paper. Without them and the password, the data is lost.
6. Optional: import or write your CV, add a source, turn on automatic search.
- **Offline:** everything saved stays usable; only reading websites waits.
- **Files:** exports and backups go to `Documents\Opportunex`, or `Downloads\Opportunex` when
  Windows protects Documents ("Controlled folder access").
- **Update:** back up, then run the new installer over the old one: data is kept. Opportunex
  can also download and verify it (signed manifest required).
- **Uninstall:** Settings > Apps. Data stays in `%LOCALAPPDATA%\com.monthenetwork.opportunex`;
  delete that folder to erase it.

## Dons / Donations

Les dons se font sur https://monthenetwork.com ; l'application ne contient aucune clé de
paiement. Donations are made on the official portal; the app holds no payment key.
