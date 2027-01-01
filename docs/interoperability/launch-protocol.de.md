# Startanforderung v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

[Wahl der Implementierung und Argumente](#launch) · [Unterstützte Startargumente](#arguments) · [Kommunikation je Implementierung](#ipc) · [Grenzen der Garantien](#limits)

<a name="launch"></a>

## Wahl der Implementierung und Argumente

Das Entwicklungsskript [Start-Interop.ps1](../../scripts/Start-Interop.ps1) liest aus `launch.json` im isolierten Profil den Eintrag `{"DefaultImplementation":"WPF"}`. Zulässig sind WPF und Rust. Fehlt die Datei, gilt WPF. Eine ausdrückliche Angabe mit -Implementation hat Vorrang. Eine unbekannte Implementierung wird nicht als Pfad zu einer EXE interpretiert. Ein gemeinsames Startprogramm, das diese Datei beim normalen Produktstart liest, eine Einstellungsoberfläche und eine Store-Verteilung sind nicht Teil dieses Verfahrens.

```text
--fast-launch-v1 WPF|Rust <32-stellige hexadezimale GUID> Open|NewWindow [absoluter Ordnerpfad]
```

- Übergeben Sie jedes Argument einzeln. Ein abweichendes Ziel, ungültige v1-Argumente oder ein relativer Pfad führen zum Exitcode 2. Die Anforderungs-ID dient der Diagnose und ermöglicht keine dauerhafte Duplikatunterdrückung. Das Startziel wechselt nicht automatisch zu einer anderen Implementierung.
- `Open` sucht in WPF nach einer wartenden WPF-Instanz. Nimmt diese die Anforderung an, endet der aufrufende Prozess. Die ID des gestarteten Prozesses weicht dann von der des anzeigenden Prozesses ab. Fehlt eine wartende Instanz, lehnt sie ab oder scheitert die Kommunikation, öffnet sich ein neues Fenster. `NewWindow` überspringt die Weiterleitung.
- Rust öffnet sowohl bei `Open` als auch bei `NewWindow` einen eigenen Prozess. Dasselbe gilt für den normalen Start ohne Argumente oder mit Ordnerangabe. Interne Vorgänge wie Tab-Übertragung und Sprachwechsel verwenden eigene Einstiegspunkte. v1 leitet weder Dateiausführungen noch Dateizuordnungen, beliebige Befehle oder Updateanforderungen weiter.

<a name="arguments"></a>

## Unterstützte Startargumente

| Zweck | WPF-Version | Rust-Version |
| --- | --- | --- |
| Normaler Start | Ohne Argumente oder mit Ordner. Ein wartendes WPF-Fenster kann wiederverwendet werden | Gleiche Argumente, immer separater Start |
| Startprogramm für die Entwicklung | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| Tab in einem anderen Fenster öffnen | `--single-tab [Ort] [--position X,Y]` | Dieses Format wird ebenfalls akzeptiert. Ohne Ortsangabe erscheint die Startseite. Die reguläre gespeicherte Sitzung wird weder wiederhergestellt noch überschrieben |
| Interne Tab-Übertragung in Rust | Nicht verwendet | `--receive-tab [--position X,Y]` und Standardeingabe. Position in physischen Pixeln |
| Interner Rust-Neustart bei Sprachwechsel | Nicht verwendet | `--restart-window` und Standardeingabe |
| Fortsetzen nach Store-Update | `--store-restart` | `--rust-store-restart-v1` mit eigenem Ticket zur Wiederaufnahme. WPF-Tickets werden abgewiesen |
| Warten bei der Anmeldung | `--startup-task` | Dieses Argument wird abgewiesen |
| Hilfsprozesse | `--shell-overlay-worker` | `--shell-icon-worker`, `--network-worker`. Das WPF-Argument wird abgewiesen |

`--single-tab` dient der Kompatibilität mit internen WPF-Aufrufen. Rust akzeptiert nur absolute Laufwerks- und UNC-Pfade sowie erkannte virtuelle Pfade. Mehrfache Ortsangaben, unbekannte Optionen, Gerätepfade und ungültige Koordinaten werden mit Exitcode 2 abgewiesen. Positionen dürfen auch negativ sein und Nachkommastellen haben. Logische WPF-Koordinaten werden anhand der System-DPI in physische Pixel umgerechnet und das Fenster auf dem nächstgelegenen Bildschirm eingepasst. Ein alleinstehendes `--position` wird abgewiesen. Ein normaler Start erfordert keine internen Argumente.

<a name="ipc"></a>

## Kommunikation je Implementierung

Beide Implementierungen verwenden gemeinsame Startargumente. Die Kommunikation zur Wiederverwendung eines wartenden Fensters beim Start findet nur innerhalb von WPF statt.

**WPF** sucht unter gleichnamigen Prozessen derselben Sitzung nach Kandidaten mit signalisiertem Ereignis `Local\FastExplorer.Resident.{scope}.{pid}`. Für scope werden die SID-Zeichenfolge, die Sitzungsnummer und der absolute EXE-Pfad in Großbuchstaben durch senkrechte Striche verbunden und in UTF-8 kodiert. Die ersten 24 Stellen des hexadezimalen SHA-256-Werts in Großbuchstaben bilden scope. Nur bei Angabe eines Testverzeichnisses werden vor dem Hashen ein weiterer senkrechter Strich und der absolute Speicherpfad in Großbuchstaben angehängt.

Die Pipe heißt `FastExplorer.Resident.{scope}.{pid}` und verwendet CurrentUserOnly. Das Verbindungslimit beträgt 150 ms, das Gesamtzeitlimit beim Sender 2 Sekunden und beim Empfänger 1,5 Sekunden. Auf eine 4 Byte lange vorzeichenbehaftete Längenangabe in Little-Endian folgen bis zu 32.768 Byte Nutzdaten. Die ersten zwei Byte enthalten Version 1 und die Pfadangabe 0/1 für fehlenden oder vorhandenen Pfad. Der Rest ist UTF-8. Das Antwortbyte 1 bedeutet Annahme, 0 Ablehnung. Bestehende Werte mit shell: und tag: werden nur innerhalb von WPF behandelt.

**Rust** benachrichtigt die im selben Profil wartende WPF-Version ausschließlich nach erfolgreicher erster Anzeige des Hauptfensters über das [Ereignis `.Retire.WPF`](resident-process.de.md). WPF entscheidet selbst, ob es sich beendet. Die Kommunikation zum Verschieben von Tabs in ein bereits geöffnetes Rust-Fenster ist von dieser Benachrichtigung und der Startanforderung unabhängig.

<a name="limits"></a>

## Grenzen der Garantien

Der Geltungsbereich ist auf denselben Benutzer, dieselbe Sitzung und dasselbe Profil beschränkt. Das Ereignis allein belegt die Signatur des Absenders nicht. Verbindungen anderer Benutzer, vorgetäuschte Identitäten durch andere Prozesse desselben Benutzers, die Wiederverwendung von PIDs und verlorene Antworten wurden noch nicht umfassend getestet. Geht bei der WPF-Pipe die Antwort direkt nach der Annahme verloren, sind Duplikate möglich. Ein reguläres Startprogramm muss Anforderungs-IDs beim Empfänger protokollieren, Ergebnisse abfragen und Absendertoken, Paketidentität und Zugriffsrechte prüfen. Mit dem alten Kommunikationsverfahren dürfen Anforderungen nicht erneut gesendet werden.
