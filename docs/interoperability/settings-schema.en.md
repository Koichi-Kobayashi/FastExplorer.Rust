# Settings and favorites

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

[Locating the files](#locations) · [Sharing and one-time migration](#migration) · [Format and loading](#format) · [WPF properties](#properties) · [Save protocol](#save) · [Favorites](#favorites)

<a name="locations"></a>

## Locating the files

| Launch method | Location of window_settings.json and favorites.json |
|---|---|
| Local WPF build or unpackaged Rust build | Normally %LOCALAPPDATA%\FastExplorer |
| Microsoft Store version of WPF | Same logical path. The physical files may reside in the usual location or in %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer |
| Rust with FAST_EXPLORER_SETTINGS_DIR set | The specified absolute path. This also redirects Rust’s own text files and databases. |

On Windows 11, MSIX virtualization can create new files in package-private storage. Reads prefer that storage and fall back to the usual location for missing files. Updating a file in place may give different results from replacing it with a temporary file. Verify the actual location of **each file** independently of installation order. See [Microsoft’s virtualization specification](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization).

Settings are shared when both apps open the same physical file. Rust does not search package-private storage on normal startup. If JSON files exist in both places, it neither picks the newest nor merges them automatically. There is no command-line option for the settings directory. A folder argument opens that location. To test restoration, start a new process without arguments.

<a name="migration"></a>

### Sharing and one-time migration

- **Sharing.** The physical file and the path used for locking must match. Compatible builds use a named mutex per file. A package’s logical path and the externally specified redirected location produce different lock names. Older releases may lack shared locking and differential saves. Avoid simultaneous writes. Exit one version completely, including any WPF or legacy Rust instance in the notification area, before switching. Changes may take time to appear in an already open window.
- **One-time migration.** Exit both apps and back up source and destination. Compare the package-private and normal locations file by file. Copy the chosen JSON files into a separate empty directory, preserve any Rust-specific auxiliary settings you need and set the variable for the launched process only. Pointing at the Store originals directly lets Rust write back to them on exit. Leave user-wide environment variables unchanged. StoreProfile is just an example directory name with no special handling.
- Verify split state, tab order, selection, locks and group IDs in both panes together. Check favorites and history separately. Keep the backups until you have verified normal exit and restart. JSON migration excludes the tag and per-folder width databases.

Future MSIX bundling needs read and write tests for both apps with the same package ID and virtualization settings, checking actual file locations before and after updates. If storage changes, look for migration sources only when the user opts in. If both contain data, summarize them and let the user choose. Validate separately before switching and allow rollback on failure.

<a name="format"></a>

## Format and loading

The default shared directory is `%LOCALAPPDATA%\FastExplorer`. For testing, give both processes the same absolute path in `FAST_EXPLORER_SETTINGS_DIR`. Relative paths are rejected. WPF’s existing `window_settings.json` contains a UTF-8 JSON object with case-sensitive keys. No version field is added. The reader accepts a BOM, comments and trailing commas. Date display formats use enum values. History uses UTC ticks. Paths are JSON-escaped Windows strings. The app never scans WPF system settings or user files to fill gaps.

Rust keeps the preferences-v1, library-v1, columns-v1 and session-v1 txt files in `%LOCALAPPDATA%\FastExplorer.Rust` as local auxiliary data. Explicit shared settings take priority. Unsupported fields and future enum values keep their original JSON nodes on save. Comparing the UI state as loaded with the edited state distinguishes unknown values from defaults. Whitespace, property order and comments may change. Duplicate JSON keys are unsupported.

`IsNavigationPaneOpen` shares whether the sidebar is open. WPF fixes the expanded width at `OpenPaneLength="250"`, so Rust stores just that width in `preferences-v1.txt` under `sidebar_width`. Vertical tabs continue to use `LeftSideTabWidth` and `RightSideTabWidth` for the two panes.

<a name="properties"></a>

## WPF properties

Defaults come from WPF WindowSettings initialization. Every property is optional. Only explicitly nullable properties are written with a new null value. See [Sessions](session-schema.en.md) for tab array order and group IDs.

| Key | Type and default | Meaning in Rust |
|---|---|---|
| Width, Height, Left, Top | double 1100, 650, "NaN", "NaN" | Restored position and size. NaN uses a string. |
| State | int 0 | 0 normal, 2 maximized. Restore minimized windows to normal. |
| SettingsWindowPlacement | object? null | Each app manages its own Settings dialog placement. Retains the WPF value. |
| ShowWindowBorder | bool true | Border for multiple windows |
| Theme | string System | System, Light, Dark |
| ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode | string? null | Color name, primary color, bar and accent. Supports presets and individual RGB values. |
| TabPaths, LeftPaneTabPaths, RightPaneTabPaths | string[] empty | Tab order |
| TabLocks, LeftPaneTabLocks, RightPaneTabLocks | bool[] empty | Tab locks |
| TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds | (string/null)[] empty | Group membership |
| TabGroups, LeftPaneTabGroups, RightPaneTabGroups | object[] empty | Group order |
| SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex | int 0 | Selected tab |
| IsSplitPaneEnabled | bool false | Side-by-side panes |
| LeftSideTabWidth, RightSideTabWidth | double 180 | Vertical tab widths |
| LeftSideTabVerticalOffset, RightSideTabVerticalOffset | double 0 | Vertical tab scroll positions |
| DisplayDensity | string Standard | Compact, Standard, Comfortable. Also reads legacy integers 0, 1, 2. |
| SideTabInsertionPosition | int 0 | 0 at the end, 1 after the selection |
| FolderSortMode | int 0 | 0 always folders first, 1 Explorer order |
| TabDisplayMode | int 0 | 0 top tabs, 1 vertical tabs at the side |
| ShowHorizontalGridLines, ShowVerticalGridLines | bool false | Grid lines |
| KeepRunningInBackground | bool false | [WPF-only fast restart](resident-process.en.md). Rust excludes this key from its settings and save deltas. It preserves true, false or an absent key. |
| IsTouchpadHistorySwipeEnabled | bool false | Swipe gestures |
| BackgroundTabRefreshMode, BackgroundTabRefreshThreshold | int 1, 5 | 0 always refresh, 1 pause at threshold, 2 always pause. Threshold from 2 to 100. |
| BackgroundImagePath, BackgroundImageOpacity | string? null, double 1 | Path and opacity. Rust preserves fractional opacity such as 0.125. |
| BackgroundImageStretch | string FitToWindow | FitToWindow, Fill, None, HalfSize, Tile |
| BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment | string Center | Both axes use Start (top or left), Center or End (bottom or right). End on both means bottom right. Also reads legacy Rust Top/Bottom and Left/Right. |
| LanguageCode | string ja-JP | Language code. Preserves unknown values until edited. |
| ContextMenuType | int 2 | WPF only. UseFastExplorerContextMenu has JsonIgnore. |
| ContextMenuFavorites | string[] empty | Supported BuiltIn identifiers. Preserves unsupported IDs. |
| ShowLegacyContextMenu | bool true | Show classic menu |
| DateFormat | int 0 | App 0, System 1, Universal 2 |
| QuickAccessRecentFoldersMaxCount | int 10 | Uses the count configured in WPF |
| QuickAccessFolderUsages, QuickAccessRecentFolderPaths | object[], string[] empty | History and legacy paths |
| IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled | bool true | Sections on Home |
| IsCommandBarVisible, IsRowSelectionFirstColumnOnly | bool false | Command bar and selection area |
| DetailsColumns | object[] empty | Id:string, Width:double, DisplayIndex:int, IsVisible:bool. Shared columns are Name, Size, Extension, LastModified, CloudStatus and TagsText. FullPath is for tag views, OriginalPath and DeletedDate for the Recycle Bin. Creation time is specific to Rust. |
| IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled | bool true, false | Navigation pane visibility and toggle |

Standard window settings have no dedicated keys for archive format, hidden extensions, hidden files or Windows sign-in registration. Do not invent keys. WPF stores widths in a per-folder database and DetailsColumns. Rust prefers the per-folder width, then the shared DetailsColumns.Width and finally the column default.

Status appears only inside OneDrive. It follows Name for new settings, column resets, the old five-column format and WPF settings without a CloudStatus position. Explicit DisplayIndex values and the saved Rust seven-column order are respected even when they match an old default. Explicit shared settings take priority. The fixed width order in columns-v1.txt is independent of display order and must stay unchanged.

<a name="save"></a>

## Save protocol

1. For each file, append to `Local\FastExplorer.SettingsWrite.` the 64 uppercase hex digits of the SHA-256 of the UTF-8 path normalized like .NET Path.GetFullPath and ToUpperInvariant. Include the extension. Expand short names through the last existing parent. Do not resolve symbolic links.
2. Wait up to 2 seconds for ownership. An abandoned mutex counts as acquired. Always reread the latest file following the [Windows wait result rules](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject). Release on the acquiring thread via finally or Drop. Rust uses its settings thread. The WPF app snapshots state and saves through an ordered background queue. Outside the WPF app the service saves synchronously. Shutdown waits for pending work.
3. Apply only changed fields to the latest JSON. Base nested edits on the current node. Match groups and columns by Id. The last save wins for concurrent edits to the same setting. For history, add the AccessCount delta for each Path and use the maximum LastAccessedUtcTicks. Rust increments folder visits directly under the lock.
4. Write to a unique temporary file in the same directory and flush it. WPF uses Move for new files and Replace for existing ones. Rust uses Windows rename. Retry only sharing and lock violations after 10, 30 and 60 ms. Never load a leftover tmp as the main file.
5. Rust never overwrites malformed JSON. WPF rechecks corruption under lock and backs up to .bak. If that fails it refuses to write the original. Investigate unknown types, duplicate keys and non-Unicode paths without automatic repair.

<a name="favorites"></a>

## Favorites

`favorites.json` is an array. Id is a GUID string, Name and Path are strings, NameResourceKey is an optional string and IsPinned is a boolean defaulting to true. The same named mutex rules apply separately to each file. Rust updates or removes only records for the absolute path acted on. WPF matches updates by Id and path at save time. Rust cannot edit every virtual Shell item or localization key.
