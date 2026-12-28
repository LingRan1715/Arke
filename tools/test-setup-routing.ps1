# Run Setup's routing code with simulated installation records. No [Run],
# [Registry], installed files, real dialogs or elevation in this test installer.
[CmdletBinding()]
param([string]$Exe = "$PSScriptRoot\..\target\debug\arke.exe")
$ErrorActionPreference = 'Stop'
$source = Get-Content -LiteralPath "$PSScriptRoot\..\installer\arke.iss" -Raw -Encoding UTF8
$binary = (Resolve-Path -LiteralPath $Exe).ProviderPath
$id = [guid]::NewGuid().ToString('N')
$parent = (Resolve-Path -LiteralPath "$PSScriptRoot\..\target").ProviderPath
$folder = Join-Path $parent "setup-check-$id"
New-Item -ItemType Directory -Path $folder | Out-Null
try {
    $begin = $source.IndexOf('function MachineInstalled:')
    $end = $source.IndexOf('#include "setup-version.iss"')
    if ($begin -lt 0 -or $end -le $begin) { throw 'Setup routing functions missing' }
    $routing = $source.Substring($begin, $end - $begin)
    $routing = $routing.Replace('RegKeyExists(', 'TestKey(').Replace('RegQueryStringValue(', 'TestValue(')
    $routing = $routing.Replace('ExecAsOriginalUser(', 'TestOriginal(').Replace('ShellTestOriginal(', 'TestShell(')
    $routing = $routing.Replace('TaskDialogMsgBox(', 'TestDialog(').Replace('MsgBox(', 'TestError(')
    $routing = $routing.Replace('InitializeSetup:', 'StartAllowed:').Replace('not IsAdminInstallMode', 'False')
    $first = $source.IndexOf('function RemovalAllowed:')
    $last = $source.IndexOf('procedure CurUninstallStepChanged(')
    if ($first -lt 0 -or $last -le $first) { throw 'Uninstall guard missing' }
    $removal = $source.Substring($first, $last - $first)
    $removal = $removal.Replace('InitializeUninstall:', 'CanRemove:').Replace('{app}', '{src}')
    $removal = $removal.Replace('ProtectedInstall', 'Trusted').Replace('NormalPath(Tool)', 'HasHelper')
    $removal = $removal.Replace('Exec(Tool,', 'TestRemoval(Tool,').Replace('UninstallSilent', 'SilentRemoval').Replace('MsgBox(', 'TestError(')
    $removal = $removal.Replace("HasParam('/FROMAPP')", 'FromApplication')
    if ($removal -match '\b(?:Exec|ShellExec|ExecAsOriginalUser|MsgBox)\(') { throw 'Unstubbed operation in removal test' }
    $messages = ($source -split '\[CustomMessages\]')[1].Split('[Tasks]')[0]
    $messages = ($messages -split '\r?\n' | Where-Object { $_ -like 'en.*' }) -join [Environment]::NewLine
    $script = @'
[Setup]
AppName=Arke routing test
AppVersion=1
PrivilegesRequired=lowest
CreateAppDir=no
Uninstallable=no
UsePreviousLanguage=no
Compression=none
OutputBaseFilename=probe
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
[CustomMessages]
@MESSAGES@
[Files]
Source: "@BINARY@"; DestName: "arke-setup-check.exe"; Flags: dontcopy
[Code]
const
  UninstallKey = 'Test';
var
  Personal, Original, Machine, ErrorShown, OriginalFailed, Upgrading: Boolean;
  CheckExe, Notice, Opened: String;
  Button: Integer;
  Trusted, HasHelper, CanLaunch, SilentRemoval, FromApplication: Boolean;
  CheckResult, Checks: Integer;

function TestKey(Root: Integer; Key: String): Boolean;
begin
  if Root = HKLM64 then Result := Machine else Result := Personal;
end;
function TestValue(Root: Integer; Key, Name: String; var Value: String): Boolean;
begin
  Result := Machine and (Root = HKLM64);
  if Name = 'Publisher' then Value := 'LingRan1715' else Value := 'D:\Apps\Arke\';
end;
function TestOriginal(FileName, Params, Dir: String; Show: Integer; Wait: TExecWait; var Code: Integer): Boolean;
begin
  Result := not OriginalFailed;
  if Original then Code := 0 else Code := 1;
end;
function TestDialog(Title, Body: String; Typ: TMsgBoxType; Buttons: Cardinal; Labels: TArrayOfString; Shield: Integer): Integer;
begin
  Notice := Body;
  Result := Button;
end;
procedure TestError(Message: String; Typ: TMsgBoxType; Buttons: Integer);
begin
  ErrorShown := True;
end;
procedure TestShell(Verb, Target, Params, Dir: String; Show: Integer; Wait: TExecWait; var Code: Integer);
begin
  Opened := Target;
end;
function TestRemoval(FileName, Params, Dir: String; Show: Integer; Wait: TExecWait; var Code: Integer): Boolean;
begin
  Checks := Checks + 1;
  Code := CheckResult;
  Result := CanLaunch and (CompareText(FileName, AddBackslash(Dir) + 'limen-recovery.exe') = 0)
            and (Params = '--check-removal') and (Show = SW_HIDE) and (Wait = ewWaitUntilTerminated);
end;
@ROUTING@
@REMOVAL@
procedure Expect(Condition: Boolean; LabelText: String);
begin
  if not Condition then RaiseException(LabelText);
end;
function InitializeSetup: Boolean;
var
  Report, TestDir: String;
begin
  Result := False;
  Report := ExpandConstant('{src}\result.txt');
  try
    Expect(StartAllowed and (Notice = ''), 'clean install');
    TestDir := ExpandConstant('{commonpf64}\Arke-@ID@');
    Expect(CheckDirectory(TestDir, False) = '', 'bundled directory check');
    Expect(not DirExists(TestDir), 'preview must not create files');
    Expect(CheckDirectory(ExpandConstant('{tmp}'), False) <> '', 'unsafe directory');
    Expect(IsFirstInstall and not ShouldSkipPage(wpSelectDir) and ShouldSkipPage(wpSelectTasks), 'one installation page');
    Machine := True;
    Upgrading := MachineInstalled;
    Expect(not IsFirstInstall and not ShouldSkipPage(wpSelectDir) and ShouldSkipPage(wpSelectTasks), 'one upgrade page');
    Expect(StartAllowed and (Notice = ''), 'machine-only update');
    Expect(RegisteredDir('D:\Apps\Arke'), 'reuse custom location');
    Expect(CheckDirectory('C:\Other', False) = CustomMessage('WrongDir'), 'reject redirect');
    Personal := True;
    Button := IDCANCEL;
    Expect(not StartAllowed and (Pos(CustomMessage('BothScopes'), Notice) > 0)
      and (Opened = ''), 'conflict and defer');
    Machine := False;
    Button := IDYES;
    Expect(not StartAllowed and (Notice = CustomMessage('PriorUser'))
      and (Opened = 'ms-settings:appsfeatures'), 'per-user migration');
    Personal := False;
    Original := True;
    Button := IDNO;
    Expect(not StartAllowed and (Pos('https://github.com/', Opened) = 1), 'original account');
    OriginalFailed := True;
    Expect(not StartAllowed and ErrorShown, 'failed scope check');
    ErrorShown := False;
    Expect(not CanRemove and ErrorShown and (Checks = 0), 'untrusted uninstall directory');
    Trusted := True;
    Expect(not CanRemove and (Checks = 0), 'missing recovery helper');
    HasHelper := True;
    Expect(not CanRemove and (Checks = 1), 'failed account check launch');
    CanLaunch := True;
    CheckResult := 1;
    ErrorShown := False;
    SilentRemoval := True;
    Expect(not CanRemove and not ErrorShown and (Checks = 2), 'silent uninstall with dependencies');
    FromApplication := True;
    Expect(not CanRemove and ErrorShown and (Checks = 3), 'show a reason when started by a user');
    CheckResult := 0;
    Expect(CanRemove and (Checks = 4), 'account check complete');
    SaveStringToFile(Report, 'ok', False);
  except
    SaveStringToFile(Report, GetExceptionMessage, False);
  end;
end;
'@
    $script = $script.Replace('@MESSAGES@', $messages).Replace('@ROUTING@', $routing)
    $script = $script.Replace('@REMOVAL@', $removal)
    $script = $script.Replace('@BINARY@', $binary).Replace('@ID@', $id)
    $file = Join-Path $folder 'probe.iss'
    Set-Content -LiteralPath $file -Value $script -Encoding UTF8
    & iscc.exe /Q "/O$folder" $file
    if ($LASTEXITCODE) { throw 'Could not compile Setup probe' }
    $proc = Start-Process -FilePath (Join-Path $folder 'probe.exe') -WindowStyle Hidden -PassThru -Wait -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/LAUNCH'
    $result = Get-Content -LiteralPath (Join-Path $folder 'result.txt') -Raw
    if ($result -ne 'ok') { throw "Setup probe failed at $result" }
    'Setup routing passed, including read-only path, silent migration and simulated uninstall dependencies.'
} finally {
    $resolved = (Resolve-Path -LiteralPath $folder).ProviderPath
    if ($resolved -eq (Join-Path $parent "setup-check-$id")) {
        Remove-Item -LiteralPath $resolved -Force -Recurse
    }
}
