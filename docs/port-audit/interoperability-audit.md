# 設定、セッション、SQLite と常駐の相互運用監査

## 今回追加した往復検証

### Release の実画面と保存結果

[起動スクリプト](scripts/Start-Audit.ps1) の Dark で同一構造の空の専用プロファイルを2つ作成し、環境変数 `FAST_EXPLORER_SETTINGS_DIR` と `--fast-launch-v1` で保存先と起動エンジンを明示した。実行中の設定を他方で開かないように、各段階で両窓を終了してから [session.cjs](scripts/session.cjs) で保存結果を読んだ。別プロファイルの両窓は同時起動。同じプロファイルへの同時アクセスは下記の別プロセス試験。

|段階|WPF用の領域|Rust用の領域|観測|
|---|---|---|---|
|[1](measurements/session-1.json)|WPF|Rust|両側4タブ、先頭にロック各1、展開グループ各1。左はルート、右はBetaを選択。WPFはDBを作成、Rustは未作成|
|[2](measurements/session-2.json)|Rust|WPF|相手の保存内容から再開。両方で右の `tag:品質` に移動し終了。両方で選択番号2を保存|
|[3](measurements/session-3.json)|WPF|Rust|元のエンジンで右タグを復元。左の選択番号1を保持。未知キー42、ダーク、縦、左右配列、グループ名と色・展開、ピン留めお気に入り1件、5列の順・幅・表示を確認|

出力は `Rust` / `WPF` が領域名、`writer` がその時点で起動した版。パスは0＝試験ルート、1＝Alpha、2＝Beta、3＝タグ、4＝ホーム。ロックの先頭移動は両版共通。DBが存在する段階の integrity_check は ok。既存DBの初期タグ5件をRustでも表示できた。DB未生成のRust単独で初期タグが0件になる差、未登録のタグが両版で空という結果を区別する。[実窓の各画像](screenshots/README.md) と [切替後の設定値](measurements/toggle.txt) も参照。項目ごとの照合であり、設定ファイル全バイトの同一性は要求していない。

### 同じ場所への同時アクセス

[Invoke-ProfileTests.ps1](scripts/Invoke-ProfileTests.ps1) で対象HEADに対応するWPFのDLLと既存のC#検証ドライバー、Rustの既存テストバイナリを使用した。[ログ](measurements/peer.txt) の forward / reverse 両方向、DDL一致、queue、同時書込み race と再検査、ロック中の拒否、意図した異常終了42からの回復、待機所有者の両方向の排他を確認。初回は検証側の依存DLL解決に失敗し、製品のruntimeconfigとdepsを指定して再実行した。順序制御が機能しても古い編集の論理競合は残る。複数の製品窓が同じ場所を同時編集して終了する全順列、Store更新と復旧、実際のMSIXリダイレクトは未確認。

## 判定の要点

- **共有タグの同時編集は公開前に対処が必要**。最大 ID を削除して別のタグを作った後、開いたままの旧編集で新しい定義を書き換えられる条件がある。現行 SQL で別キーの上書きを再現した。アプリ二窓での再現は未実施。
- 標準の JSON、タグ DB、列幅 DB は共通の形式で処理される。Rust は壊れたセッションから復元できるタブだけを開けるが、その窓での後続のタブ変更も保存しない。表示できた時点では復旧完了とはいえない。
- 形式互換の試験は絶対パスの指定で保存先を揃えている。既存 Microsoft Store 環境、未パッケージ実行、同一 MSIX 内の物理ファイル一致を別々に評価する必要がある。仕様文書や過去の測定を実測として再利用していない。

## 共有先と各形式

| データ | WPF の解決先・形式 | Rust の経路と互換上の注意 |
|---|---|---|
| 共有ルート | `Services/SharedPersistence.cs:12 DirectoryPath`。LocalApplicationData の FastExplorer | `src/interop/mod.rs:23 directory` は LOCALAPPDATA 環境変数の FastExplorer。両版とも FAST_EXPLORER_SETTINGS_DIR があれば絶対パスを要求して優先 |
| window_settings.json | `WindowSettingsService.cs:117,330`、型付き WindowSettings を読込。起動時の先読結果も利用 | `interop/mod.rs:68–162`。生 JSON、設定項目の前回値、窓配置を含むセッションの初期値を別々に管理。個別設定は [設定比較](settings-comparison.md) を参照 |
| favorites.json | `FavoriteService.cs:252 RestoreFavorites`。ID・パス重複を検査し既定名を補完 | `interop/mod.rs:168–240`。Path をキーに更新。Id は新規時に生成。改名時は NameResourceKey を除く。未対応パスは読み飛ばして警告し、そのままの行は他の編集で置換しない。両版の重複修復は同一でない |
| data.db | `Data/DbInitializer.cs:12–90` の meta.schema_version=1。初期化時に外部キー、WAL、synchronous=NORMAL | `tags/sqlite.rs:12–90` で外部キーを有効化。新規時に WAL を設定し即時トランザクション内で再確認して [DDL](../interoperability/data-v1.sql) を実行。既存版1で journal_mode を強制しない。タグ未作成の差は下記 |
| folder_column_widths.db | `FolderColumnWidthStore.cs:25,51,102,143`。folder と column_id が複合主キー、width、modified、accessed | `columns/shared.rs:119–182` と [DDL](../interoperability/widths-v1.sql)。meta 版番号なし。更新日時で過去の書込みを抑止、1万フォルダーを上限に剪定。Rust は起動時に accessed 降順最大9万行を読む。幅は下限ありの整数へ丸める。閲覧時に accessed を更新する WPF と保持順が違う |
| 補助ファイル | WPF が利用する共有セッションに含まれない情報あり | `settings.rs:86–102`。通常は LOCALAPPDATA の FastExplorer.Rust に preferences-v1.txt、session-v1.txt、columns-v1.txt、library-v1.txt、旧 tags-v1.txt。隔離指定時は共通ルート直下に置く。旧タグは meta.rust_tags_v1 を記録して一度だけ追加。表示名既存判定は ASCII 大小無視。読み込みだけで旧タグの取込みが起こり得る |
| Store 更新用の一時状態 | `StoreRestartSession.cs:18,46–68`。窓ごとにトークンと専用スナップショットを扱う | 言語再起動の標準入力を使う `window_transfer.rs:23,75` とは別方式。Store の窓別引継ぎ経路は見つからない |

WPF プロジェクト直下の同名に近い SQLite ファイルを運用 DB と仮定していない。上記は接続先の生成、設定サービスと実際の読書きから追った。data.db 内の tag_keys、tags、tag_assignments、meta のほか、folder_stats、keyword_rules、move_penalties は DDL に含まれる。最近のフォルダーの使用回数は window_settings.json の QuickAccessFolderUsages を更新する。DB 上の folder_stats の存在だけから利用実績の保存先を推定しない。

### 保存先を同一と判定できる条件

1. 隔離指定での双方向試験は同じ絶対パスを両実装に与える。明示指定では通常の Rust 補助ディレクトリも共有ルートに集まる。別ディレクトリ構成での移行失敗はこの試験だけでは検出できない。
2. 未パッケージの既定は LocalApplicationData と LOCALAPPDATA が一致する環境で同じ論理名になる。環境変数の変更、短縮名、再解析ポイント、別ユーザー、別ログオンセッションでは排他対象も点検する。
3. `FastExplorer.Msix/Package.appxmanifest:23–38` の Application は単一で StartupTask の実行先は WPF。Rust を同梱した実際の Store 更新を検証した結果はない。試験パッケージでは専用ユーザーと合成プロファイルを用い、環境変数の上書きを外して各プロセスで解決したフルパスと開いたファイルのボリューム・ファイル ID を比較する。DB は同じ実体と WAL／SHM が見えること、JSON は置換後に両側が新しい版を読んでいることを確認する。実利用者のパッケージ領域は利用しない。

## 書込競合、破損時の処理

**JSON の排他**。WPF `SharedPersistence.cs:16–27,79–115` と Rust `interop/file.rs:61–128,258–294` は絶対パスの大文字 UTF-8 に由来する同一形式の識別子を使い、`Local\FastExplorer.SettingsWrite.<識別子>` でファイルごとに最長2秒待つ。放棄されたロックも取得後に再読込し、差分合成、同じディレクトリの一時ファイルへのフラッシュ、置換を行う。共有違反時は 10、30、60 ms の待機がある。WPF は一部の失敗で File.Replace を試す。Rust の起動時読取りは Mutex を取得せず、更新時にロック内で読み直す。両者とも複数ファイルを一括コミットする構造ではない。

**変更の競合**。WPF は配置とタブを別々に比較する（`SharedPersistence.cs:148–186`）。Rust は `interop/tabs.rs:16 snapshot` に配置、左右タブ、ナビ開閉、タブ方向を含め、1箇所の変更でも古い窓からのセッション全体を拒否する（`interop/mod.rs:149 save_session`）。A と B が同じ設定を読み、A が幅だけ変えて終了、B がタブを追加して終了した場合も条件を満たす。B の新しいタブは保存されず、`settings.rs:235–241` は標準エラーへ出すだけで、B の session-v1.txt 更新にも進まない。これはファイル破損とは異なるセッション変更の欠落リスク。既存の stale_session_does_not_overwrite_split_or_unknown_fields は先行した分割を保護する試験で、配置だけの競合は別途必要。

**設定・履歴の併合**。Rust はローカル補助設定に共有値を重ねる。変更した項目だけを更新し、未知ノードやメニューの未知項目を可能な範囲で保持する。新規と既存の空オブジェクトでは全既知設定を書き出す経路がある。同じ値を両方が編集した場合は一般に後から保存した方が勝つ。履歴はロック内で最新の件数に加算する。WPF は旧スナップショットとの差を足し、Rust の ClearRecent は配列を明示的に空にする。未知のプロパティ保持は、未知のパスや未知 DB スキーマの動作保証とは別。

**セッションの壊れた箇所**。WPF は `ExplorerPageViewModel.cs:1762–1884`、Rust は `interop/tabs.rs:80–242,247–340`。Rust は不正なグループ参照1件だけを未所属とし、未知の仮想パスを実ファイルとして開かず、残るタブの選択位置、ロック、グループを元添字に対応させる。左右の TabDisplayMode を共通にして、非表示の右ペインの有効な情報も復元する。有効な `tag:品質` は DB がなくても保存対象。不正なキー、片側配列の破損、孤立 ID などは警告し、`settings.rs:120–136` と `app.rs:1729–1743` でウィンドウのセッション保存を停止する。既存配列の保護に加えて、保全済み原本から別名で修復版を作れるようにしたい。

**文字コードと型**。WPF は StreamReader、Rust は `interop/file.rs:143–255` で UTF-8、UTF-8 BOM、UTF-16 LE／BE BOM に対応。書戻しは UTF-8 で、コメント、空白、元の符号化は保持しない。Rust は一部の数値・真偽値の文字列表現を許す。WPF は型付きデシリアライズのため、Rust で読み込めた任意の混合型が WPF へ戻るとは限らない。構文エラーなら WPF は変更がないか再確認して退避し、退避に失敗すれば書かない。Rust は原本を残して対象の更新を止める。列幅 DB の読込み失敗は `settings.rs:152` の if let Ok で利用者への警告経路に届かない。

## タグ DB の整合性

Rust は `tags/sqlite.rs:325 Database::save` で即時トランザクションを開始し、版と現在の定義を読み直した上で差分を適用する。WPF の `TagDatabaseService.cs:12–39` は通常30秒、Rust は2秒で競合待ちを打ち切る。WPF の初期化処理は未来版を拒否するが、全ての通常の読書き直前に版を再検査する構成ではない。Rust は版1を確認して保存する。データベースの物理整合性検査だけでは次の論理的な誤更新を検出できない。

### 独立 SQL 試験

[probe-tag-integrity.py](scripts/probe-tag-integrity.py) は兄弟リポジトリの本文から SQL を抽出し、現行 [DDL](../interoperability/data-v1.sql) を試験ごとに空の SQLite メモリ DB に適用する。リポジトリ直下で `python -B docs/port-audit/scripts/probe-tag-integrity.py`。Python 3.12 と SQLite 3.53.1 で次の結果を得た。[別の実行環境での再検査](measurements/tag-probe.jsonl) でも SQLite 3.53.4 で同じ件数と更新先を確認した。DB の入力パスは文字列だけで、ファイル操作はしていない。ASCII 限定の比較関数とコード上の入力変換を模擬し、アプリのプロセス、描画、並行スケジュール、実際の DB ドライバーは再現していない。

| ケース | 合成データと結果 | 復旧への影響 |
|---|---|---|
| 17-15 P0 stale_draft | A → ID 6、削除して B → 同じ ID 6。A の古い更新が1行に成功し、キー b の表示名が A-edited、色が #234567 になった。外部キー違反なし | B の表示名・色・表示順は元の値を上書きする。WPF へ戻しても同じ行を読むため巻き戻らない。編集前の控えとの比較が必要 |
| 17-06 P1 mixed_case | WPF の AssignTagAsync の SQL に `C:\Test\report.txt` の home と `C:\TEST\report.txt` の hobby を与えると両方登録できた。最初に読んだ表記を使って他方を外す Rust の DELETE は0行、同条件の WPF は1行。外部キー違反なし | 解除したはずの割当が DB に残り、再読込後に復活し得る。元の割当は失われていない。移動後に古い割当が残るケースも追加試験対象 |

1. **古い編集**。窓Aで最大 ID の未使用タグを編集状態にし、窓Bで削除して別名を作成する。旧編集の名前を未使用のものに変え、A で保存する。`view/tags.rs:407–462` は下書き内の数値 ID について can_edit と表示名重複を調べる。タグ再受信時は `app.rs:1763` が一覧を更新するが下書きを破棄しない。`tags/sqlite.rs:92–116` はロードした最大番号を last にし、`tags.rs:229–240` が +1 する。最大番号の削除直後なら同じ数値を再利用できる。`tags/sqlite.rs:198–211` は tag_key_id と is_system=0 で更新し、元の固定キーを比較しない。WPF は `TagKeyEditDialogViewModel.cs:109–120` からキーを渡す。対策はトランザクション内で元キーと読込時の値を照合し、競合時は再読込を案内すること。同じ数値 ID を保持する削除確認・一括付与も試験対象に含める。
2. **表記差**。WPF で同一の親フォルダーを別々の窓から異なる大文字小文字で開き、同一の子へ別のタグを付けるのが候補手順。`FileSystemService.cs:142–165` は列挙結果の ToFullPath、`FilesContextMenuWrapper.cs:1950,2070–2081` は前後空白等を除去したパスを渡す。DB の既存判定は同一タグ内に限られ、タグ間で表記を統一しない。通常 UI から同じ実体に対する異表記が最終的に届くかは未確認。以前の外部ツールでの大文字小文字のみの改名も候補。Rust は `tags.rs:209–226` で最初のパス表記を代表にし、`tags/sqlite.rs:215–228` の完全一致 DELETE の影響件数を検査しない。実データを補正する前に割当ごとの原表記を保持し、関連するケースだけに照合を適用する。
3. **ファイル操作とタグ更新の境界**。WPF の `TagAssignmentsRepository.cs:216–273` はリネーム前の行を退避し子孫も含め assigned_utc を維持する。Rust は owner が NULL のものだけをロード・移動し、移動した行に CURRENT_TIMESTAMP を入れる。対して owner 付き使用中タグの定義削除は明示的に防止する。ファイルの移動とタグ DB 更新は各版とも一つのトランザクションではない。Rust の `app.rs:2877,2938,3154` の更新、`journal.rs:176` の Move 限定条件から、ごみ箱・完全削除後の同名新規作成で過去のタグが見える可能性を残した。削除時に一律消去すると復元時も失うため、挙動を実測して先に仕様を決める。

## 常駐、起動、配布

- 通常起動では可視窓を制限しない。明示起動は `--fast-launch-v1`、対象実装、32桁の16進 ID、Open または NewWindow、任意の絶対パス。WPF の `--single-tab --position` を Rust の公開互換引数とは扱えない。既存の通常セッションがあると WPF は選択タブに指定先を反映し、Rust のコールド起動は指定先単独かつ終了時の通常セッション保存対象外。
- 再表示は WPF が名前付きパイプ、Rust が共有メモリとウィンドウメッセージで同実装の非表示窓に要求する。共通なのは SID と設定パス識別子に由来する待機用 Mutex と相手実装への待機終了依頼。WPF `StandbyLease.cs:12–48`、Rust `interop/resident.rs:22–87`。常駐オンでも枠確保とアイコン登録が条件。通常窓の数を1つに制限する仕組みではない。
- 常駐の既定オフを維持し、通常起動と分けて選択・スクロールなど一時状態の保持に価値がある場合だけ残す案が妥当。速度の定量比較は今回していない。サインイン時の事前起動は廃止候補であり、既存 WPF の StartupTask を退役させる移行手順が要る。Rust の言語再起動の成功確認は Store の登録・更新通知・各窓の再起動を代替しない。
- ログオフ・シャットダウンは Rust `view/title.rs:105–118` と `desktop.rs:534–541` の終了要求・取消し・保存経路を確認した。更新とサインアウト中の実際の猶予時間、保存スレッドの完了は未確認。実際のユーザーセッションは終了させていない。

## WPF の修正履歴からの対応確認

| WPF 履歴・根拠 | Rust 側の確認と残る試験 |
|---|---|
| fb077ff、c196128。PersistenceRegression/ConcurrentSettings.cs の ConcurrentSettings、ReaderContention、StaleSplitSession、SessionSettings | ロック、再読込、古いセッション拒否がある。配置だけの競合後にタブの保存先を失う差は残る |
| 353d0db、c064d61。PersistenceRegression/Program.cs:106–161 と SortingTagHistoryRegression/Program.cs:91–109 | キー、使用中保護、仮想パスの試験あり。SQL トリガーによる失敗注入、ルートからの子孫移動、引用符を含む保存パス、同一数値 ID 再使用、異表記混在は Rust の追加回帰候補 |
| 9fe3744。TagUiWorkRegression/Program.cs:50,153 の Locked と終了待機確認 | Rust は設定スレッドで処理。実行中 DB 更新を待っている時の UI 応答、タブ移動直後のタグ確定、強制終了後の挙動は個別確認が必要 |
| 31bcc67。FolderColumnWidthStore.cs:51–143 | 場所別保存あり。読込失敗の無通知、時刻順剪定と小数の扱いに差 |
| a22c05c、3fd140d。ResidentRegression/UiChecks.cs:313 CheckWarmReopen と ResidentTrayIdentityChecks.Run | 待機交代、プレビュー、DPI 別アイコン、トレイのテストあり。実 Shell による縮小位置と実窓での選択復帰は別検査 |
| d790617、0425923、998cae4、190d1f5。StoreRestartRegression/Program.cs:16 Main、StoreUpdateRegression/Program.cs:18 Main | 自動事前起動、Store 更新・通知、ウィンドウ別引継ぎの同等経路なし。WPF 廃止前に所有者を決める |

## 往復の判定単位

既存 `scripts/Test-Interop.ps1:55–107` は WPF create → Rust from-csharp → WPF verify、Rust create → WPF reverse → Rust check、同時 race、ロック待機と放棄、待機交代を分離している。Rust の `interop/tests.rs:280 peer` は通常除外され、各引数で実行内容が違う。WPF 側は `tests/interop/Program.cs:34–203` の専用プログラムで、スキーマ比較、integrity_check、foreign_key_check、版を検査する。これらの合成試験と両方の製品を同時に操作した結果は分けて読む。
