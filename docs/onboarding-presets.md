# 欢迎页的使用习惯预设

首次启动时，欢迎页可以按你之前使用的文件管理器调整 Arke。初始选中 Windows 文件资源管理器，点击开始后应用选项。已经用过 Arke 的人可以在“设置 → 关于与更新”重新打开欢迎页。

这些预设修改的是 Arke 自己的设置。它们不会安装其他软件，也不会替你开启个人版的桌面右键或管理员常驻。[实现代码](../crates/app/src/onboarding.rs)列出了每种预设实际写入的值。

## 如何看待对照依据

表中“设置结果”是本分支的实际值。“依据”来自[上游预设说明](https://github.com/Koimsurai/Arke/blob/3f40e8d707e8379b17cb75acae7b71041bde3f3f/docs/onboarding-presets.md)使用的文档、源码、论坛或当时的初装观察。某些资料只能证实存在选项。其他应用的版本、设备和地区可能影响默认值。名称中包含两个程序的预设只采用两者有共同依据的行为。

## Windows 文件资源管理器

以 Windows 11 的常见桌面布局为参考。**这个预设特意显示文件扩展名**，便于辨认文件类型。

| Arke 选项 | 设置结果 | 依据或说明 |
| --- | --- | --- |
| 单击打开 | 关闭 | 单击选中、双击打开 |
| 文件夹顺序 | 文件夹在前 | 升序在前，降序在后 |
| 排序 | 名称升序 | 常用目录的初始顺序 |
| 视图 | 详细信息 | 普通项目目录的列表布局 |
| 显示隐藏项目 | 关闭 | [微软的隐藏项目说明](https://support.microsoft.com/en-us/windows/view-hidden-files-and-folders-in-windows-97fbc472-c603-9d90-91d0-1166d1d9f4b5) |
| 显示扩展名 | 开启 | 有意保留扩展名，参见[微软的扩展名说明](https://support.microsoft.com/en-us/windows/common-file-name-extensions-in-windows-da4a4430-8e76-89c5-59f7-1cdbbc75cb01) |
| 日期 | 完整日期和时间 | 与修改日期列的习惯一致 |
| 文件大小 | 1 KB 为 1024 字节 | Windows 风格 |
| 标签栏 | 顶部 | 地址栏上方的横向标签 |
| Ctrl+T | 在新标签打开主页 | 上游在 Windows 11 上核对过这一行为 |
| 新窗口起始位置 | 主页 | [微软问答中的起始位置说明](https://learn.microsoft.com/en-us/answers/a/12283558) |
| 前进与后退 | 当前标签内 | 每个标签独立记录历史 |
| 侧边栏展开到当前目录 | 关闭 | 初始不展开到当前文件夹 |
| 项目复选框 | 关闭 | 参考普通桌面设备，触控设备可能不同 |
| 移入回收站前询问 | 关闭 | 参考资源管理器常见配置 |

## Total Commander 与 Double Commander

重点是详细信息列、始终靠前的文件夹和拖放习惯。下表的 TC 和 DC 分别指标题中的两个程序。

| Arke 选项 | 设置结果 | 依据或说明 |
| --- | --- | --- |
| 单击打开 | 关闭 | [DC 手册](https://doublecmd.github.io/doc/en/configuration.html)及 [TC 选项](https://www.ghisler.ch/wiki/index.php/Options) |
| 文件夹顺序 | 始终在前 | 参考 [DC 源码](https://raw.githubusercontent.com/doublecmd/doublecmd/master/src/uglobs.pas)的 `gSortFolderMode` 及 TC 目录排序选项 |
| 排序 | 名称升序 | 两者的常见初装顺序 |
| 视图 | 详细信息 | 对应完整列视图 |
| 显示隐藏项目 | 关闭 | DC 的 `gShowSystemFiles` 和 [TC 作者说明](https://ghisler.ch/board/viewtopic.php?p=276079) |
| 名称中显示扩展名 | 关闭 | [TC 默认列布局讨论](https://www.ghisler.ch/board/viewtopic.php?p=461195) |
| 扩展名列 | 开启 | 扩展名独占一列 |
| 类型列 | 关闭 | 默认列中不含类型 |
| 属性列 | 开启 | 显示文件属性 |
| 日期 | 完整日期和时间 | 日期列同时显示时间 |
| 文件大小 | 1 KB 为 1024 字节 | 使用二进制进位习惯 |
| 标签栏 | 顶部 | 参考 DC 的 `gDirTabPosition` 和 TC 面板布局 |
| Ctrl+T | 在新标签打开当前目录 | [TC 标签页使用资料](https://softpanorama.org/OFM/Total_commander/folder_tabs.shtml) |
| 移入回收站前询问 | 开启 | DC 文档与源码中的确认设置，TC 的初装行为 |
| 无修饰键拖放 | 默认复制，按 Shift 移动 | DC 的 `gDefaultDropEffect`，以及 [TC 变更记录](https://www.ghisler.com/history.txt)和[社区讨论](https://ghisler.ch/board/viewtopic.php?p=178899)。TC 同盘默认复制的结论来自[论坛观察](https://www.ghisler.ch/board/viewtopic.php?p=317449) |

新标签不会自动拆分为双栏。Arke 保留 F5 刷新，不套用其他工具的功能键布局。TC 启动位置可能受退出时保存选项影响。两个工具对 Alt 和 Ctrl 拖放的约定也有差别，因此保留 Arke 的 Ctrl 复制、Alt 询问和 Ctrl+Shift 创建快捷方式。

## Directory Opus 与 XYplorer

| Arke 选项 | 设置结果 | 依据或说明 |
| --- | --- | --- |
| 单击打开 | 关闭 | 两者提供单击选项，参考 [Opus 文件夹选项](https://www.gpsoft.com.au/help/opus12/Documents/Folder_Options.htm) |
| 文件夹顺序 | 始终在前 | [Opus 显示选项](https://www.gpsoft.com.au/help/opus12/documents/FolderOptions/Display1.htm)及 [XYplorer 手册的文件夹排序选项](https://www.xyplorer.com/download/XYplorerHelp.pdf#page=185) |
| 排序 | 名称升序 | 两者的常见初装顺序 |
| 视图 | 详细信息 | 参考两者的列表布局 |
| 显示扩展名 | 开启 | 参考两者的初装显示方式 |
| 日期 | 完整日期和时间 | 参考两者的日期列 |
| 标签栏 | 顶部 | [Opus 标签页文档](https://www.gpsoft.com.au/help/opus12/Documents/Tabs.htm)和 XYplorer 的列表上方标签栏 |

两者的隐藏文件、Ctrl+T、删除确认没有足够一致的依据，预设不改这些值，也不强制拆分窗格。

## macOS 访达

这里的“访达”指 macOS Finder。预设模仿部分浏览习惯，个人版本身仍运行在 Windows 上。

| Arke 选项 | 设置结果 | 依据或说明 |
| --- | --- | --- |
| 单击打开 | 关闭 | 双击打开 |
| 文件夹顺序 | 与文件混排 | [访达偏好设置](https://support.apple.com/guide/mac-help/mchlp2803/mac)和[文件夹置顶选项说明](https://osxdaily.com/2018/02/26/keep-folders-on-top-sorting-name-mac-finder/) |
| 排序 | 名称升序 | 参考列表排序 |
| 视图 | 大图标 | 参考图标视图 |
| 显示隐藏项目 | 关闭 | 参考访达隐藏项目的显示方式 |
| 点开头的文件视为隐藏 | 开启 | 兼容以点开头的隐藏文件习惯 |
| 显示扩展名 | 关闭 | 参考“显示所有文件扩展名”选项 |
| 日期 | 简短日期 | 例如“今天 07:49” |
| 文件大小 | 1 KB 为 1000 字节 | [苹果关于存储容量的说明](https://support.apple.com/en-us/102119) |
| 计算文件夹大小 | 关闭 | 参考列表中计算所有大小的选项 |
| 标签栏 | 顶部 | 对应访达工具栏附近的横向标签 |
| Ctrl+T | 在新标签打开主页 | Arke 主页包含最近访问的文件 |
| 新窗口起始位置 | 主页 | 同上 |
| 移入回收站前询问 | 关闭 | 参考移入废纸篓的行为 |

## 维护和检查

改变预设时一并更新 [onboarding.rs](../crates/app/src/onboarding.rs) 及本页，并用预设测试核对涉及的字段和值。对只有选项说明或初装观察的项目，调整前应在干净环境重新确认。

[快捷键](keyboard.md) · [界面设计规范](design.md) · [返回首页](../README.md)
