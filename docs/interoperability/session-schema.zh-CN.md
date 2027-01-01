# 会话保存单位

<p align="center">
  <a href="session-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="session-schema.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="session-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="session-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="session-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="session-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="session-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

[复制后无法恢复时](#restore) · [创建不含真实数据的复现用 JSON](#sample) · [虚拟路径兼容性](#virtual-paths)

正常启动时以 `window_settings.json` 为准。每个窗口以启动时读取的状态作为保存基准。共享设置的更改和上次关闭窗口时的界面记录分开处理。WPF 版专用于 Store 更新的 StoreRestartSession 和 Rust 版的跨窗口传输数据均与常规会话分开管理。

|视图|数组前缀|选择键|
|---|---|---|
|单窗格|无|SelectedTabIndex|
|分栏左侧|LeftPane|SelectedLeftPaneTabIndex|
|分栏右侧|RightPane|SelectedRightPaneTabIndex|

在各前缀后加上 TabPaths、TabLocks、TabGroupIds、TabGroups。TabPaths[i] 在主页时为空字符串，通常为绝对路径。TabLocks[i] 省略时为 false，TabGroupIds[i] 在未分组时为 null。选择索引从 0 开始。TabGroups 的元素包含 Id、Header、Color（如 `#FF1E90FF`）和 IsExpanded。Id 为字符串，与 Rust 内部的数字 ID 相互转换。已有组的扩展属性和 ID 继承自对应记录。新生成的平行数组会排除已明确关闭的标签页。

- 根据 IsSplitPaneEnabled 切换使用的数组。单窗格显示时也保留停用中的右窗格。不会仅将一侧的数据插入另一窗口的会话。
- 若最新文件中的会话与读取时不同，则保留先前已保存的会话。后关闭的窗口所做的更改可能不会被采用。共享设置仍可更新。此记录不涵盖所有窗口的完整快照。
- 对于不支持的位置，只排除对应的标签页。选择位置、锁定状态和组按原数组下标核对。找不到对应组的标签页按未分组显示。
- 分栏显示时若无法恢复左侧标签页，则尝试常规的 TabPaths。右侧为空时显示主页。两侧共用 TabDisplayMode。恢复时若出现问题，会在界面底部显示警告，并停止退出时的会话保存。只要问题仍存在，本次运行期间对标签页的更改也不会保留到下次启动。
- Rust 版关闭窗口时会完成保存并结束进程，WPF 版的待机设置不影响这一行为。WPF 版在首次隐藏启动时，或收到[来自 Rust 版的通知](resident-process.zh-CN.md)后在隐藏状态下退出时，不会写回旧会话。
- 位置和大小根据系统 DPI 在 WPF 的逻辑坐标和 Rust 的物理像素之间转换。不同 DPI 的显示器之间移动窗口并断开显示器的组合情况仍需进一步验证。
- 旧有 WPF 常规会话不包含活动窗格、分栏比例，以及各标签页的排序、缩放比例、筛选、预览和列表滚动位置。Rust 版保留本地会话，在标签页编号和路径都一致时复用其专有显示信息。未增加共享选中行和导航历史的功能。

Rust 分别核对标签页、窗口位置等数据，保存不冲突的部分。其他窗口先保存的更改会保留，检测到冲突时会在退出前提示。仍需注意在同一数组位置删除并立即重建组时可能复用 ID、WPF 专有显示颜色以及手动修复无效数组的问题。

<a name="restore"></a>

## 复制后无法恢复时

1. 保留原件，仅将 `window_settings.json` 和 `favorites.json` 复制到空的验证文件夹中。在新开的 PowerShell 中指定目标文件夹的绝对路径，例如 `$env:FAST_EXPLORER_SETTINGS_DIR = 'C:\Test\Profile'`。在这个终端中不带参数运行修复版 EXE。不要和常规配置文件混用。验证结束后关闭该终端。
2. 单击窗口底部的警告图标。会话中首处不一致可能显示为 `LeftPaneTabGroupIds[2]`。下标从 0 开始，因此此例要检查左侧第 3 个标签页。若为语法错误，请检查行和列，若为编码错误，请检查 BOM。两个文件单独读取。支持带或不带 BOM 的 UTF-8，以及带 BOM 的 UTF-16 LE 和 BE。更新时输出 UTF-8。
3. 先仅用应用版本、文件名、警告的项目和原因以及左右两侧的标签页数量排查问题。若无法在测试机上复现，请按下述方法制作虚构数据，确认出现相同警告后再共享。

<a name="sample"></a>

### 创建不含真实数据的复现用 JSON

新建文件。避免在原文件中批量替换或共享完整日志。

- 仅复现上表中的数组和选择位置，以及 IsSplitPaneEnabled 和 TabDisplayMode。保留键的大小写、数组长度和顺序，并区分 null、空字符串、省略、数字和字符串。编码和 BOM 也应一致。
- 将实际路径改为 `"C:\\Test\\Folder01"` 等测试路径，标签改为 `"tag:sample"`，不支持的虚拟路径改为 `"unknown:sample"` 等。组名可用 `Group1` 等。相同的 ID 统一使用相同的化名，并复现重复和引用目标缺失的情况。
- 对于收藏夹，在另一个文件中创建虚构的数组，例如 `[{"Path":"C:\\Test\\Folder01","Name":"Sample","IsPinned":true}]`。仅在必要时逐项添加 DetailsColumns 或 Theme 等。不要共享内部路径、用户名、主机名、历史记录、URL、命令、背景图像或数据库。

<a name="virtual-paths"></a>

## 虚拟路径兼容性

已与 WPF 版 `8bee3ae` 的保存和恢复处理、网络判断及标签搜索进行核对。单窗格和左右窗格的标签页使用同一判断规则。

| JSON 中的值 | 常规 Rust 版的处理方式 |
|---|---|
| `""`、`null` | 主页。保存为空字符串 |
| `"shell:RecycleBinFolder"` | 回收站 |
| `"shell:NetworkPlacesFolder"` | 网络 |
| `"\\\\server"`、`"//server"` | 服务器根目录下的共享资源列表。共享资源及其下级使用普通 UNC 路径 |
| `"tag:品質"`、`"Tag:Work/Plans"` | 标签搜索。无论已注册多少标签均可恢复 |
| 其他 `shell:`、未知方案、纯空白标签键、含控制字符的标签键 | 不支持或无效的值。显示警告并停止覆盖会话 |

标签标识符是 `data.db` 中的 `tag_keys.key`。更改显示名称不会更改键。匹配时不区分大小写，关联信息取自 `owner IS NULL` 的共享标签。文件路径处理中的 `%` 展开、分隔符替换和末尾裁剪均不适用。JSON 中原样保存原始键和前缀。

已登记显示名称时使用该名称。例如，将 `tag:qa_2026` 的显示名称改为“流程评审”后，保存的路径仍为 `tag:qa_2026`。常规版本中，用鼠标中键单击侧边栏的标签即可用该键打开新标签页。

仅复制 `window_settings.json` 不会迁移标签与文件的关联。即使数据库不存在、标签不存在或没有分配记录，也会保留标签页并显示空列表。从列表中排除找不到实际文件的项目时，不会删除数据库中的分配记录。
