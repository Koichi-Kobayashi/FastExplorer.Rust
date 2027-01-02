# 通常版とGPUI版の機能比較

2027-01-03　main `b450b46`　通常版 FastExplorer.exe（egui）から FastExplorerGpui.exe への移植

[操作別の全468行](gpui-feature-details.md) ・ [絞り込み用CSV](gpui-feature-comparison.csv) ・ [実装差](#gaps) ・ [検証待ち](#checks) ・ [大項目](#topics)

**操作単位の移植完了率は 277 / 455（60.9%）。残り178件のうち、実装に差があるのは81件、検証待ちは97件。**
これは操作を同じ重みで数えたソース比較。残工数や実機試験の合格率は示さない。例えば、分割線のダブルクリックと複数フォルダーの結合は各1件になる。

| 判定 | 件数 | 判定基準 |
| --- | ---: | --- |
| 対応 | 266 | 同じ操作目的と主要な処理経路を確認。すべての境界条件を実機で保証するものではない |
| 方式差 | 11 | 入口や実装が異なっても同じ目的を果たすと今回判断したもの。下の一覧で個別に確認可能 |
| 部分対応 | 56 | 操作できるが対象・条件・手順の一部に差がある |
| 未対応 | 25 | 通常版の当該操作に相当する経路をGPUI版で特定できなかった |
| 要検証 | 97 | 経路の有無だけでは判断できず、環境・組合せ・結果の比較を要する。未実装とは断定しない |
| 対象外 | 13 | 常駐など通常版で廃止済み、通常版に対応する基準がない、配布形態の対象外など。分母から除外 |

- 分母は [既存の操作台帳](current-feature-comparison.csv) の417行に追加51行（IDに A）を足し、対象外を引いた455件。分子は対応と方式差の合計。方式差を含めない場合は 266 / 455（58.5%）。部分対応に半点は与えていない。
- 残件は部分対応＋未対応＋要検証。複数の操作差が同じ修正で解消する場合がある。実装差と検証待ちを重複計上せず、差が判明した行は実装差に分類した。
- 通常版の現行機能を基準とする。旧台帳のWPFとの差分判定、P0・P1の課題数、テスト数は完了率に転用していない。GPUI独自の追加機能による加点もない。
- 各分類名から両版の参照先と操作条件へ移動できる。CSVの比較IDは GP- 付き。本文の短いIDはこの接頭辞を省略した。

## 優先して確認したい違い

1. **保存先と引き継ぎ**　共有JSONの初回取り込みと専用設定での再起動はできる。お気に入りや設定の共有先への書き戻し、既存の列幅DBや個人タグの引き継ぎに差がある。通常版と交互に編集する前に、どこまで共有するかを決める必要がある。[保存の調査](gpui-reaudit-storage.md)
2. **転送と仮想一覧**　複数の同名フォルダーの結合には対応範囲がある。新規項目との混在、ネットワーク、外部アプリとの移動時の元データの扱いを優先して確認する。通常の一覧で使える矩形選択は、タグ結果とごみ箱では使えない。[既存の転送・タグ試験](gpui-reaudit.md)
3. **日常の入力とタブ**　通常版で最後のタブを残す[Ctrl+W](gpui-feature-details.md#gp-08-a38)は、GPUI版ではペインや窓を閉じる。[Ctrl+Tab](gpui-feature-details.md#gp-05-12)は折りたたんだグループを展開する。[タグ結果でのAlt+Enter](gpui-feature-details.md#gp-17-a46)がプロパティを出さず開く処理へ進む点や、[ごみ箱での修飾キー付きDelete](gpui-feature-details.md#gp-10-a44)も優先して実窓で確認したい。
4. **実環境**　物理マウス、IME、OneDrive、外部ドロップ、支援技術での読み上げは関連する自動試験があっても実際の組合せを確認する。性能値は[別の同一PC比較](gpui-performance-comparison.md)を参照。

## 分類別の進捗

| 分類 | 対象 | 対応 | 方式差 | 部分対応 | 未対応 | 要検証 | 対象外 | 完了率 | 残件 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [01 窓の操作](gpui-feature-details.md#group-01) | 9 | 3 | 1 | 0 | 0 | 5 | 0 | 44.4% | 5 |
| [02 ファイル一覧](gpui-feature-details.md#group-02) | 27 | 20 | 0 | 2 | 1 | 4 | 0 | 74.1% | 7 |
| [03 列とソート](gpui-feature-details.md#group-03) | 17 | 11 | 2 | 0 | 1 | 3 | 0 | 76.5% | 4 |
| [04 選択とマウス](gpui-feature-details.md#group-04) | 18 | 14 | 0 | 0 | 0 | 4 | 0 | 77.8% | 4 |
| [05 キーボード](gpui-feature-details.md#group-05) | 19 | 13 | 0 | 4 | 0 | 2 | 0 | 68.4% | 6 |
| [06 インライン改名](gpui-feature-details.md#group-06) | 16 | 10 | 0 | 1 | 1 | 4 | 1 | 62.5% | 6 |
| [07 ナビゲーション](gpui-feature-details.md#group-07) | 21 | 12 | 0 | 4 | 0 | 5 | 0 | 57.1% | 9 |
| [08 タブとグループ](gpui-feature-details.md#group-08) | 23 | 12 | 0 | 8 | 0 | 3 | 0 | 52.2% | 11 |
| [09 分割ペイン](gpui-feature-details.md#group-09) | 18 | 9 | 0 | 5 | 1 | 3 | 0 | 50.0% | 9 |
| [10 ファイル操作](gpui-feature-details.md#group-10) | 37 | 21 | 0 | 7 | 4 | 5 | 1 | 56.8% | 16 |
| [11 クリップボードとD&D](gpui-feature-details.md#group-11) | 17 | 10 | 0 | 0 | 1 | 6 | 0 | 58.8% | 7 |
| [12 右クリック](gpui-feature-details.md#group-12) | 26 | 14 | 2 | 5 | 1 | 4 | 0 | 61.5% | 10 |
| [13 圧縮・展開](gpui-feature-details.md#group-13) | 25 | 22 | 0 | 0 | 0 | 3 | 0 | 88.0% | 3 |
| [14 ホームとナビペイン](gpui-feature-details.md#group-14) | 18 | 10 | 0 | 2 | 0 | 6 | 0 | 55.6% | 8 |
| [15 ネットワーク](gpui-feature-details.md#group-15) | 13 | 3 | 0 | 1 | 1 | 8 | 1 | 23.1% | 10 |
| [16 OneDrive](gpui-feature-details.md#group-16) | 14 | 6 | 0 | 0 | 0 | 8 | 0 | 42.9% | 8 |
| [17 タグ](gpui-feature-details.md#group-17) | 29 | 15 | 1 | 5 | 6 | 2 | 0 | 55.2% | 13 |
| [18 検索](gpui-feature-details.md#group-18) | 16 | 13 | 0 | 0 | 0 | 3 | 0 | 81.3% | 3 |
| [19 設定画面](gpui-feature-details.md#group-19) | 24 | 18 | 1 | 1 | 2 | 2 | 0 | 79.2% | 5 |
| [20 テーマ・表示](gpui-feature-details.md#group-20) | 19 | 11 | 2 | 0 | 0 | 6 | 0 | 68.4% | 6 |
| [21 多言語](gpui-feature-details.md#group-21) | 8 | 3 | 0 | 2 | 0 | 3 | 0 | 37.5% | 5 |
| [22 UI Automation・操作支援](gpui-feature-details.md#group-22) | 11 | 3 | 0 | 3 | 0 | 5 | 0 | 27.3% | 8 |
| [23 設定・セッション・DB](gpui-feature-details.md#group-23) | 22 | 9 | 1 | 6 | 5 | 1 | 1 | 45.5% | 12 |
| [24 起動・常駐・終了](gpui-feature-details.md#group-24) | 8 | 4 | 1 | 0 | 1 | 2 | 9 | 62.5% | 3 |
| **全体** | 455 | 266 | 11 | 56 | 25 | 97 | 13 | 60.9% | 178 |

<a id="topics"></a>

## 機能一覧から見た進捗

[既存の機能一覧](../feature-matrix.md)の主要75項目では対象外2項目を除き、関連する全操作が対応または方式差なのは **10 / 73（13.7%）**。差あり35項目、検証待ちのみ28項目。

関連操作に1件でも部分対応・未対応があれば「差あり」とした。次に要検証を優先し、すべて対象外の項目は除外した。たとえば通常の行選択が使えても、ごみ箱の矩形選択まで揃うとは限らない。一つの操作が複数の大項目に関係するため、この表の行ごとの件数は合算しない。

| 機能一覧 | 判定 | 対応＋方式差 / 対象 | 実装差 | 要検証 | 該当する比較ID |
| --- | --- | --- | --- | --- | --- |
| [ローカルフォルダーの表示と移動](../feature-matrix.md#L72) | 要検証 | 2 / 3 | 0 | 1 | [02-A06](gpui-feature-details.md#gp-02-a06) [07-03](gpui-feature-details.md#gp-07-03) [07-13](gpui-feature-details.md#gp-07-13) |
| [戻る・進む・親フォルダー・更新](../feature-matrix.md#L73) | 要検証 | 7 / 8 | 0 | 1 | [04-09](gpui-feature-details.md#gp-04-09) [04-10](gpui-feature-details.md#gp-04-10) [04-11](gpui-feature-details.md#gp-04-11) [05-04](gpui-feature-details.md#gp-05-04) [05-A36](gpui-feature-details.md#gp-05-a36) [07-01](gpui-feature-details.md#gp-07-01) [07-02](gpui-feature-details.md#gp-07-02) [07-04](gpui-feature-details.md#gp-07-04) |
| [タッチパッドで履歴移動](../feature-matrix.md#L74) | 要検証 | 1 / 2 | 0 | 1 | [04-15](gpui-feature-details.md#gp-04-15) [19-04](gpui-feature-details.md#gp-19-04) |
| [パンくずとパスの直接入力](../feature-matrix.md#L75) | 差あり | 4 / 8 | 3 | 1 | [07-05](gpui-feature-details.md#gp-07-05) [07-06](gpui-feature-details.md#gp-07-06) [07-07](gpui-feature-details.md#gp-07-07) [07-08](gpui-feature-details.md#gp-07-08) [07-09](gpui-feature-details.md#gp-07-09) [07-10](gpui-feature-details.md#gp-07-10) [07-12](gpui-feature-details.md#gp-07-12) [12-25](gpui-feature-details.md#gp-12-25) |
| [パス補完](../feature-matrix.md#L76) | 差あり | 1 / 2 | 1 | 0 | [07-A01](gpui-feature-details.md#gp-07-a01) [07-A02](gpui-feature-details.md#gp-07-a02) |
| [ナビゲーションペイン](../feature-matrix.md#L77) | 差あり | 4 / 6 | 1 | 1 | [12-20](gpui-feature-details.md#gp-12-20) [14-07](gpui-feature-details.md#gp-14-07) [14-13](gpui-feature-details.md#gp-14-13) [14-15](gpui-feature-details.md#gp-14-15) [14-A03](gpui-feature-details.md#gp-14-a03) [14-A04](gpui-feature-details.md#gp-14-a04) |
| [サイドバーの余白クリック設定](../feature-matrix.md#L78) | 対応 | 1 / 1 | 0 | 0 | [19-03](gpui-feature-details.md#gp-19-03) |
| [ホームのセクション](../feature-matrix.md#L79) | 差あり | 4 / 7 | 1 | 2 | [14-01](gpui-feature-details.md#gp-14-01) [14-02](gpui-feature-details.md#gp-14-02) [14-03](gpui-feature-details.md#gp-14-03) [14-04](gpui-feature-details.md#gp-14-04) [14-06](gpui-feature-details.md#gp-14-06) [14-07](gpui-feature-details.md#gp-14-07) [14-08](gpui-feature-details.md#gp-14-08) |
| [お気に入り](../feature-matrix.md#L80) | 要検証 | 2 / 5 | 0 | 3 | [12-21](gpui-feature-details.md#gp-12-21) [14-09](gpui-feature-details.md#gp-14-09) [14-10](gpui-feature-details.md#gp-14-10) [14-11](gpui-feature-details.md#gp-14-11) [14-12](gpui-feature-details.md#gp-14-12) |
| [最近使ったファイル](../feature-matrix.md#L81) | 差あり | 0 / 1 | 1 | 0 | [14-05](gpui-feature-details.md#gp-14-05) |
| [ネットワークとUNC](../feature-matrix.md#L82) | 差あり | 4 / 15 | 2 | 9 | [07-14](gpui-feature-details.md#gp-07-14) [07-15](gpui-feature-details.md#gp-07-15) [15-01](gpui-feature-details.md#gp-15-01) [15-02](gpui-feature-details.md#gp-15-02) [15-03](gpui-feature-details.md#gp-15-03) [15-04](gpui-feature-details.md#gp-15-04) [15-05](gpui-feature-details.md#gp-15-05) [15-06](gpui-feature-details.md#gp-15-06) [15-07](gpui-feature-details.md#gp-15-07) [15-08](gpui-feature-details.md#gp-15-08) [15-09](gpui-feature-details.md#gp-15-09) [15-10](gpui-feature-details.md#gp-15-10) [15-11](gpui-feature-details.md#gp-15-11) [15-12](gpui-feature-details.md#gp-15-12) [15-13](gpui-feature-details.md#gp-15-13) [15-14](gpui-feature-details.md#gp-15-14) |
| [OneDriveへの移動](../feature-matrix.md#L83) | 要検証 | 0 / 3 | 0 | 3 | [14-14](gpui-feature-details.md#gp-14-14) [16-01](gpui-feature-details.md#gp-16-01) [16-02](gpui-feature-details.md#gp-16-02) |
| [ごみ箱の表示](../feature-matrix.md#L84) | 差あり | 2 / 8 | 5 | 1 | [05-01](gpui-feature-details.md#gp-05-01) [10-A15](gpui-feature-details.md#gp-10-a15) [10-A16](gpui-feature-details.md#gp-10-a16) [10-A17](gpui-feature-details.md#gp-10-a17) [10-A41](gpui-feature-details.md#gp-10-a41) [10-A42](gpui-feature-details.md#gp-10-a42) [10-A43](gpui-feature-details.md#gp-10-a43) [14-16](gpui-feature-details.md#gp-14-16) |
| [詳細一覧の基本列](../feature-matrix.md#L92) | 差あり | 6 / 8 | 1 | 1 | [02-01](gpui-feature-details.md#gp-02-01) [02-09](gpui-feature-details.md#gp-02-09) [02-12](gpui-feature-details.md#gp-02-12) [02-13](gpui-feature-details.md#gp-02-13) [02-14](gpui-feature-details.md#gp-02-14) [02-16](gpui-feature-details.md#gp-02-16) [02-17](gpui-feature-details.md#gp-02-17) [02-18](gpui-feature-details.md#gp-02-18) |
| [サイズの表示](../feature-matrix.md#L93) | 要検証 | 1 / 2 | 0 | 1 | [02-10](gpui-feature-details.md#gp-02-10) [21-07](gpui-feature-details.md#gp-21-07) |
| [自然順と昇順・降順](../feature-matrix.md#L94) | 要検証 | 4 / 6 | 0 | 2 | [03-08](gpui-feature-details.md#gp-03-08) [03-09](gpui-feature-details.md#gp-03-09) [03-10](gpui-feature-details.md#gp-03-10) [03-11](gpui-feature-details.md#gp-03-11) [03-14](gpui-feature-details.md#gp-03-14) [03-A08](gpui-feature-details.md#gp-03-a08) |
| [表示列・列順・フォルダー別の幅](../feature-matrix.md#L95) | 差あり | 6 / 11 | 5 | 0 | [03-01](gpui-feature-details.md#gp-03-01) [03-03](gpui-feature-details.md#gp-03-03) [03-04](gpui-feature-details.md#gp-03-04) [03-05](gpui-feature-details.md#gp-03-05) [03-06](gpui-feature-details.md#gp-03-06) [03-07](gpui-feature-details.md#gp-03-07) [10-A41](gpui-feature-details.md#gp-10-a41) [10-A42](gpui-feature-details.md#gp-10-a42) [23-06](gpui-feature-details.md#gp-23-06) [23-07](gpui-feature-details.md#gp-23-07) [23-08](gpui-feature-details.md#gp-23-08) |
| [列幅の自動調整](../feature-matrix.md#L96) | 対応 | 1 / 1 | 0 | 0 | [03-02](gpui-feature-details.md#gp-03-02) |
| [見出しの縦罫線](../feature-matrix.md#L97) | 要検証 | 0 / 1 | 0 | 1 | [03-A07](gpui-feature-details.md#gp-03-a07) |
| [横スクロールと選択](../feature-matrix.md#L98) | 要検証 | 1 / 2 | 0 | 1 | [04-14](gpui-feature-details.md#gp-04-14) [20-16](gpui-feature-details.md#gp-20-16) |
| [詳細表示とアイコン表示](../feature-matrix.md#L99) | 差あり | 3 / 5 | 1 | 1 | [02-01](gpui-feature-details.md#gp-02-01) [02-02](gpui-feature-details.md#gp-02-02) [02-03](gpui-feature-details.md#gp-02-03) [02-04](gpui-feature-details.md#gp-02-04) [02-05](gpui-feature-details.md#gp-02-05) |
| [一覧の表示密度と見た目](../feature-matrix.md#L100) | 要検証 | 4 / 6 | 0 | 2 | [04-13](gpui-feature-details.md#gp-04-13) [04-16](gpui-feature-details.md#gp-04-16) [19-10](gpui-feature-details.md#gp-19-10) [20-08](gpui-feature-details.md#gp-20-08) [20-09](gpui-feature-details.md#gp-20-09) [20-10](gpui-feature-details.md#gp-20-10) |
| [日時の表示形式](../feature-matrix.md#L101) | 要検証 | 2 / 3 | 0 | 1 | [02-11](gpui-feature-details.md#gp-02-11) [19-14](gpui-feature-details.md#gp-19-14) [21-06](gpui-feature-details.md#gp-21-06) |
| [検索と絞り込み](../feature-matrix.md#L102) | 要検証 | 13 / 16 | 0 | 3 | [18-01](gpui-feature-details.md#gp-18-01) [18-02](gpui-feature-details.md#gp-18-02) [18-03](gpui-feature-details.md#gp-18-03) [18-04](gpui-feature-details.md#gp-18-04) [18-05](gpui-feature-details.md#gp-18-05) [18-06](gpui-feature-details.md#gp-18-06) [18-07](gpui-feature-details.md#gp-18-07) [18-08](gpui-feature-details.md#gp-18-08) [18-09](gpui-feature-details.md#gp-18-09) [18-10](gpui-feature-details.md#gp-18-10) [18-11](gpui-feature-details.md#gp-18-11) [18-12](gpui-feature-details.md#gp-18-12) [18-13](gpui-feature-details.md#gp-18-13) [18-14](gpui-feature-details.md#gp-18-14) [18-15](gpui-feature-details.md#gp-18-15) [18-16](gpui-feature-details.md#gp-18-16) |
| [文字入力での先頭一致検索](../feature-matrix.md#L103) | 差あり | 0 / 1 | 1 | 0 | [05-16](gpui-feature-details.md#gp-05-16) |
| [グループ表示](../feature-matrix.md#L104) | 対応 | 3 / 3 | 0 | 0 | [03-13](gpui-feature-details.md#gp-03-13) [03-15](gpui-feature-details.md#gp-03-15) [05-09](gpui-feature-details.md#gp-05-09) |
| [行の選択](../feature-matrix.md#L105) | 要検証 | 5 / 6 | 0 | 1 | [04-01](gpui-feature-details.md#gp-04-01) [04-02](gpui-feature-details.md#gp-04-02) [04-03](gpui-feature-details.md#gp-04-03) [04-04](gpui-feature-details.md#gp-04-04) [04-06](gpui-feature-details.md#gp-04-06) [05-10](gpui-feature-details.md#gp-05-10) |
| [矩形選択](../feature-matrix.md#L106) | 差あり | 3 / 4 | 1 | 0 | [04-05](gpui-feature-details.md#gp-04-05) [04-17](gpui-feature-details.md#gp-04-17) [17-A24](gpui-feature-details.md#gp-17-a24) [20-15](gpui-feature-details.md#gp-20-15) |
| [選択する列の設定](../feature-matrix.md#L107) | 対応 | 1 / 1 | 0 | 0 | [19-13](gpui-feature-details.md#gp-19-13) |
| [キーボードによる行移動](../feature-matrix.md#L108) | 要検証 | 4 / 5 | 0 | 1 | [05-02](gpui-feature-details.md#gp-05-02) [05-06](gpui-feature-details.md#gp-05-06) [05-07](gpui-feature-details.md#gp-05-07) [05-08](gpui-feature-details.md#gp-05-08) [05-17](gpui-feature-details.md#gp-05-17) |
| [ステータスバー](../feature-matrix.md#L109) | 差あり | 1 / 3 | 2 | 0 | [02-56](gpui-feature-details.md#gp-02-56) [02-57](gpui-feature-details.md#gp-02-57) [07-11](gpui-feature-details.md#gp-07-11) |
| [アイコン・オーバーレイ・プレビュー](../feature-matrix.md#L110) | 差あり | 7 / 10 | 1 | 2 | [02-06](gpui-feature-details.md#gp-02-06) [02-07](gpui-feature-details.md#gp-02-07) [02-08](gpui-feature-details.md#gp-02-08) [02-51](gpui-feature-details.md#gp-02-51) [02-52](gpui-feature-details.md#gp-02-52) [02-53](gpui-feature-details.md#gp-02-53) [02-54](gpui-feature-details.md#gp-02-54) [02-55](gpui-feature-details.md#gp-02-55) [05-17](gpui-feature-details.md#gp-05-17) [23-A32](gpui-feature-details.md#gp-23-a32) |
| [OneDrive同期状態](../feature-matrix.md#L111) | 要検証 | 6 / 14 | 0 | 8 | [16-01](gpui-feature-details.md#gp-16-01) [16-02](gpui-feature-details.md#gp-16-02) [16-03](gpui-feature-details.md#gp-16-03) [16-04](gpui-feature-details.md#gp-16-04) [16-05](gpui-feature-details.md#gp-16-05) [16-06](gpui-feature-details.md#gp-16-06) [16-07](gpui-feature-details.md#gp-16-07) [16-08](gpui-feature-details.md#gp-16-08) [16-09](gpui-feature-details.md#gp-16-09) [16-10](gpui-feature-details.md#gp-16-10) [16-11](gpui-feature-details.md#gp-16-11) [16-12](gpui-feature-details.md#gp-16-12) [16-13](gpui-feature-details.md#gp-16-13) [16-14](gpui-feature-details.md#gp-16-14) |
| [フォルダーの自動更新](../feature-matrix.md#L112) | 差あり | 1 / 3 | 2 | 0 | [02-A05](gpui-feature-details.md#gp-02-a05) [10-A43](gpui-feature-details.md#gp-10-a43) [19-05](gpui-feature-details.md#gp-19-05) |
| [大量項目と非同期読み込み](../feature-matrix.md#L113) | 対応 | 2 / 2 | 0 | 0 | [02-A06](gpui-feature-details.md#gp-02-a06) [18-16](gpui-feature-details.md#gp-18-16) |
| [既定アプリで開く](../feature-matrix.md#L121) | 対応 | 3 / 3 | 0 | 0 | [04-08](gpui-feature-details.md#gp-04-08) [12-02](gpui-feature-details.md#gp-12-02) [12-05](gpui-feature-details.md#gp-12-05) |
| [アプリを指定して開く](../feature-matrix.md#L122) | 差あり | 1 / 2 | 1 | 0 | [12-03](gpui-feature-details.md#gp-12-03) [17-A48](gpui-feature-details.md#gp-17-a48) |
| [コピー・切り取り・貼り付け](../feature-matrix.md#L123) | 要検証 | 10 / 12 | 0 | 2 | [10-01](gpui-feature-details.md#gp-10-01) [10-02](gpui-feature-details.md#gp-10-02) [10-03](gpui-feature-details.md#gp-10-03) [10-21](gpui-feature-details.md#gp-10-21) [10-24](gpui-feature-details.md#gp-10-24) [10-25](gpui-feature-details.md#gp-10-25) [11-01](gpui-feature-details.md#gp-11-01) [11-02](gpui-feature-details.md#gp-11-02) [11-03](gpui-feature-details.md#gp-11-03) [11-04](gpui-feature-details.md#gp-11-04) [11-05](gpui-feature-details.md#gp-11-05) [11-06](gpui-feature-details.md#gp-11-06) |
| [名前変更](../feature-matrix.md#L124) | 差あり | 11 / 17 | 2 | 4 | [06-01](gpui-feature-details.md#gp-06-01) [06-02](gpui-feature-details.md#gp-06-02) [06-03](gpui-feature-details.md#gp-06-03) [06-04](gpui-feature-details.md#gp-06-04) [06-05](gpui-feature-details.md#gp-06-05) [06-06](gpui-feature-details.md#gp-06-06) [06-07](gpui-feature-details.md#gp-06-07) [06-08](gpui-feature-details.md#gp-06-08) [06-09](gpui-feature-details.md#gp-06-09) [06-10](gpui-feature-details.md#gp-06-10) [06-11](gpui-feature-details.md#gp-06-11) [06-12](gpui-feature-details.md#gp-06-12) [06-13](gpui-feature-details.md#gp-06-13) [06-14](gpui-feature-details.md#gp-06-14) [06-15](gpui-feature-details.md#gp-06-15) [06-16](gpui-feature-details.md#gp-06-16) [06-17](gpui-feature-details.md#gp-06-17) [10-04](gpui-feature-details.md#gp-10-04) |
| [新規ファイル・フォルダー](../feature-matrix.md#L125) | 要検証 | 1 / 3 | 0 | 2 | [10-05](gpui-feature-details.md#gp-10-05) [10-06](gpui-feature-details.md#gp-10-06) [10-07](gpui-feature-details.md#gp-10-07) |
| [ごみ箱へ移動](../feature-matrix.md#L126) | 要検証 | 2 / 3 | 0 | 1 | [05-05](gpui-feature-details.md#gp-05-05) [10-08](gpui-feature-details.md#gp-10-08) [10-09](gpui-feature-details.md#gp-10-09) |
| [通常フォルダーでの完全削除](../feature-matrix.md#L127) | 対応 | 1 / 1 | 0 | 0 | [10-10](gpui-feature-details.md#gp-10-10) |
| [ごみ箱から復元・完全削除](../feature-matrix.md#L128) | 差あり | 4 / 6 | 2 | 0 | [10-11](gpui-feature-details.md#gp-10-11) [10-12](gpui-feature-details.md#gp-10-12) [10-13](gpui-feature-details.md#gp-10-13) [10-A18](gpui-feature-details.md#gp-10-a18) [10-A44](gpui-feature-details.md#gp-10-a44) [11-17](gpui-feature-details.md#gp-11-17) [12-18](gpui-feature-details.md#gp-12-18) |
| [ドラッグ＆ドロップ](../feature-matrix.md#L129) | 差あり | 5 / 14 | 3 | 6 | [08-18](gpui-feature-details.md#gp-08-18) [09-09](gpui-feature-details.md#gp-09-09) [11-07](gpui-feature-details.md#gp-11-07) [11-08](gpui-feature-details.md#gp-11-08) [11-09](gpui-feature-details.md#gp-11-09) [11-10](gpui-feature-details.md#gp-11-10) [11-11](gpui-feature-details.md#gp-11-11) [11-12](gpui-feature-details.md#gp-11-12) [11-13](gpui-feature-details.md#gp-11-13) [11-14](gpui-feature-details.md#gp-11-14) [11-15](gpui-feature-details.md#gp-11-15) [17-A25](gpui-feature-details.md#gp-17-a25) [17-A26](gpui-feature-details.md#gp-17-a26) [17-A47](gpui-feature-details.md#gp-17-a47) |
| [転送の競合確認](../feature-matrix.md#L130) | 差あり | 4 / 7 | 3 | 0 | [10-14](gpui-feature-details.md#gp-10-14) [10-15](gpui-feature-details.md#gp-10-15) [10-16](gpui-feature-details.md#gp-10-16) [10-17](gpui-feature-details.md#gp-10-17) [10-18](gpui-feature-details.md#gp-10-18) [10-19](gpui-feature-details.md#gp-10-19) [10-20](gpui-feature-details.md#gp-10-20) |
| [操作の元に戻す・やり直し](../feature-matrix.md#L131) | 対応 | 3 / 3 | 0 | 0 | [09-14](gpui-feature-details.md#gp-09-14) [10-22](gpui-feature-details.md#gp-10-22) [10-23](gpui-feature-details.md#gp-10-23) |
| [圧縮](../feature-matrix.md#L132) | 要検証 | 7 / 8 | 0 | 1 | [13-01](gpui-feature-details.md#gp-13-01) [13-02](gpui-feature-details.md#gp-13-02) [13-03](gpui-feature-details.md#gp-13-03) [13-04](gpui-feature-details.md#gp-13-04) [13-05](gpui-feature-details.md#gp-13-05) [13-06](gpui-feature-details.md#gp-13-06) [13-07](gpui-feature-details.md#gp-13-07) [13-08](gpui-feature-details.md#gp-13-08) |
| [ZIP・7z圧縮の進捗とキャンセル](../feature-matrix.md#L133) | 要検証 | 2 / 4 | 0 | 2 | [13-18](gpui-feature-details.md#gp-13-18) [13-19](gpui-feature-details.md#gp-13-19) [13-21](gpui-feature-details.md#gp-13-21) [13-24](gpui-feature-details.md#gp-13-24) |
| [展開](../feature-matrix.md#L134) | 要検証 | 13 / 14 | 0 | 1 | [13-09](gpui-feature-details.md#gp-13-09) [13-10](gpui-feature-details.md#gp-13-10) [13-11](gpui-feature-details.md#gp-13-11) [13-12](gpui-feature-details.md#gp-13-12) [13-13](gpui-feature-details.md#gp-13-13) [13-14](gpui-feature-details.md#gp-13-14) [13-15](gpui-feature-details.md#gp-13-15) [13-16](gpui-feature-details.md#gp-13-16) [13-17](gpui-feature-details.md#gp-13-17) [13-20](gpui-feature-details.md#gp-13-20) [13-22](gpui-feature-details.md#gp-13-22) [13-23](gpui-feature-details.md#gp-13-23) [13-A45](gpui-feature-details.md#gp-13-a45) [20-19](gpui-feature-details.md#gp-20-19) |
| [プロパティと属性・日時](../feature-matrix.md#L135) | 差あり | 3 / 5 | 2 | 0 | [05-A37](gpui-feature-details.md#gp-05-a37) [10-53](gpui-feature-details.md#gp-10-53) [10-54](gpui-feature-details.md#gp-10-54) [12-08](gpui-feature-details.md#gp-12-08) [17-A46](gpui-feature-details.md#gp-17-a46) |
| [ファイルの仕分け](../feature-matrix.md#L136) | 要検証 | 2 / 3 | 0 | 1 | [05-03](gpui-feature-details.md#gp-05-03) [10-51](gpui-feature-details.md#gp-10-51) [10-52](gpui-feature-details.md#gp-10-52) |
| [右クリックメニュー](../feature-matrix.md#L137) | 差あり | 17 / 29 | 8 | 4 | [10-A42](gpui-feature-details.md#gp-10-a42) [12-01](gpui-feature-details.md#gp-12-01) [12-02](gpui-feature-details.md#gp-12-02) [12-03](gpui-feature-details.md#gp-12-03) [12-04](gpui-feature-details.md#gp-12-04) [12-05](gpui-feature-details.md#gp-12-05) [12-06](gpui-feature-details.md#gp-12-06) [12-07](gpui-feature-details.md#gp-12-07) [12-08](gpui-feature-details.md#gp-12-08) [12-09](gpui-feature-details.md#gp-12-09) [12-10](gpui-feature-details.md#gp-12-10) [12-11](gpui-feature-details.md#gp-12-11) [12-12](gpui-feature-details.md#gp-12-12) [12-13](gpui-feature-details.md#gp-12-13) [12-14](gpui-feature-details.md#gp-12-14) [12-15](gpui-feature-details.md#gp-12-15) [12-16](gpui-feature-details.md#gp-12-16) [12-17](gpui-feature-details.md#gp-12-17) [12-18](gpui-feature-details.md#gp-12-18) [12-19](gpui-feature-details.md#gp-12-19) [12-20](gpui-feature-details.md#gp-12-20) [12-21](gpui-feature-details.md#gp-12-21) [12-22](gpui-feature-details.md#gp-12-22) [12-23](gpui-feature-details.md#gp-12-23) [12-24](gpui-feature-details.md#gp-12-24) [12-25](gpui-feature-details.md#gp-12-25) [12-26](gpui-feature-details.md#gp-12-26) [17-A49](gpui-feature-details.md#gp-17-a49) [20-17](gpui-feature-details.md#gp-20-17) |
| [詳細一覧の右クリック位置](../feature-matrix.md#L138) | 要検証 | 2 / 3 | 0 | 1 | [04-07](gpui-feature-details.md#gp-04-07) [04-A09](gpui-feature-details.md#gp-04-a09) [12-01](gpui-feature-details.md#gp-12-01) |
| [パスやショートカットの操作](../feature-matrix.md#L139) | 差あり | 2 / 4 | 1 | 1 | [07-11](gpui-feature-details.md#gp-07-11) [11-16](gpui-feature-details.md#gp-11-16) [12-06](gpui-feature-details.md#gp-12-06) [12-16](gpui-feature-details.md#gp-12-16) |
| [ターミナルで開く](../feature-matrix.md#L140) | 要検証 | 0 / 1 | 0 | 1 | [07-51](gpui-feature-details.md#gp-07-51) |
| [横タブの基本操作](../feature-matrix.md#L148) | 差あり | 4 / 10 | 5 | 1 | [04-12](gpui-feature-details.md#gp-04-12) [05-11](gpui-feature-details.md#gp-05-11) [05-12](gpui-feature-details.md#gp-05-12) [05-13](gpui-feature-details.md#gp-05-13) [08-01](gpui-feature-details.md#gp-08-01) [08-02](gpui-feature-details.md#gp-08-02) [08-03](gpui-feature-details.md#gp-08-03) [08-04](gpui-feature-details.md#gp-08-04) [08-05](gpui-feature-details.md#gp-08-05) [08-A38](gpui-feature-details.md#gp-08-a38) |
| [タブの選択履歴で戻る・進む](../feature-matrix.md#L149) | 対応 | 1 / 1 | 0 | 0 | [08-16](gpui-feature-details.md#gp-08-16) |
| [タブ内の状態保持](../feature-matrix.md#L150) | 差あり | 1 / 3 | 1 | 1 | [08-17](gpui-feature-details.md#gp-08-17) [18-15](gpui-feature-details.md#gp-18-15) [23-A31](gpui-feature-details.md#gp-23-a31) |
| [縦タブと場所アイコン](../feature-matrix.md#L151) | 差あり | 2 / 4 | 2 | 0 | [08-15](gpui-feature-details.md#gp-08-15) [08-A10](gpui-feature-details.md#gp-08-a10) [08-A12](gpui-feature-details.md#gp-08-a12) [09-12](gpui-feature-details.md#gp-09-12) |
| [縦タブのキー操作とスクロール維持](../feature-matrix.md#L152) | 差あり | 0 / 3 | 2 | 1 | [08-09](gpui-feature-details.md#gp-08-09) [08-14](gpui-feature-details.md#gp-08-14) [08-17](gpui-feature-details.md#gp-08-17) |
| [タブの並べ替え・グループ・ロック](../feature-matrix.md#L153) | 対応 | 6 / 6 | 0 | 0 | [08-07](gpui-feature-details.md#gp-08-07) [08-08](gpui-feature-details.md#gp-08-08) [08-11](gpui-feature-details.md#gp-08-11) [08-12](gpui-feature-details.md#gp-08-12) [08-13](gpui-feature-details.md#gp-08-13) [08-A11](gpui-feature-details.md#gp-08-a11) |
| [閉じたタブの復元](../feature-matrix.md#L154) | 差あり | 0 / 2 | 2 | 0 | [08-06](gpui-feature-details.md#gp-08-06) [12-24](gpui-feature-details.md#gp-12-24) |
| [左右の分割ペイン](../feature-matrix.md#L155) | 差あり | 9 / 19 | 7 | 3 | [08-A38](gpui-feature-details.md#gp-08-a38) [09-01](gpui-feature-details.md#gp-09-01) [09-02](gpui-feature-details.md#gp-09-02) [09-03](gpui-feature-details.md#gp-09-03) [09-04](gpui-feature-details.md#gp-09-04) [09-05](gpui-feature-details.md#gp-09-05) [09-06](gpui-feature-details.md#gp-09-06) [09-07](gpui-feature-details.md#gp-09-07) [09-08](gpui-feature-details.md#gp-09-08) [09-09](gpui-feature-details.md#gp-09-09) [09-10](gpui-feature-details.md#gp-09-10) [09-11](gpui-feature-details.md#gp-09-11) [09-12](gpui-feature-details.md#gp-09-12) [09-13](gpui-feature-details.md#gp-09-13) [09-14](gpui-feature-details.md#gp-09-14) [09-15](gpui-feature-details.md#gp-09-15) [09-A13](gpui-feature-details.md#gp-09-a13) [09-A39](gpui-feature-details.md#gp-09-a39) [09-A40](gpui-feature-details.md#gp-09-a40) |
| [タブの移動・別ウィンドウへ複製](../feature-matrix.md#L156) | 差あり | 3 / 6 | 1 | 2 | [08-10](gpui-feature-details.md#gp-08-10) [08-A14](gpui-feature-details.md#gp-08-a14) [09-10](gpui-feature-details.md#gp-09-10) [09-11](gpui-feature-details.md#gp-09-11) [09-A39](gpui-feature-details.md#gp-09-a39) [09-A40](gpui-feature-details.md#gp-09-a40) |
| [再起動時のセッション復元](../feature-matrix.md#L157) | 差あり | 11 / 14 | 2 | 1 | [23-11](gpui-feature-details.md#gp-23-11) [23-12](gpui-feature-details.md#gp-23-12) [23-13](gpui-feature-details.md#gp-23-13) [23-14](gpui-feature-details.md#gp-23-14) [23-15](gpui-feature-details.md#gp-23-15) [23-16](gpui-feature-details.md#gp-23-16) [23-17](gpui-feature-details.md#gp-23-17) [23-18](gpui-feature-details.md#gp-23-18) [23-A33](gpui-feature-details.md#gp-23-a33) [23-A34](gpui-feature-details.md#gp-23-a34) [24-02](gpui-feature-details.md#gp-24-02) [24-03](gpui-feature-details.md#gp-24-03) [24-04](gpui-feature-details.md#gp-24-04) [24-05](gpui-feature-details.md#gp-24-05) |
| [閉じて終了・次回の復元](../feature-matrix.md#L158) | 要検証 | 3 / 5 | 0 | 2 | [01-06](gpui-feature-details.md#gp-01-06) [01-07](gpui-feature-details.md#gp-01-07) [01-09](gpui-feature-details.md#gp-01-09) [24-01](gpui-feature-details.md#gp-24-01) [24-06](gpui-feature-details.md#gp-24-06) [24-07](gpui-feature-details.md#gp-24-07) [24-08](gpui-feature-details.md#gp-24-08) [24-09](gpui-feature-details.md#gp-24-09) [24-10](gpui-feature-details.md#gp-24-10) [24-12](gpui-feature-details.md#gp-24-12) [24-13](gpui-feature-details.md#gp-24-13) [24-14](gpui-feature-details.md#gp-24-14) |
| [サインイン時の事前起動](../feature-matrix.md#L159) | 対象外 | — | 0 | 0 | [24-11](gpui-feature-details.md#gp-24-11) |
| [タグの管理](../feature-matrix.md#L167) | 差あり | 8 / 15 | 5 | 2 | [05-11](gpui-feature-details.md#gp-05-11) [17-01](gpui-feature-details.md#gp-17-01) [17-02](gpui-feature-details.md#gp-17-02) [17-03](gpui-feature-details.md#gp-17-03) [17-04](gpui-feature-details.md#gp-17-04) [17-05](gpui-feature-details.md#gp-17-05) [17-06](gpui-feature-details.md#gp-17-06) [17-07](gpui-feature-details.md#gp-17-07) [17-08](gpui-feature-details.md#gp-17-08) [17-13](gpui-feature-details.md#gp-17-13) [17-14](gpui-feature-details.md#gp-17-14) [17-16](gpui-feature-details.md#gp-17-16) [23-09](gpui-feature-details.md#gp-23-09) [23-10](gpui-feature-details.md#gp-23-10) [23-19](gpui-feature-details.md#gp-23-19) |
| [タグ検索と表示](../feature-matrix.md#L168) | 差あり | 9 / 19 | 10 | 0 | [03-12](gpui-feature-details.md#gp-03-12) [14-15](gpui-feature-details.md#gp-14-15) [17-09](gpui-feature-details.md#gp-17-09) [17-10](gpui-feature-details.md#gp-17-10) [17-11](gpui-feature-details.md#gp-17-11) [17-12](gpui-feature-details.md#gp-17-12) [17-A19](gpui-feature-details.md#gp-17-a19) [17-A20](gpui-feature-details.md#gp-17-a20) [17-A21](gpui-feature-details.md#gp-17-a21) [17-A22](gpui-feature-details.md#gp-17-a22) [17-A23](gpui-feature-details.md#gp-17-a23) [17-A24](gpui-feature-details.md#gp-17-a24) [17-A25](gpui-feature-details.md#gp-17-a25) [17-A26](gpui-feature-details.md#gp-17-a26) [17-A27](gpui-feature-details.md#gp-17-a27) [17-A46](gpui-feature-details.md#gp-17-a46) [17-A47](gpui-feature-details.md#gp-17-a47) [17-A48](gpui-feature-details.md#gp-17-a48) [17-A49](gpui-feature-details.md#gp-17-a49) |
| [コマンド入力](../feature-matrix.md#L169) | 差あり | 2 / 5 | 2 | 1 | [05-14](gpui-feature-details.md#gp-05-14) [07-52](gpui-feature-details.md#gp-07-52) [07-53](gpui-feature-details.md#gp-07-53) [07-54](gpui-feature-details.md#gp-07-54) [10-55](gpui-feature-details.md#gp-10-55) |
| [操作用ツールバー](../feature-matrix.md#L170) | 要検証 | 1 / 2 | 0 | 1 | [19-19](gpui-feature-details.md#gp-19-19) [19-A30](gpui-feature-details.md#gp-19-a30) |
| [テーマと外観](../feature-matrix.md#L171) | 要検証 | 22 / 31 | 0 | 9 | [01-01](gpui-feature-details.md#gp-01-01) [01-02](gpui-feature-details.md#gp-01-02) [01-03](gpui-feature-details.md#gp-01-03) [01-04](gpui-feature-details.md#gp-01-04) [01-08](gpui-feature-details.md#gp-01-08) [19-06](gpui-feature-details.md#gp-19-06) [19-07](gpui-feature-details.md#gp-19-07) [19-08](gpui-feature-details.md#gp-19-08) [19-09](gpui-feature-details.md#gp-19-09) [19-11](gpui-feature-details.md#gp-19-11) [19-12](gpui-feature-details.md#gp-19-12) [19-15](gpui-feature-details.md#gp-19-15) [20-01](gpui-feature-details.md#gp-20-01) [20-02](gpui-feature-details.md#gp-20-02) [20-03](gpui-feature-details.md#gp-20-03) [20-04](gpui-feature-details.md#gp-20-04) [20-05](gpui-feature-details.md#gp-20-05) [20-06](gpui-feature-details.md#gp-20-06) [20-07](gpui-feature-details.md#gp-20-07) [20-08](gpui-feature-details.md#gp-20-08) [20-09](gpui-feature-details.md#gp-20-09) [20-10](gpui-feature-details.md#gp-20-10) [20-11](gpui-feature-details.md#gp-20-11) [20-12](gpui-feature-details.md#gp-20-12) [20-13](gpui-feature-details.md#gp-20-13) [20-14](gpui-feature-details.md#gp-20-14) [20-15](gpui-feature-details.md#gp-20-15) [20-16](gpui-feature-details.md#gp-20-16) [20-17](gpui-feature-details.md#gp-20-17) [20-18](gpui-feature-details.md#gp-20-18) [20-19](gpui-feature-details.md#gp-20-19) |
| [設定画面と言語切り替え](../feature-matrix.md#L172) | 差あり | 12 / 21 | 6 | 3 | [05-15](gpui-feature-details.md#gp-05-15) [19-01](gpui-feature-details.md#gp-19-01) [19-02](gpui-feature-details.md#gp-19-02) [19-16](gpui-feature-details.md#gp-19-16) [19-17](gpui-feature-details.md#gp-19-17) [19-18](gpui-feature-details.md#gp-19-18) [19-A50](gpui-feature-details.md#gp-19-a50) [19-A51](gpui-feature-details.md#gp-19-a51) [21-01](gpui-feature-details.md#gp-21-01) [21-02](gpui-feature-details.md#gp-21-02) [21-03](gpui-feature-details.md#gp-21-03) [21-04](gpui-feature-details.md#gp-21-04) [21-05](gpui-feature-details.md#gp-21-05) [21-06](gpui-feature-details.md#gp-21-06) [21-07](gpui-feature-details.md#gp-21-07) [21-08](gpui-feature-details.md#gp-21-08) [23-01](gpui-feature-details.md#gp-23-01) [23-03](gpui-feature-details.md#gp-23-03) [23-04](gpui-feature-details.md#gp-23-04) [23-05](gpui-feature-details.md#gp-23-05) [24-17](gpui-feature-details.md#gp-24-17) |
| [機能ガイドと更新履歴](../feature-matrix.md#L173) | 要検証 | 1 / 2 | 0 | 1 | [19-A28](gpui-feature-details.md#gp-19-a28) [19-A29](gpui-feature-details.md#gp-19-a29) |
| [Microsoft Store配布・アプリ内更新](../feature-matrix.md#L174) | 対象外 | — | 0 | 0 | [23-02](gpui-feature-details.md#gp-23-02) [24-16](gpui-feature-details.md#gp-24-16) |

### 機能一覧の追加確認項目

次の6項目は主要項目の分母に加えていない。対応する操作IDは操作単位の集計に一度だけ含む。

| 機能一覧 | 判定 | 対応＋方式差 / 対象 | 実装差 | 要検証 | 該当する比較ID |
| --- | --- | --- | --- | --- | --- |
| [システム属性の除外](../feature-matrix.md#L182) | 対応 | 1 / 1 | 0 | 0 | [02-15](gpui-feature-details.md#gp-02-15) |
| [最大化位置のSnap候補](../feature-matrix.md#L183) | 要検証 | 0 / 1 | 0 | 1 | [01-05](gpui-feature-details.md#gp-01-05) |
| [一覧のUI Automation](../feature-matrix.md#L184) | 差あり | 3 / 11 | 3 | 5 | [22-01](gpui-feature-details.md#gp-22-01) [22-02](gpui-feature-details.md#gp-22-02) [22-03](gpui-feature-details.md#gp-22-03) [22-04](gpui-feature-details.md#gp-22-04) [22-05](gpui-feature-details.md#gp-22-05) [22-06](gpui-feature-details.md#gp-22-06) [22-07](gpui-feature-details.md#gp-22-07) [22-08](gpui-feature-details.md#gp-22-08) [22-09](gpui-feature-details.md#gp-22-09) [22-10](gpui-feature-details.md#gp-22-10) [22-A35](gpui-feature-details.md#gp-22-a35) |
| [確認待ちの対象変更](../feature-matrix.md#L185) | 対応 | 6 / 6 | 0 | 0 | [10-08](gpui-feature-details.md#gp-10-08) [10-14](gpui-feature-details.md#gp-10-14) [10-15](gpui-feature-details.md#gp-10-15) [10-A18](gpui-feature-details.md#gp-10-a18) [13-14](gpui-feature-details.md#gp-13-14) [17-A22](gpui-feature-details.md#gp-17-a22) |
| [別窓のタグ編集](../feature-matrix.md#L186) | 対応 | 1 / 1 | 0 | 0 | [17-15](gpui-feature-details.md#gp-17-15) |
| [Store更新後の各窓の再開](../feature-matrix.md#L187) | 要検証 | 0 / 1 | 0 | 1 | [24-15](gpui-feature-details.md#gp-24-15) |

<a id="gaps"></a>

## 実装差のある81件

### 未対応 25件

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 |
| --- | --- | --- | --- | --- |
| [02-05](gpui-feature-details.md#gp-02-05) | コンテンツ表示 | 未対応 | 表示形式からコンテンツを選ぶ | 通常版のコンテンツ専用表示がモード一覧にない |
| [03-12](gpui-feature-details.md#gp-03-12) | タグ一覧の列操作 | 未対応 | タグ結果のフルパス列でソートし、幅・表示・順序を保存 | タグ結果はパス主体。通常一覧相当の列幅と並べ替えなし |
| [06-02](gpui-feature-details.md#gp-06-02) | 選択後の再クリック開始 | 未対応 | 詳細表示の選択済みファイル名を間隔を置いて再クリック | 選択済みの名前を間隔をあけて再クリックしたときの遅延開始なし |
| [09-A13](gpui-feature-details.md#gp-09-a13) | 分割線のダブルクリックで等分 | 未対応 | 分割線をダブルクリックして左右を等分 | 通常版は比率を0.5へ戻す。GPUIにはドラッグ処理のみ |
| [10-A16](gpui-feature-details.md#gp-10-a16) | ごみ箱での矩形選択 | 未対応 | ごみ箱の余白から複数行を囲む | Ctrl・Shiftの行選択はあるが余白からの範囲ドラッグなし |
| [10-A17](gpui-feature-details.md#gp-10-a17) | ごみ箱での先頭一致入力 | 未対応 | ごみ箱で名前の先頭文字を打って巡回 | 上下・Home・Endは対応。名前の先頭で巡回する処理なし |
| [10-A41](gpui-feature-details.md#gp-10-a41) | ごみ箱の列幅変更とリセット | 未対応 | 列境界をドラッグしダブルクリックで幅を戻す | 名前と元の場所は伸縮、その他の列は固定幅。境界の操作がない |
| [10-A42](gpui-feature-details.md#gp-10-a42) | ごみ箱の表示列と並べ替え | 未対応 | 右クリックで列を選択し、名前以外をドラッグで入れ替える | 並びは固定。表示幅800未満で種類と更新日時を自動的に隠す |
| [11-17](gpui-feature-details.md#gp-11-17) | ごみ箱からの外部ドラッグ | 未対応 | ごみ箱のテスト用項目を外部の窓へドラッグ | ごみ箱の選択項目から外部へドラッグする送り出し経路なし |
| [12-25](gpui-feature-details.md#gp-12-25) | パンくずの省略部分 | 未対応 | パンくずの省略記号から上位階層を選ぶ | 省略した階層を選ぶメニューはなく文字の省略記号のみ |
| [15-07](gpui-feature-details.md#gp-15-07) | ネットワークグループの折りたたみ | 未対応 | 分類見出しを押して開閉 | Headingを除いた一覧のため分類単位の開閉なし |
| [17-A24](gpui-feature-details.md#gp-17-a24) | タグ結果からの矩形選択 | 未対応 | タグ結果の余白からドラッグして選択 | 通常一覧と異なりタグ結果での矩形ドラッグがない |
| [17-A25](gpui-feature-details.md#gp-17-a25) | タグ結果間の名前へのドロップ | 未対応 | タグ結果のフォルダー名へ内部ドラッグ | タグ結果の実フォルダー名への内部ドロップ経路がない |
| [17-A26](gpui-feature-details.md#gp-17-a26) | タグ結果への外部ドロップ | 未対応 | 別アプリからタグ結果の実フォルダー名へドロップ | 仮想一覧で受け入れを制限。通常版は実フォルダー名に受け入れる |
| [17-A47](gpui-feature-details.md#gp-17-a47) | タグ結果から外部アプリへドラッグ | 未対応 | タグ付きの実体を外部へコピーとして渡す | 専用行に外部ドラッグ開始処理がない。クリップボードのコピーは可能 |
| [17-A48](gpui-feature-details.md#gp-17-a48) | タグ結果の単一ファイルでアプリを指定 | 未対応 | ファイル1件のメニューから開くアプリを選択 | 通常の一覧には候補があるがタグ結果の専用メニューにはない |
| [17-A49](gpui-feature-details.md#gp-17-a49) | タグ結果のフォルダー専用操作 | 未対応 | 単一フォルダーを別窓やターミナルで開く、ピン留めする | 選択先への貼り付けはあるが、これらの個別操作が専用メニューにない |
| [19-05](gpui-feature-details.md#gp-19-05) | 一般・非表示タブ更新と閾値 | 未対応 | 自動更新の3方式と停止する枚数を選択 | 非表示タブ監視の常時・枚数閾値・停止の設定がない |
| [19-A51](gpui-feature-details.md#gp-19-a51) | 設定の位置・サイズを手動変更 | 未対応 | 上端で移動し、右下で拡縮。上端のダブルクリックで標準配置に戻す | 親の大きさに応じた中央配置で、手動移動・拡縮がない |
| [23-07](gpui-feature-details.md#gp-23-07) | フォルダー別列幅DB | 未対応 | 既存のフォルダー別の幅を共通DBから復元 | フォルダー別幅を専用JSONで保存。既存の列幅DBを継承しない |
| [23-08](gpui-feature-details.md#gp-23-08) | 列幅DBの読込失敗 | 未対応 | 幅DBがロック中なら再試行、破損なら通知 | 既存DBが読めない場合の案内・復旧も未接続。幅の継承は23-07 |
| [23-10](gpui-feature-details.md#gp-23-10) | SQLite同時書込と待機時間 | 未対応 | 共通DBのロック待ちと再読込を確認 | 検証DBに限定。通常版の運用DBへの同時書込経路なし |
| [23-19](gpui-feature-details.md#gp-23-19) | 旧Rustタグファイルの取り込み | 未対応 | 旧tags-v1.txtを一度だけ取り込む | 旧Rust専用タグファイルからの直接移行経路がない |
| [23-A32](gpui-feature-details.md#gp-23-a32) | プレビュー幅の復元 | 未対応 | プレビューの幅をタブごとに変えて再起動 | 画面内の幅変更可。タブごとの再起動時の幅復元なし |
| [24-03](gpui-feature-details.md#gp-24-03) | 明示起動プロトコル | 未対応 | 起動要求 --fast-launch-v1 を解析し不正な引数を拒否 | 通常版の--fast-launch-v1専用起動要求の解析なし |

### 部分対応 56件

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 |
| --- | --- | --- | --- | --- |
| [02-17](gpui-feature-details.md#gp-02-17) | 長い名前・ツールチップ | 部分対応 | 長い名前の全文をホバーで読む | 長い名前を省略。通常版相当の全文ツールチップが不足 |
| [02-57](gpui-feature-details.md#gp-02-57) | ステータスバーの選択パスと合計サイズ | 部分対応 | 単一選択でパス、複数選択で件数とファイルの合計サイズを表示 | 選択件数は表示。通常版の選択パスと合計サイズが不足 |
| [05-12](gpui-feature-details.md#gp-05-12) | Ctrl＋Tabと逆巡回 | 部分対応 | 正順・逆順とも折りたたんだグループのタブを飛ばす | 全タブの添字で巡回し、選んだタブが属するグループを展開する |
| [05-13](gpui-feature-details.md#gp-05-13) | 横タブ見出しの移動 | 部分対応 | 横タブの見出しで左右キーとEnterを使う | 巡回・数字指定あり。見出しにフォーカスして矢印とEnterで選ぶ経路が不足 |
| [05-14](gpui-feature-details.md#gp-05-14) | コマンド欄の専用キー | 部分対応 | 入力を残してCtrl+L/Rで左右を切替、F1でヘルプ | /helpと明示的な左右指定はある。入力を保持するCtrl+L/RとF1が不足 |
| [05-16](gpui-feature-details.md#gp-05-16) | 名前の先頭一致と同一文字の巡回 | 部分対応 | IMEで名前の先頭数文字を確定し、同一文字入力で巡回 | 1文字の反復に対応。日本語IMEで確定した複数文字の取込経路が異なる |
| [06-14](gpui-feature-details.md#gp-06-14) | 確定直後のEnter・上下・F2 | 部分対応 | 改名の確定直後にEnter・上下・F2を続けて押す | 改名後の再選択あり。連続Enter・上下・F2の操作予約が不足 |
| [07-05](gpui-feature-details.md#gp-07-05) | パンくずの階層と現在地 | 部分対応 | 上位階層をクリックして移動、現在地を押して編集 | 階層移動は可能。現在地のボタンと余白の編集開始位置が異なる |
| [07-06](gpui-feature-details.md#gp-07-06) | パンくずの省略表示 | 部分対応 | 幅に応じて階層を省略し、隠れた祖先を開く | 末尾4階層だけを表示。省略した祖先は選べない |
| [07-11](gpui-feature-details.md#gp-07-11) | 選択パスのコピー | 部分対応 | 単一選択したパスをステータスバーから右クリックでコピー | Ctrl+Shift+Cでコピー可能。通常版のステータスバー右クリックには未対応 |
| [07-A02](gpui-feature-details.md#gp-07-a02) | /cdと/newtabのフォルダー補完 | 部分対応 | /cdと/newtabの引数でフォルダーを補完 | コマンド候補とパスの解決はあるが実ディレクトリ候補の階層補完に差 |
| [08-02](gpui-feature-details.md#gp-08-02) | 新規タブの位置とグループ | 部分対応 | 横または縦の直後挿入では選択中のグループを継承する | 横は末尾。縦は直後または末尾。新規ページには元のグループを渡さない |
| [08-05](gpui-feature-details.md#gp-08-05) | 閉じた後の次の選択 | 部分対応 | 同じグループにA・B、次に別のCがあり、選択中のBを閉じるとAへ | 削除位置の添字を優先してCへ移る。グループ末尾の特例がない |
| [08-06](gpui-feature-details.md#gp-08-06) | 閉じたタブの履歴と復元 | 部分対応 | 左右で交互に閉じたタブを共通履歴から復元 | 通常版は左右共通の時系列。GPUIは各ペインで直近20件 |
| [08-09](gpui-feature-details.md#gp-08-09) | 縦タブの末尾へのドロップ・端送り | 部分対応 | 長い縦タブの末尾へドラッグし、端で保持 | 末尾の挿入判定あり。縦タブ端に保持したままの連続送りが不足 |
| [08-14](gpui-feature-details.md#gp-08-14) | 縦タブの群開閉と上下操作 | 部分対応 | グループ見出しとタブを上下キーで移動しEnterで開閉 | 見出しの開閉あり。フォーカスした縦タブの上下操作に差 |
| [08-15](gpui-feature-details.md#gp-08-15) | タブのツールチップ | 部分対応 | タブをホバーしてフルパスを確認 | 閉じる・ロック解除にはヒントあり。タブ本体のフルパス表示に差 |
| [08-A12](gpui-feature-details.md#gp-08-a12) | タブの場所別アイコン | 部分対応 | ダウンロードなど既知の場所と通常フォルダーを区別 | ホーム・ごみ箱・タグ等は区別。既知フォルダーの描き分けに差 |
| [08-A38](gpui-feature-details.md#gp-08-a38) | 最後の1タブでCtrl+W | 部分対応 | ロックなしでも最後の1枚は残す | 単一ペインなら終了処理へ進む。分割中は片方を閉じ、左を閉じた場合は右を引き継ぐ |
| [09-01](gpui-feature-details.md#gp-09-01) | 初回の分割と右ペインの場所 | 部分対応 | 保存済み右ペインのない状態で左のフォルダーを分割 | 通常版は初回に左の場所を開く。GPUIは右の保存値がなければホーム |
| [09-04](gpui-feature-details.md#gp-09-04) | 分割幅の操作と最小幅 | 部分対応 | 十分に広い窓で分割線を両端へドラッグ | ドラッグ可能。通常版は最小幅を考慮し比率10～90%、GPUIは20～80% |
| [09-07](gpui-feature-details.md#gp-09-07) | ペイン別グループと一括移動 | 部分対応 | ロックを検査してグループ全体を反対側へ移動 | ペイン別グループはあるがグループ全体を反対側へ送る操作が不足 |
| [09-10](gpui-feature-details.md#gp-09-10) | 左右のタブ移動とロック | 部分対応 | 分割済みならロックしたまま反対側へ移せる | 未ロックなら移動可能。分割済みでもロック中は移動不可で複製のみ |
| [09-15](gpui-feature-details.md#gp-09-15) | キーボードのフォーカス移動 | 部分対応 | TabとShift+Tabで左右一覧を移動 | F6で切替。通常版のTabとShift+Tab相当の一覧フォーカス移動に差 |
| [10-17](gpui-feature-details.md#gp-10-17) | 競合の詳細と追加検出表示 | 部分対応 | 競合の詳細・元と先を比較し、追加競合の注意を確認 | 詳細比較あり。通常版の追加検出や委譲時の表示範囲と異なる |
| [10-19](gpui-feature-details.md#gp-10-19) | フォルダー結合と異なるアクセス権 | 部分対応 | 複数の同名フォルダーと新規項目を同時に移動、異なる継承権限も確認 | 固定ディスクの複数組に対応。新規項目との混在・ネットワークでは制約 |
| [10-20](gpui-feature-details.md#gp-10-20) | 結合の規模と再解析ポイント | 部分対応 | 複雑な結合をShellへ委譲する条件を比較 | 安全に追える木に限定。複雑な再解析点やShellへの結合委譲は対象外 |
| [10-53](gpui-feature-details.md#gp-10-53) | 独自プロパティ内のアクセス許可表示 | 部分対応 | プロパティの独自画面でアクセス許可を確認 | GPUIはアクセス許可の詳細をWindowsに委ねる。通常版には独自のDACL表示もある |
| [10-55](gpui-feature-details.md#gp-10-55) | コマンド欄から操作できるパスの範囲 | 部分対応 | 一覧外の同一ボリューム上のフォルダーを絶対パスで移動 | 通常版の一覧外の絶対パスに対しGPUIは一覧の項目名を基準に処理 |
| [10-A43](gpui-feature-details.md#gp-10-a43) | 他アプリから戻った際のごみ箱の更新 | 部分対応 | 復帰時に無効化し、操作中は更新を保留する | 手動再読込は可能。窓の再アクティブ化から同じごみ箱を再取得する経路が見当たらない |
| [10-A44](gpui-feature-details.md#gp-10-a44) | ごみ箱での修飾キー付き削除 | 部分対応 | Ctrl+Delete、Alt+Deleteは削除要求にしない | ごみ箱のDelete分岐はリピートだけを除外。修飾キー付きでもイベントが届けば完全削除の確認に進み得る |
| [12-10](gpui-feature-details.md#gp-12-10) | タグ結果タブ内の項目メニュー | 部分対応 | タグの検索結果を右クリックし、書庫やWindowsの操作を選ぶ | コピー・切り取り・解除・削除・改名・貼り付けあり。書庫・Windowsメニューはない |
| [12-12](gpui-feature-details.md#gp-12-12) | よく使う操作からの子メニュー | 部分対応 | よく使う操作へ移した項目から子メニューを開く | 設定に応じた優先順あり。通常版と同じ子メニュー構成ではない |
| [12-15](gpui-feature-details.md#gp-12-15) | 背景のレイアウト・並べ替え・グループ化 | 部分対応 | 余白から表示・並べ替え・グループ化を選択 | 背景から表示変更可能。並べ替え・グループ化の一式は別の導線 |
| [12-19](gpui-feature-details.md#gp-12-19) | ネットワークの項目・余白 | 部分対応 | ネットワークの項目で開く・パスコピー、余白で更新 | 選択中でも全選択と更新のみ。行から開く・パスコピーがない |
| [12-24](gpui-feature-details.md#gp-12-24) | 閉じたタブの履歴とタブ帯余白 | 部分対応 | タブの追加ボタンを右クリックして履歴を開く | 履歴ボタンあり。追加ボタンの右クリックからの復元経路が不足 |
| [14-05](gpui-feature-details.md#gp-14-05) | 最近のファイルの統合 | 部分対応 | Windowsの最近使用したファイルを含める設定を切り替える | 独自履歴を保存。Windows側の最近使ったファイルとの統合に差 |
| [14-07](gpui-feature-details.md#gp-14-07) | ドライブ一覧と容量バー | 部分対応 | 着脱後に両ペインのドライブと容量を再取得 | 容量カードあり。機器の抜き差し後の両ペイン再取得に差 |
| [15-04](gpui-feature-details.md#gp-15-04) | 同名機器の識別と分類見出し | 部分対応 | 同名機器を識別し、分類ごとに見出しを表示 | 同名機器を個々の行にするが分類見出しは結果から除外 |
| [17-01](gpui-feature-details.md#gp-17-01) | 初回の標準タグ | 部分対応 | 新規DBだけ標準タグを用意 | 保存タグの読込あり。新規DBの標準タグ自動作成と異なる |
| [17-04](gpui-feature-details.md#gp-17-04) | 色と表示順の編集 | 部分対応 | 色と任意の表示順を編集して再表示 | 色の切替・既存順の保持あり。任意順の編集に差 |
| [17-09](gpui-feature-details.md#gp-17-09) | タグによる一覧 | 部分対応 | 複数の場所のタグ付きファイルを一覧表示して操作 | フルパス一覧で複数選択・実体操作あり。専用表の操作範囲に差 |
| [17-A27](gpui-feature-details.md#gp-17-a27) | タグ結果複数選択でEnterを抑止 | 部分対応 | タグ結果で複数選択中はEnterで開かない | GPUIは選択中の現在行または先頭を使う分岐あり。通常版は単一に限定 |
| [17-A46](gpui-feature-details.md#gp-17-a46) | タグ結果でAlt+Enter | 部分対応 | 選択項目のプロパティを開く | 特殊一覧が通常のプロパティ操作より先にEnterを受け取る。Altを区別せず、対象があれば開く処理へ進み得る |
| [19-18](gpui-feature-details.md#gp-19-18) | 設定窓の配置保存 | 部分対応 | 設定画面の位置を変更し再度開く | 親内に収める方式。通常版の設定画面専用の位置復元に差 |
| [21-03](gpui-feature-details.md#gp-21-03) | エラー・引数診断 | 部分対応 | 言語切替後に起動引数と操作失敗時の案内を確認 | GPUI固有の起動失敗など日本語固定の経路あり |
| [21-04](gpui-feature-details.md#gp-21-04) | メニュー・ヒント・入力例 | 部分対応 | 8言語でメニュー、ヒント、入力例を表示 | 表示翻訳あり。GPUI独自の補足と入力例に固定文言あり |
| [22-02](gpui-feature-details.md#gp-22-02) | ControlType・Grid・Table | 部分対応 | ごみ箱の6列を支援技術で識別する | 通常版のごみ箱は6列の表。GPUIは一覧と行をListBoxとListBoxOptionで公開 |
| [22-03](gpui-feature-details.md#gp-22-03) | SelectionとSelectionItem | 部分対応 | 選択を置き換える操作と追加する操作を区別 | 選択と追加解除を確認。SelectとAddToSelectionの区別に制約 |
| [22-08](gpui-feature-details.md#gp-22-08) | ValueとIMEの露出 | 部分対応 | 編集中の入力欄の値と編集可能範囲を確認 | 入力名と値を公開しパスワードは隠す。読上げ側からの編集範囲は限定 |
| [23-03](gpui-feature-details.md#gp-23-03) | 共有設定JSONと未知キー保持 | 部分対応 | 共有JSONの未知キーを残して既知項目を更新 | 初回に既知項目を取込。共有原本を保持し専用JSONだけ更新 |
| [23-04](gpui-feature-details.md#gp-23-04) | お気に入りJSONの編集 | 部分対応 | 既存IDと未知項目を維持してfavorites.jsonを更新 | 編集可能だがfavorites.jsonへ書き戻さない |
| [23-06](gpui-feature-details.md#gp-23-06) | 列表示順と専用列 | 部分対応 | 共通列の表示順と専用列を保存 | 共有の列指定を読めるが以後は専用キー |
| [23-09](gpui-feature-details.md#gp-23-09) | タグSQLiteスキーマと未来版拒否 | 部分対応 | タグDBの既知スキーマを読み、未来版を保護 | 共用タグの検証用コピーを読取。個人用割当の利用は対象外 |
| [23-13](gpui-feature-details.md#gp-23-13) | 孤立したグループID | 部分対応 | バックアップして孤立した所属を修復 | 警告と退避は可能。通常版の所属を修復する専用操作が不足 |
| [23-A31](gpui-feature-details.md#gp-23-a31) | 一覧のスクロール位置の復元 | 部分対応 | 再起動後の縦横の表示位置を比較 | 縦オフセットを記録。横位置の保存に差 |

<a id="checks"></a>

## 検証待ち 97件

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 |
| --- | --- | --- | --- | --- |
| [01-02](gpui-feature-details.md#gp-01-02) | 移動・ダブルクリック最大化 | 要検証 | コマンド欄横をダブルクリック | Windowsのドラッグ領域を指定。実際の往復とダブルクリックを照合 |
| [01-04](gpui-feature-details.md#gp-01-04) | 四辺と角のサイズ変更 | 要検証 | 各辺と角をドラッグ | 4辺と4隅で最小サイズ・高倍率時のつかみやすさを照合 |
| [01-05](gpui-feature-details.md#gp-01-05) | 最大化ボタンのSnap候補 | 要検証 | Snap有効な環境で最大化にマウスを置く | 最大化領域に静止してWindowsの候補表示を両方で確認 |
| [01-07](gpui-feature-details.md#gp-01-07) | 別モニター・DPI変更 | 要検証 | 負座標のモニターにドラッグ | 異なる倍率で保存後に片方の画面を外して再起動 |
| [01-08](gpui-feature-details.md#gp-01-08) | タイトル余白のシステムメニュー | 要検証 | 上端左から248、上から24を右クリック | 余白右クリックのOSメニューとAlt+Spaceを実窓で確認 |
| [02-03](gpui-feature-details.md#gp-02-03) | タイルの項目情報 | 要検証 | 日時が違う同サイズの2件を表示 | タイルの補足行あり。ファイルとフォルダーの情報量を比較 |
| [02-07](gpui-feature-details.md#gp-02-07) | オーバーレイ・リンク表示 | 要検証 | 隔離領域内のリンクと実体を並べる | Git・リンクが同時に付く実ファイルの重なりを要確認 |
| [02-08](gpui-feature-details.md#gp-02-08) | 画像サムネイルの範囲 | 要検証 | 別内容のPNGを大アイコン表示 | 大きい表示で画像・動画・クラウドの縮小画像を比較 |
| [02-16](gpui-feature-details.md#gp-02-16) | 読み取り専用・属性表示 | 要検証 | 読み取り専用と通常のファイルを比較 | 読み取り専用と隠し属性を組み合わせアイコンと文字の区別を確認 |
| [03-11](gpui-feature-details.md#gp-03-11) | 同一キーの二次順序 | 要検証 | 同サイズに揃えて昇降順を反転 | 同じ日時・同じタグの項目で二次順を比較 |
| [03-14](gpui-feature-details.md#gp-03-14) | ダウンロードの初期順 | 要検証 | ダウンロードで名前順に変更後に更新 | ダウンロードの日付グループは検出。初回の降順とユーザー指定の優先を比較 |
| [03-A07](gpui-feature-details.md#gp-03-a07) | 列見出しと本文の縦罫線位置 | 要検証 | 列幅とDPIを変え、罫線を比較 | 手動リサイズと倍率変更後のずれを確認 |
| [04-10](gpui-feature-details.md#gp-04-10) | マウスの戻る・進む | 要検証 | 別の場所へ移動後に戻る→進む | 戻ると進むの割当あり。実マウスで両ペインの二重発火を確認 |
| [04-15](gpui-feature-details.md#gp-04-15) | タッチパッドの履歴スワイプ | 要検証 | 2指で左右移動し確定前に逆転 | 水平量と時間による判定。実機で慣性・ピンチ・反転時を照合 |
| [04-16](gpui-feature-details.md#gp-04-16) | スクロールバーのホバー幅 | 要検証 | 縦横バーをゆっくりホバー | 通常とホバーの幅を補間。両テーマ・倍率別に実寸確認 |
| [04-A09](gpui-feature-details.md#gp-04-a09) | 詳細行の右クリック位置と列境界 | 要検証 | 横スクロール後に名前と余白を右クリック | 横スクロール後に名前・他列・余白の各位置を照合 |
| [05-07](gpui-feature-details.md#gp-05-07) | Ctrlを伴う位置移動 | 要検証 | 離れた2件を選択後Ctrl＋Endを押す | 詳細ではCtrl移動と選択を分離。アイコン表示でも同条件か確認 |
| [05-10](gpui-feature-details.md#gp-05-10) | Ctrl＋Aの全選択範囲 | 要検証 | 絞り込み後にCtrl＋Aして件数確認 | 折りたたみ・絞り込み併用時に全選択した実体を比較 |
| [06-07](gpui-feature-details.md#gp-06-07) | 結合文字・複合絵文字 | 要検証 | 合成名で1文字ずつ移動しEscape | 結合文字・絵文字列の左右移動と削除の境界を実入力比較 |
| [06-10](gpui-feature-details.md#gp-06-10) | IME変換のEnter・Escapeと日本語入力 | 要検証 | 日本語を変換しEnter、再度入力し変換中にEscape | 変換中の保護試験あり。実IME候補の確定・Esc・候補クリックを確認 |
| [06-15](gpui-feature-details.md#gp-06-15) | 改名したフォルダーと配下を開く他タブの追従 | 要検証 | 右でAの子、左で親を開き左からAを改名し右を確認 | 開いた親を改名して子孫タブのパス・履歴・選択も照合 |
| [06-17](gpui-feature-details.md#gp-06-17) | 編集位置・スクロール・異なるDPI | 要検証 | 横送り後にF2、倍率の異なる画面へ移す | 行内に入力欄あり。別倍率へ移したまま横スクロールして比較 |
| [07-03](gpui-feature-details.md#gp-07-03) | 親に戻ったときの選択復帰 | 要検証 | 子へ入り戻ってEnter | 子から親へ戻る際の該当行の選択とスクロールを比較 |
| [07-12](gpui-feature-details.md#gp-07-12) | 長いパス・UNCの階層 | 要検証 | ローカル合成長名と接続しないUNC解析を分ける | 拡張UNC・長いパスを直接入力し階層移動と再編集を確認 |
| [07-15](gpui-feature-details.md#gp-07-15) | 共有フォルダーを開く処理の45秒期限 | 要検証 | 合成の拒否結果を戻して元の一覧と進むを照合 | 共有の応答停止時に45秒期限と遅延結果の破棄を確認 |
| [07-51](gpui-feature-details.md#gp-07-51) | ターミナル既定起動の探索順 | 要検証 | 起動候補を模擬しPowerShell 7と5.1がともにない場合の次候補を比較 | 既定ターミナル未導入と複数候補時の探索順を照合 |
| [07-54](gpui-feature-details.md#gp-07-54) | openコマンドの起動先 | 要検証 | コマンド欄でopenだけを実行し次に合成テキストのパスを指定 | フォルダー・ファイル・仮想パスでopenの開き先とペインを対照 |
| [08-03](gpui-feature-details.md#gp-08-03) | 複製時の表示状態 | 要検証 | 絞り込み後に中ほどまで移動して複製 | ソート・絞り込み等を複製。複製直後の表示位置と選択を実窓で照合 |
| [08-17](gpui-feature-details.md#gp-08-17) | 多数タブの縦横位置・一覧選択 | 要検証 | 長い名前を多数開き下部でタブを閉じる | 大量タブで見出しの自動送りと一覧の選択・位置を照合 |
| [08-A14](gpui-feature-details.md#gp-08-a14) | 空白にタブを離して新規窓を作成 | 要検証 | タブを窓外の空白に離して切り離す | 別倍率モニターの空白で解放し配置と受領失敗時を確認 |
| [09-03](gpui-feature-details.md#gp-09-03) | 操作側の識別と右クリック | 要検証 | 左で選択し右の縦タブを右クリック、閉じてF5 | 操作したペインにメニューを表示。閉じた後のF5が元のペインに届くかを確認 |
| [09-09](gpui-feature-details.md#gp-09-09) | 左右をまたぐファイルの直接ドラッグ | 要検証 | 合成2フォルダーを左右に置きウィンドウ外へ出ず反対の一覧へドラッグ | 左右間の直接ドロップを実マウスで試し対象と結果を照合 |
| [09-11](gpui-feature-details.md#gp-09-11) | 分割線上へのタブドロップ | 要検証 | 横タブを仕切り中央へドラッグ | 分割線中央に落としたときと線の左右で挿入先を比較 |
| [10-05](gpui-feature-details.md#gp-10-05) | 新規フォルダーの既定名 | 要検証 | 英語でCtrl+Nを2回使って同名時の動作を確認 | 言語別の既定フォルダー名・同名の連番・編集開始を照合 |
| [10-06](gpui-feature-details.md#gp-10-06) | 新規テキストの既定名 | 要検証 | 英語でCtrl+Shift+Nを2回使って同名時の動作を確認 | テキストの既定名・連番と拡張子を除く初期選択を比較 |
| [10-09](gpui-feature-details.md#gp-10-09) | ごみ箱への一部移動と履歴 | 要検証 | 専用2件のうち1件を実行直前に変更し履歴を確認 | 1件復元は実窓で確認。複数の一部だけ失敗した際のUndoを照合 |
| [10-21](gpui-feature-details.md#gp-10-21) | 大量コピーの取り消し上限 | 要検証 | 257MiBの専用ファイルをコピーし通知と履歴の対象を確認 | 大規模コピー履歴の上限・拡張条件と部分取消を対照 |
| [10-52](gpui-feature-details.md#gp-10-52) | 仕分けの今日だけフォルダー名と確定 | 要検証 | 模擬デスクトップで言語を英語にし今日だけの保存先候補を比較 | 日付変更を挟み「今日だけ」の名前と確定先を確認 |
| [11-01](gpui-feature-details.md#gp-11-01) | ExplorerとのCF_HDROP相互運用 | 要検証 | 3製品間でCtrl+CとCtrl+Vの送受信を入れ替える | CF_HDROPの経路あり。Explorerとの実クリップボード往復を再確認 |
| [11-08](gpui-feature-details.md#gp-11-08) | 一覧のドロップ先とグループ見出し | 要検証 | グループを有効化し外部から見出し上にドラッグ | フォルダー・余白・折りたたみ見出し上の着地点を照合 |
| [11-12](gpui-feature-details.md#gp-11-12) | 外部アプリからのD&Dと元の二重削除防止 | 要検証 | 移動を許可する外部送信元で成功・拒否後の元データを確認 | 受付の多重実行抑止あり。権限差のある実アプリで削除責任を確認 |
| [11-13](gpui-feature-details.md#gp-11-13) | 別ウィンドウ・外部アプリへのD&D | 要検証 | 通常版・GPUI版と別アプリの窓との間で相互ドロップ | 実ファイルを別窓とExplorerに渡して完了効果を相互確認 |
| [11-14](gpui-feature-details.md#gp-11-14) | ドラッグ案内と終了時の後処理 | 要検証 | 移動先を示したままEsc、次にウィンドウ外で解放 | 案内と後処理あり。別倍率の窓に出た後の残像を比較 |
| [11-15](gpui-feature-details.md#gp-11-15) | ドラッグのキャンセル | 要検証 | ドラッグ準備中にウィンドウへ戻るか解放する | Esc・窓外解放・送信中の窓閉鎖で元の保持を確認 |
| [12-06](gpui-feature-details.md#gp-12-06) | パスのコピーの整形 | 要検証 | 日本語名を含む2件のパスをコピーし行順を照合 | 空白・改行・複数パスのコピー後の文字列を比較 |
| [12-13](gpui-feature-details.md#gp-12-13) | Shell拡張の遅延表示と実行 | 要検証 | 共有機能のある検証環境で背景のShell拡張を展開 | シェル拡張を取得。個別ベンダーの子メニューと起動を確認 |
| [12-20](gpui-feature-details.md#gp-12-20) | ドライブ・OneDrive・ナビゲーション | 要検証 | サイドバー・ホーム・配下の行で表示と実行を照合 | 実ドライブとクラウドでプロバイダー操作を比較 |
| [12-21](gpui-feature-details.md#gp-12-21) | お気に入りの右クリック | 要検証 | ピン留めした場所と一覧の同じ場所を右クリック | 同名のお気に入りを追加して名称変更・解除・実体保持を対照 |
| [13-03](gpui-feature-details.md#gp-13-03) | ZIP圧縮レベルとスレッド | 要検証 | 圧縮設定をZIPにして全候補を比較 | ZIPのレベル・スレッド数と無効な組合せの扱いを比較 |
| [13-19](gpui-feature-details.md#gp-13-19) | 圧縮速度の推移グラフ | 要検証 | 速度が変化する圧縮で新規標本の位置を確認 | 速度履歴を下端基準に描画。通常版のグラデーションと配色を比較 |
| [13-24](gpui-feature-details.md#gp-13-24) | 完了・中止後の選択とフォーカス | 要検証 | 圧縮・展開を完了または中止し直後に矢印キーを押す | 完了とキャンセルの各経路で選択と入力先を確認 |
| [14-03](gpui-feature-details.md#gp-14-03) | クイックアクセスの構成 | 要検証 | 標準外のフォルダーをピン留めし標準登録を一つ除いて再表示 | 既知の場所と最近のフォルダーの優先順位・重複排除を比較 |
| [14-04](gpui-feature-details.md#gp-14-04) | 最近のフォルダーの到達性判定 | 要検証 | 上位1件が欠損した状態で更新後に復旧 | オフライン共有や削除済みパスを含む履歴の表示を確認 |
| [14-10](gpui-feature-details.md#gp-14-10) | お気に入り検索と並び順 | 要検証 | 標準名を日本語で保存し英語表示名で検索 | 名前とパスからの検索・結果の順序を比較 |
| [14-12](gpui-feature-details.md#gp-14-12) | 標準お気に入りとごみ箱の翻訳 | 要検証 | 既定名と変更名のピンで表示言語を変更 | 標準名と利用者の独自名を混在させ8言語で照合 |
| [14-14](gpui-feature-details.md#gp-14-14) | クラウドドライブの候補 | 要検証 | 隔離機で各クラウド設定時のグループを比較 | OneDriveの複数アカウントと別クラウドの重複表示を確認 |
| [14-16](gpui-feature-details.md#gp-14-16) | ごみ箱のホーム導線 | 要検証 | ごみ箱のお気に入りを削除してホームを表示 | サイドバーに導線あり。お気に入り解除後のホーム内の導線を照合 |
| [15-02](gpui-feature-details.md#gp-15-02) | ネットワーク機器の検出範囲 | 要検証 | 既知と未知の解析名を模擬して候補への採否を比較 | 異なるサブネットと探索方式の重複・欠落を実機で比較 |
| [15-06](gpui-feature-details.md#gp-15-06) | ネットワーク機器の起動 | 要検証 | 模擬列挙で選択後に同名別機能へ変わった場合を確認 | 機器分類と起動先の検査あり。実機・切断直後で照合 |
| [15-08](gpui-feature-details.md#gp-15-08) | 割当ドライブと拡張UNCの判定 | 要検証 | ドライブ一覧更新前後の模擬マスクで同じドライブの期限を比較 | 割当ドライブ・拡張UNCで監視と共有判定を比較 |
| [15-09](gpui-feature-details.md#gp-15-09) | 機器探索の45秒期限と部分結果 | 要検証 | 模擬時刻で正常な行と未完の行を期限に到達させる | 共通タイムアウトの実経過と部分結果の表示を確認 |
| [15-10](gpui-feature-details.md#gp-15-10) | 重複探索・更新・同時実行上限 | 要検証 | 異なる2件の模擬要求を待機させ3件目を開始 | 更新を連打し左右で探索した際の重複と上限を確認 |
| [15-11](gpui-feature-details.md#gp-15-11) | 認証が必要な共有・アクセス拒否 | 要検証 | 模擬アクセス拒否で現在地と選択を確認 | 認証要求・拒否・資格情報取消で元の履歴を照合 |
| [15-13](gpui-feature-details.md#gp-15-13) | サーバー一覧の取得失敗後に再試行したときの履歴確定 | 要検証 | 進む履歴のある状態で移動を模擬失敗させ後で成功させる | 共有取得エラーから再試行時のアドレスと履歴を検証 |
| [15-14](gpui-feature-details.md#gp-15-14) | 共有待機中と終了後のUI応答 | 要検証 | 模擬共有を保留しローカル作業の完了と期限通知回数を照合 | 待機中の別タブ移動と終了後の応答を遅い共有で確認 |
| [16-01](gpui-feature-details.md#gp-16-01) | OneDrive同期先の検出・重複排除 | 要検証 | 存在判定を模擬し重複・相対・利用不可の候補を混ぜる | 同期先の重複・別名・リダイレクトで検出結果を比較 |
| [16-02](gpui-feature-details.md#gp-16-02) | 個人用と組織用アカウントの識別 | 要検証 | 模擬Personal・Business1・Business文字列を照合 | 個人用と組織用を同時に接続して名称と対象パスを照合 |
| [16-07](gpui-feature-details.md#gp-16-07) | 同期中と各種待機中の区別 | 要検証 | 待機3種と同期中の模擬値を与え画像と説明を照合 | 実同期中・待機中の切替と一時状態を照合 |
| [16-08](gpui-feature-details.md#gp-16-08) | 同期エラーと状態取得失敗の区別 | 要検証 | 模擬7・未知値・取得失敗でバッジとホバー説明を比較 | 同期エラーと取得不可の表示を実アカウントで照合 |
| [16-10](gpui-feature-details.md#gp-16-10) | 複数バッジの整合性 | 要検証 | 模擬ベクトルの個数を変え上限と欠落を調べる | 共有あり・なしでチェックの見かけの径と中央を倍率別に比較 |
| [16-12](gpui-feature-details.md#gp-16-12) | 状態列の幅とアイコンの寸法・配置 | 要検証 | 模擬バッジ3個の行を狭幅と拡大時で比較 | 列を最小幅にし100～200%でバッジの欠けを比較 |
| [16-13](gpui-feature-details.md#gp-16-13) | OneDrive固有の右クリック操作 | 要検証 | 同期下の検証用ファイルで拡張と従来の両方を比較 | 実プロバイダーで常に保持・空き領域確保・共有を照合 |
| [16-14](gpui-feature-details.md#gp-16-14) | 同期状態だけが変わったときの一覧更新 | 要検証 | 模擬状態を表示したまま同一ファイルのShell状態だけを変え更新までの時間を測る | 名前とサイズが不変の同期状態更新を実機で確認 |
| [17-06](gpui-feature-details.md#gp-17-06) | 大小表記が混在するタグ解除 | 要検証 | scripts/probe-tag-integrity.py の mixed_case | 大小表記と同名別親を混ぜて解除対象を照合 |
| [17-16](gpui-feature-details.md#gp-17-16) | 古いタグ付きパスの補正 | 要検証 | 引用符を含む合成割当行をタグタブで開く | 引用符や旧形式で登録されたパスの補正範囲を照合 |
| [18-12](gpui-feature-details.md#gp-18-12) | 改名した名前が検索から外れる場合 | 要検証 | テスト用a.txtをaで検索しb.txtに改名 | 改名で絞り込み対象外になった際の次の選択を比較 |
| [18-13](gpui-feature-details.md#gp-18-13) | 検索終了時の選択とスクロール | 要検証 | 1件に絞ってその行を選び検索欄の解除ボタンを押す | 絞り込み解除後の起点と表示位置を比較 |
| [18-14](gpui-feature-details.md#gp-18-14) | フォルダー移動・戻る・F5での条件 | 要検証 | 資料?.txtで親子を移動して戻る・進む・F5 | 移動・戻る・更新を続けたときの条件の残し方を対照 |
| [19-19](gpui-feature-details.md#gp-19-19) | 操作バー編集・履歴の限定 | 要検証 | 操作バーの1項目を非表示にして再読込 | 操作バー編集と再起動後の表示順・履歴の保存を比較 |
| [19-A29](gpui-feature-details.md#gp-19-a29) | 更新履歴本文の選択とコピー | 要検証 | 履歴本文をドラッグしてコピー | 文章の範囲選択・コピーと背面一覧のドラッグ抑止を実窓比較 |
| [20-03](gpui-feature-details.md#gp-20-03) | システムテーマ切替の即時反映 | 要検証 | 専用環境でシステム追従を指定しライトとダークを往復 | システム設定を変更し既存窓の再描画タイミングを確認 |
| [20-08](gpui-feature-details.md#gp-20-08) | 一覧アイコンと文字の位置 | 要検証 | フォルダー、txt、zipを詳細で同時表示 | 拡大率別に行の上端・下端とアイコンの中心を比較 |
| [20-11](gpui-feature-details.md#gp-20-11) | グリッド線の重なりと濃度 | 要検証 | 縦横両方をオンにして選択行と非選択行を比較 | 縦横線の交点・ヘッダーとの二重線を明暗で比較 |
| [20-14](gpui-feature-details.md#gp-20-14) | 無効なボタンとツールチップ | 要検証 | 履歴先頭と末尾で戻る・進むにポインターを置く | 無効時の押下抑止とヒントの可読性を確認 |
| [20-16](gpui-feature-details.md#gp-20-16) | 縦タブ下と一覧下の横バー | 要検証 | 長いフォルダー名で縦タブを狭め左右の下端を確認 | 狭い左右ペインで縦タブ下と一覧下のスクロールバーを比較 |
| [20-19](gpui-feature-details.md#gp-20-19) | 書庫上書き確認の情報配置 | 要検証 | 専用の衝突書庫で確認画面まで進みキャンセル | 置換時のサイズ・日時・回答位置を狭幅と長い名前で比較 |
| [21-06](gpui-feature-details.md#gp-21-06) | 日時の地域表記 | 要検証 | 地域と言語を別にした環境で過去日を比較 | 起動中の地域変更とプロパティの日時を比較 |
| [21-07](gpui-feature-details.md#gp-21-07) | 数値の区切り・サイズ単位 | 要検証 | 2行を選択し列と合計を比べる | 詳細行・容量・転送速度で異なる地域の区切りと単位を確認 |
| [21-08](gpui-feature-details.md#gp-21-08) | 翻訳による設定・ダイアログの切れ | 要検証 | 各言語の隔離設定で小窓を起動 | 長文言語で設定・書庫・上書きダイアログの切れを確認 |
| [22-04](gpui-feature-details.md#gp-22-04) | ボタンの名前と操作可能性 | 要検証 | 要素番号指定で展開し再収納 | ボタンの役割と名前あり。全コマンドのInvoke可否を確認 |
| [22-05](gpui-feature-details.md#gp-22-05) | Tab順とキーボードフォーカス | 要検証 | TabとShift＋Tabで巡回 | キーボードだけで全ダイアログを往復できるか確認 |
| [22-06](gpui-feature-details.md#gp-22-06) | ScrollとVirtualizedItem | 要検証 | 長い一覧の外部検索 | 表示外行のScroll・VirtualizedItem操作と再取得を照合 |
| [22-09](gpui-feature-details.md#gp-22-09) | UIAイベント・スクリーンリーダー | 要検証 | 分割からタグ管理を開き再照会 | Narratorで選択・編集・モーダル終了後の読み上げ順を確認 |
| [22-10](gpui-feature-details.md#gp-22-10) | ハイコントラスト | 要検証 | OSの高コントラスト専用試験機 | コントラスト配色あり。実OSテーマで個々の識別とフォーカスを確認 |
| [23-14](gpui-feature-details.md#gp-23-14) | 分割解除状態での非表示右ペインの読込み | 要検証 | 右タブを含む分割無効のJSONを読み、非表示右の配列と異常時の保存拒否を検査 | 閉じた右ペインの扱いを通常版と比較し次回分割時も確認 |
| [24-14](gpui-feature-details.md#gp-24-14) | Windowsサインアウト・シャットダウン | 要検証 | 保存直前にサインアウトを要求し取消と確定を別試行 | ログオフと終了要求時の処理中保護を照合 |
| [24-15](gpui-feature-details.md#gp-24-15) | Store更新後の窓ごとの再起動 | 要検証 | Store更新の終了照会で処理中の窓を保護 | 通常版でもStore更新後の全窓復元は保証外。処理中の終了照会拒否を実パッケージで比較する |

## 完了に含めた方式差 11件

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 |
| --- | --- | --- | --- | --- |
| [01-01](gpui-feature-details.md#gp-01-01) | タイトルバーの基本構成 | 方式差 | 左に履歴操作、中央にコマンド欄、右に窓操作 | タイトル・履歴・コマンド欄あり。GPUIの識別表示を追加 |
| [03-05](gpui-feature-details.md#gp-03-05) | 列レイアウトの共有保存 | 方式差 | 列の表示と順序を設定し、保存後に再度開く | パネル単位の列設定を専用JSONに保存し再表示。共有への書戻しは23-06で評価 |
| [03-06](gpui-feature-details.md#gp-03-06) | フォルダー別の列幅 | 方式差 | フォルダーごとの列幅を保存し、別の場所から戻る | フォルダーごとの幅を専用JSONで保持。DB互換は23-07 |
| [12-11](gpui-feature-details.md#gp-12-11) | 圧縮・展開の子メニュー | 方式差 | 圧縮・展開の方式を子メニューから選ぶ | 圧縮と展開の各方式をメニューの個別項目から選択 |
| [12-18](gpui-feature-details.md#gp-12-18) | ごみ箱の項目・余白 | 方式差 | ごみ箱の項目では復元・完全削除、余白では更新 | 行では復元・完全削除、余白で更新可能。全選択も追加 |
| [17-14](gpui-feature-details.md#gp-17-14) | 削除後の元パスとの整合 | 方式差 | タグ付きファイルをごみ箱に移し、復元して再表示 | 欠落を非表示にして登録を保持。復元後に再表示する |
| [19-02](gpui-feature-details.md#gp-19-02) | 一般・表示言語 | 方式差 | 言語を変更して保存し再起動を確認 | 通常版の再起動確認に対し開いている窓に即時反映 |
| [20-17](gpui-feature-details.md#gp-20-17) | 右クリックメニューの描画 | 方式差 | 独自メニューと従来のWindowsメニューを使い分ける | 独自メニューをGPUIで描画し従来メニューも選べる |
| [20-18](gpui-feature-details.md#gp-20-18) | 設定ダイアログの占有領域 | 方式差 | 小さい親ウィンドウでも設定の本文とボタンを操作 | 親内に収まる大きさとスクロールで各項目を表示 |
| [23-01](gpui-feature-details.md#gp-23-01) | ローカル共有先と隔離指定 | 方式差 | 通常はFastExplorerの共通設定、明示指定で隔離 | 既定の保存先は専用ディレクトリ。環境変数でテスト先を分離可能 |
| [24-17](gpui-feature-details.md#gp-24-17) | 表示言語変更時の再起動引継ぎ | 方式差 | 言語変更の再起動でタブを引き継ぐ | 言語変更後も開いたタブを保持。再起動を必要としない |

## 対象外 13件

| ID | 操作 | 判定 | 通常版の動作・比較条件 | GPUI版の動作・差分・確認点 |
| --- | --- | --- | --- | --- |
| [06-11](gpui-feature-details.md#gp-06-11) | 拡張子変更時の確認 | 対象外 | 比較対象外 | 通常版にも拡張子変更専用の確認を特定できず |
| [10-13](gpui-feature-details.md#gp-10-13) | ごみ箱を空にする専用コマンド | 対象外 | 比較対象外 | 両版の独自コマンドは選択項目単位。全体を空にする機能は基準外 |
| [15-05](gpui-feature-details.md#gp-15-05) | 機器固有画像 | 対象外 | 比較対象外 | 通常版も機種ごとの専用画像が基準機能として成立していない |
| [23-02](gpui-feature-details.md#gp-23-02) | StoreとMSIXでの保存先 | 対象外 | 比較対象外 | GPUI同梱を含むStoreパッケージは今回の通常版基準外 |
| [24-06](gpui-feature-details.md#gp-24-06) | 常駐からの高速再表示 | 対象外 | 比較対象外 | 常駐は通常版でも廃止 |
| [24-07](gpui-feature-details.md#gp-24-07) | 通知領域のアイコン | 対象外 | 比較対象外 | 常駐用トレイアイコンは両版とも不要 |
| [24-08](gpui-feature-details.md#gp-24-08) | トレイメニューとプレビュー | 対象外 | 比較対象外 | トレイ内のプレビューは常駐廃止に伴い除外 |
| [24-09](gpui-feature-details.md#gp-24-09) | トレイからの完全終了 | 対象外 | 比較対象外 | 通常終了に統一 |
| [24-10](gpui-feature-details.md#gp-24-10) | Explorer再起動後のトレイ復旧 | 対象外 | 比較対象外 | 常駐用アイコンの復旧は対象外 |
| [24-11](gpui-feature-details.md#gp-24-11) | Windowsサインイン時起動 | 対象外 | 比較対象外 | サインイン時の事前起動は両版で採用せず |
| [24-12](gpui-feature-details.md#gp-24-12) | 常駐への起動要求の通信 | 対象外 | 比較対象外 | 常駐プロセスへの転送を行わない |
| [24-13](gpui-feature-details.md#gp-24-13) | 待機プロセスの重複防止 | 対象外 | 比較対象外 | 待機プロセスを持たない |
| [24-16](gpui-feature-details.md#gp-24-16) | 更新確認と通知・進捗 | 対象外 | 比較対象外 | アプリ内でのStore更新進捗は通常版に基準実装なし |

## 調査範囲と更新方法

### 今回再実行した自動試験

比較基準のコミットで通常版4件、GPUI版5件が成功。いずれも個別機能の試験で、両画面の操作を直接突き合わせる試験ではない。以下のコマンドで同じ試験を選べる。

```powershell
cargo test --offline --locked --bin FastExplorer -- cycling_skips_closed_groups_and_closing_last_member_prefers_its_neighbor tab_header_double_click_locks_and_protects_the_selected_tab closed_tabs_keep_twenty_locations_without_file_lists sorted_marquee_rejects_name_and_scrollbar_and_commits_only_on_release
cargo test --offline --locked --no-default-features --features gpui --bin FastExplorerGpui -- moving_active_tab_and_changing_group_preserve_its_identity closed_group_metadata_survives_until_last_member_leaves_history tag_context_keeps_selected_rows_and_never_offers_bin_commands recycle_headers_preserve_exact_targets_and_anchor_after_filtering creation_keys_match_the_existing_file_manager
```

### 判定と再集計

- 比較対象は台帳の操作と今回分解した補足操作。ソースと[既存の試験記録](gpui-reaudit.md)を照合した。今回すべての操作を実画面で再試験したわけではない。実機で未確認の成功を前提とせず、判定に影響する未確定条件を検証待ちに残した。
- 通常版の参照先は既存台帳の経路を基に現行ツリーと照合し、古い行番号を除いた。比較条件には旧台帳の再現手順も利用した。参照リンクは実装・分岐を調べる入口で、未対応行は近い操作の経路を示す。CSVには147行に関連テスト名の例を付けた。テストが対象とする範囲は行全体と一致しない場合がある。
- 再検証では両版の設定を隔離し、同じ初期条件で比較する。削除・置換・移動には専用の合成データだけを使う。元と先の内容、選択、再起動後の状態も確認する。
- 判定は [CSV](gpui-feature-comparison.csv) で編集する。機能一覧の行番号は比較時点の見出しに対応するので、一覧を変更したら対応関係も見直す。リポジトリ直下で `node docs/port-audit/scripts/gpui-comparison.cjs` を実行して2つの表を更新する。末尾に `--check` を付けると、再生成せず整合性を検査する。比較対象を更新するときは生成スクリプトの基準日・コミットと要約も見直す。
