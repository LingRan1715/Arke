# 搜索语法

按 `Ctrl+F` 输入关键词。按 `Tab` 进入下方的搜索面板，选择当前文件夹、子文件夹或整台电脑，再按需组合筛选条件。

在当前目录、子目录或整台电脑搜索时，优先显示包含输入词的名称，并高亮匹配部分。仅按字母顺序匹配的项目放在“相似结果”中，例如用 `rprt` 查找 `report`。没有直接匹配时会自动展开。要只查直接匹配，在最前面输入单引号，如 `'report`。

## 组合示例

| 输入 | 查找内容 |
| --- | --- |
| `ext:pdf dm:7d` | 最近七天改过的 PDF，按修改时间从新到旧排列 |
| `type:image;video size:>10mb` | 大于 10 MB 的图片或视频 |
| `docs\report` | 在名称匹配 docs 的文件夹内查找 report |
| `content:"项目计划"` | 在本目录及子文件夹中查找正文含“项目计划”的文件 |

## 筛选条件

| 写法 | 示例 | 含义 |
| --- | --- | --- |
| `type:` | `type:folder`、`type:image;video` | 文件种类。可用 `folder`、`document`、`image`、`audio`、`video`、`archive`、`code`、`app` |
| `ext:` 或 `*.` | `ext:pdf;docx`、`*.png` | 文件扩展名 |
| `size:` | `size:>10mb`、`size:1mb..10mb`、`size:large` | 大小或区间。支持 Everything 的分级 `empty`、`tiny`、`small`、`medium`、`large`、`huge`、`gigantic` |
| `dm:` | `dm:today`、`dm:7d`、`dm:2026-11`、`dm:>2026-01-01` | 修改时间。可填日期、区间、最近若干小时、天或周，也可使用界面语言中的“今天”“本周”等关键词 |
| `file:`、`folder:` | `folder: photos` | 仅查文件或仅查文件夹 |
| `目录\名称` | `docs\report` | 同时限定所在文件夹和名称 |
| `content:` | `content:"due date"` | 搜索文件内容，包括 PDF 和 Office 文档。范围限于本目录及其子文件夹 |

只输入条件、没有名称时，结果按最新优先排列。全盘搜索会提高常用项目的排序，可到 **设置 → 搜索** 关闭或清除记录。

[键盘操作](keyboard.md) · [索引如何更新](change-journal.md) · [返回首页](../README.md)
