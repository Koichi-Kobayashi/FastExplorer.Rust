# Mesures de performances

<p align="center">
  <a href="performance.md">日本語</a> &nbsp;·&nbsp;
  <a href="performance.en.md">English</a> &nbsp;·&nbsp;
  <a href="performance.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="performance.es.md">Español</a> &nbsp;·&nbsp;
  <a href="performance.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="performance.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="performance.hi.md">हिन्दी</a>
</p>

[README](../README.fr.md) · [Guide d’utilisation](guide.fr.md) · [Historique des versions](../CHANGELOG.fr.md) · [Avancement du portage depuis WPF](feature-matrix.fr.md)

[Restauration des onglets](#restore-tabs) · [Historique des copies](#copy-history) · [100 000 éléments](#100k) · [Ancienne version Windows Reactor](#reactor) · [Mesures après audit](#after-audit)

[Mesures avant et après le partage des paramètres](#shared-settings) Dans les mesures, le point sépare les décimales et la virgule les milliers.

## 2026-12-31 – Restauration du tri, du filtre et de la position de la fenêtre

Pour la version précédente `21457bc` et la nouvelle version Release, chaque dossier contenait uniquement l’exécutable. Même PC et mêmes 23 onglets que pour le redémarrage après fermeture complète ci-dessous. Profil distinct par essai, un essai préliminaire exclu par condition et version, ordre alterné et attente de la fin du processus précédent. Cache système conservé. Avec 6 mesures internes, P95 correspond au maximum.

### Démarrage normal et première mise en page

Sans instrumentation, le chronomètre externe allait de la demande de lancement à la visibilité de la fenêtre à sa taille enregistrée, après levée du masquage DWM. Médianes des 10 premières paires avant et après modification, 757.73 et 786.90 ms. Pour 12 autres paires en inversant la version lancée en premier, 759.57 et 731.54 ms.

| Démarrage normal (22 essais par version) | Médiane (ms) | P95 (ms) | Maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Avant | 759.57 | 901.21 | 910.16 | 143.50 | 141.63 |
| Après | 754.22 | 870.57 | 890.29 | 142.81 | 141.65 |

La nouvelle version a gagné dans 13 paires sur 22. L’écart médian d’environ 5 ms est trop faible au regard de la dispersion pour conclure à un gain perceptible. P95 est la 21ᵉ valeur croissante. La mémoire est la médiane environ 650 ms après détection de l’affichage. Réactivité réelle et lancement juste après redémarrage du système non mesurés.

En mode normal, la fenêtre masquée reprend sa position et sa taille, puis eframe l’affiche après le premier rendu. Aucun changement pour la maximisation ni pour les paramètres reçus plus tard. Après fermeture et redémarrage, le rectangle initial et l’onglet actif ont été vérifiés dans les deux modes.

Deux séries de 6 démarrages instrumentés, l’une en mode Détails standard, l’autre avec `Sample1*` à gauche par date de modification décroissante et `Sample2*` à droite par taille décroissante. À partir de `Sample1.txt`, 1,000 fichiers à gauche et 100 à droite. Les deux listes devaient être entièrement chargées et avoir des lignes à rendre dès la première mise en page. Le temps inclut la détection externe des deux publications et de la levée du masquage dans le journal.

| Condition | Avant, médiane / maximum (ms) | Après, médiane / maximum (ms) | Deux listes complètes dès la première mise en page |
| --- | ---: | ---: | ---: |
| Nom croissant | 559.64 / 751.04 | 536.65 / 726.34 | 6/6 → 6/6 |
| Filtre et tri décroissant | 572.73 / 648.51 | 537.22 / 576.18 | 0/6 → 6/6 |

Avec filtre et tri décroissant, le premier rendu est passé de 0 ligne par volet à 34 à gauche et 11 à droite. Les paramètres de l’onglet actif sont appliqués avant préchargement, y compris hors du mode Détails. Le tri par étiquette, les chemins virtuels et UNC et les onglets masqués restent exclus.

Par nom croissant, la médiane pour la position et la langue est passée de 60.64 à 2.16 ms. L’affichage prend encore du temps après le premier rendu, le gain global n’est donc pas équivalent. La préparation graphique, dont le code reste inchangé, prenait 349.08 ms avant et 331.29 ms après en médiane.

### Nombreuses largeurs de colonnes enregistrées par dossier

Comparaison limitée à la fusion sur le thread d’interface de 10,000 réglages anciens et des largeurs partagées de 10,000 autres dossiers. Des tableaux simulaient les données déjà lues dans SQLite, sans base utilisateur. Les deux méthodes conservent 10,000 entrées.

| Fusion | Médiane (ms) | Maximum (ms) |
| --- | ---: | ---: |
| Rechercher le plus ancien emplacement dans toute la liste à chaque ajout | 242.160 | 246.031 |
| Trier une seule fois par date de mise à jour si la limite est dépassée | 2.663 | 2.826 |

6 mesures par méthode avec `cargo test --release --bin FastExplorer columns::tests::measure_width_import -- --exact --ignored --nocapture --test-threads=1`. Les emplacements conservés, largeurs et ordre de mise à jour coïncidaient toujours. Un test de régression distinct couvre les doublons entre paramètres existants et partagés. Le tri ne se fait qu’en cas de dépassement. Ces chiffres ne se traduisent pas directement en gain au démarrage normal.

<a name="restore-tabs"></a>

## 2026-12-31 – Restauration des onglets après fermeture complète

Windows 11 x64, AMD Radeon(TM) Graphics, Release, synchronisation verticale active. Après chaque arrêt, nouveau processus sans argument et profil distinct. 1,814 × 980, thème clair, japonais, onglets verticaux, image de fond, 13 onglets à gauche, 10 à droite, 2 groupes, 1 onglet verrouillé. Les dossiers sélectionnés, 8ᵉ à gauche et 4ᵉ à droite, contenaient 1,000 et 100 fichiers vides. Autres dossiers vides. Aucun fichier ou fond personnel utilisé.

9 mesures par version en rotation, après exclusion d’un essai préliminaire. Cache système conservé. Le rang arrondi au supérieur donne P95 égal au maximum. Le classement de la distribution locale v0.3.1 et de la version de développement a varié. Aucune dégradation systématique depuis la publication n’a été établie.

### Démarrage normal sans instrumentation

Dès la demande de lancement externe, une interrogation toutes les 4 ms environ détectait la fenêtre du processus visible à la taille enregistrée et la levée du masquage DWM (`DWMWA_CLOAKED`). Pour chaque essai, vérification de la transition puis, après fermeture, du nombre d’onglets et de groupes, du partage et des sélections par volet. Médianes de mémoire environ 650 ms après détection.

| Version Release | Médiane avant affichage (ms) | P95 / maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Version de distribution locale v0.3.1 | 743.01 | 991.50 | 141.44 | 140.49 |
| Avant `c3e37d5` | 656.91 | 792.64 | 142.77 | 141.91 |
| Après | 609.69 | 748.80 | 146.79 | 145.69 |

Seule la nouvelle version partait du dossier de compilation habituel, avec environ 4 MiB supplémentaires. Nouvelle mesure avec chaque exécutable seul dans son dossier, ordre alterné et 10 essais par version après exclusion d’un essai initial.

| Nouvel essai avec implantation identique | Médiane avant affichage (ms) | P95 / maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Avant | 739.85 | 943.25 | 149.18 | 141.93 |
| Après | 733.61 | 1,045.59 | 149.03 | 141.67 |

L’écart mémoire est alors inférieur à 1 MiB. La nouvelle version est plus rapide dans 7 paires sur 10, avec environ 6 ms d’écart médian. La dispersion ne permet pas d’attribuer l’écart mémoire au dossier d’exécution ni de conclure à un gain perceptible.

### Essais distincts avec instrumentation interne

Avec `FAST_EXPLORER_BENCHMARK=startup` et `FAST_EXPLORER_METRICS`, le programme omet la recherche de fenêtre résidente et la notification après affichage. Le chronomètre externe s’arrête à la détection des entrées `list_published` des deux volets et `reveal` de la fenêtre principale. Les temps de traitement sont des médianes internes. La préparation graphique va du début de main au rappel de création eframe. La configuration initiale couvre ensuite paramètres, position, polices et journalisation graphique.

| Version Release | Deux listes et levée du masquage, médiane (ms) | P95 / maximum (ms) | Préparation graphique (ms) | Configuration initiale (ms) | Deux listes complètes dès la première mise en page |
| --- | ---: | ---: | ---: | ---: | ---: |
| Version de distribution locale v0.3.1 | 592.34 | 789.22 | 367.81 | 85.24 | 0/9 |
| Avant `c3e37d5` | 653.58 | 971.04 | 402.32 | 95.40 | 0/9 |
| Après | 590.30 | 1,032.90 | 392.40 | 69.08 | 9/9 |

- La première mise en page comptait initialement 1,000 éléments à gauche et 0 à droite. Après préchargement et réception de l’onglet droit actif avant le premier rendu, tous les essais donnaient 1,000 à gauche et 100 à droite, dont 34 lignes à rendre par volet. Onglets et volet droit masqués, chemins UNC ou virtuels, filtres et tris non standard étaient exclus du préchargement.
- Un thread existant charge les polices communes en parallèle de la préparation graphique. `startup_stages` consigne désormais les ms cumulées depuis le début de main jusqu’avant l’appel à eframe, au début du rappel de création, après réception des paramètres, application de la position et de la langue puis configuration des polices. Médianes de 63.99 ms pour position et langue et de 0.05 ms pour attente et configuration des polices.
- Dans l’essai le plus long, la préparation graphique a pris 757.13 ms. La dispersion empêche de garantir un gain à chaque lancement. Présentation physique à l’écran, première réponse à une saisie, lancement après redémarrage du système et emplacements réels de synchronisation ou réseau non mesurés.

## 2026-12-30 – Démarrage et onglets avec 10,000 éléments dans Rust seul

Rust Release équivalent à `5724f63` (20,626,432 octets, code produit `a8c061c`), Windows 11 x64, AMD Radeon(TM) Graphics, taille initiale 1,100 × 650. Dossier dédié de 10,000 fichiers selon les règles de `New-BenchmarkData.ps1` passé en argument. Profil neuf par essai, un lancement préliminaire exclu par condition et cache système conservé. Pas de comparaison possible avec WPF ou la version précédente.

### Démarrage et première liste

Avec `scripts/Measure-Rust.ps1 -Folder $folder -Repeats 5`, les 5 essais ont donné 19 lignes à rendre sur 10,000 dès la première mise en page. Sur 5 mesures, le rang arrondi au supérieur donne P95 égal au maximum.

| Indicateur | Médiane | P95 / maximum |
| --- | ---: | ---: |
| Démarrage à disponibilité graphique, interne (ms) | 482.41 | 726.28 |
| Démarrage à configuration des polices, interne (ms) | 509.62 | 781.98 |
| Demande de lancement à détection du journal de publication de la liste (ms) | 608.11 | 990.62 |
| Levée du masquage de la fenêtre principale, interne (ms) | 687.82 | 1,022.85 |
| Énumération des fichiers (ms) | 30.00 | 43.14 |
| Tri (ms) | 4.77 | 6.18 |
| Processus principal, Working Set (MiB) | 135.41 | 136.74 |
| Processus principal, Private Bytes (MiB) | 131.75 | 131.90 |
| Processus principal, temps processeur cumulé (ms) | 1,093.75 | 1,359.38 |
| Processus des icônes, Working Set (MiB) | 38.89 | 38.97 |
| Processus des icônes, Private Bytes (MiB) | 8.62 | 8.73 |

Mémoire et CPU relevés environ 1 seconde après détection de la publication de la liste et de la fenêtre. Les handles incluent les fenêtres auxiliaires et ne prouvent pas la fin de l’affichage. La liste est publiée avant la levée du masquage. Présentation effective et première réponse à une saisie non mesurées.

Les objectifs de 300 ms à chaud et 100 MB de Working Set principal sont dépassés. Énumération et tri se font en parallèle de la préparation graphique. La médiane de 482 ms avant le rappel invite à étudier le début du lancement, création de fenêtre et OpenGL compris. Leurs contributions restent à isoler.

### Changement d’onglet en cache et défilement

Exécution de `scripts/Measure-Interaction.ps1 -Folder $folder -Repeats 3` avec les valeurs par défaut puis avec l’option de mesure `-NoVsync`. Même liste dans 2 onglets, attente de 1 seconde, puis 24 changements et 180 images de défilement de 3 lignes chacune par essai. Les 72 changements et 540 échantillons de défilement par condition comptaient tous 19 lignes à rendre.

| VSync | Action | Traitement de l’interface, médiane (ms) | Jusqu’au début de l’image suivante, médiane (ms) | P95 de cet intervalle (ms) | Maximum de cet intervalle (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| Activée | Changement d’onglet | 0.57 | 31.56 | 43.39 | 48.35 |
| Activée | Défilement | 0.74 | 32.19 | 41.78 | 49.77 |
| Désactivée | Changement d’onglet | 0.59 | 2.22 | 20.27 | 31.85 |
| Désactivée | Défilement | 0.73 | 2.60 | 21.35 | 30.41 |

L’intervalle de défilement par défaut dépassait les 16.7 ms visées à 60 FPS. Les médianes de traitement de l’interface étaient proches mais les intervalles entre images différaient. Même sans synchronisation, P95 dépassait 16.7 ms. Énergie et qualité visuelle restant à évaluer, le réglage par défaut est maintenu. Mesures limitées au traitement interne et aux intervalles, hors latence des périphériques et de l’écran.

<a name="copy-history"></a>

## 2026-12-27 – Surcoût de l’historique des copies

Test ajouté à Rust `7469294`, Windows 11 x64, Release, dossiers temporaires locaux dédiés. Même copie groupée du Shell Windows sans historique Windows. Le mode avec historique inclut préparation du dossier de travail, hachage après copie, vérification du parent, déplacement vers le nom final et nettoyage. L’écart dépasse donc le seul coût du hachage. Aucune comparaison avec WPF ni mesure de réactivité de l’interface.

| Données | Condition | Médiane (ms) | P95 / maximum (ms) |
| --- | --- | ---: | ---: |
| 4 KiB × 100 | Shell seul | 2,617.556 | 3,062.709 |
| 4 KiB × 100 | Avec historique | 3,018.008 | 3,246.377 |
| 16 MiB × 1 | Shell seul | 346.794 | 383.472 |
| 16 MiB × 1 | Avec historique | 427.611 | 714.532 |

6 mesures par condition hors un essai préliminaire, ordre alterné sur données identiques, nouveau dossier cible vide à chaque fois. Création des données et contrôle du nombre et de tous les octets exclus. Médiane égale à la moyenne des rangs 3 et 4, P95 arrondi au rang 6, soit le maximum.

Écarts médians d’environ 400 ms (15.3%) pour 100 fichiers et 81 ms (23.3%) pour 16 MiB. Le Shell seul dépassant 2 secondes pour 100 fichiers, il convient de grouper les appels. Pour 16 MiB avec historique, les temps atteignaient presque 715 ms. Antivirus et cache système non isolés.

Le rétablissement regroupe désormais aussi les appels Shell de mêmes dossiers source et cible. Le tableau mesure la copie initiale.

En répétant le déplacement du dossier de travail au même nom final, seule la date de création reprenait parfois une ancienne valeur malgré des ID, dates de modification, tailles et attributs identiques. Conformément à [l’explication de Microsoft sur le tunneling du système de fichiers](https://devblogs.microsoft.com/oldnewthing/20050715-14/?p=34923), ID et attributs sont revérifiés juste après publication pour fixer la date de création. L’empreinte du contenu calculée avant publication reste intacte.

```powershell
cargo test --release --bin FastExplorer measure_copy_history -- --ignored --nocapture --test-threads=1
```

<a name="100k"></a>

## 2026-12-27 – Nouvelle mesure sur 100,000 éléments après portage

Rust `2ff73ad`, Windows 11 x64, Release, AMD Radeon(TM) Graphics, synchronisation et icônes Shell actives, WPF ouvert. Après compilation et tests, `scripts/Measure-Rust.ps1 -Folder $folder -RestoreSession -Repeats 5` ouvrait le même dossier dédié de 100,000 fichiers que pour la comparaison du préchargement ci-dessous. Profil distinct, un onglet, Détails, nom croissant. 5 lancements à chaud après un essai préliminaire. P95 est la 5ᵉ valeur croissante, donc le maximum.

| Point de mesure | Médiane | P95 / maximum |
| --- | ---: | ---: |
| Demande de lancement à détection du handle de fenêtre (ms) | 63.590 | 69.653 |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 500.925 | 556.547 |
| Début de main à connexion du moteur graphique (ms) | 391.735 | 456.458 |
| Début de main à configuration des polices (ms) | 413.172 | 476.216 |
| Publication de la liste en interne (ms) | 441.662 | 501.865 |
| Énumération (ms) | 269.252 | 332.449 |
| Tri (ms) | 41.053 | 42.033 |
| Demande de lancement à relevé mémoire et CPU (ms) | 1,505.214 | 1,566.902 |
| Processus principal, Working Set (MiB) | 151.422 | 155.391 |
| Processus principal, Private Bytes (MiB) | 154.988 | 155.293 |
| Processus principal, temps processeur cumulé (ms) | 1,171.875 | 1,250.000 |
| Processus des icônes, Working Set (MiB) | 35.234 | 35.277 |
| Processus des icônes, Private Bytes (MiB) | 7.992 | 8.031 |
| Processus des icônes, temps processeur cumulé (ms) | 875.000 | 937.500 |

Délais de la demande de lancement au journal de rendu, dans l’ordre, 556.547, 500.925, 479.946, 509.406 et 491.898 ms. Exécutable de 15,234,560 octets. Les 5 premières mises en page comptaient 8 entrées de navigation, 3 lecteurs et 100,000 éléments dont 24 lignes à rendre. Le handle ne date pas l’affichage. Le journal indique la préparation des commandes de rendu, hors présentation réelle et réponse à la saisie.

Objectifs de 300 ms et 100 MB de Working Set non atteints. Sur les 5 essais, énumération et tri réunis ont pris moins de temps que la connexion graphique en parallèle. Il reste à séparer préparation graphique et premier rendu et à détailler la mémoire des polices et du rendu. Les 473.000 ms après ajout du préchargement datent d’une autre campagne. L’impact de chaque ajout reste inconnu.

La différence avec la version WPF actuelle à conditions identiques reste à établir. Le [rapport WPF](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/docs/performance-product-20261220-ja.md) mesure le démarrage avec 100 éléments puis, pour 100,000, la navigation après démarrage. Afin de préserver les paramètres existants, il faut reproduire la compilation isolée du [protocole WPF](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/scripts/PerfProduct/README.md) et aligner les intervalles mesurés.

## Restauration de 100,000 éléments et première mise en page

Même PC Windows 11 x64, dossier test et taille de fenêtre pour `dab9b22` puis le build Release avec préchargement. Sans argument, restauration depuis un profil dédié d’un onglet Détails par nom croissant. Icônes Shell et synchronisation par défaut, WPF ouvert. Un essai préparatoire puis 5 à chaud par version. Médiane, puis P95 et maximum entre parenthèses.

| Point de mesure | Avant | Après |
| --- | ---: | ---: |
| Demande de lancement à détection du handle de fenêtre (ms) | 59.340 (70.424) | 63.946 (67.711) |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 870.249 (997.563) | 473.000 (581.093) |
| Début de main à connexion du moteur graphique (ms) | 341.771 (399.834) | 376.932 (492.078) |
| Énumération (ms) | 373.013 (467.882) | 272.615 (347.509) |
| Tri (ms) | 50.145 (63.424) | 38.921 (50.145) |
| Processus principal, Working Set (MiB) | 154.867 (155.461) | 155.160 (156.645) |
| Processus principal, Private Bytes (MiB) | 155.336 (156.047) | 155.102 (155.285) |
| Processus des icônes, Working Set (MiB) | 35.340 (36.105) | 35.133 (35.930) |
| Processus principal, temps processeur (ms) | 1328.125 (1515.625) | 1109.375 (1406.250) |
| Demande de lancement à relevé mémoire et CPU (ms) | 1877.546 (2012.149) | 1483.607 (1591.038) |
| Exécutable (octets) | 13,626,368 | 13,597,184 |

Avec préchargement, les 5 premières mises en page comprenaient 8 entrées de navigation, 3 lecteurs et 100,000 éléments dont 24 lignes à rendre. En cas de retard, l’interface continue et reçoit ensuite le résultat de la même requête. L’horodatage concerne la construction des commandes de rendu. L’affichage physique reste non mesuré.

Le chevauchement entre énumération et initialisation de la fenêtre a avancé la disponibilité de la liste. L’énumération a aussi varié avec l’ordre des essais et le cache système. Les objectifs de 300 ms et 100 MB pour le processus principal sont dépassés. La préparation graphique seule dépasse 300 ms en médiane. CPU et mémoire relevés environ 1 seconde après publication. Pas de comparaison directe avec WPF ni de démarrage à froid.

```powershell
pwsh -File scripts/Measure-Rust.ps1 -Folder $Folder -RestoreSession -Repeats 5
```

<a name="sort-100k"></a>

## Passage du tri par nom croissant au tri décroissant

Windows 11 x64, Release. Énumération unique des mêmes 100,000 fichiers réels que ci-dessous, puis inversion du sens en mémoire. Un essai préliminaire et 15 mesures dans un ordre alterné. Vérification de tous les index identiques à chaque essai.

| Méthode | Médiane | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Refaire le tri naturel de tous les éléments | 41.1011 ms | 52.4644 ms | 52.4644 ms |
| Inverser séparément les index des dossiers et ceux des fichiers | 0.5998 ms | 0.8736 ms | 0.8736 ms |

L’inversion par segments est retenue si seul le sens change sur la même colonne. p95 est le 15ᵉ rang sur 15. Mesure jusqu’à la création du tableau d’ordre, hors attente des tâches de fond, agrégation, filtrage et rendu. Essai distinct de la comparaison WPF et du premier tri au démarrage.

```powershell
cargo run --release --bin enumerate -- $Folder 15 --reverse
```

## Après ajout de la barre de titre personnalisée et des thèmes (b7cdc5b)

Windows 11 x64, Release, synchronisation par défaut, icônes Shell actives, WPF ouvert. Même dossier de 100,000 éléments que ci-dessous. Par script, dossier de paramètres dédié, un lancement préliminaire et 5 mesures. Exécutable de 10,484,736 octets.

| Point de mesure | Médiane | P95 = maximum |
| --- | ---: | ---: |
| Demande de lancement à détection de MainWindowHandle (ms) | 79.584 | 86.475 |
| Début de main à connexion du moteur graphique (ms) | 455.738 | 536.632 |
| Début de main à configuration des polices (ms) | 477.349 | 561.606 |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 561.413 | 646.510 |
| Énumération au démarrage (ms) | 297.755 | 392.247 |
| Tri au démarrage (ms) | 44.229 | 52.127 |
| Demande de lancement à relevé mémoire (ms) | 1,573.436 | 1,660.969 |
| Processus principal, Working Set (MiB) | 153.840 | 154.105 |
| Processus principal, Private Bytes (MiB) | 155.191 | 155.477 |
| Processus principal, temps processeur cumulé (ms) | 1,171.875 | 1,468.750 |
| Processus des icônes, Working Set (MiB) | 34.898 | 35.750 |
| Processus des icônes, Private Bytes (MiB) | 7.996 | 8.543 |
| Processus des icônes, temps processeur cumulé (ms) | 796.875 | 906.250 |

| Action | Échantillons | Traitement de la liste en ms (médiane / P95 / maximum) | Avant le traitement suivant en ms (médiane / P95 / maximum) |
| --- | ---: | ---: | ---: |
| Changement d’onglet en cache | 120 | 0.699 / 0.973 / 1.481 | 28.322 / 43.830 / 52.566 |
| Défilement | 900 | 0.818 / 1.206 / 1.974 | 29.180 / 44.716 / 53.376 |

Avec la barre personnalisée, 24 lignes à rendre au premier affichage et pour chacune des 1,020 actions. Connexion graphique au-delà de 300 ms, Working Set principal et intervalles de défilement également hors objectifs. Les temps parallèles d’énumération, tri et préparation graphique ne s’additionnent pas. Le handle peut précéder l’affichage. Présentation, latence d’entrée, démarrage à froid et démarrage comparable de WPF actuel non mesurés.

## Après ajout des applications suggérées au menu contextuel (ab5ed4d)

Windows 11 x64, Release, synchronisation par défaut et icônes Shell actives. WPF ouvert, `Measure-Rust.ps1` et `Measure-Interaction.ps1` sur le même dossier réel que 8557e72 ci-dessous. Profils dédiés, un lancement préliminaire puis 5 mesures par condition. Exécutable de 10,188,800 octets. Transparence des éléments coupés ajoutée après ces mesures.

| Point de mesure (médiane / P95 = maximum) | 1,000 éléments | 100,000 éléments |
| --- | ---: | ---: |
| Demande de lancement à détection de MainWindowHandle (ms) | 70.992 / 79.275 | 79.039 / 93.040 |
| Début de main à connexion du moteur graphique (ms) | 497.002 / 597.359 | 516.787 / 718.981 |
| Début de main à configuration des polices (ms) | 537.909 / 627.447 | 543.745 / 751.250 |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 643.992 / 722.978 | 646.393 / 849.930 |
| Énumération au démarrage (ms) | 3.915 / 4.352 | 318.001 / 436.502 |
| Tri au démarrage (ms) | 1.121 / 1.676 | 53.594 / 81.123 |
| Demande de lancement à relevé mémoire (ms) | 1,657.386 / 1,733.798 | 1,648.198 / 1,858.464 |
| Processus principal, Working Set (MiB) | 132.508 / 133.863 | 155.629 / 156.703 |
| Processus principal, Private Bytes (MiB) | 131.020 / 131.223 | 157.039 / 157.305 |
| Processus principal, temps processeur cumulé (ms) | 1,062.500 / 1,078.125 | 1,421.875 / 1,656.250 |
| Processus des icônes, Working Set (MiB) | 35.477 / 35.594 | 35.484 / 35.602 |
| Processus des icônes, Private Bytes (MiB) | 8.543 / 8.672 | 8.527 / 8.605 |
| Processus des icônes, temps processeur cumulé (ms) | 656.250 / 734.375 | 609.375 / 734.375 |

| Action sur 100,000 éléments | Échantillons | Traitement de la liste en ms (médiane / P95 / maximum) | Avant le traitement suivant en ms (médiane / P95 / maximum) |
| --- | ---: | ---: | ---: |
| Changement d’onglet en cache | 120 | 0.773 / 1.061 / 1.939 | 32.325 / 38.157 / 45.522 |
| Défilement | 900 | 0.908 / 1.281 / 15.360 | 30.540 / 40.551 / 49.991 |

26 lignes lors de chaque premier rendu et de toutes les actions. Même la médiane des intervalles de défilement dépassait 16.7 ms. Connexion graphique au-delà de 300 ms et Working Set principal supérieur à 100 MB dès 1,000 éléments. Journal de rendu détecté plus tard et connexion graphique plus longue que pour 8557e72. Les dates différentes empêchent d’isoler chaque ajout. Présentation, saisie réelle, démarrage à froid et WPF actuel à conditions identiques non mesurés.

## Onglets en cache et défilement (instrumentation ajoutée à 8557e72)

Windows 11 x64, Release, OpenGL sur AMD Radeon(TM) Graphics. Même dossier réel de 100,000 éléments que ci-dessous dans 2 onglets. 1 seconde après chargement des deux listes, 24 opérations équivalant à Ctrl+Tab puis 180 défilements de 3 lignes par image. Synchronisation normale puis désactivée pour diagnostic. Un lancement préliminaire puis 5 mesures par cas, dossier de paramètres propre à chaque processus, WPF ouvert.

| Action | VSync | Échantillons | Traitement de la liste en ms (médiane / P95 / maximum) | Avant le traitement suivant en ms (médiane / P95 / maximum) |
| --- | --- | ---: | ---: | ---: |
| Changement d’onglet | Activée | 120 | 0.731 / 1.033 / 1.344 | 32.814 / 37.261 / 45.021 |
| Défilement | Activée | 900 | 0.843 / 1.238 / 2.179 | 32.111 / 40.167 / 49.897 |
| Changement d’onglet | Désactivée | 120 | 0.723 / 1.051 / 1.225 | 2.685 / 20.063 / 32.694 |
| Défilement | Désactivée | 900 | 0.821 / 1.227 / 1.774 | 2.852 / 21.440 / 32.295 |

26 lignes à rendre par échantillon. Temps de liste de juste avant l’action à la fin du traitement du volet, liste et demandes d’icônes comprises. Intervalle jusqu’au même point de l’image suivante, incluant moteur graphique, boucle d’événements, attente et réception des résultats de fond de l’image suivante. Frappe, inertie de la molette et présentation réelle non mesurées.

Par défaut l’intervalle médian dépassait les 16.7 ms à 60 FPS. La synchronisation change fortement l’attente et limite le gain du seul traitement de liste. Même sans synchronisation P95 dépasse 16.7 ms. Qualité et consommation non vérifiées, réglage par défaut conservé. Pour valider les 50 ms du changement d’onglet de la saisie à l’écran et les 60 FPS, il faut enregistrer la présentation des images.

Exemple PowerShell 7. Affecter à `$folder` le dossier généré de 100,000 éléments. Les valeurs par image sont dans `measurements/interaction-*/samples.csv`.

```powershell
cargo build --release
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5 -NoVsync
```

## Après portage des vues et du regroupement (8557e72)

Windows 11 x64, Release, Détails à un volet, 1160 × 760 points, icônes Shell actives, WPF ouvert. Mêmes dossiers et scripts que pour le démarrage ci-dessous, profils par défaut indépendants. Un lancement préliminaire puis 5 mesures, médiane / P95 (maximum). Exécutable de 9,895,424 octets.

| Point de mesure | 1,000 éléments | 100,000 éléments |
| --- | ---: | ---: |
| Demande de lancement à détection de MainWindowHandle (ms) | 70.946 / 78.273 | 74.458 / 77.865 |
| Début de main à connexion du moteur graphique (ms) | 438.908 / 495.350 | 456.620 / 468.493 |
| Début de main à configuration des polices (ms) | 463.990 / 520.036 | 476.115 / 490.009 |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 546.107 / 603.676 | 554.868 / 575.595 |
| Lignes du premier rendu (tous les essais) | 26 | 26 |
| Énumération au démarrage (ms) | 4.127 / 5.078 | 278.463 / 302.453 |
| Tri au démarrage (ms) | 1.439 / 1.849 | 43.718 / 48.954 |
| Demande de lancement à relevé mémoire (ms) | 1,547.704 / 1,609.934 | 1,574.838 / 1,592.838 |
| Processus principal, Working Set (MiB) | 132.652 / 134.094 | 155.305 / 155.848 |
| Processus principal, Private Bytes (MiB) | 130.980 / 131.145 | 156.914 / 157.320 |
| Processus principal, temps processeur cumulé (ms) | 968.750 / 1,093.750 | 1,328.125 / 1,375.000 |
| Processus des icônes, Working Set (MiB) | 35.422 / 35.477 | 35.367 / 35.430 |
| Processus des icônes, Private Bytes (MiB) | 8.477 / 8.523 | 8.488 / 8.492 |
| Processus des icônes, temps processeur cumulé (ms) | 593.750 / 640.625 | 562.500 / 562.500 |

26 lignes initiales même avec 100,000 éléments. Dans un essai distinct avec icônes moyennes, End atteignait le 100,000ᵉ élément. Déplacements dans les quatre directions et passage aux mosaïques vérifiés. Par type, sélection des seuls 33,334 LOG puis, après repli, des 66,666 autres par Ctrl+A.

Énumération et tri se chevauchent avec la préparation graphique, les temps ne s’additionnent pas. Dès 1,000 éléments, plus de 300 ms avant connexion graphique et plus de 100 MB de Working Set principal. Détection du handle et journal de rendu sont distincts et ne garantissent ni affichage terminé ni réponse aux actions. Pas d’essai WPF comparable.

## Mesures précédentes avec egui et fichiers réels après portage de la sélection, des étiquettes et de la surveillance des dossiers

Windows x64, Release, egui/eframe 0.38.1. Lancement dans le dossier spécifié, paramètres par défaut indépendants, 1160 × 760 points, un volet, icônes Shell actives. Fenêtre WPF existante laissée ouverte. Faute de nouveau lancement ou de modification des paramètres WPF, aucun classement possible.

### Comparaison de l’énumération seule

Même dossier local, 4 méthodes, un échauffement puis 9 mesures par méthode dans un ordre tournant. En ms, médiane / P95 (maximum). P95 est le rang `ceil(0.95 × nombre de mesures)` (回数 désigne le nombre de mesures) dans l’ordre croissant, ici le maximum. Premier essai incomplet exclu car le nettoyage de l’environnement temporaire avait commencé à supprimer les données. Depuis, un nombre incorrect déclenche une erreur.

| Méthode | Énumérer 1,000 éléments | Énumérer 100,000 éléments | Trier 100,000 éléments par nom |
| --- | ---: | ---: | ---: |
| read_dir | 4.295 / 4.832 | 253.267 / 376.242 | 38.135 / 49.691 |
| FindFirstFileW | 5.391 / 7.775 | 383.464 / 512.060 | 39.062 / 58.281 |
| FindFirstFileExW Basic | 4.242 / 5.159 | 244.088 / 310.077 | 42.125 / 61.148 |
| Basic + Large Fetch | 4.265 / 5.556 | 253.779 / 414.831 | 38.728 / 60.371 |

Basic retenu d’après la médiane et le maximum d’énumération de 100,000 éléments. Résultats sur réseau et autres disques à vérifier.

### Démarrage à chaud

Hors mesure, ouverture d’un dossier contenant 100,000 fichiers réels et accès au dernier fichier `file0100000.log` par End. Après Ctrl+T puis retour par Ctrl+Tab, la position finale et la sélection étaient conservées.

Un lancement préparatoire puis 5 mesures par taille. Exécutable de 9,222,656 octets. Médiane / P95 (maximum).

| Point de mesure | 1,000 éléments | 100,000 éléments |
| --- | ---: | ---: |
| Demande de lancement à détection de MainWindowHandle (ms) | 66.991 / 86.873 | 66.822 / 87.585 |
| Début de main à connexion graphique dans le rappel de création eframe (ms) | 450.637 / 460.222 | 478.210 / 493.764 |
| Début de main à configuration des polices (ms) | 471.927 / 483.645 | 497.943 / 520.558 |
| Demande de lancement à détection du journal de rendu de la liste (ms) | 551.266 / 588.021 | 587.347 / 611.146 |
| Lignes du premier rendu (tous les essais) | 26 | 26 |
| Énumération au démarrage (ms) | 4.093 / 7.129 | 287.668 / 320.235 |
| Tri au démarrage (ms) | 1.161 / 2.005 | 43.084 / 50.703 |
| Demande de lancement à relevé mémoire (ms) | 1,558.337 / 1,591.175 | 1,602.730 / 1,614.451 |
| Processus principal, Working Set (MiB) | 133.031 / 134.055 | 154.793 / 155.785 |
| Processus principal, Private Bytes (MiB) | 131.016 / 131.031 | 156.977 / 157.051 |
| Processus principal, temps processeur cumulé (ms) | 1,046.875 / 1,156.250 | 1,359.375 / 1,484.375 |
| Processus des icônes, Working Set (MiB) | 35.414 / 35.598 | 35.332 / 35.422 |
| Processus des icônes, Private Bytes (MiB) | 8.551 / 8.848 | 8.508 / 8.590 |
| Processus des icônes, temps processeur cumulé (ms) | 593.750 / 671.875 | 578.125 / 671.875 |

- Demande juste avant Process.Start dans PowerShell. Vérifications du handle et du journal espacées de 2 ms. Le rendu GPU entre autres ajoute du temps avant affichage et réponse aux touches. Le handle ne garantit pas la fin de l’affichage.
- Relevé des processus principal et enfant 1 seconde après détection du journal de liste. Temps CPU cumulé par processus. Les Working Sets partagent des pages et ne s’additionnent pas directement. Mode partagé pour autoriser les ajouts pendant la lecture. Essais avec journaux incomplets interrompus puis répétés.
- Avant d’avancer l’initialisation, la demande au journal de liste prenait 585.960 / 710.056 ms pour 1,000 éléments et 768.764 / 805.677 ms pour 100,000. Même PC, dossier et taille, 5 mesures par cas. Modifications simultanées de l’énumération, des dates et des journaux, effets individuels indissociables.
- Malgré l’énumération et la lecture des paramètres en parallèle de l’initialisation, la connexion graphique dépasse 300 ms et le Working Set 100 MB. Prochaines analyses sur le traitement graphique initial, l’attente du pilote et la mémoire des polices. Démarrage à froid, temps par image, changement d’onglet, latence de saisie réelle et comparaison WPF équivalente non mesurés.

### Reproduction (PowerShell 7)

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1 -Count 1000,100000
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data -Repeats 9
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '1000') -Repeats 5
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '100000') -Repeats 5
```

La fenêtre se ferme 2 secondes après le rendu de la liste. Profils, journaux et CSV bruts par essai dans `measurements`. `startup` indique les ms depuis main jusqu’à la connexion graphique et à la configuration des polices, `icon_worker` le PID enfant. La mesure interne de `list_published` commence désormais aussi avant l’initialisation de la fenêtre.

### Vérification du scintillement au démarrage et du premier affichage

Auparavant, [SetWindowPlacement](https://learn.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-setwindowplacement) rétablissait position et maximisation pendant le premier rendu. Malgré une fenêtre de 909 × 601 ou de 3840 × 2112 maximisée, la première surface restait à 1160 × 760. Un thème sombre pouvait commencer par une palette claire.

Les paramètres déjà reçus s’appliquent en premier. [DWMWA_CLOAK](https://learn.microsoft.com/ja-jp/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) masque la fenêtre jusqu’à la remise du premier rendu. Les dimensions sont comparées après conversion DPI. Si les paramètres tardent, l’attente prend fin environ 150 ms après construction de la première vue. Aucune attente de l’énumération ni des icônes.

- `WindowMs` mesure toujours le délai avant détection du handle depuis la demande de lancement. La fenêtre auxiliaire de 16 × 16 créée plus tôt pour les événements (`Winit Thread Event Target`) était également détectée.
- `RevealInternalMs` va du début de la mesure interne, comme `list_published`, à la levée réussie du masquage. L’événement est consigné sous `reveal`. Champ vide si le masquage est indisponible. La présentation physique n’est pas mesurée.
- Avec `cargo test --release --test resident -- --ignored --test-threads=1` et des paramètres temporaires dédiés, le test couvrait le premier affichage normal ou maximisé et le retour depuis la zone de notification.

Après correction, la première surface correspondait dans les deux modes à la taille restaurée, avec thème sombre dès le départ si choisi. Contrôle des indicateurs Release avec un dossier de 1 fichier en argument, un lancement préliminaire et 3 mesures. `RevealInternalMs` donnait 715.370, 522.001 et 544.032 ms (médiane 544.032 ms, P95 et maximum 715.370 ms). Aucun comparatif de vitesse associé à cette correction.

## Migration initiale vers egui (egui 0.38.1, eframe 0.38.1)

Windows 11 x64, Release. Exécutable de 7,733,760 octets, sans Windows App Runtime.

| Vérification | Résultat |
| --- | --- |
| Dossier Windows réel de 151 éléments au départ | 26 lignes au premier rendu. Accès à la fin, renommage en ligne et position au retour dans l’onglet vérifiés |
| 100,000 éléments en mémoire, 1160 × 760 points | Début `0..26`, fin `99974..100000`. Toujours les 26 dernières lignes au retour dans l’onglet. Borne supérieure exclue |

Un seul journal de dossier réel pour la dernière compilation. Énumération 0.727 ms, tri 0.335 ms, du départ interne dans `Explorer::create` au traitement de rendu de liste 33.866 ms. Ce dernier délai exclut le lancement avant initialisation d’eframe et la présentation après transfert GPU. Il ne mesure ni le démarrage complet ni le délai avant interaction.

### Reproduction

```powershell
cargo test --release --bin FastExplorer egui_virtualizes -- --nocapture
```

Le test utilise le rendu de l’application pour vérifier les plages fournies par `show_rows` et l’extension puis la réduction de sélection avec Maj. Aucune énumération de 100,000 fichiers sur disque ni rendu GPU. Le plafond des demandes d’approbation empêchait alors de générer les 100,000 fichiers réels.

Pour un dossier réel, définir `FAST_EXPLORER_METRICS` avant lancement avec le chemin d’un CSV accessible en écriture. Les champs de `list_published` sont événement, ID d’onglet, révision de l’ordre d’affichage, nombre total, temps interne, énumération et tri (en ms), cumul de lignes à rendre, première ligne courante et borne de fin.

À cette étape, aucun relevé à froid ou à chaud, de mémoire, CPU, temps par image, changements d’onglet ou comparatif WPF équivalent. L’ancien `Test-ExplorerUi.ps1` dépend des identifiants WinUI. Pour `Measure-Startup.ps1`, il reste à vérifier si `-ReadyName` détecte encore la même ligne.

---

<a name="reactor"></a>

## Archives de la version Windows Reactor

Les mesures et procédures d’interface suivantes précèdent la migration graphique. Elles ne permettent pas de comparaison avec la version actuelle. Les scripts de génération et d’énumération seule restent utilisables.

### Environnement de mesure

- AMD Ryzen 7 5700U, 16 processeurs logiques
- Windows 11 26H1, build 28000.3620, x64
- Rust 1.100.1, `x86_64-pc-windows-msvc`, compilation Release
- Windows Reactor 0.100.0 utilisant le framework installé Windows App Runtime 2.x
- Données de noms et tailles prédéfinis générées dans un dossier temporaire local dédié

### Mesure de l’énumération des fichiers

Mesures du 2026-11-29. Rotation des 4 méthodes par dossier, premier tour d’échauffement exclu. 9 mesures par méthode et taille. **Médiane / P95 (ici maximum)** en ms. L’énumération inclut le chargement des noms, attributs, tailles et dates de modification dans le modèle. Le tri mesure la construction de l’ordre d’affichage à partir de ce modèle.

| Nombre | `read_dir` | `FindFirstFileW` | `FindFirstFileExW Basic` | `Basic + Large Fetch` | Tri avec la méthode retenue |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.541 / 0.636 | 3.632 / 4.129 | 0.506 / 0.777 | 0.550 / 0.797 | 0.036 / 0.038 |
| 1,000 | 2.821 / 3.273 | 3.615 / 4.696 | 2.674 / 4.237 | 2.655 / 3.196 | 0.316 / 0.377 |
| 10,000 | 27.484 / 29.653 | 34.996 / 42.506 | 26.336 / 32.967 | 25.035 / 28.545 | 3.263 / 3.659 |
| 100,000 | 249.273 / 265.826 | 342.841 / 368.661 | 231.075 / 283.083 | 252.191 / 265.523 | 32.195 / 38.496 |

Le prototype utilisait `FindFirstFileExW` avec `FindExInfoBasic` et `FIND_FIRST_EX_LARGE_FETCH`. Cette combinaison donnait la médiane et le P95 les plus bas pour 10,000 éléments. Pour 100,000, Basic sans indicateur gagnait en médiane. Large Fetch réduisait P95 d’environ 18 ms, à quelque 0.3 ms de `read_dir`. Autres supports et partages réseau non vérifiés.

### Méthode de mesure de l’interface et du démarrage

`Measure-Startup.ps1` transmet le même chemin initial et alterne l’ordre des applications après échauffement. Chronomètre juste avant lancement du processus, Working Set et Private Bytes à la première observation de la fenêtre principale. Le premier fichier visible dans l’arbre UI Automation sert d’indicateur de liste, sinon le champ reste vide. Le temps CPU du processus principal est divisé par la durée d’observation et le nombre de CPU logiques. Interrogations UIA et traitement du fournisseur inclus.

`Test-ExplorerUi.ps1` compte les lignes matérialisées de la liste virtualisée, modifie la position via Windows UI Automation et compare le décalage après changement d’onglet et retour. Le délai mesuré va jusqu’au changement observable. Les temps par image exigent une trace distincte des événements de rendu.

### Comparaison à chaud avec WPF

Le 2026-11-29, même PC et dossier de 1,000 éléments, 7 essais par version. Copie de la version WPF Release du 2026-11-26 dans `win-x64/msixpublish` du dépôt existant. Les deux applications dans la même session isolée, premiers essais exclus, paramètres par défaut avec icônes. WPF charge également les superpositions Shell par fichier visible, Rust les icônes par extension. Comparaison globale sans isolation des effets des frameworks.

| Indicateur | Rust, médiane / maximum | WPF, médiane / maximum |
| --- | ---: | ---: |
| Première fenêtre | 474.6 / 698.3 ms | 1,554.6 / 2,155.6 ms |
| Première ligne de fichier détectée à l’écran | 1,170.4 / 1,639.2 ms | 3,668.2 / 5,783.3 ms |
| Première fenêtre, Working Set | 71.0 / 71.3 MiB | 201.8 / 202.4 MiB |
| Première fenêtre, Private Bytes | 28.1 / 29.1 MiB | 149.3 / 149.9 MiB |
| Temps CPU de l’application pendant la mesure | 1,671.9 / 1,937.5 ms | 6,687.5 / 9,437.5 ms |
| Part de l’application dans la capacité CPU de la machine | 3.47 / 4.03% | 11.29 / 11.64% |
| Exécutable | 3,507,200 B | 306,176 B |
| Distribution complète hors PDB | 3,507,200 B | 284,649,737 B |

Sur 7 essais, P95 par rang le plus proche est le maximum. Observation CPU au moins 3 secondes après chaque lancement, prolongée jusqu’à la première ligne UIA si elle tarde davantage. La taille Rust exclut Windows App Runtime installé séparément. La copie WPF inclut son environnement d’exécution embarqué.

Pour Rust, délai médian de première fenêtre inférieur d’environ 69% et Working Set réduit d’environ 65%. Dépassement d’environ 175 ms de la cible de 300 ms à chaud. Sur 8 journaux Rust incluant l’échauffement, énumération et tri de 1,000 entrées ont pris environ 4 ms ensemble. Environ 392 ms en médiane de la création de Component à la transmission du modèle à l’interface. Création de fenêtre, application initiale des contrôles et première mise en page non isolées.

Même protocole avec 100,000 éléments dans le dossier initial, 5 essais par version.

| Indicateur | Rust, médiane / maximum | WPF, médiane / maximum |
| --- | ---: | ---: |
| Première fenêtre | 586.8 / 697.0 ms | 2,164.6 / 3,063.8 ms |
| Première ligne de fichier détectée à l’écran | 1,714.8 / 2,247.1 ms | 5,344.6 / 7,341.9 ms |
| Première fenêtre, Working Set | 71.2 / 71.8 MiB | 265.1 / 269.0 MiB |
| Première fenêtre, Private Bytes | 28.1 / 28.5 MiB | 215.1 / 216.8 MiB |
| Temps CPU de l’application pendant la mesure | 2,750.0 / 3,156.3 ms | 11,296.9 / 14,531.3 ms |
| Part de l’application dans la capacité CPU de la machine | 5.70 / 6.56% | 13.26 / 13.66% |

Démarrage à froid, interface à 1,000,000 d’éléments et installation sur un autre PC vierge non mesurés. La trace WPR `XAMLActivity` des images WinUI n’a pas démarré, Windows refusant l’accès `0x80070005`. Temps par image et cible de 60 FPS non vérifiés.

### Interface Rust avec 100,000 éléments

5 lancements Release après échauffement. Après vérification de la liste virtualisée, grand défilement, ouverture d’un autre onglet puis retour.

| Indicateur | Observations |
| --- | ---: |
| Lignes matérialisées visibles initialement par UI Automation | 28 à 32 lignes |
| Lignes matérialisées après un défilement important | 57 lignes |
| Défilement à détection du mouvement, médiane / maximum | 697.8 / 712.0 ms |
| Retour dans l’onglet en cache à détection du décalage, médiane / maximum | 220.5 / 243.1 ms |
| Position avant le changement d’onglet / au retour, les 5 essais | 87.999% / 88.000% |

Les mesures de défilement et d’onglet incluent action et interrogations UI Automation et recréation des lignes visibles. La cible de 50 ms pour changer d’onglet est dépassée avec cet indicateur. Un grand défilement ne donne pas le temps de chaque image.

### Reproduction

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data
& .\scripts\Test-ExplorerUi.ps1 -Folder (Join-Path $data '100000')
& .\scripts\Measure-Startup.ps1 `
    -RustExe .\target\release\FastExplorer.exe `
    -WpfExe 'C:\比較用\WPF\FastExplorer.exe' `
    -Folder (Join-Path $data '1000') -ReadyName 'file0000001.log' -Repeats 9
```

`New-BenchmarkData.ps1 -Count 1000000` génère 1,000,000 de fichiers dans un répertoire distinct à chaque fois. Copier la distribution Release WPF et la lancer dans un profil ou une session isolés. Avant mesures à chaud, relever réglages d’icônes, taille des fenêtres, DPI, environnements d’exécution et charge de fond des deux applications.

Tester le clavier avec `Test-ExplorerUi.ps1 -Folder (Join-Path $data '1000') -Keyboard`. Les touches ne sont envoyées qu’après vérification du focus sur le prototype.

À froid, redémarrer dans les mêmes conditions et attendre le même délai après connexion avant `-Cache Cold -Repeats 1 -First Rust` ou `-First WPF`. Alterner la première application à chaque redémarrage. Calculer médiane et P95 sur plusieurs CSV à froid.

Pour les temps par image et l’attribution CPU, enregistrer les événements ETW GPU, DWM et CPU avec [Windows Performance Recorder](https://learn.microsoft.com/windows-hardware/test/wpt/windows-performance-recorder) puis comparer le même intervalle de défilement dans la chronologie de Windows Performance Analyzer.

---

<a name="after-audit"></a>

## Effets des modifications après audit (2026-12-31)

Comparaison entre versions Rust seulement. L’exécutable Release présent au départ sur main c20f0c5 a été conservé et comparé au nouveau Release x64. Identité initiale non établie par recompilation. Mêmes 10,000 éléments locaux, synchronisation active, profil distinct sans paramètres ni données personnels. Ordre et autres processus peuvent influer. Aucune conclusion sur le démarrage à froid juste après amorçage, OneDrive réel, le réseau ou le classement face à WPF.

[Measure-Rust](../scripts/Measure-Rust.ps1) exécuté 3 fois après exclusion du premier essai. Lancement normal avec chemin en argument, restauration au même endroit par session-v1.txt. PublishedMs indique la publication de la liste, RevealInternalMs la levée du masquage de la fenêtre principale. Ces indicateurs ne mesurent pas extérieurement le délai avant interaction. Mémoire et CPU cumulé du seul processus principal à l’instant de collecte. [Measure-Interaction](../scripts/Measure-Interaction.ps1) exécuté 2 fois après un essai préliminaire, 48 images de changement d’onglet et 360 de défilement. RenderMs mesure le rendu et IntervalMs l’intervalle. 19 lignes affichées. Tableau en médiane / P95 / maximum, durées en ms.

| Élément | Au départ | Nouvelle mesure |
|---|---:|---:|
| startup ContextMs | 376.92 / 604.55 / 604.55 | 361.507 / 376.679 / 376.679 |
| startup RevealInternalMs | 550.875 / 815.959 / 815.959 | 558.703 / 571.228 / 571.228 |
| startup PublishedMs | 497.816 / 758.704 / 758.704 | 462.667 / 478.511 / 478.511 |
| startup EnumMs | 36.864 / 39.991 / 39.991 | 35.703 / 38.988 / 38.988 |
| startup SortMs | 59.459 / 88.889 / 88.889 | 61.548 / 64.139 / 64.139 |
| startup WorkingSetMiB | 127.527 / 129.082 / 129.082 | 129.629 / 130.184 / 130.184 |
| startup PrivateMiB | 128.566 / 128.734 / 128.734 | 128.77 / 128.777 / 128.777 |
| startup CpuMs | 937.5 / 1000 / 1000 | 1015.625 / 1078.125 / 1078.125 |
| startup ExeBytes | 21719040 / 21719040 / 21719040 | 22022656 / 22022656 / 22022656 |
| restore RevealInternalMs | 512.822 / 579.218 / 579.218 | 542.396 / 579.827 / 579.827 |
| restore PublishedMs | 454.46 / 458.11 / 458.11 | 485.256 / 496.151 / 496.151 |
| restore WorkingSetMiB | 127.422 / 130.238 / 130.238 | 127.777 / 128.891 / 128.891 |
| restore PrivateMiB | 128.379 / 129.504 / 129.504 | 128.305 / 128.34 / 128.34 |
| tab RenderMs | 1.092 / 1.473 / 1.605 | 1.063 / 1.288 / 1.358 |
| tab IntervalMs | 16.41 / 18.764 / 20.052 | 16.587 / 19.418 / 19.507 |
| scroll RenderMs | 0.994 / 1.415 / 1.644 | 1.094 / 1.457 / 1.987 |
| scroll IntervalMs | 16.661 / 17.716 / 20.834 | 16.669 / 17.396 / 22.664 |

### Coût de la colonne Étiquettes et de l’accessibilité

Le changement inclut l’affichage par défaut des étiquettes. Avant optimisation, essai préliminaire avec médianes de rendu en défilement de 0.994 → 1.275 ms et intervalles de 16.661 → 16.659 ms. En parallèle d’un autre scénario, médiane de rendu de 1.342 ms et maximum de 10.671 ms. Nouveaux essais isolés en inversant l’ordre. Suppression de la conversion de chemin sans étiquette et du tableau intermédiaire lors de la concaténation des noms. Description UIA de colonne et aide partagent la traduction.

Avec [Test-DesktopAutomation](port-audit/scripts/Test-DesktopAutomation.ps1) et -Observe, parcours du sous-arbre de la première liste après ouverture d’un dossier de 1,000 éléments en mode Détails. TreeMs inclut appels UIA dans PowerShell, lecture des identifiants individuels et extraction des lignes. CPU au repos égal au temps CPU du processus principal pendant 2 secondes divisé par la durée (1 cœur logique = 100%). Client UIA connecté dès le démarrage, tâches de fond possibles. Un seul essai par condition ne permet pas de généraliser ces proportions.

| Condition | TreeMs au départ | TreeMs avant optimisation | CPU au départ | CPU avant optimisation |
|---|---:|---:|---:|---:|
| Clair, un volet, par défaut | 84.2 | 91.8 | 1.55% | 1.55% |
| Sombre, deux volets, par défaut | 94.3 | 205.2 | 3.11% | 6.94% |
| Sombre, deux volets, étiquettes explicitement masquées | 94.6 | 88.6 | 3.87% | 0.78% |
| Sombre, deux volets, étiquettes explicitement affichées | 124.8 | 204.8 | 3.10% | 0.77% |

### Repères par opération

Même série de modifications avant optimisation. Lancement Release de interop::tests::peer en mode bench avec profil dédié. 10 essais hors premier, médiane / P95 (maximum) en ms. Lecture des paramètres 1.025 / 1.131, lecture de session 0.086 / 0.176, enregistrement des paramètres 11.598 / 16.677, consultation SQLite 0.450 / 0.610, modification des attributions 4.205 / 7.203. L’optimisation UIA ne modifie pas ce chemin.

[Measure-WorkflowTests](port-audit/scripts/Measure-WorkflowTests.ps1) a exécuté chaque test Release une fois en préparation puis 5 fois pour mesure. Médiane / P95 (maximum) par scénario incluant lancement du processus, création des données, attente, vérification et arrêt. Le délai propre à chaque action n’est pas isolé et certains tests n’ont pas d’équivalent antérieur.

| Scénario | Médiane en ms | P95 ms |
|---|---:|---:|
| Navigation par saisie automatique | 66.50 | 72.02 |
| Nouvel onglet, filtres indépendants et changement d’onglet | 53.27 | 57.44 |
| Première division | 54.48 | 60.84 |
| Masquage du volet droit, enregistrement, nouvelle division et rechargement | 462.35 | 487.30 |
| Filtrage en cours de chargement et réévaluation après renommage | 70.29 | 78.98 |

### Interprétation et questions ouvertes

- Série finale de mesures consécutives. Démarrage normal de la version initiale à la nouvelle, restauration en ordre inverse. Levée du masquage +7.828 ms au démarrage normal et +29.574 ms en restauration. Au démarrage normal, Working Set +2.102 MiB, Private Bytes +0.204 MiB et liste publiée 35.149 ms plus tôt. 3 essais ne suffisent pas pour conclure. Les deux versions dépassent les cibles provisoires de 300 ms et 100 MiB. Aucun chemin de recherche de paramètres ajouté ni génération UIA de toutes les lignes au lancement.
- D’autres essais entre version initiale et version avant optimisation UIA donnaient 430.072 / 432.288 ms en lancement normal, 462.450 / 423.573 ms en restauration. Après optimisation, essai isolé à 642.130 et 662.793 ms. La création du contexte, l’énumération et le tri ayant également ralenti, nouvelles mesures des deux versions sur une même période. La dispersion n’exclut pas de régression de démarrage, restauration ou CPU. Prochain essai en alternance avec paramètres et colonnes identiques, en séparant initialisation et création des étiquettes par défaut en base neuve.
- Défilement final, médiane des intervalles +0.008 ms et du rendu +0.100 ms. L’affichage des étiquettes et la charge CPU diffèrent aussi, les variations ne sont donc pas imputables à la seule optimisation. L’intervalle maximal de 22.664 ms exclut toute garantie de 60 FPS constants.
- Après optimisation avec le même -Observe, 94.4 ms / 2.33% en vue divisée par défaut et 131.6 ms / 3.85% en vue simple. Le délai à deux volets baisse, la hausse à un volet reste à vérifier. Pendant la suite complète, le test d’interaction UIA donnait 297.5 ms en vue divisée et 182.7 ms en vue simple. Prochaine étape, mesurer séparément événements UIA et traitement des images pour distinguer coût des appels et temps interne.

---

<a name="shared-settings"></a>

## Mesures avant et après le partage des paramètres

[日本語](interoperability/report.md#性能測定)

Windows 11 x64, même PC, version Release. Valeurs en **médiane / 95e percentile et maximum**. Sur ces petits échantillons, le P95 selon la méthode du rang le plus proche correspond au maximum. Fichier de paramètres distinct à chaque essai, sans purge des caches ni redémarrage du système. Un essai préparatoire puis 5 mesures pour chaque condition de lancement. Même dossier de 1,000 éléments pour chaque version avant et après le changement. Les méthodes et points de mesure différents excluent toute comparaison directe des temps de démarrage WPF et Rust.

### Démarrage normal

|Indicateur|WPF avant|WPF après|Rust avant|Rust après|
|---|---:|---:|---:|---:|
|Détection du handle de fenêtre principale ms|3048.09 / 3186.48|3082.93 / 3161.73|56.89 / 65.96|54.32 / 55.15|
|Publication de la liste ms|Non mesuré|Non mesuré|417.44 / 449.51|416.73 / 451.22|
|Levée interne du masquage ms|Non mesuré|Non mesuré|468.22 / 493.33|469.49 / 491.40|
|Instant du relevé ms|4562.84 / 4690.49|4584.88 / 4668.02|1418.04 / 1464.51|1427.92 / 1460.69|
|Working Set MiB|235.93 / 236.81|239.12 / 239.91|126.31 / 130.61|126.80 / 127.09|
|Private Bytes MiB|157.76 / 158.52|159.44 / 160.93|127.54 / 128.51|129.66 / 129.72|
|Temps CPU du processus ms|5250 / 5328.12|5546.88 / 5718.75|750 / 781.25|640.62 / 671.88|
|Moyenne sur tous les processeurs logiques %|7.18 / 7.30|7.52 / 7.66|3.26 / 3.41|2.82 / 2.87|

- Pour les [mesures WPF](../scripts/Measure-InteropStartup.ps1), seul le calcul du chemin de stockage a été remplacé à des fins de test, y compris dans les anciennes sources. Ordre inversé à chaque paire et relevé 1.5 seconde après détection de MainWindowHandle. Cette compilation diffère de celle du Store.
- Pour les [mesures Rust](../scripts/Measure-Rust.ps1), l’ancien exécutable Release a été conservé sous `target/interop-before/FastExplorer.exe`. Même `-Folder` et `-RestoreSession -Repeats 5` pour les deux versions, avec `-BeforeInterop` pour l’ancienne seulement. Les deux lisaient l’ancien fichier `session-v1.txt`. Une fenêtre auxiliaire étant détectée tôt, la comparaison de l’affichage utilise la levée interne du masquage. Les deux versions ont créé 24 lignes initiales. Mémoire du seul processus principal relevée 1 seconde après publication de la liste et détection du handle. Médiane du Working Set du processus des icônes passée de 35.99 à 36.19 MiB.
- Sous WPF, +34.84 ms pour détecter le handle et +3.19 MiB de Working Set. Sous Rust, −0.71 ms pour publier la liste, +1.27 ms pour lever le masquage interne et +0.49 MiB de Working Set. Trop peu d’essais pour conclure à un gain ou exclure une régression. Les anciens objectifs Rust de 300 ms et 100 MB sont dépassés.

### Paramètres et base de données

[Test-Interop](../scripts/Test-Interop.ps1) avec `-Release -Measure`. Un essai préparatoire puis 10 mesures en microsecondes. Enregistrement avec balayage alternativement activé et désactivé. Dans une base avec 5 étiquettes système, affectation puis retrait alternés sur un chemin. WPF interroge le chemin cible, Rust importe toutes les étiquettes partagées. La portée des lectures diffère. Avant le partage, Rust n’utilisait pas cette base SQLite.

|Indicateur|WPF avant|WPF après|Rust après|
|---|---:|---:|---:|
|Lecture des paramètres|1467.5 / 63722|1308.5 / 9826|943.5 / 1426|
|Fin d’enregistrement des paramètres|4174 / 5627|9055 / 11419|8444.5 / 10474|
|Lecture SQLite|303.5 / 2314|248.5 / 3421|401.5 / 785|
|Mise à jour SQLite|312.5 / 1929|272.5 / 2470|1629.5 / 2290|

L’enregistrement WPF inclut une relecture, l’application des différences et le vidage des tampons sur disque. La médiane a augmenté d’environ 4.88 ms. Le vidage est conservé pour la sûreté des données. L’application WPF écrit en séquence en arrière-plan. Le tableau mesure l’appel synchrone depuis l’extérieur de l’application. Dans un test où un autre thread détenait le mutex des paramètres, deux demandes émises depuis le STA de WPF ont rendu la main en 4 ms au total. Les deux éléments ont été confirmés après libération. Cette observation unique ne donne aucune borne maximale pour l’attente des entrées dans l’interface.

Dans le premier prototype Rust avec partage, les médianes de lecture et de mise à jour de la base avec réouverture à chaque appel étaient de 6549.5 / 13652.5 µs. Le thread des paramètres réutilise désormais la connexion sans assouplir le mode de synchronisation. Restauration Rust sans onglet en 71 µs de médiane et 140 µs au maximum. Sous WPF, la lecture inclut la désérialisation. Les consultations distinctes des compteurs sont exclues du temps de restauration.

### Redémarrage rapide et maintien en arrière-plan (mesures historiques avant retrait)

3 essais par version avec le Test-InteropWindows de l’époque. Observation toutes les 10 ms environ depuis le début de création du processus demandeur jusqu’au retour de la fenêtre initiale avec le même handle. Fin de l’appelant vérifiée après réaffichage. Mémoire en attente relevée avant chaque demande environ 600 ms après constat de disparition. Le [script actuel](../scripts/Test-InteropWindows.ps1) mesure le réaffichage uniquement pour WPF. Les valeurs Rust ci-dessous ne permettent pas de comparer le démarrage ou la mémoire du processus actuel.

|Après modification uniquement|WPF|Rust|
|---|---:|---:|
|Réaffichage ms|301.88 / 302.22|51.82 / 52.08|
|Fin observée du processus appelant ms|323.18 / 333.67|122.39 / 122.78|
|Working Set en attente MiB|242.74 / 246.75|125.79 / 126.34|
|Private Bytes en attente MiB|152.43 / 157.79|125.14 / 125.28|

Un autre test de régression du maintien en arrière-plan WPF a relevé une fois 322 ms au réaffichage et 131 ms côté client. Le tableau inclut démarrage et arrêt et ne mesure donc pas la seule latence IPC.
