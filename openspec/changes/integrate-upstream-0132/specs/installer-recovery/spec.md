# Spec Delta

## Purpose

确保更新中断后仍能打开文件夹，并避免关闭第三方扩展的独立窗口。个人版继续使用自己的正式版签名通道和普通用户会话。

## ADDED Requirements

### Requirement: 更新失败恢复

安装器必须（MUST）在旧程序可用时恢复原会话，否则为失效的文件夹入口提供 Windows 回退。

#### Scenario: 安装被取消或替换程序失败
- **WHEN** 安装被取消或替换程序失败
- **THEN** 安装器应在旧程序可用时恢复原会话，否则为失效的文件夹入口提供 Windows 回退。
