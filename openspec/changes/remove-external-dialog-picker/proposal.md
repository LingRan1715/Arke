# Proposal

## Why

兼容接管需要先识别和隐藏其他应用的窗口，无法保证不闪烁。独立选择接口又需要应用主动接入。两条路线均已停止，文件选择归发起请求的应用处理。

## What Changes

- 撤下实验性接管、窗口监听与恢复进程、专用底栏、过滤规则、设置和未发布的 `pick` 命令。
- 保持 Arke 自己的对话框、普通浏览与多选、桌面菜单、文件夹接管、Win+E 和既有 JSON 命令可用。
- 旧设置中的接管字段不再生效。保留历史版本说明，更新当前文档。

## Capabilities

### New Capabilities

- `external-dialog-ownership`：明确外部应用对文件选择和取消的完整控制权及旧设置的兼容行为。

### Modified Capabilities

## Impact

替代 `add-experimental-dialog-picker` 和 `expand-windows-dialog-picker` 中的接管要求，取消 `add-direct-file-picker`。全仓测试通过后按授权在原目录更新项目便携版，保留便携测试环境。安装版和系统级登记保持不变。
