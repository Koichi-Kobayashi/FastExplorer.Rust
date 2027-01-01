# Fast Explorer – Änderungen

<p align="center">
  <a href="CHANGELOG.md">日本語</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.en.md">English</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="CHANGELOG.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.hi.md">हिन्दी</a>
</p>

[README](README.de.md) · [Anleitung](docs/guide.de.md) · [Stand der WPF-Portierung](docs/feature-matrix.de.md)

Die wichtigsten Änderungen der Rust-Version, beginnend mit der neuesten Version. Die Daten kennzeichnen Meilensteine der Entwicklung.

## 0.4.0 — 2027-01-01

### Vor dem Testen der Vorabversion

- Diese Version ist zum Testen gedacht. Sichern Sie Ihre Einstellungen und testen Sie mit Kopien wichtiger Dateien.
- Wenn Sie dieselben Einstellungen wie in der veröffentlichten WPF-Version verwenden, beenden Sie diese vor dem Start, auch wenn sie im Hintergrund läuft.

Beim normalen Start verwenden die Rust- und die WPF-Version dieselben Einstellungen. Beenden Sie beide Anwendungen. Kopieren Sie die vollständigen Ordner mit den gemeinsamen Einstellungen und Datenbanken (in der Regel `%LOCALAPPDATA%\FastExplorer`) sowie den zusätzlichen Rust-Einstellungen (in der Regel `%LOCALAPPDATA%\FastExplorer.Rust`) an einen anderen Ort. Die Store-Version kann einen anderen Pfad verwenden. Die Daten werden nicht automatisch übernommen.

Um die Anwendung mit einem eigenen Testprofil auszuprobieren, öffnen Sie PowerShell im Ordner der heruntergeladenen Programmdatei und führen Sie die folgenden Befehle aus. Dateiaktionen wirken sich weiterhin auf Ihre tatsächlichen Dateien aus.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

Sobald Sie das PowerShell-Fenster schließen, gilt der abweichende Pfad für künftige Starts nicht mehr.

### Tabs und Einstellungen

- Beim Schließen des Fensters wird die Rust-Version beendet. Die Einstellung für den Hintergrundbetrieb der WPF-Version bleibt erhalten.
- Tabs werden beim Start schneller wiederhergestellt. In beiden Bereichen öffnen sich auch Tabs für Tags mit japanischen Namen wieder.
- Ziehen Sie einen Tab in ein anderes Fenster, um ihn zu verschieben. Geschlossene Tabs lassen sich im ursprünglichen Bereich wieder öffnen.

### Dateiaktionen

- Beim Kopieren und Verschieben können Sie den Fortschritt verfolgen und den Vorgang abbrechen. Hat eine andere App die Datei verschoben, versucht Fast Explorer nicht mehr, sie am Ursprungsort erneut zu löschen.
- Sie können mehrere ZIP- und 7z-Archive auf einmal entpacken und gleichnamige Dateien vor dem Überschreiben prüfen.
- Im Papierkorb können Sie den ursprünglichen Ort und den Löschzeitpunkt prüfen und ausgewählte Elemente wiederherstellen.
- Sie können nach der Spalte „Tags“ sortieren und in den Ergebnissen der Tag-Suche mehrere Elemente auswählen.

### Verbesserungen und Fehlerbehebungen

- Die Navigation mit der Vorwärtstaste der Maus und der Rücktaste wurde korrigiert. Ein Klick außerhalb des Eingabefelds bricht das Umbenennen ab.
- Die Statussymbole von OneDrive haben nun unabhängig von der Freigabe dieselbe Größe und Position.
- Das Ablegen in einem anderen Tab oder Bereich funktioniert nun auch bei Pfaden mit gemischten Schrägstrichen und umgekehrten Schrägstrichen.

### Bekannte Einschränkungen

- Beim Ziehen von einem anderen Laufwerk in die Dateiliste der Rust-Version werden Elemente auch mit gedrückter Umschalttaste kopiert. Das Erstellen von Verknüpfungen durch Ziehen mit Alt wird nicht unterstützt.
- Wird die Benachrichtigung über das Verschieben abgelehnt, bricht der Vorgang aus der WPF-Version ab. Halten Sie beim Ziehen Strg gedrückt, um die Elemente zu kopieren.
- Warten Sie beim Ziehen vieler Elemente, bis das Ziel angezeigt wird, bevor Sie die Maustaste loslassen. Bereits übertragene Elemente bleiben beim Abbrechen am Ziel.
- Wenn Sie eine Tab-Gruppe in der Mitte der Liste auflösen und mehrmals speichern, können zusätzliche Attribute, die die Rust-Version nicht erkennt, auf eine andere Gruppe übertragen werden.

Die Tests mit aktiver OneDrive-Synchronisierung, Netzwerkgeräten und im längeren Alltagseinsatz laufen weiter. [Testergebnisse zum Ziehen und Ablegen zwischen Anwendungen](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/blob/v0.4.0_%282027-01-01%29/docs/port-audit/explorer-drag-drop-verification-ja.md)

## 0.3.1 — 2026-12-28

### Tabs und Einstellungen

- Andere Tabs und geteilte Bereiche werden auch dann wiederhergestellt, wenn eine in der WPF-Version gespeicherte Tabgruppe fehlerhaft ist.
- Klicken Sie auf das Warnsymbol in der Statusleiste, um zu sehen, welche Elemente nicht wiederhergestellt werden konnten.
- Wurde die Sitzung nur teilweise wiederhergestellt, werden Änderungen an Tabs beim Beenden zum Schutz der ursprünglichen Daten nicht gespeichert.
- JSON-Dateien mit Einstellungen und Favoriten können jetzt auch in UTF-16 mit Byte Order Mark (BOM) gelesen werden.

### Verbesserungen und Fehlerbehebungen

- Beim Wiederherstellen einer geteilten Ansicht mit vertikalen Tabs werden die Tabs im rechten Bereich nicht mehr horizontal angezeigt.
- Die OneDrive-Spalte „Status“ steht standardmäßig direkt hinter „Name“. Gespeicherte Spaltenreihenfolgen bleiben erhalten.
- Kontur und Farbverlauf des App-Symbols wurden angepasst, damit der Ordner auf einer dunklen Taskleiste besser erkennbar ist.

## 0.3.0 — 2026-12-28

### Dateiaktionen

- Mit Shift+Delete können Sie Dateien und Ordner endgültig löschen. Im Bestätigungsdialog ist „Nein“ vorausgewählt.
- Das endgültige Löschen lässt sich nicht rückgängig machen. Mit Delete verschieben Sie Elemente in den Papierkorb.
- Das Diagramm für die Komprimierungs- und Entpackgeschwindigkeit zeigt einen Farbverlauf in der Designfarbe und den neuesten Wert rechts.

[Endgültiges Löschen und wichtige Hinweise](docs/guide.de.md#guide-permanent-delete)

### Tabs und Einstellungen

- Ziehen Sie am Rand des geöffneten Seitenmenüs, um die Breite anzupassen. Sie bleibt beim nächsten Start erhalten.
- „Schließen“, × und Alt+F4 speichern die Einstellungen aller Seiten. Esc oder ein Klick außerhalb des Dialogs verwirft ungespeicherte Änderungen.
- Die Sprachauswahl wird sofort gespeichert. Beim direkten Neustart bleiben Tabs und geteilte Ansicht erhalten.

### Verbesserungen und Fehlerbehebungen

- Die Spalte „Status“ erscheint nur noch in OneDrive-Synchronisierungsordnern und deren Unterordnern.
- Der vertikale Tabbereich lässt sich gleich beim ersten Ziehen verbreitern. Die Lücke am Rand der Dateiliste wurde entfernt.
- Der Text im Filterfeld verrutscht nicht mehr. Beim Wechsel zurück zur vorherigen Sprache flackern die Einstellungen nicht mehr.
- Beim Ziehen in den Einstellungen oder einem Dialog bleiben Dateiauswahl und Bereichsbreite im Hintergrund unverändert.
- Die Vorschau im Infobereich bleibt nicht mehr leer. Beim Beenden erscheint das Hauptfenster nicht mehr kurzzeitig.

## 0.2.0 — 2026-12-27

### Gemeinsame Einstellungen mit der WPF-Version

- Beim normalen Start werden Einstellungen, Favoriten, Tabs, Tags und Spaltenbreiten mit der WPF-Version geteilt.
- Falls die WPF-Version keine gleichzeitigen Schreibzugriffe unterstützt, verwenden Sie beide Versionen nicht gleichzeitig mit denselben Einstellungen.

[Verwenden Sie beim ersten Start ein Testprofil](README.de.md#try-it). [Gemeinsame Daten und Hinweise zum Betrieb beider Versionen](docs/interoperability/README.de.md)

### Tabs und Einstellungen

- Vertikale und horizontale Tabs, Tabgruppen, geteilte Ansicht und Sitzungswiederherstellung hinzugefügt.
- Die Pfeile in der Titelleiste blättern im Tabverlauf jedes Bereichs. Die Uhr öffnet geschlossene Tabs wieder.
- Einstellungen und Kontextmenüs verwenden das Design. Tags lassen sich in den Einstellungen verwalten.
- Wählen Sie aus 8 Sprachen und 20 Designfarben. Position und Deckkraft des Hintergrundbilds sind einstellbar.

### Bedienung der Dateiliste

- Mit F2 bearbeiten Sie den Dateinamen direkt in der Liste. Jeder Tab behält seinen eigenen Filter.
- Rahmenauswahl, Präfixsuche, Zoom und Spaltenbreiten pro Ordner hinzugefügt.
- Alt+P zeigt eine Vorschau von Bildern und Text an. Auch Git-Symbolüberlagerungen und der OneDrive-Synchronisierungsstatus werden unterstützt.

Git-Symbole setzen [Shell-Erweiterungen von Windows](docs/guide.de.md#guide-overlays) voraus.

### Dateiaktionen

- Mit Ctrl+Z machen Sie erfasste Vorgänge rückgängig, mit Ctrl+Y wiederholen Sie sie. Dazu zählen Erstellen, Kopieren, Umbenennen und Verschieben auf demselben Laufwerk oder in den Papierkorb.
- Bei gleichnamigen Dateien können Sie Größe und Datum vergleichen und dann ersetzen, überspringen oder beide behalten.
- Erstellen und entpacken Sie ZIP- und 7z-Archive. Passwort und Größe der einzelnen Teile sind einstellbar.

In Version 0.2.0 speicherte jeder Bereich bis zu 32 Vorgänge. In Version 0.4.0 teilen sich beide Bereiche einen Verlauf mit bis zu 50 Vorgängen pro Fenster. Überschreiben und endgültiges Löschen lassen sich nicht rückgängig machen. [Welche Vorgänge gespeichert werden](docs/guide.de.md#guide-history) · [Komprimieren und Entpacken](docs/guide.de.md#guide-archives)

### Verbesserungen und Fehlerbehebungen

- Beim Start wird der ausgewählte Tab zuerst geladen. Das Fenster flackert beim Öffnen weniger.
- Der Text springt beim Bearbeiten eines Pfads nicht mehr. Optionsfelder in den Einstellungen werden links vollständig angezeigt.
- Das App-Symbol ist jetzt ein blauer Ordner. Die Version steht auch in den Eigenschaften der ausführbaren Datei.

Am 23. Dezember haben wir die Oberfläche auf egui und eframe umgestellt. Am 26. Dezember haben wir die Auswahl in der Dateiliste und die Anpassung der Spaltenbreite erweitert. [Messwerte für einen Ordner mit 100.000 Einträgen](docs/performance.de.md#100k)

## 0.1.0 — 2026-11-29

### Erster Rust-Prototyp

- Navigation über die Pfadleiste und Doppelklick auf freien Platz zum Wechsel in den übergeordneten Ordner hinzugefügt.

Mit dem ersten Prototyp auf Basis von Windows Reactor und WinUI 3 haben wir die Ordnernavigation und die Dateiliste getestet. [Untersuchungen zum ersten Prototyp](docs/reactor-limitations.de.md)
