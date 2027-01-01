# Architecture

<p align="center">
  <a href="architecture.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="architecture.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="architecture.es.md">Español</a> &nbsp;·&nbsp;
  <a href="architecture.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="architecture.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="architecture.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="architecture.hi.md">हिन्दी</a>
</p>

[README](../README.en.md) · [Shared data format](interoperability/README.en.md) · [Notes on the earlier Windows Reactor version](reactor-limitations.en.md) · [Benchmarks](performance.en.md) · [WPF porting progress](feature-matrix.en.md)

[Columns in Details view](#columns) · [Home and tabs](#home-tabs) · [Watching displayed folders](#watcher) · [Split panes and transfers between windows](#panes) · [Version and changelog](#version) · [Undo and redo](#undo) · [Restoring closed tabs](#closed-tabs) · [Creating and renaming items](#new-rename) · [Roadmap](#roadmap)

Fast Explorer uses [eframe 0.38.1](https://docs.rs/eframe/0.38.1/eframe/) and egui for windows and rendering. `view::title` draws one title bar per window. Windows receives the move and resize regions via `WM_NCHITTEST`. egui handles the buttons and command input. We chose this stack so the same code can determine visible rows and position the inline name editor. Startup time and memory use need to be measured again.

1. In `desktop.rs`, `Desktop` implements `eframe::App`. The `raw_input_hook` method routes keystrokes to text editing or list actions.
2. `Desktop::ui` collects completed work, draws the screen with `view::Screen::draw` and receives actions as `Message` values.
3. `app::Explorer::update` updates the UI state. Tab IDs and history are independent of the layout.
4. `worker::Workers` runs jobs on four threads. The queue holds up to 64 jobs. If it fills up, the app reports failure without blocking the UI. Results trigger a repaint request.

- **Loading folders.** Each tab owns its history, sort settings, load generation and cancellation handle. Workers enumerate and sort, returning one result per request. Successful navigation updates history. Results for closed tabs or outdated generations are discarded. Cancellation waits for any filesystem API call already in progress.
- **File list.** `Arc` shares the entries and sort order. Only the range returned by [ScrollArea::show_rows](https://docs.rs/egui/0.38.1/egui/containers/scroll_area/struct.ScrollArea.html#method.show_rows) is drawn. Rows default to 24 points. Each tab keeps its font size and scroll position. Zooming scales the scroll offset by the ratio of row heights. File identity uses `PathBuf` or `OsString`. Names converted for display are never used to identify files.
- **Status bar.** A worker computes totals for filtered items. Ctrl+A reuses those totals. Selecting or deselecting individual items adjusts only their contributions. A separate file count distinguishes empty files from a selection containing only folders.
- **Filtering.** `ListOrder` holds the full sort order and the row indices to show. When only the input changes, a worker matches UTF-16 names against the filter using the existing order. Search and sorting share a generation counter for discarding stale results. File actions are limited to items visible when selected.
- **Prefix search.** [TypeAhead](../src/type_ahead.rs) keeps the characters typed, their timing and the last match position. The worker shares the current list and display order and compares UTF-16 name prefixes. Normally it stops at the first match without building a candidate list. The input generation, tab ID and display order revision must still match. Scrolling uses the returned position so the UI can skip a second lookup. `unicode-segmentation` determines how much Backspace removes.
- **Icons by type.** Requests for rows being drawn are grouped by folder type or extension and deduplicated. Workers use `SHGetFileInfoW` and Windows Imaging Component. The cache holds up to 128 types including pending requests.
- **Per-item icons and overlays.** Once the visible range has been stable for 110 ms, `overlay::Cache` sends paths to a child process in batches of up to 24. Its STA gets the composite Shell image and consults registered `IShellIconOverlayIdentifier` handlers when needed. Each item has its own state, independent of its extension. Scrolling or navigating cancels obsolete queries row by row and discards stale results. A timeout leaves the standard icon in place.
- **Cloud status images.** The UIStatus property store supplies the order, count and types of states for validation. [PSGetImageReferenceForValue](https://learn.microsoft.com/en-us/windows/win32/api/propsys/nf-propsys-psgetimagereferenceforvalue) supplies the sync icon reference. Only DLL, EXE and ICO files on local fixed drives go to [SHDefExtractIconW](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdefextracticonw). The handle is released after conversion to PNG. The child process caches up to 128 image references for at most 60 seconds.
- **Rendering the Status column.** The child sends one image per sync state, ignoring the sharing flag. Both standalone and badged icons use the same 32×32 pixel image in a 16×16 point box by default. Once all additional badges are available, up to 32 are composited in the specified order in the background. Narrow columns fall back to the cached standalone image. Windows supplies the same image for active sync and pending uploads, downloads and syncs, so arrows and a clock distinguish these states.
- **Finding PCs and shares.** Opening Network or a server root starts one `--network-worker` process per search. The dedicated child exits after 45 seconds even if Windows Shell enumeration never returns. The parent accepts two concurrent requests and never reuses expired ones. It sends the destination over standard input and checks each returned path against the expected PC or a direct share. Regular UNC folder enumeration bypasses this channel.
- **Cut items.** On each draw, `app/cut.rs` checks the Windows clipboard sequence number. Only changes to file data trigger a worker check for a move request. Both panes share the cut set. Only name and icon opacity change for visible rows. Hidden attributes come from enumeration. Displaying the cut state never opens the source files or writes back to the clipboard.
- **Windows Shell.** Known folders use `SHGetKnownFolderPath` and drive letters use `GetLogicalDrives`. Files launch with `ShellExecuteW`. Copy, move and recycle use `IFileOperation`. Completion notifications supply the actual names of created items for selection when the destination refreshes. Renaming with `MoveFileExW` forbids overwrites and classifies errors. For outbound drags a worker prepares the identifiers. The UI thread calls [SHDoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdodragdrop) only while the button is held. For incoming drops `src/file_drop/ole.rs` registers `IDropTarget` on the main window. A worker receives the operation only if a fresh hit test on release matches the displayed destination. Unicode `CF_HDROP` holds up to 64 MiB of filenames. Within the operations allowed by the sender, priority goes to Ctrl and Shift, then the preferred operation and finally the drive. Following [Windows optimized move conventions](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#handling-optimized-move-operations), moves set both `Performed DropEffect` and the return value to `DROPEFFECT_NONE` to prevent a second deletion by the sender. The receiving app displays the result. Clipboard support reads and writes `CF_HDROP` and `Preferred DropEffect`. Copy path uses `CF_UNICODETEXT`. COM objects and Shell icon handles are released on the worker that obtained them.
- **Failures.** The list retains the last successfully opened folder and the status bar displays the error. Interrupted Shell actions still trigger a refresh to show any changes already made.

<a name="columns"></a>

## Columns in Details view

`src/columns.rs` manages visibility, order and per-location widths. Name stays first, and hidden columns retain their positions. Dragging previews a change and releasing the button commits it. Headers and rows derive their positions from the same widths. One `ScrollArea` handles both axes. Creation times come from enumeration. Only rows being displayed need conversion to local time.

A dedicated `settings::Store` thread serializes settings reads and writes. Each save locks the relevant file and replaces it using a temporary file. Column settings, favorites and history are reread before applying changes. Close, × and Alt+F4 save display settings across all pages. Esc or clicking outside discards unsaved changes. Windows launched without arguments save their sessions on close. For tests, set `FAST_EXPLORER_SETTINGS_DIR` to the absolute path of a dedicated folder.

**Rust-only width records** (`columns-v1.txt`)

The app keeps widths for the last 10,000 locations manually resized. It normalizes separators and letter case, then matches folders by `DefaultHasher` value without recording the path itself. Hash collisions and Rust standard library changes could affect width matching, so file operations never use this value.

The [column width database shared with WPF](interoperability/sqlite-schema.en.md), `folder_column_widths.db`, stores normalized folder paths.

<a name="home-tabs"></a>

## Home and tabs

- `navigation::History` represents Home as an empty path. The `current()` method used for file actions returns `None` on Home to prevent accidental changes in the working directory.
- A worker fetches recent files from app history and Windows Quick access only while Home is visible. Leaving Home advances the generation so stale responses are ignored.
- `tab_history::TabHistory` tracks the selection order by tab ID. Navigating from a locked tab loads a temporary tab and inserts it only on success. Restored background tabs defer enumeration until first selected.

<a name="watcher"></a>

## Watching displayed folders

[Watcher](../src/app/watch.rs) uses one thread per pane to await `FindFirstChangeNotificationW` notifications for the direct contents of eligible tabs on fixed drives. It never scans subfolders. It polls every 150 ms and batches a further 150 ms of changes. A worker builds the new display order and selection while the current list remains visible. Changes to the tab, location, load generation, order or selection invalidate old results. List replacement waits until editing and dragging finish.

Selection follows the filename. An external rename deselects an item, while a replacement with the same name stays selected. Monitoring of hidden tabs can pause at a configured tab count. Resuming refreshes the list with selection preserved. Closing the tab invalidates the watcher's weak reference so the monitoring thread releases its handle. Network shares and removable drives are excluded. F5 refreshes manually when monitoring is unavailable.

<a name="panes"></a>

## Split panes and transfers between windows

[Desktop](../src/desktop.rs) gives each pane its own `Explorer` and `Screen`. Panes share a worker queue and settings location and have separate result channels. Matching tab IDs across panes cannot send updates to the wrong list. The right pane is created on demand. If you disable split view and restart, its folders are not loaded until shown.

Moving between panes transfers the tab that owns the list, history and selection, then assigns a new ID. Group membership is local to the original pane. Moving to a new window starts a process and writes one tab’s data to standard input. The source closes that tab only after acknowledgment of loading and rendering and only if its ID and load generation still match.

Choose an existing target window by its title bar number. Distinct markers identify each combination of executable and settings location without exposing personal paths in window properties or arguments. The sender creates a [local-only named pipe](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipew) for each transfer. The target window receives only the process and request IDs. The protocol does not accept instructions to read or write files on the receiving side. The [connecting process ID](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid) and the sender’s executable are checked. Only one tab’s view settings are transferred, excluding split and group definitions. The connection timeout is four seconds. Rendering must finish within 30 seconds of starting the transfer. Failure or timeout leaves the source tab open.

Normal launches and the `Open` and `NewWindow` requests each start a separate process. Closing a window finishes saving and exits its process. Rust does not wait in the notification area. It preserves the value and presence or absence of the WPF-only `KeepRunningInBackground` key.

Only a successful first display in Rust [signals the existing event](interoperability/resident-process.en.md) for a waiting WPF instance using the same profile. Startup benchmarks suppress this signal. WPF checks its own standby state before deciding whether to exit.

Settings and confirmations use `egui::Modal`. Tag management switches only the right pane of the same modal. Settings previews use the colors being edited. Saving applies them throughout the app. The position and size are saved in logical coordinates relative to the parent’s center and kept within the visible area on restore.

The first line of `src/labels.txt` lists language codes. Each subsequent row starts with the Japanese UI text. Shared translations come from WPF’s `Strings/*/Resources.resw` for each language, with additional Rust-specific strings. The dictionary initializes only for languages other than Japanese. `language::tr` handles fixed labels. For sentences containing paths or user input, translate the template first and then insert the values. Translated strings never determine folder identity or saved settings.

The app uses Windows pop-up menus with items drawn by `context_menu::theme`. The owner window receives measurement and drawing notifications only while the menu is open. Hooks and GDI resources are released on close. Windows manages submenus, adjustment near screen edges and keyboard input. App suggestions for file associations receive the current colors after insertion.

For Shell extensions, the app waits for the extension to populate entries via `WM_INITMENUPOPUP`, then themes only ordinary entries at the open level. The provider handles owner-drawn items and callback images. Command IDs and enabled states are preserved. On close, drawing IDs are checked before restoring the original item data, images and background brush. Even if the close notification never arrives, restoration runs before command execution.

For the classic Windows menu a worker prepares path identifiers. The UI thread displays the menu and invokes Shell extensions so Esc and clicks use the same input queue as the main window. Waiting for extensions and isolating failures remain open issues.

For matching folder names, `transfer/merge.rs` inspects only the levels needed for the merge. Moves use [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) to check named streams and verify the identities of source and destination folders. Folders with remaining children stay in place. Only empty source folders are processed from the bottom up. [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) receives a verified directory handle. Failure never triggers recursive deletion by path.

<a name="version"></a>

## Version and changelog

1. In `Cargo.toml`, set `version` under `[package]` and run `cargo check` to refresh `Cargo.lock`. About Fast Explorer displays that version. `build.rs` generates the version resources and manifest, appending a zero to the Windows numeric fields.
2. Above the latest release in the [changelog (Japanese source)](../CHANGELOG.md), add `## version — YYYY-MM-DD`. Use `###` for feature headings and `- ` for changes. Write one per line and put notes and links in separate paragraphs. Settings displays only headings and bullet points from the document embedded at build time.
3. Add new feature headings and changes in all eight languages to `src/labels.txt`. Run `cargo test --locked --bin FastExplorer -- view::preferences::tests:: language::tests::` to check that the top version matches Cargo, verify translations and test the Settings display.

<a name="undo"></a>

## Undo and redo

For undo, `journal::ParentCache` records the volume, file ID and creation time of both parent folders and their ancestors before a move. For reparse points the link and target are checked independently. The undo and redo worker holds parent handles only while processing the same pair and releases them when switching pairs. The check excludes folder modification time because adding a child changes it. History for children moved during a merge is finalized after empty folder cleanup. If the original parent was removed, history records children before the parent. Undo works backward and updates child records with the new ID of a successfully recreated parent.

Both panes share a history of up to 50 operations per window. The `Kind` enum in `src/journal.rs` defines the operation types. A worker verifies items and separates successes from failures. The UI transfers only successes to the opposite stack and updates affected lists. Text fields handle their own undo.

- `created.rs` handles creation and removal of empty items. Files may have only a regular empty stream. Windows removes a directory only if empty.
- `copies.rs` inspects new copies in a staging area at the destination and records file contents and named streams. Undo inspects the tree with the targets open and processes verified handles starting at the leaves. A multifile operation cannot be atomic across crashes and races with external processes. Redo submits consecutive copies that share the same source and destination parent checks to the Shell as a batch. It handles conflicts and failures per item.
- `recycled.rs` uses the PIDL and properties of the Recycle Bin item returned by [PostDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem). Restore enumerates again and checks for a match. Redo also verifies the item and recycling flags in [PreDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem).

<a name="closed-tabs"></a>

## Restoring closed tabs

`ClosedTabs` keeps up to 20 closed tabs, recording IDs, original positions, navigation histories, sort settings and filters. Closing a tab cancels its work. The history excludes the file list, selection and UI elements.

Restoration creates a tab with a new ID and reloads the list through the normal refresh path. Only success inserts the tab at its previous position and removes the corresponding ID from history. Closing another tab during restoration cannot affect the result by changing the displayed order.

<a name="new-rename"></a>

## Creating and renaming items

`NewItem::create` runs `File::create_new` or `fs::create_dir` on a worker. Both avoid overwriting existing items and retry with numbered names on a collision.

A refresh requires the same tab ID and load generation as at the start of the operation. Sorting can change row numbers, so selection uses the actual name the worker created or renamed. Editing starts only if the tab that created the item is visible and the user has not started another input.

The Name column places `TextEdit` directly on the selected row, scrolling the target into view when editing starts. Converting byte offsets to character counts allows selection without the extension even in names containing Japanese text or emoji. Esc discards the input but keeps any newly created item.

<a name="roadmap"></a>

## Roadmap

1. Compare with WPF under the same conditions. Measure startup, font loading, the first list draw and presentation on screen separately.
2. Improve keyboard navigation, focus and screen reader selection announcements in the virtualized list. Check virtualization and scroll position together when crossing row boundaries.
3. Expand Shell interoperability testing for network shares and the Recycle Bin. Verify per-item icons, overlays and dragging to Explorer.
4. Evaluate list cache limits with many tabs, incremental updates from folder monitoring, vertical tabs and ARM64.
