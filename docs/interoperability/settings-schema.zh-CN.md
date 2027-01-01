# 设置和收藏夹

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

[要打开的文件](#locations) · [共享与一次性迁移](#migration) · [格式和读取](#format) · [WPF 属性列表](#properties) · [保存协议](#save) · [收藏夹](#favorites)

<a name="locations"></a>

## 要打开的文件

|启动方式|window_settings.json 和 favorites.json 的保存位置|
|---|---|
|本地运行的 WPF 版、未打包的 Rust 版|通常为 %LOCALAPPDATA%\FastExplorer|
|Microsoft Store 版 WPF|逻辑路径相同。实际文件可能位于常规位置或 %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer|
|为 Rust 版指定环境变量 FAST_EXPLORER_SETTINGS_DIR|指定的绝对路径。Rust 版专用的 txt 和数据库的读取位置也会随之改变|

在 Windows 11 上，MSIX 虚拟化可能将新文件创建在包专用区域。读取时优先使用专用区域，找不到的文件才从常规位置读取。直接更新已有文件与先创建临时文件再替换，结果可能不同。请**逐个文件**确认实际位置，避免仅凭安装顺序判断。另请参阅 [Microsoft 虚拟化规范](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization)。

两版打开同一个物理文件时可以共享设置。正常启动的 Rust 版不会搜索包专用区域。即使两处都有 JSON，也不会按更新时间选择或自动合并。没有用于更改设置保存位置的命令行参数。若传入文件夹作为启动参数，程序会打开该位置，因此验证会话时应不带参数重新启动。

<a name="migration"></a>

### 共享与一次性迁移

- 要**共享**设置，实际文件和用于互斥控制的路径都应一致。已适配互操作的两种实现按文件使用命名互斥体（Mutex）。包内的逻辑路径与从外部指定的重定向目标会产生不同的锁名称。已发布的旧版在保存时也未必参与共用互斥和差异保存。为避免同时写入，切换版本前请先退出另一版，包括在托盘中待机的 WPF 版或旧 Rust 版。已打开的界面中的更改不保证立即反映到另一版。
- 要进行**一次性迁移**，请先退出两个版本并备份源和目标。逐个核对专用区域和常规位置的文件，将选中的 JSON 的副本放入另一个空目录。保留必要的 Rust 专用辅助设置，仅为要启动的进程指定环境变量。如果直接指向 Store 版原件，Rust 版退出时会写回原件。不要更改用户级环境变量。StoreProfile 仅是用户可指定的示例名称，不做特殊处理。
- 验证会话时，一并检查是否分栏，以及左右两侧的标签页顺序、选择状态、锁定状态和组 ID。收藏夹和历史记录要分别核对。确认能够正常退出和重新启动后再处理备份。JSON 迁移不包含标签和各位置列宽的数据库。

将来以 MSIX 一起打包时，需在相同的包 ID 和虚拟化设置下验证两版的读写以及更新前后的实际文件。如需更改保存位置，仅在用户选择迁移后查找候选位置。若两处都有数据，则显示概要供用户选择。在单独区域验证后再切换，并确保失败时可以还原。

<a name="format"></a>

## 格式和读取

默认共享位置为 `%LOCALAPPDATA%\FastExplorer`。验证时，将两个进程的 `FAST_EXPLORER_SETTINGS_DIR` 设为相同的绝对路径。拒绝相对路径。现有 WPF 版的 `window_settings.json` 为 UTF-8 编码的对象，键区分大小写。不添加版本号。读取时允许 BOM、注释和尾随逗号。日期时间的显示格式为枚举值，历史记录的时间使用 UTC ticks。路径是经过 JSON 转义的 Windows 字符串。不会扫描 WPF 版现有的系统设置或用户的实际文件来补全数据。

Rust 版将 `%LOCALAPPDATA%\FastExplorer.Rust` 中的 preferences-v1、library-v1、columns-v1、session-v1 这几个 txt 文件保留为本地辅助数据。共享设置中明确指定的项目优先。对于现有但不支持的项目和未来的枚举值，重新保存时原样保留其节点。为区分未知值和 UI 默认值，差异取自加载时与编辑后的 UI 表示。空白、属性顺序和注释不保证保留。不支持含重复键的 JSON。

侧边菜单的开关状态通过 `IsNavigationPaneOpen` 共享。WPF 版的展开宽度固定为 `OpenPaneLength="250"`，Rust 版仅将展开宽度保存在 `preferences-v1.txt` 的 `sidebar_width` 中。垂直标签页的宽度仍按左右两侧分别使用 `LeftSideTabWidth` 和 `RightSideTabWidth`。

<a name="properties"></a>

## WPF 属性列表

表中的默认值取自 WPF 初始化 WindowSettings 时的值。所有属性均可省略。仅为明确标注可为 null 的属性新写入 null。标签页数组顺序和组 ID 见[会话](session-schema.zh-CN.md)。

|键|类型和默认值|在 Rust 版中的含义|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|恢复时的位置。非数值用字符串表示|
|State|整数 0|0 为正常，2 为最大化。最小化时恢复为正常|
|SettingsWindowPlacement|object? null|各版分别管理设置对话框的位置，保留 WPF 值|
|ShowWindowBorder|bool true|多窗口边框|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|颜色名称、主色、栏颜色和强调色。支持预设配色和单独指定的 RGB 值|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] 空数组|标签页顺序|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] 空数组|锁定状态|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] 空数组|所属组|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] 空数组|组顺序|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|选中的标签页|
|IsSplitPaneEnabled|bool false|左右分栏|
|LeftSideTabWidth, RightSideTabWidth|double 180|垂直标签页宽度|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|垂直标签页滚动位置|
|DisplayDensity|string Standard|Compact, Standard, Comfortable。也读取旧版整数 0,1,2|
|SideTabInsertionPosition|int 0|0 为末尾，1 为紧跟选中的标签页之后|
|FolderSortMode|int 0|0 为始终优先显示文件夹，1 为资源管理器顺序|
|TabDisplayMode|int 0|0 为顶部，1 为侧边垂直标签页|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|网格线|
|KeepRunningInBackground|bool false|[WPF 版专用的快速重启](resident-process.zh-CN.md)。Rust 版不会将其纳入设置或保存差异，原样保留 true、false 或键缺失的状态|
|IsTouchpadHistorySwipeEnabled|bool false|滑动手势|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|0 为始终，1 为标签页较多时，2 为停止。阈值为 2～100|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|路径和不透明度。Rust 版保留小数形式的不透明度，例如 0.125|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|两个方向均使用 Start（上、左）、Center（居中）、End（下、右）。右下角时两者均为 End。也可读取旧 Rust 版的 Top/Bottom 和 Left/Right|
|LanguageCode|string ja-JP|语言代码。未修改时保留未知值|
|ContextMenuType|int 2|WPF 版专用。UseFastExplorerContextMenu 标记为 JsonIgnore|
|ContextMenuFavorites|string[] 空数组|支持的 BuiltIn 标识符。保留不支持的标识符|
|ShowLegacyContextMenu|bool true|是否显示传统菜单|
|DateFormat|int 0|App 0、System 1、Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|使用 WPF 版的数量设置|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] 空数组|历史记录和旧格式路径|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|主页中的各个区域|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|命令栏和选择范围|
|DetailsColumns|object[] 空数组|Id:string, Width:double, DisplayIndex:int, IsVisible:bool。共用列为 Name, Size, Extension, LastModified, CloudStatus, TagsText。FullPath 用于标签视图，OriginalPath 和 DeletedDate 用于回收站视图。创建时间仅用于 Rust 版|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|导航窗格的开关状态|

常规窗口设置中没有单独的键表示压缩格式、隐藏扩展名、隐藏文件或注册 Windows 登录时启动。不要创建未定义的键。WPF 版通过各位置的数据库和 DetailsColumns 分两层管理列宽。Rust 版优先使用数据库中的文件夹专属列宽，其次是共享设置中的 DetailsColumns.Width，最后是该列的默认值。

状态列仅在 OneDrive 中显示。新建设置、重置列、旧版 5 列格式或未指定 CloudStatus 位置的 WPF 设置中，状态列紧跟名称列。明确指定的 DisplayIndex 和 Rust 版 7 列格式中保存的顺序即使与以前的默认顺序相同，也会保留。共享设置中有明确指定时优先使用。columns-v1.txt 中的列宽按独立于显示顺序的固定顺序排列，不得更改。

<a name="save"></a>

## 保存协议

1. 对每个目标文件，按相当于 .NET Path.GetFullPath 和 ToUpperInvariant 的方式处理绝对路径，对其 UTF-8 字节序列计算 SHA-256，将结果以 64 位大写十六进制附加到 `Local\FastExplorer.SettingsWrite.` 后。文件名包含扩展名。短路径展开为长名称，直至已存在的父目录。不解析符号链接。
2. 获取所有权最多等待 2 秒。取得已被放弃的 Mutex 视为成功，按 [Windows 等待结果](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject)的规定，务必重新读取最新文件。在取得锁的线程中通过 finally 或 Drop 释放。Rust 版由设置线程保存，WPF 应用创建快照后通过有序后台队列保存。从 WPF 应用外调用服务时同步保存。退出时等待剩余任务完成。
3. 只将已更改的项目应用到最新 JSON。嵌套项以当前节点为基础，组和列按 Id 匹配。同一设置有多次更改时，采用最后保存的值。历史记录按 Path 应用 AccessCount 的增量和 LastAccessedUtcTicks 的最大值。Rust 版在持锁期间直接增加文件夹访问次数。
4. 写入同一目录中名称唯一的临时文件并刷新缓冲区。WPF 版对新文件使用 Move，对已有文件使用 Replace，Rust 版用 Windows 的 rename 替换。只有发生共享冲突或锁冲突时才分别在 10、30、60 ms 后重试。不会将残留的 tmp 作为正式文件读取。
5. JSON 损坏时 Rust 版不会覆盖。WPF 版在持锁期间再次确认是否损坏，然后备份为 .bak。若无法备份，则拒绝写入原文件。遇到未知类型、重复键或非 Unicode 路径，应先调查，不自动修复。

<a name="favorites"></a>

## 收藏夹

`favorites.json` 是数组。Id 为 GUID 字符串，Name 和 Path 为字符串，NameResourceKey 为可选字符串，IsPinned 为 bool（省略时为 true）。每个文件分别应用相同的命名 Mutex 规则。Rust 版仅更新或删除操作涉及的绝对路径所对应的记录。WPF 版按保存时的 Id 和路径匹配更新。部分 Shell 虚拟项目和本地化键无法在 Rust 版中编辑。
