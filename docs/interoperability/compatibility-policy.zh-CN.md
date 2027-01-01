# 兼容性维护与回退

<p align="center">
  <a href="compatibility-policy.md">日本語</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="compatibility-policy.es.md">Español</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

共用规范以 FastExplorer.Rust 的 docs/interoperability 目录中的文档为准。WPF 版引用共用规范的修订版本。Rust 版在编译时引入同一份 DDL，并核对两种语言生成的 data.db 的 sqlite_master。WPF 实现中的 DDL 和列宽数据库的变更也一并审查。无需另行分发规范文档或共享 DLL。

## 变更时的判断准则

1. JSON 中只新增可选键。保持旧格式的默认值不变。读取时跳过不支持的值，保存其他设置时不将其删除。共享数组前先确定 ID 或路径等稳定的键。若类型变更或重命名会改变语义，应保留一段读取旧键的过渡期。
2. 现有 WPF 设置没有版本号。将来若有不兼容的更改，另设文件或明确版本号的新区域，在能够阻止旧进程写回之前，让新旧格式并存。标签页数组等更新单位不可拆分。
3. 共享数据库维持 v1。即使仅做增补，也需用两种实现及上一个发布版读取并检查完整性。同步更新 DDL 和测试。不得进行破坏性更改、隐式重新初始化，或擅自删除旧格式。
4. IPC 按版本使用独立入口。旧 exe 若无法接收当前启动请求，则不向其传递 v1 参数。启动器先确认可用的实现，再发起调用。保持现有管道的语义不变。

## 分发和回退

- 先审查 WPF 版的变更，确认从已发布版本升级时不会损坏设置、标签或会话。然后保持 WPF 版为默认值，允许选择 Rust 版。修复前的 WPF 版不支持保留未知 JSON、合并更改项或待机期间的退出通知。不要使用旧版进行并发写入测试。
- 正常启动时，Rust 版会访问 WPF 版现有的保存位置。切换到实际使用前，确认所有窗口、WPF 版或旧 Rust 版的托盘待机进程和写入任务都已结束，再将两个保存位置的全部内容备份到其他位置。对于运行中的 SQLite，应使用备份 API 等能保证一致性的方式。
- 当前 Rust 版关闭窗口后即退出，并保留 WPF 版的待机设置。启动和首次显示均成功后，会[通知使用同一配置文件待机的 WPF 版](resident-process.zh-CN.md)，由 WPF 版自行决定是否退出。即使通知成功，切换前仍需确认进程已退出。
- 回退时，正常退出 Rust 版，直接启动已修复的 WPF 版。无需反向转换数据库。若只能使用旧 WPF 版，请先在不会发生冲突的副本上验证。若设置损坏，请停止写入，另行保留有关文件、备份文件和临时文件，并验证最后一个正常副本。不要自动将未验证的临时文件转为正式文件。
- 使用 MSIX 时，将同名 exe 放在不同目录中，验证包数据重定向、更新前后的实际路径、StartupTask 注册和操作系统端禁用、文件关联及 Store 恢复票据。决定是否公开分发前，还需验证标签页属性保留、设置冲突通知、重发去重和长时间并发使用，并重新测量性能。
