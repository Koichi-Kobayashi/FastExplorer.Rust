# Étude de Windows Reactor 0.100.0

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.fr.md) · [Architecture et feuille de route](architecture.fr.md) · [Spécification des données partagées](interoperability/README.fr.md)

> Cette étude porte sur l’ancienne version qui utilisait Windows Reactor (`4826d90`). La version actuelle repose sur [egui et eframe](architecture.fr.md). Les exigences relatives à Windows App Runtime indiquées ci-dessous concernent uniquement l’ancienne version.

Nous avons figé la dépendance à la version `windows-reactor 0.100.0` publiée via Cargo. Le fichier `.cargo_vcs_info.json` de la crate publiée renvoie au commit Microsoft `a57cc321bfdbac6bb98c488ba49f399da8fcb98a`. La branche de développement diffère de la version publiée, notamment pour `window_frame`. [API publique](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [Exemples du commit correspondant](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| Élément | Choix pour la version 0.100.0 |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Définition d’un Message typé dans Component et raccordement des événements des contrôles via ViewContext |
| Traitement en arrière-plan | `spawn_background_with_rejection` et `CancellationToken` |
| WindowRef | L’interface publique sert surtout à ouvrir et fermer les fenêtres. Aucune API publique ne permet de récupérer le HWND brut ou un objet XAML quelconque |
| TitleBar, TabView, barre d’outils | Contrôles natifs pour le titre et les onglets. Barre d’outils composée de Grid et Button selon la disposition de la version WPF. Dans les lignes et la barre d’outils, les boutons cliquables se superposent aux icônes et au texte pour éviter que leurs marges internes ne tronquent le contenu |
| NavigationView, SplitView | SplitView permet d’organiser plus librement le contenu et le volet de navigation |
| TreeView | La version 0.100.0 permet de détecter l’activation d’un élément. Des boutons de développement à chaque niveau chargent les sous-dossiers à la demande |
| ListView, ItemsRepeater, VirtualSource | La version publiée de ListView ne permet pas d’affecter une VirtualSource. ItemsRepeater est donc placé dans un ScrollViewer de hauteur limitée. L’application gère la sélection |
| BreadcrumbBar | Le fil d’Ariane natif donne accès aux niveaux parents. La notification de clic de l’API publique renvoyant le texte affiché, les libellés distinguent les niveaux homonymes et la navigation utilise le PathBuf d’origine |
| KeyAccelerator | Ctrl+R passe par l’API publique. Les touches et modificateurs disponibles étant limités, Ctrl+T et les raccourcis similaires utilisent un hook Win32 limité au thread de l’interface de cette application |
| Menu contextuel | Les menus de cette version de Reactor s’ouvrent sur un clic ordinaire. Le clic droit sur les lignes de fichiers utilise donc un menu contextuel Win32. Les menus additionnels des extensions du Shell enregistrées par l’Explorateur sont exclus |
| Glisser-déposer | Les StorageItems reçus par le contrôle Border de Reactor sont transmis au Shell pour copie. Le prototype accepte notamment les dépôts depuis l’Explorateur |
| Mode clair ou sombre, Mica | `WindowVisuals` active Mica. `on_color_scheme` bascule entre les couleurs par défaut de la version WPF. L’arrière-plan n’affecte pas les listes et barres de commandes opaques |
| Distribution | Dépendante du framework. Les métadonnées fournies avec 0.100.0 exigent au minimum le runtime x64 2.4.0. `windows-reactor-setup::as_self_contained` de la même version permet une distribution autonome |

Les traitements en arrière-plan et la virtualisation s’inspirent de `virtual/src/lib.rs` et de `samples/examples/async_state.rs` dans le commit retenu. La version publiée du framework ne donne pas accès aux éléments natifs. La feuille de route ne prévoit pas de liaisons COM personnalisées ni de solutions dépendantes des structures internes de Windows Reactor. [Exemple de virtualisation](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [Déploiement du runtime](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Pour atteindre la parité avec l’Explorateur, il reste à développer et à tester les menus contextuels de toute extension du Shell, les superpositions et miniatures par fichier et l’annonce de la sélection par les lecteurs d’écran. Le défilement par Début/Fin, Ctrl+A, Ctrl+T/W/Tab et Échap lors du renommage ont été vérifiés sur une machine réelle. Les scénarios complets du Presse-papiers avec l’Explorateur, de la corbeille et du dépôt n’y ont pas encore été testés.
