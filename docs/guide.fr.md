<a name="guide-top"></a>

# Guide d’utilisation de Fast Explorer

<p align="center">
  <a href="guide.md">日本語</a> &nbsp;·&nbsp;
  <a href="guide.en.md">English</a> &nbsp;·&nbsp;
  <a href="guide.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="guide.es.md">Español</a> &nbsp;·&nbsp;
  <a href="guide.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="guide.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="guide.hi.md">हिन्दी</a>
</p>

[README](../README.fr.md) · [Premiers pas](../README.fr.md#try-it) · [Historique des versions](../CHANGELOG.fr.md) · [Compatibilité avec la version WPF](interoperability/README.fr.md)

| Tâche | Rubriques |
| --- | --- |
| Trouver des fichiers | [Raccourcis clavier et actions de la souris](#guide-shortcuts) · [Navigation et filtrage](#guide-navigation) · [Aperçu](#guide-preview) · [Étiquettes](#guide-tags) |
| Changer d’emplacement | [Menu latéral](#guide-sidebar) · [Favoris](#guide-favorites) · [Accueil et historique](#guide-home) · [Affichage à deux volets et fenêtres séparées](#guide-split-view) · [Parcourir l’historique au pavé tactile](#guide-touchpad) · [Fermer la fenêtre et quitter](#guide-exit) |
| Organiser les onglets | [Onglets verticaux et historique de sélection](#guide-vertical-tabs) · [Groupes d’onglets](#guide-tab-groups) · [Reprendre la dernière session](#guide-sessions) · [Actualisation automatique des onglets masqués](#guide-inactive-tabs) |
| Manipuler des fichiers | [Créer et renommer](#guide-create-rename) · [Menu contextuel](#guide-context-menu) · [Propriétés](#guide-properties) · [Ranger rapidement un fichier](#guide-filing) · [Compression et extraction](#guide-archives) · [Commandes et saisie automatique des chemins](#guide-commands) · [Échanger des fichiers avec d’autres applications](#guide-external-drag-drop) · [Couper et coller](#guide-cut-paste) |
| Vérifier les opérations | [Clavier et lecteurs d’écran](#guide-accessibility) · [Fichiers de même nom à destination](#guide-conflicts) · [Annuler et rétablir](#guide-history) · [Corbeille](#guide-recycle-bin) · [Suppression définitive](#guide-permanent-delete) |
| Personnaliser l’affichage | [Modes d’affichage](#guide-views) · [Colonnes du mode Détails](#guide-columns) · [Regrouper la liste de fichiers](#guide-grouping) · [Indicateurs Git et autres superpositions d’icônes](#guide-overlays) · [Paramètres et guide d’utilisation](#guide-settings) |

<a name="guide-shortcuts"></a>

## Raccourcis clavier et actions de la souris

| Action | Commande |
| --- | --- |
| Ajouter, fermer, changer d’onglet | Ctrl+T, Ctrl+W, Ctrl+Tab ou Ctrl+Maj+Tab |
| Modifier les étiquettes des fichiers et dossiers sélectionnés | Ctrl+K (Ctrl+T dans la version WPF) |
| Rouvrir le dernier onglet fermé à sa place initiale | Ctrl+Maj+T |
| Reculer ou avancer dans l’historique de sélection des onglets | Flèches à gauche de la barre de titre |
| Choisir un onglet fermé à restaurer ou effacer l’historique | Horloge de la barre de titre ou clic droit sur le « + » des onglets |
| Verrouiller ou déverrouiller un onglet | Double-clic sur son nom |
| Ouvrir un dossier dans un autre onglet | Clic droit sur son nom → « Ouvrir dans un nouvel onglet » |
| Modifier le chemin et y accéder | Ctrl+L ou Alt+D, puis Entrée |
| Filtrer la liste | Ctrl+F, Entrée pour sélectionner le premier résultat, Échap pendant la saisie pour effacer le filtre |
| Rechercher un début de nom | Tapez dans la liste. Répétez la même lettre en moins d’une seconde pour passer au résultat suivant |
| Reculer, avancer, remonter au dossier parent | Alt+←, Alt+→, Alt+↑ |
| Reculer dans l’historique ou, à défaut, remonter au dossier parent ou à l’accueil depuis la racine d’un lecteur | Retour arrière |
| Actualiser la liste | F5 ou Ctrl+R. Conserve le défilement et la sélection des éléments toujours affichés |
| Sélection multiple | Ctrl+clic, Maj+clic, Ctrl+A |
| Tracer un rectangle de sélection | Faites glisser le bouton gauche depuis une colonne autre que le nom ou sous la dernière ligne. Commencez avec Ctrl pour ajouter, Échap annule le geste |
| Transférer des fichiers ou dossiers | Faites glisser le nom sur un nom de dossier ou un autre onglet, y compris entre volets. Ctrl copie, Maj déplace sur le même lecteur, Échap annule |
| Changer de ligne, étendre ou réduire la sélection | ↑/↓, Page précédente/suivante, avec Maj pour la sélection |
| Sélectionner le premier ou dernier élément de la liste ou de la corbeille | Début/Fin, avec Maj pour sélectionner jusque-là |
| Déplacer la ligne active en mode Détails sans modifier la sélection | Ctrl avec ↑/↓, Page précédente/suivante ou Début/Fin. Ctrl+Espace ajoute ou retire la ligne |
| Faire défiler les détails horizontalement | ←/→ sans changer la sélection ni la ligne active |
| Gérer les groupes en mode Détails | Ctrl+Maj avec ↑/↓ change d’en-tête, avec ← replie, avec → déplie, avec Entrée sélectionne le groupe |
| Désélectionner dans la liste ou la corbeille | Échap. Pendant une saisie ou un glissement, annule d’abord l’action en cours |
| Modifier le zoom de la liste | Ctrl+molette sur la liste ou Ctrl avec plus/moins |
| Rétablir le zoom normal | Ctrl+0 |
| Afficher, masquer des colonnes ou réinitialiser leur largeur ou leur ordre | Clic droit sur un en-tête |
| Redimensionner une colonne | Faites glisser le bord droit de l’en-tête |
| Ajuster la largeur au contenu | Double-clic sur ce bord |
| Déplacer une colonne | Faites glisser son en-tête sur celui de destination |
| Copier le chemin de la sélection | Clic droit sur le chemin dans la barre d’état → « Copier le chemin complet » |
| Ouvrir la sélection | Entrée. Dans la corbeille, demande confirmation avant restauration |
| Copier, couper, coller | Ctrl+C, Ctrl+X, Ctrl+V |
| Créer un dossier | Ctrl+N |
| Créer un fichier texte vide | Ctrl+Maj+N |
| Renommer | F2. En mode Détails, cliquez à nouveau sur le nom d’un élément sélectionné seul |
| Placer dans la corbeille | Suppr |
| Supprimer définitivement la sélection (irréversible) | Maj+Suppr |
| Propriétés | Alt+Entrée |
| Annuler ou rétablir la création, la copie, le changement de nom, le déplacement ou la mise à la corbeille | Ctrl+Z, Ctrl+Y |
| Annuler la saisie ou la confirmation | Échap |

Chaque fenêtre garde les 20 derniers onglets fermés, les deux volets confondus. Rouvrez-les depuis l’un ou l’autre. Si le volet d’origine est fermé, l’onglet revient dans le volet visible. Le dossier est relu et vous pouvez réessayer depuis l’historique en cas d’échec. L’onglet retrouve sa position, son historique de navigation, son tri, ses filtres, la taille du texte, la largeur d’aperçu, le regroupement et les deux positions de défilement. La sélection des lignes n’est pas restaurée.

<a name="guide-accessibility"></a>

## Clavier et lecteurs d’écran

En mode Détails, un cadre autour du nom repère la ligne active dans une sélection multiple. Ctrl+↓ change de ligne sans toucher à la sélection. Ctrl+Espace ajoute ou retire cette ligne.

Si la liste a le focus, Échap désélectionne seulement ses éléments, même si le menu latéral est ouvert. Si un bouton du menu a le focus, Échap ferme celui-ci en conservant la sélection. La saisie, le rectangle de sélection et les confirmations sont annulés en priorité.

Fast Explorer communique aux technologies d’assistance de Windows, via UI Automation, les deux volets, la sélection des onglets, les en-têtes et cellules visibles des détails, les champs et l’état. La recherche par étiquette distingue les homonymes grâce au chemin complet. La corbeille est un tableau de six colonnes où les éléments de même provenance supprimés à la même date restent sélectionnables séparément. Les deux défilements acceptent des positions numériques. Si un même nom apparaît des deux côtés, vérifiez d’abord le volet. Les lignes sont créées selon la zone visible. La lecture de toute la liste en une fois et le comportement de chaque lecteur d’écran restent à vérifier.

<a name="guide-create-rename"></a>

## Créer et renommer

Utilisez « … » à droite de la barre d’outils ou le clic droit dans un espace vide de la liste. Les raccourcis sont ceux de la version WPF. Dossiers et fichiers texte prennent un nom par défaut dans la langue de l’interface. Les fichiers texte portent l’extension `.txt`. Les doublons sont numérotés à partir de `(1)`.

« Paramètres » → « Fichiers et onglets » → « Personnaliser la barre d’outils » permet de choisir et d’ordonner les boutons. Les actions décochées ou manquant de place passent dans « … ». Si vous masquez la barre de commandes au-dessus des onglets verticaux dans « Apparence », `/` permet toujours de saisir une commande dans la barre d’adresse.

Après une création ou avec F2, la liste défile jusqu’à la ligne à modifier dans la colonne du nom. En mode Détails, vous pouvez aussi sélectionner un seul élément, attendre un instant puis recliquer sur son nom. Le champ s’ouvre passé le délai du double-clic. Un double-clic rapide ouvre l’élément.

Avec plusieurs éléments sélectionnés, F2 modifie seulement la ligne active de la sélection. Un nom composé d’espaces rétablit l’original. Juste après validation, Entrée ouvre l’élément renommé et F2 permet de le renommer à nouveau. Après un déplacement avec ↑/↓, l’élément choisi reste sélectionné même après le tri. Ouvrir un dossier avec Entrée sélectionne son premier élément.

La sélection initiale couvre le nom sans extension pour un fichier et le nom entier pour un dossier. Ctrl+A inclut l’extension. Validez avec Entrée. **Échap ou un clic hors du champ annule uniquement le changement de nom.** L’élément créé reste en place. Cliquer sur une autre ligne la sélectionne sans lancer de nouvelle modification. Pendant une conversion IME, Entrée et Échap s’appliquent à la conversion.

En cas de doublon ou de fichier occupé, la cause s’affiche. Tant que l’élément reste sélectionné, corrigez le nom sur place et réessayez avec Entrée. Le filtre s’efface pour montrer un nouvel élément qui ne lui correspond pas. Si un élément existant cesse de correspondre une fois renommé, il disparaît de la liste et le filtre reste actif.

Les noms réservés, non valides ou trop longs restent dans le champ. Si la cible a changé, sélectionnez-la à nouveau. Pendant la saisie d’un nom, d’une adresse, d’un filtre ou d’une commande, Ctrl+W ne ferme pas l’onglet et ne supprime pas le mot. Terminez la saisie avant d’utiliser F5 ou Ctrl+Maj+T.

<a name="guide-navigation"></a>

## Navigation et filtrage

À la fin du chargement d’un dossier, le dernier filtre saisi s’applique. Seuls les résultats toujours visibles restent sélectionnés. Après Ctrl+A dans une liste filtrée, retirer le filtre ne sélectionne pas les éléments qui réapparaissent.

Les chemins relatifs partent du dossier de l’onglet actif. Vous pouvez entourer un chemin de guillemets. Un chemin sans séparateur après le lecteur, par exemple `C:資料`, fonctionne seulement sur ce même lecteur. Un échec conserve le dossier et l’historique. Vous pouvez corriger la saisie tant qu’aucune autre action n’a commencé.

« Filtrer cette liste » recherche une partie de nom dans le dossier courant, sans distinguer les majuscules. Les jokers comme `*.txt` ou `資料1?.TXT` sont admis. Chaque onglet garde son filtre entre dossiers ordinaires. Aller à l’accueil ou aux étiquettes l’efface. Tout sélectionner ne vise que les résultats visibles.

Hors saisie, un clic droit dans le champ propose « Fichiers uniquement » et « Dossiers uniquement », cumulables avec le filtre de nom. « Fichiers et dossiers » ne garde que le nom. × ou Échap pendant la saisie supprime les deux filtres. Un onglet dupliqué ou rouvert dans la même fenêtre conserve le type. Après redémarrage ou transfert dans une autre fenêtre, seul le nom est retenu.

Cliquez sur un dossier parent dans le fil d’Ariane pour y accéder. « … » propose les niveaux masqués. À défaut de place, faites un clic droit sur le nom courant. Cliquer sur celui-ci ou sur le crayon à droite permet de saisir le chemin. Un clic extérieur rétablit le fil d’Ariane. Le chemin d’une liste d’étiquettes n’est pas modifiable. « Copier le chemin complet » dans la barre d’outils copie celui du dossier courant.

Remonter depuis la racine d’un lecteur ouvre l’accueil. Depuis la racine d’un partage réseau, vous accédez au serveur hôte.

Tapez rapidement `a` puis `p` pour sélectionner le premier nom commençant par `ap` dans l’ordre affiché, sans distinction de casse. Répétez `a` pour parcourir les résultats en boucle. En moins d’une seconde après la dernière frappe, Retour arrière efface le dernier caractère d’une recherche en cours et la relance. Échap ou une pause d’au moins une seconde termine la recherche. Retour arrière ne change pas de dossier dans les champs ni pendant une conversion IME.

Cette recherche ne réduit pas la liste. Après Ctrl+F puis Entrée, elle porte sur les résultats filtrés. Sans correspondance, la sélection reste intacte.

Les boutons précédent et suivant de la souris suivent l’historique de l’onglet comme la barre d’outils et s’arrêtent à ses extrémités. Pour retrouver la remontée au dossier parent, désactivez « Revenir dans l’historique avec le bouton Précédent » sous « Paramètres » → « Général » → « Souris ». D’anciennes versions enregistraient automatiquement la valeur désactivée. La mise à jour active donc l’option une fois.

Dans « Fichiers et onglets », « Ligne entière » étend le clic gauche et le glissement aux autres colonnes. Par défaut, « Première colonne » permet de tracer un rectangle depuis celles-ci. Dans les listes de détails ordinaires, les deux réglages donnent les mêmes résultats ci-dessous.

| Emplacement | Double-clic | Clic droit |
| --- | --- | --- |
| Colonne du nom, icône comprise | Ouvrir le dossier ou lancer le fichier dans l’application par défaut | Menu de l’élément |
| À droite du nom ou sous la dernière ligne | Remonter au dossier parent | Menu du dossier courant |

Le clic droit sur un en-tête de groupe n’ouvre pas de menu. Dans le champ partagé avec WPF `IsRowSelectionFirstColumnOnly`, `true` signifie « Première colonne » et `false` « Ligne entière ».

<a name="guide-archives"></a>

## Compression et extraction

Sélectionnez des fichiers ou dossiers et faites un clic droit → « Compresser » pour créer une archive ZIP ou 7z. « Compression et mot de passe… » propose le nom de sortie, le format, six niveaux de compression de zéro au maximum, la taille des volumes et le mot de passe. En 7z, vous pouvez aussi régler le dictionnaire, la taille des mots et les fils d’exécution. Sans mot de passe, il n’y a pas de chiffrement. En ZIP, les noms restent visibles. En 7z, l’en-tête qui contient les noms est lui aussi chiffré.

Pour un élément, `.zip` ou `.7z` s’ajoute à son nom. Ainsi `見積.txt` donne `見積.txt.zip`. À plusieurs, le nom du dossier parent est repris, ou `Archive` à la racine d’un lecteur ou d’un partage. Le nom proposé dans le menu peut recevoir un numéro en cas de conflit. La limite Windows de 255 unités UTF-16 comprend extension et numéro de volume. Elle est vérifiée avant le démarrage et à nouveau pour le dernier volume quand leur nombre est connu.

- **ZIP.** Comme sous WPF, les mots de passe utilisent par défaut les caractères ASCII imprimables. Pour d’autres caractères, japonais par exemple, cochez la case signalant la compatibilité limitée pour conserver votre saisie. Cette confirmation ne concerne ni les mots de passe 7z ni l’extraction. Dans « Fils », choisissez Auto ou au plus huit fils dans la limite des processeurs logiques. Les fichiers consécutifs de 4 Mio au plus sont compressés en parallèle. En mode Auto, ils doivent atteindre 64 Kio et le maximum est de quatre fils. Les gros fichiers et les entrées sans compression sont écrits en série.
- **7z.** Jusqu’à 256 fils dans la limite des processeurs logiques du PC. « Auto » utilise normalement un fil, jusqu’à quatre avec mot de passe selon les processeurs, la taille en entrée et le quart de la mémoire physique disponible. Si celle-ci est inconnue, un seul fil est utilisé. L’estimation par fil couvre compression et tampon d’entrée, hors sortie et chiffrement. Réduisez le dictionnaire ou les fils si la mémoire risque de manquer. Un nombre explicite de fils, même un, ou un mot de passe active la compression solide par blocs de 256 entrées et 64 Mio d’entrée au plus. Les fichiers plus gros sont traités séparément.

La progression indique l’élément courant, les réglages propres à la méthode, le nombre et le volume traités, les débits courant et moyen, un graphique récent et le temps restant estimé. Échap interrompt l’opération avant la validation des résultats.

**Volumes.** Prévoyez de la place temporaire pour l’archive complète et toutes ses parties. Comme dans WPF, le découpage se fait par octets, jusqu’à 10 000 parties. `.001` est publié en dernier. Un nom différent évite d’écraser une archive ou une partie existante. Pour extraire, réunissez tout dans le même dossier et sélectionnez uniquement `.zip.001` ou `.7z.001`.

Faites un clic droit sur des archives ZIP ou 7z puis choisissez « Extraire ». Pour quelques archives locales, une signature manifestement incorrecte masque l’action. Les fichiers en ligne ou réseau sont vérifiés à l’extraction. BZip2, PPMd et Zstandard sont aussi pris en charge dans les deux formats, ainsi que Deflate, LZ4 et Brotli en 7z.

| Action | Destination |
| --- | --- |
| Extraire les fichiers (Ctrl+E) | Pour une seule archive, saisir un nouveau dossier ou choisir un dossier existant via « Parcourir… » |
| Extraire ici (intelligent) (Ctrl+Maj+E) | Un seul élément au premier niveau est extrait directement, plusieurs sont placés dans un dossier portant le nom de l’archive |
| Extraire ici | Dossier courant |
| Extraire vers … | Dossier portant le nom de l’archive |

Ctrl+E propose un nom dérivé de l’archive. Un chemin absolu saisi à la main crée un dossier directement sous un parent existant, généralement numéroté en cas de doublon pour éviter de mélanger les contenus. « Parcourir… » extrait dans le dossier existant choisi. Modifier ensuite le chemin réactive la création d’un dossier.

Avec plusieurs archives, les nouveaux sous-dossiers directs sont sélectionnés ensemble. Une simple fusion conserve la sélection initiale. Après numérotation ou échec partiel, « Résultats de l’extraction » indique jusqu’à 128 destinations effectives. En cas d’échec de préparation, le nom et le rang de l’archive s’affichent.

« Extraire » → « Extraire avec un mot de passe… » permet de choisir une destination commune. Saisissez un mot de passe partagé ou laissez le champ vide pour le fournir à chaque archive chiffrée. Il n’est pas enregistré dans les paramètres.

« Extraire les fichiers » et les deux variantes d’« Extraire ici » fusionnent les dossiers de même nom. En cas de conflit de fichiers, la vérification de toutes les archives précède l’affichage des archives et des cibles de remplacement. Faites défiler horizontalement les longs chemins. Le focus initial est sur « Annuler ».

- « Remplacer » remplace tous les fichiers listés sans toucher aux fichiers absents de l’archive. **Ctrl+Z n’annule pas ce remplacement.**
- « Ajouter un numéro » renomme l’entrée du premier niveau. Un conflit à l’intérieur d’un dossier entraîne la séparation du dossier entier.
- « Annuler » ou Échap arrête l’opération sans modifier la destination.

« Extraire vers … » et « Extraire avec un mot de passe… » utilisent par défaut la numérotation. La seconde option propose aussi « Demander avant de remplacer » et « Arrêter l’extraction ». Si plusieurs archives visent le même fichier ou si le remplacement est incertain, en lecture seule par exemple, l’extraction directe numérote. Une demande explicite de confirmation entraîne alors l’arrêt.

L’extraction temporaire exige de la place pour l’ensemble. Une modification de la cible pendant la confirmation interrompt l’application des résultats. En cas de remplacement, les originaux restent à l’abri jusqu’à la fin. Sur erreur, Fast Explorer tente de les remettre et de retirer les nouveaux éléments de cette extraction. Il préserve les fichiers homonymes enregistrés entre-temps par d’autres applications et indique l’emplacement de sauvegarde si la restauration échoue.

Sans remplacement, les éléments déjà installés restent présents. Pas de reprise automatique après arrêt forcé ou coupure de courant, ni de Ctrl+Z après extraction.

Le format 7z utilise [sevenz-rust2 0.30.0](https://docs.rs/sevenz-rust2/0.30.0/sevenz_rust2/) pour LZMA, LZMA2 et les méthodes d’extraction indiquées plus haut. Les liens ne sont pas restaurés. L’en-tête et chaque dictionnaire de décodage sont limités chacun à 128 Mio.

<a name="guide-context-menu"></a>

## Menu contextuel

Un clic droit sur un nom déjà sélectionné préserve la sélection multiple. À droite de la colonne du nom, même un clic droit sur une ligne non sélectionnée la laisse intacte.

Pour plusieurs éléments, le menu indique combien portent chaque étiquette. Choisir une étiquette présente partout la retire de tous. Si elle manque à certains ou à tous, elle est attribuée à tous. Vous pouvez aussi retirer complètement une étiquette partielle.

« Coller » demande des fichiers dans le presse-papiers. « Coller le raccourci » accepte aussi du texte. Les collages indisponibles sont omis des « Actions favorites ».

La taille est arrondie au Ko supérieur (1 024 octets) pour chaque fichier. Le séparateur de milliers suit Windows et les dossiers affichent `<DIR>`. La barre d’état présente le chemin complet d’un élément ou le nombre sélectionné. À droite, la somme des octets des fichiers est convertie après addition, sans le contenu des dossiers. Elle peut donc différer de la somme de la colonne. Un clic dans une zone vide désélectionne. Chaque onglet conserve son zoom. Par défaut, la taille du texte est de 13 (réglable de 8 à 24), la hauteur de ligne de 24 et les icônes de 18.

Un clic droit dans une zone vide donne « Mode d'affichage », « Trier » et « Grouper par ». Critère et sens de tri sont indépendants. La date de création est utilisable même masquée. Le tri « Étiquettes » compare les noms concaténés dans l’ordre affiché, sans distinction de casse. Une absence vaut une chaîne vide, les égalités sont départagées par ordre naturel des noms.

- « Nouveau » → « Raccourci… » crée un `.lnk` dans le dossier courant vers le fichier choisi. Annuler conserve la sélection.
- « Coller le raccourci » dans une zone vide crée des `.lnk` à partir des fichiers, dossiers ou chemins complets copiés sous forme de texte. Les doublons sont numérotés sans déplacer les originaux. Si certaines sources ont disparu, les autres restent utilisables.
- « Créer un raccourci dans le menu Démarrer » ajoute à la liste des programmes de l’utilisateur l’élément unique ou, depuis une zone vide, le dossier courant. Les épingles et le démarrage à la connexion restent inchangés.
- « Ouvrir avec » sur un fichier propose jusqu’à 16 applications recommandées par Windows selon son extension, avec leurs seuls noms si les icônes manquent. « Choisir une autre application... » ouvre le sélecteur Windows même pendant le chargement ou sans proposition.
- « Copier le chemin complet » copie les chemins sélectionnés dans l’ordre de la liste, un par ligne.
- « Shell extensions » affiche les extensions Windows adaptées au fichier, dossier ou espace vide. Si le chemin est en préparation, patientez puis rouvrez le sous-menu. Recherchez les commandes absentes dans « Afficher le menu Windows classique ». Certaines extensions prennent du temps à s’afficher ou à s’exécuter.

Sous « Paramètres » → « Menu contextuel », choisissez et ordonnez vos favoris parmi 19 actions, dont étiquettes, compression et extraction. Cochez plusieurs entrées dans « Choisir des actions… », cliquez à l’extérieur puis utilisez « Monter » et « Descendre ». « ★ Actions favorites » ne présente que les commandes disponibles à l’endroit cliqué. « Ouvrir avec » y propose les mêmes applications.

« Ouvrir dans le terminal » utilise le dossier cliqué ou, sur une zone vide, le dossier courant. L’application essaie dans l’ordre PowerShell 7, Windows PowerShell, l’invite de commandes et Windows Terminal. Pour éviter les exécutables homonymes, elle ne cherche ni dans le dossier de travail ni dans le PATH. Après le chemin habituel de PowerShell 7, elle vérifie les installations sur lecteur fixe enregistrées pour toute la machine. PowerShell démarre sans profil. Même Windows PowerShell 5.1 traite littéralement les crochets de `[資料]`. Une commande visant un programme précis n’en lance pas un autre à sa place.

<a name="guide-properties"></a>

## Propriétés

Sélectionnez un élément puis utilisez Alt+Entrée ou « Propriétés ». « Général » permet de vérifier et d’enregistrer les attributs lecture seule, caché, système et archive. « Détails » indique les dates de création, de modification et d’accès. La cible et son parent sont revérifiés à l’enregistrement. En cas de changement, fermez et rouvrez les propriétés.

« Sécurité » charge les règles d’autorisation et de refus ainsi que leur héritage. Pour connaître les droits effectifs de chaque utilisateur, ouvrez « Propriétés Windows… ». Plusieurs éléments du même dossier ouvrent directement la fenêtre Windows. Dans les résultats d’étiquettes, limitez la sélection à un même dossier parent.

<a name="guide-filing"></a>

## Ranger rapidement un fichier

Sélectionnez un élément et appuyez deux fois sur Espace en 500 ms. Les destinations proposées sont les cinq premiers favoris disponibles, Documents et « Aujourd'hui seulement (date) » sur le Bureau. Choisissez avec ↑/↓ et confirmez avec Entrée ou « Déplacer ». Échap annule. Le dossier du jour est créé au besoin après confirmation. Il utilise la langue d’affichage et la date courte de Windows, avec `-` à la place de `/`.

Un appui prolongé compte une fois. Une sélection multiple ou modifiée entre les frappes empêche l’ouverture. Le dossier parent actuel, l’élément lui-même, ses descendants et les doublons sont exclus. Un favori en cours de vérification ne peut pas être validé. Si la destination disparaît, choisissez-en une autre.

<a name="guide-commands"></a>

## Commandes et saisie automatique des chemins

Valider un chemin de fichier dans la barre d’adresse ouvre le dossier parent et sélectionne le fichier. Entrée dans la liste l’ouvre avec l’application par défaut. Dans le champ de commande, `/open "資料 1.txt"` confie l’ouverture à l’Explorateur Windows comme dans WPF, tandis que `/explorer "資料 1.txt"` y sélectionne le fichier.

Le champ de commande accepte directement `C:\資料 1`, `.\資料`, `..\`, `%TEMP%`, un chemin UNC ou `tag:キー`. `/open` seul ouvre le dossier courant dans l’Explorateur Windows.

Appuyez sur `/` dans la liste. Par défaut, la saisie se fait dans la barre d’adresse. « Apparence » → « Afficher la barre de commandes » permet de saisir la commande dans la barre de titre avec les deux orientations d’onglets. F1 affiche l’aide sans exécuter le texte en cours. En mode fractionné, Ctrl+L place la saisie et les suggestions à gauche, Ctrl+R à droite. Les préfixes explicites `/L` et `/R` ont priorité. `/help` répertorie commandes et alias. `/sort date` trie par date de modification, `/filter *.txt` filtre les fichiers texte.

Utilisez `/R sort date` pour trier à droite, `/L refresh` pour actualiser à gauche. En affichage simple, le volet visible est visé. Entourez les noms contenant des espaces de guillemets doubles. `/up` remonte au parent, `/nt` ajoute un onglet et `/reload` actualise. `/r` seul actualise, `/R` suivi d’une commande vise le volet droit.

- `/mkdir 資料` et `/touch "予定 1.txt"` renoncent en cas de doublon.
- `/mkdir "資料\写真"` crée aussi les dossiers intermédiaires manquants après confirmation, jusqu’à 128 niveaux cible comprise. Ctrl+Z retire depuis le dernier uniquement les dossiers vides créés cette fois. Ctrl+Y rétablit. `/touch "..\予定 1.txt"` nécessite un dossier existant. Les chemins absolus et les variables d’environnement dans le chemin parent sont admis. Seul le début d’un chemin relatif accepte `..`. Pas de création via des liens.
- `/select *.txt` sélectionne parmi les lignes visibles. `/hidden` bascule l’affichage des fichiers cachés.
- `/ren "予定 1.txt" 予定.txt` renomme un élément visible. Pour un autre dossier comme dans `/ren "資料\予定 1.txt" 予定.txt`, vérifiez les deux chemins complets. L’élément reste dans son dossier. Reproduisez la casse exacte du nom initial, même pour changer seulement les majuscules. Les chemins via un lien et les éléments masqués de la liste courante sont exclus.
- `/move 予定.txt 資料` déplace un élément visible. Depuis un autre dossier, par exemple `/move "資料\予定 1.txt" 予定.txt`, déplacez un seul fichier ou dossier à la fois sur le même volume après vérification des chemins. Aucun remplacement, aucune fusion ni déplacement dans l’élément lui-même ou ses descendants. Le déplacement de dossiers, son annulation et son rétablissement actualisent les chemins des onglets concernés des deux volets.
- `/del 予定.txt` demande un seul nom exact visible et une confirmation avant la corbeille.
- `/copy 予定.txt 資料\控え.txt` copie un fichier visible sous un autre nom. Avec un chemin relatif ou absolu vers un autre dossier, comme dans `/copy "資料\予定 1.txt" 控え.txt`, vérifiez la source et la destination puis choisissez « Copier ». Il faut un fichier ordinaire et un nouveau nom. L’opération s’arrête en présence d’un lien, d’un homonyme ou d’un échange de fichier ou de dossier parent pendant la confirmation.
- `/cmd`, `/powershell` et `/terminal` s’ouvrent dans le dossier courant. `/code` et `/explorer` acceptent aussi un chemin. Installez séparément les applications externes nécessaires.

La barre d’adresse (Ctrl+L), `/cd` et `/newtab` suggèrent des dossiers. Choisissez avec ↑/↓, complétez jusqu’au niveau suivant avec Tab puis ouvrez avec Entrée. Les chemins relatifs au volet actif et les chemins avec espaces entre guillemets sont acceptés.

<a name="guide-split-view"></a>

## Affichage à deux volets et fenêtres séparées

Le rectangle divisé de la barre d’outils active ou désactive le fractionnement. La première fois, le volet droit s’ouvre au même endroit que le gauche, même pour une étiquette. Dossiers, onglets, verrouillages, historiques et sélections sont indépendants. Rétablir le fractionnement rappelle les onglets de droite. Faites glisser le séparateur ou double-cliquez dessus pour rétablir des largeurs égales. Les raccourcis et la navigation latérale ciblent le dernier volet utilisé.

Dans le menu d’un onglet, « Déplacer vers le volet opposé » crée le second volet au besoin. Le dernier onglet déplacé laisse l’accueil à sa place. En mode déjà fractionné, même un onglet verrouillé peut changer de côté. Déverrouillez-le avant une séparation automatique ou un transfert vers une autre fenêtre. Les onglets en cours de chargement ne peuvent pas être déplacés. Un clic droit sur un onglet vertical opposé ne change pas à lui seul la cible de F5, par exemple.

Faites glisser un onglet horizontal jusqu’au séparateur en surbrillance puis relâchez pour le transférer juste après les onglets verrouillés de l’autre côté. Pour déplacer un groupe, faites glisser son en-tête dans la barre d’onglets opposée.

Plusieurs fenêtres Rust affichent des numéros de couleur dans leur titre. Dans « Vers une fenêtre ouverte », choisissez le numéro pour dupliquer ou déplacer l’onglet dans le volet actif de destination. Un onglet verrouillé est seulement duplicable. Sont exclues les fenêtres WPF et celles de test utilisant un autre emplacement de paramètres.

Faites glisser un onglet vertical ou horizontal dans la barre d’une autre fenêtre utilisant les mêmes paramètres. Il se place avant ou après l’onglet le plus proche et rejoint son groupe éventuel. Le détacher hors des barres crée une fenêtre à cet endroit, ajustée à la zone de travail au bord de l’écran. Les en-têtes de groupe et les onglets verrouillés, en cours de chargement ou de filtrage ne se détachent pas.

« Dupliquer l'onglet dans une nouvelle fenêtre » et « Déplacer l'onglet vers une nouvelle fenêtre » conservent lieu, filtre, tri, taille du texte, largeur d’aperçu, regroupement et défilement. Même le dernier onglet peut partir. Après réussite, l’accueil le remplace. Si la nouvelle fenêtre ne confirme pas l’affichage de la liste dans les 30 secondes, l’onglet d’origine reste en place.

<a name="guide-sidebar"></a>

## Menu latéral

Les trois traits en haut à gauche basculent le menu. Avec le focus sur ce bouton, → ouvre et ← replie. Faites glisser le bord droit du menu ouvert entre 160 et 480 points ou double-cliquez pour revenir à 250. Replié, il a une largeur fixe limitée aux icônes. Il reprend sa largeur à l’ouverture. Ce menu est commun aux deux volets. Les fenêtres étroites limitent seulement la largeur affichée. L’ouverture est partagée avec WPF, la largeur déployée est enregistrée séparément par Rust à la fin du glissement.

Cliquez sur « Épinglé », « Lecteurs », « Étiquettes » ou « Lecteurs cloud » pour replier ou déployer chaque groupe. Rouvrir le menu déploie tous les groupes sans modifier les arborescences. La flèche à gauche d’un lecteur charge ses sous-dossiers. Menu replié, cliquez sur une icône de groupe ou donnez-lui le focus puis appuyez sur Entrée pour voir les enfants sur le côté.

« Lecteurs cloud » présente OneDrive, iCloud Photos détecté localement et Google Drive reconnu notamment par le nom du volume. Cette présence ne garantit pas la synchronisation. L’accès rapide de l’accueil ouvre aussi les dossiers connus non épinglés comme Bureau et Téléchargements. « Paramètres » reste en bas.

<a name="guide-favorites"></a>

## Favoris

Au premier démarrage avec de nouveaux paramètres, Fast Explorer épingle la corbeille et les dossiers repérés par Windows parmi Bureau, Téléchargements, Documents, Images, Musique et Vidéos. Les lecteurs prêts, OneDrive trouvé directement dans le profil et « Réseau » sont ajoutés sans épingle. Les lecteurs dont la connexion n’est pas confirmée sont omis. Après migration ou suppression de tous les favoris, ces valeurs ne sont pas rajoutées.

L’étoile de la barre d’adresse enregistre le dossier courant. « Épingler à la barre latérale » l’affiche à gauche. Un nouveau clic permet de modifier le nom affiché, d’épingler, de détacher ou de retirer le favori sans modifier le dossier.

À gauche, « Favoris » recherche par nom localisé, nom enregistré et chemin. Utilisez ↑/↓ puis Entrée pour ouvrir, Échap pour fermer. À droite des lignes, les boutons permettent d’épingler, d’ouvrir dans un nouvel onglet ou de modifier. Un clic droit propose aussi de détacher et de retirer le favori. La sélection suit l’emplacement après réorganisation. Les favoris sont partagés via `favorites.json`. L’historique propre à Rust reste dans `library-v1.txt`.

<a name="guide-tags"></a>

## Étiquettes

Dans un dossier ordinaire, **Ctrl+K** modifie les étiquettes d’un fichier ou dossier. En sélection multiple, seule la ligne active est visée et la sélection est conservée. **Ctrl+T**, utilisé pour les étiquettes dans WPF, ouvre ici un nouvel onglet.

Faites un clic droit sur un fichier, dossier ou onglet puis choisissez « Étiquettes ». Créez une étiquette avec nom et couleur ou choisissez « Attribuer à la sélection » ou « Retirer de la sélection » pour plusieurs éléments. Jusqu’à trois pastilles colorées apparaissent dans la colonne du nom et sur les onglets.

Un clic sur une étiquette colorée du menu latéral affiche ses résultats dans l’onglet du volet actif. S’il est verrouillé ou si vous cliquez avec le bouton central, un autre onglet s’ouvre. Le clic droit ouvre « Gérer les étiquettes... » pour cette étiquette.

Un clic droit sur l’en-tête « Étiquettes » ou la page correspondante des paramètres recherche parmi toutes les étiquettes. La liste présente couleur, nom, ordre, « Modifier » et « Supprimer ». Un nouveau profil inclut les cinq étiquettes système « Home », « Hobby », « Work », « Photos » et « Important ». Les étiquettes existantes ne sont pas réinitialisées. Le menu distingue les homonymes par leur clé. Les étiquettes système sont immuables. Détachez les vôtres de tous les éléments avant de les supprimer.

La base `data.db`, partagée avec WPF, importe au premier usage les étiquettes et affectations de l’ancien `tags-v1.txt` s’il existe, sans le supprimer. Définissez le nom affiché, la couleur et le rang (100 par défaut, valeurs négatives admises). Le tri est croissant, puis alphabétique en cas d’égalité. Dans les résultats de recherche, « Enregistrer » valide ensemble les seules affectations modifiées. Le retour du focus recharge les changements des autres fenêtres.

Dans les résultats, « Chemin complet » distingue les homonymes. Cliquez sur l’en-tête pour trier et faites glisser son bord pour redimensionner. Position, largeur et visibilité sont conservées indépendamment des colonnes ordinaires. Un clic droit sur le chemin vise le bon élément. Pour déposer, visez le nom du dossier.

- Ctrl ou Maj permettent la sélection multiple. Tracez un rectangle hors de la colonne du nom ou sous la dernière ligne. Un clic droit sur le nom ou le chemin d’une ligne sélectionnée préserve la sélection.
- Attribuez ou retirez des étiquettes en bloc, copiez (Ctrl+C), coupez (Ctrl+X) ou placez dans la corbeille (Suppr). Dans ce dernier cas, évitez de sélectionner un parent avec ses enfants.
- Pour coller (Ctrl+V), sélectionnez un seul dossier réel parmi les résultats. L’étiquette elle-même ne peut rien recevoir. Entrée ouvre un seul élément. Pour plusieurs, copiez les chemins via le menu ou consultez les propriétés avec Alt+Entrée. Pour un fichier, choisissez l’application. Pour un dossier, ouvrez une fenêtre ou un terminal ou épinglez-le.
- Dans la même liste, glisser un nom sur un autre nom de dossier copie l’élément. Le chemin complet et les zones vides ne sont pas des cibles. Un glissement extérieur est aussi transmis comme copie. Renommez une seule sélection dans sa ligne avec F2 ou le menu. Les homonymes des autres dossiers restent intacts. La sélection suit le nouvel ordre sauf choix plus récent.
- Vérifiez les cibles de Maj+Suppr dans la confirmation. Plusieurs dossiers parents sont admis, mais un parent et son enfant ne peuvent pas être sélectionnés ensemble. **La suppression définitive est irréversible.** Les lignes disparaissent, mais les chemins restent enregistrés. Recréer le même chemin rétablit les anciennes étiquettes.
- Le dépôt externe est accepté sur un nom de dossier réel et annulé si ce dossier a été remplacé. Selon les paramètres, les extensions Shell et le menu classique Windows sont disponibles. Ces deux menus exigent un dossier parent commun pour une sélection multiple. Les actions groupées comme copier ou retirer des étiquettes restent disponibles entre dossiers.

Dans Rust, renommer, déplacer, annuler ou rétablir actualise aussi les associations des descendants. Même avec un numéro attribué par « Renommer et conserver les deux » ou un changement d’identifiant entre lecteurs, les étiquettes suivent si Windows confirme la fin du déplacement, que la source a disparu et que la destination est vérifiée. Les copies et déplacements externes ne sont pas suivis.

Si l’enregistrement est occupé, Fast Explorer réessaie jusqu’à environ 30 secondes au total, sauf nouvelle demande ou fermeture. Après changement de nom ou déplacement, l’historique doit confirmer la cible. Une modification de la cible ou des affectations visées interdit leur écrasement. Les étiquettes personnelles WPF restent invisibles dans les listes et recherches. Après déplacement vérifié par l’historique et les objets, leurs affectations suivent aussi les descendants, en conservant propriétaire et date d’attribution. Les tentatives incluent les éléments portant uniquement des étiquettes personnelles. Si une autre connexion a modifié la base pendant l’attente ou que la destination ou ses descendants ont été remplacés, les affectations personnelles restent en place.

<a name="guide-overlays"></a>

## Indicateurs Git et autres superpositions d’icônes

La liste affiche d’abord les icônes de type. À l’arrêt du défilement, les icônes Shell individuelles remplacent celles des éléments visibles. Les extensions 64 bits enregistrées, comme TortoiseGit, peuvent fournir des coches ou marques de modification. Aucune commande Git n’est exécutée. F5 actualise l’état.

Un processus enfant de `FastExplorer.exe` charge les extensions. Sans réponse, les icônes de type restent visibles. Les extensions absentes ne fournissent aucun indicateur.

<a name="guide-columns"></a>

## Colonnes du mode Détails

« Paramètres » → « Fichiers et onglets » définit le format des dates de modification et de création. « Application » affiche les secondes ou minutes écoulées depuis moins d’une heure, l’heure seule aujourd’hui et la date avec l’heure sinon. « Système » utilise année/mois/jour avec heures et minutes, le format universel année-mois-jour avec heures, minutes et secondes.

« Nom », « Taille », « Type » et « Dernière modification » sont affichées par défaut. Un clic droit sur l’en-tête ajoute « Date de création » et « Étiquettes ». Cliquez sur l’une des six pour alterner le sens du tri. Masquer la colonne de tri rétablit le tri croissant par nom. Le nom reste en premier. Les étiquettes affichent nom et couleur et leur tri s’actualise lorsque les affectations changent.

« État » est purement informatif. Il apparaît séparément dans chaque volet pour les dossiers de synchronisation OneDrive détectés et leurs descendants. Faites un clic droit sur un en-tête dans OneDrive pour régler sa visibilité dans tous ces dossiers.

Le Shell Windows fournit en priorité l’état des éléments visibles. Une valeur indisponible reste vide. Survolez l’icône pour distinguer erreur de synchronisation, absence d’état fourni et échec de lecture. Les indicateurs du fournisseur ne représentent pas toujours un partage.

À défaut d’état habituel, seules les valeurs vérifiées de Windows UIStatus sont utilisées. Une disponibilité locale ou permanente contradictoire avec l’API Cloud Files affiche un avertissement. Le partage Windows est indépendant et peut différer du partage du fournisseur. Les autres indicateurs suivent l’ordre fourni. En cas de manque de place, synchronisation et partage Windows sont prioritaires. Si tous les autres indicateurs sont masqués, survolez celui de synchronisation pour lire les informations. Il mesure 16 DIP au zoom normal, suit le zoom avec environ 2 DIP d’espacement.

Le rectangle de sélection met en évidence les noms des lignes touchées. Approchez du haut ou du bas pour faire défiler automatiquement. Au relâchement, la barre d’état indique le nombre et la taille totale sélectionnés.

Glisser un nom sélectionné transfère toute la sélection. Partir d’un nom non sélectionné transfère ce seul élément. Au relâchement dans l’application, le comportement normal est de déplacer sur le même lecteur et de copier entre lecteurs. Ctrl copie. Avec Maj entre lecteurs, la liste copie et les onglets refusent. Les onglets refusent aussi Alt, le bouton droit et Ctrl+Maj.

Visez un nom de dossier pour transférer dedans ou un autre onglet pour viser son dossier. Un survol d’environ 0,7 seconde active cet onglet pour choisir un sous-dossier. Un nom de fichier, les colonnes à droite du nom et les espaces vides désignent le dossier affiché.

Hors de la fenêtre, Windows prend le relais pour copier ou déplacer si la cible le permet. Relâcher pendant la préparation annule. Depuis l’Explorateur Windows, le dossier ou l’onglet en surbrillance reçoit les éléments. Ctrl et Maj agissent comme en interne. Sans touche, la demande de la source prévaut. À défaut, le transfert déplace sur le même lecteur et copie entre lecteurs. Sont refusés les actions interdites par la source, les liens et les cibles modifiées avant le dépôt.

<a name="guide-external-drag-drop"></a>

### Échanger des fichiers avec d’autres applications

Ctrl force la copie. La version Rust prend en charge les déplacements sur un même lecteur. Elle vérifie les sources avant d’accepter un déplacement externe. Attendez que le dépôt soit possible ou copiez puis vérifiez le contenu. Alt ne crée pas de lien.

Une application externe qui effectue seulement une copie peut laisser l’original. Fast Explorer ne supprime pas l’original sur la seule foi d’un avis de résultat. Annulez les changements externes dans l’application qui les a effectués.

**Largeurs.** L’ajustement automatique mesure l’en-tête et les lignes visibles. Faites défiler jusqu’à un nom long avant de double-cliquer sur la séparation. Les colonnes affichées et leur ordre sont communs à tous les onglets. Les largeurs réglées par glissement ou double-clic sont propres à chaque dossier, y compris dans un autre onglet ou après redémarrage. Au besoin, faites défiler horizontalement.

Le nom se réduit jusqu’à 24 DIP et s’élargit temporairement pendant sa modification. Les largeurs conservent leurs décimales pour les 10 000 derniers dossiers consultés. Vérifiez les avertissements en cas de problème de lecture.

Dans le menu de l’en-tête, « Réinitialiser la largeur des colonnes de ce dossier » retire uniquement les largeurs locales. Les largeurs communes WPF s’appliquent alors ou, à défaut, les valeurs suivantes à taille normale du texte, même en mode fractionné. Nom 350, taille 100, type 90, modification 200 et étiquettes 150 DIP. L’état OneDrive prend par défaut 56 DIP pour trois symboles. « Réinitialiser les paramètres des colonnes » rétablit les colonnes initiales et leur ordre dans tous les onglets en préservant les largeurs. L’ordre et la visibilité sont dans `window_settings.json`, les largeurs par dossier dans `folder_column_widths.db` et les données propres à Rust dans `columns-v1.txt`. Si la base est occupée, lectures et écritures sont retentées un nombre limité de fois.

Dans la corbeille, « Emplacement » et « Date de suppression » peuvent aussi être masquées ou déplacées. Les largeurs communes sont lues à l’ouverture. Les largeurs manuelles durent le temps de cet onglet de corbeille.

<a name="guide-views"></a>

## Modes d’affichage

Cliquez avec le bouton gauche ou droit sur les quatre carrés de la barre d’outils. « Détails », « Liste », « Mosaïque », « Grandes icônes », « Icônes moyennes », « Petites icônes » et « Contenu » correspondent respectivement à `/view details`, `/view list`, `/view tiles`, `/view large`, `/view medium`, `/view small` et `/view content`.

« Mosaïque » présente nom, taille et modification sur trois lignes. « Contenu » place un élément par ligne, avec ces informations et l’extension à côté d’une grande icône. Les noms occupent jusqu’à deux lignes. Les dossiers affichent `<DIR>` pour la taille et une extension vide.

Chaque onglet conserve son mode. Avec les icônes ou la mosaïque, ↑/↓ déplacent d’une rangée, ←/→ d’un élément. Le rectangle de sélection est disponible en mode Détails. Même les images sont représentées par les icônes Shell dans la liste.

<a name="guide-grouping"></a>

## Regrouper la liste de fichiers

Ouvrez « Grouper par » via « Mode d'affichage » ou le clic droit dans un espace vide puis choisissez nom, type ou date de modification. Cliquez sur l’en-tête pour replier ou déplier sur place. « Tout sélectionner » vise ce groupe seul. Ctrl+A ignore les éléments repliés. Quitter le mode Détails désactive le regroupement.

Le dossier Windows « Téléchargements » affiche d’abord les modifications les plus récentes. L’actualisation et la restauration d’onglet conservent le tri choisi. En mode Détails, les groupes suivent la date de modification, du plus récent au plus ancien, par exemple « Aujourd'hui », « Hier », « Plus tôt cette semaine » et « La semaine dernière ». Les dossiers ordinaires ne sont pas regroupés par défaut.

<a name="guide-preview"></a>

## Aperçu

« Aperçu » sur la barre d’outils ou Alt+P ouvre l’aperçu à droite de l’onglet courant. Faites glisser la séparation pour régler la largeur. Les codecs Windows lisent la première image, réduite à 800 pixels au plus sur le grand côté. Les SVG jusqu’à 2 Mio sont rendus en image fixe de 800 pixels sur le grand côté par la bibliothèque Rust `resvg`, avec les polices Windows standard. Les liens et images incorporées ne sont pas chargés et les scripts ne sont pas exécutés.

Pour le texte, UTF-8 ainsi qu’UTF-16 et UTF-32 avec BOM sont acceptés. Les fichiers de 10 Mio au plus affichent jusqu’aux 1 000 premières lignes, par pages de 128 Kio maximum. Naviguez avec « ‹ » et « › » en haut. À la fin, continuez à faire défiler pour passer à la page suivante. En début de page, remontez pour atteindre la fin de la précédente. HTML et scripts s’affichent en texte. Changer la sélection annule le traitement précédent. Les éléments signalés par Windows comme disponibles uniquement en ligne sont ignorés.

Le changement de page est indiqué séparément de la limite de lignes. Les informations SVG précisent les fonctions prises en charge et signalent les images éventuellement omises.

<a name="guide-settings"></a>

## Paramètres et guide d’utilisation

Sous « Paramètres » → « À propos de Fast Explorer », consultez et copiez les chemins des JSON partagés et des paramètres Rust. Ils peuvent coïncider dans un profil isolé. Sous le numéro de version, « Historique des versions » résume les nouveautés. Les précautions et instructions détaillées figurent dans [l’historique des versions](../CHANGELOG.fr.md).

« Sauvegarder les fichiers JSON partagés enregistrés » copie tels quels les fichiers `window_settings.json` et `favorites.json` présents, même endommagés, dans un nouveau dossier `backup-…` du répertoire partagé. Les brouillons et bases de données sont exclus. Pour restaurer, fermez les deux versions, y compris WPF en arrière-plan. Gardez les originaux actuels sous d’autres noms et remettez uniquement les fichiers JSON homonymes vérifiés dans le dossier partagé.

En l’absence de préférence, l’interface reprend la langue de Windows ou l’anglais si celle-ci n’est pas prise en charge. « Paramètres » → « Général » → « Langue » propose japonais, anglais, chinois simplifié, espagnol, allemand, français, coréen et hindi. Le choix est enregistré immédiatement. Répondre « Oui » à « Redémarrer maintenant ? » enregistre aussi les modifications d’affichage et relance l’application avec les onglets et les volets. « Non » ou Échap ferme la question. La langue changera au prochain lancement.

Le réglage couvre aussi le guide, l’historique des versions, la gestion des étiquettes, les descriptions des commandes, les erreurs de guillemets et d’arguments, les noms des 20 couleurs, les confirmations de la corbeille et les résultats d’annulation et de transfert. Les noms de commandes, fichiers, chemins et clés de couleurs restent inchangés. Quelques erreurs et résultats restent en japonais. Les polices et le rendu des écritures complexes dépendent du système.

Déplacez la fenêtre des paramètres par l’espace libre en haut, redimensionnez-la par le coin inférieur droit et double-cliquez en haut pour retrouver la taille normale au centre. « Fermer », × et Alt+F4 enregistrent les options d’affichage de toutes les pages ainsi que la taille et la position. Échap ou un clic extérieur abandonne les changements non enregistrés. La page « Étiquettes » permet de créer, modifier et attribuer des étiquettes. Les modifications déjà validées et la langue choisie subsistent après Échap ou un clic extérieur.

La barre de titre, les paramètres, les confirmations internes, les menus contextuels et sous-menus de « Shell extensions » utilisent la même palette. Le mode clair suit la couleur du thème, le mode sombre possède sa palette. Les extensions qui dessinent elles-mêmes leurs entrées, le menu classique de Windows, les propriétés et le sélecteur de fichiers dépendent de leur fournisseur. Les trois couleurs du thème WPF sont lues. Une opacité de 12,5 % par exemple reste intacte à l’enregistrement d’une autre option. Les thèmes de contraste Windows imposent les couleurs système notamment pour le texte et le fond des listes.

Dans « Apparence », utilisez « Parcourir… » ou collez le chemin de l’image de fond, réglez position et opacité et validez avec « Fermer ». Les modes sont « Ajuster à la fenêtre », « Remplir la fenêtre », « Afficher en taille d'origine », « Moitié de la taille » et « Répéter en mosaïque ». Aucune image par défaut. À 0 % elle n’est pas chargée. Retirer l’image conserve le fichier d’origine. L’image gardée en mémoire est réduite à 2 048 pixels au plus sur le grand côté.

Plusieurs fenêtres Rust reçoivent chacune un cadre de couleur distinct. Une seule fenêtre fractionnée ou la présence de WPF seule en parallèle n’active pas les cadres. Désactivez-les sous « Apparence ».

« Fichiers et onglets » présente les formats de date avec exemples, l’orientation des onglets et la position d’insertion des onglets verticaux. « Ordre des dossiers » place les dossiers toujours en tête par défaut. « Utiliser l’ordre de l’Explorateur de fichiers » place les fichiers en tête en ordre décroissant. Une modification du tri seul utilise la liste déjà chargée.

La roue dentée en bas à gauche donne accès notamment à « Apparence », « Fichiers et onglets », « Accueil », « Raccourcis » et « Historique des versions ». Choisir l’une des 20 couleurs partagées avec WPF depuis le mode sombre active le mode clair. Vous pouvez régler le mode système, clair ou sombre, la densité, les lignes horizontales et verticales, l’insertion des onglets verticaux et l’affichage de l’historique Windows. Les réglages communs vont dans `window_settings.json` et ceux propres à Rust dans `preferences-v1.txt`.

Les hauteurs de ligne sont de 20 en mode compact, 24 en mode normal et 30 en mode aéré. Changer la densité réinitialise le zoom temporaire de tous les onglets. Ctrl+0 revient à la valeur de la densité choisie.

<a name="guide-inactive-tabs"></a>

## Actualisation automatique des onglets masqués

Sous « Général », choisissez de toujours actualiser, de suspendre à partir d’un seuil ou de toujours suspendre. Par défaut, l’actualisation des onglets masqués s’arrête à partir de cinq onglets, les deux volets confondus. Le seuil va de 2 à 100. Seuls les dossiers ordinaires sur disques fixes sont concernés. À la reprise, les noms sélectionnés sont vérifiés et les nouvelles lignes ne sont pas sélectionnées. Pour les partages réseau, utilisez F5.

<a name="guide-vertical-tabs"></a>

## Onglets verticaux et historique de sélection

Faites glisser le bord droit des onglets verticaux entre 96 et 320 points comme dans WPF. Un double-clic rétablit 180 points. En lancement normal, largeur et défilement sont mémorisés par volet. Les volets étroits limitent temporairement la largeur au profit des fichiers. Pour les noms longs, la barre horizontale du bas déplace seulement le texte. Les icônes, verrous et boutons de fermeture restent en place.

La commande à gauche de Réduire change l’orientation. Après un clic sur un onglet vertical, ↑/↓ parcourent les en-têtes et onglets visibles. Sur un en-tête, Entrée ou Espace replie ou déplie le groupe. Échap ou Entrée sur un onglet redonne la main à la liste. La fermeture normale conserve l’orientation.

Ctrl+Tab et Ctrl+Maj+Tab ignorent les groupes repliés. Fermer l’onglet actif en fin de groupe active si possible le précédent du même groupe. Le clic droit sous les onglets verticaux propose de restaurer les onglets fermés et « Affichage des onglets ».

Les flèches à droite du nom de l’application parcourent les onglets dans l’ordre de sélection du volet actif. Cet historique contient jusqu’à 100 entrées. Les onglets fermés en sont retirés. Les flèches sous l’adresse concernent les dossiers.

Faites glisser un nom sur un autre onglet pour changer l’ordre. Un double-clic verrouille ou déverrouille dans les deux orientations. Le clic droit permet aussi de dupliquer ou de fermer tous les onglets d’un côté ou les autres onglets.

Approchez du haut ou du bas pendant le glissement pour faire défiler une longue liste verticale. Déposez dans l’espace final pour placer l’onglet après le dernier groupe sans le rejoindre. Survolez un onglet de dossier pour voir son chemin complet et ses étiquettes.

Les onglets verrouillés sont placés en tête et réorganisables entre eux. Un autre emplacement s’ouvre dans un nouvel onglet après chargement réussi. L’original conserve son emplacement et son historique. Déverrouillez avant de fermer, même avec Ctrl+W, clic central, menu contextuel ou fermeture groupée.

Un doublon reprend notamment emplacement, groupe, filtre, tri et défilement. Il débute sans verrou et avec un nouvel historique. Pour rouvrir un onglet précis, faites un clic droit sur « + » ou cliquez sur l’horloge de la barre de titre. Ctrl+Maj+T restaure le dernier fermé.

<a name="guide-tab-groups"></a>

## Groupes d’onglets

Faites un clic droit sur un onglet → « Groupe d’onglets » → « Ajouter à un nouveau groupe… ». Modifiez nom et couleur à tout moment. Prévisualisez l’une des sept couleurs proposées ou une couleur personnalisée. Annuler laisse le groupe avec ses valeurs par défaut. Le menu de l’onglet permet aussi d’intégrer ou de quitter un groupe existant. Cliquez sur l’en-tête pour replier ou déplier, faites un clic droit pour modifier le nom ou la couleur, ajouter un onglet ou dissoudre le groupe sans fermer les onglets.

Faites glisser l’en-tête pour déplacer tout le groupe ou, en mode fractionné, le déposer dans la barre opposée. Le menu de l’en-tête offre aussi « Déplacer vers le volet opposé ». Les verrous sont conservés. Le transfert est impossible tant qu’un onglet du groupe est en cours de chargement.

Les onglets verrouillés passent en tête du groupe. Dans les deux orientations, la session normale conserve noms, couleurs, appartenances et état déplié ou replié.

<a name="guide-sessions"></a>

## Reprendre la dernière session

Avec plusieurs fenêtres, onglets et fractionnement, position de fenêtre, orientation des onglets et ouverture du volet de navigation sont enregistrés séparément. En cas de conflit, « Annuler » permet de reprendre le travail. « Fermer sans enregistrer » conserve les valeurs enregistrées par l’autre fenêtre. Les champs sans conflit peuvent déjà avoir été sauvegardés.

Si la restauration bloque l’écrasement de la session, ouvrez l’avertissement de la barre d’état.

- « Réparer les groupes d’onglets » sauvegarde les paramètres d’origine puis retire uniquement les références à des groupes inexistants.
- « Enregistrer les onglets dans un dossier distinct » écrit les onglets récupérés et leur affichage dans `recovered-tabs-…` sous les paramètres. Copiez le chemin indiqué et, dans une autre fenêtre PowerShell, affectez-le à `$env:FAST_EXPLORER_SETTINGS_DIR` avant de lancer l’application pour vérifier. Les originaux et le prochain lancement normal ne changent pas. Ni les favoris ni la base des étiquettes ne sont dupliqués.

Après un lancement sans argument, la fermeture normale enregistre ordre, emplacements, tris, filtres et taille du texte des onglets, onglet sélectionné, fractionnement et proportions, état de la navigation, position, taille et agrandissement de fenêtre. Consultez le [format de session](interoperability/session-schema.fr.md). Les données d’affichage propres à Rust restent dans `%LOCALAPPDATA%\FastExplorer.Rust\session-v1.txt`. Au lancement normal suivant, les onglets visibles sont prioritaires, les autres se chargent à leur première sélection. Le dossier actif à gauche se charge en parallèle de l’initialisation graphique s’il a une lettre de lecteur et utilise les détails, le tri par nom croissant et aucun filtre.

Une fenêtre ouverte avec un dossier en argument ne restaure ni ne remplace cette session. Les modifications déjà enregistrées dans la session partagée par une autre fenêtre sont conservées. Le redémarrage rétablit largeur d’aperçu, regroupement et défilement dans les limites disponibles. La sélection des fichiers et l’état de chaque groupe de la liste ne sont pas enregistrés.

<a name="guide-cut-paste"></a>

## Couper et coller

Ctrl+V pendant le chargement attend que la destination soit prête. Changer d’onglet, de destination ou de presse-papiers annule le collage en attente. Les éléments collés sont sélectionnés après actualisation sauf si vous avez entre-temps modifié la sélection, commencé à écrire ou changé d’onglet.

Dans un même dossier, les copies successives sont numérotées. Par exemple en japonais, « 報告.txt » donne « 報告 - コピー.txt » puis « 報告 - コピー (2).txt ». Jusqu’à trois noms définitifs s’affichent, même en cas de conflit de dernière minute.

Vous pouvez aussi glisser fichiers et dossiers sur un onglet cible ou vers le volet opposé. En mode Détails, visez le nom du dossier. Un changement de lieu dans l’onglet, un droit d’écriture non vérifié ou un transfert d’un dossier vers lui-même ou un descendant provoque l’arrêt.

Ctrl+X puis Ctrl+V déplace vers un autre dossier du même lecteur. Entre lecteurs, le contenu est copié et l’original conservé. Sur le réseau, le nom du serveur et celui du partage sont comparés. La décision est individuelle, même avec plusieurs sources. Les éléments collés dans leur parent actuel sont ignorés.

Seule une intention de déplacement confirmée vaut coupure. Si copie et déplacement sont demandés simultanément, ou si seules subsistent d’anciennes données privées de coupure, le collage s’arrête. Recommencez la copie ou la coupure dans l’application d’origine.

Les éléments déplacés ne sont plus grisés et un nouveau collage depuis le même presse-papiers les ignore. Les copies, éléments ignorés et dossiers partiellement déplacés peuvent être collés à nouveau. Le suivi des déplacements ne vaut que pour le processus courant. Le contenu du presse-papiers d’une autre application reste intact.

<a name="guide-conflicts"></a>

## Fichiers de même nom à destination

Lors d’un collage, d’un glissement ou d’un rangement rapide, comparez tailles et dates des homonymes juste sous la destination, puis choisissez « Remplacer le fichier », « Ignorer » ou « Renommer et conserver les deux ». Seul « Ignorer » est possible sans comparaison complète. Échap annule tout le transfert. Si les données confirmées ont changé à la reprise, le transfert s’arrête.

Le triangle à gauche affiche les deux chemins. Survolez un chemin relatif pour voir les chemins complets. « Détails » compare chemins avec retour à la ligne, tailles et dates de modification. Tab atteint le bouton, Entrée l’ouvre et Échap revient à la liste en conservant vos choix. La fusion par Windows peut révéler d’autres conflits.

Après collage, les éléments confirmés par Windows sont sélectionnés dans l’ordre affiché et la liste défile jusqu’au premier. Pour « Renommer et conserver les deux », le nom numéroté fait foi. Les éléments ignorés ou masqués par le filtre ne sont pas sélectionnés.

Pour des dossiers homonymes, seuls les niveaux communs sont explorés. La recherche couvre normalement environ 512 éléments ou 150 ms, jusqu’à 4 096 éléments ou 1,2 seconde entre deux lecteurs fixes. Si la limite est atteinte, une comparaison supplémentaire avant le transfert permet une seule nouvelle vérification, jusqu’à environ 16 384 éléments ou 30 secondes. Le transfert ne démarre pas automatiquement. Même si la seconde recherche atteint sa limite, les niveaux vérifiés acceptent des décisions individuelles. Après confirmation, Windows fusionne les dossiers restant à examiner. **L’historique de l’application ne permet pas d’annuler ces fusions Windows.**

Même pour des dossiers vides, les données présentes à destination sont conservées. Un lien dont la sûreté ne peut pas être établie arrête la fusion. Si le propriétaire ou les droits de la source ne peuvent pas être reproduits, une fusion interne laisse les dossiers sources vides en place. Une fusion déléguée à Windows arrête alors le déplacement. Windows peut redemander confirmation pour un remplacement.

La barre d’état indique préparation, transfert puis enregistrement de l’historique des copies. Les pourcentages sont estimés par unité de traitement signalée par Windows. « Annuler » arrête dès que possible et laisse en place les éléments déjà transférés. Si l’élément source ou son parent ne peut pas être revérifié juste avant le transfert, son chemin apparaît. Les erreurs internes aux dossiers sont comptées séparément des éléments sélectionnés en échec. Tant que l’erreur est visible, « Détails » affiche les 128 premiers avis individuels de Windows, le nombre restant et séparément les éléments arrêtés avant envoi. Ces détails ne sont pas enregistrés sur disque. Les copies non vérifiées sont exclues de Ctrl+Z.

Une fusion par déplacement conserve le dossier source si des éléments ont été ignorés ou ajoutés. La fusion interne s’arrête si le dossier lui-même possède des flux nommés ou si leur état est inconnu. Ctrl+Z peut ramener les descendants consignés même aux niveaux sans conflit. Seuls les dossiers sources vides dont les droits sont restaurables sont retirés.

<a name="guide-permanent-delete"></a>

## Suppression définitive

Dans la liste, **Maj+Suppr** affiche le nom du fichier ou dossier ou le nombre d’éléments. « Oui » supprime sans passer par la corbeille. **Ctrl+Z ne permet pas de revenir en arrière.** Suppr seul place dans la corbeille.

« Non » est présélectionné. Entrée sans autre action, Échap, Alt+F4 ou un clic extérieur annule. La suppression définitive ne démarre pas pendant un changement de nom ou la saisie d’un filtre.

Supprimer un dossier supprime aussi son contenu. Pour les liens symboliques et les jonctions, seul le lien est supprimé. Si l’élément ou son parent a été remplacé pendant la confirmation, cet élément est épargné. Un échec partiel dû aux verrous ou aux droits ne restaure pas les éléments déjà supprimés. Réussites et échecs sont comptés par élément sélectionné.

<a name="guide-history"></a>

## Annuler et rétablir

Chaque fenêtre garde jusqu’à 50 opérations communes aux deux volets. Cela couvre création, copie, changement de nom, mise à la corbeille et déplacement sur le même volume, y compris avec numérotation automatique. Les actions terminées de l’autre côté pendant Ctrl+Z ou Ctrl+Y sont ajoutées ensuite. Le redémarrage efface cet historique. Dans un champ comme celui de renommage, Ctrl+Z modifie le texte.

**Création.** Annulez d’abord le changement de nom effectué juste après création, puis de nouveau avec Ctrl+Z la création du dossier ou du fichier texte vide. Cela vaut aussi pour `/mkdir` et `/touch`. Une écriture dans le fichier, un dossier non vide ou un flux nommé empêchent l’annulation. Ctrl+Y recrée l’élément si son nom est libre, puis permet de rétablir le changement de nom.

**Copies.** Les nouvelles copies, y compris « Renommer et conserver les deux » et les autres noms via `/copy`, sont enregistrées dans un dossier temporaire de destination avant mise à disposition. Ctrl+Z vérifie identifiant de fichier, attributs et SHA-256 du contenu et des flux nommés. Une addition, une modification ou un seul élément verrouillé invérifiable empêche toute suppression de ce dossier. Ctrl+Y vérifie contenu et structure à la source et ne recopie que si le nom initial de destination est libre. Les étiquettes de la source ne suivent pas.

- La limite habituelle par opération est de 4 096 éléments, flux nommés compris, et 256 Mio au total. Si l’estimation dépasse ce seuil ou reste incomplète, vous pouvez étendre l’historique pour cette fois à 16 384 éléments et 1 Gio. Cela vaut aussi pour un dossier unique, descendants compris. Relire les données à destination prend du temps.
- Sur lecteur fixe, une estimation préalable du nombre et de la taille des descendants prend environ 150 ms. Une estimation incomplète (réseau, hors connexion, liens) est distinguée d’un dépassement avéré. Si un élément dépasse à lui seul la limite étendue, un avis remplace l’option.
- Les éléments en lecture seule, liens, éléments invérifiables ou trop volumineux peuvent être copiés sans historique. Vous verrez les nombres enregistrés et exclus et jusqu’à trois chemins exclus. **Sans nouvel enregistrement, Ctrl+Z vise l’action précédente consignée.** Les remplacements et fusions déléguées à Windows sont exclus. Si des données non validées restent dans le dossier temporaire, son chemin est indiqué.

**Corbeille.** La cible et son parent sont vérifiés avant transfert. Un échange après ouverture de la confirmation arrête l’opération. Même en cas d’échec partiel, les réussites confirmées par Windows avec identifiant de destination sont consignées. Ctrl+Z vérifie le même élément dans la corbeille et le restaure seulement si son nom d’origine est libre. Un résultat tardif est revérifié sans répéter la restauration. Ctrl+Y vérifie à nouveau identifiant, attributs et parent.

**Précautions.** L’identifiant, les dates de création et de modification, la taille et les attributs sont comparés. Aucun autre élément à l’emplacement d’origine n’est écrasé. Un remplacement de dossier entre la racine et le parent provoque l’arrêt. Liens, remplacements et éléments dont l’identité avant et après n’est pas établie sont exclus de l’historique. Après annulation partielle, seules les réussites peuvent être rétablies. Les éléments revenus dans la liste de l’onglet concerné sont sélectionnés.

Si Rust a retiré des parents vides pendant une fusion, l’annulation les recrée depuis le haut avec leur date de création. Un nom de parent occupé empêche le retour de ses descendants. Les parents possédant des autorisations spécifiques ou sans héritage sont conservés sur place. Les enfants ne reviennent que si propriétaire, groupe et droits correspondent aux originaux. Les droits ne sont pas réécrits.

<a name="guide-recycle-bin"></a>

## Corbeille

La « Corbeille » de l’accès rapide s’ouvre dans l’onglet courant. Une épingle WPF la rend aussi disponible dans le menu latéral. Le clic central l’ouvre dans un nouvel onglet. Précédent et Suivant fonctionnent, remonter ouvre l’accueil.

Les suppressions les plus récentes apparaissent en premier, avec la priorité aux dossiers selon le réglage. Cliquez sur « Nom », « Emplacement », « Date de suppression », « Taille », « Type » ou « Dernière modification » pour trier en gardant la sélection. Un autre clic inverse le sens. La date de suppression remplace une date de modification indisponible. Le clic droit en dehors des lignes et des barres de défilement propose « Actualiser ».

- ↑/↓, Page précédente/suivante et Début/Fin déplacent la sélection. Maintenez Maj pour sélectionner une plage.
- Tapez le début d’un nom pour y accéder dans l’ordre affiché. Répétez une lettre pour passer au suivant.
- Ctrl+clic, Maj+clic et Ctrl+A permettent la sélection multiple. Faites glisser depuis une autre colonne que le nom ou un espace vide pour tracer un rectangle. Ctrl ajoute à la sélection. Échap annule le glissement ou, sinon, désélectionne.

Faites glisser les noms vers l’Explorateur Windows, par exemple. Tous les éléments doivent être confirmés encore présents dans la corbeille. Relâcher le bouton ou changer la sélection pendant cette préparation annule le geste.

Entrée ouvre la confirmation de restauration. Les boutons et le menu proposent restauration et suppression définitive avec confirmation. **Dans la corbeille, Suppr et Maj+Suppr demandent tous deux une suppression définitive. « Oui » supprime irréversiblement sans autre confirmation.** « Non » est présélectionné et Échap ferme uniquement la question.

Après confirmation, les identifiants Shell doivent être uniques et toutes les informations correspondre avant la demande à Windows. Si une autre application a restauré ou supprimé des entrées, actualisez et sélectionnez à nouveau celles qui restent. Un homonyme à destination laisse l’élément dans la corbeille sans écrasement. Pour plusieurs retours au même chemin, seul le premier dans l’ordre de traitement est restauré. Résolvez le conflit avant de réessayer.

Le résultat indique le nombre d’éléments restaurés ou définitivement supprimés. Si l’identité du fichier restauré n’a pu être vérifiée, contrôlez le lieu d’origine avant de réessayer. Après relecture, les éléments restants sont resélectionnés et le premier est rendu visible. Si elle échoue, la sélection reste en place et les deux opérations sont désactivées jusqu’à actualisation réussie. Les éléments aux détails illisibles sont comptés et exclus. La corbeille visible s’actualise au retour dans l’application et après les changements d’un autre volet ou onglet. Une opération ou confirmation en cours est d’abord menée à terme.

<a name="guide-touchpad"></a>

## Parcourir l’historique au pavé tactile

À partir de Windows 11 24H2, activez si besoin le balayage à deux doigts sous « Général ». Il est désactivé par défaut. Placez le pointeur sur la liste et balayez le pavé tactile de précision vers la droite pour revenir, vers la gauche pour avancer. Levez les doigts quand la flèche est en surbrillance ou inversez le geste pour annuler. La saisie de texte et les boîtes de dialogue bloquent le geste.

Vérifiez l’inscription sur une machine compatible avec `cargo test --release --bin FastExplorer register_and_release_touchpad -- --ignored`. L’application utilise [l’inscription aux entrées](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/registertouchpadcapable) et [la lecture de la position des contacts](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/getpointertouchpadinfo) de Microsoft. Ailleurs, le traitement habituel reste actif.

<a name="guide-exit"></a>

## Fermer la fenêtre et quitter

Le bouton de fermeture de la fenêtre principale ou Alt+F4 enregistre la session puis quitte la fenêtre Rust concernée. Attendez la fin des opérations de fichiers et des confirmations d’enregistrement. Les autres fenêtres restent ouvertes. Le lancement suivant crée un nouveau processus.

Le redémarrage rapide concerne uniquement WPF. Rust ne propose aucun interrupteur de maintien en arrière-plan et ne modifie ni n’ajoute le champ partagé `KeepRunningInBackground`. Avant une mise à jour, quittez complètement toute ancienne version Rust encore dans la zone de notification via son menu.

<a name="guide-home"></a>

## Accueil et historique

L’accueil réunit « Accès rapide », « PC », « Emplacements réseau » et « Fichiers récents ». Cliquez sur un en-tête pour le replier, sur un élément pour l’ouvrir ou avec le bouton central sur un dossier pour un nouvel onglet. « Dossier personnel » ouvre le profil. L’accès rapide commence par les dossiers standard favoris et la corbeille, puis présente les autres épingles et les dossiers récents sans doublon.

« PC » affiche des barres de capacité pour les lecteurs fixes dont la taille est connue. Les supports amovibles et disques RAM suivent si leur capacité est obtenue rapidement après affichage. « Emplacements réseau » regroupe les lecteurs mappés et « Réseau ». « Masquer sur la page d’accueil » dissimule la section. Réactivez-la dans « Paramètres » → « Accueil ».

« Réseau » répartit les ordinateurs, scanneurs, imprimantes, autres appareils et appareils multifonctions détectés par Windows en groupes repliables. Ouvrir un appareil lance l’action Windows associée en conservant l’onglet. Saisissez `\\サーバー名` dans la barre d’adresse en remplaçant le nom par celui du serveur pour voir ses partages. Un clic droit sur appareil, PC ou partage offre « Ouvrir » et « Copier le chemin complet ». Sur une zone vide, choisissez « Actualiser ».

Les listes d’appareils, ordinateurs et partages sont réutilisées 15 secondes. F5 relance la recherche. Deux recherches simultanées au plus sont possibles. Les onglets au même endroit partagent les résultats. Après 45 secondes, les résultats partiels apparaissent avec un avertissement. Une actualisation interrompue garde aussi les éléments précédents. Réessayez avec F5. Le délai dans un partage est aussi de 45 secondes. Un échec de connexion conserve la liste antérieure et l’historique. Les résultats tardifs de Windows ne remplacent pas l’affichage.

Sous « Paramètres » → « Accueil » → « Accès rapide », choisissez de garder 1 à 10 dossiers récents, 10 par défaut. Les plus utilisés précèdent les autres. À égalité, l’ouverture la plus récente prime. Si l’ancien historique WPF ne contient que les chemins, le comptage commence à la prochaine ouverture en conservant l’ordre précédent. Les dossiers inaccessibles restent dans l’historique et disparaissent provisoirement des propositions. Après reconnexion, rouvrez l’accueil ou appuyez sur F5.

Les fichiers récents combinent jusqu’à dix entrées de l’application et de l’accès rapide Windows. « Gérer l’historique » efface uniquement l’historique de l’application sans modifier celui de Windows ni les fichiers.

La flèche près d’un lecteur charge ses sous-dossiers directs. Le dernier onglet reste visible jusqu’à la fermeture de la fenêtre.

[Haut de page](#guide-top) · [README](../README.fr.md)
