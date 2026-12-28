#requires -Version 7.2
# Build local lab binaries only. Never install, register, launch, or transfer them.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$OutputDirectory)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (!(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw 'Visual C++ x64 toolchain required.' }
    & (Join-Path $vs 'Common7\Tools\Launch-VsDevShell.ps1') -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
}
$dir = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $dir) { throw 'Use a new lab directory.' }
New-Item -ItemType Directory -Path $dir | Out-Null
Push-Location -LiteralPath $dir
try {
    foreach ($build in @(
        @{Name = 'LimenObserver'; Out = 'LimenObserver'; Links = @('advapi32.lib','tdh.lib','wtsapi32.lib')},
        @{Name = 'LimenSession'; Out = 'limen-session'; Links = @('user32.lib','gdi32.lib','advapi32.lib','wtsapi32.lib','ole32.lib','uuid.lib')},
        @{Name = 'LimenPulse'; Out = 'LimenPulse'; Links = @('advapi32.lib','wtsapi32.lib')}
    )) {
        $source = Join-Path $PSScriptRoot "$($build.Name).cpp"
        $libs = $build.Links
        & cl.exe /nologo /MT /O2 /EHsc /W4 /WX /utf-8 /permissive- /std:c++17 /DUNICODE /D_UNICODE `
            "/Fe:$($build.Out).exe" $source /link /DYNAMICBASE /NXCOMPAT @libs
        if ($LASTEXITCODE -ne 0) { throw "$($build.Name) build failed. Exit $LASTEXITCODE" }
        $obj = Join-Path $dir "$($build.Name).obj"
        if (Test-Path -LiteralPath $obj -PathType Leaf) { Remove-Item -LiteralPath $obj }
    }
    $sample = Join-Path $dir 'Limen-Sample'
    New-Item -ItemType Directory -Path (Join-Path $sample '子目录') | Out-Null
    [IO.File]::WriteAllText((Join-Path $sample 'Limen-测试.txt'), 'isolated')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Measure-Session.ps1') -Destination $dir
} finally {
    Pop-Location
}
