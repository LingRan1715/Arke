# Windows PowerShell 5.1. Only recover existing legacy test sessions.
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
$session = [Diagnostics.Process]::GetCurrentProcess().SessionId
# Mirrors pipe_name() for the release profile. Never connect just to check liveness.
function Get-LimenPipeName([string]$Sid, [int]$SessionId) {
    if ($Sid -notmatch '^S-1-[0-9]+(-[0-9]+)+$' -or $SessionId -lt 0) { throw '账户或会话信息缺失，未切换。' }
    $hash = [Numerics.BigInteger]::Parse('14695981039346656037')
    $prime = [Numerics.BigInteger]::Parse('1099511628211')
    $mod = [Numerics.BigInteger]::Parse('18446744073709551616')
    foreach ($b in [Text.Encoding]::UTF8.GetBytes($Sid)) {
        $hash = ([Numerics.BigInteger]::op_ExclusiveOr($hash, [Numerics.BigInteger]$b) * $prime) % $mod
    }
    return "LingRan1715.Limen.v1.$SessionId.$hash"
}
$pipeName = Get-LimenPipeName ([Security.Principal.WindowsIdentity]::GetCurrent().User.Value) $session
if ($MyInvocation.InvocationName -ne '.' -and $Mode -ne 'Portable') {
    $stateDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Limen'
    $stateFile = Join-Path $stateDir 'LingRan-PortableSession.json'
}
$lockName = 'Local\Limen-LingRan-PortableSwitch'

function Test-ArkeProgram([string]$File) {
    $item = Get-Item -LiteralPath $File -Force -ErrorAction SilentlyContinue
    if (!$item -or $item.PSIsContainer -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { return $false }
    $info = $item.VersionInfo
    return $info.ProductName -eq 'Limen' -and $info.CompanyName -eq 'LingRan1715' -and
        $info.OriginalFilename -eq 'limen.exe'
}

function Find-InstalledArke {
    $key = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1'
    foreach ($hive in 'HKLM:', 'HKCU:') {
        $entry = Get-ItemProperty -LiteralPath (Join-Path $hive $key) -ErrorAction SilentlyContinue
        if ($entry.Publisher -ne 'LingRan1715' -or !$entry.InstallLocation) { continue }
        $exe = Join-Path $entry.InstallLocation 'limen.exe'
        if ($exe -eq $portable -or !(Test-ArkeProgram $exe)) { continue }
        foreach ($name in 'data', 'portable', 'portable.txt') {
            if (Test-Path -LiteralPath (Join-Path $entry.InstallLocation $name)) {
                throw '安装目录中存在便携标记，不能安全区分两份程序。'
            }
        }
        return $exe
    }
    throw '未找到有效的 LingRan1715 Limen 安装版，未切换。'
}

function Assert-RealDirectory([string]$Path) {
    $dir = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if (!$dir.PSIsContainer -or $dir.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "目录缺失或指向其他位置，请检查 $Path"
    }
}

function Assert-Portable {
    foreach ($dir in $root, (Join-Path $root 'target'), $bin, $data) { Assert-RealDirectory $dir }
    if (!(Test-ArkeProgram $portable)) { throw "项目便携版无效，请检查 $portable" }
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
    $class = '{ACD21053-6455-4D81-966D-10873FE3DDE9}'
    $homeClass = '{52205fd8-5dfb-447d-801a-d0b52f2e83e1}'
    $routes = @(
        @{ Name='Server'; Key="CLSID\$class\LocalServer32"; Suffix=''; Delegate=$null }
        @{ Name='Open'; Key='Folder\shell\open\command'; Suffix=' "%1"'; Delegate=$class }
        @{ Name='Explore'; Key='Folder\shell\explore\command'; Suffix=' "%1"'; Delegate=$class }
        @{ Name='NewWindow'; Key='Folder\shell\opennewwindow\command'; Suffix=' --new-window "%1"'; Delegate=$class }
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

function Get-TestResident($State) {
    $proc = Get-Process -Id $State.ProcessId -ErrorAction SilentlyContinue
    if ($proc -and $proc.Path -eq $portable -and $proc.StartTime.ToUniversalTime().Ticks.ToString() -eq $State.Started) {
        if ($proc.SessionId -ne $session) { throw '该账户已在另一个登录会话中测试 Limen。' }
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
        if (!$owned) { throw '另一项 Limen 切换仍在进行，请稍后再试。' }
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
    $signal = [Threading.EventWaitHandle]::OpenExisting("Local\Limen-Portable-Watch-$WatchId")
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
        $event = [Threading.EventWaitHandle]::OpenExisting("Local\Limen-Portable-Watch-$($State.Id)")
        try { return $event.WaitOne(0) } finally { $event.Dispose() }
    } catch [Threading.WaitHandleCannotBeOpenedException] { return $false }
}

function Stop-ArkeResident([string]$File) {
    if ($File -ne $portable -or !(Get-PortableProcesses)) { return }
    Assert-Portable
    Write-Host '正在请求旧便携会话正常退出…'
    # Only request a graceful exit from the existing session.
    $quit = Start-Process -FilePath $File -ArgumentList '--quit' -WorkingDirectory (Split-Path -Parent $File) -WindowStyle Hidden -PassThru
    if (!$quit.WaitForExit(30000) -or $quit.ExitCode -ne 0) { throw '暂未确认退出。请等文件操作完成后再试，未强制结束进程。' }
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $pending = Get-PortableProcesses
        if (!$pending) { return }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $deadline)
    throw '原程序仍在运行。请检查文件操作和托盘，未强制结束进程。'
}

function Start-InstalledArke([string]$Installed) {
    if (Test-InstalledRunning) { return }
    $dir = Split-Path -Parent $Installed
    Start-Process -FilePath $Installed -WorkingDirectory $dir
    # This installation may hand off to its existing resident login task.
    $deadline = [DateTime]::UtcNow.AddSeconds(40)
    do {
        if (Test-InstalledRunning) { return }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $deadline)
    throw '安装版入口已恢复，暂未确认安装版常驻，请检查托盘。'
}

function Switch-Arke {
    if ($Mode -eq 'Portable') {
        throw '已停止便携测试。请双击「启动 Limen 测试机」，进入桌面后从开始菜单打开已安装的 Limen。'
    }
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    if (!$CheckOnly -and ([Security.Principal.WindowsPrincipal]::new($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw '请用普通权限运行恢复脚本。'
    }
    $installed = Find-InstalledArke
    $routes = Get-ArkeRoutes $installed
    $state = Read-ArkeSession $routes
    $active = if ($state) { Get-TestResident $state }
    $running = Test-InstalledRunning
    $project = @(Get-PortableProcesses).Count -gt 0
    if ($project) { Assert-Portable }
    if ($CheckOnly) {
        Write-Host "旧便携会话  $portable  运行 $project"
        Write-Host "安装版      $installed  常驻 $running"
        if ($active) {
            Assert-ActiveRoutes $routes
            if (!(Test-ArkeWatcher $state)) { throw '退出恢复保护未运行，请运行恢复脚本。' }
            Write-Host "测试会话    进程 $($active.Id)，五个入口和退出恢复保护已核对。"
        } elseif ($state) {
            throw '检测到未结束的测试记录。请运行恢复脚本。'
        } else {
            Write-Host '测试会话    未启用'
        }
        Write-Host '只读检查完成，未切换程序。'
        return
    }

    if ($project -and !$active) { throw '旧便携进程与会话记录不符，请先自行退出旧版。' }
    if ($active) { Stop-ArkeResident $portable }
    if ($state) { Restore-ArkeRoutes $routes $state }
    Start-InstalledArke $installed
    Write-Host '已恢复安装版及原来的打开入口。'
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
