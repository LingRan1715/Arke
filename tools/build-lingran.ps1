# Run in a new PowerShell process. This command never signs or publishes a release.
[CmdletBinding()]
param([string]$Iscc = $env:ISCC)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
if (-not $Iscc) { $Iscc = (Get-Command ISCC.exe).Source }
$Iscc = (Resolve-Path -LiteralPath $Iscc).ProviderPath
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Run in Windows x64 PowerShell' }
if ($env:MINISIGN_SECRET_KEY) { throw 'Build without signing credentials' }

$manifest = Get-Content -LiteralPath 'Cargo.toml' -Raw
$version = [regex]::Match($manifest, '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
$repo = [regex]::Match((Get-Content -LiteralPath 'release.toml' -Raw), '(?m)^repo = "([^"]+)"').Groups[1].Value
if (!$version -or !$repo) { throw 'Missing version or release repository' }

$env:ARKE_VERSION = $version
$env:ARKE_CHANNEL = 'stable'
$env:ARKE_RELEASES_REPO = $repo
$env:ARKE_COMMIT = ''
$env:CARGO_TARGET_DIR = Join-Path $root 'target\lingran'
$dist = Join-Path $root 'dist'
if (!(Test-Path -LiteralPath $dist)) { New-Item -ItemType Directory -Path $dist | Out-Null }
$exe = Join-Path $dist "arke-$version.exe"
$setup = Join-Path $dist "arke-$version-setup.exe"
$source = Join-Path $dist "arke-$version-source.zip"
foreach ($file in @($exe, $setup, $source)) {
    if (Test-Path -LiteralPath $file) { throw "Move the previous output first: $file" }
}
if (Test-Path -LiteralPath '.git') {
    $changes = git status --porcelain
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Commit changes before packaging' }
    $env:ARKE_COMMIT = git rev-parse --short=8 HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Could not determine Git revision' }
    git archive --format=zip --prefix="Arke-$version/" --output="$source" HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Source packaging failed' }
}
cargo.exe build --locked --release -p arke-app --bin arke --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
$built = Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc\release\arke.exe'
if ((Get-Item -LiteralPath $built).VersionInfo.ProductVersion -ne $version) { throw 'Unexpected version' }
[IO.File]::Copy($built, $exe, $false)
& $Iscc /Q "/DAppVersion=$version" '/DArch=x64' "/DSourceExe=$exe" "/O$dist" 'installer\arke.iss'
if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw 'Setup packaging failed' }
Get-FileHash -LiteralPath $exe, $setup -Algorithm SHA256
