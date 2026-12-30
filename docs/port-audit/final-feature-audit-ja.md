# Fast Explorer　WPF版からRust版への最終機能監査

**2026-12-30 調査、12-31 集計確定（日本時間）　現段階でのStore同梱・Rust既定化・WPF廃止は見送りを推奨する。** 標準的な分割セッションは両方向に往復できた。一方、別タグへの誤更新と、転送・展開の確認後に対象が変わる場合に、正式配布前に解決すべき懸念が3件ある。

**最初に読む資料**　[重要差分上位20件](priorities.md) ・ [24分類の集計](statistics.md) ・ [全417行の詳細](feature-comparison.md) ・ [Excel用CSV](feature-comparison.csv) ・ [実画面73枚](screenshots/README.md) ・ [配布判断](release-readiness.md) ・ [次の作業順](migration-roadmap.md)

## 1　対象と基準の固定

|項目|WPF|Rust|
|---|---|---|
|開始時ブランチ|main、ローカル追跡参照 origin/main と一致|main、ローカル追跡参照 origin/main と一致|
|HEAD|`a6c7cf75609fe4f3c61006592299e10bd0b82cf9`|`8a91342d3b631ac0319baf041257fb1dc38b0b38`|
|開始時の未コミット変更|なし|なし|
|版|1.14.1、MSIX 1.14.1.0|Cargo 0.3.1。公開タグと同一バイナリとは仮定しない|
|構成|FastExplorer、ContextMenuLibrary、FastExplorer.Msix、Tests|fast-explorer のlib、FastExplorerとenumerateのbin、tests、scripts|
|UI・OS|.NET 10 WPF、net10.0-windows10.0.22621.0。パッケージのDesktop MinVersion 10.0.14393.0 とビルド対象は別。x64・x86・ARM64構成|Rust 2024、eframe / egui 0.38.1、glow、AccessKit、Windows 11、x86_64-pc-windows-msvc|
|主な依存|WPF-UI、FastDataGrid、Chappy.Wpf.Controls 1.0.23、FluentIcons.Wpf、MVVM Toolkit 8.4.2、Microsoft.Data.Sqlite 10.0.16、Vanara 5.0.8、SharpVectors、WindowsAPICodePack、同梱7-Zip|windows 0.61.3、serde_json 1.0.157、rusqlite 0.44.0（bundled、collation）、zip 9.1.3、sevenz-rust2 0.30.0、resvg、image、arboard等。[Cargo.toml](../../Cargo.toml) とロックを使用|
|配布|Store MSIX、FastExplorerStudio.FastExplorer。今回実行したのは未パッケージのRelease|GitHub Releasesの単体exe系。今回の実行は当該HEADのローカルRelease|

比較範囲はローカル main。リモートへの新規照会、未マージブランチ・他UI実験ブランチの混入はない。Windows NT 10.0.28020.0、rustc 1.100.1。WPF は `FastExplorer/bin/Release/net10.0-windows10.0.22621.0/FastExplorer.exe` と同ディレクトリの FastExplorer.dll の ProductVersion 末尾が対象HEADと一致。別の win-x64 1.13 系や msixpublish 1.14 系の古い出力は除外。Rust は `cargo build --locked --release --bin FastExplorer` による `target/release/FastExplorer.exe`。

- WPFの `Directory.Build.props` と `FastExplorer/FastExplorer.csproj:88–112` を照合。FastDataGridは試行構成が有効でNuGet 0.2.0固定。実画面でも FastDataGridTrial を取得した。隣のFastDataGrid作業ツリー `e252d34` の0.3.0をそのまま製品動作の根拠にしていない。
- WPF-UIはローカルフォークの Release DLL 直接参照。Wpf.Ui、Tray、Abstractions、DependencyInjection の4点とも参照先と比較実行先のファイルハッシュが一致し、4.3.0＋`67dd3018`。Store実配布物との一致は未検証。

### Rustの直近8コミットを含むことの確認

`git log -9` で `fd55045` の次から対象HEADまで以下を確認。コミット名にある「検証」は、今回の実環境での再実施を意味しない。

|コミット|今回追った条件|
|---|---|
|9d891ae|機器IDの5分類・折りたたみ・起動直前再照合。実機起動は未実施|
|4b7ef95|共有の45秒期限と失敗後の履歴・再試行。合成試験|
|ade2033|追加バッジの配列、件数、順序。合成プロパティストア|
|fac4dc6|ごみ箱への部分成功と履歴。実ごみ箱は使わず|
|33a0f5d|結合復元で異なる親からの権限継承。専用領域で再実行|
|35b4477|書庫・設定を含む8言語の全リソース照合と固定文の追跡|
|c0aa682|改名中のIMEイベント競合を4倍率の合成入力で検査。実候補ウィンドウは未検証|
|8a91342|機器取得・除外件数の検査経路を確認。実ネットワーク集計は明示除外|

## 2　検証の方法

1. **WPFを起点に調査**。XAML・コードビハインド、サービス、既定グリッド、キー処理、保存やDB、起動と配布の入口から利用者操作を抽出。旧一覧の表題に収まらない条件を分け、[旧機能一覧](../feature-matrix.md) にも判定を反映した。
2. **Rustから逆引き**。[ソース索引](measurements/source-index.csv) のWPF本体372ファイルとRust src 150ファイルを機械抽出し、重要な経路を個別に追った。Rustの対象語ヒットは `app/network_load.rs:175` のテスト用mockパス。製品の TODO / FIXME / todo! / unimplemented! による直接の未実装は検出せず。これは全行目視や全イベント接続の証明にはならない。条件コンパイルは試験用の `#[cfg(test)]` を区別し、試験用モジュールの存在を製品から利用できる証拠に含めなかった。エラー時の戻り値を捨てる箇所は画面や保存結果まで追跡した。例えば `app.rs:2204` の切替から `app/panes.rs:23` への反映、`settings.rs:235` の終了時保存と `interop/mod.rs:149` の競合拒否、`tags/sqlite.rs:215–228` の削除件数、機器画像の固定シンボル（15-05）を確認した。
3. **実画面と保存物**。Computer Useから、同一の合成項目・設定、同じ表示倍率・1024×640で2本のReleaseを比較。日本語のライトとダーク、独語を使用。詳細は [撮影台帳](screenshots/README.md)。保存スナップショットと実窓再起動の両方を比較した。実利用者の設定・データを試験用に移していない。
4. **テストと履歴から逆引き**。[WPF側38プロジェクト](wpf-tests.md)、[非マージ1,027件](measurements/wpf-history.csv) の件名と、抽出した [修正30件](history-review.md) の実装・試験を照合。Rustの [514件の結果と既知14件の再監査](regression-test-coverage.md) は通常実行と追加実行を統合。データリスクは独立した [SQL](measurements/tag-probe.jsonl) と [ファイル版の検査](measurements/file-version-probe.jsonl) を併用した。

判定の根拠を読む際は、WPF版のファイル名を `FastExplorer/` 以下、Rust版を `src/` 以下で参照する（プロジェクト名や `src/` を含む記載はそのまま）。検証レベルの「単体」「統合」はテストの起動単位。独立プローブは特定の前提を再現する。画面観察、E2Eでの完遂、外部サービスの確認とは区別している。

## 3　監査結果と13の判断

|質問|回答|
|---|---|
|1　WPFの機能数|WPF由来の**403監査単位**を識別。操作、保持、表示、保護条件の違いを各1件に数えた。製品のコマンド総数や未発見機能を含む絶対総数ではない|
|2　完全対応|**110件、27.3%**。主要機能は81/295（27.5%）。各行の主条件に限定し、実装確認のみの行を完全扱いしない|
|3　未移植・部分移植|**未対応13、部分対応65**。ほかに動作不良4、仕様差異131、意図的変更1、未確認56、環境依存23。Rust独自13・対象外1は分母から除外|
|4　実装済み判定の見直し|07-04、09-12の2件を実画面で、17-06、17-15の2件を現行SQLの合成試験で再現。後者の製品二窓での頻度・到達条件は未確定|
|5　日常操作|F5で選択消失、片側だけ縦横切替、Ctrl＋Tがタグ編集から新規タブへ変更。タグ左クリック、絞り込み解除時の選択、グループのキー操作、分割間の直接ドラッグ、パス単独入力にも差|
|6　データへの懸念|P0はタグID再利用、非競合転送元の差替え、書庫上書き同意後の変更。設定は孤立ID・他窓の変更で後続の保存も止まり得る。実利用データでの破損は検証していない|
|7　WPFで修正済みの問題|`540f682` の選択保持条件がRustで再発。履歴30件のうち10件は対象の回帰試験で防止、6件は静的懸念、12件は元条件未確認、1件は同じ経路なし|
|8　Rust側の利点|書庫競合で連番を選べる。7z・分割片の独自展開、作成直後のUndo、分割比保存、オンライン専用項目のプレビュー読込み抑止もある。実クラウドの効果と速度は未計測|
|9　廃止・変更候補|起動速度のみを理由とする先行起動、WPF専用バインド診断やライブラリ版表示。常駐は一時状態を戻す価値を考慮して選択式を評価|
|10　既存MSIXへの同梱|現時点では非推奨。形式互換は確認できたが、パッケージの保存先一致、待機の交代、実更新後の再開、切戻しを未実証|
|11　Rustの既定化|現時点では非推奨。データ保護、日常操作、セッション保存、支援技術で差が残る|
|12　WPF廃止まで|代替のない操作・更新復旧を処理し、互換・障害時復旧・支援技術・環境固有項目を受入試験。廃止候補は案内と移行手段を先に用意|
|13　次の修正|[上位20件の順位、再確認条件、推奨対策](priorities.md)。最初の3件を正式配布の前提とし、次に削除・置換・ドロップの対象、設定保存、日常操作を扱う|

[集計式とカテゴリ別の数値](statistics.md) では実画面で一部以上を観測した単位は **102/403（25.3%）**、少なくとも一つの関連回帰試験が成功した単位は **296/403（73.4%）**。一つの試験で操作全体や相手版まで保証できない。P0 3、P1 71、P2 185、P3 33。未確認の追加調査を含む残件であり、不具合件数の合計には使えない。

## 4　判断を左右した証拠

|対象|再現できたこと|判断の限界|
|---|---|---|
|17-15|タグAを消して作ったBが数値ID 6を再使用。古いAの下書きがBの1行を書き換えた|メモリDBの現行SQL。二窓の操作順は要E2E|
|10-14|Aのみ競合、同一要求内の非競合Bが同じパスで別IDになる。元は退避したまま|転送計画の保持情報をコード照合。実際の誤移動は未立証|
|13-14|上書き前に内容を変えてもID・ボリューム・作成日時・長さ・更新日時・属性が同一になり得る|変更日時を変えた対照は検出。実際の誤上書きは未立証|
|17-06|同じパスを異なる大小表記で登録した場合の解除がRustは0行、WPFの対照は1行|SQLと入力の合成。実画面での表記差発生条件は未確定|
|07-04|分割左で2件を選択しF5。[WPFは2件](screenshots/w-after-f5.jpg)、[Rustは0件](screenshots/r-after-f5.jpg)|一覧の再取得後。入力が途中で変わる場合は別検証|
|09-12|[切替直後](screenshots/r-de-toggle.jpg) は左だけ横、[再起動](screenshots/r-de-restart.jpg) で両方横。[逆方向](screenshots/r-de-reverse.jpg) でも右だけ変わらない|初回復元は両方正常。右を操作元にした場合は未確認|
|05-11|[WPFのタグ編集](screenshots/w-ctrl-t.jpg) と [Rustの新規タブ](screenshots/r-ctrl-t.jpg) を確認|キー割当の差。Rustのタグ編集機能は存在する|

## 5　詳細資料と追試

- [未対応・動作不良・部分対応](missing-features.md) ・ [仕様差異・意図的変更・独自・未確認](behavior-differences.md)
- [キー対応表](keyboard-shortcuts.md) ・ [マウス操作](mouse-operations.md) ・ [右クリックメニュー](context-menu-comparison.md) ・ [ファイル操作の安全性](file-operations.md)
- [設定項目・初期値・適用タイミング](settings-comparison.md) ・ [設定・DB往復と排他](interoperability-audit.md) ・ [言語別・画面別の照合](localization-audit.md) ・ [UI Automation](accessibility-audit.md)
- [回帰テスト](regression-test-coverage.md) ・ [履歴](history-review.md) ・ [配布4段階の判断](release-readiness.md) ・ [段階移行案](migration-roadmap.md)

リポジトリ直下で `node docs/port-audit/scripts/report.cjs` を実行すると、[検査原稿](catalog/) と [今回の記録](measurements/) から表・試験索引・優先順・集計を再生成する。試験の再実行は含まない。原稿はヘッダーなしUTF-8の14列で、CSVの16列からカテゴリ・検証レベルを除き、再現手順を末尾に移した順。実装照合に加え、関連試験の成功または実画面での確認がないIDは完全対応にできない。Excel向けCSVはUTF-8 BOM、先頭に数式と解釈され得る記号がある文字列はエスケープした。撮影台帳では同じ操作の画像をWPF・Rustの順で参照できる。

### 未検証の境界

実ネットワークの探索・機器起動・認証、実アカウントのOneDrive追加バッジ、実IME候補、異倍率の複数モニター、全言語の全画面、支援技術の全パターン、実ごみ箱、通知領域の常駐E2E、Storeの更新・実配置は未確認。独立した通常転送の競合ダイアログ・長時間の進捗・ごみ箱は未撮影。書庫の競合と一部進捗のみ記録した。通常の実窓比較中に継続的フリーズ・異常終了は観測していない。本格的な性能比較は今回の判定に含めない。

両版の製品コードと既存の試験・期待値は変更していない。成果物はRust側の監査資料、独立した検証スクリプトと機能一覧の更新に限定した。コミット・Push・公開は行っていない。
