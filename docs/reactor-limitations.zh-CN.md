# Windows Reactor 0.100.0 调研

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.zh-CN.md) · [架构设计和路线图](architecture.zh-CN.md) · [共享数据规范](interoperability/README.zh-CN.md)

> 本文记录了对使用 Windows Reactor 的旧版（`4826d90`）的调研。当前版本使用 [egui 和 eframe](architecture.zh-CN.md)。下文的 Windows App Runtime 要求仅适用于旧版。

依赖固定为 Cargo 上发布的 `windows-reactor 0.100.0`。已发布 crate 中的 `.cargo_vcs_info.json` 指向 Microsoft 的提交 `a57cc321bfdbac6bb98c488ba49f399da8fcb98a`。开发分支中的 `window_frame` 等与发布版不同。[公开 API](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [对应提交的示例](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| 项目 | 0.100.0 中的选择 |
| --- | --- |
| Component、ComponentContext、ViewContext、Message | 在 Component 中定义带类型的 Message，通过 ViewContext 绑定控件事件 |
| 后台处理 | `spawn_background_with_rejection` 和 `CancellationToken` |
| WindowRef | 公开接口主要用于打开和关闭窗口。没有获取原始 HWND 或任意 XAML 对象的公开 API |
| TitleBar、TabView、工具栏 | 标题和标签页使用原生控件。按 WPF 版布局用 Grid 和 Button 构建工具栏。在列表行和工具栏中，将点击用的按钮与图标或文本叠放，防止按钮内边距造成裁切 |
| NavigationView、SplitView | 为了灵活布局内容和导航窗格，采用 SplitView |
| TreeView | 0.100.0 可以接收项目调用事件。每个层级设置展开按钮，展开时才获取子文件夹 |
| ListView、ItemsRepeater、VirtualSource | 发布版的 ListView 无法设置 VirtualSource，因此将 ItemsRepeater 放在高度有限的 ScrollViewer 内。由应用管理选择状态 |
| BreadcrumbBar | 用原生面包屑导航移至上级目录。由于公开 API 的点击通知返回显示文本，需用显示标签区分同名层级，实际导航使用原始 PathBuf |
| KeyAccelerator | Ctrl+R 使用公开 API。由于可用的按键及修饰键有限，Ctrl+T 等使用仅针对本应用 UI 线程的 Win32 钩子 |
| 右键菜单 | 此版 Reactor 的菜单通过普通点击打开，因此右键单击文件行时使用 Win32 弹出菜单。不包含资源管理器注册的其他 Shell 扩展菜单 |
| 拖放 | 将 Reactor 的 Border 收到的 StorageItems 交给 Shell 复制。原型实现了接收从资源管理器等处拖入的项目 |
| 浅色／深色、Mica | 用 `WindowVisuals` 指定 Mica。通过 `on_color_scheme` 切换 WPF 版的默认颜色。不透明的列表和操作栏不受背景影响 |
| 分发 | 依赖框架。根据 0.100.0 附带的元数据，最低要求为 x64 Runtime 2.4.0。同一版本可通过 `windows-reactor-setup::as_self_contained` 选择自包含分发 |

后台处理和虚拟化的实现参考了固定提交中的 `virtual/src/lib.rs` 和 `samples/examples/async_state.rs`。框架发布版不提供对原生元素的访问，这限制了集成范围。路线图未包含依赖自定义 COM 绑定或 Windows Reactor 内部结构的方案。[虚拟化示例](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [运行时分发步骤](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

要达到资源管理器同等的功能水平，还需进一步实现和验证任意 Shell 扩展提供的右键菜单、各文件的叠加图标和缩略图，以及选择状态的朗读辅助功能。已在实机上验证 Home／End 滚动、Ctrl+A、Ctrl+T／W／Tab 以及重命名时的 Esc。与资源管理器之间的剪贴板操作、回收站和拖放的完整流程尚未在实机上验证。
