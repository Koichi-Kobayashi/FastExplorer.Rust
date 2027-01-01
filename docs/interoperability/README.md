# Fast Explorer の WPF・Rust 相互運用

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [設計とロードマップ](../architecture.md) · [旧 Windows Reactor 版の調査記録](../reactor-limitations.md)

ここが共通仕様の正本です。対象は Windows 11 x64、WPF `6dd0b8c` と Rust `7e6308f` を基点にした開発版です。

**現段階は隔離プロファイルでの評価用です。** Rust 製品コードは通常起動時に既存 WPF 版の設定・DB を読み書きします。WPF 側の変更は FastExplorer リポジトリに反映済みです。[検証再現用の差分](wpf.patch) は基点のコミットから検証コピーを作るために使います。反映済みの作業ツリーへの再適用は不要です。修正前の WPF 版は共通の競合対策と待機管理に未参加です。実データでの同時利用を開始する前に [配布と切り戻し](compatibility-policy.md) を確認してください。

|目的|参照先|
|---|---|
|共通基盤の初期実装と当時の試験・計測結果|[日本語の実装・検証報告書](report.md)|
|保存先、プロパティ、既定値、未知項目、履歴、排他|[設定とお気に入り](settings-schema.md)|
|タブ・グループ・分割と保存競合|[セッション](session-schema.md)|
|テーブル、型、制約、シード|[SQLite](sqlite-schema.md)、[タグ DDL](data-v1.sql)、[列幅 DDL](widths-v1.sql)|
|ロック、WAL、接続と移行|[同時利用](sqlite-concurrency.md)、[SQLite ビルド情報](sqlite-options.txt)|
|実装選択、要求形式、IPC と失敗時の扱い|[起動](launch-protocol.md)|
|ウィンドウを閉じたときの動作、WPF への通知、Windows サインイン|[Rust の終了と WPF の待機](resident-process.md)|
|テストの再現、未検証のケース|[試験一覧](test-matrix.md)|

## 実データを使わない起動

[ビルドと検証手順](test-matrix.md) で検証用の実行ファイルを準備してから、次のように新しいプロファイルを作ります。起動するのは手元の検証ビルドです。開発用ランチャーは設定画面や Windows スタートアップの登録を変更しません。

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

セッションの復元を確かめるときは `-Folder` を省略します。Rust は `-NewWindow` の有無にかかわらず独立起動し、窓を閉じると終了します。WPF で高速再起動を有効にしても Rust は待機しません。

2つのプロセスは同じ FAST_EXPLORER_SETTINGS_DIR を使います。ファイル操作の対象は必ず検証フォルダーに限定してください。設定保存先の隔離は OS のファイルアクセス権を制限するものではありません。
