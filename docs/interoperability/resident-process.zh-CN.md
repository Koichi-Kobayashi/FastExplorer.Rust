# Rust 版退出和 WPF 版待机

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

## Rust 版的启动和退出

Rust 版无论是正常启动、指定文件夹，还是接收[启动请求 v1](launch-protocol.zh-CN.md) 的 `Open` 或 `NewWindow`，都会在独立进程中打开窗口。启动请求不会转发给已有窗口，各窗口可以分别关闭。关闭窗口时，按[会话保存条件](session-schema.zh-CN.md)完成保存，然后结束该进程。Rust 版不会最小化到通知区域、隐藏待机或在登录时预启动。

`window_settings.json` 中的 `KeepRunningInBackground` 是 WPF 版专用设置。Rust 版原样保留 `true`、`false` 或键缺失的状态。即使旧 Rust 版的 `preferences-v1.txt` 中还留有 `resident=true`，也不会待机。

## 通知使用同一配置文件待机的 WPF 版

1. 支持此机制的 WPF 版仅在隐藏待机期间为每个用户、Windows 会话和设置保存位置的组合持有一个 Mutex，并创建用于判断是否退出的自动重置事件。事件名称为 `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF`。SID 是用户 SID 的二进制数据的大写十六进制表示。hash 使用与[保存设置](settings-schema.zh-CN.md)时相同的 `window_settings.json` 路径标识符。
2. Rust 版启动后，仅在主界面首次成功显示时[打开已有事件并发送一次通知](../../src/interop/launch.rs)。参数被拒绝、显示前失败或测量启动性能时不发送通知。即使没有待机实例或不支持通知，也会继续正常启动。Rust 版不占用待机名额、不新建事件，也不等待 WPF 版退出。
3. 收到通知后，WPF 版在 Dispatcher 中重新确认自己仍占用同一待机名额且处于隐藏状态。仅在仍处于待机状态且尚未进入更新或退出流程时，WPF 版才会自行正常退出。正在显示、已经恢复或已切换到另一次待机的窗口不会退出。

该通知不保证窗口转移或写入互斥。设置路径不同或从不支持此事件的旧 WPF 版切换时，请参阅[兼容性策略](compatibility-policy.zh-CN.md)。即使旧 WPF 版查找反向的 `.Retire.Rust`，当前 Rust 版也不会创建接收事件。

## WPF 版的快速重启和 Windows 登录

WPF 版的 `Open` 可以连接到同为 WPF 版的待机实例。重新显示、托盘注册失败或退出时会释放待机名额。重新显示后，用于预览的托盘图标仍可能保留，因此图标数和持有待机名额的实例数应分别统计。

WPF 版 `FastExplorer.Msix/Package.appxmanifest` 中的 `FastExplorerStartup` 默认为禁用。`--startup-task` 和预启动预约仅供 WPF 版使用，Rust 版会拒绝此参数。
