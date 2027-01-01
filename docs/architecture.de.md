# Architektur

<p align="center">
  <a href="architecture.md">日本語</a> &nbsp;·&nbsp;
  <a href="architecture.en.md">English</a> &nbsp;·&nbsp;
  <a href="architecture.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="architecture.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="architecture.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="architecture.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="architecture.hi.md">हिन्दी</a>
</p>

[README](../README.de.md) · [Spezifikation der gemeinsamen Daten](interoperability/README.de.md) · [Untersuchung zur früheren Windows-Reactor-Version](reactor-limitations.de.md) · [Leistungsmessung](performance.de.md) · [Stand der WPF-Portierung](feature-matrix.de.md)

[Spalten der Detailansicht](#columns) · [Startseite und Tabs](#home-tabs) · [Angezeigte Ordner überwachen](#watcher) · [Geteilte Ansicht und Übergabe zwischen Fenstern](#panes) · [Version und Änderungsprotokoll](#version) · [Rückgängig machen und wiederholen](#undo) · [Geschlossene Tabs wiederherstellen](#closed-tabs) · [Erstellen und Umbenennen](#new-rename) · [Roadmap](#roadmap)

Fenster und Darstellung basieren auf [eframe 0.38.1](https://docs.rs/eframe/0.38.1/eframe/) und egui. `view::title` zeichnet pro Fenster eine Titelleiste. Über `WM_NCHITTEST` meldet die Anwendung Windows die Bereiche zum Verschieben und Ändern der Fenstergröße. Schaltflächen und Befehlsfeld bedient man über egui. Ausschlaggebend für die Wahl war, dass derselbe Code den sichtbaren Zeilenbereich und die Position des Eingabefelds für den Namen bestimmen kann. Startzeit und Speicherbedarf müssen erneut gemessen werden.

1. `desktop.rs` enthält `Desktop` als Implementierung von `eframe::App`. `raw_input_hook` unterscheidet zwischen der Texteingabe beim Bearbeiten und Tastaturbefehlen für die Liste.
2. `Desktop::ui` übernimmt die Ergebnisse abgeschlossener Vorgänge, zeichnet die Oberfläche mit `view::Screen::draw` und empfängt Benutzeraktionen als `Message`.
3. `app::Explorer::update` aktualisiert den Zustand der Oberfläche. ID und Verlauf eines Tabs sind unabhängig von seiner Position.
4. `worker::Workers` verteilt die Aufgaben auf vier Threads. Die Warteschlange fasst 64 Aufträge. Ist sie voll, erhält die Oberfläche sofort eine Fehlermeldung. Beim Eintreffen eines Ergebnisses wird ein erneutes Zeichnen angefordert.

- **Ordner laden**. Jeder Tab verwaltet Verlauf, Sortierkriterien, Ladegeneration und ein Handle zum Abbrechen. Ein Worker liest die Einträge ein, sortiert sie und liefert pro Anforderung genau ein Ergebnis. Nur ein erfolgreicher Ortswechsel aktualisiert den Verlauf. Ergebnisse für geschlossene Tabs oder frühere Generationen werden verworfen. Bei einem Abbruch wartet der Worker noch auf den Abschluss laufender Aufrufe der Dateisystem-API.
- **Liste**. Einträge und Sortierreihenfolge werden über `Arc` gemeinsam genutzt. Nur der von [ScrollArea::show_rows](https://docs.rs/egui/0.38.1/egui/containers/scroll_area/struct.ScrollArea.html#method.show_rows) zurückgegebene Bereich wird gezeichnet. Die Standardzeilenhöhe beträgt 24 Punkte. Schriftgröße und Scrollposition werden pro Tab gespeichert. Beim Zoomen passt sich die Position proportional zur Zeilenhöhe an. Zur Identifizierung von Pfaden und Einträgen dienen `PathBuf` und `OsString`. Für die Anzeige umgewandelte Namen werden nie zur Identifizierung von Dateien verwendet.
- **Statusleiste**. Ein Worker berechnet die Summen für die nach dem Filtern angezeigten Einträge. Strg+A übernimmt diese Summen direkt. Bei einzelnen Änderungen der Auswahl werden nur die betroffenen Werte addiert oder abgezogen. Die separate Dateianzahl unterscheidet eine Auswahl mit leeren Dateien von einer reinen Ordnerauswahl.
- **Filtern**. `ListOrder` speichert die Sortierreihenfolge aller Einträge und die Zeilennummern der anzuzeigenden Einträge. Ändert sich nur die Eingabe, bleibt die Sortierung erhalten und ein Worker vergleicht die Namen in UTF-16. Suche und Sortierung verwerfen veraltete Ergebnisse anhand einer gemeinsamen Generationsnummer. Dateioperationen sind auf die zum Zeitpunkt der Auswahl eingeblendeten Einträge beschränkt.
- **Präfixsuche**. [TypeAhead](../src/type_ahead.rs) speichert Eingabezeichen, Zeitpunkt und Position des letzten Treffers. Der Worker greift auf die aktuelle Anzeigereihenfolge und Liste zu und vergleicht den Anfang der Namen in UTF-16. Normalerweise hält er beim ersten Treffer an, ohne eine Kandidatenliste zu bilden. Ein Ergebnis wird nur übernommen, wenn Eingabegeneration, Tab-ID und Versionsnummer der Anzeigereihenfolge übereinstimmen. Die Trefferposition dient auch zum Scrollen, sodass die Oberfläche die Zeile nicht erneut suchen muss. `unicode-segmentation` bestimmt, welchen Bereich die Rücktaste löscht.
- **Typsymbole**. Für die zu zeichnenden Zeilen werden Symbole für Ordner und je Dateierweiterung angefordert. Gleiche Anfragen werden zusammengefasst. Der Worker nutzt `SHGetFileInfoW` und Windows Imaging Component. Einschließlich offener Anfragen werden bis zu 128 Typen vorgehalten.
- **Individuelle Symbole und Überlagerungen**. Bleibt der sichtbare Bereich 110 Millisekunden unverändert, übergibt `overlay::Cache` jeweils bis zu 24 Pfade an einen Kindprozess. Dessen STA ruft die zusammengesetzten Bilder der Shell ab und fragt bei Bedarf registrierte `IShellIconOverlayIdentifier` ab. Der Status wird für jeden Eintrag separat ermittelt, auch bei gleicher Erweiterung. Durch Scrollen oder Navigation überholte Anfragen werden zeilenweise abgebrochen und alte Ergebnisse verworfen. Bei Zeitüberschreitung bleibt das Standardsymbol erhalten.
- **Bilder für den Cloudstatus**. Im Eigenschaftenspeicher von UIStatus werden Reihenfolge, Anzahl und Typ der Zustände geprüft. Die Referenzen auf Synchronisierungssymbole liefert [PSGetImageReferenceForValue](https://learn.microsoft.com/en-us/windows/win32/api/propsys/nf-propsys-psgetimagereferenceforvalue). Nur DLL-, EXE- und ICO-Dateien auf lokalen Festplatten werden an [SHDefExtractIconW](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdefextracticonw) übergeben. Die erhaltenen Handles werden nach der PNG-Konvertierung freigegeben. Der Kindprozess speichert bis zu 128 Bildreferenzen für höchstens 60 Sekunden zwischen.
- **Statusspalte zeichnen**. Der Kindprozess sendet jedes Bild nur einmal pro Synchronisierungszustand, unabhängig vom Freigabeflag. Einzeldarstellung und Darstellung mit Zusatzsymbolen verwenden dasselbe Bild mit 32 × 32 Pixeln in einem standardmäßig 16 × 16 Punkte großen Feld. Sobald alle bis zu 32 Zusatzsymbole vorliegen, werden sie im Hintergrund in der vorgegebenen Reihenfolge zusammengesetzt. Bei schmalen Spalten wird wieder das zwischengespeicherte Einzelbild angezeigt. Windows liefert für ausstehende Uploads, Downloads und Synchronisierung dasselbe Bild wie für die laufende Synchronisierung. Pfeile und eine Uhr machen die Unterschiede sichtbar.
- **Computer und Freigaben suchen**. Nur beim Öffnen der Netzwerkansicht oder der obersten Ebene eines Servers startet pro Suche ein `--network-worker`. Der eigene Kindprozess endet nach 45 Sekunden, selbst wenn die Windows-Shell die Auflistung nicht abschließt. Der Elternprozess lässt zwei gleichzeitige Anfragen zu und verwendet abgelaufene Anfragen nicht erneut. Er übergibt das Ziel über die Standardeingabe und prüft selbst jeden zurückgegebenen Pfad auf den erwarteten Computer oder eine Freigabe direkt darunter. Reguläre UNC-Ordner werden ohne diesen Kommunikationsweg aufgelistet.
- **Ausgeschnittene Einträge anzeigen**. `app/cut.rs` vergleicht beim Zeichnen die Sequenznummer der Windows-Zwischenablage. Nur bei Änderungen am Dateiformat prüft ein Worker, ob ein Verschieben angegeben ist. Beide Bereiche teilen die Menge der ausgeschnittenen Einträge. Nur die Deckkraft der Namen und Symbole sichtbarer Zeilen ändert sich. Das Attribut „Versteckt“ stammt aus der Auflistung. Für die Anzeige werden weder die Originaldateien geöffnet noch Daten in die Zwischenablage zurückgeschrieben.
- **Windows-Shell**. Bekannte Ordner werden mit `SHGetKnownFolderPath` ermittelt, Laufwerksbuchstaben mit `GetLogicalDrives`. `ShellExecuteW` startet Dateien, `IFileOperation` übernimmt Kopieren, Verschieben und das Verschieben in den Papierkorb. Aus der Abschlussmeldung stammt der tatsächlich vergebene Name, der beim Aktualisieren der Zielliste nach dem Einfügen ausgewählt wird. Beim Umbenennen verhindert `MoveFileExW` das Überschreiben. Fehler werden klassifiziert. Beim Ziehen nach außen bereitet der Worker die Bezeichner vor. Der UI-Thread übergibt sie nur bei gedrückter Maustaste an [SHDoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdodragdrop). Für das Ablegen von außen registriert `src/file_drop/ole.rs` ein `IDropTarget` am Hauptfenster. Der Worker erhält den Auftrag erst, wenn das angezeigte Ziel mit der erneuten Prüfung beim Loslassen übereinstimmt. Dateinamen werden als Unicode-Daten in `CF_HDROP` mit einer Obergrenze von 64 MiB gehalten. Unter den vom Absender zugelassenen Aktionen entscheiden der Reihe nach Strg und Umschalt, die bevorzugte Aktion und das Laufwerk. Beim Verschieben werden gemäß den [Windows-Regeln für optimierte Verschiebevorgänge](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#handling-optimized-move-operations) sowohl `Performed DropEffect` als auch der Rückgabewert auf `DROPEFFECT_NONE` gesetzt, damit der Absender keine zusätzliche Löschung ausführt. Die Anwendung zeigt das Ergebnis auf der Empfängerseite an. Für die Zwischenablage werden `CF_HDROP` und `Preferred DropEffect` gelesen und geschrieben. Beim Kopieren von Pfaden kommt `CF_UNICODETEXT` zum Einsatz. COM-Objekte und Handles für Shell-Symbole werden im selben Worker freigegeben, der sie abgerufen hat.
- **Fehler**. Die Liste zeigt weiter den zuletzt erfolgreich geladenen Ordner. Der Fehler erscheint in der Statusleiste. Auch nach einem abgebrochenen Shell-Vorgang wird die Liste aktualisiert, damit bereits erfolgte Änderungen sichtbar sind.

<a name="columns"></a>

## Spalten der Detailansicht

`src/columns.rs` verwaltet Sichtbarkeit und Reihenfolge der Spalten sowie ortsabhängige Spaltenbreiten. Der Name bleibt an erster Stelle. Auch die Reihenfolge ausgeblendeter Spalten bleibt erhalten. Beim Ziehen ändert sich zunächst nur die Anzeige. Erst beim Loslassen der Taste wird die Änderung übernommen. Überschriften und Zeilen berechnen ihre Positionen aus denselben Spaltenbreiten. Ein einziger `ScrollArea` dient zum horizontalen und vertikalen Scrollen. Der Erstellungszeitpunkt wird beim Einlesen erfasst und nur für anzuzeigende Zeilen in Ortszeit umgerechnet.

Ein eigener Thread von `settings::Store` liest und schreibt die Einstellungen der Reihe nach. Beim Speichern wird jede Datei einzeln gesperrt und durch eine temporäre Datei ersetzt. Für Spalteneinstellungen, Favoriten und Verlauf werden die Daten erneut gelesen und die Änderungen eingearbeitet. Schließen, × und Alt+F4 speichern die Anzeigeeinstellungen aller Seiten. Esc oder ein Klick außerhalb verwirft ungespeicherte Änderungen. Ohne Argumente gestartete Fenster speichern beim Schließen die Sitzung. Für Tests kann `FAST_EXPLORER_SETTINGS_DIR` den absoluten Pfad zu einem eigenen Ordner angeben.

**Rust-eigene Speicherung der Spaltenbreiten** (`columns-v1.txt`)

Die manuell geänderten Spaltenbreiten werden für die letzten 10.000 Orte gespeichert. Ordner werden über einen mit `DefaultHasher` berechneten Wert zugeordnet, nachdem Pfadtrenner und Groß- und Kleinschreibung der lateinischen Buchstaben vereinheitlicht wurden. Der Pfad selbst wird nicht gespeichert. Hashkollisionen oder Änderungen an der Rust-Standardbibliothek können die Zuordnung der Spaltenbreiten verändern. Deshalb wird dieser Wert für Dateioperationen nicht verwendet.

Die [mit WPF gemeinsame Datenbank für Spaltenbreiten](interoperability/sqlite-schema.de.md) `folder_column_widths.db` speichert normalisierte Ordnerpfade.

<a name="home-tabs"></a>

## Startseite und Tabs

- `navigation::History` speichert die Startseite als leeren Pfad im Verlauf. Das für Dateioperationen verwendete `current()` liefert dort `None`, um versehentliche Aktionen im Arbeitsordner zu verhindern.
- Nur bei sichtbarer Startseite holt ein Worker die zuletzt verwendeten Dateien aus dem Anwendungsverlauf und dem Windows-Schnellzugriff. Beim Verlassen der Seite wird die Generation erhöht, sodass alte Antworten ignoriert werden.
- `tab_history::TabHistory` verwaltet die Auswahlreihenfolge der Tabs anhand ihrer IDs. Beim Navigieren von einem gesperrten Tab aus wird das Ziel in einem temporären Tab geladen. Erst bei Erfolg wird dieser eingefügt. Nach einem Neustart werden ausgeblendete Tabs erst bei der ersten Auswahl eingelesen.

<a name="watcher"></a>

## Angezeigte Ordner überwachen

[Watcher](../src/app/watch.rs) wartet mit einem Thread pro Bereich auf Meldungen von `FindFirstChangeNotificationW` für die oberste Ebene der überwachten Tab-Ordner auf Festplatten. Unterordner werden nicht durchsucht. Alle 150 Millisekunden prüft der Thread auf Meldungen und fasst die Meldungen weiterer 150 Millisekunden zusammen. Während die bisherige Liste sichtbar bleibt, bereitet ein Worker die neue Reihenfolge und Auswahl vor. Änderungen an Tab, Ort, Ladegeneration, Sortierung oder Auswahl machen ältere Ergebnisse ungültig. Beim Bearbeiten und Ziehen wird der Austausch der Liste aufgeschoben.

Die Auswahl bleibt anhand des Dateinamens erhalten. Externes Umbenennen hebt die Auswahl auf, das Ersetzen durch einen gleichnamigen Eintrag erhält sie. Ab einer einstellbaren Tab-Anzahl kann die Überwachung ausgeblendeter Tabs pausieren. Beim Fortsetzen werden die Daten unter Beibehaltung der Auswahl neu geladen. Beim Schließen eines Tabs wird die schwache Referenz für die Überwachung ungültig und der Überwachungsthread gibt das Handle frei. Netzwerkfreigaben und Wechseldatenträger sind ausgenommen. Ist die Überwachung nicht verfügbar, aktualisiert F5 die Liste.

<a name="panes"></a>

## Geteilte Ansicht und Übergabe zwischen Fenstern

[Desktop](../src/desktop.rs) weist jedem Bereich eigene Instanzen von `Explorer` und `Screen` zu. Beide Bereiche teilen sich die Warteschlange der Worker und den Speicherort der Einstellungen, empfangen die Ergebnisse aber über getrennte Kanäle. Selbst bei gleichen Tab-IDs gelangen Ergebnisse nicht in die jeweils andere Liste. Der rechte Bereich wird erst bei Bedarf angelegt. Wird die Teilung aufgehoben und die Anwendung neu gestartet, lädt sie den rechten Ordner erst beim Anzeigen.

Beim Verschieben zwischen Bereichen erhält der übergebene Tab mit seiner Dateiliste, seinem Verlauf und seiner Auswahl eine neue ID. Die Gruppenzugehörigkeit gilt nur im ursprünglichen Bereich. Beim Verschieben in ein neues Fenster startet ein neuer Prozess und erhält die Daten eines Tabs über die Standardeingabe. Die Quelle schließt den Tab erst nach Bestätigung des abgeschlossenen Ladens und Zeichnens und nur bei übereinstimmender Tab-ID und Ladegeneration.

Für die Übertragung an ein geöffnetes Fenster wählt man das Ziel anhand der Nummer in der Titelleiste. Die Kennzeichnung hängt von der ausführbaren Datei und dem Einstellungsverzeichnis ab. Weder Fenstereigenschaften noch Argumente enthalten persönliche Pfade. Der Sender erzeugt für jede Übertragung eine [nur lokal zugängliche benannte Pipe](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipew) und teilt dem Zielfenster lediglich Prozess- und Anforderungsnummer mit. Anweisungen zum Lesen oder Schreiben von Dateien beim Empfänger werden abgewiesen. Nach Prüfung der [Prozess-ID des verbundenen Clients](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid) und der ausführbaren Datei des Senders werden nur Anzeigeparameter für einen Tab übertragen, ohne Teilung oder Gruppendefinitionen. Für den Verbindungsaufbau stehen 4 Sekunden zur Verfügung, für den Abschluss des Zeichnens 30 Sekunden ab Sendebeginn. Bei Fehler oder ausbleibender Antwort bleibt der ursprüngliche Tab geöffnet.

Der normale Start und die Startanforderungen `Open` und `NewWindow` öffnen je einen eigenen Prozess. Beim Schließen eines Fensters wird das Speichern abgeschlossen und der zugehörige Prozess beendet. Die Rust-Version bleibt nicht im Infobereich aktiv. Sie lässt sowohl den Wert als auch das Vorhandensein des WPF-spezifischen Schlüssels `KeepRunningInBackground` unverändert.

Erst nach erfolgreicher erster Anzeige benachrichtigt die Rust-Version eine im selben Profil wartende WPF-Version [über das vorhandene Ereignis](interoperability/resident-process.de.md). Bei Startzeitmessungen entfällt diese Benachrichtigung. Die WPF-Version prüft ihren eigenen Wartezustand und entscheidet selbst, ob sie sich beendet.

Einstellungen und Bestätigungsdialoge verwenden `egui::Modal`. Die Tag-Verwaltung in den Einstellungen wechselt nur den rechten Bereich desselben Dialogs. Die Vorschau zeigt die gerade bearbeiteten Farben. Erst beim Speichern werden sie in der gesamten Anwendung wirksam. Position und Größe des Einstellungsfensters werden in logischen Koordinaten relativ zur Mitte des übergeordneten Fensters gespeichert und bei der Wiederherstellung auf den sichtbaren Bereich begrenzt.

Die erste Zeile von `src/labels.txt` enthält die Sprachcodes. Jede weitere Zeile beginnt mit dem japanischen Oberflächentext. Die gemeinsamen Übersetzungen stammen aus `Strings/*/Resources.resw` der jeweiligen Sprache in der WPF-Version. Rust-spezifische Texte ergänzen sie. Das Wörterbuch wird nur für andere Sprachen als Japanisch initialisiert. `language::tr` dient für feste Beschriftungen. Bei Texten mit Pfaden oder Benutzereingaben werden die Werte erst nach dem Übersetzen der Vorlage eingesetzt. Für die Ordnererkennung und das Speichern von Einstellungen werden keine übersetzten Zeichenfolgen verwendet.

Die Kontextmenüs der Anwendung sind Windows-Popupmenüs, deren Einträge `context_menu::theme` selbst zeichnet. Nur während der Anzeige verarbeitet das Besitzerfenster Meldungen zum Ausmessen und Zeichnen. Danach werden Hook und GDI-Ressourcen freigegeben. Windows übernimmt das Öffnen und Schließen von Untermenüs, die Platzierung am Bildschirmrand und die Tastaturbedienung. Die Farbanpassung für vorgeschlagene Dateizuordnungen erfolgt nach dem Einfügen.

Bei „Shell extensions“ stellt die Erweiterung zunächst über `WM_INITMENUPOPUP` ihre Einträge bereit. Das Design gilt nur für reguläre Einträge der geöffneten Menüebene. Selbst gezeichnete Einträge und Bilder aus Rückrufen bleiben Sache des Anbieters. Befehls-IDs und Aktivierungszustand bleiben erhalten. Beim Schließen werden die Kennungen für die Darstellung geprüft und die ursprünglichen Eintragsdaten, Bilder und Hintergrundpinsel wiederhergestellt. Auch ohne Schließmeldung erfolgt die Wiederherstellung vor der Befehlsausführung.

Für das klassische Windows-Menü bereitet ein Worker die Pfadbezeichner vor. Menüanzeige und Aufrufe der Shell-Erweiterungen laufen auf dem UI-Thread, damit Esc und Mausklicks über dieselbe Eingabewarteschlange wie im Hauptfenster eintreffen. Der Umgang mit Wartezeiten und die Isolation von Fehlern in Erweiterungen sind noch offen.

Bei der Übertragung gleichnamiger Ordner untersucht `transfer/merge.rs` nur die für das Zusammenführen nötigen Ebenen. Beim Verschieben prüft [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) benannte Datenströme. Die Identitätsdaten von Quell- und Zielordner werden abgeglichen. Ordner mit verbliebenen Einträgen bleiben erhalten. Nur geleerte Quellordner werden von unten nach oben bearbeitet. [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) erhält ein geprüftes Verzeichnishandle. Auch im Fehlerfall erfolgt keine rekursive Löschung über Pfade.

<a name="version"></a>

## Version und Änderungsprotokoll

1. Ändern Sie in `Cargo.toml` unter `[package]` den Wert `version` und aktualisieren Sie mit `cargo check` die Datei `Cargo.lock`. „Über Fast Explorer“ zeigt diese Nummer an. `build.rs` erzeugt Versionsinformationen und Manifest der ausführbaren Datei und ergänzt für die numerischen Windows-Felder eine abschließende 0.
2. Fügen Sie im [Änderungsprotokoll (japanisches Original)](../CHANGELOG.md) über der ersten Version `## Version — YYYY-MM-DD` ein. `###` kennzeichnet eine Funktionsüberschrift, `- ` eine Änderung. Schreiben Sie jede davon in eine eigene Zeile und setzen Sie Erläuterungen und Links in separate Absätze. Der „Versionsverlauf“ in den Einstellungen zeigt nur Überschriften und Aufzählungen aus dem beim Build eingebetteten Dokument.
3. Tragen Sie neue Funktionsüberschriften und Änderungen in allen acht Sprachen in `src/labels.txt` ein. Mit `cargo test --locked --bin FastExplorer -- view::preferences::tests:: language::tests::` prüfen Sie die Übereinstimmung der ersten Version mit Cargo, die Übersetzungen und die Darstellung in den Einstellungen.

<a name="undo"></a>

## Rückgängig machen und wiederholen

Für das Rückgängigmachen von Dateioperationen speichert `journal::ParentCache` vor dem Verschieben Volume, Datei-ID und Erstellungszeit beider übergeordneter Ordner und aller ihrer Vorfahren. Bei Analysepunkten werden Verknüpfung und Ziel getrennt geprüft. Beim Rückgängigmachen und Wiederholen hält der Worker die Handles der übergeordneten Ordner nur für die Bearbeitung desselben Paars offen und gibt sie beim Wechsel frei. Das Änderungsdatum eines Ordners eignet sich nicht zum Abgleich, da es sich auch beim Hinzufügen von Einträgen ändert. Der Verlauf für beim Zusammenführen verschobene Einträge wird nach dem Aufräumen leerer Ordner festgeschrieben. Wurde der ursprüngliche übergeordnete Ordner entfernt, wird erst der Eintrag, dann der Ordner im Verlauf erfasst. Das Rückgängigmachen erfolgt in umgekehrter Reihenfolge. Die neue ID eines erfolgreich wiederhergestellten Ordners wird in den Verlauf seiner Einträge übernommen.

Beide Bereiche teilen sich einen Verlauf mit bis zu 50 Vorgängen pro Fenster. Die Vorgangsarten sind in `src/journal.rs` unter `Kind` zusammengefasst. Ein Worker prüft die Einträge und trennt Erfolge von Fehlern. Die Oberfläche verschiebt nur die erfolgreichen Einträge in den jeweils anderen Verlauf und aktualisiert die betroffenen Listen. In Eingabefeldern übernimmt die Textbearbeitung das Rückgängigmachen.

- `created.rs` verwaltet das Erstellen leerer Einträge und das Rückgängigmachen. Bei Dateien ist nur ein leerer Standarddatenstrom zulässig. Windows entfernt Verzeichnisse nur, wenn sie leer sind.
- `copies.rs` prüft neue Kopien in einem temporären Bereich am Ziel und erfasst Inhalt und benannte Datenströme. Beim Rückgängigmachen wird der Baum bei geöffnetem Ziel geprüft. Die Verarbeitung erfolgt über die abgeglichenen Handles, beginnend bei den untergeordneten Einträgen. Für einen gesamten Vorgang mit mehreren Dateien lässt sich bei Abstürzen oder konkurrierenden Zugriffen anderer Prozesse keine Atomarität gewährleisten. Beim Wiederholen erhält die Shell aufeinanderfolgende Kopien mit gemeinsamen Prüfdaten für die übergeordneten Quell- und Zielordner als Paket. Namenskonflikte und Fehler werden je Eintrag behandelt.
- `recycled.rs` verwendet die von [PostDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem) gelieferte PIDL und die Eigenschaften des Eintrags im Papierkorb. Beim Wiederherstellen wird der Papierkorb erneut eingelesen und der Eintrag abgeglichen. Beim Wiederholen prüft auch [PreDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem) den Eintrag und das Papierkorb-Flag.

<a name="closed-tabs"></a>

## Geschlossene Tabs wiederherstellen

`ClosedTabs` speichert für bis zu 20 geschlossene Tabs ID, ursprüngliche Position, Navigationsverlauf, Sortier- und Filterkriterien. Beim Schließen werden laufende Vorgänge abgebrochen. Dateiliste, Auswahl und Oberflächenelemente werden nicht in den Verlauf aufgenommen.

Beim Wiederherstellen wird ein Tab mit neuer ID vorbereitet und die Liste wie bei einer normalen Aktualisierung neu eingelesen. Nur bei Erfolg wird der Tab an seiner ursprünglichen Position eingefügt und die zugehörige ID aus dem Verlauf geschlossener Tabs entfernt. Auch wenn währenddessen ein weiterer Tab geschlossen wird, beeinflusst die Anzeigereihenfolge des Verlaufs die Wiederherstellung nicht.

<a name="new-rename"></a>

## Erstellen und Umbenennen

`NewItem::create` führt in einem Worker `File::create_new` oder `fs::create_dir` aus. Beide verhindern das Überschreiben vorhandener Einträge. Ist ein Name vergeben, wird ein neuer Versuch mit einer angehängten Nummer unternommen.

Die Liste wird nur aktualisiert, wenn Tab-ID und Ladegeneration mit den Werten bei Vorgangsbeginn übereinstimmen. Da sich Zeilennummern nach dem Sortieren ändern, wird der auszuwählende Eintrag anhand des tatsächlich vom Worker vergebenen oder geänderten Namens gesucht. Die Namensbearbeitung beginnt nur, wenn der Tab mit dem neuen Eintrag sichtbar ist und keine andere Eingabe begonnen wurde.

Das Feld `TextEdit` der Namensspalte liegt auf der ausgewählten Zeile. Beim Bearbeitungsbeginn scrollt die Liste den Eintrag in den sichtbaren Bereich. Die Auswahlgrenzen werden von Byte- in Zeichenpositionen umgerechnet, damit auch bei japanischen Zeichen und Emojis die Dateierweiterung von der Auswahl ausgenommen bleibt. Esc verwirft die Eingabe, lässt aber bereits erstellte Einträge bestehen.

<a name="roadmap"></a>

## Roadmap

1. Vergleichswerte für WPF unter denselben Bedingungen erheben. Start, Laden der Schriften, erstes Zeichnen der Liste und Ausgabe auf dem Bildschirm getrennt messen.
2. Tastaturnavigation, Fokus und Auswahlmeldungen für Bildschirmleseprogramme in der virtualisierten Liste verbessern. Beim Wechsel über Zeilengrenzen Virtualisierung und Scrollposition gemeinsam prüfen.
3. Kompatibilitätstests für Shell-Vorgänge auf Netzwerkfreigaben und im Papierkorb ausbauen. Individuelle Symbole, Überlagerungen und das Ziehen in den Explorer prüfen.
4. Die Obergrenze des Listencaches bei vielen Tabs, inkrementelle Aktualisierungen durch Ordnerüberwachung, vertikale Tabs und ARM64 prüfen.
