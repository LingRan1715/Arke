<p align="center"><img src="crates/app/assets/brand/arke.svg" width="68" alt="Limen 标志"></p>

<h1 align="center">Limen</h1>

<p align="center"><strong>Windows 文件管理器 · 在一个窗口里查找、预览和整理文件</strong></p>

<p align="center">
  <a href="https://github.com/LingRan1715/Limen/releases/download/v2.0.4/limen-2.0.4-setup.exe"><strong>下载 Limen 2.0.4 · Windows x64</strong></a>　·　
  <a href="docs/installation.md">安装与迁移</a>　·　
  <a href="CHANGELOG.zh-CN.md">更新日志</a>　·　
  <a href=".github/SECURITY.md">验证下载</a>
</p>

![文件窗口示意图。旅行相册和待分享各占一个标签，选中海岸灯塔照片后，右侧显示图片、尺寸和大小。](.github/assets/limen-window.svg)

<p align="center"><em>文件窗口示意图 · 选中一张照片，在右侧查看画面和尺寸。</em></p>

> **已安装 2.0.4？** 现在无需重装。仓库更名后，2.0.4 仍会校验旧地址。下一版发布时，请从 [Limen 发布页](https://github.com/LingRan1715/Limen/releases/latest) 下载安装包，沿用原目录手动升级一次，之后即可恢复应用内更新。

## 从一批照片里挑出要分享的几张

<table>
  <tr>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/assets/split-view-dark.webp">
        <img width="100%" src=".github/assets/split-view.webp" alt="分栏示例，左侧为文件列表，右侧为图片缩略图">
      </picture>
      <p><strong>左右分栏，两个目录同时看</strong></p>
      左侧打开相册，右侧打开分享目录。两边的标签页各自独立，切换相册时，目标目录留在原处。
    </td>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/assets/quick-look-dark.webp">
        <img width="100%" src=".github/assets/quick-look.webp" alt="在文件列表上方快速预览 Markdown 文档">
      </picture>
      <p><strong>按空格，先看再选</strong></p>
      选中照片或旅行笔记，按 <kbd>空格</kbd> 快速预览。再按一次或按 <kbd>Esc</kbd>，回到原来的文件列表。
    </td>
  </tr>
</table>

文件散落在好几个目录？选中后按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>A</kbd> 加到**暂存架**，收齐后一起复制。下次还要用这组目录，可以把当前布局[保存为工作区](docs/workspaces-and-files.md)。

## 按自己的习惯布置窗口

<table>
  <tr>
    <td width="50%" valign="top">
      <a href=".github/assets/limen-appearance.png"><img width="100%" src=".github/assets/limen-appearance.png" alt="Limen 浅色界面，语言与外观页展示主题预设、材质、强调色和预览"></a>
      <p><strong>先看配色，再调细节</strong></p>
      打开「设置 → 语言与外观」，选择主题预设、背景材质和强调色。对照小窗口，看看文件选中时的效果。
    </td>
    <td width="50%" valign="top">
      <a href=".github/assets/limen-menu-editor.png"><img width="100%" src=".github/assets/limen-menu-editor.png" alt="Limen 深色界面，右键菜单编辑器并排显示命令顺序和预览"></a>
      <p><strong>把常用命令移到手边</strong></p>
      在「组件 → 右键菜单」里拖动排序、隐藏命令，切换场景查看效果。启用桌面菜单后，按住 <kbd>Shift</kbd> 再右键可临时使用 Windows 菜单。
    </td>
  </tr>
</table>

## 安装与升级

仅提供 Windows x64 安装版，支持 Windows 10 1809 及以上版本。在[正式发布页](https://github.com/LingRan1715/Limen/releases/tag/v2.0.4)选择 `limen-2.0.4-setup.exe` 即可。安装需要管理员授权，日常使用以普通权限运行。

- **第一次打开**　跟随[八步向导](docs/onboarding-presets.md)选择外观、浏览习惯和启动位置。可从「设置 → 关于与更新 → 欢迎页」重新打开。索引服务按需安装，点击服务按钮会立即请求执行，跳过向导不会撤销已完成的服务操作。
- **从 1.1.6 升级**　先备份旧资料。安装版可沿用原目录，升级后从开始菜单打开 Limen，核对来源再决定是否复制旧设置。[迁移步骤](docs/installation.md#从-116-升级) · [跨版本更新说明](CHANGELOG.zh-CN.md#204-2026-12-28)
- **更新与恢复**　在「关于与更新 → 版本与更新」里选择稳定版或 Beta 版。文件夹打开方式、`Win+E` 和桌面菜单可单独设置。主程序无法打开时，可用[独立恢复工具](docs/limen-recovery.md)检查文件夹入口。

## 文档导航

初次使用可先看[安装与使用指南](docs/installation.md)。遇到桌面菜单、文件接管、批量操作或更新问题，见[常见问题](docs/faq.zh-CN.md)。

| 用途 | 说明 |
| --- | --- |
| 日常操作 | [功能一览](docs/features.md) · [快捷键](docs/keyboard.md) · [搜索语法](docs/search.md) · [初次设置](docs/onboarding-presets.md) · [工作区、标签与文件操作](docs/workspaces-and-files.md) |
| 系统集成 | [桌面菜单](docs/desktop-menu.md) · [权限与迁移](docs/admin-preview.md) · [系统改动与卸载](docs/system-changes.md) · [搜索索引](docs/change-journal.md) · [独立恢复工具](docs/limen-recovery.md) |
| 安全与反馈 | [下载验证和安全问题](.github/SECURITY.md) · [问题反馈与参与开发](.github/CONTRIBUTING.md) · [功能边界](docs/what-arke-wont-do.md) |
| 版本与源码 | [发布记录](https://github.com/LingRan1715/Limen/releases) · [2.0.4 源码](https://github.com/LingRan1715/Limen/archive/refs/tags/v2.0.4.zip) |
| 开发与发布 | [文件结构](#项目文件结构) · [源码架构](docs/architecture.md) · [构建和更新](docs/lingran-release.md) · [界面设计](docs/design.md) · [程序接口](docs/integration.md) · [性能测量](docs/benchmarks.md) |

`lingran` 是个人版的默认分支。`main` 保留原版代码，方便对照和跟进上游。[隔离桌面实验](tools/shell-lab/README.md)独立于日常程序。

## 项目文件结构

```text
Limen/
├── .github/                  问题模板、开发与安全指南、工作流
├── crates/                   文件管理器和恢复工具源码
├── docs/
│   ├── installation.md       安装与使用指南
│   ├── features.md           功能介绍
│   ├── keyboard.md           快捷键说明
│   ├── desktop-menu.md       桌面右键菜单
│   └── legal/                商标说明、第三方声明和许可原文
├── installer/                Windows 安装脚本和界面素材
├── packaging/                原项目的 Linux 打包文件
├── third_party/              第三方依赖及补丁
├── tools/
│   ├── build-lingran.ps1     Windows 安装包构建脚本
│   ├── release/              更新仓库配置、许可生成配置和模板
│   └── legacy/               旧版 Arke 测试会话的兼容脚本
├── CHANGELOG*.md             三种语言的更新日志，保留旧版访问路径
├── Cargo.toml                Rust 工作区和项目版本
├── LICENSE                   AGPL-3.0 许可证原文
├── NOTICE                    版权与修改声明
└── README.md                 项目首页与使用入口
```

## 致谢与许可

Limen 由 [LingRan1715](https://github.com/LingRan1715) 基于 [Koimsurai/Arke](https://github.com/Koimsurai/Arke) 独立维护，属于非官方版本。感谢 Koimsurai 和原项目贡献者。分栏和快速预览插图取自原项目，外观与菜单编辑器图片为 Limen 测试环境实机截图。

本版适配了上游 [0.14.2](https://github.com/Koimsurai/Arke/releases/tag/v0.14.2)、[0.15.0](https://github.com/Koimsurai/Arke/releases/tag/v0.15.0)、[0.15.1](https://github.com/Koimsurai/Arke/releases/tag/v0.15.1) 以及[性能开发快照](https://github.com/Koimsurai/Arke/tree/23a319f485a7814a2fe2628ea5926080d496d4bb) 中适用的 Windows 改动。Limen 独立编号和发布。

原项目使用了 [GPUI](https://github.com/zed-industries/gpui) 界面框架，搜索语法参考了 [Everything](https://www.voidtools.com/)，界面设计借鉴了 [Files](https://github.com/files-community/Files) 等工具。

原作版权 © 2026 Koimsurai。个人版修改由 LingRan1715 完成，沿用 [GNU Affero 通用公共许可证第 3 版（AGPL-3.0-only）](LICENSE)。

[原项目](https://github.com/Koimsurai/Arke) · [版权与修改声明](NOTICE) · [第三方声明](docs/legal/THIRD_PARTY_NOTICES.md) · [依赖许可原文](docs/legal/THIRD_PARTY_LICENSES.md)
