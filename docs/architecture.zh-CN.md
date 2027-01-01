# 架构

<p align="center">
  <a href="architecture.md">日本語</a> &nbsp;·&nbsp;
  <a href="architecture.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="architecture.es.md">Español</a> &nbsp;·&nbsp;
  <a href="architecture.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="architecture.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="architecture.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="architecture.hi.md">हिन्दी</a>
</p>

[README](../README.zh-CN.md) · [共享数据规范](interoperability/README.zh-CN.md) · [早期 Windows Reactor 版的调研记录](reactor-limitations.zh-CN.md) · [性能测试](performance.zh-CN.md) · [WPF 版移植进度](feature-matrix.zh-CN.md)

[详细信息视图的列](#columns) · [主页和标签页](#home-tabs) · [监视显示中的文件夹](#watcher) · [左右分栏和窗口间的标签页传递](#panes) · [版本和更新日志](#version) · [撤销和重做](#undo) · [恢复已关闭的标签页](#closed-tabs) · [新建和重命名](#new-rename) · [路线图](#roadmap)

窗口管理和渲染使用 [eframe 0.38.1](https://docs.rs/eframe/0.38.1/eframe/) 和 egui。`view::title` 为每个窗口绘制一条标题栏。程序通过 `WM_NCHITTEST` 向 Windows 返回用于移动和调整大小的区域，按钮和命令输入框由 egui 处理。选择这一方案是因为同一段代码就能确定可见行范围和名称字段的编辑位置。启动速度和内存占用还需重新测量。

1. `desktop.rs` 中的 `Desktop` 实现了 `eframe::App`。`raw_input_hook` 区分文本编辑输入和列表键盘操作，并分别处理。
2. `Desktop::ui` 取回已完成的处理结果，调用 `view::Screen::draw` 绘制界面，并以 `Message` 的形式接收用户操作。
3. `app::Explorer::update` 更新界面状态。标签页的 ID 和历史记录与标签页布局相互独立。
4. `worker::Workers` 使用 4 个线程处理任务。队列最多容纳 64 个任务。队列满时会立即报告失败，避免 UI 等待。收到结果时会请求重绘。

- **文件夹加载**　每个标签页都有自己的历史记录、排序条件、加载代次和取消句柄。工作线程负责枚举和排序，每次请求只返回一次结果。导航成功后才更新历史记录。已关闭标签页或旧代次的结果会被丢弃。收到取消请求时，仍需等待正在执行的文件系统 API 调用结束。
- **列表**　用 `Arc` 共享枚举数据和排序结果，只绘制 [ScrollArea::show_rows](https://docs.rs/egui/0.38.1/egui/containers/scroll_area/struct.ScrollArea.html#method.show_rows) 返回的范围。默认行高为 24 点。各标签页分别保存字号和滚动位置，缩放时按行高变化比例修正位置。路径和项目通过 `PathBuf` 或 `OsString` 标识，转换后用于显示的名称不参与文件识别。
- **状态栏**　工作线程汇总筛选后要显示的项目。按 Ctrl+A 时直接使用汇总结果，单独选择或取消选择时只加减对应项目的数值。另行保存文件数，以区分选中空文件和只选中文件夹的情况。
- **筛选**　`ListOrder` 保存所有项目的排序顺序和要显示的行号。只有输入内容改变时，沿用原排序，由工作线程匹配 UTF-16 名称。搜索和排序共用代次编号，借此丢弃过期结果。文件操作仅限于选择时符合显示条件的项目。
- **前缀搜索**　[TypeAhead](../src/type_ahead.rs) 保存输入字符、输入时间和上次匹配的位置。工作线程共享当前的显示顺序和列表，比较 UTF-16 名称的开头。通常在首个匹配项处停止，无需生成候选列表。只有输入代次、标签页 ID 和显示顺序的更新编号均一致时才应用结果。滚动时直接使用找到的显示位置，省去 UI 再次查找同一行的步骤。Backspace 删除的范围由 `unicode-segmentation` 确定。
- **类型图标**　对要绘制的行，按文件夹和各扩展名分别请求图标，并合并重复请求。工作线程使用 `SHGetFileInfoW` 和 Windows Imaging Component。包括等待获取的图标在内，最多保留 128 种。
- **独立图标和叠加图标**　可见范围稳定 110 毫秒后，`overlay::Cache` 每批最多向子进程传递 24 个路径。子进程在 STA 中获取 Shell 已合成的图像，必要时查询已注册的 `IShellIconOverlayIdentifier`。同一扩展名的项目不共享状态。滚动或导航后，逐行停止不再需要的查询，并丢弃过期结果。超时时保留普通图标。
- **云端状态图像**　在 UIStatus 属性存储中核对状态的顺序、数量和类型。通过 [PSGetImageReferenceForValue](https://learn.microsoft.com/en-us/windows/win32/api/propsys/nf-propsys-psgetimagereferenceforvalue) 获取同步图标的引用。只将本地固定驱动器上的 DLL、EXE、ICO 传给 [SHDefExtractIconW](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdefextracticonw)，转换为 PNG 后释放取得的句柄。子进程最多缓存 128 个图像引用，最长 60 秒。
- **状态列绘制**　忽略共享标志后，子进程对每种同步状态只发送一次图像。单独显示和带附加徽章显示时使用同一张 32×32 像素的图像，默认绘制在 16×16 点的区域内。最多支持 32 个附加徽章，全部取得后在后台按指定顺序合成。列宽不足时恢复使用缓存的单独图像。对于等待上传、等待下载和等待同步，Windows 返回的图像与正在同步相同，因此用箭头和时钟加以区分。
- **搜索电脑和共享资源**　只有打开网络页面或服务器根目录时，才会为每次搜索启动一个 `--network-worker`。即使 Windows Shell 的枚举调用一直未返回，专用子进程也会在 45 秒后退出。父进程同时最多接受 2 个请求，不复用已超时的请求。连接目标通过标准输入传递，父进程还会逐一核对返回的路径是否为预期的电脑或其直属共享资源。枚举普通 UNC 文件夹时不使用这一通信方式。
- **剪切状态显示**　`app/cut.rs` 在绘制时比较 Windows 剪贴板更新编号，仅在文件格式的数据发生变化时由工作线程判断是否指定了移动。左右窗格共享剪切项目集合，只调整可见行中名称和图标的不透明度。隐藏属性使用枚举时取得的值。显示时不会打开源文件，也不会写回剪贴板。
- **Windows Shell**　已知文件夹使用 `SHGetKnownFolderPath`，驱动器号使用 `GetLogicalDrives`。打开文件使用 `ShellExecuteW`，复制、移动和移入回收站使用 `IFileOperation`。从完成通知中取得实际创建的名称，刷新粘贴目标列表时选中该项。重命名使用 `MoveFileExW`，禁止覆盖并对失败原因分类。向外拖动时，工作线程准备标识符，只有鼠标按键仍按下时，UI 线程才将其交给 [SHDoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdodragdrop)。接收外部拖放时，`src/file_drop/ole.rs` 为主窗口注册 `IDropTarget`，仅当显示的传输目标与松开鼠标时重新判断的目标一致时才交给工作线程。文件名以 Unicode `CF_HDROP` 格式保存，上限为 64 MiB。在发送方允许的操作范围内，依次按 Ctrl 或 Shift 键、首选操作、驱动器进行判断。移动时遵循 [Windows 优化移动约定](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#handling-optimized-move-operations)，将 `Performed DropEffect` 和返回值都设为 `DROPEFFECT_NONE`，防止发送方再次删除。应用内会显示接收方的执行结果。剪贴板读写 `CF_HDROP` 和 `Preferred DropEffect`，复制路径使用 `CF_UNICODETEXT`。COM 对象和 Shell 图标句柄由获取它们的工作线程释放。
- **失败处理**　列表保留上次成功打开的文件夹，状态栏显示错误。即使 Shell 操作中途停止，也会刷新列表以显示已经生效的更改。

<a name="columns"></a>

## 详细信息视图的列

`src/columns.rs` 管理列的可见性、顺序及各位置的列宽。名称列始终排在首位，隐藏列的顺序也会保留。拖动期间只改变显示效果，松开鼠标按键后才确认更改。列标题和行按同一组列宽计算位置，水平和垂直滚动共用一个 `ScrollArea`。创建时间在枚举时取得，仅对可见行转换为本地时间。

`settings::Store` 的专用线程依次处理设置的读写。保存时按文件加锁，用临时文件替换原文件。列设置、收藏夹和历史记录会先重新读取，再应用更改。点击“关闭”、× 或按 Alt+F4 会保存所有页面的显示设置。按 Esc 或点击窗口外会放弃未保存的更改。不带参数启动的窗口在关闭时保存会话。测试时可将 `FAST_EXPLORER_SETTINGS_DIR` 设为专用文件夹的绝对路径。

**Rust 专用的列宽记录** (`columns-v1.txt`)

最多保存最近手动调整列宽的 10,000 个位置。匹配文件夹时，先统一路径分隔符和英文字母大小写，再使用 `DefaultHasher` 算出的值。路径本身不会记录。哈希冲突或 Rust 标准库变更可能导致列宽对应关系改变，因此文件操作不使用此值。

[与 WPF 共享的列宽数据库](interoperability/sqlite-schema.zh-CN.md) `folder_column_widths.db` 会保存规范化的文件夹路径。

<a name="home-tabs"></a>

## 主页和标签页

- `navigation::History` 在历史记录中用空路径表示主页。文件操作使用的 `current()` 在主页返回 `None`，防止误操作工作文件夹。
- 只有在显示主页时，工作线程才从应用内历史记录和 Windows 快速访问中获取最近使用的文件。离开主页后更新代次并忽略过期响应。
- `tab_history::TabHistory` 用 ID 管理标签页的选择顺序。从锁定的标签页导航时，先在临时标签页中加载，成功后才插入。重启后，未显示的标签页会等到首次选中时再枚举。

<a name="watcher"></a>

## 监视显示中的文件夹

[Watcher](../src/app/watch.rs) 为每个窗格分配一个线程，等待 `FindFirstChangeNotificationW` 通知。监视范围仅限于目标标签页在固定磁盘上打开的目录的直属项目，不扫描子文件夹。每 150 毫秒检查一次通知，再合并随后 150 毫秒的通知。工作线程生成新的显示顺序和选择状态，期间继续显示当前列表。若标签页、位置、加载代次、排序或选择发生变化，则弃用旧结果。编辑或拖动期间暂缓替换列表。

用文件名保留选择状态。外部重命名会取消选择，同名替换则保留选择。可按设定的标签页数量阈值暂停监视未显示的标签页，恢复监视时保留选择并重新获取列表。关闭标签页后，监视用的弱引用失效，监视线程释放句柄。网络共享和可移动驱动器不在监视范围内。无法监视时可按 F5 刷新。

<a name="panes"></a>

## 左右分栏和窗口间的标签页传递

[Desktop](../src/desktop.rs) 为每个窗格分配独立的 `Explorer` 和 `Screen`。工作队列和设置保存位置共享，接收结果的通道各自独立。即使两侧标签页 ID 相同，结果也不会应用到另一侧的列表。右窗格在使用时才创建。若取消分栏后重启，则等到显示右侧文件夹时再加载。

在窗格间移动时，连同文件列表、历史记录和选择状态一起传递标签页，并分配新 ID。分组关系仅在原窗格内有效。移至其他新窗口时，启动新进程，通过标准输入传递一个标签页的信息。源窗口收到加载和绘制完成通知后，仅当标签页 ID 和加载代次都一致时才关闭原标签页。

转至已打开的窗口时，根据标题栏上的编号选择目标。标记按可执行文件和设置保存位置区分，窗口属性和参数中不包含个人路径。发送方每次传输都创建一条[仅限本机的命名管道](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipew)，只将进程号和请求号通知目标窗口。不接受读写接收方文件的指令。核对[对端进程号](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid)和发送方的可执行文件后，仅传递一个标签页的显示条件，不含分栏或分组定义。连接等待时间为 4 秒，等待绘制完成的时限为自开始发送起 30 秒。若发生错误或响应超时，原标签页保持打开。

正常启动和启动请求中的 `Open`、`NewWindow` 都会在独立进程中打开窗口。各窗口关闭时，完成保存后即结束对应进程。Rust 版不会在通知区域待机，也不会改变 WPF 版专用的 `KeepRunningInBackground` 的值或增删该键。

只有在 Rust 版首次成功显示界面后，才会[通过现有事件通知](interoperability/resident-process.zh-CN.md)使用同一配置文件待机的 WPF 版。测量启动性能时不发送通知。WPF 版检查自身的待机状态后自行决定是否退出。

设置和确认对话框使用 `egui::Modal`。在设置中管理标签时，只切换同一个模态对话框的右窗格。设置预览使用编辑中的配色，保存时才应用到整个应用。设置窗口的位置和大小以父窗口中心为基准，按逻辑坐标保存，恢复时限制在可见范围内。

`src/labels.txt` 首行是语言代码，其余各行以日文界面文本开头。共用译文来自 WPF 版各语言的 `Strings/*/Resources.resw`，另行添加了 Rust 版专有文本。仅在选择日语以外的语言时初始化词典。固定标签使用 `language::tr`，含有路径或用户输入的句子先翻译模板，再插入值。判断文件夹或保存设置时不使用翻译后的字符串。

应用的右键菜单使用 Windows 弹出菜单，由 `context_menu::theme` 自行绘制菜单项。仅在菜单显示期间，所有者窗口才接收尺寸和绘制通知，关闭后释放钩子和 GDI 资源。子菜单开关、靠近屏幕边缘时的位置调整和键盘操作由 Windows 处理。关联程序候选项添加后再应用配色。

在“Shell extensions”中，扩展通过 `WM_INITMENUPOPUP` 准备好菜单项后，只对已打开层级的普通菜单项应用主题。扩展自行绘制的项目和回调图像由提供方处理。保留命令 ID 和启用状态，关闭时核对绘制编号，恢复原来的项目数据、图像和背景画刷。即使未收到关闭通知，也会在执行命令前恢复。

传统 Windows 菜单使用的路径标识符由工作线程准备。为了通过与主界面相同的输入队列接收 Esc 和点击事件，菜单显示和 Shell 扩展调用在 UI 线程中执行。如何隔离扩展的响应等待和故障仍有待解决。

传输同名文件夹时，`transfer/merge.rs` 只检查合并所需的目录层级。移动时通过 [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) 检查命名流，核对源文件夹和目标文件夹的标识信息。保留仍有子项的文件夹，只自下而上处理已清空的源文件夹。传给 [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) 的是已验证的目录句柄。即使失败，也不会按路径递归删除。

<a name="version"></a>

## 版本和更新日志

1. 修改 `Cargo.toml` 中 `[package]` 下的 `version`，运行 `cargo check` 更新 `Cargo.lock`。“关于 Fast Explorer”会显示此版本号。`build.rs` 生成可执行文件的版本信息和清单，并在 Windows 的数字字段末尾补 0。
2. 在[更新日志 (日文原文)](../CHANGELOG.md)最上方的版本之前添加 `## 版本 — YYYY-MM-DD`。功能小标题用 `###`，变更项用 `- `，每项各占一行。补充说明和链接另起普通段落。设置中的“更新日志”只显示构建时嵌入的文档中的标题和列表项。
3. 在 `src/labels.txt` 中登记新功能标题和变更项的 8 种语言版本。运行 `cargo test --locked --bin FastExplorer -- view::preferences::tests:: language::tests::` 可以检查首个版本号是否与 Cargo 一致，并验证译文及设置界面显示。

<a name="undo"></a>

## 撤销和重做

为了撤销文件操作，`journal::ParentCache` 在移动前记录源和目标两个父文件夹及其各级祖先的卷、文件 ID 和创建时间。遇到重解析点时，分别检查链接和目标。撤销和重做工作线程仅在处理同一组时保留父文件夹的句柄，切换到另一组时释放。添加子项也会改变文件夹的修改时间，因此不将其用于核对。合并时移动的子项要等空文件夹清理完毕后才确定历史记录。若清理了原父文件夹，先记录子项，再记录父文件夹。撤销时逆序处理，用成功重建的父文件夹的新 ID 更新子项的历史记录。

左右窗格共用操作历史，每个窗口最多保存 50 次操作。操作类型汇总在 `src/journal.rs` 的 `Kind` 中。工作线程检查各项并区分成功和失败的部分，UI 仅将成功部分转入另一侧的历史记录，并刷新受影响的列表。输入框内的撤销由文本编辑器处理。

- `created.rs` 处理空项目的创建和撤销。文件只允许有普通的空数据流，目录只有在为空时才由 Windows 删除。
- `copies.rs` 在目标端的临时区域检查新副本，记录正文和命名流。撤销时保持目标打开，检查目录树，从子项开始依次处理已核对的句柄。若发生异常退出或与外部进程冲突等情况，无法保证整个多文件操作的原子性。重做时，若连续多次复制共用源和目标父文件夹的核对记录，就将这些操作批量交给 Shell，同名冲突和失败则逐项处理。
- `recycled.rs` 使用 [PostDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem) 返回的回收站项目 PIDL 和属性。还原时重新枚举并核对，重做时还会通过 [PreDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem) 检查目标和回收站标志。

<a name="closed-tabs"></a>

## 恢复已关闭的标签页

`ClosedTabs` 最多保存 20 个已关闭标签页的 ID、原位置、导航历史以及排序和筛选条件。关闭时取消处理，历史记录不包含文件列表、选择状态或界面组件。

恢复时创建带新 ID 的标签页，按常规刷新流程重新加载列表。仅在成功时插回原位置，并从已关闭标签页的历史记录中移除对应的 ID。即使在恢复期间关闭其他标签页，也不受历史记录显示顺序的影响。

<a name="new-rename"></a>

## 新建和重命名

`NewItem::create` 在工作线程中执行 `File::create_new` 或 `fs::create_dir`。两者都不会覆盖已有项目。若存在同名项目，则在名称后加上编号重试。

仅当标签页 ID 和加载代次与操作开始时一致时才刷新列表。由于排序后行号会改变，根据工作线程实际创建或更改后的名称查找要选中的项目。只有创建项目的标签页正处于显示状态且用户尚未开始其他输入时，才进入名称编辑模式。

名称列的 `TextEdit` 与选中行位于同一位置。开始编辑时会滚动到目标可见的位置。为确保含日文或表情符号的名称也能选中扩展名以外的部分，会将选择范围从字节数换算为字符数。按 Esc 放弃输入后，新建的项目仍会保留。

<a name="roadmap"></a>

## 路线图

1. 在相同条件下获取 WPF 对比数据，分别测量启动、字体加载、首次列表绘制和实际显示到屏幕的耗时。
2. 改进虚拟化列表的键盘导航、焦点处理和屏幕阅读器的选择通知。跨行边界移动时，同时验证虚拟化和滚动位置。
3. 增加针对网络共享和回收站的 Shell 操作兼容性测试。同时验证独立图标、叠加图标和向资源管理器拖动的操作。
4. 验证标签页较多时的列表缓存上限、通过监视文件夹进行增量更新、垂直标签页及 ARM64 支持。
