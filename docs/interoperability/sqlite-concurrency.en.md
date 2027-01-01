# Concurrent SQLite access

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

Normal database operations bypass the settings mutex. The data.db database uses [SQLite WAL](https://sqlite.org/wal.html) and [transactions](https://sqlite.org/lang_transaction.html). Keep the shared database on a local drive of the same machine. Never copy just a live db file or manually delete -wal or -shm files.

- Microsoft.Data.Sqlite 10.0.16 and SQLitePCLRaw.lib.e_sqlite3 2.1.14 (observed SQLite 3.54.0). WPF uses the existing connection pool. Default command timeouts are 30 seconds for tags and 2 seconds for column widths. The initialization connection keeps synchronous=NORMAL. Regular shared tag connections enable foreign keys.
- rusqlite 0.44.0 with bundled libsqlite3-sys 0.41.0 (observed SQLite 3.55.0). Rust reuses a tag connection per settings thread with busy_timeout of 2 seconds, foreign keys ON and default synchronization. Width connections close after each operation.
- Both use THREADSAFE=1, DEFAULT_FILE_FORMAT=4, DEFAULT_PAGE_SIZE=4096 and DEFAULT_WAL_SYNCHRONOUS=2. See the [observed build options](sqlite-options.txt) for differences. Check library compatibility by sharing files, rolling back and checking integrity.
- Enable WAL only at initialization and recheck meta after acquiring write access. Initial DDL, version and seed data share one transaction. Only for WAL setup during concurrent creation, Rust retries BUSY or LOCKED up to 3 times at 25 ms intervals. Normal writes use immediate transactions without unbounded retries.
- Within one transaction Rust reads the current tags and writes only changed assignments. Memory use and lock duration remain concerns for large numbers of assignments. When focus returns, check modification times and sizes of both database and WAL. Checkpoints use SQLite defaults.
- Rust stops saving on an unknown schema. WPF initialization also rejects future versions, but some existing direct SQL calls may not. Test launching older implementations before introducing a new version.
- Avoid destructive migrations. Future changes must verify the old version, apply additive updates, check integrity and then update the version within one write transaction. For incompatible changes, stop both apps, create a recoverable copy using the SQLite backup API or equivalent and obtain separate approval.
