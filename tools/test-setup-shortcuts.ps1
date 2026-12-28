# Compile the actual Inno link checks and [Icons] entries with every location
# redirected to a new test directory. No registry, installed files or elevation.
[CmdletBinding()]
param([string]$Iscc = 'iscc.exe')
$ErrorActionPreference = 'Stop'
$source = [IO.File]::ReadAllText((Resolve-Path -LiteralPath "$PSScriptRoot\..\installer\arke.iss").ProviderPath)
function Section([string]$First, [string]$Next) {
    $start = $source.IndexOf($First, [StringComparison]::Ordinal)
    $end = $source.IndexOf($Next, [StringComparison]::Ordinal)
    if ($start -lt 0 -or $end -le $start) { throw "Cannot locate $First" }
    $source.Substring($start, $end - $start)
}
$icons = Section '[Icons]' '[Registry]'
$attrs = Section 'function FileAttributes(' 'function OpenExisting('
$normal = Section 'function NormalPath(' 'function ProtectedInstall'
$links = Section 'function DefaultProgramLink(' 'function OwnValueOrMissing('
$icons = $icons.Replace('{autodesktop}', '{src}\desktop').Replace('{autoprograms}', '{src}\programs')
$links = $links.Replace('{commondesktop}', '{src}\desktop').Replace('{commonprograms}', '{src}\programs')
$links = $links.Replace('IsAdminInstallMode', 'True')
$probe = @'
[Setup]
AppName=Limen isolated shortcut test
AppVersion=1
PrivilegesRequired=lowest
CreateAppDir=no
Uninstallable=no
UsePreviousLanguage=no
DisableProgramGroupPage=yes
OutputBaseFilename=shortcuts
Compression=none
[Tasks]
Name: "desktopicon"; Description: "Test"; Flags: unchecked
@ICONS@
Name: "{src}\desktop\Arke"; Filename: "{src}\app\arke.exe"; AppUserModelID: "LingRan1715.Arke"; Check: Seed
Name: "{src}\programs\Arke"; Filename: "{src}\app\arke.exe"; AppUserModelID: "LingRan1715.Arke"; Check: Seed
Name: "{src}\programs\Limen"; Filename: "{src}\app\limen.exe"; AppUserModelID: "LingRan1715.Limen"; Check: Seed
Name: "{src}\other\Arke"; Filename: "{src}\app\arke.exe"; AppUserModelID: "OtherPublisher.Arke"; Check: Seed
[Code]
var
  LegacyExe, Exe, DesktopHash, ProgramsHash, Scenario: String;
  ReadyToRun, Upgrading, LegacyUpgrade: Boolean;

function Seed: Boolean;
begin
  Result := Scenario = 'seed';
end;

function IsFirstInstall: Boolean;
begin
  Result := not Upgrading;
end;

function RegisteredDir(Dir: String): Boolean;
begin
  Result := (Scenario <> 'foreign') and (Dir = ExpandConstant('{src}\app'));
end;

@ATTRS@
@NORMAL@
@LINKS@

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  Scenario := ExpandConstant('{param:CASE|unknown}');
  Upgrading := Scenario <> 'first';
  LegacyExe := ExpandConstant('{src}\app\arke.exe');
  Exe := ExpandConstant('{src}\app\limen.exe');
  PlanShortcutUpgrade;
  if Scenario = 'changed' then
    SaveStringToFile(ExpandConstant('{src}\desktop\Arke.lnk'), 'x', True);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then Exit;
  ReadyToRun := Scenario <> 'failure';
  FinishShortcutUpgrade(ExpandConstant('{src}\desktop'), DesktopHash);
  FinishShortcutUpgrade(ExpandConstant('{src}\programs'), ProgramsHash);
  SaveStringToFile(ExpandConstant('{src}\report.txt'),
    AnsiString(Scenario + '/' + IntToStr(Length(DesktopHash)) + '/' + IntToStr(Length(ProgramsHash))), False);
end;
'@
$probe = $probe.Replace('@ICONS@', $icons).Replace('@ATTRS@', $attrs).Replace('@NORMAL@', $normal)
$probe = $probe.Replace('@LINKS@', $links).Replace('{app}', '{src}\app')
if ($probe -match '(?i)\{(common|auto|user|app\})|\[(Registry|Run|Files|UninstallDelete)\]|(?:Exec|RegWrite)\(') {
    throw 'The link probe must not touch actual setup locations'
}
$parent = (Resolve-Path -LiteralPath "$PSScriptRoot\..\target").ProviderPath
$id = [guid]::NewGuid().ToString('N')
$lab = Join-Path $parent "links-check-$id"
$null = New-Item -ItemType Directory -Path $lab
try {
    foreach ($child in 'app','desktop','programs','other') {
        $null = New-Item -ItemType Directory -Path (Join-Path $lab $child)
    }
    foreach ($program in 'arke','limen','limen-recovery') {
        [IO.File]::WriteAllText("$lab\app\$program.exe", "inert fixture $program")
    }
    $file = Join-Path $lab 'shortcuts.iss'
    [IO.File]::WriteAllText($file, $probe, [Text.UTF8Encoding]::new($true))
    & $Iscc /Q "/O$lab" $file
    if ($LASTEXITCODE) { throw 'Compilation of shortcut test failed' }
    $old = "$lab\desktop\Arke.lnk"
    $new = "$lab\desktop\Limen.lnk"
    $menu = "$lab\programs\Arke.lnk"
    $current = "$lab\programs\Limen.lnk"
    $helper = "$lab\desktop\Start Limen VM.lnk"
    function Probe([string]$Case, [string]$Expected, [string]$Task = '/TASKS=""') {
        $proc = Start-Process -FilePath "$lab\shortcuts.exe" -WindowStyle Hidden -PassThru -Wait -ArgumentList @(
            '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/CASE=$Case",$Task,"/LOG=""$lab\setup.log"""
        )
        $report = [IO.File]::ReadAllText("$lab\report.txt")
        if ($proc.ExitCode -ne 0 -or $report -ne "$Case/$Expected") {
            throw "Unexpected link plan for $Case ($report) code $($proc.ExitCode)"
        }
    }
    function Expect-Link([string]$Path, [string]$Expected) {
        $actual = if ([IO.File]::Exists($Path)) { (Get-FileHash -LiteralPath $Path).Hash } else { 'missing' }
        if ($actual -ne $Expected) { throw "Unexpected contents of $Path" }
    }
    Probe seed '0/0'
    $oldData = [IO.File]::ReadAllBytes($old)
    $menuData = [IO.File]::ReadAllBytes($menu)
    $oldHash = (Get-FileHash -LiteralPath $old).Hash
    $menuHash = (Get-FileHash -LiteralPath $menu).Hash
    $currentHash = (Get-FileHash -LiteralPath $current).Hash
    [IO.File]::WriteAllBytes($helper, $oldData)
    Probe foreign '0/0'
    Expect-Link $old $oldHash
    Expect-Link $menu $menuHash
    Expect-Link $new missing
    Probe failure '64/64'
    Expect-Link $old $oldHash
    Expect-Link $menu $menuHash
    Expect-Link $current $currentHash
    if (![IO.File]::Exists($new)) { throw 'Migration did not prepare a replacement' }
    $newHash = (Get-FileHash -LiteralPath $new).Hash
    Probe success '64/64'
    Expect-Link $old missing
    Expect-Link $menu missing
    Expect-Link $new $newHash
    Expect-Link $current $currentHash
    Probe repeat '0/0'
    Expect-Link $new $newHash
    Expect-Link $current $currentHash
    [IO.File]::WriteAllBytes($old, $oldData)
    Probe changed '64/0'
    if ([IO.File]::ReadAllBytes($old).Length -ne $oldData.Length + 1) { throw 'Replaced link removed' }
    [IO.File]::WriteAllBytes($old, $oldData)
    [IO.File]::WriteAllText($new, 'different destination')
    $conflict = (Get-FileHash -LiteralPath $new).Hash
    Probe conflict '64/0'
    Expect-Link $new $conflict
    Expect-Link $old $oldHash
    Remove-Item -LiteralPath $new
    $shell = New-Object -ComObject WScript.Shell
    foreach ($attribute in 'Arguments','IconLocation','TargetPath','Description','WorkingDirectory','WindowStyle','Hotkey','Publisher','Elevated') {
        [IO.File]::WriteAllBytes($old, $oldData)
        if ($attribute -eq 'Publisher') {
            [IO.File]::WriteAllBytes($old, [IO.File]::ReadAllBytes("$lab\other\Arke.lnk"))
        } elseif ($attribute -eq 'Elevated') {
            $custom = [IO.File]::ReadAllBytes($old)
            $custom[22] = $custom[22] -bor 32
            [IO.File]::WriteAllBytes($old, $custom)
        } else {
            $link = $shell.CreateShortcut($old)
            $link.$attribute = switch ($attribute) {
                Arguments { '--custom' }
                IconLocation { "$lab\app\limen.exe,0" }
                TargetPath { "$lab\app\limen.exe" }
                Description { 'custom' }
                WorkingDirectory { $lab }
                WindowStyle { 3 }
                Hotkey { 'CTRL+ALT+F10' }
            }
            $link.Save()
        }
        $hash = (Get-FileHash -LiteralPath $old).Hash
        if ($hash -eq $oldHash) { throw "Fixture did not change for $attribute" }
        Probe $attribute '0/0'
        Expect-Link $old $hash
        Expect-Link $new missing
    }
    Remove-Item -LiteralPath $old, $current
    [IO.File]::WriteAllBytes($menu, $menuData)
    Probe menuOnly '0/64'
    Expect-Link $new missing
    Expect-Link $menu missing
    if (![IO.File]::Exists($current)) { throw 'Migration did not replace the old menu link' }
    Remove-Item -LiteralPath $current
    Probe deleted '0/0' '/TASKS=desktopicon'
    Expect-Link $new missing
    Expect-Link $current missing
    Probe first '0/0'
    Expect-Link $new missing
    if (![IO.File]::Exists($current)) { throw 'Missing first-install menu shortcut' }
    Probe first '0/0' '/TASKS=desktopicon'
    if (![IO.File]::Exists($new)) { throw 'Missing requested desktop link' }
    Expect-Link $helper $oldHash
    'Isolated shortcut setup passed, including custom links, collision, retry, deletion and first installation.'
} finally {
    $resolved = (Resolve-Path -LiteralPath $lab).ProviderPath
    if ($resolved -eq (Join-Path $parent "links-check-$id") -and
        !((Get-Item -LiteralPath $lab).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        !(Get-ChildItem -LiteralPath $lab -Force -Recurse -Attributes ReparsePoint)) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
