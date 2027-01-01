# SQLite v1

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [共通データの仕様](README.md)

同じデータディレクトリ内に 2 ファイルを置く。リポジトリ直下の FastExplorer.sqlite3 は今回の実行時アクセス対象に含めない。以下の SQL は WPF の初期化コードから抽出し、Rust の include_str! で実行する。変更時は両言語の DB を作ってテーブル、列、インデックスと外部キーを照合する。

- [data-v1.sql](data-v1.sql) は data.db の DDL と初回のシステムタグ 5 件。meta の値は別途 schema_version=1、app_name=FastExplorer、app_version=1.0.0、created_utc を登録する。WPF の schema_version は TEXT の "1"。user_version は使用しない。Rust の旧タグ取り込み済みの印は meta の rust_tags_v1。
- [widths-v1.sql](widths-v1.sql) は folder_column_widths.db。folder と column_id の複合主キー、幅は REAL、modified と accessed は UTC ticks。WPF は 10,000 フォルダーを上限にする。Rust は読み込みを初回設定通知後に回し、既知の列だけを更新する。通常のドライブパスと UNC を対象にする。WPF の環境変数展開とパス別名の完全一致は未確認。

## データの解釈

|対象|規則|
|---|---|
|tag_keys|INTEGER の tag_key_id、UNIQUE の key と表示名は別。色は #RRGGBB、順序は整数、is_system は 0/1。システムタグと割当中のタグの削除は拒否|
|tags|tag_key_id を参照。owner が SQL NULL の行だけが共通タグ。所有者付きの関連付けを一括削除しない|
|tag_assignments|path と tag_id が複合主キー。割当時刻は CURRENT_TIMESTAMP の UTC 表現。タグ名変更で割当日時を変更しない|
|folder_stats、keyword_rules、move_penalties|既存の列、データと制約を維持する。Rust での統計学習処理は対象外|
|日付|meta.created_utc は UTC のラウンドトリップ形式。created_utc と assigned_utc の既存タグは SQLite の UTC 文字列|
|照合|DDL のキーは既定の BINARY。必要な SQL で WINDOWS_PATH と ORDINAL_NOCASE を接続に登録する。C# の OrdinalIgnoreCase と Rust の CompareStringOrdinal を使用。OS ごとの例外的な大小変換には追加検証が必要|
|列挙型と GUID|v1 の SQL 列には専用の表現なし。プロセス内の列挙値を独自の整数として追加しない|

外部キーとインデックスは SQL を参照。トリガー、ビュー、FTS 仮想テーブル、独自 CHECK 制約は v1 にはない。SQLite 拡張のロードも必須ではない。旧 Rust の tags-v1.txt はファイルを残したまま、一度だけ同じ名前を照合してタグと関連付けを取り込む。競合した同名タグの色などは既存 DB 側を優先する。
