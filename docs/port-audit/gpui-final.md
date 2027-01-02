# GPUI 版の移植完了判定・最終品質監査

> **最新の判定は[再監査](gpui-reaudit.md)と[採用判断](gpui-adoption-assessment.md)を参照。** 2027-01-02、開始時 7b33214 から製品コード 0271662 まで再確認した。初回の転送・設定・ロックに関する記述は当時の結果で、現在も同じ不具合が残るという意味ではない。最新の[共通処理](gpui-shared-core.md)、[保存の検証](gpui-reaudit-storage.md)、[4構成の性能比較](gpui-performance-comparison.md)を分けて記録した。

## 初回監査の判定（c8deaaa）

**正式版への切り替えは見送り（NO-GO）。通常版を既定のまま継続する。** GPUI 版は隔離したデータでの評価を継続できる。元ファイルが残るはずの操作で移動を依頼する経路、保存できない状態での編集、ロック中のタブを閉じられる不具合が残る。性能の優劣にかかわらず、この3点がある間は日常利用の既定にしない。

監査日は検証 PC の現地日付で 2027-01-02。対象は通常版 `main` の `d62a309` と GPUI 版 `codex/gpui-v0.4` の `c8deaaa`。後者のブランチに同居する egui 側にも差分があるので、通常版のソースと Release 実行ファイルは `main` を別ディレクトリに展開して用意した。製品の変更は監査の対象外。

**性能面では継続する価値がある。** 10万件で一覧の行生成を検出するまでの中央値は通常版468 ms、GPUI 版436 ms。本体の Working Set は157 MiB から94 MiBに減った。スクロールのコールバック間隔は両版とも中央値約16.6 msだった。詳細は[同じ PC での Release 性能](#同じ-pc-での-release-性能)にまとめた。

## 初回監査後から再監査前までの更新

初回監査で再現した P1 のうち、ロックタブ、キーの長押し、編集中のショートカット、更新後の選択、パス入力と絞り込みは[操作の再試験](gpui-ui.md)、分割時の言語保持は[設定 S5](gpui-storage.md)に修正後の結果を記録した。以下の比較と判定は初回監査時点のもの。

**Windows UI Automation の P1 を再試験した。** GPUI 版 `7b0df63` でファイル名と一覧を取得し、選択・フォーカス・列ソートを操作できた。[再試験の手順と範囲](gpui-ui.md#windows-ui-automation-再試験) と [今回の集計](measurements/gpui-7b0df63/uia.csv) を参照。音声読み上げを含む正式採用の再判定は別途行う。

**通常フォルダーとホーム、表示の追加試験**　`048d674` までに[名前変更、切り取り、右クリックと書庫の進捗](gpui-operations.md#監査後の再試験通常フォルダーと書庫)、[ホームの履歴の初回取り込み](gpui-storage.md#監査後の再確認)、[コントラストテーマ](gpui-ui.md#コントラストテーマの再試験)を修正した。GPUI・操作履歴・切り取りの対象テスト281件、通常版の切り取りと履歴の対象テスト10件が通った。別途、実ウィンドウで改名の再試行、関連付け候補、子フォルダーの右クリック、左右の操作履歴、配色変更通知を検証した。Release 版の Windows UI Automation 再試験では左160行中23行と右1行を取得し、セル・複数選択・選択解除・フォーカス・左右の切り替え・名前列の昇降順に合格した。

今回の再試験は通常フォルダーが中心。タグとごみ箱の一覧操作、複数のフォルダーが同時に競合する結合、物理入力や異なる実機環境での確認は引き続き必要。初回の性能値は再計測していない。

## 何を確認したか

- [通常版の機能一覧](../feature-matrix.md)の主要5分野75行と追加条件6行を基準にした。項目ごとに粒度が異なるため、実装率は算出していない。[旧監査417行](current-feature-comparison.csv)は WPF と通常版の比較で、GPUI の合格実績に加算していない。
- [操作と表示](gpui-ui.md)はナビゲーション、一覧、選択、IME、タブ、分割、コマンド、外観と支援技術を比較。[ファイル操作と Windows 連携](gpui-operations.md)は一覧の121～140行を個別に比較。[設定とデータ](gpui-storage.md)は保存先、セッション、タグ、競合と復旧を比較した。
- 各別冊は静的な実装比較。今回動かした試験は本書と[追加試験の記録](gpui-probe.md)に明記した。既存の[GPUI 実画面確認記録](../gpui.md#確認した操作)は補足に限定した。
- サインイン時の事前起動は両版とも非採用。Store パッケージ化と更新後の復帰は今回の採用条件に含めない。システム属性の扱いと Snap 候補は通常版にも残る課題で、GPUI の合格には数えていない。操作対象の変化と別窓のタグ編集はファイル操作・保存競合として評価した。
- 単独の設定ウィンドウなど外見や内部方式の一致は要件に置かなかった。判断基準は、操作対象・データ保護・再起動後の結果・入力の継続性・応答性を通常版から維持できるかどうか。

## 正式採用を止める問題

ここでの P0 は元データや別の対象を意図せず変える危険、P1 は日常の作業や設定保持に支障のある差。通常版での手順をそのまま使う人を想定した優先順位である。

| 優先 | 同じ操作をしたときの差 | 根拠と判定 |
|---|---|---|
| P0 | Ctrl+X 後に別ドライブ・別の UNC 共有へ Ctrl+V。通常版はコピーへ振り分ける。GPUI は切り取り指定のまま Windows に移動を依頼し得る | [ファイル操作 §1](gpui-operations.md)。通常貼り付けのコード経路を照合。結合用の判定関数も別ルートで移動を返した。実ドライブ間での消失を観測したわけではない |
| P0 | A と B を切り取り、A だけ移動、B はスキップ。元の場所に同名の別の A を作って再度貼り付けると GPUI は新 A も対象にし得る | [ファイル操作 §2](gpui-operations.md)。同じクリップボード世代での完了済み項目の除外に差。静的判定 |
| P0 | 内部ドラッグで同一ドライブ・無修飾なら通常版は移動、GPUI はコピー。異なるドライブで Shift を押すと GPUI では確認後に移動し得る | [ファイル操作 §3](gpui-operations.md)。一覧・タブ・外部アプリからの受信で規則を分けて再試験が必要 |
| P1 | 左右のペインで順に編集して Ctrl+Z。GPUI はペインごとに履歴があり、直近とは別の操作を戻し得る。右クリックした子フォルダーではなく表示中の親を使うコマンドもある | [操作対象と履歴](gpui-operations.md)。静的判定 |
| P1 | フォルダー引数などで起動した独立プロセスで、テーマ・お気に入り・タグを編集できても永続化経路を失う。保存競合時も変更を取り出せない | [設定 S1・S2](gpui-storage.md)。独立起動で既存セッションを保護することと、設定変更の保存先を分ける必要がある |
| P1 | GPUI で作成したタグの改名で旧キーを参照するタブが残る。使用中タグの削除保護、タグ一覧の操作も不足 | [設定 S3・S4](gpui-storage.md)。改名後のキー不一致は追加試験で確認 |
| P1 | Ctrl+W がロックタブを閉じる。Ctrl+T の長押しで複数タブが増える。更新で選択が消える。初回の分割で言語が元に戻る | 下表の追加試験で確認。編集中のショートカット、無効なパス入力後の履歴、絞り込みの Enter も[操作別冊](gpui-ui.md)で要修正 |
| P1 | Windows の UI Automation からファイル名や一覧を取得できない | 両版を同じテストフォルダーで起動して比較。実際のスクリーンリーダーでの読み上げは未確認 |

## 実行して分かった差

| 操作 | 通常版の基準 | GPUI 版で観測した値 |
|---|---|---|
| ロック中の1枚目で Ctrl+W | ロックを解除するまで閉じない | 実ウィンドウで2枚から1枚。ロックした ID 1 が消え ID 2 が残った |
| Ctrl+T の初回と反復 | 連続するキー反復を無視 | 実ウィンドウで初回に2枚、反復で3枚 |
| 3件中の2件を選択し内容を変えず再読込 | 残った項目の選択と Shift 起点を維持 | F5 と同じモデルの Refresh 処理で2件から0件 |
| 日本語の設定をロードしてから英語を選び、初めて分割 | 選んだ言語を引き継ぐ | 言語適用と分割作成を直接呼ぶと en-US から ja-JP へ戻った |
| 自作タグを改名 | 開いたタグタブが同じファイルを指し続ける | タブは `tag:old` のまま。定義は `new` だけになった |

[支援技術の比較](scripts/Measure-GpuiAccessibility.ps1)では、ファイル名が `sample000001.txt` から始まる1,000件の専用フォルダーで、ウィンドウ検出の約2.2秒後とその800 ms後に配下の要素を読み取った。2回とも通常版は170要素、一覧系コンテナー1、ファイル名を含む要素34。GPUI は27要素、コンテナー0、ファイル名を含む要素0。要素数はファイル数と一致しない。名前の公開がないと支援技術や自動操作からファイルを識別できない。

## 同じ PC での Release 性能

Windows 11 Pro Insider Preview ビルド 28020、Ryzen 7 5700U（8コア16スレッド）、約31.4 GiB の物理メモリ、AMD Radeon Graphics、60 Hz。キャッシュの消去や再起動を伴わないウォーム測定。常駐プロセスを利用しない新規起動で、各版の予備実行を除いた。通常版と GPUI 版はそれぞれ既定の描画経路を使い、外観や描画内容の差も含む。

### フォルダーを指定して起動

同じローカルの空の txt ファイル、空の隔離設定、1,100 × 650 DIP 指定。各5回、各組で先に起動する版を交代した。表は中央値（最大値）。5件では nearest-rank の p95 と最大値が一致する。測定したプロセスが正常終了するまで待ってから次を起動した。

| 指標 | 通常版 1,000件 | GPUI 1,000件 | 通常版 10万件 | GPUI 10万件 |
|---|---:|---:|---:|---:|
| ハンドル検出 ms | 86.45 (98.73) | 290.59 (298.84) | 87.61 (96.84) | 296.49 (302.09) |
| 一覧の行生成ログ検出 ms | 463.65 (492.79) | 359.23 (373.70) | 467.97 (524.39) | 436.27 (443.63) |
| 列挙 ms | 4.79 (6.87) | 3.21 (3.65) | 275.85 (300.64) | 255.09 (270.50) |
| ソート ms | 0.53 (0.63) | 1.12 (1.19) | 37.83 (41.88) | 39.90 (43.72) |
| 初回表示範囲の行数 | 19 (19) | 20 (20) | 19 (19) | 20 (20) |
| 本体 Working Set MiB | 134.33 (135.38) | 71.33 (71.47) | 157.45 (158.46) | 93.95 (94.06) |
| 本体 Private Bytes MiB | 127.06 (127.22) | 55.95 (56.06) | 153.01 (153.24) | 82.31 (82.54) |
| 本体の累積 CPU 時間 ms | 906.25 (1,062.50) | 484.38 (562.50) | 1,250 (1,343.75) | 750 (796.88) |
| アイコン子プロセス Working Set MiB | 40.39 (40.61) | 39.21 (39.24) | 40.51 (40.62) | 39.19 (39.21) |

GPUI は行生成の検出が1,000件で約104 ms、10万件で約32 ms早かった。10万件では本体 Working Set が約40%少ない。一方、ソートは両条件で通常版が速い。本体 EXE は通常版23,402,496バイト、GPUI 版28,848,640バイト。配布物全体の比較ではない。

- ハンドルは補助窓も検出する。通常版は一覧の準備まで表示を保留するため、ハンドル検出だけで起動の勝敗を決められない。行生成も画面への提示や最初のクリックが反映された時刻とは異なる。両版とも行生成ログ検出の中央値は目安の300 msを超えた。
- メモリと CPU はハンドルと一覧ログを両方検出した1秒後の値。CPU は起動からその時点までの累積値で、負荷率ではない。Working Set はアイコン子プロセスを含めず、共有ページの重複を避けるため単純合計もしない。列挙と UI 初期化には並行区間がある。
- 初回表示範囲は件数を100倍にしても一定。仮想化に整合するが、割り当てられた全オブジェクト数や長時間のメモリ増加を測った値ではない。

### 20タブのセッションから引数なしで起動

両版で左右各10タブ、左右各1グループ（展開）、左の先頭1枚をロック、両側の先頭に同じ1,000件のフォルダーを指定。他の18タブは空の別フォルダー。隔離した初期 JSON の取り込み・終了を予備実行として除外し、同じ保存先で各5回交互に再起動した。ベンチマーク用モードでは GPUI が設定の読み込みを省くため、この試験は両版とも通常起動で実施した。

| 指標 | 通常版 中央値（最大） | GPUI 中央値（最大） |
|---|---:|---:|
| ハンドル検出 ms | 86.66 (100.09) | 303.51 (335.07) |
| 本体 Working Set MiB | 136.03 (137.68) | 75.27 (75.58) |
| 本体 Private Bytes MiB | 128.51 (128.55) | 61.00 (61.38) |
| 本体累積 CPU 時間 ms | 968.75 (1,000) | 593.75 (593.75) |
| 終了要求付近からプロセス終了まで ms | 197.28 (209.88) | 109.55 (170.36) |

メモリ・CPU はハンドル検出の約2秒後。毎回、終了コードと保存された JSON の左右のパス順、ロック、選択位置、グループと所属を確認した。通常版のローカルセッションと GPUI 専用 JSON の生成も確認した。変更のない JSON は更新されないことがある。全タブが画面上で復元された時刻や操作可能時刻の比較はできない。

### キャッシュ済みタブと10万件のスクロール

同じ10万件の一覧を2タブで開き、垂直同期あり、予備1回を除く各3回。GPUI を先に、通常版を後に測った。1回あたり切り替え24回、スクロールは3行ずつ180回。値は ms。p95 は nearest-rank。起動比較とは独立した試験。

| 指標 | 件数 / 版 | 通常版 中央値 / p95 / 最大 | GPUI 中央値 / p95 / 最大 |
|---|---:|---:|---:|
| タブ切り替えのコールバック間隔 | 72 | 16.589 / 18.372 / 21.710 | 16.623 / 17.738 / 18.002 |
| スクロールのコールバック間隔 | 540 | 16.636 / 17.813 / 21.247 | 16.659 / 17.350 / 20.443 |
| タブ切り替えの UI 処理 | 72 | 0.966 / 1.275 / 1.366 | 2.457 / 3.091 / 4.939 |
| スクロールの UI 処理 | 540 | 1.112 / 1.477 / 1.762 | 2.141 / 2.613 / 3.104 |

両版とも操作間隔の中央値は約16.6 msで、50 msを超えるサンプルはなかった。GPUI の UI 処理は長く、次回コールバックまでの間隔は近い。UI 処理の終点は通常版では最初の UI パス終了、GPUI 版では一覧の行生成終了。GPUI は先頭行が3から540まで3行ずつ進むことも検査した。通常版のログには先頭行がない。いずれもフレームの物理的な提示時刻を記録していないため、常時60 FPSの保証や入力遅延の評価には使えない。

### 測定根拠と再現方法

[1,000件](measurements/gpui-c8deaaa/start1000.csv)・[10万件](measurements/gpui-c8deaaa/start100000.csv)・[20タブ](measurements/gpui-c8deaaa/sessions.csv)・[通常版の操作](measurements/gpui-c8deaaa/interaction-egui.csv)・[GPUI の操作](measurements/gpui-c8deaaa/interaction-GPUI.csv)・[UI Automation](measurements/gpui-c8deaaa/uia.csv) の各 CSV に全採用サンプルを収録した。片側だけが出力する列の空白は測定値なしを表す。

PowerShell 7 で GPUI ブランチのルートから実行する。通常版は別の作業フォルダーで `cargo build --release --locked --bin FastExplorer`、GPUI 版は `cargo build --release --locked --no-default-features --features gpui --bin FastExplorerGpui` で作成する。測定中の別ビルドや検証窓の操作は避ける。下記は新規に101,000個の空ファイルを作成し、測定ログを `measurements` に残す。

```powershell
$egui = (Resolve-Path '..\FastExplorer-main\target\release\FastExplorer.exe').Path # 通常版のビルド先に合わせる
$gpui = (Resolve-Path 'target\release\FastExplorerGpui.exe').Path
$root = (New-Item -ItemType Directory -Path ("target/qa-data-" + [guid]::NewGuid())).FullName
foreach ($n in 1000,100000) {
    $dir = (New-Item -ItemType Directory -Path "$root/$n").FullName
    for ($i=1; $i -le $n; $i++) {
        [IO.File]::Open((Join-Path $dir ('sample{0:D6}.txt' -f $i)),[IO.FileMode]::CreateNew).Dispose()
    }
}
$both = @{EguiExe=$egui; GpuiExe=$gpui}
./scripts/Compare-Gpui.ps1 @both -Folder "$root/1000" -Repeats 5 -First egui
./scripts/Compare-Gpui.ps1 @both -Folder "$root/100000" -Repeats 5 -First GPUI
./docs/port-audit/scripts/Measure-GpuiSplit.ps1 @both -Folder "$root/1000" -Repeats 5
./scripts/Measure-Interaction.ps1 -Folder "$root/100000" -Repeats 3 -ExePath $gpui -Gpui
./scripts/Measure-Interaction.ps1 -Folder "$root/100000" -Repeats 3 -ExePath $egui
./docs/port-audit/scripts/Measure-GpuiAccessibility.ps1 @both -Folder "$root/1000"
```

## 回帰試験と検証条件

- Rust 1.100.1、x86_64-pc-windows-msvc。両版の Release ビルド成功。GPUI ブランチで `cargo fmt --all --check` と `cargo clippy --offline --locked --all-features --all-targets -- -D warnings` が成功した。
- 通常版の Release 試験は169件と重点6件が成功。選択した範囲で、別実行が必要な WPF 連携3件と列幅取込の性能試験1件は未実行。ロック保護、F5 後の複数選択、別ルートの貼り付けは通常版の試験が通った。
- GPUI の開発用ビルドで選択した294件のうち初回291件成功、3件失敗。失敗はハードリンク作成などを含むフォルダー結合2件と検証用 DB 1件。後者はアクセス拒否を記録。隔離設定を変え、Windows 側で直列に再試験したところ、失敗した3件を含む2群15件すべてが成功した。権限、実行順とも変わるため全失敗の原因は断定しない。重複12件は加算しない。
- これに加えて、元の GPUI 版の専用ウィンドウ間ドラッグ結合試験を単独実行し成功。別プロセス、挿入線、左右往復、選択維持、横タブ並べ替え、切り離しを含む。GPUI のイベントを検証窓に渡す自動試験。物理マウスでのアプリ間操作は未確認。
- テスト用コピーのビルド出力を一部共有したため、元のテスト再実行時に別名のバイナリが指定されビルドが失敗した。コピー由来のビルドスクリプトと出力を退避して元の構成で再ビルドした。ウィンドウ間の試験、書式、Clippy、再試験済みの2群を除く279件が再度成功した。比較する Release バイナリはこの追加試験と別にビルド済み。
- テスト件数は対象とビルド構成が異なる。全テストを実行したわけではなく、両版の品質の点数には使っていない。追加の観測試験は既存テスト件数に含めない。

### 重点試験を再実行するには

通常版と GPUI 版を別のフォルダーに展開し、それぞれのルートで該当する行を実行する。設定先には空のテスト専用ディレクトリを使う。Windows Shell が一時フォルダーを操作できる環境が必要。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = (New-Item -ItemType Directory -Path ("target/test-" + [guid]::NewGuid())).FullName
$env:FAST_EXPLORER_GPUI_TEST_TAG_WRITES = '0'
$env:RUST_MIN_STACK = '12582912'
# 通常版
cargo test --locked --release --bin FastExplorer -- context_menu::theme:: archive::options:: interop:: app::groups:: archive_ui:: archive::overwrite:: transfer::review:: transfer::paste:: language::tests:: app::watch::handles:: network::tests:: preview:: view::rename:: columns::tests:: preferences::tests:: overlay::tests:: type_ahead::tests:: keyboard:: --test-threads=3
cargo test --locked --release --bin FastExplorer -- tab_header_double_click_locks_and_protects_the_selected_tab f5_ list_shortcuts_never_replace_the_current_editor_or_its_draft --test-threads=2
# GPUI 版
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- gui:: archive::options::tests:: icon_worker:: preview_content:: window_identity:: preferences:: language:: interop:: network::tests:: tab_transport:: single_tab:: --test-threads=3
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- gui::operations::transfer::folder_merge:: gui::profile::tag_writeback:: --test-threads=1
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- --ignored --exact gui::tabs::transfer::drag::window_test::drag_between_windows --nocapture --test-threads=1
```

## 再判定の条件

1. **元ファイルを守る。** 切り取り、内部・外部ドロップ、結合について、同一親・同一ドライブ・別ドライブ・異なる UNC 共有・混在の判定を通常版と共通化する。部分成功後に元ファイル名を再利用しても別ファイルに触れないことを確認する。別のペインからの取り消し、上書き直前の対象差し替えも含める。
2. **保存と参照を守る。** 引数付きの独立起動、同じ保存先を使う別窓との競合、異常な設定、使用中のタグ改名・削除、再起動を組み合わせる。保存される範囲を画面表示と一致させ、競合後も変更を取り出せるようにする。通常版の原本を上書きせずに引き継げることを確認する。
3. **毎日の操作を戻す。** 追加試験で確認した5つの差に期待値のアサーションを付ける。入力中の Ctrl+W、IME、無効パスからの復帰、右クリック対象、タグとごみ箱の一覧操作を検査する。支援技術が行名・選択・ソートを取得し操作できることも確認する。
4. **実機の差を測る。** 画面提示から入力反映までの遅延、物理ドラッグ、混在 DPI、タッチパッド、実アカウントの OneDrive、ネットワーク再接続、長時間運転を再評価する。コールド起動、10万件の実スクロール、スクリーンリーダーでの読み上げは今回の自動試験では未判定。

メモリや起動で優位な箇所は残し、GPUI 固有の UI を通常版に寄せる作業よりも、データ保護・保存・操作対象の共通化を優先する。
