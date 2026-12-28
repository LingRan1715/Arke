[CmdletBinding()]
param([switch]$Auto)

# Without -Auto this is a read-only size check. Never use a caller-supplied target directory.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'target'
$debugDir = Join-Path $target 'debug'
$limit = 20GB
$locks = @()

function Assert-CachePath([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.FullName -ne $Path -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "路径异常或存在链接，停止清理：$Path"
    }
}

try {
    if ($env:OS -ne 'Windows_NT') { return }
    if ($Auto) {
        if ($env:GIT_DIR -or $env:GIT_WORK_TREE -or $env:GIT_INDEX_FILE -or $env:GIT_COMMON_DIR) { return }
        if (!(Test-Path -LiteralPath (Join-Path $root '.git'))) { return }
        $enabled = git -C $root config --local --bool --get arke.autoCleanDebugCache
        if ($LASTEXITCODE -ne 0 -or $enabled -ne 'true') { return }
    }

    $folders = @()
    foreach ($path in $root, $target, $debugDir) {
        if (!(Test-Path -LiteralPath $path -PathType Container)) {
            if (!$Auto) { Write-Output '调试缓存为 0 GiB。' }
            return
        }
        Assert-CachePath $path
    }
    foreach ($name in 'incremental', 'build') {
        $path = Join-Path $debugDir $name
        if (Test-Path -LiteralPath $path) {
            Assert-CachePath $path
            if (![IO.Directory]::Exists($path)) { throw "缓存路径不是目录：$path" }
            $folders += $path
        }
    }
    if (!$folders.Count) {
        if (!$Auto) { Write-Output '调试缓存为 0 GiB。' }
        return
    }

    if ($Auto) {
        if (Get-Process -Name cargo,cargo-clippy,cargo-nextest,rustc,clippy-driver,rustdoc -ErrorAction SilentlyContinue) {
            throw '检测到编译或测试进程，本次跳过。'
        }
        # Open existing Cargo locks only. A competing build or cleanup must keep its files.
        foreach ($name in '.cargo-build-lock', '.cargo-artifact-lock', '.cargo-lock') {
            $path = Join-Path $debugDir $name
            Assert-CachePath $path
            $locks += [IO.File]::Open($path, 'Open', 'ReadWrite', 'ReadWrite')
            $locks[-1].Lock(0, 1)
        }
    }

    [long]$size = 0
    $pending = [Collections.Generic.Stack[IO.DirectoryInfo]]::new()
    $files = [Collections.Generic.List[string]]::new()
    $dirs = [Collections.Generic.Stack[string]]::new()
    foreach ($folder in $folders) { $pending.Push([IO.DirectoryInfo]::new($folder)) }
    while ($pending.Count) {
        $dir = $pending.Pop()
        $dirs.Push($dir.FullName)
        foreach ($item in $dir.EnumerateFileSystemInfos()) {
            if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw '缓存中存在链接，本次跳过。' }
            if ($item -is [IO.DirectoryInfo]) {
                $pending.Push($item)
                continue
            }
            $size += $item.Length
            $files.Add($item.FullName)
        }
    }
    $comparison = if ($size -gt $limit) { '超过' } else { '未超过' }
    $summary = '调试缓存约 {0:N2} GiB，{1} {2} GiB' -f ($size / 1GB), $comparison, ($limit / 1GB)
    if (!$Auto) { Write-Output "$summary（仅预览）。"; return }
    if ($size -le $limit) { return }

    $tag = Join-Path $target 'CACHEDIR.TAG'
    Assert-CachePath $tag
    if ((Get-Content -LiteralPath $tag -TotalCount 1) -cne 'Signature: 8a477f597d28d172789f06886806bc55') {
        throw '无法确认 Cargo 缓存标记。'
    }
    $top = git -C $root rev-parse --show-toplevel
    if ($LASTEXITCODE -ne 0 -or [IO.Path]::GetFullPath($top) -ne $root) { throw '项目根目录不匹配。' }
    $tracked = git -C $root --icase-pathspecs ls-files -- target/debug/incremental target/debug/build
    if ($LASTEXITCODE -ne 0 -or $tracked) { throw '无法排除受 Git 跟踪的文件。' }

    # Only Cargo's generated layout is eligible. A new format should fail closed.
    foreach ($dir in $dirs) {
        $relative = $dir.Substring($debugDir.Length + 1)
        if ($relative -match '^incremental(\\[\w-]+-[a-z0-9]+(\\s-[a-z0-9-]+)?)?$') { continue }
        if ($relative -match '^build(\\[a-z0-9_.-]+(\\[0-9a-f]{16}(\\(fingerprint|out|run))?)?)?$') { continue }
        throw "发现非预期目录，保留两处缓存：$relative"
    }
    foreach ($file in $files) {
        $relative = $file.Substring($debugDir.Length + 1)
        if ($relative -match '^incremental\\[\w-]+-[a-z0-9]+\\s-[a-z0-9-]+(\.lock|\\((dep-graph|query-cache|work-products)\.bin|metadata\.rmeta|[\w.-]+\.(o|bc)))$') { continue }
        if ($relative -match '^build\\[a-z0-9_.-]+\\[0-9a-f]{16}\\(.+)$') {
            $artifact = $Matches[1]
            if ($artifact -match '^run\\(root-output|stdout|stderr|invoked\.timestamp)$') { continue }
            if ($artifact -match '^fingerprint\\(invoked\.timestamp|(dep-|output-)?(run-|test-)?(lib|bin|build|example|integration|bench)-[\w-]+(\.json)?)$') { continue }
            if ($artifact -match '^out\\(pending_changesets\.txt|[\w.-]+\.(a|bc|d|dll|exe|exp|expr|h|lib|o|obj|pdb|rc|res|rlib|rmeta|rs|z))$') { continue }
        }
        throw "发现非预期文件，保留两处缓存：$relative"
    }
    foreach ($path in $root, $target, $debugDir) { Assert-CachePath $path }
    foreach ($folder in $folders) {
        Assert-CachePath $folder
        if ((Resolve-Path -LiteralPath $folder).ProviderPath -ne $folder -or
            (Get-ChildItem -LiteralPath $folder -Recurse -Force -Attributes ReparsePoint,Hidden,System,ReadOnly | Select-Object -First 1)) {
            throw '目录发生变化或存在受保护的文件。'
        }
    }

    # Remove only the enumerated files. A newly arrived file blocks its parent's removal.
    Write-Host "$summary，开始清理两处调试缓存。"
    foreach ($file in $files) { [IO.File]::Delete($file) }
    foreach ($dir in $dirs) { [IO.Directory]::Delete($dir, $false) }
    Write-Host 'Arke 调试缓存清理完成。'
} catch {
    Write-Warning ("Arke 调试缓存维护未完成。{0}" -f $_.Exception.Message)
} finally {
    foreach ($stream in $locks) { $stream.Dispose() }
}
