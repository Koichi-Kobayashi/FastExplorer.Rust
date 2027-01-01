# Unité d’enregistrement d’une session

<p align="center">
  <a href="session-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="session-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="session-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="session-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="session-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="session-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="session-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

[Si la restauration échoue après une copie](#restore) · [Créer un JSON de reproduction sans données réelles](#sample) · [Compatibilité des chemins virtuels](#virtual-paths)

`window_settings.json` fait référence au démarrage normal. Chaque fenêtre prend comme base d’enregistrement l’état lu au démarrage. Les modifications des paramètres partagés et l’état de la dernière fenêtre fermée sont traités séparément. StoreRestartSession, réservé aux mises à jour WPF par le Store, et les données de transfert entre fenêtres Rust sont gérés à part de cette session ordinaire.

|Affichage|Préfixe des tableaux|Clé de sélection|
|---|---|---|
|Volet unique|Aucun|SelectedTabIndex|
|Volet gauche|LeftPane|SelectedLeftPaneTabIndex|
|Volet droit|RightPane|SelectedRightPaneTabIndex|

Chaque préfixe est suivi de TabPaths, TabLocks, TabGroupIds ou TabGroups. TabPaths[i] contient une chaîne vide pour l’accueil et normalement un chemin absolu ailleurs. TabLocks[i] vaut false par défaut, TabGroupIds[i] vaut null en l’absence de groupe. La sélection commence à l’indice 0. Chaque élément de TabGroups comprend Id, Header, Color (par exemple `#FF1E90FF`) et IsExpanded. Id est une chaîne convertie dans les deux sens avec l’identifiant numérique interne de Rust. Les propriétés supplémentaires et les identifiants des groupes existants sont repris des enregistrements correspondants. Les onglets fermés explicitement sont exclus des nouveaux tableaux parallèles.

- IsSplitPaneEnabled détermine les tableaux utilisés. Le volet droit suspendu est conservé même en affichage à un seul volet. Les données d’un seul côté ne sont pas insérées dans la session d’une autre fenêtre.
- Si la session du dernier fichier a changé depuis la lecture, le premier enregistrement est conservé. Les modifications d’une fenêtre fermée ensuite peuvent donc être écartées. La mise à jour des paramètres partagés reste possible. La session ne constitue pas un instantané de toutes les fenêtres.
- Un emplacement non pris en charge exclut seulement l’onglet concerné. La position sélectionnée, les verrous et les groupes sont associés à partir des indices des tableaux d’origine. Un onglet sans groupe correspondant s’affiche sans appartenance à un groupe.
- En affichage à deux volets, si les onglets de gauche ne peuvent être restaurés, le tableau TabPaths ordinaire est essayé. Si la droite est vide, l’accueil s’affiche. TabDisplayMode est commun aux deux volets. En cas de problème de restauration, un avertissement apparaît en bas de la fenêtre et la session n’est plus enregistrée à la fermeture. Tant que le problème persiste, les changements d’onglets de cette exécution ne seront pas non plus repris au prochain démarrage.
- À la fermeture de la fenêtre, Rust termine l’enregistrement puis arrête le processus. Le paramètre de veille de WPF n’influe pas sur ce comportement. WPF ne réécrit pas une ancienne session lors d’un premier démarrage masqué ou d’un arrêt sans réaffichage après une [notification de Rust](resident-process.fr.md).
- La position et la taille sont converties entre les coordonnées logiques de WPF et les pixels physiques de Rust selon les DPI du système. Il reste à vérifier les déplacements entre écrans de DPI différents combinés à la déconnexion d’un écran.
- La session ordinaire de la version WPF d’origine exclut le volet actif, le rapport de division, ainsi que le tri, le zoom, le filtre, l’aperçu et le défilement de liste par onglet. Rust conserve une session locale et réutilise ses données d’affichage propres si le numéro d’onglet et le chemin concordent. Aucun nouveau partage des lignes sélectionnées ou de l’historique de navigation n’est prévu ici.

Rust vérifie séparément les onglets et la position de la fenêtre et enregistre les parties sans conflit. Il préserve les modifications déjà enregistrées par une autre fenêtre et signale les conflits détectés avant de quitter. Des limites subsistent pour la réutilisation possible d’un identifiant lors de la recréation immédiate d’un groupe au même indice, les couleurs propres à WPF et la réparation manuelle des tableaux invalides.

<a name="restore"></a>

## Si la restauration échoue après une copie

1. Conservez les originaux et copiez uniquement `window_settings.json` et `favorites.json` dans un dossier de test vide. Dans une nouvelle session PowerShell, indiquez le chemin absolu de destination, par exemple avec `$env:FAST_EXPLORER_SETTINGS_DIR = 'C:\Test\Profile'`. Lancez l’EXE corrigé depuis cette console sans argument. Gardez le profil normal à l’écart des essais. Fermez cette console à la fin du test.
2. Cliquez sur l’icône d’avertissement en bas de la fenêtre. La première incohérence de session peut s’afficher sous la forme `LeftPaneTabGroupIds[2]`. Les indices commençant à 0, vérifiez le troisième onglet de gauche. En cas d’erreur de syntaxe, vérifiez la ligne et la colonne. En cas d’erreur d’encodage, vérifiez la marque d’ordre des octets (BOM). Les deux fichiers sont lus indépendamment. UTF-8 est accepté avec ou sans BOM, UTF-16 LE et BE avec BOM. Les mises à jour sont écrites en UTF-8.
3. Commencez par isoler le problème à l’aide des seuls éléments suivants. Relevez la version de l’application, le nom du fichier, l’élément et le motif de l’avertissement ainsi que le nombre d’onglets de chaque côté. Si le problème ne se produit pas sur la machine de test, créez des données fictives selon la méthode ci-dessous et vérifiez que le même avertissement apparaît avant de les communiquer.

<a name="sample"></a>

### Créer un JSON de reproduction sans données réelles

Créez un nouveau fichier. Évitez les remplacements en masse dans l’original et le partage de journaux complets.

- Reproduisez uniquement les tableaux et les positions sélectionnées du tableau ci-dessus, IsSplitPaneEnabled et TabDisplayMode. Conservez la casse des clés, la longueur et l’ordre des tableaux, les valeurs null, les chaînes vides, les omissions et la distinction entre nombres et chaînes. Respectez également l’encodage et la BOM.
- Remplacez les vrais chemins par des chemins de test comme `"C:\\Test\\Folder01"`, les étiquettes par `"tag:sample"` et les chemins virtuels non pris en charge par `"unknown:sample"`. Utilisez des noms de groupe comme `Group1`. Remplacez les identifiants identiques par la même valeur fictive et reproduisez les doublons et les références sans cible.
- Pour les favoris, créez dans un fichier distinct un tableau fictif comme `[{"Path":"C:\\Test\\Folder01","Name":"Sample","IsPinned":true}]`. Ajoutez DetailsColumns ou Theme un par un uniquement si nécessaire. Ne communiquez ni chemins internes à l’entreprise, noms d’utilisateurs ou d’hôtes, historiques, URL, commandes, images d’arrière-plan, ni bases de données.

<a name="virtual-paths"></a>

## Compatibilité des chemins virtuels

Les règles ont été vérifiées avec l’enregistrement et la restauration, la détection réseau et la recherche par étiquette de la version WPF au commit `8bee3ae`. Elles sont identiques pour les onglets du volet unique, du volet gauche et du volet droit.

| Valeur JSON | Traitement dans la version Rust ordinaire |
|---|---|
| `""`, `null` | Accueil. Enregistrement sous forme de chaîne vide |
| `"shell:RecycleBinFolder"` | Corbeille |
| `"shell:NetworkPlacesFolder"` | Réseau |
| `"\\\\server"`, `"//server"` | Liste des partages à la racine du serveur. Chemins UNC ordinaires à partir du partage |
| `"tag:品質"`, `"Tag:Work/Plans"` | Recherche par étiquette. Restauration indépendante du nombre d’étiquettes enregistrées |
| Autres chemins `shell:`, schémas inconnus, clés d’étiquette composées uniquement d’espaces ou contenant des caractères de contrôle | Valeurs non prises en charge ou invalides. Un avertissement s’affiche et l’écrasement de la session est suspendu |

Dans `data.db`, l’identifiant de l’étiquette est `tag_keys.key`. Modifier son nom d’affichage ne change pas la clé. La comparaison ignore la casse et les associations proviennent des étiquettes partagées pour lesquelles `owner IS NULL`. Contrairement aux chemins de fichiers, la clé ne subit ni développement de `%`, ni remplacement des séparateurs, ni suppression en fin de chaîne. Le JSON conserve la clé et le préfixe d’origine.

Lorsqu’un nom d’affichage est enregistré, il est utilisé. Si l’on renomme par exemple `tag:qa_2026` en « Revue de processus », le chemin enregistré reste `tag:qa_2026`. Dans la version ordinaire, un clic du milieu sur l’étiquette du menu latéral ouvre un nouvel onglet avec cette clé.

Copier uniquement `window_settings.json` ne transfère pas les associations entre étiquettes et fichiers. En l’absence de base, d’étiquette ou d’affectation, l’onglet reste ouvert avec une liste vide. Même si les éléments introuvables sont écartés de la liste, leurs affectations ne sont pas supprimées de la base.
