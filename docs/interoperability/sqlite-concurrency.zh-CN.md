# SQLite 并发使用

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

常规读写不使用设置用的 Mutex。data.db 使用 [SQLite 的 WAL](https://sqlite.org/wal.html) 和[事务](https://sqlite.org/lang_transaction.html)。共享数据库应放在同一台设备的本地磁盘上。数据库运行期间，不要只复制 db 文件，也不要手动删除 -wal 或 -shm。

- Microsoft.Data.Sqlite 10.0.16、SQLitePCLRaw.lib.e_sqlite3 2.1.14（实测 SQLite 3.54.0）。WPF 版使用现有连接池。标签服务的默认命令超时为 30 秒，列宽为 2 秒。数据库初始化连接沿用 synchronous=NORMAL，共享标签的常规连接启用外键。
- rusqlite 0.44.0、libsqlite3-sys 0.41.0 的 bundled 版本（实测 SQLite 3.55.0）。Rust 版为每个设置线程复用标签连接。busy_timeout 为 2 秒，外键为 ON，同步设置使用默认值。列宽连接在每次操作后关闭。
- 两版均为 THREADSAFE=1、DEFAULT_FILE_FORMAT=4、DEFAULT_PAGE_SIZE=4096、DEFAULT_WAL_SYNCHRONOUS=2。功能差异记录在[实测选项](sqlite-options.txt)中。通过文件共享、回滚和完整性检查验证库的兼容性。
- 仅首次启用 WAL，取得写权限后重新检查 meta。初始 DDL、版本和初始数据的插入在同一事务中完成。仅在并发创建时设置 WAL 遇到 BUSY / LOCKED，Rust 版才会以 25 ms 为间隔最多重试 3 次。常规写入使用立即事务，不会无限重发失败的请求。
- Rust 版在同一事务中读取当前标签，仅写入已更改的关联。关联数量很大时，内存占用和持锁时间仍有待改善。恢复焦点时检查数据库主文件及 WAL 的修改时间和大小。检查点由 SQLite 按默认方式处理。
- 检测到未知架构时，Rust 版停止保存。WPF 版初始化时也拒绝未来版本。无法保证现有 WPF 版的所有直接 SQL 调用都拒绝未来版本。引入新版本前，需验证包括启动旧实现在内的情形。
- 不进行破坏性迁移。后续更改应在写事务中依次核对旧版本、进行增量添加、检查完整性并更新版本。若需进行不兼容的更改，先停止两版，用 SQLite 备份 API 等方式创建可恢复的副本，再另行取得批准。
