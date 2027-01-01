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

<p align="center">
  <img src="docs/readme/ja/cover.jpg" width="100%" alt="Fast Explorer — Windows 11 向けの Rust 製ファイルマネージャー">
</p>

<p align="center">
  <strong>よく使うフォルダーをタブにまとめて、コピー元とコピー先を左右に。</strong><br>
  Fast Explorer は、Windows 11 向けに Rust で開発中のファイルマネージャーです。
</p>

<p align="center">
  <a href="#試してみる"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#試してみる"><strong>ダウンロードとビルド</strong></a>　·　
  <a href="docs/guide.md">操作ガイド</a>　·　
  <a href="CHANGELOG.md">更新履歴</a>　·　
  <a href="docs/performance.md">性能計測</a>　·　
  <a href="docs/feature-matrix.md">WPF 版からの移植状況</a>
</p>

> [!IMPORTANT]
> **WPF 版をお使いの方へ**　通常起動では設定、お気に入り、タブ、タグ、列幅を WPF 版と共有します。同時書き込みによる競合を防ぐため、バックグラウンドで待機中の WPF 版も終了し、設定をバックアップしてください。最初は[検証用の設定で起動](#試してみる)してください。

## タブを作業ごとにまとめる

撮影地ごとのフォルダーは「信州の旅」、編集と入稿のフォルダーは「秋の写真集」に。タブを右クリックしてグループに名前と色を付けると、見出しをクリックするだけでまとめて折りたためます。

<img src="docs/readme/tabs.png" width="100%" alt="ライトテーマの Fast Explorer。左にピン留めとタグ、中央に青とオレンジの縦タブグループ、右に上高地の写真一覧">

タイトルバーの矢印で、タブを選んだ順に戻れます。閉じたタブは <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>T</kbd> で、絞り込みやスクロール位置も含めて復元できます。[タブの使い方](docs/guide.md#縦タブとタブの選択履歴)

## ふたつのフォルダーを並べる

写真の一覧を左に残したまま、右側で写真集の入稿先を探せます。左右のタブ、移動履歴、選択状態はそれぞれ独立しています。

<img src="docs/readme/split.png" width="100%" alt="ダークテーマの Fast Explorer。左に上高地の写真、右に写真集の制作ファイルを表示した左右分割の例">

ツールバーの分割ボタンで切り替えます。反対側の一覧へドラッグするときは <kbd>Ctrl</kbd> でコピー、同一ドライブ内なら <kbd>Shift</kbd> で移動できます。別ドライブから Rust 版の一覧へドロップすると、<kbd>Shift</kbd> を押していてもコピーになります。[左右分割と別ウィンドウ](docs/guide.md#左右分割と別ウィンドウ)

## キーボードで試す

| やりたいこと | 操作 |
| --- | --- |
| 写真だけに絞り込む | <kbd>Ctrl</kbd> + <kbd>F</kbd> で `*.jpg` を入力。<kbd>Esc</kbd> で解除 |
| 画像やテキストの中身を確認する | <kbd>Alt</kbd> + <kbd>P</kbd> でプレビューを開き、<kbd>↑</kbd> <kbd>↓</kbd> で次のファイルへ |
| よく使うフォルダーへ仕分ける | 1件選んで <kbd>Space</kbd> を2回。移動先を選んで <kbd>Enter</kbd> |
| 拡張子を残して名前を変える | <kbd>F2</kbd> でその行を編集。<kbd>Enter</kbd> で確定、<kbd>Esc</kbd> で中止 |
| ZIP や 7z を展開する | <kbd>Ctrl</kbd> + <kbd>E</kbd> で展開先を指定。<kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd> でスマート展開 |
| 右側だけ更新日時で並べ替える | 左右分割中に `/R sort date` を実行。コマンド一覧は `/help` |

[すべてのキー操作](docs/guide.md#キー操作) · [色付きタグ](docs/guide.md#タグ) · [Git の状態表示](docs/guide.md#gitなどのアイコンオーバーレイ) · [元に戻す・やり直す](docs/guide.md#操作履歴) · [テーマと背景画像](docs/guide.md#設定と操作ガイド)

## 10万件のフォルダーを開く

一覧の列挙と並べ替えはバックグラウンドで進め、画面に収まる行だけを描画します。10万件のフォルダーを開いた状態から、セッションを復元して計測しました。

<table align="center">
  <tr>
    <th>ファイル列挙</th>
    <th>並べ替え</th>
    <th>起動要求から描画ログまで</th>
    <th>初回の描画対象</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 行</strong> / 100,000 件</td>
  </tr>
</table>

Windows 11 x64、Rust 版 `2ff73ad` の Release ビルド、詳細表示、タブ1枚、Shell アイコン有効。時間はウォーム起動5回の中央値です。描画ログは描画命令を組み立てた時点で記録します。画面に表示されるまでの時間や、操作可能になるまでの時間は含みません。

本体の Working Set は中央値 **151.4 MiB** でした。最新の WPF 版との同条件での比較は未完了です。[測定条件・全結果・再現手順](docs/performance.md#100k) · [設定共有前後の計測](docs/interoperability/report.md#性能測定)

## 試してみる

### [v0.4.0 プレリリース](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

`FastExplorer.exe` をダウンロードしたフォルダーで新しい PowerShell を開き、次のコマンドを実行します。普段の設定とは別に保存されます。ファイルの操作は実物に反映されるので、コピーでお試しください。使い終えたら、この PowerShell を閉じてください。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### 開発環境

- Windows 11 x64、OpenGL 対応のグラフィックスドライバー
- Visual Studio Build Tools の「C++ によるデスクトップ開発」、MSVC x64 ツールセット、Windows SDK
- rustup と [Rust 1.100.1](rust-toolchain.toml)
- 以下の手順と計測スクリプトには PowerShell 7 を使用

### ビルドと初回起動

リポジトリのルートで実行します。専用の設定フォルダーと空の作業フォルダーを `measurements` に作り、[開発用ランチャー](scripts/Start-Interop.ps1)から Rust 版を新しいウィンドウで起動します。

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "ビルドに失敗しました" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

同じ設定で起動し直すには、同じ PowerShell で最後の行をもう一度実行します。設定の保存先を分けても、アプリから開いたファイルへの変更は実物に反映されます。[WPF 版と併用する前に](docs/interoperability/README.md)

<details>
<summary><strong>クリーンな Windows 11 で実行する</strong></summary>

OpenGL 対応のグラフィックスドライバーが入った PC に `target\release\FastExplorer.exe` をコピーします。実行先に Windows App Runtime、.NET、Rust をインストールする必要はありません。

ダブルクリックで通常起動すると、`%LOCALAPPDATA%\FastExplorer` の共有データを読み書きします。最初に開くフォルダーを指定するには、PowerShell で `& .\FastExplorer.exe 'C:\作業フォルダー'` を実行します。

英数字は Segoe UI、日本語は Yu Gothic UI を優先します。日本語フォントがない場合は Windows の言語設定から追加してください。Yu Gothic UI がない場合は Meiryo UI、MS UI Gothic の順に探します。絵文字は単色表示です。

</details>

<details>
<summary><strong>品質チェックとターゲット指定ビルド</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

ターゲットを指定した場合の出力先は `target\x86_64-pc-windows-msvc\release\FastExplorer.exe` です。付属のスクリプトはターゲットを省略した場合の `target\release\FastExplorer.exe` を使います。

</details>

## プロジェクト

[リリース手順](docs/release.md) · [公開用 PowerShell スクリプト](scripts/Publish-Release.ps1)

[Fast Explorer の WPF 版](https://github.com/Koichi-Kobayashi/FastExplorer)から、操作感を引き継ぎながら Rust へ移植しています。画面は [egui](https://docs.rs/egui/0.38.1/egui/) と [eframe](https://docs.rs/eframe/0.38.1/eframe/) の OpenGL 描画を使い、ファイル操作や右クリックメニューは Windows Shell と連携します。

[設計とロードマップ](docs/architecture.md) · [機能一覧](docs/feature-matrix.md) · [共通データの仕様](docs/interoperability/README.md) · [旧 Windows Reactor 版の調査記録](docs/reactor-limitations.md)

[MIT License](LICENSE)
