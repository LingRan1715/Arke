<p align="center"><img src="crates/app/assets/brand/arke.svg" width="80" alt="Arke 文件夹标志"></p>

<h1 align="center">Arke 桌面增强版</h1>

<p align="center"><strong>LingRan1715 的个人适配版 · 非官方</strong></p>

<p align="center">
  原作者 <a href="https://github.com/Koimsurai">Koimsurai</a> ·
  <a href="https://github.com/Koimsurai/Arke">原项目 Arke</a> ·
  个人版 1.1.0 已合入 <a href="https://github.com/Koimsurai/Arke/tree/b7254b96c246b9927871c9611f3a24505cf2d61f">v0.13.0-rc.3</a>
</p>

<p align="center">
  <a href="https://github.com/LingRan1715/Arke/releases/latest"><strong>下载 Windows x64 个人版</strong></a> ·
  <a href="docs/installation.md">安装指南</a> ·
  <a href="CHANGELOG.zh-CN.md">更新日志</a>
</p>

我把 Arke 的右键菜单带到了 Windows 桌面。这个版本按我的日常使用习惯调整，由 [LingRan1715](https://github.com/LingRan1715) 独立维护和发布。

## 最近一次更新 · 1.1.0（2026-12-16）

**桌面和 Arke 窗口现在共用同一套文件右键菜单。** 在 **设置 → 集成** 开启 **在桌面使用 Arke 右键菜单** 后，两处使用相同的排序、隐藏项和固定项。

- **文件与快捷方式**　右键压缩包可以直接解压。Windows 提供相应命令时，两处都能看到“以管理员身份运行”和“共享”。菜单为加载中的扩展预留空间，避免分几次变高。
- **桌面右键拖动**　从空白处拖动可以框选图标。拖动文件后可以选择移动、复制或创建快捷方式，按 `Esc` 取消。按住 `Shift` 再右键可打开 Windows 菜单。
- **安装与权限**　安装程序统一为所有用户安装。Arke 日常以普通权限运行，写入受保护目录等操作单独请求授权。旧版管理员常驻改为普通登录启动，保留原来的自启偏好。
- **文件选择窗口**　移除 1.0.3 的实验性接管功能。其他应用的打开文件、选择文件夹和另存为窗口由原应用或 Windows 处理。
- **便携测试**　用[项目启动脚本](docs/installation.md#项目便携测试)开启新测试会话时，自动备份并单向同步安装版的菜单、外观、文件显示、快捷键和收藏等偏好。

**升级前请确认安装位置。** 安装在默认系统目录的用户可原地升级。旧版若仅为当前用户安装，请先阅读[迁移说明](docs/admin-preview.md)，备份设置和连接信息后再卸载旧版。

[1.1.0 发布页](https://github.com/LingRan1715/Arke/releases/tag/v1.1.0) · [桌面菜单用法](docs/desktop-menu.md#快捷方式菜单) · [完整更新日志](CHANGELOG.zh-CN.md#110-2026-12-16)

## 相比原版，改了什么？

原版已经支持多标签、双栏、预览、搜索、文件夹接管和 `Win+E`。个人版保留这些功能，并提供以下 Windows 集成选项。

| 原版 v0.13.0-rc.3 | 个人版 1.1.0 |
| --- | --- |
| **桌面右键** 由 Windows 处理 | 可以让 Arke 接管桌面空白处和图标的右键，任务栏保持原样 |
| **更多选项** 在桌面沿用系统菜单 | 像 Arke 文件夹窗口一样，在旁边展开子菜单，按所选项目加载扩展命令 |
| **运行权限** 默认为普通权限，按操作请求授权 | 普通权限常驻，受保护操作按需授权 |
| **登录启动** 支持普通权限自启 | 按账户保留自启偏好，升级时核对并清理旧版高权限任务 |
| **安装与更新** 跟随原作者的版本和发布渠道 | 所有用户安装，只接收本分支的签名正式版更新 |

[查看原版基线到个人版 1.1.0 的代码差异](https://github.com/LingRan1715/Arke/compare/b7254b96c246b9927871c9611f3a24505cf2d61f...v1.1.0) · [查看修改声明](NOTICE)

## 第一次使用

1. 在[个人版发布页](https://github.com/LingRan1715/Arke/releases/latest)下载文件名以 `-setup.exe` 结尾的 Windows x64 安装包。运行安装程序，按 Windows 提示确认安装权限。
2. 打开 **设置 → 集成 → 在桌面使用 Arke 右键菜单**。开启后，Arke 会在后台维护菜单，无需另装桌面助手。
3. 在桌面空白处右键，移到 **更多选项** 查看扩展命令。按住 `Shift` 再右键可以临时使用 Windows 菜单。

![桌面菜单示意。指向“更多选项”会在右侧展开扩展命令，按住 Shift 再右键可使用 Windows 菜单。](.github/assets/lingran-desktop.svg)

菜单内容取决于所选文件、已安装的扩展和菜单设置。文件夹接管和 `Win+E` 可分别设置。详细用法见[桌面右键菜单](docs/desktop-menu.md)。

### 登录启动与访问权限

在 **设置 → 常规** 分别管理登录时启动和关闭窗口后继续在后台运行。日常窗口使用普通权限。需要写入受保护的位置时，确认 Windows 授权提示后再执行，取消会放弃本次授权。任务管理器的文件定位使用单独的系统登记。旧版升级前请阅读[权限与迁移说明](docs/admin-preview.md)。

## 下载、源码与更新

| 需要什么 | 去哪里找 |
| --- | --- |
| 最新个人版 | [最新正式发布](https://github.com/LingRan1715/Arke/releases/latest) · [全部历史版本](https://github.com/LingRan1715/Arke/releases) |
| 1.1.0 版文件 | [安装包](https://github.com/LingRan1715/Arke/releases/download/v1.1.0/arke-1.1.0-setup.exe) · [单文件程序](https://github.com/LingRan1715/Arke/releases/download/v1.1.0/arke-1.1.0.exe) · [对应源码](https://github.com/LingRan1715/Arke/releases/download/v1.1.0/arke-1.1.0-source.zip) |
| 原作者发布的版本 | [Koimsurai 的原版发布页](https://github.com/Koimsurai/Arke/releases) |

个人版从 `1.0.0` 开始独立编号，版本号不能和原版直接比较。从 `1.0.2` 起只接收 `LingRan1715/Arke` 发布的签名正式版更新。原版和个人版共用部分用户数据及搜索服务，切换前请备份设置，避免同时接管系统。

## 文档导航

| 用途 | 说明 |
| --- | --- |
| 日常操作 | [功能一览](docs/features.md) · [快捷键](docs/keyboard.md) · [搜索语法](docs/search.md) · [初次使用时的布局](docs/onboarding-presets.md) |
| 系统集成 | [桌面菜单](docs/desktop-menu.md) · [权限与迁移](docs/admin-preview.md) · [系统改动与卸载](docs/system-changes.md) · [搜索索引](docs/change-journal.md) |
| 安全与反馈 | [下载验证和安全问题](SECURITY.md) · [问题反馈与参与开发](CONTRIBUTING.md) · [功能边界](docs/what-arke-wont-do.md) |
| 开发与发布 | [文件结构](#项目文件结构) · [源码架构](docs/architecture.md) · [构建和更新](docs/lingran-release.md) · [界面设计](docs/design.md) · [程序接口](docs/integration.md) · [性能测量](docs/benchmarks.md) |

`lingran` 是个人版的默认分支。`main` 保留原版代码，方便对照和跟进上游。下载个人版请使用上面的发布页。

## 项目文件结构

```text
Arke/
├── .github/                  GitHub 工作流、问题模板和图片
├── crates/                   Arke 程序源码
├── docs/                     中文文档
│   ├── installation.md       安装与使用指南
│   ├── features.md           功能介绍
│   ├── keyboard.md           快捷键说明
│   ├── desktop-menu.md       桌面右键菜单
│   ├── admin-preview.md      权限与旧版迁移
│   └── ...
├── installer/                Windows 安装脚本和界面素材
├── packaging/                原项目的 Linux 打包文件
├── third_party/              第三方依赖及补丁
├── tools/                    开发、测试和打包工具
│   ├── build-lingran.ps1     个人版打包脚本
│   └── ...
├── README.md                 项目首页与个人版改动对比
├── CHANGELOG.md              默认更新日志
├── CHANGELOG.zh-CN.md        简体中文更新日志
├── CHANGELOG.zh-TW.md        繁体中文更新日志
├── CONTRIBUTING.md           问题反馈与开发指南
├── SECURITY.md               安全说明与下载验证
├── LICENSE                   AGPL-3.0 许可证原文
├── NOTICE                    版权与修改声明
├── THIRD_PARTY_LICENSES.md   第三方许可证原文
├── THIRD_PARTY_NOTICES.md    第三方声明
└── ...                       其他工程配置
```

## 致谢与许可

感谢 **Koimsurai** 及原项目贡献者开发 Arke。原项目使用了 [GPUI](https://github.com/zed-industries/gpui) 界面框架，搜索语法参考了 [Everything](https://www.voidtools.com/)，界面设计借鉴了 [Files](https://github.com/files-community/Files) 等工具。

原作版权 © 2026 Koimsurai。个人版修改由 LingRan1715 完成，沿用 [GNU Affero 通用公共许可证第 3 版（AGPL-3.0-only）](LICENSE)。

[原项目](https://github.com/Koimsurai/Arke) · [版权与修改声明](NOTICE) · [第三方声明](THIRD_PARTY_NOTICES.md) · [依赖许可原文](THIRD_PARTY_LICENSES.md)
