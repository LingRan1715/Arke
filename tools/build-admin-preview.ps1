# Local administrator preview. Run in a new PowerShell process with the Windows SDK.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$OutputDirectory)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $dest) { throw "Choose a new output folder: $dest" }
Set-Location -LiteralPath $root
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Use Windows x64 PowerShell' }
$kits = Get-ItemPropertyValue -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' -Name KitsRoot10
$mt = Get-ChildItem -Path (Join-Path $kits 'bin\*\x64\mt.exe') |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1 -ExpandProperty FullName
if (!$mt) { throw 'Windows SDK manifest tool not found' }

$env:ARKE_VERSION = '1.0.1-alpha.1+admin'
$env:ARKE_CHANNEL = 'dev'
$env:ARKE_RELEASES_REPO = ''
$env:ARKE_COMMIT = ''
if (Test-Path -LiteralPath '.git') {
    $revision = git rev-parse --short=8 HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Git revision' }
    $env:ARKE_COMMIT = "$revision-local"
}
$env:CARGO_TARGET_DIR = Join-Path $root 'target'
cargo.exe build --locked --profile release-fast --features admin-resident -p arke-app --bin arke
if ($LASTEXITCODE -ne 0) { throw 'Administrator build failed' }
$built = Join-Path $env:CARGO_TARGET_DIR 'release-fast\arke.exe'
if ((Get-Item -LiteralPath $built).VersionInfo.ProductVersion -ne $env:ARKE_VERSION) {
    throw 'Unexpected build version'
}

# GPUI supplies the manifest. Keep its Windows compatibility, heap and DPI declarations.
$staging = Join-Path $env:CARGO_TARGET_DIR ('admin-preview-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $staging | Out-Null
$copy = Join-Path $staging 'arke.exe'
[IO.File]::Copy($built, $copy, $false)
$manifest = Join-Path $staging 'app.manifest'
& $mt -nologo "-inputresource:$copy;#1" "-out:$manifest"
if ($LASTEXITCODE -ne 0) { throw 'Cannot read the embedded manifest' }
[xml]$doc = [IO.File]::ReadAllText($manifest)
$node = $doc.SelectSingleNode("//*[local-name()='requestedExecutionLevel']")
if ($node.level -ne 'asInvoker' -or $node.uiAccess -ne 'false') { throw 'Unexpected source manifest' }
$node.level = 'requireAdministrator'
$doc.Save($manifest)
& $mt -nologo -manifest $manifest "-outputresource:$copy;#1"
if ($LASTEXITCODE -ne 0) { throw 'Cannot apply the administrator manifest' }
$verify = Join-Path $staging 'verify.manifest'
& $mt -nologo "-inputresource:$copy;#1" "-out:$verify"
if ($LASTEXITCODE -ne 0) { throw 'Cannot verify the administrator manifest' }
[xml]$result = [IO.File]::ReadAllText($verify)
if ($result.DocumentElement.OuterXml -cne $doc.DocumentElement.OuterXml) { throw 'Manifest changed unexpectedly' }

# A fresh portable profile leaves the installed file manager and its integrations alone.
New-Item -ItemType Directory -Path $dest | Out-Null
$data = New-Item -ItemType Directory -Path (Join-Path $dest 'data')
$settings = @{keep_running=$true; tray_icon=$true; update_auto=$false; autostart=$false;
    open_folders_in_arke=$false; win_e_opens_arke=$false; desktop_menu=$false; start_menu=$false}
[IO.File]::WriteAllText((Join-Path $data.FullName 'settings.json'), ($settings | ConvertTo-Json))
foreach ($name in 'LICENSE','NOTICE','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.md') {
    [IO.File]::Copy((Join-Path $root $name), (Join-Path $dest $name), $false)
}
[IO.File]::Copy((Join-Path $root 'docs\admin-preview.md'), (Join-Path $dest 'README.md'), $false)
$exe = Join-Path $dest 'arke.exe'
[IO.File]::Copy($copy, $exe, $false)
Get-FileHash -LiteralPath $exe -Algorithm SHA256
