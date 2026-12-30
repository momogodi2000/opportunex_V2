# Format d'export (`opportunex.export`, version 1)

Les fichiers exportés ne sont **pas chiffrés**.

## Export complet

Un dossier neuf `Opportunex-export-AAAA-MM-JJ[-n]` :

- `donnees.json` : toutes les données du profil ;
- `annonces.csv` : toutes les annonces ;
- `cv/` : les copies de CV que la personne a choisi de garder, telles quelles.

## `donnees.json`

UTF-8. Les dates et heures sont des secondes depuis le 1er janvier 1970 (UTC), sauf
`deadline`, écrite `AAAA-MM-JJ`.

| Clé | Contenu |
|---|---|
| `schema`, `version`, `exported_at` | identification du format |
| `account` | `name`, `email` |
| `profile` | profil saisi (formation, expériences, compétences, objectifs…) |
| `cv` | `target`, `phone`, ou `null` |
| `cv_files` | `name`, `added_at`, `file` (chemin dans le dossier) |
| `sources` | sources ajoutées et leur dernier état |
| `notices` | `id`, `url`, `title`, `organisation`, `body`, `deadline`, `category`, `read_at`, `tracking`, `note` |
| `watches`, `watch_history`, `alerts` | veilles, exécutions (30 dernières), alertes |
| `settings` | `lock_minutes`, `watch` (rappels et notifications) |

`tracking` vaut `null` ou l'une de : `AExaminer`, `EnPreparation`, `Prete`, `Soumise`,
`Entretien`, `Acceptee`, `Refusee`, `Retiree`, `Expiree`, `Archivee`, `Decouverte`.

Absents : mot de passe, phrase de secours, clés, réglages de dossiers.

## Export d'une recherche

`annonces-AAAA-MM-JJ[-n].json` contient `schema`, `version`, `exported_at` et `notices`.

## CSV

UTF-8 avec BOM, séparateur virgule, fins de ligne CRLF. Colonnes : `titre`, `organisme`,
`categorie`, `date_limite`, `adresse`, `lu_le`, `suivi`, `notes`. Une cellule commençant
par `=`, `+`, `-` ou `@` est précédée d'une apostrophe pour qu'un tableur ne l'exécute pas.

La relecture d'un export par l'application n'existe pas encore : pour restaurer un profil,
utiliser la sauvegarde.
