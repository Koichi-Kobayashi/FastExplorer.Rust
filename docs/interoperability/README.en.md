# Sharing data between the WPF and Rust versions of Fast Explorer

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

[README](../../README.en.md) · [Architecture and roadmap](../architecture.en.md) · [Notes on the earlier Windows Reactor version](../reactor-limitations.en.md)

This directory contains the shared specifications. They cover Windows 11 x64 and development builds based on WPF `6dd0b8c` and Rust `7e6308f`.

**Use isolated profiles for evaluation at this stage.** A normal Rust launch reads and writes existing WPF settings and databases. The FastExplorer repository already includes the WPF changes. Use the [reproduction patch](wpf.patch) to make a test copy from the baseline commit. Do not reapply it to a working tree that already contains the changes. Older WPF builds do not participate in shared conflict handling or standby coordination. Review [deployment and rollback](compatibility-policy.en.md) before running both versions with real data.

| What you need | Reference |
|---|---|
| Initial implementation and the original test and measurement results | [Implementation and verification report (Japanese)](report.md) |
| Locations, properties, defaults, unknown fields, history and locking | [Settings and favorites](settings-schema.en.md) |
| Tabs, groups, split panes and save conflicts | [Sessions](session-schema.en.md) |
| Tables, types, constraints and seed data | [SQLite](sqlite-schema.en.md), [tag DDL](data-v1.sql), [column width DDL](widths-v1.sql) |
| Locks, WAL, connections and migration | [Concurrent access](sqlite-concurrency.en.md), [SQLite build details](sqlite-options.txt) |
| Choosing the implementation, request format, IPC and failure handling | [Launch protocol](launch-protocol.en.md) |
| Closing windows, signaling WPF and Windows sign-in | [Rust exit and WPF standby](resident-process.en.md) |
| Reproducing the tests and scenarios still to verify | [Test matrix (Japanese)](test-matrix.md) |

## Launch without using real data

Prepare the test executables using the [build and verification instructions (Japanese)](test-matrix.md), then create a fresh profile as shown below. These commands launch local test builds. The development launcher leaves application preferences and Windows startup registration untouched.

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

To test session restoration, omit `-Folder`. Rust starts an independent process with or without `-NewWindow` and exits when the window closes. Enabling fast restart in WPF does not put Rust into standby.

Both processes use the same FAST_EXPLORER_SETTINGS_DIR. Keep all file operations inside the test folder. Isolating the settings directory does not restrict OS file access.
