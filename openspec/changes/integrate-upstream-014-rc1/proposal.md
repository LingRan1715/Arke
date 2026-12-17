# Proposal
## Why
将上游 v0.14.0-rc.1 的操作和修复带入桌面增强版，避免窗口和桌面使用不同菜单偏好，防止升级丢失用户设置。
## What Changes
- 按 4cad40ee、3e63090c 和 8a2e0dd3 三方差异整合 Windows 相关功能与测试。
- 合并自定义菜单布局、归档写入、搜索、分组、视图和传输等改进。
- 保留个人版权限、安装、桌面集成、发布渠道与品牌，验证本地候选构建。
## Capabilities
### New Capabilities
- `upstream-014-integration` 个人版兼容与本地候选验收。
### Modified Capabilities
无。沿用既有桌面、安装和权限约束。
## Impact
影响 Windows 应用、平台库、传输、界面和偏好同步。排除外部文件选择接管、旧管理员常驻、远端写入、提交、正式签名与安装切换。
