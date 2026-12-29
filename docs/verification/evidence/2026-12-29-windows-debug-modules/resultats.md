# Version 4 en cours : essai sur la vraie application

- Date : 2026-12-29, Windows 11 Pro x64, construction **debug** 4.0.0-dev
- SHA-256 : `C25AE731FCF11A146398C43AE58995301A47FF070815567B543DEA523ED7DCDD`
- Source réelle lue pendant l'essai : https://www.minesup.gov.cm (flux RSS, 10 annonces)

```
ok  R01 coffre créé, 12 mots affichés
ok  R01 mots vérifiés, profil ouvert
ok  R04 profil sans CV rempli, adresse invalide refusée
ok  R02 réouverture par mot de passe
ok  R02 secours par la phrase
ok  R03 attente après cinq échecs
ok  R03 attente conservée après redémarrage
ok  nouveau mot de passe conservé après redémarrage
ok  R04 profil et validation conservés après redémarrage
ok  verrouillage après une minute d'inactivité, réglage conservé
ok  source publique réelle lue
ok  annonce ouverte, suivie et avancée d'une étape
ok  recherche locale et filtres
ok  message à risque expliqué
ok  parcours et CV tirés du profil saisi
ok  profil d'essai supprimé
ok  aucune erreur de console
```

Un passage sur l'avant-dernière construction a relevé une fois « Uncaught (in
promise) ». La cause supposée (fondu interrompu) est corrigée ; un seul passage
propre depuis ne le prouve pas.

Ne prouve rien pour : la version release, l'installateur, Linux, Android.
