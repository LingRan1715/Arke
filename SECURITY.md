# 安全与下载验证

[Arke 桌面增强版](README.md)由 LingRan1715 在 [Koimsurai/Arke](https://github.com/Koimsurai/Arke) 基础上修改。两个项目的维护者、版本号、更新密钥和发布页各自独立。

## 如何反馈安全问题

请勿在公开问题、评论、提交记录或截图中公布未修复的漏洞、私人文件、密钥、令牌或完整日志。

- **个人版特有的问题**　先查看[本仓库的安全页面](https://github.com/LingRan1715/Arke/security)。若没有私密报告入口，请先保留复现记录，等维护者提供私密渠道后再发送。请勿把个人版特有的问题提交给原作者。
- **原版也存在的问题**　确认受影响的原版版本后，按[原项目的安全说明](https://github.com/Koimsurai/Arke/security/policy)联系原作者。

私密报告可注明受影响的版本、Windows 版本、安装方式、是否开启管理员模式、最小复现步骤及影响。用测试目录和虚构文件名代替真实数据。提交前检查日志中的账户、网络地址和路径。

## 下载安装包

个人版发布在 [LingRan1715/Arke 的发布页](https://github.com/LingRan1715/Arke/releases)。请核对仓库所有者与版本。要找原版，请前往 [Koimsurai/Arke 的发布页](https://github.com/Koimsurai/Arke/releases)。

个人版使用 Minisign 验证更新，发布时附带 SHA-256 校验值。Windows 的发布者证书是另一套机制，系统可能显示“未知发布者”。来源不明或验证失败的文件请勿运行。

### 比对文件内容

从同一版本下载程序及对应的 `.sha256` 文件。在下载目录打开 PowerShell。以 1.0.1 为例，下面的命令只读取这两个文件。

```powershell
$file = 'arke-1.0.1-setup.exe'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw).Trim() -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
$expected -match '^[0-9a-fA-F]{64}$' -and $actual -eq $expected
```

输出 `True` 表示下载内容与校验值一致。判断发布者身份还要核对签名。用事先信任的[更新公钥](crates/app/src/update_sig.rs)和同名 `.minisig` 文件验签，确认签名中的文件名及版本号。详见[验证与发布](docs/lingran-release.md#验证与发布)。

## 哪些操作需要特别留意

- **管理员权限**　普通安装默认关闭管理员常驻。为所有用户安装、修复系统登记、安装搜索服务等操作会请求 Windows 授权。勾选管理员模式会为当前账户建立登录任务。带盾牌的窗口打开的程序可能继承高权限，请先检查来源。详见[管理员模式](docs/admin-preview.md)。
- **文件夹和桌面**　启用文件夹接管时会备份当前用户的处理方式。关闭后可恢复。桌面右键可单独关闭。详见[系统改动与卸载](docs/system-changes.md)。
- **更新和网络**　个人版使用本仓库发布的签名更新。可在“关于与更新”中调整自动更新和下载线路。为全机安装的程序升级时可能再次请求确认。程序不发送遥测。访问网络位置和更新线路时，对端会收到相应请求。
- **第三方扩展**　右键菜单扩展的处理在独立的 `--shell-host` 进程中进行。通过 Windows 打开文件时，`ShellExecuteEx` 仍可能在调用进程中加载其他扩展。
- **索引和凭据**　可选的搜索服务读取主文件表与变更日志，通过本机管道提供结果。记住的 SFTP 和 WebDAV 密码保存在 Windows 凭据管理器中。SFTP 主机密钥记录在 `%APPDATA%\Arke\known_hosts`。
