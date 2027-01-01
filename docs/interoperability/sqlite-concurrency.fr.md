# Accès simultané à SQLite

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

Les lectures et écritures courantes n’utilisent pas le mutex des paramètres. data.db utilise le [WAL de SQLite](https://sqlite.org/wal.html) et les [transactions](https://sqlite.org/lang_transaction.html). Placez la base partagée sur un disque local de la même machine. Ne copiez jamais le seul fichier db d’une base en service et ne supprimez pas manuellement les fichiers -wal ou -shm.

- Microsoft.Data.Sqlite 10.0.16, SQLitePCLRaw.lib.e_sqlite3 2.1.14 (SQLite 3.54.0 relevé). WPF utilise le pool de connexions existant. Le délai par défaut des commandes est de 30 secondes pour le service des étiquettes et de 2 secondes pour les largeurs de colonnes. La connexion d’initialisation conserve synchronous=NORMAL. La connexion courante des étiquettes partagées active les clés étrangères.
- rusqlite 0.44.0, libsqlite3-sys 0.41.0 avec bundled (SQLite 3.55.0 relevé). Rust réutilise une connexion pour les étiquettes par thread de paramètres. busy_timeout vaut 2 secondes, les clés étrangères sont sur ON et la synchronisation conserve sa valeur par défaut. La connexion des largeurs de colonnes est fermée après chaque opération.
- Les deux utilisent THREADSAFE=1, DEFAULT_FILE_FORMAT=4, DEFAULT_PAGE_SIZE=4096 et DEFAULT_WAL_SYNCHRONOUS=2. Les différences de fonctionnalités figurent dans les [options relevées](sqlite-options.txt). Vérifier la compatibilité des bibliothèques par le partage des fichiers, les annulations de transaction et les contrôles d’intégrité.
- Activer le WAL uniquement la première fois et revérifier meta après obtention du droit d’écriture. Réunir le DDL initial et l’insertion de la version et des données initiales dans une même transaction. Uniquement lors de la configuration du WAL en cas de création simultanée, Rust réessaie jusqu’à trois fois à 25 ms d’intervalle après BUSY / LOCKED. Les écritures ordinaires utilisent une transaction IMMEDIATE et les demandes échouées ne sont pas renvoyées indéfiniment.
- Dans une même transaction, Rust lit les étiquettes actuelles et écrit seulement les associations modifiées. Un grand nombre d’associations pose encore des problèmes de mémoire et de durée de verrouillage. Au retour du focus, la date de modification et la taille de la base principale et du WAL sont vérifiées. Les points de contrôle suivent le comportement par défaut de SQLite.
- Rust interrompt l’enregistrement en présence d’un schéma inconnu. L’initialisation de WPF refuse également les versions futures. Rien ne garantit que tous les appels SQL directs du code WPF existant les refuseront. Avant de déployer une nouvelle version, effectuer des tests incluant le démarrage de l’ancienne implémentation.
- Ne procéder à aucune migration destructive. Pour les évolutions futures, vérifier la version antérieure, appliquer les ajouts, contrôler l’intégrité puis mettre à jour la version dans une transaction d’écriture. En cas de changement incompatible, arrêter les deux versions, créer une copie restaurable avec l’API de sauvegarde de SQLite par exemple, puis obtenir une approbation distincte.
