# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <strong>简体中文</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.zh-CN.md) · [共享数据规范](README.zh-CN.md)

两个文件放在同一数据目录中。本次运行时不访问仓库根目录的 FastExplorer.sqlite3。以下 SQL 提取自 WPF 初始化代码，在 Rust 中通过 include_str! 引入并执行。修改时，用两种语言分别创建数据库，核对表、列、索引和外键。

- [data-v1.sql](data-v1.sql) 包含 data.db 的 DDL 和首次使用的 5 个系统标签。另行登记 meta 中的 schema_version=1、app_name=FastExplorer、app_version=1.0.0 和 created_utc。WPF 版的 schema_version 是 TEXT 类型的 "1"。不使用 user_version。meta 中的 rust_tags_v1 标记旧 Rust 版标签已导入。
- [widths-v1.sql](widths-v1.sql) 对应 folder_column_widths.db。复合主键由 folder 和 column_id 组成，宽度为 REAL，modified 和 accessed 为 UTC ticks。WPF 版最多保存 10,000 个文件夹。Rust 版在首次设置通知后再读取，仅更新已知列。适用于普通驱动器路径和 UNC。尚未确认与 WPF 版的环境变量展开和路径别名处理完全一致。

## 数据解释规则

|对象|规则|
|---|---|
|tag_keys|INTEGER 类型的 tag_key_id、具有 UNIQUE 约束的 key 和显示名称彼此独立。颜色为 #RRGGBB，顺序为整数，is_system 为 0/1。拒绝删除系统标签和已分配的标签|
|tags|引用 tag_key_id。只有 owner 为 SQL NULL 的行才是共享标签。不得批量删除带所有者的关联|
|tag_assignments|path 和 tag_id 组成复合主键。分配时间用 CURRENT_TIMESTAMP 的 UTC 表示。重命名标签不改变分配时间|
|folder_stats、keyword_rules、move_penalties|保留现有列、数据和约束。Rust 版的统计学习处理不在本规范范围内|
|日期|meta.created_utc 使用可往返转换的 UTC 格式。已有标签的 created_utc 和 assigned_utc 使用 SQLite UTC 字符串|
|排序规则|DDL 中键的默认排序规则为 BINARY。在需要的 SQL 所用的连接上注册 WINDOWS_PATH 和 ORDINAL_NOCASE。C# 使用 OrdinalIgnoreCase，Rust 使用 CompareStringOrdinal。各操作系统的特殊大小写转换仍需进一步验证|
|枚举类型和 GUID|v1 的 SQL 列没有专用表示形式。不要将进程内枚举值作为自定义整数添加|

外键和索引见 SQL。v1 没有触发器、视图、FTS 虚拟表或自定义 CHECK 约束。也无需加载 SQLite 扩展。旧 Rust 版的 tags-v1.txt 文件会保留，按同名匹配，仅导入一次标签及其关联。若同名标签的颜色等发生冲突，以已有数据库为准。
