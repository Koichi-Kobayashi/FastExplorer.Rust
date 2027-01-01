<a name="guide-top"></a>

# Fast Explorer user guide

<p align="center">
  <a href="guide.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="guide.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="guide.es.md">Español</a> &nbsp;·&nbsp;
  <a href="guide.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="guide.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="guide.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="guide.hi.md">हिन्दी</a>
</p>

[README](../README.en.md) · [Getting started](../README.en.md#try-it) · [Changelog](../CHANGELOG.en.md) · [Compatibility with the WPF version](interoperability/README.en.md)

| Task | Topics |
| --- | --- |
| Find files | [Keyboard shortcuts](#guide-shortcuts) · [Navigation and filtering](#guide-navigation) · [Preview](#guide-preview) · [Tags](#guide-tags) |
| Switch locations | [Sidebar](#guide-sidebar) · [Favorites](#guide-favorites) · [Home and history](#guide-home) · [Split view and separate windows](#guide-split-view) · [Touchpad navigation](#guide-touchpad) · [Closing the window and exiting](#guide-exit) |
| Organize tabs | [Vertical tabs and tab history](#guide-vertical-tabs) · [Tab groups](#guide-tab-groups) · [Resuming a session](#guide-sessions) · [Refreshing inactive tabs](#guide-inactive-tabs) |
| Work with files | [Creating and renaming items](#guide-create-rename) · [Context menus](#guide-context-menu) · [Properties](#guide-properties) · [Filing items quickly](#guide-filing) · [Creating and extracting archives](#guide-archives) · [Commands and path completion](#guide-commands) · [Transferring files between apps](#guide-external-drag-drop) · [Cut and paste](#guide-cut-paste) |
| Review actions | [Keyboard navigation and screen readers](#guide-accessibility) · [Name conflicts at the destination](#guide-conflicts) · [Undo and redo](#guide-history) · [Recycle Bin](#guide-recycle-bin) · [Permanent deletion](#guide-permanent-delete) |
| Customize the view | [View modes](#guide-views) · [Columns in Details](#guide-columns) · [Grouping the file list](#guide-grouping) · [Git and other icon overlays](#guide-overlays) · [Settings and help](#guide-settings) |

<a name="guide-shortcuts"></a>

## Keyboard shortcuts

| Task | Shortcut or gesture |
| --- | --- |
| Open, close or switch tabs | Ctrl+T, Ctrl+W, Ctrl+Tab or Ctrl+Shift+Tab |
| Edit tags for selected files or folders | Ctrl+K (Ctrl+T in the WPF app) |
| Reopen the last closed tab in its original position | Ctrl+Shift+T |
| Go back or forward through previously selected tabs | Use the arrows on the left of the title bar |
| Choose a closed tab to reopen or clear the history | Click the clock in the title bar or right-click the + button for new tabs |
| Lock or unlock a tab | Double-click its name |
| Open a folder in another tab | Right-click its name and choose **Open in new tab** |
| Edit a path in the address bar and go there | Ctrl+L or Alt+D, then Enter |
| Filter the current list | Ctrl+F. Enter selects the first match. Esc clears the filter while typing. |
| Select a name by prefix | Type in the list. Repeat a character within a second to find the next match. |
| Go back, forward or up one level | Alt+←, Alt+→, Alt+↑ |
| Go back, or go up if there is no history, or go Home from a drive root with no history | Backspace |
| Refresh the list and retain the scroll position and any selections still present | F5 or Ctrl+R |
| Select multiple items | Ctrl+click, Shift+click, Ctrl+A |
| Draw a selection box | Drag with the left button in a column other than Name or below the last row. Hold Ctrl when starting to add to the selection. Press Esc while dragging to cancel. |
| Transfer files or folders | Drag from Name onto a folder name or another tab, including across panes. Ctrl copies, Shift moves on the same drive, Esc cancels. |
| Move between rows or extend and shrink a selection | ↑, ↓, PageUp, PageDown. Hold Shift to change the range. |
| Select the first or last item in a list or the Recycle Bin | Home or End. Hold Shift to select through that item. |
| Move focus without changing the selection in Details | Hold Ctrl with ↑, ↓, PageUp, PageDown, Home or End. Ctrl+Space toggles the focused row. |
| Scroll horizontally in Details | ← or → keeps the current row and selection |
| Navigate groups in Details | Ctrl+Shift+↑ or ↓ moves between headings. Ctrl+Shift+← collapses, Ctrl+Shift+→ expands and Ctrl+Shift+Enter selects the group's items. |
| Clear the selection in the list or Recycle Bin | Esc cancels any ongoing edit or drag first |
| Zoom the list | Ctrl+wheel over the list, or Ctrl with plus or minus |
| Reset zoom | Ctrl+0 |
| Show or hide columns, or reset widths and order | Right-click a column heading |
| Resize a column | Drag the right edge of its heading |
| Fit a column to its contents | Double-click the right edge of its heading |
| Reorder columns | Drag a heading onto the target heading |
| Copy a selected item's path | Right-click the path in the status bar and choose **Copy full path** |
| Open the selection | Enter. In the Recycle Bin, this asks for confirmation to restore. |
| Copy, cut, paste | Ctrl+C, Ctrl+X, Ctrl+V |
| Create a folder | Ctrl+N |
| Create an empty text file | Ctrl+Shift+N |
| Rename | F2. In Details, click a name again when only that item is selected. |
| Move to the Recycle Bin | Delete |
| Delete permanently (cannot be undone) | Shift+Delete |
| Properties | Alt+Enter |
| Undo or redo creation, copying, renaming, moving or recycling | Ctrl+Z, Ctrl+Y |
| Cancel an edit or confirmation | Esc |

Each window remembers up to 20 closed tabs across both panes. Reopen a tab from either pane. It returns to its original pane if open, otherwise to the visible one. Fast Explorer reloads the folder and restores the tab's position, Back and Forward history, sorting, filter, text size, preview width, grouping and both scroll positions. Row selections are cleared. If loading fails, try again from the history.

<a name="guide-accessibility"></a>

## Keyboard navigation and screen readers

In Details, an outline around a name identifies the focused row in a multiple selection. Press Ctrl+↓ to move focus without changing the selection, then Ctrl+Space to add or remove that row.

With focus in the list, Esc clears the selection even when the sidebar is open. On a sidebar button, Esc closes the sidebar and leaves the selection intact. Canceling an edit, box selection or confirmation takes priority.

Windows UI Automation exposes the panes, tab selection, Details headings and visible cells, input fields and status. In tag results, use Full path to distinguish identical names. The Recycle Bin is a six-column table. You can select entries separately even if both original location and deletion time match. Assistive tools can set horizontal and vertical scroll positions numerically. Check which pane has focus when names match across panes. Rows are created as they come into view. Retrieving all rows at once and compatibility with individual screen readers remain unverified.

<a name="guide-create-rename"></a>

## Creating and renaming items

Use **…** at the right of the toolbar or right-click an empty part of the list. The creation shortcuts match the WPF app. New folders and text files use default names in the display language. Text files get a `.txt` extension. If the name exists, numbering starts at `(1)`.

In **Settings → Files and tabs**, customize which toolbar buttons stay visible and in what order. Unchecked buttons and buttons that don't fit appear under **…**. Even if you hide the command bar above vertical tabs in **Appearance**, press `/` to enter a command in the address field.

Creating an item or pressing F2 scrolls to the row and opens the editor in Name. In Details, you can also select one item, pause and click its name again. The editor appears after the double-click interval. Double-clicking quickly opens the item.

With multiple items selected, F2 edits only the focused selected row. Confirming a blank or whitespace-only name restores the original. Immediately after confirming, press Enter again to open the renamed item or F2 to edit again. If you navigate with ↑ or ↓, the item you moved to stays selected after sorting. Opening a folder with Enter selects its first item.

For files, the initial selection excludes the extension. For folders, it covers the whole name. Ctrl+A includes the extension. Press Enter to confirm. **Esc or a click outside the editor cancels just the rename.** A newly created item stays in place. Clicking another row selects it without starting a second edit. During IME conversion, Enter and Esc apply to the conversion.

Fast Explorer explains conflicts such as duplicate names and files in use. If the target stays selected, the typed name remains available for correction. Press Enter to retry. Creating an item that doesn't match the filter clears the filter so you can see it. Renaming an existing item so it no longer matches removes it from the filtered results and keeps the filter.

Reserved names, invalid characters and overlong names remain in the editor for correction. If the target itself changed, select it again. While editing a name, address, filter or command, Ctrl+W neither closes the tab nor deletes the current word. Finish editing before using F5 or Ctrl+Shift+T.

<a name="guide-navigation"></a>

## Navigation and filtering

If you type a filter while a folder loads, the last value takes effect when loading finishes. Only matches remain selected when you change the filter. If you press Ctrl+A while filtered and then clear the filter, the newly visible items stay unselected.

Relative paths start from the current tab's folder. You may enclose a path in quotes. Drive-relative paths such as `C:Reports` resolve only when you're on that drive. A failed navigation leaves the current location and history intact. You can correct the text if you haven't started another action.

**Filter this list** matches any part of a name in the current folder, ignoring case. Wildcards such as `*.txt` and `Report1?.TXT` also work. Each tab retains the filter across ordinary folders. Visiting Home or a tag clears it. Select all applies only to matching results.

When you're not typing, right-click the filter box to limit results to files or folders. Combine this with a name filter, or choose **Files and folders** to keep just the name condition. Click × or press Esc while editing to clear both. Duplicating or reopening a tab in the same window preserves the type restriction. Only the name filter carries over after a restart or transfer to another window.

Click an ancestor in the address bar to go there. **…** lists hidden ancestors. If even that button doesn't fit, right-click the current folder's name. Click the current name or the pencil on the right to edit the path. Clicking outside restores breadcrumbs. If navigation fails, you can correct your input until you start another action. Tag lists have no editable path. Use **Copy current path** on the toolbar to copy a folder's full path.

Going up from a drive root opens Home. Going up from the root of a network share opens its server.

Type `a` then `p` in the list to select the first name starting with `ap` in display order. Case doesn't matter. Repeating `a` cycles through matches and wraps around. While a prefix is active and less than a second has passed since the last character, Backspace removes one character and searches again. Esc or a pause of at least one second ends the search. Backspace never navigates while editing text or using IME conversion.

Prefix search does not change the number of rows. After Ctrl+F and Enter, it searches within the filtered results. If nothing matches, your selection stays put.

The mouse Back and Forward buttons follow the same tab history as the toolbar and stop at either end. To use Back to go up instead, turn off the history option under **Settings → General → Mouse**. Upgrading from older versions that saved this option as off automatically enables it once.

In **Files and tabs**, choose full-row selection to allow left-click selection and dragging from other columns. The default first-column mode lets you start a selection box in those columns. Both modes use the following actions in an ordinary Details list.

| Where | Double-click | Right-click |
| --- | --- | --- |
| Name, including its icon | Enter the folder or open the file in its default app | Item menu |
| To the right of Name or below the last row | Go up one level | Current folder menu |

Right-clicking a group heading opens no menu. The shared WPF setting `IsRowSelectionFirstColumnOnly` uses `true` for the first column and `false` for the whole row.

<a name="guide-archives"></a>

## Creating and extracting archives

Select files or folders, right-click and use **Compress** to create a ZIP or 7z archive. The menu suggests a name. A single item keeps its full name, so `Quote.txt` becomes `Quote.txt.zip`. Multiple items use the parent folder name, or `Archive` at the root of a drive or share. A number may be added to avoid a conflict. Fast Explorer checks the Windows limit of 255 UTF-16 code units including the extension and part number before starting, and again with the final part number once known.

Open the compression settings to choose a name, format, one of six compression levels from Store to maximum, part size and password. For 7z you can also set dictionary size, word size and thread count.

- **Passwords.** Leave the field blank for no encryption. ZIP filenames remain visible. With a password, 7z encrypts the header including names. As in the WPF version, ZIP creation defaults to printable ASCII passwords. To use characters such as Japanese text, check the box acknowledging that some apps cannot open the result. This check doesn't apply to 7z or to extracting existing archives.
- **ZIP threads.** Choose Auto or up to the number of logical processors, capped at 8. Consecutive files of up to 4 MiB each can be compressed in parallel. Auto uses up to 4 threads for files of at least 64 KiB in that range. Larger files and uncompressed entries are written sequentially.
- **7z threads.** Choose up to the number of logical processors, capped at 256. Auto normally uses one. With a password it uses up to four based on CPU count, input size and a budget of about a quarter of available physical memory. If memory information is unavailable, it uses one. Estimates include compression and input buffers per thread, excluding output and encryption. Reduce the dictionary or thread count if the estimate exceeds available physical memory.
- **Solid 7z archives.** An explicit thread count, even 1, or a password enables solid compression. A block holds up to 256 entries and 64 MiB of input. A single larger file is compressed separately.

The progress window shows the current item, applicable settings, items and bytes processed, current and average speeds, a recent speed graph and estimated time remaining. Esc cancels before final output is committed.

**Split archives** need temporary room for both the archive and all its parts. The first part (`.001`) becomes available last. Existing archives or parts cause a different output name to be used. For extraction, put all parts in one folder and select only `.zip.001` or `.7z.001`. Splits use the WPF app's byte boundaries and support up to 10,000 parts.

Right-click ZIP or 7z archives and choose **Extract**. For a small selection of local archives, the menu hides this action if the file signature clearly contradicts the format. Cloud and network archives are checked at extraction time. ZIP and 7z extraction support BZip2, PPMd and Zstandard. 7z also supports Deflate, LZ4 and Brotli.

| Action | Destination |
| --- | --- |
| Extract files (Ctrl+E) | For one archive, type a new folder or choose an existing one with Browse |
| Smart extract here (Ctrl+Shift+E) | One top-level item goes here. Multiple items go into a folder named after the archive. |
| Extract here | The current folder |
| Extract to the named folder | A folder named after the archive |

Ctrl+E starts with a suggested destination based on the archive name. Typing an absolute path creates a folder directly under an existing parent. If that folder exists, a number is normally added to keep the results separate. **Browse** extracts into the existing folder you choose. Editing the path afterward switches back to creating a folder.

After batch extraction, Fast Explorer selects any newly created immediate child folders. If all results merged into existing folders, the original selection remains. When numbering was necessary or writing failed partway through, the results show up to 128 final destinations. Preparation errors identify the archive and its position in the batch.

For a common destination, use the option to extract with a password. Enter a shared password or leave it blank to be prompted for each encrypted archive. Passwords are never saved in settings.

**Handling conflicts.** Extract files, Extract here and Smart extract here merge matching folders. For file conflicts, Fast Explorer checks all archives first and shows each archive name and overwrite destination. Scroll horizontally to check long paths. Cancel has initial focus.

- **Overwrite** replaces all listed files and leaves unrelated files in place. **Ctrl+Z cannot undo overwrites.**
- **Add a number** renames conflicting top-level items. A conflict inside a folder separates the whole folder.
- **Cancel** or Esc stops before applying changes to the destination.

Extracting to a named folder or with a password defaults to numbering. Password extraction also lets you request overwrite confirmation or stop on conflicts. If multiple archives target the same file, or a file cannot be safely replaced (for example, it is read-only), direct extraction uses numbering. Explicitly requesting overwrite confirmation stops extraction in these cases.

Allow temporary disk space for **all** extracted data. A change to a target during confirmation stops the operation. When overwriting, Fast Explorer saves the originals until the entire batch is applied. On error it attempts to restore them and remove items it created. It keeps files another app saved under the same names and shows the backup location if restoration fails.

Without overwrites, items already placed in the destination remain there. Extraction has no Ctrl+Z support or automatic recovery after a forced exit or power loss.

7z uses [sevenz-rust2 0.30.0](https://docs.rs/sevenz-rust2/0.30.0/sevenz_rust2/) with LZMA and LZMA2 in addition to the extraction methods above. Links are not restored. The header and each decoder dictionary have separate 128 MiB limits.

<a name="guide-context-menu"></a>

## Context menus

Right-clicking a selected name keeps a multiple selection. Right-clicking to the right of Name also leaves the selection intact, even on an unselected row.

With multiple items selected, the menu shows how many have each tag. Click a tag shared by all to remove it from all. Click one assigned to some or none to apply it to all. You can also remove a partially assigned tag from the entire selection.

**Paste** requires files on the clipboard. **Paste shortcut** also accepts text. Unavailable actions are omitted from Favorite commands.

Size rounds files up to the next whole KB (1,024 bytes) and follows Windows regional digit grouping. Folders show `<DIR>`. The status bar shows a full path for one item or a count for several. The size on the right sums file bytes before converting units, so it can differ from the sum of rounded sizes. Folder contents are excluded. Click empty space to clear the selection.

Zoom is per tab. Default text size is 13, row height 24 and icon size 18. Text size ranges from 8 to 24.

Right-click empty space to change the view, sort order or grouping. Pick the sort field and direction separately. You can sort by creation time even with that column hidden. Sorting by tags compares the displayed tag names joined in display order, ignoring case. Untagged items use an empty string. Ties use natural filename order.

**New → Shortcut** asks for a target file and creates a `.lnk` in the current folder. Canceling the picker preserves the original selection.

**Paste shortcut** on empty space creates numbered shortcuts as needed from copied files, folders or full paths in text. Originals stay in place. If some copied items have since disappeared, the others can still get shortcuts. The Start menu shortcut command adds one item or the folder whose background you clicked to your user Programs list. It doesn't pin anything or change sign-in startup settings.

For a single file, **Open with** lists up to 16 apps Windows recommends for the extension. Entries without icons still show names. Choose another app through the Windows picker even while recommendations load or if there are none.

**Copy path** copies full paths in list order, one per line. Right-click a file, folder or empty area to open **Shell extensions**. Commands vary by target. If paths are still being prepared, wait and reopen the submenu. Check the classic Windows menu for missing actions. Some extensions take time to appear or run.

In **Settings → Context menu**, pick and reorder favorite commands from 19 actions including tags, compression and extraction. Check multiple entries while the picker stays open. Click outside the menu and use the up and down buttons to reorder. **★ Favorite commands** shows only actions available where you clicked. Open with offers the same app choices here.

**Open in terminal** uses the selected folder or current background folder as the working directory. It tries PowerShell 7, Windows PowerShell, Command Prompt and Windows Terminal in that order. It avoids searching the working directory and PATH for similarly named programs. For PowerShell 7 it checks the standard installation first, then machine-wide registrations on fixed drives. PowerShell starts without profiles and handles literal brackets such as `[Reports]` even in Windows PowerShell 5.1. A command naming a particular program never substitutes another program.

<a name="guide-properties"></a>

## Properties

Select one item and press Alt+Enter or choose **Properties** from its menu. **General** lets you inspect and save read-only, hidden, system and archive attributes. **Details** shows creation, modification and access times. Saving rechecks both the item and its parent. Reopen Properties if the target changed.

**Security** loads individual allow, deny and inherited rules. Use Windows Properties for a user's effective permissions. Selecting multiple items in the same folder opens Windows Properties directly. For tag results spanning different parents, narrow your selection to one folder.

<a name="guide-filing"></a>

## Filing items quickly

Select one item and press Space twice within 500 ms. Choose from the first five available favorites, Documents and a dated **Today Only** folder on the desktop. Use ↑ or ↓, then Enter or **Move**. Esc cancels. Today Only is created only if needed after confirmation. Its localized name includes the Windows short date with `/` replaced by `-`.

Holding Space counts once. The picker stays closed for multiple items or if the selection changes between presses. It excludes the current parent, the item itself, its descendants and duplicate destinations. A favorite still being checked can't be confirmed. If your choice disappears, select another.

<a name="guide-commands"></a>

## Commands and path completion

Entering a file path in the address bar opens its parent and selects the file. Press Enter in the list to use the default app. In the command field, `/open "Report 1.txt"` passes the path to Windows File Explorer as in the WPF app. `/explorer "Report 1.txt"` selects the file there.

The command field also accepts paths such as `C:\Project 1`, `.\Reports`, `..\`, `%TEMP%`, UNC paths and `tag:key`. Use `/open` alone to open the current folder in Windows File Explorer.

Press `/` in the list to start a command. By default you type in the address bar. In **Appearance**, enable the title bar command field for either tab orientation. F1 opens help without running unfinished input. In split view, Ctrl+L and Ctrl+R while entering commands switch input and completion to the left and right panes. Explicit `/L` or `/R` takes precedence.

Use `/help` for commands and aliases. `/sort date` sorts by modification time. `/filter *.txt` shows text files. In split view, `/R sort date` acts on the right and `/L refresh` on the left. With one pane, commands apply to the visible pane. Double-quote names containing spaces.

Short forms include `/up` for the parent folder, `/nt` for a new tab and `/reload` to refresh. `/r` alone refreshes. `/R` followed by a command targets the right pane.

- `/mkdir Reports` and `/touch "Plan 1.txt"` stop if that name exists.
- `/mkdir "Reports\Photos"` asks before creating missing parents. You can create up to 128 levels including the final folder. Ctrl+Z removes only the new empty folders, deepest first. Ctrl+Y redoes the operation. `/touch "..\Plan 1.txt"` requires an existing folder. You can use absolute paths and environment variables for parents. In relative paths, `..` is allowed only at the beginning. Creation through links is blocked.
- `/select *.txt` selects matching visible rows. `/hidden` toggles hidden files.
- `/ren "Plan 1.txt" Plan.txt` renames a visible item. For another folder, as in `/ren "Reports\Plan 1.txt" Plan.txt`, check both full paths. The item must stay in its original folder. Specify the exact case of the original name even for a case-only change. You can't rename through links or target a hidden item in the current list.
- `/move Plan.txt Reports` moves a visible item. When moving from another folder, as in `/move "Reports\Plan 1.txt" Plan.txt`, specify one file or folder on the same volume and check source and destination. You can't overwrite, merge or move a folder into itself or its descendants. Moving a folder, undoing or redoing updates affected tab paths in both panes.
- `/del Plan.txt` requires one exact visible name. Confirm before sending it to the Recycle Bin.
- `/copy Plan.txt Reports\Backup.txt` copies a visible file under a different name. When using a relative or absolute path from another folder, as in `/copy "Reports\Plan 1.txt" Backup.txt`, check both paths and select **Copy**. This form requires one regular file and a new destination name. Links, existing targets and replacement of the file or parent during confirmation stop the copy.
- `/cmd`, `/powershell` and `/terminal` open in the current folder. `/code` and `/explorer` also accept a path. Install the external apps you want to use separately.

The address bar (Ctrl+L), `/cd` and `/newtab` offer folder suggestions. Select with ↑ and ↓, use Tab to complete one level and press Enter to navigate. Relative paths start in the active pane and quoted paths can contain spaces.

<a name="guide-split-view"></a>

## Split view and separate windows

The split rectangle on the toolbar toggles split view. The first split opens the left pane's location on the right, including tag results. Each side has its own locations, tabs, locks, history and selection. Hiding and showing the right pane brings back its tabs. Drag the center divider to resize or double-click to reset to equal widths. Shortcuts and sidebar navigation go to the last pane you used.

Right-click a tab to move it to the opposite pane. This creates a split if needed. Moving the last tab leaves Home in its place. A locked tab can cross an existing split. Unlock it before moving it to a new split or another window. A loading tab can't move. Right-clicking a vertical tab on the other side alone doesn't redirect commands such as F5.

Drag a horizontal tab to the pane divider and release when highlighted to place it just after the locked tabs on the other side. To move an entire group, drag its heading to the opposite tab strip.

When several Rust windows are open, their title bars show colored numbers. Right-click a tab and choose a window number to duplicate or move it to that window's active pane. Locked tabs can only be duplicated across windows. WPF windows and test windows using different settings are excluded.

Drag a vertical or horizontal tab to another window using the same settings. It moves before or after the nearest tab and joins its group if applicable. Drag outside the tab strip to open a new window at the drop point, adjusted to stay in the work area. You can't detach group headings or tabs that are locked, loading or filtering.

Duplicating or moving a tab to a new window preserves location, name filter, sorting, text size, preview width, grouping and scroll position. You can move the last tab. Home opens in the original pane after a successful handoff. If the new window can't confirm the list is displayed within 30 seconds, the source tab stays open.

<a name="guide-sidebar"></a>

## Sidebar

Click the three lines at the top left to toggle the sidebar. When that button has focus, → expands and ← collapses. Drag the right edge of the expanded sidebar to resize it between 160 and 480 points. Double-click to reset to 250. It collapses to a fixed icon strip and remembers the expanded width. Both panes use the same sidebar. Narrow windows limit the visible width without changing the saved value.

Reopening the sidebar expands each section while retaining the drive trees' expansion states. The WPF app shares the open or closed state. The Rust app saves the expanded width separately when you finish dragging.

Click the headings for pinned locations, drives, tags or cloud drives to toggle their contents. Arrows beside drives load child folders. In the collapsed sidebar, click a section icon or focus it and press Enter to open its items beside it.

Cloud drives can include OneDrive, locally detected iCloud Photos and Google Drive identified by its volume name or similar clues. A listing doesn't guarantee synchronization. Home's Quick access also opens unpinned known folders such as Desktop and Downloads. Settings stays at the bottom.

<a name="guide-favorites"></a>

## Favorites

On first launch with fresh settings, Fast Explorer pins the Recycle Bin and any Desktop, Downloads, Documents, Pictures, Music and Videos folders that Windows locates. It adds available drives, OneDrive detected directly under the user folder and Network without pinning them. It skips drives it can't confirm are connected. Migrated or intentionally emptied favorites aren't repopulated.

Click the star in the address bar to add the current folder. Enable pinning to show it in the sidebar. Click the star again to edit the display name, change pinning or remove the favorite. This leaves the folder itself untouched.

Open **Favorites** in the sidebar to search localized names, saved names or paths. Use ↑, ↓ and Enter to navigate or Esc to close. Buttons on the right pin, open in a new tab or edit. Right-click a row for those commands, unpinning or removal. The selected location is tracked through reordering.

Favorites are shared in `favorites.json`. Rust-only history stays in `library-v1.txt`.

<a name="guide-tags"></a>

## Tags

In a normal folder, press **Ctrl+K** on a selected file or folder to edit its tags. With multiple rows selected, this edits only the focused row and keeps the selection. **Ctrl+T**, used for tags in the WPF app, opens a new tab in Rust.

Right-click a file, folder or tab and open **Tags**. Choose a name and color to create a tag. For multiple items, apply tags to or remove them from the selection. Names and tabs show up to three colored badges.

A left-click on a colored sidebar tag opens results in the current tab of the active pane, or a new tab if locked. Middle-click opens a new tab. Right-click opens tag management filtered to that tag.

Right-click the Tags heading or open **Settings → Tags** to search all tags, check colors, names and order, or edit and delete entries. Fresh settings include five system tags, Home, Hobby, Work, Photos and Important. Existing tags aren't reset. Keys shown in menus distinguish tags with identical names. System tags can't be changed or removed. Before deleting a custom tag, remove it from all items.

**Working with tag results.** Use Full path to distinguish identical names. Click the heading to sort, drag its edge to resize and right-click the path to act on that item. Width, position and visibility are saved separately from normal folder columns.

- Select with Ctrl or Shift. Drag from other columns or below the rows for box selection. Right-click a selected name or full path without losing the rest of the selection.
- Apply or remove tags, copy (Ctrl+C), cut (Ctrl+X) or send a batch to the Recycle Bin (Delete). Avoid selecting a parent together with its child for recycling.
- To paste (Ctrl+V), select exactly one real folder in the results. You can't paste onto the tag itself. Select one item to open it with Enter. For several rows you can copy paths from the context menu or check properties with Alt+Enter. For one file you can choose an app. For one folder you can open a separate window or terminal, or pin it.
- Within a tag list, drag from an item's name to a different folder's **name** to copy. Full path and blank areas aren't drop targets. Dragging out of the window also copies. For one item, F2 or the context menu starts inline rename. Identically named items elsewhere stay unchanged. The renamed item stays selected if it moves in the sort order unless you select something else during processing.
- For Shift+Delete, review all targets. You can choose items in different folders but never a parent and its child together. **Permanent deletion cannot be undone.** Deleted items disappear from results, but their registered paths stay in tag management. Recreating the same path brings back the earlier tags.
- External drops also require a real folder's name. If that folder has been replaced, the operation stops. Depending on settings, Shell extensions and the classic Windows menu are available as in ordinary lists. For those two menus, multiple items must share a parent. Batch commands such as copying or removing tags still work across parents.

**Saving tags.** Both versions use `data.db`. On first use, Fast Explorer imports tags and assignments from a legacy `tags-v1.txt` if present and keeps that file. Specify a name, color and display order. The default is 100, negative values are allowed, and lower numbers come first with ties sorted by display name. After editing assignments from search results, **Save** writes only changed items together. Changes saved by another window reload when focus returns.

Renaming, moving, undoing and redoing in Rust update assignments for descendants too. Tags follow numbered Keep both destinations and moves across drives even when file IDs differ, provided Windows reports completion, the original is gone and the destination can be verified. Copies and moves by external apps aren't tracked.

If the store stays busy past the normal wait, saves retry for up to about 30 seconds total unless another save is pending or the app is closing. For renames and moves, history must identify the target. If the target or relevant assignments change while waiting, Fast Explorer doesn't overwrite them.

Private WPF tags are hidden from lists and searches. For moves verified against history and the actual items, assignments including descendants follow the move with owners and assignment times preserved. Retries include items with private tags only. A concurrent database update or a replaced destination or descendant during the wait prevents changes to those private assignments.

<a name="guide-overlays"></a>

## Git and other icon overlays

Fast Explorer first shows icons by type. Once scrolling settles, it loads individual Shell icons for visible rows. Registered 64-bit Windows overlay extensions such as TortoiseGit supply checkmarks and modification indicators. Fast Explorer doesn't run Git commands. Press F5 to refresh status.

Extensions run in a child process of `FastExplorer.exe`. If one stops responding, the generic icon remains. Without the relevant extension, its badges won't appear.

<a name="guide-columns"></a>

## Columns in Details

Choose the creation and modification date format in **Settings → Files and tabs**. The default App format shows seconds or minutes ago for the past hour, the time for today and a date and time for earlier days. System shows year/month/day with hours and minutes. Universal uses year-month-day with hours, minutes and seconds.

Name, Size, Type and Last modified appear initially. Right-click a heading to add creation date or Tags. Click any of these six headings to toggle ascending and descending order. Tags shows colors and names. Adding or removing tags refreshes a list sorted by tags. Status is display-only. Hiding the sort column resets sorting to ascending by name. Name always comes first.

**OneDrive status** appears only in detected OneDrive sync folders and their descendants. Each pane checks its own location. Right-click a heading inside OneDrive to toggle Status for all OneDrive folders. Windows Shell supplies status for visible items first. Unavailable values can leave a cell blank. Hover for details, including whether a sync error occurred, the provider supplied no status or status retrieval failed.

When ordinary sync data is unavailable, Fast Explorer uses only verified Windows UIStatus values. A warning indicates that a locally available or always-available indicator conflicts with Cloud Files API data. Windows sharing is separate from sync and may differ from the provider's sharing flag. Provider badges can also mean things other than sharing.

Extra badges appear alongside the sync icon in the specified order. Narrow columns prioritize sync and Windows sharing, then show as many extras as fit. When all extras are hidden, hover over the sync icon to read their details. Sync icons measure 16 DIP at standard zoom and scale with the list, with about 2 DIP between icons.

**Box selection.** Names highlight as their rows intersect the box. Hold the pointer at the top or bottom to scroll automatically. Release to finish. The status bar updates the selection count and total file size.

**Dragging files.** Starting from a selected name transfers the entire selection. Starting from an unselected name transfers only that item. Internal drags default to a move on the same drive and a copy across drives. The mode is determined on release. Ctrl requests a copy. Across drives, Shift falls back to copying in a list and is rejected on a tab. Tabs also reject Alt, right-button and Ctrl+Shift drops.

Hover over a folder name to target that folder. Release on a different tab heading to target its folder. Hover for about 0.7 seconds to switch tabs and choose a subfolder. File names, other columns and empty list space target the displayed folder.

Dragging outside the window hands control to Windows. The receiving app can copy or move if supported. Releasing during preparation cancels. Files from Windows File Explorer go to the highlighted folder or tab. Ctrl and Shift work as above. Without modifiers, the sender's preference applies if provided, otherwise the default is move on the same drive and copy across drives. Drops are rejected for actions the sender disallows, link creation or a changed destination.

<a name="guide-external-drag-drop"></a>

### Transferring files between apps

Use Ctrl to request a copy. The Rust app accepts moves only on the same drive. Checking the original files can delay accepting an incoming move. Wait until the target is ready or copy and verify the contents. Alt-drag doesn't create shortcuts.

If another app only copies the files, the originals may remain. Fast Explorer never deletes them based on a result notification alone. Undo changes made by another app in that app.

**Column sizing.** Auto-fit uses the heading and visible rows. For a long name off screen, scroll it into view and double-click the column edge. All tabs share visible columns and order. Manual and auto-fit widths are saved per folder across tabs and restarts. Scroll horizontally if the columns don't fit.

Name can shrink to 24 DIP. Renaming temporarily makes room for input. Fast Explorer stores fractional widths for up to 10,000 recently visited folders. Check notifications if it can't read the store.

Right-click a heading to reset just this folder's widths. This restores shared WPF widths if present, otherwise the defaults. At standard text size, Name is 350 DIP, Size 100, Type 90, Last modified 200 and Tags 150. Split view keeps these widths. OneDrive Status defaults to 56 DIP for three icons. Resetting visible columns and order affects all tabs but keeps saved widths.

Shared column order and visibility go to `window_settings.json`, folder widths to `folder_column_widths.db` and Rust-specific data to `columns-v1.txt`. Reads and writes retry a limited number of times if another window or process is using the database.

In the Recycle Bin, you can also reorder or hide Original location and Date deleted. The tab reads shared widths. Your manual adjustments last for that Recycle Bin tab only.

<a name="guide-views"></a>

## View modes

Click or right-click the four-square toolbar button. Choose Details, List, Tiles, Large icons, Medium icons, Small icons or Content. The equivalent commands are `/view details`, `/view list`, `/view tiles`, `/view large`, `/view medium`, `/view small` and `/view content`.

Tiles shows name, size and modification time on three lines. Content shows one item per row with a large icon, name, size, modification time and extension. Names wrap to two lines. Folders display `<DIR>` and a blank extension.

Each tab saves its view. In icon and tile views, ↑ and ↓ move by row, ← and → by item. Box selection is available in Details. Even image files use Shell icons in the list.

<a name="guide-grouping"></a>

## Grouping the file list

From the toolbar view menu or an empty area’s context menu, choose **Group by** and pick name, type or modification time. Click a heading to expand or collapse in place. Use Select all on the group to select just its contents. Ctrl+A excludes collapsed items. Grouping is available in Details and clears when you switch views.

Opening the Windows Downloads known folder defaults to newest modification first. Refreshing or restoring a tab preserves a chosen sort order. Details groups Downloads by modification date, starting with recent periods such as Today, Yesterday, This week and Last week. Ordinary folders default to no grouping.

<a name="guide-preview"></a>

## Preview

Use **Preview** or Alt+P to open a pane on the right of the current tab. Drag the divider to resize it.

- Windows image codecs load the first frame and scale the longer side down to at most 800 pixels. For SVG files up to 2 MiB, Rust’s `resvg` creates a still image with an 800-pixel long side using standard Windows fonts. It skips linked and embedded images and runs no scripts. The SVG information indicates supported features and skipped images.
- Text preview accepts UTF-8 and BOM-marked UTF-16 or UTF-32. It shows up to the first 1,000 lines of files up to 10 MiB. Each page holds up to 128 KiB. Use **‹** and **›** or scroll past the bottom for the next page and above the top for the end of the preceding page. Page changes and truncation at the line limit have separate indicators. HTML and scripts appear as plain text.

Changing the selection cancels the previous request. Fast Explorer skips items Windows marks as online-only.

<a name="guide-settings"></a>

## Settings and help

Use the gear at bottom left to open Appearance, Files and tabs, Home, Shortcuts, Release history and other pages.

**Settings → About Fast Explorer** shows the current version and lets you copy the locations of the shared JSON files and Rust-specific settings. Both can point to the same place in an isolated profile. The Release history button below the version shows changes by version. See the [changelog](../CHANGELOG.en.md) for instructions and precautions.

**Back up saved shared JSON files** copies the existing `window_settings.json` and `favorites.json` unchanged to a new `backup-…` directory under the shared folder. It copies even damaged files. Unsaved drafts and databases aren't included. To recover, fully exit both versions, including any background WPF instance. Keep the current originals under other names, then restore only verified JSON files with the same names to the original shared folder.

**Language.** If unset, Fast Explorer follows the Windows display language and falls back to English. Under **General → Language**, choose Japanese, English, Simplified Chinese, Spanish, German, French, Korean or Hindi. The language saves immediately. Choose Yes at the restart prompt to save pending display changes too and restart with tabs and split view intact. No or Esc dismisses only the prompt. The language takes effect on the next launch.

The language applies to the in-app guide, release history, tag management, command suggestions, quoting and argument errors, the 20 theme color names, Recycle Bin restore and permanent delete confirmations, and undo and transfer results. Command names, real filenames and paths stay unchanged. All languages share color keys. Some results and errors still appear in Japanese. Fonts and complex-script rendering depend on your system.

**Saving settings.** Drag the empty area at the top to move Settings, drag the bottom-right corner to resize or double-click the top to restore its default size and center it. **Close**, × and Alt+F4 save display settings from every page together with the window size and position. Esc or a click outside discards unsaved changes. Use the Tags page to create, edit and assign tags in place. Confirmed tag changes and your language choice survive cancellation.

**Appearance.** The title bar, Settings, in-app dialogs, context menus and Shell extensions submenus share a palette. Light mode uses the chosen theme color. Dark mode has its own palette. Owner-drawn extension items, the classic Windows menu, Windows Properties and file pickers follow their providers.

The Rust app reads the WPF primary, secondary and tertiary colors and preserves fractional background opacity such as 12.5% when saving other changes. Windows contrast themes supply system colors for list text and backgrounds. The 20 theme colors are shared with WPF. Selecting a color while in dark mode switches to light. Choose system, light or dark mode, list density, horizontal and vertical grid lines, vertical tab insertion position and whether to show Windows history.

Under **Appearance**, browse for a background image or paste its full path. Set opacity and placement, then choose Close. Modes include fitting the window, filling it, original size, half height and tiling. There is no image by default. Setting opacity to 0% skips loading. Clearing the background leaves the file alone. Stored images are scaled down to a maximum long side of 2,048 pixels.

Multiple Rust windows have distinct colored borders. A single split window or one Rust window alongside WPF doesn't trigger them. Turn them off in Appearance.

**Files and tabs** shows date format samples and controls tab orientation and where to insert vertical tabs. Folders come first by default. Matching Windows File Explorer order puts files first in descending sorts. Changing only the order reuses the loaded list.

Compact, standard and roomy rows are 20, 24 and 30 units high. Changing density resets temporary zoom in each tab. Ctrl+0 returns to the chosen density's baseline. Shared settings live in `window_settings.json` and Rust-specific ones in `preferences-v1.txt`.

<a name="guide-inactive-tabs"></a>

## Refreshing inactive tabs

Under **Settings → General**, choose to keep refreshing, pause at a tab count or always pause until shown. By default, updates to hidden tabs pause at five tabs total across both panes. Choose a threshold of 2–100. This applies to ordinary folders on fixed drives. Resuming matches selected names so newly added rows aren't selected. Use F5 on network shares.

<a name="guide-vertical-tabs"></a>

## Vertical tabs and tab history

Use the button to the left of Minimize to switch tab orientation. After clicking a vertical tab, use ↑ and ↓ to move through headings and tabs, skipping collapsed contents. Enter or Space toggles a heading. Press Enter on a tab or Esc to return keyboard control to the list. Orientation is saved on normal exit.

Drag the right edge of vertical tabs to resize from 96 to 320 points, matching WPF. Double-click to reset to 180. Normal sessions store width and scroll position per pane. Narrow panes temporarily limit tab width to leave room for the files. For long names, the bottom horizontal scrollbar moves only text. Icons, locks and close buttons stay in place.

Ctrl+Tab and Ctrl+Shift+Tab skip collapsed groups. Closing the active tab at the end of a group selects the previous tab within that group if available. Right-click below vertical tabs to reopen a closed tab or change the tab layout.

The arrows next to the app name in the title bar retrace **tab selections** in the active pane. The history holds up to 100 entries and drops closed tabs. Use the arrows below the address bar for **folder history**.

Drag one tab name onto another to reorder. In either orientation, double-click the name to toggle locking. Right-click for locking, duplicating and closing other tabs or tabs on one side.

Dragging near the top or bottom of a long vertical strip scrolls automatically. Drop in the empty space at the end to place a tab after the last group without joining it. Hover over a folder tab to see its full path and tags.

Locked tabs come first and can be reordered among themselves. Navigating elsewhere opens a new tab after a successful load, leaving the locked location and folder history intact. Ctrl+W, middle-click, menu actions and bulk closing all leave locked tabs open. Unlock before closing.

A duplicate inherits the location, group, filter, sorting and scroll position. It starts unlocked with a fresh Back and Forward history.

To choose a closed tab, right-click **+** or click the clock in the title bar. Ctrl+Shift+T reopens the most recent one.

<a name="guide-tab-groups"></a>

## Tab groups

Right-click a tab and create a group from the tab group submenu. Preview one of seven colors or a custom color. Edit the name and color later if needed. Canceling the initial edit leaves the group with its default name and color. Use a tab's context menu to join or leave a group. Click the group heading to expand or collapse. Right-click it to edit, add a tab or ungroup without closing the tabs.

Drag a heading to reorder the whole group. In split view, drop it on the opposite strip or use the heading's command to move the group to the other pane. Locks stay in effect. A group can't switch panes while any member is loading.

Locked tabs come first within groups. Normal sessions save names, colors, membership and expanded states in either orientation.

<a name="guide-sessions"></a>

## Resuming a session

With multiple windows, Fast Explorer saves tabs and splits, window position, tab orientation and sidebar state separately. If a conflict warning appears, **Cancel** returns to work. Closing without saving preserves changes another window saved. Nonconflicting settings may already have been written.

If restoring a session blocks overwriting it, open the warning in the status bar.

- For missing groups, choose the repair option to back up the original settings and remove only references to groups that no longer exist.
- Saving current tabs to a separate folder writes recovered tabs and display state to `recovered-tabs-…` in the settings directory. Copy the path from the dialog. The original settings and next launch stay unchanged. To inspect the recovery, set `$env:FAST_EXPLORER_SETTINGS_DIR` to that folder in a separate PowerShell window before launching. Favorites and the tag database aren't copied.

After launching without arguments, normal exit saves tab order, locations, sorting, filters, text sizes, active tab, split and width ratio, sidebar state and window position, size and maximized state. See the [session format](interoperability/session-schema.en.md) for shared fields. Rust-specific state stays in `%LOCALAPPDATA%\FastExplorer.Rust\session-v1.txt`.

The next normal launch loads visible tabs first and others on first selection. If the left pane's active folder has a drive letter, uses Details sorted by name ascending and has no filter, loading can run alongside graphics initialization.

A new window opened with a folder argument neither restores nor overwrites this session. Earlier changes to the shared session by another window are preserved. Restarting restores preview width, grouping mode and scroll position, adjusted to the available range. File selections and expanded states of individual file list groups aren't saved.

<a name="guide-cut-paste"></a>

## Cut and paste

Ctrl+V during destination loading waits for the folder to open. Changing tabs, destination or clipboard cancels a pending paste. After refresh, Fast Explorer selects pasted items unless you have changed the selection, started typing or switched tabs.

Duplicating a file in place adds a copy suffix and then a number, for example `Report.txt`, `Report - Copy.txt` and `Report - Copy (2).txt`. If a name changes because another item appeared just before saving, Fast Explorer shows up to three final names.

You can also drag onto a destination tab or across panes. In Details, drop onto the folder name. A changed tab location, unconfirmed write access or a transfer into the folder itself or a descendant stops the operation.

Ctrl+X followed by Ctrl+V moves items to a different folder on the same drive. **Across drives it copies and keeps the originals.** For network locations, both server and share must match. Each source is assessed separately. Items pasted back into their original parent are skipped.

A cut requires an unambiguous move request. Pasting stops if both copy and move are specified or if only outdated private cut information remains. Copy or cut again in the source app.

Successfully moved items stop appearing dimmed and aren't pasted again from the same clipboard. Copies, skipped items and incompletely moved folders can be pasted again. The process keeps its own move record without changing another app's clipboard contents.

<a name="guide-conflicts"></a>

## Name conflicts at the destination

When pasting, dragging or filing encounters a file with the same name directly in the destination, compare sizes and dates and choose **Replace**, **Skip** or **Keep both**. Only Skip can proceed without complete comparison data. Esc cancels the entire transfer. If confirmed details have changed, the transfer stops.

Expand an entry with the triangle to compare paths. Details wraps long paths and shows both full paths, sizes and modification times. Use Tab to reach the button, Enter to open it and Esc to return with choices intact. Hover over a relative path in the list to see both full paths.

For matching folders, Fast Explorer checks only branches present on both sides. Typical limits are 512 entries and 150 ms, or up to 4,096 entries and 1.2 seconds between fixed drives. If a limit is reached, request **one additional comparison** before transferring, up to about 16,384 entries and 30 seconds. The comparison doesn't start a transfer. You can choose actions for checked branches even if the extra pass hits its limit.

After confirmation, Windows merges any folders not fully compared. Additional conflicts may appear. **The app can't undo Windows merges.** Even merging empty folders preserves existing destination contents. Unsafe links stop the merge. If ownership or permissions can't be reproduced, an in-app merge leaves the empty source folder in place and a Windows-managed move stops. Windows may ask again before replacement.

**Progress and errors.** The status bar tracks preparation, transfer and copy history recording. Percentages approximate the units reported by Windows. Cancel stops at the next available point. Completed transfers remain in place. If the source or its parent can't be rechecked immediately before transfer, the path appears. Errors inside folders are counted separately from failed selected items.

While an error is visible, open Details on the status bar for the first 128 item notifications from Windows and a count of the rest. Targets stopped before submission appear separately. Details aren't written to a file. Copies whose contents couldn't be verified can't be undone.

After pasting, items Windows confirms as completed are selected in display order and the first scrolls into view. Keep both uses the numbered names. Skipped or filtered-out items aren't selected.

A folder merged during a move remains at the source if anything was skipped or added. In-app merge moves stop if the folder itself has named data streams or its state can't be verified. Ctrl+Z can restore children recorded during an in-app merge, even in branches without matching files. Empty source folders are cleaned up only when permissions can be restored.

<a name="guide-permanent-delete"></a>

## Permanent deletion

Select items and press **Shift+Delete** to see the filename, folder name or selection count. Choosing Yes bypasses the Recycle Bin. **Ctrl+Z cannot undo this.** Use Delete for the Recycle Bin.

The default is **No**. Pressing Enter without changing it, Esc, Alt+F4 or clicking outside cancels. Permanent deletion doesn't start while renaming or typing in the filter.

Deleting a folder deletes its contents. Symbolic links and junctions are removed without following their targets. An item or parent replaced during confirmation prevents deletion of that target. Locks or permissions may prevent some deletions. Already deleted items are not restored. Counts refer to selected items.

<a name="guide-history"></a>

## Undo and redo

Ctrl+Z undoes and Ctrl+Y redoes recorded actions. While editing a name or other text, Ctrl+Z edits text. **Each window shares up to 50 actions across both panes**, covering creation, copying, renaming, recycling and moves within a volume, including numbered Keep both moves. Operations completed in the other pane during undo or redo join history afterward. Restarting clears history.

Fast Explorer checks identity, creation and modification times, size and attributes. It never overwrites an item occupying the original path. Replacing an ancestor anywhere from the root to the parent also stops the operation. Links, replacements and items whose identity can't be verified before and after an action aren't recorded. If part of an undo fails, only successes can be redone. Restored items visible in the active list are selected in the tab where you acted.

**New items.** For a newly created folder or empty text file, undo an immediate rename first, then press Ctrl+Z again to undo creation. This includes `/mkdir` and `/touch`. A file with new contents, a folder with children or an item with named streams can't be removed this way. Ctrl+Y recreates it if the name is free. Press again to redo the rename.

**Copies.** New copies, including Keep both and renamed `/copy` results, are recorded in a temporary destination folder before becoming visible. Undo checks file IDs, attributes and SHA-256 hashes of contents and named streams. A changed or added item leaves that folder in place. Redo verifies the source content and structure and requires the original destination name to be free. Source tags aren't copied.

The usual recording limit per operation is 4,096 entries including named streams and 256 MiB total. For an over-limit or incomplete estimate, you can extend just that operation to 16,384 entries and 1 GiB. Reading copied data for verification takes extra time. Folder descendants count toward the total, and the extension is available even for a single folder.

Before transfer, fixed-drive folder estimates have a budget of about 150 ms. Incomplete estimates for network locations, offline items or links are distinguished from confirmed overflows. A single item known to exceed even the extended limit gets a notice without the extension option. If any entry in a folder is changed or locked and can't be checked, undo never starts deleting that folder.

Read-only items, links, unverifiable items and over-limit items can still be copied without history. Fast Explorer reports recorded and excluded counts and up to three excluded paths. **If nothing was recorded, Ctrl+Z targets the preceding recorded action.** Replacements and Windows-managed folder merges are excluded. The app shows where any uncommitted temporary data remains.

**Moves to the Recycle Bin.** Fast Explorer checks the target and parent and stops if an item was replaced after confirmation opened. Even after partial failure, history records successes with a confirmed Windows notification and destination identifier. Undo verifies the same entry in the Recycle Bin and requires the original name to be free. If the result is slow, the app rechecks instead of restoring twice. Redo verifies the restored item's identifier, attributes and parent.

**Merged folders.** If Rust cleaned up empty parents during a merge, undo recreates them from the top down before moving children back. A conflicting parent name blocks that branch. Parents with individual permissions or disabled inheritance stay at the source. Recreated parents recover their creation time. Children return only if owner, group and permissions match the originals. Permissions are never rewritten.

<a name="guide-recycle-bin"></a>

## Recycle Bin

Open the Recycle Bin from Quick access on Home or from the sidebar if pinned, including pins from WPF. A click opens it in the current tab, a middle-click in a new one. Back and Forward work here. Going up opens Home.

The default order is most recently deleted first, respecting your folder ordering preference. Click Name, Original location, Date deleted, Size, Type or Last modified to sort without losing the selection. Click again to reverse. Missing modification times fall back to deletion times. Right-click empty space away from rows and scrollbars to refresh.

- Navigate with ↑, ↓, PageUp, PageDown, Home and End. Hold Shift to select a range.
- Type the start of a name to jump to a match in display order. Repeat the same character to cycle through matches.
- Use Ctrl+click, Shift+click or Ctrl+A for multiple selection. Drag from outside Name or from empty space to select a box. Hold Ctrl to add to the selection. Esc cancels a drag or otherwise clears the selection.

Drag names to Windows File Explorer or another app. Preparation first verifies that all selected items are still in the Recycle Bin. Releasing the button or changing the selection during preparation cancels the drag.

Press Enter to confirm restoration. The buttons and context menu also offer restore and permanent deletion. **In the Recycle Bin, both Delete and Shift+Delete ask to delete permanently.** No is selected initially. Esc closes only the confirmation. **Yes permanently deletes the selected items without another prompt or undo.**

Even restoration from the context menu asks for confirmation. Before asking Windows to proceed, Fast Explorer matches each item by Shell identifier and details. All identifiers must be distinct and all targets must still match. If another app has restored or deleted one, refresh and select the remaining items again.

An existing file or folder with the same destination name isn't overwritten. The conflicting item stays in the Recycle Bin. If several selected entries have the same original path, only the first in processing order is restored. Resolve the conflict before retrying the rest.

The app reports the number restored or permanently deleted. If it can't verify that a restored file matches the original, check the original location before retrying.

After reloading, any selected items still present are reselected and the first is brought into view. A failed reload preserves the selection and disables restoration and permanent deletion until refresh succeeds. Unreadable entries are counted and excluded from actions. Visible Recycle Bin tabs refresh when focus returns or another tab or pane changes the contents. Refresh waits for any operation or confirmation to finish.

<a name="guide-touchpad"></a>

## Touchpad navigation

On Windows 11 24H2 or later, enable two-finger swipes under **Settings → General**. This is off by default. Put the pointer over the target list and swipe right on a precision touchpad to go back or left to go forward. Lift your fingers when the arrow is highlighted. Reverse the gesture to cancel. Navigation is disabled during text input and while dialogs are open.

On supported systems, test registration with `cargo test --release --bin FastExplorer register_and_release_touchpad -- --ignored`. Fast Explorer uses Microsoft's APIs for [input registration](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/registertouchpadcapable) and [touch contact positions](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/getpointertouchpadinfo). Unsupported systems keep normal input handling.

<a name="guide-exit"></a>

## Closing the window and exiting

Click the main window's close button or press Alt+F4 to save the session and exit. Wait for pending file operations and settings confirmations. Other windows remain open. The next launch starts a new process.

The WPF fast restart option affects only WPF. Rust has no background switch and neither changes nor adds `KeepRunningInBackground` in shared settings. Before updating, fully quit any older Rust version still running in the notification area using its own menu.

<a name="guide-home"></a>

## Home and history

Click a heading to collapse Quick access, This PC, Network locations or Recent files. Click an item to open it or middle-click a folder for a new tab. Use the user folder entry to open your profile. Network locations lists mapped drives and Network.

Quick access shows favorite standard folders and the Recycle Bin first, followed by other pins and recent folders without duplicates.

This PC shows capacity bars for fixed drives with known sizes. Removable drives and RAM disks get bars if capacity is quickly available after the list opens. Hide Network locations through its menu and re-enable it under **Settings → Home**.

**Network** groups computers, scanners, printers, other devices and multifunction devices found by Windows. Click a heading to collapse a category. Opening a device invokes the Windows action without replacing your current tab. Enter `\\server` in the address bar to list that computer's shares. Right-click a device, computer or share to open or copy its path. Right-click empty space to refresh.

Lists of devices, computers and shares are reused for 15 seconds. F5 fetches them again. Up to two searches run concurrently. Tabs viewing the same location share results. After 45 seconds a search stops waiting and shows partial results with a warning. An interrupted refresh also keeps previously displayed items. Retry with F5. Loading inside a share has the same 45-second wait. A failed connection preserves the previous list and history. Late Windows results can't replace the view.

**Settings → Home → Quick access** remembers 1–10 recent folders, with 10 by default. Frequently opened folders rank first. Recent use breaks ties. For older WPF histories containing only paths, opening another folder starts tracking counts while preserving the earlier order. Unreachable folders temporarily disappear from Home but stay in history. Reopen Home or press F5 after reconnecting.

Recent files combines app history and Windows Quick access for up to ten entries. Managing and clearing history on Home affects only app history. Windows history and actual files remain intact.

Expand a drive to load one level of subfolders. The final tab remains visible until you close the window.

[Back to top](#guide-top) · [README](../README.en.md)
