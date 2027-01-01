# Leistungsmessungen

<p align="center">
  <a href="performance.md">日本語</a> &nbsp;·&nbsp;
  <a href="performance.en.md">English</a> &nbsp;·&nbsp;
  <a href="performance.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="performance.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="performance.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="performance.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="performance.hi.md">हिन्दी</a>
</p>

[README](../README.de.md) · [Anleitung](guide.de.md) · [Änderungen](../CHANGELOG.de.md) · [Stand der WPF-Portierung](feature-matrix.de.md)

[Tab-Wiederherstellung](#restore-tabs) · [Kopierverlauf](#copy-history) · [100.000 Einträge](#100k) · [Frühere Windows-Reactor-Version](#reactor) · [Messungen nach dem Audit](#after-audit)

[Messungen vor und nach Einführung der gemeinsamen Einstellungen](#shared-settings) In den Messwerten trennt der Punkt Dezimalstellen, das Komma Tausendergruppen.

## 2026-12-31 – Sortierung, Filter und Fensterposition wiederherstellen

Für den Vorgänger `21457bc` und die neue Release-Version lag jeweils nur die EXE in einem eigenen Ordner. Derselbe PC und dieselben 23 Tabs wie beim Neustart nach vollständigem Beenden weiter unten. Pro Versuch eigene Einstellungen, je Version und Bedingung ein ausgeschlossener Probelauf, abwechselnde Reihenfolge, Start erst nach Prozessende. Der Betriebssystemcache blieb erhalten. Bei 6 internen Messungen entspricht P95 dem Maximum.

### Normaler Start und erstes Layout

Ohne interne Messung lief die externe Zeit von der Startanforderung bis zur Sichtbarkeit des Fensters in gespeicherter Größe und Freigabe durch DWM. Mediane der ersten 10 Paare vorher 757.73 ms, nachher 786.90 ms. Bei 12 weiteren Paaren mit umgekehrtem Startvorrang 759.57 bzw. 731.54 ms.

| Normaler Start (je 22 Läufe) | Median (ms) | P95 (ms) | Maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vorher | 759.57 | 901.21 | 910.16 | 143.50 | 141.63 |
| Nachher | 754.22 | 870.57 | 890.29 | 142.81 | 141.65 |

In 13 von 22 Paaren war die neue Version schneller. Die rund 5 ms Mediandifferenz sind gegenüber der Streuung zu klein, um einen spürbaren Vorteil festzustellen. P95 ist der 21. aufsteigende Wert, der Speicherwert der Median etwa 650 ms nach Anzeigeerkennung. Eingabereaktion und Zeiten unmittelbar nach Systemneustart wurden nicht gemessen.

Im Normalmodus übernimmt das verborgene Fenster Position und Größe, eframe zeigt es nach dem ersten Zeichnen. Maximierung und später eintreffende Einstellungen bleiben unverändert. In beiden Modi waren nach Beenden und Neustart das ursprüngliche Rechteck und der aktive Tab wiederhergestellt.

Je 6 separate interne Messungen mit Standarddetails sowie links `Sample1*` nach Änderungszeit absteigend und rechts `Sample2*` nach Größe absteigend. Ab `Sample1.txt` lagen links 1,000 Dateien, rechts 100. Beide Listen mussten für das erste Layout vollständig geladen sein und sichtbare Zeilen enthalten. Die Zeit reicht bis zur externen Erkennung beider Listenfreigaben und der Aufhebung der Fenstermaskierung im Log.

| Bedingung | Vorher, Median / Maximum (ms) | Nachher, Median / Maximum (ms) | Beide Listen im ersten Layout |
| --- | ---: | ---: | ---: |
| Name aufsteigend | 559.64 / 751.04 | 536.65 / 726.34 | 6/6 → 6/6 |
| Filter und absteigende Reihenfolge | 572.73 / 648.51 | 537.22 / 576.18 | 0/6 → 6/6 |

Mit Filter und absteigender Sortierung stieg die Zahl zu zeichnender Zeilen von 0 je Seite auf 34 links und 11 rechts. Auch außerhalb der Detailansicht werden die Einstellungen des aktiven Tabs vor dem Vorladen übernommen. Tagsortierung, virtuelle Pfade, UNC und verdeckte Tabs bleiben ausgenommen.

Bei aufsteigender Namenssortierung sank der Median für Position und Sprache von 60.64 auf 2.16 ms. Die Anzeige kostet auch nach dem ersten Zeichnen Zeit. Der Gesamtstart verkürzt sich daher nicht im gleichen Maß. Die unveränderte Grafikinitialisierung brauchte im Median vorher 349.08 ms und nachher 331.29 ms.

### Viele gespeicherte Spaltenbreiten pro Ordner

Verglichen wurde nur die Zusammenführung auf dem UI-Thread von 10,000 alten Breitenvorgaben mit gemeinsamen Werten für 10,000 weitere Ordner. Arrays simulierten die aus SQLite gelesenen Daten ohne Zugriff auf Benutzerdatenbanken. Beide Verfahren behalten 10,000 Einträge.

| Zusammenführung | Median (ms) | Maximum (ms) |
| --- | ---: | ---: |
| Bei jedem Eintrag alle Orte nach dem ältesten durchsuchen | 242.160 | 246.031 |
| Bei Überschreitung einmal nach Aktualität sortieren | 2.663 | 2.826 |

Je 6 Messungen mit `cargo test --release --bin FastExplorer columns::tests::measure_width_import -- --exact --ignored --nocapture --test-threads=1`. Orte, Spaltenbreiten und Aktualisierungsreihenfolge stimmten stets überein. Überschneidungen bestehender und gemeinsamer Einstellungen wurden separat im Regressionstest geprüft. Unterhalb der Grenze und bei Gleichstand entfällt die Sortierung. Die Ergebnisse lassen sich nicht auf die normale Startzeit umrechnen.

<a name="restore-tabs"></a>

## 2026-12-31 – Tabwiederherstellung nach vollständigem Beenden

Windows 11 x64, AMD Radeon(TM) Graphics, Release, VSync aktiv. Nach Prozessende jeweils neuer Prozess ohne Argumente mit eigenen Einstellungen. 1,814 × 980, hell, Japanisch, vertikale Tabs, Hintergrundbild, 13 Tabs links, 10 rechts, 2 Gruppen, 1 gesperrter Tab. Im aktiven 8. Ordner links lagen 1,000 leere Dateien, im 4. rechts 100. Alle anderen Ordner waren leer. Keine persönlichen Dateien oder Hintergrundbilder.

Je Version 9 Messungen in wechselnder Reihenfolge nach einem ausgeschlossenen Probelauf. Systemcache erhalten. Durch Aufrunden des Rangs entspricht P95 dem Maximum. Die lokale Vertriebsversion v0.3.1 und die Entwicklungsversion wechselten sich in der Rangfolge ab. Keine durchgängige Verschlechterung seit Veröffentlichung erkennbar.

### Normaler Start ohne interne Messung

Ab externer Startanforderung wurde etwa alle 4 ms geprüft, ob das Prozessfenster in gespeicherter Größe sichtbar und die DWM-Maskierung (`DWMWA_CLOAKED`) aufgehoben war. Jeweils geprüft wurden der Wechsel zur Sichtbarkeit und nach dem Beenden gespeicherte Tab- und Gruppenzahl, Teilung und Auswahl beider Seiten. Speicherwerte sind Mediane etwa 650 ms nach Erkennung.

| Release-Build | Median bis zur Anzeige (ms) | P95 / Maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Lokale Vertriebsversion v0.3.1 | 743.01 | 991.50 | 141.44 | 140.49 |
| Vorher `c3e37d5` | 656.91 | 792.64 | 142.77 | 141.91 |
| Nachher | 609.69 | 748.80 | 146.79 | 145.69 |

Nur die neue Version startete hier aus dem üblichen Build-Ordner und benötigte rund 4 MiB mehr. Daher wiederholten wir die Messung mit je einer isolierten EXE, je 10 Läufen in wechselnder Reihenfolge nach einem ausgeschlossenen Probelauf.

| Wiederholung bei gleicher Ablage | Median bis zur Anzeige (ms) | P95 / Maximum (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Vorher | 739.85 | 943.25 | 149.18 | 141.93 |
| Nachher | 733.61 | 1,045.59 | 149.03 | 141.67 |

Die Speicherabweichung lag nun unter 1 MiB. In 7 von 10 Paaren war die neue Version schneller, im Median um etwa 6 ms. Wegen der Streuung bleiben Ursache des Speicherunterschieds und Wahrnehmbarkeit des Startvorteils offen.

### Separate Läufe mit internen Messungen

Mit `FAST_EXPLORER_BENCHMARK=startup` und `FAST_EXPLORER_METRICS` entfallen die Suche nach einem Hintergrundfenster und die Benachrichtigung nach Anzeige. Der externe Timer stoppt bei Erkennung aller Logeinträge `list_published` für links und rechts sowie `reveal` für das Hauptfenster. Die Verarbeitungszeiten sind interne Mediane. Grafikinitialisierung reicht vom Beginn von main bis zum eframe-Erstellungsrückruf. Grundeinstellungen umfassen danach Einstellungen, Position, Schriften und Grafikprotokoll.

| Release-Build | Beide Listen und Freigabe, Median (ms) | P95 / Maximum (ms) | Grafikinitialisierung (ms) | Grundeinstellungen (ms) | Beide Listen im ersten Layout |
| --- | ---: | ---: | ---: | ---: | ---: |
| Lokale Vertriebsversion v0.3.1 | 592.34 | 789.22 | 367.81 | 85.24 | 0/9 |
| Vorher `c3e37d5` | 653.58 | 971.04 | 402.32 | 95.40 | 0/9 |
| Nachher | 590.30 | 1,032.90 | 392.40 | 69.08 | 9/9 |

- Das erste Layout enthielt zunächst links 1,000 und rechts 0 Einträge. Nach Vorladen und Empfang auch des aktiven rechten Tabs vor dem ersten Zeichnen enthielt es immer 1,000 links und 100 rechts, davon je 34 zu zeichnen. Verdeckte Tabs und rechte Bereiche, UNC, virtuelle Pfade, Filter und abweichende Sortierungen waren vom Vorladen ausgeschlossen.
- Ein vorhandener Hintergrundthread lädt gemeinsame Schriften parallel zur Grafikinitialisierung. `startup_stages` erfasst nun kumulierte ms ab Beginn von main bis unmittelbar vor eframe, Beginn des Erstellungsrückrufs, Empfang der Einstellungen, Übernahme von Position und Sprache sowie Schrifteinrichtung. Mediane für Position und Sprache 63.99 ms, für Warten auf Schriften und Einrichtung 0.05 ms.
- Im längsten Lauf brauchte die Grafikinitialisierung 757.13 ms. Die Streuung schließt eine garantierte Beschleunigung aus. Physische Anzeige, erste Eingabereaktion, Start direkt nach Systemneustart und reale Synchronisations- oder Netzwerkziele blieben ungemessen.

## 2026-12-30 – Start und Tabaktionen mit 10,000 Einträgen nur in Rust

Rust Release entsprechend `5724f63` (20,626,432 Bytes, Produktcode `a8c061c`), Windows 11 x64, AMD Radeon(TM) Graphics, anfangs 1,100 × 650. Ein Ordner mit 10,000 Dateien nach den Regeln von `New-BenchmarkData.ps1` wurde per Pfadargument geöffnet. Je Lauf eigener neuer Testsatz an Einstellungen, je Bedingung ein Probelauf ausgeschlossen, Systemcache erhalten. Kein Vergleich zu WPF oder früheren Versionen möglich.

### Start und erste Liste

Mit `scripts/Measure-Rust.ps1 -Folder $folder -Repeats 5` waren bei allen 5 Läufen im ersten Layout 19 von 10,000 Zeilen zu zeichnen. P95 entspricht bei 5 Messungen wegen Aufrundung dem Maximum.

| Messgröße | Median | P95 / Maximum |
| --- | ---: | ---: |
| Start bis Grafikbereitschaft, intern (ms) | 482.41 | 726.28 |
| Start bis Schrifteinrichtung, intern (ms) | 509.62 | 781.98 |
| Startanforderung bis erkanntem Logeintrag zur Listenfreigabe (ms) | 608.11 | 990.62 |
| Freigabe des Hauptfensters, intern (ms) | 687.82 | 1,022.85 |
| Dateiauflistung (ms) | 30.00 | 43.14 |
| Sortierung (ms) | 4.77 | 6.18 |
| Hauptprozess, Working Set (MiB) | 135.41 | 136.74 |
| Hauptprozess, Private Bytes (MiB) | 131.75 | 131.90 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 1,093.75 | 1,359.38 |
| Symbolprozess, Working Set (MiB) | 38.89 | 38.97 |
| Symbolprozess, Private Bytes (MiB) | 8.62 | 8.73 |

Speicher und CPU wurden etwa 1 Sekunde nach Erkennung von Listenfreigabe und Fenster erfasst. Auch Hilfsfenster liefern Handles, daher ist die Anzeige damit nicht belegt. Die Listenfreigabe liegt vor der Demaskierung. Tatsächliche Anzeige und erste Eingabereaktion wurden nicht gemessen.

Die Ziele von 300 ms beim Warmstart und 100 MB Working Set im Hauptprozess wurden überschritten. Auflistung und Sortierung laufen parallel zur Grafikinitialisierung. Der Rückruf beginnt im Median nach 482 ms. Als Nächstes wird die erste Startphase einschließlich Fenstererstellung und OpenGL untersucht. Einzelbeiträge sind noch unbekannt.

### Wechsel zwischen Tabs im Cache und Scrollen

`scripts/Measure-Interaction.ps1 -Folder $folder -Repeats 3` lief mit Standardwerten und danach mit der Messoption `-NoVsync`. Nach Laden derselben Liste in 2 Tabs und 1 Sekunde Wartezeit folgten je Lauf 24 Wechsel und 180 Scrollframes mit jeweils 3 Zeilen Versatz. Je Bedingung waren bei allen 72 Wechseln und 540 Scrollproben 19 Zeilen zu zeichnen.

| VSync | Aktion | UI-Verarbeitung, Median (ms) | Bis zum nächsten Frame, Median (ms) | P95 dieses Intervalls (ms) | Maximum dieses Intervalls (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| Ein | Tabwechsel | 0.57 | 31.56 | 43.39 | 48.35 |
| Ein | Scrollen | 0.74 | 32.19 | 41.78 | 49.77 |
| Aus | Tabwechsel | 0.59 | 2.22 | 20.27 | 31.85 |
| Aus | Scrollen | 0.73 | 2.60 | 21.35 | 30.41 |

Standardmäßig überstieg das Scrollintervall die 16.7 ms für 60 FPS. Trotz ähnlicher UI-Mediane unterschieden sich die Frameintervalle. Selbst ohne VSync lag P95 über 16.7 ms. Verbrauch und Bildqualität sind ungeprüft, daher bleibt der Standard erhalten. Gemessen wurden interne Verarbeitung und Frameabstände, keine Latenz einschließlich Eingabegerät und Bildschirm.

<a name="copy-history"></a>

## 2026-12-27 – Zeitaufwand des Kopierverlaufs

Messtest auf Rust `7469294`, Windows 11 x64, Release, eigene lokale temporäre Ordner. In beiden Fällen dieselbe Sammelkopie der Windows-Shell ohne Windows-Verlauf. Mit Verlauf sind Vorbereitung des Arbeitsordners, Hashberechnung nach Kopie, Prüfung des Elternordners, Umbenennung auf den endgültigen Namen und Aufräumen enthalten. Der Unterschied geht somit über die Hashzeit hinaus. Kein WPF-Vergleich und keine UI-Reaktionsmessung.

| Eingabe | Bedingung | Median (ms) | P95 / Maximum (ms) |
| --- | --- | ---: | ---: |
| 4 KiB × 100 | Nur Shell | 2,617.556 | 3,062.709 |
| 4 KiB × 100 | Mit Verlauf | 3,018.008 | 3,246.377 |
| 16 MiB × 1 | Nur Shell | 346.794 | 383.472 |
| 16 MiB × 1 | Mit Verlauf | 427.611 | 714.532 |

Je 6 Messungen nach Ausschluss eines Probelaufs pro Bedingung, abwechselnde Reihenfolge für dieselben Eingaben, stets leerer neuer Zielordner. Datenerzeugung und Abgleich von Anzahl und sämtlichen Dateibytes außerhalb der Messung. Median aus Wert 3 und 4, P95 auf Rang 6 aufgerundet, hier das Maximum.

Mediandifferenz rund 400 ms (15.3%) bei 100 Dateien und 81 ms (23.3%) für 16 MiB. Allein die Shell brauchte für 100 Dateien über 2 Sekunden, daher Sammelaufrufe verwenden. Bei 16 MiB mit Verlauf streuten die Zeiten bis fast 715 ms. Antivirus und Systemcache wurden nicht getrennt untersucht.

Auch beim Wiederholen werden jetzt Shell-Aufrufe für gleiche Quell- und Zielordner gebündelt. Die Tabelle betrifft die erste Kopie.

Beim wiederholten Verschieben aus dem Arbeitsordner zum gleichen endgültigen Namen nahm mitunter nur das Erstellungsdatum den alten Wert an. ID, Änderung, Größe und Attribute blieben gleich. Gemäß [Microsofts Beschreibung des Dateisystem-Tunnelings](https://devblogs.microsoft.com/oldnewthing/20050715-14/?p=34923) prüfen wir unmittelbar nach Freigabe erneut ID und Attribute und übernehmen dann das Erstellungsdatum. Der zuvor berechnete Inhaltshash bleibt erhalten.

```powershell
cargo test --release --bin FastExplorer measure_copy_history -- --ignored --nocapture --test-threads=1
```

<a name="100k"></a>

## 2026-12-27 – Neue Messung mit 100,000 Einträgen nach der Portierung

Rust `2ff73ad`, Windows 11 x64, Release, AMD Radeon(TM) Graphics, VSync und Shell-Symbole aktiv, WPF geöffnet. Nach Build und Tests öffnete `scripts/Measure-Rust.ps1 -Folder $folder -RestoreSession -Repeats 5` denselben Testordner mit 100,000 Dateien wie im Vorladevergleich unten. Je Lauf eigenes Profil, ein Tab, Details, Name aufsteigend. 5 Warmstarts nach einem Probelauf. P95 ist der 5. aufsteigende Wert und damit das Maximum.

| Messpunkt | Median | P95 / Maximum |
| --- | ---: | ---: |
| Startanforderung bis Fensterhandle (ms) | 63.590 | 69.653 |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 500.925 | 556.547 |
| Start von main bis Grafikanbindung (ms) | 391.735 | 456.458 |
| Start von main bis Schrifteinrichtung (ms) | 413.172 | 476.216 |
| Listenfreigabe, intern (ms) | 441.662 | 501.865 |
| Auflistung (ms) | 269.252 | 332.449 |
| Sortierung (ms) | 41.053 | 42.033 |
| Startanforderung bis Speicher- und CPU-Erhebung (ms) | 1,505.214 | 1,566.902 |
| Hauptprozess, Working Set (MiB) | 151.422 | 155.391 |
| Hauptprozess, Private Bytes (MiB) | 154.988 | 155.293 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 1,171.875 | 1,250.000 |
| Symbolprozess, Working Set (MiB) | 35.234 | 35.277 |
| Symbolprozess, Private Bytes (MiB) | 7.992 | 8.031 |
| Symbolprozess, kumulierte CPU-Zeit (ms) | 875.000 | 937.500 |

Von der Startanforderung bis zum Zeichenlog vergingen 556.547, 500.925, 479.946, 509.406 und 491.898 ms. EXE mit 15,234,560 Bytes. Alle 5 ersten Layouts enthielten 8 Navigationseinträge, 3 Laufwerke und 100,000 Listeneinträge mit 24 zu zeichnenden Zeilen. Handles belegen keinen Anzeigezeitpunkt. Das Log erfasst das Erstellen der Zeichenbefehle ohne tatsächliche Anzeige oder Eingabereaktion.

Die Ziele von 300 ms und 100 MB Working Set wurden verfehlt. Auflistung und Sortierung zusammen dauerten in allen 5 Läufen weniger als die parallele Grafikanbindung. Künftig werden Grafikvorbereitung und erstes Zeichnen getrennt sowie Schrift- und Grafikspeicher aufgeschlüsselt. Die 473.000 ms unmittelbar nach Einführung des Vorladens stammen aus einer anderen Messphase. Einzelbeiträge neuer Funktionen sind unbekannt.

Der Abstand zur aktuellen WPF-Version unter gleichen Bedingungen ist offen. Der [WPF-Bericht](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/docs/performance-product-20261220-ja.md) misst den Start mit 100 Einträgen und die Navigation nach Start mit 100,000. Zum Schutz der WPF-Einstellungen müssen wir den isolierten Build der [WPF-Testanleitung](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/scripts/PerfProduct/README.md) und identische Messintervalle verwenden.

## Sitzung mit 100,000 Einträgen und erstes Layout

Auf demselben Windows-11-x64-PC, bei gleichem Testordner und Fensterformat liefen nacheinander `dab9b22` und der Release-Build mit Vorladen. Start ohne Argumente, eigenes Profil mit einem Detailtab, Name aufsteigend, Shell-Symbole und normales VSync an, WPF geöffnet. Je Version ein Probelauf und 5 Warmstarts. Median, in Klammern P95 und Maximum.

| Messpunkt | Vorher | Nachher |
| --- | ---: | ---: |
| Startanforderung bis Fensterhandle (ms) | 59.340 (70.424) | 63.946 (67.711) |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 870.249 (997.563) | 473.000 (581.093) |
| Start von main bis Grafikanbindung (ms) | 341.771 (399.834) | 376.932 (492.078) |
| Auflistung (ms) | 373.013 (467.882) | 272.615 (347.509) |
| Sortierung (ms) | 50.145 (63.424) | 38.921 (50.145) |
| Hauptprozess, Working Set (MiB) | 154.867 (155.461) | 155.160 (156.645) |
| Hauptprozess, Private Bytes (MiB) | 155.336 (156.047) | 155.102 (155.285) |
| Symbolprozess, Working Set (MiB) | 35.340 (36.105) | 35.133 (35.930) |
| Hauptprozess, CPU-Zeit (ms) | 1328.125 (1515.625) | 1109.375 (1406.250) |
| Startanforderung bis Speicher- und CPU-Erhebung (ms) | 1877.546 (2012.149) | 1483.607 (1591.038) |
| Programmdatei (Bytes) | 13,626,368 | 13,597,184 |

Mit Vorladen enthielt das erste Layout in allen 5 Läufen 8 Navigationseinträge, 3 Laufwerke und 100,000 Listeneinträge mit 24 zu zeichnenden Zeilen. Bei Verzögerung wartet die UI nicht, sondern übernimmt das Ergebnis derselben Anfrage später. Gemessen wurde die Erstellung der Zeichenbefehle. Der Monitorzeitpunkt bleibt unbekannt.

Parallele Auflistung und Fensterinitialisierung beschleunigten die Listenbereitstellung. Auch die Auflistungszeit schwankte mit Messreihenfolge und Systemcache. 300 ms und 100 MB im Hauptprozess wurden verfehlt. Bereits die Grafikinitialisierung überschritt im Median 300 ms. CPU und Speicher wurden jeweils rund 1 Sekunde nach Listenfreigabe erfasst. Kein direkter WPF-Vergleich oder Kaltstart.

```powershell
pwsh -File scripts/Measure-Rust.ps1 -Folder $Folder -RestoreSession -Repeats 5
```

<a name="sort-100k"></a>

## Namenssortierung von aufsteigend auf absteigend umstellen

Windows 11 x64, Release. Einmalige Auflistung derselben 100,000 echten Dateien wie unten, danach Richtungswechsel im Speicher. Ein Probelauf, 15 Messungen in abwechselnder Reihenfolge. Die Indizes aller Einträge stimmten jedes Mal überein.

| Verfahren | Median | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Alle Einträge erneut natürlich sortieren | 41.1011 ms | 52.4644 ms | 52.4644 ms |
| Indizes für Ordner und Dateien getrennt umkehren | 0.5998 ms | 0.8736 ms | 0.8736 ms |

Beim reinen Richtungswechsel in derselben Spalte werden nun die Abschnitte umgekehrt. p95 ist Rang 15 von 15. Nur bis zum Aufbau des Sortierarrays gemessen, ohne Wartezeit im Hintergrund, Aggregation, Filter oder Zeichnen. Getrennt von WPF-Vergleich und erster Sortierung beim Start.

```powershell
cargo run --release --bin enumerate -- $Folder 15 --reverse
```

## Nach eigener Titelleiste und Designunterstützung (b7cdc5b)

Windows 11 x64, Release, normales VSync, Shell-Symbole aktiv, WPF geöffnet. Selber Ordner mit 100,000 Einträgen wie unten. Je Skript eigener Einstellungsordner, ein Probestart und 5 Messungen. EXE mit 10,484,736 Bytes.

| Messpunkt | Median | P95 = Maximum |
| --- | ---: | ---: |
| Startanforderung bis MainWindowHandle (ms) | 79.584 | 86.475 |
| Start von main bis Grafikanbindung (ms) | 455.738 | 536.632 |
| Start von main bis Schrifteinrichtung (ms) | 477.349 | 561.606 |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 561.413 | 646.510 |
| Auflistung beim Start (ms) | 297.755 | 392.247 |
| Sortierung beim Start (ms) | 44.229 | 52.127 |
| Startanforderung bis Speichermessung (ms) | 1,573.436 | 1,660.969 |
| Hauptprozess, Working Set (MiB) | 153.840 | 154.105 |
| Hauptprozess, Private Bytes (MiB) | 155.191 | 155.477 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 1,171.875 | 1,468.750 |
| Symbolprozess, Working Set (MiB) | 34.898 | 35.750 |
| Symbolprozess, Private Bytes (MiB) | 7.996 | 8.543 |
| Symbolprozess, kumulierte CPU-Zeit (ms) | 796.875 | 906.250 |

| Aktion | Stichproben | Listenverarbeitung in ms (Median / P95 / Maximum) | Bis zum nächsten Durchlauf in ms (Median / P95 / Maximum) |
| --- | ---: | ---: | ---: |
| Wechsel zwischen zwischengespeicherten Tabs | 120 | 0.699 / 0.973 / 1.481 | 28.322 / 43.830 / 52.566 |
| Scrollen | 900 | 0.818 / 1.206 / 1.974 | 29.180 / 44.716 / 53.376 |

Mit eigener Titelleiste waren beim ersten Zeichnen und allen 1,020 Aktionen je 24 Zeilen zu zeichnen. Grafikanbindung über 300 ms, Working Set und Scrollintervalle ebenfalls über Ziel. Zeiten der parallelen Auflistung, Sortierung und Grafikinitialisierung nicht addieren. Ein Handle kann vor der Anzeige vorliegen. Physische Anzeige, Eingabelatenz, Kaltstart und vergleichbarer Start des aktuellen WPF blieben ungemessen.

## Nach App-Vorschlägen im Kontextmenü (ab5ed4d)

Windows 11 x64, Release, normales VSync, Shell-Symbole aktiv. Bei geöffnetem WPF liefen `Measure-Rust.ps1` und `Measure-Interaction.ps1` am selben realen Ordner wie bei 8557e72 unten. Eigene Profile, je Bedingung ein Probestart und 5 Messungen. EXE mit 10,188,800 Bytes. Halbtransparente Anzeige ausgeschnittener Elemente erst danach hinzugefügt.

| Messpunkt (Median / P95 = Maximum) | 1,000 Einträge | 100,000 Einträge |
| --- | ---: | ---: |
| Startanforderung bis MainWindowHandle (ms) | 70.992 / 79.275 | 79.039 / 93.040 |
| Start von main bis Grafikanbindung (ms) | 497.002 / 597.359 | 516.787 / 718.981 |
| Start von main bis Schrifteinrichtung (ms) | 537.909 / 627.447 | 543.745 / 751.250 |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 643.992 / 722.978 | 646.393 / 849.930 |
| Auflistung beim Start (ms) | 3.915 / 4.352 | 318.001 / 436.502 |
| Sortierung beim Start (ms) | 1.121 / 1.676 | 53.594 / 81.123 |
| Startanforderung bis Speichermessung (ms) | 1,657.386 / 1,733.798 | 1,648.198 / 1,858.464 |
| Hauptprozess, Working Set (MiB) | 132.508 / 133.863 | 155.629 / 156.703 |
| Hauptprozess, Private Bytes (MiB) | 131.020 / 131.223 | 157.039 / 157.305 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 1,062.500 / 1,078.125 | 1,421.875 / 1,656.250 |
| Symbolprozess, Working Set (MiB) | 35.477 / 35.594 | 35.484 / 35.602 |
| Symbolprozess, Private Bytes (MiB) | 8.543 / 8.672 | 8.527 / 8.605 |
| Symbolprozess, kumulierte CPU-Zeit (ms) | 656.250 / 734.375 | 609.375 / 734.375 |

| Aktion bei 100,000 Einträgen | Stichproben | Listenverarbeitung in ms (Median / P95 / Maximum) | Bis zum nächsten Durchlauf in ms (Median / P95 / Maximum) |
| --- | ---: | ---: | ---: |
| Wechsel zwischen zwischengespeicherten Tabs | 120 | 0.773 / 1.061 / 1.939 | 32.325 / 38.157 / 45.522 |
| Scrollen | 900 | 0.908 / 1.281 / 15.360 | 30.540 / 40.551 / 49.991 |

Immer 26 Zeilen beim ersten Zeichnen und allen Aktionen. Selbst der Median der Scrollintervalle überschritt 16.7 ms. Grafikanbindung über 300 ms, Hauptprozess schon bei 1,000 Einträgen über 100 MB Working Set. Späteres Zeichenlog und längere Grafikanbindung als bei 8557e72. Der zeitliche Abstand erlaubt keine Zuordnung zu einzelnen Funktionen. Keine Messung von Anzeige, Eingabereaktion, Kaltstart oder aktuellem WPF unter gleichen Bedingungen.

## Tabs im Cache und Scrollen (Messcode auf Basis von 8557e72)

Windows 11 x64, Release, OpenGL auf AMD Radeon(TM) Graphics. Derselbe echte Ordner mit 100,000 Einträgen wie unten in 2 Tabs. 1 Sekunde nach Laden beider Listen folgten 24 Wechsel wie mit Ctrl+Tab und 180 Scrollframes zu je 3 Zeilen. Erst normales VSync, dann Diagnose ohne VSync. Je ein Probestart und 5 Messungen, eigener Einstellungsordner pro Prozess, WPF geöffnet.

| Aktion | VSync | Stichproben | Listenverarbeitung in ms (Median / P95 / Maximum) | Bis zum nächsten Durchlauf in ms (Median / P95 / Maximum) |
| --- | --- | ---: | ---: | ---: |
| Tabwechsel | Ein | 120 | 0.731 / 1.033 / 1.344 | 32.814 / 37.261 / 45.021 |
| Scrollen | Ein | 900 | 0.843 / 1.238 / 2.179 | 32.111 / 40.167 / 49.897 |
| Tabwechsel | Aus | 120 | 0.723 / 1.051 / 1.225 | 2.685 / 20.063 / 32.694 |
| Scrollen | Aus | 900 | 0.821 / 1.227 / 1.774 | 2.852 / 21.440 / 32.295 |

Jeweils 26 zu zeichnende Zeilen. Listenzeit vom Moment vor Ausführung bis zum Abschluss der Bereichsverarbeitung einschließlich Liste und Symbolanfragen. Startintervall bis zum gleichen Messpunkt im nächsten Frame, einschließlich Grafikbackend, Ereignisschleife, Warten und Empfang von Hintergrundresultaten im nächsten Frame. Tasteneingabe, Mausradträgheit und Präsentationszeitpunkt ungemessen.

Mit Standardwerten überstieg das mediane Intervall die 16.7 ms für 60 FPS. VSync beeinflusst die Wartezeit stark, sodass schnellere Listenverarbeitung allein wenig hilft. Auch ohne VSync überstieg P95 16.7 ms. Bildqualität und Strombedarf bleiben ungeprüft, der Standard bleibt erhalten. Zum Nachweis von 50 ms Tabwechsel ab Eingabe und 60 FPS braucht es eine Aufzeichnung der Framepräsentation.

Beispiel für PowerShell 7. `$folder` auf den erzeugten Ordner mit 100,000 Einträgen setzen. Einzelwerte aller Frames liegen in `measurements/interaction-*/samples.csv`.

```powershell
cargo build --release
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5 -NoVsync
```

## Nach Übernahme der Ansichten und Gruppierung (8557e72)

Windows 11 x64, Release, ein Bereich, Details, 1160 × 760 Punkte, Shell-Symbole aktiv, WPF geöffnet. Erneut dieselben Ordner und Skripte wie im Starttest unten mit unabhängigen Standardprofilen. Je ein Probestart, dann 5 Messungen, Median / P95 (Maximum). EXE mit 9,895,424 Bytes.

| Messpunkt | 1,000 Einträge | 100,000 Einträge |
| --- | ---: | ---: |
| Startanforderung bis MainWindowHandle (ms) | 70.946 / 78.273 | 74.458 / 77.865 |
| Start von main bis Grafikanbindung (ms) | 438.908 / 495.350 | 456.620 / 468.493 |
| Start von main bis Schrifteinrichtung (ms) | 463.990 / 520.036 | 476.115 / 490.009 |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 546.107 / 603.676 | 554.868 / 575.595 |
| Zeilen im ersten Bild (alle Läufe) | 26 | 26 |
| Auflistung beim Start (ms) | 4.127 / 5.078 | 278.463 / 302.453 |
| Sortierung beim Start (ms) | 1.439 / 1.849 | 43.718 / 48.954 |
| Startanforderung bis Speichermessung (ms) | 1,547.704 / 1,609.934 | 1,574.838 / 1,592.838 |
| Hauptprozess, Working Set (MiB) | 132.652 / 134.094 | 155.305 / 155.848 |
| Hauptprozess, Private Bytes (MiB) | 130.980 / 131.145 | 156.914 / 157.320 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 968.750 / 1,093.750 | 1,328.125 / 1,375.000 |
| Symbolprozess, Working Set (MiB) | 35.422 / 35.477 | 35.367 / 35.430 |
| Symbolprozess, Private Bytes (MiB) | 8.477 / 8.523 | 8.488 / 8.492 |
| Symbolprozess, kumulierte CPU-Zeit (ms) | 593.750 / 640.625 | 562.500 / 562.500 |

Auch bei 100,000 Einträgen zunächst 26 Zeilen. Gesondert im selben Ordner mit mittelgroßen Symbolen per End zum 100,000. Eintrag, Navigation in vier Richtungen und Wechsel zu Kacheln geprüft. Nach Typ gruppiert ließen sich nur die 33,334 LOG-Einträge auswählen, nach Einklappen per Ctrl+A die übrigen 66,666.

Auflistung und Sortierung laufen parallel zur Grafikvorbereitung, daher Zeiten nicht addieren. Selbst bei 1,000 Einträgen über 300 ms bis Grafikanbindung und über 100 MB Working Set im Hauptprozess. Handle und Zeichenlog sind getrennte Startmesspunkte ohne Gewähr für Anzeige oder Eingabebereitschaft. Kein vergleichbarer WPF-Test.

## Frühere egui-Messung mit echten Dateien nach Übernahme von Zeilenauswahl, Tags und Ordnerüberwachung

Windows x64, Release, egui/eframe 0.38.1. Start im angegebenen Ordner, je Lauf unabhängige Standardeinstellungen, 1160 × 760 Punkte, ein Bereich, Shell-Symbole aktiv. Ein WPF-Fenster blieb geöffnet. Ohne WPF-Neustart oder Einstellungsänderung ist keine Rangfolge ableitbar.

### Vergleich der reinen Auflistung

Im selben lokalen Ordner 4 Verfahren mit je einem Warmlauf und 9 Messungen in rotierender Reihenfolge. Werte in ms, Median / P95 (Maximum). P95 ist Rang `ceil(0.95 × Durchläufe)` (回数 steht für die Zahl der Messungen) in aufsteigender Folge, hier das Maximum. Ein unvollständiger Erstlauf wurde ausgeschlossen, da die temporäre Umgebung bereits mit dem Löschen der Daten begann. Seither ist eine falsche Anzahl ein Fehler.

| Verfahren | 1,000 Einträge auflisten | 100,000 Einträge auflisten | 100,000 Einträge nach Namen sortieren |
| --- | ---: | ---: | ---: |
| read_dir | 4.295 / 4.832 | 253.267 / 376.242 | 38.135 / 49.691 |
| FindFirstFileW | 5.391 / 7.775 | 383.464 / 512.060 | 39.062 / 58.281 |
| FindFirstFileExW Basic | 4.242 / 5.159 | 244.088 / 310.077 | 42.125 / 61.148 |
| Basic + Large Fetch | 4.265 / 5.556 | 253.779 / 414.831 | 38.728 / 60.371 |

Nach Median und Maximum der Auflistung von 100,000 Einträgen wurde Basic gewählt. Netzwerk und andere Laufwerke bleiben zu prüfen.

### Warmstart

Unabhängig davon öffneten wir einen Ordner mit 100,000 echten Dateien und sprangen mit der Ende-Taste zur letzten Datei `file0100000.log`. Nach Ctrl+T und Rückkehr mit Ctrl+Tab blieben Endposition und Auswahl erhalten.

Je Größe ein Probestart und 5 Messungen. EXE mit 9,222,656 Bytes. Median / P95 (Maximum).

| Messpunkt | 1,000 Einträge | 100,000 Einträge |
| --- | ---: | ---: |
| Startanforderung bis MainWindowHandle (ms) | 66.991 / 86.873 | 66.822 / 87.585 |
| Start von main bis Grafikanbindung im eframe-Erstellungsrückruf (ms) | 450.637 / 460.222 | 478.210 / 493.764 |
| Start von main bis Schrifteinrichtung (ms) | 471.927 / 483.645 | 497.943 / 520.558 |
| Startanforderung bis erkanntem Zeichenprotokoll der Liste (ms) | 551.266 / 588.021 | 587.347 / 611.146 |
| Zeilen im ersten Bild (alle Läufe) | 26 | 26 |
| Auflistung beim Start (ms) | 4.093 / 7.129 | 287.668 / 320.235 |
| Sortierung beim Start (ms) | 1.161 / 2.005 | 43.084 / 50.703 |
| Startanforderung bis Speichermessung (ms) | 1,558.337 / 1,591.175 | 1,602.730 / 1,614.451 |
| Hauptprozess, Working Set (MiB) | 133.031 / 134.055 | 154.793 / 155.785 |
| Hauptprozess, Private Bytes (MiB) | 131.016 / 131.031 | 156.977 / 157.051 |
| Hauptprozess, kumulierte CPU-Zeit (ms) | 1,046.875 / 1,156.250 | 1,359.375 / 1,484.375 |
| Symbolprozess, Working Set (MiB) | 35.414 / 35.598 | 35.332 / 35.422 |
| Symbolprozess, Private Bytes (MiB) | 8.551 / 8.848 | 8.508 / 8.590 |
| Symbolprozess, kumulierte CPU-Zeit (ms) | 593.750 / 671.875 | 578.125 / 671.875 |

- Startanforderung unmittelbar vor Process.Start in PowerShell. Handle und Log werden mit 2 ms Pause geprüft. GPU-Zeichnen und weitere Schritte kosten bis zur Anzeige und Eingabereaktion zusätzliche Zeit. Ein Handle belegt keine vollständige Anzeige.
- Haupt- und Kindprozess wurden 1 Sekunde nach Listenerkennung im Log erfasst. CPU-Zeit kumuliert je Prozess. Working Sets wegen gemeinsamer Seiten nicht einfach addieren. Freigabemodus erlaubt Anhängen beim Lesen. Läufe mit fehlenden Logdaten wurden abgebrochen und wiederholt.
- Vor Vorziehen der Initialisierung vergingen von der Anforderung bis zum Listenlog 585.960 / 710.056 ms bei 1,000 und 768.764 / 805.677 ms bei 100,000 Einträgen. Gleicher PC, Ordner und Anzeigegröße, je 5 Läufe. Auch Auflistung, Datumsdarstellung und Logerfassung änderten sich, daher sind Einzeleffekte nicht trennbar.
- Trotz paralleler Auflistung und Einstellungsladung zur Fensterinitialisierung über 300 ms bis Grafikanbindung und über 100 MB Working Set. Weiter zu prüfen sind Grafikinitialisierung, Treiberwartezeiten und Schriftspeicher. Kaltstart, Framezeiten, Tabwechsel, echte Eingabelatenz und gleichwertiger WPF-Vergleich fehlen.

### Reproduktion (PowerShell 7)

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1 -Count 1000,100000
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data -Repeats 9
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '1000') -Repeats 5
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '100000') -Repeats 5
```

Das Messfenster schließt 2 Sekunden nach Zeichnen der Liste. Profile, Logs und Roh-CSV je Versuch unter `measurements`. `startup` zeigt ms seit main bis Grafikanbindung und Schrifteinrichtung, `icon_worker` die Kind-PID. Der interne Beginn von `list_published` liegt nun ebenfalls vor der Fensterinitialisierung.

### Prüfung von Startflackern und erster Anzeige

Früher stellte [SetWindowPlacement](https://learn.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-setwindowplacement) beim ersten Zeichnen Position und Maximierung wieder her. Trotz Wechsel auf 909 × 601 oder maximiert 3840 × 2112 blieb die erste Zeichenfläche 1160 × 760 groß. Bei dunklem Design erschien mitunter zunächst die helle Farbpalette.

Bereits eingetroffene Einstellungen werden zuerst übernommen. [DWMWA_CLOAK](https://learn.microsoft.com/ja-jp/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) verbirgt das Fenster bis zur Übergabe des ersten Bildes. Größenvergleich nach DPI-Umrechnung. Bei ausstehenden Einstellungen endet die Wartezeit etwa 150 ms nach Aufbau der ersten Ansicht. Auf Dateiauflistung und Symbole wird nicht gewartet.

- `WindowMs` misst weiterhin von der Startanforderung bis zum Handle. Auch das zuvor erstellte Hilfsfenster von 16 × 16 für Ereignisse (`Winit Thread Event Target`) wurde hier erkannt.
- `RevealInternalMs` reicht vom internen Messbeginn wie bei `list_published` bis zur erfolgreichen Demaskierung. Das Log nennt dies `reveal`. Ohne Maskierung bleibt das Feld leer. Die tatsächliche Bildschirmausgabe wurde nicht gemessen.
- Mit `cargo test --release --test resident -- --ignored --test-threads=1` ließ sich in der damaligen Version in einem temporären Profil der normale und maximierte Erststart sowie die Rückkehr aus dem Infobereich prüfen.

Nach der Korrektur entsprach die erste Zeichenfläche in beiden Modi der wiederhergestellten Größe. Dunkles Design galt ab dem ersten Bild. Zur Kontrolle der Release-Messwerte diente ein Ordner mit 1 Datei als Argument, ein Probestart und 3 Messungen. `RevealInternalMs` ergab 715.370, 522.001 und 544.032 ms (Median 544.032 ms, P95 und Maximum 715.370 ms). Kein Geschwindigkeitsvergleich zur Flackerkorrektur.

## Früherer Umstieg auf egui (egui 0.38.1, eframe 0.38.1)

Windows 11 x64, Release. EXE mit 7,733,760 Bytes, ohne Windows App Runtime.

| Prüfung | Ergebnis |
| --- | --- |
| Echter Windows-Ordner mit anfangs 151 Einträgen | 26 Zeilen beim ersten Zeichnen. Ende, Umbenennen in der Zeile und Position nach Tabwechsel geprüft |
| 100,000 Einträge im Speicher, 1160 × 760 Punkte | Anfang `0..26`, Ende `99974..100000`. Nach Rückkehr im Tab wieder die letzten 26 Zeilen. Obergrenze exklusiv |

Ein Log im echten Ordner beim letzten Build. Auflistung 0.727 ms, Sortierung 0.335 ms, Messbeginn in `Explorer::create` bis Listenzeichnung 33.866 ms. Der letzte Wert schließt Prozessstart bis eframe-Initialisierung und GPU-Übergabe bis Anzeige aus. Er beschreibt weder Startdauer noch Bedienbereitschaft.

### Reproduktion

```powershell
cargo test --release --bin FastExplorer egui_virtualizes -- --nocapture
```

Der Test nutzt dieselbe Zeichenroutine wie die App und prüft den Zeilenbereich von `show_rows` und die Erweiterung und Verkleinerung der Shift-Auswahl. Keine Auflistung von 100,000 Dateien auf Datenträger und kein GPU-Rendering. Die Erzeugung von 100,000 echten Dateien scheiterte damals am Nutzungslimit für Genehmigungen.

Für echte Ordner vor dem Start `FAST_EXPLORER_METRICS` auf eine beschreibbare CSV-Datei setzen. Die Felder von `list_published` sind Ereignisname, Tab-ID, Revision der Anzeigereihenfolge, Gesamtanzahl, interne Dauer, Auflistungs- und Sortierzeit (je ms), kumulierte zu zeichnende Zeilen, aktuelle Anfangszeile und Endposition.

Kalt- und Warmstart, Speicher, CPU, Framezeit, Tabwechsel und gleichwertiger WPF-Vergleich wurden damals nicht gemessen. Das frühere `Test-ExplorerUi.ps1` benötigt WinUI-Element-IDs. Auch bei `Measure-Startup.ps1` muss die Zeilenerkennung durch `-ReadyName` für die aktuelle Version geprüft werden.

---

<a name="reactor"></a>

## Archiv der Windows-Reactor-Version

Die folgenden Werte und UI-Anleitungen stammen aus der Zeit vor dem GUI-Wechsel. Sie eignen sich nicht für den Vergleich mit der aktuellen Version. Datenerzeugung und reine Auflistung sind weiterhin per Skript nutzbar.

### Messumgebung

- AMD Ryzen 7 5700U, 16 logische Prozessoren
- Windows 11 26H1, Build 28000.3620, x64
- Rust 1.100.1, `x86_64-pc-windows-msvc`, Release-Build
- Windows Reactor 0.100.0 mit installiertem Framework Windows App Runtime 2.x
- Testdaten mit festen Dateinamen und Größen in einem lokalen temporären Ordner

### Messung der Dateiauflistung

Gemessen am 2026-11-29. Reihenfolge der 4 Verfahren je Ordner rotiert, erste Runde als Warmlauf verworfen. 9 Messungen je Verfahren und Anzahl. **Median / P95 (hier Maximum)** in ms. Auflistung umfasst die Übernahme von Namen, Attributen, Größen und Änderungszeiten ins Listenmodell. Sortierung misst die Erstellung der Anzeigereihenfolge aus dem Modell.

| Anzahl | `read_dir` | `FindFirstFileW` | `FindFirstFileExW Basic` | `Basic + Large Fetch` | Sortierung mit gewähltem Verfahren |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.541 / 0.636 | 3.632 / 4.129 | 0.506 / 0.777 | 0.550 / 0.797 | 0.036 / 0.038 |
| 1,000 | 2.821 / 3.273 | 3.615 / 4.696 | 2.674 / 4.237 | 2.655 / 3.196 | 0.316 / 0.377 |
| 10,000 | 27.484 / 29.653 | 34.996 / 42.506 | 26.336 / 32.967 | 25.035 / 28.545 | 3.263 / 3.659 |
| 100,000 | 249.273 / 265.826 | 342.841 / 368.661 | 231.075 / 283.083 | 252.191 / 265.523 | 32.195 / 38.496 |

Im Prototyp erhielt `FindFirstFileExW` die Optionen `FindExInfoBasic` und `FIND_FIRST_EX_LARGE_FETCH`. Bei 10,000 Einträgen lagen Median und P95 damit am niedrigsten. Bei 100,000 hatte Basic ohne Flag den kleinsten Median. P95 war bei Large Fetch rund 18 ms kürzer und etwa 0.3 ms von `read_dir` entfernt. Andere Datenträger und Freigaben bleiben zu prüfen.

### Methoden für UI und Start

`Measure-Startup.ps1` übergibt denselben Startpfad und wechselt nach dem Warmlauf die App-Reihenfolge. Zeitmessung unmittelbar vor Prozessstart, Working Set und Private Bytes bei erster Beobachtung des Hauptfensters. Die erste Datei im sichtbaren UI-Automation-Baum markiert die Liste, sonst bleibt der Wert leer. Die CPU-Zeit des Hauptprozesses wird durch Beobachtungsdauer und Zahl logischer CPUs geteilt. UIA-Abfragen und Anbieter-Verarbeitung sind enthalten.

`Test-ExplorerUi.ps1` zählt die erzeugten Zeilen der virtuellen Liste, scrollt über Windows UI Automation und vergleicht die Position nach Tabwechsel und Rückkehr. Die Reaktionszeit reicht bis zur beobachtbaren Änderung. Für Framezeiten ist eine separate Ablaufverfolgung der Zeichenereignisse nötig.

### Warmstartvergleich mit WPF

2026-11-29, gleicher PC und Ordner mit 1,000 Einträgen, je 7 Läufe. WPF-Release vom 2026-11-26 aus `win-x64/msixpublish` des vorhandenen Repositorys kopiert. Beide Apps in derselben isolierten Sitzung mit Standardeinstellungen und Symbolspalte, Erstläufe ausgeschlossen. WPF holt zusätzlich Shell-Overlays je sichtbarer Datei, Rust Symbole je Erweiterung. Der Vergleich umfasst die gesamten Apps, einzelne Frameworkeffekte sind nicht trennbar.

| Messgröße | Rust, Median / Maximum | WPF, Median / Maximum |
| --- | ---: | ---: |
| Erstes Fenster | 474.6 / 698.3 ms | 1,554.6 / 2,155.6 ms |
| Erste Dateizeile am Bildschirm erkannt | 1,170.4 / 1,639.2 ms | 3,668.2 / 5,783.3 ms |
| Erstes Fenster, Working Set | 71.0 / 71.3 MiB | 201.8 / 202.4 MiB |
| Erstes Fenster, Private Bytes | 28.1 / 29.1 MiB | 149.3 / 149.9 MiB |
| CPU-Zeit der App im Messintervall | 1,671.9 / 1,937.5 ms | 6,687.5 / 9,437.5 ms |
| CPU-Anteil der App am Gesamtsystem | 3.47 / 4.03% | 11.29 / 11.64% |
| Programmdatei | 3,507,200 B | 306,176 B |
| Vertriebsdateien insgesamt ohne PDB | 3,507,200 B | 284,649,737 B |

Bei 7 Läufen entspricht P95 nach nächstem Rang dem Maximum. CPU mindestens 3 Sekunden nach jedem Start beobachtet, bei späterer UIA-Erkennung der ersten Zeile bis dahin. Die Rust-Größe schließt die getrennte Windows App Runtime aus. Die WPF-Kopie enthält die mitgelieferte Laufzeit.

Rust zeigte das erste Fenster im Median rund 69% früher und benötigte rund 65% weniger Working Set. Das Warmstartziel von 300 ms wurde um rund 175 ms verfehlt. In 8 Rust-Protokollen einschließlich Warmlauf brauchten Auflistung und Sortierung von 1,000 Einträgen zusammen rund 4 ms. Vom Erzeugen der Component bis zur Übergabe des Listenmodells an die UI vergingen median rund 392 ms. Fenstererzeugung, initiale Steuerelemente und erstes Layout blieben ungetrennt.

Gleiche Methode mit 100,000 Einträgen im Startordner, je 5 Läufe.

| Messgröße | Rust, Median / Maximum | WPF, Median / Maximum |
| --- | ---: | ---: |
| Erstes Fenster | 586.8 / 697.0 ms | 2,164.6 / 3,063.8 ms |
| Erste Dateizeile am Bildschirm erkannt | 1,714.8 / 2,247.1 ms | 5,344.6 / 7,341.9 ms |
| Erstes Fenster, Working Set | 71.2 / 71.8 MiB | 265.1 / 269.0 MiB |
| Erstes Fenster, Private Bytes | 28.1 / 28.5 MiB | 215.1 / 216.8 MiB |
| CPU-Zeit der App im Messintervall | 2,750.0 / 3,156.3 ms | 11,296.9 / 14,531.3 ms |
| CPU-Anteil der App am Gesamtsystem | 5.70 / 6.56% | 13.26 / 13.66% |

Ungemessen blieben Kaltstart, UI mit 1,000,000 Einträgen und Laufzeitinstallation auf einem sauberen zweiten PC. WPR mit `XAMLActivity` für WinUI-Framezeiten scheiterte beim Start wegen Windows-Zugriffsverweigerung `0x80070005`. Framezeiten und 60 FPS ungeprüft.

### Rust-Oberfläche mit 100,000 Einträgen

Nach Warmlauf 5 Release-Starts. Nach Sichtprüfung der virtuellen Liste jeweils weit gescrollt, zu einem anderen Tab gewechselt und zurückgekehrt.

| Messgröße | Beobachtung |
| --- | ---: |
| Anfänglich über UI Automation erkennbare erzeugte Zeilen | 28–32 Zeilen |
| Erzeugte Zeilen direkt nach weitem Scrollen | 57 Zeilen |
| Scrollen bis beobachteter Bewegung, Median / Maximum | 697.8 / 712.0 ms |
| Rückkehr zum Tab im Cache bis zum beobachteten Versatz, Median / Maximum | 220.5 / 243.1 ms |
| Position vor Tabwechsel / nach Rückkehr, alle 5 Läufe | 87.999% / 88.000% |

Scroll- und Tabwerte umfassen UI-Automation-Aktion, Abfragen und Neuerzeugung der sichtbaren Zeilen. Das 50-ms-Ziel für Tabwechsel wurde hier verfehlt. Die Dauer eines großen Scrollvorgangs liefert keine Einzelbildzeiten.

### Reproduktion

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data
& .\scripts\Test-ExplorerUi.ps1 -Folder (Join-Path $data '100000')
& .\scripts\Measure-Startup.ps1 `
    -RustExe .\target\release\FastExplorer.exe `
    -WpfExe 'C:\比較用\WPF\FastExplorer.exe' `
    -Folder (Join-Path $data '1000') -ReadyName 'file0000001.log' -Repeats 9
```

`New-BenchmarkData.ps1 -Count 1000000` erzeugt 1,000,000 Dateien in jeweils eigenem Ordner. WPF-Vertriebsordner kopieren und mit eigenem Benutzerprofil oder isolierter Sitzung starten. Vor Warmmessungen Symboleinstellungen, Fenstergröße, DPI, Laufzeiten und Hintergrundlast beider Apps festhalten.

Tastaturregression mit `Test-ExplorerUi.ps1 -Folder (Join-Path $data '1000') -Keyboard` prüfen. Die Tasten werden erst nach Fokusprüfung des Prototypfensters gesendet.

Für Kaltmessungen jeweils unter gleichen Bedingungen neu starten und nach gleicher Wartezeit nach Anmeldung `-Cache Cold -Repeats 1 -First Rust` oder `-First WPF` ausführen. Die erste App je Neustart wechseln. Median und P95 über mehrere Kaltstart-CSV berechnen.

Für echte Framezeiten und CPU-Zuordnung GPU-, DWM- und CPU-Ereignisse per ETW mit [Windows Performance Recorder](https://learn.microsoft.com/windows-hardware/test/wpt/windows-performance-recorder) aufzeichnen und im Windows Performance Analyzer denselben Scrollabschnitt auf der Zeitachse vergleichen.

---

<a name="after-audit"></a>

## Effekte der Änderungen nach dem Audit (2026-12-31)

Nur Rust im Vergleich. Die zu Beginn auf main c20f0c5 vorhandene Release-EXE wurde gesichert und mit dem neuen x64-Release verglichen. Identität des Ausgangsstands nicht durch Neubau bestätigt. Dieselben 10,000 lokalen Einträge, VSync an, je Lauf eigenes Profil ohne Benutzereinstellungen oder Echtdaten. Reihenfolge und andere Prozesse wirken mit. Keine Aussage zu Kaltstart unmittelbar nach Systemstart, echtem OneDrive, Netzwerk oder einem Vergleich mit WPF.

[Measure-Rust](../scripts/Measure-Rust.ps1) lief je 3-mal nach einem ausgeschlossenen Erstlauf. Normalstart mit Pfadargument, Wiederherstellung desselben Orts per session-v1.txt. PublishedMs bezeichnet die Listenfreigabe, RevealInternalMs die Demaskierung des Hauptfensters. Beide sind interne Messpunkte, keine externe Messung bis zur Bedienbarkeit. Speicher und kumulierte CPU nur des Hauptprozesses zur Skriptmessung. [Measure-Interaction](../scripts/Measure-Interaction.ps1) lief nach einem Probelauf 2-mal mit 48 Tab- und 360 Scrollframes. RenderMs erfasst das Zeichnen, IntervalMs den Frameabstand. 19 sichtbare Zeilen. Tabelle mit Median / P95 / Maximum, Zeiten in ms.

| Messgröße | Ausgangswert | Aktueller Wert |
|---|---:|---:|
| startup ContextMs | 376.92 / 604.55 / 604.55 | 361.507 / 376.679 / 376.679 |
| startup RevealInternalMs | 550.875 / 815.959 / 815.959 | 558.703 / 571.228 / 571.228 |
| startup PublishedMs | 497.816 / 758.704 / 758.704 | 462.667 / 478.511 / 478.511 |
| startup EnumMs | 36.864 / 39.991 / 39.991 | 35.703 / 38.988 / 38.988 |
| startup SortMs | 59.459 / 88.889 / 88.889 | 61.548 / 64.139 / 64.139 |
| startup WorkingSetMiB | 127.527 / 129.082 / 129.082 | 129.629 / 130.184 / 130.184 |
| startup PrivateMiB | 128.566 / 128.734 / 128.734 | 128.77 / 128.777 / 128.777 |
| startup CpuMs | 937.5 / 1000 / 1000 | 1015.625 / 1078.125 / 1078.125 |
| startup ExeBytes | 21719040 / 21719040 / 21719040 | 22022656 / 22022656 / 22022656 |
| restore RevealInternalMs | 512.822 / 579.218 / 579.218 | 542.396 / 579.827 / 579.827 |
| restore PublishedMs | 454.46 / 458.11 / 458.11 | 485.256 / 496.151 / 496.151 |
| restore WorkingSetMiB | 127.422 / 130.238 / 130.238 | 127.777 / 128.891 / 128.891 |
| restore PrivateMiB | 128.379 / 129.504 / 129.504 | 128.305 / 128.34 / 128.34 |
| tab RenderMs | 1.092 / 1.473 / 1.605 | 1.063 / 1.288 / 1.358 |
| tab IntervalMs | 16.41 / 18.764 / 20.052 | 16.587 / 19.418 / 19.507 |
| scroll RenderMs | 0.994 / 1.415 / 1.644 | 1.094 / 1.457 / 1.987 |
| scroll IntervalMs | 16.661 / 17.716 / 20.834 | 16.669 / 17.396 / 22.664 |

### Aufwand für Tagspalte und assistive Technik

Die Änderungen umfassen die standardmäßig sichtbare Tagspalte. Vor der Optimierung ergab ein Vorversuch beim Scrollen 0.994 → 1.275 ms Zeichenzeit und 16.661 → 16.659 ms Intervall im Median. Parallel zu einer anderen Ablaufmessung ergaben sich 1.342 ms Zeichenmedian und 10.671 ms Maximum. Zur Untersuchung folgten isolierte Läufe in umgekehrter Reihenfolge. Nun entfällt bei fehlenden Tags die Pfadkonvertierung, sonst das Zwischenarray beim Verbinden der Namen. UIA-Spaltenbeschreibung und Hilfe verwenden dieselbe Übersetzung.

Mit [Test-DesktopAutomation](port-audit/scripts/Test-DesktopAutomation.ps1) und -Observe wurde nach dem Öffnen eines Ordners mit 1,000 Einträgen in der Detailansicht der Teilbaum der ersten Liste durchlaufen. TreeMs umfasst PowerShell-UIA-Aufrufe, Abruf der IDs je Element und Zeilenextraktion. Leerlauf-CPU ist die CPU-Zeit des Hauptprozesses über 2 Sekunden geteilt durch die Dauer (1 logischer Kern = 100%). UIA-Client kurz nach dem Start verbunden, Hintergrundarbeiten eventuell aktiv. Ein Lauf pro Bedingung erlaubt keine Verallgemeinerung.

| Bedingung | Ausgangswert TreeMs | TreeMs vor Optimierung | CPU anfangs | CPU vor Optimierung |
|---|---:|---:|---:|---:|
| Hell, ein Bereich, Standard | 84.2 | 91.8 | 1.55% | 1.55% |
| Dunkel, geteilt, Standard | 94.3 | 205.2 | 3.11% | 6.94% |
| Dunkel, geteilt, Tags explizit ausgeblendet | 94.6 | 88.6 | 3.87% | 0.78% |
| Dunkel, geteilt, Tags explizit eingeblendet | 124.8 | 204.8 | 3.10% | 0.77% |

### Richtwerte nach Vorgang

Gleicher Änderungssatz vor Optimierung. Release-Test interop::tests::peer als bench mit eigenem Profil. 10 Läufe ohne den ersten, Median / P95 (Maximum) in ms. Einstellungen laden 1.025 / 1.131, Sitzung lesen 0.086 / 0.176, Einstellungen speichern 11.598 / 16.677, SQLite-Abfrage 0.450 / 0.610, Zuordnung ändern 4.205 / 7.203. Die UIA-Optimierung ändert diesen Pfad nicht.

[Measure-WorkflowTests](port-audit/scripts/Measure-WorkflowTests.ps1) führte jeden Release-Test einmal vorab und 5-mal zur Messung aus. Median / P95 (Maximum) je Szenario einschließlich Prozessstart, Datenerzeugung, Warten, Prüfung und Ende. Einzelne Reaktionszeiten sind nicht isoliert. Teils fehlt ein gleichnamiger Vergleichstest.

| Szenario | Median in ms | P95 ms |
|---|---:|---:|
| Ordnerwechsel per Vervollständigung | 66.50 | 72.02 |
| Neuer Tab, unabhängige Filter und Wechsel | 53.27 | 57.44 |
| Erste Teilung | 54.48 | 60.84 |
| Rechten Bereich ausblenden, speichern, erneut teilen und laden | 462.35 | 487.30 |
| Filtern beim Laden und erneute Auswertung nach Umbenennen | 70.29 | 78.98 |

### Einordnung und offene Fragen

- Abschließende zusammenhängende Messreihe. Normalstart vom Ausgangsstand zum neuen Build, Wiederherstellung in umgekehrter Reihenfolge. Demaskierung normal +7.828 ms, Wiederherstellung +29.574 ms. Normalstart Working Set +2.102 MiB, Private Bytes +0.204 MiB, Listenfreigabe 35.149 ms früher. 3 Läufe reichen nicht für einen Geschwindigkeitsvergleich. Beide überschreiten die vorläufigen Ziele 300 ms und 100 MiB. Keine zusätzlichen Einstellungspfade und keine UIA-Erzeugung aller Zeilen beim Start.
- Andere Messungen des Ausgangsstands und der Version vor UIA-Optimierung ergaben 430.072 / 432.288 ms normal und 462.450 / 423.573 ms bei Wiederherstellung. Nach Optimierung isoliert 642.130 bzw. 662.793 ms. Auch Kontexterstellung, Auflistung und Sortierung waren langsamer, daher wurden beide Versionen erneut im selben Zeitraum gemessen. Die Streuung lässt Verschlechterungen bei Start, Wiederherstellung und CPU offen. Nächstes Mal bei gleichen Einstellungen und Spalten abwechselnd messen und Initialisierung von der Erzeugung der Standardtags in neuer DB trennen.
- Beim Scrollen im letzten Build stieg der Median des Intervalls um +0.008 ms, der Zeichenzeit um +0.100 ms. Auch Sichtbarkeit der Tags und CPU-Last unterschieden sich. Die Optimierung allein erklärt die Schwankungen nicht. Mit maximal 22.664 ms Abstand sind durchgängige 60 FPS nicht gewährleistet.
- Nach Optimierung mit demselben -Observe standardmäßig geteilt 94.4 ms / 2.33%, einzeln 131.6 ms / 3.85%. Geteilt sank die Latenz, der Anstieg im Einzelmodus muss überprüft werden. Während der gesamten Testsuite benötigte der UIA-Bedientest geteilt 297.5 ms, einzeln 182.7 ms. Künftig UIA-Ereignisse und Frameverarbeitung getrennt erfassen, um Aufrufkosten von interner Zeit zu unterscheiden.

---

<a name="shared-settings"></a>

## Messungen vor und nach der gemeinsamen Nutzung der Einstellungen

[日本語](interoperability/report.md#性能測定)

Windows 11 x64, derselbe Rechner, Release. Werte als **Median / 95. Perzentil und zugleich Maximum**. Bei diesen kleinen Stichproben entspricht P95 nach der Nearest-Rank-Methode dem Maximum. Für jeden Durchlauf wurden eigene Einstellungen angelegt. Weder wurden Caches geleert noch wurde Windows neu gestartet. Pro Startbedingung gab es einen Vorlauf und 5 Messungen. Beide Implementierungen nutzten vor und nach der Änderung denselben Ordner mit 1,000 Einträgen. Aufgrund unterschiedlicher Methoden und Messpunkte sind die Startwerte von WPF und Rust nicht direkt vergleichbar.

### Normaler Start

|Messgröße|WPF vorher|WPF nachher|Rust vorher|Rust nachher|
|---|---:|---:|---:|---:|
|Erkennung des Hauptfenster-Handles ms|3048.09 / 3186.48|3082.93 / 3161.73|56.89 / 65.96|54.32 / 55.15|
|Listenfreigabe ms|Nicht gemessen|Nicht gemessen|417.44 / 449.51|416.73 / 451.22|
|Interne Demaskierung ms|Nicht gemessen|Nicht gemessen|468.22 / 493.33|469.49 / 491.40|
|Messzeitpunkt ms|4562.84 / 4690.49|4584.88 / 4668.02|1418.04 / 1464.51|1427.92 / 1460.69|
|Working Set MiB|235.93 / 236.81|239.12 / 239.91|126.31 / 130.61|126.80 / 127.09|
|Private Bytes MiB|157.76 / 158.52|159.44 / 160.93|127.54 / 128.51|129.66 / 129.72|
|CPU-Zeit des Prozesses ms|5250 / 5328.12|5546.88 / 5718.75|750 / 781.25|640.62 / 671.88|
|Mittel über alle logischen CPUs %|7.18 / 7.30|7.52 / 7.66|3.26 / 3.41|2.82 / 2.87|

- Für die [WPF-Messung](../scripts/Measure-InteropStartup.ps1) wurde auch im früheren Quellstand nur die Ermittlung des Speicherorts zum Test ersetzt. Die Reihenfolge wechselte bei jedem Paar. Messung 1.5 Sekunden nach Erkennung von MainWindowHandle. Diese Version unterscheidet sich vom Store-Build.
- Für die [Rust-Messung](../scripts/Measure-Rust.ps1) lag das frühere Release unter `target/interop-before/FastExplorer.exe`. Beide nutzten dasselbe `-Folder` und `-RestoreSession -Repeats 5`, nur die frühere Version zusätzlich `-BeforeInterop`. Beide lasen die alte Datei `session-v1.txt`. Ein Hilfsfenster wird früh erkannt, daher dient die interne Demaskierung zum Anzeigevergleich. Beide erzeugten zuerst 24 Zeilen. Speichermessung nur im Hauptprozess 1 Sekunde nach Listenfreigabe und Handle-Erkennung. Der Median des Working Set des Symbolprozesses stieg von 35.99 auf 36.19 MiB.
- WPF verzeichnete +34.84 ms bis zur Handle-Erkennung und +3.19 MiB Working Set. Rust verzeichnete −0.71 ms bis zur Listenfreigabe, +1.27 ms bis zur internen Demaskierung und +0.49 MiB Working Set. Zu wenige Versuche, um eine Verbesserung zu belegen oder eine Verschlechterung auszuschließen. Rust überschritt die früheren Ziele von 300 ms und 100 MB.

### Einstellungen und Datenbank

[Test-Interop](../scripts/Test-Interop.ps1) mit `-Release -Measure`. Nach einem Vorlauf 10 Messungen in Mikrosekunden. Abwechselnd mit aktivierter und deaktivierter Wischgeste speichern. In einer Datenbank mit 5 System-Tags wurde einem Pfad abwechselnd ein Tag zugewiesen und entzogen. WPF fragt den Zielpfad ab, Rust liest alle gemeinsamen Tags ein. Damit unterscheidet sich der Leseumfang. Vor der Umstellung nutzte Rust diese SQLite-Datenbank noch nicht.

|Messgröße|WPF vorher|WPF nachher|Rust nachher|
|---|---:|---:|---:|
|Einstellungen lesen|1467.5 / 63722|1308.5 / 9826|943.5 / 1426|
|Speichern der Einstellungen abgeschlossen|4174 / 5627|9055 / 11419|8444.5 / 10474|
|SQLite lesen|303.5 / 2314|248.5 / 3421|401.5 / 785|
|SQLite aktualisieren|312.5 / 1929|272.5 / 2470|1629.5 / 2290|

Das Speichern unter WPF umfasst erneutes Einlesen, Übernahme der Änderungen und Schreiben der Puffer auf den Datenträger. Der Median stieg um etwa 4.88 ms. Aus Sicherheitsgründen bleibt das Leeren der Puffer bestehen. Die WPF-Anwendung schreibt im Hintergrund der Reihe nach. Die Tabelle misst einen synchronen Aufruf außerhalb der App. In einem Test hielt ein anderer Thread den Einstellungs-Mutex. Zwei Aufträge aus dem WPF-STA kehrten nach insgesamt 4 ms zurück. Nach Freigabe waren beide Einträge vorhanden. Das ist eine Einzelbeobachtung und liefert keine Obergrenze für die Eingabeverzögerung.

Beim ersten Rust-Prototyp mit gemeinsamen Daten betrugen die Mediane für Lesen und Aktualisieren der Datenbank bei jedem Neuaufbau der Verbindung 6549.5 / 13652.5 µs. Der Einstellungsthread verwendet die Verbindung nun erneut, bei unverändertem Synchronisationsmodus. Wiederherstellung ohne Tabs in Rust im Median 71 µs, maximal 140 µs. Bei WPF umfasst das Einlesen die Deserialisierung. Separate Abfragen der Anzahl zählen nicht zur Wiederherstellungszeit.

### Schnellstart und Hintergrundbetrieb (historische Werte vor der Abschaffung)

Je 3 Durchläufe mit dem damaligen Test-InteropWindows. Beobachtung etwa alle 10 ms ab Beginn der Erstellung des anfordernden Prozesses bis zur erneuten Anzeige des ursprünglichen Fensters mit demselben Handle. Das Ende des Aufrufers wurde erst nach der Anzeige geprüft. Speicher im Hintergrund jeweils vor der Anforderung etwa 600 ms nach erkanntem Ausblenden erfasst. Das [aktuelle Skript](../scripts/Test-InteropWindows.ps1) misst die erneute Anzeige nur bei WPF. Die folgenden Rust-Werte sind für Vergleiche mit Startzeit oder Speicherverbrauch des heutigen Prozesses ungeeignet.

|Nur nach der Änderung|WPF|Rust|
|---|---:|---:|
|Erneute Anzeige ms|301.88 / 302.22|51.82 / 52.08|
|Beobachtetes Ende des aufrufenden Prozesses ms|323.18 / 333.67|122.39 / 122.78|
|Working Set im Hintergrund MiB|242.74 / 246.75|125.79 / 126.34|
|Private Bytes im Hintergrund MiB|152.43 / 157.79|125.14 / 125.28|

Ein separater WPF-Regressionstest zum Hintergrundbetrieb ergab einmal 322 ms bis zur erneuten Anzeige und 131 ms auf Clientseite. Die Tabelle enthält Start und Ende und misst daher mehr als die reine IPC-Latenz.
