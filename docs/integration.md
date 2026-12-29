# 程序集成接口

启动器、对话框助手和脚本可以读取普通 Limen 窗口的状态、打开目录或执行允许的命令。两种调用方式共用一套 JSON 数据格式。

> [!IMPORTANT]
> Limen 沿用[普通权限常驻](admin-preview.md)。如果手动以管理员身份启动，且无法转交普通会话，独立的管理员窗口不会注册 `WM_COPYDATA` 请求处理器。任务管理器的“打开文件所在的位置”使用单独的系统登记。

## 兼容约定

- Limen 2.0.4 的程序名为 `limen.exe`，顶层窗口类为 `LimenWindow`。与 Arke 并存时，先核对目标窗口所属的程序，避免向另一款程序发送文件路径。旧个人版的兼容启动器不提供自动化接口。
- 命令行请求由当前 Windows 会话的普通权限实例处理。私有管道的身份、版本和重试保护属于内部实现，不要自行拼接管道名。

- 所有调用方使用相同接口。第 1 版保留 JSON 格式与命令标识符，后者与“设置 → 键盘快捷键”使用的标识符一致。
- 新字段、位置类型、命令和错误码可以增加，调用方应忽略不认识的可选字段。遇到不兼容变更时才需要新的协议版本。
- 接口只在本机通信。普通模式无须额外打开开关。修改文件的操作不通过 `run` 暴露。

## 找到目标窗口

主窗口的窗口类为 `LimenWindow`，菜单和工具提示等弹窗使用 `LimenWindow.Popup`。按窗口前后顺序查找时，最靠前的 `LimenWindow` 是最近使用的 Limen 窗口。

- AutoHotkey 可以使用 `WinExist("ahk_class LimenWindow")`。
- C 语言可以使用 `FindWindow(L"LimenWindow", NULL)`。

## 两种调用方式

### 窗口消息

适用于快捷键和文件对话框跳转。向目标窗口发送 `WM_COPYDATA`，把调用方自己的窗口句柄放入 `wParam`。`COPYDATASTRUCT` 中的字段如下。

| 字段 | 内容 |
| --- | --- |
| `dwData` | `0x454B5241`，沿用第 1 版 API 的 ARKE 消息标识 |
| `lpData` | 请求的 UTF-8 JSON 字节，可选结尾空字符 |
| `cbData` | 数据字节数 |

处理请求时 Limen 向所传窗口发回同一标识的 `WM_COPYDATA`，内容为没有结尾空字符的 UTF-8 JSON，再返回 `TRUE`。其他标识不回复，返回 `FALSE`。这一方式无需启动额外进程。建议用 `SendMessageTimeout` 配合 `SMTO_ABORTIFHUNG` 限定等待时间。

`open` 和 `run` 作用于收到消息的主窗口。如果目标为属性页等非主窗口，则使用最近的主窗口。普通程序不能借这个接口控制管理员窗口。

### 命令行

以下写法适用于 Windows 命令提示符。使用 PowerShell 时，请看[文末示例](#powershell)。

```cmd
limen.exe --api "{\"v\":1,\"cmd\":\"state\"}"
echo {"v":1,"cmd":"state"} | limen.exe --api -
```

- `--api -` 从标准输入读取 JSON，避免处理命令行里的引号。标准输出为一行 UTF-8 JSON。成功时退出码为 0，错误回复为 1。
- 程序已运行时，请求通过单实例管道交给它。`open` 和 `run` 默认作用于最近使用的主窗口。命令行中的相对路径以调用目录为基准。
- 普通模式未运行时，`state` 返回 `{"v":1,"windows":[]}`。`commands` 可以直接回答。`open` 和 `run` 会先启动 Limen。全盘 `search` 需要现成索引，不能用时返回 `unavailable`，不会主动启动程序。
- 运行 `limen.exe "D:\pack.zip"` 可将支持的压缩包作为文件夹打开。也可指定包内目录，例如 `D:\pack.zip\photos`。
- 直接运行 `limen.exe "D:\Folder"` 仍可打开目录。单窗口模式下通常会在最近窗口新建标签。`limen.exe --search "text"` 直接打开全盘搜索窗口，必要时启动应用。它与只返回结果的 JSON 搜索请求用途不同。

## 请求

每次发送一个对象，如 `{"v":1,"cmd":"state","selection":false}`。下面的参数与 `v`、`cmd` 放在同一层。

| `cmd` | 参数 | 功能 |
| --- | --- | --- |
| `state` | `selection` 默认 `true` | 列出窗口、标签页、窗格、位置和选中项。设为 `false` 时省略选中项 |
| `open` | 必填 `path`，可选 `new_tab`（默认 `false`）及 `select` 名称数组 | 在当前窗格或新标签中显示位置，前置窗口，目录加载后选中指定项目 |
| `run` | `id` | 在活动窗格执行允许的命令面板命令 |
| `commands` | 无 | 取得 `run` 支持的标识符和本地化名称 |
| `search` | 必填 `query`。可选 `limit`、`scope`、`path` 和 `kind` | 查全盘索引，或在指定文件夹及下级目录中搜索 |
| `rename_text` | 必填 `text`，可选 `caret` | 只替换已经打开的重命名输入框的文字，等待用户确认 |

### 正在编辑的文件名

`state` 返回的活动窗格可带 `rename`。其中 `text` 是输入框里可见的名称，`selection` 是起止位置，`extension` 是留在框外的后缀（若有）。位置和 `caret` 都按 UTF-16 码元计数，省略光标位置会移到末尾。一个表情可能占两个码元。

例如 `{"v":1,"cmd":"rename_text","text":"报告","caret":2}`。没有打开的重命名框时返回 `not_renaming`。成功回复表示 Limen 收到编辑请求，用户仍需确认实际改名。处理前若编辑框已关闭、重开、变更内容或选区，旧请求会被丢弃。不要通过反复重试覆盖用户输入。

### 搜索限制

1. `query` 使用[搜索框语法](search.md)，支持名称、`ext:pdf`、`size:>10mb`、`dm:today` 等。脚本应使用稳定的英文关键词。其他语言的日期词适合用户手动输入。
2. `limit` 默认为 50，超过 1000 时按 1000 处理。零、负数或非整数返回 `bad_request`。省略 `path` 时使用 `scope="computer"`。传入本地或共享文件夹路径时使用 `scope="folder"`，可省略 `scope`。二者冲突会被拒绝。`kind` 可选 `file` 或 `folder`。
3. 全盘索引只返回直接匹配名称的结果，顺序同“此电脑”搜索，不包含相似名称。索引只包含名称等元数据，忽略 `content:` 条件。排除的磁盘、文件夹、隐藏项和系统项以搜索设置为准。
4. 只有命令行管道支持 `search`。窗口消息在界面线程处理，收到这种请求只回复 `unavailable`。全盘查询在普通常驻进程内执行，命令行端不会直接读取索引文件。
5. 没有运行实例时返回 `unavailable`。全盘查询还要求索引可用。文件夹查询可用文件系统遍历，按当前用户权限访问，不提供额外授权。压缩包、远程协议和非文件夹路径不适用。
6. 例如 `{"v":1,"cmd":"search","query":"report","path":"D:\\Work","scope":"folder","kind":"file"}`。限量、遍历中断或超时可使 `more` 为 `true`。总数不确定时 `total` 为 `null`，空列表也可能是暂时结果。

### 路径和选择

`open` 的协议字段 `path` 使用完整路径，可以是目录、驱动器（`D:\`）、共享（`\\server\share`）或普通模式能打开的远程地址（如 `sftp://...`）。如果传入文件路径，Limen 会打开父目录并选中该文件。

`select` 可以列出当前目录的文件名，如 `report.docx`。给出完整路径时按文件名处理。若程序只在托盘中运行，会为目标打开一个窗口。

## 回复

### 窗口状态

```json
{
  "v": 1,
  "windows": [
    {
      "hwnd": "0x1A2B3C",
      "active": true,
      "tabs": [
        {
          "active": true,
          "panes": [
            {
              "active": true,
              "location": { "kind": "folder", "path": "D:\\Work" },
              "selection": ["D:\\Work\\report.docx", "D:\\Work\\notes.txt"]
            },
            {
              "active": false,
              "location": { "kind": "folder", "path": "E:\\Backup" },
              "selection": []
            }
          ]
        },
        {
          "active": false,
          "panes": [
            { "active": true, "location": { "kind": "home" }, "selection": [] }
          ]
        }
      ]
    }
  ]
}
```

数据由 `windows`、`tabs`、`panes` 三层组成。拆分视图有两个窗格。每组非空列表中有一个 `active: true`。窗口按从前到后排列，`hwnd` 是十六进制窗口句柄。字段顺序不固定。

`selection` 按列表顺序保存完整路径，远程位置用网址。搜索结果中返回光标所在项的完整路径。只需目录时建议请求 `"selection": false`，窗格将省略该字段，避免大量选择造成体积很大的回复。

| `location.kind` | 其他字段 | 含义 |
| --- | --- | --- |
| `folder` | `path` | 文件夹、驱动器或网络共享 |
| `remote` | `url` | SFTP、WebDAV 或 FTP 位置 |
| `search` | `query`，限定范围时还有 `path` | 搜索结果。全盘搜索省略路径 |
| `home` | 无 | 主页 |
| `recycle_bin` | 无 | 回收站 |
| `other` | 无 | 设置、此版新功能等页面 |

要取得能交给文件对话框的目录，只在活动窗格的类型为 `folder` 时读取 `path`。其他类型按没有可用目录处理。

### 打开位置与执行命令

```json
{ "v": 1, "ok": true }
```

`ok` 表示已接受请求。路径存在或暂时来不及验证，命令已知且被允许。具体操作在回复后执行。会把键盘焦点移到命令面板、路径栏、搜索框或设置等位置的 `run` 请求还会激活窗口，其他命令通常保持原有前台状态。

### 命令列表

```json
{ "v": 1, "commands": [ { "id": "new_tab", "name": "新建标签页" }, { "id": "refresh", "name": "刷新" } ] }
```

`name` 随界面语言变化，脚本应按 `id` 匹配。

### 搜索结果

请求示例为 `{"v":1,"cmd":"search","query":"report","limit":50,"scope":"computer"}`。

```json
{
  "v": 1,
  "more": false,
  "total": 2,
  "hits": [
    { "path": "C:\\docs\\report.pdf", "is_dir": false, "size": 12345 },
    { "path": "C:\\docs\\reports", "is_dir": true, "size": null }
  ]
}
```

`path` 为完整路径，`is_dir` 表示目录，`size` 以字节计。目录或大小未知时为 `null`。没有匹配项时 `hits` 是空列表。和 `state`、`commands` 一样，成功的回复里没有 `ok` 字段。

### 错误回复

```json
{ "v": 1, "error": { "code": "unknown_command", "message": "no command has the id \"x\"" } }
```

`message` 是便于排查的英文信息。调用方应读取 `code`，避免依赖具体措辞。

| `code` | 可能原因 |
| --- | --- |
| `bad_request` | JSON 错误、非对象、字段缺失或类型错误、路径无效、查询为空、条数不合法或范围不支持 |
| `unknown_command` | `cmd` 未知或 `run` 的 `id` 不存在 |
| `unsupported_version` | `v` 不等于 1 |
| `not_allowed` | `run` 尝试执行会修改文件的命令 |
| `not_found` | 打开路径或限定的搜索目录不存在 |
| `not_renaming` | 活动窗格没有正在编辑的文件名 |
| `unavailable` | 实例未响应、索引不可用、搜索超时或通过窗口消息请求搜索 |

## 不能通过接口执行的命令

`paste`、`delete`、`delete_permanently`、`new_folder`、`undo`、`redo`、`copy_to_peer`、`move_to_peer` 都会修改文件，因此 `run` 返回 `not_allowed`，`commands` 不列出它们。新增的文件修改命令也应遵循这个约束。

## 脚本示例

### AutoHotkey v2

获取最近使用的窗口中的活动文件夹。示例需要自行引入提供 `JSON.Load` 的 AutoHotkey v2 库。

```ahk
LimenFolder() {
    hwnd := WinExist("ahk_class LimenWindow")
    if !hwnd
        return ""
    state := JSON.Load(LimenAsk(hwnd, '{"v":1,"cmd":"state","selection":false}'))
    for w in state["windows"]
        if w["active"]
            for t in w["tabs"]
                if t["active"]
                    for p in t["panes"]
                        if p["active"] && p["location"]["kind"] = "folder"
                            return p["location"]["path"]
    return ""
}

; 向目标窗口发送请求并读取回复。
LimenAsk(hwnd, request) {
    global LimenReplyText := ""
    size := StrPut(request, "UTF-8") - 1
    data := Buffer(size + 1)
    StrPut(request, data, "UTF-8")
    cds := Buffer(A_PtrSize * 3, 0)
    NumPut("UPtr", 0x454B5241, cds, 0)
    NumPut("UInt", size, cds, A_PtrSize)
    NumPut("Ptr", data.Ptr, cds, A_PtrSize * 2)
    OnMessage(0x4A, LimenReply)
    ; SMTO_ABORTIFHUNG，最多等待 5 秒
    DllCall("SendMessageTimeoutW", "Ptr", hwnd, "UInt", 0x4A, "Ptr", A_ScriptHwnd
        , "Ptr", cds.Ptr, "UInt", 0x2, "UInt", 5000, "Ptr*", &result := 0)
    OnMessage(0x4A, LimenReply, 0)
    return LimenReplyText
}

LimenReply(wParam, lParam, msg, hwnd) {
    global LimenReplyText
    if NumGet(lParam, 0, "UPtr") != 0x454B5241
        return
    size := NumGet(lParam, A_PtrSize, "UInt")
    LimenReplyText := StrGet(NumGet(lParam, A_PtrSize * 2, "Ptr"), size, "UTF-8")
    return true
}
```

打开目录并选中其中两个文件的示例。

```ahk
LimenAsk(WinExist("ahk_class LimenWindow")
    , '{"v":1,"cmd":"open","path":"D:\\Work","select":["report.docx","notes.txt"]}')
```

### PowerShell

Windows PowerShell 5.1 与 PowerShell 7 都可以直接写 JSON。旧版 PowerShell 向程序传递参数时可能丢失引号，Limen 会尝试读取原始命令行。以下命令假定 `limen.exe` 可以在当前终端中找到。

读取各个标签页的目录时，可以省略选中项。

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8   # 让终端正确显示中文路径
$state = limen.exe --api '{"v":1,"cmd":"state","selection":false}' | ConvertFrom-Json
$state.windows.tabs.panes.location | Where-Object kind -eq 'folder' | Select-Object -ExpandProperty path
```

要在新标签中打开目录，可以先用 `ConvertTo-Json` 生成请求，自动处理路径转义。

```powershell
$request = @{ v = 1; cmd = 'open'; path = 'D:\Work'; new_tab = $true } | ConvertTo-Json -Compress
limen.exe --api $request
```

[返回首页](../README.md) · [运行权限与升级迁移](admin-preview.md) · [更多开发说明](../.github/CONTRIBUTING.md)
