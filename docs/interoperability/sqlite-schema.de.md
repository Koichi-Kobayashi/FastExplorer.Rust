# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.de.md) · [Spezifikation der gemeinsamen Daten](README.de.md)

Beide Dateien liegen im selben Datenverzeichnis. Auf FastExplorer.sqlite3 im Stammverzeichnis des Repositorys wird im Rahmen dieser Implementierung zur Laufzeit nicht zugegriffen. Die folgenden SQL-Anweisungen stammen aus dem WPF-Initialisierungscode und werden in Rust über include_str! eingebunden und ausgeführt. Erstellen Sie nach Änderungen mit beiden Implementierungen Datenbanken und vergleichen Sie Tabellen, Spalten, Indizes und Fremdschlüssel.

- [data-v1.sql](data-v1.sql) enthält die DDL für data.db und die fünf anfänglichen Systemtags. In meta werden schema_version=1, app_name=FastExplorer, app_version=1.0.0 und created_utc separat eingetragen. WPF speichert schema_version als TEXT "1". user_version wird nicht verwendet. Das Kennzeichen für den erfolgten Import früherer Rust-Tags ist rust_tags_v1 in meta.
- [widths-v1.sql](widths-v1.sql) definiert folder_column_widths.db. Der zusammengesetzte Primärschlüssel besteht aus folder und column_id. Die Breite ist REAL, modified und accessed sind UTC-Ticks. WPF begrenzt die Anzahl auf 10.000 Ordner. Rust liest die Daten erst nach der ersten Benachrichtigung über Einstellungen und aktualisiert nur bekannte Spalten. Berücksichtigt werden normale Laufwerkspfade und UNC. Die vollständige Übereinstimmung mit WPF bei der Expansion von Umgebungsvariablen und bei Pfadaliasen ist noch ungeprüft.

## Bedeutung der Daten

|Objekt|Regeln|
|---|---|
|tag_keys|tag_key_id vom Typ INTEGER, der eindeutige Schlüssel key (UNIQUE) und der Anzeigename sind getrennt. Farbe als #RRGGBB, Reihenfolge als Ganzzahl, is_system als 0/1. Das Löschen von Systemtags und zugewiesenen Tags wird abgewiesen|
|tags|Verweist auf tag_key_id. Nur Zeilen mit SQL NULL in owner sind gemeinsame Tags. Zuordnungen mit Besitzer nicht pauschal löschen|
|tag_assignments|Zusammengesetzter Primärschlüssel aus path und tag_id. Zuweisungszeit in UTC gemäß CURRENT_TIMESTAMP. Das Umbenennen eines Tags ändert den Zeitpunkt nicht|
|folder_stats, keyword_rules, move_penalties|Bestehende Spalten, Daten und Einschränkungen bleiben erhalten. Statistisches Lernen in Rust ist nicht Teil dieser Spezifikation|
|Datumsangaben|meta.created_utc im UTC-Roundtrip-Format. Bei bestehenden Tags sind created_utc und assigned_utc UTC-Zeichenfolgen von SQLite|
|Sortierregeln|Für Schlüssel in der DDL gilt standardmäßig BINARY. Bei Bedarf werden WINDOWS_PATH und ORDINAL_NOCASE an der Verbindung registriert. C# verwendet OrdinalIgnoreCase, Rust CompareStringOrdinal. Sonderfälle der betriebssystemspezifischen Groß- und Kleinschreibung erfordern weitere Tests|
|Enumerationen und GUIDs|Keine eigene Darstellung in den SQL-Spalten von v1. Prozessinterne Enumerationswerte nicht als eigene Ganzzahlen hinzufügen|

Fremdschlüssel und Indizes sind im SQL definiert. v1 enthält keine Trigger, Views, virtuellen FTS-Tabellen oder eigenen CHECK-Einschränkungen. Das Laden von SQLite-Erweiterungen ist nicht erforderlich. Aus tags-v1.txt früherer Rust-Versionen werden Tags und Zuordnungen nach Namensabgleich einmalig importiert. Die Datei bleibt erhalten. Bei gleichnamigen Tags haben Farbe und andere Werte der vorhandenen Datenbank Vorrang.
