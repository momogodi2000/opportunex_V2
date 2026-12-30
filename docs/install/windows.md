# Installer Opportunex sous Windows / Install on Windows

> **État / Status :** l'installateur n'est pas encore produit ni signé. Ce guide décrit la
> procédure prévue ; elle n'a pas été essayée. / The installer has not been built or signed yet.
> This is the planned procedure and has not been tested.

## Français
1. Windows 10 ou 11, 64 bits. L'application utilise WebView2, présent sur Windows 11.
2. Ouvrez `Opportunex_<version>_x64-setup.exe`. Avant de continuer, vérifiez que l'éditeur
   affiché est « ETS Monthe Network ». Si Windows ne montre aucun éditeur, comparez
   l'empreinte SHA-256 du fichier avec celle publiée :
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
2. Open `Opportunex_<version>_x64-setup.exe`. Check that the publisher shown is
   "ETS Monthe Network". If Windows shows none, compare the file's SHA-256 with the published one:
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
