# WPF の修正履歴から見た再発リスク

**分割ペインで F5 後に選択が消える問題を Rust 版で確認した。** WPF の `540f682` が追加した選択復元の回帰条件に該当する。ファイル操作では、確認待ちの編集、上書き直前の内容変更、退避時の応答消失が優先的な確認対象になる。これらのデータ消失は今回の実画面では確認していない。

## 対象と方法

WPF `a6c7cf7` に至る非マージコミット1,027件について、件名と [抽出分類](measurements/wpf-history.csv) を突き合わせた。[抽出スクリプト](scripts/inventory.cjs) の語句に一致したのは612件。分類は重複し、同じ不具合の再修正、テスト追加、機能追加も含む。件数は不具合の総数を表さない。

過去の実装差分と当時の試験を調べ、影響の大きい操作、再発が疑われる条件、異なる実装で防止している例を30件に絞った。うち29件は件名の語句に一致。残る `11b0320` は件名の再起動と分割の記述から拾い、`RestoredStartupChecks.CheckSplitReopen` も照合した。二重実行は件名だけでは見つけにくいため、変更行の二重処理やキーリピートの抑止も追った。個々の変更は WPF リポジトリの `git show <短縮ハッシュ>` で再確認できる。

現行の WPF ソースと Rust `8a91342`、[Rust の試験結果](measurements/results.txt)、[実画面の記録](mouse-operations.md#併用操作での実画面記録) を比較した。旧 DataGrid の修正は当時の操作条件を手掛かりにし、現在既定の FastDataGrid との違いを分けた。過去版の実行や実データの破壊を伴う試験は行っていない。

| 再発に関する判定 | 件数 | 判定範囲 |
|---|---:|---|
| 実画面で再発 | 1 | 過去に保護した操作で同じ種類の結果を観測 |
| 回帰試験で防止 | 10 | 記載した具体的な入力・データ条件で保護を確認 |
| 静的な懸念 | 6 | 保護条件または照合範囲が異なる。失敗や実害の再現は未確認 |
| 条件未確認 | 12 | 周辺の試験や実装はあっても元の条件すべてを再現できていない |
| 対応経路なし | 1 | 過去の対策に相当する入口を現行ソースから特定できず |

この分類は履歴の逆引き用で、[機能差分一覧](feature-comparison.md) の移植判定とは別に扱う。ID は確認対象の機能を示し、履歴の30件を分母に追加しない。表の WPF 行番号は現行ファイル、Rust のファイルは `src/` 以下。試験名は実行ログで成功を照合できた38種類を記載し、何を検証できていないかを併記した。

## 実画面で再発した操作

WPF の `Tests/TabDisplayRegression/FastDataGridSplitPaneChecks.cs:147–163` は右で F5 を押し、選択集合と主行、縦横位置、左ペインが不変であることを検査する。今回の実画面は左で Sample2.txt を選択し、Shift＋↓ で Sample10.txt を加え、F5 を1回押した。両版とも更新前は2件、合計43.0 B。更新後は WPF だけが2件を保持した。選択状態とスクロール位置の両方が失われたとまでは確認していない。

| 画面 | F5 前 | F5 後 |
|---|---|---|
| WPF | [2件](screenshots/w-before-f5.jpg) | [2件を保持](screenshots/w-after-f5.jpg) |
| Rust | [2件](screenshots/r-before-f5.jpg) | [選択解除](screenshots/r-after-f5.jpg) |

## 一覧・操作性と非同期通知

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `540f682` 詳細の再読込で選択やスクロール位置が消える。FastDataGridTrial.Refresh が項目の識別子、主行、縦横位置を退避し、次の入力や移動がなければ復帰 | **07-04**<br>ExplorerPage.FastDataGrid.Refresh.cs:22 | app.rs:947,1215 で通常の Refresh は選択を消去。再照合して復帰する処理は別経路 | **実画面で再発**。分割左で2件が0件に。WPFは2件を保持。右側・後続入力・縦横位置は追加確認が必要 |
| `6e8cf80` 移動先の列挙開始から表示確定までの変更が監視から漏れる。PendingDirectoryWatch で通知を保留し、移動失敗なら元の監視を残す | **07-13・06-16**<br>ExplorerViewModel.PendingDirectoryWatch.cs:15,44 | app.rs:1044,1196 で列挙の前に監視を開始し成功時に採用 | **回帰試験で防止**。列挙直後のファイル追加と古い読込の破棄を確認。監視自体のエラー時は別条件<br>`changes_between_enumeration_and_publication_reach_the_new_tab`<br>`stale_loading_or_failed_navigation_keeps_the_previous_subscription` |
| `8c775ac` ネットワーク探索中の戻るが元の履歴まで動かす。ExplorerViewModel.Navigation でそのタブの未確定の待機だけを取り消す | **07-14・15-14**<br>ExplorerViewModel.Navigation.cs:35 | view/toolbar.rs:18 で履歴の有無により有効化。app.rs:985 ではサーバー接続待ちを別管理 | **静的な懸念**。時間切れ試験は通過。先頭履歴から戻る操作で待機のみを中止できるか未確認<br>`waiting_device_expires_and_ignores_late_results_without_touching_other_tabs` |
| `2eb4ae4` 詳細で横送り後の操作や先頭文字検索に問題。FastDataGrid.TypeAhead などで入力先を詳細へ戻し、名前の可視順を使用 | **04-14・05-16**<br>ExplorerPage.xaml:62、ExplorerPage.FastDataGrid.TypeAhead.cs:36 | view.rs:2213 で横位置を反映。app.rs:2002 で最新の文字検索結果だけを採用 | **回帰試験で防止**。横送り後の選択と可視名の巡回。右クリック範囲は04-07で別判定<br>`horizontal_scroll_preserves_selection_and_moves_name_hit_area`<br>`prefix_uses_only_visible_names_in_display_order_and_wraps` |
| `a5394c0` 縦タブを閉じると一時的に先頭へ飛ぶ。SideTabStrip.Groups でグループ再構築による仮想パネルのリセットを回避 | **08-17**<br>SideTabStrip.xaml.cs:397 | view/tabs.rs:269 で縦位置を引き継ぐ。app.rs:3337 で削除後の選択先を決める | **条件未確認**。矢印と折りたたみは合格。閉じるボタンの押下から再描画まで位置が振れないことは未検証<br>`vertical_arrows_focus_headers_skip_collapsed_members_and_keep_scroll` |

## フォーカス制御とイベントの二重実行防止

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `fd5f9b2` Enter 移動で表示先の行が揃う前にフォーカスが動く。NavigationSnapshotChecks で読込中の元選択を検査 | **07-13・05-08**<br>ExplorerPage.FastDataGrid.cs:418、ExplorerViewModel.cs:781 | app/rename_follow.rs:229 で対象タブの先頭選択を予約し、app.rs:1231 で結果到着後に適用 | **条件未確認**。改名直後は先頭選択を確認。通常移動で遅い読込を挟んだ時の元選択とフォーカスは未照合<br>`second_enter_after_commit_opens_only_the_renamed_folder_and_selects_its_first_row` |
| `ce6df88` 編集中に Escape がナビゲーションにも届く。NavigationPaneOverlay で改名を先に扱い、変換中は入力欄に委ねる | **06-08・06-10**<br>ExplorerPage.FastDataGrid.Rename.cs:153 | view.rs:337 で IME と同一フレームの確定・取消を抑止し、変換中以外は編集を閉じる | **条件未確認**。合成入力は合格。実 IME とナビの展開中に Escape を押し続けた場合は未確認<br>`rename_ime_consumes_confirmation_and_preserves_focus_until_escape`<br>`ime_commit_and_cancel_do_not_finish_rename_at_different_scales` |
| `2af06e6` 監視の再読込で改名途中の入力が元名に戻る。ExplorerViewModel は編集終了まで更新通知を保留 | **06-16**<br>ExplorerViewModel.cs:1268,3243,3295 | app/watch.rs:303,407 で編集・処理中の置換を避ける | **条件未確認**。別項目の追加で選択が変わらないことと、改名の入力文字列が消えないことは別条件<br>`selection_follows_unchanged_names_and_never_includes_new_entries` |
| `2d5e2dc` ダブルクリックの二打目で改名候補が再登録される。ExplorerPage が直前候補を消費し行とセルの二重処理を防ぐ | **04-08・06-02**<br>ExplorerPage.FastDataGrid.cs:43 | app.rs:2399 で連打と再クリック改名を分岐。app/rename_delay.rs:80 で対象を再検証 | **条件未確認**。同じ位置のクリック判定と入力による予約取消を確認。関連付け先アプリの起動回数は未検証<br>`row_click_uses_current_name_boundary_and_rejects_unrelated_clicks`<br>`delayed_rename_is_cancelled_by_input_pane_switch_or_new_listing` |
| `4cfccc7` 改名確定 Enter のリピートと意図した次の Enter が衝突。旧 GridRename は同じ行の処理完了を待ち、押し続けを抑止 | **06-14**<br>ExplorerPage.FastDataGrid.cs:418、ExplorerPage.GridRename.cs:21 | app/rename_follow.rs:172,201 が予約を1件に保ちタブ、操作対象、結果を再検査 | **回帰試験で防止**。競合中や選択変更後に開かない。WPF既定の詳細は改名保留中の Enter を抑止するため受付時点に差<br>`queued_enter_cannot_open_a_conflict_or_outlive_focus_and_selection_changes`<br>`second_enter_after_commit_opens_only_the_renamed_folder_and_selects_its_first_row` |
| `2197a2c` 詳細のイベント処理と共有 Behavior が両方ドラッグを開始。入口を一本化し押下時の対象を使用 | **11-07・11-13**<br>Views/Pages/ExplorerPage.FastDataGrid.DragDrop.cs:100 | view/file_drag.rs:131,239 で押下行を保存し、外部準備中の要求を重ねない | **条件未確認**。選択・準備取消は合格。実際の OLE 開始回数と他アプリの処理回数は未測定<br>`file_drag_uses_the_pressed_row_or_the_full_selection_and_honors_ctrl`<br>`outbound_drag_cancels_when_returning_or_releasing_before_shell_is_ready` |

## データ消失防止と競合処理

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `669aba1` 新規作成の確認後に同名の保存があると内容が消える。FileTransfer.CreateNewFile を排他作成に変更 | **10-06**<br>FileTransfer.cs:33 | shell.rs:166 で create_new、衝突したら別候補 | **回帰試験で防止**。同時作成で名前が分かれ既存項目を保持。生成名の言語差は残る<br>`new_items_do_not_replace_files_or_directories`<br>`concurrent_creates_get_distinct_names` |
| `b273e15` 作業領域でコピー中に作られた宛先を無断で上書き。DataSafetyChecks で作業中に別の内容を作り検査 | **10-01**<br>Services/FileTransfer.cs:223 | journal/copies.rs:352 で上書き禁止の移動を行い、衝突時は別名を試す | **回帰試験で防止**。再試行中に現れた同名ファイルは保持。WPFは失敗、Rustは別名を試す。Shell経由の一連の確認は未実施<br>`retry_publish_respects_new_collision` |
| `55eb6d2` 上書き確認の間に同じファイルが編集される。FileVersion で本体のハッシュまで比較し結合直前に再検査 | **10-14・10-15**<br>FileVersion.cs:29、TransferSource.cs:23 | transfer.rs:150,163 は競合行の識別子・長さ・時刻・属性等を照合。非競合行は経路だけ保持する場合がある | **静的な懸念**。試験は長さの異なる書換え。長さと時刻を保つ編集、非競合行の入替え、一括照合後の再保存は未証明<br>`cannot_replace_changed_file_and_skip_does_not_wait` |
| `b7cb1dd` コピー・ZIP展開の確定直前に保存された変更を消す。FilePublication で対象の版を照合し、初めての出力は上書き不可にする | **13-14・13-15**<br>FilePublication.cs:42 | journal/publication.rs:32 が開いた実体を比較。archive/overwrite.rs:328 で後続失敗時の復旧を管理 | **静的な懸念**。後発の新規保存を残す復旧は試験あり。同じ識別情報のまま変わった内容の検出は保証外<br>`a_late_collision_rolls_back_replacements_and_new_tree_but_not_the_new_save` |
| `b9b4db2` SMBで退避の改名に成功しても応答だけ失われる。FilePublication が両方の名前と元の実体を調べて復旧 | **13-15・10-15**<br>FilePublication.cs:83–129 | journal/publication.rs:47 は退避の改名が成功を返した後で Backup を組み立てる。通常の置換コピーはShellに委譲 | **静的な懸念**。退避成功後の保存競合は合格。退避自体の応答が欠落した際の再照合は未確認。実共有への接続なし<br>`a_racing_save_blocks_restoration_and_the_error_names_the_preserved_backup` |
| `6614e68` UndoやRedoで上位フォルダーが差し替わり別の経路へ移動・削除。FileLocation の現在性を操作前に検査 | **10-22・10-10**<br>FileLocation.cs:36 | journal/parents.rs:192,223 で履歴に保存した親を照合し操作中はハンドルで保持 | **回帰試験で防止**。以前の親名に戻してもすり替わった祖先を拒否。外部Shellの操作全体には拡張しない<br>`undo_rejects_a_recreated_ancestor_even_when_the_original_parent_is_back`<br>`redo_rejects_replaced_destination_but_allows_unrelated_siblings` |
| `83af065` コピーの取消時、後から増えた子や名前付きストリームを巻き込む。CopyDeletionLease で検証対象を開いたまま保持 | **10-21・10-22**<br>Models/CopyOperation.cs:155 | journal/copies.rs:75,119 で記録した木と削除候補を比較 | **回帰試験で防止**。追加した子、ファイルとフォルダーの追加ストリームを保持。大量コピーが履歴上限を超える場合は別<br>`added_children_and_streams_are_never_removed` |

## ごみ箱・タグ・転送の整合性

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `49e2b80` ごみ箱に復元を依頼しただけで成功と扱う。RecycleBinService は元実体と復元先を照合し無関係な同名保存を除外 | **10-11**<br>RecycleBinService.cs:1061 | journal/recycled.rs:104,126 で戻し先と実体を再確認 | **回帰試験で防止**。照合と再試行の検査。実ごみ箱の往復試験は除外<br>`restore_checks_hidden_extensions_and_rejects_an_unrelated_destination`<br>`late_restore_accepts_only_the_original_and_never_repeats_the_operation` |
| `5f455d2` ごみ箱で元のパスを直接削除すると新しい同名項目が危険。Shell項目の識別子を渡し対象世代を固定 | **10-12・05-01**<br>ViewModels/Pages/ExplorerViewModel.RecycleBin.cs:53 | shell/recycle.rs:417 で全件の識別子を再照合しPIDLから作ったShell項目を処理 | **回帰試験で防止**。誤った世代は一括で拒否。部分実行の仕様差あり。実際の削除は未実施<br>`both_delete_keys_require_confirmation_and_never_open_the_original_path`<br>`all_commands_match_every_identifier_or_reject_the_whole_request` |
| `1be8932` 復元後の再削除や再試行で別実体を消す。DeleteOperation が確認した復元先と親の識別を次の処理へ渡す | **10-09・10-11**<br>DeleteOperation.cs:67,100 | journal/recycled.rs:287,314 で再削除前に現在の実体を検査 | **回帰試験で防止**。同名かつ同じ内容の別実体でも停止。実ごみ箱に対する部分成功は除外<br>`restore_conflicts_and_replaced_files_block_recycling` |
| `78179b4` 移動先にタグが引き継がれない。FileSystemService からタグのパス更新を呼び、TagAssignmentsRepository の更新も修正 | **17-13**<br>TagAssignmentsRepository.cs:216 | tags.rs:314、tags/sqlite.rs:229 で共有タグを移し割当日時を再作成 | **静的な懸念**。共有割当の移動・Undo・Redoは合格。所有者付き割当と元日時の保持、DB更新のみが失敗した場合は別<br>`assignment_changes_are_atomic_and_follow_move_undo_redo` |
| `91f8d3f` 競合確認を閉じる行為がスキップと混同される。OverwriteConfirmation は明示的な拒否と操作の中止を区別 | **10-16・10-24**<br>ConflictListView.xaml.cs:111 | transfer.rs:160,367 でスキップは個別に除き、画面を閉じると続行指示を消して中止 | **条件未確認**。スキップ単体は検査済み。比較中のキャンセル、実転送開始後のShell側の中断と部分結果までは未確認<br>`cannot_replace_changed_file_and_skip_does_not_wait` |

## 設定・セッションの保存と復元

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `fb077ff` 複数窓が同じ設定へ書く。SharedPersistence は読込と公開を排他化し、窓配置だけの変更とタブだけの変更を併合 | **23-03・23-18**<br>SharedPersistence.cs:158 | interop/mod.rs:149 がセッション全体の基準値を比較し、他窓で変更済みなら自分の保存を拒否 | **静的な懸念**。先行値の上書きは防止。別窓の配置だけが変わった場合にも今回のタブ変更を失う可能性<br>`stale_session_does_not_overwrite_split_or_unknown_fields` |
| `11b0320` 右のタブを隠したまま終了し、再起動後に分割すると一覧が空。ExplorerPageViewModel が選択変更なしでも初回読込を実行 | **09-02・23-14**<br>ExplorerPageViewModel.cs:423 | desktop.rs:163 が右を再表示し、同:37 と app.rs:1839 が描画時に遅延読込を開始 | **条件未確認**。復元データ保持と遅延読込は個別に検証。非表示保存から再分割までの右一覧の中身は未照合<br>`unsupported_path_does_not_shift_metadata_or_discard_hidden_right`<br>`restored_tabs_load_only_the_active_folder` |
| `71cde32` 復元済みダウンロードで初回の公開が細切れになる。NavigationSnapshotChecks が全行の Reset 1回を検査 | **03-14・09-13**<br>ExplorerViewModel.cs:954 | app.rs:1054,1105 でワーカーが日付グループを作り、同:1205 で一覧を受け取る | **条件未確認**。初期順と保存順の扱いは検証。復元直後に中間表示がないことは実画面未確認<br>`downloads_initial_order_does_not_override_refresh_or_saved_sort` |
| `0425923` Store更新後に複数窓を再開するため、StoreRestartSession が窓別の識別票と設定・常駐状態を保持 | **24-15・24-17**<br>StoreRestartSession.cs:46 | main.rs:67、window_transfer.rs:75 の言語変更再起動には受渡しあり。更新時の窓別登録を確認できず | **対応経路なし**。試験は通常の再起動用のデータ受渡し。Store更新からの復旧を検証するものではない。実際の更新は未実施<br>`restart_preserves_both_panes_window_and_save_role` |

## UI停止・クラッシュの防止

| WPF 履歴と当時の修正 | 現行 WPF と監査 ID | 現行 Rust の経路 | 再発判定と試験の範囲 |
|---|---|---|---|
| `ff7f30d` 大量削除時のUI停止。DeleteTarget の識別取得とごみ箱処理をワーカーへ移し変更通知をまとめる | **10-08・10-09**<br>ViewModels/Pages/ExplorerViewModel.cs:3888 | app/recycle.rs:51 が対象パス収集・実体の確認をワーカーへ渡し、確認対象も照合 | **条件未確認**。遅い返答の拒否は合格。大量の選択、深い階層、Shell待機中のUI応答は未計測<br>`recycle_confirmation_ignores_late_and_unrelated_events` |
| `ff985a1` 旧詳細のF2で停止。XAMLの編集行を DockPanel に変更し、列幅を監視する編集欄の最大幅更新を削除 | **06-01・06-17**<br>ExplorerPage.FastDataGrid.cs:409、ExplorerPage.FastDataGrid.Rename.cs:128 | view.rs:1048,2439 が名前セルの幅で一行編集を描く。WPFと同じ列幅監視はない | **条件未確認**。Sample2.txt のF2は実画面で開始。極端に長い名前と幅変更を重ねた停止の有無までは未検証<br>`rename_preserves_filename_pixels` |
| `2160bd0` 右クリックのプロパティ表示でクラッシュ。FilesContextMenu.Properties はコマンド後も使われる COM ラッパーの解放をランタイムに移す | **12-08**<br>FilesContextMenuWrapper.Properties.cs:14 | app.rs:3550 で単独は独自プロパティを表示し、複数は shell/menu.rs:64 の SHMultiFileProperties を利用 | **条件未確認**。独自の属性変更試験は合格。Windowsプロパティを閉じるまでのShell側の寿命と再表示は実機で未確認<br>`edit_only_requested_attributes_and_reject_same_name_replacement` |

## 次に確認する条件

1. 10-14、10-15、13-14 の検証では専用の合成データを使い、確認中に非競合の移動元だけが別実体に置き換わる場合と、置換先が同じ長さ・時刻のまま編集される場合を分ける。実体が一致しなければ処理を止め、既存内容が保たれることを検査する。
2. 13-15 では退避要求が成功した直後に通信だけ切れた状態を模擬し、元ファイル・退避名の検出、後発の保存内容の保持、回復先の通知を照合する。
3. 07-04 では左右を交換し、一覧の途中まで縦横にスクロールした場合、読込中に別の行を選んだ場合、F5 を連続して押した場合を分ける。新しい入力があった場合は古い選択で上書きしない。
4. 23-18 と 09-02 では隔離設定で別窓の配置とタブを別々に変更し、両方の変更を確認する。次に右ペインを隠して再起動し、同じタブのまま分割に戻して一覧の中身を照合する。
