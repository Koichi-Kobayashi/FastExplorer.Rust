# 回帰テストと既知不具合の再監査

## 同じテストを重複して数えない集計

Rust `8a91342` の Windows x64、既定機能。`cargo test --locked -j 3 --message-format short -- --list` の [一覧](measurements/test-list.txt) に対して完全名で突き合わせた [実行台帳](measurements/test-index.csv) を正とする。既存テストとその期待値は変更していない。合格はテストが定めた条件についての判定で、WPF同等性の判定とは分けた。

|対象|登録|成功|失敗|未実行|
|---|---:|---:|---:|---:|
|lib|40|39|0|1|
|FastExplorer 本体|452|447|0|5|
|enumerate|0|0|0|0|
|application_icon|1|1|0|0|
|filesystem|12|12|0|0|
|navigation|5|5|0|0|
|overlays|1|1|0|0|
|resident|3|0|0|3|
|doc tests|0|0|0|0|
|計|514|505|0|9|

1. [通常実行](measurements/results.txt) は先頭行のコマンドで494成功、14既定除外、6フィルター。Shell操作は並列の他試験と分離し、[専用一時領域で逐次実行](measurements/shell.txt) して6成功。フィルター数を複数の実行について加算しない。
2. 既定除外から5件を追加。`cargo test --locked --bin FastExplorer -- --ignored repeated_icon_loads_release_user_and_gdi_handles` の [結果](measurements/tray.txt)、[ネイティブ試験](measurements/native.txt) のタッチパッド登録・解除、試験自身が作った10,001項目の完全削除、異なる継承元のACL検査が成功。実トレイでの見え方や実際のスワイプは対象に含まない。
3. 5件目は [別プロセス試験](measurements/peer.txt) の `interop::tests::peer`。呼出回数にかかわらず1件。現行WPFのDLLに合わせた [実行スクリプト](scripts/Invoke-ProfileTests.ps1) を使用。初回の WPF create は Microsoft.Data.Sqlite の読み込み失敗で停止した。実行時構成と依存関係の指定を合わせた後、両方向と同時処理を再実行した。[相互運用の範囲](interoperability-audit.md) に記載した。補助プロセスの失敗も初回から成功した扱いにはしない。
4. `cargo fmt --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo build --locked --release --bin FastExplorer` は終了コード0。UIはRelease版、Rust回帰はテストプロファイル。独立したSQL・ファイル版の再現、実画面の差分は505に加えていない。

### 残る9件

|対象|関数|今回の制約|
|---|---|---|
|lib 1|native_network_category_counts|実ネットワーク探索を避けた。ローカルの分類・集計ロジックまで|
|本体 1|windows_cached_status_and_badges|OneDrive実アカウントを使わず、合成ストアまで|
|本体 1|measure_copy_history|性能計測専用。今回は機能検査|
|本体 3|windows_partial_recycle_keeps_only_completed_history、windows_recycle_roundtrip、windows_restore_skips_an_occupied_destination|共有される実ごみ箱を使わず。部分成功・占有先等のロジックと実Shellを区別|
|resident 3|close_restore_and_exit、only_hidden_owner_yields_to_wpf、restored_window_appears_after_first_layout|実トレイ・待機所有者・ウィンドウ出現タイミングの専用E2Eは未実施。待機交代の別プロセス試験と通常窓の再起動のみ|

### 252件と298件

[直近の対象フィルター](measurements/previous-filters.txt) を今回の一覧に照合すると、本体233件のうち既定除外6、lib 26件のうち既定除外1。227＋25＝252件を説明できる。この選択には別の統合テスト群を含めていない。298成功・7除外の当時の生ログ、対象リビジョンとオプションは特定できなかった。`docs/wpf-parity-2026-12-30.md:173` の「本体298件」は別の検証での**対象外**件数。過去の成功数とは同定できない。差引きで削除・追加を推定しない。

今回の完走分で失敗を繰り返したRustテストはない。全件の反復負荷試験は行っていない。Shell完了待ち、通知領域、ウィンドウ出現、非同期監視、権限は再試行の揺れを測る候補。過去の失敗を扱う [WPF履歴30件の追跡](history-review.md) と、以前のRust試験自体の失敗ログは別物。後者の網羅履歴はなく、未記録の失敗や不安定性を否定できない。

## 以前の報告14件

[機能別のテスト名と未検証事項](feature-comparison.md) および [画像台帳](screenshots/README.md) を併用する。

|現象|今回の結果|根拠と限界|
|---|---|---|
|暗色背景のアプリアイコン上部|画像資産の試験成功|window_and_executable_use_the_same_outlined_folder。実際の各倍率のタスクバーでのコントラストは未確認|
|OneDrive状態列が末尾|既定挿入と既存順維持の試験成功|16-03～05、cloud_column_follows_the_open_folder_in_each_pane。実アカウント未使用|
|共有付きチェックのサイズ|同期画像の座標とサイズ不変の試験成功|16-12。WPFとの拡大時の幅差、実バッジは別|
|通知領域で小さい・ずれる|画像と繰返しハンドル試験成功|24-07。Shellの最終描画とExplorer再起動は未確認|
|WPF保存済みタブが消える|両方向の実窓往復で再現せず|23-12、BOM混在型テスト、分割4＋4。任意の旧設定やStoreの実配置は未保証|
|グループID1件で全滅|テストで全滅せず|23-13。元ファイルを保護するため、その窓で以降の変更も保存できない|
|tag:品質で保存停止|実窓・再起動とテストで再現せず|17-11～12、split_tag_at_left_index_12_survives_save_and_restart_without_a_tag_db|
|分割右だけ横になる|起動復元は正常。切替時の左右不一致を別途再現|09-12。縦→横と横→縦のいずれも右に切替が反映されず、再起動で一致|
|欄外で改名解除されない|両版で未変更のまま余白右クリックすると編集終了|06-09。6表示の合成試験成功。実IME中の候補選択は未確認|
|F2直後のShift＋End|両版で Sample2.txt 全体を選択|06-04。方向を含む入力試験成功|
|マウスの進む|両方向の履歴試験成功|04-10。物理サイドボタンや再割当は未確認|
|Backspace|実窓で履歴移動。テストで履歴優先、先頭では親へ移動|05-04。戻った後の進む履歴を含む|
|スクロールバーが太い|ホバー領域とアニメーションの試験成功|04-16。各倍率の目視、他のテーマとの比較は未確認|
|余白ダブルクリック|通常の子フォルダーから両版で親へ移動|04-09。再現せず。ルートの動作は別判定|

## 逆引き

[WPF 38プロジェクトの重要な対応試験と不足](wpf-tests.md) はソースからの逆引きで、WPFの38一式を実行した結果ではない。同表の72成功・6除外は通常実行ログに対する内訳。追加試験を含む最終結果は冒頭の台帳を参照。特に、F5選択保持、対象差替え、タグ固定キーの同時編集、UIA列取得、Store再起動に独立した合格条件が必要。絞り込み解除後の選択など、Rustの期待値自体がWPFと違う例もある（18-13）。
