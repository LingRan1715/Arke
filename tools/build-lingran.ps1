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

try { & (Join-Path $PSScriptRoot 'maintain-debug-cache.ps1') -Auto }
catch { Write-Warning 'Arke debug cache check unavailable. Continuing packaging.' }

$manifest = Get-Content -LiteralPath 'Cargo.toml' -Raw
$version = [regex]::Match($manifest, '(?m)^version = "(\d+\.\d+\.\d+(?:-beta\.[1-9]\d*)?)"').Groups[1].Value
$repo = [regex]::Match((Get-Content -LiteralPath 'tools/release/release.toml' -Raw), '(?m)^repo = "([^"]+)"').Groups[1].Value
if (!$version -or !$repo) { throw 'Missing version or release repository' }

$env:ARKE_VERSION = $version
$env:ARKE_CHANNEL = if ($version -match '-beta\.') { 'beta' } else { 'stable' }
$env:ARKE_RELEASES_REPO = $repo
$env:ARKE_COMMIT = ''
$env:CARGO_TARGET_DIR = Join-Path $root 'target\lingran'
$dist = Join-Path $root 'dist'
if (!(Test-Path -LiteralPath $dist)) { New-Item -ItemType Directory -Path $dist | Out-Null }
$setup = Join-Path $dist "limen-$version-setup.exe"
$source = Join-Path $dist "limen-$version-source.zip"
# Only setup is distributed. The previous product's installer name is kept
# for installed clients that verify the legacy asset name and signature.
$oldSetup = Join-Path $dist "arke-$version-setup.exe"
foreach ($file in @($setup, $source, $oldSetup)) {
    if (Test-Path -LiteralPath $file) { throw "Move the previous output first: $file" }
}
if (Test-Path -LiteralPath '.git') {
    $changes = git status --porcelain
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Commit changes before packaging' }
    $env:ARKE_COMMIT = git rev-parse --short=8 HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Could not determine Git revision' }
    git archive --format=zip --prefix="Limen-$version/" --output="$source" HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Source packaging failed' }
}
cargo.exe build --locked --release -p arke-app -p limen-recovery --bin arke --bin limen-recovery --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
$bin = Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc\release'
$built = Join-Path $bin 'arke.exe'
$recovery = Join-Path $bin 'limen-recovery.exe'
foreach ($image in @(
    @{ Path = $built; Name = 'limen.exe' }
    @{ Path = $recovery; Name = 'limen-recovery.exe' }
)) {
    $info = (Get-Item -LiteralPath $image.Path).VersionInfo
    if ($info.ProductVersion -ne $version -or $info.ProductName -ne 'Limen' -or
        $info.CompanyName -ne 'LingRan1715' -or $info.OriginalFilename -ne $image.Name) {
        throw "Unexpected Windows resource for $($image.Name) $version"
    }
}
# The installer runs the candidate self-check before replacing the current build.
# Do not launch or ship a separate uninstalled copy from the build directory.
$lang = & (Join-Path $PSScriptRoot 'get-setup-languages.ps1') -Iscc $Iscc -OutputDirectory (Join-Path $env:CARGO_TARGET_DIR 'isl-6.7.4')
$env:ARKE_REQUIRE_ALL_LANGUAGES = '1'
& $Iscc /Q "/DAppVersion=$version" '/DArch=x64' "/DSourceExe=$built" "/DRecoveryExe=$recovery" "/DExtraLanguages=$lang" "/O$dist" 'installer\arke.iss'
if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw 'Setup packaging failed' }
[IO.File]::Copy($setup, $oldSetup, $false)
Get-FileHash -LiteralPath $setup, $oldSetup -Algorithm SHA256
