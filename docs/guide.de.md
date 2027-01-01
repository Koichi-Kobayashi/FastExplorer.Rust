<a name="guide-top"></a>

# Fast Explorer – Anleitung

<p align="center">
  <a href="guide.md">日本語</a> &nbsp;·&nbsp;
  <a href="guide.en.md">English</a> &nbsp;·&nbsp;
  <a href="guide.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="guide.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="guide.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="guide.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="guide.hi.md">हिन्दी</a>
</p>

[README](../README.de.md) · [Erste Schritte](../README.de.md#try-it) · [Änderungen](../CHANGELOG.de.md) · [Kompatibilität mit der WPF-Version](interoperability/README.de.md)

| Aufgabe | Themen |
| --- | --- |
| Dateien finden | [Tastenkürzel und Mausaktionen](#guide-shortcuts) · [Navigation und Filter](#guide-navigation) · [Vorschau](#guide-preview) · [Tags](#guide-tags) |
| Ordner wechseln | [Seitenmenü](#guide-sidebar) · [Favoriten](#guide-favorites) · [Startseite und Verlauf](#guide-home) · [Geteilte Ansicht und separate Fenster](#guide-split-view) · [Im Verlauf per Touchpad navigieren](#guide-touchpad) · [Fenster schließen und Anwendung beenden](#guide-exit) |
| Tabs organisieren | [Vertikale Tabs und Auswahlverlauf](#guide-vertical-tabs) · [Tabgruppen](#guide-tab-groups) · [Letzte Sitzung fortsetzen](#guide-sessions) · [Verdeckte Tabs automatisch aktualisieren](#guide-inactive-tabs) |
| Dateien bearbeiten | [Erstellen und Umbenennen](#guide-create-rename) · [Kontextmenü](#guide-context-menu) · [Eigenschaften](#guide-properties) · [Dateien schnell verschieben](#guide-filing) · [Komprimieren und Entpacken](#guide-archives) · [Befehle und Pfadvervollständigung](#guide-commands) · [Dateien mit anderen Anwendungen austauschen](#guide-external-drag-drop) · [Ausschneiden und Einfügen](#guide-cut-paste) |
| Vorgänge überprüfen | [Tastatur und Sprachausgabe](#guide-accessibility) · [Namenskonflikte am Ziel](#guide-conflicts) · [Rückgängig machen und Wiederholen](#guide-history) · [Papierkorb](#guide-recycle-bin) · [Endgültig löschen](#guide-permanent-delete) |
| Ansicht anpassen | [Ansichtsmodi](#guide-views) · [Spalten in der Detailansicht](#guide-columns) · [Einträge gruppieren](#guide-grouping) · [Symbolüberlagerungen für Git und andere Dienste](#guide-overlays) · [Einstellungen und Anleitung](#guide-settings) |

<a name="guide-shortcuts"></a>

## Tastenkürzel und Mausaktionen

| Aktion | Bedienung |
| --- | --- |
| Tab hinzufügen, schließen, wechseln | Strg+T, Strg+W, Strg+Tab bzw. Strg+Umschalt+Tab |
| Tags der ausgewählten Dateien oder Ordner bearbeiten | Strg+K (WPF-Version Strg+T) |
| Zuletzt geschlossenen Tab am ursprünglichen Platz öffnen | Strg+Umschalt+T |
| Im Verlauf der ausgewählten Tabs zurück oder vor | Pfeile links in der Titelleiste |
| Geschlossenen Tab zum Wiederherstellen auswählen oder Verlauf löschen | Uhr in der Titelleiste anklicken oder mit der rechten Maustaste auf „+“ in der Tableiste klicken |
| Tab sperren oder entsperren | Auf den Tabnamen doppelklicken |
| Ordner in einem weiteren Tab öffnen | Rechtsklick auf den Ordnernamen → „In neuem Tab öffnen“ |
| Pfad bearbeiten und aufrufen | Strg+L oder Alt+D, dann Eingabetaste |
| Liste filtern | Strg+F, Eingabetaste für den ersten Treffer, Esc während der Eingabe zum Zurücksetzen |
| Anfang eines Namens suchen | In der Liste tippen. Innerhalb einer Sekunde dasselbe Zeichen wiederholen, um zum nächsten Treffer zu springen |
| Zurück, vor, eine Ebene höher | Alt+←, Alt+→, Alt+↑ |
| Zurück im Verlauf, sonst eine Ebene höher, im Stammverzeichnis zur Startseite | Rücktaste |
| Liste neu laden | F5 oder Strg+R. Scrollposition und Auswahl weiterhin sichtbarer Einträge bleiben erhalten |
| Mehrfachauswahl | Strg+Klick, Umschalt+Klick, Strg+A |
| Auswahlrahmen ziehen | Mit der linken Maustaste außerhalb der Namensspalte oder unter der letzten Zeile ziehen. Zu Beginn Strg zum Hinzufügen drücken, während des Ziehens Esc zum Abbrechen |
| Dateien und Ordner übertragen | Aus der Namensspalte auf einen Ordnernamen oder einen anderen Tab ziehen, auch zwischen beiden Bereichen. Strg kopiert, Umschalt verschiebt auf demselben Laufwerk, Esc bricht ab |
| Zeile wechseln, Auswahl erweitern oder verkleinern | ↑/↓, Bild auf/ab, für die Auswahl Umschalt gedrückt halten |
| Ersten oder letzten Eintrag der Liste oder des Papierkorbs auswählen | Pos1/Ende, mit Umschalt bis dorthin auswählen |
| Aktuelle Zeile in der Detailansicht bei unveränderter Auswahl wechseln | Strg mit ↑/↓, Bild auf/ab oder Pos1/Ende. Strg+Leertaste schaltet die Auswahl dieser Zeile um |
| Horizontal durch die Details scrollen | ←/→. Auswahl und aktuelle Zeile bleiben erhalten |
| Gruppen in der Detailansicht bedienen | Strg+Umschalt mit ↑/↓ wechselt die Überschrift, mit ← klappt es die Gruppe zu, mit → auf, mit der Eingabetaste werden alle Einträge der Gruppe ausgewählt |
| Auswahl in Liste oder Papierkorb aufheben | Esc. Beim Tippen oder Ziehen bricht Esc zuerst die laufende Aktion ab |
| Liste vergrößern oder verkleinern | Über der Liste Strg+Mausrad oder Strg mit Plus/Minus |
| Standardgröße wiederherstellen | Strg+0 |
| Spalten ein- oder ausblenden, Breite oder Reihenfolge zurücksetzen | Rechtsklick auf die Kopfzeile |
| Spaltenbreite ändern | Rechten Rand der Spaltenüberschrift ziehen |
| Spaltenbreite an Inhalt anpassen | Auf den rechten Rand der Spaltenüberschrift doppelklicken |
| Spalte verschieben | Überschrift auf die Zielüberschrift ziehen |
| Pfad des ausgewählten Eintrags kopieren | Rechtsklick auf den Pfad in der Statusleiste → „Vollständigen Pfad kopieren“ |
| Auswahl öffnen | Eingabetaste. Im Papierkorb erscheint die Rückfrage zum Wiederherstellen |
| Kopieren, ausschneiden, einfügen | Strg+C, Strg+X, Strg+V |
| Ordner erstellen | Strg+N |
| Leere Textdatei erstellen | Strg+Umschalt+N |
| Umbenennen | F2. In der Detailansicht kann der Name eines einzeln ausgewählten Eintrags erneut angeklickt werden |
| In den Papierkorb verschieben | Entf |
| Auswahl endgültig löschen (unwiderruflich) | Umschalt+Entf |
| Eigenschaften | Alt+Eingabetaste |
| Erstellen, Kopieren, Umbenennen, Verschieben oder Verschieben in den Papierkorb rückgängig machen bzw. wiederholen | Strg+Z, Strg+Y |
| Eingabe oder Bestätigung abbrechen | Esc |

Pro Fenster merkt sich Fast Explorer bis zu 20 geschlossene Tabs aus beiden Bereichen zusammen. Sie können einen Tab von beiden Seiten aus wieder öffnen. Ist der ursprüngliche Bereich geschlossen, erscheint er im sichtbaren Bereich. Der Ordner wird neu geladen. Bei einem Fehler können Sie es über den Verlauf erneut versuchen. Wiederhergestellt werden Position des Tabs, Vor- und Zurückverlauf, Sortierung, Filter, Schriftgröße, Vorschaubreite, Gruppierung und beide Scrollpositionen. Die Zeilenauswahl entfällt.

<a name="guide-accessibility"></a>

## Tastatur und Sprachausgabe

In der Detailansicht umrandet Fast Explorer bei einer Mehrfachauswahl den Namen in der aktuellen Zeile. Strg+↓ wechselt nur die aktuelle Zeile. Strg+Leertaste fügt sie der Auswahl hinzu oder entfernt sie daraus.

Hat die Liste den Fokus, hebt Esc nur deren Auswahl auf, auch bei offenem Seitenmenü. Liegt der Fokus auf einer Schaltfläche des Seitenmenüs, schließt Esc das Menü und behält die Auswahl bei. Eingaben, Auswahlrahmen und Bestätigungsdialoge haben beim Abbrechen Vorrang.

Über UI Automation erhalten Windows-Hilfstechnologien Informationen über beide Bereiche, die ausgewählten Tabs, Spaltenüberschriften und sichtbaren Zellen der Detailansicht, Eingabefelder und Status. Bei der Tag-Suche unterscheidet die Spalte mit dem vollständigen Pfad gleichnamige Dateien. Im Papierkorb lassen sich in einer Tabelle mit sechs Spalten auch Einträge mit gleichem Herkunftsort und Löschzeitpunkt einzeln auswählen. Beide Scrollpositionen lassen sich über Hilfstechnologien als Zahlen vorgeben. Prüfen Sie bei identischen Namen zuerst, auf welcher Seite Sie sind. Zeilen entstehen je nach sichtbarem Ausschnitt. Ein vollständiger Abruf aller Einträge und das Verhalten mit einzelnen Bildschirmleseprogrammen wurden noch nicht geprüft.

<a name="guide-create-rename"></a>

## Erstellen und Umbenennen

Zum Erstellen wählen Sie „…“ rechts auf der Symbolleiste oder klicken mit der rechten Maustaste auf eine freie Stelle der Liste. Es gelten dieselben Kürzel wie in der WPF-Version. Ordner und Textdateien erhalten Standardnamen in der Anzeigesprache, Textdateien zusätzlich die Endung `.txt`. Bei Namenskonflikten beginnt die Nummerierung mit `(1)`.

Unter „Einstellungen“ → „Dateien und Tabs“ → „Symbolleiste anpassen“ legen Sie die sichtbaren Schaltflächen und ihre Reihenfolge fest. Abgewählte oder aus Platzgründen ausgeblendete Aktionen finden Sie unter „…“. Auch wenn Sie die Befehlsleiste oberhalb der vertikalen Tabs unter „Darstellung“ ausblenden, können Sie mit `/` Befehle in die Adressleiste eingeben.

Nach dem Erstellen oder mit F2 scrollt die Liste zur Zeile und öffnet ein Eingabefeld in der Namensspalte. In der Detailansicht können Sie auch einen einzelnen Eintrag auswählen, kurz warten und seinen Namen erneut anklicken. Das Feld erscheint nach Ablauf der Doppelklickzeit. Ein schneller Doppelklick öffnet den Eintrag.

Bei Mehrfachauswahl bearbeitet F2 nur die aktuelle ausgewählte Zeile. Reiner Leerraum stellt den alten Namen wieder her. Unmittelbar nach dem Bestätigen öffnet die Eingabetaste den umbenannten Eintrag, F2 bearbeitet ihn erneut. Wenn Sie mit ↑/↓ wechseln, bleibt der so gewählte Eintrag nach der Sortierung ausgewählt. Beim Öffnen eines Ordners mit der Eingabetaste wird dort der erste Eintrag ausgewählt.

Bei Dateien ist der Name ohne Erweiterung markiert, bei Ordnern der ganze Name. Strg+A markiert auch die Erweiterung. Bestätigen Sie mit der Eingabetaste. **Esc oder ein Klick außerhalb des Felds bricht nur das Umbenennen ab.** Neu erstellte Einträge bleiben bestehen. Ein Klick auf eine andere Zeile wählt sie aus, ohne gleich deren Namen zu bearbeiten. Bei laufender IME-Konvertierung gelten Eingabetaste und Esc für die Texteingabe.

Bei einem Namenskonflikt oder einer belegten Datei sehen Sie die Ursache. Solange der Eintrag ausgewählt bleibt, können Sie den Vorschlag korrigieren und mit der Eingabetaste erneut bestätigen. Passt ein neuer Eintrag nicht zum Filter, wird der Filter aufgehoben. Passt ein bestehender Eintrag nach dem Umbenennen nicht mehr, bleibt der Filter aktiv und der Eintrag verschwindet aus der Ansicht.

Reservierte, ungültige oder zu lange Namen bleiben zur Korrektur im Feld. Hat sich das Ziel selbst geändert, wählen Sie es erneut aus. Beim Eingeben eines Namens, einer Adresse, eines Filters oder Befehls schließt Strg+W weder den Tab noch löscht es das Wort. Verwenden Sie F5 und Strg+Umschalt+T erst nach Abschluss der Eingabe.

<a name="guide-navigation"></a>

## Navigation und Filter

Beim Laden eines Ordners gilt nach Abschluss die zuletzt eingegebene Filterbedingung. Ändert sich der Filter, bleiben nur sichtbare Treffer ausgewählt. Strg+A in einer gefilterten Liste erfasst auch nach dem Aufheben des Filters nur die zuvor sichtbaren Treffer.

Relative Pfade beziehen sich auf den aktuellen Tab. Anführungszeichen um den Pfad sind zulässig. Angaben ohne Trennzeichen nach dem Laufwerk, etwa `C:資料`, funktionieren nur auf demselben Laufwerk. Bei einem Fehler bleiben Ort und Verlauf erhalten. Wenn Sie noch keine andere Aktion begonnen haben, lässt sich der Pfad direkt korrigieren.

„Liste filtern“ sucht im aktuellen Ordner nach Namensteilen, unabhängig von Groß- und Kleinschreibung. Platzhalter wie `*.txt` oder `資料1?.TXT` sind möglich. Der Filter gilt pro Tab und bleibt beim Wechsel zwischen normalen Ordnern erhalten. Auf der Startseite und in Tag-Ansichten wird er gelöscht.

Außerhalb der Eingabe bietet ein Rechtsklick ins Filterfeld „Nur Dateien“ und „Nur Ordner“. Beide Optionen lassen sich mit dem Namensfilter kombinieren. „Dateien und Ordner“ lässt nur den Namensfilter aktiv. × oder Esc während der Eingabe hebt beide Filter auf. Duplizierte oder im selben Fenster erneut geöffnete Tabs behalten den Typfilter. Nach einem Neustart oder Wechsel in ein anderes Fenster bleibt nur der Namensfilter erhalten.

Klicken Sie in der Adressleiste auf einen übergeordneten Ordner, um dorthin zu wechseln. „…“ zeigt ausgelassene Ebenen. Fehlt dafür der Platz, klicken Sie mit der rechten Maustaste auf den aktuellen Ordnernamen. Ein Klick auf diesen Namen oder den Stift rechts öffnet die Pfadeingabe. Ein Klick außerhalb zeigt wieder die einzelnen Ebenen. In Tag-Listen ist der Pfad schreibgeschützt. „Vollständigen Pfad kopieren“ in der Symbolleiste kopiert den Pfad des aktuellen Ordners.

Eine Ebene höher führt vom Stamm eines Laufwerks zur Startseite, vom Stamm einer Netzwerkfreigabe zum freigebenden Server.

Tippen Sie in der Liste rasch `a` und `p`, um den ersten sichtbaren Namen in Anzeigereihenfolge auszuwählen, der mit `ap` beginnt. Die Groß- und Kleinschreibung spielt keine Rolle. Wiederholtes `a` durchläuft die Treffer und beginnt am Ende von vorn. Innerhalb einer Sekunde nach der letzten Eingabe löscht die Rücktaste das letzte Suchzeichen und sucht erneut. Esc oder eine Pause von mindestens einer Sekunde beendet die Suche. In Textfeldern und während der IME-Konvertierung wechselt die Rücktaste keinen Ordner.

Die Suche nach Anfangszeichen verändert die Anzahl der Zeilen nicht. Nach Strg+F und der Eingabetaste durchsucht sie die Filterergebnisse. Ohne Treffer bleibt die Auswahl unverändert.

Die seitlichen Maustasten wechseln wie die Symbolleiste im Ordnerverlauf des Tabs. An dessen Enden passiert nichts. Soll die Zurück-Taste wie früher zum übergeordneten Ordner führen, deaktivieren Sie unter „Einstellungen“ → „Allgemein“ → „Maus“ die Option „Mit Zurück im Ordnerverlauf zurückgehen“. Ältere Versionen speicherten automatisch den ausgeschalteten Zustand. Beim Update wird die Option einmalig aktiviert.

Unter „Dateien und Tabs“ ermöglicht „Ganze Zeile“ auch in anderen Spalten das Auswählen und Ziehen mit der linken Maustaste. Bei der Vorgabe „Erste Spalte“ beginnt dort die Rechteckauswahl. In normalen Detaillisten gilt für beide Einstellungen Folgendes.

| Stelle | Doppelklick | Rechtsklick |
| --- | --- | --- |
| Namensspalte einschließlich Symbol | Ordner aufrufen oder Datei mit der Standardanwendung öffnen | Menü des Eintrags |
| Rechts der Namensspalte oder unter der letzten Zeile | Übergeordneten Ordner öffnen | Menü des aktuellen Ordners |

Ein Rechtsklick auf eine Gruppenüberschrift öffnet kein Menü. Im mit WPF geteilten Feld `IsRowSelectionFirstColumnOnly` entspricht `true` der Option „Erste Spalte“, `false` der Option „Ganze Zeile“.

<a name="guide-archives"></a>

## Komprimieren und Entpacken

Markieren Sie Dateien oder Ordner und wählen Sie per Rechtsklick „Komprimieren“ für ZIP oder 7z. „Komprimierung und Kennwort…“ bietet Ausgabename, Format, sechs Stufen von unkomprimiert bis maximal, Teilgröße und Kennwort, für 7z auch Wörterbuchgröße, Wortgröße und Threads. Ohne Kennwort bleibt das Archiv unverschlüsselt. Bei ZIP bleiben die Namen sichtbar, bei 7z wird auch der Kopf mit den Namen verschlüsselt.

Bei einem Eintrag wird `.zip` oder `.7z` angehängt, etwa `見積.txt.zip` für `見積.txt`. Bei mehreren dient der Name des übergeordneten Ordners als Basis, direkt unter einem Laufwerk oder einer Freigabe `Archive`. Der Menüvorschlag kann bei Konflikten eine Nummer erhalten. Vor dem Start wird die Windows-Grenze von 255 UTF-16-Einheiten einschließlich Erweiterung und Teilnummer geprüft, bei bekannter Anzahl nochmals mit der letzten Nummer.

- **ZIP.** Wie bei WPF sind für Kennwörter standardmäßig druckbare ASCII-Zeichen vorgesehen. Bestätigen Sie bei anderen Zeichen, etwa Japanisch, die eingeschränkte Kompatibilität per Kontrollkästchen. Das Kennwort bleibt dann unverändert. Für 7z und zum Entpacken entfällt diese Rückfrage. „Threads“ erlaubt Auto oder bis zu acht Threads, höchstens so viele wie logische Prozessoren. Aufeinanderfolgende Dateien bis 4 MiB werden parallel verarbeitet, bei Auto ab 64 KiB mit höchstens vier Threads. Große und unkomprimierte Dateien werden nacheinander geschrieben.
- **7z.** Bis zu 256 Threads, höchstens die Zahl logischer Prozessoren. „Auto“ verwendet meist einen Thread, mit Kennwort je nach Prozessorzahl, Eingabegröße und einem Viertel des verfügbaren physischen Speichers bis zu vier. Ist der freie Speicher unbekannt, bleibt es bei einem. Die Schätzung umfasst pro Thread Komprimierung und Eingabepuffer, ohne Ausgabe und Verschlüsselung. Reduzieren Sie bei Speicherknappheit Wörterbuchgröße oder Threadzahl. Mit expliziter Threadzahl (auch 1) oder Kennwort fasst die Solid-Komprimierung bis zu 256 Einträge und 64 MiB Eingabe pro Block zusammen. Größere Einzeldateien werden separat komprimiert.

Die Fortschrittsanzeige zeigt den aktuellen Eintrag und verfahrensabhängige Einstellungen, verarbeitete Anzahl und Datenmenge, momentane und mittlere Geschwindigkeit, Geschwindigkeitsverlauf und geschätzte Restzeit. Esc bricht vor der Übernahme der Ausgabe ab.

**Geteilte Archive.** Planen Sie vorübergehend Platz für das vollständige Archiv und alle Teile ein. Wie bei WPF wird byteweise in höchstens 10.000 Teile aufgeteilt. `.001` wird zuletzt bereitgestellt. Bei vorhandenen Archiven oder Teilen wird ein anderer Name verwendet. Legen Sie zum Entpacken alle Teile in denselben Ordner und wählen Sie nur `.zip.001` oder `.7z.001` aus.

Klicken Sie mit der rechten Maustaste auf ZIP- oder 7z-Archive und wählen Sie „Entpacken“. Bei wenigen lokalen Archiven mit eindeutig falscher Signatur fehlt der Befehl, bei Cloud- und Netzwerkdateien erfolgt die Prüfung beim Entpacken. Unterstützt werden auch BZip2, PPMd und Zstandard für beide Formate sowie Deflate, LZ4 und Brotli für 7z.

| Aktion | Ziel |
| --- | --- |
| Dateien entpacken (Strg+E) | Bei einem Archiv einen neuen Ordner eingeben oder per „Durchsuchen…“ einen vorhandenen wählen |
| Hier entpacken (intelligent) (Strg+Umschalt+E) | Einen einzelnen obersten Eintrag direkt, mehrere in einen Ordner mit dem Archivnamen entpacken |
| Hier entpacken | Aktueller Ordner |
| Entpacken nach … | Ordner mit dem Archivnamen |

Strg+E schlägt den Archivnamen vor. Ein manuell eingegebener absoluter Pfad erstellt einen neuen Ordner unmittelbar unter einem vorhandenen Ordner. Bei Namensgleichheit wird er üblicherweise nummeriert, damit sich die Inhalte nicht vermischen. „Durchsuchen…“ entpackt in den gewählten Ordner. Bearbeiten Sie den Pfad danach, wird wieder ein neuer Ordner erstellt.

Bei mehreren Archiven werden neu angelegte direkte Unterordner zusammen ausgewählt. Beim reinen Zusammenführen bleibt die bisherige Auswahl. Nach Nummerierung oder teilweise fehlgeschlagener Ausgabe zeigt „Entpackergebnis“ bis zu 128 tatsächliche Ziele, bei einem Vorbereitungsfehler sehen Sie Archivname und Position.

„Entpacken“ → „Mit Kennwort entpacken…“ erlaubt ein gemeinsames Ziel für mehrere Archive. Verwenden Sie ein gemeinsames Kennwort oder lassen Sie das Feld für die Einzelabfrage bei verschlüsselten Archiven leer. Kennwörter werden nicht in den Einstellungen gespeichert.

„Dateien entpacken“ und beide Varianten von „Hier entpacken“ führen gleichnamige Ordner zusammen. Bei Dateikonflikten erscheint nach Prüfung aller Archive eine horizontal scrollbare Liste der Archive und Überschreibziele. Der Fokus liegt anfangs auf „Abbrechen“.

- „Überschreiben“ ersetzt alle aufgeführten Dateien. Andere Dateien bleiben erhalten. **Strg+Z macht das Überschreiben nicht rückgängig.**
- „Nummer anhängen“ speichert den obersten Eintrag separat, bei Konflikten im Ordner den gesamten Ordner.
- „Abbrechen“ oder Esc lässt das Ziel unverändert.

„Entpacken nach …“ und „Mit Kennwort entpacken…“ nummerieren standardmäßig. Letzteres bietet auch „Vor dem Überschreiben fragen“ und „Entpacken abbrechen“. Treffen mehrere Archive dieselbe Datei oder wäre ein Ersetzen etwa bei Schreibschutz unsicher, nummeriert die direkte Entpackfunktion. Bei ausdrücklich gewählter Rückfrage bricht sie ab.

Alle Inhalte benötigen temporär freien Platz. Ändert sich das Ziel während der Rückfrage, wird die Übernahme abgebrochen. Beim Überschreiben bleiben die Originale bis zum vollständigen Abschluss gesichert. Nach einem Fehler werden sie wiederhergestellt und neue Einträge möglichst entfernt. Zwischenzeitlich von anderen Apps gleichnamig gespeicherte Dateien bleiben erhalten. Falls eine Wiederherstellung scheitert, wird der Sicherungsort angezeigt.

Ohne zu überschreibende Dateien bleiben bereits übernommene Einträge bestehen. Es gibt weder automatische Wiederherstellung nach erzwungenem Beenden oder Stromausfall noch Strg+Z nach dem Entpacken.

Für 7z nutzt Fast Explorer [sevenz-rust2 0.30.0](https://docs.rs/sevenz-rust2/0.30.0/sevenz_rust2/) mit LZMA und LZMA2 sowie den oben genannten Verfahren zum Entpacken. Links werden nicht wiederhergestellt. Kopf und jedes Decoder-Wörterbuch sind jeweils auf 128 MiB begrenzt.

<a name="guide-context-menu"></a>

## Kontextmenü

Ein Rechtsklick auf einen ausgewählten Namen erhält die Mehrfachauswahl. Rechts der Namensspalte ändert auch ein Rechtsklick auf andere Zeilen die Auswahl nicht.

Bei mehreren Einträgen sehen Sie die Häufigkeit jedes Tags. Anklicken entfernt einen überall vergebenen Tag von allen oder weist einen fehlenden oder teilweise vergebenen Tag allen zu. Sie können teilweise vergebene Tags auch vollständig entfernen.

„Einfügen“ erfordert Dateien in der Zwischenablage, „Verknüpfung einfügen“ akzeptiert auch Text. Nicht verfügbare Einfügeaktionen erscheinen nicht unter „Häufige Aktionen“.

Die Größe wird pro Datei auf ganze KB (1.024 Byte) aufgerundet. Die Zifferngruppierung folgt Windows, Ordner zeigen `<DIR>`. Die Statusleiste nennt bei Einzelauswahl den vollständigen Pfad, sonst die Anzahl. Rechts summiert sie die Dateigrößen in Byte vor der Umrechnung, ohne Ordnerinhalte. Dadurch kann die Summe von der Spalte abweichen. Ein Klick auf eine freie Stelle hebt die Auswahl auf. Die Vergrößerung gilt pro geöffnetem Tab. Standardwerte sind Schriftgröße 13 (einstellbar von 8 bis 24), Zeilenhöhe 24 und Symbolgröße 18.

Per Rechtsklick auf eine freie Stelle erreichen Sie „Ansichtsmodus“, „Sortieren“ und „Gruppieren nach“. Wählen Sie Sortierschlüssel und Richtung getrennt. Das Erstellungsdatum funktioniert auch bei ausgeblendeter Spalte. „Tags“ vergleicht die in Anzeigereihenfolge verketteten Namen ohne Beachtung der Großschreibung. Kein Tag entspricht einer leeren Zeichenfolge, Gleichstände folgen der natürlichen Namenssortierung.

- „Neu“ → „Verknüpfung…“ erstellt im aktuellen Ordner eine `.lnk` zur gewählten Datei. Beim Abbrechen bleibt die Zeilenauswahl bestehen.
- „Verknüpfung einfügen“ auf einer freien Stelle erzeugt `.lnk`-Dateien aus kopierten Dateien, Ordnern oder vollständigen Pfaden als Text. Namenskonflikte werden nummeriert. Die Originale bleiben am Ort. Fehlen inzwischen einzelne Quellen, werden die übrigen berücksichtigt.
- „Verknüpfung im Startmenü erstellen“ fügt den einzelnen Eintrag oder bei einem Klick auf eine freie Stelle den aktuellen Ordner der Programmliste des Benutzers hinzu. Angeheftete Einträge und Autostart bleiben unverändert.
- „Öffnen mit“ für eine Datei zeigt abhängig von der Erweiterung bis zu 16 von Windows empfohlene Apps, bei fehlenden Symbolen nur Namen. „Andere App auswählen...“ öffnet den Windows-Dialog auch während des Ladens oder ohne Vorschläge.
- „Vollständigen Pfad kopieren“ kopiert die ausgewählten Pfade in Listenfolge, je einen pro Zeile.
- „Shell extensions“ zeigt je nach Datei, Ordner oder freier Stelle die registrierten Windows-Erweiterungen. Öffnen Sie das Untermenü bei laufender Pfadermittlung nach kurzer Wartezeit erneut. Fehlende Befehle finden Sie unter „Klassisches Windows-Menü anzeigen“. Manche Erweiterungen brauchen Zeit zum Anzeigen und Ausführen.

Unter „Einstellungen“ → „Kontextmenü“ ordnen Sie Favoriten aus 19 Aktionen einschließlich Tags, Komprimieren und Entpacken an. Markieren Sie im offenen Menü „Aktionen auswählen…“ mehrere Aktionen, klicken Sie außerhalb und verwenden Sie „Nach oben“ oder „Nach unten“. „★ Häufige Aktionen“ zeigt nur am angeklickten Ort verfügbare Befehle. „Öffnen mit“ bietet dort dieselben Apps an.

„Im Terminal öffnen“ verwendet den angeklickten Ordner bzw. bei freier Stelle den aktuellen Ordner als Arbeitsverzeichnis. Die Reihenfolge ist PowerShell 7, Windows PowerShell, Eingabeaufforderung und Windows Terminal. Um gleichnamige Programme zu vermeiden, wird weder im Arbeitsverzeichnis noch im PATH gesucht. Auf den Standardpfad von PowerShell 7 folgen systemweit registrierte Installationen auf Festlaufwerken. PowerShell startet ohne Profil. Auch Windows PowerShell 5.1 behandelt eckige Klammern wie in `[資料]` wörtlich. Ein ausdrücklich benanntes Programm wird nicht durch ein anderes ersetzt.

<a name="guide-properties"></a>

## Eigenschaften

Für einen Eintrag öffnen Alt+Eingabetaste oder „Eigenschaften“ im Kontextmenü den Dialog. Unter „Allgemein“ prüfen und speichern Sie Schreibschutz, Versteckt, System und Archiv. „Details“ zeigt Erstellung, Änderung und letzten Zugriff. Beim Speichern werden Ziel und übergeordneter Ordner erneut geprüft. Hat sich das Ziel geändert, schließen und öffnen Sie den Dialog erneut.

„Sicherheit“ lädt die erlaubenden und verweigernden Regeln samt Vererbung. Die effektiven Rechte einzelner Benutzer prüfen Sie über „Windows-Eigenschaften…“. Für mehrere Einträge eines Ordners öffnet sich der Windows-Dialog direkt. Beschränken Sie eine Tag-Auswahl mit unterschiedlichen Herkunftsorten auf einen Ordner.

<a name="guide-filing"></a>

## Dateien schnell verschieben

Wählen Sie einen Eintrag aus und drücken Sie zweimal innerhalb von 500 ms die Leertaste. Zur Auswahl stehen die ersten fünf verfügbaren Favoriten, Dokumente und „Nur heute (Datum)“ auf dem Desktop. Wählen Sie mit ↑/↓ und bestätigen Sie mit der Eingabetaste oder „Verschieben“. Esc bricht ab. „Nur heute“ wird erst nach Bestätigung bei Bedarf erstellt. Der Name verwendet die Anzeigesprache und das kurze Windows-Datum mit `-` anstelle von `/`.

Gedrückthalten zählt einmal. Ein Auswahlwechsel zwischen den Tastendrücken oder eine Mehrfachauswahl verhindert das Öffnen. Ausgeschlossen sind der bisherige übergeordnete Ordner, der Eintrag selbst, seine Unterordner und doppelte Ziele. Noch geprüfte Favoriten sind nicht wählbar. Verschwindet der gewählte Vorschlag, wählen Sie erneut.

<a name="guide-commands"></a>

## Befehle und Pfadvervollständigung

Ein Dateipfad in der Adressleiste öffnet den übergeordneten Ordner und markiert die Datei. Die Eingabetaste in der Liste öffnet sie mit der Standardanwendung. Im Befehlsfeld übergibt `/open "資料 1.txt"` wie bei WPF den Pfad zum Öffnen an den Windows-Explorer, `/explorer "資料 1.txt"` markiert die Datei dort.

Direkte Ziele sind auch im Befehlsfeld möglich, etwa `C:\資料 1`, `.\資料`, `..\`, `%TEMP%`, UNC-Pfade oder `tag:キー`. `/open` allein öffnet den aktuellen Ordner im Windows-Explorer.

Drücken Sie in der Liste `/`. Befehle erscheinen standardmäßig in der Adressleiste. „Darstellung“ → „Befehlsleiste anzeigen“ ermöglicht die Eingabe bei beiden Tab-Ausrichtungen in der Titelleiste. F1 zeigt während der Eingabe die Hilfe ohne Ausführung. In der geteilten Ansicht wechseln Strg+L und Strg+R Eingabe und Vervollständigung nach links oder rechts. Explizite Angaben `/L` oder `/R` haben Vorrang. `/help` zeigt Befehle und Kurznamen. `/sort date` sortiert nach Änderung, `/filter *.txt` filtert Textdateien.

Mit `/R sort date` sortieren Sie rechts, mit `/L refresh` aktualisieren Sie links. Ohne Teilung gilt der sichtbare Bereich. Setzen Sie Namen mit Leerzeichen in doppelte Anführungszeichen. `/up` führt eine Ebene höher, `/nt` fügt einen Tab hinzu und `/reload` aktualisiert. `/r` allein aktualisiert, `/R` vor einem Befehl wählt rechts.

- `/mkdir 資料` und `/touch "予定 1.txt"` brechen bei Namenskonflikten ab.
- `/mkdir "資料\写真"` erstellt nach Rückfrage auch fehlende Zwischenordner, höchstens 128 Ebenen einschließlich Ziel. Strg+Z entfernt nur die dabei erstellten leeren Ordner von innen nach außen, Strg+Y wiederholt die Aktion. `/touch "..\予定 1.txt"` erfordert einen vorhandenen Ordner. Absolute Pfade und Umgebungsvariablen im übergeordneten Pfad sind möglich, `..` in relativen Pfaden nur am Anfang. Kein Erstellen über Links.
- `/select *.txt` wählt sichtbare Treffer aus. `/hidden` schaltet versteckte Dateien um.
- `/ren "予定 1.txt" 予定.txt` benennt einen sichtbaren Eintrag um. Für andere Ordner wie bei `/ren "資料\予定 1.txt" 予定.txt` prüfen Sie beide vollständigen Pfade. Die Umbenennung bleibt im selben Ordner. Geben Sie den alten Namen auch bei reinem Wechsel der Großschreibung exakt an. Links als Zwischenstation und in der aktuellen Liste versteckte Einträge sind ausgeschlossen.
- `/move 予定.txt 資料` verschiebt sichtbare Einträge. Aus anderen Ordnern wie bei `/move "資料\予定 1.txt" 予定.txt` können Sie nach Prüfung beider Pfade je eine Datei oder einen Ordner auf demselben Volume verschieben. Kein Überschreiben, Zusammenführen oder Verschieben in sich selbst oder Unterordner. Verschieben von Ordnern, Rückgängigmachen und Wiederholen aktualisieren die betroffenen Tab-Pfade beider Seiten.
- `/del 予定.txt` erfordert genau einen sichtbaren Namen in exakter Schreibweise. Eine Rückfrage geht dem Verschieben in den Papierkorb voraus.
- `/copy 予定.txt 資料\控え.txt` kopiert eine sichtbare Datei unter neuem Namen. Bei anderen Ordnern mit relativem oder absolutem Pfad wie `/copy "資料\予定 1.txt" 控え.txt` prüfen Sie Quelle und Ziel und klicken auf „Kopieren“. Dafür sind eine reguläre Datei und ein neuer Zielname erforderlich. Links, Namenskonflikte oder ausgetauschte Dateien oder Elternordner während der Bestätigung führen zum Abbruch.
- `/cmd`, `/powershell` und `/terminal` starten im aktuellen Ordner. `/code` und `/explorer` akzeptieren auch Pfade. Installieren Sie benötigte externe Apps separat.

Die Adressleiste (Strg+L), `/cd` und `/newtab` schlagen Ordner vor. ↑/↓ wählt, Tab ergänzt bis zur nächsten Ebene und die Eingabetaste öffnet das Ziel. Relative Pfade zum aktiven Bereich und zitierte Pfade mit Leerzeichen funktionieren ebenfalls.

<a name="guide-split-view"></a>

## Geteilte Ansicht und separate Fenster

Das geteilte Rechteck der Symbolleiste schaltet die Teilung um. Rechts erscheint beim ersten Mal derselbe Ort wie links, auch bei einem Tag. Beide Seiten verwalten Ordner, Tabs, Sperren, Verlauf und Auswahl unabhängig. Erneutes Teilen stellt die letzten rechten Tabs wieder her. Ziehen Sie die Trennlinie oder doppelklicken Sie darauf für gleiche Breiten. Kürzel und Navigation ganz links wirken auf den zuletzt benutzten Bereich.

„In den anderen Bereich verschieben“ im Tab-Kontextmenü teilt das Fenster bei Bedarf. Nach dem Verschieben des letzten Tabs bleibt die Startseite zurück. Bei bestehender Teilung lassen sich auch gesperrte Tabs verschieben. Vor automatischer Teilung oder Fensterwechsel entsperren Sie den Tab. Ladende Tabs können nicht verschoben werden. Ein Rechtsklick auf einen vertikalen Tab der Gegenseite allein wechselt das Ziel etwa von F5 nicht.

Ziehen Sie einen horizontalen Tab auf die hervorgehobene Trennlinie, um ihn auf der anderen Seite direkt hinter gesperrten Tabs abzulegen. Für ganze Gruppen ziehen Sie die Überschrift in die andere Tableiste.

Mehrere Rust-Fenster zeigen farbige Nummern in der Titelleiste. Wählen Sie im Tab-Kontextmenü unter „In geöffnetes Fenster“ eine Nummer zum Duplizieren oder Verschieben in dessen aktiven Bereich. Gesperrte Tabs lassen sich nur duplizieren. WPF-Fenster und Testfenster mit anderem Einstellungsverzeichnis sind ausgeschlossen.

Ziehen Sie vertikale oder horizontale Tabs in die Tableiste eines anderen Fensters mit denselben Einstellungen. Sie landen vor oder hinter dem nächsten Tab des Zielbereichs und übernehmen ggf. dessen Gruppe. Außerhalb der Tableisten entsteht am Ablageort ein neues Fenster, am Bildschirmrand innerhalb des Arbeitsbereichs. Gruppenüberschriften sowie gesperrte, noch ladende oder gerade gefilterte Tabs lassen sich nicht abtrennen.

„Registerkarte in neuem Fenster duplizieren“ und „Registerkarte in neues Fenster verschieben“ übernehmen Ort, Filter, Sortierung, Schriftgröße, Vorschaubreite, Gruppierungsart und Scrollposition. Auch der letzte Tab kann wechseln. Nach erfolgreicher Übergabe öffnet sich an seiner Stelle die Startseite. Bestätigt das neue Fenster die Listenanzeige nicht innerhalb von 30 Sekunden, bleibt der Ursprungstab erhalten.

<a name="guide-sidebar"></a>

## Seitenmenü

Oben links schalten die drei Striche das Menü um, bei Tastaturfokus öffnen Sie mit → und schließen mit ←. Ziehen Sie den rechten Rand des offenen Menüs auf 160 bis 480 Punkte. Ein Doppelklick stellt 250 Punkte wieder her. Eingeklappt bleibt eine feste Symbolleiste, ausgeklappt gilt die letzte Breite. Beide Bereiche teilen das Menü. Schmale Fenster beschränken nur die angezeigte Breite. WPF teilt den Öffnungszustand. Die Breite speichert die Rust-Version separat nach dem Ziehen.

„Angeheftet“, „Laufwerke“, „Tags“ und „Cloudlaufwerke“ lassen sich per Klick auf die Überschrift ein- und ausklappen. Das erneute Öffnen des Menüs klappt alle Gruppen auf, behält jedoch den Zustand der Laufwerksbäume bei. Der Pfeil links vom Laufwerk lädt dessen Unterordner. Im eingeklappten Menü öffnen ein Klick auf das Gruppensymbol oder die Eingabetaste bei Fokus darauf die Unterpunkte seitlich.

„Cloudlaufwerke“ zeigt neben OneDrive lokal erkannte iCloud Photos und beispielsweise anhand der Volumebezeichnung erkanntes Google Drive an. Daraus lässt sich kein Synchronisierungsstatus ableiten. Über den Schnellzugriff der „Startseite“ erreichen Sie auch nicht angeheftete bekannte Ordner wie Desktop und Downloads. „Einstellungen“ bleibt unten.

<a name="guide-favorites"></a>

## Favoriten

Beim ersten Start mit neuen Einstellungen werden der Papierkorb und die von Windows gefundenen Ordner Desktop, Downloads, Dokumente, Bilder, Musik und Videos angeheftet. Verfügbare Laufwerke, erkanntes OneDrive direkt im Benutzerordner und „Netzwerk“ werden ohne Anheften hinzugefügt. Unbestätigte Laufwerke entfallen. Nach einer Migration oder dem Leeren Ihrer Favoriten werden keine Vorgaben ergänzt.

Mit dem Stern in der Adressleiste speichern Sie den aktuellen Ordner. „An Seitenleiste anheften“ zeigt ihn links an. Ein erneuter Klick ermöglicht Umbenennen des Anzeigenamens, Anheften, Lösen oder Entfernen. Der Ordner bleibt unverändert.

„Favoriten“ links durchsucht Namen in der Anzeigesprache, gespeicherte Namen und Pfade. ↑/↓ und Eingabetaste öffnen ein Ziel, Esc schließt. Rechts pro Zeile finden Sie Anheften, Öffnen in neuem Tab und Bearbeiten. Ein Rechtsklick bietet zusätzlich Lösen und Entfernen. Die Auswahl folgt dem Ort bei neuer Reihenfolge. Favoriten teilen sich beide Versionen über `favorites.json`, der Rust-eigene Verlauf bleibt in `library-v1.txt`.

<a name="guide-tags"></a>

## Tags

In einem normalen Ordner bearbeitet **Strg+K** die Tags einer Datei oder eines Ordners. Bei Mehrfachauswahl gilt dies nur für die aktuelle Zeile, die Auswahl bleibt erhalten. **Strg+T** bearbeitet Tags in WPF und öffnet hier einen Tab.

Öffnen Sie „Tags“ per Rechtsklick auf Datei, Ordner oder Tab. Erstellen Sie Tags mit Name und Farbe oder wählen Sie bei mehreren Einträgen „Der Auswahl zuweisen“ oder „Aus Auswahl entfernen“. Namensspalte und Tabs zeigen bis zu drei farbige Markierungen.

Ein Klick auf einen farbigen Tag im Seitenmenü zeigt Treffer im aktiven Tab des gewählten Bereichs. Bei gesperrtem Tab oder Mittelklick öffnet sich ein neuer. Ein Rechtsklick öffnet „Tags verwalten...“ für diesen Tag.

Rechtsklick auf die Überschrift „Tags“ oder „Tags“ in den Einstellungen durchsucht alle Tags. Die Liste zeigt Farbe, Namen, Reihenfolge und je Zeile „Bearbeiten“ und „Löschen“. Neue Einstellungen enthalten die Systemtags „Home“, „Hobby“, „Work“, „Photos“ und „Important“. Vorhandene Tags werden nicht zurückgesetzt. Bei gleichen Namen hilft der Schlüssel im Menü. Systemtags sind unveränderlich. Lösen Sie eigene Tags vor dem Löschen von allen Einträgen.

Die mit WPF geteilte `data.db` übernimmt beim ersten Mal Tags und Zuweisungen aus einer vorhandenen `tags-v1.txt` und behält die Quelldatei. Wählen Sie beim Erstellen Anzeigename, Farbe und Reihenfolge (Vorgabe 100, auch negativ). Sortiert wird aufsteigend, dann nach Anzeigename. „Speichern“ übernimmt aus der Suche nur geänderte Zuweisungen gemeinsam. Beim erneuten Fokus werden Änderungen anderer Fenster nachgeladen.

Bei der Suche unterscheidet „Vollständiger Pfad“ gleichnamige Treffer. Klicken Sie zum Sortieren auf die Überschrift und ziehen Sie den Rand für die Breite. Breite, Position und Sichtbarkeit werden unabhängig von normalen Ordnern gespeichert. Rechtsklick auf den vollständigen Pfad öffnet das passende Menü. Zum Ablegen verwenden Sie den Ordnernamen.

- Strg und Umschalt ermöglichen Mehrfachauswahl, Ziehen außerhalb der Namensspalte oder unter der Liste die Rechteckauswahl. Rechtsklick auf einen ausgewählten Namen oder Pfad behält die übrige Auswahl bei.
- Sie können gemeinsam Tags vergeben oder entfernen, kopieren (Strg+C), ausschneiden (Strg+X) und in den Papierkorb verschieben (Entf). Vermeiden Sie dabei die gleichzeitige Auswahl von Eltern und Kindern.
- Zum Einfügen (Strg+V) wählen Sie genau einen echten Ordner als Treffer. Der Tag selbst ist kein Ziel. Die Eingabetaste öffnet einen einzelnen Treffer. Mehrere Pfade können Sie per Kontextmenü kopieren und mit Alt+Eingabetaste Eigenschaften prüfen. Für eine Datei ist die App wählbar, für einen Ordner auch ein separates Fenster, Terminal oder Anheften.
- Innerhalb derselben Tag-Liste kopiert Ziehen vom Namen auf einen anderen Ordnernamen. Vollständiger Pfad und Leerfläche sind keine Ziele. Auch nach außen wird als Kopie übergeben. F2 oder das Kontextmenü benennt eine einzelne Auswahl direkt in der Zeile um. Gleichnamige Einträge anderer Ordner bleiben unangetastet. Die Auswahl folgt der Sortierung, sofern Sie nicht inzwischen etwas anderes ausgewählt haben.
- Prüfen Sie vor Umschalt+Entf die Bestätigung. Einträge aus verschiedenen Elternordnern sind möglich, Eltern und Kinder gleichzeitig ausgeschlossen. **Endgültiges Löschen ist unwiderruflich.** Die Zeilen verschwinden, registrierte Pfade bleiben in der Tag-Verwaltung. Neu erstellte Einträge am gleichen Pfad erhalten die alten Tags.
- Externe Elemente können Sie auf Namen echter Ordner ablegen. Wurde der Ordner inzwischen ausgetauscht, bricht der Vorgang ab. Je nach Einstellungen sind Shell-Erweiterungen und das klassische Windows-Menü verfügbar. Beide erfordern bei Mehrfachauswahl denselben Elternordner. Kopieren und Entfernen von Tags etwa funktionieren auch über Ordnergrenzen hinweg.

Umbenennen, Verschieben, Rückgängigmachen und Wiederholen in Rust aktualisieren auch untergeordnete Zuweisungen. Bei „Umbenennen und beide behalten“ oder geänderter Datei-ID nach Laufwerkwechsel folgen Tags, wenn Windows den Abschluss meldet, die Quelle verschwunden und das Ziel geprüft ist. Kopien und externe Verschiebungen werden nicht verfolgt.

Ist der Speicher belegt, wird insgesamt bis etwa 30 Sekunden erneut versucht zu speichern, solange keine weitere Speicheranforderung vorliegt und die App nicht beendet wird. Nach Umbenennen oder Verschieben muss der Verlauf das Ziel bestätigen. Geänderte Ziele oder betroffene Zuweisungen werden nicht überschrieben. Persönliche WPF-Tags sind in Listen und Suche unsichtbar. Bei anhand von Verlauf und Objekten bestätigten Verschiebungen folgen auch ihre Zuweisungen einschließlich Untereinträgen, Eigentümer und Zuweisungszeit bleiben erhalten. Wiederholungsversuche berücksichtigen auch rein persönliche Tags. Hat eine andere Verbindung zwischenzeitlich die Datenbank geändert oder wurden Ziel oder Untereinträge ersetzt, bleiben persönliche Zuweisungen unverändert.

<a name="guide-overlays"></a>

## Symbolüberlagerungen für Git und andere Dienste

Zuerst erscheinen Typsymbole. Nach dem Scrollen werden sichtbare Einträge durch individuelle Shell-Symbole ersetzt. Registrierte 64-Bit-Erweiterungen wie TortoiseGit liefern ggf. Häkchen und Änderungsmarkierungen. Git-Befehle werden nicht ausgeführt. F5 aktualisiert den Status.

Ein Kindprozess von `FastExplorer.exe` lädt die Erweiterungen. Antwortet er nicht, bleiben die Typsymbole. Ohne installierte Erweiterung fehlen die jeweiligen Markierungen.

<a name="guide-columns"></a>

## Spalten in der Detailansicht

„Einstellungen“ → „Dateien und Tabs“ bestimmt das Format von Änderung und Erstellung. „App“ zeigt in der ersten Stunde vergangene Sekunden oder Minuten, heute die Uhrzeit und sonst Datum und Uhrzeit. „System“ verwendet Jahr/Monat/Tag mit Stunden und Minuten, das universelle Format Jahr-Monat-Tag mit Stunden, Minuten und Sekunden.

Standardmäßig erscheinen „Name“, „Größe“, „Typ“ und „Zuletzt geändert“. Rechtsklick auf die Kopfzeile ergänzt „Erstellungsdatum“ und „Tags“. Ein Klick sortiert diese sechs Spalten auf- oder absteigend. Wird die sortierte Spalte ausgeblendet, gilt wieder der Name aufsteigend. Die Namensspalte bleibt vorn. „Tags“ zeigt Farben und Namen und sortiert bei geänderten Zuweisungen neu.

„Status“ dient nur der Anzeige und erscheint pro Bereich ausschließlich in erkannten OneDrive-Synchronisierungsordnern und deren Unterordnern. Per Rechtsklick auf die Kopfzeile innerhalb von OneDrive schalten Sie die Sichtbarkeit gemeinsam für alle diese Ordner um.

Windows Shell liefert zuerst den Status sichtbarer Einträge, unbekannte Werte bleiben leer. Zeigen Sie auf ein Symbol, um Synchronisierungsfehler, fehlende Statusbereitstellung und Abruffehler zu unterscheiden. Zusatzmarkierungen des Anbieters können auch andere Bedeutungen als Freigabe haben.

Ohne normalen Synchronisierungsstatus gelten nur geprüfte Werte aus Windows UIStatus. Widerspricht die lokale oder dauerhafte Verfügbarkeit der Cloud Files API, erscheint eine Warnung. Die Windows-Freigabe ist unabhängig und kann vom Anbieterstatus abweichen. Zusätzliche Symbole erscheinen in vorgegebener Reihenfolge. Bei Platzmangel haben Synchronisierung und Windows-Freigabe Vorrang. Sind alle Zusatzsymbole verborgen, zeigt der Mauszeiger über dem Synchronisierungssymbol weitere Angaben. Es misst standardmäßig 16 DIP, skaliert mit dem Zoom und hält etwa 2 DIP Abstand.

Beim Ziehen eines Auswahlrahmens werden die berührten Namen hervorgehoben. Am oberen oder unteren Rand scrollt die Liste automatisch. Nach dem Loslassen erscheinen Anzahl und Gesamtgröße in der Statusleiste.

Ziehen eines ausgewählten Namens überträgt die ganze Auswahl, ein anderer Name nur diesen Eintrag. Beim Loslassen gilt innerhalb der App auf demselben Laufwerk Verschieben, sonst Kopieren. Strg kopiert. Mit Umschalt über Laufwerksgrenzen kopiert die Liste, ein Tab lehnt ab. Tabs akzeptieren auch kein Alt, keine rechte Maustaste und kein Strg+Umschalt.

Ordnernamen und andere Tabs verweisen auf deren Ordner. Nach etwa 0,7 Sekunden über einem Tab öffnet sich dieser zur Auswahl eines Unterordners. Dateinamen, Spalten rechts vom Namen und leere Flächen verweisen auf den sichtbaren Ordner.

Außerhalb des Fensters übernimmt Windows. Unterstützt das Ziel Kopieren oder Verschieben, steht dies zur Verfügung. Loslassen während der Vorbereitung bricht ab. Aus dem Windows-Explorer gilt der hervorgehobene Ordner oder Tab. Strg und Umschalt wirken wie intern. Sonst gilt die Vorgabe des Absenders, ohne Vorgabe auf demselben Laufwerk Verschieben, sonst Kopieren. Nicht erlaubte Aktionen, Verknüpfungen und inzwischen geänderte Ziele werden abgelehnt.

<a name="guide-external-drag-drop"></a>

### Dateien mit anderen Anwendungen austauschen

Strg erzwingt Kopieren. Rust übernimmt Verschiebungen nur auf demselben Laufwerk. Beim Ziehen von außen muss es zunächst die Quellen prüfen. Warten Sie auf die Freigabe oder kopieren und prüfen Sie die Inhalte. Alt erstellt keine Verknüpfung.

Kopiert eine andere App lediglich, kann das Original erhalten bleiben. Fast Explorer löscht es nicht allein aufgrund einer Ergebnisnachricht. Änderungen externer Apps machen Sie dort rückgängig.

**Spaltenbreiten.** Die automatische Anpassung berücksichtigt Überschrift und sichtbare Zeilen. Scrollen Sie erst zu längeren Namen und doppelklicken Sie dann auf die Grenze. Spaltenauswahl und Reihenfolge gelten für alle Tabs. Durch Ziehen oder Doppelklick geänderte Breiten gelten pro Ordner auch in anderen Tabs und nach Neustart. Bei Bedarf scrollen Sie horizontal.

Die Namensspalte lässt sich bis auf 24 DIP verkleinern. Beim Umbenennen wird sie vorübergehend verbreitert. Breiten einschließlich Nachkommastellen bleiben für die letzten 10.000 Ordner gespeichert. Beachten Sie Warnungen bei Lesefehlern.

„Spaltenbreiten für diesen Ordner zurücksetzen“ im Kontextmenü der Kopfzeile entfernt nur die lokalen Vorgaben. Danach gelten gemeinsame WPF-Breiten oder bei Standardschrift Name 350, Größe 100, Typ 90, Änderung 200 und Tags 150 DIP, auch in geteilter Ansicht. Der OneDrive-Status erhält standardmäßig 56 DIP für drei Symbole. „Spalteneinstellungen zurücksetzen“ stellt die ursprünglichen Spalten und ihre Reihenfolge in allen Tabs wieder her, ohne gespeicherte Breiten zu löschen. Gemeinsame Reihenfolge und Sichtbarkeit stehen in `window_settings.json`, Ordnerbreiten in `folder_column_widths.db`, Rust-spezifische Angaben in `columns-v1.txt`. Bei belegter Datenbank werden Lesen und Schreiben begrenzt wiederholt.

Im Papierkorb lassen sich auch „Speicherort“ und „Gelöscht am“ ein- und ausblenden sowie verschieben. Er übernimmt gemeinsame Breiten, manuelle Änderungen gelten nur im jeweiligen Papierkorb-Tab.

<a name="guide-views"></a>

## Ansichtsmodi

Klicken Sie mit der linken oder rechten Maustaste auf die vier Quadrate der Symbolleiste. Die Modi „Details“, „Liste“, „Kacheln“, „Große Symbole“, „Mittlere Symbole“, „Kleine Symbole“ und „Inhalt“ entsprechen `/view details`, `/view list`, `/view tiles`, `/view large`, `/view medium`, `/view small` und `/view content`.

„Kacheln“ zeigt Name, Größe und Änderung untereinander. „Inhalt“ zeigt pro Zeile ein großes Symbol mit diesen Angaben plus Erweiterung. Namen belegen bis zu zwei Textzeilen. Ordner zeigen `<DIR>` statt einer Größe und keine Erweiterung.

Die Ansicht wird pro Tab gespeichert. Bei Symbolen und Kacheln bewegen ↑/↓ um eine Zeile, ←/→ um einen Eintrag. Die Rechteckauswahl gibt es in der Detailansicht. Auch Bilder zeigen in der Liste Shell-Symbole.

<a name="guide-grouping"></a>

## Einträge gruppieren

Öffnen Sie über „Ansichtsmodus“ oder Rechtsklick auf eine freie Stelle „Gruppieren nach“ und wählen Sie Name, Typ oder Änderungsdatum. Ein Klick auf die Überschrift klappt die Gruppe dort auf oder zu. „Alles auswählen“ markiert nur diese Gruppe. Strg+A überspringt eingeklappte Einträge. Beim Verlassen der Detailansicht endet die Gruppierung.

Der bekannte Windows-Ordner „Downloads“ startet mit den neuesten Änderungen oben. Aktualisieren und Wiederherstellen eines Tabs behalten Ihre Sortierung bei. Die Detailansicht gruppiert nach Änderung von neu nach alt, etwa „Heute“, „Gestern“, „Früher in dieser Woche“ und „Letzte Woche“. Normale Ordner starten ohne Gruppierung.

<a name="guide-preview"></a>

## Vorschau

„Vorschau“ auf der Symbolleiste oder Alt+P öffnet die Vorschau rechts im aktuellen Tab. Ziehen Sie den Rand, um die Breite anzupassen. Windows-Bildcodecs lesen das erste Bild mit maximal 800 Pixeln an der langen Seite. SVG bis 2 MiB wird über die Rust-Bibliothek `resvg` mit Windows-Standardschriften als Standbild mit 800 Pixeln an der langen Seite angezeigt. Links, eingebettete Bilder und Skripte bleiben inaktiv.

Unterstützt werden UTF-8 sowie UTF-16 und UTF-32 mit BOM. Dateien bis 10 MiB zeigen bis zu 1.000 Anfangszeilen. Seiten umfassen höchstens 128 KiB. Wechseln Sie oben mit „‹“ und „›“ oder rollen Sie am Textende weiter zur nächsten Seite bzw. am Anfang zum Ende der vorigen. HTML und Skripte erscheinen als Text. Eine neue Auswahl bricht den bisherigen Vorgang ab. Von Windows als nur online verfügbar gemeldete Einträge werden übersprungen.

Seitenwechsel und Kürzung wegen des Zeilenlimits werden getrennt angezeigt. Die SVG-Informationen nennen unterstützte Funktionen und ggf. ausgelassene Bilder.

<a name="guide-settings"></a>

## Einstellungen und Anleitung

Unter „Einstellungen“ → „Über Fast Explorer“ finden und kopieren Sie die Speicherpfade gemeinsamer JSON-Dateien und separater Rust-Einstellungen. In isolierten Profilen können beide identisch sein. Unter der Versionsnummer öffnet „Versionsverlauf“ die wichtigsten Änderungen. Hinweise und Anleitungen finden Sie im [Änderungsprotokoll](../CHANGELOG.de.md).

„Gespeicherte gemeinsame JSON-Dateien sichern“ kopiert vorhandene `window_settings.json` und `favorites.json` unverändert, auch beschädigt, in einen neuen Ordner `backup-…` im gemeinsamen Verzeichnis. Ungespeicherte Entwürfe und Datenbanken sind ausgenommen. Zur Wiederherstellung beenden Sie beide Versionen einschließlich WPF im Hintergrund, bewahren die aktuellen Originale unter anderen Namen auf und kopieren nur geprüfte, intakte gleichnamige JSON-Dateien in den gemeinsamen Ordner zurück.

Ohne Sprachvorgabe gilt die Windows-Anzeigesprache, ersatzweise Englisch. „Einstellungen“ → „Allgemein“ → „Sprache“ bietet Japanisch, Englisch, vereinfachtes Chinesisch, Spanisch, Deutsch, Französisch, Koreanisch und Hindi. Die Auswahl wird sofort gespeichert. Beantworten Sie „Jetzt neu starten?“ mit „Ja“, werden auch geänderte Anzeigeoptionen gespeichert und Tabs und Teilung beim Neustart übernommen. „Nein“ oder Esc schließt die Rückfrage, die neue Sprache gilt ab dem nächsten Start.

Die Sprache gilt auch für Anleitung, Versionsverlauf, Tag-Verwaltung, Befehlshinweise, Fehler bei Anführungszeichen und Argumenten, die Namen der 20 Farben, Bestätigungen im Papierkorb und Ergebnisse von Rückgängig- und Übertragungsaktionen. Befehlsnamen, echte Dateinamen, Pfade und Farbschlüssel bleiben unverändert. Einige Rückmeldungen und Fehler sind weiterhin japanisch. Schriften und komplexe Zeichen hängen vom System ab.

Ziehen Sie das Einstellungsfenster am freien oberen Rand oder ändern Sie unten rechts die Größe. Ein Doppelklick oben stellt zentrierte Standardgröße her. „Schließen“, × oder Alt+F4 speichert Anzeigeoptionen aller Seiten sowie Position und Größe. Esc und ein Klick außerhalb verwerfen ungespeicherte Änderungen. Unter „Tags“ links können Sie direkt Tags erstellen, bearbeiten und zuweisen. Bereits bestätigte Tag-Änderungen und die Sprachauswahl bleiben auch nach Esc oder Außenklick erhalten.

Titelleiste, Einstellungen, interne Dialoge, Kontextmenüs und Untermenüs von „Shell extensions“ teilen die Farben. Hell verwendet die Designfarbe, Dunkel eine eigene Palette. Selbst gezeichnete Erweiterungseinträge, klassisches Windows-Menü, Windows-Eigenschaften und Dateiauswahl folgen dem jeweiligen Anbieter. Die drei WPF-Designfarben werden gelesen. Beim Speichern anderer Optionen bleibt etwa eine Deckkraft von 12,5 % erhalten. Windows-Kontrastdesigns liefern Systemfarben unter anderem für Listentext und Hintergrund.

Unter „Darstellung“ wählen Sie ein Hintergrundbild mit „Durchsuchen…“ oder vollständigem Pfad, legen Deckkraft und Position fest und speichern mit „Schließen“. Verfügbar sind „An Fenster anpassen“, „Fenster ausfüllen“, „In Originalgröße anzeigen“, „Halbe Größe“ und „Kacheln wiederholen“. Standardmäßig gibt es kein Bild. Bei 0 % wird keines geladen. Entfernen löscht die Originaldatei nicht. Die gespeicherte Darstellung hat höchstens 2.048 Pixel auf der langen Seite.

Mehrere Rust-Fenster erhalten verschiedene farbige Rahmen. Ein geteiltes Fenster oder ein zusätzliches WPF-Fenster allein löst das nicht aus. Unter „Darstellung“ können Sie die Rahmen abschalten.

„Dateien und Tabs“ bietet Datumsformate mit Beispielen, Tab-Ausrichtung und Einfügeposition vertikaler Tabs. „Ordnerreihenfolge“ setzt standardmäßig Ordner immer an den Anfang. „Reihenfolge wie im Datei-Explorer“ zeigt bei absteigender Sortierung Dateien zuerst. Eine reine Sortieränderung verwendet die bereits geladenen Daten.

Das Zahnrad unten links führt zu „Darstellung“, „Dateien und Tabs“, „Startseite“, „Tastenkürzel“, „Versionsverlauf“ und weiteren Seiten. Eine der 20 gemeinsamen WPF-Farben auszuwählen schaltet von Dunkel zu Hell. Sie können System, Hell oder Dunkel, Listendichte, horizontale und vertikale Linien, Einfügeposition und Sichtbarkeit des Windows-Verlaufs einstellen. Gemeinsame Werte stehen in `window_settings.json`, Rust-spezifische in `preferences-v1.txt`.

Die Zeilenhöhen sind kompakt 20, normal 24 und großzügig 30. Ein Dichtewechsel setzt den vorübergehenden Zoom aller Tabs zurück, Strg+0 stellt den Grundwert der gewählten Dichte her.

<a name="guide-inactive-tabs"></a>

## Verdeckte Tabs automatisch aktualisieren

Unter „Allgemein“ können Sie immer aktualisieren, ab einer Tabzahl pausieren oder immer pausieren. Standardmäßig ruhen verdeckte Tabs ab insgesamt fünf Tabs beider Seiten. Einstellbar sind 2 bis 100. Dies gilt für normale Ordner auf lokalen Festlaufwerken. Beim Fortsetzen werden ausgewählte Namen abgeglichen, neue Zeilen nicht mit ausgewählt. Auf Netzwerkfreigaben verwenden Sie F5.

<a name="guide-vertical-tabs"></a>

## Vertikale Tabs und Auswahlverlauf

Ziehen Sie den rechten Rand der vertikalen Tabs wie in WPF auf 96 bis 320 Punkte. Doppelklick setzt auf 180 zurück. Beim normalen Start werden Breite und Scrollposition je Seite gespeichert. Schmale Bereiche begrenzen die Breite vorübergehend zugunsten der Dateiliste. Bei langen Namen verschiebt die untere horizontale Bildlaufleiste nur Text. Symbole, Schloss und Schließen bleiben am Platz.

Links von „Minimieren“ wechseln Sie zwischen vertikalen und horizontalen Tabs. Nach einem Klick auf einen vertikalen Tab führen ↑/↓ durch Überschriften und sichtbare Tabs. Eingabetaste oder Leertaste klappt die aktuelle Gruppe auf oder zu. Esc oder Eingabetaste auf einem Tab gibt die Tastatursteuerung an die Liste zurück. Beim regulären Beenden bleibt die Ausrichtung gespeichert.

Strg+Tab und Strg+Umschalt+Tab überspringen eingeklappte Gruppen. Schließen Sie den aktiven letzten Tab einer Gruppe, wird möglichst der vorige derselben Gruppe aktiv. Ein Rechtsklick unter den vertikalen Tabs bietet Wiederherstellen und „Tab-Anzeige“.

Die Pfeile rechts vom App-Namen bewegen sich im Tab-Auswahlverlauf des aktiven Bereichs. Er enthält bis zu 100 Einträge und entfernt geschlossene Tabs. Die Pfeile unterhalb der Adressleiste gelten für den Ordnerverlauf.

Zum Umsortieren ziehen Sie den Namen auf einen anderen Tab. Ein Doppelklick sperrt oder entsperrt beide Tabarten. Per Rechtsklick können Sie auch duplizieren oder alle Tabs einer Seite bzw. alle anderen schließen.

Beim Ziehen an den oberen oder unteren Rand scrollen lange vertikale Tableisten automatisch. Ablegen im freien Bereich am Ende platziert den Tab hinter der letzten Gruppe. Über einem Ordnertab erscheinen vollständiger Pfad und Tags.

Gesperrte Tabs stehen vorn und lassen sich untereinander verschieben. Andere Orte öffnen nach erfolgreichem Laden in neuen Tabs, ursprünglicher Ort und Ordnerverlauf bleiben bestehen. Vor dem Schließen müssen Sie entsperren. Dies gilt auch für Strg+W, Mittelklick, Kontextmenü und Sammelaktionen.

Ein Duplikat übernimmt u. a. Ort, Gruppe, Filter, Sortierung und Scrollposition. Es startet ohne Sperre mit neuem Ordnerverlauf. Wählen Sie geschlossene Tabs per Rechtsklick auf „+“ oder über die Uhr in der Titelleiste. Strg+Umschalt+T öffnet den zuletzt geschlossenen Tab.

<a name="guide-tab-groups"></a>

## Tabgruppen

Rechtsklick auf einen Tab → „Tab-Gruppe“ → „Zu neuer Gruppe hinzufügen…“ erstellt eine Gruppe. Namen und Farbe können Sie später ändern. Prüfen Sie eine von sieben Farben oder eine freie Farbe in der Vorschau. Beim Abbrechen bleibt die Gruppe mit Standardwerten bestehen. Im Tab-Kontextmenü lassen sich Tabs auch bestehenden Gruppen hinzufügen oder herauslösen. Ein Klick auf die Überschrift klappt die Gruppe auf oder zu, ein Rechtsklick ermöglicht Umbenennen, Farbwechsel, neue Tabs oder Auflösen ohne Schließen der Tabs.

Ziehen Sie die Überschrift, um die Gruppe neu anzuordnen oder bei geteilter Ansicht in die andere Tableiste zu verschieben. Auch „In den anderen Bereich verschieben“ im Kontextmenü der Überschrift ist möglich. Sperren bleiben erhalten. Solange ein Tab lädt, kann die Gruppe nicht die Seite wechseln.

Innerhalb einer Gruppe stehen gesperrte Tabs vorn. Die normale Sitzung speichert bei beiden Ausrichtungen Namen, Farbe, Zugehörigkeit und Aufklappzustand.

<a name="guide-sessions"></a>

## Letzte Sitzung fortsetzen

Bei mehreren Fenstern werden Tab- und Teilungszustand, Fensterposition, Tab-Ausrichtung und Zustand der Navigation getrennt gespeichert. Bei einem Konflikt führt „Abbrechen“ zur Arbeit zurück. „Ohne Speichern schließen“ behält den Stand des anderen Fensters. Konfliktfreie Werte können bereits gespeichert sein.

Falls nach der Wiederherstellung das Überschreiben gesperrt ist, öffnen Sie die Warnung in der Statusleiste.

- „Tabzuordnung reparieren“ sichert die ursprünglichen Einstellungen und löst nur Verweise auf fehlende Gruppen.
- „Aktuelle Tabs in separatem Ordner speichern“ schreibt wiederhergestellte Tabs und Ansicht nach `recovered-tabs-…` im Einstellungsordner. Kopieren Sie den angezeigten Pfad und starten Sie zum Prüfen in einer separaten PowerShell mit diesem Ordner in `$env:FAST_EXPLORER_SETTINGS_DIR`. Originale und nächster regulärer Start bleiben unverändert. Favoriten und Tag-Datenbank werden nicht mitkopiert.

Nach dem Start ohne Argumente speichert das reguläre Beenden Reihenfolge, Orte, Sortierungen, Filter, Schriftgrößen und aktiven Tab, Teilung und Breitenverhältnis, Navigationszustand sowie Fensterposition, Größe und Maximierung. Siehe [Sitzungsformat](interoperability/session-schema.de.md). Rust-spezifische Anzeigen stehen in `%LOCALAPPDATA%\FastExplorer.Rust\session-v1.txt`. Beim nächsten normalen Start laden sichtbare Tabs zuerst, andere erst bei Auswahl. Ein links aktiver Ordner mit Laufwerksbuchstaben, Details, Namen aufsteigend und ohne Filter lädt parallel zur Grafikinitialisierung.

Ein neues Fenster mit Ordnerargument stellt diese Sitzung weder wieder her noch überschreibt es sie. Frühere Änderungen eines anderen Fensters an der gemeinsamen Sitzung bleiben erhalten. Neustarts stellen Vorschaubreite, Gruppierungsart und Scrollposition im verfügbaren Bereich wieder her. Dateiauswahl und Aufklappzustand der Listengruppen werden nicht gespeichert.

<a name="guide-cut-paste"></a>

## Ausschneiden und Einfügen

Strg+V während des Ladens wartet auf das Ziel. Ein Wechsel von Tab, Ziel oder Zwischenablage verwirft den ausstehenden Vorgang. Nach Aktualisierung werden eingefügte Einträge ausgewählt, sofern Sie nicht inzwischen neu ausgewählt, eine Eingabe begonnen oder den Tab gewechselt haben.

Beim Duplizieren im selben Ordner entstehen nummerierte Kopien, etwa in japanischer Anzeige „報告 - コピー.txt“ und „報告 - コピー (2).txt“ für „報告.txt“. Bis zu drei endgültige Namen werden angezeigt, auch bei kurzfristigen Konflikten.

Sie können Dateien und Ordner auch auf Tabs oder in den anderen Bereich ziehen. In der Detailansicht zielen Sie bei Ordnern auf den Namen. Der Vorgang bricht ab, wenn der Tab den Ort gewechselt hat, Schreibzugriff unbestätigt bleibt oder ein Ordner in sich selbst oder darunter übertragen würde.

Strg+X und Strg+V verschieben in einen anderen Ordner desselben Laufwerks. Auf ein anderes Laufwerk wird kopiert und das Original behalten. Bei Netzwerkpfaden zählen Server und Freigabe. Die Prüfung erfolgt pro Eintrag. Ziele im bisherigen Elternordner werden übersprungen.

Nur bestätigte Verschiebeabsichten gelten als Ausschneiden. Sind Kopieren und Verschieben zugleich angegeben oder nur veraltete private Ausschneidedaten vorhanden, stoppt das Einfügen. Kopieren oder schneiden Sie in der Quell-App erneut aus.

Erfolgreich verschobene Einträge sind nicht länger abgeblendet und werden beim erneuten Einfügen aus derselben Zwischenablage übersprungen. Kopierte und übersprungene Einträge sowie teilweise verschobene Ordner lassen sich erneut einfügen. Der Vermerk gilt nur im aktuellen Prozess. Die Zwischenablagedaten anderer Apps bleiben unberührt.

<a name="guide-conflicts"></a>

## Namenskonflikte am Ziel

Bei gleichnamigen Dateien direkt am Ziel von Einfügen, Ziehen oder schnellem Verschieben vergleichen Sie Größe und Datum und wählen „Datei ersetzen“, „Überspringen“ oder „Umbenennen und beide behalten“. Nur Überspringen ist ohne vollständige Vergleichsdaten möglich. Esc bricht alles ab. Änderungen an bestätigten Daten stoppen die Übertragung.

Das Dreieck links zeigt beide Pfade, ein Mauszeiger über einem relativen Pfad beide vollständigen Pfade. „Details“ vergleicht umgebrochene Pfade, Größen und Änderungsdaten. Tab wechselt zur Schaltfläche, die Eingabetaste öffnet sie. Esc kehrt mit Ihrer Auswahl zur Liste zurück. Beim Zusammenführen durch Windows sind zusätzliche Konflikte möglich.

Nach dem Einfügen werden von Windows bestätigte sichtbare Einträge in Listenfolge ausgewählt und der erste eingeblendet. Bei „Umbenennen und beide behalten“ gilt der nummerierte Name. Übersprungene und ausgefilterte Einträge bleiben unmarkiert.

Bei gleichnamigen Ordnern werden nur gemeinsame Ebenen geprüft. Üblich sind etwa 512 Einträge oder 150 ms, zwischen zwei lokalen Festlaufwerken bis zu 4.096 Einträge oder 1,2 Sekunden. Bei Überschreitung können Sie vor der Übertragung einmalig bis zu 16.384 Einträge bzw. etwa 30 Sekunden zusätzlich prüfen lassen. Der Transfer startet danach nicht automatisch. Selbst beim erneuten Erreichen einer Grenze bleiben Einzelentscheidungen für geprüfte Ebenen möglich. Unvollständig geprüfte Ordner führt Windows nach Bestätigung zusammen. **Diese Zusammenführung lässt sich im App-Verlauf nicht rückgängig machen.**

Auch beim Zusammenführen leerer Ordner bleibt vorhandener Inhalt erhalten. Unsichere Links stoppen die Aktion. Lassen sich Eigentümer oder Rechte der Quelle nicht wiederherstellen, behält die interne Zusammenführung leere Quellordner. Bei Übergabe an Windows wird die Verschiebung abgebrochen. Windows kann das Ersetzen erneut bestätigen lassen.

Die Statusleiste zeigt Vorbereitung, Übertragung und Erfassung im Kopierverlauf. Prozentwerte sind Schätzungen anhand von Windows-Meldungen pro Verarbeitungseinheit. „Abbrechen“ stoppt zum nächsten möglichen Zeitpunkt. Bereits übertragene Einträge bleiben bestehen. Können Quelle oder Elternordner unmittelbar vorher nicht bestätigt werden, erscheint der Pfad. Fehlermeldungen innerhalb von Ordnern werden getrennt von fehlgeschlagenen ausgewählten Einträgen gezählt. Solange der Fehler sichtbar ist, zeigt „Details“ die ersten 128 Einzelmeldungen von Windows, die Anzahl weiterer und separat die vor Übergabe abgebrochenen Einträge. Details werden nicht in Dateien gespeichert. Ungeprüfte Kopien sind von Strg+Z ausgenommen.

Bei übersprungenen oder neu hinzugekommenen Einträgen bleibt der Quellordner beim Zusammenführen bestehen. Hat der Ordner selbst benannte Datenströme oder ist dies unklar, bricht die interne Zusammenführung beim Verschieben ab. Strg+Z kann intern erfasste Kinder auch in Ebenen ohne Dateikonflikte zurückholen. Leere Quellordner werden nur bei wiederherstellbaren Zugriffsrechten entfernt.

<a name="guide-permanent-delete"></a>

## Endgültig löschen

**Umschalt+Entf** zeigt den Datei- oder Ordnernamen bzw. die Anzahl an. „Ja“ löscht ohne Papierkorb. **Strg+Z kann das nicht rückgängig machen.** Entf allein verschiebt in den Papierkorb.

„Nein“ ist vorausgewählt. Eingabetaste ohne Änderung, Esc, Alt+F4 oder ein Klick außerhalb des Dialogs bricht ab. Während des Umbenennens oder der Filtereingabe beginnt keine endgültige Dateilöschung.

Bei Ordnern wird der Inhalt mitgelöscht, bei symbolischen Links und Verzeichnisverbindungen nur der Link. Während der Bestätigung ersetzte Einträge oder ausgetauschte Elternordner verhindern das Löschen des betroffenen Eintrags. Bei Sperren oder fehlenden Rechten bleiben bereits erfolgte Löschungen bestehen. Erfolge und Fehler werden nach ausgewählten Einträgen gezählt.

<a name="guide-history"></a>

## Rückgängig machen und Wiederholen

Pro Fenster gilt ein gemeinsamer Verlauf beider Seiten für bis zu 50 Aktionen. Er umfasst Erstellen, Kopieren, Umbenennen, Verschieben in den Papierkorb und Verschieben innerhalb eines Volumes einschließlich automatischer Nummerierung. Während Strg+Z oder Strg+Y auf der Gegenseite abgeschlossene Aktionen kommen anschließend hinzu. Beim Neustart wird der Verlauf geleert. In Textfeldern wie beim Umbenennen gilt Strg+Z für die Eingabe.

**Erstellen.** Nehmen Sie zuerst die unmittelbare Umbenennung und dann mit erneutem Strg+Z das Erstellen eines Ordners oder einer leeren Textdatei zurück. Das gilt auch für `/mkdir` und `/touch`. Beschriebene Dateien, nicht leere Ordner und benannte Datenströme verhindern dies. Strg+Y erstellt bei freiem Namen erneut und kann anschließend die Umbenennung wiederholen.

**Kopieren.** Neue Kopien einschließlich „Umbenennen und beide behalten“ und anderer Namen per `/copy` werden vor der Freigabe in einem temporären Zielordner erfasst. Strg+Z prüft Datei-ID, Attribute und SHA-256 für Inhalt und benannte Ströme. Enthält ein Ordner Ergänzungen, Änderungen oder auch nur einen gesperrten, nicht prüfbaren Eintrag, beginnt dessen Löschung nicht. Strg+Y vergleicht Quellinhalt und Struktur und kopiert nur bei freiem ursprünglichem Zielnamen erneut. Tags der Quelle werden nicht übertragen.

- Üblich sind pro Aktion bis zu 4.096 Einträge einschließlich benannter Ströme und insgesamt 256 MiB. Bei Überschreitung oder unvollständiger Schätzung können Sie einmalig auf 16.384 Einträge und 1 GiB erweitern. Dies gilt auch für einen einzelnen Ordner samt Kindern. Das Einlesen der Zieldaten kostet Zeit.
- Auf Festlaufwerken werden Anzahl und Größe im Ordner vorab etwa 150 ms lang geschätzt. Unvollständige Schätzungen bei Netzwerk-, Offline- oder Linkeinträgen und bestätigte Überschreitungen werden getrennt gemeldet. Übersteigt ein einzelner Eintrag sicher auch die erweiterte Grenze, entfällt die Option.
- Schreibgeschützte Einträge, Links, nicht geprüfte oder zu große Daten können kopiert werden, ohne im Verlauf zu erscheinen. Sie sehen dann die Anzahl erfasster und ausgenommener Einträge sowie bis zu drei ausgenommene Pfade. **Ohne neuen Verlaufseintrag bezieht sich Strg+Z auf die vorherige erfasste Aktion.** Ersetzungen und von Windows zusammengeführte Ordner sind ausgenommen. Verbleiben nicht übernommene Daten im temporären Ordner, erscheint der Pfad.

**Papierkorb.** Vor dem Verschieben werden Zielobjekt und Elternordner geprüft. Austausch nach Öffnen der Rückfrage stoppt die Aktion. Auch bei Teilfehlern werden von Windows bestätigte Erfolge mit Zielkennung protokolliert. Strg+Z verifiziert das Objekt im Papierkorb und stellt es nur bei freiem ursprünglichem Namen wieder her. Verzögerte Ergebnisse werden erneut geprüft, ohne die Wiederherstellung zu wiederholen. Strg+Y prüft Kennung, Attribute und Elternordner erneut.

**Sicherheitsprüfungen.** Kennung, Erstellung, Änderung, Größe und Attribute müssen übereinstimmen. Vorhandene andere Einträge werden nicht überschrieben. Ein vom Stamm bis zum Elternordner neu angelegter Ersatzordner stoppt die Aktion. Links, Ersetzungen und unbestätigte Identitäten bleiben außerhalb des Verlaufs. Bei teilweise erfolgreichem Rückgängigmachen lassen sich nur die Erfolge wiederholen. Zurückgekehrte Einträge werden in der aktuellen Liste des betroffenen Tabs ausgewählt.

Hat Rust beim Zusammenführen leere Elternordner entfernt, werden diese beim Rückgängigmachen von oben nach unten mit ihrem Erstellungsdatum neu angelegt. Bei belegtem Namen wird darunter nichts zurückgelegt. Eltern mit eigenen Berechtigungen oder deaktivierter Vererbung bleiben am ursprünglichen Ort. Kinder werden nur bei gleichem Eigentümer, gleicher Gruppe und gleichen Rechten zurückgelegt. Berechtigungen werden nicht umgeschrieben.

<a name="guide-recycle-bin"></a>

## Papierkorb

„Papierkorb“ im Schnellzugriff der Startseite öffnet sich im aktuellen Tab, bei WPF-Anheftung auch über das Seitenmenü. Mittelklick öffnet einen neuen Tab. Zurück und Vor funktionieren, eine Ebene höher führt zur Startseite.

Anfangs stehen zuletzt gelöschte Einträge oben, mit der eingestellten Ordnerpriorität. Die Spalten „Name“, „Speicherort“, „Gelöscht am“, „Größe“, „Typ“ und „Zuletzt geändert“ sortieren unter Beibehaltung der Auswahl. Erneuter Klick kehrt die Richtung um. Fehlt das Änderungsdatum, erscheint das Löschdatum. Rechtsklick außerhalb von Zeilen und Scrollleiste bietet „Aktualisieren“.

- ↑/↓, Bild auf/ab und Pos1/Ende bewegen die Auswahl. Umschalt wählt einen Bereich aus.
- Der Namensanfang springt zum Treffer in Anzeigereihenfolge, dasselbe Zeichen wiederholt zum nächsten.
- Strg+Klick, Umschalt+Klick und Strg+A wählen mehrere Einträge. Ziehen außerhalb der Namensspalte oder auf freier Fläche zieht einen Auswahlrahmen, Strg fügt hinzu. Esc bricht das Ziehen ab oder hebt sonst die Auswahl auf.

Ziehen Sie Namen z. B. in den Windows-Explorer. Zunächst wird geprüft, ob alle noch im Papierkorb liegen. Loslassen oder Auswahlwechsel während der Vorbereitung bricht ab.

Die Eingabetaste öffnet die Wiederherstellungsabfrage. Schaltflächen und Kontextmenü bieten beide Aktionen mit Bestätigung. **Entf und Umschalt+Entf öffnen im Papierkorb beide die Rückfrage zum endgültigen Löschen. „Ja“ löscht ohne weitere Rückfrage und unwiderruflich.** „Nein“ ist vorausgewählt, Esc schließt nur die Rückfrage.

Vor Übergabe an Windows müssen nach der Bestätigung Shell-Kennungen eindeutig und sämtliche Angaben noch identisch sein. Hat eine andere App Einträge wiederhergestellt oder gelöscht, aktualisieren Sie und wählen Sie die übrigen erneut aus. Bei belegtem Zielnamen bleibt der Eintrag ohne Überschreiben im Papierkorb. Bei mehreren gleichen Zielpfaden wird nur der erste in Verarbeitungsreihenfolge wiederhergestellt. Lösen Sie Konflikte vor dem nächsten Versuch.

Anschließend erscheint die Anzahl wiederhergestellter oder endgültig gelöschter Einträge. Bei nicht verifizierter Wiederherstellung prüfen Sie zuerst den ursprünglichen Ort. Nach dem Neuladen werden verbliebene Einträge erneut ausgewählt und die erste Auswahl eingeblendet. Scheitert das Laden, bleibt die Auswahl erhalten und beide Aktionen werden bis zur erfolgreichen Aktualisierung gesperrt. Unlesbare Details führen zum Ausschluss der betroffenen, gezählten Einträge. Der sichtbare Papierkorb aktualisiert sich bei Rückkehr zur App und nach Änderungen in einem anderen Tab oder Bereich. Laufende Vorgänge und Rückfragen werden abgewartet.

<a name="guide-touchpad"></a>

## Im Verlauf per Touchpad navigieren

Ab Windows 11 24H2 aktivieren Sie unter „Allgemein“ optional die standardmäßig ausgeschaltete Zweifingergeste. Zeigen Sie auf die Liste und wischen Sie auf einem Präzisionstouchpad nach rechts für Zurück oder nach links für Vor. Heben Sie die Finger bei hervorgehobenem Pfeil an. Umkehren bricht ab. Während Texteingaben und Dialogen ist die Geste inaktiv.

Testen Sie die Registrierung auf unterstützten Systemen mit `cargo test --release --bin FastExplorer register_and_release_touchpad -- --ignored`. Verwendet werden Microsofts [Eingaberegistrierung](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/registertouchpadcapable) und [Abfrage der Kontaktposition](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/getpointertouchpadinfo). Andernfalls bleibt die übliche Eingabeverarbeitung erhalten.

<a name="guide-exit"></a>

## Fenster schließen und Anwendung beenden

Die Schließen-Schaltfläche des Hauptfensters oder Alt+F4 speichert die Sitzung und beendet das betreffende Rust-Fenster. Warten Sie laufende Dateiaktionen und Speicherrückfragen ab. Andere Fenster bleiben geöffnet. Der nächste Start erzeugt einen neuen Prozess.

Der schnelle Neustart betrifft nur WPF. Rust bietet keinen Hintergrundschalter, verändert das gemeinsame `KeepRunningInBackground` nicht und fügt es bei Fehlen nicht hinzu. Beenden Sie eine frühere Rust-Version vor dem Update vollständig über ihr Menü im Infobereich.

<a name="guide-home"></a>

## Startseite und Verlauf

Die Startseite umfasst „Schnellzugriff“, „PC“, „Netzwerkorte“ und „Zuletzt verwendete Dateien“. Überschriften klappen Bereiche ein, ein Klick öffnet Einträge, Mittelklick Ordner in einem neuen Tab. „Benutzerordner“ öffnet das Profil. Im Schnellzugriff stehen die als Favoriten gespeicherten Standardordner und der Papierkorb zuerst, danach weitere angeheftete und zuletzt verwendete Ordner ohne Duplikate.

„PC“ zeigt Belegungsbalken für Festlaufwerke mit bekannter Kapazität. Wechselmedien und RAM-Disks folgen bei rasch verfügbaren Kapazitätsangaben nach Listenanzeige. „Netzwerkorte“ zeigt zugeordnete Laufwerke und „Netzwerk“. „Auf der Startseite ausblenden“ verbirgt den Abschnitt. Aktivieren Sie ihn wieder über „Einstellungen“ → „Startseite“.

„Netzwerk“ gruppiert von Windows erkannte Computer, Scanner, Drucker, sonstige Geräte und Multifunktionsgeräte unter einklappbaren Überschriften. Ein Gerät startet die von Windows zugeordnete Aktion, der Tab bleibt erhalten. `\\サーバー名` in der Adressleiste öffnet die Freigaben des angegebenen Servers. Rechtsklick auf Geräte, Computer und Freigaben bietet „Öffnen“ und „Vollständigen Pfad kopieren“, auf freier Fläche „Aktualisieren“.

Geräte-, Computer- und Freigabelisten gelten 15 Sekunden. F5 lädt neu. Bis zu zwei Suchen laufen gleichzeitig. Tabs am selben Ort teilen die Ergebnisse. Nach 45 Sekunden erscheinen bisherige Treffer und eine Warnung. Bei abgebrochener Aktualisierung bleiben vorherige Einträge sichtbar. F5 versucht es erneut. Auch innerhalb einer Freigabe endet die Wartezeit nach 45 Sekunden. Verbindungsfehler lassen die vorherige Liste und den Verlauf unverändert. Späte Windows-Ergebnisse ersetzen die Ansicht nicht.

„Einstellungen“ → „Startseite“ → „Schnellzugriff“ merkt sich 1 bis 10 Ordner, standardmäßig 10. Häufiger verwendete stehen vorn, bei Gleichstand die zuletzt geöffneten. Enthält der alte WPF-Verlauf nur Pfade, beginnt die Zählung beim nächsten Öffnen unter Beibehaltung der Reihenfolge. Unerreichbare Ordner bleiben im Verlauf und fehlen vorübergehend auf der Startseite. Öffnen Sie diese nach erneuter Verbindung neu oder drücken Sie F5.

Zuletzt verwendete Dateien kombinieren bis zu zehn Einträge aus App-Verlauf und Windows-Schnellzugriff. „Verlauf verwalten“ löscht nur den App-Verlauf, weder Windows-Verlauf noch Dateien.

Der Pfeil neben einem Laufwerk lädt die direkten Unterordner. Der letzte Tab bleibt bis zum Schließen des Fensters sichtbar.

[Nach oben](#guide-top) · [README](../README.de.md)
