# Session storage

<p align="center">
  <a href="session-schema.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="session-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="session-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="session-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="session-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="session-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="session-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

[Troubleshooting after copying files](#restore) · [Creating a reproducer without real data](#sample) · [Virtual path compatibility](#virtual-paths)

`window_settings.json` is authoritative for normal launches. Each window uses the state read at launch as its save baseline. Changes to shared settings are separate from the record of the last closed window. WPF’s StoreRestartSession for Store updates and Rust’s cross-window transfer data are managed separately.

| View | Array prefix | Selection key |
|---|---|---|
| Single | None | SelectedTabIndex |
| Left pane | LeftPane | SelectedLeftPaneTabIndex |
| Right pane | RightPane | SelectedRightPaneTabIndex |

Append TabPaths, TabLocks, TabGroupIds and TabGroups to each prefix. TabPaths[i] is empty for Home and normally an absolute path otherwise. TabLocks[i] defaults to false and TabGroupIds[i] is null for ungrouped tabs. Selection is zero-based. TabGroups entries contain Id, Header, Color (for example `#FF1E90FF`) and IsExpanded. The string Id maps to a numeric Rust ID. Existing groups inherit IDs and extra properties from matching records. Explicitly closed tabs are omitted from the new parallel arrays.

- IsSplitPaneEnabled selects the arrays. Single-pane view preserves the inactive right pane. Never insert one pane’s data into another window’s session.
- If the session on disk changed since loading, the earlier save takes precedence. The last window closed may lose its session changes. Shared settings can still be updated. The session does not capture all windows together.
- Skip only tabs with unsupported locations. Match selection, locks and groups by original array index. Tabs with missing groups appear ungrouped.
- In split view, try the regular TabPaths if the left tabs cannot be restored. An empty right pane shows Home. Both panes share TabDisplayMode. A restore issue triggers a warning at the bottom of the window and stops session saving on exit. While the issue persists, tab changes made during that run will not carry over.
- Rust finishes saving and exits when the window closes, regardless of WPF standby settings. WPF avoids writing an old session on a first hidden launch or when it exits while hidden following a [signal from Rust](resident-process.en.md).
- System DPI converts WPF logical coordinates to and from Rust physical pixels for position and size. Moving between displays of different DPI combined with disconnecting monitors needs more testing.
- The standard WPF session excludes the active pane, split ratio, per-tab sorting, zoom, filter, preview and list scroll offsets. Rust retains a local session and reuses its view state when both tab index and path match. Selected rows and navigation history are not shared.

Rust checks tabs and window placement separately and saves parts that do not conflict. It preserves changes saved by another window and reports detected conflicts before exit. Remaining limitations include possible ID reuse when a group is immediately recreated at the same array position, WPF-specific display colors and manual repair of malformed arrays.

<a name="restore"></a>

## Troubleshooting after copying files

1. Keep the originals and copy only `window_settings.json` and `favorites.json` to an empty test directory. In a new PowerShell session, set the absolute destination, for example `$env:FAST_EXPLORER_SETTINGS_DIR = 'C:\Test\Profile'`. Run the fixed executable from that shell without arguments. Keep it separate from your regular profile. Close this shell after the test.
2. Click the warning icon at the bottom. The first inconsistency might read `LeftPaneTabGroupIds[2]`. This zero-based index identifies the third tab on the left. For syntax errors check the line and column. For encoding issues check the BOM. The two files load independently. UTF-8 works with or without a BOM. UTF-16 LE and BE both require a BOM. Updates use UTF-8.
3. Start with just the app version, filename, warning field and reason and the tab count on each side. If the test machine cannot reproduce the issue, make synthetic data as described below. Share it only after it produces the same warning.

<a name="sample"></a>

### Creating a reproducer without real data

Create a new file. Avoid bulk replacement in the original or sharing complete logs.

- Reproduce only the arrays and selections above, IsSplitPaneEnabled and TabDisplayMode. Preserve key case, array lengths and order, nulls, empty strings, omissions and the distinction between numbers and strings. Match encoding and BOM too.
- Substitute test paths such as `"C:\\Test\\Folder01"`, tags such as `"tag:sample"`, unsupported virtual paths such as `"unknown:sample"` and group names like `Group1`. Replace identical IDs consistently, preserving duplicates and missing references.
- For favorites, put a synthetic array such as `[{"Path":"C:\\Test\\Folder01","Name":"Sample","IsPinned":true}]` in another file. Add DetailsColumns, Theme and other fields individually only if needed. Do not share company paths, usernames, hostnames, history, URLs, commands, background images or databases.

<a name="virtual-paths"></a>

## Virtual path compatibility

Checked against WPF `8bee3ae` for saving, restoration, network detection and tag searches. Single, left and right tabs use the same rules.

| JSON value | Standard Rust behavior |
|---|---|
| `""`, `null` | Home. Saved as an empty string. |
| `"shell:RecycleBinFolder"` | Recycle Bin |
| `"shell:NetworkPlacesFolder"` | Network |
| `"\\\\server"`, `"//server"` | Shares at the server root. Paths within shares are standard UNC paths. |
| `"tag:品質"`, `"Tag:Work/Plans"` | Tag search. Restores even if no tags are registered. |
| Other `shell:` values, unknown schemes and tag keys containing only whitespace or any control character | Unsupported or invalid. Warns and blocks session overwrite. |

The identifier in `data.db` is `tag_keys.key`. Renaming a tag leaves the key unchanged. Matching ignores case and assignments come from shared tags with `owner IS NULL`. Tag keys bypass the `%` expansion, separator replacement and trailing character removal used for file paths. JSON retains the exact original key and prefix.

Registered tags use their display name. Renaming `tag:qa_2026` to “Process review” still saves `tag:qa_2026`. In the standard app, middle-click a sidebar tag to open its key in a new tab.

Copying `window_settings.json` alone does not migrate assignments. Missing databases, tags or assignments leave the tab open with an empty list. Hiding missing files from the list does not remove their database assignments.
