## Why

1.1.0 起，整个桌面已提升时无法取得普通副本。即使打开后台运行，托盘、单窗口和桌面菜单也同时失效。

## What Changes

仅在同一账户的桌面和 Arke 均确认已提升时允许受限常驻。保留普通桌面启动策略、盾牌和权限隔离。

## Capabilities

### New Capabilities

- `elevated-desktop-residency`：限定全桌面已提升时的常驻与请求转交。

## Impact

涉及 Windows 启动、进程通信、文件夹接管、权限提示与回归测试。沿用现有设置，不改安装范围、UAC 或旧版管理员任务。
