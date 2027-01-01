# 启动请求 v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

[实现选择和参数](#launch) · [启动参数对照表](#arguments) · [各实现的通信方式](#ipc) · [保障范围和限制](#limits)

<a name="launch"></a>

## 实现选择和参数

开发用的 [Start-Interop.ps1](../../scripts/Start-Interop.ps1) 读取隔离配置文件目录下 `launch.json` 中的 `{"DefaultImplementation":"WPF"}`。可选值为 WPF 或 Rust。文件不存在时使用 WPF。显式指定的 -Implementation 优先。不会将未知实现解释为 exe 路径。正常启动产品时读取此文件的通用启动器、设置界面和 Store 分发均不在本规范范围内。

```text
--fast-launch-v1 WPF|Rust <32 位十六进制 GUID> Open|NewWindow [文件夹绝对路径]
```

- 参数逐个传递。请求 ID 是 32 位十六进制 GUID，最后可选填文件夹绝对路径。若目标与当前实现不符、v1 参数无效或路径为相对路径，则退出代码为 2。请求 ID 仅用于诊断，不用于持久去重。不会自动改用其他实现启动。
- WPF 版的 `Open` 查找待机中的 WPF 实例。请求被接受后，调用进程退出，因此启动进程的 ID 与实际显示窗口的进程 ID 不同。没有待机实例、请求被拒绝或通信失败时会打开新窗口。`NewWindow` 跳过转发。
- Rust 版的 `Open` 和 `NewWindow` 都在独立进程中打开窗口。普通的无参数启动和指定文件夹启动也相同。标签页转移和语言更改等内部操作使用专用入口。v1 不转发文件执行、关联、任意命令或更新请求。

<a name="arguments"></a>

## 启动参数对照表

| 用途 | WPF 版 | Rust 版 |
| --- | --- | --- |
| 正常启动 | 无参数或指定文件夹。可复用 WPF 待机窗口 | 使用相同参数，始终独立启动 |
| 开发用启动器 | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| 在单独窗口打开标签页 | `--single-tab [位置] [--position X,Y]` | 也接受此格式。省略位置时打开主页，不恢复或覆盖常规保存的会话 |
| Rust 版内部的标签页传输 | 不使用 | `--receive-tab [--position X,Y]` 和标准输入。位置用物理像素表示 |
| Rust 版内部为切换语言而重启 | 不使用 | `--restart-window` 和标准输入 |
| Store 更新后恢复 | `--store-restart` | `--rust-store-restart-v1` 和专用恢复票据。不接受 WPF 版的票据 |
| 登录时待机 | `--startup-task` | 拒绝此参数 |
| 辅助进程 | `--shell-overlay-worker` | `--shell-icon-worker`、`--network-worker`。拒绝 WPF 版的参数 |

`--single-tab` 用于兼容 WPF 版的内部调用。Rust 版仅允许驱动器和 UNC 的绝对路径，以及已识别的虚拟路径。重复指定位置、未知标志、设备路径或无效坐标会被拒绝，退出代码为 2。窗口位置支持负数和小数，按系统 DPI 将 WPF 逻辑坐标转换为物理像素，并调整到最近屏幕的范围内。单独使用 `--position` 会被拒绝。正常启动无需内部参数。

<a name="ipc"></a>

## 各实现的通信方式

两种实现共用启动参数。启动时复用待机窗口的通信仅限于 WPF 版内部。

**WPF** 在同名且属于同一会话的进程中查找 `Local\FastExplorer.Resident.{scope}.{pid}` 事件处于有信号状态的候选进程。将 SID 字符串、会话编号和大写的 exe 绝对路径以竖线连接，对其 UTF-8 字节序列计算 SHA-256，取大写十六进制结果的前 24 位作为 scope。仅在指定了验证用保存位置时，才在计算哈希前追加竖线和大写的保存位置绝对路径。

管道名称为 `FastExplorer.Resident.{scope}.{pid}`。使用 CurrentUserOnly，连接等待时间为 150 ms，发送端总时限为 2 秒，接收端为 1.5 秒。消息由 4 字节小端有符号长度和最多 32,768 字节的有效载荷组成。有效载荷的前 2 个字节分别表示版本 1 和是否有路径（0/1），其余为 UTF-8。响应用 1 字节，1 表示接受，0 表示拒绝。现有的 shell: 和 tag: 仅在 WPF 版内部处理。

**Rust** 仅在主界面首次成功显示后，通过 [`.Retire.WPF` 事件](resident-process.zh-CN.md)通知使用同一配置文件待机的 WPF 版。WPF 版自行决定是否退出。将标签页移至已打开的 Rust 窗口所用的通信独立于此通知和启动请求。

<a name="limits"></a>

## 保障范围和限制

边界限定为同一用户、会话和配置文件。事件本身无法证明发送方的签名。尚未全面测试其他用户连接、同一用户的其他进程冒充发送方、PID 复用或响应丢失。WPF 版管道在接受请求后立即丢失响应时，可能发生重复处理。正式启动器应增加接收端的请求 ID 记录、结果查询、发送方令牌和包标识及访问权限检查，避免沿用旧通信方式重发。
