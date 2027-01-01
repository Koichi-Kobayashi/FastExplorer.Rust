# Arrêt de Rust et mise en veille de WPF

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

## Démarrage et arrêt de Rust

Rust ouvre une fenêtre dans un processus indépendant au démarrage normal, avec un dossier indiqué ou avec `Open` et `NewWindow` de la [demande de lancement v1](launch-protocol.fr.md). Le lancement n’est pas transmis à une fenêtre existante et chaque fenêtre peut être fermée séparément. La fermeture d’une fenêtre termine l’enregistrement selon les [conditions d’enregistrement de la session](session-schema.fr.md) puis met fin au processus correspondant. Rust ne se réduit pas dans la zone de notification, ne reste pas en veille masquée et ne se lance pas à l’avance à l’ouverture de session.

Dans `window_settings.json`, `KeepRunningInBackground` est réservé à WPF. Rust conserve `true`, `false` ou l’absence de clé. Même si le fichier `preferences-v1.txt` d’une ancienne version Rust contient encore `resident=true`, Rust ne reste pas en veille.

## Notification à WPF en veille sur le même profil

1. Uniquement pendant la veille masquée, la version WPF compatible détient un mutex par utilisateur, session Windows et répertoire des paramètres, et crée un événement à réinitialisation automatique pour décider de l’arrêt. L’événement s’appelle `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF`. SID est la représentation hexadécimale en majuscules du SID binaire de l’utilisateur. hash est l’identifiant du chemin de `window_settings.json` utilisé pour [l’enregistrement des paramètres](settings-schema.fr.md).
2. Après le démarrage, Rust [ouvre et signale l’événement existant](../../src/interop/launch.rs) une seule fois, dès le premier affichage réussi de la fenêtre principale. Il n’envoie rien en cas d’arguments refusés, d’échec avant l’affichage ou de mesure du démarrage. Même en l’absence d’instance en veille ou de mécanisme de notification, le démarrage normal se poursuit. Rust ne réserve pas de place en veille, ne crée pas d’événement et n’attend pas l’arrêt de WPF.
3. Après notification, WPF vérifie de nouveau via le Dispatcher qu’il détient la même place en veille et reste masqué. WPF ne se ferme normalement de lui-même que s’il est encore en veille et n’a entamé ni mise à jour ni fermeture. Une fenêtre visible, déjà réactivée ou passée à une autre veille n’est pas fermée.

Cette notification ne garantit ni le transfert d’une fenêtre ni l’exclusion mutuelle des écritures. Si les chemins de paramètres diffèrent ou si vous quittez une ancienne version WPF incompatible avec cet événement, consultez la [politique de compatibilité](compatibility-policy.fr.md). Même lorsqu’une ancienne version WPF recherche l’événement inverse `.Retire.Rust`, la version Rust actuelle ne crée aucun événement de réception.

## Redémarrage rapide de WPF et ouverture de session Windows

Avec `Open`, WPF peut se connecter à une instance en veille de la même version WPF. La place en veille est libérée au réaffichage, en cas d’échec de l’inscription dans la zone de notification ou à l’arrêt. L’icône d’aperçu peut subsister après le réaffichage. Le nombre d’icônes et le nombre de détenteurs d’une place en veille se comptent donc séparément.

Dans le fichier WPF `FastExplorer.Msix/Package.appxmanifest`, `FastExplorerStartup` est désactivé par défaut. `--startup-task` et la planification du prélancement sont réservés à WPF. Rust refuse cet argument.
