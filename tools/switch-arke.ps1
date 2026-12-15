# Windows PowerShell 5.1. Only the two project launchers opt in to this temporary user session.
[CmdletBinding()]
param(
    [ValidateSet('Portable', 'Installed', 'Watch')][string]$Mode = 'Portable',
    [switch]$CheckOnly,
    [string]$WatchId
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root 'target\release-fast'
$portable = Join-Path $bin 'arke.exe'
$data = Join-Path $bin 'data'
$installedData = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Arke'
$session = [Diagnostics.Process]::GetCurrentProcess().SessionId
$pipeName = "arke.$session.$env:USERNAME"
$stateDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Arke'
$stateFile = Join-Path $stateDir 'LingRan-PortableSession.json'
$lockName = 'Local\Arke-LingRan-PortableSwitch'
$scriptPath = $PSCommandPath
. (Join-Path $PSScriptRoot 'portable-preferences.ps1')

function Test-ArkeProgram([string]$File) {
    $item = Get-Item -LiteralPath $File -Force -ErrorAction SilentlyContinue
    if (!$item -or $item.PSIsContainer -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { return $false }
    $info = $item.VersionInfo
    return $info.ProductName -eq 'Arke' -and $info.CompanyName -eq 'LingRan1715' -and
        $info.OriginalFilename -eq 'arke.exe'
}

function Find-InstalledArke {
    $key = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1'
    foreach ($hive in 'HKLM:', 'HKCU:') {
        $entry = Get-ItemProperty -LiteralPath (Join-Path $hive $key) -ErrorAction SilentlyContinue
        if ($entry.Publisher -ne 'LingRan1715' -or !$entry.InstallLocation) { continue }
        $exe = Join-Path $entry.InstallLocation 'arke.exe'
        if ($exe -eq $portable -or !(Test-ArkeProgram $exe)) { continue }
        foreach ($name in 'data', 'portable', 'portable.txt') {
            if (Test-Path -LiteralPath (Join-Path $entry.InstallLocation $name)) {
                throw '安装目录中存在便携标记，不能安全区分两份程序。'
            }
        }
        return $exe
    }
    throw '未找到有效的 LingRan1715 Arke 安装版，未切换。'
}

function Assert-RealDirectory([string]$Path) {
    $dir = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if (!$dir.PSIsContainer -or $dir.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "目录缺失或指向其他位置，请检查 $Path"
    }
}

function Assert-Portable([switch]$Starting) {
    foreach ($dir in $root, (Join-Path $root 'target'), $bin, $data) { Assert-RealDirectory $dir }
    if (!(Test-ArkeProgram $portable)) { throw "项目便携版无效，请检查 $portable" }
    if (!$Starting) { return }
    if ($env:ARKE_NO_FOLDER_HANDLER -or $env:ARKE_TAKEOVER_TEST_ROOT -or $env:ARKE_NO_TRAY) {
        throw '当前环境禁用了系统入口或托盘，请从资源管理器双击脚本。'
    }
}

function Get-PortableProcesses {
    Get-Process -Name arke -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session -and $_.Path -eq $portable }
}

function Test-InstalledRunning {
    # Windows PowerShell 5.1's Test-Path can miss a live pipe, notably across
    # integrity levels. Check the exact directory entry without opening the pipe.
    return [IO.Directory]::GetFiles('\\.\pipe\', $pipeName) -contains "\\.\pipe\$pipeName"
}

# Only these unnamed values may be changed. Never create a verb, change DelegateExecute
# or derive a registry path or an executable to run from the saved state.
function Get-ArkeRoutes([string]$Installed) {
    $class = '{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}'
    $homeClass = '{52205fd8-5dfb-447d-801a-d0b52f2e83e1}'
    $routes = @(
        @{ Name='Server'; Key="CLSID\$class\LocalServer32"; Suffix=''; Delegate=$null }
        @{ Name='Open'; Key='Folder\shell\open\command'; Suffix=' "%1"'; Delegate=$class }
        @{ Name='Explore'; Key='Folder\shell\explore\command'; Suffix=' "%1"'; Delegate=$class }
        @{ Name='Home'; Key="CLSID\$homeClass\shell\opennewwindow\command"; Suffix=' --home'; Delegate='' }
    )
    foreach ($route in $routes) {
        $route.Key = 'Software\Classes\' + $route.Key
        $route.Old = '"' + $Installed + '"' + $route.Suffix
        $route.New = '"' + $portable + '"' + $route.Suffix
        $route
    }
}

function Read-ArkeRoute($Route) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Route.Key)
    if (!$key) { return $null }
    try {
        if ($null -eq $key.GetValue('') -or $key.GetValueKind('') -ne 'String') { return $null }
        if ($Route.Name -eq 'Server') {
            if ($null -ne $key.GetValue('ServerExecutable')) { return $null }
        } else {
            $delegate = $key.GetValue('DelegateExecute')
            if ($null -eq $delegate -or $key.GetValueKind('DelegateExecute') -ne 'String' -or
                ($delegate -ne $Route.Delegate -and $delegate -ne '')) { return $null }
        }
        return $key.GetValue('')
    } finally { $key.Dispose() }
}

function Set-ArkeRoute($Route, [string]$Expected, [string]$Value) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Route.Key, $true)
    if (!$key) { throw "找不到入口 $($Route.Name)" }
    try {
        if ((Read-ArkeRoute $Route) -cne $Expected -or $key.GetValue('') -cne $Expected) {
            throw "入口 $($Route.Name) 已变化，停止写入。"
        }
        $key.SetValue('', $Value, [Microsoft.Win32.RegistryValueKind]::String)
        if ((Read-ArkeRoute $Route) -cne $Value) { throw "无法确认入口 $($Route.Name) 已切换。" }
    } finally { $key.Dispose() }
}

function Get-OriginalRoutes($Routes) {
    $original = @{}
    foreach ($route in $Routes) {
        $current = Read-ArkeRoute $route
        if ($current -ne $route.Old) {
            throw "入口 $($route.Name) 不属于当前安装版。请核对安装版的文件夹和 Win+E 接管设置，未覆盖其他关联。"
        }
        $original[$route.Name] = $current
    }
    return $original
}

function Assert-ActiveRoutes($Routes) {
    foreach ($route in $Routes) {
        if ((Read-ArkeRoute $route) -cne $route.New) {
            throw "测试入口 $($route.Name) 已变化，请先运行恢复脚本。"
        }
    }
}

function Read-ArkeSession($Routes) {
    if (!(Test-Path -LiteralPath $stateFile)) { return }
    Assert-RealDirectory $stateDir
    $item = Get-Item -LiteralPath $stateFile -Force
    if ($item.PSIsContainer -or $item.Length -gt 16384 -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw '测试记录无效，已停止切换。'
    }
    $state = [IO.File]::ReadAllText($stateFile) | ConvertFrom-Json
    if ($state.Version -ne 1 -or $state.Id -cnotmatch '^[a-f0-9]{32}$' -or
        $state.Portable -ne $portable -or $state.ProcessId -le 0 -or $state.Started -notmatch '^\d+$') {
        throw '测试记录属于其他项目或内容无效，未修改系统入口。'
    }
    foreach ($route in $Routes) {
        if ($state.Original.($route.Name) -isnot [string] -or $state.Original.($route.Name) -ne $route.Old) {
            throw '记录与本机安装版不匹配，已拒绝写入。'
        }
    }
    return $state
}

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

function Get-TestResident($State) {
    $proc = Get-Process -Id $State.ProcessId -ErrorAction SilentlyContinue
    if ($proc -and $proc.Path -eq $portable -and $proc.StartTime.ToUniversalTime().Ticks.ToString() -eq $State.Started) {
        if ($proc.SessionId -ne $session) { throw '该账户已在另一个登录会话中测试 Arke。' }
        return $proc
    }
}

function Restore-ArkeRoutes($Routes, $State) {
    $conflicts = @()
    $errors = @()
    foreach ($route in $Routes) {
        try {
            $current = Read-ArkeRoute $route
            $old = $State.Original.($route.Name)
            if ($current -ceq $route.New) { Set-ArkeRoute $route $route.New $old }
            elseif ($current -cne $old) { $conflicts += $route.Name }
        } catch { $errors += $route.Name }
    }
    if ($errors.Count) {
        throw "部分入口未能恢复，已保留测试记录，请重试恢复脚本。$($errors -join ', ')"
    }
    if ($conflicts.Count) {
        throw "以下入口已被其他程序修改，已保留其设置，未启动可能改写关联的安装版。$($conflicts -join ', ')"
    }
    if ((Read-ArkeSession $Routes).Id -ceq $State.Id) {
        Remove-Item -LiteralPath $stateFile -Force
    }
}

function Invoke-SwitchLock([scriptblock]$Body, [int]$Timeout = 0) {
    $lock = [Threading.Mutex]::new($false, $lockName)
    $owned = $false
    try {
        try { $owned = $lock.WaitOne($Timeout) }
        catch [Threading.AbandonedMutexException] { $owned = $true }
        if (!$owned) { throw '另一项 Arke 切换仍在进行，请稍后再试。' }
        & $Body
    } finally {
        if ($owned) { $lock.ReleaseMutex() }
        $lock.Dispose()
    }
}

# A single hidden, unelevated watcher waits on the exact resident, not on its window
# or any same-name helper. No login task, service or permanent startup entry.
function Watch-ArkeSession {
    if ($WatchId -cnotmatch '^[a-f0-9]{32}$') { throw '测试标识无效。' }
    $signal = [Threading.EventWaitHandle]::OpenExisting("Local\Arke-Portable-Watch-$WatchId")
    try {
        $routes = Get-ArkeRoutes (Find-InstalledArke)
        $state = Read-ArkeSession $routes
        if ($state.Id -cne $WatchId) { throw '本次测试已结束。' }
        $resident = Get-TestResident $state
        if (!$resident) { throw '便携版已经退出。' }
        [void]$resident.Handle
        [void]$signal.Set()
        $resident.WaitForExit()
        Invoke-SwitchLock -Timeout -1 -Body {
            $current = Read-ArkeSession $routes
            if ($current.Id -ceq $WatchId) { Restore-ArkeRoutes $routes $current }
        }
    } finally { $signal.Dispose() }
}

function Test-ArkeWatcher($State) {
    try {
        $event = [Threading.EventWaitHandle]::OpenExisting("Local\Arke-Portable-Watch-$($State.Id)")
        try { return $event.WaitOne(0) } finally { $event.Dispose() }
    } catch [Threading.WaitHandleCannotBeOpenedException] { return $false }
}

function Start-ArkeWatcher($State) {
    if (Test-ArkeWatcher $State) { return }
    $signal = [Threading.EventWaitHandle]::new($false, 'ManualReset', "Local\Arke-Portable-Watch-$($State.Id)")
    try {
        $argsList = "-NoLogo -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File ""$scriptPath"" -Mode Watch -WatchId $($State.Id)"
        $watch = Start-Process -FilePath (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -ArgumentList $argsList -WorkingDirectory $root -WindowStyle Hidden -PassThru
        if (!$signal.WaitOne(10000) -or $watch.HasExited) { throw '未能启动退出恢复保护。' }
    } finally { $signal.Dispose() }
}

function Stop-ArkeResident([string]$File) {
    $isProject = $File -eq $portable
    if ($isProject) {
        if (!(Get-PortableProcesses)) { return }
        Assert-Portable
        Write-Host '正在请求项目便携版正常退出…'
    } else {
        if (!(Test-InstalledRunning)) { return }
        Write-Host '正在请求安装版正常退出…'
    }
    # Arke's own --quit checks the resident image and honors unfinished operations.
    $quit = Start-Process -FilePath $File -ArgumentList '--quit' -WorkingDirectory (Split-Path -Parent $File) -WindowStyle Hidden -PassThru
    if (!$quit.WaitForExit(30000) -or $quit.ExitCode -ne 0) { throw '暂未确认退出。请等文件操作完成后再试，未强制结束进程。' }
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $pending = if ($isProject) { Get-PortableProcesses } else { Test-InstalledRunning }
        if (!$pending) { return }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $deadline)
    throw '原程序仍在运行。请检查文件操作和托盘，未强制结束进程。'
}

function Start-InstalledArke([string]$Installed, [switch]$Background) {
    if (Test-InstalledRunning) { return }
    $dir = Split-Path -Parent $Installed
    if ($Background) {
        Start-Process -FilePath $Installed -WorkingDirectory $dir -WindowStyle Hidden -ArgumentList '--background'
    } else {
        Start-Process -FilePath $Installed -WorkingDirectory $dir
    }
    # This installation may hand off to its existing resident login task.
    $deadline = [DateTime]::UtcNow.AddSeconds(40)
    do {
        if (Test-InstalledRunning) { return }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $deadline)
    throw '安装版入口已恢复，暂未确认安装版常驻，请检查托盘。'
}

function Start-PortableResident([string]$Id) {
    $ready = [Threading.EventWaitHandle]::new($false, 'ManualReset', "Local\Arke-Portable-Ready-$Id")
    try {
        $previous = $env:ARKE_PORTABLE_TEST
        try {
            $env:ARKE_PORTABLE_TEST = "$portable|$Id"
            Start-Process -FilePath $portable -WorkingDirectory $bin
        } finally { $env:ARKE_PORTABLE_TEST = $previous }
        if (!$ready.WaitOne(20000)) { throw '便携版尚未确认接管能力，请检查是否已编译新版。' }
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        do {
            $visible = @(Get-PortableProcesses | Where-Object { $_.MainWindowHandle -ne 0 })
            if ($visible.Count -eq 1) { return $visible[0] }
            Start-Sleep -Milliseconds 150
        } while ([DateTime]::UtcNow -lt $deadline)
        throw '无法确认便携版主窗口。'
    } finally { $ready.Dispose() }
}

function Enable-ArkeSession($Routes, $Original, $Resident, [string]$Id) {
    $state = [pscustomobject]@{
        Version=1; Id=$Id; ProcessId=$Resident.Id
        Started=$Resident.StartTime.ToUniversalTime().Ticks.ToString()
        Portable=$portable; Original=$Original
    }
    Save-ArkeSession $state
    try {
        Start-ArkeWatcher $state
        foreach ($route in $Routes) {
            Set-ArkeRoute $route $Original[$route.Name] $route.New
        }
        Assert-ActiveRoutes $Routes
        if ($Resident.HasExited -or !(Test-ArkeWatcher $state) -or (Test-InstalledRunning)) {
            throw '未能保持唯一的便携版常驻。'
        }
    } catch {
        Restore-ArkeRoutes $Routes $state
        throw
    }
}

function Switch-Arke {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    if (!$CheckOnly -and ([Security.Principal.WindowsPrincipal]::new($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw '请用普通权限双击脚本，测试只切换当前账户。'
    }
    $installed = Find-InstalledArke
    $routes = Get-ArkeRoutes $installed
    $state = Read-ArkeSession $routes
    $active = if ($state) { Get-TestResident $state }
    $testing = $Mode -eq 'Portable'
    $running = Test-InstalledRunning
    $project = @(Get-PortableProcesses).Count -gt 0
    if ($testing -or $project) { Assert-Portable -Starting:$testing }
    # Fail before quitting either copy. Read again after exit for the last saved preferences.
    if ($testing -and !$active) { $null = Get-ArkePreferencePlan }
    if ($CheckOnly) {
        Write-Host "项目便携版  $portable  运行 $project"
        Write-Host "便携配置    $data（新测试会话启动前同步日常偏好）"
        Write-Host "安装版      $installed  常驻 $running"
        if ($active) {
            Assert-ActiveRoutes $routes
            if (!(Test-ArkeWatcher $state)) { throw '退出恢复保护未运行，请再次启动测试脚本。' }
            if ($running) { Write-Host '注意，安装版同时在运行。再次双击启动测试脚本可正常退出安装版。' }
            Write-Host "测试会话    进程 $($active.Id)，四个入口和退出恢复保护已核对。"
        } elseif ($state) {
            throw '检测到未结束的测试记录。再次双击切换脚本可尝试恢复。'
        } else {
            if ($testing) { $null = Get-OriginalRoutes $routes }
            Write-Host '测试会话    未启用'
        }
        Write-Host '只读检查完成，未切换程序。'
        return
    }

    if ($state -and !$active) {
        Restore-ArkeRoutes $routes $state
        $state = $null
    }
    if (!$testing) {
        if ($project) { Stop-ArkeResident $portable }
        if ($state) { Restore-ArkeRoutes $routes $state }
        Start-InstalledArke $installed
        Write-Host '已恢复安装版及原来的打开入口。'
        return
    }
    if ($active) {
        Assert-ActiveRoutes $routes
        Start-ArkeWatcher $state
        if ($running) { Stop-ArkeResident $installed }
        if (Test-InstalledRunning) { throw '检测到安装版仍在运行，未重复启动。' }
        if (!$active.MainWindowHandle) { Start-Process -FilePath $portable -WorkingDirectory $bin }
        Write-Host '继续使用当前便携测试会话，保留本次测试的设置。'
        return
    }

    $original = Get-OriginalRoutes $routes
    if ($project) { Stop-ArkeResident $portable }
    if ($running) { Stop-ArkeResident $installed }
    if (Test-InstalledRunning) { throw '安装版仍在运行，未修改打开入口。' }
    $sync = $null
    try {
        $sync = Sync-ArkePreferences
        $id = [Guid]::NewGuid().ToString('N')
        $resident = Start-PortableResident $id
        Enable-ArkeSession $routes $original $resident $id
        Write-Host "测试已启动，关闭窗口后仍由项目便携版接管。进程 $($resident.Id)"
    } catch {
        $failure = $_
        if (Get-PortableProcesses) { Stop-ArkeResident $portable }
        try { Undo-ArkePreferenceSync $sync }
        catch { Write-Warning "未能恢复便携设置，请检查备份。$($_.Exception.Message)" }
        if ($running -and !(Test-Path -LiteralPath $stateFile)) {
            Write-Host '未能完成切换，正在恢复安装版后台运行。'
            Start-InstalledArke $installed -Background
        }
        throw $failure
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    try {
        if ($Mode -eq 'Watch') { Watch-ArkeSession }
        else { Invoke-SwitchLock { Switch-Arke } }
    } catch {
        Write-Host $_.Exception.Message -ForegroundColor Red
        exit 1
    }
}
