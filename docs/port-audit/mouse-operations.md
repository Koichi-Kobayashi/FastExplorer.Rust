# マウス・タッチパッド操作の比較

通常のファイル一覧を基準に、押した位置、修飾キー、ボタンを離す時点、操作を受け取るペインを分けた。先に確認すべき点は **左右の一覧をまたぐファイルのドラッグ**（09-09、静的調査）と **選択後の F5**（07-04、実画面）である。通常の子フォルダーで余白をダブルクリックして親へ戻る操作には、利用者の動作確認もある。

## 確認範囲と読み方

- WPF の既定詳細一覧は `Directory.Build.props:3` と `FastExplorer.csproj:91–106` で選択される FastDataGrid。**G** は兄弟リポジトリのタグ `0.2.0_(2026-12-06)` の `src/FastDataGrid/FastDataGrid.*.cs`。**D** は WPF の `Views/Pages/ExplorerPage.FastDataGrid*.cs`、**P** は `ExplorerPage.xaml.cs`。旧 DataGrid・アイコン系 ListView 固有の動作は適用先を限定した。
- Rust の **A** は `src/app.rs`、**V** は `src/view.rs`。そのほかの Rust ファイルは `src/` からの相対位置。数値はソース行番号。幅は特記しない限り DPI 補正後の値。
- 表の「同系」は入力から主要処理への経路が似ていることを示す。記載のない実機検証は推定に含めず、実行結果と正式判定は [機能差分一覧](feature-comparison.md) の ID で参照する。表の操作数は監査件数に加算しない。

## 一覧の選択とダブルクリック

| 操作と条件 | WPF 版 | Rust 版 | 照合結果・根拠 |
|---|---|---|---|
| 左クリック、名前列・右側の列 | 通常の行選択。矩形開始可能な列はドラッグせず離すと行選択 | 行のクリックで選択。行全体設定は強調幅、矩形の開始位置、右クリックにも作用 | 04-01。選択色の範囲と通常クリックの範囲は区別。G Marquee:103、V:1811,2327,2373 |
| Ctrl、Shift、Ctrl＋Shift | 順に単行の反転、基点から範囲選択、現選択への範囲追加 | 可視順で同処理。Shift の範囲は基点を使う | 04-02〜04。逆方向、並べ替え後の基点は要確認。G Selection:305、A:1480 |
| 空白クリック、全選択 | 無修飾で行がなければ解除。一覧の Ctrl＋A は可視項目 | 空白クリックで選択・基点・カーソルを消去。全選択は可視順を参照 | 04-06、05-10。G Marquee:107、P:3092、A:2500,1535 |
| 名前列以外・末尾の空白から矩形ドラッグ | 開始位置と Ctrl を保持し、解放時に選択を一度更新 | 詳細の非項目領域から開始して解放時に確定。行全体設定では行内から開始できる領域が狭まる | 04-05。G Marquee:28,86,113、V:839、view/marquee.rs:89,125 |
| 矩形の端送りと中断 | 30 ms ごとに自動送り。改訂や選択状態の変化を再検査 | 端から18以内で自動送り。Escape、表示順の変化で取消 | 04-17。G Marquee:72,95,125、V:2125、view/marquee.rs:105 |
| 複数選択した名前を押して移動 | 押下時の単独選択化を保留。ドラッグなしで同じ行を離した時だけ単独選択 | 押下時のタブ・表示順・行を保持し、ドラッグと行クリックを別処理 | 実転送時の全件照合は未確認。D DragDrop:75,90,100、view/file_drag.rs:234,288、V:2373 |
| 右クリック、選択済み・未選択 | 名前では選択済みの集合を維持、未選択なら単独に変更。名前より右は背景 | 項目内の対象選択は同系。行全体設定時に名前より右でも項目メニュー | 04-07。D:62–88、V:2365、A:2693 |
| 名前をダブルクリック | 名前セルなら開く。ごみ箱・見出しを除外 | 同一対象、時間、位置、修飾キーを検査して開く | 04-08。D:43,382、A:2387–2420。実際の関連付け起動は未確認 |
| 名前の右または本体余白をダブルクリック | 通常一覧で親へ。グループ見出し・ごみ箱、タグの余白は除外 | 行内は名前境界を使用。空白では時刻・座標とデータの世代を検査して親へ | 04-09。D:43–59、V:2382、A:2417,2500。行全体選択を有効にしても開く判定は別 |
| ドライブ直下で親へ | 親がなければドライブ一覧へ | ローカルのルートで親パスが得られない | 07-02。ExplorerViewModel.cs:738、navigation.rs:137。通常の空白ダブルクリックとは別条件 |
| 選択した名前の再クリック | 旧グリッドでは遅延改名あり。既定詳細の単押しはドラッグ準備 | ダブルクリックに該当せず、単一選択中の名前セルを再度押すと遅延改名を予約 | 06-02。P:5088、D:382、A:2409、app/rename_delay.rs:56,80 |
| 改名欄の外で左・右ボタン | 詳細ではフォーカス喪失で取消。旧グリッドは別の行を押すと確定する経路あり | 欄外の入力を残して編集を終了し、同時の確定を除く | 06-09。D Rename:218、P:10896、view/rename.rs:13。右クリックでの終了は実画面でも確認 |

## 履歴・スクロール・ジェスチャー

| 操作と条件 | WPF 版 | Rust 版 | 照合結果・根拠 |
|---|---|---|---|
| 戻るボタン | XButton1 で押したペインの対象タブを履歴の前へ。履歴なしなら移動しない | Extra1 の押下で履歴を戻る。親優先を選ぶと直前が親でない場合に親へ新規移動 | 04-10,11。P:10871,10887、desktop.rs:513、keyboard.rs:72、A:3587 |
| 進むボタン | XButton2 でそのペインの進む履歴を確認し実行 | Extra2 の押下で Forward。解放で二重に送らない | 04-10。P:10873,10892、V:408、A:3600。親への新規移動後は進む履歴が消えるので、同一タブ内で通常の戻る直後に試す |
| 中クリック | 一覧とタブにアプリ固有の割当を特定できず | 未ロックのタブを閉じる。ホームやサイドバーの一部フォルダーを別タブへ。通常の一覧に専用割当なし | 04-12。P:4404、view/tabs.rs:589、view/home.rs:144、view/sidebar.rs:270。WPF 標準部品の挙動は未確認 |
| ホイール・Ctrl＋ホイール | 通常はスクロール、Ctrl だけなら一覧を拡縮 | ScrollArea と一覧内の Ctrl 拡縮を分ける | 04-13。D Columns:61、P:7139、V:718。高解像度ホイール未確認 |
| 横送りとタブ切替後の位置 | 詳細の横バーを用意し、一覧の位置を記録 | 縦横のオフセットを使って表示・名前の当たり判定を補正 | 04-14、08-17。ExplorerPage.xaml:62、ExplorerPage.NavigationFocus.cs:165、V:2213、A:3450。チルト入力の実機は未検証 |
| バーのホバー・つまみドラッグ | 縦横ともテンプレートとテーマで描画 | 表示幅は3から6、当たり幅は12を維持。ウィンドウ端のサイズ変更域も考慮 | 04-16。ExplorerPage.xaml:41、view/scroll.rs:8–16,162。実機の太さ・境界での操作感は未確認 |
| 2本指による水平スワイプ | 方向と両指のずれ、距離と履歴を判定して解放時に移動 | 水平成分が縦の1.5倍以上かつ300以上で方向確定、1900で成立、指間の移動差550超を除外。解放時にペインとタブを再検査 | 04-15。TouchpadHistorySwipe.cs:18、ExplorerPage.TouchpadHistory.cs:50、desktop/swipe.rs:57,91。合成入力と実機は別 |

## 列、タブ、分割境界

| 操作と条件 | WPF 版 | Rust 版 | 照合結果・根拠 |
|---|---|---|---|
| 列見出しを押す・移動・右クリック | ソート、列順の変更と保存、表示列の選択 | 見出しと端の入力を分け、並べ替え・列メニューへ | 03-03〜08。D ColumnSettings:146,160、V:1932,1994、context_menu.rs:463 |
| 列境界ドラッグ・ダブルクリック | 幅を変更。ダブルクリックでは可視行の必要幅を測定 | 幅を変更。可視行に合わせる際はソートを発生させない | 03-01,02。G ColumnResize:42、GridSurface.cs:232、V:2004,2062 |
| タブのクリック・ダブルクリック | タブ選択・ロック切替。縦にも専用処理 | 同一 ID、位置、時間を確認してロック切替。未ロックの複数タブには閉じるボタン | 08-04,07。P:8228、SideTabStrip.xaml.cs:444、view/tabs.rs:574–617 |
| ＋の右クリック | 再度開く、最近閉じたタブ、履歴削除 | 閉じたタブのメニューを要求 | 08-06。ClosedTabMenus.cs:46,61、view/tabs.rs:652 |
| 縦タブを末尾までドラッグ | 端送りと末尾ドロップを処理 | 移動先は見出し判定を使用。空白末尾への挿入・端送りの同等処理を確認できず | 08-09。SideTabStrip.xaml.cs:540,550、view/tabs.rs:424 |
| ファイルを別タブ上で静止 | 700 ms 後に見出しが有効なら選択 | 600 ms で切替。短時間で離した場合も転送先候補 | 08-18。ExplorerPage.TabFileDrop.cs:152、view/file_drag.rs:269–287。実転送未検証 |
| 他ペインの縦タブを右クリック | アクティブ側を変えない例外あり | ボタン種別を問わず押した位置で先に操作側を切替 | 09-03。P:11017、desktop.rs:513。メニューを閉じた直後の入力先に注意 |
| 分割線のドラッグ・タブのドロップ | 幅4の分割線にはタブを受け取る処理もある | 幅6で分割比を調整しダブルクリックで等分。ペイン移動はタブ領域で判定 | 09-04,11。ExplorerPage.xaml:2795、P:8730、desktop.rs:361,406、view/tabs.rs:78 |
| 左右をまたぐファイルのドラッグ | 詳細の名前から OLE を開始し、別の一覧の Drop で受ける | 同一ウィンドウ内ではドラッグ開始側の一覧・タブの座標を参照。左右をまたぐ転送経路を特定できず | 09-09、P1。タブ自体の移動は別経路。下記の再現条件を参照 |

### 左右の一覧間の転送を再検査する条件

WPF の D DragDrop:119,177 は OLE の開始と受取を分けている。Rust の V:959 と `view/file_drag.rs:81–114,239–266` は現在のペインの候補を使い、ウィンドウの内容領域から外れた時に外部ドラッグを準備する。`desktop.rs:378–391` が左右の描画後に渡すのはタブの転送。ここから **画面内だけで境界を越えるファイル移動には未対応の可能性が高い**。実際にファイルを移動した結果を示すものではない。

独立した検証用フォルダーを左右に開き、左の合成ファイル名を押してウィンドウ外へ出ずに右の余白、その後に右の子フォルダー名まで移動する。コピー表示と対象枠を確認し、まず Escape で中止する。別ウィンドウへ出た場合、タブ見出し自体を移動した場合、右の一覧から左へ逆向きに操作した場合を分ける。

## 併用操作での実画面記録

- 左の詳細で Sample2.txt を選び、Shift＋↓で2件を選択。F5 後は WPF が2件を保持し Rust は0件。WPF の D Refresh:22 は選択・表示位置を復元する。Rust の A:2149,947,1215 は通常の更新では再照合用の選択を保持しない。スクロール位置がずれたかはこの例から判定できない。[WPF 更新前](screenshots/w-before-f5.jpg)・[更新後](screenshots/w-after-f5.jpg) ／ [Rust 更新前](screenshots/r-before-f5.jpg)・[更新後](screenshots/r-after-f5.jpg)
- Sample2.txt で F2、Shift＋End と操作すると両版で全名が選択され、欄外の右クリックで編集が終了した。IME 変換中および変更済みの名前がどのイベントで確定されるかは別条件。[WPF 選択範囲](screenshots/w-shift-end.jpg) ／ [Rust 選択範囲](screenshots/r-shift-end.jpg)
- 通常の横タブ復元では両版でロック済み Alpha がルートより前。自然順でも Sample2 が Sample10 より前だった。[WPF 通常画面](screenshots/w-main.jpg) ／ [Rust 通常画面](screenshots/r-main.jpg)

## 回帰試験と履歴の照合先

以下は試験の内容と変更の背景を追うための手掛かり。合成試験だけで物理ボタンやドライバー固有の問題が解消したとは判定しない。

| 変更の対象 | WPF の関連試験・コミット | Rust の関連試験・コミット |
|---|---|---|
| 左右の履歴、進むボタン、タッチパッド | Tests/TabDisplayRegression/MouseHistoryChecks.cs:13 `CheckMouseHistoryNavigation`、`45e6fe4` | `side_buttons_follow_the_history_of_the_pane_and_tab_under_the_pointer`、`mouse_history_reselects_child_and_returns_focus_to_the_list`、`threshold_and_reversal`、`c427e39` |
| 余白・右クリック・矩形 | FileDoubleClickChecks.cs:15 `CheckFileDoubleClick`、Tests/DragDropRegression/BoxSelectionChecks.cs:22 `CheckBoxSelectionStart`、`2eb4ae4` | `full_row_keeps_selection_but_double_click_outside_name_goes_up`、`marquee_scrolls_without_committing_and_cancels_on_escape_or_new_order`、`71e01b5` |
| 列とスクロール | FastDataGridColumnChecks.cs:16 `CheckFastGridColumns`、SideTabScrollChecks.cs:123 `CheckSideTabScrollChanges`、`a5394c0` | `double_click_on_column_edge_fits_only_visible_rows_without_sorting`、`thumb_animates_without_resizing_the_view_or_its_hit_area`、`5072d61` |
| タブ間・ペイン間 | PaneTabMoveChecks.cs:22 `CheckPaneTabMoves`、TabFileDropChecks.cs:20,198 `CheckTabFileDrops`・`CheckTabFileDropValidation`、`3e2ebbd` | `tab_drag_respects_the_win32_client_edges` はクライアント境界の検査。09-09 のファイル転送を保証しない |
| 改名と一覧更新 | GridRenameChecks.cs:441 `CheckRenameDuringRefresh`、PaneShortcutChecks.cs:12 `CheckPaneRefreshAndRecycleRename`、`ce6df88` | `388cbcc` は遅延改名、`6fdec76` は欄外操作、`b25044f` は監視更新。F5 は別途上記の実測を採用 |
