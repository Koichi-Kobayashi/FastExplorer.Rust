# キーボード操作の比較

対象は通常構成の WPF 版（詳細は FastDataGrid、ほかにアイコン系の ListView）と Rust 版。以下は入力経路の静的比較であり、「同系」は主処理が似ているという意味に限る。実行したテストと正式な機能判定は [機能差分一覧](feature-comparison.md) の 05 系と各対象機能を参照。OS やフレームワークの既定動作、配列依存のキー、実 IME は明示された割り当てと分けた。表の行数は移植率に数えない。

- WPF は `Directory.Build.props:3` と `FastExplorer.csproj:91–106` を確認。詳細一覧は 0.2.0 固定。表中の **G** は兄弟 FastDataGrid の公開タグ `0.2.0_(2026-12-06)` の `src/FastDataGrid/FastDataGrid.cs` と `FastDataGrid.Selection.cs`。HEAD は別版。**U** は兄弟 wpfui の `src/Wpf.Ui/Controls/TabView/TabView.Keyboard.cs`。参照 DLL とローカルソースのビット単位の同一性は未確認。
- **P** は WPF の `Views/Pages/ExplorerPage.xaml.cs`、**D** は同階層の `ExplorerPage.FastDataGrid.cs`、**C** は `Controls/CommandBar.xaml.cs`。XAML のイベント接続、Key 列挙、修飾キー判定、メニュー内の入力表示、ダイアログの既定ボタン、参照コントロールを照合した。旧 DataGrid のみにある処理は既定表示の動作と区別。
- **K** は Rust の `src/keyboard.rs`、**V** は `src/view.rs`、**A** は `src/app.rs`。基本の対応は K:72–148 の `command` と A:3464–3646 の `keyboard`。行番号はすべて今回読んだソース内の位置。

## 実画面での確認

- Sample2.txt を選び Ctrl＋T。WPF はタグ編集、Rust は新規タブを開いた。Rust 側の追加タブは Ctrl＋W で閉じた。
- F2 の直後の Shift＋End では両版とも拡張子を含めた全名を選択した。[WPF](screenshots/w-shift-end.jpg) ／ [Rust](screenshots/r-shift-end.jpg)
- 分割左で Sample2.txt を選択して Shift＋↓ で2件にした後、F5 で WPF は2件を保持、Rust は選択が0件になった。更新キーは両版で有効。違いは再読込後の選択復元にある。07-04 の [操作前後の記録](mouse-operations.md#併用操作での実画面記録) も参照。

## 入力の優先順位

1. WPF は Window の PreviewKeyDown でリネームの確定直後、書庫展開、編集の Escape、F5、閉じたタブの復元などを先に扱う（P:1421–1493）。ナビゲーションが開いている場合は `NavigationPaneOverlay.cs:50–89` の Escape 処理がページより先に届き得る。リネームだけは同処理内でも先に判定し、押し続けてもペインを閉じない。
2. 次にページのプレビュー（P:3138–3766）から各一覧・入力欄へ進む。編集欄の除外はキーごとに異なる。タイトルバーのコマンド欄はページ外（P:10949–10975、`MainWindow.xaml.cs:758`）。KeyDown での Undo／Redo と Back にはウィンドウ側の経路もある（`MainWindow.xaml.cs:1332–1485`）。
3. Rust は `desktop.rs:467–529` が削除の押下継続・リネーム・モーダルの所有ペイン・欄外クリック・分割内の押下位置を順に判定。`Pane::input`（同:76–101）は編集中やモーダルで K:47 の文字編集用変換へ進み、通常一覧のキーを処理しない。通常時は V:353–496 でパンくずメニュー、サイドバー、タブ、IME、一覧を振り分ける。K では原則、指定された修飾キーの組だけを受け、移動を除いて repeat を無視。

## 一覧とファイル操作

| キー | WPF版の動作 | Rust版の動作 | 一致状況 | 発動条件・主な根拠 |
|---|---|---|---|---|
| Enter | 選択対象を開く。詳細では長押し、確定待ち、ごみ箱を抑止 | 選択対象を開き、フォルダーなら先頭選択を予約。ごみ箱では復元確認 | 差異 | D:396–419、P:3434,4069、A:3523、app/rename_follow.rs:229 |
| Escape | 旧グリッドと ListView で選択解除。G は矩形選択の中止、通常選択解除の明示分岐なし | 通常選択を解除しカーソルを残す。ドラッグ・メニュー優先 | 差異 | P:3226–3276、G:330、V:460、A:3612 |
| Space | 仕分けの初回計時。未処理なら G が現在行を選択 | 初回計時に使い文字入力と一覧への伝播を抑止 | 差異 | P:3676–3758、G Selection:377、V:413–426 |
| Space 2回 | 選択項目を仕分け。500ms タイマー | 500ms 以内に同一タブ・同一単一パスを再度押すと仕分け | 部分一致 | WPF は同一選択の照合なし。Rust は長押し・処理中も抑止。A:1956 |
| Ctrl＋Space、Shift＋Space | G に届けば現在行を修飾付きで選択。上位で仕分け計時が働く余地あり | 一覧向けの該当割当なし | 差異 | G Selection:363–381、P:3676、V:419 |
| Backspace | 過去の場所を優先し履歴先頭で親へ。Window だけがフォーカスを持つ場合も回復処理 | 同じ方針。先頭のドライブからはホーム。先頭一致入力が有効なら入力を1文字戻す | 同系・条件差 | P:1448,3277、ExplorerViewModel.cs:700、A:1989,3264。WPF の接頭辞処理とページの先取りは経路依存 |
| Delete | フォーカス先の一覧で選択を削除 | ごみ箱へ。ごみ箱内では完全削除確認 | 同系・条件差 | P:4371、D:403、A:3606。Rust はタブにフォーカス中の削除を抑止、サイドバー上は別途確認 |
| Shift＋Delete | 完全削除の確認 | 完全削除の確認 | 同系 | 追加修飾・連打は抑止。P:4378–4396、K:120 付近、desktop.rs:468 |
| Insert | 独自処理なし | 独自処理なし | 同系 | テキストコントロールの標準操作を除く |
| Home、End | G で先頭・末尾。旧一覧は FileListBoundaryNavigation | 先頭・末尾 | 同系 | G Selection:388、FileListBoundaryNavigation.cs:17–48、K:127 |
| Shift＋Home／End | 端まで範囲選択 | 端まで範囲選択 | 同系 | 編集時は文字列。G Selection:395–403、A:1498 |
| Ctrl＋Home／End | G の複数選択ではカーソルだけを端へ | 単独の Home／End と同様に選択を移動 | 差異 | G Selection:395、K:127。旧一覧の端移動との混同に注意 |
| Ctrl＋Shift＋Home／End | G の既存選択と範囲を組み合わせる | Shift のみと同じ連続範囲 | 差異 | 離れた複数行を選んで比較 |
| PageUp、PageDown | G の表示行数分移動 | 表示行数から1行を引き、列数を掛けて移動 | 差異 | G Selection:383、V:681。Shift 併用時は範囲選択 |
| Ctrl＋PageUp／PageDown | G は選択を変えずに現在位置だけ移動。Shift も押すと範囲選択 | 同組合せなし | 差異 | G Selection:390–403、K:129 |
| ↑、↓ | 詳細は前後の行。旧一覧にはフォーカス回復あり | 詳細は前後、アイコン系は列数単位で移動 | 同系 | G Selection:386、P:1475,3150、K:131 |
| Shift＋↑／↓ | 範囲を伸縮 | 範囲を伸縮 | 同系 | 旧一覧の回帰は FileListDirectionalNavigation.cs:196 以降。入力直後はリネーム節参照 |
| Ctrl＋↑／↓ | G は既存選択を保ってカーソル移動 | 一覧割当なし | 未対応 | 詳細・複数選択。G Selection:395、K:129 |
| ←、→ | 詳細で横スクロール。ListView では標準の項目移動 | アイコン系で前後へ。詳細は stride が0のとき対象外 | 部分一致 | G:377、K:133。Shift 併用のアイコン系も要実機確認 |
| Ctrl＋Shift＋↑／↓ | G のグループ見出しを前後に移動。グループなしは選択操作へ | 一覧割当なし | 未対応 | G:343–360、K:129 |
| Ctrl＋Shift＋←／→ | G でグループを折りたたむ／展開 | 一覧割当なし | 未対応 | 行グループがある場合。タブグループと別 |
| Ctrl＋Shift＋Enter | G のキーボード対象グループ内を選択 | 一覧割当なし | 未対応 | G:337、D:408。対象見出しがある場合 |
| Space、Enter（日付見出し） | 旧一覧で Expander を優先 | 日付見出しの同等キー経路を確認できず | 未確認 | P:3886、V:413 |
| 印字可能な文字・同じ文字の連打 | 詳細で名前の先頭一致。1秒で失効し同一文字なら次へ | 表示順に検索し循環。IME は確定文字だけを検索 | 同系 | ExplorerPage.FastDataGrid.TypeAhead.cs:13–83、V:364–495、type_ahead.rs。縦タブからの入力も要確認 |
| Ctrl＋A | 一覧を全選択。入力欄は除外 | フィルター後の表示項目だけを全選択 | 同系 | P:3092、A:3634。ごみ箱は専用処理 |
| Ctrl＋C | 選択をコピー | 選択をコピー | 同系 | P:3317、A:3579。編集中は文字列を優先 |
| Ctrl＋X | 選択を切り取り | 選択を切り取り | 同系 | P:3374、A:3585。WPF は C/X/V とも Ctrl ビットで判定 |
| Ctrl＋V | 貼り付け可能なタブで実行 | アクティブペインに貼り付け | 同系 | P:3418、A:3586。テキストの貼り付けは K:47 |
| Ctrl＋Z | 取り消し | 取り消し | 同系 | P:4191、A:3469。編集・モーダル・実行中のファイル履歴再生を区別 |
| Ctrl＋Y | やり直し | やり直し | 同系 | P:4267、A:3469。Ctrl＋Shift＋Z を Redo にする明示分岐なし |
| Ctrl＋E | 選択書庫1件の展開先を指定 | 展開先を指定 | 同系 | ExplorerPage.Extraction.cs:9、FilesContextMenuWrapper.Extraction.cs:26–34、A:3580 |
| Ctrl＋Shift＋E | 対応書庫を自動判定で展開 | Smart 展開 | 同系 | 複数対象・非対応混在は展開機能の判定を参照 |
| Ctrl＋N | 新しいフォルダー | 新しいフォルダー | 同系 | P:3626–3671、A:3498。新規ウィンドウではない |
| Ctrl＋Shift＋N | 新しいファイル | 新しいテキストファイル | 同系 | 同上。一般的なエクスプローラーの作成キーと混同しない |
| Ctrl＋T | 選択項目のタグ編集。選択なしでは編集しない | 新規タブ | **割当衝突** | P:3563–3622、K:99、A:3497。タグ操作の導線を明示する必要あり |
| Ctrl＋Alt を押している間 | デバッグ罫線の表示フラグをオン、離すと再評価 | 該当フラグなし | 差異 | P:3763–3775、ExplorerPage.xaml:2013,2084。通常の罫線設定とは別 |

## タブ・ナビゲーション・ファンクションキー

| キー | WPF版の動作 | Rust版の動作 | 一致状況 | 発動条件・主な根拠 |
|---|---|---|---|---|
| Ctrl＋W | 選択タブを閉じる | アクティブタブに閉じる要求 | 同系・条件差 | P:3169 はページ内入力欄を除外しない。Rust は編集中抑止。ロックや最終タブは別判定 |
| Ctrl＋Shift＋T | 閉じたタブを復元。復元不可時も消費 | 最新の履歴から復元 | 同系・条件差 | P:1487、A:3500。WPF は Window プレビュー、Rust は通常入力のみ |
| Ctrl＋Tab | 横グループ内は表示可能なタブだけを巡回 | ペインの配列で次へ移り、所属グループを展開 | 差異 | U:58,149–175、TabView.Groups.cs:456、A:3508,3450。非グループ時の WPF は基底へ委譲 |
| Ctrl＋Shift＋Tab | 同じ対象を逆順に巡回 | 前のタブに切替、必要なら展開 | 差異 | 同上。縦タブの外側まで一律の WPF 割当は確認できず |
| ↑／↓（縦タブ） | 見出しと表示中タブを移動 | 見出しと表示中タブを移動 | 同系 | SideTabStrip.xaml.cs:160、view/tabs.rs:157–209。修飾なし |
| ←／→、Home／End（横グループ） | 表示可能な見出し間を循環、先頭・末尾へ | 縦タブの独自フォーカス経路のみ。横見出しへの同等操作なし | 未対応 | U:87–146、view/tabs.rs:242。配下の一覧への誤転送も実機確認 |
| Enter／Space（タブグループ） | 横見出しの展開切替。縦はボタン操作 | 縦でフォーカス中の見出しを展開切替 | 部分一致 | U:129、view/tabs.rs:179。横では同じ独自処理に入らない |
| Enter／Escape（縦タブ行） | TabList の標準制御とページのキー処理 | タブ行から一覧のキー制御へ戻す | 差異 | Rust の Enter はグループ行なら展開を優先 |
| Ctrl＋L、Alt＋D | パス編集を開始。既に編集状態なら再選択 | 編集可の場所でパス編集へ | 同系・条件差 | P:2504、V:682、A:2635。WPF のタイトルバーは下表の別経路 |
| Ctrl＋F | ページに直接割当なし | 絞り込み欄へ | Rust追加 | A:2350,3513。WPF の絞り込み欄自体は存在 |
| Alt＋← | ページに直接割当なし | 履歴を戻る | Rust追加 | K:117 付近、A:3599。OS・WPF のルーティングは未確認 |
| Alt＋→ | 同上 | 履歴を進む | Rust追加 | A:3600 |
| Alt＋↑ | 同上 | 親へ移動 | Rust追加 | A:3601。履歴優先の Backspace と区別 |
| Alt＋Enter | 同上 | プロパティ | Rust追加 | A:3539。ごみ箱・仮想項目は個別判定 |
| Alt＋P | 同上 | プレビュー表示切替 | Rust追加 | A:3514。現在のフォルダーがある時 |
| Ctrl＋R | 一覧の割当なし。コマンド欄のみ右ペイン指定 | 更新 | 差異 | C:397、K:116、A:3521 |
| Ctrl＋＋／＝、Ctrl＋－、Ctrl＋0 | 一覧のキー割当なし | 拡大、縮小、基準へ | Rust追加 | K:96。＋と＝は Shift の有無を許容。日本語配列での入力経路は未確認 |
| F1 | コマンド欄から help を実行 | 同キーなし | 未対応 | C:379、CommandBarService.cs:1551。結果の可視表示は別途確認が必要 |
| F2 | 名前変更 | 名前変更 | 同系 | D:409、P:3176,3504、A:3522。ごみ箱・ネットワークコンテナーを区別 |
| F3 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| F4 | 独自割当なし | 独自割当なし | 同系 | Alt＋F4 は OS の終了要求で別 |
| F5 | 対象の詳細一覧またはアクティブペインを更新。選択を復元 | アクティブ側を更新。通常の更新完了時に選択消失 | **動作不良** | P:10733、D Refresh:22、A:3521,947,1215。修飾なし。WPF は編集中も Window の処理対象 |
| F6 | 独自割当なし | 独自割当なし | 同系 | ペイン移動への割当を確認できず |
| F7 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| F8 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| F9 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| F10、Shift＋F10、メニューキー | ページの独自処理なし。標準メニューへの伝播は対象別 | K での専用起動なし | 未確認 | 両版ともネイティブメニュー内のキー入力とは区別 |
| F11 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| F12 | 独自割当なし | 独自割当なし | 同系 | 通常一覧 |
| Tab、Shift＋Tab | 標準フォーカス移動。候補表示中は別経路 | egui のフォーカス移動。無修飾の候補入力は別経路 | 未確認 | ループ、順序、仮想行到達性は UI Automation・実入力で確認 |

## 入力欄と一時 UI

| キー | WPF版の動作 | Rust版の動作 | 一致状況 | 発動条件・主な根拠 |
|---|---|---|---|---|
| / | Oem2 で表示中のコマンド欄へフォーカス | 文字 / でコマンド編集。欄が非表示ならアドレス領域で編集 | 差異 | P:3208、V:440,1271、A:2630。WPF は物理キー系、Rust は確定した文字。Shift＋/ の扱いに注意 |
| ↑／↓、Tab（候補） | 上下で循環、Tab で選択候補を適用 | 上下で候補を進退、Tab で選択または第1候補を適用 | 同系・条件差 | C:297–340、V:687–709。Rust は無修飾、非変換時 |
| Enter（コマンド） | キー選択・パス補完を適用してから実行。引数待ちなら留まる | 候補選択ありなら Complete、なければ Submit | 同系・条件差 | C:358–377、V:744、A:3740 |
| Escape（コマンド） | 候補を閉じ、次に入力を消去 | 編集を取り消して候補も閉じる | 差異 | C:343、V:741、A:3687 |
| Ctrl＋L／R（コマンド） | 分割時に左／右ペインを指定し、アクティブ側を更新 | 編集中は一覧キー経路を通らず同等割当なし | 未対応 | C:386–405、P:11005、desktop.rs:94。コマンド文字列による送り先指定は別機能 |
| Enter／Escape（パス） | 移動を試す／元のパンくずへ | 移動または候補適用／編集を取り消す | 同系 | P:2518、V:734、A:3739。変換中は対象外 |
| Enter／Escape（検索） | 先頭結果を選択して ListView へのフォーカスを試行／条件消去 | 先頭を選択、並べ替え中なら予約／条件消去 | 同系 | P:10402–10457、A:2690,3731。WPF の詳細一覧に実フォーカスが移るか未確認 |
| Enter（名前変更） | 空白・同名は終了。通常は編集欄を閉じて変更要求 | 空白は取消、不正名は欄を残す。成功時は改名後の項目へ | 差異 | ExplorerPage.FastDataGrid.Rename.cs:185–215、A:3707–3750 |
| Escape（名前変更） | 取り消して一覧へ | 編集取消 | 同系 | 同 WPF:153–183、V:741。IME 変換中は先に変換を処理 |
| Enter／Escape（IME） | ImeProcessed または変換中はファイル操作に渡さない | 変換中・IME イベントと同フレームの確定／中止を遮断 | 同系・実機未確認 | V:337–350。実際の候補選択、再変換、複数モニターは合成試験で代替不可 |
| F2、↑／↓、Enter（改名確定直後） | G は確定待ちに再編集・再オープンを抑止。旧 DataGrid は一部引継ぎ | 後続操作を記録し、表示先・選択・成否を検査して引継ぎ | 差異 | D:400–419、ExplorerPage.GridRename.cs:23,66、app/rename_follow.rs |
| Home／End、←／→（リネーム） | TextBox の行端・選択端移動 | TextEdit の行端・選択端移動 | 同系 | view/rename.rs:328–366。初期選択はファイルの最後の拡張子を除く |
| Shift＋Home／End | 固定端を維持して先頭／末尾まで選択 | 同じ。F2 直後の Shift＋End は全名選択 | 同系 | WPF の Select(0, length) と V:993、view/rename.rs:351 |
| Shift＋←／→ | 選択端を移動 | テキストカーソルを伸縮 | 同系・条件差未確認 | 結合文字・異体字・ZWJ 連結の1字単位は要比較 |
| Ctrl＋←／→ | 単語境界へ移動 | 日本語、句読点、文字種、書記素を考慮した境界へ | 同系 | view/rename.rs:98–160。IME と同フレームは標準処理へ |
| Ctrl＋Shift＋←／→ | 固定端から単語単位で選択 | 同じ方向の選択を実装 | 同系 | view/rename.rs:328–414。右から左への選択を含む |
| Ctrl＋A／C／X／V、Backspace、Delete（編集中） | テキスト操作。ファイル削除は入力欄を除外 | TextEdit 操作。C/X/V を文字用イベントへ変換 | 同系 | P:3092,3317,3418,4373、K:47。クリップボードがファイル専用なら別 |
| Ctrl＋Z／Y（編集中） | TextBox 等に委譲 | 一覧のファイル履歴経路は遮断。文字編集は egui に委譲 | 未確認 | テキスト自体の再実行履歴の互換は未確認 |
| ←／→（ナビゲーション開閉ボタン） | 閉じる／開く | 閉じる／開く | 同系 | StartupNavigationView.cs:82、V:385。無修飾 |
| Enter／Escape（ナビゲーション） | 折りたたみ中の親項目で一時表示／ペインを閉じる | ナビにフォーカスがあれば Enter などを残し、Escape はポップアップ優先 | 部分一致 | NavigationPaneOverlay.cs:50、V:372、view/sidebar.rs:36 |
| ↓／Enter／Escape（お気に入り） | 検索から候補へ／選択・先頭を開く／閉じてフォーカス復帰 | ↑↓、決定・取消を処理 | 同系 | FavoritesPopup.xaml.cs:78、view/favorites.rs:38 |
| Enter／Escape（グループ名） | 確定／取消 | 確定／閉じる | 同系 | TabGroupMenus.cs:201、TabView.GroupMenus.cs:373、view/groups.rs:49 |
| Escape（ペイン幅変更） | 元の幅へ戻してドラッグ解除 | 同等の明示的キー処理を確認できず | 未対応 | LivePaneGridSplitter.cs:73、view/divider.rs。フォーカス維持条件あり |
| Enter／Escape（仕分け） | 移動／取消 | 移動／閉じる | 同系 | FileSortDialog.xaml:127、view/sort_file.rs:165,218。移動先選択あり |
| Escape（削除・競合・圧縮進捗） | 確認中止またはキャンセル要求 | 確認モーダルを閉じる、進捗では終了処理前のみ中止要求 | 同系・条件差 | PermanentDeleteConfirmation.cs:35、OverwriteConfirmation.cs:80,115、ArchiveProgressDialog.cs:111、view/delete.rs:85、view/archive_progress.rs:196。シェル所有のダイアログは別 |
| Escape（タグ・色選択・一般ダイアログ） | 個別の取消または DialogEscape | 各モーダルの閉じる条件に依存 | 未確認 | TaggedFilesListDialog.xaml.cs:122、TagKeyEditDialog.xaml.cs:112、ColorPickerDialog.xaml.cs:68、DialogEscape.cs:18、view/tags.rs、view/preferences.rs |

## 逆引きで残る検証

WPF の `Tests/TabDisplayRegression` は、`CheckPaneRefreshAndRecycleRename`（PaneShortcutChecks.cs:12）、`CheckSelectAll`（SelectAllChecks.cs:16）、`CheckFastGridInitialFocus`（FastDataGridFocusChecks.cs:16）、`CheckSideTabKeys`（SideTabKeyChecks.cs:18）、`CheckFastGridInteractions`（FastDataGridEditingChecks.cs:14）を含む。特に `GridRenameChecks.cs:382,441,509,977` の確定待ち Enter、再読込、直後の入力、選択方向は旧一覧用。これらを G の実画面試験と同一視しない。

- WPF の b1447c5（Shift 範囲）、e777b70（縦タブの矢印）、4cfccc7（改名直後）、8d91d9f と ce6df88（Escape）に対応する Rust の確認先は `control_boundaries_and_escape_follow_the_visible_rows`、`vertical_arrows_focus_headers_skip_collapsed_members_and_keep_scroll`、`second_enter_after_commit_opens_only_the_renamed_folder_and_selects_its_first_row`、`ime_commit_and_cancel_do_not_finish_rename_at_different_scales`。この組だけでは物理キーの長押しや支援技術経由の入力は未確認。
- 優先して追加する試験は、折りたたんだ横タブ群を挟む Ctrl＋Tab の往復、Ctrl＋Shift での日付グループ選択、選択を残したままサイドバーへフォーカスを移した Delete／Shift＋Delete、分割中のコマンド送り先。削除検査は隔離フォルダーで確認画面までとし、ダイアログの対象と選択を比較する。Rust の V:372–397 はサイドバーの一部キーだけを取り分け、V:466–472 は縦タブに対して削除を遮断。サイドバーでの削除誤送出は静的な懸念であり、実削除が起きたとの判定ではない。
