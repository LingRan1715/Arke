<p align="center"><img src="crates/app/assets/brand/arke.svg" width="80" alt="Limen 黑色圆角方底与白色双 L 标志"></p>

<h1 align="center">Limen</h1>

<p align="center"><strong>Windows 文件管理器与可选桌面增强</strong></p>

<p align="center">
  <a href="docs/installation.md">安装与迁移</a> ·
  <a href="docs/onboarding-presets.md">首次设置</a> ·
  <a href="docs/limen-recovery.md">遇到问题时恢复</a> ·
  <a href="CHANGELOG.zh-CN.md">更新日志</a>
</p>

<p align="center">
  <a href="https://github.com/LingRan1715/Limen/releases/download/v2.0.4/limen-2.0.4-setup.exe"><strong>下载 Limen 2.0.4 · Windows x64</strong></a> ·
  <a href="https://github.com/LingRan1715/Limen/releases/tag/v2.0.4">正式发布页</a> ·
  <a href="SECURITY.md">验证下载</a>
</p>

> **已安装 2.0.4 的用户请注意**　仓库已更名为 Limen。2.0.4 会校验旧仓库地址，无法自动安装下一版。现在无需重装。新版发布后，请从 [Limen 发布页](https://github.com/LingRan1715/Limen/releases/latest) 下载新版的 Windows x64 安装包，沿用原目录手动升级一次。此后即可继续在应用内更新。

Limen 原名 Arke 桌面增强版，是 [LingRan1715](https://github.com/LingRan1715) 基于 [Arke](https://github.com/Koimsurai/Arke) 独立维护的非官方版本。原作版权 © 2026 Koimsurai。修改记录见 [NOTICE](NOTICE)。

## 2.0.4 正式版 · 2026-12-28

用分栏在两个目录间整理文件，把常用位置存成工作区。在设置里固定常用选项，预览不同视图，也可以让桌面和文件窗口共用一套右键菜单。

- **从 1.1.6 升级**　先备份旧资料。安装版可沿用原目录，升级后从开始菜单打开 **Limen**，核对并选择是否复制旧设置。[迁移步骤](docs/installation.md#从桌面增强版-116-升级) · [跨版本更新说明](CHANGELOG.zh-CN.md#204-2026-12-28)
- **设置与更新**　在底部切换常用、设置、组件和关于与更新。在版本信息下方选择稳定版或 Beta 版。
- **权限与恢复**　平时以普通权限运行。索引服务按需安装。主程序无法打开时可用[独立恢复工具](docs/limen-recovery.md)检查文件夹入口。

仅提供 Windows x64 安装版，支持 Windows 10 1809 及以上版本。安装需要管理员授权。下载时选择 `limen-2.0.4-setup.exe` 即可，旧文件名的兼容附件与它内容相同。

## 第一次使用

1. 打开 Limen。升级用户若看到可复制的旧数据，先核对数据来源。选择不复制也能从空白配置开始。
2. 新用户可在八步向导中试选外观、浏览习惯和启动位置。已复制旧资料的用户会先进入文件窗口，可从 **设置 → 关于与更新 → 欢迎页** 打开向导。返回可修改前面的选择，跳过会丢弃本次草稿，最后一页列出要应用的改动。索引服务按钮会立即请求执行，稍后设置不会撤销已完成的服务操作。
3. 在一个窗口中打开两个目录，试试左右两侧独立的标签页。常用布局可以保存为工作区。
4. 想把同一套右键菜单用到桌面时，打开 **组件 → 右键菜单**，按需启用后台和桌面菜单。按住 `Shift` 再右键可临时使用 Windows 菜单。任务栏仍由 Windows 处理。

文件夹打开、`Win+E` 和桌面菜单可分别选择。系统登录继续使用 Windows 原桌面。完整桌面替换仅在[独立实验项目](tools/shell-lab/README.md)评估，日常程序里没有登录外壳切换开关。

## 相比原版，改了什么？

| 用途 | Limen 2.0.4 |
| --- | --- |
| 配置 | 按账户保存，向导完成前可预览。旧数据经确认后复制，外部程序、密码、提权与接管需单独核对 |
| 桌面菜单 | 桌面和文件窗口共用排序及隐藏偏好，“更多选项”按对象展开子菜单，支持桌面框选和右键拖动 |
| 运行权限 | 日常使用普通权限，按操作请求授权。设置中分别显示账户、当前进程、桌面和专用索引服务的实际状态 |
| 安装与故障恢复 | 所有用户安装，可选受保护目录。主程序无法启动时可单独检查程序和恢复本账户的文件夹入口 |
| 更新 | 保留个人版签名和升级标识，可选稳定版或 Beta 版。两条通道都仅接收本仓库已签名的更新。Limen 使用独立的程序入口、设置、缓存及索引服务 |

本版适配了上游 [0.14.2](https://github.com/Koimsurai/Arke/releases/tag/v0.14.2)、[0.15.0](https://github.com/Koimsurai/Arke/releases/tag/v0.15.0)、[0.15.1](https://github.com/Koimsurai/Arke/releases/tag/v0.15.1) 以及[性能开发快照](https://github.com/Koimsurai/Arke/tree/23a319f485a7814a2fe2628ea5926080d496d4bb) 中适用的 Windows 改动。Limen 独立编号和发布。

## 下载、源码与更新

| 需要什么 | 去哪里找 |
| --- | --- |
| 已正式发布的版本 | [个人版发布记录](https://github.com/LingRan1715/Limen/releases) · [下载校验](SECURITY.md) |
| 2.0.4 正式版 | [安装包](https://github.com/LingRan1715/Limen/releases/download/v2.0.4/limen-2.0.4-setup.exe) · [对应源码](https://github.com/LingRan1715/Limen/releases/download/v2.0.4/limen-2.0.4-source.zip) |
| 本地构建 | [构建与验证](docs/lingran-release.md) · [源码架构](docs/architecture.md) |
| 原作 | [Koimsurai 的发布页](https://github.com/Koimsurai/Arke/releases) |

## 文档导航

初次使用可先看[安装与使用指南](docs/installation.md)。遇到桌面菜单、文件接管、批量操作或更新问题，见[常见问题](docs/faq.zh-CN.md)。

| 用途 | 说明 |
| --- | --- |
| 日常操作 | [功能一览](docs/features.md) · [快捷键](docs/keyboard.md) · [搜索语法](docs/search.md) · [初次设置](docs/onboarding-presets.md) · [工作区、标签与文件操作](docs/workspaces-and-files.md) |
| 系统集成 | [桌面菜单](docs/desktop-menu.md) · [权限与迁移](docs/admin-preview.md) · [系统改动与卸载](docs/system-changes.md) · [搜索索引](docs/change-journal.md) · [独立恢复工具](docs/limen-recovery.md) |
| 安全与反馈 | [下载验证和安全问题](SECURITY.md) · [问题反馈与参与开发](CONTRIBUTING.md) · [功能边界](docs/what-arke-wont-do.md) |
| 开发与发布 | [文件结构](#项目文件结构) · [源码架构](docs/architecture.md) · [构建和更新](docs/lingran-release.md) · [界面设计](docs/design.md) · [程序接口](docs/integration.md) · [性能测量](docs/benchmarks.md) |

`lingran` 是个人版的默认分支。`main` 保留原版代码，方便对照和跟进上游。[隔离桌面实验](tools/shell-lab/README.md)独立于日常程序。

## 项目文件结构

```text
Arke/
├── .github/                  GitHub 工作流、问题模板和图片
├── crates/                   Limen 程序及独立恢复工具源码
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
├── README.md                 项目首页与使用入口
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
