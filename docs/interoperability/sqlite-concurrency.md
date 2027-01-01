# SQLite の同時利用

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [共通データの仕様](README.md)

通常の読み書きに設定用 Mutex を使わない。data.db は [SQLite の WAL](https://sqlite.org/wal.html) と [トランザクション](https://sqlite.org/lang_transaction.html) を使う。共有 DB は同じ端末のローカルディスクに置く。稼働中の db ファイルだけをコピーしたり、-wal や -shm を手作業で削除したりしない。

- Microsoft.Data.Sqlite 10.0.16、SQLitePCLRaw.lib.e_sqlite3 2.1.14（実測 SQLite 3.54.0）。WPF は既存の接続プールを使用。タグサービスの既定コマンドタイムアウトは30秒、列幅は2秒。DB 初期化接続は既存設定の synchronous=NORMAL、共有タグの通常接続は外部キーを有効にする。
- rusqlite 0.44.0、libsqlite3-sys 0.41.0 の bundled（実測 SQLite 3.55.0）。Rust はタグ用に設定スレッドごとに接続を再利用する。busy_timeout は 2 秒、外部キー ON、同期設定は既定値。列幅用の接続は操作ごとに閉じる。
- どちらも THREADSAFE=1、DEFAULT_FILE_FORMAT=4、DEFAULT_PAGE_SIZE=4096、DEFAULT_WAL_SYNCHRONOUS=2。機能差は [実測オプション](sqlite-options.txt) に記録する。ライブラリの互換性をファイル共有、ロールバックと整合性検査で確認する。
- 初回だけ WAL を有効化し、書き込み権の取得後に meta を再確認する。初期 DDL、バージョン、シードの挿入を同一トランザクションに含める。同時作成時の WAL 設定に限り Rust は BUSY / LOCKED を最大3回、25 ms 間隔で再試行する。通常の書き込みは即時トランザクションで行い、失敗した要求を無制限には再送しない。
- Rust は同一トランザクションで現在のタグを読み、変更した関連付けだけを書き込む。大量の関連付けを持つ場合はメモリとロック時間に課題が残る。フォーカス復帰時は DB 本体と WAL の更新時刻・サイズを確認する。チェックポイントは SQLite の既定動作に任せる。
- 未知のスキーマを検出したら Rust では保存を中止する。WPF の初期化でも将来版を拒否する。既存 WPF のすべての直接 SQL 呼び出しが将来版を拒否する保証はない。新バージョンを導入する前に旧実装の起動を含む検証を行う。
- 破壊的なマイグレーションは行わない。将来の変更は書き込みトランザクション内で旧版の照合、追加的な更新、整合性確認、バージョン更新を順番に行う。非互換な変更を行う場合は双方を停止し、SQLite バックアップ API などで復旧可能な複製を作った上で別途承認を得る。
