# 起動要求 v1

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [共通データの仕様](README.md)

[実装選択と引数](#launch) · [起動引数の対応表](#arguments) · [実装別の通信](#ipc) · [保証の限界](#limits)

<a name="launch"></a>

## 実装選択と引数

開発用 [Start-Interop.ps1](../../scripts/Start-Interop.ps1) は、隔離プロファイルの `launch.json` にある `{"DefaultImplementation":"WPF"}` を読む。値は WPF または Rust。ファイルなしなら WPF。明示した -Implementation が優先する。未知の実装を exe のパスに解釈しない。通常の製品起動でこのファイルを読む共通ランチャー、設定画面、Store 配布は対象外。

```text
--fast-launch-v1 WPF|Rust <32桁の16進GUID> Open|NewWindow [絶対フォルダーパス]
```

- 引数は一つずつ渡す。対象が自身と違う、版1の引数が不正、相対パスの場合は終了コード 2。要求 ID は診断用で永続的な重複排除には使わない。起動先を自動的に別の実装へ変更しない。
- WPF の `Open` は WPF の待機先を探す。受理されれば呼び出しプロセスは終了するため、起動プロセス ID と表示先が異なる。待機先なし、応答拒否、通信失敗時は新しく表示する。`NewWindow` は転送を省略する。
- Rust は `Open` と `NewWindow` のどちらでも独立したプロセスで開く。通常の引数なし、フォルダー指定でも同じ。タブの転送や言語変更といった内部処理には専用の入口を使う。v1 はファイル実行・関連付け・任意コマンド・更新要求を転送しない。

<a name="arguments"></a>

## 起動引数の対応表

| 用途 | WPF 版 | Rust 版 |
| --- | --- | --- |
| 通常起動 | 引数なし、またはフォルダーを指定。WPF の待機窓を再利用できる | 同じ引数で常に独立起動 |
| 開発用ランチャー | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| タブを別窓で開く | `--single-tab [場所] [--position X,Y]` | この形式も受理。場所省略でホーム、通常の保存セッションは復元・上書きしない |
| Rust 内部のタブ転送 | 使用しない | `--receive-tab [--position X,Y]` と標準入力。位置は物理ピクセル |
| Rust 内部の言語再起動 | 使用しない | `--restart-window` と標準入力 |
| Store 更新後の再開 | `--store-restart` | `--rust-store-restart-v1` と専用の再開券。WPF 用の券は受け取らない |
| サインイン時の待機 | `--startup-task` | この引数は拒否 |
| 補助プロセス | `--shell-overlay-worker` | `--shell-icon-worker`、`--network-worker`。WPF 用の引数は拒否 |

`--single-tab` は WPF の内部呼び出しとの互換用。Rust 版ではドライブ・UNC の絶対パスと認識済みの仮想パスだけを許可する。場所の重複、不明なフラグ、デバイスパス、不正な座標は終了コード 2 で拒否する。位置は負数と小数にも対応し、WPF の論理座標をシステム DPI 基準で物理ピクセルに直して最寄りの画面に収める。単独の `--position` は拒否する。通常起動に内部引数は不要。

<a name="ipc"></a>

## 実装別の通信

両実装は起動引数を共有する。待機中のウィンドウを起動時に再利用する通信は WPF 内に限る。

**WPF** は同名・同一セッションのプロセスから `Local\FastExplorer.Resident.{scope}.{pid}` イベントが通知状態の候補を探す。scope は SID 文字列、セッション番号、大文字の exe 絶対パスを縦棒でつないだ UTF-8 の SHA-256 を大文字16進数にした先頭24桁。検証用の保存先を指定したときだけ、ハッシュ前に縦棒と大文字の絶対保存先を追加する。

パイプ名は `FastExplorer.Resident.{scope}.{pid}`。CurrentUserOnly、接続待ち150 ms、送信側全体2秒、受信側1.5秒。4バイトの little-endian 符号付き長さと、最大32,768バイトのペイロード。先頭2バイトは版1とパス有無0/1、残りは UTF-8。応答1バイトの1が受理、0が拒否。既存の shell: と tag: は WPF 内だけで扱う。

**Rust** は本体の初回表示に成功したときだけ、同じプロファイルで待機中の WPF に [`.Retire.WPF` イベント](resident-process.md) で通知する。終了するかどうかは WPF が判断する。既に開いている Rust の窓にタブを移す通信は、この通知や起動要求とは独立している。

<a name="limits"></a>

## 保証の限界

同一ユーザー・セッションとプロファイルを境界とする。イベント自体は送信元の署名を証明しない。別ユーザーによる接続、同一ユーザーの別プロセスによる偽装、PID 再利用、応答消失の網羅試験は未実施。WPF 版のパイプでは受理直後の応答消失で重複し得る。正式なランチャーでは受信側の要求 ID 記録、結果照会、送信元トークン・パッケージ識別とアクセス権の検査を追加し、古い通信方式のまま再送しない。
