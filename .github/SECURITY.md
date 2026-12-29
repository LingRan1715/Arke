# 安全与下载验证

[Limen](../README.md)由 LingRan1715 在 [Koimsurai/Arke](https://github.com/Koimsurai/Arke) 基础上修改。两个项目的维护者、版本号、更新密钥和发布页各自独立。

## 如何反馈安全问题

请勿在公开问题、评论、提交记录或截图中公布未修复的漏洞、私人文件、密钥、令牌或完整日志。

- **个人版特有的问题**　先查看[本仓库的安全页面](https://github.com/LingRan1715/Limen/security)。若没有私密报告入口，请先保留复现记录，等维护者提供私密渠道后再发送。请勿把个人版特有的问题提交给原作者。
- **原版也存在的问题**　确认受影响的原版版本后，按[原项目的安全说明](https://github.com/Koimsurai/Arke/security/policy)联系原作者。

私密报告可注明受影响的版本、Windows 版本、安装方式、窗口是否显示管理员盾牌、最小复现步骤及影响。用测试目录和虚构文件名代替真实数据。提交前检查日志中的账户、网络地址和路径。

## 下载安装包

个人版发布在 [LingRan1715/Limen 的发布页](https://github.com/LingRan1715/Limen/releases)。请核对仓库所有者与版本。要找原版，请前往 [Koimsurai/Arke 的发布页](https://github.com/Koimsurai/Arke/releases)。

个人版使用 Minisign 验证更新。安装包旁的 `.minisig` 是签名文件，安装时无需打开。Windows 的发布者证书是另一套机制，系统可能显示“未知发布者”。来源不明或验证失败的文件请勿运行。

### 比对文件内容

从 [2.0.4 正式发布页](https://github.com/LingRan1715/Limen/releases/tag/v2.0.4) 下载 `limen-2.0.4-setup.exe`，在下载目录打开 PowerShell。下面的校验值仅适用于 2.0.4。旧客户端使用的 `arke-2.0.4-setup.exe` 内容相同，检查它时请改用相应文件名。其他版本请使用对应发布正文中的校验值。

```powershell
$file = 'limen-2.0.4-setup.exe'
$expected = '6300ac0d9baa0af121a960e94dc634442a0060cf3083fcb5b270a18bc804c5d1'
$actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
$expected -match '^[0-9a-fA-F]{64}$' -and $actual -eq $expected
```

输出 `True` 表示下载内容与校验值一致。判断发布者身份还要核对签名。用事先信任的[更新公钥](../crates/app/src/update_sig.rs)和同名 `.minisig` 文件验签，确认签名中的文件名及版本号。详见[验证与发布](../docs/lingran-release.md#验证与发布)。

## 哪些操作需要特别留意

- **管理员权限**　安装包面向所有用户，常驻窗口使用普通权限。升级时只移除可验证属于当前账户及该安装的旧任务。安装、更新、修复系统登记、安装搜索服务和访问受保护位置等操作按需请求 Windows 授权。详见[权限与迁移](../docs/admin-preview.md)。
- **文件夹和桌面**　启用文件夹接管时会备份当前用户的处理方式。关闭后可恢复。桌面右键可单独关闭。详见[系统改动与卸载](../docs/system-changes.md)。
- **更新和网络**　个人版使用本仓库发布的签名更新。可在“关于与更新”中调整自动更新和下载线路。为全机安装的程序升级时可能再次请求确认。程序不发送遥测。访问网络位置和更新线路时，对端会收到相应请求。
- **第三方扩展**　右键菜单扩展的处理在独立的 `--shell-host` 进程中进行。通过 Windows 打开文件时，`ShellExecuteEx` 仍可能在调用进程中加载其他扩展。
- **索引和凭据**　可选的搜索服务读取主文件表与变更日志，通过本机管道提供结果。记住的 FTP、SFTP 和 WebDAV 密码保存在 Windows 凭据管理器中。SFTP 主机密钥记录在 `%APPDATA%\Limen\known_hosts`。

- **升级和恢复**　Limen 程序、安装包和恢复工具分别核对文件名和签名。旧客户端使用的兼容下载名需要自己的签名。校验失败请保留旧版。参阅[恢复卡](../docs/limen-recovery.md)。
- **自定义命令**　添加脚本或程序前先核对来源。运行时检查确认框里的目标、数量和程序。拖入快捷方式可能触发程序调用，取消确认会放弃本次执行。请勿把含密码的网址、私钥或命令参数发到公开问题区。
