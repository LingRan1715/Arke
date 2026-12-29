# 问题反馈与开发指南

这是 [LingRan1715 维护的个人适配版](../README.md)，上游为 [Koimsurai/Arke](https://github.com/Koimsurai/Arke)。开发和发布使用 `lingran` 分支，`main` 用于对照上游。个人版的版本号、发布流程和反馈入口独立于原版。

## 遇到问题时

先在 **设置 → 关于与更新** 查看版本、源码链接和更新来源，确认使用的是哪个分支。程序异常和功能建议可以提交到[个人版 GitHub Issues](https://github.com/LingRan1715/Limen/issues)。这里的内容公开可见。如果在 **反馈问题** 中生成了本地报告，请先检查并移除敏感信息，只分享与问题相关的部分。

在 Windows 上，报告还会列出安装方式、内存用量、系统登记的安全软件及启用状态、文件系统过滤驱动，以及磁盘类型、文件系统、Dev Drive、BitLocker 锁定状态和剩余空间。程序会遮盖安装目录名，勾选“隐藏文件和文件夹名称”还会遮盖卷标。请先检查报告预览，确认可以分享的内容。

- **程序异常**　写清版本、系统、安装方式、管理员盾牌状态、复现步骤、实际结果和期望结果。涉及桌面菜单时，请区分桌面空白处、图标、文件夹窗口和任务栏。可参考[问题模板](ISSUE_TEMPLATE/bug_report.yml)。
- **功能建议**　描述希望完成的任务、现有操作的困难和能复现该场景的最小示例。可参考[建议模板](ISSUE_TEMPLATE/feature_request.yml)和[功能边界](../docs/what-arke-wont-do.md)。
- **安全问题**　请走[安全说明](SECURITY.md)中的私密渠道。即使报告已经自动隐藏了部分名称，也请再次检查路径、服务器、账户、日志和截图。

独有改动请留在个人版范围内。确实能在原版复现的问题，再按[原作者的参与指南](https://github.com/Koimsurai/Arke/blob/main/CONTRIBUTING.md)处理。仓库继承的工作流可能自动关闭外部合并请求，请先核对接收方式。本文不代表原作者作出支持承诺。

## 本地开发

完整工具链和个人版打包方法见[构建与更新](../docs/lingran-release.md)。Limen 仅提供 Windows 安装版。实际运行和界面测试须在指定断网测试机上安装同一份安装包，按[安装版测试流程](../docs/installation.md#项目安装版测试)核对备份、开始菜单目标和数据隔离。桌面菜单的隔离方法见[构建与测试](../docs/desktop-menu.md#构建与测试)。

```powershell
cargo nextest run --workspace   # 运行工作区测试，界面测试使用无窗口环境
cargo lint                      # 用 Clippy 检查并把警告视为错误
cargo fmt --all -- --check      # 检查格式，不写入文件
```

测试使用 [cargo-nextest](https://nexte.st)。可按需安装 `cargo-nextest`、[typos](https://github.com/crate-ci/typos) 和 [cargo-shear](https://github.com/Boshen/cargo-shear)。当前 [CI 配置](workflows/ci.yml)对 `main` 的推送、合并请求、定时及手动运行有各自的触发条件。单独推送 `lingran` 不代表已经在远端跑过测试。提交前根据改动运行格式、拼写、无用依赖、Clippy、测试和 `cargo deny` 检查。

### 代码约定

- 工作区 [Cargo.toml](../Cargo.toml) 集中设置检查规则，项目还使用 [clippy.toml](../clippy.toml)。优先使用 `parking_lot`。检查会拦截遗留的 `todo!`、`dbg!`、`println!`、`mod.rs` 以及缺少安全说明或包含多项操作的 `unsafe` 代码块。确有例外时用 `#[expect(..., reason = "...")]` 写明原因。注释解释选择依据。
- 提交说明沿用[约定式提交](https://www.conventionalcommits.org/zh-hans/)，例如 `feat(search)`、`fix(dnd)` 或 `docs`，标题控制在 72 个字符内。项目提供 [.githooks](../.githooks) 供本地检查。源代码、代码注释、日志和测试沿用项目现有命名及语言，仓库阅读文档使用中文。
- 文件系统、系统外壳和网络调用放在后台。`render` 只做绘制，禁止系统调用和写文件，也不要为逐帧比较复制完整状态。
- 依赖关系、公共函数和组件约束见[项目结构](../docs/architecture.md)。跨平台调用放在 `crates/platform`，依赖应用状态的衔接代码放在 `crates/app/src/platform/`。平台层不依赖应用或 GPUI。用户数据路径统一由 `crates/platform/src/paths.rs` 解析。
- 按钮、菜单、卡片、下拉框和对话框使用 `arke_ui::components`。需要新样式时给共享组件加变体。颜色、尺寸、动效、焦点和界面文案遵循[设计规范](../docs/design.md)。
- 界面文字位于 `crates/app/locales/*.yml`、`crates/core/locales/core.yml` 和 `crates/remote/locales/remote.yml`。新键要补齐已有语言，保留格式占位符。GPUI 的本地修改还要维护 `third_party/patches/`，按[补丁说明](../third_party/README.md)导出并检查。

### 集成和测试边界

- 文件夹接管通过 `arke_core::folder_handler` 备份和恢复当前账户的 `HKEY_CURRENT_USER\Software\Classes`。管理员程序所需的 COM 登记在 `HKEY_LOCAL_MACHINE\Software\Classes`，由经用户同意的安装或修复流程处理。测试使用内存注册表。
- 可选搜索服务需用户授权，系统服务管理器在 `HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services` 下登记。桌面监听仅在用户开启时运行。管理员登录任务只针对当前账户和指定的受保护目录。修改这些功能时同时验证关闭、升级和卸载。
- 和右键菜单相关的第三方扩展通过 `--shell-host` 独立处理。报告经过 `arke_core::scrub` 清理。不要记录密码、文件内容或其他敏感信息。
- 测试使用 `FakeFs` 或 `tempfile::tempdir()` 提供的临时目录，不碰真实用户文件。要测试卸载，使用程序副本并把 `APPDATA` 和 `LOCALAPPDATA` 指向隔离的临时目录，设置 `ARKE_UNINSTALL_SANDBOX=1`。先用 `--uninstall --dry-run` 检查范围。隔离测试跳过搜索服务、保存的密码和跳转列表。
- 凡是新增的系统改动都要考虑[卸载流程](../crates/app/src/uninstall.rs)，包括应用目录外的快捷方式、凭据、跳转列表、搜索服务和计划任务。具体清单见[系统改动](../docs/system-changes.md)。

## 更新说明与发布

个人版使用[专用构建流程](../docs/lingran-release.md)，当前发行 Windows x64。构建脚本为 [tools/build-lingran.ps1](../tools/build-lingran.ps1)。发布前核对 [release.toml](../tools/release/release.toml)、项目版本、更新公钥、修改声明和对应源码。不要把本地配置、凭据或私钥放进仓库。

原版工具还支持每日构建（`nightly`）、候选版（`rc`）和正式版（`stable`），并有 ARM64 和 Linux 的构建路径。这些属于上游工具能力。推送代码或打标签不会自动完成本个人版的签名和发布。

用户可见的变化可以用[变更条目](../.changeset/README.md)记录。`cargo xtask status` 检查条目，`cargo xtask version` 会更新版本、生成三份日志并消耗待发布条目，执行前请分清上游条目和个人版条目。程序的“此版新功能”会按界面语言读取这些数据。

依赖变更后，按 [about.toml](../tools/release/about.toml) 和 [deny.toml](../deny.toml) 的许可配置使用 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 与 `cargo xtask licenses` 更新 [第三方许可证](../docs/legal/THIRD_PARTY_LICENSES.md)。检查生成的差异后再提交。程序的“关于与更新”会使用这份许可文本。

[返回首页](../README.md) · [程序接口](../docs/integration.md) · [Windows 构建与验证](../docs/lingran-release.md) · [Linux 打包参考](../packaging/linux/README.md)
