# Maintien de la compatibilité et retour à la version précédente

<p align="center">
  <a href="compatibility-policy.md">日本語</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.en.md">English</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.es.md">Español</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="compatibility-policy.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

La spécification commune de référence se trouve dans docs/interoperability du dépôt FastExplorer.Rust. WPF indique la révision de cette spécification. Rust intègre le même DDL à la compilation. Le contenu de sqlite_master dans les fichiers data.db produits par les deux implémentations est comparé. Examinez en même temps le DDL du code WPF et les changements de la base des largeurs de colonnes. Il est inutile de publier une spécification distincte ou de distribuer une DLL commune.

## Critères de modification

1. Ajoutez des clés JSON facultatives sans changer les valeurs par défaut de l’ancien format. Ignorez les valeurs non prises en charge et conservez-les lors de l’enregistrement d’autres paramètres. Définissez des clés stables comme les identifiants ou les chemins avant de partager des tableaux. En cas de renommage ou de changement de type modifiant le sens, prévoyez une période de lecture des anciennes clés.
2. Les paramètres WPF actuels n’ont pas de numéro de version. Pour toute évolution incompatible, préparez un fichier distinct ou une nouvelle section explicitement versionnée. Maintenez les deux formats jusqu’à pouvoir empêcher les anciens processus de réécrire leurs données. Gardez ensemble les éléments à mettre à jour en bloc, comme les tableaux d’onglets.
3. La base partagée reste en v1. Même un simple ajout exige des tests de lecture et d’intégrité avec les deux implémentations et la dernière version publiée. Mettez à jour le DDL et les tests ensemble. N’effectuez aucune modification destructive, réinitialisation implicite ou suppression non autorisée des anciens formats.
4. Séparez les points d’entrée IPC par version. Ne transmettez aucun argument v1 aux anciens exécutables incapables de traiter les demandes de lancement actuelles. Le lanceur vérifie la disponibilité de l’implémentation avant de l’appeler. Ne changez pas la signification des canaux nommés existants.

## Déploiement et retour à la version précédente

- Examinez d’abord les modifications de WPF et vérifiez que la mise à jour depuis la version publiée préserve les paramètres, les étiquettes et la session. Rendez ensuite Rust disponible au choix en gardant WPF par défaut. La version WPF antérieure aux corrections ne conserve pas les données JSON inconnues, ne fusionne pas les paramètres modifiés et ne gère pas les notifications d’arrêt en veille. Ne l’utilisez pas pour les tests d’écriture simultanée.
- Au démarrage normal, Rust accède à l’emplacement existant de WPF. Avant de passer à une utilisation réelle, vérifiez que toutes les fenêtres sont fermées, que les instances de WPF ou d’un ancien Rust en veille dans la zone de notification sont arrêtées et que toutes les écritures sont terminées. Sauvegardez ailleurs l’intégralité des deux emplacements. Pour une base SQLite active, employez une méthode garantissant la cohérence, comme l’API de sauvegarde.
- La version Rust actuelle se termine à la fermeture et préserve le paramètre de veille de WPF. Après un démarrage et un premier affichage réussis, elle [avertit WPF en veille sur le même profil](resident-process.fr.md). WPF décide de quitter ou non. Même si la notification réussit, vérifiez l’arrêt effectif avant de changer de version.
- Pour revenir en arrière, quittez Rust normalement puis lancez directement la version WPF corrigée. Aucune conversion inverse de la base n’est nécessaire. Si seule l’ancienne version WPF est disponible, vérifiez d’abord le fonctionnement sur une copie à l’abri des conflits. En cas de corruption des paramètres, arrêtez les écritures, préservez séparément le fichier concerné, ses sauvegardes et les fichiers temporaires, puis vérifiez la dernière copie en bon état. Ne remplacez pas automatiquement le fichier principal par un fichier temporaire non vérifié.
- Sous MSIX, placez les exécutables de même nom dans des répertoires distincts. Vérifiez la redirection des données du package, les chemins physiques avant et après mise à jour, l’inscription de StartupTask et sa désactivation par le système, les associations de fichiers et les tickets de reprise du Store. Avant une diffusion générale, il reste à vérifier la conservation des attributs d’onglets, le signalement des conflits de paramètres, la prévention des doublons en cas de renvoi et l’utilisation simultanée prolongée, puis à mesurer à nouveau les performances.
