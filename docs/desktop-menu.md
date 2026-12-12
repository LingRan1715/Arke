# Arke 桌面右键菜单

LingRan1715 于 2026-12-12 修改，基于 [Koimsurai/Arke v0.13.0-rc.1](https://github.com/Koimsurai/Arke/tree/3f40e8d707e8379b17cb75acae7b71041bde3f3f)。这是非官方 Windows 试用分支，沿用原项目的 [AGPL-3.0-only](../LICENSE) 和 [版权声明](../NOTICE)。

## 如何试用

先让原版 Arke 在后台运行，再启动从本分支编译的 `ArkeDesktopMenu.exe`。它在独立进程中使用 Arke 的菜单绘制、图标、子菜单和键盘导航。原版依然负责浏览文件。两个进程可以一起退出，桌面菜单也可以单独关闭。

| 操作 | 结果 |
| --- | --- |
| 右键桌面空白处 | 新建、查看、排序、刷新、显示设置、个性化等 |
| 右键桌面文件或文件夹 | 显示适用于当前选择的命令。“在 Arke 中显示”会请求原版打开所在目录并选中项目 |
| 选择“更多选项” | 调出 Windows 菜单，可使用系统和第三方扩展命令 |
| 按住 Shift 再右键 | 直接使用 Windows 菜单 |
| 右键任务栏或其他窗口 | 继续由原程序处理 |
| 按 Esc | 收起当前层菜单 |
| 右键桌面空白处，选择“退出 Arke 桌面菜单” | 关闭本次接管，恢复 Windows 桌面右键 |

再次双击同名程序也可以关闭它。原版 Arke 的后台进程结束后，桌面菜单会自动退出。本模式不注册开机启动，不替换系统组件，不修改原有文件夹接管设置。重启电脑后需要重新启动。

## 构建与测试

在 Windows x64 上使用 Rust 1.100.0 的 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK，在仓库根目录运行以下 PowerShell 命令。

```powershell
cargo build --locked --profile release-fast --bin arke
Copy-Item -LiteralPath .\target\release-fast\arke.exe -Destination .\ArkeDesktopMenu.exe
.\ArkeDesktopMenu.exe
```

也可直接运行本分支生成的 `arke.exe --desktop-menu`。使用本分支生成的 `arke.exe --stop-desktop-menu` 可以结束桌面菜单进程。不要覆盖原版安装目录。

菜单测试使用默认测试配置，GPUI 在发布配置下会省略用于查找界面控件的标记。

```powershell
cargo test --locked -p arke-app --lib -- desktop_menu_ tests::context_menu:: tests::popup_menus:: --test-threads=1
```

## 实现与限制

- 入口在 `crates/app/src/desktop.rs`。仅在桌面模式下创建独立的焦点窗口，启动时读取原版外观偏好，菜单文案使用简体中文。
- `crates/app/src/platform/windows/desktop.rs` 使用 Windows 低级鼠标钩子判断右键按下、移动和松开。只在系统桌面列表上接管普通右键，通过无障碍接口定位图标，使用 Shell 视图识别选中项目。鼠标事件不会写入日志。
- `crates/app/src/explorer/menu/desktop.rs` 按选择生成桌面命令，复用原有菜单界面。桌面命令和文件夹内的命令有区别。删除、压缩软件扩展等操作请使用“更多选项”。
- 新建支持文件夹和文本文档，遇到同名项目会增加编号。系统虚拟图标、跨目录多选和超大选择的命令较少。仅普通 Windows 桌面经过验证，第三方桌面整理程序可能拦截右键。
- 原版升级后需要重新核对进程通信和兼容性。本分支不向原项目提交改动。
