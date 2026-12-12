# Arke 会对系统做哪些改动

[个人版安装指南](../README.zh-CN.md) · [桌面菜单](desktop-menu.md) · [管理员模式](admin-preview.md) · [安全说明](../SECURITY.md)

以下说明针对 LingRan1715 的 Windows x64 个人版。安装、文件夹接管、桌面右键、搜索服务和管理员常驻分别设置。**只想使用桌面菜单，普通权限即可。**

## 文件与快捷方式

| 位置 | 用途 |
| --- | --- |
| `%APPDATA%\Arke` | 用户设置、文件夹处理方式备份、已知主机等 |
| `%LOCALAPPDATA%\Arke` | 索引、日志和已下载的更新 |
| `%LOCALAPPDATA%\Programs\Arke-Integrated` | 仅为当前用户安装时的默认程序目录 |
| `C:\Program Files\Arke-Integrated` | 为所有用户安装时的典型默认程序目录。实际位置由系统的 Program Files 目录决定 |
| Windows 凭据管理器 | 仅在勾选记住密码后保存 SFTP 和 WebDAV 凭据 |

普通模式下，登录启动和开始菜单选项通过相应的快捷方式实现。安装程序还会在 Windows 的“已安装的应用”中登记卸载项。便携测试版使用程序旁的 `data` 目录保存配置，详见[选择安装方式](../README.zh-CN.md#选择安装方式)。

## 安装权限和登录启动

为当前用户安装通常不需要提升权限。为所有用户安装时，Windows 会要求确认并登记供管理员程序使用的文件夹处理组件。

个人版从 1.0.1 开始提供可选的管理员模式。在受保护的默认安装目录中选择此项后，安装程序为**当前登录的管理员账户**登记名称以 `Arke - LingRan` 开头的计划任务。任务只启动已安装的程序。打开登录时启动后由 Windows 在该用户登录时启动会话，普通的启动文件夹中无需再放一份快捷方式。

窗口右上角的盾牌代表管理员权限。关闭登录时启动仅取消自动启动。要改回普通权限，请按[关闭管理员模式的方法](admin-preview.md#启用和关闭)重新运行安装程序。

## 搜索服务

在“设置 → 搜索”中启用实时更新时，Windows 可在用户授权后安装 `ArkeIndex` 服务。它读取文件系统的主文件表和变更日志来维护索引，不读取文件正文，也不返回其他用户个人目录内的文件名。服务通过本机命名管道与指定账户通信。

服务登记位于 `HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\ArkeIndex`。可从搜索设置移除。搜索服务进程与管理文件的窗口各有用途，看到多个进程不等于有多份安装。详见 [NTFS 变更日志](change-journal.md)。

## 用 Arke 打开文件夹

在“设置 → 集成”开启后，Arke 接收当前 Windows 账户的文件夹打开请求，包括部分浏览器和编辑器的“在文件夹中显示”。控制面板等无法显示的位置交回文件资源管理器。

- **当前用户**　修改 `HKEY_CURRENT_USER\Software\Classes` 下 `Folder` 的 `open` 和 `explore` 操作。只有启用“Win+E 和文件资源管理器图标也打开 Arke”后，才同时处理该入口。
- **管理员程序**　任务管理器等程序可能不读取用户级登记。安装或修复时可在授权后，把 COM 组件的 `CLSID` 和 `AppID` 写入 `HKEY_LOCAL_MACHINE\Software\Classes`。标识符为 `{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}`，按交互用户启动。此登记负责转交请求，窗口权限由所选运行模式决定。
- **修复**　若“打开文件所在的位置”提示“没有注册类”，可在“设置 → 集成 → 用 Arke 打开文件夹”中选择修复，核对 Windows 的授权提示。日常使用普通权限也可修复此项。
- **还原**　原来的处理方式保存在 `%APPDATA%\Arke\folder-handler-backup.json`。关闭开关或执行 `arke --restore-explorer` 会尝试恢复。移除机器级登记可能需要管理员确认。

部分 `explorer.exe /select,...` 请求会直接启动系统窗口。Arke 在后台观察这些窗口并按设置接手。某些 Windows 版本会直接处理 `Win+E`，Arke 因此也可监听这个组合键。相关诊断记录事件间隔、修饰键等状态，不记录输入正文。

## 桌面右键

“在桌面使用 Arke 右键菜单”默认关闭。打开时会启用后台运行，在桌面列表上识别空白处、图标和选择，弹出 Arke 菜单。它不接管任务栏或其他应用的右键，也不会更换 Windows 桌面进程。

按住 `Shift` 再右键可临时使用 Windows 菜单。关闭此开关会解除监听。退出 Arke 后也会恢复系统菜单。详见[桌面右键菜单](desktop-menu.md)。

## 网络访问

启用自动更新后，程序会定期向 GitHub 查询 [LingRan1715/Arke 的发布记录](https://github.com/LingRan1715/Arke/releases)，通常约每小时一次。可在“设置 → 关于与更新”管理。主动打开网络共享、SFTP 和 WebDAV 时也会连接相应服务。

“下载线路”可以填写更新用的 HTTPS 镜像前缀或 HTTP 代理 `主机:端口`。留空时直连 GitHub。所选服务可能看到你的 IP 和请求的版本。线路不可用时程序可回退至直连，并在设置中提示。下载的更新要通过此分支的签名验证。

## 移除 Arke

1. 等待文件操作完成，备份需要保留的配置，确认已保存的远程连接可以重新建立。
2. 可先在“集成”中关闭桌面菜单和文件夹接管，再从 Windows 的“已安装的应用”或“设置 → 关于与更新 → 从这台电脑卸载 Arke”卸载。
3. 按需选择“保留设置”。卸载可能移除登录任务、快捷方式、跳转列表、搜索服务、已保存的连接密码和本地缓存。即使保留设置，也请在重装后重新检查搜索与集成。搜索服务和机器级组件的移除可能提示管理员确认。

命令行的 `arke --uninstall --dry-run` 仅列出拟移除的项目。实际卸载使用 `--uninstall`，可配合 `--keep-settings` 保留设置或 `--quiet` 减少对话框。系统要求的授权提示仍可能出现。若来自其他包管理器，请按原安装渠道移除其管理的程序文件。

直接删除程序可能使系统仍指向不存在的文件。若误删后文件夹无法打开，可从一份可信的 Arke 副本运行 `arke --restore-explorer`。

## 上游 Linux 实现

个人版未发行 Linux 安装包。上游 Linux 代码在 `~/.config` 下的 `mimeapps.list` 或桌面环境专属文件里设置 `inode/directory`。浏览器等程序通过会话总线的 `org.freedesktop.FileManager1` 发出定位请求，激活文件位于 `~/.local/share/dbus-1/services`。关闭接管时恢复原记录。

GNOME 的 `Super+E` 通常跟随默认文件管理器。KDE Plasma 的 `Meta+E` 默认绑定 Dolphin，如需更换，要在系统设置的键盘快捷键中先取消 Dolphin 的绑定再为目标应用分配。更多信息见[上游 Linux 打包说明](../packaging/linux/README.md)。
