# 設定とお気に入り

<p align="center">
  <strong>日本語</strong> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.md) · [共通データの仕様](README.md)

[どのファイルを開くか](#locations) · [共有と一度だけの移行](#migration) · [形式と読み込み](#format) · [WPF のプロパティ一覧](#properties) · [保存プロトコル](#save) · [お気に入り](#favorites)

<a name="locations"></a>

## どのファイルを開くか

|起動方法|window_settings.json と favorites.json の保存先|
|---|---|
|ローカル実行の WPF 版、パッケージ外の Rust 版|通常は %LOCALAPPDATA%\FastExplorer|
|Microsoft Store 版の WPF|同じ論理パス。物理ファイルは通常の場所と %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer の両方が候補|
|Rust 版で環境変数 FAST_EXPLORER_SETTINGS_DIR を指定|指定した絶対パス。Rust 固有の txt や DB の参照先も切り替わる|

Windows 11 では MSIX の仮想化で新規ファイルがパッケージ専用領域に作成されることがある。読み取りは専用領域を優先し、そこにないファイルは通常の場所を参照する。既存ファイルを直接更新するときと、一時ファイルを作って置換するときで結果が異なる可能性がある。導入順だけで判断せず、**ファイルごとに**実体を確認する。[Microsoft の仮想化仕様](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization)も参照。

同じ物理ファイルを開く場合に設定を共有できる。通常起動の Rust 版はパッケージ専用領域を探索しない。両方に JSON があっても、更新時刻で選んだり自動的に結合したりしない。設定先を変えるコマンドライン引数はない。フォルダーを起動引数に渡すとその場所を開くため、セッションを確認するときは引数なしで新規に起動する。

<a name="migration"></a>

### 共有と一度だけの移行

- **共有**する場合、実体に加えて排他制御に使うパスもそろえる。互換対応済みの両実装はファイル単位の名前付き Mutex を使う。パッケージ内の論理パスと外部から指定したリダイレクト先ではロック名が一致しない。公開済み旧版の保存処理も共通の排他・差分保存に参加するとは限らない。同時書き込みを避け、WPF や旧 Rust のトレイ待機を含めて一方を終了してから切り替える。既に開いた画面の変更が即時に他方へ反映される保証はない。
- **一度だけ移行**する場合、両方を終了して移行元と移行先をバックアップする。専用領域と通常の場所をファイルごとに照合し、選んだ JSON の複製を空の別ディレクトリへ置く。必要な Rust 固有の補助設定を保全し、起動するプロセスに限って環境変数を指定する。Store 版の原本に直接向けると Rust の終了時に書き戻される。ユーザー全体の環境変数は変更しない。StoreProfile は利用者が指定できる一例で、特別扱いしない。
- セッションは分割の有無、左右のタブ順・選択・ロック・グループ ID をまとめて検証する。お気に入りと履歴は別々に照合する。正常終了・再起動の確認まで退避分を保持する。タグや場所別の列幅の DB は JSON の移行には含めない。

将来の MSIX 同梱では同じパッケージ ID と仮想化設定で両実装からの読み書きと更新前後の実体を検証する。保存先を変える場合は利用者が移行を選んだときにだけ候補を調査し、両方にデータがあれば概要を示して選択を求める。別領域で検証後に切り替え、失敗時には元に戻せるようにする。

<a name="format"></a>

## 形式と読み込み

既定の共有先は `%LOCALAPPDATA%\FastExplorer`。検証時は両方のプロセスに同じ絶対パスの `FAST_EXPLORER_SETTINGS_DIR` を設定する。相対指定は拒否する。既存 WPF の `window_settings.json` は UTF-8 のオブジェクトで、キーは大文字小文字を区別する。バージョン番号は追加しない。読み込み時に BOM、コメント、末尾カンマを許容する。日時の表示形式は列挙値で、履歴の日時は UTC ticks。パスは Windows の文字列を JSON エスケープする。既存 WPF のシステム設定やユーザーの実ファイルを走査して補完しない。

Rust は `%LOCALAPPDATA%\FastExplorer.Rust` の preferences-v1、library-v1、columns-v1、session-v1 の各 txt をローカルな補助データとして残す。共有側で明示された項目を優先する。既存の非対応項目や将来の列挙値は再保存時に元のノードをそのまま残す。未知の値を UI の既定値と区別するため、差分は読み込んだ UI 表現と編集後の UI 表現の間で求める。空白やプロパティの順序、コメントの保持は保証しない。重複キーを持つ JSON はサポート対象外。

サイドメニューの開閉状態は `IsNavigationPaneOpen` で共有する。WPF 版は展開幅が `OpenPaneLength="250"` で固定のため、Rust 版では展開幅だけを `preferences-v1.txt` の `sidebar_width` に保存する。縦タブの幅は引き続き左右別の `LeftSideTabWidth` と `RightSideTabWidth` を使う。

<a name="properties"></a>

## WPF のプロパティ一覧

表の既定値は WPF の WindowSettings 初期化時の値。すべてのプロパティは省略可能。null は nullable と明記した項目のみを新規出力する。タブ配列の並び・グループ ID については [セッション](session-schema.md) を参照。

|キー|型と既定値|Rust 側の意味|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|復元位置。非数は文字列|
|State|整数 0|0 通常、2 最大化。最小化を通常に戻す|
|SettingsWindowPlacement|object? null|設定ダイアログの位置は各実装で管理、WPF 値は保持|
|ShowWindowBorder|bool true|複数ウィンドウの枠|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|色名、主色、バー、補助色。プリセットと個別指定の RGB 値に対応|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] 空|タブ順|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] 空|ロック|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] 空|所属グループ|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] 空|グループ順|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|選択中のタブ|
|IsSplitPaneEnabled|bool false|左右分割|
|LeftSideTabWidth, RightSideTabWidth|double 180|縦タブ幅|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|縦タブのスクロール|
|DisplayDensity|string Standard|Compact, Standard, Comfortable。旧整数 0,1,2 も読み込み|
|SideTabInsertionPosition|int 0|末尾 0、選択直後 1|
|FolderSortMode|int 0|常にフォルダー優先 0、Explorer 順 1|
|TabDisplayMode|int 0|上 0、横の縦タブ 1|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|罫線|
|KeepRunningInBackground|bool false|[WPF 専用の高速再起動](resident-process.md)。Rust は設定にも保存差分にも取り込まず、true・false・キーの欠落をそのまま保持|
|IsTouchpadHistorySwipeEnabled|bool false|スワイプ|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|常時 0、多数時 1、停止 2。閾値は 2～100|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|パスと不透明度。Rust は 0.125 などの小数値も保持|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|両軸とも Start（上・左）、Center（中央）、End（下・右）。右下は両方 End。旧 Rust 版の Top/Bottom、Left/Right も読み込み可能|
|LanguageCode|string ja-JP|言語コード。未知の値は変更時以外保持|
|ContextMenuType|int 2|WPF 固有。UseFastExplorerContextMenu は JsonIgnore|
|ContextMenuFavorites|string[] 空|対応する BuiltIn 識別子、未対応の識別子は保持|
|ShowLegacyContextMenu|bool true|従来メニューの表示|
|DateFormat|int 0|App 0、System 1、Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|WPF の件数設定を利用|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] 空|履歴と旧形式のパス|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|ホームの各セクション|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|コマンドバーと選択範囲|
|DetailsColumns|object[] 空|Id:string, Width:double, DisplayIndex:int, IsVisible:bool。共通列は Name, Size, Extension, LastModified, CloudStatus, TagsText。FullPath はタグ一覧、OriginalPath と DeletedDate はごみ箱で使用。作成日時は Rust 専用|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|ナビゲーションの開閉|

通常のウィンドウ設定に圧縮形式、拡張子非表示、隠しファイル、Windows サインイン登録を表す独立したキーはない。未定義のキーは作らない。WPF の列幅は場所別 DB と DetailsColumns の二層。Rust は場所別の列幅、共通 JSON の DetailsColumns.Width、列の既定幅の順に適用する。

状態列は OneDrive 内でのみ表示する。新規設定、列のリセット、旧5列形式、CloudStatus の位置がない WPF 設定では名前の直後に置く。明示された DisplayIndex と Rust の7列形式の保存順は、以前の既定順と一致していても尊重する。共有設定に明示がある場合はそちらを優先する。columns-v1.txt の列幅の並びは表示順と独立した固定順で、変更しない。

<a name="save"></a>

## 保存プロトコル

1. 対象ファイル単位で `Local\FastExplorer.SettingsWrite.` に、絶対パスを .NET の Path.GetFullPath と ToUpperInvariant 相当にして UTF-8 化したバイト列の SHA-256 を大文字16進64桁で連結する。名前に拡張子も含む。短縮パスは既存の親まで長い名前に展開する。シンボリックリンクの解決は行わない。
2. 所有権取得の上限は 2 秒。放棄された Mutex は取得成功とし、[Windows の待機結果](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject)に従い最新ファイルを必ず再読込する。取得したスレッドで finally または Drop により解放する。Rust は設定スレッド、WPF アプリはスナップショットを作って順序付きのバックグラウンドキューで保存する。WPF アプリ外からサービスを利用する場合は同期で保存する。終了時は残りを待つ。
3. 変更した項目だけを最新 JSON に反映する。ネストした項目は現在のノードを土台にし、グループや列は Id で対応させる。同一の設定への変更は最後に保存した側を採用する。履歴は Path ごとに AccessCount の増分と LastAccessedUtcTicks の最大値を反映する。Rust のフォルダー訪問はロック内で直接加算する。
4. 同じディレクトリの一意な一時ファイルに書いてフラッシュし、WPF は新規なら Move、既存なら Replace、Rust は Windows の rename により置換する。共有違反とロック違反だけを 10、30、60 ms 後に再試行する。残存 tmp を本体として読まない。
5. JSON が壊れている場合は Rust から上書きしない。WPF の破損退避はロック内で再検証して .bak に保存する。退避できなければ原本の保存を拒否する。不明な型や同じキーの重複、非 Unicode のパスを含む場合は自動修復せず調査する。

<a name="favorites"></a>

## お気に入り

`favorites.json` は配列で、Id は GUID 文字列、Name, Path は文字列、NameResourceKey は任意文字列、IsPinned は bool（省略時 true）。同じ名前付き Mutex の規則をファイル別に適用する。Rust は操作した絶対パスのレコードだけを更新・削除する。WPF は保存時点の Id とパスで更新を対応させる。シェル仮想項目やローカライズキーは Rust からすべて編集できるわけではない。
