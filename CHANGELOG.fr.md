# Historique des versions de Fast Explorer

<p align="center">
  <a href="CHANGELOG.md">日本語</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.en.md">English</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.es.md">Español</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="CHANGELOG.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.hi.md">हिन्दी</a>
</p>

[README](README.fr.md) · [Guide d’utilisation](docs/guide.fr.md) · [Avancement du portage depuis WPF](docs/feature-matrix.fr.md)

Voici les principaux changements de la version Rust, du plus récent au plus ancien. Les dates correspondent aux étapes du développement.

## 0.4.0 — 2027-01-01

### Avant d’essayer la préversion

- Cette version est destinée aux tests. Sauvegardez vos paramètres et utilisez des copies de vos fichiers importants.
- Si vous partagez les paramètres avec la version WPF publiée, quittez-la avant de lancer cette version, même si elle fonctionne en arrière-plan.

Par défaut, les versions Rust et WPF partagent leurs paramètres. Quittez les deux applications, puis copiez ailleurs les dossiers complets contenant les paramètres et les bases de données partagés (en général `%LOCALAPPDATA%\FastExplorer`) et les paramètres propres à la version Rust (en général `%LOCALAPPDATA%\FastExplorer.Rust`). La version du Microsoft Store peut utiliser un autre emplacement. Aucune migration automatique n’est effectuée.

Pour essayer la version téléchargée avec un profil distinct, ouvrez PowerShell dans le dossier de l’exécutable et lancez les commandes suivantes. Les opérations sur les fichiers s’appliquent toujours aux fichiers réels.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

Une fois la fenêtre PowerShell fermée, les prochains démarrages reprendront le chemin habituel.

### Onglets et paramètres

- La version Rust s’arrête à la fermeture de la fenêtre. Le paramètre d’exécution en arrière-plan de la version WPF reste inchangé.
- Les onglets se restaurent plus vite au démarrage. Les deux volets restaurent aussi les onglets des étiquettes dont le nom est en japonais.
- Faites glisser un onglet vers une autre fenêtre pour le déplacer. Vous pouvez rouvrir les onglets fermés dans leur volet d’origine.

### Opérations sur les fichiers

- Vous pouvez suivre et annuler une copie ou un déplacement en cours. Quand une autre application déplace un fichier, Fast Explorer ne tente plus de le supprimer à nouveau à son emplacement d’origine.
- Vous pouvez extraire plusieurs archives ZIP et 7z à la fois et vérifier les fichiers du même nom avant de les remplacer.
- Dans la Corbeille, vous pouvez vérifier l’emplacement d’origine, la date et l’heure de suppression et restaurer les éléments sélectionnés.
- Vous pouvez trier les éléments par la colonne Étiquettes et en sélectionner plusieurs dans les résultats de recherche par étiquette.

### Améliorations et correctifs

- La navigation avec le bouton Avancer de la souris et la touche Retour arrière a été corrigée. Cliquez hors du champ de saisie pour annuler un changement de nom.
- Les icônes d’état OneDrive ont désormais la même taille et la même position, que l’élément soit partagé ou non.
- Le dépôt dans un autre onglet ou volet fonctionne désormais même si le chemin contient à la fois des barres obliques et des barres obliques inverses.

### Limitations connues

- Les éléments glissés depuis un autre lecteur vers la liste des fichiers de la version Rust sont copiés même si vous maintenez la touche Maj enfoncée. La création de raccourcis par glissement avec Alt n’est pas prise en charge.
- Si la notification de déplacement est refusée, le déplacement depuis la version WPF est annulé. Maintenez Ctrl enfoncé pendant le glissement pour copier les éléments.
- Si vous faites glisser de nombreux éléments, attendez que la destination s’affiche avant de relâcher le bouton de la souris. En cas d’annulation, les éléments déjà transférés restent à destination.
- Si vous dissociez les onglets d’un groupe au milieu de la liste et enregistrez plusieurs fois, des attributs supplémentaires non reconnus par la version Rust risquent de passer à un autre groupe.

Les tests se poursuivent avec la synchronisation OneDrive en conditions réelles, les périphériques réseau et l’utilisation quotidienne sur la durée. [Résultats des tests de glisser-déposer entre applications](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/blob/v0.4.0_%282027-01-01%29/docs/port-audit/explorer-drag-drop-verification-ja.md)

## 0.3.1 — 2026-12-28

### Onglets et paramètres

- Les autres onglets et les volets s’ouvrent à nouveau même si un groupe d’onglets enregistré par la version WPF est incohérent.
- Cliquez sur l’icône d’avertissement de la barre d’état pour voir les éléments qui n’ont pas pu être restaurés.
- Si la session n’a pas pu être entièrement restaurée, les modifications des onglets ne sont pas enregistrées à la fermeture afin de protéger les données d’origine.
- Les fichiers JSON de paramètres et de favoris encodés en UTF-16 avec une marque d’ordre des octets (BOM) sont désormais pris en charge.

### Améliorations et correctifs

- Lors de la restauration d’une vue scindée avec des onglets verticaux, les onglets du volet droit ne s’affichent plus à l’horizontale.
- La colonne État de OneDrive suit désormais la colonne Nom par défaut. L’ordre enregistré des colonnes est conservé.
- Le contour et le dégradé de l’icône de l’application ont été ajustés pour mieux distinguer le dossier sur une barre des tâches sombre.

## 0.3.0 — 2026-12-28

### Opérations sur les fichiers

- Utilisez Shift+Delete pour supprimer définitivement des fichiers ou des dossiers. « Non » est sélectionné par défaut.
- La suppression définitive est irréversible. Appuyez sur Delete pour placer les éléments dans la corbeille.
- Le graphique de vitesse de compression et d’extraction utilise un dégradé de la couleur du thème. La vitesse la plus récente apparaît à droite.

[Éléments concernés par la suppression définitive et précautions à prendre](docs/guide.fr.md#guide-permanent-delete)

### Onglets et paramètres

- Faites glisser le bord du menu latéral ouvert pour régler sa largeur. Elle est conservée au prochain démarrage.
- « Fermer », × et Alt+F4 enregistrent les paramètres de toutes les pages. Échap ou un clic hors de la fenêtre annule les changements non enregistrés.
- La langue choisie est enregistrée immédiatement. Vous pouvez redémarrer aussitôt en conservant vos onglets et la vue fractionnée.

### Améliorations et correctifs

- La colonne « État » apparaît uniquement dans les dossiers synchronisés avec OneDrive et leurs sous-dossiers.
- Vous pouvez élargir le volet des onglets verticaux dès le premier glissement. L’espace le long du séparateur de la liste a été supprimé.
- Correction du décalage du texte dans le filtre et du scintillement des paramètres lors du retour à la langue précédente.
- Faire glisser la souris dans les paramètres ou une boîte de dialogue ne modifie plus la sélection de fichiers ni la largeur des volets en arrière-plan.
- Correction de l’aperçu vide dans la zone de notification et de la réapparition momentanée de la fenêtre principale à la fermeture.

## 0.2.0 — 2026-12-27

### Partage des paramètres avec la version WPF

- Au démarrage normal, les paramètres, favoris, onglets, étiquettes et largeurs de colonnes sont partagés avec la version WPF.
- Si la version WPF ne gère pas les écritures simultanées, ne lancez pas les deux versions en même temps avec les mêmes paramètres.

Au premier démarrage, [utilisez un profil de test](README.fr.md#try-it). [Données partagées et précautions pour utiliser les deux versions](docs/interoperability/README.fr.md)

### Onglets et paramètres

- Ajout des onglets verticaux et horizontaux, des groupes, des deux volets et de la restauration de session.
- Les flèches de la barre de titre parcourent les onglets de chaque volet. L’horloge rouvre les onglets fermés.
- Les paramètres et menus contextuels suivent le thème. Gérez les étiquettes dans les paramètres.
- Choisissez parmi 8 langues et 20 couleurs de thème. Réglez la position et l’opacité de l’image de fond.

### Commandes de la liste

- Appuyez sur F2 pour renommer un fichier sur place. Chaque onglet conserve son filtre.
- Ajout de la sélection rectangulaire, de la recherche par préfixe, du zoom et des largeurs de colonnes par dossier.
- Alt+P affiche un aperçu des images et du texte. Les badges Git et l’état de synchronisation OneDrive sont également disponibles.

Les indicateurs Git reposent sur les [extensions du Shell Windows](docs/guide.fr.md#guide-overlays).

### Opérations sur les fichiers

- Ctrl+Z annule et Ctrl+Y rétablit les opérations enregistrées de création, copie, renommage et déplacement sur un même lecteur ou vers la corbeille.
- Pour les fichiers de même nom, comparez la taille et la date, puis choisissez de remplacer, d’ignorer ou de conserver les deux.
- Créez et extrayez des archives ZIP et 7z. Vous pouvez définir un mot de passe et la taille des parties.

Dans la version 0.2.0, chaque volet conservait jusqu’à 32 opérations. Dans la version 0.4.0, les deux volets partagent un historique de 50 opérations au maximum par fenêtre. L’écrasement d’un fichier et la suppression définitive sont irréversibles. [Opérations enregistrées](docs/guide.fr.md#guide-history) · [Compression et extraction](docs/guide.fr.md#guide-archives)

### Améliorations et correctifs

- Au démarrage, l’onglet sélectionné se charge en premier et la fenêtre scintille moins à l’ouverture.
- Le texte ne se décale plus lors de la modification du chemin et les boutons radio ne sont plus coupés à gauche dans les paramètres.
- L’icône de l’application est désormais un dossier bleu. La version figure aussi dans les propriétés de l’exécutable.

Le 23 décembre, nous avons migré l’interface vers egui et eframe. Le 26 décembre, nous avons étendu les options de sélection et de réglage de la largeur des colonnes. [Mesures sur un dossier de 100 000 éléments](docs/performance.fr.md#100k)

## 0.1.0 — 2026-11-29

### Premier prototype Rust

- Navigation par fil d’Ariane et double-clic sur un espace vide pour remonter d’un dossier.

Le premier prototype utilisait Windows Reactor et WinUI 3 pour tester la navigation dans les dossiers et l’affichage des fichiers. [Étude du premier prototype](docs/reactor-limitations.fr.md)
