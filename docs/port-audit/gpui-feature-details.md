# 通常版とGPUI版の操作別比較

[集計・判定基準・実装差の一覧](gpui-feature-comparison.md) ・ [全行のCSVと関連テスト例](gpui-feature-comparison.csv)

通常版はegui。条件欄には通常版の動作または比較時に試す操作を記載した。要検証行の確認点は今後の試験条件。各行の「通常」「GPUI」は、共通処理を含むソースへのリンク。参照先は比較時点の行番号で示す。

[01 窓の操作](#group-01) ・ [02 ファイル一覧](#group-02) ・ [03 列とソート](#group-03) ・ [04 選択とマウス](#group-04) ・ [05 キーボード](#group-05) ・ [06 インライン改名](#group-06) ・ [07 ナビゲーション](#group-07) ・ [08 タブとグループ](#group-08) ・ [09 分割ペイン](#group-09) ・ [10 ファイル操作](#group-10) ・ [11 クリップボードとD&D](#group-11) ・ [12 右クリック](#group-12) ・ [13 圧縮・展開](#group-13) ・ [14 ホームとナビペイン](#group-14) ・ [15 ネットワーク](#group-15) ・ [16 OneDrive](#group-16) ・ [17 タグ](#group-17) ・ [18 検索](#group-18) ・ [19 設定画面](#group-19) ・ [20 テーマ・表示](#group-20) ・ [21 多言語](#group-21) ・ [22 UI Automation・操作支援](#group-22) ・ [23 設定・セッション・DB](#group-23) ・ [24 起動・常駐・終了](#group-24)

<a id="group-01"></a>

## 01 窓の操作

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-01-01"></a>01-01 | タイトルバーの基本構成 | 方式差 | 左に履歴操作、中央にコマンド欄、右に窓操作 | タイトル・履歴・コマンド欄あり。GPUIの識別表示を追加 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/view.rs#L183) |
| <a id="gp-01-02"></a>01-02 | 移動・ダブルクリック最大化 | 要検証 | コマンド欄横をダブルクリック | Windowsのドラッグ領域を指定。実際の往復とダブルクリックを照合 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/view.rs#L183) |
| <a id="gp-01-03"></a>01-03 | 最小化・最大化・復元ボタン | 対応 | 右上の各ボタンを使う | 最小化・最大化と復元・閉じるをOSの各領域に割当 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/view.rs#L183) |
| <a id="gp-01-04"></a>01-04 | 四辺と角のサイズ変更 | 要検証 | 各辺と角をドラッグ | 4辺と4隅で最小サイズ・高倍率時のつかみやすさを照合 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/mod.rs#L574) |
| <a id="gp-01-05"></a>01-05 | 最大化ボタンのSnap候補 | 要検証 | Snap有効な環境で最大化にマウスを置く | 最大化領域に静止してWindowsの候補表示を両方で確認 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/view.rs#L183) |
| <a id="gp-01-06"></a>01-06 | 位置と大きさの復元 | 対応 | 監査用の設定で両方向保存して再起動 | 保存座標とモニターを照合し画面内に復元 | [通常](../../src/session.rs) [GPUI](../../src/gpui/profile/placement.rs#L88) |
| <a id="gp-01-07"></a>01-07 | 別モニター・DPI変更 | 要検証 | 負座標のモニターにドラッグ | 異なる倍率で保存後に片方の画面を外して再起動 | [通常](../../src/session.rs) [GPUI](../../src/gpui/profile/placement.rs#L123) |
| <a id="gp-01-08"></a>01-08 | タイトル余白のシステムメニュー | 要検証 | 上端左から248、上から24を右クリック | 余白右クリックのOSメニューとAlt+Spaceを実窓で確認 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/view.rs#L183) |
| <a id="gp-01-09"></a>01-09 | 通常終了時の保存 | 対応 | Alt+F4で終了し、次回起動時の状態を確認 | 最終窓の保存・失敗時の再試行を経て終了 | [通常](../../src/desktop.rs) [GPUI](../../src/gpui/profile/close.rs#L74) |

<a id="group-02"></a>

## 02 ファイル一覧

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-02-01"></a>02-01 | 詳細表示・仮想化 | 対応 | 大量の合成行でEndを押す | 表示範囲から行を作成。UIAで160件中23行を取得 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L737) |
| <a id="gp-02-02"></a>02-02 | リスト表示 | 対応 | 一覧に切替えEnd | 一覧モードと詳細表示を切り替え可能 | [通常](../../src/view/grid.rs) [GPUI1](../../src/gpui/columns/display.rs#L139) [GPUI2](../../src/gpui/listing.rs#L737) |
| <a id="gp-02-03"></a>02-03 | タイルの項目情報 | 要検証 | 日時が違う同サイズの2件を表示 | タイルの補足行あり。ファイルとフォルダーの情報量を比較 | [通常](../../src/view/grid.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-02-04"></a>02-04 | 大・中・小アイコン | 対応 | 各モードで末尾まで移動 | 3段階の表示とタイル寸法を切替 | [通常](../../src/view/grid.rs) [GPUI](../../src/gpui/columns/display.rs#L199) |
| <a id="gp-02-05"></a>02-05 | コンテンツ表示 | 未対応 | 表示形式からコンテンツを選ぶ | 通常版のコンテンツ専用表示がモード一覧にない | [通常](../../src/view/grid.rs#L23) [GPUI](../../src/gpui/columns/display.rs#L22) |
| <a id="gp-02-06"></a>02-06 | ファイル・フォルダーのアイコン | 対応 | 隔離したフォルダー・拡張子別ファイルを表示 | 表示範囲からShell画像を非同期取得 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/listing.rs#L322) [GPUI2](../../src/icon_worker.rs) |
| <a id="gp-02-07"></a>02-07 | オーバーレイ・リンク表示 | 要検証 | 隔離領域内のリンクと実体を並べる | Git・リンクが同時に付く実ファイルの重なりを要確認 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/listing.rs#L193) [GPUI2](../../src/icon_worker.rs) |
| <a id="gp-02-08"></a>02-08 | 画像サムネイルの範囲 | 要検証 | 別内容のPNGを大アイコン表示 | 大きい表示で画像・動画・クラウドの縮小画像を比較 | [通常](../../src/view/grid.rs) [GPUI](../../src/gpui/listing.rs#L273) |
| <a id="gp-02-09"></a>02-09 | 名前・拡張子・種類 | 対応 | .env・.env.local・a.TXTを比較 | ファイル名と種類をEntryから描画 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L462) |
| <a id="gp-02-10"></a>02-10 | サイズ列の丸め | 対応 | 0・1・1024・1025バイトを表示 | 共通のdisplay_sizeでKBの丸めとフォルダー表記を処理 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/listing.rs#L462) [GPUI2](../../src/entries.rs) |
| <a id="gp-02-11"></a>02-11 | 更新日時・日付形式 | 対応 | 直近・1時間前・未来日時を並べる | 列の日時に選択中の書式を適用 | [通常](../../src/dates.rs) [GPUI1](../../src/gpui/listing.rs#L462) [GPUI2](../../src/dates.rs) |
| <a id="gp-02-12"></a>02-12 | 作成日時・他の日時列 | 対応 | ヘッダーの列候補を開く | 作成日時列を選択できる。任意の日時列追加は含めない | [通常](../../src/view.rs) [GPUI1](../../src/gpui/columns.rs#L124) [GPUI2](../../src/gpui/listing.rs#L462) |
| <a id="gp-02-13"></a>02-13 | タグの詳細表示 | 対応 | 共有設定なしで複数タグ付き行を表示 | 詳細行に割当タグを表示 | [通常](../../src/columns.rs) [GPUI1](../../src/gpui/listing.rs#L523) [GPUI2](../../src/gpui/panels.rs#L327) |
| <a id="gp-02-14"></a>02-14 | 隠しファイルの抽出 | 対応 | Hiddenだけを付けた合成項目で切替 | Ctrl+Hで隠し属性の表示を切替 | [通常](../../src/app/sections.rs) [GPUI1](../../src/gpui/mod.rs#L447) [GPUI2](../../src/gpui/model.rs#L427) |
| <a id="gp-02-15"></a>02-15 | システム属性の列挙 | 対応 | 専用フォルダーで合成3件に属性を分けCtrl＋Aし件数だけ比較 | 両UIの列挙段階でシステム属性を除外 | [通常](../../src/entries.rs) [GPUI1](../../src/entries.rs) [GPUI2](../../src/gpui/model.rs#L832) |
| <a id="gp-02-16"></a>02-16 | 読み取り専用・属性表示 | 要検証 | 読み取り専用と通常のファイルを比較 | 読み取り専用と隠し属性を組み合わせアイコンと文字の区別を確認 | [通常](../../src/properties.rs) [GPUI](../../src/gpui/listing.rs#L322) |
| <a id="gp-02-17"></a>02-17 | 長い名前・ツールチップ | 部分対応 | 長い名前の全文をホバーで読む | 長い名前を省略。通常版相当の全文ツールチップが不足 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-02-18"></a>02-18 | 空フォルダーとアクセス拒否表示 | 対応 | 空と存在しない子を順に指定 | 空の件数と読み込みエラーを分ける | [通常](../../src/app.rs) [GPUI1](../../src/gpui/view.rs#L546) [GPUI2](../../src/gpui/model.rs#L819) |
| <a id="gp-02-51"></a>02-51 | プレビューの選択追随と古い結果の破棄 | 対応 | プレビューを開き下の画像から上へ追加選択し直ちに別タブへ移る | 選択変更で以前の取得を取り消し結果を照合 | [通常](../../src/preview.rs) [GPUI](../../src/gpui/preview.rs#L123) |
| <a id="gp-02-52"></a>02-52 | プレビュー画像の縮小と縦横比 | 対応 | 1600×400の合成PNGを取得し800×200になることを確認 | 画像枠に合わせて比率を保ち表示 | [通常](../../src/preview.rs) [GPUI](../../src/gpui/preview.rs#L190) |
| <a id="gp-02-53"></a>02-53 | SVGプレビューの読込範囲 | 対応 | 単純な図形と画像埋込を含む合成SVGで表示を比較 | 共通のSVG読取と省略画像情報を使用 | [通常](../../src/preview/svg.rs) [GPUI1](../../src/gpui/preview.rs#L123) [GPUI2](../../src/preview/svg.rs) |
| <a id="gp-02-54"></a>02-54 | 長いテキストのプレビュー | 対応 | 絵文字を含む200KiBの1行と1001行のテキストをプレビューする | 長文を分割し表示行だけ描画 | [通常](../../src/preview/text.rs) [GPUI](../../src/gpui/preview.rs#L43) |
| <a id="gp-02-55"></a>02-55 | オンライン専用ファイルのプレビュー抑止 | 対応 | 検証用のオンライン専用テキストで選択前後の状態を比較 | オフライン・呼び戻し属性を読み込み前に検査 | [通常](../../src/preview.rs) [GPUI](../../src/preview_content.rs) |
| <a id="gp-02-56"></a>02-56 | ステータスバーの総件数と絞り込み件数 | 対応 | 4件中3件に絞り込み処理中と完了後の表示を確認 | 現在の一覧件数と絞り込み状態を表示 | [通常](../../src/view.rs) [GPUI](../../src/gpui/view.rs#L546) |
| <a id="gp-02-57"></a>02-57 | ステータスバーの選択パスと合計サイズ | 部分対応 | 単一選択でパス、複数選択で件数とファイルの合計サイズを表示 | 選択件数は表示。通常版の選択パスと合計サイズが不足 | [通常](../../src/view.rs) [GPUI](../../src/gpui/view.rs#L546) |
| <a id="gp-02-a05"></a>02-A05 | フォルダー内容の変更監視 | 対応 | 一覧表示中にテスト用ファイルを追加・改名 | 表示中の変更をまとめて再取得し古い結果を除外 | [通常](../../src/app/watch.rs) [GPUI](../../src/gpui/watch.rs#L151) |
| <a id="gp-02-a06"></a>02-A06 | 大量件数の非同期列挙と中止 | 対応 | 大量列挙中に別の場所へ移動 | バックグラウンドで取得し世代変更で中止 | [通常](../../src/worker.rs) [GPUI1](../../src/gpui/model.rs#L983) [GPUI2](../../src/gpui/model.rs#L379) |

<a id="group-03"></a>

## 03 列とソート

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-03-01"></a>03-01 | 列幅の手動変更 | 対応 | 名前列を左へ大きくドラッグ | 場所ごとの幅を最小幅以上に制限 | [通常](../../src/view.rs) [GPUI](../../src/gpui/columns.rs#L359) |
| <a id="gp-03-02"></a>03-02 | 列幅の自動調整とソート抑止 | 対応 | 列の境界をダブルクリック | 境界ダブルクリックで幅調整し見出しの並べ替えと区別 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/columns.rs#L406) [GPUI2](../../src/gpui/listing.rs#L481) |
| <a id="gp-03-03"></a>03-03 | 列の表示・非表示 | 対応 | 状態列の対象外で名前と種類を比較 | 名前以外の表示列を切り替える | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/columns.rs#L516) |
| <a id="gp-03-04"></a>03-04 | 列のドラッグ並べ替え | 対応 | 種類を隠し更新日時を移動して再表示 | ドラッグで列の順序を変更 | [通常](../../src/columns.rs) [GPUI](../../src/gpui/columns.rs#L316) |
| <a id="gp-03-05"></a>03-05 | 列レイアウトの共有保存 | 方式差 | 列の表示と順序を設定し、保存後に再度開く | パネル単位の列設定を専用JSONに保存し再表示。共有への書戻しは23-06で評価 | [通常](../../src/columns/shared.rs) [GPUI](../../src/gpui/columns.rs#L173) |
| <a id="gp-03-06"></a>03-06 | フォルダー別の列幅 | 方式差 | フォルダーごとの列幅を保存し、別の場所から戻る | フォルダーごとの幅を専用JSONで保持。DB互換は23-07 | [通常](../../src/columns/shared.rs) [GPUI](../../src/gpui/columns.rs#L61) |
| <a id="gp-03-07"></a>03-07 | ヘッダーからの初期化 | 対応 | ヘッダーを右クリック | 表示列と順序を既定に戻せる | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/columns.rs#L516) |
| <a id="gp-03-08"></a>03-08 | ソート列と方向の切替 | 対応 | 名前→サイズ→サイズの順に押す | 同列は昇降反転、別列はキー変更 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/columns.rs#L406) [GPUI2](../../src/gpui/model.rs#L427) |
| <a id="gp-03-09"></a>03-09 | 名前の自然順 | 対応 | file2・file10・file1を並べ替え | 共通の自然順で数字列を比較 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-03-10"></a>03-10 | フォルダー優先の切替 | 対応 | 降順でフォルダー順設定を変更 | 常に先頭と降順時の後置を切り替え | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L803) |
| <a id="gp-03-11"></a>03-11 | 同一キーの二次順序 | 要検証 | 同サイズに揃えて昇降順を反転 | 同じ日時・同じタグの項目で二次順を比較 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/gpui/model/tag_order.rs#L49) |
| <a id="gp-03-12"></a>03-12 | タグ一覧の列操作 | 未対応 | タグ結果のフルパス列でソートし、幅・表示・順序を保存 | タグ結果はパス主体。通常一覧相当の列幅と並べ替えなし | [通常](../../src/view/tags.rs) [GPUI](../../src/gpui/special.rs#L915) |
| <a id="gp-03-13"></a>03-13 | 名前・種類・日付グループ | 対応 | ²aと1aを名前でグループ化 | 名前・種類・日付の見出しを作成 | [通常](../../src/app/sections.rs) [GPUI1](../../src/gpui/grouping.rs#L153) [GPUI2](../../src/sections.rs) |
| <a id="gp-03-14"></a>03-14 | ダウンロードの初期順 | 要検証 | ダウンロードで名前順に変更後に更新 | ダウンロードの日付グループは検出。初回の降順とユーザー指定の優先を比較 | [通常](../../src/app/sections.rs) [GPUI](../../src/gpui/model.rs#L832) |
| <a id="gp-03-15"></a>03-15 | グループの折りたたみ | 対応 | 第2群で複数選択し第1群を折りたたむ | 折りたたみを保持し表示行を再計算 | [通常](../../src/app/sections.rs) [GPUI1](../../src/gpui/grouping.rs#L160) [GPUI2](../../src/gpui/model.rs#L183) |
| <a id="gp-03-a07"></a>03-A07 | 列見出しと本文の縦罫線位置 | 要検証 | 列幅とDPIを変え、罫線を比較 | 手動リサイズと倍率変更後のずれを確認 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/columns.rs#L406) [GPUI2](../../src/gpui/listing.rs#L523) |
| <a id="gp-03-a08"></a>03-A08 | タグ列の並べ替えと改名後の更新 | 対応 | タグ列で並べ替えたままタグ名を変更 | タグ定義と割当の変更を検出し順序を更新 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model/tag_order.rs#L49) [GPUI2](../../src/gpui/model.rs#L409) |

<a id="group-04"></a>

## 04 選択とマウス

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-04-01"></a>04-01 | 単一選択と行全体の境界 | 対応 | サイズ列を押して選択状態を確認 | 名前列と行全体の選択範囲を設定で切替 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/columns.rs#L256) [GPUI2](../../src/gpui/listing.rs#L523) |
| <a id="gp-04-02"></a>04-02 | Ctrlクリックによる追加解除 | 対応 | 2行目をCtrlで2度押す | Ctrlで対象行だけを反転 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L725) |
| <a id="gp-04-03"></a>04-03 | Shiftクリックの範囲 | 対応 | 下側を選びShiftで上側をクリック | 起点から現在行まで逆向きにも範囲選択 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L725) |
| <a id="gp-04-04"></a>04-04 | Ctrl＋Shiftクリック | 対応 | 1、Ctrlで3、Ctrl＋Shiftで5を選択 | Ctrl併用時は既存の選択を消さず範囲を追加 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L725) |
| <a id="gp-04-05"></a>04-05 | 矩形選択と追加選択 | 対応 | 詳細のサイズ列からCtrlドラッグ | 最終列後の余白から開始できCtrlで追加 | [通常](../../src/view/marquee.rs) [GPUI1](../../src/gpui/listing.rs#L861) [GPUI2](../../src/gpui/listing.rs#L930) |
| <a id="gp-04-06"></a>04-06 | 余白単押しの選択解除 | 対応 | 一覧末尾の空白を1回押す | 余白クリックで選択を解除 | [通常](../../src/app.rs) [GPUI](../../src/gpui/listing.rs#L988) |
| <a id="gp-04-07"></a>04-07 | 右クリックの選択維持 | 対応 | 行全体設定で2件選択してサイズを右クリック | 選択済みの行を右クリックして複数対象を保持 | [通常](../../src/view.rs) [GPUI](../../src/gpui/panels.rs#L483) |
| <a id="gp-04-08"></a>04-08 | 名前のダブルクリック | 対応 | 列幅変更後に名前列をダブルクリック | 名前からフォルダー移動と既定アプリ起動を分岐 | [通常](../../src/app.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-04-09"></a>04-09 | 余白ダブルクリック | 対応 | 子フォルダーで非名前列と下端余白を各2回押す | 一覧の余白を2回押すと親へ | [通常](../../src/app.rs) [GPUI](../../src/gpui/listing.rs#L988) |
| <a id="gp-04-10"></a>04-10 | マウスの戻る・進む | 要検証 | 別の場所へ移動後に戻る→進む | 戻ると進むの割当あり。実マウスで両ペインの二重発火を確認 | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/view.rs#L702) |
| <a id="gp-04-11"></a>04-11 | マウス戻るの親優先設定 | 対応 | 履歴が兄弟フォルダーのときに設定を切替 | 戻る側だけ履歴と親優先を切替 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L398) |
| <a id="gp-04-12"></a>04-12 | 中クリック | 対応 | ロック有無を変えタブを中クリック | タブを中クリックすると閉じる。通常の一覧とホームでのフォルダー操作は別経路 | [通常](../../src/view/tabs.rs) [GPUI1](../../src/gpui/listing.rs#L523) [GPUI2](../../src/gpui/tabs.rs#L1095) |
| <a id="gp-04-13"></a>04-13 | ホイールとCtrl拡縮 | 対応 | 一覧内と欄外でCtrl＋ホイール | Ctrlで倍率変更、単独はスクロール | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L1027) |
| <a id="gp-04-14"></a>04-14 | 水平スクロールと選択保持 | 対応 | 列幅を広げ横に動かして名前を選ぶ | 水平オフセットのみ更新し選択を保持 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L1018) |
| <a id="gp-04-15"></a>04-15 | タッチパッドの履歴スワイプ | 要検証 | 2指で左右移動し確定前に逆転 | 水平量と時間による判定。実機で慣性・ピンチ・反転時を照合 | [通常](../../src/desktop/swipe.rs) [GPUI](../../src/gpui/general.rs#L144) |
| <a id="gp-04-16"></a>04-16 | スクロールバーのホバー幅 | 要検証 | 縦横バーをゆっくりホバー | 通常とホバーの幅を補間。両テーマ・倍率別に実寸確認 | [通常](../../src/view/scroll.rs) [GPUI](../../src/gpui/scrollbar.rs#L86) |
| <a id="gp-04-17"></a>04-17 | ドラッグ中の自動スクロール | 対応 | 一覧下端へ矩形を伸ばしてEscape | 矩形選択中に上下端で一覧をスクロール | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L893) |
| <a id="gp-04-a09"></a>04-A09 | 詳細行の右クリック位置と列境界 | 要検証 | 横スクロール後に名前と余白を右クリック | 横スクロール後に名前・他列・余白の各位置を照合 | [通常](../../src/view.rs) [GPUI](../../src/gpui/panels.rs#L483) |

<a id="group-05"></a>

## 05 キーボード

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-05-01"></a>05-01 | Enterのごみ箱での意味 | 対応 | 隔離試験のごみ箱項目でEnterし確認を取消 | ごみ箱ではEnterから復元確認を開く | [通常](../../src/app.rs) [GPUI](../../src/gpui/special.rs#L731) |
| <a id="gp-05-02"></a>05-02 | Escapeの一覧選択解除 | 対応 | ナビを開いたまま選択後にEscape | モーダル等に優先権を渡した後に一覧の選択を解除 | [通常](../../src/app.rs) [GPUI](../../src/gpui/mod.rs#L447) |
| <a id="gp-05-03"></a>05-03 | Spaceで仕分け | 対応 | 選択対象を変えながらSpaceを2回押す | 同じタブの同じ1件を選択し、500ms以内にSpaceを2回押すと仕分けを開始 | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations/sort_file.rs#L315) |
| <a id="gp-05-04"></a>05-04 | Backspaceの移動 | 対応 | 兄弟フォルダー間を移動後に2度戻る | 履歴を優先し履歴がないときは親へ | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L386) [GPUI2](../../src/gpui/mod.rs#L447) |
| <a id="gp-05-05"></a>05-05 | Delete・Shift＋Deleteの対象制限 | 対応 | 合成行を選択しサイドバーへTab移動後Shift＋Delete。確認で中止 | DeleteとShift+Deleteを区別し対象の有無を検査 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/operations.rs#L1143) [GPUI2](../../src/gpui/operations.rs#L349) |
| <a id="gp-05-06"></a>05-06 | Home・EndとShift範囲 | 対応 | 絞り込み後Home、Shift＋End | 先頭・末尾へ移動しShiftで範囲を更新 | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/list_keys.rs#L55) |
| <a id="gp-05-07"></a>05-07 | Ctrlを伴う位置移動 | 要検証 | 離れた2件を選択後Ctrl＋Endを押す | 詳細ではCtrl移動と選択を分離。アイコン表示でも同条件か確認 | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/list_keys.rs#L55) |
| <a id="gp-05-08"></a>05-08 | 矢印とPage移動 | 対応 | 名前列を広げて右とPageDown | 列数と表示行に従い上下・ページ移動 | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/list_keys.rs#L15) |
| <a id="gp-05-09"></a>05-09 | 一覧グループのキーボード操作 | 対応 | 日付別表示でCtrl＋Shift＋下、左、右、Enter | 見出しへの移動と開閉用のキー処理あり | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/grouping.rs#L46) |
| <a id="gp-05-10"></a>05-10 | Ctrl＋Aの全選択範囲 | 要検証 | 絞り込み後にCtrl＋Aして件数確認 | 折りたたみ・絞り込み併用時に全選択した実体を比較 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L712) |
| <a id="gp-05-11"></a>05-11 | Ctrl+Tで新規タブ、Ctrl+Kでタグ編集 | 対応 | 1件選択しCtrl+TとCtrl+Kをそれぞれ試す | 両Rust版でCtrl+Tを新規タブ、Ctrl+Kを1件のタグ編集に使用 | [通常](../../src/keyboard.rs) [GPUI1](../../src/gpui/mod.rs#L447) [GPUI2](../../src/gpui/tabs.rs#L473) |
| <a id="gp-05-12"></a>05-12 | Ctrl＋Tabと逆巡回 | 部分対応 | 正順・逆順とも折りたたんだグループのタブを飛ばす | 全タブの添字で巡回し、選んだタブが属するグループを展開する | [通常](../../src/app/groups.rs#L22) [GPUI1](../../src/gpui/tabs.rs#L510) [GPUI2](../../src/gpui/tabs.rs#L317) |
| <a id="gp-05-13"></a>05-13 | 横タブ見出しの移動 | 部分対応 | 横タブの見出しで左右キーとEnterを使う | 巡回・数字指定あり。見出しにフォーカスして矢印とEnterで選ぶ経路が不足 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L473) |
| <a id="gp-05-14"></a>05-14 | コマンド欄の専用キー | 部分対応 | 入力を残してCtrl+L/Rで左右を切替、F1でヘルプ | /helpと明示的な左右指定はある。入力を保持するCtrl+L/RとF1が不足 | [通常](../../src/desktop.rs) [GPUI](../../src/gpui/commands.rs#L260) |
| <a id="gp-05-15"></a>05-15 | 編集中のグローバル操作 | 対応 | アドレス編集中にF5やCtrl＋Shift＋T | 編集中のキーを入力欄へ優先しIME変換中の移動を抑止 | [通常](../../src/desktop.rs) [GPUI1](../../src/gpui/mod.rs#L447) [GPUI2](../../src/gpui/input.rs#L444) |
| <a id="gp-05-16"></a>05-16 | 名前の先頭一致と同一文字の巡回 | 部分対応 | IMEで名前の先頭数文字を確定し、同一文字入力で巡回 | 1文字の反復に対応。日本語IMEで確定した複数文字の取込経路が異なる | [通常](../../src/view.rs) [GPUI](../../src/gpui/prefix.rs#L80) |
| <a id="gp-05-17"></a>05-17 | 一覧向けの追加キー | 対応 | Alt+P、Ctrl+R、Ctrlとプラス・マイナス・0 | プレビュー切替、再読込、倍率変更とリセット | [通常](../../src/keyboard.rs) [GPUI](../../src/gpui/mod.rs#L500) |
| <a id="gp-05-a36"></a>05-A36 | 履歴移動と親へ移動のAltキー操作 | 対応 | Alt+←で戻る、Alt+→で進む、Alt+↑で親へ | Back・Forward・Upを別コマンドとして処理 | [通常](../../src/keyboard.rs#L130) [GPUI](../../src/gpui/mod.rs#L511) |
| <a id="gp-05-a37"></a>05-A37 | 通常一覧でAlt+Enter | 対応 | 通常フォルダーの一覧で選択してプロパティを開く | Alt+Enterをプロパティへ割り当て。タグ結果は17-A46を参照 | [通常](../../src/keyboard.rs#L139) [GPUI](../../src/gpui/operations.rs#L1155) |

<a id="group-06"></a>

## 06 インライン改名

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-06-01"></a>06-01 | F2の開始と対象限定 | 対応 | 複数選択してF2 | F2で選択中の現在行を編集対象に固定 | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L511) |
| <a id="gp-06-02"></a>06-02 | 選択後の再クリック開始 | 未対応 | 詳細表示の選択済みファイル名を間隔を置いて再クリック | 選択済みの名前を間隔をあけて再クリックしたときの遅延開始なし | [通常](../../src/app/rename_delay.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-06-03"></a>06-03 | 拡張子除外・ドットファイル | 対応 | Sample.tar.gzと.envでF2 | 最後の拡張子を除外。先頭のドットとフォルダーを区別 | [通常](../../src/view.rs) [GPUI](../../src/gpui/input.rs#L600) |
| <a id="gp-06-04"></a>06-04 | 初期キャレットとShift＋Home／End | 対応 | Sample.txtでF2直後Shift＋End | 先頭を起点にしShift+Endで拡張子まで拡張 | [通常](../../src/view.rs) [GPUI](../../src/gpui/input.rs#L229) |
| <a id="gp-06-05"></a>06-05 | Shift＋左右と逆向き選択 | 対応 | 右から左へ選択してShift＋右を反復 | 起点を保ちキャレットを逆向きにも移動 | [通常](../../src/view/rename.rs) [GPUI](../../src/gpui/input.rs#L243) |
| <a id="gp-06-06"></a>06-06 | Ctrl＋左右・Ctrl＋Shift＋左右 | 対応 | 日本語・複数ドット名で単語選択 | 単語移動とShift併用時の範囲変更を処理 | [通常](../../src/view/rename.rs) [GPUI](../../src/gpui/input.rs#L45) |
| <a id="gp-06-07"></a>06-07 | 結合文字・複合絵文字 | 要検証 | 合成名で1文字ずつ移動しEscape | 結合文字・絵文字列の左右移動と削除の境界を実入力比較 | [通常](../../src/view/rename.rs) [GPUI](../../src/gpui/input.rs#L45) |
| <a id="gp-06-08"></a>06-08 | Enter確定・Escape取消・空入力 | 対応 | F2から空白を入れEnter | Enterで送信、Escで破棄、無効な入力は確定しない | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L167) |
| <a id="gp-06-09"></a>06-09 | 編集欄外を押して取消 | 対応 | 別名入力中に欄外の行をクリックし元の名前を確認 | 外側を押した時点で編集を取り消し押下先へ伝播 | [通常](../../src/view/rename.rs) [GPUI](../../src/gpui/operations.rs#L601) |
| <a id="gp-06-10"></a>06-10 | IME変換のEnter・Escapeと日本語入力 | 要検証 | 日本語を変換しEnter、再度入力し変換中にEscape | 変換中の保護試験あり。実IME候補の確定・Esc・候補クリックを確認 | [通常](../../src/view.rs) [GPUI](../../src/gpui/input.rs#L202) |
| <a id="gp-06-11"></a>06-11 | 拡張子変更時の確認 | 対象外 | 比較対象外 | 通常版にも拡張子変更専用の確認を特定できず | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L1176) |
| <a id="gp-06-12"></a>06-12 | 不正名と予約名の復帰先 | 対応 | CON.txtまたは末尾ドットを入力 | 名前規則を検査し不正入力を確定しない | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/operations.rs#L167) [GPUI2](../../src/gpui/operations.rs#L1176) |
| <a id="gp-06-13"></a>06-13 | 同名競合・ロックと再入力 | 対応 | 合成2件を同名にし失敗後の入力を確認 | 再試行前に対象を再確認し入力した名前で同じ行を再編集 | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L656) |
| <a id="gp-06-14"></a>06-14 | 確定直後のEnter・上下・F2 | 部分対応 | 改名の確定直後にEnter・上下・F2を続けて押す | 改名後の再選択あり。連続Enter・上下・F2の操作予約が不足 | [通常](../../src/app/rename_follow.rs) [GPUI](../../src/gpui/operations.rs#L853) |
| <a id="gp-06-15"></a>06-15 | 改名したフォルダーと配下を開く他タブの追従 | 要検証 | 右でAの子、左で親を開き左からAを改名し右を確認 | 開いた親を改名して子孫タブのパス・履歴・選択も照合 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/watch.rs#L319) [GPUI2](../../src/gpui/operations.rs#L840) |
| <a id="gp-06-16"></a>06-16 | ファイル監視との競合 | 対応 | 隔離フォルダーで編集中に別項目を生成し確定 | 改名中の変更監視と実行後の再取得を調整 | [通常](../../src/app/watch.rs) [GPUI1](../../src/gpui/operations.rs#L1176) [GPUI2](../../src/gpui/watch.rs#L151) |
| <a id="gp-06-17"></a>06-17 | 編集位置・スクロール・異なるDPI | 要検証 | 横送り後にF2、倍率の異なる画面へ移す | 行内に入力欄あり。別倍率へ移したまま横スクロールして比較 | [通常](../../src/app.rs) [GPUI](../../src/gpui/listing.rs#L523) |

<a id="group-07"></a>

## 07 ナビゲーション

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-07-01"></a>07-01 | タブ単位の戻る・進むと分岐 | 対応 | A→B→戻る→Cの後に進むを確認 | 各タブで履歴を分離。戻った後の新しい移動で進む履歴を破棄 | [通常](../../src/navigation.rs) [GPUI1](../../src/gpui/model.rs#L427) [GPUI2](../../src/navigation.rs) |
| <a id="gp-07-02"></a>07-02 | 親ボタンとドライブ直下 | 対応 | 合成環境でドライブ直下の親操作を比較 | 親へ移動しドライブ直下の境界を判定 | [通常](../../src/navigation.rs) [GPUI1](../../src/gpui/model.rs#L427) [GPUI2](../../src/navigation.rs) |
| <a id="gp-07-03"></a>07-03 | 親に戻ったときの選択復帰 | 要検証 | 子へ入り戻ってEnter | 子から親へ戻る際の該当行の選択とスクロールを比較 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L578) |
| <a id="gp-07-04"></a>07-04 | F5時の選択と表示位置の復元 | 対応 | 分割左でSample2を選択しShift＋下で2件選択、F5後の件数を比較 | F5で選択を再照合し、更新中の選択変更を優先 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/watch.rs#L567) [GPUI2](../../src/gpui/model.rs#L427) |
| <a id="gp-07-05"></a>07-05 | パンくずの階層と現在地 | 部分対応 | 上位階層をクリックして移動、現在地を押して編集 | 階層移動は可能。現在地のボタンと余白の編集開始位置が異なる | [通常](../../src/view.rs) [GPUI](../../src/gpui/view.rs#L297) |
| <a id="gp-07-06"></a>07-06 | パンくずの省略表示 | 部分対応 | 幅に応じて階層を省略し、隠れた祖先を開く | 末尾4階層だけを表示。省略した祖先は選べない | [通常](../../src/view.rs) [GPUI](../../src/gpui/view.rs#L297) |
| <a id="gp-07-07"></a>07-07 | アドレスバーの無効なパス | 対応 | 未作成の子パスを直接入力 | 無効な入力と履歴を残し訂正可能 | [通常](../../src/app/commands.rs) [GPUI](../../src/gpui/address.rs#L85) |
| <a id="gp-07-08"></a>07-08 | 相対パスと引用符 | 対応 | 合成ツリー内で引用符付き相対名を入力 | 引用符を除去し現在地を基準に相対指定を解決 | [通常](../../src/app/commands.rs) [GPUI1](../../src/gpui/address.rs#L85) [GPUI2](../../src/completion.rs) |
| <a id="gp-07-09"></a>07-09 | 環境変数入りパス | 対応 | 隔離環境の合成変数で親を指定 | 環境変数の展開と未定義値の扱いを共用 | [通常](../../src/app/commands.rs) [GPUI1](../../src/completion.rs) [GPUI2](../../src/gpui/address.rs#L85) |
| <a id="gp-07-10"></a>07-10 | ファイルパスの直接指定 | 対応 | 合成テキストファイルをフルパス入力 | ファイルを指定すると親を開いて該当行を選択 | [通常](../../src/app.rs) [GPUI](../../src/gpui/address.rs#L85) |
| <a id="gp-07-11"></a>07-11 | 選択パスのコピー | 部分対応 | 単一選択したパスをステータスバーから右クリックでコピー | Ctrl+Shift+Cでコピー可能。通常版のステータスバー右クリックには未対応 | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L1143) |
| <a id="gp-07-12"></a>07-12 | 長いパス・UNCの階層 | 要検証 | ローカル合成長名と接続しないUNC解析を分ける | 拡張UNC・長いパスを直接入力し階層移動と再編集を確認 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/view.rs#L297) [GPUI2](../../src/navigation.rs) |
| <a id="gp-07-13"></a>07-13 | 非同期移動の競合と取消 | 対応 | 遅い合成一覧の読み込み中に別の場所を選ぶ | 世代の古い結果を破棄し直近の移動を表示 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L379) [GPUI2](../../src/gpui/model.rs#L578) |
| <a id="gp-07-14"></a>07-14 | ネットワーク検索中の戻る | 対応 | 模擬応答を保留し先頭で戻るの有効状態を確認 | 移動後の結果を現在の場所に照合して破棄 | [通常](../../src/view/toolbar.rs) [GPUI](../../src/gpui/special.rs#L496) |
| <a id="gp-07-15"></a>07-15 | 共有フォルダーを開く処理の45秒期限 | 要検証 | 合成の拒否結果を戻して元の一覧と進むを照合 | 共有の応答停止時に45秒期限と遅延結果の破棄を確認 | [通常](../../src/app/network_load.rs) [GPUI1](../../src/gpui/special.rs#L496) [GPUI2](../../src/network.rs) |
| <a id="gp-07-51"></a>07-51 | ターミナル既定起動の探索順 | 要検証 | 起動候補を模擬しPowerShell 7と5.1がともにない場合の次候補を比較 | 既定ターミナル未導入と複数候補時の探索順を照合 | [通常](../../src/shell/terminal.rs) [GPUI1](../../src/gpui/panels.rs#L665) [GPUI2](../../src/shell/terminal.rs) |
| <a id="gp-07-52"></a>07-52 | コマンド欄でのパス単独入力 | 対応 | コマンド欄で先頭の記号を消し検証用の絶対パスだけを確定 | コマンドでない絶対パスも直接受理 | [通常](../../src/app/commands.rs) [GPUI](../../src/gpui/panels.rs#L129) |
| <a id="gp-07-53"></a>07-53 | 組み込みコマンドの別名 | 対応 | 同じ通常フォルダーでupとparent、reloadを個別に入力 | 別名を組み込み名へ解決し候補とヘルプを生成 | [通常](../../src/app/commands.rs) [GPUI](../../src/gpui/commands.rs#L98) |
| <a id="gp-07-54"></a>07-54 | openコマンドの起動先 | 要検証 | コマンド欄でopenだけを実行し次に合成テキストのパスを指定 | フォルダー・ファイル・仮想パスでopenの開き先とペインを対照 | [通常](../../src/app/commands.rs) [GPUI](../../src/gpui/commands.rs#L412) |
| <a id="gp-07-a01"></a>07-A01 | パス補完の上下・Tab | 対応 | 直接入力中に上下とTabで候補を選択 | Ctrl+LまたはAlt+Dから候補を選んで次階層を補完 | [通常](../../src/completion.rs) [GPUI](../../src/gpui/address.rs#L202) |
| <a id="gp-07-a02"></a>07-A02 | /cdと/newtabのフォルダー補完 | 部分対応 | /cdと/newtabの引数でフォルダーを補完 | コマンド候補とパスの解決はあるが実ディレクトリ候補の階層補完に差 | [通常](../../src/app/commands.rs) [GPUI](../../src/gpui/commands.rs#L133) |

<a id="group-08"></a>

## 08 タブとグループ

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-08-01"></a>08-01 | 横タブ・縦タブの切替 | 対応 | 各配置でタブを並べ替える | 縦横切替とタブの描画を分離 | [通常](../../src/view/tabs.rs) [GPUI1](../../src/gpui/tabs.rs#L1166) [GPUI2](../../src/gpui/settings.rs#L603) |
| <a id="gp-08-02"></a>08-02 | 新規タブの位置とグループ | 部分対応 | 横または縦の直後挿入では選択中のグループを継承する | 横は末尾。縦は直後または末尾。新規ページには元のグループを渡さない | [通常](../../src/app/groups.rs#L51) [GPUI](../../src/gpui/tabs.rs#L355) |
| <a id="gp-08-03"></a>08-03 | 複製時の表示状態 | 要検証 | 絞り込み後に中ほどまで移動して複製 | ソート・絞り込み等を複製。複製直後の表示位置と選択を実窓で照合 | [通常](../../src/app/tabs.rs) [GPUI](../../src/gpui/model.rs#L189) |
| <a id="gp-08-04"></a>08-04 | 単一タブを閉じる | 対応 | 複数枚でCtrl+W。最後の1枚は08-A38を参照 | ロック中のタブを保護し、未ロックの選択タブを閉じる | [通常](../../src/app.rs#L2718) [GPUI](../../src/gpui/tabs.rs#L367) |
| <a id="gp-08-05"></a>08-05 | 閉じた後の次の選択 | 部分対応 | 同じグループにA・B、次に別のCがあり、選択中のBを閉じるとAへ | 削除位置の添字を優先してCへ移る。グループ末尾の特例がない | [通常](../../src/app/groups.rs#L36) [GPUI](../../src/gpui/tabs.rs#L377) |
| <a id="gp-08-06"></a>08-06 | 閉じたタブの履歴と復元 | 部分対応 | 左右で交互に閉じたタブを共通履歴から復元 | 通常版は左右共通の時系列。GPUIは各ペインで直近20件 | [通常](../../src/desktop/tests/closed_tabs.rs) [GPUI1](../../src/gpui/tabs.rs#L384) [GPUI2](../../src/gpui/tabs.rs#L234) |
| <a id="gp-08-07"></a>08-07 | ロックの順序・移動先保護 | 対応 | ロックしたタブで別場所へ移動 | ロックを先頭側に配置し移動要求は別タブに振り分け | [通常](../../src/app/groups.rs) [GPUI1](../../src/gpui/tabs.rs#L103) [GPUI2](../../src/gpui/tabs.rs#L401) |
| <a id="gp-08-08"></a>08-08 | 同一ペインのタブ並べ替え | 対応 | 左右のタブをドラッグで入れ替える | ロック境界を保ち同一ペイン内で順序変更 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L178) |
| <a id="gp-08-09"></a>08-09 | 縦タブの末尾へのドロップ・端送り | 部分対応 | 長い縦タブの末尾へドラッグし、端で保持 | 末尾の挿入判定あり。縦タブ端に保持したままの連続送りが不足 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs/transfer/slot.rs#L35) |
| <a id="gp-08-10"></a>08-10 | 別ウィンドウへのタブ転送 | 対応 | 隔離した2窓間でタブを移動 | 同一・別プロセスとも受領確認後に元を閉じる | [通常](../../src/app/tabs.rs) [GPUI1](../../src/gpui/tabs/transfer/peer.rs#L109) [GPUI2](../../src/gpui/tabs/transfer/remote.rs#L226) |
| <a id="gp-08-11"></a>08-11 | グループ作成と解除 | 対応 | 新しいグループに追加して編集を取消 | グループの作成と所属の解除が可能 | [通常](../../src/app/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L672) |
| <a id="gp-08-12"></a>08-12 | グループ名と色 | 対応 | 80文字超を入れ色を変えて取消 | 見出し名と色を更新 | [通常](../../src/view/groups.rs) [GPUI](../../src/gpui/tabs.rs#L807) |
| <a id="gp-08-13"></a>08-13 | グループ間の所属移動 | 対応 | 2グループ間で1件を移す | 所属を変更し移動後の表示順を正規化 | [通常](../../src/app/groups.rs) [GPUI](../../src/gpui/tabs.rs#L156) |
| <a id="gp-08-14"></a>08-14 | 縦タブの群開閉と上下操作 | 部分対応 | グループ見出しとタブを上下キーで移動しEnterで開閉 | 見出しの開閉あり。フォーカスした縦タブの上下操作に差 | [通常](../../src/view/tabs.rs) [GPUI1](../../src/gpui/tabs.rs#L1095) [GPUI2](../../src/gpui/tabs.rs#L473) |
| <a id="gp-08-15"></a>08-15 | タブのツールチップ | 部分対応 | タブをホバーしてフルパスを確認 | 閉じる・ロック解除にはヒントあり。タブ本体のフルパス表示に差 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L1095) |
| <a id="gp-08-16"></a>08-16 | タブ選択履歴 | 対応 | A→B→Cからタブ履歴を戻しDを選ぶ | ペイン内で選択履歴を前後に移動 | [通常](../../src/tab_history.rs) [GPUI](../../src/gpui/tabs.rs#L459) |
| <a id="gp-08-17"></a>08-17 | 多数タブの縦横位置・一覧選択 | 要検証 | 長い名前を多数開き下部でタブを閉じる | 大量タブで見出しの自動送りと一覧の選択・位置を照合 | [通常](../../src/view/tabs.rs) [GPUI1](../../src/gpui/tabs.rs#L303) [GPUI2](../../src/gpui/mod.rs#L54) |
| <a id="gp-08-18"></a>08-18 | タブ上へのファイルドロップとホバー | 対応 | 同ペインで非選択タブ上に約650ms滞留 | ファイルをタブ上に保持して切替し対象を再確認 | [通常](../../src/view/file_drag.rs) [GPUI1](../../src/gpui/dnd.rs#L568) [GPUI2](../../src/gpui/dnd.rs#L668) |
| <a id="gp-08-a10"></a>08-A10 | 縦タブ幅を初回から左右へ変更 | 対応 | 初期幅から拡大・縮小 | 幅をドラッグ開始値から変更し範囲内に制限 | [通常](../../src/view/divider.rs) [GPUI](../../src/gpui/split.rs#L352) |
| <a id="gp-08-a11"></a>08-A11 | タブ名ダブルクリックでロック切替 | 対応 | タブ名のダブルクリックでロックと解除 | ダブルクリックからロック状態を変更 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L1095) |
| <a id="gp-08-a12"></a>08-A12 | タブの場所別アイコン | 部分対応 | ダウンロードなど既知の場所と通常フォルダーを区別 | ホーム・ごみ箱・タグ等は区別。既知フォルダーの描き分けに差 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs.rs#L1095) |
| <a id="gp-08-a14"></a>08-A14 | 空白にタブを離して新規窓を作成 | 要検証 | タブを窓外の空白に離して切り離す | 別倍率モニターの空白で解放し配置と受領失敗時を確認 | [通常](../../src/view/tabs/local_detach.rs) [GPUI](../../src/gpui/tabs/transfer/drag.rs#L70) |
| <a id="gp-08-a38"></a>08-A38 | 最後の1タブでCtrl+W | 部分対応 | ロックなしでも最後の1枚は残す | 単一ペインなら終了処理へ進む。分割中は片方を閉じ、左を閉じた場合は右を引き継ぐ | [通常](../../src/app.rs#L2718) [GPUI1](../../src/gpui/tabs.rs#L367) [GPUI2](../../src/gpui/split.rs#L205) |

<a id="group-09"></a>

## 09 分割ペイン

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-09-01"></a>09-01 | 初回の分割と右ペインの場所 | 部分対応 | 保存済み右ペインのない状態で左のフォルダーを分割 | 通常版は初回に左の場所を開く。GPUIは右の保存値がなければホーム | [通常](../../src/desktop.rs#L325) [GPUI](../../src/gpui/split.rs#L44) |
| <a id="gp-09-02"></a>09-02 | 分割解除と右側の再表示 | 対応 | 右で複数タブを開いて分割を解除し、同一窓で再分割。再起動は23-14を参照 | 非表示で監視を止め、再表示時には同じ右ペインを再利用 | [通常](../../src/desktop.rs) [GPUI](../../src/gpui/split.rs#L172) |
| <a id="gp-09-03"></a>09-03 | 操作側の識別と右クリック | 要検証 | 左で選択し右の縦タブを右クリック、閉じてF5 | 操作したペインにメニューを表示。閉じた後のF5が元のペインに届くかを確認 | [通常](../../src/desktop.rs) [GPUI1](../../src/gpui/split.rs#L379) [GPUI2](../../src/gpui/panels.rs#L483) |
| <a id="gp-09-04"></a>09-04 | 分割幅の操作と最小幅 | 部分対応 | 十分に広い窓で分割線を両端へドラッグ | ドラッグ可能。通常版は最小幅を考慮し比率10～90%、GPUIは20～80% | [通常](../../src/desktop.rs#L555) [GPUI1](../../src/gpui/split.rs#L321) [GPUI2](../../src/gpui/split.rs#L352) |
| <a id="gp-09-05"></a>09-05 | 分割位置の保存 | 対応 | 比率を6対4にし再起動 | 左右比率をセッションへ保存 | [通常](../../src/desktop.rs) [GPUI](../../src/gpui/profile.rs#L850) |
| <a id="gp-09-06"></a>09-06 | ペイン別タブとナビゲーション履歴 | 対応 | 左右で別の場所に進み片側だけ戻す | 左右に独立したタブ・履歴を保持 | [通常](../../src/desktop.rs) [GPUI1](../../src/gpui/split.rs#L44) [GPUI2](../../src/gpui/model.rs#L427) |
| <a id="gp-09-07"></a>09-07 | ペイン別グループと一括移動 | 部分対応 | ロックを検査してグループ全体を反対側へ移動 | ペイン別グループはあるがグループ全体を反対側へ送る操作が不足 | [通常](../../src/app/panes.rs) [GPUI](../../src/gpui/tabs/transfer/pane.rs#L17) |
| <a id="gp-09-08"></a>09-08 | 左右のコピー・切り取り・貼り付け | 対応 | 左で合成ファイルを選び右に貼り付けて比較 | 操作ペインの選択と転送先を使用 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/operations.rs#L364) [GPUI2](../../src/gpui/operations/paste_wait.rs#L99) |
| <a id="gp-09-09"></a>09-09 | 左右をまたぐファイルの直接ドラッグ | 要検証 | 合成2フォルダーを左右に置きウィンドウ外へ出ず反対の一覧へドラッグ | 左右間の直接ドロップを実マウスで試し対象と結果を照合 | [通常](../../src/view.rs) [GPUI](../../src/gpui/dnd.rs#L750) |
| <a id="gp-09-10"></a>09-10 | 左右のタブ移動とロック | 部分対応 | 分割済みならロックしたまま反対側へ移せる | 未ロックなら移動可能。分割済みでもロック中は移動不可で複製のみ | [通常](../../src/app/panes.rs#L78) [GPUI1](../../src/gpui/tabs.rs#L597) [GPUI2](../../src/gpui/tabs/transfer.rs#L41) |
| <a id="gp-09-11"></a>09-11 | 分割線上へのタブドロップ | 要検証 | 横タブを仕切り中央へドラッグ | 分割線中央に落としたときと線の左右で挿入先を比較 | [通常](../../src/view/tabs.rs) [GPUI](../../src/gpui/tabs/transfer/slot.rs#L70) |
| <a id="gp-09-12"></a>09-12 | 左右の縦タブ配置と復元 | 対応 | 横で分割後に片側で縦表示へ切替、反対側を確認 | 縦タブ配置と幅を保存して再表示 | [通常](../../src/interop/tabs.rs) [GPUI1](../../src/gpui/split.rs#L352) [GPUI2](../../src/gpui/profile.rs#L850) |
| <a id="gp-09-13"></a>09-13 | 分割状態のセッション復元 | 対応 | 合成分割セッションで選択中のタグタブを再読込 | 交互起動で左右各10タブとグループ・ロック・選択を確認 | [通常](../../src/desktop.rs) [GPUI1](../../src/gpui/profile.rs#L840) [GPUI2](../../src/gpui/profile.rs#L242) |
| <a id="gp-09-14"></a>09-14 | 分割時の操作履歴と二重実行防止 | 対応 | 片側で作成し逆側でUndoして戻す | 履歴の直近操作を一度だけ戻し左右を更新 | [通常](../../src/app/panes.rs) [GPUI1](../../src/gpui/split.rs#L138) [GPUI2](../../src/gpui/operations.rs#L364) |
| <a id="gp-09-15"></a>09-15 | キーボードのフォーカス移動 | 部分対応 | TabとShift+Tabで左右一覧を移動 | F6で切替。通常版のTabとShift+Tab相当の一覧フォーカス移動に差 | [通常](../../src/desktop.rs) [GPUI1](../../src/gpui/mod.rs#L447) [GPUI2](../../src/gpui/split.rs#L192) |
| <a id="gp-09-a13"></a>09-A13 | 分割線のダブルクリックで等分 | 未対応 | 分割線をダブルクリックして左右を等分 | 通常版は比率を0.5へ戻す。GPUIにはドラッグ処理のみ | [通常](../../src/desktop.rs#L474) [GPUI](../../src/gpui/split.rs#L321) |
| <a id="gp-09-a39"></a>09-A39 | 最後のタブを反対側へ移動 | 対応 | 移動元を空にせずホームを残す | 移動時は終了せず元の1枚をホームに差し替える | [通常1](../../src/app/panes.rs#L65) [通常2](../../src/app/panes.rs#L152) [GPUI](../../src/gpui/tabs/transfer.rs#L217) |
| <a id="gp-09-a40"></a>09-A40 | 未分割の窓で反対側へ移動 | 対応 | 未ロックの通常タブを移すと自動で分割 | 移動可能なタブを確認後に右ペインを作成して受け渡す | [通常](../../src/desktop.rs#L353) [GPUI](../../src/gpui/split.rs#L292) |

<a id="group-10"></a>

## 10 ファイル操作

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-10-01"></a>10-01 | 新規コピーの作成と既存名の保護 | 対応 | 複製中に同名の空ファイルを先に置く | 既存名の競合解決後にコピー結果を記録 | [通常](../../src/journal/copies.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L679) [GPUI2](../../src/journal/copies.rs) |
| <a id="gp-10-02"></a>10-02 | 同一フォルダーへの複製名 | 対応 | 同じフォルダーで Ctrl+C、Ctrl+V を2回 | 同じ親への複製を許し採番後の名前を利用 | [通常](../../src/shell.rs) [GPUI](../../src/gpui/operations/transfer.rs#L396) |
| <a id="gp-10-03"></a>10-03 | 切り取り貼り付けの移動とコピーの分岐 | 対応 | ドライブ混在の合成パスを同じ親と別の親に振り分ける | 同一ルートは移動、別はコピーに振り分け | [通常](../../src/transfer/paste.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L94) [GPUI2](../../src/transfer/routing.rs) |
| <a id="gp-10-04"></a>10-04 | 名前変更の非上書きと履歴 | 対応 | 名前変更確定に合わせ同名別物へ差し替える | 非上書きで実行し履歴へ追加 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/operations.rs#L1176) [GPUI2](../../src/journal/rename.rs) |
| <a id="gp-10-05"></a>10-05 | 新規フォルダーの既定名 | 要検証 | 英語でCtrl+Nを2回使って同名時の動作を確認 | 言語別の既定フォルダー名・同名の連番・編集開始を照合 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/operations.rs#L364) [GPUI2](../../src/journal/created.rs) |
| <a id="gp-10-06"></a>10-06 | 新規テキストの既定名 | 要検証 | 英語でCtrl+Shift+Nを2回使って同名時の動作を確認 | テキストの既定名・連番と拡張子を除く初期選択を比較 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/operations.rs#L364) [GPUI2](../../src/journal/created.rs) |
| <a id="gp-10-07"></a>10-07 | 作成直後のUndoとRedo | 対応 | 作成後に子を追加してCtrl+Z | 作成した項目を履歴から取り消し・再実行 | [通常](../../src/journal/created.rs) [GPUI1](../../src/gpui/operations.rs#L364) [GPUI2](../../src/journal/created.rs) |
| <a id="gp-10-08"></a>10-08 | 削除確認と対象の固定 | 対応 | 削除を中止し別対象で再度確認する | 確認時の選択と実行時の実体を検査 | [通常](../../src/app/recycle.rs) [GPUI](../../src/gpui/operations.rs#L1228) |
| <a id="gp-10-09"></a>10-09 | ごみ箱への一部移動と履歴 | 要検証 | 専用2件のうち1件を実行直前に変更し履歴を確認 | 1件復元は実窓で確認。複数の一部だけ失敗した際のUndoを照合 | [通常](../../src/journal/recycled.rs) [GPUI1](../../src/gpui/operations.rs#L1240) [GPUI2](../../src/journal/recycled.rs) |
| <a id="gp-10-10"></a>10-10 | Shift+Deleteと確認後の置換保護 | 対応 | 専用ファイルを確認中に退避し同名で作り直す | 確認後に同名別物を置くと削除を中止 | [通常](../../src/journal/permanent.rs) [GPUI1](../../src/gpui/operations.rs#L1240) [GPUI2](../../src/journal/permanent.rs) |
| <a id="gp-10-11"></a>10-11 | ごみ箱から元の場所へ復元 | 対応 | 同名ファイルのある場所へ右クリックから復元 | ごみ箱の選択から元の場所への復元確認を開始 | [通常](../../src/view/recycle.rs) [GPUI](../../src/gpui/special.rs#L618) |
| <a id="gp-10-12"></a>10-12 | ごみ箱内で選択した項目の完全削除 | 対応 | 2件を選び確認中に1件だけ他方から復元する | 選択したごみ箱の項目に限定して確認後に完全削除 | [通常](../../src/shell/recycle.rs) [GPUI](../../src/gpui/special.rs#L375) |
| <a id="gp-10-13"></a>10-13 | ごみ箱を空にする専用コマンド | 対象外 | 比較対象外 | 両版の独自コマンドは選択項目単位。全体を空にする機能は基準外 | [通常](../../src/view/recycle.rs) [GPUI](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-10-14"></a>10-14 | 競合待ちの非競合項目の同一性 | 対応 | 同一ドライブでAとBを切り取りAだけ競合させ、確認中にBを退避し別物をBとして置き、Aをスキップして続行 | 非競合項目も競合回答後の転送前に再確認 | [通常](../../src/transfer.rs) [GPUI](../../src/gpui/operations/transfer.rs#L679) |
| <a id="gp-10-15"></a>10-15 | 置換の同意と同名ファイルの再検証 | 対応 | 比較後に先の内容のみを同サイズで更新し更新日時を戻して置換を選ぶ | 置換の対象と比較済み情報を再照合 | [通常](../../src/transfer.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L679) [GPUI2](../../src/journal/publication/transfer.rs) |
| <a id="gp-10-16"></a>10-16 | 競合の回答ごとの続行判定 | 対応 | 競合1行の比較待ち・対象変更でスキップと置換の続行可否を確認 | 未回答の競合が残る間は続行を抑止 | [通常](../../src/transfer.rs) [GPUI](../../src/gpui/operations/transfer.rs#L613) |
| <a id="gp-10-17"></a>10-17 | 競合の詳細と追加検出表示 | 部分対応 | 競合の詳細・元と先を比較し、追加競合の注意を確認 | 詳細比較あり。通常版の追加検出や委譲時の表示範囲と異なる | [通常](../../src/transfer.rs) [GPUI](../../src/gpui/operations/transfer/dialog.rs#L333) |
| <a id="gp-10-18"></a>10-18 | 両方保持後の元ファイルと履歴 | 対応 | 同名ファイル移動で両方保持して取り消し、やり直す | 両方保持で採番した実際の宛先を履歴に反映 | [通常](../../src/transfer/merge.rs) [GPUI](../../src/gpui/operations/transfer.rs#L679) |
| <a id="gp-10-19"></a>10-19 | フォルダー結合と異なるアクセス権 | 部分対応 | 複数の同名フォルダーと新規項目を同時に移動、異なる継承権限も確認 | 固定ディスクの複数組に対応。新規項目との混在・ネットワークでは制約 | [通常](../../src/journal/merged.rs) [GPUI](../../src/gpui/operations/transfer/folder_merge.rs#L177) |
| <a id="gp-10-20"></a>10-20 | 結合の規模と再解析ポイント | 部分対応 | 複雑な結合をShellへ委譲する条件を比較 | 安全に追える木に限定。複雑な再解析点やShellへの結合委譲は対象外 | [通常](../../src/transfer/merge.rs) [GPUI](../../src/gpui/operations/transfer/folder_merge.rs#L24) |
| <a id="gp-10-21"></a>10-21 | 大量コピーの取り消し上限 | 要検証 | 257MiBの専用ファイルをコピーし通知と履歴の対象を確認 | 大規模コピー履歴の上限・拡張条件と部分取消を対照 | [通常](../../src/journal/copies.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L679) [GPUI2](../../src/journal/copies.rs) |
| <a id="gp-10-22"></a>10-22 | Undoの履歴上限と再試行 | 対応 | 51件分の操作後に履歴を確認 | 同一履歴処理で上限と再試行を管理 | [通常](../../src/journal.rs) [GPUI1](../../src/gpui/operations.rs#L364) [GPUI2](../../src/journal.rs) |
| <a id="gp-10-23"></a>10-23 | 複数件の一部Undo後のRedo | 対応 | 2件のうち1件の戻し先を占有してUndo後にRedo | 成功分だけを戻し再実行後にタグと一覧を更新 | [通常](../../src/journal.rs) [GPUI1](../../src/gpui/operations.rs#L656) [GPUI2](../../src/journal.rs) |
| <a id="gp-10-24"></a>10-24 | 転送の中止・部分結果・進捗とエラー | 対応 | 複数の移動とコピーを混在させ途中中止後に一覧と履歴を照合 | 転送の進行・中止要求・完了と部分失敗を処理 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/view/transfer.rs#L13) [GPUI2](../../src/gpui/operations.rs#L619) |
| <a id="gp-10-25"></a>10-25 | 貼り付け後の選択 | 対応 | 多数貼り付け中に別の行へ移動し選択状態を確認 | 転送先が同じ一覧のままなら実際に作成した名前を選択 | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations.rs#L812) |
| <a id="gp-10-51"></a>10-51 | 仕分けの候補取得と再選択 | 対応 | 同じ親と存在しない場所を含む候補で仕分けを開き候補の補充を待つ | 候補の更新で有効な選択を維持 | [通常](../../src/view/sort_file.rs) [GPUI](../../src/gpui/operations/sort_file.rs#L53) |
| <a id="gp-10-52"></a>10-52 | 仕分けの今日だけフォルダー名と確定 | 要検証 | 模擬デスクトップで言語を英語にし今日だけの保存先候補を比較 | 日付変更を挟み「今日だけ」の名前と確定先を確認 | [通常](../../src/view/sort_file.rs) [GPUI](../../src/gpui/operations/sort_file.rs#L134) |
| <a id="gp-10-53"></a>10-53 | 独自プロパティ内のアクセス許可表示 | 部分対応 | プロパティの独自画面でアクセス許可を確認 | GPUIはアクセス許可の詳細をWindowsに委ねる。通常版には独自のDACL表示もある | [通常](../../src/properties.rs) [GPUI](../../src/gpui/operations/properties.rs#L149) |
| <a id="gp-10-54"></a>10-54 | プロパティの日時表示と4属性保存時の再検証 | 対応 | 検証用子フォルダーのプロパティを開き兄弟を追加して属性保存の可否を比較 | 3日時の表示と属性更新時の実体再照合 | [通常](../../src/properties.rs) [GPUI1](../../src/gpui/operations/properties.rs#L106) [GPUI2](../../src/property_info.rs) |
| <a id="gp-10-55"></a>10-55 | コマンド欄から操作できるパスの範囲 | 部分対応 | 一覧外の同一ボリューム上のフォルダーを絶対パスで移動 | 通常版の一覧外の絶対パスに対しGPUIは一覧の項目名を基準に処理 | [通常](../../src/app/commands/files.rs) [GPUI](../../src/gpui/commands.rs#L495) |
| <a id="gp-10-a15"></a>10-A15 | ごみ箱の6列ソートと選択保持 | 対応 | ごみ箱の6列を順にソート、選択を保持 | 幅800以上で6列が揃う。削除日時等の並べ替え後も選択を実体に対応付ける | [通常](../../src/view/recycle.rs) [GPUI1](../../src/gpui/special.rs#L1083) [GPUI2](../../src/recycle_order.rs) |
| <a id="gp-10-a16"></a>10-A16 | ごみ箱での矩形選択 | 未対応 | ごみ箱の余白から複数行を囲む | Ctrl・Shiftの行選択はあるが余白からの範囲ドラッグなし | [通常](../../src/view/recycle/marquee.rs#L35) [GPUI](../../src/gpui/special.rs#L915) |
| <a id="gp-10-a17"></a>10-A17 | ごみ箱での先頭一致入力 | 未対応 | ごみ箱で名前の先頭文字を打って巡回 | 上下・Home・Endは対応。名前の先頭で巡回する処理なし | [通常](../../src/view/recycle/search.rs#L30) [GPUI1](../../src/gpui/prefix.rs#L112) [GPUI2](../../src/gpui/special.rs#L731) |
| <a id="gp-10-a18"></a>10-A18 | ごみ箱の確認中に対象が変化 | 対応 | 復元や削除の確認中に対象を変える | 選択したShell識別子を再照合して不一致なら中止 | [通常](../../src/app/recycle.rs) [GPUI](../../src/gpui/special.rs#L375) |
| <a id="gp-10-a41"></a>10-A41 | ごみ箱の列幅変更とリセット | 未対応 | 列境界をドラッグしダブルクリックで幅を戻す | 名前と元の場所は伸縮、その他の列は固定幅。境界の操作がない | [通常](../../src/view/recycle/header.rs#L99) [GPUI](../../src/gpui/special.rs#L1098) |
| <a id="gp-10-a42"></a>10-A42 | ごみ箱の表示列と並べ替え | 未対応 | 右クリックで列を選択し、名前以外をドラッグで入れ替える | 並びは固定。表示幅800未満で種類と更新日時を自動的に隠す | [通常](../../src/view/recycle/header.rs#L76) [GPUI](../../src/gpui/special.rs#L1257) |
| <a id="gp-10-a43"></a>10-A43 | 他アプリから戻った際のごみ箱の更新 | 部分対応 | 復帰時に無効化し、操作中は更新を保留する | 手動再読込は可能。窓の再アクティブ化から同じごみ箱を再取得する経路が見当たらない | [通常1](../../src/desktop.rs#L641) [通常2](../../src/view/recycle/refresh.rs#L10) [GPUI1](../../src/gpui/window.rs#L167) [GPUI2](../../src/gpui/special.rs#L495) |
| <a id="gp-10-a44"></a>10-A44 | ごみ箱での修飾キー付き削除 | 部分対応 | Ctrl+Delete、Alt+Deleteは削除要求にしない | ごみ箱のDelete分岐はリピートだけを除外。修飾キー付きでもイベントが届けば完全削除の確認に進み得る | [通常](../../src/keyboard.rs#L135) [GPUI](../../src/gpui/special.rs#L788) |

<a id="group-11"></a>

## 11 クリップボードとD&D

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-11-01"></a>11-01 | ExplorerとのCF_HDROP相互運用 | 要検証 | 3製品間でCtrl+CとCtrl+Vの送受信を入れ替える | CF_HDROPの経路あり。Explorerとの実クリップボード往復を再確認 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L328) [GPUI2](../../src/gpui/operations.rs#L364) |
| <a id="gp-11-02"></a>11-02 | Preferred DropEffectの判定 | 対応 | 専用データで値1・2・3・短い値と旧マーカーを比較 | 共通の判定を使い、曖昧な指定や短いデータを移動の根拠にしない | [通常](../../src/shell.rs#L1070) [GPUI1](../../src/gpui/operations/transfer.rs#L343) [GPUI2](../../src/shell.rs#L1070) |
| <a id="gp-11-03"></a>11-03 | クリップボード変更検知 | 対応 | 別アプリでコピーし非アクティブな一覧を観察 | 待機・確認中にクリップボードが変われば処理を中止 | [通常](../../src/app/cut.rs) [GPUI](../../src/gpui/operations/paste_wait.rs#L16) |
| <a id="gp-11-04"></a>11-04 | 切り取り中の半透明表示 | 対応 | 同名の通常・隠し項目を別の親に置き切り取る | 切り取り対象のアイコンと名前を減光し更新時に解除 | [通常](../../src/app/cut.rs) [GPUI1](../../src/gpui/listing.rs#L1301) [GPUI2](../../src/app/cut/monitor.rs) |
| <a id="gp-11-05"></a>11-05 | 再貼り付け時の移動済み除外 | 対応 | 一部スキップして同じ切り取りを別の場所へ再貼り付け | 同世代の切り取りで移動済みのパスを再処理しない | [通常](../../src/app/cut.rs) [GPUI1](../../src/gpui/operations/transfer.rs#L679) [GPUI2](../../src/app/cut/completed.rs) |
| <a id="gp-11-06"></a>11-06 | 移動先の読込中のCtrl+V | 対応 | 読込に時間のかかる合成フォルダーでEnter直後にCtrl+V | 読み込み後にタブ・入力・世代を再確認し貼り付け | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations/paste_wait.rs#L84) |
| <a id="gp-11-07"></a>11-07 | 一覧でのドラッグ開始と選択 | 対応 | 複数選択の内外から短距離ドラッグ | 選択中の項目集合をドラッグ対象に固定 | [通常](../../src/view/file_drag.rs) [GPUI1](../../src/gpui/listing.rs#L117) [GPUI2](../../src/gpui/dnd.rs#L455) |
| <a id="gp-11-08"></a>11-08 | 一覧のドロップ先とグループ見出し | 要検証 | グループを有効化し外部から見出し上にドラッグ | フォルダー・余白・折りたたみ見出し上の着地点を照合 | [通常](../../src/view/file_drag.rs) [GPUI](../../src/gpui/dnd.rs#L686) |
| <a id="gp-11-09"></a>11-09 | 一覧上のCtrl・Shiftと別ドライブ | 対応 | 別ルートを指定してShiftでドラッグ | コピー強制と異なるルートの組合せを判定 | [通常](../../src/file_drop.rs) [GPUI](../../src/gpui/dnd.rs#L136) |
| <a id="gp-11-10"></a>11-10 | タブ間ドロップの修飾キー制限 | 対応 | 2ルート混在をShiftでタブへドロップ | 許可しないリンク指定を移動へ読み替えない | [通常](../../src/file_drop.rs) [GPUI](../../src/gpui/dnd.rs#L559) |
| <a id="gp-11-11"></a>11-11 | タブ宛先の実体・権限・自分自身の判定 | 対応 | 隔離した親の別名経由で同じ実体を開きタブへのドロップ可否を確認 | タブの宛先・祖先・実体とアクセスを照合 | [通常](../../src/file_drop.rs) [GPUI1](../../src/gpui/dnd.rs#L93) [GPUI2](../../src/journal/parents.rs) |
| <a id="gp-11-12"></a>11-12 | 外部アプリからのD&Dと元の二重削除防止 | 要検証 | 移動を許可する外部送信元で成功・拒否後の元データを確認 | 受付の多重実行抑止あり。権限差のある実アプリで削除責任を確認 | [通常](../../src/file_drop/ole.rs) [GPUI](../../src/gpui/dnd/inbound.rs#L109) |
| <a id="gp-11-13"></a>11-13 | 別ウィンドウ・外部アプリへのD&D | 要検証 | 通常版・GPUI版と別アプリの窓との間で相互ドロップ | 実ファイルを別窓とExplorerに渡して完了効果を相互確認 | [通常](../../src/shell/menu.rs) [GPUI](../../src/gpui/dnd.rs#L369) |
| <a id="gp-11-14"></a>11-14 | ドラッグ案内と終了時の後処理 | 要検証 | 移動先を示したままEsc、次にウィンドウ外で解放 | 案内と後処理あり。別倍率の窓に出た後の残像を比較 | [通常](../../src/view/file_drag.rs) [GPUI](../../src/gpui/dnd.rs#L527) |
| <a id="gp-11-15"></a>11-15 | ドラッグのキャンセル | 要検証 | ドラッグ準備中にウィンドウへ戻るか解放する | Esc・窓外解放・送信中の窓閉鎖で元の保持を確認 | [通常](../../src/app.rs) [GPUI](../../src/gpui/dnd.rs#L523) |
| <a id="gp-11-16"></a>11-16 | ショートカットとして貼り付け | 対応 | 先頭のパスを削除した専用の複数パスを貼り付ける | 実体パスからショートカットを作成 | [通常](../../src/shell/shortcut.rs) [GPUI1](../../src/gpui/panels.rs#L665) [GPUI2](../../src/shell/shortcut.rs) |
| <a id="gp-11-17"></a>11-17 | ごみ箱からの外部ドラッグ | 未対応 | ごみ箱のテスト用項目を外部の窓へドラッグ | ごみ箱の選択項目から外部へドラッグする送り出し経路なし | [通常](../../src/view/recycle/drag.rs) [GPUI1](../../src/gpui/special.rs#L915) [GPUI2](../../src/gpui/dnd.rs#L455) |

<a id="group-12"></a>

## 12 右クリック

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-12-01"></a>12-01 | 項目と余白の判定・選択維持 | 対応 | 複数選択し対象行・別行・グループ見出しを順に右クリック | 行と余白を区別し選択済みの複数行を保持 | [通常](../../src/view.rs) [GPUI](../../src/gpui/panels.rs#L483) |
| <a id="gp-12-02"></a>12-02 | 単一ファイルを開く | 対応 | 関連付け済みtxtを右クリックし表示と起動先を照合 | 開くを選択時に対象行のパスで実行 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L665) |
| <a id="gp-12-03"></a>12-03 | プログラムから開く | 対応 | 推奨外の候補がある拡張子の子メニューを開く | フォルダーを除外しアプリ候補を遅延取得 | [通常](../../src/shell/menu/associations.rs) [GPUI1](../../src/gpui/panels.rs#L616) [GPUI2](../../src/shell/menu/associations.rs) |
| <a id="gp-12-04"></a>12-04 | 単一フォルダーの開き方・ピン留め | 対応 | 親と子が異なる場所で子フォルダーを右クリック | フォルダーに対しタブ・窓・ピン留めを提供 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-05"></a>12-05 | 複数選択時の開く | 対応 | 異なる2項目を選び後者の右クリックから開く | 選択が複数なら単一用の開くを非表示 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-06"></a>12-06 | パスのコピーの整形 | 要検証 | 日本語名を含む2件のパスをコピーし行順を照合 | 空白・改行・複数パスのコピー後の文字列を比較 | [通常](../../src/shell/menu.rs) [GPUI](../../src/gpui/operations.rs#L364) |
| <a id="gp-12-07"></a>12-07 | メニューを開いてから削除までの対象固定 | 対応 | 隔離場所でメニュー表示中に空フォルダーを別物と入れ替え削除対象を調べる | 開いた行が入れ替わった場合は操作を抑止 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/panels.rs#L50) [GPUI2](../../src/gpui/operations.rs#L1228) |
| <a id="gp-12-08"></a>12-08 | 単一・複数のプロパティ | 対応 | 単一行・複数行・余白のプロパティを開く | 単一用の表示と複数用のWindows画面を使い分け | [通常](../../src/app.rs) [GPUI](../../src/gpui/operations/properties.rs#L386) |
| <a id="gp-12-09"></a>12-09 | 項目のタグ付けメニュー | 対応 | 片方だけタグありの2件を選択しタグを開く | 通常一覧の対象にタグを付与・解除 | [通常](../../src/context_menu.rs) [GPUI1](../../src/gpui/panels.rs#L665) [GPUI2](../../src/gpui/profile/tag_edit.rs#L142) |
| <a id="gp-12-10"></a>12-10 | タグ結果タブ内の項目メニュー | 部分対応 | タグの検索結果を右クリックし、書庫やWindowsの操作を選ぶ | コピー・切り取り・解除・削除・改名・貼り付けあり。書庫・Windowsメニューはない | [通常](../../src/view/tags.rs) [GPUI](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-12-11"></a>12-11 | 圧縮・展開の子メニュー | 方式差 | 圧縮・展開の方式を子メニューから選ぶ | 圧縮と展開の各方式をメニューの個別項目から選択 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-12"></a>12-12 | よく使う操作からの子メニュー | 部分対応 | よく使う操作へ移した項目から子メニューを開く | 設定に応じた優先順あり。通常版と同じ子メニュー構成ではない | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-13"></a>12-13 | Shell拡張の遅延表示と実行 | 要検証 | 共有機能のある検証環境で背景のShell拡張を展開 | シェル拡張を取得。個別ベンダーの子メニューと起動を確認 | [通常](../../src/shell/menu/extensions.rs) [GPUI](../../src/gpui/menu.rs#L125) |
| <a id="gp-12-14"></a>12-14 | 従来のWindowsメニュー | 対応 | 別の作業場所で起動し背景の従来メニューからテスト用項目を作成 | 従来のWindowsメニューを別の選択肢として提供 | [通常](../../src/shell/menu.rs) [GPUI1](../../src/gpui/panels.rs#L507) [GPUI2](../../src/gpui/menu.rs#L125) |
| <a id="gp-12-15"></a>12-15 | 背景のレイアウト・並べ替え・グループ化 | 部分対応 | 余白から表示・並べ替え・グループ化を選択 | 背景から表示変更可能。並べ替え・グループ化の一式は別の導線 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-16"></a>12-16 | 背景の貼り付けとショートカット | 対応 | 空・テキスト・ファイルで背景の2項目を比較 | 背景に通常貼り付けとショートカット作成を表示 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-17"></a>12-17 | 背景の更新・新規・現在地操作 | 対応 | 2ペインで非アクティブ側の余白を開き実行対象を確認 | 更新・新規・現在地のターミナルとプロパティを提供 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-12-18"></a>12-18 | ごみ箱の項目・余白 | 方式差 | ごみ箱の項目では復元・完全削除、余白では更新 | 行では復元・完全削除、余白で更新可能。全選択も追加 | [通常](../../src/view/recycle.rs#L723) [GPUI](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-12-19"></a>12-19 | ネットワークの項目・余白 | 部分対応 | ネットワークの項目で開く・パスコピー、余白で更新 | 選択中でも全選択と更新のみ。行から開く・パスコピーがない | [通常](../../src/view/home.rs) [GPUI](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-12-20"></a>12-20 | ドライブ・OneDrive・ナビゲーション | 要検証 | サイドバー・ホーム・配下の行で表示と実行を照合 | 実ドライブとクラウドでプロバイダー操作を比較 | [通常](../../src/view/sidebar.rs) [GPUI](../../src/gpui/sidebar.rs#L517) |
| <a id="gp-12-21"></a>12-21 | お気に入りの右クリック | 要検証 | ピン留めした場所と一覧の同じ場所を右クリック | 同名のお気に入りを追加して名称変更・解除・実体保持を対照 | [通常](../../src/view/sidebar.rs) [GPUI1](../../src/gpui/sidebar.rs#L517) [GPUI2](../../src/gpui/panels.rs#L819) |
| <a id="gp-12-22"></a>12-22 | タブの移動・ロック・閉じる | 対応 | 分割有無とロック有無を組合せ反対側へ移動を確認 | 対象タブの移動・ロック・閉鎖を切替 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/tabs.rs#L552) |
| <a id="gp-12-23"></a>12-23 | タブグループの割当と見出し | 対応 | グループ所属タブと見出しを順に右クリック | グループ割当と見出し編集のメニューあり | [通常](../../src/context_menu.rs) [GPUI1](../../src/gpui/tabs.rs#L552) [GPUI2](../../src/gpui/tabs.rs#L765) |
| <a id="gp-12-24"></a>12-24 | 閉じたタブの履歴とタブ帯余白 | 部分対応 | タブの追加ボタンを右クリックして履歴を開く | 履歴ボタンあり。追加ボタンの右クリックからの復元経路が不足 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/tabs.rs#L1031) |
| <a id="gp-12-25"></a>12-25 | パンくずの省略部分 | 未対応 | パンくずの省略記号から上位階層を選ぶ | 省略した階層を選ぶメニューはなく文字の省略記号のみ | [通常](../../src/view.rs) [GPUI](../../src/gpui/view.rs#L297) |
| <a id="gp-12-26"></a>12-26 | 列ヘッダーの列設定 | 対応 | 通常フォルダーとごみ箱の列見出しを右クリック | 表示列の選択・順序の復帰が可能 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/columns.rs#L516) |

<a id="group-13"></a>

## 13 圧縮・展開

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-13-01"></a>13-01 | ZIPと7zの圧縮名・既存名保護 | 対応 | ドット付き名1件と2件を同じ親で繰り返し圧縮 | 同名の既存書庫を保護し作成 | [通常](../../src/archive.rs) [GPUI1](../../src/gpui/packing.rs#L312) [GPUI2](../../src/archive.rs) |
| <a id="gp-13-02"></a>13-02 | 圧縮エンジンと7-Zip連携 | 対応 | 自動スレッド・無暗号で作成し方式と内容を比較 | 共通のRust書庫処理を使用。外部7-Zip互換は共通処理側で検査 | [通常](../../src/archive/seven.rs) [GPUI1](../../src/gpui/packing.rs#L415) [GPUI2](../../src/archive/seven.rs) |
| <a id="gp-13-03"></a>13-03 | ZIP圧縮レベルとスレッド | 要検証 | 圧縮設定をZIPにして全候補を比較 | ZIPのレベル・スレッド数と無効な組合せの扱いを比較 | [通常](../../src/archive/options.rs) [GPUI](../../src/gpui/packing/advanced.rs#L175) |
| <a id="gp-13-04"></a>13-04 | 7zの詳細設定 | 対応 | 7z標準から無圧縮へ切り替え自動と手動を比較 | 7zの圧縮方式など詳細項目を選択 | [通常](../../src/archive/options.rs) [GPUI1](../../src/gpui/packing/advanced.rs#L341) [GPUI2](../../src/archive/options.rs) |
| <a id="gp-13-05"></a>13-05 | パスワード付きZIP作成 | 対応 | 使い捨ての英数字と日本語で暗号化し別版で展開 | パスワード入力を共通ZIP処理に渡す | [通常](../../src/archive.rs) [GPUI1](../../src/gpui/packing/advanced.rs#L175) [GPUI2](../../src/archive.rs) |
| <a id="gp-13-06"></a>13-06 | 7z暗号化とヘッダー | 対応 | 7z書庫を暗号化しパスワードなしで一覧取得を試す | 暗号化とヘッダー設定を共通処理で実行 | [通常](../../src/archive/seven.rs) [GPUI1](../../src/gpui/packing/advanced.rs#L175) [GPUI2](../../src/archive/seven.rs) |
| <a id="gp-13-07"></a>13-07 | 圧縮中のリンク・入力変更 | 対応 | 圧縮待ちの専用項目を同サイズで編集し別の合成ファイルへのリンクでも試す | 圧縮元のリンク・変更検査を共用 | [通常](../../src/archive.rs) [GPUI1](../../src/archive.rs) [GPUI2](../../src/gpui/packing.rs#L415) |
| <a id="gp-13-08"></a>13-08 | 分割書庫の作成・公開失敗 | 対応 | 複数片に分け公開途中に同名の先頭片が作成される条件で確認 | 分割サイズを検査し失敗時は自分の分割片だけを取り消す | [通常](../../src/archive/volumes.rs) [GPUI1](../../src/gpui/packing.rs#L108) [GPUI2](../../src/archive/volumes.rs) |
| <a id="gp-13-09"></a>13-09 | 展開の対象形式と破損の予備判定 | 対応 | 通常テキストの拡張子だけを.zipにして右クリック | 形式判定と破損の事前検査を利用 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/packing.rs#L102) [GPUI2](../../src/archive/extraction.rs) |
| <a id="gp-13-10"></a>13-10 | 7zと分割片の展開 | 対応 | 合成7zと.001を先頭から開き内容を照合 | 分割先頭を受付、後続片は単独で開始しない | [通常](../../src/archive/seven.rs) [GPUI1](../../src/gpui/packing.rs#L102) [GPUI2](../../src/archive/volumes.rs) |
| <a id="gp-13-11"></a>13-11 | 展開先の手入力と参照 | 対応 | Ctrl+Eで存在しない子名を目的地に指定 | 手入力と参照の両方から展開先を選択 | [通常](../../src/shell/picker.rs) [GPUI](../../src/gpui/packing/question.rs#L71) |
| <a id="gp-13-12"></a>13-12 | ここに展開とスマート展開 | 対応 | 単一ファイルと複数の最上位項目の書庫をそれぞれ展開 | ここに展開とスマート展開を区別 | [通常](../../src/archive.rs) [GPUI1](../../src/gpui/panels.rs#L507) [GPUI2](../../src/gpui/packing.rs#L415) |
| <a id="gp-13-13"></a>13-13 | 書庫名のフォルダーへの展開 | 対応 | 資料.zipと既存の資料フォルダーを並べて資料へ展開 | 書庫名を使う展開方法を選択可能 | [通常](../../src/shell.rs) [GPUI](../../src/gpui/panels.rs#L507) |
| <a id="gp-13-14"></a>13-14 | 展開の上書き同意後の変更検知 | 対応 | 合成ZIPの置換確認中に対象の内容を同長で変更して日時を戻し、置換を承認 | 同意後の対象変更を共通処理で検出 | [通常](../../src/journal/publication.rs) [GPUI1](../../src/archive/overwrite.rs) [GPUI2](../../src/gpui/packing/question.rs#L175) |
| <a id="gp-13-15"></a>13-15 | 展開時の競合選択と失敗時の復元 | 対応 | 複数書庫に既存名との競合を含め、確認中に別の保存先を占有 | 項目ごとの回答と失敗時の復旧処理を共用 | [通常](../../src/archive/overwrite.rs) [GPUI1](../../src/archive/overwrite.rs) [GPUI2](../../src/gpui/packing/question.rs#L71) |
| <a id="gp-13-16"></a>13-16 | 展開後に複数フォルダーを選択 | 対応 | 2つのZIPでそれぞれ子フォルダーへ展開し選択数を確認 | 展開後に公開された名前の集合を取得し一覧に反映 | [通常](../../src/archive/extraction.rs) [GPUI](../../src/gpui/packing.rs#L415) |
| <a id="gp-13-17"></a>13-17 | 展開時のパスワード要求 | 対応 | 異なるパスワードのZIPを複数展開 | 展開パスワード用の伏字入力を使用 | [通常](../../src/archive/extraction.rs) [GPUI1](../../src/gpui/packing/question.rs#L71) [GPUI2](../../src/gpui/input.rs#L177) |
| <a id="gp-13-18"></a>13-18 | 進捗の項目・容量・時間表示 | 対応 | 複数項目を圧縮中に処理ファイル名を比較 | 完了件数・容量・平均速度・残り時間を表示 | [通常](../../src/view/archive_progress.rs) [GPUI](../../src/gpui/packing.rs#L168) |
| <a id="gp-13-19"></a>13-19 | 圧縮速度の推移グラフ | 要検証 | 速度が変化する圧縮で新規標本の位置を確認 | 速度履歴を下端基準に描画。通常版のグラデーションと配色を比較 | [通常](../../src/view/archive_progress.rs) [GPUI](../../src/gpui/packing.rs#L168) |
| <a id="gp-13-20"></a>13-20 | 大規模・高倍率展開時の確認 | 対応 | 小さく安全な高圧縮率の合成書庫で確認を中止 | 規模確認後の続行と中止を分岐 | [通常](../../src/archive.rs) [GPUI1](../../src/gpui/packing.rs#L577) [GPUI2](../../src/archive/extraction.rs) |
| <a id="gp-13-21"></a>13-21 | キャンセルの確定境界 | 対応 | 分割片を作成して確定段階で中止可否を確認 | 中止を要求し公開処理の境界を共用 | [通常](../../src/view/archive_progress.rs) [GPUI1](../../src/gpui/packing.rs#L519) [GPUI2](../../src/archive.rs) |
| <a id="gp-13-22"></a>13-22 | 破損・失敗時の複数書庫の公開範囲 | 対応 | 正常ZIPの後にPKで始まる破損ZIPを選択し一括展開 | 複数書庫で検証失敗時の公開範囲を共通処理で制限 | [通常](../../src/archive.rs) [GPUI1](../../src/archive/extraction.rs) [GPUI2](../../src/gpui/packing.rs#L415) |
| <a id="gp-13-23"></a>13-23 | 不正な格納パスの拒否 | 対応 | 既存の不正名回帰試験で出力前拒否を確認 | 格納パスの外部逸脱を共通処理で拒否 | [通常](../../src/archive.rs) [GPUI](../../src/archive/extraction.rs) |
| <a id="gp-13-24"></a>13-24 | 完了・中止後の選択とフォーカス | 要検証 | 圧縮・展開を完了または中止し直後に矢印キーを押す | 完了とキャンセルの各経路で選択と入力先を確認 | [通常](../../src/app.rs) [GPUI](../../src/gpui/packing.rs#L535) |
| <a id="gp-13-a45"></a>13-A45 | 展開のキー操作 | 対応 | Ctrl+Eで展開先を選び、Ctrl+Shift+Eでスマート展開 | Ctrl+EのShift有無でChooseとSmartに振り分ける | [通常](../../src/keyboard.rs#L126) [GPUI](../../src/gpui/operations.rs#L929) |

<a id="group-14"></a>

## 14 ホームとナビペイン

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-14-01"></a>14-01 | ホームへの移動と進行中の読込取消 | 対応 | 読込開始直後にホームへ移動 | ホーム移動でフォルダーの古い読み込みを無効化 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L427) [GPUI2](../../src/gpui/view.rs#L425) |
| <a id="gp-14-02"></a>14-02 | ホームのセクション構成と折りたたみ | 対応 | 同じ表示項目でホームに移動 | 表示対象のセクションを個別に折りたたむ | [通常](../../src/view/home.rs) [GPUI](../../src/gpui/view.rs#L392) |
| <a id="gp-14-03"></a>14-03 | クイックアクセスの構成 | 要検証 | 標準外のフォルダーをピン留めし標準登録を一つ除いて再表示 | 既知の場所と最近のフォルダーの優先順位・重複排除を比較 | [通常](../../src/view/home.rs) [GPUI1](../../src/gpui/view.rs#L425) [GPUI2](../../src/gpui/panels.rs#L429) |
| <a id="gp-14-04"></a>14-04 | 最近のフォルダーの到達性判定 | 要検証 | 上位1件が欠損した状態で更新後に復旧 | オフライン共有や削除済みパスを含む履歴の表示を確認 | [通常](../../src/app/home_history.rs) [GPUI](../../src/gpui/panels.rs#L287) |
| <a id="gp-14-05"></a>14-05 | 最近のファイルの統合 | 部分対応 | Windowsの最近使用したファイルを含める設定を切り替える | 独自履歴を保存。Windows側の最近使ったファイルとの統合に差 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/panels.rs#L429) [GPUI2](../../src/gpui/profile.rs#L669) |
| <a id="gp-14-06"></a>14-06 | ホームから離れた後の表示保護 | 対応 | ホームを離れて再訪問後に古い結果を返す | 表示先が変わった後は現在タブと世代を優先 | [通常](../../src/app/home_history.rs) [GPUI1](../../src/gpui/model.rs#L578) [GPUI2](../../src/gpui/view.rs#L425) |
| <a id="gp-14-07"></a>14-07 | ドライブ一覧と容量バー | 部分対応 | 着脱後に両ペインのドライブと容量を再取得 | 容量カードあり。機器の抜き差し後の両ペイン再取得に差 | [通常](../../src/shell.rs) [GPUI1](../../src/gpui/mod.rs#L209) [GPUI2](../../src/gpui/view.rs#L425) |
| <a id="gp-14-08"></a>14-08 | ホームのネットワークの場所 | 対応 | 合成のドライブ一覧で欄の有無を比較 | ネットワークの場所から仮想一覧へ移動 | [通常](../../src/view/home.rs) [GPUI](../../src/gpui/view.rs#L425) |
| <a id="gp-14-09"></a>14-09 | お気に入り追加と表示名編集 | 対応 | 同一場所で星を二度押し名前変更を試す | 追加と登録名の編集を提供 | [通常](../../src/view/toolbar.rs) [GPUI1](../../src/gpui/panels.rs#L370) [GPUI2](../../src/gpui/panels.rs#L129) |
| <a id="gp-14-10"></a>14-10 | お気に入り検索と並び順 | 要検証 | 標準名を日本語で保存し英語表示名で検索 | 名前とパスからの検索・結果の順序を比較 | [通常](../../src/library.rs) [GPUI](../../src/gpui/panels.rs#L819) |
| <a id="gp-14-11"></a>14-11 | お気に入りピンの反映と登録順 | 対応 | 検索結果の途中の項目をピン留めしEnter | ピン状態を更新しサイドバーに反映 | [通常](../../src/view/favorites.rs) [GPUI1](../../src/gpui/panels.rs#L370) [GPUI2](../../src/gpui/sidebar.rs#L382) |
| <a id="gp-14-12"></a>14-12 | 標準お気に入りとごみ箱の翻訳 | 要検証 | 既定名と変更名のピンで表示言語を変更 | 標準名と利用者の独自名を混在させ8言語で照合 | [通常](../../src/view/sidebar.rs) [GPUI1](../../src/gpui/profile.rs#L497) [GPUI2](../../src/gpui/sidebar.rs#L142) |
| <a id="gp-14-13"></a>14-13 | ナビゲーションペインの開閉とグループ | 対応 | ピンを折りたたみペインを閉じ再度開く | 開閉・ドライブの遅延展開とグループ表示 | [通常](../../src/view/sidebar.rs) [GPUI1](../../src/gpui/sidebar.rs#L382) [GPUI2](../../src/gpui/sidebar.rs#L702) |
| <a id="gp-14-14"></a>14-14 | クラウドドライブの候補 | 要検証 | 隔離機で各クラウド設定時のグループを比較 | OneDriveの複数アカウントと別クラウドの重複表示を確認 | [通常](../../src/shell.rs) [GPUI](../../src/gpui/sidebar.rs#L382) |
| <a id="gp-14-15"></a>14-15 | ナビゲーションからのタグ選択 | 対応 | 両版で同じタグ名を通常クリックしタブとダイアログを比較 | タグを選び仮想一覧を表示 | [通常](../../src/view/sidebar.rs) [GPUI1](../../src/gpui/sidebar.rs#L382) [GPUI2](../../src/gpui/panels.rs#L397) |
| <a id="gp-14-16"></a>14-16 | ごみ箱のホーム導線 | 要検証 | ごみ箱のお気に入りを削除してホームを表示 | サイドバーに導線あり。お気に入り解除後のホーム内の導線を照合 | [通常](../../src/view/home.rs) [GPUI1](../../src/gpui/view.rs#L425) [GPUI2](../../src/gpui/sidebar.rs#L382) |
| <a id="gp-14-a03"></a>14-A03 | ドライブツリーの遅延展開 | 対応 | 展開した枝の直下のみ取得 | 直下だけを取得し必要な枝を展開 | [通常](../../src/view/sidebar.rs) [GPUI](../../src/gpui/sidebar.rs#L199) |
| <a id="gp-14-a04"></a>14-A04 | サイドバー幅のドラッグ | 対応 | 開いたサイドバーの右端をドラッグ | 境界をつかんで開いたサイドバーを調整 | [通常](../../src/view/divider.rs) [GPUI](../../src/gpui/split.rs#L352) |

<a id="group-15"></a>

## 15 ネットワーク

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-15-01"></a>15-01 | UNCサーバーと共有の分岐 | 対応 | 模擬列挙で期待する直下共有と無関係な場所を混ぜる | サーバー直下の共有一覧と共有内の通常一覧を区別 | [通常](../../src/shell/network.rs) [GPUI1](../../src/gpui/special.rs#L496) [GPUI2](../../src/network.rs) |
| <a id="gp-15-02"></a>15-02 | ネットワーク機器の検出範囲 | 要検証 | 既知と未知の解析名を模擬して候補への採否を比較 | 異なるサブネットと探索方式の重複・欠落を実機で比較 | [通常](../../src/shell/network.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/special.rs#L496) |
| <a id="gp-15-03"></a>15-03 | 機器IDによる5分類 | 対応 | 模擬IDで複数分類と下位分類を比較 | 共通の分類結果から種類と記号を表示 | [通常](../../src/shell/network.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/special.rs#L915) |
| <a id="gp-15-04"></a>15-04 | 同名機器の識別と分類見出し | 部分対応 | 同名機器を識別し、分類ごとに見出しを表示 | 同名機器を個々の行にするが分類見出しは結果から除外 | [通常](../../src/network.rs) [GPUI](../../src/gpui/special.rs#L496) |
| <a id="gp-15-05"></a>15-05 | 機器固有画像 | 対象外 | 比較対象外 | 通常版も機種ごとの専用画像が基準機能として成立していない | [通常](../../src/view/home.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/special.rs#L915) |
| <a id="gp-15-06"></a>15-06 | ネットワーク機器の起動 | 要検証 | 模擬列挙で選択後に同名別機能へ変わった場合を確認 | 機器分類と起動先の検査あり。実機・切断直後で照合 | [通常](../../src/shell/network.rs) [GPUI](../../src/gpui/special.rs#L666) |
| <a id="gp-15-07"></a>15-07 | ネットワークグループの折りたたみ | 未対応 | 分類見出しを押して開閉 | Headingを除いた一覧のため分類単位の開閉なし | [通常](../../src/view/home.rs) [GPUI](../../src/gpui/special.rs#L496) |
| <a id="gp-15-08"></a>15-08 | 割当ドライブと拡張UNCの判定 | 要検証 | ドライブ一覧更新前後の模擬マスクで同じドライブの期限を比較 | 割当ドライブ・拡張UNCで監視と共有判定を比較 | [通常](../../src/app/network_load.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/watch.rs#L44) |
| <a id="gp-15-09"></a>15-09 | 機器探索の45秒期限と部分結果 | 要検証 | 模擬時刻で正常な行と未完の行を期限に到達させる | 共通タイムアウトの実経過と部分結果の表示を確認 | [通常](../../src/network.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/special.rs#L496) |
| <a id="gp-15-10"></a>15-10 | 重複探索・更新・同時実行上限 | 要検証 | 異なる2件の模擬要求を待機させ3件目を開始 | 更新を連打し左右で探索した際の重複と上限を確認 | [通常](../../src/network.rs) [GPUI1](../../src/network.rs) [GPUI2](../../src/gpui/special.rs#L496) |
| <a id="gp-15-11"></a>15-11 | 認証が必要な共有・アクセス拒否 | 要検証 | 模擬アクセス拒否で現在地と選択を確認 | 認証要求・拒否・資格情報取消で元の履歴を照合 | [通常](../../src/app/network_load.rs) [GPUI](../../src/gpui/special.rs#L496) |
| <a id="gp-15-12"></a>15-12 | 切断中のネットワークルート表示 | 対応 | 同じ模擬切断エラーをルートとサーバーで比較 | ネットワーク切断後の復帰を待ち再取得 | [通常](../../src/network.rs) [GPUI](../../src/gpui/special/reconnect.rs#L67) |
| <a id="gp-15-13"></a>15-13 | サーバー一覧の取得失敗後に再試行したときの履歴確定 | 要検証 | 進む履歴のある状態で移動を模擬失敗させ後で成功させる | 共有取得エラーから再試行時のアドレスと履歴を検証 | [通常](../../src/app/network_load.rs) [GPUI](../../src/gpui/special.rs#L496) |
| <a id="gp-15-14"></a>15-14 | 共有待機中と終了後のUI応答 | 要検証 | 模擬共有を保留しローカル作業の完了と期限通知回数を照合 | 待機中の別タブ移動と終了後の応答を遅い共有で確認 | [通常](../../src/worker.rs) [GPUI1](../../src/gpui/special.rs#L496) [GPUI2](../../src/gpui/model.rs#L379) |

<a id="group-16"></a>

## 16 OneDrive

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-16-01"></a>16-01 | OneDrive同期先の検出・重複排除 | 要検証 | 存在判定を模擬し重複・相対・利用不可の候補を混ぜる | 同期先の重複・別名・リダイレクトで検出結果を比較 | [通常](../../src/shell/onedrive.rs) [GPUI1](../../src/gpui/listing.rs#L1224) [GPUI2](../../src/gpui/sidebar.rs#L382) |
| <a id="gp-16-02"></a>16-02 | 個人用と組織用アカウントの識別 | 要検証 | 模擬Personal・Business1・Business文字列を照合 | 個人用と組織用を同時に接続して名称と対象パスを照合 | [通常](../../src/shell/onedrive.rs) [GPUI1](../../src/gpui/mod.rs#L209) [GPUI2](../../src/gpui/sidebar.rs#L382) |
| <a id="gp-16-03"></a>16-03 | 状態列を使える場所の判定 | 対応 | 模擬ルート名に似た兄弟・大小文字違い・親への移動を比較 | 同期先配下だけ状態列を有効化 | [通常](../../src/shell/onedrive.rs) [GPUI1](../../src/gpui/columns.rs#L202) [GPUI2](../../src/gpui/listing.rs#L1224) |
| <a id="gp-16-04"></a>16-04 | 状態列の挿入位置と保存順 | 対応 | 状態列のない模擬旧設定と末尾指定した設定を順に読み込む | 状態列が未指定なら名前直後。既存の順序を保持 | [通常](../../src/columns.rs) [GPUI](../../src/gpui/columns.rs#L124) |
| <a id="gp-16-05"></a>16-05 | 状態列の表示設定とOneDrive外での無効化 | 対応 | 模擬OneDriveで非表示にし通常フォルダーの列設定変更後に戻る | 通常フォルダーでは表示列の候補からも除外 | [通常](../../src/columns.rs) [GPUI1](../../src/gpui/columns.rs#L212) [GPUI2](../../src/gpui/columns.rs#L516) |
| <a id="gp-16-06"></a>16-06 | オンラインのみ・ローカル利用可・常に保持の状態取得 | 対応 | 模擬状態2・3で同期済みとピン情報を変える | 共通の状態から雲・ローカル・常に保持を描き分ける | [通常](../../src/cloud.rs) [GPUI1](../../src/cloud.rs) [GPUI2](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-07"></a>16-07 | 同期中と各種待機中の区別 | 要検証 | 待機3種と同期中の模擬値を与え画像と説明を照合 | 実同期中・待機中の切替と一時状態を照合 | [通常](../../src/cloud.rs) [GPUI1](../../src/cloud.rs) [GPUI2](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-08"></a>16-08 | 同期エラーと状態取得失敗の区別 | 要検証 | 模擬7・未知値・取得失敗でバッジとホバー説明を比較 | 同期エラーと取得不可の表示を実アカウントで照合 | [通常](../../src/cloud.rs) [GPUI1](../../src/cloud.rs) [GPUI2](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-09"></a>16-09 | 共有状態の表示 | 対応 | プロバイダー共有とWindows共有の有無を4通り模擬する | 共有フラグに応じ人型を追加 | [通常](../../src/cloud.rs) [GPUI](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-10"></a>16-10 | 複数バッジの整合性 | 要検証 | 模擬ベクトルの個数を変え上限と欠落を調べる | 共有あり・なしでチェックの見かけの径と中央を倍率別に比較 | [通常](../../src/cloud/native.rs) [GPUI](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-11"></a>16-11 | 同期と追加バッジの順序 | 対応 | プロパティ順序を反転した2つの模擬ストアを表示 | 状態と追加記号の順序・狭幅での表示を制御 | [通常](../../src/cloud/native.rs) [GPUI](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-12"></a>16-12 | 状態列の幅とアイコンの寸法・配置 | 要検証 | 模擬バッジ3個の行を狭幅と拡大時で比較 | 列を最小幅にし100～200%でバッジの欠けを比較 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L361) |
| <a id="gp-16-13"></a>16-13 | OneDrive固有の右クリック操作 | 要検証 | 同期下の検証用ファイルで拡張と従来の両方を比較 | 実プロバイダーで常に保持・空き領域確保・共有を照合 | [通常](../../src/shell/menu/extensions.rs) [GPUI](../../src/gpui/menu.rs#L125) |
| <a id="gp-16-14"></a>16-14 | 同期状態だけが変わったときの一覧更新 | 要検証 | 模擬状態を表示したまま同一ファイルのShell状態だけを変え更新までの時間を測る | 名前とサイズが不変の同期状態更新を実機で確認 | [通常](../../src/overlay.rs) [GPUI1](../../src/gpui/watch.rs#L151) [GPUI2](../../src/gpui/listing.rs#L193) |

<a id="group-17"></a>

## 17 タグ

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-17-01"></a>17-01 | 初回の標準タグ | 部分対応 | 新規DBだけ標準タグを用意 | 保存タグの読込あり。新規DBの標準タグ自動作成と異なる | [通常](../../src/tags/sqlite.rs) [GPUI1](../../src/gpui/profile.rs#L626) [GPUI2](../../src/gpui/profile/tag_import.rs#L123) |
| <a id="gp-17-02"></a>17-02 | 新規作成とキー生成 | 対応 | 同じ名前と空白・ハイフン違いを順に作成 | 新規名を解決しキーを作成 | [通常](../../src/tags.rs) [GPUI](../../src/gpui/profile.rs#L529) |
| <a id="gp-17-03"></a>17-03 | 日本語の固定キーと改名 | 対応 | 品質 QAを作成し検証へ改名、SQLiteを再読込 | 名前変更と固定キーを分離し日本語タグのタブを保持 | [通常](../../src/tags/sqlite.rs) [GPUI](../../src/gpui/profile/tag_edit.rs#L91) |
| <a id="gp-17-04"></a>17-04 | 色と表示順の編集 | 部分対応 | 色と任意の表示順を編集して再表示 | 色の切替・既存順の保持あり。任意順の編集に差 | [通常](../../src/view/tags.rs) [GPUI1](../../src/gpui/profile/tag_edit.rs#L99) [GPUI2](../../src/gpui/profile/tag_edit.rs#L198) |
| <a id="gp-17-05"></a>17-05 | 単一ファイルへの付与 | 対応 | 1件の右クリックからタグを選択 | 選択項目の付与を切替 | [通常](../../src/context_menu.rs) [GPUI](../../src/gpui/profile/tag_edit.rs#L142) |
| <a id="gp-17-06"></a>17-06 | 大小表記が混在するタグ解除 | 要検証 | scripts/probe-tag-integrity.py の mixed_case | 大小表記と同名別親を混ぜて解除対象を照合 | [通常](../../src/tags.rs) [GPUI](../../src/gpui/profile/tag_edit.rs#L118) |
| <a id="gp-17-07"></a>17-07 | 複数選択の一括操作 | 対応 | 2件の片方だけに付けてから両方を右クリック | 選択集合の付与と確認付き一括解除 | [通常](../../src/context_menu.rs) [GPUI1](../../src/gpui/profile/tag_edit.rs#L142) [GPUI2](../../src/gpui/special/menu.rs#L152) |
| <a id="gp-17-08"></a>17-08 | 使用中・システムタグの削除保護 | 対応 | 私有割当あり・なしで定義削除 | 使用中と保護対象を確認して削除を禁止 | [通常](../../src/tags/sqlite.rs) [GPUI](../../src/gpui/profile/tag_edit.rs#L191) |
| <a id="gp-17-09"></a>17-09 | タグによる一覧 | 部分対応 | 複数の場所のタグ付きファイルを一覧表示して操作 | フルパス一覧で複数選択・実体操作あり。専用表の操作範囲に差 | [通常](../../src/app/tag_view.rs) [GPUI1](../../src/gpui/special.rs#L915) [GPUI2](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-17-10"></a>17-10 | タグ検索・管理からの一覧 | 対応 | 日本語のタグ名とパスの一部で検索 | 管理・検索側から該当タグを開ける | [通常](../../src/tags.rs) [GPUI1](../../src/gpui/panels.rs#L819) [GPUI2](../../src/gpui/panels.rs#L397) |
| <a id="gp-17-11"></a>17-11 | tag: 仮想パス識別 | 対応 | 記号を含むキーの履歴で戻る・進む | tag:と日本語キーを仮想パスとして照合 | [通常](../../src/navigation.rs) [GPUI1](../../src/navigation.rs) [GPUI2](../../src/gpui/special.rs#L474) |
| <a id="gp-17-12"></a>17-12 | タグタブの保存と再読込 | 対応 | 左13枚目をtag:品質にして往復 | 通常・左右分割でタグタブを再読込し選択とロックを維持 | [通常](../../src/interop/tabs.rs) [GPUI1](../../src/gpui/profile.rs#L133) [GPUI2](../../src/gpui/profile.rs#L840) |
| <a id="gp-17-13"></a>17-13 | リネーム・移動後のタグ追従 | 対応 | 親フォルダーを改名・移動・Undoし各割当を比較 | 確定した移動・改名・Undo・Redoに割当が追随 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/profile.rs#L556) [GPUI2](../../src/gpui/profile.rs#L562) |
| <a id="gp-17-14"></a>17-14 | 削除後の元パスとの整合 | 方式差 | タグ付きファイルをごみ箱に移し、復元して再表示 | 欠落を非表示にして登録を保持。復元後に再表示する | [通常](../../src/journal.rs) [GPUI](../../src/gpui/special/tag_files.rs#L69) |
| <a id="gp-17-15"></a>17-15 | 別窓の古いタグ編集 | 対応 | scripts/probe-tag-integrity.py の stale_draft | 同一プロセスの別窓での変更を確認時に再検査 | [通常](../../src/view/tags.rs) [GPUI](../../src/gpui/profile/tag_edit.rs#L79) |
| <a id="gp-17-16"></a>17-16 | 古いタグ付きパスの補正 | 要検証 | 引用符を含む合成割当行をタグタブで開く | 引用符や旧形式で登録されたパスの補正範囲を照合 | [通常](../../src/tags/sqlite.rs) [GPUI1](../../src/gpui/profile/tag_import.rs#L123) [GPUI2](../../src/gpui/profile.rs#L626) |
| <a id="gp-17-a19"></a>17-A19 | タグ結果の全選択と複数コピー・切り取り | 対応 | タグ結果を全選択しコピー・切り取り | 実ファイルを解決しタグ解除と切り分ける | [通常](../../src/app/tag_view/batch.rs) [GPUI1](../../src/gpui/special.rs#L731) [GPUI2](../../src/gpui/special/menu.rs#L175) |
| <a id="gp-17-a20"></a>17-A20 | タグ結果でのF2と同名再試行 | 対応 | 同名への改名失敗後に名前を修正 | 1件の末尾名だけを編集。重複後も同じ実体なら入力を保つ | [通常](../../src/app/tag_view/rename.rs) [GPUI1](../../src/gpui/operations.rs#L566) [GPUI2](../../src/gpui/operations.rs#L656) |
| <a id="gp-17-a21"></a>17-A21 | タグ結果でのごみ箱移動とUndo | 対応 | タグ結果からごみ箱に移し取り消す | 実体確認後に削除し復元時にタグを再表示 | [通常](../../src/app/tag_view.rs) [GPUI1](../../src/gpui/operations.rs#L484) [GPUI2](../../src/gpui/special/tag_files.rs#L167) |
| <a id="gp-17-a22"></a>17-A22 | タグ結果での完全削除 | 対応 | 複数の親にまたがる合成データでShift+Delete | Shift+Deleteで既定は取消。別親の同名差し替えを検出 | [通常](../../src/app/tag_view/batch.rs) [GPUI](../../src/gpui/operations.rs#L484) |
| <a id="gp-17-a23"></a>17-A23 | タグ結果の選択先へ貼り付け | 対応 | タグ結果の実フォルダーを選択して貼り付ける | 実フォルダー1件を選択。宛先とクリップボードの更新を照合 | [通常](../../src/app/tag_view.rs) [GPUI1](../../src/gpui/operations.rs#L461) [GPUI2](../../src/gpui/operations/transfer.rs#L336) |
| <a id="gp-17-a24"></a>17-A24 | タグ結果からの矩形選択 | 未対応 | タグ結果の余白からドラッグして選択 | 通常一覧と異なりタグ結果での矩形ドラッグがない | [通常](../../src/view/tags.rs) [GPUI](../../src/gpui/special.rs#L915) |
| <a id="gp-17-a25"></a>17-A25 | タグ結果間の名前へのドロップ | 未対応 | タグ結果のフォルダー名へ内部ドラッグ | タグ結果の実フォルダー名への内部ドロップ経路がない | [通常](../../src/app/tag_view/drag.rs) [GPUI1](../../src/gpui/dnd.rs#L352) [GPUI2](../../src/gpui/special.rs#L915) |
| <a id="gp-17-a26"></a>17-A26 | タグ結果への外部ドロップ | 未対応 | 別アプリからタグ結果の実フォルダー名へドロップ | 仮想一覧で受け入れを制限。通常版は実フォルダー名に受け入れる | [通常](../../src/app/tag_view/drag.rs) [GPUI](../../src/gpui/dnd.rs#L352) |
| <a id="gp-17-a27"></a>17-A27 | タグ結果複数選択でEnterを抑止 | 部分対応 | タグ結果で複数選択中はEnterで開かない | GPUIは選択中の現在行または先頭を使う分岐あり。通常版は単一に限定 | [通常](../../src/app/tag_view.rs) [GPUI](../../src/gpui/special.rs#L791) |
| <a id="gp-17-a46"></a>17-A46 | タグ結果でAlt+Enter | 部分対応 | 選択項目のプロパティを開く | 特殊一覧が通常のプロパティ操作より先にEnterを受け取る。Altを区別せず、対象があれば開く処理へ進み得る | [通常1](../../src/app.rs#L4225) [通常2](../../src/app/tag_view.rs#L194) [GPUI1](../../src/gpui/mod.rs#L468) [GPUI2](../../src/gpui/special.rs#L791) |
| <a id="gp-17-a47"></a>17-A47 | タグ結果から外部アプリへドラッグ | 未対応 | タグ付きの実体を外部へコピーとして渡す | 専用行に外部ドラッグ開始処理がない。クリップボードのコピーは可能 | [通常](../../src/app/tag_view/drag.rs#L76) [GPUI1](../../src/gpui/special.rs#L1059) [GPUI2](../../src/gpui/dnd.rs#L355) |
| <a id="gp-17-a48"></a>17-A48 | タグ結果の単一ファイルでアプリを指定 | 未対応 | ファイル1件のメニューから開くアプリを選択 | 通常の一覧には候補があるがタグ結果の専用メニューにはない | [通常](../../src/app/tag_view.rs#L108) [GPUI](../../src/gpui/special/menu.rs#L50) |
| <a id="gp-17-a49"></a>17-A49 | タグ結果のフォルダー専用操作 | 未対応 | 単一フォルダーを別窓やターミナルで開く、ピン留めする | 選択先への貼り付けはあるが、これらの個別操作が専用メニューにない | [通常](../../src/app/tag_view.rs#L475) [GPUI](../../src/gpui/special/menu.rs#L50) |

<a id="group-18"></a>

## 18 検索

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-18-01"></a>18-01 | 検索欄と対象フォルダー | 対応 | 子にしかない名前を検索し次に重い一覧を開いてすぐ入力 | 一覧内の検索を現在のタブに限定 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/toolbar.rs#L309) [GPUI2](../../src/gpui/model.rs#L642) |
| <a id="gp-18-02"></a>18-02 | ファイル名の部分一致と英字の大小 | 対応 | 異なる大小のReportを2件用意してreportで検索 | 共通の絞り込み処理で大小文字と部分一致を判定 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-18-03"></a>18-03 | フォルダー名と種別条件 | 対応 | 同名接頭辞のファイルとフォルダーを作り両方残るか確認 | ファイル・フォルダー・すべてを切替 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/toolbar.rs#L250) [GPUI2](../../src/gpui/model.rs#L832) |
| <a id="gp-18-04"></a>18-04 | 拡張子だけの検索 | 対応 | 通常のTXTと表示名が名前でExtensionが..Xyzの合成行をxyzで比較 | 拡張子パターンを同じ絞り込み処理で評価 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-18-05"></a>18-05 | ワイルドカード | 対応 | Report2とreport10に対しR*ort?.txtを入力 | ワイルドカードと対象種別を併用可能 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-18-06"></a>18-06 | 日本語とUnicode | 対応 | 写真😀とA＋結合リング、Åの混在を比較 | 日本語・Unicodeの検索文字を共通処理に渡す | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-18-07"></a>18-07 | 空白を含む条件 | 対応 | 資料 1と資料1に対して前後全角空白付きの資料 1を検索 | 空白を含む条件も共通処理で比較 | [通常](../../src/entries.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/entries.rs) |
| <a id="gp-18-08"></a>18-08 | 条件変更と監視による更新 | 対応 | 合成一覧で条件をaからabに変更し別経路でab.txtを追加 | 監視後に表示条件を再適用 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/watch.rs#L567) [GPUI2](../../src/gpui/model.rs#L832) |
| <a id="gp-18-09"></a>18-09 | 検索の取消と0件表示 | 対応 | 存在しない名前を検索、検索欄でEscape | 空結果と検索キャンセルを区別 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L379) [GPUI2](../../src/gpui/view.rs#L546) |
| <a id="gp-18-10"></a>18-10 | 検索確定と先頭行への移動 | 対応 | 2件以上絞ってEnterの直後に下キー | 確定待ちの有効な結果だけ先頭に移動 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L642) [GPUI2](../../src/gpui/model.rs#L578) |
| <a id="gp-18-11"></a>18-11 | 検索結果を操作する範囲 | 対応 | txtとjpg混在で*.txtを検索後に選択コマンドを実行し件数確認 | 表示順に選択項目を取得し結果外を含めない | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L679) |
| <a id="gp-18-12"></a>18-12 | 改名した名前が検索から外れる場合 | 要検証 | テスト用a.txtをaで検索しb.txtに改名 | 改名で絞り込み対象外になった際の次の選択を比較 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/operations.rs#L853) [GPUI2](../../src/gpui/model.rs#L578) |
| <a id="gp-18-13"></a>18-13 | 検索終了時の選択とスクロール | 要検証 | 1件に絞ってその行を選び検索欄の解除ボタンを押す | 絞り込み解除後の起点と表示位置を比較 | [通常](../../src/app.rs) [GPUI](../../src/gpui/watch.rs#L271) |
| <a id="gp-18-14"></a>18-14 | フォルダー移動・戻る・F5での条件 | 要検証 | 資料?.txtで親子を移動して戻る・進む・F5 | 移動・戻る・更新を続けたときの条件の残し方を対照 | [通常](../../src/app.rs) [GPUI](../../src/gpui/model.rs#L427) |
| <a id="gp-18-15"></a>18-15 | アプリ再起動と検索条件 | 対応 | 独立設定で0件の検索語を残し再起動 | タブ単位の表示条件を専用セッションへ保存 | [通常](../../src/session.rs) [GPUI](../../src/gpui/profile.rs#L840) |
| <a id="gp-18-16"></a>18-16 | 大量項目の検索と中断 | 対応 | 10万件の合成名で絞り込み中に条件変更し最後の名前を確認 | 大量データをワーカーで処理し古い結果を取り消す | [通常](../../src/app.rs) [GPUI1](../../src/gpui/model.rs#L832) [GPUI2](../../src/gpui/model.rs#L379) |

<a id="group-19"></a>

## 19 設定画面

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-19-01"></a>19-01 | 設定の確定・取消 | 対応 | 罫線変更後にEscと閉じるを比較 | 下書きを全ページで確定または破棄。言語は別扱い | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/settings.rs#L357) [GPUI2](../../src/gpui/settings.rs#L407) |
| <a id="gp-19-02"></a>19-02 | 一般・表示言語 | 方式差 | 言語を変更して保存し再起動を確認 | 通常版の再起動確認に対し開いている窓に即時反映 | [通常](../../src/language.rs) [GPUI](../../src/gpui/settings.rs#L378) |
| <a id="gp-19-03"></a>19-03 | 一般・サイドバー余白開閉 | 対応 | 切替前後に項目と余白をクリック | サイドバー余白クリックの動作を設定可能 | [通常](../../src/view/sidebar.rs) [GPUI](../../src/gpui/settings.rs#L433) |
| <a id="gp-19-04"></a>19-04 | 一般・二本指履歴スワイプ | 対応 | 設定を有効化し二本指の水平と斜め移動を比較 | 2本指の履歴移動を切替。実入力は04-15 | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/settings.rs#L433) [GPUI2](../../src/gpui/general.rs#L144) |
| <a id="gp-19-05"></a>19-05 | 一般・非表示タブ更新と閾値 | 未対応 | 自動更新の3方式と停止する枚数を選択 | 非表示タブ監視の常時・枚数閾値・停止の設定がない | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/settings.rs#L433) [GPUI2](../../src/gpui/watch.rs#L211) |
| <a id="gp-19-06"></a>19-06 | 外観・テーマとプリセット | 対応 | 副色だけ変更した合成JSONを再読込 | システム・ライト・ダークと配色を選択 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/settings.rs#L528) |
| <a id="gp-19-07"></a>19-07 | 外観・背景配置 | 対応 | 右下に背景を合わせ再読込 | 画像の選択と位置・拡縮を設定 | [通常](../../src/background.rs) [GPUI](../../src/gpui/background.rs#L323) |
| <a id="gp-19-08"></a>19-08 | 外観・不透明度 | 対応 | 0.125を読込み値を確認 | 透明度を調整して下書きに反映 | [通常](../../src/background.rs) [GPUI](../../src/gpui/background.rs#L189) |
| <a id="gp-19-09"></a>19-09 | 外観・コマンド欄の表示 | 対応 | オンで閉じてコマンド入力し再起動 | コマンド欄の表示を切替 | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/settings.rs#L528) [GPUI2](../../src/gpui/view.rs#L183) |
| <a id="gp-19-10"></a>19-10 | 一覧・密度切替 | 対応 | 複数タブで3設定を順に適用 | 密度設定を行高と文字に反映 | [通常](../../src/app.rs) [GPUI1](../../src/gpui/settings.rs#L603) [GPUI2](../../src/gpui/columns/display.rs#L179) |
| <a id="gp-19-11"></a>19-11 | 一覧・縦横罫線 | 対応 | 縦横それぞれオン・オフし再起動 | 横線・縦線を個別切替 | [通常](../../src/view.rs) [GPUI](../../src/gpui/settings.rs#L603) |
| <a id="gp-19-12"></a>19-12 | 一覧・フォルダー優先モード | 対応 | Explorer式降順でファイルを追加 | フォルダー先頭とExplorer順を選択 | [通常](../../src/app.rs) [GPUI](../../src/gpui/settings.rs#L603) |
| <a id="gp-19-13"></a>19-13 | 一覧・行選択範囲 | 対応 | falseで起動しサイズ列をクリック | 名前列だけと行全体の選択範囲を指定 | [通常](../../src/interop/preferences.rs) [GPUI](../../src/gpui/settings.rs#L603) |
| <a id="gp-19-14"></a>19-14 | 一覧・日時書式の見本 | 対応 | 日時設定を順次切り替える | 日時書式を例と共に選ぶ | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/settings.rs#L603) [GPUI2](../../src/dates.rs) |
| <a id="gp-19-15"></a>19-15 | 一覧・タブ配置と挿入位置設定 | 対応 | 一覧ページでタブ配置を探し縦で追加 | 縦横と縦タブ追加位置を設定可能 | [通常](../../src/view/title.rs) [GPUI1](../../src/gpui/settings.rs#L603) [GPUI2](../../src/gpui/tabs.rs#L355) |
| <a id="gp-19-16"></a>19-16 | ホーム・ウィジェットと件数 | 対応 | 上限を1にして各欄を順次無効化 | ホームの区画と履歴上限を指定 | [通常](../../src/view/home.rs) [GPUI1](../../src/gpui/settings.rs#L786) [GPUI2](../../src/gpui/settings.rs#L722) |
| <a id="gp-19-17"></a>19-17 | 右クリック設定・よく使う操作 | 対応 | 同時に3件追加して並べ替える | よく使う操作の設定を項目の表示順に反映 | [通常](../../src/view/preferences.rs) [GPUI1](../../src/gpui/menu.rs#L57) [GPUI2](../../src/gpui/panels.rs#L507) |
| <a id="gp-19-18"></a>19-18 | 設定窓の配置保存 | 部分対応 | 設定画面の位置を変更し再度開く | 親内に収める方式。通常版の設定画面専用の位置復元に差 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/settings.rs#L874) |
| <a id="gp-19-19"></a>19-19 | 操作バー編集・履歴の限定 | 要検証 | 操作バーの1項目を非表示にして再読込 | 操作バー編集と再起動後の表示順・履歴の保存を比較 | [通常](../../src/preferences/toolbar.rs) [GPUI](../../src/gpui/toolbar.rs#L480) |
| <a id="gp-19-a28"></a>19-A28 | ガイドと更新履歴の言語切替 | 対応 | 言語を変更しガイドと履歴を表示 | 設定から8言語の本文を切替。通常版資料である旨を明示 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/help.rs#L12) |
| <a id="gp-19-a29"></a>19-A29 | 更新履歴本文の選択とコピー | 要検証 | 履歴本文をドラッグしてコピー | 文章の範囲選択・コピーと背面一覧のドラッグ抑止を実窓比較 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/help.rs#L109) |
| <a id="gp-19-a30"></a>19-A30 | 操作バーの狭幅時の退避 | 対応 | 分割して操作バーを狭くし隠れた項目を操作 | 狭い場合も絞り込みと追加メニューを維持 | [通常](../../src/view/toolbar.rs) [GPUI](../../src/gpui/toolbar.rs#L309) |
| <a id="gp-19-a50"></a>19-A50 | 設定をAlt+F4で閉じる | 対応 | 本体を残し、設定だけ確定して閉じる | ウィンドウの終了要求で設定を先に確定して本体終了を抑止 | [通常1](../../src/desktop.rs#L750) [通常2](../../src/view/preferences.rs#L221) [GPUI](../../src/gpui/window.rs#L157) |
| <a id="gp-19-a51"></a>19-A51 | 設定の位置・サイズを手動変更 | 未対応 | 上端で移動し、右下で拡縮。上端のダブルクリックで標準配置に戻す | 親の大きさに応じた中央配置で、手動移動・拡縮がない | [通常1](../../src/view/preferences.rs#L68) [通常2](../../src/view/preferences.rs#L277) [GPUI](../../src/gpui/settings.rs#L1039) |

<a id="group-20"></a>

## 20 テーマ・表示

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-20-01"></a>20-01 | ライト時の一覧とヘッダーの色 | 対応 | ライトで通常一覧を開き列見出しと本文を比較 | ライト用の背景・選択・見出し色を設定 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/view.rs#L39) [GPUI2](../../src/gpui/columns.rs#L406) |
| <a id="gp-20-02"></a>20-02 | ダーク時の一覧と確認画面 | 対応 | ダークの分割画面で書庫上書き確認を開いて中止 | 暗色の背景と確認ダイアログにテーマを適用 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/view.rs#L39) [GPUI2](../../src/gpui/operations.rs#L1000) |
| <a id="gp-20-03"></a>20-03 | システムテーマ切替の即時反映 | 要検証 | 専用環境でシステム追従を指定しライトとダークを往復 | システム設定を変更し既存窓の再描画タイミングを確認 | [通常](../../src/app.rs) [GPUI](../../src/gpui/view.rs#L702) |
| <a id="gp-20-04"></a>20-04 | テーマカラーとアクセント描画 | 対応 | 赤系を選択し一覧・選択タブ・進捗の配色を比較 | テーマから選択・ホバー・強調色を算出 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/view.rs#L95) [GPUI2](../../src/gpui/listing.rs#L523) |
| <a id="gp-20-05"></a>20-05 | 背景画像の配置と拡縮 | 対応 | 専用画像を右下半分に配置してウィンドウを伸縮 | 共通の画像配置規則を使用 | [通常](../../src/background.rs) [GPUI1](../../src/gpui/background.rs#L168) [GPUI2](../../src/background_design.rs) |
| <a id="gp-20-06"></a>20-06 | 背景画像の透明度 | 対応 | 専用の共有値で0、0.125、1を比較 | 背景だけに透明度を適用 | [通常](../../src/background.rs) [GPUI](../../src/gpui/background.rs#L168) |
| <a id="gp-20-07"></a>20-07 | 複数ウィンドウの識別枠 | 対応 | 隔離した2窓の一方を閉じ他方の枠を観察 | 複数窓の識別番号と色枠を更新 | [通常](../../src/desktop/identity.rs) [GPUI1](../../src/gpui/window.rs#L121) [GPUI2](../../src/window_identity.rs) |
| <a id="gp-20-08"></a>20-08 | 一覧アイコンと文字の位置 | 要検証 | フォルダー、txt、zipを詳細で同時表示 | 拡大率別に行の上端・下端とアイコンの中心を比較 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-20-09"></a>20-09 | 文字倍率と行の高さ | 対応 | 中央まで送りCtrl＋ホイールを両方向に繰り返す | 文字拡大と行・画像寸法を同時更新 | [通常](../../src/app.rs) [GPUI](../../src/gpui/columns/display.rs#L157) |
| <a id="gp-20-10"></a>20-10 | 表示密度ごとの寸法 | 対応 | 複数タブの詳細を開いて密度を3段階変更 | 共通密度設定で行ごとの寸法を決定 | [通常](../../src/preferences.rs) [GPUI1](../../src/gpui/columns/display.rs#L203) [GPUI2](../../src/preferences/density.rs) |
| <a id="gp-20-11"></a>20-11 | グリッド線の重なりと濃度 | 要検証 | 縦横両方をオンにして選択行と非選択行を比較 | 縦横線の交点・ヘッダーとの二重線を明暗で比較 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-20-12"></a>20-12 | 行ホバーと複数行の選択表示 | 対応 | 2件選択しうち1件だけにポインターを置く | 非選択のホバーと複数選択の背景を区別 | [通常](../../src/view.rs) [GPUI](../../src/gpui/listing.rs#L523) |
| <a id="gp-20-13"></a>20-13 | 複数選択時のフォーカス表示 | 対応 | 詳細でSample2を選んでShift＋下、ポインターを外して主行を確認 | 詳細一覧で選択と現在行の枠を分離 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/list_keys.rs#L6) [GPUI2](../../src/gpui/listing.rs#L523) |
| <a id="gp-20-14"></a>20-14 | 無効なボタンとツールチップ | 要検証 | 履歴先頭と末尾で戻る・進むにポインターを置く | 無効時の押下抑止とヒントの可読性を確認 | [通常](../../src/view.rs) [GPUI](../../src/gpui/toolbar.rs#L197) |
| <a id="gp-20-15"></a>20-15 | 詳細の余剰幅と狭いペインの表示 | 対応 | 幅1024の通常表示と縦タブ分割で境界位置を比較 | 末尾余白からの矩形選択に配慮 | [通常](../../src/view.rs) [GPUI1](../../src/gpui/columns.rs#L243) [GPUI2](../../src/gpui/columns.rs#L277) |
| <a id="gp-20-16"></a>20-16 | 縦タブ下と一覧下の横バー | 要検証 | 長いフォルダー名で縦タブを狭め左右の下端を確認 | 狭い左右ペインで縦タブ下と一覧下のスクロールバーを比較 | [通常](../../src/view/tabs/titles.rs) [GPUI1](../../src/gpui/listing.rs#L1018) [GPUI2](../../src/gpui/tabs.rs#L1166) |
| <a id="gp-20-17"></a>20-17 | 右クリックメニューの描画 | 方式差 | 独自メニューと従来のWindowsメニューを使い分ける | 独自メニューをGPUIで描画し従来メニューも選べる | [通常](../../src/context_menu/theme.rs) [GPUI1](../../src/gpui/panels.rs#L1019) [GPUI2](../../src/gpui/menu.rs#L125) |
| <a id="gp-20-18"></a>20-18 | 設定ダイアログの占有領域 | 方式差 | 小さい親ウィンドウでも設定の本文とボタンを操作 | 親内に収まる大きさとスクロールで各項目を表示 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/settings.rs#L874) |
| <a id="gp-20-19"></a>20-19 | 書庫上書き確認の情報配置 | 要検証 | 専用の衝突書庫で確認画面まで進みキャンセル | 置換時のサイズ・日時・回答位置を狭幅と長い名前で比較 | [通常](../../src/archive/overwrite.rs) [GPUI](../../src/gpui/packing/question.rs#L71) |

<a id="group-21"></a>

## 21 多言語

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-21-01"></a>21-01 | 8言語のリソース選択 | 対応 | languages.ps1を実行 | 8言語の画面リソースとガイドを利用 | [通常](../../src/language.rs) [GPUI1](../../src/gpui/profile.rs#L168) [GPUI2](../../src/gpui/help.rs#L12) |
| <a id="gp-21-02"></a>21-02 | 言語コード正規化・欠落時の表示 | 対応 | タグ編集と辞書外ラベルを確認 | 言語コード解決と既定文言への復帰を共用 | [通常](../../src/language.rs) [GPUI](../../src/language.rs) |
| <a id="gp-21-03"></a>21-03 | エラー・引数診断 | 部分対応 | 言語切替後に起動引数と操作失敗時の案内を確認 | GPUI固有の起動失敗など日本語固定の経路あり | [通常](../../src/app/commands.rs) [GPUI1](../../src/gpui/window.rs#L23) [GPUI2](../../src/gpui/mod.rs#L547) |
| <a id="gp-21-04"></a>21-04 | メニュー・ヒント・入力例 | 部分対応 | 8言語でメニュー、ヒント、入力例を表示 | 表示翻訳あり。GPUI独自の補足と入力例に固定文言あり | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/panels.rs#L989) |
| <a id="gp-21-05"></a>21-05 | 翻訳の置換パラメーター | 対応 | 辞書の行と引数集合を検査 | 共通の引数置換で件数やパスを挿入 | [通常](../../src/language.rs) [GPUI](../../src/language.rs) |
| <a id="gp-21-06"></a>21-06 | 日時の地域表記 | 要検証 | 地域と言語を別にした環境で過去日を比較 | 起動中の地域変更とプロパティの日時を比較 | [通常](../../src/dates.rs) [GPUI1](../../src/dates.rs) [GPUI2](../../src/gpui/listing.rs#L53) |
| <a id="gp-21-07"></a>21-07 | 数値の区切り・サイズ単位 | 要検証 | 2行を選択し列と合計を比べる | 詳細行・容量・転送速度で異なる地域の区切りと単位を確認 | [通常](../../src/entries.rs) [GPUI1](../../src/entries.rs) [GPUI2](../../src/gpui/view.rs#L425) |
| <a id="gp-21-08"></a>21-08 | 翻訳による設定・ダイアログの切れ | 要検証 | 各言語の隔離設定で小窓を起動 | 長文言語で設定・書庫・上書きダイアログの切れを確認 | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/settings.rs#L786) |

<a id="group-22"></a>

## 22 UI Automation・操作支援

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-22-01"></a>22-01 | 一覧のAutomationId・Name | 対応 | UIAでSample2.txtを探索 | 左右の一覧IDと行名・位置をUIAで取得 | [通常1](../../src/view.rs) [通常2](../../src/view/accessibility.rs) [GPUI1](../../src/gpui/accessibility.rs#L223) [GPUI2](../../src/gpui/accessibility.rs#L237) |
| <a id="gp-22-02"></a>22-02 | ControlType・Grid・Table | 部分対応 | ごみ箱の6列を支援技術で識別する | 通常版のごみ箱は6列の表。GPUIは一覧と行をListBoxとListBoxOptionで公開 | [通常1](../../src/view.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/accessibility.rs#L223) |
| <a id="gp-22-03"></a>22-03 | SelectionとSelectionItem | 部分対応 | 選択を置き換える操作と追加する操作を区別 | 選択と追加解除を確認。SelectとAddToSelectionの区別に制約 | [通常1](../../src/view.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/accessibility.rs#L237) |
| <a id="gp-22-04"></a>22-04 | ボタンの名前と操作可能性 | 要検証 | 要素番号指定で展開し再収納 | ボタンの役割と名前あり。全コマンドのInvoke可否を確認 | [通常1](../../src/view/sidebar.rs) [通常2](../../src/view/accessibility.rs) [GPUI1](../../src/gpui/operations.rs#L1000) [GPUI2](../../src/gpui/toolbar.rs#L197) |
| <a id="gp-22-05"></a>22-05 | Tab順とキーボードフォーカス | 要検証 | TabとShift＋Tabで巡回 | キーボードだけで全ダイアログを往復できるか確認 | [通常1](../../src/view/sidebar.rs) [通常2](../../src/view/accessibility.rs) [GPUI1](../../src/gpui/input.rs#L444) [GPUI2](../../src/gpui/accessibility.rs#L157) |
| <a id="gp-22-06"></a>22-06 | ScrollとVirtualizedItem | 要検証 | 長い一覧の外部検索 | 表示外行のScroll・VirtualizedItem操作と再取得を照合 | [通常1](../../src/view/scroll.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/accessibility.rs#L237) |
| <a id="gp-22-07"></a>22-07 | ToggleとExpandCollapse | 対応 | 設定の全般で役割照会 | 設定スイッチの往復とグループの開閉をUIAで確認 | [通常1](../../src/view/preferences.rs) [通常2](../../src/view/accessibility.rs) [GPUI1](../../src/gpui/settings.rs#L173) [GPUI2](../../src/gpui/tabs.rs#L1166) |
| <a id="gp-22-08"></a>22-08 | ValueとIMEの露出 | 部分対応 | 編集中の入力欄の値と編集可能範囲を確認 | 入力名と値を公開しパスワードは隠す。読上げ側からの編集範囲は限定 | [通常1](../../src/view/rename.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/input.rs#L444) |
| <a id="gp-22-09"></a>22-09 | UIAイベント・スクリーンリーダー | 要検証 | 分割からタグ管理を開き再照会 | Narratorで選択・編集・モーダル終了後の読み上げ順を確認 | [通常1](../../src/view.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/accessibility.rs#L24) |
| <a id="gp-22-10"></a>22-10 | ハイコントラスト | 要検証 | OSの高コントラスト専用試験機 | コントラスト配色あり。実OSテーマで個々の識別とフォーカスを確認 | [通常1](../../src/view.rs) [通常2](../../src/view/accessibility.rs) [GPUI](../../src/gpui/contrast.rs#L31) |
| <a id="gp-22-a35"></a>22-A35 | 操作中のモーダル背面へのUIA要求 | 対応 | ダイアログ表示中に背面の操作を要求 | 設定表示中の背面タブ選択を抑止 | [通常](../../src/view/accessibility.rs) [GPUI](../../src/gpui/accessibility.rs#L124) |

<a id="group-23"></a>

## 23 設定・セッション・DB

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-23-01"></a>23-01 | ローカル共有先と隔離指定 | 方式差 | 通常はFastExplorerの共通設定、明示指定で隔離 | 既定の保存先は専用ディレクトリ。環境変数でテスト先を分離可能 | [通常](../../src/interop/mod.rs) [GPUI](../../src/gpui/profile.rs#L93) |
| <a id="gp-23-02"></a>23-02 | StoreとMSIXでの保存先 | 対象外 | 比較対象外 | GPUI同梱を含むStoreパッケージは今回の通常版基準外 | [通常](../../src/interop/mod.rs) [GPUI](../../src/gpui/profile.rs#L93) |
| <a id="gp-23-03"></a>23-03 | 共有設定JSONと未知キー保持 | 部分対応 | 共有JSONの未知キーを残して既知項目を更新 | 初回に既知項目を取込。共有原本を保持し専用JSONだけ更新 | [通常](../../src/interop/mod.rs) [GPUI1](../../src/gpui/profile.rs#L242) [GPUI2](../../src/gpui/profile.rs#L397) |
| <a id="gp-23-04"></a>23-04 | お気に入りJSONの編集 | 部分対応 | 既存IDと未知項目を維持してfavorites.jsonを更新 | 編集可能だがfavorites.jsonへ書き戻さない | [通常](../../src/interop/mod.rs) [GPUI1](../../src/gpui/profile.rs#L669) [GPUI2](../../src/gpui/panels.rs#L370) |
| <a id="gp-23-05"></a>23-05 | 既存お気に入りの初期化抑止 | 対応 | 空配列を先に保存して初回登録を実行 | 初回読込と専用設定の再開を区別し元の登録は保護 | [通常](../../src/interop/initial_favorites.rs) [GPUI](../../src/gpui/profile.rs#L242) |
| <a id="gp-23-06"></a>23-06 | 列表示順と専用列 | 部分対応 | 共通列の表示順と専用列を保存 | 共有の列指定を読めるが以後は専用キー | [通常](../../src/columns/shared.rs) [GPUI1](../../src/gpui/columns.rs#L124) [GPUI2](../../src/gpui/profile.rs#L840) |
| <a id="gp-23-07"></a>23-07 | フォルダー別列幅DB | 未対応 | 既存のフォルダー別の幅を共通DBから復元 | フォルダー別幅を専用JSONで保存。既存の列幅DBを継承しない | [通常](../../src/columns/shared.rs) [GPUI](../../src/gpui/columns.rs#L173) |
| <a id="gp-23-08"></a>23-08 | 列幅DBの読込失敗 | 未対応 | 幅DBがロック中なら再試行、破損なら通知 | 既存DBが読めない場合の案内・復旧も未接続。幅の継承は23-07 | [通常](../../src/settings.rs) [GPUI](../../src/gpui/columns.rs#L124) |
| <a id="gp-23-09"></a>23-09 | タグSQLiteスキーマと未来版拒否 | 部分対応 | タグDBの既知スキーマを読み、未来版を保護 | 共用タグの検証用コピーを読取。個人用割当の利用は対象外 | [通常](../../src/tags/sqlite.rs) [GPUI](../../src/gpui/profile/tag_import.rs#L123) |
| <a id="gp-23-10"></a>23-10 | SQLite同時書込と待機時間 | 未対応 | 共通DBのロック待ちと再読込を確認 | 検証DBに限定。通常版の運用DBへの同時書込経路なし | [通常](../../src/tags/sqlite.rs) [GPUI](../../src/gpui/profile/tag_writeback.rs#L34) |
| <a id="gp-23-11"></a>23-11 | フォルダー履歴と旧配列 | 対応 | 2窓から異なる順に同フォルダーへ訪問 | 旧履歴の配列と順位を初回に取り込む | [通常](../../src/interop/quick_access.rs) [GPUI1](../../src/gpui/profile.rs#L242) [GPUI2](../../src/interop/quick_access.rs) |
| <a id="gp-23-12"></a>23-12 | タブ・グループ・ロックの標準往復 | 対応 | 所属とロックを混在させて保存し再読込 | 並び・グループ・ロックと選択位置を専用設定で復元 | [通常](../../src/interop/tabs.rs) [GPUI1](../../src/gpui/profile.rs#L840) [GPUI2](../../src/gpui/profile.rs#L242) |
| <a id="gp-23-13"></a>23-13 | 孤立したグループID | 部分対応 | バックアップして孤立した所属を修復 | 警告と退避は可能。通常版の所属を修復する専用操作が不足 | [通常](../../src/interop/tabs.rs) [GPUI1](../../src/gpui/profile.rs#L745) [GPUI2](../../src/gpui/profile/close.rs#L99) |
| <a id="gp-23-14"></a>23-14 | 分割解除状態での非表示右ペインの読込み | 要検証 | 右タブを含む分割無効のJSONを読み、非表示右の配列と異常時の保存拒否を検査 | 閉じた右ペインの扱いを通常版と比較し次回分割時も確認 | [通常](../../src/interop/tabs.rs) [GPUI](../../src/gpui/profile.rs#L182) |
| <a id="gp-23-15"></a>23-15 | 未対応の仮想パス | 対応 | 中間タブにunknown:privateを挿入し選択位置を確認 | 未知の場所を検知し復元できるタブを残して上書きを止める | [通常](../../src/interop/tabs.rs) [GPUI](../../src/gpui/profile.rs#L133) |
| <a id="gp-23-16"></a>23-16 | 破損設定とお気に入りの保護 | 対応 | 2ファイルの片方を構文エラーにして保存を試す | 破損時に警告して既定値で上書きしない | [通常](../../src/interop/file.rs) [GPUI1](../../src/gpui/profile.rs#L242) [GPUI2](../../src/gpui/profile.rs#L397) |
| <a id="gp-23-17"></a>23-17 | UTF-8とUTF-16 BOM | 対応 | UTF-16LEとBEで保存し読込・更新 | 共有JSON読取処理でBOM付き入力を扱う | [通常](../../src/interop/file.rs) [GPUI](../../src/interop/file.rs) |
| <a id="gp-23-18"></a>23-18 | 多重起動時のセッション上書き防止 | 対応 | 同じ初期状態から窓Aの幅だけ変更し保存、窓Bでタブ追加後終了 | 競合を検出し未変更領域を残して保存 | [通常](../../src/interop/tabs.rs) [GPUI1](../../src/gpui/profile/merge.rs#L55) [GPUI2](../../src/gpui/profile.rs#L397) |
| <a id="gp-23-19"></a>23-19 | 旧Rustタグファイルの取り込み | 未対応 | 旧tags-v1.txtを一度だけ取り込む | 旧Rust専用タグファイルからの直接移行経路がない | [通常](../../src/tags/sqlite.rs) [GPUI](../../src/gpui/profile.rs#L242) |
| <a id="gp-23-a31"></a>23-A31 | 一覧のスクロール位置の復元 | 部分対応 | 再起動後の縦横の表示位置を比較 | 縦オフセットを記録。横位置の保存に差 | [通常](../../src/session.rs) [GPUI1](../../src/gpui/profile.rs#L840) [GPUI2](../../src/gpui/mod.rs#L54) |
| <a id="gp-23-a32"></a>23-A32 | プレビュー幅の復元 | 未対応 | プレビューの幅をタブごとに変えて再起動 | 画面内の幅変更可。タブごとの再起動時の幅復元なし | [通常](../../src/session.rs) [GPUI1](../../src/gpui/preview.rs#L190) [GPUI2](../../src/gpui/profile.rs#L840) |
| <a id="gp-23-a33"></a>23-A33 | 保護された設定からの別名退避 | 対応 | 保存停止中に現在のセッションを別名で退避 | 元のセッションを守り現在の状態を別の場所に保存 | [通常](../../src/interop/file.rs) [GPUI](../../src/gpui/profile/close.rs#L107) |
| <a id="gp-23-a34"></a>23-A34 | 保存失敗からの再試行 | 対応 | 書き込み競合の解消後に再保存 | 排他中の終了や置換拒否の後も原本を保持して再保存 | [通常](../../src/interop/file.rs) [GPUI1](../../src/gpui/profile.rs#L397) [GPUI2](../../src/gpui/profile/close.rs#L92) |

<a id="group-24"></a>

## 24 起動・常駐・終了

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 | 参照先 |
| --- | --- | --- | --- | --- | --- |
| <a id="gp-24-01"></a>24-01 | 通常起動と初期表示 | 対応 | 保存あり・なしで通常起動 | 既定の復元起動で初期窓を表示 | [通常](../../src/main.rs) [GPUI1](../../src/gpui/mod.rs#L588) [GPUI2](../../src/gpui/window.rs#L48) |
| <a id="gp-24-02"></a>24-02 | 通常のフォルダー指定起動 | 対応 | 3タブ保存後に別フォルダーを指定し2枚目を追加して終了 | フォルダー指定の独立窓で前回セッションを上書きしない | [通常](../../src/app.rs) [GPUI](../../src/gpui/window.rs#L48) |
| <a id="gp-24-03"></a>24-03 | 明示起動プロトコル | 未対応 | 起動要求 --fast-launch-v1 を解析し不正な引数を拒否 | 通常版の--fast-launch-v1専用起動要求の解析なし | [通常](../../src/main.rs#L90) [GPUI](../../src/gpui/window.rs#L23) |
| <a id="gp-24-04"></a>24-04 | 単一タブと表示位置の起動引数 | 対応 | WPFの単一タブ起動引数を両版に指定 | 単一タブと表示位置の指定を扱う | [通常](../../src/main.rs) [GPUI1](../../src/gpui/window.rs#L23) [GPUI2](../../src/gpui/window.rs#L64) |
| <a id="gp-24-05"></a>24-05 | 表示中の多重起動 | 対応 | 表示したまま通常起動し別窓を閉じる | 複数窓を独立起動し保存競合を検査 | [通常](../../src/main.rs) [GPUI1](../../src/gpui/profile/close.rs#L74) [GPUI2](../../src/gpui/window.rs#L132) |
| <a id="gp-24-06"></a>24-06 | 常駐からの高速再表示 | 対象外 | 比較対象外 | 常駐は通常版でも廃止 | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-07"></a>24-07 | 通知領域のアイコン | 対象外 | 比較対象外 | 常駐用トレイアイコンは両版とも不要 | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-08"></a>24-08 | トレイメニューとプレビュー | 対象外 | 比較対象外 | トレイ内のプレビューは常駐廃止に伴い除外 | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-09"></a>24-09 | トレイからの完全終了 | 対象外 | 比較対象外 | 通常終了に統一 | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-10"></a>24-10 | Explorer再起動後のトレイ復旧 | 対象外 | 比較対象外 | 常駐用アイコンの復旧は対象外 | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-11"></a>24-11 | Windowsサインイン時起動 | 対象外 | 比較対象外 | サインイン時の事前起動は両版で採用せず | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L23) |
| <a id="gp-24-12"></a>24-12 | 常駐への起動要求の通信 | 対象外 | 比較対象外 | 常駐プロセスへの転送を行わない | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L23) |
| <a id="gp-24-13"></a>24-13 | 待機プロセスの重複防止 | 対象外 | 比較対象外 | 待機プロセスを持たない | [通常](../../src/main.rs) [GPUI](../../src/gpui/window.rs#L48) |
| <a id="gp-24-14"></a>24-14 | Windowsサインアウト・シャットダウン | 要検証 | 保存直前にサインアウトを要求し取消と確定を別試行 | ログオフと終了要求時の処理中保護を照合 | [通常](../../src/view/title.rs) [GPUI](../../src/gpui/window.rs#L132) |
| <a id="gp-24-15"></a>24-15 | Store更新後の窓ごとの再起動 | 要検証 | Store更新の終了照会で処理中の窓を保護 | 通常版でもStore更新後の全窓復元は保証外。処理中の終了照会拒否を実パッケージで比較する | [通常](../../src/desktop.rs#L278) [GPUI](../../src/gpui/window.rs#L103) |
| <a id="gp-24-16"></a>24-16 | 更新確認と通知・進捗 | 対象外 | 比較対象外 | アプリ内でのStore更新進捗は通常版に基準実装なし | [通常](../../src/view/preferences.rs) [GPUI](../../src/gpui/window.rs#L23) |
| <a id="gp-24-17"></a>24-17 | 表示言語変更時の再起動引継ぎ | 方式差 | 言語変更の再起動でタブを引き継ぐ | 言語変更後も開いたタブを保持。再起動を必要としない | [通常](../../src/view/preferences/restart.rs) [GPUI](../../src/gpui/settings.rs#L378) |
