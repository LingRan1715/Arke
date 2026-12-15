# Proposal

## Why

管理员常驻使普通窗口拖放受限，还增加了应用启动和升级的复杂度。安装范围与日常运行权限需要分开处理。

## What Changes

- **BREAKING** Windows 安装程序统一为所有用户安装，移除安装范围选择和管理员常驻选项。
- Arke 以普通权限常驻，受保护操作单独请求 Windows 授权。保留登录自启、后台运行、文件和桌面集成、系统登记及搜索服务。
- 升级时正常结束旧会话，识别并移除本产品的旧高权限登录任务，按原设置恢复当前账户的普通自启。取消、无法确认归属或退出失败时避免破坏现有安装。

## Capabilities

### New Capabilities

- `windows-standard-session` 规定 Windows 安装范围、普通权限运行、按需授权和旧版升级行为。

### Modified Capabilities

无已归档规格变更。

## Impact

涉及 Windows 安装脚本、启动与转交、登录启动、升级、测试和说明。不改 Windows UAC 策略，不自动卸载其他安装，不修改其他产品或账户的任务。
