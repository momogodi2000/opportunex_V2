# Consignes pour un projet Rust sobre en espace disque

Ce document peut être transmis à un agent IA ou intégré aux instructions du dépôt (par exemple AGENTS.md si l'outil le prend en charge). Il constitue une politique de projet ; il n'installe ni surveillance permanente ni nettoyage automatique.

## Mission de l'agent

Développe l'application demandée en maîtrisant l'espace disque des compilations, caches, dépendances et outils. Applique ces consignes dès le démarrage et pendant le développement. Préserve les sources, données utilisateur, bases SQLite, migrations, clés, configurations et livrables à conserver. Ne prétends jamais avoir exécuté une action ou vérifié une plateforme sans l'avoir fait.

Le problème prioritaire est le stockage sur disque. Distingue-le de la RAM utilisée par le compilateur, de la RAM consommée par l'application et de la taille du binaire distribué. Aucun réglage unique n'optimise ces quatre dimensions. Les caches accélèrent le travail : leur taille n'est pas forcément inutile, mais elle doit être surveillée.

## 1. État initial obligatoire

Avant une compilation importante ou une installation de SDK :

- Identifie les plateformes réellement demandées : Windows, Linux, macOS, Android ou iOS, ainsi que les architectures utiles.
- Relève les versions de Rust et Cargo, les toolchains et cibles installées, sans installer toutes les plateformes par défaut.
- Mesure l'espace libre sur chaque volume concerné : projet, caches utilisateur, fichiers temporaires et SDK. Un projet sur E: peut aussi consommer de l'espace sur C:.
- Repère les workspaces Cargo, les workspaces imbriqués ou exclus, les copies et worktrees, ainsi que les dossiers de compilation réellement utilisés.
- Examine les fichiers .cargo/config.toml applicables et les variables d'environnement qui modifient les profils ou chemins. Ne révèle pas de secrets dans le rapport.
- Résous les chemins effectifs avec les outils Cargo disponibles, notamment cargo metadata --no-deps --format-version 1 pour target_directory. Vérifie aussi un éventuel répertoire distinct pour les fichiers intermédiaires sur les versions qui le permettent.
- Recense, s'ils existent, les caches frontend, Gradle, SDK/NDK Android, émulateurs, outils Apple, caches de compilation supplémentaires et fichiers temporaires.

Donne un résumé chiffré de la situation avant de lancer de gros téléchargements ou builds. Si tu ne peux pas accéder à la machine, fournis les commandes de diagnostic et indique clairement que les mesures sont inconnues.

## 2. Budget et seuils proposés

Ces seuils sont une politique de départ, pas des limites techniques de Rust ni des garanties :

| Indicateur | Alerte | Action avant la prochaine grosse compilation |
| --- | --- | --- |
| Total des sorties Rust d'un projet, tous workspaces et copies compris | 8 Gio | Examiner les postes les plus lourds |
| Même total | 15 Gio | Réduire les variantes/caches ou justifier un budget supérieur |
| Espace libre sur un volume utilisé | Moins que le maximum de 20 Gio et 15 % de sa capacité | Signaler le risque et évaluer la marge nécessaire |
| Espace libre | Moins que le maximum de 10 Gio et 5 % de sa capacité | Reporter les nouveaux builds/installations volumineux jusqu'à résolution |

Le budget s'adapte à un projet mobile ou à de grosses dépendances natives. N'annonce pas qu'une configuration maintiendra forcément le projet sous 15 Gio. Avant une opération, tiens compte du pic temporaire possible et de la taille observée de builds précédents.

## 3. Profils de compilation

Inspecte les profils existants avant toute modification. Pour ce propriétaire qui privilégie l'espace disque, propose comme base :

```toml
[profile.dev]
debug = 0
incremental = false
```

Fusionne ces paramètres dans la section existante ; ne crée pas de table TOML en double. Place les profils dans le manifeste à la racine du workspace effectif. Vérifie les surcharges de configuration et les profils personnalisés.

Compromis : debug = 0 réduit l'information disponible au débogueur ; incremental = false économise le cache incrémental, au prix de recompilations potentiellement plus lentes. Le profil test hérite normalement du profil dev, mais vérifie les réglages explicites existants. Pour une séance de débogage qui l'exige, réactive temporairement les informations adaptées, puis reviens à la configuration habituelle.

Ne modifie pas automatiquement les paramètres release, LTO, panic, optimisation ou symboles : ils répondent aussi à des besoins de performance, diagnostic et distribution. Une petite application distribuée n'implique pas un petit dossier de compilation. Ne change pas fréquemment les flags en espérant gagner de l'espace : chaque variante peut entraîner du travail supplémentaire.

## 4. Organisation des compilations

- Privilégie un workspace cohérent pour les crates liées quand l'architecture et les outils le permettent. Ne fusionne pas de workspaces indépendants sans vérifier les conséquences.
- Évite les doubles compilations inutiles entre le cœur Rust et une application Tauri séparée ; identifie d'abord pourquoi leurs workspaces sont distincts.
- Fais utiliser à l'éditeur, au terminal et aux scripts un emplacement de compilation cohérent lorsque leur fonctionnement le permet. Documente les exceptions nécessaires.
- Préfère un emplacement dédié par projet. N'impose pas un target global partagé entre projets sans politique d'isolation et de nettoyage : nettoyer un espace partagé peut retirer les résultats d'autres projets.
- Déplacer un cache de C: vers E: déplace l'occupation, sans la réduire. Vérifie la capacité du volume d'arrivée.
- Utilise cargo check pour les validations qui ne nécessitent pas d'exécutable. Effectue néanmoins les vrais builds et tests nécessaires : check ne valide pas tout et produit aussi des fichiers.
- Ne compile pas systématiquement debug, release, toutes les features et toutes les architectures à chaque modification. Ne réduis pas la couverture requise pour la livraison.
- N'ajoute pas de cache comme sccache sans besoin mesuré et budget explicite : il peut ajouter de l'occupation.
- Évite les compilations redondantes simultanées lancées par plusieurs outils.

## 5. Windows, Linux et mobile

Rust permet de développer du code pour desktop et mobile. L'interface et l'intégration au système nécessitent un framework adapté ; Tauri 2 est une option pour Windows, Linux, macOS, Android et iOS. Une base de code commune ne signifie pas un seul exécutable universel.

Identifie les dépendances système, les plugins compatibles et les tests requis par plateforme. Prévois des builds distincts et des environnements appropriés. Ne promets pas une compilation de toute application Windows/Linux depuis une seule machine sans vérifier sa chaîne de compilation.

Pour Android, limite SDK, NDK, architectures et images d'émulateur au besoin réel. Pour iOS, prévois macOS et Xcode. Sur une machine Windows, évite d'installer des composants qui ne permettront pas de produire le livrable demandé. La CI peut héberger des builds de plateformes supplémentaires ; elle exige aussi des budgets de cache et de rétention.

## 6. Données et sauvegardes

- Place les données persistantes et bases SQLite hors des dossiers de compilation et caches.
- Ne supprime jamais une base en raison de son âge, de son extension, de son emplacement dans Backup ou d'un nom comme test/dev. Vérifie son rôle et demande une autorisation spécifique.
- Ne retire pas isolément les journaux SQLite -wal, -shm ou -journal.
- Conserve les sources, Cargo.toml, Cargo.lock, migrations, configurations, assets nécessaires et clés de signature.
- Exclue les sorties générées des nouvelles sauvegardes de sources, des archives et du contrôle de version. Les exclusions doivent couvrir aussi les workspaces imbriqués. .gitignore n'agit ni sur les copies manuelles ni sur les fichiers déjà suivis par Git.
- Sépare les livrables à distribuer des caches nettoyables ; conserve explicitement les versions demandées.
- Lors d'une nouvelle copie de projet, évite de recopier target et les autres résultats reproductibles. Ne considère pas une ancienne sauvegarde comme un doublon sans vérification.

## 7. Surveillance pendant le travail

Mesure l'espace libre avant et après un premier build complet, une mise à jour importante, l'ajout d'une plateforme, une livraison et en fin de session significative. Relève aussi les tailles des principaux dossiers générés. Évite les parcours récursifs coûteux à chaque petite modification ; utilise un contrôle léger de l'espace libre plus fréquemment.

Si la croissance dépasse les seuils, identifie ce qui grossit : dépendances natives, symboles, incrémental, anciennes variantes, sorties frontend ou SDK. Ne suppose pas que tout provient de l'incrémental.

Consigne dans un petit fichier de suivi : date, chemins, tailles, espace libre, modifications de réglages et nettoyages réellement effectués. Précise si les tailles sont logiques ou allouées ; évite les doubles comptes entre un dossier parent et ses enfants. N'écris jamais de secrets dans ce suivi.

## 8. Nettoyage encadré

Ne nettoie pas après chaque compilation : cela détruirait le bénéfice des caches. Nettoie en fonction du budget, des variantes abandonnées ou d'une mise en pause du projet.

Avant toute suppression :

1. Présente les chemins exacts, leur rôle, le gain estimé et les conséquences.
2. Réutilise une autorisation existante uniquement si elle couvre exactement ce périmètre ; sinon demande un accord. Aucun accord général sur le développement ne vaut autorisation de supprimer des données.
3. Vérifie le workspace, les chemins résolus, les liens/jonctions, les répertoires partagés, les builds actifs et les livrables à conserver.
4. Préfère cargo clean avec un périmètre explicite et compatible avec la version installée. Attention : sans options il supprime le dossier cible entier. Vérifie l'aide locale pour les possibilités de simulation et de nettoyage par profil, paquet ou plateforme. Ne suppose pas qu'un filtre nettoie tous les doublons.
5. Pour une suppression directe, utilise uniquement une liste de chemins générés vérifiés ; jamais une recherche globale suivie d'une suppression automatique de tous les dossiers nommés target, build ou cache.
6. Vérifie ce qui a été supprimé et mesure l'espace libre après l'opération. Signale les fichiers verrouillés ou refusés et les échecs partiels. Ne contourne pas un refus de sécurité.

N'efface pas systématiquement le registre Cargo, les toolchains, les SDK ou les caches globaux : d'autres projets peuvent en dépendre et le téléchargement suivant peut être coûteux. Préserve aussi les dépendances nécessaires au travail hors ligne.

## 9. RAM et performances de l'application

Traite ces sujets séparément du nettoyage disque. Si les compilations épuisent la RAM, mesure le problème avant de réduire leur parallélisme ; cela peut ralentir les builds et ne résout pas à lui seul l'occupation des caches. Pour l'application, mesure les allocations, les chargements de données et les caches en fonctionnement. Ne prétends pas que les profils ci-dessus optimisent automatiquement sa RAM.

## 10. Compte rendu attendu

À chaque étape importante, indique brièvement : plateformes vérifiées, chemins générés, espace libre, croissance mesurée, réglages appliqués, compromis, tests effectués et nettoyage éventuel soumis à accord. Si une mesure ou une action est impossible, dis-le clairement. Aucune surveillance ne continue après la session sans mécanisme réellement installé et activé.

## Sources techniques

Vérifiées le 29 décembre 2026. Les capacités peuvent évoluer : consulter les versions et l'aide locales avant application.

- Profils Cargo : https://doc.rust-lang.org/cargo/reference/profiles.html
- Organisation des sorties et caches : https://doc.rust-lang.org/cargo/reference/build-cache.html
- Nettoyage Cargo : https://doc.rust-lang.org/cargo/commands/cargo-clean.html
- Prérequis Tauri desktop/mobile : https://v2.tauri.app/start/prerequisites/
