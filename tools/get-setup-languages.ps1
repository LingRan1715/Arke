# Three translations absent from the standard compiler package. Keep them in the
# build cache; never write into the user's Inno Setup installation.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Iscc, [Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$known = [ordered]@{
    'ChineseSimplified.isl' = '7d544b9bb1d142cfa11f2e5d3cc8abe2e55f8e066c5124e3772675aa236e1278'
    'ChineseTraditional.isl' = 'ab22b0ebf82969d1c9a7208e0e9f60e5119c0c95b9dacc00eb8e5582c7d3c604'
    'Vietnamese.isl' = '826bc509b612d96ccfec89b81956640a3b56b547d194404e5ff95ae1a85babf0'
}
$compiler = Join-Path (Split-Path -Parent $Iscc) 'Languages'
$source = 'https://raw.githubusercontent.com/jrsoftware/issrc/is-6_7_4/Files/Languages/Unofficial'
$target = [IO.Directory]::CreateDirectory($OutputDirectory).FullName
foreach ($name in $known.Keys) {
    $path = Join-Path $target $name
    $local = Join-Path $compiler $name
    if (!(Test-Path -LiteralPath $path)) {
        if ((Test-Path -LiteralPath $local) -and (Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash -eq $known[$name]) {
            [IO.File]::Copy($local, $path, $false)
        } else {
            $http = [Net.Http.HttpClient]::new()
            try { $bytes = $http.GetByteArrayAsync("$source/$name").GetAwaiter().GetResult() }
            finally { $http.Dispose() }
            $hash = [Security.Cryptography.SHA256]::Create()
            try { $sum = [BitConverter]::ToString($hash.ComputeHash($bytes)).Replace('-', '') }
            finally { $hash.Dispose() }
            if ($sum -ne $known[$name]) { throw "$name download SHA-256 mismatch" }
            $stream = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
    }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $known[$name]) {
        throw "Unexpected language file in build cache: $name"
    }
}
$target
