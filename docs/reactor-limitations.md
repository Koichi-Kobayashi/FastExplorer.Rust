# Windows Reactor 0.100.0の調査

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.md) · [設計とロードマップ](architecture.md) · [共通データの仕様](interoperability/README.md)

> Windows Reactorを使用していた旧版（`4826d90`）の調査記録です。現行版は[eguiとeframe](architecture.md)を使います。以下のWindows App Runtimeの要件は旧版にのみ適用されます。

Cargoで公開されている `windows-reactor 0.100.0` を固定しました。配布クレートの `.cargo_vcs_info.json` が指すMicrosoftのコミットは `a57cc321bfdbac6bb98c488ba49f399da8fcb98a` です。開発ブランチの `window_frame` などは公開版と異なります。[公開API](https://docs.rs/windows-reactor/0.100.0/windows_reactor/)・[対応コミットのサンプル](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| 項目 | 0.100.0での選択 |
| --- | --- |
| Component、ComponentContext、ViewContext、Message | Componentに型付きMessageを定義し、ViewContextからコントロールのイベントを接続 |
| バックグラウンド | `spawn_background_with_rejection` と `CancellationToken` |
| WindowRef | 公開インターフェイスの中心はウィンドウを開く・閉じる操作。生のHWNDや任意のXAMLオブジェクトを取得するための公開APIなし |
| TitleBar、TabView、ツールバー | タイトルとタブはネイティブコントロール。ツールバーはWPF版の配置に合わせてGridとButtonで構成。行とツールバーではアイコンや文字とクリック用ボタンを重ね、ボタン内の余白による見切れを防ぐ |
| NavigationView、SplitView | コンテンツとナビゲーションペインの自由度からSplitViewを使用 |
| TreeView | 0.100.0では項目呼び出しを取得可能。展開時の取得には階層ごとの展開ボタンで子フォルダーを遅延取得 |
| ListView、ItemsRepeater、VirtualSource | 公開版のListViewではVirtualSourceを設定できないため、ItemsRepeaterを有限高さのScrollViewer内に配置。選択はアプリ側で管理 |
| BreadcrumbBar | ネイティブのパンくずで親階層へ移動。公開APIのクリック通知が表示文字列を返すため、同名の階層は表示ラベルで区別し、実際の移動には元のPathBufを使用 |
| KeyAccelerator | Ctrl+Rは公開APIを利用。キーの種類と修飾が限定されるため、Ctrl+TなどはこのアプリのUIスレッドだけを対象とするWin32フックを使用 |
| コンテキストメニュー | この版のReactorのメニューは通常クリックで開くため、ファイル行の右クリックにはWin32のポップアップメニューを使用。Explorerが登録する追加のShell拡張メニューは対象外 |
| ドラッグ＆ドロップ | ReactorのBorderが受け取るStorageItemsをShellコピーへ渡す。試作はExplorer等からのドロップ受け入れを実装 |
| ライト／ダーク、Mica | `WindowVisuals` でMicaを指定。`on_color_scheme` でWPF版の既定色を切り替える。不透明な一覧や操作バーは背景の影響を受けない |
| 配布 | フレームワーク依存。0.100.0同梱のメタデータではx64 Runtime 2.4.0が最低。自己完結配布は同バージョンの `windows-reactor-setup::as_self_contained` で選択可能 |

背景処理や仮想化の採用は、固定コミットの `virtual/src/lib.rs` と `samples/examples/async_state.rs` を参照しました。フレームワーク配布版には、ネイティブ要素アクセスを提供しないという連携境界があります。独自のCOMバインディングやWindows Reactorの内部構造に依存する対応はロードマップに含めていません。[仮想化サンプル](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs)・[ランタイムの配布手順](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Explorerとの同等性については、任意のShell拡張によるコンテキストメニュー、ファイルごとのオーバーレイとサムネイル、選択状態の読み上げ支援に追加の実装・検証が必要です。Home／Endによるスクロール、Ctrl+A、Ctrl+T／W／Tab、名前変更時のEscは実機で確認しました。Explorer相手のクリップボード操作、ごみ箱、ドロップの一連の操作は実機で未検証です。
