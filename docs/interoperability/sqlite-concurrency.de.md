# Gleichzeitige Nutzung von SQLite

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

Reguläre Lese- und Schreibzugriffe verwenden den Einstellungs-Mutex nicht. data.db nutzt [SQLite-WAL](https://sqlite.org/wal.html) und [Transaktionen](https://sqlite.org/lang_transaction.html). Legen Sie die gemeinsame Datenbank auf einem lokalen Datenträger desselben Rechners ab. Kopieren Sie im laufenden Betrieb niemals nur die db-Datei und löschen Sie -wal oder -shm nicht von Hand.

- Microsoft.Data.Sqlite 10.0.16, SQLitePCLRaw.lib.e_sqlite3 2.1.14 (gemessen mit SQLite 3.54.0). WPF verwendet den bestehenden Verbindungspool. Das Standardzeitlimit für Befehle beträgt im Tag-Dienst 30 Sekunden und für Spaltenbreiten 2 Sekunden. Die Initialisierungsverbindung behält synchronous=NORMAL. Die reguläre Verbindung für gemeinsame Tags aktiviert Fremdschlüssel.
- rusqlite 0.44.0, libsqlite3-sys 0.41.0 mit bundled (gemessen mit SQLite 3.55.0). Rust verwendet für Tags je Einstellungsthread eine Verbindung wieder. busy_timeout beträgt 2 Sekunden, Fremdschlüssel sind ON, die Synchronisierung nutzt die Standardeinstellung. Die Verbindung für Spaltenbreiten wird nach jedem Vorgang geschlossen.
- Beide verwenden THREADSAFE=1, DEFAULT_FILE_FORMAT=4, DEFAULT_PAGE_SIZE=4096 und DEFAULT_WAL_SYNCHRONOUS=2. Funktionsunterschiede stehen in den [ermittelten Optionen](sqlite-options.txt). Die Bibliothekskompatibilität wird anhand gemeinsamer Dateizugriffe, Rollbacks und Integritätsprüfungen geprüft.
- WAL nur beim ersten Mal aktivieren und meta nach Erwerb des Schreibzugriffs erneut prüfen. Die anfängliche DDL, Version und Anfangsdaten gehören in dieselbe Transaktion. Nur bei der WAL-Einrichtung während gleichzeitiger Erstellung wiederholt Rust bei BUSY / LOCKED den Versuch bis zu dreimal im Abstand von 25 ms. Reguläre Schreibzugriffe verwenden eine IMMEDIATE-Transaktion. Fehlgeschlagene Anforderungen werden nicht unbegrenzt wiederholt.
- Rust liest die aktuellen Tags und schreibt nur geänderte Zuordnungen innerhalb derselben Transaktion. Bei sehr vielen Zuordnungen bleiben Speicherbedarf und Sperrdauer problematisch. Bei erneutem Fokus werden Änderungszeit und Größe von Datenbankdatei und WAL geprüft. Für Checkpoints gilt das Standardverhalten von SQLite.
- Bei unbekanntem Schema bricht Rust das Speichern ab. Auch die WPF-Initialisierung weist künftige Versionen ab. Dies ist nicht für alle direkten SQL-Aufrufe im bestehenden WPF-Code garantiert. Vor Einführung einer neuen Version sind Tests einschließlich des Starts der alten Implementierung erforderlich.
- Keine destruktiven Migrationen durchführen. Bei künftigen Änderungen innerhalb einer Schreibtransaktion zuerst die bisherige Version prüfen, dann additive Änderungen vornehmen, die Integrität kontrollieren und zuletzt die Version aktualisieren. Für inkompatible Änderungen beide Versionen beenden, etwa mit der SQLite-Backup-API eine wiederherstellbare Kopie erstellen und anschließend eine gesonderte Genehmigung einholen.
