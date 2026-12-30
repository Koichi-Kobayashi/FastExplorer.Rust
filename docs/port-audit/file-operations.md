# ファイル操作、転送、書庫の安全性

[監査台帳](catalog/operations.psv) の10・11・13系を補う。WPFの基準は `../FastExplorer/FastExplorer/`、Rustは `src/`。現行コードと試験内容を突合し、一部を合成ファイルで検証した。10-14・13-14の番号付き手順は実アプリ向けの追加試験案である。既存データの変更、実ごみ箱の操作、外部アプリとの送受信、実ネットワーク共有の操作を根拠にしていない。

## 優先して検証すべき2件

|ID|確認できた違い|影響と判断|
|---|---|---|
|10-14|競合確認の間、同じ要求に含まれる非競合の転送元を実体識別子で保持しない経路がある|本人が選択していない別ファイルを移動し得る。確認画面の待ち時間全体が対象となるためP0|
|13-14|書庫展開の上書き確認後に元ファイルの内容を比較しない|同じ実体で長さ、時刻等を維持した変更があっても置換が成立し得る。成功後は退避を破棄するためP0|

いずれも保護の差はソース上で確認できる。実データの消失を観測したという判定ではない。通常ファイルの上書きはShell側の再確認にも依存するため10-15で分けた。独自履歴の内容保護と、最初の移動・置換時の同意の有効性も別々に判定した。

### 合成ファイルで確認した範囲

[独立プローブ](scripts/Probe-FileVersion.ps1) をWindowsのPowerShell 7.6.9で実行し、終了コードは0だった。比較対象は実際に作成したファイルから `GetFileInformationByHandle` で取得した値と、本体のみのWPF相当の内容ハッシュ。対象アプリの製品コードは呼び出さず、競合を分類する処理と比較条件をプローブ内で再現した。テストのたびにローカル一時領域へ `FastExplorerAudit-` で始まる専用ディレクトリを新しく作り、合成ファイルを残す。既存ファイルの変更や削除は行わない。

[再実行時の出力](measurements/file-version-probe.jsonl) でも前提2件と対照を確認。実転送と書庫の公開は実行していない。

```powershell
pwsh -NoProfile -File .\docs\port-audit\scripts\Probe-FileVersion.ps1
```

|ケース|実測値|ここから言えること|
|---|---|---|
|10-14|競合1件。非競合のBはパス一致・実体ID不一致。退避した元ファイルのIDは一致|確認中の同名差し替えで、非競合パスの現在の指す先が変わる。実際のShell移動とその後の履歴は未実施|
|13-14|`version-one` を `version-two` に変更して更新日時を復元。6項目の差は0、本体ハッシュは不一致|同じファイルに対する等長の編集を6項目だけでは区別できなかった。アプリでの置換承認・出力確定や名前付きストリームの実験は未実施|
|対照|同じファイルの更新日時を5分ずらすと `modified` のみ不一致|比較処理が時刻差を見分けられることを確認|

実行時の標準出力は次のとおり。

```jsonl
{"case":"10-14","conflicts":1,"samePathInNormalBatch":true,"sameFileId":false,"originalStillPresent":true,"transferred":false}
{"case":"13-14","fields":["volume","file","created","size","modified","attrs"],"differingFields":[],"sameFileId":true,"sameContentHash":false,"published":false}
{"case":"control","differingFields":["modified"]}
```

実画面での別試験では、スマート展開で既存の合成ファイル `品質.txt` と競合させた。WPFは「はい」「いいえ」、Rustは「キャンセル」「連番」「上書き」の3択を提示し、両方で中止を確認した。これで確認できるのは確認画面と中止経路までで、上書きの安全性は別途検証が必要である。

### 10-14　同じ要求に競合と非競合が混在する場合

1. 隔離した同一ドライブ上の転送元にAとB、転送先にはAだけを作る。両方を移動し、Aの競合画面を待つ。
2. 元のBを別名へ移し、元の名前に別内容のBを作る。Aはスキップして続行する。
3. 期待する保護は、新しいBを移動せず変更を通知すること。元・先・アプリ履歴の3か所を比較する。試験には破棄できるデータだけを使う。

WPFの `Services/TransferSource.cs:8,23` は親と転送元を捕捉し、`ViewModels/Pages/ExplorerViewModel.cs:3590` と `ExplorerPageViewModel.cs:2468` で元の実体か照合する。比較対象は `Tests/FileOperationsRegression/PendingDropSafetyChecks.cs:47 CheckPendingDropTargets`。

Rustの `transfer.rs:84 prepare` は通常の非競合項目をパスで保持する。`transfer.rs:150–178 batches` は結合計画を検証したうえで競合行にだけ比較情報を再取得する。Bは通常リストへ入り、`transfer/merge.rs:289` で履歴用の版を得ても確認前のBとは比較できない。`shell.rs:720` の移動に最初のBの識別情報が渡らない。対策は全転送元と親を待機前に捕捉し、各操作を実行する直前まで同じ対象に限定すること。貼り付けとドロップ双方で検証する。

### 13-14　同意後、同じファイルの内容だけが変わる場合

1. 検証専用フォルダーに上書き対象を用意し、同名が入った小さなZIPを直接展開して上書き確認を待つ。
2. 元のファイルを同じサイズの異なる内容で更新し、更新日時と属性を戻す。別ケースでは名前付きストリームだけを変更する。
3. 同意後に置換を拒否し編集内容を残せるか、失敗通知と退避ファイルの扱いを調べる。ファイルの削除・再作成では識別子も変わるため別条件になる。

WPFの `ShellContextMenu/FilesContextMenuWrapper.cs:2297–2332` から `Services/FileVersion.cs:29 MatchesOpenFile` と `FileContentHash.cs:17` に至る経路では本体と名前付きストリームを比較する。Rustの `archive/overwrite.rs:275,328` と `journal/publication.rs:32 replace_confirmed` は開いたハンドルの状態を比較するが、`journal.rs:30 Version` の項目はボリューム、ID、作成時刻、サイズ、更新時刻、属性。これらが同じままの編集を区別できない。公開失敗時の復旧処理は、古い同意のまま成功した置換を救済しない。比較対象は `FinalPublicationSafetyChecks.cs:127 CheckZipOverwriteConsent` と同 `:161 CheckNewStreamDuringLease`。

## 競合ダイアログと結合

|検査点|WPF|Rust|
|---|---|---|
|対象の収集|探索の予算は512訪問、150ms未満。既知の未回答行を表示し、件数未確定時は追加競合の可能性を通知|通常の同名ファイルを収集。フォルダー結合探索も512訪問・150msの予算があり、超過や再解析ポイント等で独自の子別解決を行わずフォルダーをShellへ渡す|
|比較情報|最大4ワーカー、最大8件または16ms単位で画面更新。アイコンと詳細開閉、両パス、日時・サイズ|ワーカーで比較し行を仮想化。サイズ・日時、新しい側とホバー時のフルパスを表示。WPF同様のアイコンや詳細開閉なし|
|一括と個別|置換・スキップ・両方保持を全行に設定後、行ごとに変更可。未選択へ戻せる|同じ3択の一括ボタンと個別指定、全選択を解除するボタン|
|続行条件|行があり全行回答済み。スキップ以外は詳細の取得成功が必要。失敗した行もスキップ可|未回答またはスキップ以外の比較失敗・未取得なら進めない。確認後に比較値が変われば転送を止める|
|置換|内容を含む再検証と公開保護。承認していない後発の同名に勝手に置き換えない|比較済みの情報を一括照合してShellへ。再度の確認とエラー表示はOSに依存する。両方保持・新規コピーは別経路|
|両方保持|未使用名の予約と確定名の履歴化|自動改名を許し実際の名前を追跡。移動のUndo・Redoで既存項目を残す試験あり|
|結合の後処理|子ごとにリンク等を再検査し、空になった元だけを除去|独自結合は子・親の再検証と親の再作成時刻・継承権限の復元を扱う。Shellに委譲した場合に同じ保証があるかは未確認|

WPF `Services/TransferConflicts.cs:21,41,99–110` には32件に切った `Pending` もあるが、`Helpers/ConflictListView.xaml.cs:25` の入力は `KnownPending`。表示上限を32件とは判定していない。比較UIは同 `:60–97,111–167`、`ConflictListRow.cs:56`、`ConflictListView.xaml:61,74`。実行は `Services/FilePublication.cs:63`、`FileSystemService.cs:353,466`、`FileTransfer.cs:48,223`。Rustは `transfer.rs:42,141,150,181,239,282,381`、`transfer/merge.rs:55,126,234`、`journal/merged.rs:171`、`shell.rs:680,805`。

## 操作の単位、取り消し、失敗した時の残り方

|操作|保護と差分|追加で見る条件|
|---|---|---|
|新規作成・名前変更|新規は既存名を保護。Rustの新規フォルダー・テキストは日本語名固定で、作成後の変更を検出してUndoを拒否する。改名は衝突時に上書きしないが、事前に捕捉した元の実体を改名API呼出時に固定する保証に差|非日本語UI、ロック、改名中の同名差替え。10-04～07|
|新規コピー|Rustは作業場所で複製し上書き禁止で確定。後発の競合では連番へ進む。履歴作成とUndo時には内容の照合も行う|コピー結果の検証対象が1操作4,096項目か256MiBを超えると独自履歴を見送り得る。Shellの履歴とは別。10-01、10-21|
|複数転送|Rustは通常と両方保持、移動とコピーに分割し、エラー時に後続バッチを止める。完了通知分は履歴・タグ・確定名に反映。WPFは項目別に実行結果を持つ|Shell中止と検証中の中止、成功分の表示、失敗パスと理由、完了後の選択を検証。10-24～25|
|Undo・Redo|ともに最大50組。Rustは一部成功直後に成功分を反対側の履歴に移す。WPFは全件成功まで未完了分を元の履歴で再試行|履歴予約中の新規操作、戻し先が使用中の場合の次回対象。10-22～23|
|ごみ箱へ移動|Rustは確認IDと選択を固定してから対象を再検査し、成功を照合できたものを集約する。右クリックではメニュー表示から削除選択まで別途検証が必要|実ごみ箱の試験は `journal/recycled/live.rs:104,158,218` で通常実行から除外。10-08～09、12-07|
|Shift+Delete|確認後に対象実体を確認し履歴対象外。ごみ箱内での完全削除とは別経路|読取専用、同名差替え、ロック、親の変更。10-10|
|ごみ箱内の復元と削除|Rustは追加の復元確認を行い、削除要求内の識別子が1件でも失われると一括拒否。両版で全消去専用のアプリ命令は未検出|項目を全選択して削除する経路と専用コマンドは区別。10-11～13|

対応箇所はWPF `Services/FileSystemService.Rename.cs:97`、`FileTransferContext.cs:67`、`UndoRedoService.cs:33`、`Models/BatchOperation.cs:38`、Rust `journal/copies.rs:20,40,119,322`、`journal.rs:434,505`、`app/recycle.rs:107`、`journal/permanent.rs:133`、`shell/recycle.rs:417`。

## クリップボードとドラッグ

- **通常の切り取り**　両版ともファイル一覧と移動効果2を渡す。同じ親は除外し、同じルートなら移動、別ルートならコピー。Rustは同じクリップボード世代から移動が確定したものだけ除く。WPFの変更通知に対しRustは描画・復帰時の世代確認。効果3、短いデータ、旧マーカーのみのデータは判定が違う。11-01～06。
- **一覧・タブ**　Ctrl優先。別ルートへのShiftでWPFは移動を予告しても実際にはコピー、Rustは予告からコピー。タブは同一ルートの移動などに制限し、Alt・Ctrl+Shift等を拒否。WPFは祖先ID・追加権限等を確認するが、Rustの事前検査はパス比較が中心。タブ切替の待ち時間はWPFの700msに対しRustは600ms。11-07～11。
- **ペインと外部**　Rustのファイル用ドロップ候補は各ペインが持ち、外部用のOLE開始判定はウィンドウ全体の領域外。隣のペインへ直接渡すファイル経路は確認できなかった。タブの移動とは別で、ペインの台帳で計上する。外部受信は移動の二重削除を避けるため送信側に移動完了を伝えない。送信側が効果の設定を拒否する場合やドラッグ中止後の表示は実機検証が必要。11-12～15、11-17。
- **ショートカット**　通常の切り取り移動と違いリンクを作る。Rustはファイル形式を優先して無効項目で失敗すると、次の有効項目やテキストへの切替に進まない場合がある。11-16。

根拠はWPF `Services/CutClipboardState.cs:40,59,113,124`、`Helpers/FileDropInput.cs:64`、`TabFileDrop.cs:10,59`、`Views/Pages/ExplorerPage.TabFileDrop.cs:154`、Rust `shell.rs:897,976`、`app/cut.rs:74,103,167`、`file_drop.rs:25,51,67`、`file_drop/ole.rs:223`、`desktop.rs:378–388`、`view.rs:959`、`view/file_drag.rs:81,239,277`。

## 書庫の処理順と異常終了

WPFは同梱7-Zipを圧縮に使い、独自展開はZIPが対象。RustはZIPと7z用のライブラリを使い、分割の先頭片にも対応する。圧縮レベル、並列数、ZIPパスワードの文字制限、展開先指定には差がある。同一実装内の往復試験だけでは、別実装による読取や既存書庫との互換性は立証できない。

|時点|保護と残る課題|
|---|---|
|圧縮元の選択|WPFはリンクを除外、Rustは列挙中にリンクがあると中止。列挙後に通常ファイルをリンクに替えたZIP入力、同サイズの更新を別途検証する。13-07|
|分割圧縮の確定|先頭片を最後に公開。Rustは確定開始後の中止を制限し、公開途中の失敗で末尾片が残り得る。13-08、13-21|
|展開の準備|Rustは格納名を検査し、全書庫の一時展開に成功してから公開する。後続の破損で先行分も公開しない。WPFは書庫単位。高倍率や大量展開の確認は空き容量の保証にはならない。13-20、13-22～23|
|競合|上書き同意の有効性は前述。Rustには競合設定や公開済み項目の逆順復旧があるが、復旧自体が失敗した場合を含めた全条件での原状回復は未確認。13-14～15|
|完了後|Rustは最初の確定名が中心。WPFは新規フォルダー群を選択処理へ渡す。実際のフォーカス、複数出力時の選択、失敗後のキー入力先は要確認。13-16、13-24|

## 試験名と履歴

|領域|WPFの比較用試験|Rustの代表試験|
|---|---|---|
|競合|FileOperationsRegressionの `CheckConflictList`、`CheckConflictLoading`、`CheckReplacementDuringOverwriteConfirmation`、`CheckUnapprovedPublishCollision`|`cannot_replace_changed_file_and_skip_does_not_wait`、`undo_and_redo_keep_both_leave_existing_file_untouched`|
|結合・途中失敗|`CheckMergeLinks`、`CheckLateMergeLinks`、`CheckFolderStreamMoveSafety`、`CheckMixedTransferResults`、`CheckSmbPublicationRecovery`|`exhausted_budget_leaves_the_entire_folder_to_the_shell`、`merged_parents_restore_creation_times_and_inherited_permissions_on_each_undo`|
|削除・履歴|`CheckPermanentDelete`、`CheckRealGroupedRecycleUndo`、`CheckReadonlyCopyUndo`|`only_successful_items_can_be_redone`、`only_confirmed_entries_are_removed_and_readonly_attributes_are_preserved`|
|送受信|CutClipboardRegressionの `CheckFolderPaste`、DragDropRegressionの `CheckDropInput`、TabDisplayRegressionの `CheckFileDragFeedbackCleanup`、`CheckTabFileDropValidation`|`cut_retry_skips_only_completed_moves_and_preserves_order`、`external_sender_never_owns_moves_even_when_the_first_item_is_a_copy`|
|書庫|ArchiveExtractionRegressionの `CheckMenuAndSelection`、`CheckAesZipExtraction`、`CheckDownloadsRefreshSort`|`bad_second_zip_prevents_publication_of_first`、`a_late_collision_rolls_back_replacements_and_new_tree_but_not_the_new_save`|

WPF履歴の `325076d`（競合）、`91f8d3f`（中止処理）、`1694bde`（コピーUndo）、`ce2d863`（Redo再試行）、`cf351c3`（切り取り移動）、`b264051`（案内残留）、`eb67542`（展開後ソート）に対応する経路を追った。Rust側の関連履歴は `fac4dc6`（部分削除）、`65ac118`（復元時競合）、`33a0f5d`（権限）、`6367653`（混在切り取り）、`aa167b3`（展開の上書き）、`0b351f7`（コーデック）、`63329a7`（進捗グラフ）、`d586215`（一部成功とRedo）。履歴や試験の存在自体は実行成功に数えない。
