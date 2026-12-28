#requires -Version 7.2
# An ordinary, non-interactive test. Every generated file lives in its own scratch directory.
[CmdletBinding()]
param([ValidateRange(1, 100)][int]$Repeat = 3)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Use an ordinary PowerShell process.'
}
if (!(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw 'Visual C++ x64 toolchain required.' }
    & (Join-Path $vs 'Common7\Tools\Launch-VsDevShell.ps1') -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
}
$base = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$name = "LimenLab-$([guid]::NewGuid().ToString('N'))"
$scratch = Join-Path $base $name
$sample = Join-Path $scratch 'Limen-Sample'
$exe = Join-Path $scratch 'LimenLab.exe'
$child = $null
$created = $false
try {
    New-Item -ItemType Directory -Path $scratch | Out-Null
    $created = $true
    New-Item -ItemType Directory -Path $sample | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $sample '子目录') | Out-Null
    [IO.File]::WriteAllText((Join-Path $sample 'Limen-测试.txt'), 'isolated')
    Push-Location -LiteralPath $scratch
    try {
        & cl.exe /nologo /MT /O2 /EHsc /W4 /WX /utf-8 /permissive- /std:c++17 /DUNICODE /D_UNICODE `
            (Join-Path $PSScriptRoot 'LimenLab.cpp') /link /DYNAMICBASE /NXCOMPAT user32.lib gdi32.lib ole32.lib advapi32.lib
        if ($LASTEXITCODE -ne 0) { throw "Compiler exited $LASTEXITCODE" }
        $kit = Join-Path $scratch 'guest'
        & (Join-Path $PSScriptRoot 'Build-GuestKit.ps1') -OutputDirectory $kit
        . (Join-Path $PSScriptRoot 'Measure-Session.ps1')
        $samples = @(& (Join-Path $kit 'LimenObserver.exe') --self-test)
        if ($LASTEXITCODE -ne 0 -or $samples.Count -ne 4) { throw 'Synthetic observer failed.' }
        $expected = @('trace-clear', 'failed', 'unverified', 'failed')
        for ($case = 0; $case -lt $samples.Count; $case++) {
            $sampleJson = $samples[$case]
            if ($sampleJson -match 'private\.exe|[a-z]:\\|S-1-5-') { throw 'Unredacted diagnostic field.' }
            $record = ConvertFrom-Json -InputObject $sampleJson -AsHashtable
            $record.mode = 'normal'
            $record.logon = 10
            $record.logoff = 90
            $record.controlShortProcess = $true
            $record.controlExplorer = $true
            $verdict = Measure-LimenSession $record
            if ($verdict.State -ne $expected[$case]) { throw "Synthetic trace $case got $($verdict.State)" }
        }
        Write-Output 'observer=synthetic cases=4 live_capture=off'
    } finally {
        Pop-Location
    }
    for ($i = 1; $i -le $Repeat; $i++) {
        $start = [Diagnostics.ProcessStartInfo]::new($exe)
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.WorkingDirectory = $scratch
        $start.ArgumentList.Add('--self-test')
        $start.ArgumentList.Add($sample)
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $child = [Diagnostics.Process]::Start($start)
        $outTask = $child.StandardOutput.ReadToEndAsync()
        $errTask = $child.StandardError.ReadToEndAsync()
        if (!$child.WaitForExit(20000)) { throw 'Probe timed out.' }
        $out = $outTask.GetAwaiter().GetResult()
        $err = $errTask.GetAwaiter().GetResult()
        Write-Output $out.Trim()
        if ($child.ExitCode -ne 0 -or
            !$out.Contains('directory=ok locate=ok focus=ok unicode_control=ok') -or
            !$out.Contains('synthetic_tray=id+guid events=ok visibility=ok rebuild=2/3 non_registering_client=unavailable real_shell_receiver=untested') -or
            !$out.Contains('loss_of_window=ok reopen=ok') -or
            !$out.Contains('guest_controls=open+locate+switch+return fixture_missing=rescue-only') -or
            !$out.Contains('host_app_windows=0 input_indicator_peak=') -or
            !$out.Contains('supervisor=separate host=exited windows_remaining=0') -or
            !$out.Contains('host_before_loss=responsive') -or
            !$out.Contains('external_rescue=focused+clicked+instructions fixture=none') -or
            !$out.Contains('host_lost=47 windows_remaining=0 rescue_process=ok login_restore=untested') -or
            !$out.Contains('private_child=exited blank=detected hung=timed-out process_loss=detected rescue_panel=3/3 login_restore=untested') -or
            !$out.Contains('private_desktop=closed input_desktop=unchanged')) {
            throw "Probe $i failed. $err"
        }
        $child.Dispose()
        $child = $null
    }
} finally {
    if ($null -ne $child) {
        if (!$child.HasExited) {
            $child.Kill($true)
            $child.WaitForExit()
        }
        $child.Dispose()
    }
    if ($created) {
        $resolved = (Resolve-Path -LiteralPath $scratch).ProviderPath
        if ($resolved -ne [IO.Path]::GetFullPath((Join-Path $base $name)) -or
            (Get-Item -LiteralPath $resolved).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Unexpected scratch directory. Left untouched.'
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
        if (Test-Path -LiteralPath $resolved) { throw 'Temporary fixture still present.' }
        Write-Output 'fixture=removed'
    }
}
