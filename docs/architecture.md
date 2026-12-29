# 项目结构与依赖关系

本文说明 Rust 工作区如何分层，以及个人版的代码入口。[开发指南](../.github/CONTRIBUTING.md)介绍构建与测试，[设计规范](design.md)说明界面组件和交互规则。

## 个人版从哪里看起

| 功能 | 主要入口 | 分工 |
| --- | --- | --- |
| 桌面右键 | [应用层](../crates/app/src/desktop.rs) · [Windows 桌面](../crates/app/src/platform/windows/desktop.rs) · [桌面菜单](../crates/app/src/explorer/menu/desktop.rs) | 常驻与弹窗、桌面点击识别、命令组装 |
| 普通权限运行 | [升级迁移](../crates/app/src/platform/windows/admin_session.rs) · [权限决策](../crates/platform/src/windows/elevation.rs) · [启动入口](../crates/app/src/lib.rs) | 旧登录任务核验、普通自启、按需提权 |
| 安装与更新 | [安装配置](../installer/arke.iss) · [构建脚本](../tools/build-lingran.ps1) · [版本信息](../crates/app/src/build_info.rs) · [更新验签](../crates/app/src/update_sig.rs) | 应用登记、打包、仓库链接和更新身份 |

## 工作区中的包

Rust 的代码包称为 crate。下表列出主要包及其在工作区里的依赖，实际配置以各包的 `Cargo.toml` 为准。

| 包名 | 职责 | 主要内部依赖 |
| --- | --- | --- |
| `arke-formats` | Office Open XML、Markdown、EXIF、文本编码、代码高亮与设计文件缩略图 | 无 |
| `arke-notes` | 变更条目、更新日志的解析与生成，供应用和开发工具共用 | 无 |
| `arke-core` | 目录模型、排序、筛选、索引、压缩包、`wide()` | formats |
| `arke-remote` | 通过 `Fs` 接口访问 SFTP、WebDAV 和手机 | core |
| `arke-ui` | GPUI 组件、主题、图标、动效、文字输入和弹窗 | core |
| `arke-platform` | 将系统调用包装为平台无关的接口 | core、remote |
| `arke-indexd` | 可选的搜索服务。Windows 使用 NTFS 主文件表和 USN 日志，Linux 使用 fanotify 及自有记录 | core |
| `arke-video` | 视频宿主协议和消息循环，Linux 下还包含帧共享内存及传递句柄的套接字 | 无 |
| `arke-app` | 窗口、标签页、窗格、设置和平台衔接 | 上述应用相关包 |
| `arke-video-host` | 上游 Linux 的独立视频宿主。通过 GStreamer 播放快速预览视频，补充缺失的视频属性和缩略图 | video |

`arke-app` 提供库 `arke_app`，可执行程序的 `main.rs` 调用 `arke_app::run`，测试和性能测量得以复用同一实现。底层包不反向依赖应用。应用界面依赖 GPUI 的部分集中在 `arke-app` 和 `arke-ui`。

Linux 的视频宿主安装在主程序旁。只有它链接 GStreamer，未装该组件的环境仍能启动主程序。详见 [video_host.rs](../crates/app/src/video_host.rs)。GPUI 等依赖的本地修订保存在 [third_party](../third_party/README.md)，可用 `cargo xtask gpui-patches check` 检查。

## 平台层

跨平台功能通过 `arke-platform` 提供，各操作系统分别实现。`types`、`error`、`paths`、`http`、`takeover`、`tray`、`menu_handler` 保存共用的类型和逻辑。应用通过 [platform.rs](../crates/app/src/platform.rs) 使用这些能力。

- `crate::shell::Shell` 抽象文件操作、菜单、位置和图标，测试可以替换成模拟实现。`SystemShell` 在 [windows.rs](../crates/app/src/platform/windows.rs) 等位置衔接平台能力与应用状态。
- `platform::sys` 提供测试通常不替换的系统查询函数，各平台使用一致的签名。
- `takeover`、`tray`、`http`、`context_menu` 等模块提供较大功能的统一入口。

平台层需要设置、译文或版本号时，由应用传入。`PlatformError` 转换为 `ShellError` 后，应用从语言资源中取出面向用户的提示。仅在 Windows 上存在的卸载器、旧工具、菜单和缩略图宿主等可在 `#[cfg(windows)]` 下直接使用 `arke_platform::windows`。

尚未适配的平台使用 [unported.rs](../crates/app/src/platform/unported.rs) 中同名的占位实现，返回空、无操作或“不支持”。这让共享代码可以接受跨平台编译检查。需要时设置 `ARKE_UNPORTED=1` 仅用于检查，不能据此判断该平台已经受支持。

自绘标题栏与边框由 `arke_ui::chrome` 管理。`caption_area` 标记拖动区或标题栏按钮，在 Windows 上响应命中测试，在其他平台根据鼠标事件移动、最大化和关闭。`resize_frame` 为客户端绘制的窗框提供缩放边缘。

## 共用工具

| 入口 | 用途 |
| --- | --- |
| `arke_core::wide(s)` | 生成 Windows 接口使用的、以空字符结尾的 UTF-16 字符串 |
| `arke_platform::spawn_thread(name, f)` | 创建命名的后台线程，记录创建失败 |
| `arke_platform::paths` | 解析 `%APPDATA%`、`%LOCALAPPDATA%` 以及其他平台的 XDG 配置、状态和缓存目录 |

## 组件

控件统一放在 `arke_ui::components`，新界面优先复用。需要新的外观时增加变体。

- `Button` 有描边、强调、轻量、弱化、危险等样式和行内、对话框尺寸。`IconButton` 提供 20、24、26、32 像素尺寸。`Toggle` 表示保持按下状态的工具按钮。
- `Switch`、`Checkbox`、`Link`、`Card`、`MenuRow` 分别用于开关、复选框、链接、设置或属性卡片与菜单行。
- `Dropdown` 和 `DropdownOption` 组成下拉列表。`Dialog` 管理遮罩、面板、焦点循环和淡入淡出，按钮区使用 `DialogButtons`。
- `Segmented` 配合 `segment` 生成分段选择器。`Keycap` 显示按键。输入框外层使用 `field_frame` 或 `search_frame`。

每个控件都通过 GPUI 的 `RenderOnce` 接收文本、图标、状态和事件处理函数。控件只读取主题中的尺寸与配色，并向屏幕阅读器报告角色、名称和状态。应用可通过 `into_div()` 附加工具提示、快捷键等行为。

控件状态使用主题定义的颜色。在云母和亚克力背景上，直接降低透明度会透出桌面。实心按钮悬停和按下使用 `accent_hover`、`accent_pressed` 或相应的危险色，禁用时用 `fill_disabled` 和 `text_on_disabled`。其他控件分别用 `wash`、`wash_strong`、`text_disabled`，键盘聚焦时显示 `focus_ring`。

## 绘制和状态

- `render` 只负责绘制。系统调用和文件写入应放到其他流程。
- 用 `Selection::revision`、目录列表的代次和版本或原地字段比较判断变化，避免为比较而复制整个状态。
- 视图展示的数据通过调用 `cx.notify()` 的方法更新。长列表用 `Arc<[T]>`、`Rc<[T]>` 共享，或按需借用。

## 如何检查

1. **Cargo** 根据各清单约束可引用的依赖。
2. **编译检查** 使用工作区配置和 `clippy.toml`。模块用 `foo.rs` 与 `foo/` 并列。每段 `unsafe` 只执行一个不安全操作并附 `// SAFETY:` 说明。锁优先使用 `parking_lot`。
3. **[源代码检查](../crates/app/src/tests/source_checks.rs)** 覆盖平台依赖、路径声明、重复辅助函数、PowerShell 启动位置、本地化、主题、共享控件与针对单个第三方程序的特例。局部控件例外需要理由。
4. **[持续集成](../.github/workflows/ci.yml)** 包含平台无关包和应用的跨平台检查，避免 Windows 专有实现进入共享层。个人版实际发布范围见[构建与更新](lingran-release.md)。
