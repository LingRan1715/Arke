<p align="center"><img src="crates/app/assets/brand/arke.svg" width="80" alt="Arke 文件夹标志"></p>

<h1 align="center">Arke 桌面增强版</h1>

<p align="center"><strong>LingRan1715 的个人适配版 · 非官方</strong></p>

<p align="center">
  原作者 <a href="https://github.com/Koimsurai">Koimsurai</a> ·
  <a href="https://github.com/Koimsurai/Arke">原项目 Arke</a> ·
  个人版 1.0.3 已合入 <a href="https://github.com/Koimsurai/Arke/tree/b7254b96c246b9927871c9611f3a24505cf2d61f">v0.13.0-rc.3</a>
</p>

<p align="center">
  <a href="https://github.com/LingRan1715/Arke/releases/latest"><strong>下载 Windows x64 个人版</strong></a> ·
  <a href="docs/installation.md">安装指南</a> ·
  <a href="CHANGELOG.zh-CN.md">更新日志</a>
</p>

我把 Arke 文件夹里的右键菜单带到了 Windows 桌面，也加了一个可选的管理员常驻模式。这个版本按我的日常使用习惯调整，由 [LingRan1715](https://github.com/LingRan1715) 独立维护和发布。

## 最近一次更新 · 1.0.3（2026-12-14）

**新增可选的文件选择窗口。** 在 Codex 点击 **＋ → 文件和文件夹** 时，可以用 Arke 的标签页、双栏、收藏、搜索和预览找文件。

- **启用**　前往 **设置 → 集成 → 使用 Arke 选择文件（实验性）**。功能默认关闭，启用时会同时开启后台运行。默认勾选 Codex，也可单独勾选 Google Chrome 和 Microsoft Edge。
- **选择**　可以选择本地文件夹，原应用允许多选时还可在同一目录选择多个文件。单击列表中的文件只会选中它，双击、按 `Enter` 或点“打开”才会确认。
- **返回系统窗口**　按住 `Shift` 打开对话框可临时跳过。按 `Esc` 或点“返回系统窗口”可返回原对话框，不提交文件。临时窗口不会改写原有标签页和窗口位置。
- **另存为**　可单独开启保存位置选择，文件名和是否覆盖仍在原窗口确认。

[1.0.3 发布页](https://github.com/LingRan1715/Arke/releases/tag/v1.0.3) · [使用说明与适用范围](docs/system-changes.md#使用-arke-选择文件) · [完整更新日志](CHANGELOG.zh-CN.md#103-2026-12-14)

## 相比原版，改了什么？

原版已经支持多标签、双栏、预览、搜索、文件夹接管和 `Win+E`。个人版保留这些功能，并提供以下 Windows 集成选项。

| 原版 v0.13.0-rc.3 | 个人版 1.0.3 |
| --- | --- |
| **选择文件** 由发起请求的应用处理 | 可在“设置 → 集成”启用 Arke 选择窗口，按住 `Shift` 可临时使用系统窗口 |
| **桌面右键** 由 Windows 处理 | 可以让 Arke 接管桌面空白处和图标的右键，任务栏保持原样 |
| **更多选项** 在桌面沿用系统菜单 | 像 Arke 文件夹窗口一样，在旁边展开子菜单，按所选项目加载扩展命令 |
| **运行权限** 默认为普通权限，按操作请求授权 | 安装时可开启管理员常驻，窗口右上角显示盾牌 |
| **登录启动** 支持普通权限自启 | 可在当前账户登录时启动管理员会话，`Win+E`、本地文件夹和文件定位共用这个会话 |
| **安装与更新** 跟随原作者的版本和发布渠道 | 独立安装项和版本号，只接收本分支的签名正式版更新 |

[查看原版基线到个人版 1.0.3 的代码差异](https://github.com/LingRan1715/Arke/compare/b7254b96c246b9927871c9611f3a24505cf2d61f...v1.0.3) · [查看修改声明](NOTICE)

## 第一次使用

1. 在[个人版发布页](https://github.com/LingRan1715/Arke/releases/latest)下载文件名以 `-setup.exe` 结尾的 Windows x64 安装包。只想用桌面菜单，选择普通安装即可。
2. 打开 **设置 → 集成 → 在桌面使用 Arke 右键菜单**。开启后，Arke 会在后台维护菜单，无需另装桌面助手。
3. 在桌面空白处右键，移到 **更多选项** 查看扩展命令。按住 `Shift` 再右键可以临时使用 Windows 菜单。

![桌面菜单示意。指向“更多选项”会在右侧展开扩展命令，按住 Shift 再右键可使用 Windows 菜单。](.github/assets/lingran-desktop.svg)

菜单内容取决于所选文件、已安装的扩展和菜单设置。文件夹接管和 `Win+E` 可分别设置。详细用法见[桌面右键菜单](docs/desktop-menu.md)。

### 需要管理员窗口时

管理员模式默认关闭。要启用它，请用当前管理员账户选择 **为所有用户安装**，保留默认目录 `C:\Program Files\Arke-Integrated`，勾选 **以管理员身份运行 Arke**。再到 **设置 → 常规** 打开 **登录时启动** 和 **关闭窗口后继续在后台运行**。安装授权后，Windows 会在该账户登录时运行任务，无需每次登录都确认。

> [!WARNING]
> 从管理员窗口启动的程序可能继承高权限，普通窗口也可能无法向它拖入文件。管理员会话不接受外部自动化命令。已有普通版的用户请先阅读[迁移和关闭方法](docs/admin-preview.md)。

## 下载、源码与更新

| 需要什么 | 去哪里找 |
| --- | --- |
| 最新个人版 | [最新正式发布](https://github.com/LingRan1715/Arke/releases/latest) · [全部历史版本](https://github.com/LingRan1715/Arke/releases) |
| 1.0.3 版文件 | [安装包](https://github.com/LingRan1715/Arke/releases/download/v1.0.3/arke-1.0.3-setup.exe) · [单文件程序](https://github.com/LingRan1715/Arke/releases/download/v1.0.3/arke-1.0.3.exe) · [对应源码](https://github.com/LingRan1715/Arke/releases/download/v1.0.3/arke-1.0.3-source.zip) |
| 原作者发布的版本 | [Koimsurai 的原版发布页](https://github.com/Koimsurai/Arke/releases) |

个人版从 `1.0.0` 开始独立编号，版本号不能和原版直接比较。从 `1.0.2` 起只接收 `LingRan1715/Arke` 发布的签名正式版更新。原版和个人版共用部分用户数据及搜索服务，切换前请备份设置，避免同时接管系统。

## 文档导航

| 用途 | 说明 |
| --- | --- |
| 日常操作 | [功能一览](docs/features.md) · [快捷键](docs/keyboard.md) · [搜索语法](docs/search.md) · [初次使用时的布局](docs/onboarding-presets.md) |
| 系统集成 | [桌面菜单](docs/desktop-menu.md) · [管理员模式](docs/admin-preview.md) · [系统改动与卸载](docs/system-changes.md) · [搜索索引](docs/change-journal.md) |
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
│   ├── admin-preview.md      管理员模式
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
