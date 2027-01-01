<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

<p align="center">
  <img src="docs/readme/cover.png" width="100%" alt="Fast Explorer — A Rust file manager for Windows 11">
</p>

<p align="center">
  <strong>Keep your go-to folders in tabs and see the source and destination side by side.</strong><br>
  Fast Explorer is a file manager for Windows 11 that we’re building in Rust.
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>Download or build</strong></a> ·
  <a href="docs/guide.en.md">User guide</a> ·
  <a href="CHANGELOG.en.md">Changelog</a> ·
  <a href="docs/performance.en.md">Benchmarks</a> ·
  <a href="docs/feature-matrix.en.md">WPF porting progress</a>
</p>

> [!IMPORTANT]
> **If you use the WPF version**, the Rust app shares its settings, favorites, tabs, tags, and column widths with the WPF app by default. The published WPF version doesn’t yet guard against conflicting writes. Quit the WPF app completely, including any instance running in the background, and back up your settings. For your first run, [use a separate test profile](#try-it).

The shared data specification and detailed audit reports are in Japanese.

## Group tabs by project

Group your shoot locations under “A Trip to Shinshu” and your editing and print delivery folders under “Autumn Photo Book.” Right-click a tab to give the group a name and a color, then click its heading to collapse the whole group.

<img src="docs/readme/en/tabs.jpg" width="100%" alt="Fast Explorer in light mode with blue and orange vertical tab groups beside a list of photos from Kamikochi">

Use the arrows in the title bar to retrace your steps through the tabs you visited. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>T</kbd> to reopen a closed tab with its filter and scroll position intact. [Working with tabs](docs/guide.en.md#guide-vertical-tabs)

## Open two folders side by side

Keep your photos in view on the left. On the right, find the folder where you’ll put the finished book files for the printer. Each pane has its own tabs, navigation history, and selection.

<img src="docs/readme/en/split.jpg" width="100%" alt="Fast Explorer in dark mode with photos from Kamikochi in the left pane and production files for the photo book in the right pane">

Use the split view button on the toolbar to switch between one and two panes. As you drag a file to the other pane, hold <kbd>Ctrl</kbd> to copy it or <kbd>Shift</kbd> to move it on the same drive. If you drop a file from another drive into the Rust app’s file list, it’s copied even if you hold <kbd>Shift</kbd>. [Split view and separate windows](docs/guide.en.md#guide-split-view)

## Try the keyboard shortcuts

| Task | Shortcut |
| --- | --- |
| Show only JPG photos | Press <kbd>Ctrl</kbd> + <kbd>F</kbd> and type `*.jpg`. Press <kbd>Esc</kbd> to clear the filter. |
| Preview images or text | Press <kbd>Alt</kbd> + <kbd>P</kbd> to open the preview, then use <kbd>↑</kbd> and <kbd>↓</kbd> to browse files. |
| Move an item to a folder you use often | Select one item and press <kbd>Space</kbd> twice. Choose a destination and press <kbd>Enter</kbd>. |
| Rename a file and keep its extension | Press <kbd>F2</kbd> to edit the name in place. Press <kbd>Enter</kbd> to confirm or <kbd>Esc</kbd> to cancel. |
| Extract ZIP or 7z archives | Press <kbd>Ctrl</kbd> + <kbd>E</kbd> to choose a destination or <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd> for smart extraction. |
| Sort only the right pane by date modified | In split view, run `/R sort date`. Use `/help` for the full command list. |

[All keyboard shortcuts](docs/guide.en.md#guide-shortcuts) · [Color-coded tags](docs/guide.en.md#guide-tags) · [Git status](docs/guide.en.md#guide-overlays) · [Undo and redo](docs/guide.en.md#guide-history) · [Themes and background images](docs/guide.en.md#guide-settings)

<a id="benchmarks"></a>

## Opening a folder with 100,000 items

Fast Explorer scans and sorts files in the background and draws only the rows that fit on screen. We measured what happens when you restore a session with a folder of 100,000 items open.

<table align="center">
  <tr>
    <th>File enumeration</th>
    <th>Sorting</th>
    <th>Launch request to render log</th>
    <th>Rows prepared for the first frame</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 rows</strong> / 100,000 items</td>
  </tr>
</table>

We tested a Release build of the Rust app at commit `2ff73ad` on Windows 11 x64, with one tab in Details view and Shell icons enabled. Times are medians across five warm starts. The render log records when the app finishes preparing the drawing commands. It doesn’t measure when the window appears on screen or when it’s ready for input.

The main process had a median working set of **151.4 MiB**. We haven’t yet completed a comparison with the latest WPF version under the same conditions. [Test setup, full results, and how to reproduce them](docs/performance.en.md#100k) · [Measurements before and after enabling shared settings](docs/performance.en.md#shared-settings)

<a id="try-it"></a>

## Try it out

### [v0.4.0 Pre-release](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

Download `FastExplorer.exe`, open a new PowerShell window in the download folder and run the commands below. This keeps your test settings separate. File operations still affect real files, so use copies. Close this PowerShell window when you finish.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### Development environment

- Windows 11 x64 and a graphics driver that supports OpenGL
- Visual Studio Build Tools with the **Desktop development with C++** workload, the MSVC x64 toolset, and the Windows SDK
- rustup and [Rust 1.100.1](rust-toolchain.toml)
- PowerShell 7 for the steps below and the benchmark scripts

### Build and run for the first time

Run these commands from the repository root. They create a separate settings folder and an empty working folder under `measurements`, then use the [development launcher](scripts/Start-Interop.ps1) to open the Rust app in a new window.

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "Build failed" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

To restart with the same settings, run the last line again in the same PowerShell session. A separate profile isolates your settings only. Changes you make to files in the app still affect the originals. [Before using both versions](docs/interoperability/README.md)

<details>
<summary><strong>Run on a clean installation of Windows 11</strong></summary>

Copy `target\release\FastExplorer.exe` to a PC with an OpenGL-capable graphics driver. You don’t need to install the Windows App Runtime, .NET, or Rust on that PC.

Double-click the executable to launch normally and read and write shared data in `%LOCALAPPDATA%\FastExplorer`. To choose the initial folder, run `& .\FastExplorer.exe 'C:\Work'` in PowerShell.

Fast Explorer prefers Segoe UI for Latin letters and numbers and Yu Gothic UI for Japanese. If you don’t have Japanese fonts installed, add them in Windows language settings. If Yu Gothic UI is unavailable, the app looks for Meiryo UI and then MS UI Gothic. Emoji are monochrome.

</details>

<details>
<summary><strong>Run quality checks and build for a specific target</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

Specifying the target puts the executable in `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`. The included scripts use `target\release\FastExplorer.exe`, which is where Cargo puts it when you omit the target.

</details>

## About the project

[Release instructions](docs/release.md) · [PowerShell release script](scripts/Publish-Release.ps1)

We’re porting [Fast Explorer for WPF](https://github.com/Koichi-Kobayashi/FastExplorer) to Rust while keeping the controls familiar. The interface uses [egui](https://docs.rs/egui/0.38.1/egui/) and [eframe](https://docs.rs/eframe/0.38.1/eframe/) with OpenGL rendering. File operations and context menus integrate with the Windows Shell.

[Architecture and roadmap](docs/architecture.md) · [Feature matrix](docs/feature-matrix.en.md) · [Shared data format](docs/interoperability/README.md) · [Notes on the earlier Windows Reactor version](docs/reactor-limitations.md)

[MIT License](LICENSE)
