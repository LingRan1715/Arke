# 编写更新条目

每项用户看得见的变化单独写一个文件。条目采用 changesets 和 knope 的格式，在默认语言后补充繁体中文和简体中文。它们会生成“设置 → 关于与更新 → 此版新功能”使用的多语言数据，请保留三段正文与语言标记。

```md
---
default: minor
area: tabs
issues: [312, 1199]
---

Tabs can be reordered by dragging

<!-- zh-TW -->
分頁可以拖曳排序

<!-- zh-CN -->
标签页可以拖动排序
```

`default` 对应版本变化级别。修复用 `patch`，新增功能用 `minor`，不兼容改动用 `major`。仅影响 Linux 的条目在英文前写 `Linux: `，中文前写 `Linux：`，方便 Windows 用户识别。

每段用一句话描述一项可见变化。`area` 必填，可选 `sidebar`、`tabs`、`menu`、`views`、`preview`、`search`、`files`、`network`、`shortcuts`、`access`、`settings` 或 `linux`。有对应议题时将数字编号写入 `issues`，正文不重复编号。改变已有操作习惯时加 `behavior: true`。

[历史条目校验表](legacy.sha256)记录个人版 1.1.6 工作树保留的 162 份旧条目。文件名、将换行统一到 LF 后的内容均匹配时，工具保留原件，排除在待发布列表之外。新条目请使用新文件名，改动历史条目也会重新进入校验。

| 操作 | 效果 |
| --- | --- |
| `cargo xtask change minor "..." --area tabs --zh-TW "..." --zh-CN "..."` | 创建条目，填入分类和三种语言的内容。有对应议题时加 `--issues 312,1199` |
| `cargo xtask status` | 检查条目、缺少的译文、重点卡片和图片 |
| `cargo xtask version` | 要求翻译齐全，更新版本和三份日志，移除已经收录的条目 |

生成文件为[简体中文日志](../CHANGELOG.zh-CN.md)、[繁体中文日志](../CHANGELOG.zh-TW.md)和[程序的英文更新数据](../CHANGELOG.md)。个人版有独立版本号，请在发版前确认条目适用的版本和平台。完整流程见[个人版构建说明](../docs/lingran-release.md)。

## 重点卡片

一次功能更新最多突出四项变化。`highlight` 取 1 到 4，决定卡片位置。`media` 可选，对应背景图名称。每个语言段落以一级标题开头，正文控制在一两句，详细说明可另写普通条目。普通的更新列表只显示条目内容。

```md
---
default: minor
area: settings
issues: [388]
highlight: 1
media: top-layout
---

# Top layouts
Choose Limen's default, Explorer-style or compact title bar

<!-- zh-TW -->
# 三種頂部版面
可以選用 Limen 預設、檔案總管風格或精簡標題列

<!-- zh-CN -->
# 三种顶部布局
可选用 Limen 默认、文件资源管理器风格或精简标题栏
```

同一张卡片需要浅色和深色两张 WebP 图。例如 `.changeset/media/top-layout.webp` 和 `.changeset/media/top-layout-dark.webp`，每张最多 500 KB。下表是按 1.5 倍绘制时的尺寸。

也可以使用分步演示。在每种语言的正文下面按顺序写 `## 步骤标题` 和一小段说明。整版重点卡片统一采用分步或单张形式，各语言的步骤数要一致。分步图用 1224 × 912 透明 WebP，按 `top-layout-1.webp`、`top-layout-1-dark.webp` 依次编号。关闭动画时显示最后一帧。下表适用于单张卡片。

| 位置 | 宽 × 高（像素） | 留给文字的区域 |
| --- | --- | --- |
| 第一张 | 1426 × 630 | 左侧 34% 保持简洁 |
| 第二张 | 702 × 668 | 底部使用文字底板 |
| 第三、四张 | 700 × 322 | 左侧 41% 保持简洁 |

小窗口会裁掉图片左侧，把文字移到图片下方。可在创建条目时追加 `--highlight 1 --media top-layout`。生成版本时，工具会将重点写入日志，图片放入 `crates/app/assets/whats_new/` 并替换上一组。没有新卡片的补丁版会保留上次的图片，让跨版本更新的人也能看到。
