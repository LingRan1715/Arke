# PowerShell 7, Windows. Use a private repository and sparse files, never the live target.
#requires -Version 7.0
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GIT_DIR -or $env:GIT_WORK_TREE -or $env:GIT_INDEX_FILE -or $env:GIT_COMMON_DIR) { throw 'Use a normal Windows shell.' }
$temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temp ('Arke-cache-' + [guid]::NewGuid().ToString('N'))
$script = Join-Path $root 'tools\maintain-debug-cache.ps1'
$debugDir = Join-Path $root 'target\debug'
$inc = Join-Path $debugDir 'incremental\arke_app-123abc\s-test-123abc\dep-graph.bin'
$lib = Join-Path $debugDir 'build\arke-app\1234567890abcdef\out\arke.rlib'
$tag = Join-Path $root 'target\CACHEDIR.TAG'
$lockPath = Join-Path $debugDir '.cargo-build-lock'
$junction = Join-Path $debugDir 'build\other'
$protected = @('target\release-fast\arke.exe', 'target\release-fast\data\settings.json',
    'target\portable-backups\copy.bak', 'target\lingran\release\arke.exe', 'dist\setup.exe',
    'target\debug\arke.exe', 'target\debug\examples\demo.exe', 'crates\app\src\main.rs')
function Write-Fixture([string]$Path, [string]$Text) {
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path))
    [IO.File]::WriteAllText($Path, $Text)
}
function Assert-CacheResult([bool]$Condition, [string]$Case) {
    if (!$Condition) { throw "Failed: $Case" }
    Write-Host "PASS $Case"
}
function Set-SampleSize([long]$Bytes) {
    Write-Fixture $inc ''
    fsutil.exe sparse setflag $inc | Out-Null
    if ($LASTEXITCODE -or !([IO.File]::GetAttributes($inc).HasFlag([IO.FileAttributes]::SparseFile))) {
        throw 'The test directory must support sparse files.'
    }
    $stream = [IO.File]::OpenWrite($inc)
    try { $stream.SetLength($Bytes) } finally { $stream.Dispose() }
}
function Assert-Preserved([string]$Case) {
    $warnings = @()
    & $script -Auto -WarningVariable warnings -WarningAction SilentlyContinue
    Assert-CacheResult ($warnings.Count -gt 0 -and [IO.File]::Exists($inc) -and [IO.File]::Exists($lib)) $Case
}

[void](New-Item -ItemType Directory -Path $root)
try {
    git -C $root init --quiet
    if ($LASTEXITCODE -ne 0 -or (Resolve-Path -LiteralPath $root).ProviderPath -ne $root) { throw 'Cannot isolate test.' }
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $script))
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'maintain-debug-cache.ps1') -Destination $script
    foreach ($file in $protected) { Write-Fixture (Join-Path $root $file) $file }
    foreach ($name in '.cargo-build-lock', '.cargo-artifact-lock', '.cargo-lock') {
        Write-Fixture (Join-Path $debugDir $name) ''
    }
    Write-Fixture $tag 'Signature: 8a477f597d28d172789f06886806bc55'
    Write-Fixture $lib 'x'
    Set-SampleSize 20GB
    & $script -Auto
    Assert-CacheResult ([IO.File]::Exists($inc) -and [IO.File]::Exists($lib)) 'disabled by default'
    git -C $root config --local arke.autoCleanDebugCache false
    if ($LASTEXITCODE) { throw 'Cannot disable test config.' }
    & $script -Auto
    Assert-CacheResult ([IO.File]::Exists($inc) -and [IO.File]::Exists($lib)) 'explicit opt-out'
    git -C $root config --local arke.autoCleanDebugCache true
    if ($LASTEXITCODE) { throw 'Cannot set test config.' }
    $preview = & $script
    Assert-CacheResult ($preview -match '20[.,]00 GiB' -and [IO.File]::Exists($inc) -and [IO.File]::Exists($lib)) 'read-only preview'

    Set-SampleSize (20GB - 1)
    & $script -Auto
    Assert-CacheResult ([IO.File]::Exists($inc) -and [IO.File]::Exists($lib)) 'exactly 20 GiB is retained'
    Set-SampleSize 20GB
    $busy = [IO.File]::Open($lockPath, 'Open', 'ReadWrite', 'ReadWrite')
    try {
        $busy.Lock(0, 1)
        Assert-Preserved 'Cargo lock'
    } finally { $busy.Dispose() }
    Write-Fixture $tag 'invalid'
    Assert-Preserved 'invalid Cargo tag'
    Write-Fixture $tag 'Signature: 8a477f597d28d172789f06886806bc55'
    $note = Join-Path $debugDir 'incremental\notes.md'
    Write-Fixture $note 'keep'
    Assert-Preserved 'unexpected content'
    Remove-Item -LiteralPath $note
    $document = Join-Path (Split-Path -Parent $lib) 'personal.txt'
    Write-Fixture $document 'keep'
    Assert-Preserved 'personal document inside build output'
    if ([IO.File]::ReadAllText($document) -cne 'keep') { throw 'Document changed.' }
    Remove-Item -LiteralPath $document
    $flags = [IO.File]::GetAttributes($lib)
    [IO.File]::SetAttributes($lib, ($flags -bor [IO.FileAttributes]::ReadOnly))
    try { Assert-Preserved 'read-only cache file' }
    finally { [IO.File]::SetAttributes($lib, $flags) }
    [void](New-Item -ItemType Junction -Path $junction -Target (Join-Path $root 'dist'))
    try { Assert-Preserved 'junction to a protected directory' }
    finally { [IO.Directory]::Delete($junction, $false) }
    git -C $root add -f -- 'target/debug/build/arke-app/1234567890abcdef/out/arke.rlib'
    if ($LASTEXITCODE) { throw 'Cannot stage fixture.' }
    Assert-Preserved 'tracked file'
    git -C $root rm --quiet --cached -- 'target/debug/build/arke-app/1234567890abcdef/out/arke.rlib'
    if ($LASTEXITCODE) { throw 'Cannot unstage fixture.' }
    & $script -Auto
    Assert-CacheResult (!(Test-Path -LiteralPath "$debugDir\incremental") -and !(Test-Path -LiteralPath "$debugDir\build")) 'combined threshold exceeded by one byte'
    & $script -Auto
    Assert-CacheResult (!(Test-Path -LiteralPath "$debugDir\build") -and !(Test-Path -LiteralPath "$debugDir\incremental")) 'no recreation on next run'
    Set-SampleSize (20GB + 1)
    & $script -Auto
    Assert-CacheResult (!(Test-Path -LiteralPath "$debugDir\incremental")) 'single cache over limit'
    foreach ($file in $protected) {
        if ([IO.File]::ReadAllText((Join-Path $root $file)) -cne $file) { throw "Changed: $file" }
    }
    Write-Host 'PASS portable files, backups, sources, programs and releases'
} finally {
    $resolved = (Resolve-Path -LiteralPath $root).ProviderPath
    if ($resolved -ne $root -or [IO.Path]::GetDirectoryName($resolved) -ne $temp.TrimEnd('\') -or
        [IO.Path]::GetFileName($resolved) -notmatch '^Arke-cache-[a-f0-9]{32}$' -or
        (Get-Item -LiteralPath $resolved).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
        (Get-ChildItem -LiteralPath $resolved -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1)) {
        throw "Refusing to remove unexpected test directory: $root"
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
    if (Test-Path -LiteralPath $resolved) { throw 'Test cleanup incomplete' }
}
