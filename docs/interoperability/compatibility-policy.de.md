# Kompatibilität erhalten und zur vorherigen Version zurückkehren

<p align="center">
  <a href="compatibility-policy.md">日本語</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.en.md">English</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="compatibility-policy.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

Die maßgebliche gemeinsame Spezifikation liegt unter docs/interoperability in FastExplorer.Rust. WPF verweist auf die Revision dieser Spezifikation. Rust bindet dieselbe DDL beim Kompilieren ein. Die Einträge in sqlite_master der mit beiden Implementierungen erzeugten data.db werden verglichen. Prüfen Sie dabei auch die DDL im WPF-Code und Änderungen an der Datenbank für Spaltenbreiten. Weder eine separate Spezifikation noch die Verteilung einer gemeinsamen DLL ist erforderlich.

## Kriterien für Änderungen

1. Fügen Sie JSON nur optionale Schlüssel hinzu. Lassen Sie die Standardwerte des alten Formats unverändert. Überspringen Sie nicht unterstützte Werte und löschen Sie sie beim Speichern anderer Einstellungen nicht. Legen Sie vor der gemeinsamen Nutzung von Arrays stabile Schlüssel wie IDs oder Pfade fest. Planen Sie bei Umbenennungen und Typänderungen mit veränderter Bedeutung einen Übergangszeitraum ein, in dem alte Schlüssel weiter gelesen werden.
2. Bestehende WPF-Einstellungen haben keine Versionsnummer. Für künftige inkompatible Änderungen ist eine separate Datei oder ein neuer, ausdrücklich versionierter Bereich vorzusehen. Beide Formate müssen parallel bestehen bleiben, bis ältere Prozesse am Zurückschreiben gehindert werden können. Teilen Sie zusammengehörige Aktualisierungen wie die der Tab-Arrays nicht auf.
3. Die gemeinsame Datenbank bleibt bei v1. Auch für reine Ergänzungen sind Lese- und Integritätsprüfungen mit beiden Implementierungen und der letzten veröffentlichten Version erforderlich. Aktualisieren Sie DDL und Tests gemeinsam. Nehmen Sie keine destruktiven Änderungen, impliziten Neuinitialisierungen oder ungenehmigten Löschungen früherer Formate vor.
4. Trennen Sie IPC-Einstiegspunkte nach Version. Übergeben Sie keine v1-Argumente an alte EXE-Dateien, die aktuelle Startanforderungen nicht verarbeiten können. Das Startprogramm prüft vor dem Aufruf, welche Implementierung verfügbar ist. Ändern Sie die Bedeutung bestehender Pipes nicht.

## Bereitstellung und Rückkehr zur vorherigen Version

- Prüfen Sie zuerst die WPF-Änderungen und stellen Sie sicher, dass ein Update der veröffentlichten Version Einstellungen, Tags und Sitzung intakt lässt. Bieten Sie dann Rust als Option an und lassen Sie WPF als Standard eingestellt. WPF vor der Korrektur erhält unbekannte JSON-Einträge nicht, führt geänderte Einstellungen nicht zusammen und unterstützt im Wartezustand keine Benachrichtigung zum Beenden. Verwenden Sie die alte Version nicht für Tests mit parallelen Schreibzugriffen.
- Beim normalen Start greift Rust auf den vorhandenen WPF-Speicherort zu. Vergewissern Sie sich vor dem produktiven Einsatz, dass alle Fenster geschlossen, alle im Infobereich wartenden Instanzen von WPF oder älteren Rust-Versionen beendet und alle Schreibvorgänge abgeschlossen sind. Sichern Sie beide Speicherorte vollständig an anderer Stelle. Verwenden Sie für laufende SQLite-Datenbanken ein konsistentes Verfahren wie die Backup-API.
- Die aktuelle Rust-Version beendet sich beim Schließen und bewahrt die WPF-Einstellung zum Warten im Hintergrund. Nach erfolgreichem Start und erster Anzeige [benachrichtigt sie die im selben Profil wartende WPF-Version](resident-process.de.md). WPF entscheidet selbst über die Beendigung. Prüfen Sie vor dem Wechsel auch bei erfolgreicher Benachrichtigung, ob WPF tatsächlich beendet wurde.
- Für die Rückkehr beenden Sie Rust regulär und starten die korrigierte WPF-Version direkt. Die Datenbank muss nicht zurückkonvertiert werden. Steht nur die alte WPF-Version zur Verfügung, testen Sie zunächst konfliktfrei mit einer Kopie. Bei beschädigten Einstellungen stoppen Sie die Schreibzugriffe, sichern die betroffene Datei, Sicherungsdateien und temporäre Dateien separat und prüfen die letzte funktionierende Kopie. Übernehmen Sie ungeprüfte temporäre Dateien niemals automatisch als Hauptdatei.
- Legen Sie bei MSIX gleichnamige EXE-Dateien in getrennten Verzeichnissen ab. Prüfen Sie die Datenumleitung des Pakets, die tatsächlichen Pfade vor und nach dem Update, die Registrierung von StartupTask und dessen Deaktivierung im Betriebssystem, Dateizuordnungen und Store-Tickets zur Wiederaufnahme. Vor einer allgemeinen Freigabe bleiben der Erhalt von Tab-Eigenschaften, Meldungen zu Einstellungskonflikten, die Vermeidung von Duplikaten beim erneuten Senden, die langfristige gleichzeitige Nutzung und neue Leistungsmessungen zu prüfen.
