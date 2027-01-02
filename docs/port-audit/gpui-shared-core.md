# ファイル操作の共通化と安全性の再点検

比較元は GPUI ブランチの `7b33214`。ここでいう通常版は同じツリーからビルドする egui 版。main への反映状況とは区別する。

## 処理の流れ

以前は `transfer/roots.rs` がドライブ文字・UNC のサーバーと共有名の比較を提供し、通常版の `transfer/paste.rs` と GPUI 版の `gpui/operations/transfer.rs` が各々、同じ親の除外、移動件数の計算、混在時の実行判定を行っていた。外部入力のパス検査にも差があった。結合の探索やファイル操作履歴の大部分は元から共通だった。

変更後の処理は次の順に進む。パスはすべて `src/` 以下。

1. 各 UI がドロップ先、修飾キー、OLE の許可効果、貼り付け・仕分け等の操作を読み取る。`file_drop/paths.rs` で外部パスの形式、同一の親、自分自身や配下を確認する。非 ASCII 文字の大文字小文字は Windows の序数比較を使う。ここでネットワークやファイルの問い合わせは行わない。
2. 両 UI のワーカーが `transfer/routing.rs` の `Mode::plan` と `Mode::moves` を使う。コピー指定はすべてコピー。自動判定では同じ親への移動を除き、同じドライブまたは同一 UNC 共有だけ移動し、他はコピーする。入力順は保ち、実際に移動する項目だけを追跡する。明示的な仕分け等の移動は自動判定と区別する。
3. `journal/parents.rs` の `TransferSource` と `DropLocation` で転送元・転送先の実体を確認する。新たに通常の貼り付けでも転送先と祖先の識別情報を取得し、実行前に照合し直す。確認待ちの間はロックを持たず、実行中に親を保護する。自動移動で実体が同一の親や別ボリュームだった場合、確認内容を変更せず中止する。通常版は単独移動でも転送先の探索前に元の識別情報を取得する。通常版の確認不要な単独コピーは元の照合を必要時に行う従来の方式を維持する。
4. 既存の `transfer/merge.rs` が結合の探索と再検証を担う。GPUI は同じソースを取り込む。上書きの比較・保護には `journal/publication/transfer.rs` を使う。結果の表示・再試行管理は各 UI が行い、元に戻す・やり直しには成功が確認できた履歴だけを渡す。

## 削除と復元の再点検

通常版の `app/recycle.rs`・`app/permanent.rs` と GPUI の `gpui/operations.rs` から、既存の `journal::prepare_recycle`、`journal::permanent::Plan` に到達する。確認時の選択と実体の再照合、ごみ箱からの復元先の競合、履歴の再検証は共通側に残す。完全削除に取り消し履歴は付けない。既存のごみ箱の中身や利用者のファイルはこの再点検の対象外。

## 重複の削減と残る差

- ごみ箱は通常版の比較キー、安定した同名順、6列の昇降順、行番号と項目の対応を [recycle_order.rs](../../src/recycle_order.rs) に移した。通常版の `view/recycle/sort.rs` と GPUI の `gpui/special.rs` が共用する。並べ替え後も選択と基点をスナップショット上の項目に対応させる。仮想行のメニューと確認画面は各 UI が所有する。通常版の列定義・旧ソート・共通ソートの3ファイルで追加365行・削除318行（テスト込み）。
- 7b33214 から 0271662 までの src 全体は29ファイル、1,737行追加・543行削除。安全性、仮想一覧、試験、整形を含むため純減ではない。重複削減の評価は規則を実装する箇所の数で行った。

- ルート別の振り分けと混在時の移動判定を各 2 実装から各 1 実装に集約。外部パス形式の検査を GPUI 専用モジュールから移し、祖先比較の別実装を削除した。
- 振り分け共通化の差分は対象 10 ファイルの合計で 6,233 行から 6,325 行（225 行追加、133 行削除）。新規の `transfer/routing.rs`、共通テスト、コメントを含む。集計対象は `file_drop.rs`、`file_drop/paths.rs`、`gpui/dnd.rs`、`gpui/operations.rs`、`gpui/operations/transfer.rs`、`transfer.rs`、`transfer/paste.rs`、`transfer/review/dialog.rs`、`transfer/routing.rs`、`transfer/source_tests.rs`。後続の実体照合強化はこの集計から除外した。
- 外部 OLE の希望効果と既定操作には差が残る。GPUI の外部受け入れでは既定でコピーを優先する。通常版は送信側の指定を考慮する。移動を引き受ける経路では `shell::drop_data::own_move` を使い、送信側との二重削除を防ぐ。送信側は返された効果だけを理由に元ファイルを削除しない。
- ダイアログ、進捗の通知、完了済み項目の管理、キャンセル後の表示は UI 別。GPUI のフォルダー結合には複数ルートの同時確認に制約があり、すべての部分失敗処理を一本化したわけではない。

## 回帰テストと保守

UI の型は転送計画に渡さない。通常版は `Routing::new` が元フォルダーと切り取り世代を保持し、GPUI は `Mode::route` が操作の由来を渡す。両者の `Request::ByRoot` が同じ計画を通る。UI ごとに必要な記録だけをコールバックに渡すため、計画用の全パス複製は不要。確認画面の表示中にファイルを開いたままにせず、転送を実行するワーカーで再照合する。

列挙・自然順・絞り込み・監視や Shell、書庫の低層処理、履歴の実体検証は既存の共通コードを使う。リネーム時の入力、タブ移動、設定の所有者、タグの書き戻し、OneDrive 状態の表示、進捗・中止後の案内は各 UI の状態に依存する。次の優先は、結合全体の成功・失敗と再試行対象、外部ドロップの受領結果を UI から独立して検査できる形にすること。

| 検証対象 | テスト名 |
|---|---|
| ローカル、別ドライブ、別 UNC 共有、入力順反転、明示操作 | `routing_compares_each_share_and_disk_in_both_orders` |
| 相対パス、デバイス名、ストリーム、長いパス、祖先の別表記 | `both_frontends_reject_unsafe_drop_paths_and_ancestor_aliases` |
| 同じ親・配下、ボリューム不一致の模擬 | `physical_target_cannot_turn_an_implicit_move_into_cross_volume_deletion` |
| 通常版で単独移動の元または先を同名で作り直した場合 | `a_single_move_preserves_new_occupants_of_the_source_or_destination` |
| GPUI で競合した項目をスキップし、残りの転送先を入れ替えた場合 | `clipboard_copy_rejects_recreated_destination_after_conflict_skip` |
| ごみ箱への移動前の実体確認、復元先の再確認 | `changed_item_or_ancestor_stops_the_whole_request_before_shell_access`、`undo_rechecks_stored_identity_and_conflict_after_enumeration` |

今後は共通の判定表を先に変更し、両方のワーカーでも同じ結果になることを検証する。混在・部分失敗時は元と先の内容、再試行対象、履歴の三つを確認する。新しい実体確認は転送ワーカー内で行い、起動時や一覧描画時には追加していない。深い階層や低速な共有での追加照会コストは別途実測が必要。文字列と識別情報のテストだけでは、実 UNC、マウント先の切り替え、外部アプリとの OLE の往復や権限差は確認できない。
