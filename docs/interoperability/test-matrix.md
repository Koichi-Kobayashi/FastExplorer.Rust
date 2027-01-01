# 相互運用テストと回帰試験

[現行の起動仕様](launch-protocol.md) と、[共通基盤の初期実装時の試験結果](report.md) を区別する。隔離した一時プロファイルだけで実行する。

## 再現手順

Windows 11 x64、PowerShell 7、Rust MSVC、.NET 10 SDK、WPF ビルドで参照する隣接 wpfui リポジトリが必要。両言語のビルド対象は Release。リポジトリ直下で実行する。

```powershell
cargo build --release --locked
./scripts/Prepare-Interop.ps1 -PrepareStartup
./scripts/Test-Interop.ps1 -Release -Measure
cargo test --release --test window_lifecycle -- --ignored --test-threads=1
./scripts/Measure-InteropStartup.ps1 -Repeats 5
./scripts/Test-InteropWindows.ps1 -Repeats 3
```

Prepare-Interop は指定した WPF コミットを Git から新しい target/wpf-copy-* に展開し、既存リポジトリには書き込まない。-Offline は依存関係がローカルにある場合に使用する。-PrepareStartup は保存先をテスト専用に変更した比較用バイナリもビルドする。通常の変更前アセンブリは、ファイルを明示してサービス試験だけに使う。テスト用の exe を直接起動しない。

Test-Interop は [C# の検証コード](../../tests/interop/Program.cs) と [Rust の検証コード](../../src/interop/tests.rs) を別々のプロセスで実行する。検証データとログは measurements/interop-* に毎回新規作成する。空のオブジェクト、絵文字を含むフォルダー、将来の JSON 属性、独立した SQLite をケースごとに生成する。-NoBuild は Peer.dll をビルド済みの場合のみ指定する。異常終了させるのは専用のテストプロセス自身だけ。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path (Get-Location) ("target/reg-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path $env:FAST_EXPLORER_SETTINGS_DIR
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
& ./target/wpf-interop/PersistenceRegression.exe
& ./target/wpf-resident/ResidentRegression.exe
```

上記の環境変数を設定する場合は専用の PowerShell を使い、そのセッションを検証後に閉じる。

## 現行版でのウィンドウの確認項目

- [window_lifecycle](../../tests/window_lifecycle.rs) は WPF の `KeepRunningInBackground` が true、false、欠落の各場合に Rust の通常終了と再起動、設定値・タブとロックの保持を確かめる。旧 Rust の `resident=true` が残る場合と複数窓の個別終了も対象。
- [Test-InteropWindows](../../scripts/Test-InteropWindows.ps1) は WPF の待機からの再表示を繰り返し、表示中の WPF が Rust の起動後も残ること、不正な Rust 起動要求で WPF が待機を続けること、Rust の表示成功後に同じプロファイルの待機中の WPF が通常終了することを確認する。続いて Rust の `Open` と `NewWindow` で独立した窓を開き、別の窓を閉じても最初の窓が残ること、終了後も WPF の設定が true のままであることを確認する。最後の WPF 起動に限り、検証プロファイルの待機設定を無効にして通常終了を確認する。
- `measurements/windows-*/samples.csv` の再表示時間と待機時のメモリは WPF のみを対象とする。Rust の通常起動は別途計測する。

## 共通基盤の初期実装時の確認結果（Rust の常駐廃止前）

以下は当時の試験条件での合格記録。待機枠の相互引き継ぎと Rust の再表示は現行版の試験項目に含めない。

|区分|検証内容|結果|
|---|---|---|
|WPF → Rust → WPF|テーマ、密度、縦タブ、分割、選択、ロック、グループ名・色・折りたたみ、右タブの明示削除、お気に入り、タグ、列幅|合格。値の往復はサービス単位。全属性の画面表示までは未検証|
|Rust → WPF → Rust|テーマ、単一ペイン、ロック、グループ名とタグ名の再編集|合格|
|更新前の WPF で読む|Rust で生成した設定、タブ、ロック、タグ、DB 整合性|合格。既存 HEAD に対する読み取りのみ|
|JSON|ネスト配列、未知のグループ属性、コメント、末尾カンマ、大きな整数、破損時の保存拒否、WPF 退避失敗|合格|
|同時保存|同じ初期データから片側で言語、他方でスワイプ、同一パスの訪問2回と1回を合算。古い画面の分割状態による上書き防止|合格。セッション競合は Rust 内でも独立に確認|
|UI と競合|WPF の STA スレッドでロック中に2件の保存要求、解放後にキューを排出し再読込|合格。入力遅延全体の測定とは別|
|DB|両言語の初期化、同時作成、別々のタグの追加、反対側からの更新、WAL、全ユーザー定義オブジェクトの DDL 照合|合格。列幅 DB は Rust → C# で値を確認|
|ロックと復旧|C# の未コミット中に Rust が確定済みの値を読み、書き込みは SQLITE_BUSY。Mutex と未確定トランザクションを保持したテストプロセスの終了後に再開|合格。integrity_check=ok、foreign_key_check は行なし|
|旧タグ・将来版|旧テキストの一回限りの取り込み、元データ保持、システムタグ削除拒否、未知バージョンでの書き込み拒否|Rust で合格|
|待機|両方向で枠の所有、他方が取得できないこと、相手の準備完了通知による返却|合格。実際の C# と Rust の別プロセス|
|Rust ウィンドウ|通常表示2枚の維持、非表示だけに C# の準備完了通知、再取得、常駐からの復帰、最大化・初回描画、終了|デスクトップで3件合格|
|実行ファイルの相互切り替え|WPF → Rust → WPF の通常終了、非表示待機と再表示、同じハンドルの確認、両方向の待機枠返却|合格。再表示は各3回|
|WPF 既存回帰|保存11件51検証、常駐17件191検証。二重の事前起動要求、待機再利用、無効化、タスクバー再作成、更新、終了|合格。OS のサインアウトや Store 本番更新は模擬のみ|

## 未完の検証

- WPF の待機解除と Rust の表示が重なった場合、初期化中・終了中の連続要求、PID 再利用、送信元の偽装、応答だけ失われた場合の重複排除、別セッションからのアクセス。
- WPF が先に書き込む途中での実機電源断、低空き容量、ネットワーク上のプロファイル、巨大なタグ DB、長時間のロック、実際のバージョンアップ。今回は新しいスキーマを作らず、v1 同時初期化と将来版の保護を検証した。
- 高 DPI 混在、特殊仮想タブ、アクティブペインと左右比率、全設定項目の組合せ、Windows 側での無効化・サインアウト・Store 更新、公開済み MSIX 実体でのテスト。
