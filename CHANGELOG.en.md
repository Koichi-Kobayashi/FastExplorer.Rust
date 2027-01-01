# Fast Explorer changelog

<p align="center">
  <a href="CHANGELOG.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="CHANGELOG.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.es.md">Español</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.hi.md">हिन्दी</a>
</p>

[README](README.en.md) · [User guide](docs/guide.en.md) · [WPF porting progress](docs/feature-matrix.en.md)

Here are the main changes to the Rust version, newest first. Dates mark development milestones.

## 0.4.0 — 2027-01-01

### Before you try the prerelease

- This version is for testing. Back up your settings and use copies of important files.
- If you share settings with the released WPF version, exit it before starting this version, even if it’s running in the background.

By default, both versions use the same settings. Quit both apps and back up the entire folders containing the shared settings and databases (usually `%LOCALAPPDATA%\FastExplorer`) and the extra Rust settings (usually `%LOCALAPPDATA%\FastExplorer.Rust`). The Store version may use a different location. There is no automatic migration.

To try the download with a separate profile, open PowerShell in the folder containing the executable and run the commands below. File operations still affect your actual files.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

Closing this PowerShell window clears the setting for future launches.

### Tabs and settings

- The Rust version exits when you close the window. The WPF setting for running in the background is unchanged.
- Tabs now restore faster at startup. Tabs showing tags with Japanese names also reopen in both panes.
- Drag a tab to another window to move it. You can reopen closed tabs in their original pane.

### File operations

- You can track and cancel copies and moves in progress. After another app moves a file, Fast Explorer no longer tries to delete it again at the original location.
- Extract multiple ZIP and 7z archives together and review files with matching names before overwriting them.
- In the Recycle Bin, you can check the original location and deletion time and restore selected items.
- You can sort by the Tags column and select multiple items in tag search results.

### Improvements and fixes

- Fixed navigation with the mouse Forward button and Backspace. Click outside the edit box to cancel a rename.
- OneDrive status icons now have the same size and position whether or not the item is shared.
- Fixed an issue that prevented drops onto another tab or pane when a path contained both types of slash.

### Known limitations

- Dragging items from another drive into the Rust file list copies them even if you hold Shift. Alt-drag to create shortcuts is not supported.
- A move from the WPF version stops if the move notification is rejected. Hold Ctrl while dragging to copy instead.
- When dragging many items, wait for the destination to appear before releasing the mouse button. Canceling a transfer leaves completed items in place.
- If you ungroup a tab group in the middle of the list and save repeatedly, extra attributes that the Rust version doesn’t recognize may be applied to another group.

Testing continues with live OneDrive sync, network devices and extended daily use. [External drag-and-drop test results](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/blob/v0.4.0_%282027-01-01%29/docs/port-audit/explorer-drag-drop-verification-ja.md)

## 0.3.1 — 2026-12-28

### Tabs and settings

- Other tabs and split panes now reopen even if a tab group saved by the WPF version is inconsistent.
- Click the warning icon in the status bar to see which items could not be restored.
- If the session could not be fully restored, tab changes are not saved on exit to protect the original data.
- Settings and favorites can now be read from UTF-16 JSON files with a byte order mark (BOM).

### Improvements and fixes

- Fixed an issue where the right pane showed horizontal tabs when restoring a split view with vertical tabs.
- The OneDrive Status column now follows Name by default. Saved column orders are preserved.
- Adjusted the app icon’s outline and gradient to make the folder easier to recognize on a dark taskbar.

## 0.3.0 — 2026-12-28

### File operations

- Press Shift+Delete to permanently delete files or folders. The confirmation defaults to No.
- Permanent deletion cannot be undone. Press Delete to move items to the Recycle Bin.
- The compression and extraction speed graph uses a gradient in your theme color and shows the latest speed on the right.

[What permanent deletion affects and what to check first](docs/guide.en.md#guide-permanent-delete)

### Tabs and settings

- Drag the edge of the expanded side menu to resize it. The app remembers the width the next time you open it.
- Close, × and Alt+F4 save settings from all pages. Esc or a click outside the dialog discards unsaved changes.
- Your language choice is saved immediately. You can restart right away and keep your tabs and split view.

### Improvements and fixes

- The Status column now appears only in OneDrive sync folders and their subfolders.
- You can widen the vertical tab pane on the first drag. We also removed the gap at the file list divider.
- Fixed text shifting in the filter box and flicker in Settings when switching back to the previous language.
- Dragging in Settings or a dialog no longer changes the file selection or pane width behind it.
- Fixed blank previews in the system tray and the main window briefly reappearing on exit.

## 0.2.0 — 2026-12-27

### Sharing settings with the WPF version

- On a normal launch, Fast Explorer shares settings, favorites, tabs, tags and column widths with the WPF version.
- If your WPF version does not support concurrent writes, do not run both versions at the same time with the same settings.

For your first run, [use a test profile](README.en.md#try-it). [Shared data and precautions when using both versions](docs/interoperability/README.en.md)

### Tabs and settings

- Added vertical and horizontal tabs, tab groups, split panes and session restore.
- The title bar arrows navigate each pane’s tab history. The clock reopens closed tabs.
- Settings and context menus follow the theme. Manage tags directly in Settings.
- Choose from 8 languages and 20 theme colors. Adjust the position and opacity of the background image.

### File list controls

- Press F2 to rename a file in place. Each tab keeps its own filter.
- Added box selection, prefix search, zoom and per-folder column widths.
- Press Alt+P to preview images and text. Git icon overlays and OneDrive sync status are also supported.

Git indicators depend on Windows [Shell extensions](docs/guide.en.md#guide-overlays).

### File operations

- Use Ctrl+Z to undo and Ctrl+Y to redo recorded actions including creation, copying, renaming, moves within a drive and moves to the Recycle Bin.
- For files with the same name, compare sizes and dates, then choose Replace, Skip or Keep both.
- Create and extract ZIP and 7z archives. You can set a password and specify the size of each part.

Version 0.2.0 kept up to 32 operations per pane. In 0.4.0 both panes share a history of up to 50 operations per window. Overwriting and permanent deletion cannot be undone. [Which operations are recorded](docs/guide.en.md#guide-history) · [Creating and extracting archives](docs/guide.en.md#guide-archives)

### Improvements and fixes

- The selected tab now loads first on startup, with less flicker when the window appears.
- Fixed text shifting when editing a path and radio buttons being clipped on the left in Settings.
- The app icon is now a blue folder. You can also check the version in the executable’s properties.

The UI moved to egui and eframe on December 23. On December 26, we expanded selection and column resizing in the file list. [Benchmark with 100,000 items](docs/performance.en.md#100k)

## 0.1.0 — 2026-11-29

### First Rust prototype

- Added breadcrumb navigation and double-clicking empty space to go up one folder.

We built the first prototype with Windows Reactor and WinUI 3 to test folder navigation and file listing. [Notes on the first prototype](docs/reactor-limitations.en.md)
