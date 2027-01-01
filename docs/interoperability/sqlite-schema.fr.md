# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

Les deux fichiers résident dans le même répertoire de données. FastExplorer.sqlite3 à la racine du dépôt n’est pas utilisé à l’exécution dans ce cadre. Le SQL ci-dessous est extrait du code d’initialisation de WPF, intégré par include_str! et exécuté dans Rust. Après toute modification, créez une base avec chaque implémentation et comparez tables, colonnes, index et clés étrangères.

- [data-v1.sql](data-v1.sql) contient le DDL de data.db et les cinq étiquettes système initiales. Les valeurs schema_version=1, app_name=FastExplorer, app_version=1.0.0 et created_utc sont ajoutées séparément dans meta. WPF enregistre schema_version sous forme de TEXT "1". user_version n’est pas utilisé. Dans meta, rust_tags_v1 indique que les anciennes étiquettes Rust ont été importées.
- [widths-v1.sql](widths-v1.sql) définit folder_column_widths.db. La clé primaire composée réunit folder et column_id. La largeur est de type REAL, modified et accessed sont en ticks UTC. WPF limite le nombre de dossiers à 10 000. Rust reporte la lecture après la première notification des paramètres et actualise uniquement les colonnes connues. Les chemins de lecteur ordinaires et UNC sont concernés. La correspondance exacte avec WPF pour le développement des variables d’environnement et les alias de chemins reste à vérifier.

## Interprétation des données

|Élément|Règles|
|---|---|
|tag_keys|tag_key_id de type INTEGER, la clé key soumise à UNIQUE et le nom d’affichage sont distincts. Couleur au format #RRGGBB, ordre entier, is_system à 0/1. La suppression d’étiquettes système ou encore affectées est refusée|
|tags|Référence tag_key_id. Seules les lignes où owner vaut SQL NULL correspondent aux étiquettes partagées. Ne pas supprimer en bloc les associations ayant un propriétaire|
|tag_assignments|Clé primaire composée de path et tag_id. Date d’affectation en UTC selon CURRENT_TIMESTAMP. Le renommage d’une étiquette ne modifie pas la date d’affectation|
|folder_stats, keyword_rules, move_penalties|Conserver les colonnes, données et contraintes existantes. L’apprentissage statistique dans Rust est hors périmètre|
|Dates|meta.created_utc au format UTC aller-retour. Pour les étiquettes existantes, created_utc et assigned_utc sont des chaînes UTC de SQLite|
|Classement|Les clés du DDL utilisent BINARY par défaut. Enregistrer WINDOWS_PATH et ORDINAL_NOCASE sur la connexion pour les requêtes qui le nécessitent. C# utilise OrdinalIgnoreCase et Rust CompareStringOrdinal. Les cas particuliers de conversion de casse selon le système restent à vérifier|
|Énumérations et GUID|Aucune représentation dédiée dans les colonnes SQL de v1. Ne pas ajouter les valeurs d’énumération internes au processus sous forme d’entiers propres à l’implémentation|

Les clés étrangères et les index sont définis dans le SQL. La v1 ne comporte ni déclencheur, ni vue, ni table virtuelle FTS, ni contrainte CHECK personnalisée. Le chargement d’extensions SQLite n’est pas obligatoire. Les étiquettes et associations de l’ancien fichier Rust tags-v1.txt sont importées une seule fois par rapprochement des noms, sans supprimer le fichier. Pour les étiquettes homonymes, la couleur et les autres valeurs de la base existante sont prioritaires.
