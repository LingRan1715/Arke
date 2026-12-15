# Proposal

## Why

同一个快捷方式在桌面和窗口里使用不同的常用命令。便携版独立保存的偏好也会使测试结果偏离安装版。

## What Changes

- 两个入口共用文件菜单逻辑和单个 Windows 快捷方式的命令展示规则，移除桌面菜单中的“显示 Windows 菜单”，保留桌面 Shift + 右键。
- 项目脚本每次启动新的便携测试会话前，备份原设置并单向同步安装版的日常偏好。测试环境、系统集成、更新和原有会话数据继续独立。
- 同步失败时给出可恢复的提示，常规检查和恢复安装版不触发同步。

## Capabilities

### New Capabilities

- `shared-shortcut-actions` 统一文件菜单中的常用快捷方式操作和用户偏好。
- `portable-preference-sync` 让项目便携测试采用安装版偏好并隔离测试改动。

### Modified Capabilities

## Impact

涉及 Windows 文件菜单、设置读取和项目切换脚本。补充之前的桌面菜单与测试会话约定，原先从主菜单打开系统菜单的方式由 Shift + 右键取代。不改变安装版、系统级登记或常规独立便携启动。
