# Interopérabilité des versions WPF et Rust de Fast Explorer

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

[README](../../README.fr.md) · [Architecture et feuille de route](../architecture.fr.md) · [Étude de l’ancienne version sous Windows Reactor](../reactor-limitations.fr.md)

Ce dossier contient la spécification commune de référence. Elle concerne Windows 11 x64 et les versions de développement basées sur WPF `6dd0b8c` et Rust `7e6308f`.

**À ce stade, réservez les essais aux profils isolés.** Au démarrage normal, le code de production Rust lit et écrit les paramètres et bases de données existants de la version WPF. Les modifications WPF sont déjà intégrées au dépôt FastExplorer. Le [correctif de reproduction des tests](wpf.patch) sert à créer une copie de test depuis le commit de départ. Il est inutile de le réappliquer à une copie de travail déjà à jour. La version WPF antérieure aux corrections ne participe ni à la prévention commune des conflits ni à la gestion de la veille. Avant toute utilisation simultanée avec des données réelles, consultez les consignes de [déploiement et de retour à la version précédente](compatibility-policy.fr.md).

|Sujet|Référence|
|---|---|
|Première mise en œuvre du socle commun et résultats des tests et mesures de l’époque|[Rapport de mise en œuvre et de validation en japonais](report.md)|
|Emplacements, propriétés, valeurs par défaut, éléments inconnus, historique et exclusion mutuelle|[Paramètres et favoris](settings-schema.fr.md)|
|Onglets, groupes, volets et conflits d’enregistrement|[Session](session-schema.fr.md)|
|Tables, types, contraintes et données initiales|[SQLite](sqlite-schema.fr.md), [DDL des étiquettes](data-v1.sql), [DDL des largeurs de colonnes](widths-v1.sql)|
|Verrous, WAL, connexions et migration|[Accès simultané](sqlite-concurrency.fr.md), [Informations de compilation de SQLite](sqlite-options.txt)|
|Choix de l’implémentation, format des demandes, IPC et gestion des échecs|[Démarrage](launch-protocol.fr.md)|
|Fermeture de la fenêtre, notification à WPF et ouverture de session Windows|[Arrêt de Rust et mise en veille de WPF](resident-process.fr.md)|
|Reproduction des tests et cas restant à vérifier|[Liste des tests (en japonais)](test-matrix.md)|

## Démarrage sans données réelles

Préparez les exécutables de test selon les [instructions de compilation et de validation (en japonais)](test-matrix.md), puis créez un profil comme indiqué ci-dessous. Ce sont les versions de test locales qui démarrent. Le lanceur de développement ne modifie ni l’écran des paramètres ni l’inscription au démarrage de Windows.

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Pour vérifier la restauration de session, omettez `-Folder`. Avec ou sans `-NewWindow`, Rust démarre indépendamment et se termine à la fermeture de la fenêtre. Même si le redémarrage rapide est activé dans WPF, Rust ne reste pas en veille.

Les deux processus utilisent le même FAST_EXPLORER_SETTINGS_DIR. Limitez impérativement les opérations sur les fichiers au dossier de test. L’isolation du dossier des paramètres ne restreint pas les droits d’accès aux fichiers accordés par le système d’exploitation.
