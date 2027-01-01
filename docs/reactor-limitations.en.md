# Windows Reactor 0.100.0 investigation

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.en.md) · [Architecture and roadmap](architecture.en.md) · [Shared data format](interoperability/README.en.md)

> This record covers the earlier Windows Reactor build (`4826d90`). The current version uses [egui and eframe](architecture.en.md). The Windows App Runtime requirements below apply only to the earlier build.

We pinned the published Cargo crate `windows-reactor 0.100.0`. Its `.cargo_vcs_info.json` points to Microsoft commit `a57cc321bfdbac6bb98c488ba49f399da8fcb98a`. Features such as `window_frame` differ on the development branch. [Published API](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [Samples at the matching revision](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| Area | Choice in 0.100.0 |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Define a typed Message on the Component and wire up control events through ViewContext. |
| Background work | `spawn_background_with_rejection` and `CancellationToken` |
| WindowRef | The public interface focuses on opening and closing windows. It cannot retrieve a raw HWND or arbitrary XAML objects. |
| TitleBar, TabView and toolbar | Native controls for the title and tabs. A Grid and Buttons reproduce the WPF toolbar layout. In rows and the toolbar, click targets overlap icons and text so button padding cannot clip the content. |
| NavigationView and SplitView | SplitView allows more flexibility in arranging content and the navigation pane. |
| TreeView | Version 0.100.0 reports item invocation. Expansion buttons at each level lazily load child folders. |
| ListView, ItemsRepeater and VirtualSource | The published ListView cannot take a VirtualSource. An ItemsRepeater sits in a ScrollViewer of bounded height. The app manages selection. |
| BreadcrumbBar | Native breadcrumbs navigate to ancestors. Click notifications return display text, so labels distinguish ancestors with identical names. Navigation uses the original PathBuf. |
| KeyAccelerator | Ctrl+R uses the public API. Restricted key and modifier support requires a Win32 hook limited to the app’s UI thread for Ctrl+T and similar shortcuts. |
| Context menus | This Reactor version opens menus on a normal click. File rows use a Win32 pop-up menu for right-clicks. Additional Shell extension menus registered by Explorer are outside the prototype’s scope. |
| Drag and drop | A Reactor Border passes received StorageItems to Shell copy. The prototype accepts drops from Explorer and other applications. |
| Light and dark modes, Mica | `WindowVisuals` requests Mica. `on_color_scheme` switches between WPF default palettes. Opaque lists and action bars are unaffected by the backdrop. |
| Deployment | Framework-dependent. The bundled 0.100.0 metadata requires at least x64 Runtime 2.4.0. The matching version also supports self-contained deployment through `windows-reactor-setup::as_self_contained`. |

The background work and virtualization designs follow `virtual/src/lib.rs` and `samples/examples/async_state.rs` at the pinned commit. The published framework does not expose native elements. Custom COM bindings and solutions relying on Reactor internals are outside the roadmap. [Virtualization sample](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [Runtime deployment instructions](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Matching Explorer still required work on arbitrary Shell extension menus, per-file overlays and thumbnails and screen reader announcements for selections. We verified Home and End scrolling, Ctrl+A, Ctrl+T, Ctrl+W, Ctrl+Tab and Esc during rename on Windows. End-to-end clipboard operations with Explorer, Recycle Bin operations and drops were unverified on a real system.
