# Einstellungen und Favoriten

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

[Welche Dateien werden geöffnet?](#locations) · [Gemeinsame Nutzung und einmalige Migration](#migration) · [Format und Einlesen](#format) · [WPF-Eigenschaften](#properties) · [Speicherprotokoll](#save) · [Favoriten](#favorites)

<a name="locations"></a>

## Welche Dateien werden geöffnet?

|Startart|Speicherort von window_settings.json und favorites.json|
|---|---|
|Lokal ausgeführte WPF-Version, Rust-Version außerhalb eines Pakets|Normalerweise %LOCALAPPDATA%\FastExplorer|
|WPF-Version aus dem Microsoft Store|Derselbe logische Pfad. Physisch kommen sowohl der normale Speicherort als auch %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer infrage|
|Rust-Version mit gesetzter Umgebungsvariable FAST_EXPLORER_SETTINGS_DIR|Der angegebene absolute Pfad. Auch die Rust-spezifischen txt-Dateien und Datenbanken werden dort gesucht|

Unter Windows 11 kann die MSIX-Virtualisierung neue Dateien im privaten Bereich des Pakets anlegen. Beim Lesen hat dieser Bereich Vorrang. Fehlt dort eine Datei, wird der normale Speicherort verwendet. Das direkte Aktualisieren einer vorhandenen Datei kann andere Ergebnisse liefern als ihr Ersatz durch eine temporäre Datei. Prüfen Sie den tatsächlichen Speicherort **für jede Datei einzeln**, unabhängig von der Installationsreihenfolge. Siehe auch die [Virtualisierungsspezifikation von Microsoft](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization).

Einstellungen lassen sich gemeinsam nutzen, wenn beide Versionen dieselbe physische Datei öffnen. Beim normalen Start durchsucht die Rust-Version den privaten Paketbereich nicht. Liegt JSON an beiden Orten, wird weder nach Änderungszeit ausgewählt noch automatisch zusammengeführt. Es gibt kein Befehlszeilenargument für das Einstellungsverzeichnis. Ein als Startargument übergebener Ordner wird geöffnet. Starten Sie zur Prüfung der Sitzung eine neue Instanz ohne Argumente.

<a name="migration"></a>

### Gemeinsame Nutzung und einmalige Migration

- Für die **gemeinsame Nutzung** müssen auch die Pfade zur Zugriffssteuerung übereinstimmen. Beide angepassten Implementierungen verwenden einen benannten Mutex pro Datei. Der logische Pfad im Paket und das von außen angegebene Umleitungsziel ergeben unterschiedliche Sperrnamen. Auch ältere veröffentlichte Versionen verwenden beim Speichern möglicherweise weder die gemeinsame Sperre noch die Speicherung von Änderungen. Vermeiden Sie gleichzeitige Schreibzugriffe. Beenden Sie vor dem Wechsel die andere Version vollständig, auch im Infobereich wartende Instanzen von WPF oder früheren Rust-Versionen. Änderungen in einem bereits geöffneten Fenster werden nicht unbedingt sofort in der anderen Version sichtbar.
- Für eine **einmalige Migration** beenden Sie beide Versionen und sichern Quelle und Ziel. Vergleichen Sie den privaten und den normalen Speicherort Datei für Datei. Legen Sie Kopien der gewählten JSON-Dateien in einem separaten leeren Verzeichnis ab. Bewahren Sie benötigte Rust-spezifische Zusatzeinstellungen auf und setzen Sie die Umgebungsvariable nur für den zu startenden Prozess. Bei direktem Verweis auf die Store-Originale schreibt Rust beim Beenden dorthin zurück. Ändern Sie keine benutzerweit geltenden Umgebungsvariablen. StoreProfile ist nur ein Beispiel für einen frei wählbaren Namen und wird nicht gesondert behandelt.
- Prüfen Sie für die Sitzung gemeinsam die Teilung sowie Reihenfolge, Auswahl, Sperren und Gruppen-IDs der Tabs auf beiden Seiten. Vergleichen Sie Favoriten und Verlauf getrennt. Behalten Sie die Sicherungen bis zur Prüfung des ordnungsgemäßen Beendens und Neustarts. Die JSON-Migration umfasst weder die Tag-Datenbank noch die Datenbank für ortsabhängige Spaltenbreiten.

Für eine künftige gemeinsame MSIX-Auslieferung sind Lese- und Schreibzugriffe beider Implementierungen mit derselben Paket-ID und Virtualisierungskonfiguration sowie die tatsächlichen Dateien vor und nach einem Update zu prüfen. Bei einem Wechsel des Speicherorts dürfen mögliche Quellen erst nach einer vom Benutzer gewählten Migration untersucht werden. Liegen an beiden Orten Daten vor, zeigen Sie eine Übersicht und lassen Sie den Benutzer wählen. Wechseln Sie erst nach der Prüfung in einem separaten Bereich und ermöglichen Sie bei Fehlern die Rückkehr zum Ausgangszustand.

<a name="format"></a>

## Format und Einlesen

Der gemeinsame Standardspeicherort ist `%LOCALAPPDATA%\FastExplorer`. Setzen Sie für Tests `FAST_EXPLORER_SETTINGS_DIR` für beide Prozesse auf denselben absoluten Pfad. Relative Pfade werden abgewiesen. Die bestehende WPF-Datei `window_settings.json` enthält ein UTF-8-kodiertes Objekt mit Schlüsseln, bei denen Groß- und Kleinschreibung relevant ist. Es wird keine Versionsnummer hinzugefügt. Beim Einlesen sind BOM, Kommentare und abschließende Kommas zulässig. Das Anzeigeformat für Datum und Uhrzeit ist ein Enumerationswert. Zeitangaben im Verlauf sind UTC-Ticks. Windows-Pfadzeichenfolgen werden für JSON maskiert. Weder bestehende WPF-Systemeinstellungen noch echte Benutzerdateien werden zur Ergänzung fehlender Angaben durchsucht.

Rust behält die txt-Dateien preferences-v1, library-v1, columns-v1 und session-v1 unter `%LOCALAPPDATA%\FastExplorer.Rust` als lokale Zusatzdaten. Explizite Angaben in den gemeinsamen Einstellungen haben Vorrang. Bei nicht unterstützten Einträgen und künftigen Enumerationswerten bleiben die ursprünglichen Knoten beim erneuten Speichern erhalten. Um unbekannte Werte von Standardwerten der Oberfläche zu unterscheiden, werden die Änderungen zwischen der eingelesenen und der bearbeiteten Darstellung in der Oberfläche ermittelt. Leerraum, Eigenschaftsreihenfolge und Kommentare bleiben nicht garantiert erhalten. JSON mit doppelten Schlüsseln wird nicht unterstützt.

Der Öffnungszustand des Seitenmenüs wird über `IsNavigationPaneOpen` gemeinsam genutzt. Da WPF die Breite im geöffneten Zustand auf `OpenPaneLength="250"` festlegt, speichert Rust nur diese Breite separat in `preferences-v1.txt` unter `sidebar_width`. Für die Breite vertikaler Tabs gelten weiterhin links und rechts getrennt `LeftSideTabWidth` und `RightSideTabWidth`.

<a name="properties"></a>

## WPF-Eigenschaften

Die Standardwerte der Tabelle entsprechen der Initialisierung von WindowSettings in WPF. Alle Eigenschaften sind optional. Nur bei ausdrücklich als nullable gekennzeichneten Einträgen wird null neu ausgegeben. Zur Reihenfolge der Tab-Arrays und zu Gruppen-IDs siehe [Sitzung](session-schema.de.md).

|Schlüssel|Typ und Standardwert|Bedeutung in Rust|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|Wiederherstellungsposition. NaN als Zeichenfolge|
|State|int 0|0 normal, 2 maximiert. Minimierte Fenster werden normal wiederhergestellt|
|SettingsWindowPlacement|object? null|Jede Implementierung verwaltet die Position ihres Einstellungsdialogs selbst. Der WPF-Wert bleibt erhalten|
|ShowWindowBorder|bool true|Rahmen bei mehreren Fenstern|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|Farbname, Hauptfarbe, Leistenfarbe und Akzentfarbe. Voreinstellungen und einzelne RGB-Werte werden unterstützt|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] leer|Reihenfolge der Tabs|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] leer|Tab-Sperren|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] leer|Gruppenzugehörigkeit|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] leer|Reihenfolge der Gruppen|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|Ausgewählter Tab|
|IsSplitPaneEnabled|bool false|Teilung in linken und rechten Bereich|
|LeftSideTabWidth, RightSideTabWidth|double 180|Breite vertikaler Tabs|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|Scrollposition vertikaler Tabs|
|DisplayDensity|string Standard|Compact, Standard, Comfortable. Auch die früheren Ganzzahlen 0, 1, 2 werden gelesen|
|SideTabInsertionPosition|int 0|Am Ende 0, direkt nach der Auswahl 1|
|FolderSortMode|int 0|Ordner immer zuerst 0, Explorer-Reihenfolge 1|
|TabDisplayMode|int 0|Oben 0, seitlich und vertikal 1|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|Gitternetzlinien|
|KeepRunningInBackground|bool false|[Schnellneustart nur für WPF](resident-process.de.md). Rust übernimmt die Option weder in seine Einstellungen noch in die zu speichernden Änderungen und lässt true, false oder einen fehlenden Schlüssel unverändert|
|IsTouchpadHistorySwipeEnabled|bool false|Wischgeste|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|Immer 0, bei vielen Tabs 1, ausgesetzt 2. Schwellenwert von 2 bis 100|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|Pfad und Deckkraft. Rust behält auch Bruchteile wie 0.125 bei|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|Auf beiden Achsen Start (oben bzw. links), Center (mittig), End (unten bzw. rechts). Unten rechts entspricht zweimal End. Auch Top/Bottom und Left/Right früherer Rust-Versionen werden gelesen|
|LanguageCode|string ja-JP|Sprachcode. Unbekannte Werte bleiben bis zur Änderung erhalten|
|ContextMenuType|int 2|WPF-spezifisch. UseFastExplorerContextMenu ist mit JsonIgnore markiert|
|ContextMenuFavorites|string[] leer|Unterstützte BuiltIn-Kennungen. Unbekannte Kennungen bleiben erhalten|
|ShowLegacyContextMenu|bool true|Klassisches Menü anzeigen|
|DateFormat|int 0|App 0, System 1, Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|Übernimmt die in WPF eingestellte Anzahl|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] leer|Verlauf und Pfade im alten Format|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|Einzelne Abschnitte der Startseite|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|Befehlsleiste und Auswahlbereich|
|DetailsColumns|object[] leer|Id:string, Width:double, DisplayIndex:int, IsVisible:bool. Gemeinsame Spalten sind Name, Size, Extension, LastModified, CloudStatus, TagsText. FullPath gilt für die Tag-Ansicht, OriginalPath und DeletedDate für den Papierkorb. Das Erstellungsdatum ist Rust-spezifisch|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|Navigationsbereich öffnen und schließen|

Die regulären Fenstereinstellungen enthalten keine eigenen Schlüssel für Komprimierungsformat, Ausblenden von Erweiterungen, versteckte Dateien oder die Registrierung beim Windows-Anmeldestart. Legen Sie keine undefinierten Schlüssel an. Bei Spaltenbreiten verwendet Rust vorrangig die ortsabhängige Breite aus der Datenbank, dann den gemeinsamen Wert DetailsColumns.Width und zuletzt den Standardwert der Spalte.

Die Statusspalte erscheint nur in OneDrive. Bei neuen Einstellungen, nach einem Zurücksetzen der Spalten, beim alten Format mit fünf Spalten und bei WPF-Einstellungen ohne Positionsangabe für CloudStatus steht sie direkt nach dem Namen. Ein expliziter DisplayIndex und die gespeicherte Reihenfolge im Rust-Format mit sieben Spalten werden auch dann beachtet, wenn sie der früheren Standardreihenfolge entsprechen. Explizite gemeinsame Einstellungen haben Vorrang. Die Spaltenbreiten in columns-v1.txt behalten ihre feste, von der Anzeige unabhängige Reihenfolge.

<a name="save"></a>

## Speicherprotokoll

1. Für jede Zieldatei wird der absolute Pfad einschließlich Dateierweiterung entsprechend Path.GetFullPath und ToUpperInvariant von .NET normalisiert und in UTF-8 kodiert. An `Local\FastExplorer.SettingsWrite.` wird der SHA-256-Wert dieser Bytefolge als 64-stellige Hexadezimalzahl mit Großbuchstaben angehängt. Kurze Pfade werden bis zum letzten vorhandenen übergeordneten Ordner in lange Namen aufgelöst. Symbolische Verknüpfungen werden nicht aufgelöst.
2. Die Wartezeit für den Erwerb des Mutex beträgt höchstens 2 Sekunden. Ein verwaister Mutex gilt als erworben. Entsprechend den [Windows-Warteergebnissen](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject) muss die aktuelle Datei stets neu gelesen werden. Der Thread, der den Mutex erworben hat, gibt ihn über finally oder Drop frei. Rust speichert im Einstellungsthread. Die WPF-Anwendung erzeugt Momentaufnahmen und speichert sie über eine geordnete Warteschlange im Hintergrund. Bei Nutzung des Dienstes außerhalb der WPF-Anwendung erfolgt die Speicherung synchron. Beim Beenden wird auf ausstehende Vorgänge gewartet.
3. Nur geänderte Einträge werden ins aktuelle JSON übernommen. Verschachtelte Einträge bauen auf dem aktuellen Knoten auf. Gruppen und Spalten werden über Id zugeordnet. Bei Änderungen derselben Einstellung zählt die letzte Speicherung. Im Verlauf werden je Path der Zuwachs von AccessCount und der Höchstwert von LastAccessedUtcTicks übernommen. Rust zählt Ordnerbesuche direkt unter der Sperre hinzu.
4. Die Daten werden in eine eindeutige temporäre Datei im selben Verzeichnis geschrieben und die Puffer geleert. WPF verwendet bei neuen Dateien Move, bei vorhandenen Replace. Rust ersetzt per rename unter Windows. Nur Freigabe- und Sperrverletzungen führen zu weiteren Versuchen nach 10, 30 und 60 ms. Zurückgebliebene tmp-Dateien werden nicht als Hauptdatei gelesen.
5. Rust überschreibt kein beschädigtes JSON. WPF prüft die Beschädigung unter der Sperre erneut und sichert die Datei als .bak. Scheitert die Sicherung, darf die Originaldatei nicht überschrieben werden. Unbekannte Typen, doppelte Schlüssel und nicht in Unicode darstellbare Pfade sind zu untersuchen und werden nicht automatisch repariert.

<a name="favorites"></a>

## Favoriten

`favorites.json` ist ein Array. Id ist eine GUID-Zeichenfolge, Name und Path sind Zeichenfolgen, NameResourceKey ist eine optionale Zeichenfolge und IsPinned ein boolescher Wert (bei Auslassung true). Dieselbe Regel für benannte Mutexe gilt je Datei. Rust aktualisiert oder löscht nur Datensätze zum bearbeiteten absoluten Pfad. WPF ordnet Änderungen anhand von Id und Pfad zum Speicherzeitpunkt zu. In Rust lassen sich nicht alle virtuellen Shell-Einträge und Lokalisierungsschlüssel bearbeiten.
