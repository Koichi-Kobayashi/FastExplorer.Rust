<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

<p align="center">
  <img src="docs/readme/de/cover.jpg" width="100%" alt="Fast Explorer — Dateimanager in Rust für Windows 11">
</p>

<p align="center">
  <strong>Häufig genutzte Ordner in Tabs gruppieren und beim Kopieren Quelle und Ziel nebeneinander sehen.</strong><br>
  Fast Explorer ist ein Dateimanager für Windows 11, den wir in Rust entwickeln.
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT-Lizenz"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>Download und Build</strong></a> ·
  <a href="docs/guide.de.md">Anleitung</a> ·
  <a href="CHANGELOG.de.md">Änderungen</a> ·
  <a href="docs/performance.de.md">Leistungsmessung</a> ·
  <a href="docs/feature-matrix.de.md">Stand der WPF-Portierung</a>
</p>

> [!IMPORTANT]
> **Wenn Sie die WPF-Version verwenden**
>
> Beim regulären Start teilen sich beide Versionen Einstellungen, Favoriten, Tabs, Tags und Spaltenbreiten. Die veröffentlichte WPF-Version schützt noch nicht vor Konflikten bei gleichzeitigen Schreibzugriffen. Beenden Sie auch im Hintergrund laufende WPF-Instanzen und sichern Sie Ihre Einstellungen. Verwenden Sie beim ersten Start ein [separates Testprofil](#try-it).

Die Spezifikation der gemeinsamen Daten und die ausführlichen Prüfberichte sind auf Japanisch verfügbar.

## Tabs nach Aufgabe gruppieren

Fassen Sie die Ordner der einzelnen Aufnahmeorte unter „Reise nach Shinshu“ zusammen. Ordner für die Bildbearbeitung und die Druckabgabe gehören in die Gruppe „Fotobuch Herbst“. Klicken Sie mit der rechten Maustaste auf einen Tab, um der Gruppe einen Namen und eine Farbe zu geben. Ein Klick auf die Überschrift klappt die gesamte Gruppe ein.

<img src="docs/readme/de/tabs.jpg" width="100%" alt="Fast Explorer im hellen Design mit blauen und orangefarbenen vertikalen Tabgruppen neben der Fotoliste aus Kamikochi">

Mit den Pfeilen in der Titelleiste navigieren Sie durch den Verlauf Ihrer Tab-Auswahl. <kbd>Strg</kbd> + <kbd>Umschalt</kbd> + <kbd>T</kbd> öffnet einen geschlossenen Tab wieder, einschließlich Filter und Scrollposition. [Mit Tabs arbeiten](docs/guide.de.md#guide-vertical-tabs)

## Zwei Ordner nebeneinander anzeigen

Lassen Sie links die Fotos geöffnet, während Sie rechts den Ordner für die Druckabgabe des Fotobuchs suchen. Beide Seiten haben eigene Tabs, einen eigenen Navigationsverlauf und eine eigene Auswahl.

<img src="docs/readme/de/split.jpg" width="100%" alt="Fast Explorer im dunklen Design mit geteilter Ansicht. Links die Fotos aus Kamikochi, rechts die Projektdateien des Fotobuchs">

Die Schaltfläche für die geteilte Ansicht in der Symbolleiste schaltet zwischen einer und zwei Seiten um. Ziehen Sie eine Datei auf die andere Seite und halten Sie zum Kopieren <kbd>Strg</kbd> gedrückt. Auf demselben Laufwerk können Sie die Datei mit <kbd>Umschalt</kbd> verschieben. Wenn Sie eine Datei von einem anderen Laufwerk in die Dateiliste der Rust-Version ziehen, wird sie auch mit <kbd>Umschalt</kbd> kopiert. [Geteilte Ansicht und separate Fenster](docs/guide.de.md#guide-split-view)

## Mit der Tastatur arbeiten

| Aufgabe | Bedienung |
| --- | --- |
| Nur JPG-Fotos anzeigen | <kbd>Strg</kbd> + <kbd>F</kbd> drücken und `*.jpg` eingeben. <kbd>Esc</kbd> hebt den Filter auf. |
| Bilder und Textdateien ansehen | Mit <kbd>Alt</kbd> + <kbd>P</kbd> die Vorschau öffnen und mit <kbd>↑</kbd> und <kbd>↓</kbd> zwischen Dateien wechseln. |
| Eine Datei in einen häufig verwendeten Ordner einsortieren | Eine Datei auswählen und zweimal die <kbd>Leertaste</kbd> drücken. Ziel auswählen und mit <kbd>Enter</kbd> bestätigen. |
| Den Namen ändern und die Dateierweiterung beibehalten | Mit <kbd>F2</kbd> den Namen direkt in der Zeile bearbeiten. <kbd>Enter</kbd> bestätigt die Änderung, <kbd>Esc</kbd> verwirft sie. |
| ZIP- oder 7z-Archive entpacken | Mit <kbd>Strg</kbd> + <kbd>E</kbd> das Ziel wählen oder mit <kbd>Strg</kbd> + <kbd>Umschalt</kbd> + <kbd>E</kbd> das intelligente Entpacken starten. |
| Nur rechts nach Änderungsdatum sortieren | In der geteilten Ansicht `/R sort date` ausführen. `/help` zeigt alle Befehle. |

[Alle Tastenkombinationen](docs/guide.de.md#guide-shortcuts) · [Farbige Tags](docs/guide.de.md#guide-tags) · [Git-Status](docs/guide.de.md#guide-overlays) · [Rückgängig machen und wiederholen](docs/guide.de.md#guide-history) · [Designs und Hintergrundbilder](docs/guide.de.md#guide-settings)

<a id="benchmarks"></a>

## Einen Ordner mit 100.000 Einträgen öffnen

Fast Explorer liest und sortiert die Einträge im Hintergrund und zeichnet nur die sichtbaren Zeilen. Für die Messung haben wir eine Sitzung wiederhergestellt, in der ein Ordner mit 100.000 Einträgen geöffnet war.

<table align="center">
  <tr>
    <th>Einträge einlesen</th>
    <th>Sortieren</th>
    <th>Vom Startaufruf bis zum Protokolleintrag für die Darstellung</th>
    <th>Erste Darstellung</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 Zeilen</strong> / 100.000 Einträge</td>
  </tr>
</table>

Gemessen unter Windows 11 x64 mit dem Release-Build der Rust-Version `2ff73ad`, einem Tab in der Detailansicht und aktivierten Shell-Symbolen. Die Zeiten sind die Mediane aus fünf Warmstarts. Der Protokolleintrag entsteht, sobald die Zeichenbefehle zusammengestellt sind. Die Zeit bis zur sichtbaren Ausgabe oder bis zum ersten möglichen Benutzereingriff ist darin nicht enthalten.

Der Median des Arbeitssatzes (Working Set) des Hauptprozesses lag bei **151,4 MiB**. Ein Vergleich mit der aktuellen WPF-Version unter identischen Bedingungen steht noch aus. [Messbedingungen, Ergebnisse und Anleitung zum Nachmessen](docs/performance.de.md#100k) · [Messungen vor und nach Einführung der gemeinsamen Einstellungen](docs/performance.de.md#shared-settings)

<a id="try-it"></a>

## Ausprobieren

### [v0.4.0 Vorabversion](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

Laden Sie `FastExplorer.exe` herunter. Öffnen Sie im Downloadordner ein neues PowerShell-Fenster und führen Sie die folgenden Befehle aus. Die Testeinstellungen werden separat gespeichert. Dateiaktionen wirken sich direkt auf Ihre Dateien aus. Verwenden Sie daher Kopien. Schließen Sie das PowerShell-Fenster nach dem Test.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### Entwicklungsumgebung

- Windows 11 x64 und ein Grafiktreiber mit OpenGL-Unterstützung
- Visual Studio Build Tools mit der Workload „Desktopentwicklung mit C++“, dem MSVC-Toolset für x64 und dem Windows SDK
- rustup und [Rust 1.100.1](rust-toolchain.toml)
- PowerShell 7 für die folgenden Schritte und die Messskripte

### Kompilieren und zum ersten Mal starten

Führen Sie die Befehle im Stammverzeichnis des Repositorys aus. Sie legen unter `measurements` ein separates Einstellungsverzeichnis und einen leeren Arbeitsordner an. Das [Startskript für die Entwicklung](scripts/Start-Interop.ps1) öffnet die Rust-Version in einem neuen Fenster.

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "Kompilierung fehlgeschlagen" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Um mit demselben Profil neu zu starten, führen Sie im selben PowerShell-Fenster die letzte Zeile erneut aus. Das separate Profil trennt nur die Einstellungen. Änderungen an Dateien wirken sich direkt auf die geöffneten Dateien aus. [Hinweise zur gemeinsamen Nutzung mit der WPF-Version](docs/interoperability/README.md)

<details>
<summary><strong>Auf einem frisch installierten Windows 11 starten</strong></summary>

Kopieren Sie `target\release\FastExplorer.exe` auf einen PC mit einem OpenGL-fähigen Grafiktreiber. Windows App Runtime, .NET und Rust müssen auf dem Zielrechner nicht installiert sein.

Beim normalen Start per Doppelklick liest und schreibt die Anwendung die gemeinsamen Daten in `%LOCALAPPDATA%\FastExplorer`. Um einen Startordner anzugeben, führen Sie in PowerShell `& .\FastExplorer.exe 'C:\Arbeitsordner'` aus.

Fast Explorer bevorzugt Segoe UI für lateinische Buchstaben und Ziffern sowie Yu Gothic UI für Japanisch. Fehlende japanische Schriftarten können Sie über die Spracheinstellungen von Windows ergänzen. Ist Yu Gothic UI nicht verfügbar, sucht die Anwendung zuerst nach Meiryo UI und danach nach MS UI Gothic. Emojis erscheinen einfarbig.

</details>

<details>
<summary><strong>Qualitätsprüfungen und Build für eine bestimmte Zielplattform</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

Mit expliziter Zielplattform liegt die ausführbare Datei unter `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`. Die mitgelieferten Skripte verwenden `target\release\FastExplorer.exe`, den Ausgabepfad für Builds ohne explizite Zielplattform.

</details>

## Projekt

[Anleitung zur Veröffentlichung](docs/release.md) · [PowerShell-Skript für die Veröffentlichung](scripts/Publish-Release.ps1)

Wir portieren die [WPF-Version von Fast Explorer](https://github.com/Koichi-Kobayashi/FastExplorer) nach Rust und behalten die vertraute Bedienung bei. Die Oberfläche nutzt [egui](https://docs.rs/egui/0.38.1/egui/) und [eframe](https://docs.rs/eframe/0.38.1/eframe/) mit OpenGL. Für Dateioperationen und Kontextmenüs arbeitet Fast Explorer mit der Windows-Shell zusammen.

[Architektur und Roadmap](docs/architecture.md) · [Funktionsübersicht](docs/feature-matrix.de.md) · [Spezifikation der gemeinsamen Daten](docs/interoperability/README.md) · [Untersuchung zur früheren Windows-Reactor-Version](docs/reactor-limitations.md)

[MIT-Lizenz](LICENSE)
