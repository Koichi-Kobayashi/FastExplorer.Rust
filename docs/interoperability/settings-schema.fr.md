# Paramètres et favoris

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

[Quels fichiers ouvrir ?](#locations) · [Partage et migration ponctuelle](#migration) · [Format et lecture](#format) · [Propriétés WPF](#properties) · [Protocole d’enregistrement](#save) · [Favoris](#favorites)

<a name="locations"></a>

## Quels fichiers ouvrir ?

|Mode de démarrage|Emplacement de window_settings.json et favorites.json|
|---|---|
|Version WPF exécutée localement, version Rust hors package|Normalement %LOCALAPPDATA%\FastExplorer|
|Version WPF du Microsoft Store|Même chemin logique. Les fichiers physiques peuvent se trouver à l’emplacement habituel ou dans %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer|
|Version Rust avec la variable d’environnement FAST_EXPLORER_SETTINGS_DIR|Chemin absolu indiqué. Il s’applique aussi aux fichiers txt et bases de données propres à Rust|

Sous Windows 11, la virtualisation MSIX peut créer les nouveaux fichiers dans l’espace privé du package. La lecture privilégie cet espace et cherche à l’emplacement habituel les fichiers qui en sont absents. La mise à jour directe d’un fichier existant et son remplacement par un fichier temporaire peuvent produire des résultats différents. Vérifiez l’emplacement physique **de chaque fichier** sans vous fier uniquement à l’ordre d’installation. Voir aussi la [spécification de la virtualisation de Microsoft](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization).

Les paramètres peuvent être partagés si les deux versions ouvrent le même fichier physique. Au démarrage normal, la version Rust ne recherche pas les fichiers dans l’espace privé du package. En présence de JSON aux deux emplacements, elle ne choisit pas selon la date de modification et ne fusionne rien automatiquement. Aucun argument de ligne de commande ne change le répertoire des paramètres. Passer un dossier au démarrage ouvre cet emplacement. Pour vérifier la session, lancez une nouvelle instance sans argument.

<a name="migration"></a>

### Partage et migration ponctuelle

- Pour le **partage**, faites également correspondre les chemins servant à l’exclusion mutuelle. Les deux implémentations adaptées utilisent un mutex nommé par fichier. Le chemin logique dans le package et la destination de redirection indiquée de l’extérieur donnent des noms de verrou différents. Les anciennes versions publiées n’appliquent pas nécessairement le verrouillage commun ni l’enregistrement des seules modifications. Évitez les écritures simultanées. Avant de changer de version, quittez complètement l’autre, y compris les instances de WPF ou d’un ancien Rust en veille dans la zone de notification. Rien ne garantit la prise en compte immédiate, dans l’autre version, des changements apportés à une fenêtre déjà ouverte.
- Pour une **migration ponctuelle**, quittez les deux versions et sauvegardez la source et la destination. Comparez l’espace privé et l’emplacement habituel fichier par fichier, puis copiez les fichiers JSON retenus dans un autre répertoire vide. Préservez les paramètres auxiliaires nécessaires à Rust et définissez la variable d’environnement pour le seul processus lancé. Si vous indiquez directement les originaux du Store, Rust y écrira à sa fermeture. Ne modifiez pas les variables d’environnement pour l’ensemble du compte utilisateur. StoreProfile est un exemple de nom au choix, sans traitement particulier.
- Pour la session, vérifiez ensemble la présence ou l’absence de deux volets, l’ordre, la sélection, les verrous et les identifiants de groupe des onglets de chaque côté. Comparez séparément les favoris et l’historique. Gardez les sauvegardes jusqu’à vérification de la fermeture normale et du redémarrage. La migration JSON exclut les bases de données des étiquettes et des largeurs de colonnes par emplacement.

Pour une future distribution dans un même package MSIX, vérifiez les lectures et écritures des deux implémentations avec les mêmes identifiant de package et paramètres de virtualisation, ainsi que les fichiers physiques avant et après mise à jour. En cas de changement d’emplacement, recherchez les sources possibles seulement si l’utilisateur a choisi de migrer. Si les deux emplacements contiennent des données, présentez un résumé et demandez à l’utilisateur de choisir. Effectuez le changement après validation dans un espace séparé et prévoyez un retour en arrière en cas d’échec.

<a name="format"></a>

## Format et lecture

L’emplacement partagé par défaut est `%LOCALAPPDATA%\FastExplorer`. Pour les essais, définissez `FAST_EXPLORER_SETTINGS_DIR` sur le même chemin absolu pour les deux processus. Les chemins relatifs sont refusés. Le fichier `window_settings.json` existant de WPF contient un objet en UTF-8 dont les clés sont sensibles à la casse. Aucun numéro de version n’est ajouté. La lecture accepte la marque d’ordre des octets (BOM), les commentaires et les virgules finales. Le format d’affichage des dates est une valeur d’énumération et les dates de l’historique sont exprimées en ticks UTC. Les chemins Windows sont échappés pour JSON. Les paramètres système WPF existants et les fichiers réels de l’utilisateur ne sont pas parcourus pour compléter les données.

Rust conserve les fichiers txt preferences-v1, library-v1, columns-v1 et session-v1 de `%LOCALAPPDATA%\FastExplorer.Rust` comme données auxiliaires locales. Les valeurs explicites des paramètres partagés sont prioritaires. Pour les éléments existants non pris en charge et les futures valeurs d’énumération, les nœuds d’origine sont conservés tels quels lors de l’enregistrement. Pour distinguer les valeurs inconnues des valeurs par défaut de l’interface, les modifications sont calculées entre les représentations dans l’interface au chargement et après modification. La conservation des espaces, de l’ordre des propriétés et des commentaires n’est pas garantie. Les clés en double dans un fichier JSON ne sont pas prises en charge.

L’état d’ouverture du menu latéral est partagé via `IsNavigationPaneOpen`. La largeur du menu ouvert étant fixée à `OpenPaneLength="250"` dans WPF, Rust enregistre séparément cette seule largeur dans `preferences-v1.txt` sous `sidebar_width`. Les largeurs des onglets verticaux à gauche et à droite utilisent toujours `LeftSideTabWidth` et `RightSideTabWidth`.

<a name="properties"></a>

## Propriétés WPF

Les valeurs par défaut du tableau correspondent à l’initialisation de WindowSettings dans WPF. Toutes les propriétés sont facultatives. Seules celles explicitement signalées comme acceptant null peuvent être nouvellement écrites avec cette valeur. Pour l’ordre des tableaux d’onglets et les identifiants de groupe, voir [Session](session-schema.fr.md).

|Clé|Type et valeur par défaut|Signification dans Rust|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|Position à restaurer. NaN sous forme de chaîne|
|State|int 0|0 normal, 2 agrandi. Une fenêtre réduite revient à l’état normal|
|SettingsWindowPlacement|object? null|Chaque implémentation gère la position de sa boîte de paramètres. La valeur WPF est conservée|
|ShowWindowBorder|bool true|Bordures en présence de plusieurs fenêtres|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|Nom de la couleur, couleur principale, couleur de barre et couleur d’accentuation. Préréglages et valeurs RGB individuelles pris en charge|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] vide|Ordre des onglets|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] vide|Verrouillage des onglets|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] vide|Appartenance à un groupe|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] vide|Ordre des groupes|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|Onglet sélectionné|
|IsSplitPaneEnabled|bool false|Affichage à deux volets côte à côte|
|LeftSideTabWidth, RightSideTabWidth|double 180|Largeur des onglets verticaux|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|Défilement des onglets verticaux|
|DisplayDensity|string Standard|Compact, Standard, Comfortable. Lecture des anciens entiers 0, 1, 2 également|
|SideTabInsertionPosition|int 0|À la fin 0, juste après la sélection 1|
|FolderSortMode|int 0|Toujours les dossiers en premier 0, ordre de l’Explorateur 1|
|TabDisplayMode|int 0|En haut 0, onglets verticaux sur le côté 1|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|Quadrillage|
|KeepRunningInBackground|bool false|[Redémarrage rapide réservé à WPF](resident-process.fr.md). Rust ne l’intègre ni à ses paramètres ni aux modifications à enregistrer et conserve true, false ou l’absence de clé|
|IsTouchpadHistorySwipeEnabled|bool false|Balayage|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|Toujours 0, si les onglets sont nombreux 1, suspendu 2. Seuil de 2 à 100|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|Chemin et opacité. Rust conserve les valeurs fractionnaires telles que 0.125|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|Sur les deux axes, Start (haut ou gauche), Center (centre), End (bas ou droite). En bas à droite correspond à deux valeurs End. Les anciennes valeurs Rust Top/Bottom et Left/Right sont également acceptées|
|LanguageCode|string ja-JP|Code de langue. Les valeurs inconnues sont conservées sauf en cas de modification|
|ContextMenuType|int 2|Propre à WPF. UseFastExplorerContextMenu porte l’attribut JsonIgnore|
|ContextMenuFavorites|string[] vide|Identifiants BuiltIn pris en charge. Les identifiants non pris en charge sont conservés|
|ShowLegacyContextMenu|bool true|Affichage du menu classique|
|DateFormat|int 0|App 0, System 1, Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|Reprend le nombre défini dans WPF|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] vide|Historique et chemins à l’ancien format|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|Sections de l’accueil|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|Barre de commandes et zone de sélection|
|DetailsColumns|object[] vide|Id:string, Width:double, DisplayIndex:int, IsVisible:bool. Les colonnes communes sont Name, Size, Extension, LastModified, CloudStatus, TagsText. FullPath s’applique aux vues par étiquette, OriginalPath et DeletedDate à la corbeille. La date de création est propre à Rust|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|Ouverture et fermeture du volet de navigation|

Les paramètres ordinaires de la fenêtre ne comportent pas de clés distinctes pour le format de compression, le masquage des extensions, les fichiers cachés ou l’inscription au démarrage à l’ouverture de session Windows. Ne créez pas de clés non définies. Pour les largeurs de colonnes, Rust privilégie la largeur par dossier en base de données, puis la valeur partagée DetailsColumns.Width, puis la largeur par défaut de la colonne.

La colonne d’état ne s’affiche que dans OneDrive. Elle suit immédiatement le nom pour les nouveaux paramètres, après réinitialisation des colonnes, dans l’ancien format à cinq colonnes et pour les paramètres WPF sans position de CloudStatus. Les valeurs explicites de DisplayIndex et l’ordre enregistré au format Rust à sept colonnes sont respectés même s’ils coïncident avec l’ancien ordre par défaut. Les paramètres partagés explicites sont prioritaires. Les largeurs dans columns-v1.txt conservent un ordre fixe indépendant de l’ordre d’affichage.

<a name="save"></a>

## Protocole d’enregistrement

1. Pour chaque fichier cible, normalisez le chemin absolu, extension comprise, selon l’équivalent de Path.GetFullPath et ToUpperInvariant de .NET. Encodez-le en UTF-8 et ajoutez à `Local\FastExplorer.SettingsWrite.` le SHA-256 de cette suite d’octets sur 64 chiffres hexadécimaux en majuscules. Développez les chemins courts en noms longs jusqu’au dernier parent existant. Ne résolvez pas les liens symboliques.
2. Le délai maximal d’acquisition du mutex est de 2 secondes. Un mutex abandonné est considéré comme acquis. Relisez systématiquement le fichier à jour conformément aux [résultats d’attente Windows](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject). Le thread qui a acquis le mutex le libère par finally ou Drop. Rust enregistre dans le thread des paramètres. L’application WPF crée des instantanés et les enregistre dans l’ordre via une file d’attente en arrière-plan. Hors de l’application WPF, le service enregistre de manière synchrone. À la fermeture, attendez la fin des opérations restantes.
3. Appliquez uniquement les modifications au JSON le plus récent. Partez du nœud actuel pour les propriétés imbriquées et faites correspondre les groupes et les colonnes par Id. Pour un même paramètre, le dernier enregistrement prévaut. Pour chaque Path de l’historique, appliquez l’incrément de AccessCount et le maximum de LastAccessedUtcTicks. Rust ajoute directement les visites de dossiers sous verrou.
4. Écrivez dans un fichier temporaire unique du même répertoire et videz les tampons. WPF utilise Move pour un nouveau fichier et Replace pour un fichier existant. Rust utilise rename de Windows pour le remplacement. Seules les violations de partage et de verrouillage justifient de nouvelles tentatives après 10, 30 et 60 ms. Ne lisez pas un fichier tmp résiduel comme fichier principal.
5. Rust n’écrase pas un fichier JSON corrompu. WPF revérifie la corruption sous verrou et sauvegarde le fichier en .bak. Si cette sauvegarde échoue, l’écriture de l’original est refusée. Examinez les types inconnus, les clés en double et les chemins non Unicode sans tenter de réparation automatique.

<a name="favorites"></a>

## Favoris

`favorites.json` est un tableau. Id est une chaîne GUID, Name et Path sont des chaînes, NameResourceKey est une chaîne facultative et IsPinned est un booléen (true en cas d’omission). La même règle de mutex nommé s’applique par fichier. Rust modifie ou supprime uniquement les enregistrements du chemin absolu concerné par l’opération. WPF associe les mises à jour selon Id et le chemin au moment de l’enregistrement. Rust ne permet pas de modifier tous les éléments virtuels du Shell ni toutes les clés de localisation.
