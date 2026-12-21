# Arke 桌面增强版的构建与更新

本分支是 [LingRan1715](https://github.com/LingRan1715/Arke/tree/lingran) 维护的 Windows x64 个人适配版，从 1.0.0 开始独立编号。1.0.1 基于原版 [v0.13.0-rc.1](https://github.com/Koimsurai/Arke/tree/3f40e8d707e8379b17cb75acae7b71041bde3f3f)，1.0.2 已合入 [v0.13.0-rc.3](https://github.com/Koimsurai/Arke/tree/b7254b96c246b9927871c9611f3a24505cf2d61f)。许可为 [AGPL-3.0-only](../LICENSE)。修改说明见 [NOTICE](../NOTICE)。

1.0.3 沿用 1.0.2 的上游基线，曾提供[实验性文件选择窗口](https://github.com/LingRan1715/Arke/blob/v1.0.3/docs/system-changes.md#使用-arke-选择文件)。1.1.0 继续使用同一上游基线，已移除该功能。

1.1.1 已合入上游 [v0.13.2](https://github.com/Koimsurai/Arke/tree/4cad40ee2b63a7b6bec084c3e57eff5e8dc6f7a3)，保留个人版的桌面菜单、安装路径和独立签名更新渠道。

1.1.2 沿用此基线，修复高权限桌面常驻，恢复新安装的位置选择，并在旧版静默更新时显示个人安装迁移提示。

1.1.3 合入上游 [v0.14.0-rc.1](https://github.com/Koimsurai/Arke/tree/8a2e0dd3338e74dab9fd398ee4f6f34524ee1d08)。个人版使用独立的正式版更新渠道。升级会迁移菜单布局和网络缩略图设置，回退前请保留升级前的设置备份。

1.1.4 适配了上游 [v0.14.0-rc.2](https://github.com/Koimsurai/Arke/releases/tag/v0.14.0-rc.2) 的四项修复和[截至 76cc236b 的部分后续改动](https://github.com/Koimsurai/Arke/compare/v0.14.0-rc.2...76cc236b38e6addc84b6f8dfb238a957a9b8b7b9)，另修复个人版桌面右键框选、连续右键和反馈日志刷新。

1.1.5 合入上游 [v0.14.0](https://github.com/Koimsurai/Arke/releases/tag/v0.14.0)、[v0.14.1](https://github.com/Koimsurai/Arke/releases/tag/v0.14.1) 和 [0.14.2 开发快照](https://github.com/Koimsurai/Arke/tree/546ba1f532b51887cc458c11787c1d0b7e3a2af6) 的适用变更。旧搜索索引会在下次合并变更时按盘拆分，窗口会话迁移到 `session.json`。如需回退，请先保留升级前的设置备份。

1.1.6 修复了窗口关闭时无效尺寸覆盖正常记录的问题。升级后若原记录已失效，窗口会默认居中打开，重新调整大小即可，无需清空会话或重装。

## 安装或升级

从 1.1.0 起固定为所有用户安装，移除管理员常驻选项。安装和更新需要 Windows 授权。先阅读[权限与迁移](admin-preview.md)，特别是旧版安装在用户目录的情况。

1. 打开[增强版发布页](https://github.com/LingRan1715/Arke/releases)，下载对应版本的 `arke-版本号-setup.exe`。目前仅提供 Windows x64 版本。
2. 完成文件操作并备份 `%APPDATA%\Arke`。已为所有用户安装的个人版可在原登记目录升级。早期仅当前用户安装请先按迁移说明处理。原版和增强版共用部分用户数据和搜索服务，请避免同时接管系统。
3. 在“关于与更新”确认显示 LingRan1715、lingran 分支和当前版本。桌面右键由“设置 → 集成”控制。按住 Shift 再右键可使用 Windows 菜单。
4. 可从 Windows 的“已安装的应用”卸载。卸载最后一份 Arke 可能移除搜索服务、索引和已保存的连接密码，保留设置也不等于保留这些数据。

## 从源码构建

取发布页同一版本下的 `arke-版本号-source.zip`，或检出那个版本的 Git 标签。使用 Windows x64、PowerShell 7、[Rust 1.100.0 MSVC](../rust-toolchain.toml)、Visual Studio 的 C++ 桌面开发工具、Windows SDK 和 [Inno Setup](https://jrsoftware.org/inno-setup/downloads) 6.7.4。安装程序使用的中文语言文件来自 [Inno Setup 6.7.4 的翻译目录](https://github.com/jrsoftware/issrc/tree/is-6_7_4/Files/Languages/Unofficial)，将 `ChineseSimplified.isl` 和 `ChineseTraditional.isl` 放入编译器的 Languages 目录即可启用中文。缺少这两个文件时安装程序使用英语。

在仓库根目录运行以下命令，将编译器路径换为实际位置。

```powershell
pwsh -NoProfile -File .\tools\build-lingran.ps1 -Iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

构建脚本读取 Cargo.toml 的项目版本和 release.toml 的更新仓库，在 dist 目录生成主程序与安装包。从干净的 Git 检出目录构建时还会嵌入提交号，并用 git archive 打包该提交的源码。直接解压源码包也能编译，无需 Git 历史、签名私钥或 GitHub 登录。构建不会上传文件。仅需开发测试时可使用[关闭更新的开发构建](desktop-menu.md#构建与测试)。

## 验证与发布

- 更新程序只从 `LingRan1715/Arke` 的 GitHub Releases 获取正式版。它会核对下载文件的内容、文件名和版本号。安装版使用 `-setup.exe`，单文件版使用普通 `.exe`。更新签名为 Minisign 签名，与 Windows 的 Authenticode 发布者证书分开。Windows 可能提示未知发布者。
- 可用 `Get-FileHash -Algorithm SHA256 -LiteralPath '安装包路径'` 与同名 `.sha256` 文件比对。用可信副本中 [更新公钥列表](../crates/app/src/update_sig.rs)中的相应公钥和同名 `.minisig` 文件执行 `minisign -Vm 文件名 -P 公钥`，检查签名内的文件名及版本号。
- 维护者发版时同步更新工作区版本、Cargo.lock、三份更新日志和修改声明，提交并验证源码后再构建。更新软件依赖时按 [CONTRIBUTING.md](../CONTRIBUTING.md) 重新生成第三方许可文本。
- 每次推送版本更新时，同步替换 [README.md](../README.md) 顶部的“最近一次更新”区块，写明最新版本号、日期、主要变化和使用入口，并核对发布页及完整更新日志链接。首页只保留最近一版的日志，历史版本保留在更新日志中。
- 用 `cargo build --locked -p xtask` 构建签名工具。维护者的 Windows 账户已保存本机更新密钥时，依次运行 `.\target\debug\xtask.exe sign-check --local-key` 和 `.\target\debug\xtask.exe sign-windows --local-key`。工具在本机核对密钥，为主程序、安装包、源码及更新说明签名并验证，不上传文件。
- 使用原有签名环境时省略 `--local-key`，仅在签名进程中提供匹配的 `MINISIGN_SECRET_KEY`。不要把私钥、令牌或本机设置放进构建、源码包或发布附件中。
- [中文更新日志](../CHANGELOG.zh-CN.md)用于读者查阅。三份更新日志的版本正文也会按语言打包进应用，须同步维护英文、繁体中文和简体中文。不要把普通说明写成二级版本标题。
- 以构建所用的完整提交号为目标创建 `v版本号` 的草稿，逐项检查同版程序、安装包、对应源码、校验值、签名和说明，再发布。不要把整个 dist 目录作为附件。该分支不通过推送标签自动发布。
- 其他维护者若要独立发版，应更改发布仓库、分支链接、应用标识和更新公钥，使用自己的签名密钥。
