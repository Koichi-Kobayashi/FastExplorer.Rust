# GPUI 版の設定・セッション・SQLite 再監査

対象は `codex/gpui-v0.4` の作業開始時点 `7b33214` と今回の修正。通常版の基準は `main` の `d62a309`。[初回の S1～S5](gpui-storage.md) は、最終監査の P1 で設定・タグ・分割操作を細分化したもの。総数には重ねて加算しない。以下の試験名は対応する回帰テストで、今回の実行結果は[再監査の集計](gpui-reaudit.md)を参照。

## 過去の指摘の再確認

| 対象 | 開始時点の分類 | 現在の実装と確認範囲 |
| --- | --- | --- |
| S1 独立起動 | 修正済み・検証済み | `Launch::open` がフォルダー指定・独立窓の保存を設定と共有ライブラリに限定する。起動前のタブ・グループ・ロック・左右・分割比を残してテーマ等を更新。実窓テスト `independent_window_saves_preferences_and_restores_previous_split` |
| S2 保存競合 | 修正済み・追加検証が必要 | 名前付き Mutex 内で原本を読み直し、タブと選択位置・グループ、タグ定義と割り当て等の関連項目をまとめて照合。無関係な変更を残し、競合すると終了前に再試行・退避・明示破棄を選べる。親を先に閉じても最後の子窓で共有データを確定する。実窓テスト `competing_windows_merge_or_stay_open_for_recovery_and_retry`、`last_child_keeps_parent_session_after_os_close`。今回、起動時から保存を停止した場合の別経路を修正した |
| S3 表示中のタグ改名 | 修正済み・検証済み | キーと表示名を分離。左右で開いた `tag:資料` の履歴・お気に入り・メンバーを再起動後も維持。`renamed_tag_remains_open_in_both_panes_and_after_restart` |
| S4 削除・タグ区分 | 修正済み・検証済み | 使用中とシステム定義を保護し、確認後の変更を再検査。`tag_confirmation_rechecks_members_changed_in_another_window` と `imported_permissions_order_and_hidden_usage_survive_json_without_private_paths`。別プロセス間のライブ同期やタグ結果一覧の全操作までは含まない |
| S5 分割時の言語 | 修正済み・検証済み | 起動時だけ言語を初期化。右ペイン再作成・子窓・再起動を `language_survives_split_recreation_child_window_and_restart` で検証 |

## 今回検出した差

1. **P1　起動時から原本の保存を停止している場合の変更消失**

   JSON 構文エラーでは保存先を失い、部分不整合では終了時の保存対象から除外していた。このままでは新たに編集したテーマやお気に入りを退避できない。通常の保存先が分かる場合は退避先の決定にだけ利用し、警告を含むセッションの確定を拒否する。最後の窓で既存の保存失敗画面を出す。再試行しても、起動時に読み取れなかった原本を上書きしない。保存したコピーには復元できたタブと現在の編集を収録する。退避前に破損していたデータを自動修復する機能はない。安全な保存先が不明な場合はコピー作成も失敗する。実窓テスト `protected_session_requires_explicit_discard_or_recovery_after_edits` は構文エラーと未対応仮想パスの両方を作り、終了要求・再試行・別名保存・元ファイルとの照合を行う。
2. **お気に入りの拡張プロパティの消失**

   保存時にパス、表示名、ピンだけで各行を作り直していた。取り込み時と同じキーを使って未知の属性を保持する。並べ替え・大文字小文字の違いで別の行へ移さず、タグ内の二種類の区切り文字も区別する。`future_favorite_fields_follow_their_path_across_reorder_and_another_save` は最上位の未知フィールドと `KeepRunningInBackground` も検査する。将来のタブや列の入れ子構造すべてに対する前方互換の保証はない。
3. **SQLite コピーの競合と検証モードの保存待ち**

   不変のコピーとして開く直前に副ファイルがないことを確認しても、その後の更新は検出できない。今回、Windows で書き込みと置換を許さない読み取りハンドルを先に取得し、接続を閉じるまで保持する。既存の書き手があれば初回取り込みを見送り、再試行可能にする。`writable_copy_is_rejected_even_before_a_journal_is_created` で副ファイル作成前の書き手と解放後のデータを比較。検証専用の割り当て書き戻しでは、読込中の保存を成功として終了する経路を修正。`pending_copy_cannot_report_a_successful_save_before_the_snapshot_arrives` が書込なしと再試行を検査する。

## データの境界と残る条件

今回の実行で [交互起動試験](scripts/Test-GpuiAlternating.ps1) を通常版 C → GPUI D → C、D → C → D の順で実施した。各順序に別の20タブ設定を用意し、起動・通常終了ごとに別 UI の設定の SHA-256、左右のパスと順序、ロック、展開、グループ、選択中タブを照合した。GPUI は共有のお気に入りを変更せず、共有原本にある WPF の常駐設定は true のままで、両 UI とも終了した。

`scripts/Test-Interop.ps1 -NoBuild -CurrentWpf` は検証コピーの WPF と egui の間で28項目に合格。相互読取、SQLite のテーブル定義、競合、ロック後の再開、古い書き手の拒否を含む。この試験は GPUI による実 DB の更新や WPF との直接往復を保証しない。

| 経路 | 判定 | 意味 |
| --- | --- | --- |
| egui → GPUI → egui、WPF → GPUI → WPF | 部分対応 | GPUI 専用設定が空のとき、同じディレクトリに置いた `window_settings.json` と `favorites.json` のコピーを取り込む。元の共有 JSON と専用 JSON は別ファイル。再起動後の左右タブ、選択、ロック、グループ、日本語タグは `wpf_virtual_tabs_round_trip_both_panes_without_the_tag_database`、配色・座標・お気に入りは `imported_colors_coordinates_and_virtual_favorites_survive_first_save`。元のファイル内容の保護と、元アプリに編集が反映されることは区別する。後者は提供していない |
| GPUI → egui → GPUI | 仕様差として許容可能な範囲は独立試用のみ | egui は `gpui-session-v1.json` を読み書きしない。GPUI の専用設定がある限り共有設定の変更で置換しない。異なる UI の交互起動で最新の変更を相互反映する運用には対応しない |
| 列・背景・セッション | 部分対応 | 初回は共有の `DetailsColumns`、配置、テーマ、背景、言語等を読み、以後はペイン別 `GPUIColumns` と `TabView` で列・ソート・絞り込み等を保存する。egui の補足セッションやフォルダー別列幅 DB の全面移行は対象外。Rust 常駐を再導入していない |
| 通常モードのタグ | 修正済み・追加検証が必要 | 明示的な隔離先の静止した `data.db` コピーから共有タグだけを読む。SQLite v1 の版・所有者を確認し、未完了の WAL やジャーナルを拒否。専用 JSON に割り当てを保存し、個人用割り当てのパスを取り込まない。既存プロファイルや実 DB を使った比較は行わない |
| 検証専用 DB の更新 | GPUI 日常利用では対応不要 | 明示的に有効化した `gpui-test-data.db` と検証用セッション専用。古い JSON、DB の変更、非公開所有者、ハードリンク、ロールバックを検査する。SQLite 確定後に JSON 置換だけに失敗した場合の二ファイル同時復旧は未対応 |
| 強制終了・電源断 | 実環境確認待ち | `interop/file.rs` で一時ファイルを同期後に置換。前回保存後の未確定の編集までは永続化しない。強制終了、電源断、容量不足、書込制限、異なる権限での再開を一律に合格扱いしない |

## 2027-01-03 の追加検証

[GPUI の保存試験](../../src/gpui/profile.rs)で次の2件に合格した。どちらも専用の一時フォルダーを使用した。

- `interrupted_writer_preserves_previous_session_and_allows_retry` は別プロセスで保存の排他を取り、原本の再読込後、一時ファイルを作る前に通常の終了処理を通さず終了する。親プロセスで前回の保存内容がバイト単位で一致し、タグタブと未知のプロパティを残して再保存できた。
- `denied_session_replacement_preserves_bytes_and_retry_base` は Windows の共有モードで原本の読み取りを許可し、置換を拒否する。エラーを呼び出し元に返し、一時ファイルを残さず、原本とメモリ上の比較基準を保持した。制限解除後は同じセッションから再保存できた。

一時ファイル書き込み中や置換中の強制終了、電源断、容量不足、権限の異なるアカウントでの再開は未検証。

## 検証手順

通常の検証はテストごとに一時ディレクトリを作り、`FAST_EXPLORER_GPUI_TEST_TAG_WRITES` は無効にする。DB 検証コードはその場で作ったフィクスチャーだけを扱う。検証窓の試験ではアプリ内の操作とテスト窓への終了要求を使用する。

以下の保存試験では実ファイルの操作を伴う `tag_actions` を除外する。別途実行する場合は、テストが作成した一時ファイルの完全削除や実際のごみ箱への移動・復元を含む点に注意する。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = (New-Item -ItemType Directory -Path ("target/test-storage-" + [guid]::NewGuid())).FullName
$env:FAST_EXPLORER_GPUI_TEST_TAG_WRITES = '0'
$env:RUST_MIN_STACK = '12582912'
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- gui::profile:: --test-threads=1
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- gui::profile::window_test:: --ignored --skip tag_actions --test-threads=1
```
