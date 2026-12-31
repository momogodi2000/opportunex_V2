# Installer Opportunex sous Linux / Install on Linux

> **État / Status :** les paquets DEB et AppImage de 4.0.0-dev.1 se construisent avec le flux
> GitHub `installateurs` ; vérifiez qu'il a réussi avant de les distribuer. Pas de RPM.
> DEB and AppImage are built by the `installateurs` GitHub workflow; check it passed before
> distributing them. No RPM.

## Français
1. Debian ou Ubuntu récent, amd64.
2. Vérifiez l'empreinte : `sha256sum opportunex_<version>_amd64.deb`
3. En ligne de commande : `sudo apt install ./opportunex_<version>_amd64.deb`
   (les dépendances, dont WebKitGTK, sont installées par `apt`). En mode graphique : ouvrez le
   fichier avec le gestionnaire de logiciels.
4. Lancez « Opportunex » depuis le menu, créez un profil et notez les 12 mots de secours sur papier.
AppImage : `chmod +x Opportunex_<version>_amd64.AppImage`, puis lancez-la.
5. Dépendance manquante : `sudo apt --fix-broken install`.
6. Mettre à jour : sauvegardez, puis installez le nouveau paquet. Retirer :
   `sudo apt remove opportunex`. Les données restent dans
   `~/.local/share/com.monthenetwork.opportunex`.

## English
1. Recent Debian or Ubuntu, amd64.
2. Check the file: `sha256sum opportunex_<version>_amd64.deb`
3. Terminal: `sudo apt install ./opportunex_<version>_amd64.deb` (`apt` installs dependencies,
   including WebKitGTK). Graphical: open the file with your software centre.
4. Start "Opportunex" from the menu, create a profile and write the 12 recovery words on paper.
AppImage: `chmod +x Opportunex_<version>_amd64.AppImage`, then run it.
5. Missing dependency: `sudo apt --fix-broken install`.
6. Update: back up, then install the new package. Remove: `sudo apt remove opportunex`. Data
   stays in `~/.local/share/com.monthenetwork.opportunex`.
