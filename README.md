# FastExplorer.Rust

Windows 11 x64向けの「Fast Explorer」試作です。RustとMicrosoftのWindows ReactorでWinUI 3のネイティブ画面を構築しています。試作の評価条件と実測は[性能計測](docs/performance.md)に記載しています。

## クリーンなWindows 11で実行

1. Microsoftの配布ページから **Windows App Runtime 2.4.0以上の2.x系 x64版** のインストーラーを入手して実行します。Reactor 0.100.0は起動時に `Microsoft.WindowsAppRuntime.2` の互換パッケージを解決します。[Microsoftのランタイム配布ページ](https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads)
2. `FastExplorer.exe` を任意のフォルダーに配置し、エクスプローラーから実行します。初期フォルダーを指定する場合は、PowerShellで `& .\FastExplorer.exe 'C:\作業フォルダー'` を実行します。

アプリ本体はフレームワーク依存のアンパッケージ形式です。別PCへコピーする際に必要な本体ファイルは `FastExplorer.exe` です。インストール済みランタイムの確認には以下を使用します。

```powershell
Get-AppxPackage Microsoft.WindowsAppRuntime.2 | Select-Object Name, Version, Architecture
```

## 開発環境

- Windows 11 x64
- Visual Studio Build Toolsの「C++によるデスクトップ開発」、MSVC x64ツールセット、Windows SDK
- rustupとRust 1.100.1。固定バージョンと開発コンポーネントは `rust-toolchain.toml` に定義
- UI計測スクリプトにはWindows上のPowerShell 7

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-pc-windows-msvc
& .\target\x86_64-pc-windows-msvc\release\FastExplorer.exe
```

ターゲットを省略した同じホスト上のビルドでは `target\release\FastExplorer.exe` に出力されます。付属スクリプトはこのパスを既定にしています。

## 操作

| 操作 | キー |
| --- | --- |
| タブを追加、閉じる、切り替える | Ctrl+T、Ctrl+W、Ctrl+Tab／Ctrl+Shift+Tab |
| アドレスバーでパスを編集して移動 | Ctrl+L または Alt+D、Enter |
| この一覧を絞り込む | Ctrl+F、Enterで先頭を選択、入力中のEscで解除 |
| 戻る、進む、親フォルダー | Alt+←、Alt+→、Alt+↑ |
| 更新 | F5、Ctrl+R |
| 一覧で複数選択 | Ctrl+クリック、Shift+クリック、Ctrl+A |
| 一覧の先頭、末尾へ移動 | Home、End |
| コピー、切り取り、貼り付け | Ctrl+C、Ctrl+X、Ctrl+V |
| 名前変更、ごみ箱へ移動 | F2、Delete |
| 入力や確認をキャンセル | Esc |

ツールバーの「この一覧を絞り込む」では、今のフォルダー内の名前を大文字・小文字を区別せず部分一致で検索します。`*.txt` や `資料1?.TXT` などのワイルドカードも使えます。条件はタブごとに保持し、別のフォルダーへ移動すると解除します。絞り込み後の全選択は表示中の結果だけが対象です。

アドレスバーのフォルダー名をクリックすると、その階層へ移動します。右端の鉛筆ボタンからはパスを直接入力できます。ツールバーのリンクのアイコンを押すと現在のフォルダーのフルパスをコピーできます。

マウスの戻るボタン、またはファイル一覧の行より下の余白を左ボタンでダブルクリックすると、親フォルダーへ移動します。移動履歴を戻るには、ツールバーの「戻る」ボタンを使います。

サイズ列は、ファイルを1 KB（1,024バイト）単位で切り上げて表示します。桁区切りはWindowsの地域設定に従い、フォルダーは `<DIR>` と表示します。

一覧の行をダブルクリックすると、フォルダーなら移動し、ファイルなら関連付けられたアプリケーションで開きます。ドライブ横の展開ボタンを押すと、その階層の子フォルダーを読み込みます。ホームにはWindowsが返すユーザープロファイルフォルダーを表示し、「ドライブ」に各ドライブを表示します。最後のタブはウィンドウを閉じるまで表示されます。

- [アーキテクチャとロードマップ](docs/architecture.md)
- [WPF版の機能一覧とRust移植状況](docs/feature-matrix.md)
- [Windows ReactorのAPIと制約](docs/reactor-limitations.md)
- [性能計測と再現手順](docs/performance.md)
