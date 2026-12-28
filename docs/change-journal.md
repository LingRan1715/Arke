# 搜索索引与文件系统变更日志

Windows 在 NTFS 卷上维护 USN 变更日志，记录文件和目录的创建、重命名、修改和删除。Windows Search、备份工具、Everything 和 Limen 等程序可以读取同一份记录。相关机制见[微软的 USN 文档](https://learn.microsoft.com/zh-cn/windows-server/administration/windows-commands/fsutil-usn)。

## Limen 如何追上离线期间的变化

开启“设置 → 搜索”中的实时更新后台服务后，Limen 会随索引保存上次读取的位置。再次启动时，服务从该位置继续读取，把应用关闭期间的变化补回索引。

未启用服务时，Limen 通过监听文件夹维持索引，不读取 USN 日志。当前版本只读取现有日志，不扩大或删除它。

在 **设置 → 集成 → 权限与服务** 可核对 `LimenIndex` 是否安装、当前版本以及通信状态。遇到其他账户的服务或协议不匹配时请先确认归属，仍可在普通文件夹内搜索。全盘搜索需要建立可用索引，首次扫描尚未完成时结果可能不全。

## 哪些位置进入全盘搜索

在 **设置 → 搜索 → 系统默认排除** 查看高频变化的缓存、临时目录和系统目录。默认仍能找到这些文件夹本身。需要搜索其中的文件时，可以逐项加回。映射的 WebDAV 位置需要手动加入。查看最近一小时改动最多的文件夹时，点 **显示最新** 刷新次数。

索引按磁盘保存。同一配置目录中的兼容合并索引可以读取，下一次合并变更时再拆分。Limen 不会接管旧的 `ArkeIndex` 服务或跨产品复用索引文件。拔掉移动硬盘后，其他盘的更新不会清空该盘的索引。重新接入后，Limen 会检查能否接着上次的位置继续读取。

日常变更追加到对应磁盘的索引日志，保存内容后才记录已处理到的系统日志位置。中断后可能再次处理部分变更。逐目录重建时，如果磁盘正在忙，扫描会放慢。

## 为什么有时要重建索引

日志容量有限，旧记录会滚动淘汰。上游在部分驱动器上观察到默认容量约为 32 MB，能覆盖多久取决于文件变化频率。以下情况可能让 Limen 无法从上次位置继续读取。

- 程序关闭期间的改动太多，所需记录已被覆盖。
- 日志被移除或重建，原来的读取位置已经失效。

此时 Limen 会重新扫描相应卷。启用服务后可直接读取主文件表。重建期间原索引仍能响应搜索。日志里以 `global search: rebuilding` 开头的条目说明原因。偶尔重建属于正常情况。若希望减少重建，可在 **设置 → 常规** 开启 **关闭窗口后继续在后台运行**。

## 为什么没有调整日志容量的开关

早期原版允许扩大日志。根据[原项目问题 150](https://github.com/Koimsurai/Arke/issues/150)中的实测，在所测 Windows 11 系统上，把 128 MB 改为 32 MB 的请求即使返回成功，等待、填满并重新挂载后容量仍未缩小。因为该记录由多个程序共用，Limen 已取消修改容量的选项。

### 查看当前大小

如果只是查看状态，可在有相应权限的终端中运行查询命令，把盘符换为目标卷。

```powershell
fsutil usn queryjournal C:
```

已有较大日志通常只会多占一些磁盘空间。为恢复默认容量而重建系统日志会影响所有读取者，Windows Search、备份工具和 Limen 等可能需要完整扫描。正在使用 DFS 复制的服务器还可能触发重新同步。日常排查 Limen 搜索问题无须清除系统日志。涉及系统维护时，请先阅读[微软对复制与索引的警示](https://learn.microsoft.com/zh-cn/windows-server/administration/windows-commands/fsutil-usn)。

## 上游 Linux 实现

这一节介绍仓库保留的 Linux 源码。个人版发布的是 Windows x64 安装包。

- **监听策略**　Linux 版可选的 `arke-indexd.service` 由 systemd 在启动时运行，通过 fanotify 按整个文件系统监听。未安装服务时使用 inotify，每个文件夹都需要监听额度。达到上限后，部分文件夹会改为每日检查。
- **记录内容**　服务把有变更的路径保存在 `/var/lib/arke-indexd`，不保存文件内容。每块磁盘最多保留最近 262,144 次变化，超出时重新扫描该盘。
- **用户可见范围**　每位启用服务的用户都需要登记。服务只返回该用户有权打开的目录中的变化。
- **btrfs**　服务在自身可见的环境中只读挂载文件系统顶层，以便跟踪 Fedora、openSUSE 等系统的 `/`、`/home` 子卷。
- **停止与恢复**　正常停止会保存日志，下次启动接续。异常断电、崩溃、卸载磁盘后可能从头开始。服务未运行期间的变化由每日检查补齐。
- **程序位置**　有包管理器安装的 `/usr/bin/arke` 时使用该副本。其他位置的程序会先复制到 `/usr/local/sbin/arke-indexd`，保证以系统权限运行的文件由系统管理员管理，并满足相关 SELinux 路径要求。
- **临时挂载**　USB、`nofail` 和自动挂载的卷在 Arke 第一次查询时先扫描再跟踪。挂载点被卸载或替换后，相关文件夹会重新检查。网络与 FUSE 文件系统由应用自行监听。

NixOS 的 `/etc` 来自系统配置，需在配置中导入上游软件包模块。下例属于上游打包方式。

```nix
# flake.nix 中的依赖项
# inputs.arke-packages.url = "github:Koimsurai/arke-packages";
imports = [ inputs.arke-packages.nixosModules.default ];
programs.arke.enable = true;
programs.arke.searchService.enable = true;  # 对普通用户启用，也可通过 .users 指定用户
```

移除普通 Linux 软件包前可关闭实时更新开关，或在明确需要卸载服务时使用 `sudo arke --indexd uninstall`。仅移除程序包可能遗留无法启动的服务。详见[Linux 打包说明](../packaging/linux/README.md)。

[搜索语法](search.md) · [Windows 系统改动](system-changes.md) · [返回首页](../README.md)
