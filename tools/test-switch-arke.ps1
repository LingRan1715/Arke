# Windows PowerShell 5.1. All settings and session writes use a fresh test directory.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'switch-arke.ps1')
. (Join-Path $PSScriptRoot 'portable-preferences.ps1')

# A private pipe exercises discovery without connecting to a real Arke instance.
if ((Get-LimenPipeName 'S-1-5-21-1001' 7) -cne 'LingRan1715.Limen.v1.7.18390977561339888405' -or
    (Get-LimenPipeName 'S-1-5-21-1002' 8) -cne 'LingRan1715.Limen.v1.8.18390974262805003772') { throw '管道名与用户或会话不匹配' }
$pipeName = 'Limen.test-' + [Guid]::NewGuid().ToString('N')
if (Test-InstalledRunning) { throw '测试管道名称未隔离' }
$testPipe = [IO.Pipes.NamedPipeServerStream]::new($pipeName)
try {
    foreach ($n in 1..20) {
        if (!(Test-InstalledRunning)) { throw '正在监听的管道被漏判' }
    }
    if ($testPipe.IsConnected) { throw '检查不应连接到管道' }
} finally { $testPipe.Dispose() }
if (Test-InstalledRunning) { throw '已退出的实例被误判为仍在运行' }

$stateDir = Join-Path ([IO.Path]::GetTempPath()) ('Arke-switch-' + [Guid]::NewGuid().ToString('N'))
$stateFile = Join-Path $stateDir 'LingRan-PortableSession.json'
$installedData = Join-Path $stateDir '安装版 [甲]'
$data = Join-Path $stateDir '便携 & 测试'
$sourceFile = Join-Path $installedData 'settings.json'
$targetFile = Join-Path $data 'settings.json'
$sourceText = @'
{
  "version":2,"tab_layout":"vertical","density":"compact","theme":"light","material":"solid",
  "menu_hidden":["archive"],"menu_order":["open","properties"],"menu_pinned":[],
  "menu_pin_owners":{},"menu_pin_verbs":{"example":"copy"},
 "commands":[{"name":"never","run":"not-allowed"}],"open_with_extra":["bad.exe"],
 "update_route":"not-allowed", "external_location":true,"font_weight":500,"text_size":17,"expand_more_options":false,"desktop_menu":true,"copy_path_style":"quoted",
  "show_hidden":true,"favorites":["D:\\项目 & 素材"],"favorite_names":{},"pinned":[],
  "shortcuts":{"copy_path":["ctrl-shift-c"]},"font":"中文字体","background_image":null,
  "autostart":true,"keep_running":false,"open_folders_in_arke":false,"win_e_opens_arke":false,
  "update_auto":true,"recent":["private"],"session_windows":[1],"new_key":"installed"
}
'@
$targetText = @'
{
  "version":2,"tab_layout":"horizontal","density":"normal","theme":"dark","material":"mica","backdrop":"acrylic",
  "menu_hidden":["reveal"],"menu_pinned":["stale"],"expand_more_options":true,"show_hidden":false,
  "favorites":null,"background_image":"old","keep_running":true,"open_folders_in_arke":true,
  "win_e_opens_arke":true,"autostart":false,"tray_icon":true,"update_auto":false,"recent":["own"],
  "session_windows":[{"id":123}],"other":{"name":"test","enabled":false},"new_key":"portable"
}
'@
$portable = 'D:\开发 & 测试\Arke\target\release-fast\arke.exe'
$fixture = 'C:\Program Files\Arke-Integrated\limen.exe'
$routes = Get-ArkeRoutes $fixture
$mock = @{ Values=@{}; Stops=0; Watch=$false; Active=$false; Installed=$true }
$mockResident = [pscustomobject]@{ Id=1234; StartTime=[DateTime]::UtcNow; HasExited=$false }

function Assert-Condition($Condition, [string]$What) {
    if (!$Condition) { throw "测试失败  $What" }
}
function Assert-Failure([scriptblock]$Action, [string]$Expected) {
    try { & $Action } catch {
        if ($_.Exception.Message -like "*$Expected*") { return }
        throw
    }
    throw "未正确拒绝  $Expected"
}
function Find-InstalledArke { $fixture }
function Test-InstalledRunning { return $mock.Installed }
function Assert-Portable { if ($mock.Invalid) { throw '便携版无效' } }
function Get-PortableProcesses { if ($mock.Active) { return $mockResident } }
function Get-TestResident($State) {
    if ($mock.Active -and $State.ProcessId -eq $mockResident.Id) { return $mockResident }
}
function Start-Process { throw '不应启动外部进程' }
function Save-ArkeSession($State) {
    if (!(Test-Path -LiteralPath $stateDir)) { [void][IO.Directory]::CreateDirectory($stateDir) }
    Assert-RealDirectory $stateDir
    # Finish the backup before the first write. CreateNew never overwrites an earlier test.
    $bytes = [Text.Encoding]::UTF8.GetBytes(($State | ConvertTo-Json -Depth 4 -Compress))
    $file = [IO.File]::Open($stateFile, 'CreateNew', 'Write', 'None')
    try {
        $file.Write($bytes, 0, $bytes.Length)
        $file.Flush($true)
    } finally { $file.Dispose() }
}
function New-LegacyFixture {
    $mock.Active=$true
    $mock.Installed=$false
    $mock.Watch=$true
    Save-ArkeSession ([pscustomobject]@{
        Version=1; Id=[Guid]::NewGuid().ToString('N')
        ProcessId=$mockResident.Id; Started=$mockResident.StartTime.ToUniversalTime().Ticks.ToString()
        Portable=$portable; Original=$initial.Clone()
    })
    foreach ($route in $routes) { $mock.Values[$route.Name]=$route.New }
}
function Start-InstalledArke([string]$Installed, [switch]$Background) {
    Assert-Condition ($Installed -eq $fixture) '不应从备份启动程序'
    $mock.Installed = $true
}
function Stop-ArkeResident([string]$File) {
    if ($mock.Busy) { throw '仍在运行' }
    $mock.Stops++
    if ($File -eq $portable) { $mock.Active=$false; $mock.Watch=$false }
    else { throw '不应操作其他进程' }
}
function Test-ArkeWatcher($State) { return $mock.Watch }
function Read-ArkeRoute($Route) { return $mock.Values[$Route.Name] }
function Set-ArkeRoute($Route, [string]$Expected, [string]$Value) {
    Assert-Condition (Test-Path -LiteralPath $stateFile) '先备份后写入'
    Assert-Condition ($mock.Values[$Route.Name] -ceq $Expected) '必须核对原值'
    if ($mock.FailAt -eq $Route.Name) { throw '模拟写入失败' }
    $mock.Values[$Route.Name] = $Value
}
function Assert-Restored {
    foreach ($route in $routes) { Assert-Condition ($mock.Values[$route.Name] -ceq $initial[$route.Name]) "还原 $($route.Name)" }
    Assert-Condition (!(Test-Path -LiteralPath $stateFile)) '已经恢复的会话不再留有活动记录'
}
try {
    [void][IO.Directory]::CreateDirectory($installedData)
    [void][IO.Directory]::CreateDirectory($data)
    [IO.File]::WriteAllText($targetFile, $targetText)
    $oldHash = Get-ArkePreferenceHash $targetFile
    Assert-Condition ($routes.Count -eq 5 -and ($routes | Where-Object Name -eq 'NewWindow').Old.EndsWith(' --new-window "%1"')) '只处理五处已知入口，另开窗口保留参数'
    foreach ($route in $routes) {
        $mock.Values[$route.Name] = $route.Old.Replace('Program Files','PROGRAM FILES')
    }
    $initial = $mock.Values.Clone()
    $Mode = 'Portable'
    $CheckOnly = $true
    Assert-Failure { Get-ArkePreferencePlan } '安装版 设置文件缺失'
    [IO.File]::WriteAllText($sourceFile, '{invalid')
    Assert-Failure { Get-ArkePreferencePlan } '安装版 设置无法读取'
    [IO.File]::WriteAllText($sourceFile, $sourceText.Replace('["archive"]','"archive"'))
    Assert-Failure { Get-ArkePreferencePlan } '安装版 设置无法读取'
    [IO.File]::WriteAllText($sourceFile, $sourceText)
    [IO.File]::WriteAllText($targetFile, '[]')
    Assert-Failure { Get-ArkePreferencePlan } '便携版 设置无法读取'
    [IO.File]::WriteAllText($targetFile, $targetText)
    Assert-Condition ((Get-ArkePreferenceHash $targetFile) -ceq $oldHash) '测试基准相同'
    Assert-Failure { Switch-Arke } '已停止便携测试'
    $CheckOnly = $false
    Assert-Failure { Switch-Arke } '已停止便携测试'
    Assert-Condition ($mock.Stops -eq 0 -and $mock.Installed) '停用入口不动进程'
    Assert-Condition ((Get-ArkePreferenceHash $targetFile) -ceq $oldHash) '停用入口不写设置'
    Assert-Condition (@(Get-ChildItem -LiteralPath $data -File).Count -eq 1) '未生成新备份'
    Assert-Restored
    $Mode='Installed'
    $mock.Active=$true
    Assert-Failure { Switch-Arke } '与会话记录不符'
    Assert-Condition ($mock.Stops -eq 0) '不关闭归属未知的会话'
    $mock.Active=$false
    foreach ($route in $routes) {
        New-LegacyFixture
        $mock.FailAt = $route.Name
        Assert-Failure { Switch-Arke } '部分入口未能恢复'
        Assert-Condition (!$mock.Installed -and (Test-Path -LiteralPath $stateFile)) '部分失败保留记录'
        $mock.FailAt = ''
        Switch-Arke
        Assert-Restored
    }
    $mock.Installed=$false
    $null = Sync-ArkePreferences
    New-LegacyFixture
    $saved = Read-ArkeSession $routes
    Assert-ActiveRoutes $routes
    Assert-Condition (!$mock.Installed -and $mock.Watch -and $mock.Active) '模拟旧会话'
    $doc = Read-ArkePreferences $targetFile '便携版'
    Assert-Condition ($doc.menu_hidden.Count -eq 1 -and $doc.menu_hidden[0] -ceq 'archive') '使用正常退出后最新的设置，保留单项数组'
    Assert-Condition ($doc.menu_order[1] -eq 'properties' -and !$doc.expand_more_options -and $doc.menu_pinned.Count -eq 0) '排序、关闭和清空固定'
    Assert-Condition ($doc.menu_pin_verbs.example -ceq 'copy' -and $doc.font_weight -eq 500 -and $doc.text_size -eq 17) '固定命令和字体'
    foreach ($blocked in 'commands','open_with_extra','external_location','update_route') {
        Assert-Condition (!$doc.PSObject.Properties[$blocked]) "不从安装版导入 $blocked"
    }
    Assert-Condition ($doc.show_hidden -and $doc.favorites[0] -ceq 'D:\项目 & 素材' -and $doc.shortcuts.copy_path[0] -ceq 'ctrl-shift-c') '隐藏文件、中文收藏和快捷键'
    Assert-Condition ($doc.font -ceq '中文字体' -and $null -eq $doc.background_image -and !$doc.backdrop -and $doc.material -eq 'solid') '外观和过期材质标记'
    Assert-Condition ($doc.keep_running -and $doc.open_folders_in_arke -and $doc.win_e_opens_arke -and $doc.tray_icon -and !$doc.autostart) '常驻和系统入口保留'
    Assert-Condition (!$doc.update_auto -and $doc.recent[0] -ceq 'own' -and $doc.session_windows[0].id -eq 123 -and $doc.new_key -ceq 'portable' -and $doc.other.name -ceq 'test') '保留更新、历史、会话和未知键'
    $backups=@(Get-ChildItem -LiteralPath $data -File -Filter 'settings.before-sync-*.bak')
    Assert-Condition ($backups.Count -eq 1 -and (Get-ArkePreferenceHash $backups[0].FullName) -ceq $oldHash) '备份原始便携文件'
    Assert-Condition (!(Get-ArkePreferencePlan).Changed) '相同偏好不重复写入'
    $modified = [IO.File]::ReadAllText($targetFile).Replace('archive','temporary')
    [IO.File]::WriteAllText($targetFile, $modified)
    $Mode='Portable'
    Assert-Failure { Switch-Arke } '已停止便携测试'
    Assert-Condition ($mock.Active -and (Read-ArkeSession $routes).Id -ceq $saved.Id) '停用入口保护已有记录'
    $Mode='Installed'
    $mock.Invalid=$true
    Assert-Failure { Switch-Arke } '便携版无效'
    $mock.Invalid=$false
    $mock.Busy = $true
    Assert-Failure { Switch-Arke } '仍在运行'
    $mock.Busy = $false
    Assert-ActiveRoutes $routes
    Switch-Arke
    Switch-Arke
    Assert-Restored
    Assert-Condition ($mock.Installed -and !$mock.Active) '恢复安装版'
    Assert-Condition ([IO.File]::ReadAllText($sourceFile) -ceq $sourceText) '恢复时绝不写回安装版'
    Assert-Condition ([IO.File]::ReadAllText($targetFile) -ceq $modified) '恢复时不改便携设置'
    New-LegacyFixture
    $mock.Active = $false
    $mock.Watch = $false
    $Mode='Installed'
    Switch-Arke
    Assert-Restored
    New-LegacyFixture
    $mock.Values.Home='其他应用'
    $Mode='Installed'
    Assert-Failure { Switch-Arke } '其他程序修改'
    Assert-Condition ($mock.Values.Home -ceq '其他应用' -and !$mock.Installed) '保留后来变更的其他应用'
    Assert-Condition ($mock.Values.Open -ceq $initial.Open) '其他入口仍独立恢复'
    $mock.Values.Home=$initial.Home
    Switch-Arke
    Assert-Restored

    # Isolated fixtures only. A new data directory has no prior settings to restore.
    $mock.Installed=$false
    Remove-Item -LiteralPath $targetFile
    $fresh = Sync-ArkePreferences
    Assert-Condition (!$fresh.Backup -and (Test-Path -LiteralPath $targetFile)) '首次使用创建偏好'
    $created = Read-ArkePreferences $targetFile '便携版'
    Assert-Condition ($created.keep_running -and $created.show_hidden -and !$created.PSObject.Properties['autostart']) '首次使用也隔离启动配置'
    Undo-ArkePreferenceSync $fresh
    Assert-Condition (!(Test-Path -LiteralPath $targetFile)) '首次启动失败恢复原状'

    [IO.File]::WriteAllText($targetFile, $targetText)
    $sync = Sync-ArkePreferences
    [IO.File]::WriteAllText($targetFile, $modified)
    Undo-ArkePreferenceSync $sync -WarningAction SilentlyContinue
    Assert-Condition ([IO.File]::ReadAllText($targetFile) -ceq $modified) '恢复时保护用户后来修改的设置'
    Assert-Condition ((Get-ArkePreferenceHash $sync.Backup) -ceq $oldHash) '出现新改动时保留可恢复的备份'
    Assert-Condition ([IO.File]::ReadAllText($sourceFile) -ceq $sourceText) '所有分支只读安装版设置'

    # Test both directions of the schema mismatch on isolated settings only.
    $v4 = $targetText.Replace('"version":2','"version":4,"network_thumbnails":false,"menu_layout":["copy"]')
    [IO.File]::WriteAllText($targetFile, $v4)
    $plan = Get-ArkePreferencePlan
    $old = ConvertFrom-Json -InputObject $plan.Json
    Assert-Condition ($old.portable_menu_version -eq 2 -and $old.version -eq 4 -and !$old.network_thumbnails -and !$old.PSObject.Properties['menu_layout']) '旧安装版覆盖新版便携菜单时不降级文件'
    $newSource = $sourceText.Replace('"version":2','"version":4,"menu_layout":["copy","-","open"]')
    [IO.File]::WriteAllText($sourceFile, $newSource)
    [IO.File]::WriteAllText($targetFile, $targetText)
    $plan = Get-ArkePreferencePlan
    $new = ConvertFrom-Json -InputObject $plan.Json
    Assert-Condition ($new.portable_menu_version -eq 4 -and $new.version -eq 2 -and ($new.menu_layout -join ',') -ceq 'copy,-,open') '新版菜单按原样传给旧便携副本'
    Assert-Condition ([IO.File]::ReadAllText($sourceFile) -ceq $newSource) '菜单同步不改安装版'
    [IO.File]::WriteAllText($sourceFile, $sourceText)
    [IO.File]::WriteAllText($targetFile, $modified)
    $bad = [pscustomobject]@{
        Version=1; Id=[Guid]::NewGuid().ToString('N'); Portable=$portable
        Original=$initial.Clone(); ProcessId=1234; Started='123'
    }
    $bad.Original.Server='"D:\Other\files.exe"'
    Save-ArkeSession $bad
    Assert-Failure { Read-ArkeSession $routes } '不匹配'
    Write-Host '通过。已验证停用入口、旧记录恢复、配置隔离、备份、拒绝退出、逐项失败重试、过期记录、篡改及外部接管。'
} finally {
    # Only known fixtures under the unique test root. Never recurse into user data.
    foreach ($dir in $data, $installedData) {
        if (!(Test-Path -LiteralPath $dir -PathType Container)) { continue }
        Assert-RealDirectory $dir
        if ((Split-Path -Parent (Get-Item -LiteralPath $dir).FullName) -ne $stateDir) { throw '测试路径异常' }
        foreach ($item in Get-ChildItem -LiteralPath $dir -File) {
            if ($item.Name -match '^settings(\.json|\.before-sync-[a-f0-9]{32}\.bak)$') {
                Remove-Item -LiteralPath $item.FullName
            }
        }
        [IO.Directory]::Delete($dir, $false)
    }
    if (Test-Path -LiteralPath $stateFile -PathType Leaf) { Remove-Item -LiteralPath $stateFile }
    if (Test-Path -LiteralPath $stateDir -PathType Container) { [IO.Directory]::Delete($stateDir, $false) }
}
