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

<p align="center">
  <img src="docs/readme/zh-CN/cover.jpg" width="100%" alt="Fast Explorer — 用 Rust 开发的 Windows 11 文件管理器">
</p>

<p align="center">
  <strong>用标签页整理常用文件夹，复制时让源文件夹和目标文件夹左右并排。</strong><br>
  Fast Explorer 是一款面向 Windows 11 的文件管理器，目前正使用 Rust 开发。
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT 许可证"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>下载或构建</strong></a> ·
  <a href="docs/guide.zh-CN.md">使用指南</a> ·
  <a href="CHANGELOG.zh-CN.md">更新日志</a> ·
  <a href="docs/performance.zh-CN.md">性能测试</a> ·
  <a href="docs/feature-matrix.zh-CN.md">WPF 版移植进度</a>
</p>

> [!IMPORTANT]
> **如果你正在使用 WPF 版**，请注意，正常启动时，Rust 版会与 WPF 版共用设置、收藏夹、标签页、标签和列宽。已发布的 WPF 版尚不能处理同时写入导致的冲突。请先退出两个版本，包括在后台待机的 WPF 版，再备份设置和数据库。首次试用时，建议[使用独立的测试设置启动](#try-it)。

详细审计报告为日文。

## 按任务整理标签页

可以把各个拍摄地点的文件夹归入“信州之旅”组，把编辑和交稿用的文件夹归入“秋日摄影集”组。右键单击标签页，为组设置名称和颜色。之后只需单击组标题，就能折叠整组标签页。

<img src="docs/readme/zh-CN/tabs.jpg" width="100%" alt="浅色主题下的蓝色和橙色垂直标签页组，右侧为上高地照片列表">

使用标题栏上的箭头，可以按访问顺序返回之前选过的标签页。按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>T</kbd> 可重新打开已关闭的标签页，同时恢复筛选条件和滚动位置。[标签页使用方法](docs/guide.zh-CN.md#guide-vertical-tabs)

## 并排查看两个文件夹

左侧保留照片列表，右侧可以查找摄影集的交稿文件夹。两侧的标签页、导航历史和选中项相互独立。

<img src="docs/readme/zh-CN/split.jpg" width="100%" alt="深色主题的 Fast Explorer 分栏视图。左侧显示上高地的照片，右侧显示制作摄影集所用的文件">

单击工具栏上的分栏按钮即可切换视图。将文件名拖到另一侧时，按住 <kbd>Ctrl</kbd> 可复制，在同一驱动器内按住 <kbd>Shift</kbd> 可移动。从其他驱动器拖到 Rust 版的文件列表时，即使按住 <kbd>Shift</kbd> 也只会复制。[分栏视图和独立窗口](docs/guide.zh-CN.md#guide-split-view)

## 试试键盘操作

| 任务 | 操作 |
| --- | --- |
| 只显示 JPG 照片 | 按 <kbd>Ctrl</kbd> + <kbd>F</kbd>，输入 `*.jpg`。按 <kbd>Esc</kbd> 清除筛选条件 |
| 查看图片或文本内容 | 按 <kbd>Alt</kbd> + <kbd>P</kbd> 打开预览，再用 <kbd>↑</kbd> <kbd>↓</kbd> 切换文件 |
| 将项目分到常用文件夹 | 选中一个项目，按两次 <kbd>Space</kbd>。选择目标文件夹，再按 <kbd>Enter</kbd> |
| 重命名并保留扩展名 | 按 <kbd>F2</kbd> 在当前行编辑。按 <kbd>Enter</kbd> 确认，按 <kbd>Esc</kbd> 取消 |
| 解压 ZIP 或 7z 文件 | 按 <kbd>Ctrl</kbd> + <kbd>E</kbd> 指定解压位置。按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd> 智能解压 |
| 仅在右侧按修改时间排序 | 在分栏视图中执行 `/R sort date`。输入 `/help` 查看命令列表 |

[全部快捷键](docs/guide.zh-CN.md#guide-shortcuts) · [彩色标签](docs/guide.zh-CN.md#guide-tags) · [Git 状态显示](docs/guide.zh-CN.md#guide-overlays) · [撤销和重做](docs/guide.zh-CN.md#guide-history) · [主题和背景图片](docs/guide.zh-CN.md#guide-settings)

<a id="benchmarks"></a>

## 打开包含 10 万个项目的文件夹

Fast Explorer 在后台枚举文件并排序，只绘制屏幕范围内的行。测试时，我们恢复了一个会话，其中打开的文件夹包含 10 万个项目。

<table align="center">
  <tr>
    <th>文件枚举</th>
    <th>排序</th>
    <th>从发出启动请求到记录绘制日志</th>
    <th>首次绘制的行数</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 行</strong> / 共 100,000 个项目</td>
  </tr>
</table>

测试环境为 Windows 11 x64，使用 Rust 版提交 `2ff73ad` 的 Release 构建，打开一个标签页，采用详细信息视图并启用 Shell 图标。表中时间为 5 次热启动的中位数。绘制日志在绘制命令组装完成时记录，计时不包括从此时到画面实际显示或可以操作的时间。

主进程工作集（Working Set）的中位数为 **151.4 MiB**。与最新版 WPF 在相同条件下的对比测试尚未完成。[测试条件、完整结果和复现步骤](docs/performance.zh-CN.md#100k) · [共享设置功能引入前后的测试](docs/performance.zh-CN.md#shared-settings)

<a id="try-it"></a>

## 试用

### [v0.4.0 预发布版](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

下载 `FastExplorer.exe`，在下载目录中新开一个 PowerShell 窗口，运行以下命令。试用时的设置会单独保存。文件操作仍会影响实际文件，请用副本测试。试用结束后，关闭此 PowerShell 窗口。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### 开发环境

- Windows 11 x64 和支持 OpenGL 的显卡驱动程序
- Visual Studio Build Tools 中的“使用 C++ 的桌面开发”工作负载、MSVC x64 工具集和 Windows SDK
- rustup 和 [Rust 1.100.1](rust-toolchain.toml)
- 以下步骤和性能测试脚本使用 PowerShell 7

### 构建和首次启动

在仓库根目录下运行以下命令。它们会在 `measurements` 中创建一个独立的设置文件夹和一个空的工作文件夹，然后通过[开发用启动器](scripts/Start-Interop.ps1)在新窗口中启动 Rust 版。

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "构建失败" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

要使用相同设置重新启动，请在同一个 PowerShell 窗口中再次执行最后一行。即使设置保存在单独的文件夹中，在应用内对文件所做的更改也会直接影响实际文件。[与 WPF 版搭配使用前的注意事项](docs/interoperability/README.zh-CN.md)

<details>
<summary><strong>在全新安装的 Windows 11 上运行</strong></summary>

将 `target\release\FastExplorer.exe` 复制到已安装支持 OpenGL 的显卡驱动程序的电脑上。目标电脑无需安装 Windows App Runtime、.NET 或 Rust。

双击程序正常启动时，应用会读写 `%LOCALAPPDATA%\FastExplorer` 中的共享数据。要指定启动时打开的文件夹，请在 PowerShell 中运行 `& .\FastExplorer.exe 'C:\工作区'`，将示例路径替换为你的文件夹路径。

应用优先使用 Segoe UI 显示英文字母和数字，使用 Yu Gothic UI 显示日文。如果电脑上没有日文字体，请在 Windows 语言设置中添加。找不到 Yu Gothic UI 时，应用会依次尝试 Meiryo UI 和 MS UI Gothic。表情符号以单色显示。

</details>

<details>
<summary><strong>质量检查和指定目标平台的构建</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

指定目标平台后，可执行文件位于 `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`。仓库附带的脚本使用未指定目标平台时生成的 `target\release\FastExplorer.exe`。

</details>

## 项目

[发布流程](docs/release.md) · [用于发布的 PowerShell 脚本](scripts/Publish-Release.ps1)

我们正在将 [Fast Explorer 的 WPF 版](https://github.com/Koichi-Kobayashi/FastExplorer)移植到 Rust，保留原有的操作习惯。界面使用 [egui](https://docs.rs/egui/0.38.1/egui/) 和 [eframe](https://docs.rs/eframe/0.38.1/eframe/) 的 OpenGL 渲染功能，文件操作和右键菜单与 Windows Shell 集成。

[架构设计和路线图](docs/architecture.zh-CN.md) · [功能列表](docs/feature-matrix.zh-CN.md) · [共享数据规范](docs/interoperability/README.zh-CN.md) · [早期 Windows Reactor 版的调研记录](docs/reactor-limitations.zh-CN.md)

[MIT 许可证](LICENSE)
