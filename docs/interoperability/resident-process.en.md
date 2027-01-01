# Rust exit and WPF standby

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.en.md) · [Shared data format](README.en.md)

## Starting and closing Rust

A normal launch, a folder argument and [v1 launch requests](launch-protocol.en.md) with `Open` or `NewWindow` each open a window in a separate process. Launches are never forwarded to an existing window. Windows close independently. When a window closes, its process finishes saving under the [session rules](session-schema.en.md) and exits. Rust does not minimize to the notification area, wait while hidden or prelaunch at sign-in.

In `window_settings.json`, `KeepRunningInBackground` belongs to WPF alone. Rust preserves `true`, `false` or an absent key. It never waits in the background, even when the legacy Rust file `preferences-v1.txt` still contains `resident=true`.

## Signaling WPF on the same profile

1. A compatible WPF build owns one mutex per user, Windows session and settings location only while hidden in standby. It creates an auto-reset event named `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF` to decide when to exit. SID is the uppercase hexadecimal form of the binary user SID. The hash is the [settings save protocol](settings-schema.en.md) path identifier for `window_settings.json`.
2. Rust [opens and signals the existing event](../../src/interop/launch.rs) once, when the main window is first displayed successfully. Rejected arguments, failures before display and startup benchmarks skip the signal. A missing listener or unsupported notification does not block startup. Rust neither acquires the standby slot nor creates a new event or waits for WPF to exit.
3. After notification, WPF uses its Dispatcher to recheck ownership of the same standby slot and ensure the window remains hidden. WPF exits normally only if still waiting and neither updating nor shutting down. Visible, restored or newly reassigned windows stay open.

This signal guarantees neither window handoff nor write exclusion. See the [compatibility policy](compatibility-policy.en.md) for different settings paths and switching from older WPF builds without event support. Even if older WPF builds look for a reverse `.Retire.Rust` event, current Rust builds do not create one.

## WPF fast restart and Windows sign-in

WPF `Open` can connect to a waiting instance of the same WPF app. Redisplay, failed notification icon registration and exit release the standby slot. The preview icon may remain after redisplay, so count icons and standby owners separately.

In WPF’s `FastExplorer.Msix/Package.appxmanifest`, `FastExplorerStartup` is disabled by default. Only WPF uses `--startup-task` and scheduled prelaunch. Rust rejects this argument.
