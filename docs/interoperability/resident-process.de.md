# Beenden von Rust und Wartezustand von WPF

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

## Starten und Beenden von Rust

Beim normalen Start von Rust, mit Ordnerangabe sowie mit `Open` und `NewWindow` der [Startanforderung v1](launch-protocol.de.md) öffnet sich das Fenster jeweils in einem eigenen Prozess. Der Start wird nicht an ein vorhandenes Fenster weitergeleitet. Mehrere Fenster lassen sich unabhängig schließen. Beim Schließen eines Fensters wird das Speichern gemäß den [Bedingungen für die Sitzungsspeicherung](session-schema.de.md) abgeschlossen und der zugehörige Prozess beendet. Rust wird weder im Infobereich abgelegt noch wartet es ausgeblendet oder startet vorab bei der Anmeldung.

In `window_settings.json` ist `KeepRunningInBackground` WPF vorbehalten. Rust lässt `true`, `false` oder einen fehlenden Schlüssel unverändert. Auch wenn die `preferences-v1.txt` einer alten Rust-Version noch `resident=true` enthält, bleibt Rust nicht im Hintergrund aktiv.

## Benachrichtigung an WPF im Wartezustand mit demselben Profil

1. Nur während des ausgeblendeten Wartens hält eine kompatible WPF-Version pro Benutzer, Windows-Sitzung und Einstellungsverzeichnis einen Mutex und erstellt ein automatisch zurückgesetztes Ereignis für die Entscheidung über das Beenden. Der Ereignisname lautet `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF`. SID ist die binäre Benutzer-SID als Hexadezimalzahl in Großbuchstaben. hash ist dieselbe Pfadkennung für `window_settings.json` wie beim [Speichern der Einstellungen](settings-schema.de.md).
2. Nach dem Start [öffnet und signalisiert Rust das vorhandene Ereignis](../../src/interop/launch.rs) genau einmal, sobald das Hauptfenster erstmals erfolgreich angezeigt wurde. Bei abgewiesenen Argumenten, einem Fehler vor der Anzeige und bei Startzeitmessungen entfällt die Benachrichtigung. Auch ohne wartende Instanz oder Benachrichtigungsfunktion wird der normale Start fortgesetzt. Rust belegt keinen Warteplatz, erzeugt kein neues Ereignis und wartet nicht auf das Ende von WPF.
3. Nach der Benachrichtigung prüft WPF im Dispatcher erneut, ob es noch denselben Warteplatz belegt und ausgeblendet ist. Nur wenn WPF noch wartet und keine Aktualisierung oder Beendigung begonnen hat, beendet es sich selbst regulär. Sichtbare, bereits reaktivierte oder zu einem anderen Wartezustand gewechselte Fenster werden nicht beendet.

Diese Benachrichtigung garantiert weder die Fensterübergabe noch exklusiven Schreibzugriff. Für unterschiedliche Einstellungspfade oder den Wechsel von einer älteren WPF-Version ohne Unterstützung dieses Ereignisses siehe [Kompatibilitätsrichtlinie](compatibility-policy.de.md). Auch wenn eine ältere WPF-Version nach dem umgekehrten Ereignis `.Retire.Rust` sucht, legt die aktuelle Rust-Version kein Empfangsereignis an.

## WPF-Schnellneustart und Windows-Anmeldung

Mit `Open` kann WPF eine wartende Instanz derselben WPF-Version erreichen. Beim erneuten Anzeigen, bei fehlgeschlagener Registrierung im Infobereich und beim Beenden wird der Warteplatz freigegeben. Da das Symbol für die Vorschau auch nach dem erneuten Anzeigen im Infobereich bleiben kann, werden Symbole und Inhaber von Warteplätzen getrennt gezählt.

In der WPF-Datei `FastExplorer.Msix/Package.appxmanifest` ist `FastExplorerStartup` standardmäßig deaktiviert. `--startup-task` und die Planung eines Vorabstarts sind WPF vorbehalten. Rust weist dieses Argument ab.
