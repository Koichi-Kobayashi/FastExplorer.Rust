# 機能差分一覧

[要約と判定](final-feature-audit-ja.md) ・ [CSV](feature-comparison.csv) ・ [画面](screenshots/README.md) ・ [試験名とスイート](measurements/test-index.csv)

全417行からRust版独自13件、対象外1件を除き、WPF由来の監査単位は **403件**。完全対応率は 110 / 403（27.3%）。主要機能は 81 / 295（27.5%）。

実画面で一部以上を観測した率は 102 / 403（25.3%）。Rustの関連回帰テストが今回1件以上成功した率は 296 / 403（73.4%）。このうち判定も完全対応となったIDは全体の 110 / 403（27.3%）。

P0 3件、P1 71件、P2 185件、P3 33件。

| カテゴリ | 対象機能数 | 完全対応 | 部分対応 | 未対応 | 動作不良 | 仕様差異 | 未確認 | 環境依存 | 意図的変更 | 完全対応率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 窓の操作 | 9 | 1 | 2 | 0 | 0 | 1 | 4 | 1 | 0 | 11.1% |
| 2 ファイル一覧 | 23 | 8 | 1 | 1 | 0 | 7 | 4 | 2 | 0 | 34.8% |
| 3 列とソート | 14 | 7 | 2 | 0 | 0 | 3 | 2 | 0 | 0 | 50.0% |
| 4 選択とマウス | 15 | 7 | 0 | 0 | 0 | 2 | 5 | 1 | 0 | 46.7% |
| 5 キーボード | 16 | 4 | 3 | 3 | 0 | 6 | 0 | 0 | 0 | 25.0% |
| 6 インライン改名 | 17 | 7 | 1 | 0 | 0 | 4 | 3 | 2 | 0 | 41.2% |
| 7 ナビゲーション | 18 | 4 | 1 | 2 | 1 | 6 | 3 | 1 | 0 | 22.2% |
| 8 タブとグループ | 18 | 8 | 2 | 0 | 0 | 6 | 2 | 0 | 0 | 44.4% |
| 9 分割ペイン | 14 | 4 | 0 | 2 | 1 | 4 | 3 | 0 | 0 | 28.6% |
| 10 ファイル操作 | 28 | 6 | 9 | 0 | 0 | 12 | 0 | 1 | 0 | 21.4% |
| 11 クリップボードとD&D | 17 | 4 | 2 | 0 | 0 | 6 | 1 | 4 | 0 | 23.5% |
| 12 右クリック | 26 | 2 | 11 | 1 | 0 | 10 | 0 | 2 | 0 | 7.7% |
| 13 圧縮・展開 | 22 | 4 | 6 | 0 | 0 | 10 | 2 | 0 | 0 | 18.2% |
| 14 ホームとナビペイン | 16 | 4 | 2 | 0 | 0 | 9 | 1 | 0 | 0 | 25.0% |
| 15 ネットワーク | 14 | 5 | 2 | 1 | 0 | 2 | 1 | 3 | 0 | 35.7% |
| 16 OneDrive | 14 | 7 | 2 | 0 | 0 | 4 | 0 | 1 | 0 | 50.0% |
| 17 タグ | 16 | 4 | 4 | 0 | 2 | 5 | 1 | 0 | 0 | 25.0% |
| 18 検索 | 16 | 4 | 5 | 0 | 0 | 3 | 4 | 0 | 0 | 25.0% |
| 19 設定画面 | 18 | 4 | 1 | 0 | 0 | 9 | 3 | 1 | 0 | 22.2% |
| 20 テーマ・表示 | 19 | 5 | 1 | 0 | 0 | 8 | 3 | 1 | 1 | 26.3% |
| 21 多言語 | 8 | 2 | 2 | 0 | 0 | 2 | 2 | 0 | 0 | 25.0% |
| 22 UI Automation・操作支援 | 10 | 1 | 1 | 0 | 0 | 1 | 6 | 1 | 0 | 10.0% |
| 23 設定・セッション・DB | 18 | 7 | 5 | 0 | 0 | 5 | 0 | 1 | 0 | 38.9% |
| 24 起動・常駐・終了 | 17 | 1 | 0 | 3 | 0 | 6 | 6 | 1 | 0 | 5.9% |
| **全体** | 403 | 110 | 65 | 13 | 4 | 131 | 56 | 23 | 1 | 27.3% |
| 主要 | 295 | 81 | 52 | 12 | 4 | 95 | 36 | 15 | 0 | 27.5% |

## 1 窓の操作

### 01-01 タイトルバーの基本構成

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タイトルバーの基本構成 |
| WPF版の仕様 | 左にアイコンと履歴矢印、中央にコマンド、右に窓操作 |
| Rust版の仕様 | 同じ領域に時計とタブ方向切替も配置 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 履歴とタブ配置への入口が常時見える |
| 再現手順 | ライトで上部を比較 |
| 重要度 | P3 |
| WPF版の根拠 | MainWindow.xaml:77 TitleBar、134 TitleBarCommandHost |
| Rust版の根拠 | view/title.rs:269 title、340 ClosedTabMenu |
| テストの根拠 | main |
| 推奨対応 | タイトルの可動域を確保 |
| 実装難易度 | 低 |
| 未検証事項 | 極端な狭幅 |

### 01-02 移動・ダブルクリック最大化

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 移動・ダブルクリック最大化 |
| WPF版の仕様 | WPF UIのキャプション処理 |
| Rust版の仕様 | 操作領域を除きHTCAPTIONを返す |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ヒット判定を確認。OSによる実移動・ダブルクリックは未試験 |
| 再現手順 | コマンド欄横をダブルクリック |
| 重要度 | P2 |
| WPF版の根拠 | TitleBar.cs:852 HTCAPTION、MainWindow.xaml:77 TitleBar |
| Rust版の根拠 | view/title.rs:39 hit_test、137 callback |
| テストの根拠 | view::title::title_controls_do_not_drag_and_maximized_edges_are_not_resize_handles（成功） |
| 推奨対応 | 窓移動と往復を両版で試す |
| 実装難易度 | 低 |
| 未検証事項 | 実ドラッグ |

### 01-03 最小化・最大化・復元ボタン

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 最小化・最大化・復元ボタン |
| WPF版の仕様 | WPF UI標準キャプション |
| Rust版の仕様 | 自前ボタンからウィンドウコマンド送出 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 実ボタン表示まで。状態遷移とトレイとの組合せ未確認 |
| 再現手順 | 右上の各ボタンを使う |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:78 CaptionButtonNames |
| Rust版の根拠 | view/title.rs:406 title |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 順に最小化・復帰・最大化 |
| 実装難易度 | 低 |
| 未検証事項 | 復帰時の座標 |

### 01-04 四辺と角のサイズ変更

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 四辺と角のサイズ変更 |
| WPF版の仕様 | 窓枠のヒット判定 |
| Rust版の仕様 | 角と辺をDIPで処理し最大化中は抑止 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 境界計算と実際のつかみやすさを区別 |
| 再現手順 | 各辺と角をドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | TitleBar.WindowResize.cs:64 GetWindowBorderHitTestResult |
| Rust版の根拠 | view/title.rs:39 hit_test、177 callback |
| テストの根拠 | view::title::title_controls_do_not_drag_and_maximized_edges_are_not_resize_handles（成功） |
| 推奨対応 | OS境界での実入力試験 |
| 実装難易度 | 低 |
| 未検証事項 | 最小幅、異なるDPI |

### 01-05 最大化ボタンのSnap候補

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 最大化ボタンのSnap候補 |
| WPF版の仕様 | WPF UIの最大化・元に戻すはHTMAXBUTTON |
| Rust版の仕様 | ボタン領域でHTCLIENT、自前クリック |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | タイトル移動による端へのスナップとは別に、標準の最大化ホバー経路がない |
| 再現手順 | Snap有効な環境で最大化にマウスを置く |
| 重要度 | P2 |
| WPF版の根拠 | TitleBarButton.cs:312 Restore、313 Maximize |
| Rust版の根拠 | view/title.rs:39 hit_test、414 title |
| テストの根拠 | view::title::title_controls_do_not_drag_and_maximized_edges_are_not_resize_handles（成功） |
| 推奨対応 | 標準のホバー通知を検証 |
| 実装難易度 | 中 |
| 未検証事項 | Win11端寄せ・候補フライアウト |

### 01-06 位置と大きさの復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 位置と大きさの復元 |
| WPF版の仕様 | 最小寸法と左上の仮想画面内判定、範囲外は中央 |
| Rust版の仕様 | Windowの記録と最寄り画面への補正 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 1024×640で往復。画面外の補正規則に違い |
| 再現手順 | 監査用の設定で両方向保存して再起動 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindowPlacement.cs:7 Apply、MainWindow.xaml.cs:831 RestoreWindowSettings |
| Rust版の根拠 | session.rs:102 capture、116 restore |
| テストの根拠 | session::tests::roundtrip_window_home_unicode_and_display_settings（成功） ／ session-1～3.json ／ 終了と再起動 |
| 推奨対応 | 保存位置が無効な場合を規定 |
| 実装難易度 | 中 |
| 未検証事項 | 最大化での保存 |

### 01-07 別モニター・DPI変更

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 別モニター・DPI変更 |
| WPF版の仕様 | WPFのレイアウトと仮想画面座標 |
| Rust版の仕様 | 物理窓座標とDIP変換、ドロップ先モニター補正 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 倍率違いでの移動は合成のみ |
| 再現手順 | 負座標のモニターにドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:842 MainWindowPlacement.Apply |
| Rust版の根拠 | session.rs:66 position_at_drop、view/title.rs:177 callback |
| テストの根拠 | view::tabs::local_detach::dragging_out_of_a_window_on_the_left_monitor_respects_dpi_and_cancellation（成功） |
| 推奨対応 | 異倍率の左右入替を実施 |
| 実装難易度 | 中 |
| 未検証事項 | 実機2画面 |

### 01-08 タイトル余白のシステムメニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タイトル余白のシステムメニュー |
| WPF版の仕様 | WPF UIにShowSystemMenu経路 |
| Rust版の仕様 | 非クライアント領域はOSの処理も使用 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 両方とも取得画像でメニューを特定できず。OSの独立窓の有無は判定保留 |
| 再現手順 | 上端左から248、上から24を右クリック |
| 重要度 | P3 |
| WPF版の根拠 | TitleBar.cs:870 ShowSystemMenu |
| Rust版の根拠 | view/title.rs:165 callback |
| テストの根拠 | タイトル右押し・判定保留 |
| 推奨対応 | システムメニューを別ウィンドウとして検証 |
| 実装難易度 | 低 |
| 未検証事項 | OSメニューの受信 |

### 01-09 通常終了時の保存

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 通常終了時の保存 |
| WPF版の仕様 | 閉じる時にメイン窓とタブ情報を記録 |
| Rust版の仕様 | 常駐オフなら終了し共有・個別状態を記録 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認＋実機・実環境確認（ローカル） |
| 差分内容 | Alt＋F4で双方終了、右の選択変更を読み戻せた。常駐・更新は24系 |
| 再現手順 | 常駐オフでAlt＋F4→交互起動 |
| 重要度 | — |
| WPF版の根拠 | MainWindow.xaml.cs:527 OnClosing、726 OnClosed |
| Rust版の根拠 | desktop.rs:215 session、session.rs:315 save |
| テストの根拠 | session::tests::roundtrip_window_home_unicode_and_display_settings（成功） ／ session-1～3.json ／ 終了と再起動 |
| 推奨対応 | 回帰維持 |
| 実装難易度 | 低 |
| 未検証事項 | 強制終了は別件 |

## 2 ファイル一覧

### 02-01 詳細表示・仮想化

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 詳細表示・仮想化 |
| WPF版の仕様 | FastDataGridに索引付き行と列を接続 |
| Rust版の仕様 | 可視行範囲だけを描画 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 表示範囲・末尾到達を比較。非同期アイコンは別項 |
| 再現手順 | 大量の合成行でEndを押す |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:222 CreateGrid |
| Rust版の根拠 | src/view.rs:2189 draw |
| テストの根拠 | app::tests::egui_virtualizes_100000_rows_and_restores_scroll（成功） ／ main |
| 推奨対応 | 末尾到達試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 支援技術の仮想行 |

### 02-02 リスト表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | リスト表示 |
| WPF版の仕様 | 名前とアイコンを1列表示 |
| Rust版の仕様 | Listは幅指定なしで1列 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一覧の末尾まで仮想描画 |
| 再現手順 | 一覧に切替えEnd |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml:648 ListViewModelTemplate |
| Rust版の根拠 | src/view/grid.rs:47 Grid::new |
| テストの根拠 | app::tests::every_layout_virtualizes_100000_items_and_reaches_the_last_item（成功） |
| 推奨対応 | 1列の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 高DPIの折返し |

### 02-03 タイルの項目情報

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タイルの項目情報 |
| WPF版の仕様 | 名前・サイズ・更新日時の3段 |
| Rust版の仕様 | 名前と種類・サイズの2段、フォルダーは種類のみ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 更新日時がタイルに出ない |
| 再現手順 | 日時が違う同サイズの2件を表示 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:719 TilesViewModelTemplate |
| Rust版の根拠 | src/view/grid.rs:194 card |
| テストの根拠 | app::tests::every_layout_virtualizes_100000_items_and_reaches_the_last_item（成功） |
| 推奨対応 | 更新日時の表示を検討 |
| 実装難易度 | 低 |
| 未検証事項 | 多言語での収まり |

### 02-04 大・中・小アイコン

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 大・中・小アイコン |
| WPF版の仕様 | 128・64・32の3段階 |
| Rust版の仕様 | 同じ3段階のアイコン表示 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | モード別の仮想列・末尾到達 |
| 再現手順 | 各モードで末尾まで移動 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:449 IconSize |
| Rust版の根拠 | src/view/grid.rs:27 size |
| テストの根拠 | app::tests::every_layout_virtualizes_100000_items_and_reaches_the_last_item（成功） |
| 推奨対応 | 3サイズの回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | Shell画像の鮮明さ |

### 02-05 コンテンツ表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | コンテンツ表示 |
| WPF版の仕様 | 名前・サイズ・更新日時・拡張子を大きな画像の横に表示 |
| Rust版の仕様 | モード列挙と選択肢は詳細から小アイコンまで6種類 |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 7番目のContentを選択できない |
| 再現手順 | 表示モードの選択肢を比較 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml:780 ContentViewModelTemplate |
| Rust版の根拠 | src/view/grid.rs:5 Mode |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | Contentを追加するか代替操作を合意 |
| 実装難易度 | 中 |
| 未検証事項 | WPF設定からの見え方 |

### 02-06 ファイル・フォルダーのアイコン

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ファイル・フォルダーのアイコン |
| WPF版の仕様 | 可視行のShell画像と代替画像を併用 |
| Rust版の仕様 | Shell画像または拡張子別の画像、未取得時はグリフ |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 登録アプリやShellに依存する個別画像の同等性は不明 |
| 再現手順 | 隔離したフォルダー・拡張子別ファイルを表示 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Icons.cs:103 Update |
| Rust版の根拠 | src/view.rs:2414 row |
| テストの根拠 | shell_type_icon_is_encoded_as_png（成功） ／ main |
| 推奨対応 | 関連付けと専用アイコンを比較 |
| 実装難易度 | 中 |
| 未検証事項 | 既定アプリ変更、リンク先不在 |

### 02-07 オーバーレイ・リンク表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | オーバーレイ・リンク表示 |
| WPF版の仕様 | 属性付き項目を列挙しShellIconImageで描画 |
| Rust版の仕様 | ディレクトリの別を保持しオーバーレイ画像を優先 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | シンボリックリンク・ジャンクションの実際のバッジは未判定 |
| 再現手順 | 隔離領域内のリンクと実体を並べる |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Icons.cs:148 CreateIcon |
| Rust版の根拠 | src/view.rs:2414 row |
| テストの根拠 | overlay::tests::transparent_overlay_preserves_shell_colors_and_applies_alpha_once（成功） |
| 推奨対応 | 合成リンクでShell側の表示と比較 |
| 実装難易度 | 中 |
| 未検証事項 | 標準・外部ハンドラー、再解析点 |

### 02-08 画像サムネイルの範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 画像サムネイルの範囲 |
| WPF版の仕様 | 通常の一覧はShellアイコン。選択画像のプレビューは別機能 |
| Rust版の仕様 | カードもアイコンを使用。画像プレビューは別領域 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 全行の縮小画像を独立機能とする根拠が弱い |
| 再現手順 | 別内容のPNGを大アイコン表示 |
| 重要度 | P3 |
| WPF版の根拠 | FileIconWithSizeConverter.cs:52 Convert |
| Rust版の根拠 | src/view/grid.rs:143 card |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 写真フォルダーで供給画像の種類を確認 |
| 実装難易度 | 低 |
| 未検証事項 | OSのサムネイル設定 |

### 02-09 名前・拡張子・種類

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前・拡張子・種類 |
| WPF版の仕様 | 名前は拡張子込み、種類は元の拡張子。通常一覧で非表示切替なし |
| Rust版の仕様 | 名前は拡張子込み。種類はPathのextensionにドットを付与 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 先頭ドットだけの.envで拡張子の解釈が異なる。種類列非表示と名前省略は別 |
| 再現手順 | .env・.env.local・a.TXTを比較 |
| 重要度 | P2 |
| WPF版の根拠 | FileSystemService.cs:166 EnumerateDirectory |
| Rust版の根拠 | src/view.rs:2051 kind_text |
| テストの根拠 | main |
| 推奨対応 | ドットファイルの表示とソートを揃える |
| 実装難易度 | 低 |
| 未検証事項 | .NETとRustの実画面表示 |

### 02-10 サイズ列の丸め

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | サイズ列の丸め |
| WPF版の仕様 | 0は0 KB、1024バイト単位で切り上げ。ディレクトリは山括弧付きDIR |
| Rust版の仕様 | div_ceilで同じ単位。ロケールの桁区切りを適用 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 選択合計の単位換算とは別 |
| 再現手順 | 0・1・1024・1025バイトを表示 |
| 重要度 | — |
| WPF版の根拠 | FileSystemItem.cs:335 FormattedSize |
| Rust版の根拠 | src/entries.rs:434 display_size |
| テストの根拠 | entries::tests::size_column_rounds_to_kilobytes_and_marks_directories（成功） ／ main |
| 推奨対応 | 境界試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 非標準の地域設定 |

### 02-11 更新日時・日付形式

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 更新日時・日付形式 |
| WPF版の仕様 | アプリ形式は直近1時間が相対表示。固定2形式は分／秒まで |
| Rust版の仕様 | 直近1時間の相対表示・未来日時除外と固定2形式 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 区切りや各言語の時刻表現は別判定 |
| 再現手順 | 直近・1時間前・未来日時を並べる |
| 重要度 | — |
| WPF版の根拠 | DateFormatHelper.cs:82 FormatDate |
| Rust版の根拠 | src/dates.rs:49 text |
| テストの根拠 | dates::tests::recent_times_stop_at_one_hour_and_exclude_future（成功） ／ main |
| 推奨対応 | 閾値の検証を維持 |
| 実装難易度 | — |
| 未検証事項 | 暦と地域設定の全組合せ |

### 02-12 作成日時・他の日時列

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 作成日時・他の日時列 |
| WPF版の仕様 | 作成日時は取得・ソート対象。標準の詳細ヘッダーにはなくごみ箱は削除日時あり |
| Rust版の仕様 | 詳細で作成日時列を任意表示できる。ごみ箱の削除日時は専用表示 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常詳細での作成日時列追加。最終アクセス日時は両版とも一般列にない |
| 再現手順 | ヘッダーの列候補を開く |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:300 CreateGrid |
| Rust版の根拠 | src/view.rs:2506 row |
| テストの根拠 | entries::tests::created_sort_uses_creation_time_and_keeps_folders_first（成功） |
| 推奨対応 | 追加列の説明を維持 |
| 実装難易度 | — |
| 未検証事項 | WPFへの往復での追加列設定 |

### 02-13 タグの詳細表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグの詳細表示 |
| WPF版の仕様 | 通常はタグ列を既定表示 |
| Rust版の仕様 | 独自既定値ではタグ列を隠し、名前側にも表示を用意 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 共有設定のない初回起動で配置が変わる |
| 再現手順 | 共有設定なしで複数タグ付き行を表示 |
| 重要度 | P2 |
| WPF版の根拠 | DetailsColumnSetting.cs:10 Defaults |
| Rust版の根拠 | src/columns.rs:100 Layout::default、view.rs:2450 row |
| テストの根拠 | app::tag_sort::tests::tag_sort_tracks_assignments_late_loading_refresh_and_direction（成功） |
| 推奨対応 | 新規プロファイルの初期配置を明記 |
| 実装難易度 | 低 |
| 未検証事項 | 多数の長いタグの省略 |

### 02-14 隠しファイルの抽出

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 隠しファイルの抽出 |
| WPF版の仕様 | 既定表示。ShowHiddenFilesが偽なら除外 |
| Rust版の仕様 | hide_hiddenは既定false。真なら表示順から除外 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一覧のフィルターと併用可 |
| 再現手順 | Hiddenだけを付けた合成項目で切替 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:4359 FilterItem、同:108 ShowHiddenFiles |
| Rust版の根拠 | src/app/sections.rs:137 group |
| テストの根拠 | app::tests::pasted_items_follow_visible_order_and_skip_hidden_files（成功） |
| 推奨対応 | 抽出回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 属性変更直後の再描画 |

### 02-15 システム属性の列挙

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | システム属性の列挙 |
| WPF版の仕様 | EnumerationOptionsでSystemを常時除外 |
| Rust版の仕様 | 列挙時はドット項目だけ除外。後段で保持する属性はHiddenとDirectory |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | WPFで見えないSystem項目が全選択や操作対象に入り得る。削除実行は未検証 |
| 再現手順 | 専用フォルダーで合成3件に属性を分けCtrl＋Aし件数だけ比較 |
| 重要度 | P1 |
| WPF版の根拠 | FileSystemService.cs:152 EnumerateDirectory |
| Rust版の根拠 | src/entries.rs:324 enumerate、同:65 with_times |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 既定の列挙・全選択範囲を一致させる |
| 実装難易度 | 中 |
| 未検証事項 | System単独・Hidden併用の実際の選択数 |

### 02-16 読み取り専用・属性表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 読み取り専用・属性表示 |
| WPF版の仕様 | メタデータに保持するが既定一覧に属性専用列なし |
| Rust版の仕様 | 詳細列になく、プロパティで読み取り専用等を取得 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 一覧の区別は主にShell画像に依存 |
| 再現手順 | 読み取り専用と通常のファイルを比較 |
| 重要度 | P3 |
| WPF版の根拠 | FileSystemItem.cs:264 Attributes |
| Rust版の根拠 | src/properties.rs:237 show |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 読み取り専用の識別方法を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 属性の変更通知 |

### 02-17 長い名前・ツールチップ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 長い名前・ツールチップ |
| WPF版の仕様 | 既定詳細はVisibleName列。ステータスには選択パスのヒント |
| Rust版の仕様 | プレビューなしで名前の長さが24超なら行にヒントを追加 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 表示幅とは別にUTF-8バイト長で判定する |
| 再現手順 | 短い日本語と長いASCIIの行をホバー |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:294 CreateGrid、ExplorerPage.xaml:117 PaneStatusTemplate |
| Rust版の根拠 | src/view.rs:2392 row |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 実際の省略有無を条件に検討 |
| 実装難易度 | 低 |
| 未検証事項 | 文字種・プレビュー併用 |

### 02-18 空フォルダーとアクセス拒否表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 空フォルダーとアクセス拒否表示 |
| WPF版の仕様 | 件数を表示。移動時のIO例外等ではfalseを返しネットワークに専用通知 |
| Rust版の仕様 | 空なら0件。列挙失敗をタブに保持しステータスへ表示 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 空と欠落の戻り値は試験あり。ローカル権限エラーの表示差は未確認 |
| 再現手順 | 空と存在しない子を順に指定 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:1087 NavigateToDirectoryCoreAsync、ExplorerViewModel.Status.cs:39 RefreshStatusBar |
| Rust版の根拠 | src/app.rs:1235 receive、view.rs:2570 status_bar |
| テストの根拠 | empty_and_missing_folders（成功） |
| 推奨対応 | 拒否・欠落・0件の文言と履歴を比較 |
| 実装難易度 | 低 |
| 未検証事項 | 専用ACLでの実画面 |

### 02-51 プレビューの選択追随と古い結果の破棄

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | プレビューの選択追随と古い結果の破棄 |
| WPF版の仕様 | 複数選択なら選択集合の先頭、フォルダーは消去。同じパスの再読込を抑え更新時は強制取得 |
| Rust版の仕様 | 表示順で最初の選択行を110ms後に取得し世代違いの結果を破棄。先頭がフォルダーなら空 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 連続選択の旧結果を破棄する処理は両版にあるが、選択順と表示順が違うときの対象の一致は未実証 |
| 再現手順 | プレビューを開き下の画像から上へ追加選択し直ちに別タブへ移る |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4624 UpdatePreview |
| Rust版の根拠 | src/preview.rs:50 sync、src/preview.rs:106 accept |
| テストの根拠 | preview::tests::stale_result_is_ignored（成功） |
| 推奨対応 | 逆順の複数選択と再読込時の表示対象を比較 |
| 実装難易度 | 低 |
| 未検証事項 | 選択順・タブ切替・更新の画面反映 |

### 02-52 プレビュー画像の縮小と縦横比

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | プレビュー画像の縮小と縦横比 |
| WPF版の仕様 | ラスター画像の先頭フレームから長辺800画素を上限に縦横比を維持して取得 |
| Rust版の仕様 | Windowsの画像デコーダーで先頭フレームの長辺を最大800画素に縮小 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 縮小後の解像度と色の検査あり。縮小計算の仕様が一致 |
| 再現手順 | 1600×400の合成PNGを取得し800×200になることを確認 |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4699 LoadImagePreviewAsync |
| Rust版の根拠 | src/preview.rs:171 decode |
| テストの根拠 | preview::tests::wic_limits_image_dimensions（成功） |
| 推奨対応 | 画像の縮小試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 各画像コーデックと実画面のDPI |

### 02-53 SVGプレビューの読込範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | SVGプレビューの読込範囲 |
| WPF版の仕様 | SVGを通常の画像デコーダーへ渡す。失敗時はプレビューなし |
| Rust版の仕様 | 2MiBまでのSVGを専用処理で描画し外部参照とデータ埋込画像を解決しない |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ベクター画像の表示範囲とサイズ制限が変わる |
| 再現手順 | 単純な図形と画像埋込を含む合成SVGで表示を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4662 UpdatePreview、ViewModels/Pages/ExplorerViewModel.cs:4719 LoadImagePreviewAsync |
| Rust版の根拠 | src/preview/svg.rs:8 render |
| テストの根拠 | preview::svg::tests::scales_with_transparency_and_ignores_linked_images（成功） |
| 推奨対応 | 外部読込を抑止したまま利用可能な要素と上限を明示 |
| 実装難易度 | 低 |
| 未検証事項 | WPF環境ごとのSVGデコーダー |

### 02-54 長いテキストのプレビュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 長いテキストのプレビュー |
| WPF版の仕様 | 10MiB以下の先頭1000行を1つの折返しテキストに表示。超過時は省略を通知 |
| Rust版の仕様 | 同じ容量と行数の上限。約128KiBずつ文字境界で区切ってページ表示しrs・tomlも対象 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 長文の途中からページ切替が必要。対応拡張子にも差 |
| 再現手順 | 絵文字を含む200KiBの1行と1001行のテキストをプレビューする |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4764 LoadTextPreviewAsync、Views/Pages/ExplorerPage.xaml:1399 TextBlock |
| Rust版の根拠 | src/preview/text.rs:20 new、src/preview/text.rs:178 read、src/preview.rs:126 load |
| テストの根拠 | preview::text::tests::pages_preserve_emoji_across_the_previous_byte_limit（成功） |
| 推奨対応 | 長文の切替方法を明示し省略とページ分割を区別 |
| 実装難易度 | 低 |
| 未検証事項 | 行区切りと多言語の省略案内 |

### 02-55 オンライン専用ファイルのプレビュー抑止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | オンライン専用ファイルのプレビュー抑止 |
| WPF版の仕様 | 対応拡張子ならファイル読込へ進みオンライン専用属性による事前除外は見当たらない |
| Rust版の仕様 | OfflineやRecall属性を確認し本文を開かずオンライン専用と通知 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 選択だけでダウンロードを誘発する可能性を抑える |
| 再現手順 | 検証用のオンライン専用テキストで選択前後の状態を比較 |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4659 UpdatePreview |
| Rust版の根拠 | src/preview.rs:131 load |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 事前除外を維持し実プロバイダーの読込有無を確認 |
| 実装難易度 | — |
| 未検証事項 | 実OneDriveのダウンロード有無 |

### 02-56 ステータスバーの総件数と絞り込み件数

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ステータスバーの総件数と絞り込み件数 |
| WPF版の仕様 | タブのItems.Countを表示し選択情報を別領域に表示 |
| Rust版の仕様 | 通常は全件数、絞り込み時は表示件数と総件数を併記。エラーや処理中は通知を優先 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | フィルター後の分母と分子を併記し通知中は件数や選択表示が隠れる |
| 再現手順 | 4件中3件に絞り込み処理中と完了後の表示を確認 |
| 重要度 | P3 |
| WPF版の根拠 | ViewModels/Pages/ExplorerPageViewModel.cs:1699 UpdateTabStatusBar |
| Rust版の根拠 | src/view.rs:2567 status_bar |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 通知後に件数と選択情報が戻ることを確認 |
| 実装難易度 | 低 |
| 未検証事項 | 狭い分割ペインでの収まり |

### 02-57 ステータスバーの選択パスと合計サイズ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ステータスバーの選択パスと合計サイズ |
| WPF版の仕様 | 単一はフルパス、複数は件数。フォルダーを再帰せずファイルの元バイト数を合算し複数時は合計表記 |
| Rust版の仕様 | 単一はパス、複数は件数。可視選択内のファイルだけ元バイトを合算しフォルダーだけならサイズなし |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 通常一覧でファイルとフォルダーの混在、0バイトと選択解除を扱う条件が一致 |
| 再現手順 | フォルダーと1234バイト・0バイトのファイルを順に選択し解除 |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.Status.cs:39 RefreshStatusBar |
| Rust版の根拠 | src/view.rs:2592 status_bar、src/view.rs:2522 status_size |
| テストの根拠 | app::tests::selected_status_tracks_filtered_rows_and_ctrl_click（成功） ／ before-f5 |
| 推奨対応 | 混在選択の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | ネットワーク仮想項目は別表示 |

## 3 列とソート

### 03-01 列幅の手動変更

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列幅の手動変更 |
| WPF版の仕様 | つまみ幅5、手動の下限は原則24 |
| Rust版の仕様 | 8幅の領域を取り、名前120・サイズ76など列別下限 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 狭いペインでWPFの列幅まで詰められない |
| 再現手順 | 名前列を左へ大きくドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.ColumnResize.cs:42 HandleColumnResizeGrip |
| Rust版の根拠 | src/view.rs:2004 header、columns.rs:51 minimum |
| テストの根拠 | view::tests::quick_header_drag_changes_only_the_requested_column（成功） |
| 推奨対応 | 狭幅での下限を再検討 |
| 実装難易度 | 低 |
| 未検証事項 | 120未満に設定した名前列 |

### 03-02 列幅の自動調整とソート抑止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列幅の自動調整とソート抑止 |
| WPF版の仕様 | 境界ダブルクリックで見えている行を計測 |
| Rust版の仕様 | 専用つまみと見出しを分け、可視範囲で幅を算出 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の見出しクリックと処理を分離 |
| 再現手順 | 列の境界をダブルクリック |
| 重要度 | — |
| WPF版の根拠 | FastDataGrid 0.2.0/GridSurface.cs:232 MeasureColumnContentWidth |
| Rust版の根拠 | src/view.rs:2008 header、同:2062 fit_width |
| テストの根拠 | app::tests::double_click_on_column_edge_fits_only_visible_rows_without_sorting（成功） |
| 推奨対応 | 誤ソート防止試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 物理DPIでの境界座標 |

### 03-03 列の表示・非表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列の表示・非表示 |
| WPF版の仕様 | 名前は必須。状態は対象時のみ選択可能 |
| Rust版の仕様 | 同様に名前と対象外の状態を無効化 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 非表示列も順序を保持 |
| 再現手順 | 状態列の対象外で名前と種類を比較 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:160 OpenMenu |
| Rust版の根拠 | src/context_menu.rs:463 columns |
| テストの根拠 | columns::tests::fixed_name_and_hidden_columns_keep_their_position（成功） |
| 推奨対応 | 設定試験を維持 |
| 実装難易度 | — |
| 未検証事項 | ネイティブメニューのキー操作 |

### 03-04 列のドラッグ並べ替え

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列のドラッグ並べ替え |
| WPF版の仕様 | 名前を先頭に戻し、隠れた列を元の位置に保つ |
| Rust版の仕様 | 名前固定。表示中の列間で移動、隠れた列は保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | レイアウトの内部処理で照合 |
| 再現手順 | 種類を隠し更新日時を移動して再表示 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:146 SaveOrder |
| Rust版の根拠 | src/columns.rs:136 move_column、view.rs:1932 drag |
| テストの根拠 | columns::tests::moving_across_cloud_keeps_hidden_columns_in_place（成功） |
| 推奨対応 | 移動順の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 左右端での高速な実入力 |

### 03-05 列レイアウトの共有保存

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列レイアウトの共有保存 |
| WPF版の仕様 | 表示と順序に加え共通の幅も設定値から適用 |
| Rust版の仕様 | 既知IDのDisplayIndexとIsVisibleを取込。共通Widthはapply_sharedで未参照 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | フォルダー別幅のない場所でWPFの共通幅と異なる |
| 再現手順 | 共通幅だけを変えた合成設定で初見の場所を開く |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:114 Apply |
| Rust版の根拠 | src/columns/shared.rs:24 apply_shared、view.rs:1748 new |
| テストの根拠 | columns::tests::legacy_wpf_adds_cloud_but_explicit_position_and_width_survive（成功） ／ main |
| 推奨対応 | 共通幅の読込みを検討 |
| 実装難易度 | 中 |
| 未検証事項 | WPFの独自共通幅から往復 |

### 03-06 フォルダー別の列幅

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー別の列幅 |
| WPF版の仕様 | フォルダー単位で小数幅保存、遅い読込時には直前の編集優先 |
| Rust版の仕様 | 幅は共有SQLiteから丸めと下限調整後に取り込む |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 小数・下限未満の値が同じ見た目にならない |
| 再現手順 | 100.5幅の名前列と既定幅の2か所を往復 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:66 ChangeFolder、同:128 ColumnChanged |
| Rust版の根拠 | src/columns/shared.rs:128 widths、同:150 save_width |
| テストの根拠 | columns::tests::width_and_layout_survive_reopening（成功） |
| 推奨対応 | 保存値と描画の補正値を分離 |
| 実装難易度 | 中 |
| 未検証事項 | 複数プロセスの同時変更 |

### 03-07 ヘッダーからの初期化

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ヘッダーからの初期化 |
| WPF版の仕様 | 列候補のチェックのみ |
| Rust版の仕様 | 当該フォルダーの幅、共通の表示列と順序を別々に初期化できる |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | ヘッダーの追加操作 |
| 再現手順 | ヘッダーを右クリック |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:160 OpenMenu |
| Rust版の根拠 | src/context_menu.rs:484 columns |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 初期化の適用範囲を明示 |
| 実装難易度 | — |
| 未検証事項 | 複数ペインの再描画 |

### 03-08 ソート列と方向の切替

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ソート列と方向の切替 |
| WPF版の仕様 | 新列は昇順、同列で反転。状態は表示専用 |
| Rust版の仕様 | 新列は昇順、同列で反転。状態はソートしない |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一覧側で重複した要求を抑制 |
| 再現手順 | 名前→サイズ→サイズの順に押す |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:2407 SortByColumn |
| Rust版の根拠 | src/app.rs:2339 update、view.rs:1994 header |
| テストの根拠 | app::tests::duplicate_sort_and_quick_reversal_do_not_resubmit_the_same_work（成功） |
| 推奨対応 | 反転と重複防止を維持 |
| 実装難易度 | — |
| 未検証事項 | 読み込み途中の連打 |

### 03-09 名前の自然順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前の自然順 |
| WPF版の仕様 | StrCmpLogicalWのあとOrdinalで比較 |
| Rust版の仕様 | 同じWindows APIのあとUTF-16順で比較 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 両方向の試験に加え、両版の実画面でSample2がSample10より先になる順を確認 |
| 再現手順 | file2・file10・file1を並べ替え |
| 重要度 | — |
| WPF版の根拠 | DisplayFileNameComparer.cs:8 Compare |
| Rust版の根拠 | src/entries.rs:218 sort_indices_with_tags |
| テストの根拠 | natural_sort_keeps_folders_first_in_both_directions（成功） ／ main |
| 推奨対応 | 同値の名前も含め維持 |
| 実装難易度 | — |
| 未検証事項 | 大文字小文字を区別するフォルダー |

### 03-10 フォルダー優先の切替

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー優先の切替 |
| WPF版の仕様 | 常に先頭と降順時のファイル先頭を設定 |
| Rust版の仕様 | Explorer順かつ降順のときファイル群を前へ |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 設定切替でグループ順を変える |
| 再現手順 | 降順でフォルダー順設定を変更 |
| 重要度 | — |
| WPF版の根拠 | DisplayItemGrouping.cs:7 Compare |
| Rust版の根拠 | src/app.rs:1285 files_first |
| テストの根拠 | app::tests::switching_folder_order_reuses_the_sorted_groups（成功） |
| 推奨対応 | 設定変更試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実表示中の設定往復 |

### 03-11 同一キーの二次順序

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同一キーの二次順序 |
| WPF版の仕様 | 非名前列の同値なら自然名、パス、削除日時、元位置で解決 |
| Rust版の仕様 | 通常一覧は自然名とUTF-16まで。仮想一覧は別処理 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の別名同サイズでは共通。別パスの同名を横断する同等性は不明 |
| 再現手順 | 同サイズに揃えて昇降順を反転 |
| 重要度 | P2 |
| WPF版の根拠 | FileListSort.cs:162 IndexComparer.Compare |
| Rust版の根拠 | src/entries.rs:203 sort_indices_with_tags |
| テストの根拠 | entries::tests::reversing_each_section_matches_sorting_again（成功） |
| 推奨対応 | 多フォルダー同名項目で順序比較 |
| 実装難易度 | 低 |
| 未検証事項 | ごみ箱・タグ内の同名と重複 |

### 03-12 タグ一覧の列操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグ一覧の列操作 |
| WPF版の仕様 | 通常詳細にフルパスを追加しソート可能 |
| Rust版の仕様 | タグ専用の縦リスト。通常の列ヘッダーを経由しない |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | タグタブでフルパスの列幅・順序・ソート操作を移せない |
| 再現手順 | 複数場所のタグ一覧でフルパス列を押す |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Columns.cs:33 SortMember、ExplorerPage.FastDataGrid.cs:305 CreateGrid |
| Rust版の根拠 | src/view/tags.rs:67 tab、view.rs:785 draw_main |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | タグ一覧に必要な列操作を追加 |
| 実装難易度 | 中 |
| 未検証事項 | 大量の同名ファイル |

### 03-13 名前・種類・日付グループ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前・種類・日付グループ |
| WPF版の仕様 | 頭文字・数字・記号、種類、更新日でグループ化 |
| Rust版の仕様 | 同じモードでグループ化。数字等の判定はUnicodeのis_numeric |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Rune.IsDigitとis_numericで上付き数字などの分類が異なる |
| 再現手順 | ²aと1aを名前でグループ化 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:2524 UpdateGrouping、同:2568 Convert |
| Rust版の根拠 | src/app/sections.rs:163 group |
| テストの根拠 | app::sections::tests::headers_and_collapsed_items_are_not_files（成功） |
| 推奨対応 | Unicode境界の期待値を統一 |
| 実装難易度 | 低 |
| 未検証事項 | 言語別の種類ラベル |

### 03-14 ダウンロードの初期順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ダウンロードの初期順 |
| WPF版の仕様 | ダウンロードは更新日グループ、初回降順、更新時の扱いを分離 |
| Rust版の仕様 | 初回は更新日時降順。更新・保存順の指定時は上書きしない |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ダウンロード固有の順序規則を照合 |
| 再現手順 | ダウンロードで名前順に変更後に更新 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:954 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/app/sections.rs:27 opening_sort |
| テストの根拠 | app::sections::tests::downloads_initial_order_does_not_override_refresh_or_saved_sort（成功） |
| 推奨対応 | 日付境界の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 移動された既知フォルダー |

### 03-15 グループの折りたたみ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | グループの折りたたみ |
| WPF版の仕様 | 非表示行を索引から除き別グループの選択を保つ |
| Rust版の仕様 | foldedと可視索引を分離してスクロールを保持 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 可視行試験だけでは別グループの選択の維持を保証できない |
| 再現手順 | 第2群で複数選択し第1群を折りたたむ |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.GroupedItems.cs:116 SetGroupExpanded |
| Rust版の根拠 | src/app/sections.rs:129 group、view.rs:2242 section |
| テストの根拠 | app::tests::folding_keeps_scroll_and_changing_grouping_resets_it（成功） |
| 推奨対応 | 折りたたみ前後の対象パスを照合 |
| 実装難易度 | 中 |
| 未検証事項 | 別グループの選択復帰 |

## 4 選択とマウス

### 04-01 単一選択と行全体の境界

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一選択と行全体の境界 |
| WPF版の仕様 | 詳細では名前列を選択強調。非名前列で矩形を開始可能 |
| Rust版の仕様 | 名前列か行全体かを設定でき、項目判定にも反映 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 既定グリッドの強調とRustの行全体設定は同じ適用範囲ではない |
| 再現手順 | サイズ列を押して選択状態を確認 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:257 CreateGrid |
| Rust版の根拠 | src/view.rs:1811 item_at、同:1816 selection_rect |
| テストの根拠 | app::tests::row_click_uses_current_name_boundary_and_rejects_unrelated_clicks（成功） ／ main |
| 推奨対応 | 非名前列の選択仕様を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 既定設定での見え方 |

### 04-02 Ctrlクリックによる追加解除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrlクリックによる追加解除 |
| WPF版の仕様 | 複数選択モードで対象行を切替 |
| Rust版の仕様 | 選択を保って対象だけ反転 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 選択数と合計に反映 |
| 再現手順 | 2行目をCtrlで2度押す |
| 重要度 | — |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Selection.cs:305 SelectRowByInput |
| Rust版の根拠 | src/app.rs:1480 select |
| テストの根拠 | app::tests::selected_status_tracks_filtered_rows_and_ctrl_click（成功） |
| 推奨対応 | 合計表示の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 実キーとクリックの順序 |

### 04-03 Shiftクリックの範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Shiftクリックの範囲 |
| WPF版の仕様 | 可視順のアンカーから置換 |
| Rust版の仕様 | 可視配列のアンカーと対象間を置換 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 範囲ロジックあり。通常一覧で折りたたみと再ソートの組合せ未確認 |
| 再現手順 | 下側を選びShiftで上側をクリック |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Selection.cs:316 SelectRowByInput |
| Rust版の根拠 | src/app.rs:1485 select |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 逆順と再ソート後のクリック試験を追加 |
| 実装難易度 | 低 |
| 未検証事項 | アンカー消失時 |

### 04-04 Ctrl＋Shiftクリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrl＋Shiftクリック |
| WPF版の仕様 | 既存選択に範囲追加 |
| Rust版の仕様 | controlで既存選択を維持しshiftで追加 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 複合クリックの独立した入力検査が不足 |
| 再現手順 | 1、Ctrlで3、Ctrl＋Shiftで5を選択 |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Selection.cs:323 SelectRowByInput |
| Rust版の根拠 | src/app.rs:1480 select |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 離散選択に連続範囲を追加して検証 |
| 実装難易度 | 低 |
| 未検証事項 | Ctrl解放と同一フレームのクリック |

### 04-05 矩形選択と追加選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 矩形選択と追加選択 |
| WPF版の仕様 | 非名前列・余白から開始、Ctrlで追加 |
| Rust版の仕様 | 詳細の非項目領域で開始。Ctrlで追加、表示順変更時は取消 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 行全体設定の境界は別項 |
| 再現手順 | 詳細のサイズ列からCtrlドラッグ |
| 重要度 | — |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Marquee.cs:113 ApplyMarqueeSelection |
| Rust版の根拠 | src/view/marquee.rs:89 update |
| テストの根拠 | app::tests::marquee_uses_display_order_and_adds_only_once（成功） |
| 推奨対応 | 行順と重複の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | デバイスのドラッグ閾値 |

### 04-06 余白単押しの選択解除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 余白単押しの選択解除 |
| WPF版の仕様 | 矩形が始まらず修飾なしなら選択解除 |
| Rust版の仕様 | 空白クリックで選択・基点・カーソルを消去 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 空白での操作の後のShift起点は未照合 |
| 再現手順 | 一覧末尾の空白を1回押す |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Marquee.cs:107 OnMarqueeMouseUp |
| Rust版の根拠 | src/app.rs:2500 update |
| テストの根拠 | app::tests::marquee_starts_in_detail_columns_or_blank_space_and_keeps_clicks（成功） |
| 推奨対応 | クリック後の次操作を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 解除後の範囲選択 |

### 04-07 右クリックの選択維持

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 右クリックの選択維持 |
| WPF版の仕様 | 選択済み名前列なら複数維持。名前より右は背景扱い |
| Rust版の仕様 | 選択済み項目なら複数維持。行全体設定時は右側列も項目扱い |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 同じ位置で背景と項目のメニューが変わる |
| 再現手順 | 行全体設定で2件選択してサイズを右クリック |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:62 ShowFastDetailsContextMenu |
| Rust版の根拠 | src/view.rs:2365 row、app.rs:2707 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 選択範囲とメニュー対象を統一 |
| 実装難易度 | 中 |
| 未検証事項 | Shellメニュー内の実行結果 |

### 04-08 名前のダブルクリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前のダブルクリック |
| WPF版の仕様 | 名前セルの対象を開く |
| Rust版の仕様 | 同じ行・時刻・場所と名前範囲を照合して開く |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ヒット判定の試験あり。外部アプリの起動までは未確認 |
| 再現手順 | 列幅変更後に名前列をダブルクリック |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:43 OpenDetailsHitAsync |
| Rust版の根拠 | src/app.rs:2399 update |
| テストの根拠 | app::tests::row_click_uses_current_name_boundary_and_rejects_unrelated_clicks（成功） |
| 推奨対応 | 誤った対象を開かない実入力検査 |
| 実装難易度 | 低 |
| 未検証事項 | 既定アプリとの連携 |

### 04-09 余白ダブルクリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 余白ダブルクリック |
| WPF版の仕様 | 本体の空白か名前列右で親へ。ごみ箱・タグ・見出しを除外 |
| Rust版の仕様 | 同一位置の空白または非名前列の連打でUpへ |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 利用者再確認あり。通常の親がある場所での評価、ルートは07系で別扱い |
| 再現手順 | 子フォルダーで非名前列と下端余白を各2回押す |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:43 OpenDetailsHitAsync |
| Rust版の根拠 | src/app.rs:2500 update、同:2420 非名前列 |
| テストの根拠 | app::tests::full_row_keeps_selection_but_double_click_outside_name_goes_up（成功） ／ back-before / back-after / parent |
| 推奨対応 | 行全体選択時の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 実機のダブルクリック時間と座標 |

### 04-10 マウスの戻る・進む

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | マウスの戻る・進む |
| WPF版の仕様 | 押したペイン内の対象タブで履歴があれば移動 |
| Rust版の仕様 | Extra1とExtra2の押下を対象ペインの履歴へ送る |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常設定での双方向。ボタン割当変更は別 |
| 再現手順 | 別の場所へ移動後に戻る→進む |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:10871 TryHandleMouseHistoryNavigation |
| Rust版の根拠 | src/keyboard.rs:72 command、desktop.rs:513 raw_input_hook |
| テストの根拠 | desktop::tests::side_buttons_follow_the_history_of_the_pane_and_tab_under_the_pointer（成功） |
| 推奨対応 | 両ボタンと非アクティブペインの試験を維持 |
| 実装難易度 | — |
| 未検証事項 | メーカー独自ドライバー |

### 04-11 マウス戻るの親優先設定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | マウス戻るの親優先設定 |
| WPF版の仕様 | 履歴の有無で移動 |
| Rust版の仕様 | mouse_parent有効時に直前が親なら履歴、違えば親へ |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 履歴を使う既定操作とは別の選択肢 |
| 再現手順 | 履歴が兄弟フォルダーのときに設定を切替 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:10887 NavigateFromHistoryInput |
| Rust版の根拠 | src/app.rs:3587 keyboard |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 新規移動で進む履歴が消える点を明記 |
| 実装難易度 | — |
| 未検証事項 | ドライブ直下 |

### 04-12 中クリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 中クリック |
| WPF版の仕様 | 通常一覧・タブに専用の中ボタン割当を確認できず |
| Rust版の仕様 | 通常一覧の専用処理なし。タブは未ロックなら閉じ、ホーム等ではフォルダーを開く |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 対象ごとに追加された操作 |
| 再現手順 | ロック有無を変えタブを中クリック |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:4404 ListView_MouseButtonDown |
| Rust版の根拠 | src/view/tabs.rs:589 item、view/home.rs:144 |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | ボタン操作をガイドに追記 |
| 実装難易度 | — |
| 未検証事項 | 標準コントロール側の扱い |

### 04-13 ホイールとCtrl拡縮

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホイールとCtrl拡縮 |
| WPF版の仕様 | 通常はスクロール、Ctrlのみで対象タブの拡縮 |
| Rust版の仕様 | 一覧上だけCtrl拡縮。通常はScrollArea |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一覧外での拡縮を防ぐ |
| 再現手順 | 一覧内と欄外でCtrl＋ホイール |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Columns.cs:61 ZoomDetailsByWheel |
| Rust版の根拠 | src/view.rs:718 draw_main |
| テストの根拠 | view::tests::ctrl_wheel_only_zooms_inside_file_list（成功） |
| 推奨対応 | 一覧領域の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 高解像度ホイール |

### 04-14 水平スクロールと選択保持

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 水平スクロールと選択保持 |
| WPF版の仕様 | 詳細の横バーと可視範囲を同期 |
| Rust版の仕様 | 横オフセットを保持し、名前の当たり判定を補正 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | スクロール後の列・選択を照合 |
| 再現手順 | 列幅を広げ横に動かして名前を選ぶ |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml:62 FastDetailsScrollViewerTemplate |
| Rust版の根拠 | src/view.rs:2213 draw |
| テストの根拠 | app::tests::horizontal_scroll_preserves_selection_and_moves_name_hit_area（成功） |
| 推奨対応 | 末尾行の検査も維持 |
| 実装難易度 | — |
| 未検証事項 | チルトホイール |

### 04-15 タッチパッドの履歴スワイプ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タッチパッドの履歴スワイプ |
| WPF版の仕様 | 2指の向き・距離とタブの履歴を確認し解放時に実行 |
| Rust版の仕様 | 方向300、確定1900、ずれ550を判定し、対象ペインと履歴を再検査 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認＋ネイティブ試験 |
| 差分内容 | 閾値・逆転は合成検査。精密タッチパッド自体は未判定 |
| 再現手順 | 2指で左右移動し確定前に逆転 |
| 重要度 | P2 |
| WPF版の根拠 | TouchpadHistorySwipe.cs:18 Update |
| Rust版の根拠 | src/desktop/swipe.rs:57 update、同:91 touchpad |
| テストの根拠 | desktop::swipe::tests::threshold_and_reversal（成功） ／ register_and_release_touchpad（成功） |
| 推奨対応 | 実機で水平スクロールと競合確認 |
| 実装難易度 | 中 |
| 未検証事項 | 機種、DPI、ドライバー |

### 04-16 スクロールバーのホバー幅

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | スクロールバーのホバー幅 |
| WPF版の仕様 | 詳細は縦横のScrollBarを配置しテーマに委譲 |
| Rust版の仕様 | 見た目3→6、操作領域12を保持 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 太さと領域の合成検査あり。見え方の同等性は未確認 |
| 再現手順 | 縦横バーをゆっくりホバー |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:41 FastDetailsScrollViewerTemplate |
| Rust版の根拠 | src/view/scroll.rs:162 paint_thumb |
| テストの根拠 | view::scroll::tests::thumb_animates_without_resizing_the_view_or_its_hit_area（成功） |
| 推奨対応 | 両テーマの実寸比較 |
| 実装難易度 | 低 |
| 未検証事項 | 物理DPIでの太さ |

### 04-17 ドラッグ中の自動スクロール

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ドラッグ中の自動スクロール |
| WPF版の仕様 | 矩形は30msタイマーで端を追従 |
| Rust版の仕様 | 端18ポイント内で矩形・ファイルドラッグとも追従 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一覧端でスクロールしても解放までは確定しない |
| 再現手順 | 一覧下端へ矩形を伸ばしてEscape |
| 重要度 | — |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Marquee.cs:125 ScrollDuringMarquee |
| Rust版の根拠 | src/view.rs:2125 scroll_at_edge、view/file_drag.rs:119 scroll |
| テストの根拠 | app::tests::marquee_scrolls_without_committing_and_cancels_on_escape_or_new_order（成功） |
| 推奨対応 | 中断時の選択復元試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 外部OLEソース実入力 |

## 5 キーボード

### 05-01 Enterのごみ箱での意味

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Enterのごみ箱での意味 |
| WPF版の仕様 | 詳細ではごみ箱の通常オープンを抑止 |
| Rust版の仕様 | ごみ箱では選択項目の復元確認へ進む |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Enterだけで復元を実行する判定ではない |
| 再現手順 | 隔離試験のごみ箱項目でEnterし確認を取消 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:416 OpenByKeyboard |
| Rust版の根拠 | src/app.rs:3523 keyboard |
| テストの根拠 | view::recycle::tests::enter_asks_to_restore_only_the_current_bin_selection（成功） |
| 推奨対応 | 復元確認への導線を明記 |
| 実装難易度 | 低 |
| 未検証事項 | 実ごみ箱でのフォーカス |

### 05-02 Escapeの一覧選択解除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Escapeの一覧選択解除 |
| WPF版の仕様 | 旧一覧では解除、既定グリッドは矩形取消を明示 |
| Rust版の仕様 | 選択解除し、次の範囲選択に現在行を残す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | サイドバー表示時の先取りと既定グリッドの通常解除が異なる |
| 再現手順 | ナビを開いたまま選択後にEscape |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:3226 ExplorerPage_PreviewKeyDown、NavigationPaneOverlay.cs:50 |
| Rust版の根拠 | src/app.rs:3612 keyboard |
| テストの根拠 | app::tests::control_boundaries_and_escape_follow_the_visible_rows（成功） |
| 推奨対応 | ペイン開閉を含め優先順を定義 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の初回Escapeの宛先 |

### 05-03 Spaceで仕分け

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Spaceで仕分け |
| WPF版の仕様 | 500ms以内の2打で選択項目の仕分けを開始 |
| Rust版の仕様 | 同一タブ・同一単一選択で2度押した場合のみ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 複数選択や対象切替時に条件差あり |
| 再現手順 | 選択対象を変えながらSpaceを2回押す |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:3727 ExplorerPage_PreviewKeyDown |
| Rust版の根拠 | src/app.rs:1956 update |
| テストの根拠 | app::tests::sorting_requires_the_same_single_selection_and_two_presses（成功） |
| 推奨対応 | 誤操作防止条件をガイドに明記 |
| 実装難易度 | 低 |
| 未検証事項 | 長押しと連打の差 |

### 05-04 Backspaceの移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Backspaceの移動 |
| WPF版の仕様 | 過去の場所優先、先頭で親。編集中は文字処理 |
| Rust版の仕様 | 同方針。先頭一致中だけ接頭辞を削る |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 依頼で採用された移動仕様に整合。履歴のない空フォルダーも判定 |
| 再現手順 | 兄弟フォルダー間を移動後に2度戻る |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:700 NavigateToParent、ExplorerPage.xaml.cs:3277 |
| Rust版の根拠 | src/app.rs:3264 backspace |
| テストの根拠 | desktop::tests::navigation::backspace_prefers_history_then_parent_without_losing_forward_entries（成功） ／ back-before / back-after / parent |
| 推奨対応 | 履歴先頭の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 実機のIMEや押し続け |

### 05-05 Delete・Shift＋Deleteの対象制限

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Delete・Shift＋Deleteの対象制限 |
| WPF版の仕様 | フォーカス先の一覧と選択タブの一致が必要 |
| Rust版の仕様 | 編集とモーダル・縦タブを抑止。サイドバーのキー分岐に削除の遮断なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ナビ側フォーカスから背後の選択に確認要求が届く可能性。削除発生は未確認 |
| 再現手順 | 合成行を選択しサイドバーへTab移動後Shift＋Delete。確認で中止 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml.cs:4371 HandleDeleteKey |
| Rust版の根拠 | src/view.rs:372 shortcuts、同:466、app/permanent.rs:23 prepare_permanent |
| テストの根拠 | desktop::tests::permanent::permanent_delete_respects_focus_and_defaults_to_no_in_the_right_pane（成功） |
| 推奨対応 | 一覧フォーカスを確認しナビ・横タブからの入力を試験 |
| 実装難易度 | 中 |
| 未検証事項 | 確認の実発動と既定選択 |

### 05-06 Home・EndとShift範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Home・EndとShift範囲 |
| WPF版の仕様 | 表示順の両端へ。Shiftで範囲選択 |
| Rust版の仕様 | 先頭と末尾、Shiftで基点から連続選択 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Ctrl併用の差は別項 |
| 再現手順 | 絞り込み後Home、Shift＋End |
| 重要度 | — |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Selection.cs:388 HandleSelectionKey |
| Rust版の根拠 | src/keyboard.rs:127 command、app.rs:1508 move_in_order |
| テストの根拠 | app::tests::control_boundaries_and_escape_follow_the_visible_rows（成功） |
| 推奨対応 | 表示順の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 折りたたみ時の実キー |

### 05-07 Ctrlを伴う位置移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrlを伴う位置移動 |
| WPF版の仕様 | 詳細のCtrl＋上下・Page・Home・Endは現在行だけ移動し選択は温存 |
| Rust版の仕様 | Ctrl＋Home・Endは選択も変更。Ctrl＋上下やPageには該当分岐なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 複数選択の保持条件が変わる。Ctrl＋Spaceの反転もない |
| 再現手順 | 離れた2件を選択後Ctrl＋Endを押す |
| 重要度 | P1 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.Selection.cs:395 HandleSelectionKey |
| Rust版の根拠 | src/keyboard.rs:127 command、app.rs:1526 move_in_order |
| テストの根拠 | app::tests::control_boundaries_and_escape_follow_the_visible_rows（成功） |
| 推奨対応 | 詳細一覧のカーソルと選択を分離 |
| 実装難易度 | 中 |
| 未検証事項 | 複数選択からの次のコピー対象 |

### 05-08 矢印とPage移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 矢印とPage移動 |
| WPF版の仕様 | 詳細の左右は横送り。Page移動は表示行数 |
| Rust版の仕様 | 左右はアイコン系移動。有効ページは表示行数から1を引く |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 詳細の左右による横送りが欠ける |
| 再現手順 | 名前列を広げて右とPageDown |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.cs:377 OnKeyDown |
| Rust版の根拠 | src/keyboard.rs:129 command、view.rs:681 draw_main |
| テストの根拠 | before-f5 / after-f5 |
| 推奨対応 | 横送りとページ境界を比較 |
| 実装難易度 | 低 |
| 未検証事項 | 非整数行高 |

### 05-09 一覧グループのキーボード操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧グループのキーボード操作 |
| WPF版の仕様 | Ctrl＋Shift＋矢印で見出し移動と開閉、同＋Enterで群選択 |
| Rust版の仕様 | 該当するキー経路なし |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 日付グループなどをキーだけで従来どおり操作できない |
| 再現手順 | 日付別表示でCtrl＋Shift＋下、左、右、Enter |
| 重要度 | P1 |
| WPF版の根拠 | FastDataGrid 0.2.0/FastDataGrid.cs:337 OnKeyDown |
| Rust版の根拠 | src/keyboard.rs:95 command |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 見出しフォーカスと群選択を接続 |
| 実装難易度 | 中 |
| 未検証事項 | WPFでの上位イベントとの競合 |

### 05-10 Ctrl＋Aの全選択範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrl＋Aの全選択範囲 |
| WPF版の仕様 | フォーカスのある一覧を全選択しテキスト入力欄を除外 |
| Rust版の仕様 | アクティブ一覧で表示範囲の対象全件を選択 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 絞り込みで非表示のパスを収集しない |
| 再現手順 | 絞り込み後にCtrl＋Aして件数確認 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:3092 TrySelectAllShortcut |
| Rust版の根拠 | src/app.rs:3640 keyboard |
| テストの根拠 | app::tests::filtered_select_all_collects_only_visible_paths（成功） |
| 推奨対応 | 抽出範囲の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | ナビにフォーカス中の挙動 |

### 05-11 Ctrl＋Tのタグ編集

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrl＋Tのタグ編集 |
| WPF版の仕様 | 選択した項目のタグ編集を開く |
| Rust版の仕様 | 新しいタブを追加 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 実画面でWPFのタグ編集とRustの新規タブを確認。タグの編集機能自体は存在 |
| 再現手順 | 1件選択しCtrl＋T |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml.cs:3563 ExplorerPage_PreviewKeyDown |
| Rust版の根拠 | src/keyboard.rs:99 command、app.rs:3497 keyboard |
| テストの根拠 | ctrl-t |
| 推奨対応 | 既存割当の維持または代替キーと案内を用意 |
| 実装難易度 | 低 |
| 未検証事項 | 利用者のキー設定希望 |

### 05-12 Ctrl＋Tabと逆巡回

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrl＋Tabと逆巡回 |
| WPF版の仕様 | 横グループの表示可能なタブだけを循環 |
| Rust版の仕様 | 配列の前後へ移動し隠れている所属グループも展開 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 折りたたみを勝手に開く可能性 |
| 再現手順 | 折りたたんだ群の前後でCtrl＋Tabと逆順 |
| 重要度 | P2 |
| WPF版の根拠 | wpfui/TabView.Keyboard.cs:149 HandleGroupTabSwitch |
| Rust版の根拠 | src/app.rs:3508 keyboard、同:3450 switch |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 可視タブを巡回対象にするか仕様決定 |
| 実装難易度 | 中 |
| 未検証事項 | 参照DLLと現行フォークの一致 |

### 05-13 横タブ見出しの移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 横タブ見出しの移動 |
| WPF版の仕様 | 左右・Home・Endで見出し移動、Enter・Spaceで群を開閉 |
| Rust版の仕様 | 独自フォーカスは縦専用、横では解除 |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 横グループでのキー移動相当がない |
| 再現手順 | グループ見出しをフォーカスして右、End、Space |
| 重要度 | P1 |
| WPF版の根拠 | wpfui/TabView.Keyboard.cs:114 OnPreviewKeyDown |
| Rust版の根拠 | src/view/tabs.rs:242 draw、同:157 handle |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 横タブにも見出しフォーカスを実装 |
| 実装難易度 | 中 |
| 未検証事項 | 横グループの実機フォーカス |

### 05-14 コマンド欄の専用キー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | コマンド欄の専用キー |
| WPF版の仕様 | F1でhelp、分割中Ctrl＋L／Rで左右を指定 |
| Rust版の仕様 | 通常編集ルートで同等のキー指定なし |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 文字コマンド自体は使えるが送り先の即時変更が欠ける |
| 再現手順 | 分割してコマンド欄へ移りCtrl＋R |
| 重要度 | P2 |
| WPF版の根拠 | CommandBar.xaml.cs:379 CommandInput_KeyDown |
| Rust版の根拠 | src/desktop.rs:94 input、view.rs:687 draw_main |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 入力欄内で専用キーを取り分ける |
| 実装難易度 | 低 |
| 未検証事項 | WPFのhelp結果の可視性 |

### 05-15 編集中のグローバル操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 編集中のグローバル操作 |
| WPF版の仕様 | WindowでF5とCtrl＋Shift＋T、ページでCtrl＋Wとアドレス編集を先取り |
| Rust版の仕様 | 編集中・モーダルでは一覧の入力処理に進まない |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 編集中の更新やタブ操作が異なる |
| 再現手順 | アドレス編集中にF5やCtrl＋Shift＋T |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:1421 HostWindow_PreviewKeyDown、同:3169 |
| Rust版の根拠 | src/desktop.rs:76 input |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 入力内容を失わない優先順位を文書化 |
| 実装難易度 | 中 |
| 未検証事項 | IME候補表示中の復元 |

### 05-16 名前の先頭一致と同一文字の巡回

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前の先頭一致と同一文字の巡回 |
| WPF版の仕様 | 詳細で1秒の接頭辞保持、表示順に循環 |
| Rust版の仕様 | 入力確定を待って可視名を循環。最新の検索結果のみ適用 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 変換中のキーは検索に渡さない |
| 再現手順 | 同じ頭文字を短い間隔で入力 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.TypeAhead.cs:36 SearchByTyping |
| Rust版の根拠 | src/view.rs:432 shortcuts、app.rs:2002 update |
| テストの根拠 | type_ahead::tests::prefix_uses_only_visible_names_in_display_order_and_wraps（成功） |
| 推奨対応 | 同一文字とIME試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 物理キーボードの繰返し |

### 05-17 一覧向けの追加キー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧向けの追加キー |
| WPF版の仕様 | Ctrl＋F、Alt＋左右・上・Enter・P等のページ明示割当なし |
| Rust版の仕様 | 絞込、履歴・親、プロパティ、プレビューを呼出可能 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | Ctrl＋R更新やCtrl＋拡縮も追加 |
| 再現手順 | 一覧にフォーカスしAlt＋P |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:3138 ExplorerPage_PreviewKeyDown |
| Rust版の根拠 | src/keyboard.rs:96 command |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 追加キーを案内する |
| 実装難易度 | — |
| 未検証事項 | 標準のWindowsキー経路 |

## 6 インライン改名

### 06-01 F2の開始と対象限定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | F2の開始と対象限定 |
| WPF版の仕様 | 詳細は現在の選択項目1つを編集。ごみ箱・ネットワークコンテナーを除外 |
| Rust版の仕様 | 複数選択中は選択内カーソルか先頭1件に絞って開始 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 通常フォルダーで単独の対象だけを編集 |
| 再現手順 | 複数選択してF2 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:409 OpenByKeyboard |
| Rust版の根拠 | src/app.rs:3975 action |
| テストの根拠 | desktop::tests::rename::multi_selection_f2_edits_only_the_cursor_and_blank_name_leaves_it_unchanged（成功） ／ rename / shift-end |
| 推奨対応 | 複数選択と空名の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | ローカル以外の対象 |

### 06-02 選択後の再クリック開始

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 選択後の再クリック開始 |
| WPF版の仕様 | 旧DataGridで500msとダブルクリック時間＋50msの大きい方を待つ。既定グリッドの単押しはドラッグ準備 |
| Rust版の仕様 | 詳細で同じ時間を待ち、対象と順序が同じ時だけ開始 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 旧グリッド相当の操作がRustの既定詳細で有効 |
| 再現手順 | 名前を選択し間隔を置き再度押す |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:5088 ScheduleDelayedRename、ExplorerPage.FastDataGrid.cs:382 OpenByMouse |
| Rust版の根拠 | src/app/rename_delay.rs:56 schedule、同:80 poll_rename |
| テストの根拠 | desktop::tests::rename::selected_name_reclick_waits_then_edits_only_the_same_item（成功） |
| 推奨対応 | 既定表示での再クリック動作を案内 |
| 実装難易度 | 低 |
| 未検証事項 | 実機ダブルクリック時間 |

### 06-03 拡張子除外・ドットファイル

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 拡張子除外・ドットファイル |
| WPF版の仕様 | ディレクトリと先頭だけのドット名は全体、他は末尾ドットの手前まで |
| Rust版の仕様 | ディレクトリ以外はfile_stemの文字数を使う |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 複数拡張子・.env・日本語・絵文字を含む初期範囲 |
| 再現手順 | Sample.tar.gzと.envでF2 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:114 BeginRename |
| Rust版の根拠 | src/view.rs:2104 rename_length |
| テストの根拠 | view::rename::tests::selection_matches_wpf_from_f2_and_both_selection_directions（成功） ／ rename / shift-end |
| 推奨対応 | ドット入りフォルダーも維持 |
| 実装難易度 | — |
| 未検証事項 | 末尾ドットを保持する特殊パス |

### 06-04 初期キャレットとShift＋Home／End

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 初期キャレットとShift＋Home／End |
| WPF版の仕様 | 先頭を固定し語幹末尾に移動端を置く |
| Rust版の仕様 | 固定端と移動端を区別。直後のShift＋Endで全名選択 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 両版の実画面でSample2.txtのF2→Shift＋Endが全名選択になることを確認 |
| 再現手順 | Sample.txtでF2直後Shift＋End |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:115 BeginRename |
| Rust版の根拠 | src/view.rs:993 editor |
| テストの根拠 | view::rename::tests::selection_matches_wpf_from_f2_and_both_selection_directions（成功） ／ rename / shift-end |
| 推奨対応 | 選択方向と末尾キー試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 現物IMEでのキー順序 |

### 06-05 Shift＋左右と逆向き選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Shift＋左右と逆向き選択 |
| WPF版の仕様 | TextBoxの固定端から伸縮 |
| Rust版の仕様 | 選択の向きと固定端越えを保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 逆向き選択からの伸縮にも試験あり |
| 再現手順 | 右から左へ選択してShift＋右を反復 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:103 BeginRename |
| Rust版の根拠 | src/view/rename.rs:67 prepare、view.rs:993 editor |
| テストの根拠 | view::rename::tests::extend_shrink_and_cross_anchor_across_frames（成功） |
| 推奨対応 | 逆方向のドラッグ試験も維持 |
| 実装難易度 | — |
| 未検証事項 | ZWJの1打境界 |

### 06-06 Ctrl＋左右・Ctrl＋Shift＋左右

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Ctrl＋左右・Ctrl＋Shift＋左右 |
| WPF版の仕様 | WPF標準の単語移動と単語選択 |
| Rust版の仕様 | 語種・空白・句読点と固定端を考慮 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | WPFの編集位置を期待値にした選択方向試験あり |
| 再現手順 | 日本語・複数ドット名で単語選択 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:103 BeginRename、GridRenameChecks.cs:977 CheckInlineRenameEditingKeys |
| Rust版の根拠 | src/view/rename.rs:104 move_by_word |
| テストの根拠 | view::rename::tests::selection_matches_wpf_from_f2_and_both_selection_directions（成功） |
| 推奨対応 | 言語ごとの語境界ケースを維持 |
| 実装難易度 | — |
| 未検証事項 | 特殊な混在記号 |

### 06-07 結合文字・複合絵文字

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 結合文字・複合絵文字 |
| WPF版の仕様 | TextBoxの文字単位と単語単位の操作に委譲 |
| Rust版の仕様 | 単語境界は書記素に配慮。単独の左右・削除は標準編集に委譲 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 単語境界の試験だけでは単文字削除まで確認できない |
| 再現手順 | 合成名で1文字ずつ移動しEscape |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:103 BeginRename |
| Rust版の根拠 | src/view/rename.rs:124 move_by_word |
| テストの根拠 | view::rename::tests::word_navigation_respects_spaces_punctuation_kana_and_graphemes（成功） |
| 推奨対応 | 結合文字で左右・削除・取消を対照試験 |
| 実装難易度 | 低 |
| 未検証事項 | 異体字・ZWJ・結合濁点 |

### 06-08 Enter確定・Escape取消・空入力

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Enter確定・Escape取消・空入力 |
| WPF版の仕様 | Enterで前後空白を除去、空白か同名なら何もせず閉じ、Escapeは取消 |
| Rust版の仕様 | 空名は取消。同名なら改名処理を発行しない |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常入力だけを対象に照合 |
| 再現手順 | F2から空白を入れEnter |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:180 RenameKeyDown |
| Rust版の根拠 | src/app.rs:3715 submit、view.rs:741 draw_main |
| テストの根拠 | desktop::tests::rename::multi_selection_f2_edits_only_the_cursor_and_blank_name_leaves_it_unchanged（成功） |
| 推奨対応 | 空名・同名の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 確定直後の物理キーリピート |

### 06-09 編集欄外を押して取消

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 編集欄外を押して取消 |
| WPF版の仕様 | 既定詳細はフォーカス逸失で閉じる。旧グリッドの別行クリックは確定経路もある |
| Rust版の仕様 | 押下位置を先に検査し編集だけを中止。クリック先を操作できる |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 両版の実画面で欄外の右クリックによる編集終了を確認。Rustの6表示は合成入力試験 |
| 再現手順 | 別名入力中に欄外の行をクリックし元の名前を確認 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:218 RenameLostFocus |
| Rust版の根拠 | src/view/rename.rs:13 dismiss_inline_edit |
| テストの根拠 | desktop::tests::rename::rename_inside_and_outside_clicks_in_each_view_mode（成功） ／ file / background |
| 推奨対応 | 同時確定キーを含め検査継続 |
| 実装難易度 | — |
| 未検証事項 | 別プロセスの候補UI |

### 06-10 IME変換のEnter・Escapeと日本語入力

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | IME変換のEnter・Escapeと日本語入力 |
| WPF版の仕様 | 変換中は編集終了に使わない |
| Rust版の仕様 | 変換中およびIMEイベントと同一フレームの確定・取消を遮断 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 100・125・150・200％の合成試験あり。実際のMicrosoft IMEの候補選択は別 |
| 再現手順 | 日本語を変換しEnter、再度入力し変換中にEscape |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:165 RenameKeyDown |
| Rust版の根拠 | src/view.rs:337 edit_input |
| テストの根拠 | desktop::tests::rename::ime_commit_and_cancel_do_not_finish_rename_at_different_scales（成功） |
| 推奨対応 | 実IMEで候補選択と確定を独立確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実際の候補・再変換・文節操作 |

### 06-11 拡張子変更時の確認

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 拡張子変更時の確認 |
| WPF版の仕様 | 改名用経路に拡張子変更専用の確認なし |
| Rust版の仕様 | 名前の妥当性と差分を検査し処理へ。専用の確認なし |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 両版ともコード上の専用確認は見当たらない。Shell側の実挙動は未確認 |
| 再現手順 | 合成データでa.txtをa.binにする |
| 重要度 | P2 |
| WPF版の根拠 | FileSystemService.Rename.cs:26 RunRenameAsync |
| Rust版の根拠 | src/app.rs:3743 submit |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 拡張子変更の注意表示を仕様として判断 |
| 実装難易度 | 低 |
| 未検証事項 | 関連付け変更を伴う確認画面 |

### 06-12 不正名と予約名の復帰先

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 不正名と予約名の復帰先 |
| WPF版の仕様 | 編集欄を閉じ無効文字等のエラーを通知 |
| Rust版の仕様 | 末尾ドット、予約名、UTF-16長等を事前検査し欄を残す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 誤った入力をその場で直せる |
| 再現手順 | CON.txtまたは末尾ドットを入力 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:4135 RenameItemAsync |
| Rust版の根拠 | src/shell.rs:378 validate_name、app.rs:3719 submit |
| テストの根拠 | rename_rejects_reserved_names_and_invalid_characters（成功） |
| 推奨対応 | 再入力の利点を維持し通知を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 表示言語別のエラー |

### 06-13 同名競合・ロックと再入力

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同名競合・ロックと再入力 |
| WPF版の仕様 | 失敗理由を表示し再試行可能な場合のみ再試行 |
| Rust版の仕様 | 元項目が変わらず画面条件も同じなら入力を復元 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ダイアログとインライン修正の差。上書きしない検査あり |
| 再現手順 | 合成2件を同名にし失敗後の入力を確認 |
| 重要度 | P2 |
| WPF版の根拠 | RenameFeedback.cs:11 RunAsync、FileSystemService.Rename.cs:67 |
| Rust版の根拠 | src/app.rs:3772 rename、同:2895 update |
| テストの根拠 | app::tests::rename_keeps_input_on_conflict_then_reselects_and_opens_the_new_folder（成功） |
| 推奨対応 | 対象が変わった場合の再試行禁止を維持 |
| 実装難易度 | 低 |
| 未検証事項 | 他プロセスの同時置換 |

### 06-14 確定直後のEnter・上下・F2

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 確定直後のEnter・上下・F2 |
| WPF版の仕様 | 既定詳細は処理中のEnterを開かず、旧グリッドは後続操作を予約 |
| Rust版の仕様 | 対象の世代と選択を検査し次のキーを改名後の表示へ渡す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 旧グリッドでの改善を取り込み、既定詳細より早い次操作を受け付ける |
| 再現手順 | 改名を確定し直後に下、F2 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:418 OpenByKeyboard、ExplorerPage.GridRename.cs:35 TryHandleGridRenameEnter |
| Rust版の根拠 | src/app/rename_follow.rs:172 follow_rename_key |
| テストの根拠 | desktop::tests::rename::arrows_keep_their_original_neighbor_then_f2_follows_it_across_resort（成功） |
| 推奨対応 | 競合失敗と別タブ移動の検査を維持 |
| 実装難易度 | 低 |
| 未検証事項 | 大規模な再ソートと連打 |

### 06-15 改名したフォルダーと配下を開く他タブの追従

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 改名したフォルダーと配下を開く他タブの追従 |
| WPF版の仕様 | 操作元を除く左右の全タブで旧パスと配下を新パスへ更新 |
| Rust版の仕様 | タグと操作履歴を記録し、世代が合う操作元1タブを再列挙 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 別タブの現在地を置き換える経路が見つからず旧パスを表示・保存する懸念 |
| 再現手順 | 右でAの子、左で親を開き左からAを改名し右を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:2365 UpdateTabPathsAfterRename |
| Rust版の根拠 | src/app.rs:2936 update、同:2951–2967 |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 同一ウィンドウの全該当タブ・履歴を追従し往復試験 |
| 実装難易度 | 高 |
| 未検証事項 | 別ペインの監視再登録・保存後の復元 |

### 06-16 ファイル監視との競合

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ファイル監視との競合 |
| WPF版の仕様 | 改名中に一覧の更新を抑止 |
| Rust版の仕様 | 編集・処理中の一覧置換を抑止し世代や選択変更で再試行 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の監視試験と改名試験を同時に再現した証拠が不足 |
| 再現手順 | 隔離フォルダーで編集中に別項目を生成し確定 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerViewModel.cs:4143 RenameItemAsync |
| Rust版の根拠 | src/app/watch.rs:303 can_replace、同:407 folder_changed |
| テストの根拠 | app::watch::tests::selection_follows_unchanged_names_and_never_includes_new_entries（成功） |
| 推奨対応 | 改名中の外部通知と完了後の再列挙を組合せる |
| 実装難易度 | 中 |
| 未検証事項 | 同名差替・先行するF5 |

### 06-17 編集位置・スクロール・異なるDPI

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 編集位置・スクロール・異なるDPI |
| WPF版の仕様 | 可視セル外に出た場合は閉じ、可視時はテキスト矩形へ追従 |
| Rust版の仕様 | 開始時に横位置を戻し、可視行の描画領域に編集欄を設置 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 座標と文字位置の合成試験はあるが実モニター間の移動結果は不明 |
| 再現手順 | 横送り後にF2、倍率の異なる画面へ移す |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:128 PositionRenameEditor |
| Rust版の根拠 | src/app.rs:3661 start_rename、view.rs:2439 row |
| テストの根拠 | view::tests::rename_preserves_filename_pixels（成功） ／ rename / shift-end |
| 推奨対応 | 倍率をまたぐ移動と可視範囲外への移動を検査 |
| 実装難易度 | 中 |
| 未検証事項 | 異なるDPIの実ディスプレイ |

## 7 ナビゲーション

### 07-01 タブ単位の戻る・進むと分岐

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ単位の戻る・進むと分岐 |
| WPF版の仕様 | タブの2スタック間を移動。新規訪問成功時に先の履歴を破棄 |
| Rust版の仕様 | タブ別の履歴と現在位置。新規訪問でカーソル後方を切り詰める |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 履歴の独立性と分岐を検査 |
| 再現手順 | A→B→戻る→Cの後に進むを確認 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:710 NavigateHistoryAsync、同:1144 |
| Rust版の根拠 | src/navigation.rs:171 visit、同:198 step |
| テストの根拠 | tabs_keep_independent_histories_and_truncate_forward_entries（成功） ／ back-before / back-after / parent |
| 推奨対応 | 分岐試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 同一パス別表記 |

### 07-02 親ボタンとドライブ直下

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 親ボタンとドライブ直下 |
| WPF版の仕様 | 履歴を使わず直接親へ。ドライブ直下はNavigateToDrivesからホームへ |
| Rust版の仕様 | ローカルドライブ直下のparentはNone。親ボタン無効、Upも遷移なし |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | Backspaceの履歴先頭処理だけはRustもホームへ移る |
| 再現手順 | 合成環境でドライブ直下の親操作を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:738 NavigateToParentDirectory、同:2394 NavigateToDrives |
| Rust版の根拠 | src/navigation.rs:137 parent、view/toolbar.rs:19 enabled |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | ドライブ直下のUp遷移を合わせる |
| 実装難易度 | 低 |
| 未検証事項 | 標準UIでのボタン無効状態 |

### 07-03 親に戻ったときの選択復帰

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 親に戻ったときの選択復帰 |
| WPF版の仕様 | 直前にいた子フォルダーを選びスクロールして表示 |
| Rust版の仕様 | 元の親へ戻る場合は子の名前から再選択し表示域へ |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 各段階の全選択集合を保存する仕様とは別 |
| 再現手順 | 子へ入り戻ってEnter |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.NavigationFocus.cs:92 NavigateWithListFocusAsync |
| Rust版の根拠 | src/app.rs:959 load、同:1225 receive |
| テストの根拠 | app::tests::mouse_history_reselects_child_and_returns_focus_to_the_list（成功） ／ back-before / back-after / parent |
| 推奨対応 | 戻る直後Enterの回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 戻る前に子を改名した場合 |

### 07-04 F5時の選択と表示位置の復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | F5時の選択と表示位置の復元 |
| WPF版の仕様 | 入力やフォルダーが変化していなければ選択集合・主行・縦横位置を復元 |
| Rust版の仕様 | Refreshで縦横位置は移動時だけ初期化する一方、通常の再取得成功時に選択・基点・カーソルを消去 |
| 対応状況 | 動作不良 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 分割左で2件選択しF5。実測でWPFは2件保持、Rustは0件。再読込に通常選択の復元がない |
| 再現手順 | 分割左でSample2を選択しShift＋下で2件選択、F5後の件数を比較 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Refresh.cs:22 RefreshWithViewportCoreAsync |
| Rust版の根拠 | src/app.rs:2149 update、同:947 load、同:1215 receive |
| テストの根拠 | before-f5 / after-f5 |
| 推奨対応 | 再読込前の選択と主行を識別子で照合して復帰 |
| 実装難易度 | 中 |
| 未検証事項 | 再読込中の次入力が優先されるか |

### 07-05 パンくずの階層と現在地

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | パンくずの階層と現在地 |
| WPF版の仕様 | 上位階層から対象タブに移動、現在地から編集 |
| Rust版の仕様 | 上位階層を移動対象にし、現在地を編集へ |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | クリック対象と現在地の役割を区別 |
| 再現手順 | 多段フォルダーの親と末尾を押し分ける |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.NavigationFocus.cs:317 BreadcrumbNavigate_Executed、ExplorerPage.xaml.cs:2449 |
| Rust版の根拠 | src/view.rs:1244 address_bar |
| テストの根拠 | view::tests::clicking_the_current_crumb_edits_while_parent_crumbs_navigate（成功） ／ main |
| 推奨対応 | 同名階層の検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 全仮想パスでの表示 |

### 07-06 パンくずの省略表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | パンくずの省略表示 |
| WPF版の仕様 | ルートと親の間をまず省略し、末尾と親の最小幅を確保 |
| Rust版の仕様 | 末尾から連続して入る分を計算、以前の階層を省略メニューへ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じ幅でルートが残るか異なる |
| 再現手順 | 深いパスで横幅を縮め省略メニューを開く |
| 重要度 | P2 |
| WPF版の根拠 | BreadcrumbLayout.cs:8 Calculate |
| Rust版の根拠 | src/view.rs:1163 visible、同:1178 overflow |
| テストの根拠 | view::tests::breadcrumb_overflow_lists_every_hidden_parent_and_navigates_only_on_choice（成功） |
| 推奨対応 | ルートを残す条件を検討 |
| 実装難易度 | 低 |
| 未検証事項 | 高倍率・極端な狭幅 |

### 07-07 アドレスバーの無効なパス

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | アドレスバーの無効なパス |
| WPF版の仕様 | 移動失敗ならダイアログ後に入力を戻して全選択 |
| Rust版の仕様 | フォーカスが移っていなければ再入力へ戻しエラーを表示 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通知方式の違い。履歴確定を成功まで待つ |
| 再現手順 | 未作成の子パスを直接入力 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:2571 PathTextBox_KeyDown |
| Rust版の根拠 | src/app/commands.rs:412 finish_address |
| テストの根拠 | app::commands::tests::address_failure_keeps_the_input_unless_focus_has_moved（成功） |
| 推奨対応 | 失敗内容と再編集の分かりやすさを確認 |
| 実装難易度 | 低 |
| 未検証事項 | 拒否と存在しないパスの区別 |

### 07-08 相対パスと引用符

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 相対パスと引用符 |
| WPF版の仕様 | アドレス入力はTrim後にPath.GetFullPathで正規化。選択タブ基準の引数なし |
| Rust版の仕様 | 引用符を外しアクティブタブの現在地から相対解決 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じ相対指定でも起点が変わり得る |
| 再現手順 | 合成ツリー内で引用符付き相対名を入力 |
| 重要度 | P2 |
| WPF版の根拠 | NavigationPathIdentity.cs:11 Normalize、ExplorerViewModel.cs:681 |
| Rust版の根拠 | src/app/commands.rs:80 resolve |
| テストの根拠 | app::commands::tests::quoted_paths_are_resolved_in_the_active_pane（成功） |
| 推奨対応 | タブ起点の解決規則を説明 |
| 実装難易度 | 低 |
| 未検証事項 | ドライブ相対パスの個別動作 |

### 07-09 環境変数入りパス

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 環境変数入りパス |
| WPF版の仕様 | tag:とshell:を除きEnvironmentで展開 |
| Rust版の仕様 | 仮想場所判定後にパーセント区切りを展開、未定義は元の表記 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 既知の仮想場所と未定義・連続指定を一括比較した証拠なし |
| 再現手順 | 隔離環境の合成変数で親を指定 |
| 重要度 | P2 |
| WPF版の根拠 | NavigationPathIdentity.cs:7 ExpandNavigationVariables |
| Rust版の根拠 | src/app/commands.rs:85 resolve |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | テスト用環境変数で文字列解決を比較 |
| 実装難易度 | 低 |
| 未検証事項 | 未定義・隣接記号・展開後の引用符 |

### 07-10 ファイルパスの直接指定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ファイルパスの直接指定 |
| WPF版の仕様 | パス存在検査後にディレクトリ移動経路へ渡す |
| Rust版の仕様 | アドレス入力時のみファイルを判別し、開かず親の該当行を選ぶ |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ファイルを自動実行せず所在を表示する専用処理 |
| 再現手順 | 合成テキストファイルをフルパス入力 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:684 TryNavigateToPathAsync、FileSystemService.cs:223 IsValidPath |
| Rust版の根拠 | src/app.rs:1036 load |
| テストの根拠 | app::commands::tests::address_can_reveal_a_file_without_opening_it（成功） |
| 推奨対応 | 安全な所在表示を維持 |
| 実装難易度 | — |
| 未検証事項 | リンク先と権限エラー |

### 07-11 選択パスのコピー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 選択パスのコピー |
| WPF版の仕様 | 単一選択時にステータスからフルパスをコピー |
| Rust版の仕様 | ステータスを右クリックし単一パスをコピー |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | メニューからクリップボードを経て文字列を照合する試験未確認 |
| 再現手順 | 単一選択し下端の表示パスを右クリック |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.Status.cs:32 CopyStatusPath |
| Rust版の根拠 | src/app.rs:2460 update、view.rs:2634 status_bar |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 隔離クリップボードでUnicodeを照合 |
| 実装難易度 | 低 |
| 未検証事項 | 長いパスと特殊文字 |

### 07-12 長いパス・UNCの階層

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 長いパス・UNCの階層 |
| WPF版の仕様 | 絶対パス化とディレクトリ列挙。ネットワーク親は専用判定 |
| Rust版の仕様 | ローカルとUNCの拡張接頭辞を分け共有ルートの親も保持 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | ローカル長名とUNC文字列は試験あり。実共有の列挙は別 |
| 再現手順 | ローカル合成長名と接続しないUNC解析を分ける |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:757 GetParentNavigationPath、NavigationPathIdentity.cs:11 |
| Rust版の根拠 | src/entries.rs:384 extended、navigation.rs:137 parent |
| テストの根拠 | unicode_metadata_and_long_paths（成功） |
| 推奨対応 | 専用共有の長いパスで確認 |
| 実装難易度 | 中 |
| 未検証事項 | 長い実UNCと認証 |

### 07-13 非同期移動の競合と取消

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 非同期移動の競合と取消 |
| WPF版の仕様 | 要求の版とキャンセルトークンで古い結果を棄却 |
| Rust版の仕様 | 再移動で前のタスクを中止し、タブ別世代が古い結果を無視 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 遅延した結果を現在の一覧に適用しない |
| 再現手順 | 遅い合成一覧の読み込み中に別の場所を選ぶ |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:906 NavigateToDirectoryAsync、同:727 NavigateHistoryAsync |
| Rust版の根拠 | src/app.rs:979 load、同:1147 receive |
| テストの根拠 | late_results_are_rejected_per_tab（成功） |
| 推奨対応 | 遅着とホーム移動の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実共有の応答遅延 |

### 07-14 ネットワーク検索中の戻る

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ネットワーク検索中の戻る |
| WPF版の仕様 | 検索中も戻るを有効にして未確定の検索だけを中止 |
| Rust版の仕様 | 戻るボタンの有効条件は履歴の有無。検索だけをやめる分岐を確認できず |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 履歴先頭では検索待ちを同じ戻る操作で解除できない懸念 |
| 再現手順 | 模擬応答を保留し先頭で戻るの有効状態を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerViewModel.Navigation.cs:35 CancelPendingNetworkSearch、ExplorerViewModel.cs:369 |
| Rust版の根拠 | src/view/toolbar.rs:18 enabled、app.rs:2129 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 待機中の取消を通常の履歴遷移から分離 |
| 実装難易度 | 中 |
| 未検証事項 | サーバー一覧要求中のキャンセル |

### 07-15 共有フォルダーを開く処理の45秒期限

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 共有フォルダーを開く処理の45秒期限 |
| WPF版の仕様 | 45秒制限、失敗時に移動先を履歴へ確定しない |
| Rust版の仕様 | UNC・既知の割当を分け45秒制限、成功時だけ履歴確定 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 拒否・時間切れの合成試験あり。実認証や実際の共有遅延は別 |
| 再現手順 | 合成の拒否結果を戻して元の一覧と進むを照合 |
| 重要度 | P1 |
| WPF版の根拠 | NetworkBrowserService.cs:12 EnumerationTimeout、ExplorerViewModel.cs:1087 |
| Rust版の根拠 | src/app/network_load.rs:77 limit、app.rs:1164 receive |
| テストの根拠 | app::network_load::tests::denied_or_timed_out_share_keeps_existing_list_and_history_for_retry（成功） |
| 推奨対応 | 許可された検証用共有で再試行を比較 |
| 実装難易度 | 中 |
| 未検証事項 | 実機の認証・中断・タイムアウト |

### 07-51 ターミナル既定起動の探索順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ターミナル既定起動の探索順 |
| WPF版の仕様 | PowerShell 7をPATHも含め検索し5.1、見つからなければcmdに切替 |
| Rust版の仕様 | 既知の場所からPowerShellをプロファイル無効で起動し次にWindows Terminalを試す。既定起動ではcmdに進まない |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 独自配置のpwshとPowerShellプロファイル、PowerShell非導入時の既定アプリが異なる |
| 再現手順 | 起動候補を模擬しPowerShell 7と5.1がともにない場合の次候補を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Services/TerminalLauncher.cs:11 OpenAsync、Helpers/PowerShellPathHelper.cs:46 FindPowerShellPath |
| Rust版の根拠 | src/shell/terminal.rs:30 launch |
| テストの根拠 | shell::terminal::tests::prefers_pwsh_and_never_interprets_the_directory_as_a_command（成功） |
| 推奨対応 | 探索順とプロファイル設定を明示し起動失敗時の代替先を検証 |
| 実装難易度 | 低 |
| 未検証事項 | 実ターミナルの起動とUNCの作業場所 |

### 07-52 コマンド欄でのパス単独入力

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | コマンド欄でのパス単独入力 |
| WPF版の仕様 | ドライブ絶対パス・相対パス・UNC・環境変数・仮想場所を単独入力するとcdとして処理 |
| Rust版の仕様 | コマンド欄は先頭トークンを命令名として解釈。移動にはcdを指定し、パスの直接入力はアドレス欄で可能 |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | コマンド欄へパスだけを貼り付ける従来の移動手順を使えない |
| 再現手順 | コマンド欄で先頭の記号を消し検証用の絶対パスだけを確定 |
| 重要度 | P1 |
| WPF版の根拠 | Services/CommandBarService.cs:441 ParseInput、Services/CommandBarService.cs:625 IsPathInput |
| Rust版の根拠 | src/app/commands.rs:454 execute_here、src/app.rs:3740 submit |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 従来の直接パス判定をコマンド解析前に追加 |
| 実装難易度 | 中 |
| 未検証事項 | 引用符・空白・ペイン接頭辞の組合せ |

### 07-53 組み込みコマンドの別名

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 組み込みコマンドの別名 |
| WPF版の仕様 | chdir・goto・up・parent・md・cp・rm・ps・wt・sel・nt・reload等を正式名と同一処理に登録 |
| Rust版の仕様 | 正式名中心の分岐でこれらの別名は未登録。helpや候補も正式名中心 |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 既存の短縮入力は不明コマンドになる。WPFで未実装のgrepは不足に含めない |
| 再現手順 | 同じ通常フォルダーでupとparent、reloadを個別に入力 |
| 重要度 | P2 |
| WPF版の根拠 | Services/CommandBarService.cs:106 RegisterCommands、Services/CommandBarService.cs:420 RegisterCommand |
| Rust版の根拠 | src/app/commands.rs:7 COMMANDS、src/app/commands.rs:454 execute_here |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 別名を正式名に変換し候補と実行を共通化 |
| 実装難易度 | 低 |
| 未検証事項 | 別名とペイン指定文字の衝突 |

### 07-54 openコマンドの起動先

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | openコマンドの起動先 |
| WPF版の仕様 | explorerの別名。引数省略で現在地、指定時はそのパスをexplorer.exeへ渡す |
| Rust版の仕様 | 対象パスが必要でOpenRecentから既定の開く操作を実行。explorerは別の命令 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 同じ語でも起動経路が異なり、引数なしで現在地を開けない |
| 再現手順 | コマンド欄でopenだけを実行し次に合成テキストのパスを指定 |
| 重要度 | P1 |
| WPF版の根拠 | Services/CommandBarService.cs:345 RegisterCommands、Services/CommandBarService.cs:1502 ExecuteExplorer |
| Rust版の根拠 | src/app/commands.rs:474 execute_here、src/app.rs:2115 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 旧openとの意味の違いを案内し現在地の省略指定を扱う |
| 実装難易度 | 低 |
| 未検証事項 | ファイル種別ごとの既定アプリ動作 |

## 8 タブとグループ

### 08-01 横タブ・縦タブの切替

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 横タブ・縦タブの切替 |
| WPF版の仕様 | 上部とサイドを切替 |
| Rust版の仕様 | 横スクロール帯と縦リストを切替 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 両方の配置に見出しとタブ操作を接続 |
| 再現手順 | 各配置でタブを並べ替える |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:133 ChangeTabDisplayMode |
| Rust版の根拠 | src/view/tabs.rs:216 draw |
| テストの根拠 | app::tests::tab_drag_uses_tab_ids_in_both_layouts（成功） ／ r-de-toggle / r-de-reverse / r-de-restart、main |
| 推奨対応 | 両配置の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 両ペインの切替同期は09系 |

### 08-02 新規タブの位置とグループ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 新規タブの位置とグループ |
| WPF版の仕様 | 横は元の直後かロック領域の後で所属を継承。縦の追加位置は設定で切替 |
| Rust版の仕様 | 横は末尾。縦で設定時に直後へ入れるが新規タブは未所属 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 中央タブから追加した時の位置と所属が変わる |
| 再現手順 | 3件の中央をグループ化して＋を押す |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:761 CreateNewTab、同:791 CreateNewSideTab、同:825 InsertTabCopy |
| Rust版の根拠 | src/app.rs:3323 add_tab |
| テストの根拠 | ctrl-t |
| 推奨対応 | 複製と新規追加の挿入規則を分けて照合 |
| 実装難易度 | 中 |
| 未検証事項 | ロード中・ロック中の追加 |

### 08-03 複製時の表示状態

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複製時の表示状態 |
| WPF版の仕様 | 現在地と所属を引き継いだ新しいタブ |
| Rust版の仕様 | 加えて表示・ソート・絞り込み・フォント・プレビューと座標も引継ぎ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 絞り込みやスクロールが残る |
| 再現手順 | 絞り込み後に中ほどまで移動して複製 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1936 DuplicateTab、同:810 CreateTabFrom |
| Rust版の根拠 | src/app/tabs.rs:219 tab_command |
| テストの根拠 | app::tabs::tests::duplicating_a_tab_keeps_the_view_until_the_listing_is_ready（成功） |
| 推奨対応 | 複製時に保持する項目を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 保存済み設定の上書き |

### 08-04 単一タブを閉じる

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一タブを閉じる |
| WPF版の仕様 | ロックと各ペインの最後の1件を保護 |
| Rust版の仕様 | Ctrl＋W・中クリック・メニューとも未ロックで複数ある場合だけ閉じる |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 追加されたRustタブをCtrl＋Wで閉じる操作も実画面で確認 |
| 再現手順 | 2件目のタブでCtrl＋W |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1054 CloseTabCore |
| Rust版の根拠 | src/app.rs:2196 update |
| テストの根拠 | app::tests::tab_header_double_click_locks_and_protects_the_selected_tab（成功） ／ r-ctrl-t後にCtrl＋W |
| 推奨対応 | 保護条件の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 最終タブの物理キー操作 |

### 08-05 閉じた後の次の選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 閉じた後の次の選択 |
| WPF版の仕様 | 同グループの次・前を優先してから隣接へ |
| Rust版の仕様 | 選択位置の次か末尾の前を選びswitchで展開 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 群の末尾を閉じると別グループにフォーカスが移り得る |
| 再現手順 | 同群A・Bと別群Cを置きBを閉じる |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1128 FindTabAfterRemoval |
| Rust版の根拠 | src/app.rs:3337 remove_tab |
| テストの根拠 | app::tabs::tests::lock_reorder_duplicate_and_close_keep_selected_id（成功） ／ r-ctrl-t後にCtrl＋W |
| 推奨対応 | 同一グループ優先と展開条件を検討 |
| 実装難易度 | 低 |
| 未検証事項 | 閉じた直後の一覧フォーカス |

### 08-06 閉じたタブの履歴と復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 閉じたタブの履歴と復元 |
| WPF版の仕様 | 20件まで保持。移動成功後に復元、失敗時は記録維持 |
| Rust版の仕様 | 左右共用20件。読み込み成功時だけ反映し失敗で再試行可能 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 上限と失敗時の保持を照合 |
| 再現手順 | 合成タブを閉じ復元失敗後に再試行 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.ClosedTabs.cs:33 RecordClosedTab、同:63 RestoreClosedTab |
| Rust版の根拠 | src/app.rs:641 ClosedTabs::record、同:3372 restore_tab |
| テストの根拠 | desktop::tests::closed_tabs::failed_cross_pane_restore_keeps_the_entry_and_ignores_unrelated_results（成功） |
| 推奨対応 | 失敗と再試行の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 認証を伴う復元 |

### 08-07 ロックの順序・移動先保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ロックの順序・移動先保護 |
| WPF版の仕様 | ロックを先頭へまとめ、移動を別タブへ転送 |
| Rust版の仕様 | IDで選択を保ちながら整列し、遷移成功後だけ追加 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 初期復元した横タブでロック済みAlphaがルートより先になることも両版で観察 |
| 再現手順 | ロックしたタブで別場所へ移動 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:985 SetTabLocked、ExplorerPageViewModel.Navigation.cs:12 RedirectLockedNavigation |
| Rust版の根拠 | src/app/groups.rs:56 normalize_tabs、app/tabs.rs:268 finish_redirect |
| テストの根拠 | app::tabs::tests::locked_navigation_preserves_history_on_failure_and_success（成功） ／ main |
| 推奨対応 | ロック中の失敗試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実共有への転送 |

### 08-08 同一ペインのタブ並べ替え

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同一ペインのタブ並べ替え |
| WPF版の仕様 | 元タブと宛先位置から移動、ロックの順序を保護 |
| Rust版の仕様 | 同じロック状態の宛先をID照合し移動、所属を正規化 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 横・縦の基本移動を検査 |
| 再現手順 | 左右のタブをドラッグで入れ替える |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1145 ReorderTab |
| Rust版の根拠 | src/view/tabs.rs:362 reorder、app.rs:2230 update |
| テストの根拠 | app::tests::tab_drag_uses_tab_ids_in_both_layouts（成功） |
| 推奨対応 | IDでの再検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 群の端は別項 |

### 08-09 縦タブの末尾へのドロップ・端送り

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 縦タブの末尾へのドロップ・端送り |
| WPF版の仕様 | 末尾追加領域と上下24内の自動送りがある |
| Rust版の仕様 | 同一ペインでは宛先タブのない場所で移動処理を返す。端送りの明示処理なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 空白での末尾追加や多数タブでの長距離移動が難しい |
| 再現手順 | 30件開き先頭を下端・最終行の下へ移す |
| 重要度 | P2 |
| WPF版の根拠 | SideTabStrip.xaml.cs:540 ScrollDuringDrag、同:550 Tabs_Drop |
| Rust版の根拠 | src/view/tabs.rs:424 reorder |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 末尾の領域と自動送りを検討 |
| 実装難易度 | 中 |
| 未検証事項 | 実ポインターの連続ドラッグ |

### 08-10 別ウィンドウへのタブ転送

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 別ウィンドウへのタブ転送 |
| WPF版の仕様 | 転送データを検証し、成立時だけ元から除外 |
| Rust版の仕様 | 切離しと既存プロセスへの移動に受領応答を使用 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 内部の応答・失敗復帰試験あり。実ウィンドウ間の入力は独立確認が必要 |
| 再現手順 | 隔離した2窓間でタブを移動 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.TabTransfer.cs:20 ImportTransferredTab、同:41 RemoveTransferredTab |
| Rust版の根拠 | src/app/tabs.rs:108 launch_tab、view/tabs.rs:415 reorder |
| テストの根拠 | app::tests::window_move_waits_for_confirmation_and_preserves_changed_tabs（成功） |
| 推奨対応 | 複数ウィンドウで正負座標を再確認 |
| 実装難易度 | 中 |
| 未検証事項 | 異なるDPIと異常終了 |

### 08-11 グループ作成と解除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | グループ作成と解除 |
| WPF版の仕様 | 作成後に編集ポップアップを開く。解除でタブを残す |
| Rust版の仕様 | 作成確定後に所属を設定。解除時は該当ペインの閉じた履歴も整理 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 新規編集をキャンセルした時に作成済みかどうかが変わる |
| 再現手順 | 新しいグループに追加して編集を取消 |
| 重要度 | P2 |
| WPF版の根拠 | TabGroupMenus.cs:36 CreateTabMenu、同:64 CreateGroupMenu |
| Rust版の根拠 | src/app/tabs.rs:205 tab_command、view/groups.rs:117 show |
| テストの根拠 | app::groups::tests::groups_keep_selection_and_locks_when_moving_closing_and_restoring（成功） |
| 推奨対応 | キャンセル後のグループ残存を比較 |
| 実装難易度 | 低 |
| 未検証事項 | WPF側のキャンセル後の見た目 |

### 08-12 グループ名と色

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | グループ名と色 |
| WPF版の仕様 | 候補色と既存色を提示し選択中もプレビュー |
| Rust版の仕様 | 80文字上限・空白名抑止、候補と自由なRGB編集 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 入力制約と色の選び方が変わる |
| 再現手順 | 80文字超を入れ色を変えて取消 |
| 重要度 | P2 |
| WPF版の根拠 | TabGroupMenus.cs:156 BuildEditor |
| Rust版の根拠 | src/view/groups.rs:53 show |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 文字上限と色プレビューを案内 |
| 実装難易度 | 低 |
| 未検証事項 | 長い名称の切れと既存色の再保存 |

### 08-13 グループ間の所属移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | グループ間の所属移動 |
| WPF版の仕様 | メニューから既存グループへ追加・解除 |
| Rust版の仕様 | assignで移動先を展開し、タブを連続配置 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ロックと選択を維持して移す |
| 再現手順 | 2グループ間で1件を移す |
| 重要度 | — |
| WPF版の根拠 | TabGroupMenus.cs:41 CreateTabMenu |
| Rust版の根拠 | src/app/groups.rs:80 assign |
| テストの根拠 | app::groups::tests::groups_keep_selection_and_locks_when_moving_closing_and_restoring（成功） |
| 推奨対応 | 移動と解除の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実メニュー操作 |

### 08-14 縦タブの群開閉と上下操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 縦タブの群開閉と上下操作 |
| WPF版の仕様 | 表示可能な見出しをたどり折りたたみ配下を飛ばす |
| Rust版の仕様 | 表示行と見出しのIDを保持し、Enterで展開 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 35件追加した試験で開閉・上下移動を照合 |
| 再現手順 | 閉じた群に上下で移りEnter |
| 重要度 | — |
| WPF版の根拠 | SideTabStrip.xaml.cs:160 Tabs_PreviewKeyDown |
| Rust版の根拠 | src/view/tabs.rs:157 handle |
| テストの根拠 | app::tests::vertical_arrows_focus_headers_skip_collapsed_members_and_keep_scroll（成功） |
| 推奨対応 | 多数タブでの検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 支援技術のフォーカス |

### 08-15 タブのツールチップ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブのツールチップ |
| WPF版の仕様 | パスと割り当て済みタグ名を改行表示 |
| Rust版の仕様 | パスを表示。タグは見出し上のバッジのみ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | ホバー時の複数タグ一覧が欠ける |
| 再現手順 | 複数タグのあるフォルダータブをホバー |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerTab.cs:56 TagToolTip、SideTabStrip.xaml:225 |
| Rust版の根拠 | src/view/tabs.rs:598 item |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | パスとタグを両方読み取れるようにする |
| 実装難易度 | 低 |
| 未検証事項 | 長いタグと色覚補助 |

### 08-16 タブ選択履歴

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ選択履歴 |
| WPF版の仕様 | 最大100件。移動・分岐・閉じる操作を管理 |
| Rust版の仕様 | 100件までのID履歴をペインごとに保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | フォルダー履歴と独立 |
| 再現手順 | A→B→Cからタブ履歴を戻しDを選ぶ |
| 重要度 | — |
| WPF版の根拠 | TabSelectionHistory.cs:5 Capacity、ExplorerPageViewModel.TabHistory.cs:87 NavigateTabHistory |
| Rust版の根拠 | src/tab_history.rs:35 select、同:47 close |
| テストの根拠 | tab_history::tests::branch_close_and_step（成功） |
| 推奨対応 | 履歴分岐試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 除去直後の同一タブ再選択 |

### 08-17 多数タブの縦横位置・一覧選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 多数タブの縦横位置・一覧選択 |
| WPF版の仕様 | 縦タブ位置を維持し切替先の一覧位置を復元 |
| Rust版の仕様 | 縦位置・長いタイトルの横移動を分離し各タブの選択を保持。描画は全タブを反復 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 35件追加の合成試験はあるが、大量タブ時の実際の位置・応答性は未確認 |
| 再現手順 | 長い名前を多数開き下部でタブを閉じる |
| 重要度 | P2 |
| WPF版の根拠 | SideTabStrip.xaml.cs:397 ScrollChanged、ExplorerPage.NavigationFocus.cs:165 RememberTabFileListScroll |
| Rust版の根拠 | src/view/tabs.rs:269 draw、app.rs:3450 switch |
| テストの根拠 | app::tests::vertical_arrows_focus_headers_skip_collapsed_members_and_keep_scroll（成功） |
| 推奨対応 | 実キーの連続移動と削除を確認 |
| 実装難易度 | 中 |
| 未検証事項 | 数百件での応答と横送り |

### 08-18 タブ上へのファイルドロップとホバー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ上へのファイルドロップとホバー |
| WPF版の仕様 | 先に離せば転送、700ms滞留で対象タブを開く |
| Rust版の仕様 | 対象タブのフォルダーを検査、600ms後に切替 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 切替が100ms早い。反対ペインは09-09で評価 |
| 再現手順 | 同ペインで非選択タブ上に約650ms滞留 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.TabFileDrop.cs:36 HandleTabFileDrag、同:152 StartTabFileHoverTimer |
| Rust版の根拠 | src/view/file_drag.rs:81 target、同:277 update |
| テストの根拠 | app::tests::hover_switch_keeps_the_original_drag_source（成功） |
| 推奨対応 | 切替待ちの統一を検討 |
| 実装難易度 | 低 |
| 未検証事項 | 物理ドラッグの閾値 |

## 9 分割ペイン

### 09-01 初回の分割と右ペインの場所

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 初回の分割と右ペインの場所 |
| WPF版の仕様 | 左に既存タブを移し右が空なら選択中の左タブを基に作成 |
| Rust版の仕様 | 右が未作成ならホームを訪問した新規ペインを作る |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 最初の分割で右も同じフォルダーになるとは限らない |
| 再現手順 | 単一の合成フォルダーから初めて分割 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.cs:413 ToggleSplitPaneCore、同:783 CreateNewRightPaneTab |
| Rust版の根拠 | src/desktop.rs:163 enable_right、app/panes.rs:5 other_pane |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 右側の初期位置の仕様を揃える |
| 実装難易度 | 低 |
| 未検証事項 | 保存済みの右ペインがない初回 |

### 09-02 分割解除と右側の再表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割解除と右側の再表示 |
| WPF版の仕様 | 左の選択を単一側へ戻し、非表示の右タブを次の分割まで保持 |
| Rust版の仕様 | 右の編集・監視を止めて非表示にし、再分割で再利用 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 復元形式の試験あり。隠れた右の未読込タブを初表示する一連の動作は未確認 |
| 再現手順 | 右で複数タブを選び分割解除、再起動後に再分割 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:423 ToggleSplitPaneCore、同:459 |
| Rust版の根拠 | src/desktop.rs:229 action、同:163 enable_right |
| テストの根拠 | interop::tests::restore::unsupported_path_does_not_shift_metadata_or_discard_hidden_right（成功） |
| 推奨対応 | 解除→再起動→再分割で左右の選択と内容確認 |
| 実装難易度 | 中 |
| 未検証事項 | 右タブの初回読み込みと監視再開 |

### 09-03 操作側の識別と右クリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 操作側の識別と右クリック |
| WPF版の仕様 | 一覧のフォーカスや押下位置で操作側を決定。縦タブの右クリック時は維持 |
| Rust版の仕様 | 押下ボタンを限定せずペイン矩形から操作側を決定 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 反対側の縦タブを右クリックすると後続ショートカットの対象が変わる可能性 |
| 再現手順 | 左で選択し右の縦タブを右クリック、閉じてF5 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:11017 SplitPaneContent_PreviewMouseDown |
| Rust版の根拠 | src/desktop.rs:513 raw_input_hook、view.rs:760 draw_main |
| テストの根拠 | desktop::tests::side_buttons_follow_the_history_of_the_pane_and_tab_under_the_pointer（成功） |
| 推奨対応 | 非選択側の右クリック後の入力先を確認 |
| 実装難易度 | 中 |
| 未検証事項 | メニューを閉じた直後のキー宛先 |

### 09-04 分割幅の操作と最小幅

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割幅の操作と最小幅 |
| WPF版の仕様 | 左右等分を基に幅4の境界をドラッグ |
| Rust版の仕様 | 幅6の境界、10～90％に制限し狭幅は各側340を目安に補正 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 極端に寄せた際の幅とドラッグ領域が異なる |
| 再現手順 | 左右端に仕切りを寄せる |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:2795 SplitPaneGridSplitter |
| Rust版の根拠 | src/desktop.rs:406 layout、同:413 resize |
| テストの根拠 | desktop::tests::resizing_never_overlaps_panes_or_divider（成功） |
| 推奨対応 | 狭幅で操作欄が隠れないか確認 |
| 実装難易度 | 低 |
| 未検証事項 | 多言語・高倍率の最小幅 |

### 09-05 分割位置の保存

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割位置の保存 |
| WPF版の仕様 | タブ保存時に分割幅の永続化項目を確認できず |
| Rust版の仕様 | Rustのセッションに千分率で保存、復元時に範囲を補正 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同一版での再起動時に比率を引き継げる |
| 再現手順 | 比率を6対4にし再起動 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1019 SaveTabSession、ExplorerPage.xaml:2762 |
| Rust版の根拠 | src/desktop.rs:215 session、session.rs:402 parse |
| テストの根拠 | session::tests::roundtrip_window_home_unicode_and_display_settings（成功） |
| 推奨対応 | 共通設定と独自の比率保存を区別 |
| 実装難易度 | — |
| 未検証事項 | WPF経由の往復 |

### 09-06 ペイン別タブとナビゲーション履歴

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ペイン別タブとナビゲーション履歴 |
| WPF版の仕様 | 左右別の選択タブが個別にパスと履歴を管理 |
| Rust版の仕様 | ペイン別ExplorerとタブIDで現在地・履歴を管理 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 左右の履歴ボタンの対象を独立して照合 |
| 再現手順 | 左右で別の場所に進み片側だけ戻す |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1014 CloseSelectedTab、ExplorerPage.NavigationFocus.cs:293 NavigationButton_Click |
| Rust版の根拠 | src/desktop.rs:176 active、app/panes.rs:5 other_pane |
| テストの根拠 | desktop::tests::side_buttons_follow_the_history_of_the_pane_and_tab_under_the_pointer（成功） ／ back-before / back-after / parent、split |
| 推奨対応 | 両側の移動を交互に検査 |
| 実装難易度 | — |
| 未検証事項 | 同一UNCを開いた場合 |

### 09-07 ペイン別グループと一括移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ペイン別グループと一括移動 |
| WPF版の仕様 | 左右でグループを区別し、移動前の構成を退避 |
| Rust版の仕様 | 全メンバーを事前検査し宛先の空きIDを割当 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じ番号でも相手のグループと同一視しない |
| 再現手順 | 両側に同番号の群を作り群ごと移動 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.PaneTabs.cs:37 MoveTabGroupToPane |
| Rust版の根拠 | src/app/panes.rs:64 move_to |
| テストの根拠 | app::panes::tests::group_transfer_preflights_all_members_and_keeps_destination_group_distinct（成功） |
| 推奨対応 | ID衝突と部分失敗検査を維持 |
| 実装難易度 | — |
| 未検証事項 | 実際のドラッグによる並び |

### 09-08 左右のコピー・切り取り・貼り付け

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 左右のコピー・切り取り・貼り付け |
| WPF版の仕様 | 対象ペインの選択を取得し貼り付け先のタブを決める |
| Rust版の仕様 | アクティブ側の履歴から親を取得。切り取り情報を両側で共有 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 切り取り状態に試験あり。左右の実キー入力から転送先の再選択までの証拠が不足 |
| 再現手順 | 左で合成ファイルを選び右に貼り付けて比較 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml.cs:3317 ExplorerPage_PreviewKeyDown、同:3424 |
| Rust版の根拠 | src/app.rs:3941 action、同:3995、desktop.rs:639 ui |
| テストの根拠 | app::cut::tests::cut_opacity_is_limited_to_the_original_folder（成功） |
| 推奨対応 | 専用データで両方向のコピー・移動を確認 |
| 実装難易度 | 中 |
| 未検証事項 | OSクリップボードから両側の表示更新 |

### 09-09 左右をまたぐファイルの直接ドラッグ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 左右をまたぐファイルの直接ドラッグ |
| WPF版の仕様 | OLEで一覧からドラッグし他ペインの一覧やタブで受信 |
| Rust版の仕様 | 当該ペインの一覧・タブだけを対象照合。ウィンドウ外でOLE準備、両面の後処理はタブ移動のみ |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | ウィンドウ内を直接横切って反対ペインへ渡す経路を確認できない。外部OLE受信とは別 |
| 再現手順 | 合成2フォルダーを左右に置きウィンドウ外へ出ず反対の一覧へドラッグ |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.DragDrop.cs:119 FileDragMouseMove、同:177 DetailsDrop |
| Rust版の根拠 | src/view.rs:959 draw_main、view/file_drag.rs:81 target・同:239 update、desktop.rs:388 panes |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 両ペインの対象領域を共有し越境入力試験を追加 |
| 実装難易度 | 高 |
| 未検証事項 | 実ウィンドウ内の直接ドロップと再進入の違い |

### 09-10 左右のタブ移動とロック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 左右のタブ移動とロック |
| WPF版の仕様 | 挿入位置などの条件を満たせばロック中の単独タブも許可 |
| Rust版の仕様 | 単独ロック中は拒否。移せる場合は選択・履歴・一覧を保持 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 最後の1件を移すと両版ともホームを補完。ロック中の条件に差 |
| 再現手順 | ロックした1件を反対側の空き部分へ移す |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.PaneTabs.cs:11 CanMoveTabToPane、同:100 |
| Rust版の根拠 | src/app/panes.rs:80 move_to |
| テストの根拠 | app::panes::tests::move_preserves_history_selection_and_list_without_copying（成功） |
| 推奨対応 | ロックの意味と許可範囲を決定 |
| 実装難易度 | 中 |
| 未検証事項 | ロックした群全体と単独の操作 |

### 09-11 分割線上へのタブドロップ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割線上へのタブドロップ |
| WPF版の仕様 | 横タブを分割線に落とすと反対側へ転送 |
| Rust版の仕様 | 相手のタブ帯の領域内に限る |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 仕切り中央を受け付ける経路がない |
| 再現手順 | 横タブを仕切り中央へドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:8730 PaneSplitter_Drop |
| Rust版の根拠 | src/view/tabs.rs:78 transfer_tabs、desktop.rs:406 layout |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 境界上の移動を追加するか操作案内 |
| 実装難易度 | 中 |
| 未検証事項 | 物理DPIの境界座標 |

### 09-12 左右の縦タブ配置と復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 左右の縦タブ配置と復元 |
| WPF版の仕様 | 表示モードは左右共通のバインド |
| Rust版の仕様 | WPF取込時は両側に適用。実行中のVertical更新は片側の状態を変更しsync_settingsで配布しない |
| 対応状況 | 動作不良 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 縦→横で左だけ横、再起動後は両側横、横→縦で左だけ縦を実測。初回復元は正常 |
| 再現手順 | 横で分割後に片側で縦表示へ切替、反対側を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml:2771,2833 DisplayMode |
| Rust版の根拠 | src/interop/tabs.rs:301 restore、app.rs:2204 update、app/panes.rs:23 sync_settings |
| テストの根拠 | interop::tests::restore::orphan_group_keeps_both_panes_and_protects_source（成功） ／ r-de-toggle / r-de-reverse / r-de-restart、split |
| 推奨対応 | 切替中の左右同期も含め復元と別に検査 |
| 実装難易度 | 中 |
| 未検証事項 | 右側を操作中の切替、設定画面からの変更 |

### 09-13 分割状態のセッション復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割状態のセッション復元 |
| WPF版の仕様 | ペインごとにパス、選択位置、ロック、グループを対応づけて保存 |
| Rust版の仕様 | 分割の表示状態と左右のタブを取込み、非表示側も保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 対応する合成セッションでの復元規則を評価。保存先・破損データは23系 |
| 再現手順 | 合成分割セッションで選択中のタグタブを再読込 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1762 RestoreTabs |
| Rust版の根拠 | src/desktop.rs:591 ui、app.rs:1794 restore_with_prefetch |
| テストの根拠 | interop::tests::restore::split_tag_at_left_index_12_survives_save_and_restart_without_a_tag_db（成功） ／ session-1～3.json ／ split |
| 推奨対応 | タグを含む分割の再起動試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実パッケージでの左右表示 |

### 09-14 分割時の操作履歴と二重実行防止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割時の操作履歴と二重実行防止 |
| WPF版の仕様 | 共通のUndoRedoServiceが実行中ならCtrl＋Z／Yを消費 |
| Rust版の仕様 | journalを共有して左右から同時に履歴操作を開始できないようにする |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 別窓の履歴は独立。左右での取り消し・やり直しを照合 |
| 再現手順 | 片側で作成し逆側でUndoして戻す |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:4198 ListView_PreviewKeyDown |
| Rust版の根拠 | src/app/panes.rs:12 other_pane、app.rs:3469 keyboard |
| テストの根拠 | app::panes::tests::undo_and_redo_share_a_window_but_not_another_window（成功） |
| 推奨対応 | 同時実行拒否の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | IME編集時の誤伝播 |

### 09-15 キーボードのフォーカス移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | キーボードのフォーカス移動 |
| WPF版の仕様 | 一覧のキーボードフォーカス取得時に所属ペインをアクティブへ切替 |
| Rust版の仕様 | raw_input_hookは直前のアクティブ側へ送信し、押下座標などで切替 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ポインターなしで入力欄・一覧間を移動した時の対象ペインは未確認 |
| 再現手順 | マウスを使わず反対側へフォーカスし更新先を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml.cs:2974 FileList_KeyboardFocusWithinChanged |
| Rust版の根拠 | src/desktop.rs:503 raw_input_hook |
| テストの根拠 | desktop::tests::inactive_pane_dialog_blocks_sidebar_drag_and_pane_switch（成功） |
| 推奨対応 | Tab移動後の更新先・削除確認の対象を検査 |
| 実装難易度 | 中 |
| 未検証事項 | Tab順序と支援技術による選択 |

## 10 ファイル操作

### 10-01 新規コピーの作成と既存名の保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 新規コピーの作成と既存名の保護 |
| WPF版の仕様 | 一時名から公開し、既存項目を置換しない |
| Rust版の仕様 | Shellで作業場所に複製し上書き禁止で移動、後発の同名は連番へ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | WPFは未承認の衝突で失敗、Rustは別名保存を試す |
| 再現手順 | 複製中に同名の空ファイルを先に置く |
| 重要度 | P2 |
| WPF版の根拠 | Services/FileTransfer.cs:223 CopyFileCore |
| Rust版の根拠 | src/journal/copies.rs:322 copy_new |
| テストの根拠 | transfer::tests::shell_reports_created_names_including_automatic_renames（成功） |
| 推奨対応 | 衝突時の確定名を通知 |
| 実装難易度 | 低 |
| 未検証事項 | 後発作成と同時実行 |

### 10-02 同一フォルダーへの複製名

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同一フォルダーへの複製名 |
| WPF版の仕様 | コピー接尾辞をローカライズし既存の接尾辞も整理 |
| Rust版の仕様 | stem (1).ext から採番 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じ名前を再複製した時も接尾辞が異なる |
| 再現手順 | 同じフォルダーで Ctrl+C、Ctrl+V を2回 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:3617 PasteClipboardItemsAsync |
| Rust版の根拠 | src/shell.rs:297 publish_unique |
| テストの根拠 | transfer::tests::shell_reports_created_names_including_automatic_renames（成功） |
| 推奨対応 | 重複名の例をガイドに掲載 |
| 実装難易度 | 低 |
| 未検証事項 | 複数の連番・拡張子なし |

### 10-03 切り取り貼り付けの移動とコピーの分岐

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 切り取り貼り付けの移動とコピーの分岐 |
| WPF版の仕様 | 同一ルートは移動、同一親なら対象外、別ドライブはコピー |
| Rust版の仕様 | ルートごとに分割し同一親を除外 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常ドライブでの分岐が一致 |
| 再現手順 | ドライブ混在の合成パスを同じ親と別の親に振り分ける |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:3574 PasteClipboardItemsAsync |
| Rust版の根拠 | src/transfer/paste.rs:72 Routing::new |
| テストの根拠 | transfer::paste::tests::cut_separates_drives_skips_same_parent_and_keeps_unconfirmed_items（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実UNC・マウントポイント |

### 10-04 名前変更の非上書きと履歴

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 名前変更の非上書きと履歴 |
| WPF版の仕様 | 保留中の重複要求を抑え、元の実体を確認し履歴化 |
| Rust版の仕様 | 上書き禁止で改名し変更前後の版が一致した場合だけ履歴化 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 操作前に取得した実体と改名する実体の一致をMoveFileExW呼出時に強制しない |
| 再現手順 | 名前変更確定に合わせ同名別物へ差し替える |
| 重要度 | P1 |
| WPF版の根拠 | Services/FileSystemService.Rename.cs:97 RenameExpectedItem |
| Rust版の根拠 | src/app.rs:3756 rename |
| テストの根拠 | rename_reports_lock_and_conflict_without_overwriting（成功） |
| 推奨対応 | 改名前に元の実体をハンドルで固定 |
| 実装難易度 | 中 |
| 未検証事項 | 取得後の同名差替えでの誤改名は未立証 |

### 10-05 新規フォルダーの既定名

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 新規フォルダーの既定名 |
| WPF版の仕様 | 表示言語のNewFolderから採番 |
| Rust版の仕様 | 日本語の新しいフォルダーで固定し存在時に再試行 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 非日本語でも日本語名 |
| 再現手順 | 英語でCtrl+Shift+N |
| 重要度 | P2 |
| WPF版の根拠 | Services/FileSystemService.cs:701 CreateFolderInfo |
| Rust版の根拠 | src/shell.rs:173 create_open |
| テストの根拠 | concurrent_creates_get_distinct_names（成功） |
| 推奨対応 | 既定名を表示言語から取得 |
| 実装難易度 | 低 |
| 未検証事項 | 各言語で作成直後の編集状態 |

### 10-06 新規テキストの既定名

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 新規テキストの既定名 |
| WPF版の仕様 | 表示言語のNewTextDocumentから採番し新規作成 |
| Rust版の仕様 | 日本語名と.txtで排他作成 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋統合テスト確認 |
| 差分内容 | 英語などで生成名が異なる |
| 再現手順 | 英語で新規テキストを2回作成 |
| 重要度 | P2 |
| WPF版の根拠 | Services/FileSystemService.cs:721 CreateFile |
| Rust版の根拠 | src/shell.rs:166 create_exact |
| テストの根拠 | new_items_do_not_replace_files_or_directories（成功） |
| 推奨対応 | 拡張子を保持し名称だけ翻訳 |
| 実装難易度 | 低 |
| 未検証事項 | 言語切替後の生成名 |

### 10-07 作成直後のUndoとRedo

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 作成直後のUndoとRedo |
| WPF版の仕様 | 通常の作成経路は新規項目を通知するが作成自体のUndo登録なし |
| Rust版の仕様 | 作成直後の実体を登録し内容や子の追加でUndoを拒否 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 作成の取り消し範囲が広い |
| 再現手順 | 作成後に子を追加してCtrl+Z |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4927 CreateNewFolderAsync |
| Rust版の根拠 | src/journal/created.rs:70 replay_creation |
| テストの根拠 | journal::created::tests::undo_preserves_added_bytes_children_and_named_streams（成功） |
| 推奨対応 | 保護対象を操作ガイドに記載 |
| 実装難易度 | — |
| 未検証事項 | 作成直後の別アプリ編集 |

### 10-08 削除確認と対象の固定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 削除確認と対象の固定 |
| WPF版の仕様 | 選択を控えて名前または件数で確認 |
| Rust版の仕様 | 選択と要求IDを確認し、対象が変われば実行を中止 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 確認前の選択を保持し遅延した返答を拒否 |
| 再現手順 | 削除を中止し別対象で再度確認する |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:3888 DeleteItems |
| Rust版の根拠 | src/app/recycle.rs:107 confirm_recycle |
| テストの根拠 | app::recycle::tests::recycle_confirmation_ignores_late_and_unrelated_events（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実画面の連打・モーダル遮断 |

### 10-09 ごみ箱への一部移動と履歴

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱への一部移動と履歴 |
| WPF版の仕様 | 成功した削除だけを1回の履歴に集約 |
| Rust版の仕様 | Shell完了通知と実体を照合、検証済みの項目だけ集約 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 実ごみ箱と部分成功を使う試験は既定で除外 |
| 再現手順 | 専用2件のうち1件を実行直前に変更し履歴を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:4063 DeleteTargets |
| Rust版の根拠 | src/journal/recycled.rs:239 finish |
| テストの根拠 | journal::recycled::live::windows_partial_recycle_keeps_only_completed_history（除外） |
| 推奨対応 | 隔離したWindows利用者で一部変更とUndo・Redoを検証 |
| 実装難易度 | 中 |
| 未検証事項 | 実Shellでの部分移動 |

### 10-10 Shift+Deleteと確認後の置換保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Shift+Deleteと確認後の置換保護 |
| WPF版の仕様 | 完全削除用の確認と実体照合、履歴対象外 |
| Rust版の仕様 | 確認対象の親とIDを照合し差替え・ロックを失敗として残す |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋ネイティブ試験 |
| 差分内容 | 元の対象だけを完全削除する条件が一致 |
| 再現手順 | 専用ファイルを確認中に退避し同名で作り直す |
| 重要度 | — |
| WPF版の根拠 | Services/FileSystemService.cs:600 DeletePermanentTarget |
| Rust版の根拠 | src/journal/permanent.rs:133 delete_one |
| テストの根拠 | journal::permanent::tests::only_confirmed_entries_are_removed_and_readonly_attributes_are_preserved（成功） ／ bulk_selection（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | リモート先・削除中の子追加 |

### 10-11 ごみ箱から元の場所へ復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱から元の場所へ復元 |
| WPF版の仕様 | 右クリック後は元パス・削除時刻を渡し復元を試行 |
| Rust版の仕様 | アプリの追加確認後にID・利用可能な戻し先を検証しShellを呼ぶ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 右クリックから復元まで確認が1段増える |
| 再現手順 | 同名ファイルのある場所へ右クリックから復元 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:933 RestoreRecycleBinItemsAsync |
| Rust版の根拠 | src/view/recycle.rs:364 confirm |
| テストの根拠 | journal::recycled::tests::restore_reserves_only_free_distinct_destinations_before_shell_access（成功） |
| 推奨対応 | 追加確認の意図を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 実Shellでの同名衝突と時差 |

### 10-12 ごみ箱内で選択した項目の完全削除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱内で選択した項目の完全削除 |
| WPF版の仕様 | 確認後に各項目の元パスと削除時刻を照合 |
| Rust版の仕様 | 全項目のIDを再列挙で照合してからまとめて削除 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 1件消失時も残りを処理するWPFに対しRustは要求を一括拒否 |
| 再現手順 | 2件を選び確認中に1件だけ他方から復元する |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.RecycleBin.cs:53 ProcessRecycleBinItemsAsync |
| Rust版の根拠 | src/shell/recycle.rs:417 delete_confirmed |
| テストの根拠 | shell::recycle::tests::all_commands_match_every_identifier_or_reject_the_whole_request（成功） |
| 推奨対応 | 拒否時に再選択を案内 |
| 実装難易度 | 低 |
| 未検証事項 | 実Shellでの確認回数 |

### 10-13 ごみ箱を空にする専用コマンド

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱を空にする専用コマンド |
| WPF版の仕様 | 項目を選択して削除。全消去専用のアプリ命令は見当たらない |
| Rust版の仕様 | 選択を経て完全削除。専用命令は見当たらない |
| 対応状況 | 対象外 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 両版とも選択操作。OSの動的メニューは別扱い |
| 再現手順 | ごみ箱の行と余白メニューのみ確認し実行しない |
| 重要度 | — |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:875 ShowRecycleBinItemContextMenu |
| Rust版の根拠 | src/view/recycle.rs:424 list |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 全消去は別の要件として扱う |
| 実装難易度 | — |
| 未検証事項 | OS側で動的に提供される項目 |

### 10-14 競合待ちの非競合項目の同一性

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 競合待ちの非競合項目の同一性 |
| WPF版の仕様 | 全転送元と親を事前に記録し各処理の前にIsOriginalで照合 |
| Rust版の仕様 | 競合行は再照合するが、通常の非競合行はパスだけ保持して実行時に再取得 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋独立プローブ |
| 差分内容 | 確認待ちに差し替わった別ファイルを移動し得る。合成Bは同名でもIDが変化。実転送の被害は未確認 |
| 再現手順 | 同一ドライブでAとBを切り取りAだけ競合させ、確認中にBを退避し別物をBとして置き、Aをスキップして続行 |
| 重要度 | P0 |
| WPF版の根拠 | Services/TransferSource.cs:23 IsOriginal |
| Rust版の根拠 | src/transfer.rs:150 batches |
| テストの根拠 | Probe-FileVersion.ps1（前提条件） |
| 推奨対応 | 全項目と親を計画時に識別し実行直前に再照合、差し替えは失敗扱い |
| 実装難易度 | 高 |
| 未検証事項 | 実Shellで差替え後に移動されるか |

### 10-15 置換の同意と同名ファイルの再検証

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 置換の同意と同名ファイルの再検証 |
| WPF版の仕様 | 対象の内容ハッシュと実体を保持し公開直前に開いたファイルで照合 |
| Rust版の仕様 | ID・サイズ・時刻・属性等を一括照合後、置換はShellに委譲 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同一IDで長さ・日時を保つ更新や一括照合後の変更を自前で検出できない。OSの再確認有無は未確定 |
| 再現手順 | 比較後に先の内容のみを同サイズで更新し更新日時を戻して置換を選ぶ |
| 重要度 | P1 |
| WPF版の根拠 | Services/FilePublication.cs:63 PublishProtected |
| Rust版の根拠 | src/transfer.rs:150 batches |
| テストの根拠 | transfer::tests::cannot_replace_changed_file_and_skip_does_not_wait（成功） |
| 推奨対応 | 最終書込みまで比較した対象を保証し、変化時は中止か再確認 |
| 実装難易度 | 高 |
| 未検証事項 | Shell再確認、同サイズで時刻を戻した更新 |

### 10-16 競合の回答ごとの続行判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 競合の回答ごとの続行判定 |
| WPF版の仕様 | 置換・スキップ・両方保持を全行または行単位に指定し未選択と未取得を制御 |
| Rust版の仕様 | 同じ3択、スキップは取得不要。全件解除ボタンあり |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 続行判定で未選択と未取得の置換を拒否 |
| 再現手順 | 競合1行の比較待ち・対象変更でスキップと置換の続行可否を確認 |
| 重要度 | — |
| WPF版の根拠 | Helpers/ConflictListView.xaml.cs:111 UpdateStatus |
| Rust版の根拠 | src/transfer.rs:141 ready |
| テストの根拠 | transfer::tests::cannot_replace_changed_file_and_skip_does_not_wait（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 一括指定後の行単位変更、キーボード操作、複数行の実画面は判定外 |

### 10-17 競合の詳細と追加検出表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 競合の詳細と追加検出表示 |
| WPF版の仕様 | アイコンと詳細開閉、両パス、サイズ・日時、未確定件数の注記 |
| Rust版の仕様 | 行内比較と新しい側の表示、ホバーでフルパス |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 詳細の展開・アイコン、後続の競合があり得る旨の表示がない |
| 再現手順 | 長いパスの同名を含む結合で競合を開く |
| 重要度 | P2 |
| WPF版の根拠 | Helpers/ConflictListView.xaml:74 DetailsExpanded |
| Rust版の根拠 | src/transfer.rs:381 row |
| テストの根拠 | transfer::tests::conflict_review_keeps_names_and_localizes_counts_at_minimum_size（成功） |
| 推奨対応 | キーボードから詳細を参照できるようにする |
| 実装難易度 | 中 |
| 未検証事項 | 長いUNC名、最小幅での表示 |

### 10-18 両方保持後の元ファイルと履歴

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 両方保持後の元ファイルと履歴 |
| WPF版の仕様 | 未使用名を予約して転送し履歴に確定名を記録 |
| Rust版の仕様 | 連番等で別名を確定しUndo・Redoとも既存項目を保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 両方保持した移動で既存内容を変更しない |
| 再現手順 | 同名ファイル移動で両方保持して取り消し、やり直す |
| 重要度 | — |
| WPF版の根拠 | Services/FileSystemService.cs:353 TransferItemCoreAsync |
| Rust版の根拠 | src/transfer/merge.rs:234 batch |
| テストの根拠 | transfer::tests::undo_and_redo_keep_both_leave_existing_file_untouched（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 異言語OSの番号表記 |

### 10-19 フォルダー結合と異なるアクセス権

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー結合と異なるアクセス権 |
| WPF版の仕様 | 各子でリンク等を再確認し空になった元だけ削除 |
| Rust版の仕様 | 独自結合では再検証を行い、削除した親の作成時刻と継承権限もUndoで照合 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋ネイティブ試験＋実機・実環境確認（ローカル） |
| 差分内容 | 保護と復元の経路は独自結合に限る。全結合での保証は未確認 |
| 再現手順 | 異なる権限を継承する親を2つ用意してネストを結合しUndoする |
| 重要度 | P1 |
| WPF版の根拠 | Services/FileSystemService.cs:466 TransferDirectoryChildrenAsync |
| Rust版の根拠 | src/journal/merged.rs:171 replay_merged |
| テストの根拠 | journal::merged::tests::merged_parents_restore_creation_times_and_inherited_permissions_on_each_undo（成功） ／ merged_parent_checks_two_real_inheritance_sources（成功） |
| 推奨対応 | 異なる継承元に加えShell委譲の履歴も試験 |
| 実装難易度 | 高 |
| 未検証事項 | 明示ACL・異なる所有者・Shell委譲 |

### 10-20 結合の規模と再解析ポイント

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 結合の規模と再解析ポイント |
| WPF版の仕様 | 探索に上限があっても実行時に再帰しリンク等を再検証 |
| Rust版の仕様 | 512訪問または150ms到達、再解析ポイント、子の競合なし等でフォルダーごとShellへ渡す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 独自の競合行指定や子別の履歴が使えない経路あり。リンク追跡事故は未立証 |
| 再現手順 | 512件を超える同名フォルダーを合成し末尾の競合を確認 |
| 重要度 | P1 |
| WPF版の根拠 | Services/FileTransfer.cs:48 ValidateDirectoryMerge |
| Rust版の根拠 | src/transfer/merge.rs:55 expand |
| テストの根拠 | transfer::merge::tests::exhausted_budget_leaves_the_entire_folder_to_the_shell（成功） |
| 推奨対応 | 委譲を事前に説明し、安全条件を満たさない転送は中止 |
| 実装難易度 | 高 |
| 未検証事項 | 実Shellの再解析ポイント処理と部分成功 |

### 10-21 大量コピーの取り消し上限

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 大量コピーの取り消し上限 |
| WPF版の仕様 | 履歴の数を50に制限。コピーの内容保護に同等の容量上限は見当たらない |
| Rust版の仕様 | 1操作で4,096項目または256MiBを超えるスナップショットは履歴を見送り通知 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 転送できてもアプリのUndoに欠ける場合あり |
| 再現手順 | 257MiBの専用ファイルをコピーし通知と履歴の対象を確認 |
| 重要度 | P1 |
| WPF版の根拠 | Models/CopyOperation.cs:155 Capture |
| Rust版の根拠 | src/journal/copies.rs:20 charge |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 履歴対象外件数と対象パス、直前操作の取り消し範囲を明示 |
| 実装難易度 | 中 |
| 未検証事項 | 上限境界と直前の履歴への影響 |

### 10-22 Undoの履歴上限と再試行

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Undoの履歴上限と再試行 |
| WPF版の仕様 | 50件、実行中の追加を保留し失敗分の再試行を許可 |
| Rust版の仕様 | 50組、予約中に届く履歴を保留し予約を破棄しても再試行可 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 履歴上限と予約解除の基本動作は同等 |
| 再現手順 | 51件分の操作後に履歴を確認 |
| 重要度 | — |
| WPF版の根拠 | Services/UndoRedoService.cs:33 AddCore |
| Rust版の根拠 | src/journal.rs:434 push |
| テストの根拠 | journal::tests::newest_fifty_groups_survive_even_if_a_queued_job_is_dropped（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 多ウィンドウ同時編集 |

### 10-23 複数件の一部Undo後のRedo

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数件の一部Undo後のRedo |
| WPF版の仕様 | 全件成功までは元スタックで未完了分を再試行 |
| Rust版の仕様 | 成功分を反対スタックへ、失敗分を元スタックに残す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 一部成功直後に成功分のRedoが可能 |
| 再現手順 | 2件のうち1件の戻し先を占有してUndo後にRedo |
| 重要度 | P2 |
| WPF版の根拠 | Models/BatchOperation.cs:38 Undo |
| Rust版の根拠 | src/journal.rs:505 finish |
| テストの根拠 | journal::tests::only_successful_items_can_be_redone（成功） |
| 推奨対応 | 成功分と再試行対象を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 左右ペインからの連続操作 |

### 10-24 転送の中止・部分結果・進捗とエラー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 転送の中止・部分結果・進捗とエラー |
| WPF版の仕様 | 項目単位の状態を保持し境界で中止。貼り付け失敗はパスと理由を表示 |
| Rust版の仕様 | 比較中はキャンセル可、実転送の進捗と中断はShell依存、完了通知から履歴化 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 独自一括処理はエラーで後続バッチを止め、通常の結果表示は単一のエラー文字列。後処理中の進捗と中断を要検証 |
| 再現手順 | 複数の移動とコピーを混在させ途中中止後に一覧と履歴を照合 |
| 重要度 | P1 |
| WPF版の根拠 | Services/FileTransferContext.cs:67 ExecuteAsync |
| Rust版の根拠 | src/shell.rs:805 with_file_operation |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 成功・中断・失敗・未開始を区別し項目別の詳細を表示 |
| 実装難易度 | 中 |
| 未検証事項 | 長時間の履歴採取中の中断 |

### 10-25 貼り付け後の選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 貼り付け後の選択 |
| WPF版の仕様 | 元のタブ・入力世代・フォーカスを確認し成功行を表示順で選択 |
| Rust版の仕様 | タブと要求世代を確認し、表示順で可視の確定名を選択 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | WPFの入力更新時の抑止と同等の制御は転送完了箇所で確認できない |
| 再現手順 | 多数貼り付け中に別の行へ移動し選択状態を確認 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.NavigationFocus.cs:376 SelectPastedRows |
| Rust版の根拠 | src/app.rs:3181 update |
| テストの根拠 | app::tests::pasted_items_follow_visible_order_and_skip_hidden_files（成功） |
| 推奨対応 | 処理中に変更した選択や入力を保持する回帰試験を追加 |
| 実装難易度 | 中 |
| 未検証事項 | 同一タブでの追加入力 |

### 10-51 仕分けの候補取得と再選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 仕分けの候補取得と再選択 |
| WPF版の仕様 | 実在するお気に入り最大5件、ドキュメント、今日だけ。移動先が現在の親なら実行時に何もしない |
| Rust版の仕様 | 同じ3系統から重複・同じ親・自己や配下を除外。存在を非同期確認し入替後も選択パスを維持 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じお気に入り設定でも候補数と順序が異なり得る |
| 再現手順 | 同じ親と存在しない場所を含む候補で仕分けを開き候補の補充を待つ |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/FileSortDialogViewModel.cs:65 LoadSortFolders、ViewModels/Pages/FileSortDialogViewModel.cs:122 MoveToSelectedFolder |
| Rust版の根拠 | src/view/sort_file.rs:46 open、src/view/sort_file.rs:80 collect |
| テストの根拠 | view::sort_file::tests::missing_favorites_are_replaced_without_changing_the_keyboard_target（成功） |
| 推奨対応 | 除外と更新中の選択保持を試験し空候補の案内を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 低速先が未解決のまま確定した場合 |

### 10-52 仕分けの今日だけフォルダー名と確定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 仕分けの今日だけフォルダー名と確定 |
| WPF版の仕様 | 表示言語の今日だけと短い日付を組み合わせ、スラッシュをハイフンに替えてデスクトップに移動時作成 |
| Rust版の仕様 | 今日だけという日本語と固定の年-月-日で確定時に作成し移動、履歴に記録 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 日本語以外では同日の既存フォルダーを再利用できず別名になる場合あり |
| 再現手順 | 模擬デスクトップで言語を英語にし今日だけの保存先候補を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/FileSortDialogViewModel.cs:104 LoadSortFolders |
| Rust版の根拠 | src/view/sort_file.rs:129 collect、src/dates.rs:30 today、src/file_drop.rs:261 prepare_today |
| テストの根拠 | view::sort_file::tests::confirmed_today_move_and_undo_use_only_a_private_desktop（成功） |
| 推奨対応 | 既存の日付別フォルダー名と表示言語を考慮 |
| 実装難易度 | 低 |
| 未検証事項 | 非日本語での既存先と日付境界 |

### 10-53 独自プロパティ内のアクセス許可表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 独自プロパティ内のアクセス許可表示 |
| WPF版の仕様 | セキュリティタブで明示・継承の権限、対象アカウントと許可・拒否を一覧化 |
| Rust版の仕様 | 独自画面は全般と詳細。アクセス許可はWindowsのプロパティに進んで確認 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 独自画面内でアクセス制御の一覧や取得失敗を確認できない |
| 再現手順 | 検証用フォルダーの背景からプロパティを開き権限一覧までの手順を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Windows/PropertiesDialogViewModel.cs:199 LoadSecurityInfo、Views/Windows/PropertiesDialog.xaml:150 SecurityTab |
| Rust版の根拠 | src/properties.rs:167 show |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | Windows画面への導線と権限表示の不足を明示 |
| 実装難易度 | 中 |
| 未検証事項 | アクセス拒否時のシステム画面 |

### 10-54 プロパティの日時表示と4属性保存時の再検証

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | プロパティの日時表示と4属性保存時の再検証 |
| WPF版の仕様 | 作成・更新・アクセス日時を秒まで表示。対象と親の識別を確認し読取専用・隠し・システム・アーカイブのみ更新 |
| Rust版の仕様 | 同じ3日時を表示して4属性をハンドルで更新。対象と親の版全体が一致しない場合や親情報なしでは保存しない |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 親の更新日時のみが変わったときも拒否し得る。ドライブルートの親なしでは表示のみ |
| 再現手順 | 検証用子フォルダーのプロパティを開き兄弟を追加して属性保存の可否を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Windows/PropertiesDialog.xaml:211 CreationTime、ViewModels/Windows/PropertiesDialogViewModel.cs:333 SaveAttributesCore |
| Rust版の根拠 | src/properties.rs:56 apply、src/properties.rs:202 show |
| テストの根拠 | properties::tests::edit_only_requested_attributes_and_reject_same_name_replacement（成功） |
| 推奨対応 | 同名差替えを拒否しつつ無関係な隣接項目更新の扱いを確認 |
| 実装難易度 | 中 |
| 未検証事項 | 親だけの時刻変更とルートの実際の有効状態 |

### 10-55 コマンド欄から操作できるパスの範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | コマンド欄から操作できるパスの範囲 |
| WPF版の仕様 | mkdir・touch・del・ren・copy・moveで現在地を基準に相対・絶対パスを解決 |
| Rust版の仕様 | 作成は単一名。削除・改名・転送元は可視一覧で名前が正確に一致した1件に制限し、転送先はパス指定可 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 下位フォルダー内やフィルターで隠れた転送元を指定する従来操作が通らない |
| 再現手順 | 合成フォルダーの下にテキストを作り親のコマンド欄から相対パスで別名コピー |
| 重要度 | P1 |
| WPF版の根拠 | Services/CommandBarService.cs:1105 ResolveFileSystemPath、Services/CommandBarService.cs:1268 ExecuteCopyAsync |
| Rust版の根拠 | src/app/commands/files.rs:59 file_command |
| テストの根拠 | app::commands::files::tests::commands_share_the_selection_transfer_and_recycle_confirmation（成功） |
| 推奨対応 | 対象確認を維持しパス指定の可否をヘルプに明記 |
| 実装難易度 | 中 |
| 未検証事項 | 大文字小文字違い・非表示・下位階層の負例 |

## 11 クリップボードとD&D

### 11-01 ExplorerとのCF_HDROP相互運用

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ExplorerとのCF_HDROP相互運用 |
| WPF版の仕様 | FileDrop一覧を設定し長いパスはネイティブの元の長さで取得 |
| Rust版の仕様 | UTF-16と二重終端のDROPFILESを作りDragQueryFileWで項目別取得 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 双方に読書き経路あり。OSと両方向の貼り付けを未実証 |
| 再現手順 | 3製品間でCtrl+CとCtrl+Vの送受信を入れ替える |
| 重要度 | P1 |
| WPF版の根拠 | Services/CutClipboardState.cs:59 ReadFileDrop |
| Rust版の根拠 | src/shell.rs:897 clipboard_write |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 隔離セッションで長いパス・絵文字を含む複数件を往復 |
| 実装難易度 | 中 |
| 未検証事項 | 実クリップボードの遅延提供 |

### 11-02 Preferred DropEffectの判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Preferred DropEffectの判定 |
| WPF版の仕様 | 移動ビット2が立てば切り取り。形式なしは独自マーカー参照、不正長はエラー |
| Rust版の仕様 | 下位2ビットが2のときのみ移動、形式なしや不正長はコピー側 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 値3や旧独自形式のみ、短すぎる値で結果が異なる。現WPFの通常切り取りは2 |
| 再現手順 | 専用データで値1・2・3・短い値と旧マーカーを比較 |
| 重要度 | P2 |
| WPF版の根拠 | Services/CutClipboardState.cs:40 IsCut |
| Rust版の根拠 | src/shell.rs:976 read_file_drop |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 不正値時は通知し暗黙の移動を避ける |
| 実装難易度 | 低 |
| 未検証事項 | 実際の送信元での値 |

### 11-03 クリップボード変更検知

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | クリップボード変更検知 |
| WPF版の仕様 | AddClipboardFormatListenerと再読込、世代照合 |
| Rust版の仕様 | 描画時やフォーカス復帰時に世代をポーリング |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 無操作のまま外部で上書きされた直後に反映できる保証がない |
| 再現手順 | 別アプリでコピーし非アクティブな一覧を観察 |
| 重要度 | P2 |
| WPF版の根拠 | Services/CutClipboardState.cs:124 Attach |
| Rust版の根拠 | src/app/cut.rs:167 poll |
| テストの根拠 | app::cut::tests::late_cut_cannot_replace_a_new_copy（成功） |
| 推奨対応 | 待機中に外部で更新する場合の遅延を測定 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の無操作時間 |

### 11-04 切り取り中の半透明表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 切り取り中の半透明表示 |
| WPF版の仕様 | 対象名は0.55、隠しアイコンは0.5優先 |
| Rust版の仕様 | 親を含むパスで照合し同じ不透明度 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同名別フォルダーは薄くしない |
| 再現手順 | 同名の通常・隠し項目を別の親に置き切り取る |
| 重要度 | — |
| WPF版の根拠 | Helpers/CutOpacityExtension.cs:24 NameOpacity |
| Rust版の根拠 | src/app/cut.rs:103 opacity |
| テストの根拠 | app::cut::tests::cut_opacity_is_limited_to_the_original_folder（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 高コントラストでの視認性 |

### 11-05 再貼り付け時の移動済み除外

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 再貼り付け時の移動済み除外 |
| WPF版の仕様 | 世代ごとに移動済みを除外し再取得 |
| Rust版の仕様 | 移動通知が確認できた元パスを同世代から除外、未確定・コピー分を残す |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 再試行時に未完了項目の順序を維持 |
| 再現手順 | 一部スキップして同じ切り取りを別の場所へ再貼り付け |
| 重要度 | — |
| WPF版の根拠 | Services/CutClipboardState.cs:113 Complete |
| Rust版の根拠 | src/app/cut.rs:74 retain_pending |
| テストの根拠 | app::cut::tests::cut_retry_skips_only_completed_moves_and_preserves_order（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 外部アプリ経由の切り取り完了通知 |

### 11-06 移動先の読込中のCtrl+V

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 移動先の読込中のCtrl+V |
| WPF版の仕様 | キーボード移動検証中は対象と世代の一致を確認して完了を待つ |
| Rust版の仕様 | loading・filtering中はアクションを返す |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 入力を保留する経路がなく再入力が必要になり得る |
| 再現手順 | 読込に時間のかかる合成フォルダーでEnter直後にCtrl+V |
| 重要度 | P1 |
| WPF版の根拠 | Views/Pages/ExplorerPage.NavigationFocus.cs:331 PasteFromKeyboardAsync |
| Rust版の根拠 | src/app.rs:3874 action |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 移動先確定を待ち要求世代とクリップボードを再検証する |
| 実装難易度 | 中 |
| 未検証事項 | 高速な連続キーの実挙動 |

### 11-07 一覧でのドラッグ開始と選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧でのドラッグ開始と選択 |
| WPF版の仕様 | 名前列の押下行が選択内なら選択全件、外なら1件。OSのしきい値 |
| Rust版の仕様 | 押下行と選択を同様に解決し、4ポイントの移動から開始 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | OS側のドラッグ距離変更が反映されない |
| 再現手順 | 複数選択の内外から短距離ドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.DragDrop.cs:100 FileDragMouseMove |
| Rust版の根拠 | src/view/file_drag.rs:131 pointer |
| テストの根拠 | app::tests::file_drag_uses_the_pressed_row_or_the_full_selection_and_honors_ctrl（成功） |
| 推奨対応 | システムのしきい値変更で試験 |
| 実装難易度 | 低 |
| 未検証事項 | 高DPI・片手操作設定 |

### 11-08 一覧のドロップ先とグループ見出し

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧のドロップ先とグループ見出し |
| WPF版の仕様 | 名前列のフォルダーを優先し、グループ見出しは無効 |
| Rust版の仕様 | 見出しは名前行の判定から外れるが、本文内なら親の候補になる |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 外部からグループ見出しへ落とすと現在のフォルダーを選び得る |
| 再現手順 | グループを有効化し外部から見出し上にドラッグ |
| 重要度 | P1 |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.DragDrop.cs:18 GetDetailsDropDestination |
| Rust版の根拠 | src/view/file_drag.rs:81 target |
| テストの根拠 | app::tests::file_drag_scrolls_and_external_drop_checks_the_highlighted_folder（成功） |
| 推奨対応 | 見出しを本文の余白と分けて判定 |
| 実装難易度 | 低 |
| 未検証事項 | 見出しでの実ファイル受信は未検証 |

### 11-09 一覧上のCtrl・Shiftと別ドライブ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧上のCtrl・Shiftと別ドライブ |
| WPF版の仕様 | Ctrlでコピー。Shiftは移動を提示するが別ルートは実処理でコピーに変更 |
| Rust版の仕様 | Ctrl優先、Shiftでも別ルートはコピー表示とコピー実行 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 別ドライブへShift時の予告が異なる |
| 再現手順 | 別ルートを指定してShiftでドラッグ |
| 重要度 | P2 |
| WPF版の根拠 | Helpers/FileDropInput.cs:64 GetEffect |
| Rust版の根拠 | src/file_drop.rs:25 from_keys |
| テストの根拠 | file_drop::tests::drop_effect_respects_drive_and_forced_operation（成功） |
| 推奨対応 | 元を残す方針と表示をガイドに記載 |
| 実装難易度 | 低 |
| 未検証事項 | 送信元が移動しか許可しない条件 |

### 11-10 タブ間ドロップの修飾キー制限

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ間ドロップの修飾キー制限 |
| WPF版の仕様 | Alt、右ボタン、Ctrl+Shift、別ルートの移動を拒否 |
| Rust版の仕様 | タブではAltやCtrl+Shiftを拒否しShiftは同一ルートに制限、外部右ボタンも拒否 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 複数件では無効な項目があれば受理対象を全て外す |
| 再現手順 | 2ルート混在をShiftでタブへドロップ |
| 重要度 | — |
| WPF版の根拠 | Helpers/TabFileDrop.cs:59 GetEffect |
| Rust版の根拠 | src/file_drop.rs:51 filter |
| テストの根拠 | file_drop::tests::tab_checks_every_external_source_before_accepting_a_move（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実OSによる修飾キー通知 |

### 11-11 タブ宛先の実体・権限・自分自身の判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ宛先の実体・権限・自分自身の判定 |
| WPF版の仕様 | 祖先IDと追加権限を検査し再解析ポイントを避け、実行時にも場所を照合 |
| Rust版の仕様 | パスとASCII大小無視の比較、外部はホバー時の宛先文字列と照合 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 短い別名や別マッピングによる同一実体・宛先差替えの同等の事前拒否がない |
| 再現手順 | 隔離した親の別名経由で同じ実体を開きタブへのドロップ可否を確認 |
| 重要度 | P1 |
| WPF版の根拠 | Helpers/TabFileDrop.cs:10 Validate |
| Rust版の根拠 | src/file_drop.rs:67 blocked |
| テストの根拠 | file_drop::tests::reject_target_inside_source_and_same_directory（成功） |
| 推奨対応 | 宛先のID・祖先・追加権限を検証してから受理 |
| 実装難易度 | 高 |
| 未検証事項 | OS側の再拒否、リンク経由の同一対象 |

### 11-12 外部アプリからのD&Dと元の二重削除防止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 外部アプリからのD&Dと元の二重削除防止 |
| WPF版の仕様 | 外部送信元に移動完了を返さず実転送を受信側で実行 |
| Rust版の仕様 | ドロップ時にデータを再照合し移動ではPerformed DropEffectもNONEに設定 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | データ更新を拒む送信元では移動を始めず、Unicode以外のDROPFILESも拒否 |
| 再現手順 | 移動を許可する外部送信元で成功・拒否後の元データを確認 |
| 重要度 | P1 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:6005 DropFileItemsAsync |
| Rust版の根拠 | src/file_drop/ole.rs:223 Drop |
| テストの根拠 | file_drop::ole::tests::external_sender_never_owns_moves_even_when_the_first_item_is_a_copy（成功） |
| 推奨対応 | 独立した送信プロセスで拒否と混在転送を確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実Explorerと他社アプリの応答 |

### 11-13 別ウィンドウ・外部アプリへのD&D

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 別ウィンドウ・外部アプリへのD&D |
| WPF版の仕様 | DoDragDropでFileDropとアプリ内形式を渡す |
| Rust版の仕様 | 画面外への移動で準備し、ShellのIDataObjectとSHDoDragDropでコピー・移動を渡す |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 準備待ちに解放・フォーカス喪失等で不成立となる条件がある |
| 再現手順 | 隣接するWPFとRustのウィンドウに相互ドロップ |
| 重要度 | P1 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:5256 BuildDragPayloadImpl |
| Rust版の根拠 | src/shell/menu.rs:145 drag |
| テストの根拠 | shell::drop_data::tests::shell_data_roundtrip_reads_paths_and_never_requests_a_source_delete（成功） |
| 推奨対応 | 別ウィンドウ・Explorer・受取アプリ間で低速と高速の両方を確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実ウィンドウ越境後の受理・更新 |

### 11-14 ドラッグ案内と終了時の後処理

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ドラッグ案内と終了時の後処理 |
| WPF版の仕様 | 行き先名と操作をPopup表示しfinallyで消去 |
| Rust版の仕様 | ドラッグ中のみ枠とカーソルと案内を再描画し準備後の二重送出を抑止 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 同じ案内は描画するが過去の案内残留を実画面で確認できていない |
| 再現手順 | 移動先を示したままEsc、次にウィンドウ外で解放 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:6101 ShowFileDropDestination |
| Rust版の根拠 | src/view/file_drag.rs:193 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | キャンセル、離脱、別ウィンドウ後の案内消失を検証 |
| 実装難易度 | 低 |
| 未検証事項 | 別ウィンドウ復帰時の残留 |

### 11-15 ドラッグのキャンセル

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ドラッグのキャンセル |
| WPF版の仕様 | ドラッグ中の中断と完了で案内を消去 |
| Rust版の仕様 | Esc・解放・ウィンドウ内復帰・並べ替えで古い要求を無効化 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Shellに渡す前の取り消しと遅延結果の破棄を確認 |
| 再現手順 | ドラッグ準備中にウィンドウへ戻るか解放する |
| 重要度 | — |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.DragDrop.cs:119 FileDragMouseMove |
| Rust版の根拠 | src/app.rs:3010 update |
| テストの根拠 | app::tests::outbound_drag_cancels_when_returning_or_releasing_before_shell_is_ready（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実OLE管理へ移行した後のEsc |

### 11-16 ショートカットとして貼り付け

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ショートカットとして貼り付け |
| WPF版の仕様 | FileDropの有効項目を優先し該当なしはテキストへ。重複を大文字小文字無視で除去 |
| Rust版の仕様 | FileDropがあればテキストへ切り替えず、絶対パスを順に処理しエラーで停止 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 存在しない項目混在時に後続の有効項目が処理されないことがある |
| 再現手順 | 先頭のパスを削除した専用の複数パスを貼り付ける |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.ShellWork.cs:96 PasteShortcutDataAsync |
| Rust版の根拠 | src/shell/shortcut.rs:119 paste_paths |
| テストの根拠 | shell::shortcut::tests::link_round_trip_never_overwrites_or_launches（成功） |
| 推奨対応 | 無効項目と成功件数を明示し後続を処理 |
| 実装難易度 | 中 |
| 未検証事項 | FileDropとテキストが両方あるデータ |

### 11-17 ごみ箱からの外部ドラッグ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱からの外部ドラッグ |
| WPF版の仕様 | 元パスを使わずごみ箱のShellデータを組み立てる |
| Rust版の仕様 | 識別子を再照合しドラッグ準備と実行後に一覧更新を予約 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | アプリ内の再試行制御あり。実ドラッグの結果は未確認 |
| 再現手順 | 隔離したごみ箱の項目をExplorerへドラッグして中止、再実行 |
| 重要度 | P2 |
| WPF版の根拠 | Services/RecycleBinService.cs:630 CreateShellDataObjectForRecycleBinItems |
| Rust版の根拠 | src/view/recycle/drag.rs:93 handle_drag |
| テストの根拠 | view::recycle::drag::tests::bin_drag_uses_the_pressed_selection_and_rejects_delayed_results（成功） |
| 推奨対応 | 専用環境でキャンセル後の再ドラッグを確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実ごみ箱からの移動とコピー |

## 12 右クリック

### 12-01 項目と余白の判定・選択維持

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 項目と余白の判定・選択維持 |
| WPF版の仕様 | 詳細行の対象外領域は余白扱い、既選択の右クリックは複数選択を維持 |
| Rust版の仕様 | 列の有効域と表示形式を判定、未選択ならクリック行を単独選択 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | グループ見出しはWPFで無反応、Rustで背景メニューに入る経路あり |
| 再現手順 | 複数選択し対象行・別行・グループ見出しを順に右クリック |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.cs:62 ShowFastDetailsContextMenu |
| Rust版の根拠 | src/view.rs:2276 section、src/app.rs:2690 update |
| テストの根拠 | file / background |
| 推奨対応 | グループ見出しの扱いを統一 |
| 実装難易度 | 低 |
| 未検証事項 | 右端・余白・読込中の選択変化 |

### 12-02 単一ファイルを開く

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一ファイルを開く |
| WPF版の仕様 | 実在ファイルに関連付け先名を添えて開く項目を出し起動 |
| Rust版の仕様 | 固定文言の開くから対象行の起動へ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 関連付け先名の表示なし |
| 再現手順 | 関連付け済みtxtを右クリックし表示と起動先を照合 |
| 重要度 | P3 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:2408 CreateOpenMenuItem |
| Rust版の根拠 | src/context_menu.rs:99 entries、src/app.rs:2811 update |
| テストの根拠 | file / background |
| 推奨対応 | 関連付け名と未登録時の表示を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 既定アプリの起動結果 |

### 12-03 プログラムから開く

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | プログラムから開く |
| WPF版の仕様 | 推奨アプリとその他を非同期列挙し別のアプリの選択も提供 |
| Rust版の仕様 | 拡張子があれば推奨先を最大16件、ほかは共通ダイアログ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 非推奨候補を階層から直接選択できない |
| 再現手順 | 推奨外の候補がある拡張子の子メニューを開く |
| 重要度 | P1 |
| WPF版の根拠 | Services/OpenWithService.cs:21 LoadAsync |
| Rust版の根拠 | src/shell/menu/associations.rs:24 handlers |
| テストの根拠 | shell::menu::associations::tests::enumerate_only_never_invokes_an_app（成功） ／ file / background |
| 推奨対応 | 全候補の階層を復元し同名プロバイダーを検証 |
| 実装難易度 | 中 |
| 未検証事項 | 選んだプログラムでの実起動 |

### 12-04 単一フォルダーの開き方・ピン留め

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一フォルダーの開き方・ピン留め |
| WPF版の仕様 | 開く・新規タブ・新規ウィンドウ・ターミナル、ピン留めは背景側 |
| Rust版の仕様 | 左記に加えて行からサイドバーとスタートへの登録も可能 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 選択対象へのピン留めを追加、単一ファイルにもスタート項目 |
| 再現手順 | 親と子が異なる場所で子フォルダーを右クリック |
| 重要度 | P3 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Modern.cs:40 AddSelectionCommands |
| Rust版の根拠 | src/context_menu.rs:99 entries |
| テストの根拠 | context_menu::tests::menu_only_offers_valid_actions_for_the_selection（成功） |
| 推奨対応 | 現在地と選択対象の区別を明記 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の新規ウィンドウとリンク作成 |

### 12-05 複数選択時の開く

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数選択時の開く |
| WPF版の仕様 | 開く・名前変更・プログラムから開くを非表示 |
| Rust版の仕様 | 単一向けの項目を除くが開くは残りクリック行だけ処理 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | WPF回帰試験で禁止する複数時の開くが選べる |
| 再現手順 | 異なる2項目を選び後者の右クリックから開く |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:799 ShowCustomContextMenu |
| Rust版の根拠 | src/context_menu.rs:101 entries、src/app.rs:2811 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 複数時に開くを除外し回帰試験を追加 |
| 実装難易度 | 低 |
| 未検証事項 | 複数ファイルと混在選択での挙動 |

### 12-06 パスのコピーの整形

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | パスのコピーの整形 |
| WPF版の仕様 | 単一・複数のパスを選択順に改行で連結 |
| Rust版の仕様 | 受け取った順のUnicodeパスをCRLFで連結 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 連結順・区切り・非ASCII文字の整形が一致 |
| 再現手順 | 日本語名を含む2件のパスをコピーし行順を照合 |
| 重要度 | — |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Modern.cs:40 AddSelectionCommands |
| Rust版の根拠 | src/shell/menu.rs:21 lines |
| テストの根拠 | shell::menu::tests::selected_paths_keep_order_and_unicode（成功） |
| 推奨対応 | 整形試験を維持 |
| 実装難易度 | — |
| 未検証事項 | OSへの書き込みは別途確認 |

### 12-07 メニューを開いてから削除までの対象固定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | メニューを開いてから削除までの対象固定 |
| WPF版の仕様 | メニュー生成時に対象の識別情報を取得し別物の削除を防止 |
| Rust版の仕様 | 削除を選択した後で取得し確認後に再検証 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 開いたまま同名フォルダーに差し替えた場合の別物の削除リスク |
| 再現手順 | 隔離場所でメニュー表示中に空フォルダーを別物と入れ替え削除対象を調べる |
| 重要度 | P1 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:865 ShowCustomContextMenu |
| Rust版の根拠 | src/app.rs:3995 action、src/journal/recycled.rs:179 matches_rows |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 表示前の対象を固定し実行直前まで検証 |
| 実装難易度 | 中 |
| 未検証事項 | 表示中の更新通知と確認の実効性 |

### 12-08 単一・複数のプロパティ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一・複数のプロパティ |
| WPF版の仕様 | 選択時はShell、背景では独自ダイアログ |
| Rust版の仕様 | 単一は属性変更可能な独自画面からWindows画面にも移行、複数はShell |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 単一項目の初期画面と操作経路が変わる |
| 再現手順 | 単一行・複数行・余白のプロパティを開く |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Properties.cs:14 ShowSelectionPropertiesAsync |
| Rust版の根拠 | src/app.rs:2780 update、src/properties.rs:167 show |
| テストの根拠 | properties::tests::edit_only_requested_attributes_and_reject_same_name_replacement（成功） |
| 推奨対応 | 単一と複数の表示と閉じた後の選択を照合 |
| 実装難易度 | 中 |
| 未検証事項 | Shell画面の起動・親ウィンドウ |

### 12-09 項目のタグ付けメニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 項目のタグ付けメニュー |
| WPF版の仕様 | 全件に既付与なら解除、それ以外は一括付与。新規と管理も選択可 |
| Rust版の仕様 | 単一は切替、複数は付ける・外すを個別指定し新規と管理も提供 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 混在時に直接全解除可能、空タグ表示も異なる |
| 再現手順 | 片方だけタグありの2件を選択しタグを開く |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:1939 CreateTagAssignMenuItem |
| Rust版の根拠 | src/context_menu.rs:64 tag_menu |
| テストの根拠 | file / background |
| 推奨対応 | 全件・一部・未付与の状態を見分けられるようにする |
| 実装難易度 | 低 |
| 未検証事項 | 選択の一部が消えた場合 |

### 12-10 タグ結果タブ内の項目メニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグ結果タブ内の項目メニュー |
| WPF版の仕様 | 実在する結果行はファイル・フォルダーの共通メニューへ |
| Rust版の仕様 | 専用結果一覧のクリック経路に行メニューがない |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 結果から直接タグ解除やプロパティ表示ができない |
| 再現手順 | タグ結果を開き有効なファイル行を右クリック |
| 重要度 | P1 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:754 ShowFileContextMenuCore |
| Rust版の根拠 | src/view/tags.rs:22 tab |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 実在対象を検証して共通メニューへ接続 |
| 実装難易度 | 中 |
| 未検証事項 | タグ結果の消失項目・別親の複数選択 |

### 12-11 圧縮・展開の子メニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 圧縮・展開の子メニュー |
| WPF版の仕様 | 全件存在時に圧縮、対象ZIPには展開先を選ぶ・ここ・スマート・子フォルダー |
| Rust版の仕様 | 圧縮プリセットと設定、全件が書庫拡張子なら4経路とパスワード等を提供 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 対象判定と圧縮の既定候補が異なる |
| 再現手順 | ZIP・7z・同名拡張子のテキストを順に右クリック |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:49 CreateExtractionMenu |
| Rust版の根拠 | src/context_menu.rs:153 row_submenu |
| テストの根拠 | archive / extract-menu |
| 推奨対応 | 書庫種別と失敗時案内をそろえる |
| 実装難易度 | 低 |
| 未検証事項 | 壊れた書庫と異種混在の有効条件 |

### 12-12 よく使う操作からの子メニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | よく使う操作からの子メニュー |
| WPF版の仕様 | 表示中の有効な子項目も複製し実行先を共有 |
| Rust版の仕様 | タグ・圧縮・展開の階層は保持、プログラムから開くは単独コマンド |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 登録したプログラムから開くに推奨先の階層がない |
| 再現手順 | プログラムから開くを登録し通常欄と★を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Modern.cs:152 CloneFavoriteChildren |
| Rust版の根拠 | src/context_menu.rs:124 frequent |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 通常欄と同じアプリ候補を表示 |
| 実装難易度 | 中 |
| 未検証事項 | 同じ拡張子での候補の一致 |

### 12-13 Shell拡張の遅延表示と実行

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Shell拡張の遅延表示と実行 |
| WPF版の仕様 | 標準動詞を除外し子階層を取得、背景共有には補完処理あり |
| Rust版の仕様 | 別スレッドで取得し標準動詞を除外、選択したIDを実行 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 背景共有の専用補完がなく、低速な拡張で再度開く必要あり |
| 再現手順 | 共有機能のある検証環境で背景のShell拡張を展開 |
| 重要度 | P1 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Modern.cs:177 AttachLazyShellMenu |
| Rust版の根拠 | src/shell/menu/extensions.rs:182 track |
| テストの根拠 | shell::menu::extensions::tests::filters_standard_verbs_without_matching_extensions（成功） |
| 推奨対応 | 背景共有と遅い拡張で列挙から実行まで試験 |
| 実装難易度 | 高 |
| 未検証事項 | 個別の拡張・所有者描画・共有子項目 |

### 12-14 従来のWindowsメニュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 従来のWindowsメニュー |
| WPF版の仕様 | 設定で表示、背景に作業ディレクトリを渡して実行 |
| Rust版の仕様 | 設定で表示、IContextMenuを呼び共通のInvokeCommandで実行 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 背景実行時のディレクトリ設定と取得フラグが異なる |
| 再現手順 | 別の作業場所で起動し背景の従来メニューからテスト用項目を作成 |
| 重要度 | P1 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:456 InvokeBackgroundCommand |
| Rust版の根拠 | src/shell/menu.rs:242 invoke |
| テストの根拠 | shell::menu::tests::windows_accepts_multiple_items_for_context_commands（成功） |
| 推奨対応 | 子メニューと新規作成先を実機で検証 |
| 実装難易度 | 中 |
| 未検証事項 | メニュー実行とCWD依存の拡張 |

### 12-15 背景のレイアウト・並べ替え・グループ化

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 背景のレイアウト・並べ替え・グループ化 |
| WPF版の仕様 | コンテンツを含む7表示、名前・日時・種類・サイズのソートとグループ指定 |
| Rust版の仕様 | 6表示、タグのソートを追加しグループ化で詳細に切替 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | コンテンツの項目がない |
| 再現手順 | 一覧余白でレイアウトと並べ替えの全候補を表示 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/ListViewEmptyAreaContextMenu.xaml.cs:136 ListViewEmptyAreaContextMenu |
| Rust版の根拠 | src/context_menu.rs:555 background、src/view/grid.rs:15 CHOICES |
| テストの根拠 | app::tests::background_sort_respects_direction_and_hidden_column_after_refresh（成功） ／ file / background |
| 推奨対応 | 背景とツールバー両方の表示候補を統一 |
| 実装難易度 | 中 |
| 未検証事項 | 表示切替後の選択とフォーカス |

### 12-16 背景の貼り付けとショートカット

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 背景の貼り付けとショートカット |
| WPF版の仕様 | 通常は貼付可能時のみ、ショートカットは常設 |
| Rust版の仕様 | 通常はファイル、ショートカットはファイルかテキストを条件にする |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 空クリップボード時のショートカット有効条件が違う |
| 再現手順 | 空・テキスト・ファイルで背景の2項目を比較 |
| 重要度 | P3 |
| WPF版の根拠 | ShellContextMenu/ListViewEmptyAreaContextMenu.xaml.cs:234 ListViewEmptyAreaContextMenu |
| Rust版の根拠 | src/context_menu.rs:505 from_formats |
| テストの根拠 | context_menu::tests::background_paste_and_favorites_use_the_same_mock_clipboard_formats（成功） ／ file / background |
| 推奨対応 | 形式別に表示状態と実行結果をそろえる |
| 実装難易度 | 低 |
| 未検証事項 | 実クリップボードの遅延レンダリング |

### 12-17 背景の更新・新規・現在地操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 背景の更新・新規・現在地操作 |
| WPF版の仕様 | 新規3種、ピン留め2種、端末、プロパティ。更新は呼出元からコマンド未指定 |
| Rust版の仕様 | 同種の操作、更新処理と現在地のパスコピーあり |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 更新の接続と現在地コピーが異なりWPFの更新実効性に留保 |
| 再現手順 | 2ペインで非アクティブ側の余白を開き実行対象を確認 |
| 重要度 | P3 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:1084 ShowFolderContextMenuCore |
| Rust版の根拠 | src/context_menu.rs:555 background |
| テストの根拠 | file / background |
| 推奨対応 | 更新後の表示と各操作の対象ディレクトリを試験 |
| 実装難易度 | 低 |
| 未検証事項 | 新規ショートカットとピン留めの実行 |

### 12-18 ごみ箱の項目・余白

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱の項目・余白 |
| WPF版の仕様 | 項目に復元と完全削除、余白に更新のみ |
| Rust版の仕様 | 項目に復元と完全削除、更新は一覧上部 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 余白から更新できない |
| 再現手順 | 検証用ごみ箱で行と余白の項目を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml.cs:875 ShowRecycleBinItemContextMenu |
| Rust版の根拠 | src/view/recycle.rs:424 list |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 余白の更新を追加し対象外のファイル操作を禁止 |
| 実装難易度 | 低 |
| 未検証事項 | 実ごみ箱の操作は行わない |

### 12-19 ネットワークの項目・余白

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ネットワークの項目・余白 |
| WPF版の仕様 | 対象だけを開くかパスをコピー、余白は更新 |
| Rust版の仕様 | クリック行の開く・パスコピーと余白の更新にメッセージを送出 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | メニューの対象と発行コマンドが一致 |
| 再現手順 | 模擬行の右クリックから2操作と余白更新の宛先を確認 |
| 重要度 | — |
| WPF版の根拠 | Views/Pages/ExplorerPage.Network.cs:10 ShowNetworkContextMenu |
| Rust版の根拠 | src/view/home.rs:196 network_rows |
| テストの根拠 | view::home::network_context_menus_act_only_on_the_clicked_row_or_empty_space（成功） |
| 推奨対応 | メニュー試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実機起動は別項目 |

### 12-20 ドライブ・OneDrive・ナビゲーション

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ドライブ・OneDrive・ナビゲーション |
| WPF版の仕様 | ホームやツリーのドライブ等は移動、通常の配下項目は共通メニューとShell |
| Rust版の仕様 | サイドバーの場所は移動、実フォルダーの一覧は共通メニューとShell |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 独自のデバイス操作は双方で見当たらずプロバイダーの実行可否は未立証 |
| 再現手順 | サイドバー・ホーム・配下の行で表示と実行を照合 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml:1086 ホーム、ShellContextMenu/FilesContextMenuWrapper.cs:148 ShowContextMenu |
| Rust版の根拠 | src/view/sidebar.rs:390 children、src/context_menu.rs:215 choose |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 同期・リムーバブル環境で個別の動詞を比較 |
| 実装難易度 | 中 |
| 未検証事項 | 実機のクラウドと外付けドライブ |

### 12-21 お気に入りの右クリック

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | お気に入りの右クリック |
| WPF版の仕様 | サイドバーに新しいタブ・ピン解除・削除、ポップアップにも新しいタブ・削除 |
| Rust版の仕様 | サイドバーの右クリックは編集画面、一覧ではボタンから実行 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 新規タブの右クリック経路がなくピン解除に保存が要る |
| 再現手順 | ピン留めした場所と一覧の同じ場所を右クリック |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Windows/MainWindowViewModel.cs:716 PopulateFavoriteContextMenu |
| Rust版の根拠 | src/view/sidebar.rs:404 children |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 従来の3操作を右クリックから直接提供 |
| 実装難易度 | 低 |
| 未検証事項 | 編集をキャンセルしたときの保存有無 |

### 12-22 タブの移動・ロック・閉じる

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブの移動・ロック・閉じる |
| WPF版の仕様 | 反対側への移動は分割時、ロック中も可能。複製と左右・他を閉じる等を提供 |
| Rust版の仕様 | 反対側への移動は未分割でも分割を作りロック時に制限、既存ウィンドウ宛ても提示 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ロックと分割の移動可否が逆になる条件あり |
| 再現手順 | 分割有無とロック有無を組合せ反対側へ移動を確認 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerPageViewModel.PaneTabs.cs:11 CanMoveTabToPane |
| Rust版の根拠 | src/context_menu.rs:309 tab、src/desktop.rs:250 action |
| テストの根拠 | app::tabs::tests::lock_reorder_duplicate_and_close_keep_selected_id（成功） |
| 推奨対応 | ロックの意味を移動先別に統一 |
| 実装難易度 | 中 |
| 未検証事項 | 右クリック時のアクティブタブ維持 |

### 12-23 タブグループの割当と見出し

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブグループの割当と見出し |
| WPF版の仕様 | 新規・既存へ追加・除外、見出しで編集・解除・タブ追加 |
| Rust版の仕様 | 所属先を直列表示し見出しから反対ペインへの移動も可能 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 現在グループの無効表示を省き見出しの移動先を追加 |
| 再現手順 | グループ所属タブと見出しを順に右クリック |
| 重要度 | P3 |
| WPF版の根拠 | Controls/TabGroupMenus.cs:30 CreateTabMenu、Controls/TabGroupMenus.cs:57 CreateGroupMenu |
| Rust版の根拠 | src/context_menu.rs:296 group、src/context_menu.rs:407 tab |
| テストの根拠 | app::panes::tests::group_transfer_preflights_all_members_and_keeps_destination_group_distinct（成功） |
| 推奨対応 | 操作不可の理由と移動後の所属を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 折り畳み時の実行 |

### 12-24 閉じたタブの履歴とタブ帯余白

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 閉じたタブの履歴とタブ帯余白 |
| WPF版の仕様 | 追加ボタンに最近閉じたタブと消去、縦タブ余白にも再開と表示方式 |
| Rust版の仕様 | 追加ボタンは縦横とも履歴と消去、余白の専用メニューは未検出 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 縦タブの余白で表示方式や再開を指定できない |
| 再現手順 | 縦タブで追加ボタンと空白部分を右クリック |
| 重要度 | P2 |
| WPF版の根拠 | Controls/ClosedTabMenus.cs:61 Populate、Views/Pages/ExplorerPage.xaml.cs:8119 TabDisplayContextMenu_Opened |
| Rust版の根拠 | src/context_menu.rs:659 closed_tabs |
| テストの根拠 | app::tests::right_click_on_tab_add_button_requests_history_in_both_layouts（成功） |
| 推奨対応 | 縦タブの余白の操作を追加 |
| 実装難易度 | 低 |
| 未検証事項 | 空履歴時の初期表示 |

### 12-25 パンくずの省略部分

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | パンくずの省略部分 |
| WPF版の仕様 | 省略記号が収まらなければ現在地の右クリックから隠れた祖先へ移動 |
| Rust版の仕様 | 省略記号のポップアップに祖先を列挙、現在地の代替メニューなし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 極小幅での代替経路がない |
| 再現手順 | 深いフォルダーで幅を縮め現在地を右クリック |
| 重要度 | P3 |
| WPF版の根拠 | Controls/OverflowBreadcrumbBar.cs:214 MeasureOverride |
| Rust版の根拠 | src/view.rs:1178 overflow |
| テストの根拠 | view::tests::breadcrumb_overflow_lists_every_hidden_parent_and_navigates_only_on_choice（成功） |
| 推奨対応 | 極小幅の現在地からも祖先を選べるようにする |
| 実装難易度 | 低 |
| 未検証事項 | 最小幅と長いUnicode名 |

### 12-26 列ヘッダーの列設定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列ヘッダーの列設定 |
| WPF版の仕様 | 名前と対象外のクラウド列は無効、保存順と候補を表示 |
| Rust版の仕様 | 列の表示変更に作成日時やリセットを追加、特殊一覧は別実装 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 列の候補・リセット・特殊一覧での可否が異なる |
| 再現手順 | 通常フォルダーとごみ箱の列見出しを右クリック |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.ColumnSettings.cs:160 OpenMenu |
| Rust版の根拠 | src/context_menu.rs:463 columns |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 通常と仮想一覧の列設定を比較し不足を補う |
| 実装難易度 | 中 |
| 未検証事項 | OneDrive外・ごみ箱での列の可否 |

## 13 圧縮・展開

### 13-01 ZIPと7zの圧縮名・既存名保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ZIPと7zの圧縮名・既存名保護 |
| WPF版の仕様 | 単独は元の拡張子を含む名前、複数は親名。連番で衝突回避 |
| Rust版の仕様 | 同じ命名、作業完了後に上書き禁止で公開 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 標準の単一・複数・再作成で命名が一致 |
| 再現手順 | ドット付き名1件と2件を同じ親で繰り返し圧縮 |
| 重要度 | — |
| WPF版の根拠 | Services/ArchiveCreation.cs:49 DefaultName |
| Rust版の根拠 | src/archive.rs:197 process_to |
| テストの根拠 | archive::tests::wpf_archive_default_names_preserve_extensions_and_use_the_parent（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 1万以上の連番・次分割片だけが既存の場合 |

### 13-02 圧縮エンジンと7-Zip連携

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 圧縮エンジンと7-Zip連携 |
| WPF版の仕様 | 同梱DLLの7-ZipをZIPと7zに利用。自動非暗号7zはLZMA |
| Rust版の仕様 | zipとsevenz-rust2等のライブラリを使用、7z圧縮は無圧縮以外LZMA2 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | DLL不要だが圧縮方式が変わる。全コーデックの互換は未実証 |
| 再現手順 | 自動スレッド・無暗号で作成し方式と内容を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Services/ArchiveCreation.cs:181 WriteSevenZip |
| Rust版の根拠 | src/archive/seven.rs:92 compress_seven |
| テストの根拠 | archive::seven::solid::tests::explicit_threads_or_password_enable_solid_blocks_and_round_trip（成功） |
| 推奨対応 | 両エンジンで生成した書庫の往復を追加 |
| 実装難易度 | 中 |
| 未検証事項 | 同梱版読み込み・他社ツール |

### 13-03 ZIP圧縮レベルとスレッド

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ZIP圧縮レベルとスレッド |
| WPF版の仕様 | 4段階。標準は3、スレッドを自動またはCPU数まで指定 |
| Rust版の仕様 | 6段階で標準は6。ZIPに同等のスレッド選択なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 低・高が増えたが並列度の指定を失う |
| 再現手順 | 圧縮設定をZIPにして全候補を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Windows/CreateArchiveDialog.cs:79 UpdateFormat |
| Rust版の根拠 | src/archive/options.rs:129 into_job |
| テストの根拠 | archive::options::tests::compression_dialog_translates_options_and_input_errors（成功） |
| 推奨対応 | スレッド指定の扱いを明示し表示と実効値を試験 |
| 実装難易度 | 中 |
| 未検証事項 | 非標準レベルごとの他製品展開 |

### 13-04 7zの詳細設定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 7zの詳細設定 |
| WPF版の仕様 | 6段階、辞書1〜64MiB、単語16〜256、スレッドとメモリ見積り |
| Rust版の仕様 | 同じ辞書・単語候補。圧縮時にスレッドとメモリ目安を表示 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 無圧縮時はRustでスレッド・メモリ欄を出さず、暗号化時の自動並列度や推定式も異なる |
| 再現手順 | 7z標準から無圧縮へ切り替え自動と手動を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Windows/CreateArchiveDialog.cs:90 IsSevenZip |
| Rust版の根拠 | src/archive/options.rs:200 show |
| テストの根拠 | archive::options::tests::dialog_preserves_custom_7z_threads_and_the_matching_memory_estimate（成功） |
| 推奨対応 | 自動設定の意味と見積り範囲を併記 |
| 実装難易度 | 低 |
| 未検証事項 | 実際のメモリ最大値 |

### 13-05 パスワード付きZIP作成

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | パスワード付きZIP作成 |
| WPF版の仕様 | AES256、ZIPのパスワードを印字可能ASCIIに制限 |
| Rust版の仕様 | AES256。確認入力と一致すれば非ASCIIも通す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 日本語を許容。Rust内往復とWPFでの復号可能性は別 |
| 再現手順 | 使い捨ての英数字と日本語で暗号化し別版で展開 |
| 重要度 | P1 |
| WPF版の根拠 | Views/Windows/CreateArchiveDialog.cs:121 UpdateSettings |
| Rust版の根拠 | src/archive.rs:329 compress |
| テストの根拠 | archive::tests::protected_archives_publish_only_after_correct_password（成功） |
| 推奨対応 | 非ASCII時の相互利用を実証するか互換設定を用意 |
| 実装難易度 | 中 |
| 未検証事項 | WPF同梱版と外部アプリによる復号 |

### 13-06 7z暗号化とヘッダー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 7z暗号化とヘッダー |
| WPF版の仕様 | 暗号時はヘッダーも暗号化 |
| Rust版の仕様 | 暗号時にヘッダー暗号化を有効化し復号後のみ出力 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | コードと同一版内の復号試験はあるが、WPF生成物の読込と非開示範囲は未実証 |
| 再現手順 | 7z書庫を暗号化しパスワードなしで一覧取得を試す |
| 重要度 | P2 |
| WPF版の根拠 | Services/SevenZipWriterNative.cs:149 SetProperties |
| Rust版の根拠 | src/archive/seven.rs:92 compress_seven |
| テストの根拠 | archive::tests::protected_archives_publish_only_after_correct_password（成功） |
| 推奨対応 | WPF生成物を開きファイル名非開示も確認 |
| 実装難易度 | 低 |
| 未検証事項 | 外部リーダー・空フォルダーのみの場合 |

### 13-07 圧縮中のリンク・入力変更

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 圧縮中のリンク・入力変更 |
| WPF版の仕様 | リンクを除外して続行。通常ファイルは開いたハンドルで種別・サイズ・更新日時を確認 |
| Rust版の仕様 | 列挙時にリンクがあれば操作を中止。ZIPは通常open、7zは再解析ポイントとサイズを再確認 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ZIPの列挙後のリンク差替え、両形式の同サイズ入力変更をWPFと同条件で検出できない |
| 再現手順 | 圧縮待ちの専用項目を同サイズで編集し別の合成ファイルへのリンクでも試す |
| 重要度 | P1 |
| WPF版の根拠 | Services/SevenZipWriterNative.cs:59 OpenInput |
| Rust版の根拠 | src/archive.rs:329 compress |
| テストの根拠 | archive::seven::solid::tests::solid_sources_open_on_demand_release_at_eof_and_reject_changed_sizes（成功） |
| 推奨対応 | 圧縮元の再解析を避け読取ハンドルで版を検証 |
| 実装難易度 | 中 |
| 未検証事項 | ZIPで別内容が混入するか |

### 13-08 分割書庫の作成・公開失敗

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割書庫の作成・公開失敗 |
| WPF版の仕様 | 設定画面は7zのみ。後続片から公開し失敗時は公開済みを削除 |
| Rust版の仕様 | ZIPと7zで.001を最後に公開、失敗時は公開した個数を報告して残す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 後発の競合などで末尾側の分割片が残り得る |
| 再現手順 | 複数片に分け公開途中に同名の先頭片が作成される条件で確認 |
| 重要度 | P2 |
| WPF版の根拠 | Services/ArchiveCreation.cs:229 Publish |
| Rust版の根拠 | src/archive/volumes.rs:37 split |
| テストの根拠 | archive::volumes::tests::both_formats_split_and_seek_across_parts_without_overwriting（成功） |
| 推奨対応 | 残存片の一覧と安全な復旧手順を案内 |
| 実装難易度 | 中 |
| 未検証事項 | 公開中の競合・容量不足 |

### 13-09 展開の対象形式と破損の予備判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開の対象形式と破損の予備判定 |
| WPF版の仕様 | 全選択が拡張子.zipかつ先頭PK、4バイト以上で有効 |
| Rust版の仕様 | 拡張子ZIP・7zと各.001で候補にし実行時に解析 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 壊れた.zipにも表示し実行時にエラー。WPFでの7z作成と7z展開は別 |
| 再現手順 | 通常テキストの拡張子だけを.zipにして右クリック |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:2178 IsZipFile |
| Rust版の根拠 | src/app.rs:762 SelectionTotals::change |
| テストの根拠 | app::tests::archive_menu_uses_selection_totals_and_cancel_keeps_selection（成功） |
| 推奨対応 | 失敗時に不正な書庫名と理由を示す |
| 実装難易度 | 低 |
| 未検証事項 | 不正な.001と混在選択 |

### 13-10 7zと分割片の展開

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 7zと分割片の展開 |
| WPF版の仕様 | 独自展開はZIP限定 |
| Rust版の仕様 | 7z、ZIP/7zの先頭分割片からの読取に対応 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 7zのDeflate、BZip2、PPMd、Zstd、LZ4、Brotliも対象 |
| 再現手順 | 合成7zと.001を先頭から開き内容を照合 |
| 重要度 | — |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:22 CanExtractArchives |
| Rust版の根拠 | src/archive/seven.rs:130 extract_seven |
| テストの根拠 | archive::seven::codecs::seven_extracts_additional_methods（成功） |
| 推奨対応 | 対応形式・分割の種類と上限を明示 |
| 実装難易度 | — |
| 未検証事項 | 全バージョンの7-Zip生成物 |

### 13-11 展開先の手入力と参照

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開先の手入力と参照 |
| WPF版の仕様 | 単一なら書庫名を初期値とする入力欄。新規の子名または参照した既存の場所へ |
| Rust版の仕様 | フォルダー選択ダイアログで対象を選び直接展開。複数は詳細から共通先も指定 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 新しい末尾フォルダーを手入力して一度で作成する専用欄がない。OSダイアログに日本語固定文言 |
| 再現手順 | Ctrl+Eで存在しない子名を目的地に指定 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:151 RunExtractionAsync |
| Rust版の根拠 | src/shell/picker.rs:23 choose |
| テストの根拠 | archive::options::tests::multiple_extraction_keeps_destination_and_collision_policy（成功） ／ r-progress |
| 推奨対応 | 手入力による新規パスと翻訳済みの参照を提供 |
| 実装難易度 | 中 |
| 未検証事項 | 実OSのフォルダー新規作成 |

### 13-12 ここに展開とスマート展開

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ここに展開とスマート展開 |
| WPF版の仕様 | 最上位が1項目ならスマートでそのまま、複数なら書庫名の子に展開 |
| Rust版の仕様 | 通常は直下、スマートでは一時展開先の最上位数で同じ分岐 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 空フォルダーを含む主要な分岐と拡張子を保持 |
| 再現手順 | 単一ファイルと複数の最上位項目の書庫をそれぞれ展開 |
| 重要度 | — |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:91 NeedsSmartExtractionFolder |
| Rust版の根拠 | src/archive.rs:260 process_to |
| テストの根拠 | archive::tests::smart_unwraps_single_item_and_here_preserves_extensions（成功） ／ archive / extract-menu |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 空書庫・異なる区切り文字の混在 |

### 13-13 書庫名のフォルダーへの展開

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 書庫名のフォルダーへの展開 |
| WPF版の仕様 | 同名があれば最初の別名は (2) |
| Rust版の仕様 | 直接の同名フォルダー展開は最初の別名が (1) |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 既存フォルダーを保護するが番号がずれる |
| 再現手順 | 資料.zipと既存の資料フォルダーを並べて資料へ展開 |
| 重要度 | P3 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:98 CreateUniqueExtractionFolder |
| Rust版の根拠 | src/shell.rs:297 publish_unique |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 番号の開始値を統一または明記 |
| 実装難易度 | 低 |
| 未検証事項 | 極端に長い連番名 |

### 13-14 展開の上書き同意後の変更検知

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開の上書き同意後の変更検知 |
| WPF版の仕様 | 公開時に本体と名前付きストリームのハッシュを含む版を再照合 |
| Rust版の仕様 | 退避前に開いたハンドルでID・時刻・サイズ・属性等を照合、内容の比較なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋独立プローブ |
| 差分内容 | 同意後の編集が版の比較値を変えなければ古い同意で上書きし得る。合成試験で比較値6項目が一致しても内容が違う状態を再現。誤上書き自体は未立証 |
| 再現手順 | 合成ZIPの置換確認中に対象の内容を同長で変更して日時を戻し、置換を承認 |
| 重要度 | P0 |
| WPF版の根拠 | Services/FileVersion.cs:29 MatchesOpenFile |
| Rust版の根拠 | src/journal/publication.rs:32 replace_confirmed |
| テストの根拠 | Probe-FileVersion.ps1（前提条件） |
| 推奨対応 | 同意時と退避前の本体・追加ストリームを照合し差異時は拒否 |
| 実装難易度 | 高 |
| 未検証事項 | 同サイズ・更新日時復元時の実出力 |

### 13-15 展開時の競合選択と失敗時の復元

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開時の競合選択と失敗時の復元 |
| WPF版の仕様 | 書庫単位に上書きを確認し各ファイルの公開を保護 |
| Rust版の仕様 | 直接展開では複数書庫分を確認、詳細で連番・確認・中止。置換を含む場合は公開済みも逆順で復旧 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 実画面はWPFがはい・いいえ、Rustは中止・連番・上書きの3択。共に書込み前に中止。直接展開で置換不能の場合は連番へ切り替える経路もある |
| 再現手順 | 複数書庫に既存名との競合を含め、確認中に別の保存先を占有 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:2297 ExtractZipArchiveCancellable |
| Rust版の根拠 | src/archive/overwrite.rs:328 publish_confirmed |
| テストの根拠 | archive::overwrite::tests::a_late_collision_rolls_back_replacements_and_new_tree_but_not_the_new_save（成功） ／ conflict |
| 推奨対応 | 保存名変更や途中失敗の残存先を一覧で示す |
| 実装難易度 | 中 |
| 未検証事項 | 共有先での復旧・退避ファイル処理 |

### 13-16 展開後に複数フォルダーを選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開後に複数フォルダーを選択 |
| WPF版の仕様 | 新規の直下フォルダー群をRevealFoldersへ渡す。対象コントロールはDataGridかListView |
| Rust版の仕様 | 先頭の出力名だけをPublishedとして返し、ファイルでも選択候補 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 複数を一括選択する情報が失われる。WPFのFastDataGridでの実選択も未確認 |
| 再現手順 | 2つのZIPでそれぞれ子フォルダーへ展開し選択数を確認 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:255 RunExtractionAsync |
| Rust版の根拠 | src/archive/extraction.rs:232 publish_new |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 確定した新規フォルダー群を表示順でまとめて選択 |
| 実装難易度 | 中 |
| 未検証事項 | 両版の現在の詳細表示とフォーカス |

### 13-17 展開時のパスワード要求

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 展開時のパスワード要求 |
| WPF版の仕様 | 各ZIPの暗号化を調べて入力、選択時は展開先と同じ画面 |
| Rust版の仕様 | 共通パスワードを指定でき、空欄なら暗号化された書庫ごとに要求 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 選択画面と入力が別になり、複数の共通入力も可能 |
| 再現手順 | 異なるパスワードのZIPを複数展開 |
| 重要度 | P3 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:164 RunExtractionAsync |
| Rust版の根拠 | src/archive/extraction.rs:51 ask_password |
| テストの根拠 | archive::extraction::tests::different_passwords_and_cancellation_are_scoped_to_each_encrypted_archive（成功） |
| 推奨対応 | 個別入力と中止条件を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 実UIのフォーカス、伏字、IME |

### 13-18 進捗の項目・容量・時間表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 進捗の項目・容量・時間表示 |
| WPF版の仕様 | 圧縮時は処理中の名前や並列数、件数・バイト・速度・残り時間、展開は書庫名と進捗率 |
| Rust版の仕様 | 圧縮・展開とも件数、サイズ、現在/平均速度、経過と残り秒数 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 圧縮中の現在のファイル名や並列数がなく、停止箇所を特定しにくい |
| 再現手順 | 複数項目を圧縮中に処理ファイル名を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Views/Windows/ArchiveProgressDialog.cs:144 Render |
| Rust版の根拠 | src/view/archive_progress.rs:204 content |
| テストの根拠 | view::archive_progress::tests::extraction_progress_translates_counts_and_times（成功） ／ r-progress |
| 推奨対応 | 処理中の項目名と該当処理を表示 |
| 実装難易度 | 低 |
| 未検証事項 | 長い名前と低速時の見え方 |

### 13-19 圧縮速度の推移グラフ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 圧縮速度の推移グラフ |
| WPF版の仕様 | 履歴を右端まで描画しテーマに追随 |
| Rust版の仕様 | 直近64標本を用い最新を右端に配置、塗りの濃淡を適用 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 最新データの向きと過去標本の移動は一致 |
| 再現手順 | 速度が変化する圧縮で新規標本の位置を確認 |
| 重要度 | — |
| WPF版の根拠 | Views/Windows/ArchiveProgressDialog.cs:185 DrawRate |
| Rust版の根拠 | src/view/archive_progress.rs:39 plot |
| テストの根拠 | view::archive_progress::tests::newest_sample_stays_on_right_and_older_samples_move_left（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実測値の反映とテーマ視認性 |

### 13-20 大規模・高倍率展開時の確認

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 大規模・高倍率展開時の確認 |
| WPF版の仕様 | 通常の上書き可否とは別の容量確認が独自展開に見当たらない |
| Rust版の仕様 | 累計1GiB超、書庫単位で100倍超、累計10万項目超のいずれかで追加確認 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 高倍率等で継続意思を確認するがディスク容量の保証ではない |
| 再現手順 | 小さく安全な高圧縮率の合成書庫で確認を中止 |
| 重要度 | — |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:2236 ExtractZipArchiveCancellable |
| Rust版の根拠 | src/archive.rs:433 prepare_output |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | しきい値と容量不足の扱いを表示 |
| 実装難易度 | — |
| 未検証事項 | 境界値、承認待ち中の中止 |

### 13-21 キャンセルの確定境界

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | キャンセルの確定境界 |
| WPF版の仕様 | 展開の公開前までキャンセル、圧縮分割は公開中も中止判定 |
| Rust版の仕様 | 処理中のフラグを確認し確定開始後はキャンセルボタンを無効化 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 分割書庫を公開し始めた後のキャンセル可否に差 |
| 再現手順 | 分割片を作成して確定段階で中止可否を確認 |
| 重要度 | P2 |
| WPF版の根拠 | Services/ArchiveCreation.cs:229 Publish |
| Rust版の根拠 | src/view/archive_progress.rs:294 content |
| テストの根拠 | archive::tests::cancelled_transfer_writes_nothing（成功） |
| 推奨対応 | 処理中と確定中の中断可否を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 長時間の終了処理・ウィンドウ閉鎖 |

### 13-22 破損・失敗時の複数書庫の公開範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 破損・失敗時の複数書庫の公開範囲 |
| WPF版の仕様 | 書庫ごとに全内容を検査して公開し、後続エラーで終了 |
| Rust版の仕様 | 全書庫を一時展開した後に公開し、後続の解析失敗時も初回分を未公開に保つ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 1件目が正常でも2件目破損なら出力されない。公開中の失敗は別経路 |
| 再現手順 | 正常ZIPの後にPKで始まる破損ZIPを選択し一括展開 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Extraction.cs:160 RunExtractionAsync |
| Rust版の根拠 | src/archive.rs:247 process_to |
| テストの根拠 | archive::tests::bad_second_zip_prevents_publication_of_first（成功） |
| 推奨対応 | 失敗した書庫名と未公開の範囲を表示 |
| 実装難易度 | 低 |
| 未検証事項 | 実際のエラー表示と翻訳 |

### 13-23 不正な格納パスの拒否

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 不正な格納パスの拒否 |
| WPF版の仕様 | 絶対パス、親逸脱、曖昧なWindows名、既存リンク等を事前検査 |
| Rust版の仕様 | ZIPのenclosed_name、両形式で成分ごとの名前検査とリンク拒否 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 格納名の親逸脱・デバイス名・ストリームの拒否を確認 |
| 再現手順 | 既存の不正名回帰試験で出力前拒否を確認 |
| 重要度 | — |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.cs:2236 ExtractZipArchiveCancellable |
| Rust版の根拠 | src/archive.rs:518 relative |
| テストの根拠 | archive::tests::rejects_traversal_drives_devices_and_streams（成功） |
| 推奨対応 | 維持 |
| 実装難易度 | — |
| 未検証事項 | 実展開先の親を同時に差し替えるケース |

### 13-24 完了・中止後の選択とフォーカス

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 完了・中止後の選択とフォーカス |
| WPF版の仕様 | 圧縮完了は先頭を選択してフォーカスは強制しない。展開時は所有者がアクティブなら一覧へ戻す |
| Rust版の仕様 | 要求世代の一致時に再読込、公開前の中止では選択を維持 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 成功時とエラー後に実際のキー入力がどこに届くか未確認 |
| 再現手順 | 圧縮・展開を完了または中止し直後に矢印キーを押す |
| 重要度 | P2 |
| WPF版の根拠 | Helpers/FileListDialogFocus.cs:21 RevealItems |
| Rust版の根拠 | src/app.rs:2912 update |
| テストの根拠 | app::tests::archive_menu_uses_selection_totals_and_cancel_keeps_selection（成功） |
| 推奨対応 | 完了直後のキーと別タブへ移った場合を比較 |
| 実装難易度 | 低 |
| 未検証事項 | 実際のキーボードフォーカス |

## 14 ホームとナビペイン

### 14-01 ホームへの移動と進行中の読込取消

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホームへの移動と進行中の読込取消 |
| WPF版の仕様 | ホームへ移動してフォルダーの監視を停止 |
| Rust版の仕様 | 空パスでホームに遷移し以前の読込結果を無視 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 遅れて届く一覧でホームが置き換わらない |
| 再現手順 | 読込開始直後にホームへ移動 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:1501 NavigateToHome |
| Rust版の根拠 | app.rs:2114 update、view/sidebar.rs:268 draw |
| テストの根拠 | app::tests::home_cancels_pending_load_and_restores_without_a_file_path（成功） ／ home |
| 推奨対応 | 履歴回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 低速実共有での取消 |

### 14-02 ホームのセクション構成と折りたたみ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホームのセクション構成と折りたたみ |
| WPF版の仕様 | クイックアクセス、ドライブ、ネットワークの場所、最近のファイル |
| Rust版の仕様 | ドライブをPCとして表示し各欄を折りたためる |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 合成画面でもドライブとPCの見出し差、Rustはホームに履歴の管理ボタン |
| 再現手順 | 同じ表示項目でホームに移動 |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerPage.xaml:1216 ExplorerHomeContentTemplate |
| Rust版の根拠 | view/home.rs:15 section、441 draw |
| テストの根拠 | home |
| 推奨対応 | 見出しと履歴操作の違いを案内 |
| 実装難易度 | 低 |
| 未検証事項 | 展開状態の長期保持 |

### 14-03 クイックアクセスの構成

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | クイックアクセスの構成 |
| WPF版の仕様 | お気に入りから標準パスとごみ箱を抽出し最近のフォルダーを別表示 |
| Rust版の仕様 | ピン留め全件、未登録のごみ箱、既知の場所、最近のフォルダーを合成 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 標準外のピンや削除した標準フォルダーがホームに出る条件が違う |
| 再現手順 | 標準外のフォルダーをピン留めし標準登録を一つ除いて再表示 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:1804 ReadPinnedFolders、ExplorerViewModel.Responsiveness.cs:418 RefreshHomeWidgetsAsync |
| Rust版の根拠 | view/home.rs:462 draw |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | ホームとピン一覧の表示条件を明記 |
| 実装難易度 | 低 |
| 未検証事項 | 表記差による重複 |

### 14-04 最近のフォルダーの到達性判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 最近のフォルダーの到達性判定 |
| WPF版の仕様 | 上位件数を先に選定、存在を確認して表示 |
| Rust版の仕様 | 上位から欠損を除外し更新時に再照会 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 下位候補を補充しない |
| 再現手順 | 上位1件が欠損した状態で更新後に復旧 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:1834 ReadRecentFolders |
| Rust版の根拠 | app/home_history.rs:57 sync_home、105 available |
| テストの根拠 | app::home_history::tests::recent_folders_respect_the_limit_before_filtering_and_reappear_after_refresh（成功） |
| 推奨対応 | 上限と再出現の試験維持 |
| 実装難易度 | — |
| 未検証事項 | 実切断ドライブ |

### 14-05 最近のファイルの統合

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 最近のファイルの統合 |
| WPF版の仕様 | アプリ履歴の後にWindows履歴を足し重複・欠損除外で最大10 |
| Rust版の仕様 | 同条件、アプリ内に限定する切替あり |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 実Windows履歴の順、欠損、アクセス拒否の混在動作を未検証 |
| 再現手順 | 専用プロファイルで重複・削除済みを混ぜホーム表示 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:2323 ReadRecentFiles、WindowsRecentFiles.cs:12 EnumeratePaths |
| Rust版の根拠 | shell.rs:462 recent_files、app/home_history.rs:57 sync_home |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 隔離ユーザーの合成Shell履歴でテスト |
| 実装難易度 | 中 |
| 未検証事項 | 実Shell履歴 |

### 14-06 ホームから離れた後の表示保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホームから離れた後の表示保護 |
| WPF版の仕様 | 別世代や閉じたタブへ非同期結果を反映しない |
| Rust版の仕様 | フォルダーとファイルを独立した世代でキャンセル |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 古い照会結果で表示を上書きしない |
| 再現手順 | ホームを離れて再訪問後に古い結果を返す |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.Responsiveness.cs:409 RefreshHomeWidgetsAsync |
| Rust版の根拠 | app/home_history.rs:14 reset、21 receive、57 sync_home |
| テストの根拠 | app::home_history::tests::home_departure_cancels_checks_and_drops_results_from_the_previous_visit（成功） |
| 推奨対応 | 既存テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 実タブ大量切替 |

### 14-07 ドライブ一覧と容量バー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ドライブ一覧と容量バー |
| WPF版の仕様 | 準備済みドライブのボリューム名と総容量・空き容量を取得 |
| Rust版の仕様 | 論理ドライブを列挙し固定ディスクだけ容量を取得 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 未接続先や光学ドライブを起動しない設計。リムーバブルの容量表示も限定 |
| 再現手順 | 専用機に各種メディアを接続して比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:2231 LoadDrivesAsync |
| Rust版の根拠 | shell.rs:89 drives、view/home.rs:102 section |
| テストの根拠 | view::sidebar::tests::named_and_unnamed_drives_are_distinct_from_network_drives（成功） ／ home |
| 推奨対応 | 容量非表示条件を明確にする |
| 実装難易度 | 低 |
| 未検証事項 | USB・光学・切断ドライブ |

### 14-08 ホームのネットワークの場所

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホームのネットワークの場所 |
| WPF版の仕様 | 未登録案内と欄を無効にするボタン |
| Rust版の仕様 | ネットワーク入口とマップドドライブを表示 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | Rustは当該欄に直接の無効化ボタンがなく設定から変更 |
| 再現手順 | 合成のドライブ一覧で欄の有無を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:1234 ExplorerHomeContentTemplate、ExplorerViewModel.cs:2208 DisableNetworkPlacesWidget |
| Rust版の根拠 | view/home.rs:512 draw |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 表示対象と設定への導線を整理 |
| 実装難易度 | 低 |
| 未検証事項 | 実ネットワークは対象外 |

### 14-09 お気に入り追加と表示名編集

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | お気に入り追加と表示名編集 |
| WPF版の仕様 | 現在地から自動命名して追加し既存パスなら変更しない |
| Rust版の仕様 | 追加前と登録後に表示名・ピンを編集可能 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Rustは追加確定が必要で名称変更も可能 |
| 再現手順 | 同一場所で星を二度押し名前変更を試す |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1204 AddCurrentPathToFavorites、FavoriteService.cs:119 AddFavorite |
| Rust版の根拠 | view/toolbar.rs:52 run、view/favorites.rs:48 show |
| テストの根拠 | library::tests::favorites_search_pin_rename_and_remove（成功） |
| 推奨対応 | 追加確定と編集操作をガイドへ記載 |
| 実装難易度 | 低 |
| 未検証事項 | ルートドライブ時の名前 |

### 14-10 お気に入り検索と並び順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | お気に入り検索と並び順 |
| WPF版の仕様 | 表示名・パスの部分一致、ピン優先、登録順を保持 |
| Rust版の仕様 | 保存名・パスの部分一致、ピン優先で安定整列 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 翻訳表示を検索するWPFに対しRustは保存名を検索。任意の手動並べ替えは両版で未発見 |
| 再現手順 | 標準名を日本語で保存し英語表示名で検索 |
| 重要度 | P2 |
| WPF版の根拠 | FavoritesPopup.xaml.cs:50 RefreshResults |
| Rust版の根拠 | library.rs:114 search、view/sidebar.rs:102 favorite_name |
| テストの根拠 | library::tests::favorites_search_pin_rename_and_remove（成功） |
| 推奨対応 | 翻訳後の表示名も検索対象にする |
| 実装難易度 | 低 |
| 未検証事項 | 言語切替後の検索 |

### 14-11 お気に入りピンの反映と登録順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | お気に入りピンの反映と登録順 |
| WPF版の仕様 | ピン変更後にグループを再構築し同一項目へフォーカス |
| Rust版の仕様 | 登録順のままピンを切替え検索欄へフォーカス要求 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 移動した項目を再選択する処理が異なる |
| 再現手順 | 検索結果の途中の項目をピン留めしEnter |
| 重要度 | P2 |
| WPF版の根拠 | FavoritesPopup.xaml.cs:130 PinClicked、MainWindowViewModel.cs:670 RefreshPinnedFavorites |
| Rust版の根拠 | view/favorites.rs:198 show、library.rs:138 apply |
| テストの根拠 | app::tests::sidebar_groups_keep_pins_under_their_heading_and_network_in_the_compact_rail（成功） |
| 推奨対応 | 並べ替え後も選択したパスを追従 |
| 実装難易度 | 低 |
| 未検証事項 | キーボード連続操作 |

### 14-12 標準お気に入りとごみ箱の翻訳

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 標準お気に入りとごみ箱の翻訳 |
| WPF版の仕様 | 標準場所をNameResourceKeyで翻訳し独自名を維持 |
| Rust版の仕様 | 既知の場所と元名・翻訳名の比較で表示だけ翻訳 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 標準の翻訳表示と任意名を区別 |
| 再現手順 | 既定名と変更名のピンで表示言語を変更 |
| 重要度 | — |
| WPF版の根拠 | FavoriteService.cs:313 ApplyStandardNameResource |
| Rust版の根拠 | view/sidebar.rs:102 favorite_name |
| テストの根拠 | view::sidebar::tests::pins_translate_only_default_names_at_known_locations（成功） |
| 推奨対応 | 既知の場所以外の同名テストを維持 |
| 実装難易度 | — |
| 未検証事項 | 古い翻訳名 |

### 14-13 ナビゲーションペインの開閉とグループ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ナビゲーションペインの開閉とグループ |
| WPF版の仕様 | 手動で開くと全グループ展開、閉じると折りたたむ |
| Rust版の仕様 | 展開時の個別折りたたみを一時保持、縮小中は右側ポップアップ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 閉じて再度開いた時のグループ状態に差 |
| 再現手順 | ピンを折りたたみペインを閉じ再度開く |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:1218 RootNavigation_PaneOpened、1244 RootNavigation_PaneClosed |
| Rust版の根拠 | view/sidebar.rs:322 group_row、359 group_row |
| テストの根拠 | app::tests::sidebar_groups_keep_pins_under_their_heading_and_network_in_the_compact_rail（成功） ／ UIA指定の開閉 |
| 推奨対応 | 開閉時の状態保持方針を明示 |
| 実装難易度 | 低 |
| 未検証事項 | 再起動後の展開状態 |

### 14-14 クラウドドライブの候補

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | クラウドドライブの候補 |
| WPF版の仕様 | OneDriveに加え既定位置のiCloud PhotosとGドライブを条件付きで追加 |
| Rust版の仕様 | 既知の場所からOneDrive検出分をクラウド扱い |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | iCloud PhotosとGoogle Driveの専用候補なし。WPFのG固定判定には誤認余地 |
| 再現手順 | 隔離機で各クラウド設定時のグループを比較 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindowViewModel.cs:441 LoadCloudDrivesAsync |
| Rust版の根拠 | shell.rs:44 places、shell/onedrive.rs:173 detect、view/sidebar.rs:421 children |
| テストの根拠 | shell::onedrive::tests::accounts_ignore_invalid_unavailable_and_duplicate_paths（成功） |
| 推奨対応 | 各サービスの実際の同期先検出を検討 |
| 実装難易度 | 中 |
| 未検証事項 | 実アカウントの同期先 |

### 14-15 ナビゲーションからのタグ選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ナビゲーションからのタグ選択 |
| WPF版の仕様 | 左クリックでアクティブペインをtag:へ遷移 |
| Rust版の仕様 | 左クリックはタグ管理の絞り込み、中クリックはtag:を新規タブへ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 日常的な左クリックで現在タブにタグ一覧を開けない |
| 再現手順 | 両版で同じタグ名を通常クリックしタブとダイアログを比較 |
| 重要度 | P1 |
| WPF版の根拠 | MainWindowViewModel.cs:287 LoadTagsAsync、512 NavigateToPathInActivePane |
| Rust版の根拠 | view/sidebar.rs:457 children、app.rs:2094 update |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 通常クリックは現在タブへ、管理は別操作へ |
| 実装難易度 | 低 |
| 未検証事項 | 実タグがある画面でのクリック |

### 14-16 ごみ箱のホーム導線

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ごみ箱のホーム導線 |
| WPF版の仕様 | 標準お気に入り経由でごみ箱を提示 |
| Rust版の仕様 | クイックアクセス有効時は未ピンでもごみ箱を補完 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | お気に入りから除去後もRustではホームに残る |
| 再現手順 | ごみ箱のお気に入りを削除してホームを表示 |
| 重要度 | P3 |
| WPF版の根拠 | FavoriteService.cs:328 InitializeDefaultFavorites、ExplorerViewModel.cs:1804 ReadPinnedFolders |
| Rust版の根拠 | view/home.rs:474 draw、134 section |
| テストの根拠 | interop::tests::pinned_recycle_bin_round_trips_without_allowing_arbitrary_shell_paths（成功） |
| 推奨対応 | 削除と表示非表示の関係を案内 |
| 実装難易度 | 低 |
| 未検証事項 | 初期ピン削除後の実画面 |

## 15 ネットワーク

### 15-01 UNCサーバーと共有の分岐

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | UNCサーバーと共有の分岐 |
| WPF版の仕様 | サーバー直下はそのサーバーの2成分の共有だけを列挙、共有内は通常のファイル処理 |
| Rust版の仕様 | サーバーと共有を分離し目的のサーバー直下に一致する共有だけを受理 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 模擬列挙で別サーバー・深い子・不正パスを除く条件が一致 |
| 再現手順 | 模擬列挙で期待する直下共有と無関係な場所を混ぜる |
| 重要度 | — |
| WPF版の根拠 | Services/NetworkBrowserService.cs:158 Enumerate |
| Rust版の根拠 | src/shell/network.rs:167 describe |
| テストの根拠 | network::tests::network_worker_accepts_only_direct_shares_on_the_expected_pc（成功） |
| 推奨対応 | 受信側のパス検証を維持 |
| 実装難易度 | — |
| 未検証事項 | 実共有への到達性は未確認 |

### 15-02 ネットワーク機器の検出範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ネットワーク機器の検出範囲 |
| WPF版の仕様 | Shellのネットワーク名前空間からフォルダー以外も列挙し解析名が空でなければ候補化 |
| Rust版の仕様 | UNCサーバーまたは既知の名前空間・uuid・urn・SWD等の解析名だけを機器候補化 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 列挙できても未知のプロバイダーの解析名は表示対象外 |
| 再現手順 | 既知と未知の解析名を模擬して候補への採否を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Services/NetworkBrowserService.cs:166 Enumerate |
| Rust版の根拠 | src/shell/network.rs:73 device_identity |
| テストの根拠 | shell::network::tests::namespace_separates_devices_from_unc_navigation（成功） |
| 推奨対応 | 現物の解析名を照合し必要な形式を安全に追加 |
| 実装難易度 | 中 |
| 未検証事項 | 実機の列挙と未対応機器の有無 |

### 15-03 機器IDによる5分類

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 機器IDによる5分類 |
| WPF版の仕様 | 複合機、スキャナー、プリンター、PC・NAS、その他の順。完全一致またはドット境界 |
| Rust版の仕様 | 同じID順で判定し表示名は使わない。UNCサーバーも考慮 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 分類と優先順のロジックが一致 |
| 再現手順 | 模擬IDで複数分類と下位分類を比較 |
| 重要度 | — |
| WPF版の根拠 | Models/NetworkDeviceCategory.cs:10 Classify |
| Rust版の根拠 | src/shell/network.rs:93 classify |
| テストの根拠 | shell::network::tests::classifies_windows_ids_with_wpf_precedence_and_token_boundaries（成功） |
| 推奨対応 | 混合IDの試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実機のプロパティ値は未取得 |

### 15-04 同名機器の識別と分類見出し

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同名機器の識別と分類見出し |
| WPF版の仕様 | 表示名が同じでもShell解析名ごとに保持し項目のある分類のみ表示 |
| Rust版の仕様 | 解析名をキーに集約し同じ分類で見出しを1つにまとめる |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 模擬データの同名別機能と空分類の扱いが一致 |
| 再現手順 | 同名で解析名が違う2機能を模擬する |
| 重要度 | — |
| WPF版の根拠 | Services/NetworkBrowserService.cs:202 Enumerate、ViewModels/Pages/ExplorerViewModel.cs:2524 UpdateGrouping |
| Rust版の根拠 | src/network.rs:80 grouped |
| テストの根拠 | network::tests::same_display_name_keeps_each_shell_function_and_only_one_group_heading（成功） |
| 推奨対応 | 同名の異なる機器・機能を保持 |
| 実装難易度 | — |
| 未検証事項 | 実機の多機能構成は未確認 |

### 15-05 機器固有画像

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 機器固有画像 |
| WPF版の仕様 | Shellの機器固有画像を非同期取得し失敗時は機器アイコン、最後に種別アイコン |
| Rust版の仕様 | 分類単位の固定シンボルを17ポイントで描画 |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 同じ分類内で機種固有の外観を区別できない |
| 再現手順 | 固有画像を返す同分類の2機種を検証環境で比較 |
| 重要度 | P2 |
| WPF版の根拠 | Helpers/NetworkResourceIcon.cs:16 Get |
| Rust版の根拠 | src/view/home.rs:267 network_rows |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 解析名と寸法をキーに非同期取得し固定記号を代替に残す |
| 実装難易度 | 中 |
| 未検証事項 | 実機ごとのShell画像 |

### 15-06 ネットワーク機器の起動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ネットワーク機器の起動 |
| WPF版の仕様 | クリックした機器の解析名からPIDLを構築しShellExecuteExを実行 |
| Rust版の仕様 | 再列挙して識別子と属性が一致する一意の候補だけをPIDLで起動、期限とUI抑止あり |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 再確認で消えた機器を拒否。起動先の画面とエラーUIは未実証 |
| 再現手順 | 模擬列挙で選択後に同名別機能へ変わった場合を確認 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:785 NavigateToItem |
| Rust版の根拠 | src/shell/network.rs:301 open_network_device |
| テストの根拠 | shell::network::tests::only_a_unique_fresh_identity_with_matching_metadata_can_be_opened（成功） |
| 推奨対応 | 実機で既定操作と応答停止時の挙動を比較 |
| 実装難易度 | 中 |
| 未検証事項 | 実機やメーカー固有ハンドラーの起動なし |

### 15-07 ネットワークグループの折りたたみ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ネットワークグループの折りたたみ |
| WPF版の仕様 | ネットワーク用ListViewでグループのExpanderを開閉 |
| Rust版の仕様 | 見出しクリックで一時状態を切り替え分類内の非表示行をスクロール計算から除く |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 両方に開閉処理あり。更新・ペインをまたいだ状態の独立性は未実証 |
| 再現手順 | 2分類の先頭を閉じ別タブへ移動して戻す |
| 重要度 | P2 |
| WPF版の根拠 | Views/Pages/ExplorerPage.xaml:987 GroupContainerStyle |
| Rust版の根拠 | src/view/home.rs:206 network_rows |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 模擬行を使い閉じた分類と隣の分類のクリック位置を試験 |
| 実装難易度 | 低 |
| 未検証事項 | 再表示や更新後の開閉状態 |

### 15-08 割当ドライブと拡張UNCの判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 割当ドライブと拡張UNCの判定 |
| WPF版の仕様 | 通常UNC・拡張UNCとDriveType.Networkを対象にリモート処理 |
| Rust版の仕様 | UNCと拡張UNC、取得済みのドライブ一覧から作ったビット集合で判定 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ドライブ情報の初回取得前や再割当直後に専用タイムアウトが適用されない可能性 |
| 再現手順 | ドライブ一覧更新前後の模擬マスクで同じドライブの期限を比較 |
| 重要度 | P1 |
| WPF版の根拠 | Services/NetworkBrowserService.cs:36 IsRemoteFileSystemPath |
| Rust版の根拠 | src/app/network_load.rs:60 mapped_mask、src/app/network_load.rs:71 remote |
| テストの根拠 | app::network_load::tests::route_unc_and_known_mappings_without_opening_the_path（成功） |
| 推奨対応 | 未取得時と割当変更時を保護する |
| 実装難易度 | 中 |
| 未検証事項 | 切断中や再接続直後のドライブ |

### 15-09 機器探索の45秒期限と部分結果

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 機器探索の45秒期限と部分結果 |
| WPF版の仕様 | 探索期限に到達すると取得済みを警告付きで一覧に統合し以前の未検出機器を残す |
| Rust版の仕様 | 専用子プロセスの期限を設定し完結した応答行だけを統合。失敗はキャッシュしない |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 期限時の採用、未完了行破棄、遅延した更新の排除が一致 |
| 再現手順 | 模擬時刻で正常な行と未完の行を期限に到達させる |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:1079 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/network.rs:475 poll |
| テストの根拠 | network::tests::timeout_keeps_only_complete_rows_and_does_not_cache_or_replace_them（成功） |
| 推奨対応 | 部分応答の回帰試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実際のハングと子プロセス終了 |

### 15-10 重複探索・更新・同時実行上限

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 重複探索・更新・同時実行上限 |
| WPF版の仕様 | 15秒のキャッシュと同一要求を共有。2枠を超えると45秒の範囲で待機 |
| Rust版の仕様 | 15秒と要求共有、探索が2件進行中なら別の要求は待たずに再試行を促す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 異なる3件目は空きが生じても自動開始しない |
| 再現手順 | 異なる2件の模擬要求を待機させ3件目を開始 |
| 重要度 | P2 |
| WPF版の根拠 | Services/NetworkBrowserService.cs:64 GetItemsAsync、Services/NetworkBrowserService.cs:111 EnumerateAsync |
| Rust版の根拠 | src/network.rs:367 open |
| テストの根拠 | network::tests::refresh_keeps_a_valid_snapshot_for_other_tabs_and_shares_the_next_query（成功） |
| 推奨対応 | 3件目の待機か明示的な再試行案内を検証 |
| 実装難易度 | 低 |
| 未検証事項 | 同時探索時の待ち時間 |

### 15-11 認証が必要な共有・アクセス拒否

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 認証が必要な共有・アクセス拒否 |
| WPF版の仕様 | 拒否例外をエラー通知に渡し遷移を打ち切る |
| Rust版の仕様 | 読込失敗として処理し旧一覧を維持 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 双方に専用資格情報入力の根拠を確認できずOSの認証UIと再入力可否は未確認 |
| 再現手順 | 模擬アクセス拒否で現在地と選択を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:1087 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/app/network_load.rs:81 submit、src/app.rs:2271 update |
| テストの根拠 | app::network_load::tests::denied_or_timed_out_share_keeps_existing_list_and_history_for_retry（成功） |
| 推奨対応 | 隔離した認証必須共有で拒否・取消・再試行を検証 |
| 実装難易度 | 中 |
| 未検証事項 | 実認証と資格情報保持は未検証 |

### 15-12 切断中のネットワークルート表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 切断中のネットワークルート表示 |
| WPF版の仕様 | 列挙結果が空なら空表示、例外はエラーとして既存表示を保持 |
| Rust版の仕様 | ルートの特定2種の切断エラーを正常な空一覧として扱いサーバーではエラーにする |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | ルート更新時に通知と既存表示の保持条件が変わる |
| 再現手順 | 同じ模擬切断エラーをルートとサーバーで比較 |
| 重要度 | P2 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:1087 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/network.rs:110 disconnected_root |
| テストの根拠 | network::tests::offline_is_an_empty_root_not_an_empty_server（成功） |
| 推奨対応 | オフラインと未検出を見分けられる表示を検討 |
| 実装難易度 | 低 |
| 未検証事項 | Shellが実際に返すエラー |

### 15-13 サーバー一覧の取得失敗後に再試行したときの履歴確定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | サーバー一覧の取得失敗後に再試行したときの履歴確定 |
| WPF版の仕様 | 成功前は戻る・進む履歴を確定せず失敗後は再試行可能 |
| Rust版の仕様 | 完了するまでサーバー移動を保留、失敗時は元の一覧・進む履歴を維持し再試行可能 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 模擬失敗とその後の成功で履歴の確定順が一致 |
| 再現手順 | 進む履歴のある状態で移動を模擬失敗させ後で成功させる |
| 重要度 | — |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:1139 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/app/network_load.rs:15 poll_servers |
| テストの根拠 | app::network_load::tests::server_failure_preserves_the_previous_location_and_forward_history_until_retry（成功） |
| 推奨対応 | 失敗後の再試行試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実ネットワークの復旧は未確認 |

### 15-14 共有待機中と終了後のUI応答

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 共有待機中と終了後のUI応答 |
| WPF版の仕様 | 非同期で列挙と期限を待ち画面を復帰、探索は別STA |
| Rust版の仕様 | 共有に専用2枠を用い通常作業から分離。期限で失敗を発行し遅い結果を破棄 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常作業の独立性を試験できるが停止中の実I/O解消や連続再試行の応答は未確認 |
| 再現手順 | 模擬共有を保留しローカル作業の完了と期限通知回数を照合 |
| 重要度 | P1 |
| WPF版の根拠 | ViewModels/Pages/ExplorerViewModel.cs:1070 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/worker.rs:166 submit_share |
| テストの根拠 | worker::tests::stalled_share_expires_once_and_local_work_can_finish_first（成功） |
| 推奨対応 | 複数共有停止中に別タブと期限後の再試行を計測 |
| 実装難易度 | 中 |
| 未検証事項 | 実共有・UIの処理時間 |

## 16 OneDrive

### 16-01 OneDrive同期先の検出・重複排除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | OneDrive同期先の検出・重複排除 |
| WPF版の仕様 | プロセスとユーザーの3種の環境変数、AccountsのUserFolderから絶対パスの実在場所を重複排除 |
| Rust版の仕様 | 同じ3種とレジストリを候補に実在する絶対パスを正規化し重複排除 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 候補の無効値・利用不可・重複を除くロジックが一致 |
| 再現手順 | 存在判定を模擬し重複・相対・利用不可の候補を混ぜる |
| 重要度 | — |
| WPF版の根拠 | Helpers/OneDriveFolders.cs:13 GetFolders |
| Rust版の根拠 | src/shell/onedrive.rs:139 roots、src/shell/onedrive.rs:173 detect |
| テストの根拠 | shell::onedrive::tests::accounts_ignore_invalid_unavailable_and_duplicate_paths（成功） |
| 推奨対応 | 候補の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実環境変数とアカウントの検出なし |

### 16-02 個人用と組織用アカウントの識別

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 個人用と組織用アカウントの識別 |
| WPF版の仕様 | PersonalとBusinessにASCII数字が続くキーを採用 |
| Rust版の仕様 | 同じ名称と末尾制約、最大256個のサブキーを列挙 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | キー名の選別条件が一致 |
| 再現手順 | 模擬Personal・Business1・Business文字列を照合 |
| 重要度 | — |
| WPF版の根拠 | Helpers/OneDriveFolders.cs:95 IsAccountKey |
| Rust版の根拠 | src/shell/onedrive.rs:19 account_key |
| テストの根拠 | shell::onedrive::tests::only_known_account_keys_are_used（成功） |
| 推奨対応 | キー名の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実アカウントでの併存と大量キー列挙は未確認 |

### 16-03 状態列を使える場所の判定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 状態列を使える場所の判定 |
| WPF版の仕様 | ローカル同期ルートとその配下のみ。UNCと仮想場所を除外 |
| Rust版の仕様 | ドライブ絶対パスを成分ごとに序数比較し親へ逸脱するパスを正規化 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 大小文字と同名前方一致、ルート外への逸脱を区別 |
| 再現手順 | 模擬ルート名に似た兄弟・大小文字違い・親への移動を比較 |
| 重要度 | — |
| WPF版の根拠 | Services/OneDriveRoots.cs:17 Contains |
| Rust版の根拠 | src/shell/onedrive.rs:107 contains_cloud_path |
| テストの根拠 | shell::onedrive::tests::sync_roots_use_windows_case_and_normalized_component_boundaries（成功） |
| 推奨対応 | 境界試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実際の同期ルート情報は未使用 |

### 16-04 状態列の挿入位置と保存順

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 状態列の挿入位置と保存順 |
| WPF版の仕様 | 既定は名前の次。旧設定に状態列がなければ2番目に追加し保存済み順序は保持 |
| Rust版の仕様 | 既定と旧設定の追加位置は2番目で明示した順序を優先 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 新規挿入と明示順序の再読込が一致 |
| 再現手順 | 状態列のない模擬旧設定と末尾指定した設定を順に読み込む |
| 重要度 | — |
| WPF版の根拠 | Models/DetailsColumnSetting.cs:16 Normalize |
| Rust版の根拠 | src/columns.rs:225 read |
| テストの根拠 | columns::tests::legacy_wpf_adds_cloud_but_explicit_position_and_width_survive（成功） |
| 推奨対応 | 旧設定の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実アカウントでの再表示は未確認 |

### 16-05 状態列の表示設定とOneDrive外での無効化

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 状態列の表示設定とOneDrive外での無効化 |
| WPF版の仕様 | 利用資格と表示設定を分離し対象外では列選択を無効化 |
| Rust版の仕様 | 共通の表示設定とペインごとの資格で表示を判断、対象外の列にグレー表示 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | OneDrive外の編集で表示設定を失わない |
| 再現手順 | 模擬OneDriveで非表示にし通常フォルダーの列設定変更後に戻る |
| 重要度 | — |
| WPF版の根拠 | Views/Pages/ExplorerPage.FastDataGrid.ColumnSettings.cs:160 OpenMenu |
| Rust版の根拠 | src/columns.rs:115 configured、src/context_menu.rs:463 columns |
| テストの根拠 | columns::tests::shared_cloud_setting_survives_edits_outside_one_drive（成功） |
| 推奨対応 | 対象外の保存試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 同期ユーザーの実画面なし |

### 16-06 オンラインのみ・ローカル利用可・常に保持の状態取得

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | オンラインのみ・ローカル利用可・常に保持の状態取得 |
| WPF版の仕様 | Shellの値1・2・3を採用。読取成功時はそのまま返す |
| Rust版の仕様 | 同じ3値。2・3ではプレースホルダー情報とも照合し矛盾時に緑の表示を抑制 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 確認可能なローカル情報と異なる場合の表示が変わる |
| 再現手順 | 模擬状態2・3で同期済みとピン情報を変える |
| 重要度 | P2 |
| WPF版の根拠 | Services/CloudStatusNative.cs:59 Read、Models/CloudStatusResult.cs:31 FromShell |
| Rust版の根拠 | src/cloud.rs:38 read、src/cloud.rs:65 checked |
| テストの根拠 | cloud::tests::placeholder_facts_can_refute_but_never_invent_a_sync_status（成功） |
| 推奨対応 | 異なる情報が返る同期遷移中の表示を確認 |
| 実装難易度 | 中 |
| 未検証事項 | オンラインのみ・ローカル・常時保持の実項目なし |

### 16-07 同期中と各種待機中の区別

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同期中と各種待機中の区別 |
| WPF版の仕様 | 4・5・6・10を分けShell画像を優先 |
| Rust版の仕様 | 同じ4種類を分け、同期中以外の待機は矢印や時計の専用記号を使う |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同一プロバイダーでもアップロード待ち等のアイコンが異なり得る |
| 再現手順 | 待機3種と同期中の模擬値を与え画像と説明を照合 |
| 重要度 | P3 |
| WPF版の根拠 | Models/CloudStatusResult.cs:3 CloudItemState、Controls/CloudStatusImage.cs:124 FetchAsync |
| Rust版の根拠 | src/cloud.rs:33 sync_code、src/cloud.rs:90 detail |
| テストの根拠 | cloud::tests::sharing_does_not_change_the_icon_and_pending_states_remain_distinct（成功） |
| 推奨対応 | 状態説明と図柄の対応を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 同期中の実画面なし |

### 16-08 同期エラーと状態取得失敗の区別

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同期エラーと状態取得失敗の区別 |
| WPF版の仕様 | 同期エラー7と、取得失敗・提供なし・未知コードを区別しツールチップを用意 |
| Rust版の仕様 | エラー7と未知値を区別するが、Shell項目を取得できない場合は既定値で描画を省略 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 取得不能時に失敗・未提供・状態なしを利用者が識別しにくい |
| 再現手順 | 模擬7・未知値・取得失敗でバッジとホバー説明を比較 |
| 重要度 | P2 |
| WPF版の根拠 | Models/CloudStatusResult.cs:28 TooltipKey |
| Rust版の根拠 | src/cloud.rs:38 read、src/view/cloud_status.rs:56 draw |
| テストの根拠 | cloud::tests::sharing_does_not_imply_a_successful_sync（成功） |
| 推奨対応 | 失敗と状態なしを区別した説明を追加 |
| 実装難易度 | 低 |
| 未検証事項 | 実同期エラーと取得拒否時の表示 |

### 16-09 共有状態の表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 共有状態の表示 |
| WPF版の仕様 | UIStatusのプロバイダー追加バッジから表示し同期の意味と分離 |
| Rust版の仕様 | 追加バッジのほかWindowsのIsSharedを独立に取得し人物記号と説明を末尾に追加 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Windows共有とプロバイダー共有の併記や重複の可能性。IsSharedだけではOneDrive共有の確認にならない |
| 再現手順 | プロバイダー共有とWindows共有の有無を4通り模擬する |
| 重要度 | P2 |
| WPF版の根拠 | Services/CloudStatusPresentationNative.cs:68 Compose |
| Rust版の根拠 | src/cloud.rs:48 read、src/view/cloud_status.rs:114 draw |
| テストの根拠 | cloud::tests::sharing_does_not_imply_a_successful_sync（成功） |
| 推奨対応 | 共有元ごとに表示と説明の重複を実機確認 |
| 実装難易度 | 中 |
| 未検証事項 | クラウド共有リンクやWindows共有の実例なし |

### 16-10 複数バッジの整合性

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数バッジの整合性 |
| WPF版の仕様 | ID・ラベル・画像参照の同数と最大32件を検査し欠落時は追加列を採用しない |
| Rust版の仕様 | 対応するベクトルと最大32件を検査。画像に欠落があれば追加列を一括で省略 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 不整合な追加バッジ群を採用しない条件が一致 |
| 再現手順 | 模擬ベクトルの個数を変え上限と欠落を調べる |
| 重要度 | — |
| WPF版の根拠 | Services/CloudStatusPresentationNative.cs:68 Compose |
| Rust版の根拠 | src/cloud/native.rs:160 combine、src/overlay.rs:100 send_strip |
| テストの根拠 | cloud::native::custom_badges_require_aligned_bounded_string_vectors（成功） |
| 推奨対応 | 異常入力の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実プロバイダー固有の画像参照は未確認 |

### 16-11 同期と追加バッジの順序

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同期と追加バッジの順序 |
| WPF版の仕様 | StatusIconsの2種の並びと追加プロパティの順序に従う |
| Rust版の仕様 | 同じ2種を検証しsync_lastで同期の前後を決め追加ラベル順も保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 妥当なプロパティストアで提供順を保持 |
| 再現手順 | プロパティ順序を反転した2つの模擬ストアを表示 |
| 重要度 | — |
| WPF版の根拠 | Services/CloudStatusPresentationNative.cs:92 Compose |
| Rust版の根拠 | src/cloud/native.rs:198 read_presentation |
| テストの根拠 | cloud::native::probe::windows_nested_store_preserves_badges_order_and_labels（成功） |
| 推奨対応 | 模擬ストアの両順序の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実際の同期バッジの描画は未確認 |

### 16-12 状態列の幅とアイコンの寸法・配置

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 状態列の幅とアイコンの寸法・配置 |
| WPF版の仕様 | 幅56が既定。高さはズームと行高に合わせ16を基準に調整、間隔2 |
| Rust版の仕様 | 幅76を基準に最小64、16ポイントを上限に行高へ収める。幅不足なら追加群を省略 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 拡大表示で状態アイコンの追随、狭い列で残るバッジ、列幅が異なる |
| 再現手順 | 模擬バッジ3個の行を狭幅と拡大時で比較 |
| 重要度 | P2 |
| WPF版の根拠 | Models/DetailsColumnSetting.cs:12 Defaults、ViewModels/Pages/ExplorerViewModel.Density.cs:23 CloudStatusIconSize |
| Rust版の根拠 | src/view.rs:1756 new、src/view/cloud_status.rs:17 slots |
| テストの根拠 | view::cloud_status::tests::sharing_never_resizes_or_moves_the_sync_image（成功） |
| 推奨対応 | DPIとズームを独立に変え位置と省略を照合 |
| 実装難易度 | 低 |
| 未検証事項 | 実機の高DPI・多バッジ表示 |

### 16-13 OneDrive固有の右クリック操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | OneDrive固有の右クリック操作 |
| WPF版の仕様 | 標準動詞を除いた拡張メニューと従来のShellに委譲 |
| Rust版の仕様 | 同じ2経路でShell拡張を取得、個別のクラウド操作をアプリ内に固定しない |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 常に保持・空き領域の確保・クラウド共有等の表示と実行は未立証 |
| 再現手順 | 同期下の検証用ファイルで拡張と従来の両方を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ShellContextMenu/FilesContextMenuWrapper.Modern.cs:177 AttachLazyShellMenu |
| Rust版の根拠 | src/shell/menu/extensions.rs:182 track |
| テストの根拠 | shell::menu::extensions::tests::filters_standard_verbs_without_matching_extensions（成功） |
| 推奨対応 | 実アカウントの検証用項目で動詞と結果を比較 |
| 実装難易度 | 中 |
| 未検証事項 | OneDrive導入環境のShell拡張は未実行 |

### 16-14 同期状態だけが変わったときの一覧更新

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 同期状態だけが変わったときの一覧更新 |
| WPF版の仕様 | Shell変更通知で該当キャッシュを破棄。状態別に2秒・5秒・30秒の期限もある |
| Rust版の仕様 | ファイル変更通知や再読込で要求世代が進むと再取得。取得済み行は同一世代内で再利用 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 同じ表示領域で属性等の変更を伴わないShell状態だけの更新通知・期限が見当たらない |
| 再現手順 | 模擬状態を表示したまま同一ファイルのShell状態だけを変え更新までの時間を測る |
| 重要度 | P1 |
| WPF版の根拠 | Services/CloudShellNotifications.cs:42 Hook、Services/CloudStatusCache.cs:114 Lifetime |
| Rust版の根拠 | src/overlay.rs:472 sync、src/app/watch.rs:383 folder_changed |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 状態のみの変化を検知し可視行を再取得 |
| 実装難易度 | 中 |
| 未検証事項 | 実同期中の遅延と更新漏れは未実証 |

## 17 タグ

### 17-01 初回の標準タグ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 初回の標準タグ |
| WPF版の仕様 | 通常起動とナビ読込でDB初期化、標準5件 |
| Rust版の仕様 | DBも旧ファイルもなければ空で返し初書込時に初期化 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 実画面でWPFは標準5件、Rustは0件 |
| 再現手順 | 空の隔離プロファイルでタグ管理を開く |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:287 StartVisibleWork、DbInitializer.cs:176 SeedInitialTagsAsync |
| Rust版の根拠 | tags/sqlite.rs:259 Database::read、58 connect |
| テストの根拠 | tags / r-shared-tags |
| 推奨対応 | 初回一覧時に標準タグを提供 |
| 実装難易度 | 低 |
| 未検証事項 | 作成後の再表示 |

### 17-02 新規作成とキー生成

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 新規作成とキー生成 |
| WPF版の仕様 | 表示名を小文字化し空白とハイフンを置換、衝突時は連番 |
| Rust版の仕様 | 同じ変換と連番、重複表示名と81文字以上を拒否 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 同じ表示名を区別して新規作成できない |
| 再現手順 | 同じ名前と空白・ハイフン違いを順に作成 |
| 重要度 | P2 |
| WPF版の根拠 | TagKeysRepository.cs:93 CreateTagKeyAsync |
| Rust版の根拠 | tags.rs:177 define、tags/sqlite.rs:151 add |
| テストの根拠 | tags::sqlite::tests::new_renamed_imported_and_removed_tags_keep_their_database_keys（成功） |
| 推奨対応 | 長さと重複名の規則を案内 |
| 実装難易度 | 低 |
| 未検証事項 | 同名既存データの編集 |

### 17-03 日本語の固定キーと改名

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 日本語の固定キーと改名 |
| WPF版の仕様 | 既存keyを保ち表示名を更新 |
| Rust版の仕様 | 品質 QAを品質_qaのまま改名可能 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 表示名と保存キーを分離 |
| 再現手順 | 品質 QAを作成し検証へ改名、SQLiteを再読込 |
| 重要度 | — |
| WPF版の根拠 | TagKeysRepository.cs:158 UpdateTagKeyAsync |
| Rust版の根拠 | tags/sqlite.rs:198 apply、tags.rs:107 id_for_key |
| テストの根拠 | tags::sqlite::tests::new_renamed_imported_and_removed_tags_keep_their_database_keys（成功） |
| 推奨対応 | 現行テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 結合文字による同名判定 |

### 17-04 色と表示順の編集

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 色と表示順の編集 |
| WPF版の仕様 | 色コード検査、int順で保存 |
| Rust版の仕様 | RGBと0以上の順。既存負数は読込時に0へ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 負数やアルファを含む既存値の編集で元表現を保てない |
| 再現手順 | 負の順序を含む合成DBで表示名だけ編集 |
| 重要度 | P2 |
| WPF版の根拠 | TagKeysRepository.cs:158 UpdateTagKeyAsync |
| Rust版の根拠 | view/tags.rs:420 content、tags/sqlite.rs:104 load |
| テストの根拠 | view::tags::tests::definition_order_filters_without_triggering_edit_or_remove（成功） |
| 推奨対応 | 既存値の無変更保存を検証 |
| 実装難易度 | 低 |
| 未検証事項 | 半透明色の往復 |

### 17-05 単一ファイルへの付与

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一ファイルへの付与 |
| WPF版の仕様 | メニュー選択時に付与状況を再照合 |
| Rust版の仕様 | 表示時のチェックを反転し設定スレッドで差分を保存 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | メニュー表示後に別窓で変更した場合の決定時点が違う |
| 再現手順 | 1件の右クリックからタグを選択 |
| 重要度 | P2 |
| WPF版の根拠 | FilesContextMenuWrapper.cs:2073 HasTagAsync、TagAssignmentsRepository.cs:23 AssignTagAsync |
| Rust版の根拠 | context_menu.rs:64 tag_menu、app.rs:1562 tag_command |
| テストの根拠 | tags::sqlite::tests::system_tags_allow_assignment_but_never_definition_changes（成功） |
| 推奨対応 | 意図した変更を作業完了時に表示 |
| 実装難易度 | 低 |
| 未検証事項 | メニューを開いたまま別窓から変更 |

### 17-06 大小表記が混在するタグ解除

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 大小表記が混在するタグ解除 |
| WPF版の仕様 | WINDOWS_PATH照合で同一パスの対象キーを解除 |
| Rust版の仕様 | パスを一つに集約後、SQLは文字列完全一致のまま解除 |
| 対応状況 | 動作不良 |
| 検証レベル | ソースコード確認＋独立プローブ |
| 差分内容 | 合成SQLで別表記側の削除0行、WPFは1行。再読込で復活し得る |
| 再現手順 | scripts/probe-tag-integrity.py の mixed_case |
| 重要度 | P1 |
| WPF版の根拠 | TagAssignmentsRepository.cs:69 UnassignTagAsync |
| Rust版の根拠 | tags.rs:209 assign、tags/sqlite.rs:215 apply |
| テストの根拠 | probe-tag-integrity.py（SQL） |
| 推奨対応 | パスとタグごとに原表記を保持し削除件数を検証 |
| 実装難易度 | 中 |
| 未検証事項 | UIからの入力と再表示 |

### 17-07 複数選択の一括操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数選択の一括操作 |
| WPF版の仕様 | 全件に付いていれば一括解除、それ以外は付与 |
| Rust版の仕様 | 付ける・外すの2項目を選び対象パスを展開 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 混在時にも全件から明示解除できる |
| 再現手順 | 2件の片方だけに付けてから両方を右クリック |
| 重要度 | P2 |
| WPF版の根拠 | FilesContextMenuWrapper.cs:2070 HasTagAsync／AssignTagAsync |
| Rust版の根拠 | context_menu.rs:83 tag_menu、tags.rs:250 apply |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 混在選択での一括成功・失敗の回帰を追加 |
| 実装難易度 | 低 |
| 未検証事項 | 実コンテキストメニューでの複数選択 |

### 17-08 使用中・システムタグの削除保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 使用中・システムタグの削除保護 |
| WPF版の仕様 | 使用中または標準なら定義を削除しない |
| Rust版の仕様 | 表示対象外のowner付き割当も含め再確認 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 未使用のユーザー定義だけ削除 |
| 再現手順 | 私有割当あり・なしで定義削除 |
| 重要度 | — |
| WPF版の根拠 | TagKeysRepository.cs:204 DeleteTagKeyAsync |
| Rust版の根拠 | tags/sqlite.rs:135 load_usage、184 apply |
| テストの根拠 | tags::sqlite::tests::only_unassigned_user_tags_can_be_removed_even_with_private_owners（成功） ／ tags / r-shared-tags |
| 推奨対応 | 保護条件を維持 |
| 実装難易度 | — |
| 未検証事項 | 複数窓のID再利用は別項 |

### 17-09 タグによる一覧

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグによる一覧 |
| WPF版の仕様 | タグ付き項目を通常一覧用モデルに変換し属性・日時を取得 |
| Rust版の仕様 | 存在確認後、名前・パスの専用行で単一選択とダブルクリック |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 通常一覧と同じ列や複数選択を提供しない |
| 再現手順 | 複数のタグ付きファイルをタグタブで選ぶ |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerViewModel.cs:1362 GetTaggedItemsAsync |
| Rust版の根拠 | app/tag_view.rs:47 sync_tag_view、view/tags.rs:22 tab |
| テストの根拠 | app::tag_view::tests::restored_tag_can_load_late_and_stale_results_do_not_leak_to_another_tab（成功） ／ tag / cross-tag |
| 推奨対応 | 詳細一覧と同じ選択・列操作を提供 |
| 実装難易度 | 高 |
| 未検証事項 | タグ結果のファイル操作 |

### 17-10 タグ検索・管理からの一覧

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグ検索・管理からの一覧 |
| WPF版の仕様 | タグごと、全件のダイアログから割当編集 |
| Rust版の仕様 | 管理画面内でフィルターと名前・パスの部分一致検索 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | Rustの管理画面には追加の文字列絞り込みあり |
| 再現手順 | 日本語のタグ名とパスの一部で検索 |
| 重要度 | P3 |
| WPF版の根拠 | TaggedFilesListDialogViewModel.cs:41 LoadTaggedPathsAsync |
| Rust版の根拠 | tags.rs:161 search、view/tags.rs:573 content |
| テストの根拠 | tags::tests::tags_follow_renamed_parent_and_search_by_name_or_path（成功） ／ tags / r-shared-tags |
| 推奨対応 | 一覧と検索対象の違いを明記 |
| 実装難易度 | 低 |
| 未検証事項 | 大量件数時の入力応答 |

### 17-11 tag: 仮想パス識別

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | tag: 仮想パス識別 |
| WPF版の仕様 | キーに含む記号や環境変数風表記をそのまま使用 |
| Rust版の仕様 | 接頭辞の大小無視、記号をパスへ展開せず空キー・制御文字を拒否 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 実ファイルの操作先にしない |
| 再現手順 | 記号を含むキーの履歴で戻る・進む |
| 重要度 | — |
| WPF版の根拠 | NavigationPathIdentity.cs:16 Normalize、ExplorerViewModel.cs:1362 GetTaggedItemsAsync |
| Rust版の根拠 | navigation.rs:59 tag_key、68 virtual_place |
| テストの根拠 | navigation::tag_history_preserves_literal_keys_and_never_becomes_a_disk_target（成功） ／ return、tag / cross-tag |
| 推奨対応 | 既存テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 起動引数は別評価 |

### 17-12 タグタブの保存と再読込

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグタブの保存と再読込 |
| WPF版の仕様 | tag:キーをタブパスとして保存 |
| Rust版の仕様 | DB未作成でも分割左13枚目のtag:を保持し再保存可能 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 有効な日本語キーでセッション保存を止めない |
| 再現手順 | 左13枚目をtag:品質にして往復 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1019 SaveTabSession |
| Rust版の根拠 | interop/tabs.rs:142 pane、342 write_pane |
| テストの根拠 | interop::tests::restore::split_tag_at_left_index_12_survives_save_and_restart_without_a_tag_db（成功） ／ session-1～3.json ／ return、tag / cross-tag |
| 推奨対応 | 分割回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 実画面での起動と終了 |

### 17-13 リネーム・移動後のタグ追従

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | リネーム・移動後のタグ追従 |
| WPF版の仕様 | 子孫も新パスへ更新し割当日時を保持 |
| Rust版の仕様 | 共有タグのみ移し、差分挿入時に日時を再作成 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | owner付き割当と旧日時の扱いが違う。ファイル操作とDBは別処理 |
| 再現手順 | 親フォルダーを改名・移動・Undoし各割当を比較 |
| 重要度 | P1 |
| WPF版の根拠 | TagAssignmentsRepository.cs:216 UpdatePathAsync、FileTransfer.cs:247 UpdateTags |
| Rust版の根拠 | app.rs:2938 update、tags.rs:314 relocate、tags/sqlite.rs:229 apply |
| テストの根拠 | tags::tests::assignment_changes_are_atomic_and_follow_move_undo_redo（成功） |
| 推奨対応 | DB失敗時の再試行と割当日時保持 |
| 実装難易度 | 中 |
| 未検証事項 | SQLiteロック中の実ファイル移動 |

### 17-14 削除後の元パスとの整合

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 削除後の元パスとの整合 |
| WPF版の仕様 | 削除時の割当一掃は未発見。設定一覧はDB上のパスを参照 |
| Rust版の仕様 | ごみ箱移動はタグ移動対象外。タグタブで存在しないパスを除外 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 両版で同名再作成時に古い割当が見える懸念。自動解除の要求は未確定 |
| 再現手順 | 合成ファイルへ付与、削除し別内容で同名を作成 |
| 重要度 | P1 |
| WPF版の根拠 | TagAssignmentsRepository.cs:190 ClearTagsAsync、ExplorerViewModel.cs:1362 GetTaggedItemsAsync |
| Rust版の根拠 | journal.rs:176 moves_tags、app/tag_view.rs:70 sync_tag_view |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 復元時の維持と同名新規作成を区別して検証 |
| 実装難易度 | 中 |
| 未検証事項 | ごみ箱復元と完全削除後の再作成 |

### 17-15 別窓の古いタグ編集

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 別窓の古いタグ編集 |
| WPF版の仕様 | 編集開始時の固定キーで更新 |
| Rust版の仕様 | 最大IDを再利用し旧下書きも数値IDだけで更新 |
| 対応状況 | 動作不良 |
| 検証レベル | ソースコード確認＋独立プローブ |
| 差分内容 | 合成SQLでAのID 6をBが再利用、Aの古い編集が別キーbを1行上書き |
| 再現手順 | scripts/probe-tag-integrity.py の stale_draft |
| 重要度 | P0 |
| WPF版の根拠 | TagKeyEditDialogViewModel.cs:109 SaveAsync、TagKeysRepository.cs:158 UpdateTagKeyAsync |
| Rust版の根拠 | view/tags.rs:450 content、tags.rs:229 apply、tags/sqlite.rs:198 apply |
| テストの根拠 | probe-tag-integrity.py（SQL） |
| 推奨対応 | トランザクション内で固定キーと元定義も照合し競合を通知 |
| 実装難易度 | 中 |
| 未検証事項 | 製品二窓での再現 |

### 17-16 古いタグ付きパスの補正

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 古いタグ付きパスの補正 |
| WPF版の仕様 | 引用符除去や末尾区切り・不可視文字を補正して参照 |
| Rust版の仕様 | 絶対パスのみを取込み、metadata失敗行を除外 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 引用符で囲まれた過去のDB行はRustの一覧に出ない場合がある |
| 再現手順 | 引用符を含む合成割当行をタグタブで開く |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:1384 GetTaggedItemsAsync |
| Rust版の根拠 | tags/sqlite.rs:120 load、app/tag_view.rs:73 sync_tag_view |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 正規化前の原文を残し読取互換を拡張 |
| 実装難易度 | 中 |
| 未検証事項 | 過去版の実データ |

## 18 検索

### 18-01 検索欄と対象フォルダー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 検索欄と対象フォルダー |
| WPF版の仕様 | 単一・分割の検索欄は現タブの一覧に入力を即時反映。再帰検索なし |
| Rust版の仕様 | 現在の通常一覧に入力ごとに適用。読込中は編集開始不可 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | WPFは初期読込中に入力された条件を保留して再適用。Rustは読込中の入力を受けない |
| 再現手順 | 子にしかない名前を検索し次に重い一覧を開いてすぐ入力 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:1714・3170 SearchTextBox_KeyDown、ExplorerViewModel.Responsiveness.cs:77 InvalidateItemsFilter |
| Rust版の根拠 | src/app.rs:2350・2664 update、view.rs:1074 |
| テストの根拠 | view::tests::filter_keeps_text_pixels_on_focus_and_first_input（成功） |
| 推奨対応 | 読込中に入力した条件を新しい一覧へ適用 |
| 実装難易度 | 中 |
| 未検証事項 | 低速フォルダーでの入力待ち |

### 18-02 ファイル名の部分一致と英字の大小

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ファイル名の部分一致と英字の大小 |
| WPF版の仕様 | OrdinalIgnoreCaseで名前の途中にも一致 |
| Rust版の仕様 | FindStringOrdinalに大小無視を指定し可視順を維持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Report2.TXTとreport10.txtの両方を取得 |
| 再現手順 | 異なる大小のReportを2件用意してreportで検索 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:4377 FilterItem |
| Rust版の根拠 | src/entries.rs:124 filter_indices |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 部分一致と順序の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 特殊な大小変換 |

### 18-03 フォルダー名と種別条件

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー名と種別条件 |
| WPF版の仕様 | 名前照合はディレクトリも対象。モデルはファイルのみ・フォルダーのみを排他で切替可能 |
| Rust版の仕様 | ファイルとディレクトリの同じ名前配列を照合。種別限定フラグがない |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | フォルダーの検索自体は可能。WPFの種別条件はモデルとテストで確認、画面導線は未特定 |
| 再現手順 | 同名接頭辞のファイルとフォルダーを作り両方残るか確認 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:485・503 OnShowFilesOnlyChanged、同:4362 FilterItem |
| Rust版の根拠 | src/app.rs:290 ListOrder::build、entries.rs:102 filter_indices |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 種別条件の公開範囲を確認し必要なら導線を用意 |
| 実装難易度 | 低 |
| 未検証事項 | WPFの実画面での種別切替 |

### 18-04 拡張子だけの検索

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 拡張子だけの検索 |
| WPF版の仕様 | 名前に含まれなければExtensionの先頭ドットを除いて再照合 |
| Rust版の仕様 | 名前だけで照合し独立した拡張子情報は参照しない |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の.txtは両方が一致。WPF試験の名前と拡張子が別の行は拾えない |
| 再現手順 | 通常のTXTと表示名が名前でExtensionが..Xyzの合成行をxyzで比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:4381 FilterItem、SearchChecks.cs:15 CheckSearch |
| Rust版の根拠 | src/entries.rs:118 filter_indices |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 仮想項目で拡張子が独立する条件を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 実際に異なる拡張子が供給されるビュー |

### 18-05 ワイルドカード

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ワイルドカード |
| WPF版の仕様 | 星または疑問符を含むと名前全体でMatchesSimpleExpressionを使用 |
| Rust版の仕様 | UTF16単位の疑問符と星の後戻りで全体一致 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | *.jpgでは.jpg.bakを除外。R*ort?.txtでは数字1桁のみ一致 |
| 再現手順 | Report2とreport10に対しR*ort?.txtを入力 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:4373 FilterItem |
| Rust版の根拠 | src/entries.rs:133 wildcard_match |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 末尾一致・桁数の試験維持 |
| 実装難易度 | — |
| 未検証事項 | バックスラッシュによる特殊文字の扱い |

### 18-06 日本語とUnicode

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 日本語とUnicode |
| WPF版の仕様 | トリミング後に日本語・結合文字・絵文字を序数照合 |
| Rust版の仕様 | UTF16の名前に対し日本語と絵文字を照合 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 写真😀の試験はある。WPFが試験する結合文字と合成済み文字の組合せは未検証 |
| 再現手順 | 写真😀とA＋結合リング、Åの混在を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:4377 FilterItem、SearchChecks.cs:16 CheckSearch |
| Rust版の根拠 | src/entries.rs:108 filter_indices |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 結合文字・非BMPの疑問符・大小変換を両版で比較 |
| 実装難易度 | 低 |
| 未検証事項 | JIS入力と変換中の反映 |

### 18-07 空白を含む条件

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 空白を含む条件 |
| WPF版の仕様 | 両端だけTrimし内部の空白は保持。条件が空なら全表示 |
| Rust版の仕様 | trim後に一続きの検索語として処理。空なら整列配列を共有 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 前後ASCII空白と空条件は試験あり。内部空白と全角空白の実入力未確認 |
| 再現手順 | 資料 1と資料1に対して前後全角空白付きの資料 1を検索 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:469 OnSearchTextChanged |
| Rust版の根拠 | src/entries.rs:108 filter_indices |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 全角と連続する半角空白の入力試験を追加 |
| 実装難易度 | 低 |
| 未検証事項 | コマンド経由との差 |

### 18-08 条件変更と監視による更新

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 条件変更と監視による更新 |
| WPF版の仕様 | 変更時は表示フィルターを再計算し変更通知で再取得した項目も再評価 |
| Rust版の仕様 | 世代番号で古い結果を破棄、監視再構築にも現条件を渡す |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 処理経路あり。名前変更通知と高速な条件変更の競合は未検証 |
| 再現手順 | 合成一覧で条件をaからabに変更し別経路でab.txtを追加 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerViewModel.cs:4549 RefreshRetainedItem、SnapshotFilterChecks.cs:77 CheckSnapshotFilters |
| Rust版の根拠 | src/app.rs:2321 update、app/watch.rs:233 Snapshot::rebuild |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 通知中の再入力で最終条件と実ファイルを照合 |
| 実装難易度 | 中 |
| 未検証事項 | 監視・ソート・入力が同時に完了する順序 |

### 18-09 検索の取消と0件表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 検索の取消と0件表示 |
| WPF版の仕様 | Escapeかクリアボタンで条件を除去し種別制限も解除 |
| Rust版の仕様 | CancelからClearFilter、現在の整列に戻り処理中の検索を無効化 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常フォルダーの0件表示を解除して全件に戻れる |
| 再現手順 | 存在しない名前を検索、検索欄でEscape |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.xaml.cs:10402 SearchTextBox_KeyDown、ExplorerViewModel.cs:4610 ClearSearch |
| Rust版の根拠 | src/app.rs:2690・2359 update、同:1304 request_order |
| テストの根拠 | app::tests::folder_filter_survives_navigation_and_can_be_cleared_on_an_empty_result（成功） |
| 推奨対応 | 0件からの取消試験を維持 |
| 実装難易度 | — |
| 未検証事項 | IME変換中の最初のEscape |

### 18-10 検索確定と先頭行への移動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 検索確定と先頭行への移動 |
| WPF版の仕様 | Enterで先頭のモデルを選びListViewのフォーカスを要求 |
| Rust版の仕様 | 未完了なら結果を待って先頭を選択、表示位置を先頭へ |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | WPF詳細は別グリッドのためListViewへのフォーカス要求だけで同等とは判断できない |
| 再現手順 | 2件以上絞ってEnterの直後に下キー |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml.cs:10425 SearchTextBox_KeyDown |
| Rust版の根拠 | src/app.rs:3731 submit、同:1270 select_top |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 詳細・アイコンで次の矢印キーの行を照合 |
| 実装難易度 | 低 |
| 未検証事項 | 結果0件時の入力先 |

### 18-11 検索結果を操作する範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 検索結果を操作する範囲 |
| WPF版の仕様 | 表示対象を選択し非表示項目を除外 |
| Rust版の仕様 | 選択パスは可視順から収集、隠し属性を切り替えても名前条件を維持 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 対象集合を単体で検証。実際に複数のファイル操作へ渡る全経路は未検証 |
| 再現手順 | txtとjpg混在で*.txtを検索後に選択コマンドを実行し件数確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml.cs:3092 TrySelectAllShortcut、ExplorerViewModel.cs:4359 FilterItem |
| Rust版の根拠 | src/app.rs:1535 selected_paths、app/commands/files.rs:311 hidden_and_select_respect_the_visible_filter |
| テストの根拠 | app::commands::files::tests::hidden_and_select_respect_the_visible_filter（成功） |
| 推奨対応 | 検索後にコピー等の対象リストだけを捕捉して確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実Shell、不可視行を含む複数対象 |

### 18-12 改名した名前が検索から外れる場合

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 改名した名前が検索から外れる場合 |
| WPF版の仕様 | 条件を保持して更新後の名前を再評価 |
| Rust版の仕様 | 作成・改名対象が隠れる場合は条件を解除して再選択 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 改名後に他の非該当ファイルも再表示され得る |
| 再現手順 | テスト用a.txtをaで検索しb.txtに改名 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.cs:4185 CanRepositionRenameWithoutReset、同:4234 UpdateRenamedItem |
| Rust版の根拠 | src/app.rs:324 ListOrder::find_item、同:955 load |
| テストの根拠 | app::tests::created_item_is_selected_and_only_hidden_items_clear_the_filter（成功） |
| 推奨対応 | 自動解除の有無を設定または表示で明示 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の画面での再選択と表示順 |

### 18-13 検索終了時の選択とスクロール

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 検索終了時の選択とスクロール |
| WPF版の仕様 | 詳細のビュー再計算で一時的に失われた選択を同じ項目に復元 |
| Rust版の仕様 | 条件変更時に選択・基点・カーソルを消去して縦位置を先頭へ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 解除後も残るはずの項目まで選択解除。Rust試験では解除後0件を期待 |
| 再現手順 | 1件に絞ってその行を選び検索欄の解除ボタンを押す |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Columns.cs:72 ItemsViewRefreshed、ExplorerViewModel.cs:4430 RefreshItemsView |
| Rust版の根拠 | src/app.rs:1245 set_order |
| テストの根拠 | app::tests::filtered_select_all_collects_only_visible_paths（成功） |
| 推奨対応 | 可視のまま残る選択を復元しスクロール位置も比較 |
| 実装難易度 | 中 |
| 未検証事項 | WPFで複数選択と主行の保持 |

### 18-14 フォルダー移動・戻る・F5での条件

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー移動・戻る・F5での条件 |
| WPF版の仕様 | 同一タブの通常移動は検索語を維持。新規のタグ表示で解除 |
| Rust版の仕様 | 通常移動と履歴・再取得で保持、仮想画面や新規タブへの持込を防ぐ |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の移動後にも条件が反映される。F5時の選択喪失は07-04 |
| 再現手順 | 資料?.txtで親子を移動して戻る・進む・F5 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.cs:1178 NavigateToDirectoryCoreAsync |
| Rust版の根拠 | src/app.rs:966 load、同:6070 folder_filter_stays_out_of_new_tabs_and_virtual_views |
| テストの根拠 | app::tests::folder_filter_survives_navigation_and_can_be_cleared_on_an_empty_result（成功） |
| 推奨対応 | 条件維持と選択維持を別々に試験 |
| 実装難易度 | — |
| 未検証事項 | 仮想ビュー全種類での復帰 |

### 18-15 アプリ再起動と検索条件

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | アプリ再起動と検索条件 |
| WPF版の仕様 | タブパス・ロック・グループ等を保存し検索語の保存項目なし |
| Rust版の仕様 | 独自セッションにタブごとの検索語を保存し復元 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 前回の絞り込みで再起動直後の項目が隠れる可能性 |
| 再現手順 | 独立設定で0件の検索語を残し再起動 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1019 SaveTabSession |
| Rust版の根拠 | src/session.rs:274 capture、同:508、app.rs:666 |
| テストの根拠 | session::tests::roundtrip_window_home_unicode_and_display_settings（成功） |
| 推奨対応 | 復元時の条件を見つけやすくし解除経路を確認 |
| 実装難易度 | 低 |
| 未検証事項 | WPF互換セッションとの優先順序 |

### 18-16 大量項目の検索と中断

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 大量項目の検索と中断 |
| WPF版の仕様 | 初期の一括追加中は反映を保留し完了後に再計算 |
| Rust版の仕様 | 前の整列配列を再利用しワーカーで照合。1項目ごとに中断判定 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 通常の大量表示試験は検索結果の一致と同等ではない。件数別の中断後の全件照合は未実施 |
| 再現手順 | 10万件の合成名で絞り込み中に条件変更し最後の名前を確認 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerViewModel.Responsiveness.cs:77 InvalidateItemsFilter、同:83 AppendInitialItemsAsync |
| Rust版の根拠 | src/app.rs:1289 request_order、src/entries.rs:115 filter_indices |
| テストの根拠 | entries::tests::filtering_keeps_order_and_supports_windows_names（成功） |
| 推奨対応 | 大規模な合成一覧で最新結果の件数と末尾を照合 |
| 実装難易度 | 中 |
| 未検証事項 | 高負荷時の取違えと中断の遅れ |

## 19 設定画面

### 19-01 設定の確定・取消

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 設定の確定・取消 |
| WPF版の仕様 | 変更イベントごとに保存、Escは設定窓を閉じる |
| Rust版の仕様 | 閉じる・×・Alt+F4で下書きを確定、Escと背景で破棄 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 言語・タグだけは独立保存され取消対象外 |
| 再現手順 | 罫線変更後にEscと閉じるを比較 |
| 重要度 | P2 |
| WPF版の根拠 | SettingsWindow.xaml.cs:48 SettingsWindow、WindowSettingsService.cs:175 SetGridLines |
| Rust版の根拠 | view/preferences.rs:161 Dialog::show |
| テストの根拠 | view::preferences::tests::explicit_close_saves_all_pages_but_escape_and_backdrop_discard_changes（成功） ／ general |
| 推奨対応 | 保存と取消範囲を画面に明示 |
| 実装難易度 | 低 |
| 未検証事項 | 実Alt+F4 |

### 19-02 一般・表示言語

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一般・表示言語 |
| WPF版の仕様 | 新規時はOSの言語を参照、保存後に再起動確認 |
| Rust版の仕様 | 既定日本語、8言語を選んで保存し再起動を案内 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 未設定の非日本語環境と短縮コードで選択がずれる |
| 再現手順 | 英語OSで新規起動し en と en-US の両方を読む |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:411 LoadLanguageOnStartup、SettingsViewModel.cs:921 OnSelectedLanguageChanged |
| Rust版の根拠 | language.rs:29 parse、view/preferences/restart.rs:35 save_language |
| テストの根拠 | view::preferences::restart::tests::saving_the_language_does_not_apply_the_draft_or_switch_the_current_ui（成功） ／ general |
| 推奨対応 | 初回言語と短縮コードを統一 |
| 実装難易度 | 低 |
| 未検証事項 | 非日本語OS初回 |

### 19-03 一般・サイドバー余白開閉

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一般・サイドバー余白開閉 |
| WPF版の仕様 | 既定オフ、余白だけに適用 |
| Rust版の仕様 | 同じ初期値とクリック条件 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 行クリックと区別 |
| 再現手順 | 切替前後に項目と余白をクリック |
| 重要度 | — |
| WPF版の根拠 | WindowSettingsService.cs:222 SetPaneToggleOnEmptySpace |
| Rust版の根拠 | view/sidebar.rs:307 draw、interop/preferences.rs:26 read |
| テストの根拠 | app::tests::sidebar_blank_toggle_is_opt_in_and_separate_from_rows（成功） |
| 推奨対応 | 既存テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 実タッチ |

### 19-04 一般・二本指履歴スワイプ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一般・二本指履歴スワイプ |
| WPF版の仕様 | 既定オフ、対応機器で有効 |
| Rust版の仕様 | 既定オフ、閾値と方向判定あり |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 対応端末の連続操作は判定保留 |
| 再現手順 | 設定を有効化し二本指の水平と斜め移動を比較 |
| 重要度 | P2 |
| WPF版の根拠 | WindowSettingsService.cs:230 SetTouchpadHistorySwipe |
| Rust版の根拠 | view/preferences.rs:504 render_section、desktop/swipe.rs:91 touchpad |
| テストの根拠 | desktop::swipe::tests::rejects_pinch_and_vertical_until_release（成功） |
| 推奨対応 | 実機でピンチ・縦移動の競合を確認 |
| 実装難易度 | 中 |
| 未検証事項 | 対応タッチパッド |

### 19-05 一般・非表示タブ更新と閾値

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一般・非表示タブ更新と閾値 |
| WPF版の仕様 | 一覧設定で3方式、WhenManyTabsの時のみ2～100、既定5 |
| Rust版の仕様 | 一般設定へ移動し同じ3方式と閾値 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 設定カテゴリと確定時点が異なる |
| 再現手順 | 4枚から5枚に増やして非表示の変更通知を観察 |
| 重要度 | P3 |
| WPF版の根拠 | SettingsViewModel.TabRefresh.cs:19 IsBackgroundTabThresholdEnabled |
| Rust版の根拠 | view/preferences.rs:465 render_section、app/watch.rs:315 watch_folder |
| テストの根拠 | preferences::tests::hidden_tab_refresh_tracks_the_total_tab_count（成功） ／ general |
| 推奨対応 | 設定の移動先を案内 |
| 実装難易度 | 低 |
| 未検証事項 | 両ペインでの閾値跨ぎ |

### 19-06 外観・テーマとプリセット

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 外観・テーマとプリセット |
| WPF版の仕様 | 設定UIは明暗の2択、色を選ぶと明色へ |
| Rust版の仕様 | システム追従も選択可能、Blue既定 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 実画面でも2択と3択。任意の副色・第三色を読み戻さずプリセットから再構成 |
| 再現手順 | 副色だけ変更した合成JSONを再読込 |
| 重要度 | P2 |
| WPF版の根拠 | SettingsViewModel.cs:2264 SelectThemeColor、1881 UpdateSelectedThemeColor |
| Rust版の根拠 | view/preferences.rs:630 appearance、interop/preferences.rs:46 read |
| テストの根拠 | view::preferences::tests::color_choice_preserves_system_tracking_when_already_light（成功） ／ appearance |
| 推奨対応 | 色の未設定と個別設定を区別する |
| 実装難易度 | 中 |
| 未検証事項 | 任意の3色の往復 |

### 19-07 外観・背景配置

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 外観・背景配置 |
| WPF版の仕様 | 5拡縮モードと縦横3位置 |
| Rust版の仕様 | 同モードと9位置、旧方向名にも対応 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 共通キーはStart／Center／Endに変換 |
| 再現手順 | 右下に背景を合わせ再読込 |
| 重要度 | — |
| WPF版の根拠 | SettingsViewModel.cs:1495 SaveBackgroundImageSettings |
| Rust版の根拠 | background.rs:129 read_shared、241 placement |
| テストの根拠 | interop::tests::wpf_bottom_right_background_overrides_local_settings_and_round_trips（成功） |
| 推奨対応 | 座標テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 実画像のデコード |

### 19-08 外観・不透明度

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 外観・不透明度 |
| WPF版の仕様 | 0～1のdoubleを変更時に反映 |
| Rust版の仕様 | 整数パーセントに丸めて閉じる時に反映 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 0.125は13%表示に量子化 |
| 再現手順 | 0.125を読込み値を確認 |
| 重要度 | P3 |
| WPF版の根拠 | SettingsViewModel.cs:870 OnBackgroundImageOpacityChanged |
| Rust版の根拠 | background.rs:137 read_shared、155 write_shared |
| テストの根拠 | background::tests::appearance_is_optional_and_survives_save（成功） |
| 推奨対応 | 未変更時に元の精度を保持 |
| 実装難易度 | 低 |
| 未検証事項 | 非整数%のUI往復 |

### 19-09 外観・コマンド欄の表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 外観・コマンド欄の表示 |
| WPF版の仕様 | 初期非表示、変更を通知 |
| Rust版の仕様 | 初期非表示、設定確定後タイトルへ反映 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 設定からの表示変更と再起動を連続した実画面では未確認 |
| 再現手順 | オンで閉じてコマンド入力し再起動 |
| 重要度 | P2 |
| WPF版の根拠 | SettingsViewModel.cs:798 OnIsCommandBarVisibleChanged |
| Rust版の根拠 | view/preferences.rs:681 appearance、view/title.rs:30 new |
| テストの根拠 | appearance |
| 推奨対応 | 表示と入力フォーカスのE2E追加 |
| 実装難易度 | 低 |
| 未検証事項 | 実画面での再起動 |

### 19-10 一覧・密度切替

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・密度切替 |
| WPF版の仕様 | Compact／Standard／Comfortable、既定Standard |
| Rust版の仕様 | 全タブを切替え表示中先頭行を保持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 行高・フォント・アイコンを連動 |
| 再現手順 | 複数タブで3設定を順に適用 |
| 重要度 | — |
| WPF版の根拠 | WindowSettingsService.cs:184 SetDisplayDensity |
| Rust版の根拠 | app.rs:1680 apply_preferences、preferences.rs:22 sizes |
| テストの根拠 | app::tests::density_updates_all_tabs_and_preserves_the_first_visible_row（成功） ／ list |
| 推奨対応 | 既存テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 高DPIの文字切れ |

### 19-11 一覧・縦横罫線

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・縦横罫線 |
| WPF版の仕様 | 各方向独立、初期オフ |
| Rust版の仕様 | 同じ2フラグを描画に適用 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 描画分岐は存在、四通りの実表示は未確認 |
| 再現手順 | 縦横それぞれオン・オフし再起動 |
| 重要度 | P2 |
| WPF版の根拠 | WindowSettingsService.cs:175 SetGridLines |
| Rust版の根拠 | view.rs:2399 row、view/preferences.rs:739 list_settings |
| テストの根拠 | list |
| 推奨対応 | 両テーマで描画差を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 4組合せの実画面 |

### 19-12 一覧・フォルダー優先モード

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・フォルダー優先モード |
| WPF版の仕様 | 常時優先とExplorer式、既定常時優先 |
| Rust版の仕様 | 各タブの再ソートと更新後の降順にも反映 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | Explorer式では降順でファイル先頭 |
| 再現手順 | Explorer式降順でファイルを追加 |
| 重要度 | — |
| WPF版の根拠 | WindowSettingsService.cs:197 SetFolderSortMode |
| Rust版の根拠 | app.rs:1691 apply_preferences、app/watch.rs:527 folder_changes_keep_groups_and_descending_files_first |
| テストの根拠 | app::watch::tests::folder_changes_keep_groups_and_descending_files_first（成功） ／ list |
| 推奨対応 | 更新時の回帰を維持 |
| 実装難易度 | — |
| 未検証事項 | 設定画面での再切替 |

### 19-13 一覧・行選択範囲

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・行選択範囲 |
| WPF版の仕様 | JSON初期値falseだがViewModelは先頭列に固定しUI無効 |
| Rust版の仕様 | 先頭列と行全体を選択可、JSON falseは行全体 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 同じJSONでも名前列外のクリック・ドラッグが変わる |
| 再現手順 | falseで起動しサイズ列をクリック |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPageViewModel.cs:517 OnNavigatedToAsync、FileListSettingsPage.xaml:233 IsEnabled |
| Rust版の根拠 | interop/preferences.rs:25 read、view.rs:1812 item_at |
| テストの根拠 | app::tests::full_row_keeps_blank_marquee（成功） ／ list |
| 推奨対応 | 移行時の実効値を明示する |
| 実装難易度 | 低 |
| 未検証事項 | 実WPF由来の初期ファイル |

### 19-14 一覧・日時書式の見本

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・日時書式の見本 |
| WPF版の仕様 | 3形式を選ぶと例文を表示 |
| Rust版の仕様 | 3形式を選択可能、同じ例文欄なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 選択中の仕上がりが分かりにくい |
| 再現手順 | 日時設定を順次切り替える |
| 重要度 | P3 |
| WPF版の根拠 | FileListSettingsPage.xaml.cs:75 UpdateDateFormatExample |
| Rust版の根拠 | view/preferences.rs:768 list_settings、dates.rs:49 text |
| テストの根拠 | dates::tests::numeric_formats_are_fixed_and_do_not_schedule_animation（成功） |
| 推奨対応 | 設定画面にも日時見本を追加 |
| 実装難易度 | 低 |
| 未検証事項 | 地域別表示 |

### 19-15 一覧・タブ配置と挿入位置設定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧・タブ配置と挿入位置設定 |
| WPF版の仕様 | 一覧ページ内で横縦配置と縦タブの末尾／選択直後を設定 |
| Rust版の仕様 | 横縦切替はタイトル、縦タブ挿入位置は一覧設定 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 配置切替と追加位置の入口が分かれる |
| 再現手順 | 一覧ページでタブ配置を探し縦で追加 |
| 重要度 | P2 |
| WPF版の根拠 | WindowSettingsService.cs:264 SetTabDisplayMode、208 SetSideTabInsertionPosition |
| Rust版の根拠 | view/title.rs:402 title、app.rs:3329 add_tab |
| テストの根拠 | app::tests::density_updates_all_tabs_and_preserves_the_first_visible_row（成功） |
| 推奨対応 | 設定内からも配置切替へ誘導 |
| 実装難易度 | 低 |
| 未検証事項 | 起動引数あり窓での保存 |

### 19-16 ホーム・ウィジェットと件数

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ホーム・ウィジェットと件数 |
| WPF版の仕様 | クイック、ネットワーク、最近のファイル、件数1～10 |
| Rust版の仕様 | 同じ項目と上限、閉じる時に表示更新 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 件数の回帰あり。全ウィジェット組合せの復元は未確認 |
| 再現手順 | 上限を1にして各欄を順次無効化 |
| 重要度 | P2 |
| WPF版の根拠 | SettingsViewModel.cs:630 OnQuickAccessRecentFoldersMaxCountChanged、654 OnIsNetworkPlacesWidgetEnabledChanged |
| Rust版の根拠 | view/home.rs:459 draw、app/home_history.rs:57 sync_home |
| テストの根拠 | app::home_history::tests::recent_folders_respect_the_limit_before_filtering_and_reappear_after_refresh（成功） ／ widgets / menus |
| 推奨対応 | 全オフと再起動の統合試験 |
| 実装難易度 | 低 |
| 未検証事項 | 全表示パターン |

### 19-17 右クリック設定・よく使う操作

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 右クリック設定・よく使う操作 |
| WPF版の仕様 | 候補ダイアログで複数追加、並べ替え、除去 |
| Rust版の仕様 | 共通19 ID、コンボで1件ずつ追加、上下と除去 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 複数一括選択がない |
| 再現手順 | 同時に3件追加して並べ替える |
| 重要度 | P2 |
| WPF版の根拠 | SettingsViewModel.ContextMenu.cs:39 AddContextMenuFavorites |
| Rust版の根拠 | view/preferences.rs:787 menu_settings、preferences/menu.rs:112 parse |
| テストの根拠 | preferences::menu::tests::every_command_fits_and_round_trips（成功） ／ widgets / menus |
| 推奨対応 | 複数選択の導入を検討 |
| 実装難易度 | 低 |
| 未検証事項 | 実メニューの全候補有効性 |

### 19-18 設定窓の配置保存

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 設定窓の配置保存 |
| WPF版の仕様 | 独立窓の配置を共有JSONに保持 |
| Rust版の仕様 | 親窓内の相対配置を独自ファイルへ保持 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 別モニターに設定だけを移せない |
| 再現手順 | 設定を親窓外へ移動し再表示 |
| 重要度 | P3 |
| WPF版の根拠 | SettingsWindow.xaml.cs:47 SettingsWindow、SettingsWindowPlacement.cs:23 Attach |
| Rust版の根拠 | view/preferences.rs:23 placement、35 remember |
| テストの根拠 | view::preferences::tests::saved_position_is_relative_to_parent_and_clamped_when_it_shrinks（成功） ／ general |
| 推奨対応 | 独自保存と画面制約を明記 |
| 実装難易度 | 低 |
| 未検証事項 | 複数モニター |

### 19-19 操作バー編集・履歴の限定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 操作バー編集・履歴の限定 |
| WPF版の仕様 | 同等の設定項目なし |
| Rust版の仕様 | ボタンの並べ替え・表示切替、PC非表示、履歴をアプリに限定 |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 独自ファイルに保持 |
| 再現手順 | 操作バーの1項目を非表示にして再読込 |
| 重要度 | — |
| WPF版の根拠 | SettingsWindow.xaml.cs:71 SettingsWindow |
| Rust版の根拠 | preferences/toolbar.rs:75 default、view/preferences.rs:521 render_section |
| テストの根拠 | preferences::toolbar::tests::settings_keep_order_and_ignore_duplicate_and_future_buttons（成功） ／ widgets / menus |
| 推奨対応 | WPFへ戻した場合の扱いを明示 |
| 実装難易度 | — |
| 未検証事項 | 全ボタン配置 |

## 20 テーマ・表示

### 20-01 ライト時の一覧とヘッダーの色

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ライト時の一覧とヘッダーの色 |
| WPF版の仕様 | ナビゲーション色に白を50%混ぜた一覧と25%混ぜた見出し |
| Rust版の仕様 | 一覧は同じ50%の調合、見出しは個別の第3色 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | main.jpgではWPFが白系、Rustが水色系。appearance.jpgでRustはブルーが選択済み。設定値の違いだけでは不具合といえない |
| 再現手順 | ライトで通常一覧を開き列見出しと本文を比較 |
| 重要度 | P3 |
| WPF版の根拠 | App.xaml.cs:846 UpdateFileDetailsPalette、同:679 ApplyThemeColorFromSettings |
| Rust版の根拠 | src/view.rs:179 Palette::themed、preferences/colors.rs:43 COLORS |
| テストの根拠 | preferences::tests::theme_colors_round_trip_by_name（成功） ／ main |
| 推奨対応 | 同じ色名を明示して視認性を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 両版の同一テーマ色での対照 |

### 20-02 ダーク時の一覧と確認画面

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ダーク時の一覧と確認画面 |
| WPF版の仕様 | 外枠はRGB各30、ナビは37・37・38。一覧を4%明るく描画 |
| Rust版の仕様 | 同系の外枠・ナビと46・46・47の一覧。設定と確認にも適用 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | split.jpgとconflict.jpgで両版とも暗い一覧、明るい文字と区切りを視認。色の厳密な一致は評価外 |
| 再現手順 | ダークの分割画面で書庫上書き確認を開いて中止 |
| 重要度 | — |
| WPF版の根拠 | App.xaml.cs:775 ResetToDefaultDarkThemeColors、同:846 UpdateFileDetailsPalette |
| Rust版の根拠 | src/view.rs:127 Palette::style、同:163 Palette::themed、同:196 apply_theme |
| テストの根拠 | view::archive_progress::tests::chart_respects_the_theme_in_both_modes（成功） ／ split |
| 推奨対応 | 暗い背景での確認文と進捗色の回帰維持 |
| 実装難易度 | — |
| 未検証事項 | OSハイコントラスト |

### 20-03 システムテーマ切替の即時反映

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | システムテーマ切替の即時反映 |
| WPF版の仕様 | Systemまたは空の設定時だけテーマ監視を開始 |
| Rust版の仕様 | Systemの指定をeguiに伝え設定プレビューでもシステム状態を参照 |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 実機のOS明暗変更時に既存画面と新規画面が同期するか未確認。自動試験は色選択時の追従条件まで |
| 再現手順 | 専用環境でシステム追従を指定しライトとダークを往復 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:209 InitializeHandler、App.xaml.cs:481 LoadAndApplyThemeOnStartup |
| Rust版の根拠 | src/app.rs:1687 apply_preferences、view/preferences.rs:164 show |
| テストの根拠 | view::preferences::tests::color_choice_preserves_system_tracking_when_already_light（成功） |
| 推奨対応 | 専用OS環境で起動後のテーマ切替を試験 |
| 実装難易度 | 低 |
| 未検証事項 | 実OS通知、複数窓と既存メニュー |

### 20-04 テーマカラーとアクセント描画

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | テーマカラーとアクセント描画 |
| WPF版の仕様 | テーマ主色をアクセント資源へ適用し進捗にはコントラスト補正。高コントラスト時に補正を解除 |
| Rust版の仕様 | 主色等は20配色。タブと選択の強調は明暗ごとの固定青。書庫進捗はテーマ色を調整 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 進捗のテーマ追従と一般の強調色は別。WPFの任意の16進色をRustは既定配色から照合 |
| 再現手順 | 赤系を選択し一覧・選択タブ・進捗の配色を比較 |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:671 ApplyThemeColorFromSettings、同:750 UpdateProgressBarPalette、ThemeColor.cs:43 EnsureIndicatorContrast |
| Rust版の根拠 | src/view.rs:175・189 Palette::themed、view/tabs.rs:534 item、view/archive_progress.rs:62 indicator、interop/preferences.rs:47 |
| テストの根拠 | view::archive_progress::tests::chart_respects_the_theme_in_both_modes（成功） ／ appearance |
| 推奨対応 | 色に依存する表示を高コントラストで確認 |
| 実装難易度 | 中 |
| 未検証事項 | OS高コントラスト、定義外の配色 |

### 20-05 背景画像の配置と拡縮

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 背景画像の配置と拡縮 |
| WPF版の仕様 | ImageBrushで収める・埋める・タイル・等倍・半分、縦横各3方向。半分は高さ基準 |
| Rust版の仕様 | ウィンドウ共通の座標で5モードと9位置を計算し表示領域ごとに描画 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 配置計算は試験済み。WPFの2層とRustの領域別描画で分割境界や余白まで連続するか未確認 |
| 再現手順 | 専用画像を右下半分に配置してウィンドウを伸縮 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:1816 ApplyBackgroundImageCore、同:1890 GetHalfSizeViewport |
| Rust版の根拠 | src/background.rs:241 placement、同:348 paint、view.rs:615 draw_main |
| テストの根拠 | background::tests::fit_fill_half_and_tile_use_window_coordinates（成功） |
| 推奨対応 | 方眼の合成画像を使い分割境界の連続性を照合 |
| 実装難易度 | 低 |
| 未検証事項 | 高DPI・タイル繰返し・画像読込失敗 |

### 20-06 背景画像の透明度

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 背景画像の透明度 |
| WPF版の仕様 | 0から1の小数を両レイヤーに同じ値で適用 |
| Rust版の仕様 | 共有値を百分率に丸め、0では画像を表示せず描画時に乗算 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 0.125等の値は1%刻みに量子化される。実画面上の合成結果は未計測 |
| 再現手順 | 専用の共有値で0、0.125、1を比較 |
| 重要度 | P3 |
| WPF版の根拠 | MainWindow.xaml.cs:1862 ApplyBackgroundImageCore、同:1875 ApplyLayer |
| Rust版の根拠 | src/background.rs:136 read_shared、同:291 configure、同:355 paint |
| テストの根拠 | background::tests::appearance_is_optional_and_survives_save（成功） |
| 推奨対応 | 0と100の両端および中間値を描画比較 |
| 実装難易度 | 低 |
| 未検証事項 | 画像自体が半透明のときの合成 |

### 20-07 複数ウィンドウの識別枠

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数ウィンドウの識別枠 |
| WPF版の仕様 | 登録数が2以上で太さ2の枠。通常角8、最大化時0。通知で再描画 |
| Rust版の仕様 | 他窓を列挙し色を割当、太さ2、角8または0。フォーカス変化と3秒間隔で再判定 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 枠の形と条件は同系、実際の2窓とトレイ格納時の切替タイミングは未検証 |
| 再現手順 | 隔離した2窓の一方を閉じ他方の枠を観察 |
| 重要度 | P2 |
| WPF版の根拠 | WindowIdentity.cs:47 Attach、同:62 Update |
| Rust版の根拠 | src/desktop/identity.rs:87 draw、desktop.rs:687 ui |
| テストの根拠 | desktop::identity::vacant_color_slot_keeps_other_windows_stable（成功） |
| 推奨対応 | 格納・復帰・終了で残った窓の枠色を記録 |
| 実装難易度 | 低 |
| 未検証事項 | 別プロセス・トレイ・最大化 |

### 20-08 一覧アイコンと文字の位置

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧アイコンと文字の位置 |
| WPF版の仕様 | 名前セルの先頭に密度別の画像領域を確保しShellアイコンを適用 |
| Rust版の仕様 | 名前セル左端の中央にアイコンか代替記号を描き、オーバーレイを優先 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | main.jpgで通常フォルダー、txt、zipのアイコンが文字に重ならず判別できる。記号の絵柄は比較対象外 |
| 再現手順 | フォルダー、txt、zipを詳細で同時表示 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:247・297 CreateGrid、ExplorerViewModel.Density.cs:22 DetailsIconSize |
| Rust版の根拠 | src/view.rs:2411 row、app.rs:1408 icon_side |
| テストの根拠 | app::tests::density_updates_all_tabs_and_preserves_the_first_visible_row（成功） ／ main |
| 推奨対応 | 通常密度での文字位置の回帰維持 |
| 実装難易度 | — |
| 未検証事項 | 機器固有の共有先画像と外部拡張の重畳 |

### 20-09 文字倍率と行の高さ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 文字倍率と行の高さ |
| WPF版の仕様 | 文字サイズは8～24。拡大1.1倍、縮小0.9倍で行高も同倍率 |
| Rust版の仕様 | 同じ比と制限。行高・画像の寸法は丸め、先頭表示行の相対位置を維持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 基本の倍率・範囲は一致。端数の違いは縮尺ごとの確認対象 |
| 再現手順 | 中央まで送りCtrl＋ホイールを両方向に繰り返す |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.Density.cs:20 ListViewFontSize、同:34 ZoomFileList |
| Rust版の根拠 | src/app.rs:1413 row_height、同:1418 zoom |
| テストの根拠 | app::tests::zoom_keeps_top_row_and_is_local_to_tab（成功） |
| 推奨対応 | 上限下限とタブ別倍率を引き続き試験 |
| 実装難易度 | — |
| 未検証事項 | 拡大した文字の上下欠けと小数DPI |

### 20-10 表示密度ごとの寸法

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 表示密度ごとの寸法 |
| WPF版の仕様 | コンパクト・標準・広めの行高20・24・30、文字10.5・13・14、画像16・18・20 |
| Rust版の仕様 | 同じ3組を全タブに適用、変更時も見ている行を追従 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | main.jpgで標準詳細の行間隔は両版約24。設定操作自体は19系 |
| 再現手順 | 複数タブの詳細を開いて密度を3段階変更 |
| 重要度 | — |
| WPF版の根拠 | ExplorerViewModel.Density.cs:13 DensitySizes、同:27 ApplyDisplayDensity |
| Rust版の根拠 | src/preferences.rs:22 sizes、app.rs:1399 set_density |
| テストの根拠 | app::tests::density_updates_all_tabs_and_preserves_the_first_visible_row（成功） ／ main |
| 推奨対応 | 3段階での描画試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 実機の全アイコン表示と非整数DPI |

### 20-11 グリッド線の重なりと濃度

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | グリッド線の重なりと濃度 |
| WPF版の仕様 | 縦横4状態。フォーカス枠の色を不透明度25%にして両方向に適用 |
| Rust版の仕様 | 縦横の真偽値ごとに枠線色の太さ1で行内に描画 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 4状態を表現できるが線色の算出が異なる。選択時のコントラストは未計測 |
| 再現手順 | 縦横両方をオンにして選択行と非選択行を比較 |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerViewModel.GridLines.cs:14 ResolveGridLines、ExplorerPage.FastDataGrid.cs:274・471 CreateGrid |
| Rust版の根拠 | src/view.rs:2399 row、同:170・184 Palette::themed |
| テストの根拠 | app::tests::density_updates_all_tabs_and_preserves_the_first_visible_row（成功） |
| 推奨対応 | 縦横の交点・選択背景との関係を試験 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の細線の濃度、拡大表示 |

### 20-12 行ホバーと複数行の選択表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 行ホバーと複数行の選択表示 |
| WPF版の仕様 | 行のホバーと名前領域の選択背景を重ねる |
| Rust版の仕様 | ホバーは行全体、選択は名前または行全体。選択行ごとに幅2.5の青い線 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | before-f5.jpgでは両版で2行が選択され、Rustは各行左端に青い線が加わる。選択消失は07-04で別判定 |
| 再現手順 | 2件選択しうち1件だけにポインターを置く |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:270 CreateGrid、FastDataGrid 0.2.0/GridSurface.cs:414 DrawSelection |
| Rust版の根拠 | src/view.rs:2339–2360 row |
| テストの根拠 | app::tests::full_row_keeps_selection_but_double_click_outside_name_goes_up（成功） ／ before-f5 / after-f5 |
| 推奨対応 | 選択色とホバー色が重なった状態を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 行全体設定時と高コントラスト |

### 20-13 複数選択時のフォーカス表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 複数選択時のフォーカス表示 |
| WPF版の仕様 | FocusedRowの名前領域だけに細い外枠 |
| Rust版の仕様 | 選択している各行に同じ背景と青い線を描き、主行を別に描く処理なし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | before-f5.jpgでWPFはSample10に枠があり、Rustは2行中のどちらが次のキー移動の起点か判別困難 |
| 再現手順 | 詳細でSample2を選んでShift＋下、ポインターを外して主行を確認 |
| 重要度 | P2 |
| WPF版の根拠 | FastDataGrid 0.2.0/GridSurface.cs:438 DrawSelection、同:448 DrawFocusOutline |
| Rust版の根拠 | src/view.rs:2298 row、同:2311・2342 |
| テストの根拠 | before-f5 / after-f5 |
| 推奨対応 | 主行を色に依存しない独立した枠で表示 |
| 実装難易度 | 低 |
| 未検証事項 | Ctrlで主行だけを移す場合の表示 |

### 20-14 無効なボタンとツールチップ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 無効なボタンとツールチップ |
| WPF版の仕様 | 戻る・進むの有効状態を履歴に結び、ボタンにツールチップを指定 |
| Rust版の仕様 | 無効時は色を薄くしてクリックを遮断。ホバー説明はボタンに残す |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | main.jpgで無効な履歴ボタンが両版とも薄い。無効時に説明が現れるタイミングは未確認 |
| 再現手順 | 履歴先頭と末尾で戻る・進むにポインターを置く |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:866 FlatButtonStyle、同:1571・1598 NavigationButton_Click |
| Rust版の根拠 | src/view.rs:267 tool_response、view/toolbar.rs:15 enabled |
| テストの根拠 | main |
| 推奨対応 | 操作不可時の説明と読める濃度を確認 |
| 実装難易度 | 低 |
| 未検証事項 | 無効ボタンへのホバーとキーボード操作 |

### 20-15 詳細の余剰幅と狭いペインの表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 詳細の余剰幅と狭いペインの表示 |
| WPF版の仕様 | フォルダー保存幅または設定幅を適用 |
| Rust版の仕様 | 自動の名前列は他の標準列の残幅を使い最小160。保存幅があれば上書き |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | main.jpgの幅1024で名前欄はWPF約290、Rust約447。split.jpgではRustが名前列を縮めてサイズ・種類の一部も表示。設定幅の読込可否は別途確認 |
| 再現手順 | 幅1024の通常表示と縦タブ分割で境界位置を比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.ColumnSettings.cs:114 Apply |
| Rust版の根拠 | src/view.rs:1748 Columns::new、同:1773–1781 |
| テストの根拠 | main、split |
| 推奨対応 | 保存幅と自動幅を区別して同じ列構成で再測定 |
| 実装難易度 | 低 |
| 未検証事項 | 初期値・フォルダー保存幅の寄与 |

### 20-16 縦タブ下と一覧下の横バー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 縦タブ下と一覧下の横バー |
| WPF版の仕様 | 長い縦タブのタイトルに共通の横バーを付け、一覧の横バーとは分ける |
| Rust版の仕様 | タイトルの超過幅を測り専用バーを予約。短いタイトルはその末尾までで停止 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | split.jpgで左右の縦タブと一覧下に両版とも横バーあり。Rustだけに余計なバーが出る事例ではない |
| 再現手順 | 長いフォルダー名で縦タブを狭め左右の下端を確認 |
| 重要度 | — |
| WPF版の根拠 | SideTabStrip.xaml.cs:328 RefreshHorizontalRange、ExplorerPage.xaml:62 FastDetailsScrollViewerTemplate |
| Rust版の根拠 | src/view/tabs/titles.rs:15 reserve、同:35 paint、view/tabs.rs:264 draw |
| テストの根拠 | view::tabs::titles::tests::dragging_title_bar_keeps_vertical_scroll_and_tab_targets_fixed（成功） ／ split |
| 推奨対応 | 末尾位置とタブへの誤ドロップ防止試験を維持 |
| 実装難易度 | — |
| 未検証事項 | モニター移動時の表示変化 |

### 20-17 右クリックメニューの描画

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 右クリックメニューの描画 |
| WPF版の仕様 | WPF項目にアイコンと文字を配置しサブメニューを展開 |
| Rust版の仕様 | Win32メニューに文字と記号を独自描画。無効色・選択色を使い分ける |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | file.jpgの表示範囲でRustは幅が広く直角の枠、WPFは角丸。項目内容の差は12系。画像下端より先の欠落は断定しない |
| 再現手順 | 同じtxtを右クリックして枠と文字・アイコン位置を比較 |
| 重要度 | P3 |
| WPF版の根拠 | FilesContextMenuWrapper.Modern.cs:32 ActionItem、同:309 AlignMenuIcon |
| Rust版の根拠 | src/context_menu/theme.rs:117 apply、同:245 paint |
| テストの根拠 | file / background |
| 推奨対応 | 画面端のメニュー全体と長い翻訳を確認 |
| 実装難易度 | 低 |
| 未検証事項 | Shell拡張の独自描画と複数DPI |

### 20-18 設定ダイアログの占有領域

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 設定ダイアログの占有領域 |
| WPF版の仕様 | 別窓で初期800×680、最小760×520 |
| Rust版の仕様 | 親領域内のモーダル。周囲を暗くして幅と高さを親に収め閉じるボタンを残す |
| 対応状況 | 意図的変更 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | appearance.jpgでWPFは独立した設定画面、Rustは親を背後に残し下に操作ボタンを固定。設計理由がplacementに明記 |
| 再現手順 | 設定の外観ページで下部ボタンとスクロール位置を確認 |
| 重要度 | — |
| WPF版の根拠 | SettingsWindow.xaml:12 SettingsWindow、SettingsWindow.xaml.cs:40 SettingsWindow |
| Rust版の根拠 | src/view/preferences.rs:23 placement、同:161 show |
| テストの根拠 | view::preferences::tests::explicit_close_saves_all_pages_but_escape_and_backdrop_discard_changes（成功） ／ general |
| 推奨対応 | 小画面での閉じる操作の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 極小ウィンドウと多言語の折返し |

### 20-19 書庫上書き確認の情報配置

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 書庫上書き確認の情報配置 |
| WPF版の仕様 | 進捗の上に確認を重ね、元と先を個別に表示。はいといいえを並べ、初期フォーカスは閉じる側 |
| Rust版の仕様 | 暗幕上の一画面に件数・書庫名から上書き先への対応・取消・連番・上書きを並べる |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | conflict.jpgでWPFは2段の絶対パス、Rustは対応を矢印で表示し親フォルダーを括弧書き。長い名前での識別性は未確認 |
| 再現手順 | 専用の衝突書庫で確認画面まで進みキャンセル |
| 重要度 | P2 |
| WPF版の根拠 | FilesContextMenuWrapper.Extraction.cs:224 RunExtractionAsync |
| Rust版の根拠 | src/archive/overwrite.rs:27 show |
| テストの根拠 | archive::extraction::tests::existing_tree_and_multiple_archives_ask_once_before_any_output（成功） ／ conflict |
| 推奨対応 | 同名・別親の出力先が複数ある表示を検査 |
| 実装難易度 | 低 |
| 未検証事項 | 長いパスの省略・初期フォーカス |

## 21 多言語

### 21-01 8言語のリソース選択

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 8言語のリソース選択 |
| WPF版の仕様 | 8個のRESWをコードで解決 |
| Rust版の仕様 | 8列の辞書を安定コードで解決 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | コード集合の一致を確認。翻訳文の意味は別評価 |
| 再現手順 | languages.ps1を実行 |
| 重要度 | — |
| WPF版の根拠 | LocalizationHelper.cs:18 SupportedLanguages |
| Rust版の根拠 | language.rs:9、29 parse、84 table |
| テストの根拠 | preferences::tests::language_uses_a_stable_code_and_falls_back_to_japanese（成功） ／ de / de-general |
| 推奨対応 | 言語コードの契約を維持 |
| 実装難易度 | 低 |
| 未検証事項 | 各言語の全画面 |

### 21-02 言語コード正規化・欠落時の表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 言語コード正規化・欠落時の表示 |
| WPF版の仕様 | 言語を正規化し既定値かキーを返す |
| Rust版の仕様 | 見つからないラベルは原文を返す |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | WPFタグ編集ではEditTagsとFilePathが日本語でも露出。Rustは日本語に戻り得る |
| 再現手順 | タグ編集と辞書外ラベルを確認 |
| 重要度 | P2 |
| WPF版の根拠 | LocalizationHelper.cs:57 NormalizeLanguageCode、185 GetString、TagEditDialog.xaml:13 |
| Rust版の根拠 | language.rs:29 parse、127 tr |
| テストの根拠 | preferences::tests::language_uses_a_stable_code_and_falls_back_to_japanese（成功） ／ ctrl-t |
| 推奨対応 | 未知キーの自動検出 |
| 実装難易度 | 低 |
| 未検証事項 | 未定義ロケール |

### 21-03 エラー・引数診断

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | エラー・引数診断 |
| WPF版の仕様 | 翻訳キーによるメッセージと例外詳細 |
| Rust版の仕様 | 翻訳可能な外枠と日本語固定の操作エラーが混在 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | ドイツ語で「引用符を閉じてください」を実測。日本語を直接noteへ代入 |
| 再現手順 | ドイツ語で閉じていない引用符をコマンドへ |
| 重要度 | P2 |
| WPF版の根拠 | LocalizationHelper.cs:210 GetString |
| Rust版の根拠 | app/commands.rs:211 pane_option、450、language.rs:127 tr |
| テストの根拠 | language::tests::setting_errors_use_display_language_without_changing_the_cause（成功） ／ r-de-error |
| 推奨対応 | 操作エラーをキー化し原因の原文は維持 |
| 実装難易度 | 中 |
| 未検証事項 | 他6言語の実画面 |

### 21-04 メニュー・ヒント・入力例

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | メニュー・ヒント・入力例 |
| WPF版の仕様 | XAMLの拡張でラベルとヒントを解決 |
| Rust版の仕様 | 関数でツールチップとメニュー名を変換 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 日本語の操作項目は表示。動的な連結名の全翻訳を保証できない |
| 再現手順 | フィルターヒントと右クリックを比較 |
| 重要度 | P2 |
| WPF版の根拠 | ExplorerPage.xaml:886 FileListFilter、1724 ClearSearch |
| Rust版の根拠 | view/title.rs:381 title、context_menu.rs:70 submenu |
| テストの根拠 | language::tests::localized_controls_leave_substitutions_untouched（成功） ／ main |
| 推奨対応 | 画面と辞書を機能単位で対応付ける |
| 実装難易度 | 中 |
| 未検証事項 | 非日本語の省略表示 |

### 21-05 翻訳の置換パラメーター

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 翻訳の置換パラメーター |
| WPF版の仕様 | 書式と引数を分ける |
| Rust版の仕様 | ラベルごとに列数と置換記号をテスト |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | Rust辞書内の置換記号保存を確認。両版の文章一致は求めない |
| 再現手順 | 辞書の行と引数集合を検査 |
| 重要度 | — |
| WPF版の根拠 | LocalizationHelper.cs:210 GetString |
| Rust版の根拠 | language.rs:136 fill、145 resources_are_unique_and_keep_format_parameters |
| テストの根拠 | language::tests::resources_are_unique_and_keep_format_parameters（成功） |
| 推奨対応 | 全言語で回帰を維持 |
| 実装難易度 | 低 |
| 未検証事項 | OS文言の置換 |

### 21-06 日時の地域表記

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 日時の地域表記 |
| WPF版の仕様 | 現在のカルチャと年・月・日のリソース |
| Rust版の仕様 | 言語別日付と地域依存の時刻を組合せ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 数値形式は固定可能だがアプリ形式の書式の選び方が異なる |
| 再現手順 | 地域と言語を別にした環境で過去日を比較 |
| 重要度 | P2 |
| WPF版の根拠 | DateFormatHelper.cs:82 FormatDate、122 CurrentCulture |
| Rust版の根拠 | dates.rs:49 text、113 short_time |
| テストの根拠 | dates::tests::english_uses_singular_counts_and_translates_relative_times（成功） ／ de / de-general |
| 推奨対応 | OSと言語が異なる組合せを追加 |
| 実装難易度 | 低 |
| 未検証事項 | 12時間表記と日付境界 |

### 21-07 数値の区切り・サイズ単位

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 数値の区切り・サイズ単位 |
| WPF版の仕様 | 一覧はKBとフォルダー表示 |
| Rust版の仕様 | ユーザーの桁区切りに従いKBへ切上げ |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 日本語小容量と桁区切り単体は確認。言語ごとのステータス合計の単位と小数未確認 |
| 再現手順 | 2行を選択し列と合計を比べる |
| 重要度 | P3 |
| WPF版の根拠 | ExplorerPage.xaml:112 StatusSelectionText、画面w-before-f5 |
| Rust版の根拠 | entries.rs:434 display_size、language.rs:119 selected_count |
| テストの根拠 | entries::tests::digit_groups_follow_locale_pattern（成功） ／ before-f5 / after-f5 |
| 推奨対応 | サイズ欄と合計を別々に比較 |
| 実装難易度 | 低 |
| 未検証事項 | 欧州式小数・インド式区切り |

### 21-08 翻訳による設定・ダイアログの切れ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 翻訳による設定・ダイアログの切れ |
| WPF版の仕様 | 独立窓内にスクロール |
| Rust版の仕様 | 本体内のモーダルに再配置 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 日・独の全般で長文折返しを確認。残る6言語と小さい窓は未判定 |
| 再現手順 | 各言語の隔離設定で小窓を起動 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml:77 TitleBar、画面w-general |
| Rust版の根拠 | view/preferences.rs:23 placement、161 show |
| テストの根拠 | de / de-general、general |
| 推奨対応 | 全8言語の小窓画像を照合 |
| 実装難易度 | 中 |
| 未検証事項 | 高DPIと長文 |

## 22 UI Automation・操作支援

### 22-01 一覧のAutomationId・Name

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 一覧のAutomationId・Name |
| WPF版の仕様 | FastDataGridTrial、行はパス由来の識別子と子テキスト |
| Rust版の仕様 | ファイル名を持つリスト項目。実測ツリーに同等の安定IDなし |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 名前では到達できるが従来ID指定に互換性なし |
| 再現手順 | UIAでSample2.txtを探索 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:292 SetAutomationId |
| Rust版の根拠 | view.rs:2334 row |
| テストの根拠 | main |
| 推奨対応 | 安定IDか代替の操作契約を提供 |
| 実装難易度 | 高 |
| 未検証事項 | ファイル名重複、非表示行 |

### 22-02 ControlType・Grid・Table

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ControlType・Grid・Table |
| WPF版の仕様 | データグリッドと列ヘッダーを公開 |
| Rust版の仕様 | リスト項目と見出しボタンを公開 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 行列単位で探索するWPF向け自動化を流用できない |
| 再現手順 | 同一9項目でUIAツリーを比較 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:292 FastDataGridTrial |
| Rust版の根拠 | view.rs:1972、2334 row |
| テストの根拠 | main |
| 推奨対応 | 表の階層と列の値を公開 |
| 実装難易度 | 高 |
| 未検証事項 | 両実装の全パターン有無 |

### 22-03 SelectionとSelectionItem

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | SelectionとSelectionItem |
| WPF版の仕様 | 選択可能行として公開 |
| Rust版の仕様 | selectedで行状態を付与 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | Shift選択は画面で可。UIAの複数選択取得・設定は未検証 |
| 再現手順 | 2行選択後にUIAで再照会 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:292 FastDataGridTrial |
| Rust版の根拠 | view.rs:2334 row |
| テストの根拠 | before-f5 / after-f5 |
| 推奨対応 | 外部クライアントの選択再現をテスト |
| 実装難易度 | 中 |
| 未検証事項 | 状態変化イベント |

### 22-04 ボタンの名前と操作可能性

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ボタンの名前と操作可能性 |
| WPF版の仕様 | NavigationToggleButtonで識別 |
| Rust版の仕様 | ナビゲーションペインという名前のボタン |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認＋実機・実環境確認（ローカル） |
| 差分内容 | 双方でUIA要素指定による展開を実測。Invoke直接呼出とは区別 |
| 再現手順 | 要素番号指定で展開し再収納 |
| 重要度 | — |
| WPF版の根拠 | MainWindow.xaml.cs:118 RootNavigation、実測NavigationToggleButton |
| Rust版の根拠 | view/sidebar.rs:158 button、view.rs:259 widget_info |
| テストの根拠 | view::sidebar::sidebar_keyboard_operates_only_the_focused_navigation_control（成功） ／ UIA指定の開閉 |
| 推奨対応 | 名前指定を維持 |
| 実装難易度 | 低 |
| 未検証事項 | Invoke直接は別試験 |

### 22-05 Tab順とキーボードフォーカス

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Tab順とキーボードフォーカス |
| WPF版の仕様 | 標準のフォーカス要素とグリッドの主行 |
| Rust版の仕様 | 自前の領域間処理とeguiフォーカス |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認 |
| 差分内容 | 選択中の行に対してF2とShiftを実測したが全Tab順は未確認 |
| 再現手順 | TabとShift＋Tabで巡回 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml:886 FileListFilter、ExplorerPage.FastDataGrid.cs:292 |
| Rust版の根拠 | view/sidebar.rs:149 focus、view/rename.rs:67 prepare |
| テストの根拠 | view::sidebar::sidebar_keyboard_operates_only_the_focused_navigation_control（成功） ／ rename / shift-end |
| 推奨対応 | 全画面の往復順を自動化 |
| 実装難易度 | 中 |
| 未検証事項 | 逆順とダイアログ越境 |

### 22-06 ScrollとVirtualizedItem

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ScrollとVirtualizedItem |
| WPF版の仕様 | 分割時スクロールバーがUIAに現れる |
| Rust版の仕様 | バーは現れるが可視行を都度生成 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 画面外の行をRealizeできるか不明 |
| 再現手順 | 長い一覧の外部検索 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.cs:292 FastDataGridTrial |
| Rust版の根拠 | view/scroll.rs:162 paint_thumb、view.rs:2298 row |
| テストの根拠 | split |
| 推奨対応 | 先頭と最終行を外部から参照 |
| 実装難易度 | 高 |
| 未検証事項 | オフスクリーン項目 |

### 22-07 ToggleとExpandCollapse

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ToggleとExpandCollapse |
| WPF版の仕様 | 設定スイッチはボタン、グループやリストも公開 |
| Rust版の仕様 | 設定でcheckbox、radio button、見出しボタンを公開 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 役割の差あり。プログラムからの開閉パターン未確認 |
| 再現手順 | 設定の全般で役割照会 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:118 RootNavigation、画面w-general |
| Rust版の根拠 | view/preferences.rs:161 show、view/sidebar.rs:322 group_row |
| テストの根拠 | general |
| 推奨対応 | 開閉・有効状態の取得を検証 |
| 実装難易度 | 中 |
| 未検証事項 | UIAパターン |

### 22-08 ValueとIMEの露出

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ValueとIMEの露出 |
| WPF版の仕様 | 標準テキスト編集欄 |
| Rust版の仕様 | F2中は1行がtext fieldに変化 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 編集欄が現れることを確認。06系のIME入力試験はUIAのValue取得を検証しない |
| 再現手順 | F2で入力欄の役割を再照会 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.FastDataGrid.Rename.cs:203、画面w-rename |
| Rust版の根拠 | view/rename.rs:13 dismiss_inline_edit、67 prepare |
| テストの根拠 | rename / shift-end |
| 推奨対応 | 実IMEと読み上げソフトで確認 |
| 実装難易度 | 中 |
| 未検証事項 | 変換候補とUIA Value |

### 22-09 UIAイベント・スクリーンリーダー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | UIAイベント・スクリーンリーダー |
| WPF版の仕様 | ネイティブのコントロール階層 |
| Rust版の仕様 | AccessKit経由、モーダル表示直後に背面がツリーに残る例あり |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 単一取得の遅れと焦点漏れを切り分けられず |
| 再現手順 | 分割からタグ管理を開き再照会 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPage.xaml:112 StatusSelectionText |
| Rust版の根拠 | view.rs:2334 row、view/preferences.rs:161 show |
| テストの根拠 | tags / r-shared-tags |
| 推奨対応 | 読み上げ順と更新イベントを追跡 |
| 実装難易度 | 高 |
| 未検証事項 | Narrator・イベント購読 |

### 22-10 ハイコントラスト

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ハイコントラスト |
| WPF版の仕様 | WPF UIと独自テーマ併用 |
| Rust版の仕様 | 独自パレットとegui |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 通常のダーク表示で代用できない |
| 再現手順 | OSの高コントラスト専用試験機 |
| 重要度 | P2 |
| WPF版の根拠 | MainWindow.xaml.cs:211 SystemThemeWatcher |
| Rust版の根拠 | view.rs:163 themed、196 apply_theme |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 強制色用の別プロファイルで試す |
| 実装難易度 | 中 |
| 未検証事項 | 強制色と文字倍率 |

## 23 設定・セッション・DB

### 23-01 ローカル共有先と隔離指定

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | ローカル共有先と隔離指定 |
| WPF版の仕様 | LocalApplicationDataのFastExplorer、絶対パスの環境変数で上書き可 |
| Rust版の仕様 | LOCALAPPDATAのFastExplorer、補助ファイルのみFastExplorer.Rust、明示指定時は同じルート |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 既知フォルダーと環境変数が違う環境では一致しない可能性 |
| 再現手順 | 専用環境で両版の解決先を比較 |
| 重要度 | P2 |
| WPF版の根拠 | SharedPersistence.cs:12 DirectoryPath |
| Rust版の根拠 | interop/mod.rs:23 directory、settings.rs:86 Store::start |
| テストの根拠 | interop::tests::peer（成功） ／ session-1～3.json ／ 終了と再起動 |
| 推奨対応 | 実際の解決先を診断表示 |
| 実装難易度 | 低 |
| 未検証事項 | 既知フォルダーのリダイレクト |

### 23-02 StoreとMSIXでの保存先

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | StoreとMSIXでの保存先 |
| WPF版の仕様 | 既存パッケージのWPFフル信頼プロセス |
| Rust版の仕様 | 共通論理パスを要求、既存パッケージのエントリなし |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 未パッケージの試験からMSIXの物理ファイル一致は判断不可 |
| 再現手順 | 同一MSIXに両方を登録した試験機で双方向に更新 |
| 重要度 | P1 |
| WPF版の根拠 | Package.appxmanifest:24 Application、SharedPersistence.cs:12 DirectoryPath |
| Rust版の根拠 | interop/mod.rs:23 directory、settings.rs:86 Store::start |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 同一パッケージIDの隔離環境でファイルIDとWALを突合 |
| 実装難易度 | 高 |
| 未検証事項 | 実配布パッケージと更新 |

### 23-03 共有設定JSONと未知キー保持

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 共有設定JSONと未知キー保持 |
| WPF版の仕様 | 再読込後に変更したプロパティを合成 |
| Rust版の仕様 | PascalCaseの既知項目を差分更新し未知ノードを残す |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 未知のネスト、巨大整数、コメントを含む入力で値を保持 |
| 再現手順 | 未知オブジェクトを混ぜてスワイプだけ変更 |
| 重要度 | — |
| WPF版の根拠 | SharedPersistence.cs:119 Overlay、158 Save |
| Rust版の根拠 | interop/mod.rs:107 save_preferences、interop/file.rs:258 update |
| テストの根拠 | interop::tests::legacy_and_unknown_json_survive（成功） ／ session-1～3.json、interop::tests::peer（別プロセス） ／ 終了と再起動 |
| 推奨対応 | 値保持のテストを維持 |
| 実装難易度 | — |
| 未検証事項 | 元の空白・コメント表現は対象外 |

### 23-04 お気に入りJSONの編集

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | お気に入りJSONの編集 |
| WPF版の仕様 | IdまたはPathでマージし読込時に重複修復 |
| Rust版の仕様 | Pathで更新し既存Idと未知フィールドを保持、改名時にNameResourceKey除去 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認 |
| 差分内容 | 重複するId・パスの修復条件が異なる |
| 再現手順 | 同一パスに異なるIdを持つ合成配列で改名 |
| 重要度 | P2 |
| WPF版の根拠 | FavoriteService.cs:252 RestoreFavorites、SharedPersistence.cs:210 SaveFavorites |
| Rust版の根拠 | interop/mod.rs:168 library、200 save_library |
| テストの根拠 | interop::tests::virtual_favorites_keep_literal_keys_across_pin_rename_and_remove（成功） ／ interop::tests::peer（別プロセス） |
| 推奨対応 | 同一パスとId重複の扱いを統一 |
| 実装難易度 | 中 |
| 未検証事項 | 同じお気に入りへの並行改名 |

### 23-05 既存お気に入りの初期化抑止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 既存お気に入りの初期化抑止 |
| WPF版の仕様 | 既存配列が空でも既定値を再注入しない |
| Rust版の仕様 | 新規プロファイルを判定し競合した空配列も保護 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 空の利用者リストを維持 |
| 再現手順 | 空配列を先に保存して初回登録を実行 |
| 重要度 | — |
| WPF版の根拠 | FavoriteService.cs:252 RestoreFavorites |
| Rust版の根拠 | interop/initial_favorites.rs:21 new_profile、41 initial_favorites |
| テストの根拠 | interop::initial_favorites::tests::never_seed_a_migrated_profile_or_replace_a_concurrent_empty_list（成功） |
| 推奨対応 | 初回競合テストを維持 |
| 実装難易度 | — |
| 未検証事項 | 実ドライブ列挙 |

### 23-06 列表示順と専用列

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列表示順と専用列 |
| WPF版の仕様 | DetailsColumnsを9定義へ正規化しWidthも読込 |
| Rust版の仕様 | 6 IDの順と表示を共有、WPF専用列の番号は予約、Createdは独自 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | JSONのWidth単独値や特殊列の表示設定を反映しない |
| 再現手順 | DBなしでJSONのName.Widthだけ変更 |
| 重要度 | P2 |
| WPF版の根拠 | DetailsColumnSetting.cs:16 Normalize |
| Rust版の根拠 | columns/shared.rs:7 id、24 apply_shared、63 save_layout |
| テストの根拠 | columns::tests::shared_cloud_setting_survives_edits_outside_one_drive（成功） |
| 推奨対応 | 旧JSONの列幅と特殊列を検証 |
| 実装難易度 | 中 |
| 未検証事項 | WPF旧幅の復元 |

### 23-07 フォルダー別列幅DB

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー別列幅DB |
| WPF版の仕様 | パスと列IDをキーに実数を保存、閲覧時にもaccessed更新 |
| Rust版の仕様 | 共通DBから起動時に最大9万行、幅を丸め下限補正、更新時に時刻記録 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 頻用フォルダーの保持順と小数幅に差 |
| 再現手順 | 小数の幅を読み頻用フォルダーを閲覧後DB照合 |
| 重要度 | P2 |
| WPF版の根拠 | FolderColumnWidthStore.cs:51 FlushAsync、102 ReadAsync |
| Rust版の根拠 | columns/shared.rs:128 widths、150 save_width |
| テストの根拠 | interop::tests::peer（成功） |
| 推奨対応 | 両版の参照時刻と保持上限を照合 |
| 実装難易度 | 中 |
| 未検証事項 | 上限超えと同時編集 |

### 23-08 列幅DBの読込失敗

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 列幅DBの読込失敗 |
| WPF版の仕様 | 例外をTraceへ出し、保存失敗は再投入 |
| Rust版の仕様 | 読込側は成功した非空結果だけ採用、失敗理由を破棄 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 破損・ロック時に以前の幅が復元されない理由が分からない |
| 再現手順 | 合成の壊れた幅DBで起動し警告を確認 |
| 重要度 | P2 |
| WPF版の根拠 | FolderColumnWidthStore.cs:88 FlushAsync、133 ReadAsync |
| Rust版の根拠 | settings.rs:152 Store::start、columns/shared.rs:119 open |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 復元警告に幅DBの失敗を含める |
| 実装難易度 | 低 |
| 未検証事項 | 長時間ロック |

### 23-09 タグSQLiteスキーマと未来版拒否

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タグSQLiteスキーマと未来版拒否 |
| WPF版の仕様 | metaのschema_versionは1、将来版を初期化しない |
| Rust版の仕様 | バージョン1を検証してから変更、未来版拒否 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認 |
| 差分内容 | 未知版へ定義を追加しない |
| 再現手順 | 合成DBで版99に変更後に付与 |
| 重要度 | — |
| WPF版の根拠 | DbInitializer.cs:40 EnsureDatabaseAsync |
| Rust版の根拠 | tags/sqlite.rs:31 version、325 save |
| テストの根拠 | interop::tests::unsupported_db_and_system_tags_are_protected（成功） ／ interop::tests::peer（別プロセス） |
| 推奨対応 | 将来版拒否の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 未来版を読むWPFの通常経路 |

### 23-10 SQLite同時書込と待機時間

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | SQLite同時書込と待機時間 |
| WPF版の仕様 | タグサービスの既定タイムアウト30秒、幅は2秒 |
| Rust版の仕様 | タグも幅も2秒、書込はImmediateで再読込 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認 |
| 差分内容 | 長めの競合で先にエラー化。移動後のタグ更新失敗が残り得る |
| 再現手順 | 分離DBを2秒超ロックし移動後のタグ更新を観察 |
| 重要度 | P1 |
| WPF版の根拠 | TagDatabaseService.cs:12 TagDatabaseService、FolderColumnWidthStore.cs:143 Open |
| Rust版の根拠 | tags/sqlite.rs:12 open、325 save、columns/shared.rs:119 open |
| テストの根拠 | interop::tests::peer（成功） ／ interop::tests::peer（別プロセス） |
| 推奨対応 | 移動済み操作と未完了DB更新を記録し再試行 |
| 実装難易度 | 高 |
| 未検証事項 | 同時実行中の実ファイル操作 |

### 23-11 フォルダー履歴と旧配列

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | フォルダー履歴と旧配列 |
| WPF版の仕様 | アクセス数と最終UTC時刻で順位、既存値へ差分加算 |
| Rust版の仕様 | ロック内の最新値で集計し旧配列からの順も維持 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 再読込前の古い窓からも加算 |
| 再現手順 | 2窓から異なる順に同フォルダーへ訪問 |
| 重要度 | — |
| WPF版の根拠 | SharedPersistence.cs:187 Save、ExplorerViewModel.cs:1908 RestoreQuickAccessRecentFoldersFromSettings |
| Rust版の根拠 | interop/quick_access.rs:116 ranked、144 record |
| テストの根拠 | interop::tests::quick_access::usage_order_is_stable_and_the_latest_window_wins_before_incrementing（成功） |
| 推奨対応 | 順序と上限試験を維持 |
| 実装難易度 | — |
| 未検証事項 | 同時消去と再訪問 |

### 23-12 タブ・グループ・ロックの標準往復

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | タブ・グループ・ロックの標準往復 |
| WPF版の仕様 | 位置、所属、選択、ロックを平行配列で保存 |
| Rust版の仕様 | 元の添字と文字列IDを照合し拡張データ付きで書戻し |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認＋実画面確認 |
| 差分内容 | 通常の平行配列とグループ拡張を維持 |
| 再現手順 | 所属とロックを混在させて保存し再読込 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1019 SaveTabSession、1815 RestorePaneTabs |
| Rust版の根拠 | interop/tabs.rs:142 pane、342 write_pane |
| テストの根拠 | interop::tests::restore::bom_and_mixed_types_survive_round_trip（成功） ／ session-1～3.json、interop::tests::peer（別プロセス） ／ 終了と再起動、return |
| 推奨対応 | グループ移動時にも拡張欄の検査を追加 |
| 実装難易度 | — |
| 未検証事項 | グループ削除後のID再対応 |

### 23-13 孤立したグループID

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 孤立したグループID |
| WPF版の仕様 | 未登録の所属だけ解除して復元 |
| Rust版の仕様 | 他タブの復元を続け、警告後にその窓のセッション保存を停止 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 全滅は防ぐが後続の正常な変更も保存できない |
| 再現手順 | 1件だけ未登録の所属IDを入れ別タブを追加し終了 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1875 RestoreRemainingTabs |
| Rust版の根拠 | interop/tabs.rs:188 pane、settings.rs:126 Store::start |
| テストの根拠 | interop::tests::restore::orphan_group_keeps_both_panes_and_protects_source（成功） |
| 推奨対応 | 元データを保全し修復版への明示保存を用意 |
| 実装難易度 | 中 |
| 未検証事項 | 実画面での復旧方法 |

### 23-14 分割解除状態での非表示右ペインの読込み

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 分割解除状態での非表示右ペインの読込み |
| WPF版の仕様 | 左右別配列、表示方向は共通、結合後も右を保持 |
| Rust版の仕様 | 起動時に非表示の右側も読込み、縦横とナビ設定を適用 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 非表示の右タブを保持して読める。異常系では書込みを止め元の配列を保護。切替直後の非同期は09-12 |
| 再現手順 | 右タブを含む分割無効のJSONを読み、非表示右の配列と異常時の保存拒否を検査 |
| 重要度 | — |
| WPF版の根拠 | ExplorerPageViewModel.cs:1762 RestoreTabs |
| Rust版の根拠 | interop/tabs.rs:247 restore、392 save |
| テストの根拠 | interop::tests::restore::unsupported_path_does_not_shift_metadata_or_discard_hidden_right（成功） |
| 推奨対応 | 表示状態と非表示右の回帰維持 |
| 実装難易度 | — |
| 未検証事項 | 正常な非表示右の再保存から再分割までの実画面 |

### 23-15 未対応の仮想パス

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 未対応の仮想パス |
| WPF版の仕様 | 文字列パスからタブ復元を試行 |
| Rust版の仕様 | 未知の仮想パスを除き元添字を保持、部分保存を禁止 |
| 対応状況 | 部分対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 未対応項目がある窓では他タブ変更も永続化しない |
| 再現手順 | 中間タブにunknown:privateを挿入し選択位置を確認 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:1838 CreateAndRestoreTab |
| Rust版の根拠 | interop/tabs.rs:174 pane、interop/mod.rs:149 save_session |
| テストの根拠 | interop::tests::restore::unsupported_path_does_not_shift_metadata_or_discard_hidden_right（成功） |
| 推奨対応 | 非対応の元ノード保持と選択的救済 |
| 実装難易度 | 中 |
| 未検証事項 | 未知プロバイダー実機 |

### 23-16 破損設定とお気に入りの保護

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 破損設定とお気に入りの保護 |
| WPF版の仕様 | 構文エラーなら退避後に既定へ、退避失敗時は保護 |
| Rust版の仕様 | 不正ルートや構文エラーで対象ファイルの上書きを拒否 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 原本は残るが修復するまで設定を保存できない |
| 再現手順 | 2ファイルの片方を構文エラーにして保存を試す |
| 重要度 | P2 |
| WPF版の根拠 | WindowSettingsService.cs:330 LoadSettings、385 BackupCorruptedSettingsFile |
| Rust版の根拠 | interop/file.rs:235 read、interop/mod.rs:89 path |
| テストの根拠 | interop::tests::restore::syntax_errors_keep_line_numbers_and_block_writes_independently（成功） |
| 推奨対応 | バックアップ作成と復旧手順を表示 |
| 実装難易度 | 中 |
| 未検証事項 | アクセス権拒否後の復旧 |

### 23-17 UTF-8とUTF-16 BOM

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | UTF-8とUTF-16 BOM |
| WPF版の仕様 | StreamReaderでBOM検出、更新時UTF-8 |
| Rust版の仕様 | UTF-8とBOM付きUTF-16両順を読込みUTF-8で書戻す |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 日本語と絵文字の値を保持 |
| 再現手順 | UTF-16LEとBEで保存し読込・更新 |
| 重要度 | — |
| WPF版の根拠 | SharedPersistence.cs:72 ReadUnderGate、92 Update |
| Rust版の根拠 | interop/file.rs:207 decode、258 update |
| テストの根拠 | interop::tests::restore::bom_and_mixed_types_survive_round_trip（成功） |
| 推奨対応 | 両バイト順の試験を維持 |
| 実装難易度 | — |
| 未検証事項 | BOMなしUTF-16は対象外 |

### 23-18 多重起動時のセッション上書き防止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 多重起動時のセッション上書き防止 |
| WPF版の仕様 | 窓配置とタブを別集合で比較して保護 |
| Rust版の仕様 | 配置・タブ・表示方向・ナビを一括比較し変更済みなら全体を拒否 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 別窓の配置変更だけでも今回のタブが保存されず、終了経路は標準エラー出力のみ |
| 再現手順 | 同じ初期状態から窓Aの幅だけ変更し保存、窓Bでタブ追加後終了 |
| 重要度 | P1 |
| WPF版の根拠 | SharedPersistence.cs:158 Save |
| Rust版の根拠 | interop/tabs.rs:16 snapshot、interop/mod.rs:149 save_session、settings.rs:235 Store::start |
| テストの根拠 | interop::tests::stale_session_does_not_overwrite_split_or_unknown_fields（成功） |
| 推奨対応 | 配置とタブを分離し保存競合を終了前に通知 |
| 実装難易度 | 中 |
| 未検証事項 | 実二窓での利用者通知 |

### 23-19 旧Rustタグファイルの取り込み

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 旧Rustタグファイルの取り込み |
| WPF版の仕様 | 共通DBを使用 |
| Rust版の仕様 | 旧tags-v1.txtをmetaの印で一度だけ取り込む |
| 対応状況 | Rust版独自 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 既存名の定義を再利用し割当を追加 |
| 再現手順 | 旧ファイルと既存DBを同居させ二度読込 |
| 重要度 | — |
| WPF版の根拠 | DbInitializer.cs:12 GetDbPath |
| Rust版の根拠 | tags/sqlite.rs:259 Database::read |
| テストの根拠 | interop::tests::legacy_tags_import_once_without_replacing_existing_keys（成功） |
| 推奨対応 | 移行前に旧ファイルの有無も記録 |
| 実装難易度 | — |
| 未検証事項 | 非ASCIIの大文字小文字同名 |

## 24 起動・常駐・終了

### 24-01 通常起動と初期表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 通常起動と初期表示 |
| WPF版の仕様 | 設定とフォルダー先読み後に主窓を表示 |
| Rust版の仕様 | 設定受信と列挙を並行し初期描画後に公開 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 復元時の実デスクトップ試験は通常除外 |
| 再現手順 | 保存あり・なしで通常起動 |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:147 PrepareLaunch、228 OnStartup |
| Rust版の根拠 | main.rs:46 main、desktop/launch.rs:93 reveal |
| テストの根拠 | restored_window_appears_after_first_layout（除外） |
| 推奨対応 | 通常・最大化の初回表示を記録 |
| 実装難易度 | 低 |
| 未検証事項 | 初回ちらつき |

### 24-02 通常のフォルダー指定起動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 通常のフォルダー指定起動 |
| WPF版の仕様 | 通常セッションの復元後に対象が実在すれば選択タブへ移動 |
| Rust版の仕様 | 常駐への転送がない場合、指定先だけを開き通常セッション読書き対象外 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 既存タブが同じ窓に現れず、この窓の追加タブは終了時に復元対象外 |
| 再現手順 | 3タブ保存後に別フォルダーを指定し2枚目を追加して終了 |
| 重要度 | P1 |
| WPF版の根拠 | ExplorerPageViewModel.cs:730 InitializeNormalModeAsync、653 NavigateToStartupPathIfExistsAsync |
| Rust版の根拠 | app.rs:1571 create、2024 update、1730 poll_settings |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 起動モードと保存対象を明示して比較試験 |
| 実装難易度 | 中 |
| 未検証事項 | 常駐時の転送との差 |

### 24-03 明示起動プロトコル

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 明示起動プロトコル |
| WPF版の仕様 | WPFと32桁ID、Open／NewWindow、任意の絶対パスを検証 |
| Rust版の仕様 | Rustを対象に同じ形式を検証、異常時コード2 |
| 対応状況 | 完全対応 |
| 検証レベル | ソースコード確認＋単体テスト確認＋実画面確認＋実機・実環境確認（ローカル） |
| 差分内容 | 他実装や相対指定を拒否 |
| 再現手順 | --fast-launch-v1で異なる実装・相対パス・正常引数を比較 |
| 重要度 | — |
| WPF版の根拠 | Program.cs:12 Main |
| Rust版の根拠 | interop/resident.rs:94 parse、main.rs:76 main |
| テストの根拠 | interop::tests::launch_request_rejects_another_implementation_or_relative_path（成功） ／ main |
| 推奨対応 | 既存テスト維持 |
| 実装難易度 | — |
| 未検証事項 | 実ランチャー配線 |

### 24-04 単一タブと表示位置の起動引数

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 単一タブと表示位置の起動引数 |
| WPF版の仕様 | --single-tab と --position を解釈 |
| Rust版の仕様 | 専用の転送引数と標準入力でタブを受信 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | WPF固有引数をそのまま渡すと先頭をパスとして扱う |
| 再現手順 | WPFの単一タブ起動引数を両版に指定 |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:180 PrepareLaunch |
| Rust版の根拠 | main.rs:60 main、window_transfer.rs:79 position |
| テストの根拠 | window_transfer::tests::detached_tab_uses_signed_screen_coordinates（成功） |
| 推奨対応 | 公開引数と内部引数の対応を文書化 |
| 実装難易度 | 低 |
| 未検証事項 | 既存ショートカットからの起動 |

### 24-05 表示中の多重起動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 表示中の多重起動 |
| WPF版の仕様 | 通常窓を制限せず明示NewWindowは転送を回避 |
| Rust版の仕様 | 同じく非表示窓だけが再表示対象 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 表示中・常駐中の複数実窓を使う統合試験は通常除外 |
| 再現手順 | 表示したまま通常起動し別窓を閉じる |
| 重要度 | P2 |
| WPF版の根拠 | Program.cs:33 Main、ResidentActivation.cs:35 TryForwardAsync |
| Rust版の根拠 | main.rs:92 main、desktop/tray.rs:26 restore_existing |
| テストの根拠 | only_hidden_owner_yields_to_wpf（除外） |
| 推奨対応 | 両実装と表示中の窓を同時に検査 |
| 実装難易度 | 中 |
| 未検証事項 | 実プロセスでの順序 |

### 24-06 常駐からの高速再表示

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 常駐からの高速再表示 |
| WPF版の仕様 | 常駐時に窓を保持し要求に応じて復帰 |
| Rust版の仕様 | オン時に閉じると窓を隠し監視を止め復帰を待つ |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 既定オフ。維持した選択やタブとメモリ使用の評価を別途要する |
| 再現手順 | 常駐オンで閉じ再度起動 |
| 重要度 | P3 |
| WPF版の根拠 | ResidentWindowService.cs:69 TryHide、113 Restore |
| Rust版の根拠 | desktop.rs:750 ui、768 output_hook、desktop/tray.rs:242 show |
| テストの根拠 | close_restore_and_exit（除外） |
| 推奨対応 | 速度だけを理由に必須化せず任意機能に維持 |
| 実装難易度 | 低 |
| 未検証事項 | 実再表示の選択保持 |

### 24-07 通知領域のアイコン

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 通知領域のアイコン |
| WPF版の仕様 | 窓識別用バッジ付きアイコン |
| Rust版の仕様 | DPIに応じた中央寄せの青フォルダーを読み込む |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認＋ネイティブ試験 |
| 差分内容 | 生成画像の位置・サイズに試験あり。WPFのバッジとは違う |
| 再現手順 | 複数倍率で通知領域を並べて目視 |
| 重要度 | P2 |
| WPF版の根拠 | WpfUiResidentTray.cs:116 CreateBadgedIcon |
| Rust版の根拠 | desktop/tray/icon.rs:21 load、desktop/tray.rs:120 register |
| テストの根拠 | desktop::tray::icon::tests::notification_uses_centered_blue_folder_at_each_dpi（成功） ／ repeated_icon_loads_release_user_and_gdi_handles（成功） |
| 推奨対応 | 実トレイで100～200%を再検査 |
| 実装難易度 | 低 |
| 未検証事項 | Shell表示時の縮小と位置 |

### 24-08 トレイメニューとプレビュー

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | トレイメニューとプレビュー |
| WPF版の仕様 | 窓の縮小画像、現在地・件数、開く、終了 |
| Rust版の仕様 | キャプチャした縮小画像、アクティブ位置と分割件数、開く、終了 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 構成と集計の試験あり、実メニュー操作は要確認 |
| 再現手順 | 分割で右を選んで隠し右クリック |
| 重要度 | P2 |
| WPF版の根拠 | WpfUiResidentTray.cs:35 WpfUiResidentTray、90 RefreshPreview |
| Rust版の根拠 | desktop/tray.rs:202 menu、desktop/tray/preview.rs:30 Summary::new |
| テストの根拠 | desktop::tray::preview::summary_uses_the_active_location_and_split_tab_count（成功） |
| 推奨対応 | 実デスクトップで確認 |
| 実装難易度 | 低 |
| 未検証事項 | 実際の縮小表示 |

### 24-09 トレイからの完全終了

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | トレイからの完全終了 |
| WPF版の仕様 | 退出準備後に閉じ、登録とリソースを解放 |
| Rust版の仕様 | EXITからWM_CLOSE、保存スレッドをjoin |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認 |
| 差分内容 | プロセス終了とハンドル解放は実デスクトップで要確認 |
| 再現手順 | トレイの終了後に独立起動 |
| 重要度 | P1 |
| WPF版の根拠 | ResidentWindowService.cs:146 RequestExit、App.xaml.cs:1218 OnExit |
| Rust版の根拠 | desktop/tray.rs:330 callback、settings.rs:304 drop |
| テストの根拠 | close_restore_and_exit（除外） |
| 推奨対応 | 実行後に残存窓・待機枠・ファイルハンドルを検査 |
| 実装難易度 | 中 |
| 未検証事項 | 更新中やバッチ処理中の終了 |

### 24-10 Explorer再起動後のトレイ復旧

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Explorer再起動後のトレイ復旧 |
| WPF版の仕様 | TaskbarCreatedで再登録し失敗時に復帰または終了 |
| Rust版の仕様 | 再登録要求を集約しタイマーで最大6回再試行 |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | DPI変更時にも再登録する |
| 再現手順 | 仮想機で常駐中にExplorerを再起動 |
| 重要度 | P3 |
| WPF版の根拠 | ResidentWindowService.cs:162 WindowMessage |
| Rust版の根拠 | desktop/tray.rs:283 callback |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 隔離VMで再登録試験 |
| 実装難易度 | 低 |
| 未検証事項 | Shell再起動実験 |

### 24-11 Windowsサインイン時起動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Windowsサインイン時起動 |
| WPF版の仕様 | MSIXのStartupTaskにWPFを指定し事前起動 |
| Rust版の仕様 | OS登録・設定UI・非表示の起動経路なし |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 廃止候補。現行設定を引き継ぐとWPFだけが起動する構成 |
| 再現手順 | 試験用パッケージでStartupTaskの所有者を確認 |
| 重要度 | P3 |
| WPF版の根拠 | Package.appxmanifest:30 StartupTask、SignInStartup.cs:20 SyncAsync |
| Rust版の根拠 | main.rs:46 main、view/preferences.rs:433 render_section |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 既存登録の解除・維持方針を決定 |
| 実装難易度 | 中 |
| 未検証事項 | 実MSIXでのサインイン |

### 24-12 常駐への起動要求の通信

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 常駐への起動要求の通信 |
| WPF版の仕様 | CurrentUserOnlyの名前付きパイプでUTF-8を送信 |
| Rust版の仕様 | 共有メモリと専用メッセージ、350msで応答を待つ |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 実装ごとに再表示し、両実装間は待機枠の交代だけ |
| 再現手順 | 常駐へフォルダー付きで再起動する |
| 重要度 | P2 |
| WPF版の根拠 | ResidentActivation.cs:35 TryForwardAsync、80 ListenAsync |
| Rust版の根拠 | desktop/tray.rs:26 restore_existing、desktop/tray/request.rs:81 accept |
| テストの根拠 | close_restore_and_exit（除外） |
| 推奨対応 | 高負荷・応答停止時の二重表示を検証 |
| 実装難易度 | 中 |
| 未検証事項 | 遅延時の実プロセス |

### 24-13 待機プロセスの重複防止

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 待機プロセスの重複防止 |
| WPF版の仕様 | Local名前空間のSIDと設定パスで排他、相手の待機終了を依頼 |
| Rust版の仕様 | 同じスコープで待機時だけ排他、描画完了後にWPFの終了を依頼 |
| 対応状況 | 未確認 |
| 検証レベル | ソースコード確認＋単体テスト確認＋統合テスト確認 |
| 差分内容 | 専用プロセスによる双方向claim・deny・ready成功。同一パッケージでの待機交代は未確認 |
| 再現手順 | WPFとRustをそれぞれ先行待機にして相手を起動 |
| 重要度 | P1 |
| WPF版の根拠 | StandbyLease.cs:12 Scope、27 Claim、38 Ready |
| Rust版の根拠 | interop/resident.rs:22 scope、55 claim、78 ready |
| テストの根拠 | interop::tests::peer（成功） ／ interop::tests::peer（別プロセス） |
| 推奨対応 | 両方向の待機交代と可視窓保護を検証 |
| 実装難易度 | 中 |
| 未検証事項 | 同一MSIX下での実窓 |

### 24-14 Windowsサインアウト・シャットダウン

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Windowsサインアウト・シャットダウン |
| WPF版の仕様 | 終了確定時のみ常駐解除し通常終了へ |
| Rust版の仕様 | 照会時に保存要求、取消し時に常駐可能な状態へ戻す |
| 対応状況 | 環境依存 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | メッセージ遷移の試験のみでは実終了までの保存を保証できない |
| 再現手順 | 保存直前にサインアウトを要求し取消と確定を別試行 |
| 重要度 | P1 |
| WPF版の根拠 | ResidentWindowService.cs:162 WindowMessage |
| Rust版の根拠 | view/title.rs:105 session_message、desktop.rs:534 ui |
| テストの根拠 | view::title::windows_session_end_stops_tray_restore_until_cancellation（成功） |
| 推奨対応 | 隔離VMで取消・確定・再起動後の状態を確認 |
| 実装難易度 | 中 |
| 未検証事項 | 実OSの終了タイムアウト |

### 24-15 Store更新後の窓ごとの再起動

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | Store更新後の窓ごとの再起動 |
| WPF版の仕様 | RegisterApplicationRestartと専用スナップショット、常駐状態を保持 |
| Rust版の仕様 | 言語再起動用の受渡しのみ、Store更新用の登録・復旧なし |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認 |
| 差分内容 | 複数窓を更新前の状態で再開する保証がない |
| 再現手順 | 試験パッケージで複数窓を開いたまま更新 |
| 重要度 | P1 |
| WPF版の根拠 | StoreRestartSession.cs:46 Register、49 Save、63 Read |
| Rust版の根拠 | window_transfer.rs:75 restart、main.rs:67 main |
| テストの根拠 | 直接対応試験を特定せず |
| 推奨対応 | 同梱時の再起動担当と各窓の復旧方法を決める |
| 実装難易度 | 高 |
| 未検証事項 | 実ストア更新 |

### 24-16 更新確認と通知・進捗

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 更新確認と通知・進捗 |
| WPF版の仕様 | 起動後と設定画面でStore照会、更新案内・インストール進捗 |
| Rust版の仕様 | バージョンと組込み履歴のみ |
| 対応状況 | 未対応 |
| 検証レベル | ソースコード確認＋実画面確認 |
| 差分内容 | 実画面の最新版の確認はWPFのみ。Rustに通知、進捗、失敗案内なし |
| 再現手順 | バージョン画面にある手動確認を比較 |
| 重要度 | P2 |
| WPF版の根拠 | App.xaml.cs:295 StartVisibleWork、StoreAutoUpdater.cs:123 ShowUpdateAvailableDialogAsync |
| Rust版の根拠 | view/preferences.rs:561 render_section、841 history |
| テストの根拠 | guide / changelog / about |
| 推奨対応 | Store側での更新かアプリ内案内か決定し二重通知を避ける |
| 実装難易度 | 中 |
| 未検証事項 | 更新あり・なし・失敗の実ストア |

### 24-17 表示言語変更時の再起動引継ぎ

| 項目 | 照合内容 |
| --- | --- |
| 機能名 | 表示言語変更時の再起動引継ぎ |
| WPF版の仕様 | 言語保存後に再起動を案内 |
| Rust版の仕様 | 新プロセスへのセッション受渡し成功を確認して元窓を閉じる |
| 対応状況 | 仕様差異 |
| 検証レベル | ソースコード確認＋単体テスト確認 |
| 差分内容 | 即時切替ではなく別窓で表示言語を更新 |
| 再現手順 | 言語変更後に再起動を選択 |
| 重要度 | P3 |
| WPF版の根拠 | SettingsViewModel.cs:921 OnSelectedLanguageChanged、2476 RestartApplication |
| Rust版の根拠 | view/preferences/restart.rs:41 restart、window_transfer.rs:75 restart |
| テストの根拠 | view::preferences::restart::tests::only_successful_handoff_allows_the_old_window_to_close（成功） |
| 推奨対応 | 失敗時の案内と引継ぎを維持 |
| 実装難易度 | 低 |
| 未検証事項 | 実プロセスでの起動失敗 |
