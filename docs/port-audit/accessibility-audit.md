# アクセシビリティと UI Automation

対象は Windows 11 上の Release 2本。通常一覧、F2、分割、設定で Computer Use の要素ツリーを取得し、要素を指定したクリックとキー入力を併用した。ツリーはツールが公開した時点の表現で、UIA の全プロバイダーを列挙する検査とは範囲が異なる。ファイル名以外を含み得る未加工ログは配布せず、合成行と集計を残した。[画面条件と画像](screenshots/README.md) および [22-01～22-10](feature-comparison.md) を参照。

## 通常一覧の観測値

|要素|WPF|Rust|
|---|---|---|
|窓とボタン|Window 1、Button 22|Window 1、Button 44|
|一覧|DataGrid 1、Header 1、HeaderItem 5、DataItem 17、List 2|ListItem 9、列名はボタン5件。DataGrid、HeaderItem としては出現せず|
|その他|Text 96、Pane 2、Custom 2、Tab 1、TabItem 4、Group 1、Edit相当2、Thumb 1、Image 1|Custom 6。F2後はListItem 8、入力欄1を別途確認|
|ID表示|90箇所、`FastDataGridTrial` と `row-key/…/Sample2.txt` を識別|この取得範囲では0箇所。ポップアップ等を含む全要素にIDがないとはいえない|
|行の名前|`Row 6` と子テキストからファイルを特定|`Sample2.txt` を ListItem の名前で直接特定|
|分割時|DataGrid 2、ScrollBar 2|ListItem 10、ScrollBar 4|

DataItem の件数はファイル件数とは一致しない。条件は両版とも9項目。WPFの `ExplorerPage.FastDataGrid.cs:292`、`ExplorerPage.FastDataGrid.Rename.cs:203` と Rust の `view.rs:259,1972,2298,2334`、`view/rename.rs:67` を照合。Rust は eframe の accesskit を有効にしている。WPFで表のIDを探して列下の値を読む既存手順はRustのツリーで同じ取得先を見つけられない。Rustの行名だけでも単一項目には到達できるが、同名行が複数ペインにあるときの一意性や状態列の読上げは保証できない。

## 操作とパターンの境界

|観点|今回の到達点|次に必要な独立検査|
|---|---|---|
|AutomationId、Name、ControlType|上表のとおり。WPFの NavigationToggleButton とRustの「ナビゲーションペイン」を要素指定し両方開閉できた|ペイン・行・列の安定IDと選択行のラベルを再読込前後で照合|
|Invoke|ボタンを要素指定してクリック|直接の InvokePattern 呼出し、無効時の拒否、実行回数は未確認|
|Grid、Table|WPFには表とヘッダー、Rustにはボタンと項目|パターンの取得可否、列番号とヘッダー、セルの値をUIAクライアントから検査|
|Selection、SelectionItem|Shiftで2件選択後の表示、F5後の選択消失を確認|GetSelection、AddToSelection、RemoveFromSelection と選択イベントの対応は未確認|
|Scroll、VirtualizedItem|両版で分割時にスクロールバーを取得|画面外の Realize、スクロール量指定、仮想化後のフォーカス追従は未確認|
|Toggle、ExpandCollapse|ペインの実際の展開と設定の選択表示を確認|状態取得・変更の直接呼出し、グループ・ツリーの通知を確認|
|Value、フォーカス、Tab順、日本語IME|F2後の入力欄と Shift＋End の全名選択を確認|Valueの取得と編集、Tab一巡、モーダル中の背面への移動、実IME候補選択は未確認|
|UIAイベント・読み上げ|設定切替直後に古い要素が見える場合があり、再取得して照合|イベント購読とナレーターで焦点、進捗、警告、重複読上げを確認。単発の取得結果で背面操作が可能とは断定しない|
|高コントラスト|明暗の通常テーマのみ実測|Windowsのコントラストテーマ、フォーカス枠、色以外の手掛かりを専用環境で検査|

既定化前の優先対象は22-02。表として取得できる範囲または代替の検索・操作手順を明示し、支援技術から両ペインで「特定のファイルを名前と更新日時で判別し、選択・改名・取消ができる」ことを合格条件にする。内部入力テストのみで達成扱いにしない。
