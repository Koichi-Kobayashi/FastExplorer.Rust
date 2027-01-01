# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

Keep two files in the same data directory. Runtime access excludes FastExplorer.sqlite3 in the repository root. The SQL below comes from WPF initialization code. Rust embeds it via include_str! and executes it. When making changes, create databases with both implementations and compare tables, columns, indexes and foreign keys.

- [data-v1.sql](data-v1.sql) defines data.db and the initial five system tags. Register schema_version=1, app_name=FastExplorer, app_version=1.0.0 and created_utc separately in meta. WPF stores schema_version as TEXT "1". It does not use user_version. The rust_tags_v1 entry in meta marks the legacy Rust tag import as complete.
- [widths-v1.sql](widths-v1.sql) defines folder_column_widths.db. The composite primary key is folder and column_id. Widths use REAL. Both modified and accessed are UTC ticks. WPF caps storage at 10,000 folders. Rust loads after the initial settings notification and updates only known columns for regular drive and UNC paths. Exact agreement with WPF on environment expansion and path aliases remains unverified.

## Interpreting the data

| Item | Rules |
|---|---|
| tag_keys | Separate INTEGER tag_key_id, UNIQUE key and display name. Colors use #RRGGBB, order is an integer and is_system is 0/1. System tags and assigned tags cannot be deleted. |
| tags | References tag_key_id. Only rows whose owner is SQL NULL are shared tags. Do not bulk-delete assignments with an owner. |
| tag_assignments | Composite primary key of path and tag_id. Assignment time uses UTC CURRENT_TIMESTAMP. Renaming a tag preserves this time. |
| folder_stats, keyword_rules, move_penalties | Keep existing columns, data and constraints. Statistical learning is outside Rust’s scope. |
| Dates | meta.created_utc uses the UTC round-trip format. Existing tag dates in created_utc and assigned_utc use SQLite UTC strings. |
| Collation | DDL keys default to BINARY. Register WINDOWS_PATH and ORDINAL_NOCASE on connections as required by the SQL. C# uses OrdinalIgnoreCase and Rust uses CompareStringOrdinal. OS-specific case mapping exceptions need further testing. |
| Enums and GUIDs | No dedicated representation in v1 SQL columns. Do not persist internal enum values as custom integers. |

See the SQL files for foreign keys and indexes. Version 1 has no triggers, views, FTS virtual tables or custom CHECK constraints. It does not require SQLite extensions. A one-time import matches legacy tags-v1.txt entries by name and imports tags and assignments, leaving the file in place. Existing database values such as colors win on a name conflict.
