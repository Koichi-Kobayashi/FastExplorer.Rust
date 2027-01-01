# Zusammenspiel der WPF- und Rust-Versionen von Fast Explorer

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

[README](../../README.de.md) · [Architektur und Roadmap](../architecture.de.md) · [Untersuchung zur früheren Windows-Reactor-Version](../reactor-limitations.de.md)

Dies ist die maßgebliche gemeinsame Spezifikation. Sie gilt für Windows 11 x64 und die Entwicklungsversionen auf Basis von WPF `6dd0b8c` und Rust `7e6308f`.

**Derzeit nur zur Erprobung mit isolierten Profilen vorgesehen.** Beim normalen Start liest und schreibt der produktive Rust-Code die bestehenden Einstellungen und Datenbanken der WPF-Version. Die WPF-Änderungen sind bereits im Repository FastExplorer enthalten. Der [Patch zur Reproduktion der Tests](wpf.patch) dient zum Erstellen einer Testkopie aus dem Ausgangscommit. Auf einen bereits aktualisierten Arbeitsbaum muss er nicht erneut angewendet werden. Ältere WPF-Versionen ohne diese Korrekturen nutzen weder den gemeinsamen Konfliktschutz noch die gemeinsame Verwaltung des Wartezustands. Lesen Sie vor dem gleichzeitigen Einsatz mit echten Daten die Hinweise zu [Bereitstellung und Rückkehr zur vorherigen Version](compatibility-policy.de.md).

|Thema|Dokument|
|---|---|
|Erste Implementierung der gemeinsamen Grundlage und damalige Test- und Messergebnisse|[Implementierungs- und Prüfbericht auf Japanisch](report.md)|
|Speicherorte, Eigenschaften, Standardwerte, unbekannte Einträge, Verlauf und exklusiver Zugriff|[Einstellungen und Favoriten](settings-schema.de.md)|
|Tabs, Gruppen, geteilte Ansicht und Speicherkonflikte|[Sitzung](session-schema.de.md)|
|Tabellen, Typen, Einschränkungen und Anfangsdaten|[SQLite](sqlite-schema.de.md), [DDL für Tags](data-v1.sql), [DDL für Spaltenbreiten](widths-v1.sql)|
|Sperren, WAL, Verbindungen und Migration|[Gleichzeitige Nutzung](sqlite-concurrency.de.md), [SQLite-Buildinformationen](sqlite-options.txt)|
|Wahl der Implementierung, Anforderungsformat, IPC und Fehlerbehandlung|[Start](launch-protocol.de.md)|
|Verhalten beim Schließen, Benachrichtigung an WPF und Windows-Anmeldung|[Beenden von Rust und Wartezustand von WPF](resident-process.de.md)|
|Tests wiederholen und noch ungeprüfte Fälle|[Testübersicht (auf Japanisch)](test-matrix.md)|

## Start ohne echte Daten

Bereiten Sie die Testprogramme nach der [Build- und Testanleitung (auf Japanisch)](test-matrix.md) vor und legen Sie wie folgt ein neues Profil an. Gestartet werden die lokalen Testbuilds. Das Startskript für die Entwicklung ändert weder den Einstellungsdialog noch die Registrierung im Windows-Autostart.

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Lassen Sie zum Prüfen der Sitzungswiederherstellung `-Folder` weg. Rust startet mit und ohne `-NewWindow` separat und beendet sich beim Schließen des Fensters. Auch bei aktiviertem Schnellneustart in WPF bleibt Rust nicht im Hintergrund aktiv.

Beide Prozesse verwenden dasselbe FAST_EXPLORER_SETTINGS_DIR. Beschränken Sie Dateioperationen unbedingt auf den Testordner. Die Trennung der Einstellungsverzeichnisse schränkt die Dateizugriffsrechte des Betriebssystems nicht ein.
