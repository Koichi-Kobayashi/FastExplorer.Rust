# Rust の終了と WPF の待機

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [共通データの仕様](README.md)

## Rust の起動と終了

Rust の通常起動、フォルダー指定、[起動要求 v1](launch-protocol.md) の `Open` と `NewWindow` はいずれも独立したプロセスでウィンドウを開く。既存の窓に起動を転送せず、複数の窓を個別に閉じられる。ウィンドウを閉じると、[セッションの保存条件](session-schema.md) に従って保存を終え、そのプロセスを終了する。通知領域への格納、非表示の待機、サインイン時の事前起動は行わない。

`window_settings.json` の `KeepRunningInBackground` は WPF 専用。Rust は `true`、`false`、キーの欠落をそのまま保ち、旧 Rust の `preferences-v1.txt` に `resident=true` が残っていても待機しない。

## 同じプロファイルで待機中の WPF への通知

1. 対応する WPF は、非表示で待機する間だけユーザー、Windows セッション、設定保存先ごとに一つの Mutex を所有し、終了判断用の自動リセットイベントを作る。イベント名は `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF`。SID はユーザー SID のバイナリを大文字16進数で表した値、hash は [設定の保存](settings-schema.md) と同じ `window_settings.json` のパス識別子。
2. Rust は起動後、本体の初回表示に成功した時点で一度だけ [既存のイベントを開いて通知](../../src/interop/launch.rs) する。引数の拒否や表示前の失敗、起動計測では通知しない。待機先や通知機能がない場合も通常起動を続ける。Rust は待機枠を取得せず、イベントを新設せず、WPF の終了を待たない。
3. 通知後は WPF が Dispatcher で同じ待機枠の所有と非表示状態を再確認する。待機中で更新・終了処理に入っていない場合だけ WPF 自身が通常終了する。表示中の窓、既に復帰した窓、別の待機に切り替わった窓は終了しない。

この通知はウィンドウの転送や書き込みの排他を保証しない。設定パスが異なる場合や、イベントに対応しない旧 WPF からの切り替えについては [互換方針](compatibility-policy.md) を参照。旧 WPF が逆方向の `.Retire.Rust` を探しても、現行 Rust は受信用イベントを作らない。

## WPF の高速再起動と Windows サインイン

WPF の `Open` は同じ WPF の待機先へ接続できる。再表示、トレイ登録失敗、終了時には待機枠を解放する。再表示後もプレビュー用トレイが残ることがあるため、アイコン数と待機所有者数は別に数える。

WPF の `FastExplorer.Msix/Package.appxmanifest` にある `FastExplorerStartup` の初期値は無効。`--startup-task` と事前起動予約は WPF 専用で、Rust はこの引数を拒否する。
