# Proposal

## Why

在 Codex 或浏览器中添加附件时，即使已启用文件夹接管，用户仍需在 Windows 文件对话框里重新寻找文件。允许用户按应用选用 Arke 的浏览能力，同时保留系统对话框作为可靠的退出路径。

## What Changes

- 在“设置 → 集成”增加默认关闭的实验功能，分别控制打开文件和选择文件夹。首批可选应用为 Codex、Chrome 和 Edge。
- 符合条件的前台对话框使用 Arke 选择窗口。用户明确确认后，原对话框负责最终校验并返回结果。
- 支持按住 Shift 跳过、取消回到系统窗口、关闭功能及异常恢复。保留“另存为”的系统处理，首版不替用户确认写入或覆盖。

## Capabilities

### New Capabilities

- `dialog-picker` 管理指定应用的 Windows 文件与文件夹选择、确认和恢复。

### Modified Capabilities

无已有规格变更。

## Impact

涉及常驻窗口生命周期、设置与翻译、文件浏览和 Windows 原生对话框适配。复用现有 GPUI 和 Windows 依赖，不在其他进程内加载代码，不注册系统级文件关联。
