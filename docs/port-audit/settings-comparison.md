# 設定画面と内部設定の比較

WPF の `Views/Windows/SettingsWindow.xaml.cs:71–78` の登録先8ページを起点に、XAML のバインド、イベント、`Services/WindowSettingsService.cs:413–665` の WindowSettings、保存先、読込後の利用箇所を照合した。Rust は `src/view/preferences.rs:433–576` の9ページとタイトルバー、`src/preferences.rs:87–118`、`src/interop/preferences.rs:14–146`、`src/interop/tabs.rs` を追跡した。行番号は監査時点。表は設定を個別に説明し、機能数には [機能比較表](feature-comparison.md) の単位で集計する。

**反映時期の読み方**。WPF の多くは設定変更のイベントで画面に通知し、その都度保存を要求する。Rust の「閉じる時」は「閉じる」、×、Alt+F4 で設定を確定した時点を指す。Esc と背景クリックは通常の下書きを破棄する。言語、タグは独立して保存する。Rust の「終了時」はセッション保存対象の窓を閉じる時点を指し、常駐に入る際も含む。設定変更が保存要求まで到達すること、ファイルに書けること、次の起動で同じ表示になることは別に判定する。

**検証範囲**。以下の反映欄は現行コードでの適用先とテストの対象。全設定を実画面で個別に変更し再起動したという意味はない。実行結果は [回帰試験](regression-test-coverage.md)、往復の範囲は [相互運用](interoperability-audit.md) を参照。表の「実装あり」は処理経路を確認した印で、完全対応率の判定に使わない。

## 隔離プロファイルでの実画面

| 比較点 | WPF | Rust | 確認できた差 |
|---|---|---|---|
| 初期タグ | [WPF](screenshots/w-tags.jpg) | [Rust](screenshots/r-tags.jpg) | WPF には Home、Hobby、Work、Photos、Important の5件と無効な編集・削除ボタン。Rust は「まだタグがありません」と表示し、検索欄を同じ画面に配置 |
| 外観 | [WPF](screenshots/w-appearance.jpg) | [Rust](screenshots/r-appearance.jpg) | WPF のテーマはライトとダーク。Rust はシステム追従を加えた3択。共に20色。今回の合成設定では WPF に選択マークがなく、Rust はブルーにチェック |
| バージョン | [WPF](screenshots/w-about.jpg) | [Rust](screenshots/r-about.jpg) | WPF は 1.14.1.0 と WPF-UI 4.3.0、最新版の確認ボタン。Rust は 0.3.1 と更新履歴ボタン。Store との通信はこの比較の対象外 |

その他の画面は [一般 WPF](screenshots/w-general.jpg)・[Rust](screenshots/r-general.jpg)、[一覧とタブ WPF](screenshots/w-list.jpg)・[Rust](screenshots/r-list.jpg)、[ホーム WPF](screenshots/w-widgets.jpg)・[Rust](screenshots/r-widgets.jpg)、[右クリック WPF](screenshots/w-menus.jpg)・[Rust](screenshots/r-menus.jpg)、[案内 WPF](screenshots/w-guide.jpg)・[Rust](screenshots/r-guide.jpg)、[履歴 WPF](screenshots/w-changelog.jpg)・[Rust](screenshots/r-changelog.jpg) を参照。撮影時の表示値は合成プロファイルの値で、製品初期値とは別に扱う。

## 一般、外観

| カテゴリ | 設定名 | WPF既定値 | Rust既定値 | Rust対応状況 | 実際の反映状況 |
|---|---|---|---|---|---|
| 一般 | KeepRunningInBackground | オフ | オフ | 実装あり | WPF は変更時、Rust は閉じる時に設定。次に主窓を閉じる際に待機枠とトレイを確保できた場合だけ常駐。desktop.rs:740–763 |
| 一般 | Windows サインイン時の起動 | 無効、OS 管理 | 項目なし | 未対応・廃止候補 | WPF は常駐オンかつ OS 許可時のみ変更可能。SettingsViewModel.Resident.cs:20–57、SignInStartup.cs:20。Rust は同じ JSON の常駐値を変更しても StartupTask を直接同期しない |
| 一般 | LanguageCode | モデル ja-JP、新規ファイルなしなら OS 言語、対象外は英語 | ja-JP | 仕様差異 | App.xaml.cs:393–445、SettingsViewModel.cs:921–974、1673–1721。両版8言語で先に保存して再起動を案内。Rust は厳密な言語コードを大小無視で照合し、短縮形 en 等は日本語に戻る。language.rs:24–35、view/preferences/restart.rs:35–94 |
| 一般 | IsPaneToggleOnEmptySpaceEnabled | オフ | オフ | 実装あり | WPF の設定変更通知、Rust は閉じる時。サイドバーの空白だけで開閉。view/sidebar.rs:307 |
| 一般 | IsTouchpadHistorySwipeEnabled | オフ | オフ | 環境依存 | 設定と二本指判定あり。Rust は閉じる時。対応機器、対応 OS、ピンチと縦移動の除外を実機で要確認。desktop/swipe.rs:196–228 |
| 外観 | Theme | System | System | 仕様差異 | WPF 画面のラジオは Light／Dark の2個、起動時は System も解釈。Rust は3択。設定画面内では下書きの配色、主画面は閉じる時。AppearanceSettingsPage.xaml:48–62、view/preferences.rs:161–173,630–638、app.rs:1687 |
| 外観 | ShowWindowBorder | オン | オン | 実装あり | 複数窓の識別枠。WPF は通知、Rust は閉じる時。desktop/identity.rs:87、background.rs:129,279 |
| 外観 | ThemeColorName | null | ブルー | 仕様差異 | WPF は未設定時に選択なし。両版とも暗色で色を選ぶと明色へ。Rust は既に明色の System なら追従を保持。SettingsViewModel.cs:1881,2264、view/preferences.rs:622–687 |
| 外観 | ThemeColorCode | null | #CAE2F4 | 部分対応 | WPF は保存した色コードを参照。Rust は名前か主色が一致したプリセットを採用。既定のブルーは preferences/colors.rs:43,66。任意の3色復元には非対応 |
| 外観 | ThemeSecondaryColorCode | null | #EFF6FC | 部分対応 | WPF は独立値を保存。Rust は一致したプリセットの bar を設定、単独変更を読み取らない。interop/preferences.rs:46–52,111–113 |
| 外観 | ThemeThirdColorCode | null | #E8F2FA | 部分対応 | Rust は同じプリセットの secondary を使用。既存ファイル上の未変更の生値は差分保存で残り得る |
| 外観 | BackgroundImagePath、参照、クリア | null | 空、共有時 null | 実装あり | WPF は即時適用、Rust は閉じる時に非同期読込。失敗は通知経路あり。SettingsViewModel.cs:858–918,2355–2373、background.rs:75,196,287,331 |
| 外観 | BackgroundImageOpacity | 1.0 | 100% | 仕様差異 | WPF は 0～1 の double。Rust は整数%に丸め、0% で読込を省略。背景だけに適用。background.rs:137,291,348 |
| 外観 | BackgroundImageStretch | FitToWindow | FitToWindow | 実装あり | FitToWindow、Fill、Tile、None、HalfSize の5種。閉じる時に反映。分割時は窓全体を基準に切り抜く。background.rs:7–22,241,348 |
| 外観 | BackgroundImageVerticalAlignment | Center | Center | 実装あり | Start／Center／End。Rust は旧 Top／Bottom も受理。閉じる時。background.rs:40,145–162 |
| 外観 | BackgroundImageHorizontalAlignment | Center | Center | 実装あり | Start／Center／End。旧 Left／Right も受理。縦横9通りの変換にテストあり |
| 外観 | IsCommandBarVisible | オフ | オフ | 実装あり | WPF は変更即時、Rust は閉じる時。タイトルのコマンド入力欄。操作バーのボタン設定は別。SettingsViewModel.cs:798、view/title.rs:30、view.rs:1271 |

## ファイル一覧、ホーム、右クリック、タグ、案内

| カテゴリ | 設定名 | WPF既定値 | Rust既定値 | Rust対応状況 | 実際の反映状況 |
|---|---|---|---|---|---|
| 一覧 | DisplayDensity | Standard | Standard | 実装あり | Compact／Standard／Comfortable。WPF は変更通知、Rust は閉じる時に全タブの基準行高 20／24／30 とフォント、アイコンを更新。preferences.rs:22、app.rs:1399,1689,5894 |
| 一覧 | FolderSortMode | AlwaysFoldersFirst | AlwaysFoldersFirst | 実装あり | Explorer の降順ではファイルを先頭にする。Rust は閉じる時に各タブとごみ箱へ反映し再ソート。app.rs:1691–1702 |
| 一覧 | ShowHorizontalGridLines | オフ | オフ | 実装あり | WPF SetGridLines、Rust は閉じる時に詳細一覧へ。view/preferences.rs:739 |
| 一覧 | ShowVerticalGridLines | オフ | オフ | 実装あり | 横線から独立。Rust では一覧の縦罫線と縦タブの境界を区別。view/preferences.rs:740 |
| 一覧 | DateFormat | App | App | 仕様差異 | App／System／Universal。WPF は選択中の例をその場で表示。Rust は閉じる時に一覧へ反映、同じ例欄なし。FileListSettingsPage.xaml.cs:35–88、view/preferences.rs:767–781、dates.rs:49 |
| 一覧 | TabDisplayMode | Top | 横 | 仕様差異 | WPF は設定で Top／Side を切替、Rust はタイトルバーで即時切替。共有 JSON は終了時。保存対象外の窓では永続化されない。view/title.rs:402、app.rs:2204、interop/tabs.rs:299–314,403 |
| 一覧 | SideTabInsertionPosition | End | 末尾 | 実装あり | AfterSelected は縦タブでのみ有効。Rust は設定を閉じた後の新規追加から。app.rs:3329 |
| 一覧→一般 | BackgroundTabRefreshMode | WhenManyTabs | WhenManyTabs | 実装あり | 常時更新／閾値以上で停止／常時停止。Rust は一般ページに移動。アクティブタブは更新、常駐中は監視停止。app/watch.rs:315–323、desktop.rs:768–776 |
| 一覧→一般 | BackgroundTabRefreshThreshold | 5 | 5 | 実装あり | 2～100、WhenManyTabs 時のみ編集可。Rust は合計が閾値未満の間のみ非表示タブを監視。SettingsViewModel.TabRefresh.cs:19、view/preferences.rs:465–478、preferences.rs:55 |
| 一覧 | IsRowSelectionFirstColumnOnly | JSON false、実効 true 固定 | true、新規時 full_row=false | 仕様差異 | WPF はチェック欄無効で ViewModel が true を使用。Rust は選択可能で JSON が false なら行全体になり選択・ドラッグ領域が変わる。FileListSettingsPage.xaml:232–233、ExplorerPageViewModel.cs:517、interop/preferences.rs:25、view.rs:1812 |
| ホーム | IsQuickAccessWidgetEnabled | オン | オン | 実装あり | WPF 即時、Rust は閉じる時に非表示フラグへ反転。SettingsViewModel.cs:702、view/home.rs:462 |
| ホーム | QuickAccessRecentFoldersMaxCount | 10 | 10 | 実装あり | 1～10。表示候補を絞ってから到達性を検査。次の訪問で共有履歴を上限まで保存。HomeSettingsPage.xaml:54–61、app/home_history.rs:57,155、interop/quick_access.rs:144 |
| ホーム | IsNetworkPlacesWidgetEnabled | オン | オン | 実装あり | WPF 即時、Rust は閉じる時。ホームのネットワークの場所。機器探索そのものの許可設定ではない。view/home.rs:516 |
| ホーム | IsRecentFilesWidgetEnabled | オン | オン | 実装あり | 閉じる時に最近のファイル欄を制御、履歴消去は別操作。view/home.rs:546 |
| メニュー | ContextMenuType | Custom に補正 | 独自 | 実質同等 | WPF の OSStandard セレクターは非表示。WindowSettingsService.cs:139,322、ContextMenuSettingsPage.xaml:47–53。Rust は JSON にこのキーを新規発行しない |
| メニュー | UseFastExplorerContextMenu | true 相当 | 独自 | 対象外 | WPF 旧 API の計算プロパティで JsonIgnore。WindowSettingsService.cs:599–607。移植母数に別計上しない |
| メニュー | ShowLegacyContextMenu | オン | オン | 実装あり | 従来メニューへの入口。Rust は閉じる時に hide_legacy へ反転。context_menu.rs:258,642 |
| メニュー | ContextMenuFavorites | 空 | 空 | 部分対応 | 共通の BuiltIn 19 ID。WPF は複数選択候補、Rust はコンボで1個ずつ追加、上下／外す。未知 ID は編集対象外、差分保存時は残す。ContextCommandCatalog.cs:13–34、SettingsViewModel.ContextMenu.cs:39–79、view/preferences.rs:787、interop/preferences.rs:129 |
| タグ | 作成、色、表示順、編集、削除、タグ付き一覧 | 初期化時に標準5件、作成色 #3B82F6、順序100 | DB 未作成なら空、DB 新規作成時5件、同色・同順 | 部分対応 | JSON の管理外。Rust は画面内で操作ごとに DB 保存。Esc で元に戻らない。重複名、80文字、既存タグ利用中、古い編集の挙動は [相互運用](interoperability-audit.md) 参照 |
| ガイド | 操作説明 | 固定 | 固定 | 実装あり | ページ閲覧。変更項目なし。GuideSettingsPage.xaml、view/preferences.rs:872 |
| バージョン | バージョン表示・更新確認 | WPF UI 版表示、Store 確認 | Rust 版表示、更新履歴 | 部分対応 | 手動確認・インストール・通知は WPF のみ。説明と履歴は保存値なし。AboutSettingsPage.xaml:44–87、view/preferences.rs:558–574,841 |
| 共通 | すべて既定値に戻す | 同じ一括ボタンなし | Preferences と Design | Rust版独自 | view/preferences.rs:404–416。タグ DB、タブ、列は対象外。言語が変わると明示的に閉じる前でも言語の保存処理に入る |

`ThemePickerPage.xaml` に存在する色検索・濃色・最近・お気に入り・日英カスタム名は SettingsWindow のファクトリ、ナビゲーションに接続を確認できない。AppearanceSettingsPage のプリセットとは分離し、利用できた WPF 機能として加算しなかった。

## 内部設定と専用保存

| カテゴリ | 設定名 | WPF既定値 | Rust既定値 | Rust対応状況 | 実際の反映状況 |
|---|---|---|---|---|---|
| 窓 | Width、Height | 1100、650 | 1100、650 | 実装あり | 起動時、終了時。WPF 論理座標から Rust はシステム DPI で物理座標へ。main.rs:110、interop/tabs.rs:10,322–338 |
| 窓 | Left、Top、State | NaN、NaN、Normal | 未指定、通常 | 部分対応 | 保存済みサイズがあり座標が非有限なら Rust は 60,60 を補完。最大化のみ特別扱い、最小化のままの復元はしない。複数 DPI は要実測 |
| 窓 | SettingsWindowPlacement | null | dialog_bounds なし | 仕様差異 | WPF は独立した窓の配置、Rust は親内の相対配置を preferences-v1.txt へ。共有 JSON の配置は使用しない。SettingsWindow.xaml.cs:47、view/preferences.rs:23–48、preferences.rs:120 |
| ナビ | IsNavigationPaneOpen | オン | オン | 実装あり | サイドバーの開閉、終了時に保存。左右に同じ値を設定。interop/tabs.rs:291–314 |
| タブ | TabPaths、LeftPaneTabPaths、RightPaneTabPaths | 空配列 | 空の保存状態からホーム | 実装あり | 空文字はホーム。分割の有無で通常／左を選び、右は非表示でも読み込む。ExplorerPageViewModel.cs:1019,1776、interop/tabs.rs:142,247,392 |
| タブ | TabLocks、LeftPaneTabLocks、RightPaneTabLocks | 空配列 | 欠損時ロックなし | 実装あり | 元配列の添字で照合。復元不能な要素がある時は部分書戻しを防ぐ |
| タブ | TabGroupIds、LeftPaneTabGroupIds、RightPaneTabGroupIds | 空配列 | 所属なし | 部分対応 | 不整合時に所属を外して表示。Rust は警告を出し、その窓のセッション更新も停止する |
| タブ | TabGroups、LeftPaneTabGroups、RightPaneTabGroups | 空配列 | 空 | 実装あり | Id、Header、Color、IsExpanded。既定青 #FF1E90FF、展開。Rust 内部 ID は配列順、共有書戻し時に元の ID と拡張を再利用。TabGroupSession.cs:8–23、interop/tabs.rs:80–129,342–391 |
| タブ | SelectedTabIndex、SelectedLeftPaneTabIndex、SelectedRightPaneTabIndex | 各0 | 各0 | 実装あり | 選択位置をペイン別に復元。範囲外は Rust で残った最後の候補に制限 |
| 縦タブ | LeftSideTabWidth、RightSideTabWidth | 180、180 | 180、180 | 部分対応 | Rust は 96～320 へ制限し整数化。終了時保存。interop/tabs.rs:238 |
| 縦タブ | LeftSideTabVerticalOffset、RightSideTabVerticalOffset | 0、0 | 0、0 | 実装あり | Rust は 0～1億の f32 へ変換。終了時保存、実際の各倍率でのピクセル差は未検証 |
| 分割 | IsSplitPaneEnabled | オフ | オフ | 実装あり | Rust は表示状態に加え ratio と right_active を独自 session-v1.txt に保持。共有 JSON だけなら比率 500、左優先。interop/tabs.rs:277–289 |
| 一覧 | DetailsColumns | 空→9定義に正規化 | 7定義 | 部分対応 | 共有6 ID は Name、CloudStatus、Size、Extension、LastModified、TagsText。WPF FullPath、OriginalPath、DeletedDate の予約位置を維持。Rust Created は独自。Width は共通 JSON から取り込まず DB 優先。DetailsColumnSetting.cs:10–35、columns/shared.rs:7–48,63–112 |
| ホーム | QuickAccessRecentFolderPaths、QuickAccessFolderUsages | 空配列 | 空 | 実装あり | Path、AccessCount、LastAccessedUtcTicks。訪問時、排他内で再読込して加算。旧形式の順番も考慮。SharedPersistence.cs:187–204、interop/quick_access.rs:50–164 |
| Rust | sidebar_width | 固定幅 | None | Rust版独自 | ドラッグ終了時に単独保存、160～480。preferences.rs:9,272 |
| Rust | mouse_parent | 同じ切替なし | false | Rust版独自 | 「履歴を戻る」をオフにするとマウス戻るが親へ。進むは履歴のまま。app.rs:3587 |
| Rust | toolbar | 同じ編集画面なし | 9項目表示 | Rust版独自 | 戻る、上、進む、更新、お気に入り、分割、パスコピー、プレビュー、表示。順序変更、非表示、既定復元。preferences/toolbar.rs:75–120 |
| Rust | hide_pc、hide_windows_history | 同じ切替なし | 両方 false | Rust版独自 | PC の非表示、最近のファイルをアプリ内に限定。設定を閉じるとホームを更新。view/home.rs:516、app.rs:1681 |
| Rust | タブごとの sort、view、mode、font、filter | 共通 WindowSettings に該当なし | 詳細、13、フィルターなし等 | Rust版独自 | 同じ添字かつ同じ場所に限りローカル設定を補完。タブの並べ替え後には保証されない。interop/tabs.rs:210–229、session.rs:274–378 |

## 再検査で優先する差

1. WPF で JSON の行選択値が false の状態から切り替え、名前列外でクリック、矩形選択、ドラッグを比較する。WPF で無効の設定欄、WPF モデルの初期値、実効値の3つを混同しない。
2. ファイルなしの英語 OS、短縮コード en、正規コード en-US を分ける。設定で言語と背景を連続変更し、再起動しない、Esc、再起動成功・失敗で保存範囲を確認する。
3. WPF の TabActivityRegression/SettingsChecks.cs の CheckRefreshSettings と CheckSettingsControls は非表示の監視と操作可否を確認する。Rust の hidden_tab_refresh_tracks_the_total_tab_count、hidden_tab_gets_notifications_then_catches_up_after_pause はロジックと監視の試験で、実際の設定画面の操作順は別途確認が必要。
4. WPF 履歴 07e2012（不透明度の保存・起動時描画）、6a75ff2（余白の開閉を既定オフ）、59e2477（非表示更新）、85ae59c（縦タブ追加位置）を照合。Rust の wpf_bottom_right_background_overrides_local_settings_and_round_trips、sidebar_blank_toggle_is_opt_in_and_separate_from_rows、explicit_close_saves_all_pages_but_escape_and_backdrop_discard_changes が関連する。閉じ方によって未保存になる挙動と、縦タブ設定を見つけられるかを実利用の確認項目に残す。
