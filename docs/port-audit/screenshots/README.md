# 実画面の比較記録

Windows 11、同一デスクトップ・同じ表示倍率、両版とも Release の通常ウィンドウ 1024×640。全体の寸法は取得画像で照合。OS倍率の設定変更・倍率値の独立計測はしていない。WPF の設定は別窓 800×680、Rust は親窓内。Computer Use から得た JPEG のうち業務・個人データを含まないもののみを保存した。マウス周囲の青い光は操作時の表示。撮影日時が異なるため相対時刻は比較から除く。

[起動スクリプト](../scripts/Start-Audit.ps1) は合成フォルダーごとに共通のファイルと2つの隔離プロファイルを生成する。実行例は pwsh 7 で `./docs/port-audit/scripts/Start-Audit.ps1 -Case Dark`。既存プロファイルを使う場合は両窓を閉じてから出力された Id を `-Id` に渡す。`-Cross` でエンジンを入れ替える。既存プロファイルは監査用だけを指定。処理が完了するまでに選択が変化する場合は再取得した。スクリプトに入力操作・自動終了・削除は含めない。

| 場面 | WPF | Rust | 観察と限界 |
|---|---|---|---|
| 通常一覧・ライト・横タブ | [WPF](w-main.jpg) | [Rust](r-main.jpg) | 共通9項目。ロックが先頭。列順一致、名前幅の余白配分は異なる |
| 単一ファイル | [WPF](w-file.jpg) | [Rust](r-file.jpg) | 既定アプリ名の有無とショートカット作成位置に差 |
| F2 | [WPF](w-rename.jpg) | [Rust](r-rename.jpg) | Sample2だけを選択 |
| Shift＋End | [WPF](w-shift-end.jpg) | [Rust](r-shift-end.jpg) | 両方で拡張子を含む全体を選択 |
| 編集中の余白右クリック | [WPF](w-background.jpg) | [Rust](r-background.jpg) | 双方編集が終了。未変更のまま確認したので編集済みの取消は別試験 |
| ファイル選択後のCtrl＋T | [WPF](w-ctrl-t.jpg) | [Rust](r-ctrl-t.jpg) | WPFはEditTags、Rustは5番目の新規タブ。RustでCtrl＋W後はホームを選択 |
| DBにない tag:品質 | [WPF](w-tag.jpg) | [Rust](r-tag.jpg) | 0件。WPF見出しはtag:品質、Rustは品質のみ |
| ホーム | [WPF](w-home.jpg) | [Rust](r-home.jpg) | ドライブは両方で表示され折畳み可能。実ドライブ情報は閉じて撮影。最近・ネットワーク等は設定で除外 |
| 設定・全般 | [WPF](w-general.jpg) | [Rust](r-general.jpg) | 言語、常駐。WPFのStartupTaskはパッケージ外で無効 |
| 設定・外観 | [WPF](w-appearance.jpg) | [Rust](r-appearance.jpg) | WPFで見える2択に加えRustにはシステム追従の選択肢 |
| 設定・一覧とタブ | [WPF](w-list.jpg) | [Rust](r-list.jpg) | WPFはコンボ、Rustはラジオ中心 |
| 設定・ホーム | [WPF](w-widgets.jpg) | [Rust](r-widgets.jpg) | RustにPCとアプリ内履歴の選択肢 |
| 設定・右クリック | [WPF](w-menus.jpg) | [Rust](r-menus.jpg) | 登録導線に差。登録はしていない |
| 設定・タグ | [WPF](w-tags.jpg) | [Rust](r-tags.jpg) | 新規のWPFは5件、Rustは0件 |
| 操作説明 | [WPF](w-guide.jpg) | [Rust](r-guide.jpg) | 機能説明とコマンド優先の違い |
| 履歴 | [WPF](w-changelog.jpg) | [Rust](r-changelog.jpg) | WPFはタブ内、Rustは独立ページ |
| このアプリについて | [WPF](w-about.jpg) | [Rust](r-about.jpg) | バージョン表示と更新導線の差 |
| ダーク・左右の縦タブ | [WPF](w-split.jpg) | [Rust](r-split.jpg) | 左右各4タブ、各1グループ・ロック1。左ルート、右Beta |
| Shift＋下で2件選択 | [WPF](w-before-f5.jpg) | [Rust](r-before-f5.jpg) | 合計43バイト。主行を示すフォーカスの差 |
| F5後 | [WPF](w-after-f5.jpg) | [Rust](r-after-f5.jpg) | WPFは2件を維持、Rustは解除。右に影響なし |
| ZIP右クリック | [WPF](w-archive.jpg) | [Rust](r-archive.jpg) | 両版で圧縮・展開の子項目あり |
| 展開メニュー | [WPF](w-extract-menu.jpg) | [Rust](r-extract-menu.jpg) | Rustにパスワード指定の別入口 |
| スマート展開の上書き確認 | [WPF](w-conflict.jpg) | [Rust](r-conflict.jpg) | 同名の品質.txtでWPFいいえ、Rustキャンセル。確定せず。WPFは背面に進捗窓 |
| 他方が保存した分割構成 | [WPF](w-cross.jpg) | [Rust](r-cross.jpg) | 双方で左右のタブと選択を維持 |
| 右のタグに変更 | [WPF](w-cross-tag.jpg) | [Rust](r-cross-tag.jpg) | DBにない品質。両版で空表示 |
| 元の版に切り戻し | [WPF](w-return.jpg) | [Rust](r-return.jpg) | 両版で右のタグを復元、左は元の一覧 |
| ドイツ語の分割 | [WPF](w-de.jpg) | [Rust](r-de.jpg) | ラベル、検索のヒント、件数を比較 |
| ドイツ語の全般 | [WPF](w-de-general.jpg) | [Rust](r-de-general.jpg) | ドイツ語の折返しとカテゴリ表示 |
| Alphaへ移動 | [WPF](w-back-before.jpg) | [Rust](r-back-before.jpg) | WPFはダブルクリック、RustはEnter |
| Backspace | [WPF](w-back-after.jpg) | [Rust](r-back-after.jpg) | どちらも左だけ親と同じ前の場所へ戻りAlphaを再選択 |
| 余白ダブルクリック | [WPF](w-parent.jpg) | [Rust](r-parent.jpg) | Alphaに進んでから実施。両方で親へ戻った |

## 追加の証拠

- Rust で [ファイル](r-file-full.jpg) と [余白](r-background-full.jpg) のポップアップ全体を取得。親窓で切れたメニュー画像はキャプチャ範囲の制約。WPFで別画像に映り込むデスクトップは保存対象外。
- Rust は [展開前の確認進捗](r-progress.jpg) から標準フォルダー選択へ遷移。個人用の場所が表示されるOSダイアログの画像は収録せず中止。長時間の進捗グラフと独立した通常ファイル転送競合は未撮影。実ごみ箱は既存項目が映るため開かなかった。
- [WPFで初期化されたDBの先頭2件](r-shared-tags.jpg) と [末尾3件](r-shared-tags-end.jpg) を Rust で表示。新規時の0件と既存DBの読取を区別。
- Rust の [縦から横](r-de-toggle.jpg) は左だけ変わり、[再起動](r-de-restart.jpg) で両側が横に揃う。[横から縦](r-de-reverse.jpg) でも左だけが変わる。起動時の配置復元と実行中の設定反映の差。
- ドイツ語で [不正な引数](r-de-command.jpg) に対し [日本語のエラー](r-de-error.jpg)。実ファイルを開くコマンドは実行していない。
- Rust は Alt＋→ で Alpha に再移動。WPF は同じキー後の [画面](w-alt-right.jpg) で遷移を確認できず、ツールバーの進むで再移動。修飾キーの配信やフォーカス差を除外できず、製品の不具合とは断定しない。
- 操作中に持続的なフリーズ、異常終了は観測していない。ツールの取得時間から製品性能を算出していない。
