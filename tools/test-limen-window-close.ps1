#requires -Version 5.1
# Copyright (C) 2026 LingRan1715
# SPDX-License-Identifier: AGPL-3.0-only
# Additional terms under section 7 of the license: see NOTICE.
#
# Only run on the isolated test desktop after verifying the installation.
# Target the installed process we start. Never close another instance.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256,
    [ValidateSet('Main', 'DispatcherFirst', 'DispatcherLast')][string[]]$Cases =
        @('Main', 'DispatcherFirst', 'DispatcherLast'),
    [ValidateRange(1, 30)][int]$Repeat = 1
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run the isolated window test as an ordinary user.'
}
if ($env:COMPUTERNAME -cne 'LIMENPROLAB' -or $env:USERNAME -ine 'LimenLabUser' -or
    (Get-NetAdapter -ErrorAction Stop | Where-Object Status -eq 'Up')) {
    throw 'Use the offline Limen test desktop.'
}
$target = (Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).ProviderPath.TrimEnd('\')
if ($target -notmatch '^C:\\(?:ProgramData\\LimenQA-[0-9a-f]{32}\\play\\Temporary|Users\\LimenLabUser\\AppData\\Local\\Temp)$') {
    throw 'Unexpected scratch directory.'
}
$registration = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1'
$folder = $registration.InstallLocation.TrimEnd('\')
$link = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Limen.lnk'
if (-not (Test-Path -LiteralPath $link -PathType Leaf)) { throw 'Missing Start menu shortcut.' }
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$program = $shortcut.TargetPath
if ($shortcut.Arguments -or $folder -notin @("$env:ProgramFiles\Limen","$env:ProgramFiles\Arke-Integrated") -or
    $program -ine "$folder\limen.exe" -or $Exe -ine $program) { throw 'Unrecognized installation.' }
foreach ($file in $target, $folder, $program, "$folder\unins000.exe", "$folder\limen-recovery.exe", "$program.sha256") {
    $node = Get-Item -LiteralPath $file -Force
    while ($node) {
        if ($node.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected redirection.' }
        $node = if ($node -is [IO.DirectoryInfo]) { $node.Parent } else { $node.Directory }
    }
}
foreach ($marker in 'data','portable','portable.txt') {
    if (Test-Path -LiteralPath "$folder\$marker") { throw 'Unexpected legacy data in the installation.' }
}
$info = (Get-Item -LiteralPath $program).VersionInfo
if ($info.ProductName -ne 'Limen' -or $info.OriginalFilename -ne 'limen.exe' -or
    $info.ProductVersion -cne $registration.DisplayVersion -or
    [IO.File]::ReadAllText("$program.sha256").Trim() -ine $ExpectedSha256) { throw 'Version mismatch.' }

if (-not ('LimenCloseProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class LimenCloseProbe {
    private delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetClassNameW(IntPtr hwnd, StringBuilder result, int length);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr wp, IntPtr lp);
    private static bool Match(IntPtr hwnd, int pid, string name, bool visible) {
        uint owner;
        GetWindowThreadProcessId(hwnd, out owner);
        if (owner != pid || IsWindowVisible(hwnd) != visible) return false;
        var buffer = new StringBuilder(128);
        return GetClassNameW(hwnd,buffer,buffer.Capacity) > 0 && buffer.ToString() == name;
    }
    public static IntPtr Find(int pid, string name, bool visible) {
        var found = IntPtr.Zero;
        EnumWindows((w, unused) => {
            if (!Match(w,pid,name,visible)) return true;
            found = w;
            return false;
        }, IntPtr.Zero);
        return found;
    }
    public static bool Close(int pid, string name, bool visible) {
        var hwnd = Find(pid,name,visible);
        return hwnd != IntPtr.Zero && Match(hwnd,pid,name,visible) &&
            PostMessageW(hwnd,0x10,IntPtr.Zero,IntPtr.Zero);
    }
}
'@
}
function Get-ProbeProcess([string]$Path) {
    Get-Process -Name 'limen' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Path }
}
function Invoke-CloseCheck([string]$Case) {
    if ((Get-Process -Name limen -ErrorAction SilentlyContinue) -or
        (Get-FileHash -LiteralPath $program).Hash -ine $ExpectedSha256) { throw 'App busy or changed.' }
    $leaf = 'limen-close-' + [guid]::NewGuid().ToString('N')
    $root = (New-Item -ItemType Directory -Path (Join-Path $target $leaf)).FullName
    $process = $null
    try {
        foreach ($sub in 'app','app\Limen','local','sample','temp','home') {
            $null = New-Item -ItemType Directory -Path (Join-Path $root $sub)
        }
        $settings = Join-Path $root 'app\Limen\settings.json'
        [IO.File]::WriteAllText($settings, '{"version":4,"keep_running":false,"autostart":false,"open_folders_in_arke":false,"desktop_menu":false,"onboarding_done":true,"update_auto":false,"global_search":false,"tray_icon":false}')
        $start = [Diagnostics.ProcessStartInfo]::new($program)
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.WorkingDirectory = $folder
        $start.WindowStyle = 'Hidden'
        $start.Arguments = '--no-resident "' + (Join-Path $root 'sample') + '"'
        foreach ($item in @{
            USERPROFILE='home'; APPDATA='app'; LOCALAPPDATA='local'; TEMP='temp'; TMP='temp'
        }.GetEnumerator()) {
            $start.EnvironmentVariables[$item.Key] = Join-Path $root $item.Value
        }
        foreach ($opt in 'NO_TRAY','NO_FOLDER_HANDLER','NO_UPDATES','NO_SHELL_WINDOW','UNINSTALL_SANDBOX') {
            $start.EnvironmentVariables['ARKE_' + $opt] = '1'
        }
        $start.EnvironmentVariables['RUST_LOG'] = 'info'
        $process = [Diagnostics.Process]::Start($start)
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $main = 'LimenWindow'
        $dispatcher = 'Zed::PlatformWindow'
        do {
            if ($process.HasExited) { throw "The sample exited early with $($process.ExitCode)." }
            if ($timer.Elapsed.TotalSeconds -gt 15) {
                throw "Missing test window (main=$([LimenCloseProbe]::Find($process.Id,$main,$true)), hidden=$([LimenCloseProbe]::Find($process.Id,$main,$false)), dispatcher=$([LimenCloseProbe]::Find($process.Id,$dispatcher,$false)))."
            }
            Start-Sleep -Milliseconds 100
        } until (([LimenCloseProbe]::Find($process.Id,$main,$true) -ne 0 -or
            [LimenCloseProbe]::Find($process.Id,$main,$false) -ne 0) -and
            [LimenCloseProbe]::Find($process.Id,$dispatcher,$false) -ne 0)
        Start-Sleep -Milliseconds 400
        if ($process.HasExited -or $process.Path -ne $program) { throw 'Unexpected test process.' }
        if ($Case -eq 'DispatcherFirst') {
            if (-not [LimenCloseProbe]::Close($process.Id,$dispatcher,$false)) { throw 'No dispatcher.' }
            Start-Sleep -Milliseconds 100
        }
        $lost = [LimenCloseProbe]::Find($process.Id,$dispatcher,$false) -eq 0
        $timer.Restart()
        $visible = [LimenCloseProbe]::Find($process.Id,$main,$true) -ne 0
        if (-not [LimenCloseProbe]::Close($process.Id,$main,$visible)) { throw 'No owned main window.' }
        if ($Case -eq 'DispatcherLast') {
            $null = [LimenCloseProbe]::Close($process.Id,$dispatcher,$false)
        }
        $ok = $process.WaitForExit(7000)
        $ms = $timer.ElapsedMilliseconds
        $left = @(Get-ProbeProcess $program)
        if ($ok -and $left.Count -gt 0) {
            Start-Sleep -Milliseconds 600
            $left = @(Get-ProbeProcess $program)
        }
        $out = [pscustomobject]@{
            Case=$Case; LostDispatcher=$lost; Exited=$ok; Remaining=$left.Count
            ExitMs=$ms; Passed=($ok -and $process.ExitCode -eq 0 -and $left.Count -eq 0 -and -not $lost)
        }
        return $out
    } finally {
        if ($process) {
            try {
                if (-not $process.HasExited -and $process.Path -ieq $program) {
                    $null = $process.CloseMainWindow()
                    if (-not $process.WaitForExit(5000)) { throw "Test instance still open. Kept $root" }
                }
            } finally { $process.Dispose() }
        }
        if ((Get-ProbeProcess $program) -or (Get-ChildItem -LiteralPath $root -Recurse -Force -Attributes ReparsePoint)) {
            throw "Process still running or redirected test files. Kept $root"
        }
        $resolved = (Resolve-Path -LiteralPath $root).ProviderPath
        if ($resolved -ne (Join-Path $target $leaf) -or ((Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Unexpected scratch path. Kept $root"
        }
        Remove-Item -Recurse -LiteralPath $resolved -Force
    }
}
$failed = 0
for ($iteration = 0; $iteration -lt $Repeat; $iteration += 1) {
    foreach ($caseName in $Cases) {
        $result = Invoke-CloseCheck $caseName
        $result
        if (-not $result.Passed) { $failed += 1 }
    }
}
if ($failed) { throw "$failed close probes failed." }
