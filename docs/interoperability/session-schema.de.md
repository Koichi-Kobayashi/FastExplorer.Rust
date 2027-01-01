# Speichereinheit einer Sitzung

<p align="center">
  <a href="session-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="session-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="session-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="session-schema.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="session-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="session-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="session-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

[Wenn die Wiederherstellung nach dem Kopieren scheitert](#restore) · [JSON zur Reproduktion ohne echte Daten erstellen](#sample) · [Kompatibilität virtueller Pfade](#virtual-paths)

`window_settings.json` ist die maßgebliche Datei für den normalen Start. Jedes Fenster verwendet den beim Start gelesenen Zustand als Grundlage für das Speichern. Änderungen gemeinsamer Einstellungen und der zuletzt geschlossene Fensterzustand werden getrennt behandelt. StoreRestartSession für WPF-Updates aus dem Store und die Daten für Übertragungen zwischen Rust-Fenstern werden getrennt von dieser regulären Sitzung verwaltet.

|Ansicht|Array-Präfix|Schlüssel für die Auswahl|
|---|---|---|
|Einzeln|Keines|SelectedTabIndex|
|Geteilt, links|LeftPane|SelectedLeftPaneTabIndex|
|Geteilt, rechts|RightPane|SelectedRightPaneTabIndex|

An jedes Präfix werden TabPaths, TabLocks, TabGroupIds und TabGroups angehängt. TabPaths[i] enthält für die Startseite eine leere Zeichenfolge, sonst normalerweise einen absoluten Pfad. Fehlt TabLocks[i], gilt false. Ohne Gruppenzugehörigkeit ist TabGroupIds[i] null. Die Auswahl zählt ab 0. Ein Element von TabGroups enthält Id, Header, Color (z. B. `#FF1E90FF`) und IsExpanded. Id ist eine Zeichenfolge und wird in die interne numerische Rust-ID und zurück konvertiert. Zusätzliche Eigenschaften und IDs bestehender Gruppen werden aus den zugehörigen Datensätzen übernommen. Ausdrücklich geschlossene Tabs entfallen in den neuen parallelen Arrays.

- IsSplitPaneEnabled bestimmt, welche Arrays verwendet werden. Auch in der Einzelansicht bleibt der ruhende rechte Bereich erhalten. Daten einer einzelnen Seite werden nicht in die Sitzung eines anderen Fensters eingefügt.
- Hat sich die Sitzung in der aktuellen Datei seit dem Einlesen geändert, bleibt die frühere Speicherung erhalten. Änderungen eines später geschlossenen Fensters werden daher möglicherweise nicht übernommen. Gemeinsame Einstellungen lassen sich weiterhin aktualisieren. Die Sitzung ist keine Momentaufnahme aller Fenster.
- Bei einem nicht unterstützten Ort wird nur der betreffende Tab ausgelassen. Auswahlposition, Sperren und Gruppen werden über die ursprünglichen Array-Indizes abgeglichen. Tabs ohne passende Gruppe erscheinen ohne Gruppenzuordnung.
- Lassen sich in der geteilten Ansicht die linken Tabs nicht wiederherstellen, wird das reguläre TabPaths versucht. Ist die rechte Seite leer, erscheint die Startseite. TabDisplayMode gilt für beide Seiten. Bei Problemen mit der Wiederherstellung erscheint unten im Fenster eine Warnung. Das Speichern der Sitzung beim Beenden wird ausgesetzt. Solange das Problem besteht, werden auch Tab-Änderungen dieses Programmlaufs beim nächsten Start nicht übernommen.
- Rust schließt beim Schließen des Fensters die Speicherung ab und beendet den Prozess. Die WPF-Einstellung zum Warten im Hintergrund hat darauf keinen Einfluss. WPF schreibt beim ersten verdeckten Start oder beim Beenden im ausgeblendeten Zustand nach einer [Benachrichtigung von Rust](resident-process.de.md) keine alte Sitzung zurück.
- Position und Größe werden anhand der System-DPI zwischen logischen WPF-Koordinaten und physischen Pixeln in Rust umgerechnet. Das Verschieben zwischen Monitoren mit unterschiedlicher DPI in Kombination mit dem Trennen eines Monitors erfordert weitere Tests.
- Die reguläre Sitzung bisheriger WPF-Versionen enthält weder den aktiven Bereich und das Teilungsverhältnis noch Sortierung, Zoom, Filter, Vorschau und Scrollposition der Liste je Tab. Rust behält eine lokale Sitzung und verwendet eigene Anzeigeinformationen erneut, wenn Tab-Nummer und Pfad übereinstimmen. Eine zusätzliche gemeinsame Nutzung ausgewählter Zeilen oder des Navigationsverlaufs ist nicht enthalten.

Rust prüft Tabs und Fensterposition getrennt und speichert die konfliktfreien Teile. Bereits von einem anderen Fenster gespeicherte Änderungen bleiben erhalten. Erkannte Konflikte werden vor dem Beenden gemeldet. Einschränkungen bestehen weiterhin bei der Wiederverwendung einer ID beim sofortigen Neuerstellen einer Gruppe an derselben Array-Position, bei WPF-spezifischen Anzeigefarben und bei der manuellen Reparatur ungültiger Arrays.

<a name="restore"></a>

## Wenn die Wiederherstellung nach dem Kopieren scheitert

1. Lassen Sie die Originale unverändert und kopieren Sie nur `window_settings.json` und `favorites.json` in einen leeren Testordner. Geben Sie in einer neuen PowerShell den absoluten Zielpfad an, etwa mit `$env:FAST_EXPLORER_SETTINGS_DIR = 'C:\Test\Profile'`. Starten Sie in dieser Shell die korrigierte EXE ohne Argumente. Vermischen Sie den Test nicht mit dem normalen Profil. Schließen Sie die Shell nach dem Test.
2. Klicken Sie unten im Fenster auf das Warnsymbol. Die erste Unstimmigkeit der Sitzung erscheint beispielsweise als `LeftPaneTabGroupIds[2]`. Die Indizes zählen ab 0. Prüfen Sie also den dritten Tab links. Prüfen Sie bei Syntaxfehlern Zeile und Spalte, bei Kodierungsfehlern die Bytereihenfolgemarkierung (BOM). Die beiden Dateien werden unabhängig eingelesen. Unterstützt werden UTF-8 mit oder ohne BOM sowie UTF-16 LE und BE jeweils mit BOM. Aktualisierungen werden in UTF-8 geschrieben.
3. Grenzen Sie das Problem zunächst nur mit Anwendungsversion, Dateiname, gemeldetem Eintrag, Warnungsgrund und Tab-Anzahl auf beiden Seiten ein. Tritt es auf dem Testgerät nicht auf, erzeugen Sie wie unten beschrieben fiktive Daten und geben Sie diese erst weiter, wenn dieselbe Warnung erscheint.

<a name="sample"></a>

### JSON zur Reproduktion ohne echte Daten erstellen

Legen Sie eine neue Datei an. Vermeiden Sie ein pauschales Ersetzen im Original und geben Sie keine vollständigen Protokolle weiter.

- Bilden Sie nur die Arrays und Auswahlpositionen der Tabelle sowie IsSplitPaneEnabled und TabDisplayMode nach. Erhalten Sie die Groß- und Kleinschreibung der Schlüssel, Länge und Reihenfolge der Arrays, null, leere Zeichenfolgen, Auslassungen und die Unterscheidung zwischen Zahlen und Zeichenfolgen. Übernehmen Sie auch Kodierung und BOM.
- Verwenden Sie statt echter Pfade Testpfade wie `"C:\\Test\\Folder01"`, für Tags etwa `"tag:sample"` und für nicht unterstützte virtuelle Pfade `"unknown:sample"`. Geben Sie Gruppen Namen wie `Group1`. Ersetzen Sie identische IDs immer durch denselben Ersatzwert und bilden Sie auch Duplikate und fehlende Verweisziele nach.
- Legen Sie für Favoriten in einer separaten Datei ein fiktives Array wie `[{"Path":"C:\\Test\\Folder01","Name":"Sample","IsPinned":true}]` an. Ergänzen Sie DetailsColumns, Theme oder ähnliche Einträge nur bei Bedarf einzeln. Geben Sie keine internen Firmenpfade, Benutzer- oder Hostnamen, Verläufe, URLs, Befehle, Hintergrundbilder oder Datenbanken weiter.

<a name="virtual-paths"></a>

## Kompatibilität virtueller Pfade

Der Abgleich erfolgte mit dem Speichern und Wiederherstellen, der Netzwerkerkennung und der Tag-Suche der WPF-Version `8bee3ae`. Für Tabs in der Einzelansicht, links und rechts gelten dieselben Regeln.

| Wert in JSON | Verhalten der regulären Rust-Version |
|---|---|
| `""`, `null` | Startseite. Beim Speichern eine leere Zeichenfolge |
| `"shell:RecycleBinFolder"` | Papierkorb |
| `"shell:NetworkPlacesFolder"` | Netzwerk |
| `"\\\\server"`, `"//server"` | Liste der Freigaben direkt unter dem Server. Ab der Freigabe gelten normale UNC-Pfade |
| `"tag:品質"`, `"Tag:Work/Plans"` | Tag-Suche. Die Wiederherstellung ist unabhängig von der Anzahl registrierter Tags |
| Andere `shell:`-Werte, unbekannte Schemata, Tag-Schlüssel nur aus Leerraum oder mit Steuerzeichen | Nicht unterstützte oder ungültige Werte. Eine Warnung erscheint und die Sitzung wird nicht überschrieben |

Ein Tag wird in `data.db` durch `tag_keys.key` identifiziert. Eine Änderung des Anzeigenamens ändert den Schlüssel nicht. Der Abgleich ignoriert Groß- und Kleinschreibung. Die Zuordnungen stammen aus gemeinsamen Tags mit `owner IS NULL`. Anders als bei Dateipfaden werden weder `%` expandiert noch Trennzeichen ersetzt oder Zeichen am Ende entfernt. JSON speichert Schlüssel und Präfix unverändert.

Wenn vorhanden, wird der registrierte Anzeigename verwendet. Ändert man beispielsweise den Anzeigenamen von `tag:qa_2026` in „Prozessprüfung“, bleibt der gespeicherte Pfad `tag:qa_2026`. In der regulären Version öffnet ein Mittelklick auf einen Tag im Seitenmenü einen neuen Tab mit diesem Schlüssel.

Das Kopieren von `window_settings.json` allein überträgt keine Zuordnungen zwischen Tags und Dateien. Fehlen die Datenbank, der Tag oder die Zuordnungen, bleibt der Tab mit leerer Liste erhalten. Auch wenn nicht auffindbare Einträge aus der Liste ausgeblendet werden, bleiben ihre Zuordnungen in der Datenbank bestehen.
