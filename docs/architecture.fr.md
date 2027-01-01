# Architecture

<p align="center">
  <a href="architecture.md">日本語</a> &nbsp;·&nbsp;
  <a href="architecture.en.md">English</a> &nbsp;·&nbsp;
  <a href="architecture.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="architecture.es.md">Español</a> &nbsp;·&nbsp;
  <a href="architecture.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="architecture.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="architecture.hi.md">हिन्दी</a>
</p>

[README](../README.fr.md) · [Spécification des données partagées](interoperability/README.fr.md) · [Étude de l’ancienne version sous Windows Reactor](reactor-limitations.fr.md) · [Performances](performance.fr.md) · [Avancement du portage depuis WPF](feature-matrix.fr.md)

[Colonnes du mode Détails](#columns) · [Accueil et onglets](#home-tabs) · [Surveillance des dossiers affichés](#watcher) · [Affichage à deux volets et transfert entre fenêtres](#panes) · [Version et historique des versions](#version) · [Annuler et rétablir](#undo) · [Restauration des onglets fermés](#closed-tabs) · [Création et renommage](#new-rename) · [Feuille de route](#roadmap)

Les fenêtres et le rendu reposent sur [eframe 0.38.1](https://docs.rs/eframe/0.38.1/eframe/) et egui. `view::title` dessine une barre de titre par fenêtre. L’application indique à Windows les zones de déplacement et de redimensionnement via `WM_NCHITTEST`. egui gère les boutons et le champ de commande. Ce choix permet d’utiliser le même code pour déterminer les lignes visibles et positionner le champ de modification du nom. Il reste à mesurer à nouveau le temps de démarrage et la consommation de mémoire.

1. Dans `desktop.rs`, `Desktop` implémente `eframe::App`. `raw_input_hook` distingue la saisie dans les champs de texte des commandes clavier de la liste.
2. `Desktop::ui` récupère les résultats des traitements terminés, dessine l’interface avec `view::Screen::draw` et reçoit les actions sous forme de `Message`.
3. `app::Explorer::update` actualise l’état de l’interface. L’identifiant et l’historique de chaque onglet sont indépendants de sa position.
4. `worker::Workers` répartit le travail entre quatre threads. La file d’attente accepte jusqu’à 64 demandes. Lorsqu’elle est pleine, l’échec est signalé sans bloquer l’interface. L’arrivée d’un résultat déclenche une demande de rafraîchissement.

- **Chargement des dossiers**. Chaque onglet possède son historique, ses critères de tri, une génération de chargement et un handle d’annulation. Un thread de travail énumère les éléments, les trie et renvoie un seul résultat par demande. L’historique est mis à jour après chaque changement d’emplacement réussi. Les résultats des onglets fermés et des générations précédentes sont ignorés. En cas d’annulation, il faut attendre la fin des appels en cours à l’API du système de fichiers.
- **Liste**. Les données de l’énumération et l’ordre de tri sont partagés via `Arc`. Seule la plage renvoyée par [ScrollArea::show_rows](https://docs.rs/egui/0.38.1/egui/containers/scroll_area/struct.ScrollArea.html#method.show_rows) est dessinée. La hauteur de ligne par défaut est de 24 points. Chaque onglet conserve sa taille de texte et sa position de défilement. Lors d’un changement de zoom, la position est ajustée proportionnellement à la hauteur de ligne. `PathBuf` et `OsString` servent à identifier les chemins et les éléments. Les noms convertis pour l’affichage ne servent jamais à identifier un fichier.
- **Barre d’état**. Un thread de travail calcule les totaux des éléments affichés après filtrage. Ctrl+A reprend ces totaux tels quels. La sélection ou la désélection individuelle ajoute ou retranche uniquement les valeurs des éléments concernés. Un compteur de fichiers distinct permet de distinguer une sélection avec des fichiers vides d’une sélection composée uniquement de dossiers.
- **Filtrage**. `ListOrder` conserve l’ordre de tri de tous les éléments et les numéros des lignes à afficher. Si seule la saisie change, le tri est réutilisé et un thread de travail compare les noms en UTF-16. La recherche et le tri partagent un numéro de génération pour écarter les résultats périmés. Les opérations sur les fichiers se limitent aux éléments affichés au moment de la sélection.
- **Recherche par préfixe**. [TypeAhead](../src/type_ahead.rs) mémorise les caractères saisis, l’heure et la position de la dernière correspondance. Le thread de travail partage la liste et son ordre d’affichage actuel, puis compare le début des noms en UTF-16. Il s’arrête en général à la première correspondance sans dresser de liste de candidats. Le résultat n’est retenu que si la génération de saisie, l’identifiant de l’onglet et le numéro de révision de l’ordre d’affichage concordent. La position trouvée sert aussi au défilement pour éviter à l’interface de rechercher la même ligne. `unicode-segmentation` détermine la plage à effacer avec Retour arrière.
- **Icônes par type**. Pour les lignes à dessiner, les demandes d’icônes sont regroupées par type de dossier ou par extension de fichier et les doublons sont éliminés. Un thread de travail utilise `SHGetFileInfoW` et Windows Imaging Component. Le cache contient jusqu’à 128 types, demandes en attente comprises.
- **Icônes individuelles et superpositions**. Lorsque la zone visible reste stable pendant 110 ms, `overlay::Cache` transmet les chemins par lots de 24 au plus à un processus enfant. Son thread STA récupère les images déjà composées par le Shell et interroge au besoin les `IShellIconOverlayIdentifier` enregistrés. Les éléments de même extension ne partagent pas leur état. Les demandes devenues inutiles après un défilement ou un changement d’emplacement sont interrompues ligne par ligne et les résultats périmés sont ignorés. À l’expiration du délai, l’icône ordinaire reste visible.
- **Images d’état du cloud**. L’ordre, le nombre et le type des états sont vérifiés dans le magasin de propriétés UIStatus. [PSGetImageReferenceForValue](https://learn.microsoft.com/en-us/windows/win32/api/propsys/nf-propsys-psgetimagereferenceforvalue) fournit les références des icônes de synchronisation. Seuls les fichiers DLL, EXE et ICO d’un disque fixe local sont transmis à [SHDefExtractIconW](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdefextracticonw). Les handles obtenus sont libérés après conversion en PNG. Le processus enfant conserve en cache jusqu’à 128 références d’images pendant 60 secondes au plus.
- **Rendu de la colonne d’état**. Le processus enfant n’envoie l’image qu’une fois par état de synchronisation, sans tenir compte de l’indicateur de partage. La même image de 32 × 32 pixels sert à l’affichage seul ou avec des badges supplémentaires, dans un cadre de 16 × 16 points par défaut. Les badges, au nombre de 32 au maximum, sont assemblés en arrière-plan dans l’ordre indiqué dès qu’ils sont tous disponibles. Si la colonne est étroite, l’image seule en cache est réutilisée. Windows renvoie la même image pour l’envoi, le téléchargement et la synchronisation en attente que pour une synchronisation en cours. Des flèches et une horloge permettent de les distinguer.
- **Recherche de PC et de partages**. Un `--network-worker` par recherche est lancé uniquement à l’ouverture de la vue Réseau ou de la racine d’un serveur. Le processus enfant dédié prend fin après 45 secondes même si l’énumération du Shell Windows ne se termine pas. Le parent accepte deux demandes simultanées et ne réutilise pas les demandes expirées. Il transmet la destination sur l’entrée standard et vérifie lui aussi que chaque chemin reçu désigne le PC attendu ou un partage directement à sa racine. L’énumération des dossiers UNC ordinaires n’utilise pas ce canal.
- **Affichage des éléments coupés**. À chaque rendu, `app/cut.rs` compare le numéro de séquence du Presse-papiers Windows. Un thread de travail vérifie la demande de déplacement uniquement lorsque les données au format fichier changent. Les deux volets partagent l’ensemble des éléments coupés. Seule l’opacité des noms et des icônes des lignes visibles change. L’attribut masqué provient de l’énumération. L’affichage n’ouvre pas les fichiers sources et ne réécrit rien dans le Presse-papiers.
- **Shell Windows**. `SHGetKnownFolderPath` fournit les dossiers connus et `GetLogicalDrives` les lettres de lecteur. `ShellExecuteW` ouvre les fichiers et `IFileOperation` gère la copie, le déplacement et la mise à la corbeille. La notification de fin fournit le nom réellement créé, sélectionné lors de l’actualisation de la liste après collage. Le renommage par `MoveFileExW` interdit l’écrasement et les erreurs sont classées par type. Pour un glissement vers l’extérieur, un thread de travail prépare les identifiants. Le thread de l’interface les transmet à [SHDoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdodragdrop) uniquement si le bouton est toujours enfoncé. Pour les dépôts externes, `src/file_drop/ole.rs` enregistre une cible `IDropTarget` sur la fenêtre principale. Le thread de travail reçoit la demande seulement si la destination affichée correspond à celle vérifiée au relâchement du bouton. Les noms sont conservés au format Unicode `CF_HDROP` dans la limite de 64 Mio. Parmi les actions autorisées par la source, le choix tient compte dans l’ordre de Ctrl et Maj, de l’action souhaitée et du lecteur. Pour les déplacements, conformément aux [règles des déplacements optimisés de Windows](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#handling-optimized-move-operations), `Performed DropEffect` et la valeur de retour sont tous deux fixés à `DROPEFFECT_NONE` pour éviter une suppression supplémentaire par la source. L’application affiche le résultat de l’opération côté destinataire. Elle lit et écrit `CF_HDROP` et `Preferred DropEffect` dans le Presse-papiers et utilise `CF_UNICODETEXT` pour copier les chemins. Les objets COM et les handles des icônes du Shell sont libérés dans le thread de travail qui les a obtenus.
- **En cas d’échec**. La liste conserve le dernier dossier chargé avec succès et la barre d’état affiche l’erreur. Même si une opération du Shell est interrompue, la liste est actualisée pour refléter les changements déjà effectués.

<a name="columns"></a>

## Colonnes du mode Détails

`src/columns.rs` gère la visibilité et l’ordre des colonnes ainsi que leur largeur par emplacement. Le nom reste toujours en tête. L’ordre des colonnes masquées est conservé. Pendant le glissement, seul l’affichage change. La modification est validée au relâchement du bouton. Les positions des en-têtes et des lignes sont calculées à partir des mêmes largeurs de colonne. Une seule zone `ScrollArea` gère le défilement horizontal et vertical. La date de création est recueillie lors de l’énumération et convertie en heure locale pour les seules lignes à afficher.

Un thread dédié de `settings::Store` traite les lectures et les écritures de paramètres dans l’ordre. Lors de l’enregistrement, chaque fichier est verrouillé séparément et remplacé par un fichier temporaire. Les paramètres des colonnes, les favoris et l’historique sont relus avant d’y appliquer les modifications. Fermer, × et Alt+F4 enregistrent les paramètres d’affichage de toutes les pages. Échap ou un clic à l’extérieur annule les modifications non enregistrées. Les fenêtres ouvertes sans arguments enregistrent leur session à la fermeture. Pour les tests, `FAST_EXPLORER_SETTINGS_DIR` peut indiquer le chemin absolu d’un dossier réservé à cet usage.

**Largeurs de colonnes propres à Rust** (`columns-v1.txt`)

Les largeurs modifiées manuellement sont conservées pour les 10 000 derniers emplacements. Les dossiers sont identifiés par la valeur calculée avec `DefaultHasher` après normalisation des séparateurs du chemin et de la casse des lettres latines. Le chemin lui-même n’est pas enregistré. Une collision de hachage ou une évolution de la bibliothèque standard de Rust peut modifier la correspondance des largeurs. Cette valeur ne sert donc pas aux opérations sur les fichiers.

La [base des largeurs de colonnes partagée avec WPF](interoperability/sqlite-schema.fr.md), `folder_column_widths.db`, conserve les chemins normalisés des dossiers.

<a name="home-tabs"></a>

## Accueil et onglets

- `navigation::History` représente l’accueil par un chemin vide dans l’historique. La méthode `current()` utilisée pour les opérations sur les fichiers y renvoie `None` afin d’éviter toute intervention accidentelle dans le dossier de travail.
- Un thread de travail récupère les fichiers récents de l’historique interne et de l’Accès rapide de Windows uniquement pendant l’affichage de l’accueil. Lorsqu’on quitte la page, la génération change pour écarter les anciennes réponses.
- `tab_history::TabHistory` gère l’ordre de sélection des onglets par identifiant. Lorsqu’on quitte un emplacement depuis un onglet verrouillé, la destination est chargée dans un onglet temporaire, inséré uniquement en cas de succès. Après un redémarrage, les onglets masqués attendent leur première sélection pour lancer l’énumération.

<a name="watcher"></a>

## Surveillance des dossiers affichés

[Watcher](../src/app/watch.rs) utilise un thread par volet pour attendre les notifications de `FindFirstChangeNotificationW` au premier niveau des dossiers des onglets surveillés sur disque fixe. Les sous-dossiers ne sont pas parcourus. Les notifications sont vérifiées toutes les 150 ms, puis regroupées pendant 150 ms supplémentaires. La liste actuelle reste affichée pendant qu’un thread de travail prépare le nouvel ordre et la sélection. Tout changement d’onglet, d’emplacement, de génération de chargement, d’ordre ou de sélection invalide les résultats antérieurs. Le remplacement de la liste est différé pendant une modification ou un glissement.

La sélection repose sur le nom de fichier. Un renommage externe annule la sélection, un remplacement à nom identique la conserve. À partir d’un nombre configurable d’onglets, la surveillance des onglets masqués peut être suspendue. À la reprise, les données sont rechargées en conservant la sélection. La fermeture d’un onglet invalide la référence faible de surveillance et le thread libère le handle. Les partages réseau et lecteurs amovibles sont exclus. Si la surveillance est indisponible, F5 permet d’actualiser la liste.

<a name="panes"></a>

## Affichage à deux volets et transfert entre fenêtres

[Desktop](../src/desktop.rs) attribue à chaque volet ses propres instances de `Explorer` et de `Screen`. Les volets partagent la file d’attente des threads de travail et le répertoire des paramètres, avec un canal distinct pour recevoir les résultats. Même si les identifiants d’onglets coïncident, les résultats ne passent pas d’une liste à l’autre. Le volet droit n’est créé qu’à la demande. Après désactivation du partage de la fenêtre et redémarrage, le dossier de droite attend d’être affiché pour se charger.

Lors d’un déplacement entre volets, l’onglet transféré emporte sa liste de fichiers, son historique et sa sélection, et reçoit un nouvel identifiant. L’appartenance à un groupe reste limitée au volet d’origine. Le déplacement vers une nouvelle fenêtre lance un processus et lui transmet les données d’un seul onglet sur l’entrée standard. La source ferme l’onglet uniquement après confirmation du chargement et du rendu, si son identifiant et sa génération de chargement concordent.

Pour transférer un onglet vers une fenêtre ouverte, on choisit la destination d’après le numéro dans la barre de titre. Le marquage dépend de l’exécutable et du répertoire des paramètres. Aucun chemin personnel ne figure dans les propriétés de fenêtre ni dans les arguments. L’émetteur crée un [canal nommé réservé aux connexions locales](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipew) par transfert et communique uniquement les numéros de processus et de demande à la fenêtre cible. Les instructions de lecture ou d’écriture de fichiers chez le destinataire sont refusées. Après vérification de [l’identifiant du processus connecté](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid) et de l’exécutable de l’émetteur, seuls les paramètres d’affichage d’un onglet sont transmis, sans division de fenêtre ni définition de groupe. Le délai de connexion est de 4 secondes. Le rendu doit être terminé dans les 30 secondes suivant le début de l’envoi. En cas d’échec ou d’absence de réponse, l’onglet d’origine reste ouvert.

Le démarrage normal et les demandes de lancement `Open` et `NewWindow` ouvrent chacun un processus indépendant. La fermeture d’une fenêtre termine l’enregistrement puis met fin à son processus. La version Rust ne reste pas en veille dans la zone de notification. Elle conserve la valeur comme la présence ou l’absence de la clé `KeepRunningInBackground` propre à WPF.

La version Rust avertit la version WPF en veille sur le même profil [au moyen de l’événement existant](interoperability/resident-process.fr.md) uniquement après un premier affichage réussi. Aucune notification n’est envoyée lors des mesures de démarrage. La version WPF vérifie elle-même son état de veille et décide de quitter ou non.

Les paramètres et les boîtes de confirmation utilisent `egui::Modal`. La gestion des étiquettes dans les paramètres change uniquement le volet droit de cette même boîte de dialogue. L’aperçu utilise les couleurs en cours de modification, appliquées à toute l’application lors de l’enregistrement. La position et la taille de la fenêtre des paramètres sont enregistrées en coordonnées logiques par rapport au centre de la fenêtre parente. À la restauration, la fenêtre reste dans la zone visible.

La première ligne de `src/labels.txt` indique les codes de langue. Chaque ligne suivante commence par le texte japonais de l’interface. Les traductions communes proviennent des fichiers `Strings/*/Resources.resw` de chaque langue de la version WPF, complétées par les textes propres à Rust. Le dictionnaire n’est initialisé que pour les langues autres que le japonais. `language::tr` sert aux libellés fixes. Pour les phrases contenant des chemins ou des saisies, les valeurs sont insérées après traduction du modèle. Les chaînes traduites ne servent ni à identifier les dossiers ni à enregistrer les paramètres.

L’application utilise les menus contextuels de Windows et dessine leurs éléments avec `context_menu::theme`. La fenêtre propriétaire ne reçoit les messages de mesure et de rendu que pendant l’affichage du menu. À sa fermeture, le hook et les ressources GDI sont libérés. Windows gère l’ouverture et la fermeture des sous-menus, leur position près des bords de l’écran et les commandes clavier. Les couleurs sont appliquées aux associations de fichiers proposées après leur ajout.

Dans « Shell extensions », l’extension prépare les éléments via `WM_INITMENUPOPUP`. Le thème ne s’applique ensuite qu’aux éléments ordinaires du niveau ouvert. Le fournisseur conserve la gestion des éléments qu’il dessine lui-même et des images fournies par rappel. Les identifiants des commandes et leur état d’activation sont conservés. À la fermeture, les identifiants de rendu sont vérifiés et les données des éléments, les images et les pinceaux d’arrière-plan d’origine sont rétablis. Même sans notification de fermeture, la restauration précède l’exécution de la commande.

Pour le menu Windows classique, un thread de travail prépare les identifiants des chemins. Le thread de l’interface affiche le menu et appelle les extensions du Shell afin de recevoir Échap et les clics dans la même file d’entrée que la fenêtre principale. La gestion des temps d’attente et l’isolation des pannes des extensions restent à traiter.

Pour transférer des dossiers de même nom, `transfer/merge.rs` examine seulement les niveaux nécessaires à la fusion. Lors d’un déplacement, [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) permet de vérifier les flux nommés et les identifiants des dossiers source et cible sont contrôlés. Les dossiers contenant encore des éléments sont conservés. Seuls les dossiers sources vidés sont traités, en commençant par les plus profonds. [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) reçoit un handle de répertoire vérifié. Même en cas d’échec, aucune suppression récursive par chemin n’est effectuée.

<a name="version"></a>

## Version et historique des versions

1. Dans `Cargo.toml`, sous `[package]`, modifiez `version` et exécutez `cargo check` pour mettre à jour `Cargo.lock`. « À propos de Fast Explorer » affiche ce numéro. `build.rs` génère les informations de version et le manifeste de l’exécutable et ajoute un 0 final pour les champs numériques de Windows.
2. Dans [l’historique des versions (original japonais)](../CHANGELOG.md), ajoutez `## version — YYYY-MM-DD` au-dessus de la première version. `###` indique un titre par fonctionnalité et `- ` une modification. Consacrez une ligne à chacun et placez les précisions et liens dans des paragraphes distincts. L’historique des versions dans les paramètres n’affiche que les titres et listes à puces du document intégré à la compilation.
3. Inscrivez les nouveaux titres de fonctionnalités et les modifications en huit langues dans `src/labels.txt`. La commande `cargo test --locked --bin FastExplorer -- view::preferences::tests:: language::tests::` vérifie que la première version correspond à celle de Cargo, ainsi que les traductions et leur affichage dans les paramètres.

<a name="undo"></a>

## Annuler et rétablir

Pour annuler les opérations sur les fichiers, `journal::ParentCache` enregistre avant le déplacement le volume, l’identifiant de fichier et l’heure de création des deux dossiers parents et de tous leurs ancêtres. Pour les points d’analyse, le lien et sa cible sont vérifiés séparément. Lors de l’annulation ou du rétablissement, le thread de travail conserve les handles des parents pendant le traitement d’une même paire et les libère au passage à la suivante. La date de modification du dossier change aussi lors de l’ajout d’un enfant, ce qui l’exclut de la vérification. L’historique des enfants déplacés pendant une fusion est validé après le nettoyage des dossiers vides. Si le parent d’origine a été supprimé, l’enfant est ajouté à l’historique avant le parent. L’annulation procède dans l’ordre inverse et reporte le nouvel identifiant du parent recréé avec succès dans l’historique de l’enfant.

Les deux volets partagent un historique de 50 opérations au maximum par fenêtre. Les types d’opérations sont regroupés dans `src/journal.rs` sous `Kind`. Un thread de travail vérifie les éléments et distingue les réussites des échecs. L’interface transfère uniquement les réussites dans l’historique inverse et actualise les listes concernées. Dans les champs de saisie, l’éditeur de texte gère l’annulation.

- `created.rs` gère la création d’éléments vides et son annulation. Pour les fichiers, seul un flux ordinaire vide est autorisé. Windows ne supprime les répertoires que s’ils sont vides.
- `copies.rs` vérifie les nouvelles copies dans un espace temporaire à destination et consigne leur contenu et leurs flux nommés. À l’annulation, l’arborescence est vérifiée en gardant la cible ouverte. Le traitement s’effectue sur les handles vérifiés, en commençant par les enfants. L’atomicité d’une opération portant sur plusieurs fichiers ne peut être garantie en cas d’arrêt brutal ou de conflit avec un processus externe. Au rétablissement, les copies consécutives partageant les mêmes données de vérification des dossiers parents source et cible sont transmises ensemble au Shell. Les conflits de noms et les échecs sont traités individuellement.
- `recycled.rs` utilise le PIDL et les propriétés de l’élément dans la corbeille renvoyés par [PostDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem). La restauration énumère à nouveau les éléments pour vérifier la correspondance. Au rétablissement, [PreDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem) vérifie aussi la cible et l’indicateur de mise à la corbeille.

<a name="closed-tabs"></a>

## Restauration des onglets fermés

`ClosedTabs` conserve pour 20 onglets fermés au plus leur identifiant, leur position d’origine, l’historique de navigation et les critères de tri et de filtrage. La fermeture annule les traitements en cours. L’historique exclut la liste des fichiers, la sélection et les composants d’interface.

La restauration prépare un onglet avec un nouvel identifiant et recharge la liste comme lors d’une actualisation ordinaire. L’onglet est réinséré à son emplacement d’origine et l’identifiant correspondant est retiré de l’historique des onglets fermés uniquement en cas de succès. Même si un autre onglet est fermé entre-temps, l’ordre d’affichage de l’historique n’influence pas la restauration.

<a name="new-rename"></a>

## Création et renommage

`NewItem::create` exécute `File::create_new` ou `fs::create_dir` dans un thread de travail. Les deux fonctions évitent d’écraser un élément existant et la création est retentée avec un numéro ajouté au nom en cas de conflit.

La liste est actualisée uniquement si l’identifiant de l’onglet et la génération de chargement correspondent aux valeurs de début d’opération. Les numéros de ligne changent après le tri. Le nom réellement attribué par le thread de travail lors de la création ou du renommage permet de retrouver l’élément à sélectionner. La modification du nom ne commence que si l’onglet de création est affiché et qu’aucune autre saisie n’a commencé.

Le champ `TextEdit` de la colonne du nom est placé sur la ligne sélectionnée. À l’entrée en modification, la liste défile pour rendre l’élément visible. Les limites de sélection sont converties d’octets en caractères pour exclure l’extension même si le nom contient des caractères japonais ou des émojis. Échap annule la saisie et conserve l’élément déjà créé.

<a name="roadmap"></a>

## Feuille de route

1. Comparer les performances à celles de WPF dans des conditions identiques. Mesurer séparément le démarrage, le chargement des polices, le premier rendu de la liste et l’affichage à l’écran.
2. Améliorer la navigation au clavier, le focus et l’annonce des sélections par les lecteurs d’écran dans la liste virtualisée. Vérifier ensemble la virtualisation et la position de défilement au franchissement des limites de ligne.
3. Étendre les tests de compatibilité des opérations du Shell aux partages réseau et à la corbeille. Vérifier aussi les icônes individuelles, les superpositions et le glissement vers l’Explorateur.
4. Vérifier la limite du cache des listes avec de nombreux onglets, les mises à jour incrémentielles par surveillance des dossiers, les onglets verticaux et ARM64.
