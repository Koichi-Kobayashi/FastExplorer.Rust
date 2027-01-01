# Fast Explorer 的 WPF 版与 Rust 版互操作性

<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [架构设计和路线图](../architecture.zh-CN.md) · [早期 Windows Reactor 版的调研记录](../reactor-limitations.zh-CN.md)

这里是共享规范的权威版本。适用于 Windows 11 x64 上分别以 WPF `6dd0b8c` 和 Rust `7e6308f` 为起点的开发版。

**现阶段仅用于在隔离的配置文件中评估。** 正常启动时，Rust 版的正式代码会读写现有 WPF 版的设置和数据库。WPF 端的更改已合入 FastExplorer 仓库。[用于复现验证的补丁](wpf.patch) 可从基准提交创建验证副本，无需在已包含更改的工作树中再次应用。修复前的 WPF 版尚未采用共用的冲突防护和待机管理机制。使用真实数据同时运行两个版本前，请先阅读[分发和回退](compatibility-policy.zh-CN.md)。

|目的|参考资料|
|---|---|
|共用基础功能的初始实现及当时的测试和测量结果|[日文实现与验证报告](report.md)|
|保存位置、属性、默认值、未知项、历史记录、互斥访问|[设置和收藏夹](settings-schema.zh-CN.md)|
|标签页、分组、分栏和保存冲突|[会话](session-schema.zh-CN.md)|
|表、类型、约束、初始数据|[SQLite](sqlite-schema.zh-CN.md)、[标签 DDL](data-v1.sql)、[列宽 DDL](widths-v1.sql)|
|锁、WAL、连接和迁移|[并发使用](sqlite-concurrency.zh-CN.md)、[SQLite 构建信息](sqlite-options.txt)|
|选择实现、请求格式、IPC 和失败处理|[启动](launch-protocol.zh-CN.md)|
|关闭窗口时的行为、通知 WPF、Windows 登录|[Rust 版退出和 WPF 版待机](resident-process.zh-CN.md)|
|复现测试、尚未验证的情形|[测试列表 (日文)](test-matrix.md)|

## 不使用真实数据启动

按照[构建与验证步骤 (日文)](test-matrix.md)准备好用于验证的可执行文件，再按下方示例创建新的配置文件。启动的是本地的验证构建。开发用启动器不会更改设置界面或 Windows 启动项注册信息。

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

要验证会话恢复，请省略 `-Folder`。无论是否指定 `-NewWindow`，Rust 版都会独立启动，关闭窗口即退出。即使 WPF 版启用了快速重启，Rust 版也不会待机。

两个进程使用相同的 FAST_EXPLORER_SETTINGS_DIR。文件操作务必仅限于验证文件夹内的项目。隔离设置保存位置不会限制操作系统的文件访问权限。
