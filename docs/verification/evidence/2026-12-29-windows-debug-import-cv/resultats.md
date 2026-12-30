# Import de CV

- 2026-12-29, Windows 11 x64, construction **debug** 4.0.0-dev
- SHA-256 : `641D1BC6FF0DF34399F07039DBAC0932225DFC124881CFA5908B5876A0F1AB75`
- `cargo test --workspace` : 64 réussis, 1 ignoré ; clippy `-D warnings` : réussi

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
ok  veille créée, exécutée, historisée et suspendue
ok  CV importé, champ corrigé, seule la ligne cochée ajoutée
ok  PDF endommagé refusé par le processus de lecture
ok  sauvegarde chiffrée créée
ok  profil supprimé puis restauré avec ses données
ok  profil d'essai supprimé
ok  aucune erreur de console
```

`tests/import.rs` : extraction sans invention sur un CV inventé pour l'essai ; TXT, DOCX
produit par l'application, PDF minimal écrit par le test ; fichiers abîmés, vides ou trop
gros refusés ; ajout au profil sans doublon ; copie chiffrée gardée puis retirée.

**Non vérifié** : CV réels de mise en page variée (colonnes, tableaux, PDF d'un traitement
de texte), import DOCX et PDF valide à travers l'écran, conservation de la copie depuis
l'écran, Linux, Android. Le processus de lecture est séparé et limité à 30 s, mais il
garde les droits de l'utilisateur et sa mémoire n'est pas bornée. Un CV scanné n'est pas lu.
