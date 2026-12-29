# Limen 的构建与更新

本分支是 [LingRan1715](https://github.com/LingRan1715/Limen/tree/lingran) 维护的 Windows x64 个人适配版，从 1.0.0 开始独立编号。1.0.1 基于原版 [v0.13.0-rc.1](https://github.com/Koimsurai/Arke/tree/3f40e8d707e8379b17cb75acae7b71041bde3f3f)，1.0.2 已合入 [v0.13.0-rc.3](https://github.com/Koimsurai/Arke/tree/b7254b96c246b9927871c9611f3a24505cf2d61f)。许可为 [AGPL-3.0-only](../LICENSE)。修改说明见 [NOTICE](../NOTICE)。

1.0.3 沿用 1.0.2 的上游基线，曾提供[实验性文件选择窗口](https://github.com/LingRan1715/Limen/blob/v1.0.3/docs/system-changes.md#使用-arke-选择文件)。1.1.0 继续使用同一上游基线，已移除该功能。

1.1.1 已合入上游 [v0.13.2](https://github.com/Koimsurai/Arke/tree/4cad40ee2b63a7b6bec084c3e57eff5e8dc6f7a3)，保留个人版的桌面菜单、安装路径和独立签名更新渠道。

1.1.2 沿用此基线，修复高权限桌面常驻，恢复新安装的位置选择，并在旧版静默更新时显示个人安装迁移提示。

1.1.3 合入上游 [v0.14.0-rc.1](https://github.com/Koimsurai/Arke/tree/8a2e0dd3338e74dab9fd398ee4f6f34524ee1d08)。个人版使用独立的正式版更新渠道。升级会迁移菜单布局和网络缩略图设置，回退前请保留升级前的设置备份。

1.1.4 适配了上游 [v0.14.0-rc.2](https://github.com/Koimsurai/Arke/releases/tag/v0.14.0-rc.2) 的四项修复和[截至 76cc236b 的部分后续改动](https://github.com/Koimsurai/Arke/compare/v0.14.0-rc.2...76cc236b38e6addc84b6f8dfb238a957a9b8b7b9)，另修复个人版桌面右键框选、连续右键和反馈日志刷新。

1.1.5 合入上游 [v0.14.0](https://github.com/Koimsurai/Arke/releases/tag/v0.14.0)、[v0.14.1](https://github.com/Koimsurai/Arke/releases/tag/v0.14.1) 和 [0.14.2 开发快照](https://github.com/Koimsurai/Arke/tree/546ba1f532b51887cc458c11787c1d0b7e3a2af6) 的适用变更。旧搜索索引会在下次合并变更时按盘拆分，窗口会话迁移到 `session.json`。如需回退，请先保留升级前的设置备份。

1.1.6 修复了窗口关闭时无效尺寸覆盖正常记录的问题。升级后若原记录已失效，窗口会默认居中打开，重新调整大小即可，无需清空会话或重装。

**[2.0.4 正式版](https://github.com/LingRan1715/Limen/releases/tag/v2.0.4)** 采用独立名称和标志，合入上游 [v0.14.2](https://github.com/Koimsurai/Arke/tree/a272bf9becaae11a505f73b8811899d1f848b0ef) 及 [0.15 开发快照](https://github.com/Koimsurai/Arke/tree/c80bbd879b38dbe0a1bc2a6e6d7269d19cc1cc96) 的适用 Windows 改动。更新仓库、签名信任源和安装器升级标识沿用个人版。应用标识、配置、凭据、索引服务和窗口类名已分开。完整登录实验只随源码提供，日常安装包不含实验宿主。

2.0.4在此基础上补齐了 0.15.0 余项、0.15.1 和 `perf/whole-app` 固定快照 `23a319f4` 的适用改动。详见[工作区与文件操作](workspaces-and-files.md)和[跨版本说明](../CHANGELOG.zh-CN.md#204-2026-12-28)。

2.0.2 恢复主页和设置标签，统一窗口按钮位置。安装器在升级成功后核验并迁移旧个人版的公共快捷方式。用 `tools/test-setup-shortcuts.ps1` 在临时目录生成真实快捷方式，覆盖新装、原地升级、用户定制和失败后重试。

2.0.3-beta.1 是本地测试包。底部导航增加“常用”，右键菜单在组件页直接编辑。引导中的索引服务按钮立即发起系统操作，跳过引导不会撤销。手动升级时若 Limen 正在运行，可选择正常退出并安装或取消，文件操作未完成时先保留旧版本。使用 `tools/build-setup-running-test.ps1` 生成不写入系统的安装对话框测试程序，在隔离测试机核对分支。

2.0.3-beta.2 将更新通道放在更新操作下面，设置左栏跟随选中项滑动。使用与维护直接显示退出按钮。安装器把版本、位置和安装操作集中到首屏。用完整安装包检查升级前后的登记、开始菜单、程序文件与原有偏好，复查同版本修复。上述对话框测试程序另用模拟登记检查初装、升级、同版、较新的 Beta 或正式版和未知版本六种首屏，不能代替实际安装。

2.0.4 使用与 Limen 交互稿一致的单色窗口。核对版本、主操作、底部位置行和运行中确认。取消应保留原进程和文件。继续后，检查真实阶段、完成标记和启动选择。更新说明汇总了从 1.1.6 到 2.0.4 的变化。

## 安装或升级

从 1.1.0 起固定为所有用户安装，移除管理员常驻选项。安装和更新需要 Windows 授权。先阅读[权限与迁移](admin-preview.md)，特别是旧版安装在用户目录的情况。

1. 打开[个人版发布页](https://github.com/LingRan1715/Limen/releases)，核对正式发布的版本。Limen 使用 `limen-版本号-setup.exe`，1.1.x 及更早版本使用 `arke-版本号-setup.exe`。目前仅提供 Windows x64 版本。
2. 完成文件操作，分别备份 `%APPDATA%\Arke` 和已存在的 `%APPDATA%\Limen`。已为所有用户安装的个人版可在原登记目录升级。早期仅当前用户安装请先按迁移说明处理。首次迁移要核对可能共用过的旧资料，不要让两个程序同时接管同一入口。详见[迁移步骤](installation.md)。
3. 在“关于与更新”确认显示 LingRan1715、lingran 分支和当前版本。桌面右键由“组件 → 右键菜单”控制。按住 Shift 再右键可使用 Windows 菜单。
4. 可从 Windows 的“已安装的应用”卸载。Limen 2.0.4 保留设置时也保留现有的连接凭据。旧卸载程序的行为不同，升级前请确认能重新连接。

## 从源码构建

使用已核对的工作区源码，或从对应版本的发布页下载 GitHub 按标签生成的 Source code，例如 [2.0.4 源码](https://github.com/LingRan1715/Limen/archive/refs/tags/v2.0.4.zip)。使用 Windows x64、PowerShell 7、[Rust 1.100.0 MSVC](../rust-toolchain.toml)、Visual Studio 的 C++ 桌面开发工具、Windows SDK 和 [Inno Setup](https://jrsoftware.org/inno-setup/downloads) 6.7.4。[语言文件工具](../tools/get-setup-languages.ps1)配合 Inno Setup 6.7.4 准备缺少的翻译，正式打包要求 17 种语言完整。

在仓库根目录运行以下命令，将编译器路径换为实际位置。

```powershell
pwsh -NoProfile -File .\tools\build-lingran.ps1 -Iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

构建脚本读取 Cargo.toml 的项目版本和 [发布配置](../tools/release/release.toml) 中的更新仓库。主程序和恢复工具封装在同一个安装包内。dist 目录只输出安装包和内容相同的旧客户端兼容文件。从干净的 Git 检出目录构建时还会嵌入提交号，并用 git archive 打包该提交的源码。直接解压源码包也能编译，无需 Git 历史、签名私钥或 GitHub 登录。构建不会上传文件。实际运行请按[安装版测试流程](installation.md#项目安装版测试)在断网测试机验证。

复制发布文件前，脚本会核对两份程序的版本、产品名、作者与原始文件名。主程序的原始文件名应为 `limen.exe`，恢复工具应为 `limen-recovery.exe`，文件说明分别是 **Limen** 和 **Limen Recovery**。两者使用同一套黑白图标。此检查用于发现版本混用和放错文件，发布时仍须按下文完成签名验证。

### 本机调试缓存

本机在 `C:\Limen` 或其子目录加载 `C:\DevTools\Use-DevTools.ps1` 时，以及运行 `tools\build-lingran.ps1` 准备打包时检查。直接用 Cargo 编译不触发检查。没有后台进程或定时任务。

启用后，只有 `target\debug\incremental` 和 `target\debug\build` 合计**超过 20 GiB** 才会清理这两处。正在编译、锁被占用、发现链接或无法识别的文件时，跳过本次清理。便携版和数据、备份、调试主程序、正式构建和安装包均保留。清理后第一次调试编译会慢一些。

在项目根目录用 PowerShell 管理。开关仅保存在本地 Git 配置中，新克隆默认关闭。

```powershell
# 只看当前大小
pwsh -NoProfile -File .\tools\maintain-debug-cache.ps1
# 关闭自动清理
git config --local arke.autoCleanDebugCache false
# 重新启用
git config --local arke.autoCleanDebugCache true
```

本机工具加载脚本还会核对维护脚本的 SHA-256 校验值。若脚本内容变化，这个入口会提示并跳过清理，核对改动后再更新校验值。

## 旧版升级兼容

用 `V` 表示不带前缀的版本号。保留旧的仓库入口与签名公钥，发布时逐个核对附件。未来的正式版也必须考虑仍在使用旧客户端的用户。

| 对象 | 主文件及用途 |
| --- | --- |
| Limen | `limen-V-setup.exe` 和 `limen-V-setup.exe.minisig`。安装包包含主程序与恢复工具 |
| 旧安装版客户端 | `arke-V-setup.exe` 和 `arke-V-setup.exe.minisig`。两个安装包逐字节相同，签名分别绑定文件名和版本，不能改名复用 |

从 2.0.4 起，稳定版和 Beta 版均只上传表中的四个文件。更新说明和安装包的 SHA-256 值写在发布正文中，源码链接指向对应标签的 GitHub 归档。本地生成的源码包、日志、校验文件和它们的签名不上传。

依赖签名日志附件的旧客户端在升级前可能无法显示完整说明，可打开发布页查看。升级后的日志来自程序内置内容。GitHub API 限流时，依赖单独校验文件的旧版备用下载流程可能失败，可稍后重试或从发布页手动下载安装包。

签名前要复查 [NOTICE](../NOTICE)、[原作商标说明](legal/TRADEMARK.md)、对应源码和兼容命名的适用性。仓库内保留的上游打包入口不负责 Limen 正式发布。开发测试使用临时测试密钥和合成内容，禁止用正式密钥制作测试签名。

## 验证与发布

- 在“关于与更新 → 版本与更新 → 更新通道”选择通道。稳定版只接收正式版，Beta 版还接收版本号以 `-beta.N` 结尾的测试版，N 为从 1 开始的正整数。切回稳定版会取消旧通道的待安装状态，等待比当前版本更新的正式版。相同主版本、次版本和修订号下，正式版高于所有 Beta 版。
- 首次使用且没有配置的 Beta 构建默认选择 Beta。已有普通配置缺少有效选项时默认稳定版，导入备份不会更改当前选择。未发布的本地测试包只能手动安装，选择通道本身不会触发安装。
- 两个通道只从 `LingRan1715/Limen` 的 GitHub Releases 获取相应版本。更新程序会核对下载文件的内容、文件名和版本号。两个通道都只使用 `-setup.exe`。更新签名为 Minisign 签名，与 Windows 的 Authenticode 发布者证书分开。Windows 可能提示未知发布者。
- 用 `Get-FileHash -Algorithm SHA256 -LiteralPath '安装包路径'` 与发布正文中的校验值比对。用可信副本中 [更新公钥列表](../crates/app/src/update_sig.rs)中的相应公钥和同名 `.minisig` 文件执行 `minisign -Vm 文件名 -P 公钥`，检查签名内的文件名及版本号。
- 维护者发版时同步更新工作区版本、Cargo.lock、三份更新日志和修改声明，提交并验证源码后再构建。更新软件依赖时按 [CONTRIBUTING.md](../.github/CONTRIBUTING.md) 重新生成第三方许可文本。
- 每次推送版本更新时，同步核对 [README.md](../README.md) 顶部的版本状态，写明最新版本号、日期、主要变化和使用入口，并核对发布页及完整更新日志链接。首页只保留最近一版的日志，历史版本保留在更新日志中。
- 用 `cargo build --locked -p xtask` 构建签名工具。维护者的 Windows 账户已保存本机更新密钥时，依次运行 `.\target\debug\xtask.exe sign-check --local-key` 和 `.\target\debug\xtask.exe sign-windows --local-key`。工具在本机核对密钥，为安装包、兼容安装包、源码及更新说明签名并验证，不上传文件。
- 使用原有签名环境时省略 `--local-key`，仅在签名进程中提供匹配的 `MINISIGN_SECRET_KEY`。不要把私钥、令牌或本机设置放进构建、源码包或发布附件中。
- [中文更新日志](../CHANGELOG.zh-CN.md)用于读者查阅。三份更新日志的版本正文也会按语言打包进应用，须同步维护英文、繁体中文和简体中文。不要把普通说明写成二级版本标题。
- 以构建所用的完整提交号为目标创建 `v版本号` 的草稿，逐个指定上表中的四个附件。核对附件清单、两个安装包的内容和各自的签名，确认正文中的校验值、更新说明和源码链接与标签一致后再发布。该分支不通过推送标签自动发布。
- 其他维护者若要独立发版，应更改发布仓库、分支链接、应用标识和更新公钥，使用自己的签名密钥。
