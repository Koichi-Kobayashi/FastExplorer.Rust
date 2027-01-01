# Launch requests v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

[Selecting an implementation and passing arguments](#launch) · [Argument reference](#arguments) · [Communication by implementation](#ipc) · [Limits of the guarantees](#limits)

<a name="launch"></a>

## Selecting an implementation and passing arguments

The development launcher [Start-Interop.ps1](../../scripts/Start-Interop.ps1) reads the isolated profile’s `launch.json` for `{"DefaultImplementation":"WPF"}`. Accepted values are WPF and Rust. Without a file it defaults to WPF. An explicit -Implementation wins. Unknown values are never interpreted as executable paths. A shared production launcher that reads this file, a settings UI for it and Store distribution are outside this scope.

```text
--fast-launch-v1 WPF|Rust <32-digit hexadecimal GUID> Open|NewWindow [absolute folder path]
```

- Pass arguments separately. A target mismatch, invalid v1 argument or relative path gives exit code 2. The request ID is diagnostic only and does not persistently deduplicate requests. There is no automatic fallback to another implementation.
- WPF `Open` looks for a waiting WPF instance. On acceptance the caller exits, so its process ID differs from the one displaying the window. A missing instance, rejection or communication failure opens a fresh window. `NewWindow` skips forwarding.
- Rust starts a separate process for both `Open` and `NewWindow`, just as it does without arguments or with a folder path. Internal operations such as transferring tabs and changing language have dedicated entry points. Version 1 does not forward file execution, associations, arbitrary commands or update requests.

<a name="arguments"></a>

## Argument reference

| Purpose | WPF | Rust |
| --- | --- | --- |
| Normal launch | No arguments or a folder. Can reuse a waiting WPF window. | Same arguments, always an independent process. |
| Development launcher | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| Open a tab in another window | `--single-tab [location] [--position X,Y]` | Also accepted. Defaults to Home when the location is omitted. Leaves the normal saved session untouched without restoring it. |
| Internal Rust tab transfer | Unused | `--receive-tab [--position X,Y]` plus standard input. Coordinates are physical pixels. |
| Rust language restart | Unused | `--restart-window` plus standard input |
| Resume after a Store update | `--store-restart` | `--rust-store-restart-v1` with a dedicated restart ticket. Rejects WPF tickets. |
| Standby at sign-in | `--startup-task` | Rejected |
| Helper processes | `--shell-overlay-worker` | `--shell-icon-worker` and `--network-worker`. Rejects the WPF argument. |

`--single-tab` provides compatibility with internal WPF calls. Rust accepts only absolute drive or UNC paths and recognized virtual paths. Duplicate locations, unknown flags, device paths and invalid coordinates yield exit code 2. Positions allow negative and fractional coordinates. System DPI converts WPF logical coordinates to physical pixels, fitting the window on the nearest display. A standalone `--position` is rejected. A normal launch needs no internal flags.

<a name="ipc"></a>

## Communication by implementation

The launch arguments are shared. Only WPF communicates with a standby window to reuse it at launch.

**WPF** checks processes with the same name and Windows session for a signaled `Local\FastExplorer.Resident.{scope}.{pid}` event. To derive scope, join the SID string, session number and uppercase absolute executable path with vertical bars. Only when a test directory is set, append a vertical bar and its uppercase absolute path. Use the first 24 uppercase hexadecimal digits of SHA-256 over the UTF-8 bytes.

The pipe name is `FastExplorer.Resident.{scope}.{pid}`. It uses CurrentUserOnly, with 150 ms to connect, 2 seconds overall for the sender and 1.5 seconds for the receiver. A four-byte signed little-endian length precedes up to 32,768 payload bytes. The first two bytes specify version 1 and path presence (0/1). The rest is UTF-8. A one-byte reply of 1 accepts and 0 declines. Existing shell: and tag: handling stays within WPF for this protocol.

**Rust** signals a waiting WPF instance on the same profile through the [`.Retire.WPF` event](resident-process.en.md) only after the main window first displays successfully. WPF decides whether to exit. Transferring tabs to an open Rust window uses a separate channel from both this signal and launch requests.

<a name="limits"></a>

## Limits of the guarantees

The boundary is the same user, session and profile. An event alone does not establish the sender’s signature. Tests are incomplete for other users connecting, impersonation by a process of the same user, PID reuse and lost replies. A lost reply just after WPF accepts can cause duplicates. A production launcher needs receiver-side request ID tracking, result lookup and checks of the sender token, package identity and permissions. Do not retry on the legacy protocol as it stands.
