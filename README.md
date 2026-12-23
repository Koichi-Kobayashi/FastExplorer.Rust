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

| 操作 | キー・操作方法 |
| --- | --- |
| タブを追加、閉じる、切り替える | Ctrl+T、Ctrl+W、Ctrl+Tab／Ctrl+Shift+Tab |
| 直前に閉じたタブを元の位置に戻す | Ctrl+Shift+T |
| 閉じたタブを選んで復元する、履歴を消去する | アドレスバー右端の時計ボタン |
| フォルダーを別のタブで開く | 一覧のフォルダーを右クリックして「新しいタブで開く」 |
| アドレスバーでパスを編集して移動 | Ctrl+L または Alt+D、Enter |
| この一覧を絞り込む | Ctrl+F、Enterで先頭を選択、入力中のEscで解除 |
| 戻る、進む、親フォルダー | Alt+←、Alt+→、Alt+↑ |
| 更新 | F5、Ctrl+R |
| 一覧で複数選択 | Ctrl+クリック、Shift+クリック、Ctrl+A |
| 一覧の先頭、末尾へ移動 | Home、End |
| コピー、切り取り、貼り付け | Ctrl+C、Ctrl+X、Ctrl+V |
| 新しいフォルダーを作成 | Ctrl+N |
| 空のテキストファイルを作成 | Ctrl+Shift+N |
| 名前変更、ごみ箱へ移動 | F2、Delete |
| 入力や確認をキャンセル | Esc |

閉じたタブの履歴はアプリの終了まで最大20件保持します。復元すると、フォルダーを読み直し、タブの位置、戻る・進むの履歴、並べ替え、絞り込み条件を戻します。読み込めなかった場合は履歴から再試行できます。閉じる前の行選択とスクロール位置は復元しません。

新規作成はツールバーのフォルダーと用紙のボタン、または一覧の余白の右クリックからも実行できます。WPF版と同じキー割り当てです。同名の項目があるときは `(1)` から連番を付けます。

作成後は対象の行を選択し、一覧の上に名前入力欄を表示します。Ctrl+Aで拡張子を含む名前全体を選択し、入力後にEnterで確定します。**Escは名前変更だけを取り消し、作成した項目は残します。** 作成・変更した名前が絞り込み条件に合わないときは、対象を表示するために絞り込みを解除します。

ツールバーの「この一覧を絞り込む」では、今のフォルダー内の名前を大文字・小文字を区別せず部分一致で検索します。`*.txt` や `資料1?.TXT` などのワイルドカードも使えます。条件はタブごとに保持し、別のフォルダーへ移動すると解除します。絞り込み後の全選択は表示中の結果だけが対象です。

アドレスバーのフォルダー名をクリックすると、その階層へ移動します。右端の鉛筆ボタンからはパスを直接入力できます。ツールバーのリンクのアイコンを押すと現在のフォルダーのフルパスをコピーできます。

マウスの戻るボタン、またはファイル一覧の行より下の余白を左ボタンでダブルクリックすると、親フォルダーへ移動します。移動履歴を戻るには、ツールバーの「戻る」ボタンを使います。

サイズ列は、ファイルを1 KB（1,024バイト）単位で切り上げて表示します。桁区切りはWindowsの地域設定に従い、フォルダーは `<DIR>` と表示します。

一覧の行をダブルクリックすると、フォルダーなら移動し、ファイルなら関連付けられたアプリケーションで開きます。ドライブ横の展開ボタンを押すと、その階層の子フォルダーを読み込みます。ホームにはWindowsが返すユーザープロファイルフォルダーを表示し、「ドライブ」に各ドライブを表示します。最後のタブはウィンドウを閉じるまで表示されます。

- [アーキテクチャとロードマップ](docs/architecture.md)
- [WPF版の機能一覧とRust移植状況](docs/feature-matrix.md)
- [Windows ReactorのAPIと制約](docs/reactor-limitations.md)
- [性能計測と再現手順](docs/performance.md)
