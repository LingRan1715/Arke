# Linux 打包说明

> [!NOTE]
> 这里记录[原作者 Koimsurai 的 Arke](https://github.com/Koimsurai/Arke) 在 [v0.13.0-rc.1 基线](https://github.com/Koimsurai/Arke/tree/3f40e8d707e8379b17cb75acae7b71041bde3f3f) 中的 Linux 打包设计，供开发者阅读源码。**LingRan1715 的个人适配版目前只发布 Windows x64。** 需要个人版请看[安装指南](../../docs/installation.md)和[个人版发布页](https://github.com/LingRan1715/Limen/releases/latest)。

## 打包格式

上游对 `x86_64`、`aarch64` 分别构建同一套程序，按渠道包装成不同的安装文件。具体能下载到的文件以[原版的发布记录](https://github.com/Koimsurai/Arke/releases)为准。

| 上游文件名 | 安装方式 | 更新来源 |
| --- | --- | --- |
| `arke-<version>-linux-<arch>.tar.gz` | `install.sh` 安装到当前用户的 `~/.local`，不需要系统管理员权限 | 程序自行验证签名和更新 |
| `arke-<version>-linux-<arch>.deb` | `apt install ./arke-….deb` | 系统软件包管理器 |
| `arke-<version>-linux-<arch>.rpm` | `dnf install` 或 `zypper install` | 系统软件包管理器 |
| `arke-<version>-linux-<arch>.pkg.tar.zst` | `pacman -U` | 系统软件包管理器 |

### 个人目录安装

原版的 [install.sh](install.sh) 会寻找带 Linux 文件的最新稳定版，尚无稳定版时选可用候选版。先从可信的原版发布页获取并检查脚本，确认版本与目标目录后再运行。

- `sh install.sh` 将文件放在 `~/.local/arke.app`，在 `~/.local/bin/arke` 建立链接，菜单项和图标位于 `~/.local/share`。
- 再运行一次可更新或修复。`sh install.sh --uninstall` 用于移除该安装。
- `ARKE_VERSION` 可以指定版本，`ARKE_BUNDLE_PATH` 可以指定已有的本地压缩包。

### 系统软件包安装

`sh install.sh --package` 使用 apt、zypper、dnf 或 pacman。脚本需要相应的管理员授权才能添加上游签名仓库并安装 `arke` 软件包。它会检查仓库公钥文件的 SHA-256，pacman 本地签名还要核对指纹。

有可用 Linux 稳定版时优先选 `stable`，否则使用 `rc`。可用 `ARKE_CHANNEL` 指定其中一种。若该渠道还没有对应软件包，脚本应在写入系统配置前停止。

<a id="preview"></a>

## 预览阶段

上游在预览阶段通过 `v1.2.3-rc.N` 这样的候选版提供 Linux 文件。基线工作流允许稳定版暂时只发布 Windows。仓库变量 `LINUX_STABLE` 设为 `true` 后，稳定版也进入 Linux 的构建路径。相关配置见[上游保留的发布工作流](../../.github/workflows/release.yml)。

候选版安装跟随候选渠道。应用更新程序会跳过没有相应归档的版本，稳定版有对应压缩包后才可切换。上述规则描述上游的打包设计，本个人版的 Windows 发布按[独立构建流程](../../docs/lingran-release.md)执行。

## 目录中的文件

| 路径 | 功能 |
| --- | --- |
| [bundle.sh](bundle.sh) | 布置 `arke.app/`，包含主程序、视频宿主、菜单项、图标和许可文本，生成压缩包并用 [nFPM](https://nfpm.goreleaser.com) 生成三种系统包。上游 Linux 构建命令 `cargo xtask build <channel>` 随后写入校验值 |
| [install.sh](install.sh) | 用户级安装及软件包安装入口，设计参考 Zed |
| [nfpm.yaml](nfpm.yaml) | 配置 `/usr` 下的文件及 `/usr/share/arke/packaged-by` 渠道标识 |
| [应用元数据](io.github.koimsurai.Arke.metainfo.xml) | GNOME 软件和 KDE Discover 读取的 AppStream 数据，安装到 `/usr/share/metainfo`。打包时写入发布信息，可用 `appstreamcli validate` 检查 |
| [packaged-by](packaged-by/) | 各种安装来源的文本标识 |
| [icons](icons/) | 通过 `cargo run -p genicon` 生成的 PNG 图标 |
| [build-deps.sh](build-deps.sh) | 构建依赖。上游持续集成使用 AlmaLinux 9，也提供 Debian 和 Ubuntu 路径 |
| [smoke-test.sh](smoke-test.sh) | 在容器里安装系统包和压缩包并检查能否启动，覆盖 Debian 12、Ubuntu 22.04 与 24.04、Fedora、AlmaLinux 9、Arch 和 openSUSE Tumbleweed |

AUR 构建配方和 Nix 配置在上游的 [Koimsurai/arke-packages](https://github.com/Koimsurai/arke-packages)，从已发布文件生成。

菜单项由 `arke --desktop-entry` 输出，包含程序支持的语言。`bundle.sh` 需要运行待打包的程序，各架构应在能运行该程序的环境中构建。系统安装还可以用 `arke --polkit-policy` 生成 `/usr/share/polkit-1/actions/io.github.koimsurai.Arke.policy`，供 `pkexec` 调用 `/usr/bin/arke --admin-helper`。用户目录中的可替换程序不使用这份策略，需要授权的操作由系统逐次确认。

## 运行环境

上游工作流以 AlmaLinux 9 容器中的 glibc 2.34 为目标。可在已编译程序上查看最高依赖版本。

```sh
objdump -T arke | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1
```

这个目标覆盖 AlmaLinux 和 Rocky 9、Ubuntu 22.04 及以上、Debian 12 及以上等环境。在较新的系统直接重建可能提高 glibc 要求。实际能否运行还取决于桌面和图形库。

- 主程序链接 `libxcb`、`libxkbcommon` 和 `libxkbcommon-x11`，运行时加载 Wayland 客户端和 Vulkan，缺少 Vulkan 时尝试 EGL。
- 视频快速预览使用与主程序同目录下的 `arke-video-host`，只有它链接 GStreamer 1.x。缺少运行库时程序记录原因，视频仍可显示静态预览。
- 常用播放库包括基础插件、good 和 libav。Fedora 可能需要 `gstreamer1-plugins-bad-free` 和 `gstreamer1-plugin-openh264` 等提供 AV1、H.264 解析和解码。openSUSE 使用相应的 `gstreamer-plugins-*` 包名。以系统软件源和日志提示为准。
- 没有 `ffprobe` 时，视频宿主也能读取部分属性。桌面缺少视频缩略图工具时，它还可生成缩略图。

<a id="updates"></a>

## 更新方式

归档安装由应用在发布页选择对应架构的文件，核对 Minisign 签名和 SHA-256 后一并替换主程序与视频宿主，见[更新实现](../../crates/app/src/update.rs)。

系统包安装在 `/usr/share/arke/packaged-by` 写入 `deb`、`rpm` 或 `archlinux`。设置中的更新入口会提示使用相应包管理器。发行版也可以在编译时设置 `ARKE_PACKAGED_BY`，支持 `deb`、`rpm`、`archlinux`、`apt`、`dnf`、`zypper`、`pacman`、`aur` 和 `nix`。位于 `/nix/store/` 的程序交由 Nix 管理。

上游 [arke-packages 仓库](https://github.com/Koimsurai/arke-packages)负责 APT、RPM 与 pacman 的稳定和候选渠道。其工作流从发布附件获取软件包，核对、签名并生成索引，再发布到 GitHub Pages。Nix 的相应配置也由该项目维护。使用这些渠道前请核对原仓库当前说明和实际发布状态。

## 发布来源与待验证项

原版 GitHub 发布页、安装脚本、软件包仓库和其他平台的软件源有各自的维护者。其他人也可能重新打包。反馈前请在“设置 → 关于与更新 → 反馈问题”中检查安装来源，区分 Linux 上游、第三方软件包和本个人版。

原版基线记录的后续工作包括 AUR 的 `arke-bin` 发布条件、Flathub 清单及文件系统权限适配，以及在真实 aarch64 硬件上验证持续集成构建。这些记录不代表个人版的发布计划。

[项目结构](../../docs/architecture.md) · [索引服务](../../docs/change-journal.md#上游-linux-实现) · [返回个人版首页](../../README.md)
