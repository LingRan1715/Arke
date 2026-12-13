# Arke 桌面右键菜单

[LingRan1715/Arke 的 lingran 分支](https://github.com/LingRan1715/Arke/tree/lingran)最初基于 [Koimsurai/Arke v0.13.0-rc.1](https://github.com/Koimsurai/Arke/tree/3f40e8d707e8379b17cb75acae7b71041bde3f3f)。LingRan1715 于 2026-12-13 将桌面菜单整合进 Windows 主程序，并为非官方增强版加入独立安装程序和更新签名。沿用原项目的 [AGPL-3.0-only](../LICENSE) 和 [版权声明](../NOTICE)。

从[增强版发布页](https://github.com/LingRan1715/Arke/releases)下载以 `-setup.exe` 结尾的 Windows x64 安装包。已有整合版可选择原目录直接升级。请勿同时启用原版和增强版的系统接管功能，两者共用设置和搜索服务。发布页同时提供相应版本的源码、构建说明、校验值和更新签名。

![桌面右键菜单的“更多选项”子菜单示意](../.github/assets/lingran-desktop.svg)

## 启用和关闭

1. 如果此前启用了独立试用版，先退出旧的 `ArkeDesktopMenu.exe`，再通过托盘退出原版 Arke。已有的常驻进程会接收新启动的窗口请求。
2. 启动本分支构建的 `arke.exe`，打开 **设置 → 集成 → 在桌面使用 Arke 右键菜单**。新选项默认关闭，打开时会同时启用后台运行。文件夹接管和 Win+E 可以分别设置。
3. 右键桌面空白处或图标，悬停或点击 **更多选项**。与 Arke 文件夹窗口一样，子菜单按当前选择加载系统和第三方命令。若在右键菜单设置中启用直接展开，这些命令会列在主菜单里。

| 操作 | 结果 |
| --- | --- |
| 右键桌面空白处 | 新建、查看、排序、刷新、显示设置、个性化等 |
| 桌面空白处 → 新建 | 显示 Windows 提供的快捷方式、文档、压缩文件等。可用类型随已安装的软件变化 |
| 桌面空白处 → 更多选项 | 同时列出桌面专用命令和桌面文件夹的命令，如“通过 Code 打开”和 NVIDIA App |
| 右键文件或文件夹 | 显示适用于当前选择的命令。可在 Arke 中显示文件或打开文件夹 |
| 复制路径 | 遵循“复制路径的格式”设置，可加引号、保留原样或改用正斜杠 |
| 按 Esc | 收起当前一层，继续按可关闭主菜单 |
| 按住 Shift 再右键 | 临时打开 Windows 菜单 |
| 右键任务栏或其他应用 | 由原程序处理 |
| 在集成页关闭桌面菜单 | 立即恢复 Windows 桌面右键，Arke 继续运行 |

通过托盘退出 Arke 后桌面也会恢复 Windows 菜单。关闭“关闭窗口后继续在后台运行”会同时关闭桌面接管。如果希望登录后自动启用，请在 Arke 常规设置中打开登录时启动。

## 构建与测试

在 Windows x64 上使用 Rust 1.100.0 的 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK，在仓库根目录运行以下 PowerShell 命令。

```powershell
$env:ARKE_VERSION = '1.0.1'
$env:ARKE_CHANNEL = 'dev'
$env:ARKE_RELEASES_REPO = ''
cargo build --locked --profile release-fast --bin arke
```

上述开发构建关闭在线更新，默认输出是 `target\release-fast\arke.exe`。如需隔离测试，可先在测试程序旁创建 `data` 文件夹，再启动测试程序。便携模式不接管文件夹和 Win+E。正式安装包的构建方法见[增强版发行说明](lingran-release.md)。

```powershell
cargo test --locked -p arke-app --lib -- desktop_menu_ tests::context_menu:: tests::popup_menus:: explorer::menu:: workspace::settings_panel:: settings::tests:: tests::source_checks:: --test-threads=1
cargo clippy --locked -p arke-app --lib --tests --no-deps -- -D warnings
```

## 实现和限制

- `crates/app/src/desktop.rs` 监听常驻 Arke 的设置，按需创建和销毁弹窗。桌面菜单与普通窗口共享应用服务、语言和外观。
- `crates/app/src/platform/windows/desktop.rs` 只接管系统桌面列表上的普通右键。通过 Windows 无障碍接口和 Shell 视图识别选择，右键拖动交还桌面处理。关闭开关会卸载鼠标钩子。
- `crates/app/src/explorer/menu/desktop.rs` 使用 Arke 的菜单组件。“更多选项”复用文件夹窗口的加载、去重、展开和执行逻辑。空白处由隔离进程分别读取 Windows 桌面和实际桌面目录的菜单，图标仍使用所选项目。具体命令取决于所选内容、已安装的扩展和 Arke 菜单偏好。
- “新建”加载期间或系统菜单读取失败时，仍可新建文件夹和文本文档，同名时自动编号。其他类型交给 Windows 的原命令创建。选择“快捷方式”会打开系统向导，可在向导中取消。
- 无法定位的混合选择和超大选择只提供安全可用的命令。第三方桌面整理工具可能会先收到右键事件。
- 这是非官方构建，不会自动更新到上游发行版。需要回到原版时，先关闭个人版的系统接管并退出，再按[安装指南](installation.md)切换。
