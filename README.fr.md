<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

<p align="center">
  <img src="docs/readme/fr/cover.jpg" width="100%" alt="Fast Explorer — Gestionnaire de fichiers en Rust pour Windows 11">
</p>

<p align="center">
  <strong>Regroupez vos dossiers habituels dans des onglets et affichez côte à côte la source et la destination de vos copies.</strong><br>
  Fast Explorer est un gestionnaire de fichiers pour Windows 11 en cours de développement en Rust.
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="Licence MIT"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>Télécharger ou compiler</strong></a> ·
  <a href="docs/guide.fr.md">Guide d’utilisation</a> ·
  <a href="CHANGELOG.fr.md">Historique des versions</a> ·
  <a href="docs/performance.fr.md">Performances</a> ·
  <a href="docs/feature-matrix.fr.md">Avancement du portage depuis WPF</a>
</p>

> [!IMPORTANT]
> **Si vous utilisez la version WPF**, sachez qu’au démarrage normal, les deux versions partagent les paramètres, les favoris, les onglets, les étiquettes et les largeurs de colonnes. La version WPF publiée ne gère pas encore les conflits d’écriture simultanée. Quittez complètement la version WPF, même si elle est en veille en arrière-plan, et faites une copie de sauvegarde de vos paramètres. Pour vos premiers essais, [utilisez un profil de test](#try-it).

La spécification des données partagées et les rapports d’audit détaillés sont en japonais.

## Regroupez les onglets par projet

Vous pouvez, par exemple, ranger les dossiers de chaque lieu photographié dans « Voyage à Shinshu » et ceux de la retouche et de l’envoi à l’imprimeur dans « Album d’automne ». Faites un clic droit sur un onglet pour attribuer un nom et une couleur au groupe. Cliquez ensuite sur son en-tête pour replier tout le groupe.

<img src="docs/readme/fr/tabs.jpg" width="100%" alt="Fast Explorer en thème clair avec deux groupes d’onglets verticaux, bleu et orange, à côté des photos de Kamikochi">

Les flèches de la barre de titre permettent de revenir aux onglets précédents dans l’ordre de consultation. Avec <kbd>Ctrl</kbd> + <kbd>Maj</kbd> + <kbd>T</kbd>, vous pouvez rouvrir un onglet fermé et retrouver son filtre et sa position de défilement. [Utiliser les onglets](docs/guide.fr.md#guide-vertical-tabs)

## Affichez deux dossiers côte à côte

Gardez la liste des photos à gauche pendant que vous cherchez à droite le dossier où déposer les fichiers de l’album. Chaque volet dispose de ses propres onglets, de son historique de navigation et de sa sélection.

<img src="docs/readme/fr/split.jpg" width="100%" alt="Fast Explorer en thème sombre avec deux volets. À gauche, les photos de Kamikochi. À droite, les fichiers de production de l’album.">

Activez ou désactivez l’affichage à deux volets avec le bouton de la barre d’outils. Lorsque vous faites glisser un fichier dans l’autre volet, maintenez <kbd>Ctrl</kbd> pour le copier ou <kbd>Maj</kbd> pour le déplacer sur le même lecteur. Si vous le déposez dans la liste des fichiers de la version Rust depuis un autre lecteur, il sera copié même avec <kbd>Maj</kbd>. [Affichage à deux volets et fenêtres séparées](docs/guide.fr.md#guide-split-view)

## Essayez les raccourcis clavier

| Action | Marche à suivre |
| --- | --- |
| Afficher uniquement les photos JPG | Appuyez sur <kbd>Ctrl</kbd> + <kbd>F</kbd> et saisissez `*.jpg`. Appuyez sur <kbd>Échap</kbd> pour effacer le filtre. |
| Afficher un aperçu d’une image ou d’un fichier texte | Ouvrez l’aperçu avec <kbd>Alt</kbd> + <kbd>P</kbd>, puis parcourez les fichiers avec <kbd>↑</kbd> et <kbd>↓</kbd>. |
| Classer des fichiers dans vos dossiers habituels | Sélectionnez un élément et appuyez deux fois sur <kbd>Espace</kbd>. Choisissez la destination et appuyez sur <kbd>Entrée</kbd>. |
| Renommer un fichier en conservant son extension | Appuyez sur <kbd>F2</kbd> pour modifier le nom sur place. Validez avec <kbd>Entrée</kbd> ou annulez avec <kbd>Échap</kbd>. |
| Extraire une archive ZIP ou 7z | Appuyez sur <kbd>Ctrl</kbd> + <kbd>E</kbd> pour choisir la destination ou sur <kbd>Ctrl</kbd> + <kbd>Maj</kbd> + <kbd>E</kbd> pour l’extraction intelligente. |
| Trier uniquement le volet droit par date de modification | En affichage à deux volets, exécutez `/R sort date`. Pour afficher la liste des commandes, tapez `/help`. |

[Tous les raccourcis](docs/guide.fr.md#guide-shortcuts) · [Étiquettes de couleur](docs/guide.fr.md#guide-tags) · [État Git](docs/guide.fr.md#guide-overlays) · [Annuler et rétablir](docs/guide.fr.md#guide-history) · [Thèmes et images d’arrière-plan](docs/guide.fr.md#guide-settings)

<a id="benchmarks"></a>

## Ouvrir un dossier de 100 000 éléments

Fast Explorer énumère et trie les fichiers en arrière-plan et ne dessine que les lignes visibles à l’écran. Pour mesurer les performances, nous avons restauré une session dans laquelle un dossier de 100 000 éléments était ouvert.

<table align="center">
  <tr>
    <th>Énumération des fichiers</th>
    <th>Tri</th>
    <th>De la demande de lancement à la journalisation du rendu</th>
    <th>Lignes prises en compte au premier rendu</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 lignes</strong> sur 100 000 éléments</td>
  </tr>
</table>

Les essais ont été réalisés sous Windows 11 x64 avec une compilation Release de la version Rust `2ff73ad`, un seul onglet en mode Détails et les icônes du Shell activées. Les durées indiquées sont les médianes de cinq démarrages à chaud. L’entrée du journal est créée dès que les commandes de rendu sont prêtes. La mesure exclut le délai supplémentaire avant que l’interface s’affiche à l’écran ou que vous puissiez interagir avec elle.

La quantité médiane de mémoire physique utilisée par le processus principal (jeu de travail) était de **151,4 Mio**. La comparaison avec la dernière version WPF dans les mêmes conditions reste à finaliser. [Conditions, résultats complets et procédure de reproduction](docs/performance.fr.md#100k) · [Mesures avant et après le partage des paramètres](docs/performance.fr.md#shared-settings)

<a id="try-it"></a>

## Essayer Fast Explorer

### [v0.4.0 Préversion](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

Téléchargez `FastExplorer.exe`, ouvrez une nouvelle fenêtre PowerShell dans le dossier de téléchargement et exécutez les commandes ci-dessous. Les paramètres de test sont enregistrés séparément. Les opérations s’appliquent aux fichiers réels, pensez donc à utiliser des copies. Fermez cette fenêtre PowerShell après le test.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### Environnement de développement

- Windows 11 x64 et un pilote graphique compatible avec OpenGL.
- Visual Studio Build Tools avec la charge de travail « Développement Desktop en C++ », les outils MSVC x64 et le SDK Windows.
- rustup et [Rust 1.100.1](rust-toolchain.toml).
- PowerShell 7 pour les étapes suivantes et les scripts de mesure.

### Compilation et premier lancement

Exécutez ces commandes à la racine du dépôt. Elles créent un dossier de paramètres distinct et un dossier de travail vide dans `measurements`. Le [lanceur de développement](scripts/Start-Interop.ps1) ouvre ensuite la version Rust dans une nouvelle fenêtre.

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "Échec de la compilation" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Pour redémarrer avec les mêmes paramètres, exécutez à nouveau la dernière ligne dans la même session PowerShell. Même avec un profil distinct, les modifications apportées aux fichiers ouverts depuis l’application affectent les originaux. [Avant d’utiliser les deux versions en parallèle](docs/interoperability/README.md)

<details>
<summary><strong>Exécuter l’application sur une nouvelle installation de Windows 11</strong></summary>

Copiez `target\release\FastExplorer.exe` sur un PC équipé d’un pilote graphique compatible avec OpenGL. Vous n’avez pas besoin d’y installer Windows App Runtime, .NET ou Rust.

Si vous double-cliquez sur l’exécutable, l’application lit et écrit les données partagées dans `%LOCALAPPDATA%\FastExplorer`. Pour choisir le dossier à ouvrir au démarrage, exécutez `& .\FastExplorer.exe 'C:\Travail'` dans PowerShell.

L’application privilégie Segoe UI pour les lettres latines et les chiffres et Yu Gothic UI pour le japonais. Si aucune police japonaise n’est installée, ajoutez-en une dans les paramètres de langue de Windows. Si Yu Gothic UI est introuvable, l’application recherche Meiryo UI, puis MS UI Gothic. Les émojis s’affichent en monochrome.

</details>

<details>
<summary><strong>Contrôles de qualité et compilation pour une cible précise</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

Si vous indiquez la cible, le fichier généré se trouve dans `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`. Les scripts fournis utilisent `target\release\FastExplorer.exe`, généré lorsque vous omettez la cible.

</details>

## Le projet

[Procédure de publication](docs/release.md) · [Script PowerShell de publication](scripts/Publish-Release.ps1)

Nous portons [la version WPF de Fast Explorer](https://github.com/Koichi-Kobayashi/FastExplorer) vers Rust en conservant les habitudes de navigation de la version d’origine. L’interface utilise le rendu OpenGL d’[egui](https://docs.rs/egui/0.38.1/egui/) et d’[eframe](https://docs.rs/eframe/0.38.1/eframe/). Les opérations sur les fichiers et les menus contextuels s’intègrent au Shell Windows.

[Architecture et feuille de route](docs/architecture.md) · [Liste des fonctionnalités](docs/feature-matrix.fr.md) · [Spécification des données partagées](docs/interoperability/README.md) · [Étude de l’ancienne version sous Windows Reactor](docs/reactor-limitations.md)

[Licence MIT](LICENSE)
