# Demande de lancement v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <strong>Français</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.fr.md) · [Spécification des données partagées](README.fr.md)

[Choix de l’implémentation et arguments](#launch) · [Arguments de lancement pris en charge](#arguments) · [Communication par implémentation](#ipc) · [Limites des garanties](#limits)

<a name="launch"></a>

## Choix de l’implémentation et arguments

Le lanceur de développement [Start-Interop.ps1](../../scripts/Start-Interop.ps1) lit dans le fichier `launch.json` du profil isolé la valeur `{"DefaultImplementation":"WPF"}`. Les valeurs admises sont WPF et Rust. En l’absence de fichier, WPF est utilisé. Le paramètre explicite -Implementation est prioritaire. Une implémentation inconnue n’est pas interprétée comme un chemin d’exécutable. Le lanceur commun qui lirait ce fichier au démarrage normal du produit, l’écran des paramètres et la distribution par le Store sont hors périmètre.

```text
--fast-launch-v1 WPF|Rust <GUID de 32 chiffres hexadécimaux> Open|NewWindow [chemin absolu du dossier]
```

- Passez les arguments séparément. Si la cible diffère de l’implémentation appelée, si les arguments v1 sont invalides ou si le chemin est relatif, le code de sortie est 2. L’identifiant de demande sert au diagnostic et ne permet pas une déduplication persistante. Le lancement ne bascule pas automatiquement sur une autre implémentation.
- Dans WPF, `Open` recherche une instance WPF en veille. Si celle-ci accepte la demande, le processus appelant se termine. L’identifiant du processus lancé diffère alors de celui qui affiche la fenêtre. En l’absence d’instance en veille, en cas de refus ou d’échec de communication, une nouvelle fenêtre s’affiche. `NewWindow` évite le transfert.
- Rust ouvre un processus indépendant avec `Open` comme avec `NewWindow`. Il en va de même au démarrage normal sans argument ou avec un dossier. Les traitements internes tels que le transfert d’onglets ou le changement de langue ont leurs propres points d’entrée. La v1 ne transmet ni exécution de fichier, ni association de fichiers, ni commande arbitraire, ni demande de mise à jour.

<a name="arguments"></a>

## Arguments de lancement pris en charge

| Usage | Version WPF | Version Rust |
| --- | --- | --- |
| Démarrage normal | Sans argument ou avec un dossier. Une fenêtre WPF en veille peut être réutilisée | Mêmes arguments, toujours un lancement indépendant |
| Lanceur de développement | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| Ouverture d’un onglet dans une autre fenêtre | `--single-tab [emplacement] [--position X,Y]` | Ce format est également accepté. Sans emplacement, l’accueil s’affiche. La session ordinaire enregistrée n’est ni restaurée ni écrasée |
| Transfert interne d’onglets Rust | Inutilisé | `--receive-tab [--position X,Y]` et entrée standard. Position en pixels physiques |
| Redémarrage interne de Rust après changement de langue | Inutilisé | `--restart-window` et entrée standard |
| Reprise après une mise à jour du Store | `--store-restart` | `--rust-store-restart-v1` et ticket de reprise dédié. Les tickets WPF sont refusés |
| Mise en veille à l’ouverture de session | `--startup-task` | Argument refusé |
| Processus auxiliaires | `--shell-overlay-worker` | `--shell-icon-worker`, `--network-worker`. L’argument WPF est refusé |

`--single-tab` assure la compatibilité avec les appels internes de WPF. Rust accepte uniquement les chemins absolus de lecteur ou UNC et les chemins virtuels reconnus. Les emplacements multiples, options inconnues, chemins de périphériques et coordonnées invalides sont refusés avec le code de sortie 2. Les positions peuvent être négatives ou fractionnaires. Les coordonnées logiques WPF sont converties en pixels physiques selon les DPI du système et la fenêtre est ajustée à l’écran le plus proche. Une option `--position` isolée est refusée. Le démarrage normal ne nécessite aucun argument interne.

<a name="ipc"></a>

## Communication par implémentation

Les deux implémentations partagent les arguments de lancement. La communication permettant de réutiliser une fenêtre en veille au démarrage reste interne à WPF.

**WPF** recherche parmi les processus de même nom et de la même session ceux dont l’événement `Local\FastExplorer.Resident.{scope}.{pid}` est à l’état signalé. Pour calculer scope, on joint par des barres verticales la chaîne SID, le numéro de session et le chemin absolu de l’exécutable en majuscules. On encode le résultat en UTF-8 et on retient les 24 premiers chiffres hexadécimaux en majuscules de son SHA-256. Uniquement si un répertoire de test est indiqué, on ajoute avant le hachage une barre verticale et le chemin absolu de ce répertoire en majuscules.

Le canal nommé `FastExplorer.Resident.{scope}.{pid}` utilise CurrentUserOnly. Le délai de connexion est de 150 ms, le délai total de 2 secondes côté émetteur et de 1,5 seconde côté destinataire. Une longueur signée sur 4 octets en ordre petit-boutiste précède une charge utile de 32 768 octets au maximum. Les deux premiers octets indiquent la version 1 et l’absence ou la présence d’un chemin (0/1). Le reste est en UTF-8. La réponse tient sur un octet, 1 pour l’acceptation et 0 pour le refus. Les valeurs existantes shell: et tag: restent traitées uniquement dans WPF.

**Rust** avertit WPF en veille sur le même profil au moyen de [l’événement `.Retire.WPF`](resident-process.fr.md) uniquement après le premier affichage réussi de la fenêtre principale. WPF décide de quitter ou non. La communication permettant de déplacer un onglet vers une fenêtre Rust déjà ouverte est indépendante de cette notification et de la demande de lancement.

<a name="limits"></a>

## Limites des garanties

Le périmètre est limité au même utilisateur, à la même session et au même profil. L’événement seul ne prouve pas la signature de l’émetteur. Les connexions d’autres utilisateurs, l’usurpation par un autre processus du même utilisateur, la réutilisation d’un PID et la perte de réponses n’ont pas fait l’objet de tests exhaustifs. Sur le canal WPF, la perte d’une réponse juste après acceptation peut entraîner un doublon. Le lanceur officiel devra enregistrer les identifiants de demande côté destinataire, permettre la consultation des résultats et vérifier le jeton de l’émetteur, l’identité du package et les droits d’accès. Il ne devra pas renvoyer de demande selon l’ancien protocole.
