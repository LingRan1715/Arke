# Build a non-elevating fixture for setup pages, the upgrade dialog and --quit.
# Run only inside the isolated VM. No [Files], registry, links or app invocation.
# /VERYSILENT /SUPPRESSMSGBOXES runs the checks. /INTERACTIVE=1 uses the real
# localized prompt, recording the decision beside this fixture for the VM driver.
# /SILENT /PROGRESS=1 displays the same progress page with simulated stages.
# /SCENE=first, newer or unknown shows a non-installing manual preview.
# The presentation code is shared. No preview switch goes into a product build.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateSet('dynamic', 'light', 'dark')][string]$Appearance = 'dynamic',
    [string]$Iscc = (Get-Command ISCC.exe).Source
)
$ErrorActionPreference = 'Stop'
$source = Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\installer\arke.iss') -Raw -Encoding utf8
$start = $source.IndexOf('function IsFree(', [StringComparison]::Ordinal)
$end = $source.IndexOf('{ This is a local integrity record', [StringComparison]::Ordinal)
if ($start -lt 0 -or $end -le $start) { throw 'Cannot locate the installation checks' }
$gate = $source.Substring($start, $end - $start)
# Only substitute the OS and UI boundary. Use the real release loop and original-user parameters.
$gate = $gate.Replace('FileExists(', 'FixtureExists(').Replace('WizardSilent', 'SilentMode')
$gate = $gate.Replace('ExecAsOriginalUser(', 'QuitFixture(').Replace('Sleep(100)', 'Tick')
$gate = $gate.Replace('TaskDialogMsgBox(', 'SelectAction(')
$gate = $gate.Replace('PostMessage(WizardForm.Handle, $0010, 0, 0)', 'RequestClose')
# The inert preview hosts the directory page on wpReady. Escape should still dismiss it.
$gate = $gate.Replace('CancelledUpgrade or (CurPageID = wpSelectDir)',
    'CancelledUpgrade or (CurPageID = wpSelectDir) or ((CurPageID = wpReady) and (ExpandConstant(''{param:SCENE|}'') <> ''''))')
if ($gate -match '\b(Exec|ShellExec|ExecAsOriginalUser|ShellExecAsOriginalUser|DeleteFile|RenameFile)\s*\(') {
    throw 'Unexpected external action in fixture'
}
# Exercise the real first page with an in-memory installation record. In silent
# tests no control can receive focus, so record the intended target instead.
function Get-SetupFragment([string]$First, [string]$After) {
    $from = $source.IndexOf($First, [StringComparison]::Ordinal)
    $to = $source.IndexOf($After, [StringComparison]::Ordinal)
    if ($from -lt 0 -or $to -le $from) { throw "Cannot locate $First" }
    $source.Substring($from, $to - $from)
}
$selection = Get-SetupFragment 'function IsFirstInstall:' 'function RegisteredDir('
$next = Get-SetupFragment 'function CheckInstalledVersion(' 'function FileAttributes('
$click = Get-SetupFragment 'function NextButtonClick(' 'function PrepareToInstall('
$click = $click.Replace('MsgBox(Problem,', 'RememberProblem(Problem,').Replace('function NextButtonClick(', 'function CheckNext(')
$click = $click.Replace(' or WizardSilent then', ' then')
$next = $next.Replace('RegQueryStringValue(', 'ReadVersion(')
$entry = Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\installer\setup-page.iss') -Raw -Encoding utf8
$entry = $entry.Replace('WizardForm.ActiveControl := Button','FocusInstall := True')
$entry = $entry.Replace('WizardForm.ActiveControl := Decline','FocusInstall := False')
$pages = ($selection,$next,$entry,$click) -join [Environment]::NewLine
if ($pages -match '(?im)^\s*\[|\b(Exec|ShellExec|ExecAsOriginalUser|ShellExecAsOriginalUser|DeleteFile|RenameFile|Reg\w+)\s*\(') {
    throw 'Unexpected external action in setup page'
}
$messages = [regex]::Matches($source,'(?m)^zhcn\.(?!WindowsVersionNotSupported)\w+=.*$')
$windowKeys = 'SetupTagline FirstVersion SameVersion NewerVersion UnknownVersion InstallNow UpgradeNow RepairNow InstallLocation InstallDone SetupCaption LocationSeparator ChangeLocation FolderTitle DefaultLocation DesktopChoice UpgradeFrom RunningTitle ExitNotice QuitAndInstall CancelSetup RepairingLimen UpdatingLimen InstallingLimen StageWait StageFiles StageCheck StageReplace StageFinish UpgradeDone RepairDone InstalledVersion UpdatedVersion RepairedVersion OpenAfter UnsafePath' -split ' '
foreach ($language in 'en','zhcn','zhtw','ja','de','es','ptbr','ru','fr','ko','th','vi','it','pl','uk','sk','cs') {
    foreach ($key in $windowKeys) {
        $rows = [regex]::Matches($source, "(?m)^$language\.$key=(.+)$")
        if ($rows.Count -ne 1) {throw "Missing or duplicate $language.$key"}
        $text = $rows[0].Groups[1].Value.Trim()
        if (!$text -or ($key -match 'Version$' -and $key -ne 'UnknownVersion' -and !$text.Contains('%1')) -or
            ($key -in 'UpgradeFrom','NewerVersion' -and (!$text.Contains('%1') -or !$text.Contains('%2')))) {
            throw "Missing version or empty text in $language.$key"
        }
    }
}
$script = @'
#define AppVersion "@@version@@"
[Setup]
WizardStyle=modern @@appearance@@
WizardSizePercent=100
WizardSmallImageFile=@@assets@@
WizardSmallImageFileDynamicDark=@@assets@@
WizardImageAlphaFormat=defined
WizardImageStretch=no
WizardImageBackColor=$f4efec
WizardImageBackColorDynamicDark=$2f2824
AppName=Limen Test
AppVersion=1
PrivilegesRequired=lowest
DefaultDirName={tmp}\LimenTest
CreateAppDir=no
Uninstallable=no
UsePreviousLanguage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
DisableFinishedPage=yes
CloseApplications=no
RestartApplications=no
OutputBaseFilename=running-test
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
[CustomMessages]
@@messages@@
[Code]
var
  Upgrading, QuitApproved, QuitRequested, CancelledUpgrade: Boolean;
  Interactive, SilentMode, ProtectedInstall, Launch, Present, Regular, Spawn,
    ReleaseOnChoice, InvalidOnChoice, CloseQueued: Boolean;
  Choice, Prompts, Requests, ExitStatus, Ticks, FreeAt, Checked: Integer;
  DesktopChoice: TNewCheckBox;

#include "@@progress@@"
#include "@@comparison@@"

const UninstallKey='mock';
var
  MockInstalled, ReportProblem, DirChecks, FocusInstall, MockBusy: Boolean;
  MockVersion: String;
function NeedsExitChoice(Dir, Previous: String): Boolean;
begin
  Result := MockBusy;
end;
function MachineInstalled: Boolean;
begin
  Result := MockInstalled;
end;
function ReadVersion(Root: Integer; Path, Name: String; var Value: String): Boolean;
begin
  Result := MockInstalled and (Path = UninstallKey) and (Name = 'DisplayVersion');
  Value := MockVersion;
end;
function CheckDirectory(Dir: String; CreateNew: Boolean): String;
begin
  DirChecks := True;
  Result := '';
end;
procedure RememberProblem(Body: String; Kind: TMsgBoxType; Buttons: Integer);
begin
  ReportProblem := True;
end;

@@pages@@

procedure Expect(Condition: Boolean; Reason: String);
begin
  if not Condition then RaiseException('Page case ' + MockVersion + ' ' + Reason);
end;
procedure InspectEntry(Version: String; MessageName: String; CanInstall: Boolean);
var
  Fresh: Boolean;
begin
  MockVersion := Version;
  Fresh := Version = '';
  MockInstalled := not Fresh;
  DirChecks := False;
  ReportProblem := False;
  FocusInstall := False;
  ShowSetupPage;
  Expect((not ShouldSkipPage(wpSelectDir)) and ShouldSkipPage(wpSelectTasks), 'page count');
  Expect(IsFirstInstall = Fresh, 'initial install');
  Expect(ChangeLocation.Visible = Fresh, 'browse');
  Expect(SetupSurface.Visible and not WizardForm.Bevel.Visible, 'single surface');
  Expect(DesktopChoice.Visible = Fresh, 'desktop option');
  Expect(WizardForm.NextButton.Caption = CustomMessage(MessageName), 'action title');
  Expect(WizardForm.NextButton.Enabled = CanInstall, 'action state');
  Expect(FocusInstall = CanInstall, 'action focus');
  Expect(SetupVersion.Caption <> '', 'missing explanation');
  Expect(WizardForm.NextButton.Top + WizardForm.NextButton.Height <= SetupPath.Top, 'location under button');
  Expect(WizardForm.NextButton.Left > 0, 'position');
  Expect(SetupVersion.Top + SetupVersion.Height < WizardForm.NextButton.Top, 'status must fit');
  Expect(SetupPath.Left >= Px(20), 'path padding');
  if Fresh then
  begin
    Expect(ChangeLocation.Left + ChangeLocation.Width < DesktopChoice.Left, 'separate choices');
    DesktopChoice.Checked := True;
    Expect(CheckNext(wpSelectDir) and WizardIsTaskSelected('desktopicon'), 'checked desktop');
    DesktopChoice.Checked := False;
    Expect(CheckNext(wpSelectDir) and not WizardIsTaskSelected('desktopicon'), 'unchecked desktop');
  end;
  Expect(CheckNext(wpSelectDir) = CanInstall, 'advance gate');
  Expect(DirChecks = CanInstall, 'check directory only after version gate');
  Expect(ReportProblem <> CanInstall, 'reason for refusal');
  RestoreSetupPage;
  Expect(WizardForm.NextButton.Parent = WizardForm, 'restore navigation');
end;
procedure CheckEntries;
begin
  InspectEntry('', 'InstallNow', True);
  InspectEntry('2.0.3-beta.1', 'UpgradeNow', True);
  MockBusy := True;
  ShowSetupPage;
  Expect(not CheckNext(wpSelectDir), 'wait for explicit consent');
  Expect((ApprovedDirectory = '') and (AwaitingExit <> ''), 'no automatic exit');
  Expect(WizardForm.CancelButton.Visible and (WizardForm.CancelButton.Left > 0), 'inline decline');
  Expect(WizardForm.NextButton.Caption = CustomMessage('QuitAndInstall'), 'inline accept');
  Expect(CheckNext(wpSelectDir) and (ApprovedDirectory = WizardDirValue), 'bound to chosen directory');
  MockBusy := False;
  RestoreSetupPage;
  InspectEntry('{#AppVersion}', 'RepairNow', True);
  InspectEntry('9999.0.0-beta.10', 'InstallNow', False);
  InspectEntry('9999.0.0', 'InstallNow', False);
  InspectEntry('invalid', 'InstallNow', False);
  Expect(ApprovedDirectory = '', 'stale consent cleared');
  ShowProgress(CustomMessage('StageCheck'));
  CurInstallProgressChanged(500000000, 1000000000);
  Expect(ProgressFill.Width = ProgressTrack.Width div 2, 'real scaled progress');
  CurInstallProgressChanged(100, 100);
  Expect(ProgressFill.Width = ProgressTrack.Width, 'full progress');
  RestoreSetupPage;
end;

procedure InitializeWizard;
begin
  WizardForm.ClientWidth := Px(498);
  WizardForm.ClientHeight := Px(356);
end;

function NextButtonClick(PageID: Integer): Boolean;
begin
  Result := (PageID < wpReady) or (ExpandConstant('{param:SCENE|}') = '');
end;

procedure CurPageChanged(PageID: Integer);
var
  Scene: String;
begin
  Scene := ExpandConstant('{param:SCENE|}');
  Upgrading := True;
  if (PageID = wpReady) and (Scene <> '') then
  begin
    MockInstalled := Scene <> 'first';
    if Scene = 'newer' then MockVersion := '9999.0.0'
    else if Scene = 'unknown' then MockVersion := 'invalid'
    else if Scene = 'first' then MockVersion := ''
    else RaiseException('Unexpected preview');
    WizardForm.DirEdit.Text := ExpandConstant('{commonpf64}\Limen');
    ShowSetupPage;
    if not WizardForm.Visible then WizardForm.Show;
  end
  else if PageID = wpInstalling then ShowProgress(CustomMessage('StageFiles'))
  else RestoreSetupPage;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if (Step = ssInstall) and (ExpandConstant('{param:PROGRESS|0}') = '1') then
  begin
    CurInstallProgressChanged(1, 2);
    InstallStage(CustomMessage('StageCheck'));
    WizardForm.Update;
    Sleep(3500);
  end;
end;

function FixtureExists(Path: String): Boolean;
begin
  Result := Present;
end;

function Released(Path: String): Boolean;
begin
  Result := Ticks >= FreeAt;
end;

function NormalPath(Path: String): Boolean;
begin
  Result := Regular;
end;

function HasParam(Name: String): Boolean;
begin
  Result := (Name = '/LAUNCH') and Launch;
end;

procedure Tick;
begin
  Ticks := Ticks + 1;
end;

procedure RequestClose;
begin
  CloseQueued := True;
  if Interactive then
    PostMessage(WizardForm.Handle, $0010, 0, 0);
end;

function SelectAction(Title, Body: String; Kind: TMsgBoxType; Buttons: Cardinal;
  Labels: TArrayOfString; Shield: Integer): Integer;
begin
  Prompts := Prompts + 1;
  if (Buttons <> MB_OKCANCEL) or (GetArrayLength(Labels) <> 2) then
    RaiseException('Need an explicit quit or cancel choice');
  if ReleaseOnChoice then
    FreeAt := 0;
  if InvalidOnChoice then
    Regular := False;
  if Interactive then
    Result := TaskDialogMsgBox(Title, Body, Kind, Buttons, Labels, Shield)
  else
    Result := Choice;
end;

function QuitFixture(Path, Args, Dir: String; Show: Integer; Wait: TExecWait; var Code: Integer): Boolean;
begin
  if ((Path <> 'installed') and (Path <> 'kept')) or (Args <> '--quit') or
     (Dir <> ExpandConstant('{app}')) or (Show <> SW_HIDE) or (Wait <> ewWaitUntilTerminated) then
    RaiseException('Bad program, arguments or launch options');
  Requests := Requests + 1;
  Code := ExitStatus;
  Result := Spawn;
end;

@@gate@@
procedure Reset;
begin
  SilentMode := False; Launch := False; Regular := True; ProtectedInstall := True;
  Present := True; Spawn := True; ExitStatus := 0; Ticks := 0; FreeAt := 3;
  ReleaseOnChoice := False; InvalidOnChoice := False; Choice := IDOK;
  QuitApproved := False; QuitRequested := False; CancelledUpgrade := False;
  CloseQueued := False; Prompts := 0; Requests := 0;
end;

procedure Check(Name: String; Expected: Boolean; Choices, Calls: Integer);
var
  Actual, Cancel, Confirm: Boolean;
begin
  Actual := ReleasedForUpgrade('installed');
  Cancel := False; Confirm := True;
  CancelButtonClick(wpPreparing, Cancel, Confirm);
  if (Actual <> Expected) or (Prompts <> Choices) or (Requests <> Calls) or
     (CloseQueued <> CancelledUpgrade) or (Cancel <> CloseQueued) or (Confirm = Cancel) or
     (QuitRequested <> ((Calls > 0) and Spawn and (ExitStatus = 0))) then
    RaiseException('Wrong outcome for ' + Name);
  Checked := Checked + 1;
end;

procedure CheckVersion(Previous, Candidate: String; Expected: Integer);
var
  Order: Integer;
  Valid: Boolean;
begin
  Order := 0;
  Valid := CompareLimenVersions(Previous, Candidate, Order);
  if (Valid <> (Expected <> 2)) or
     (Valid and (((Order < 0) <> (Expected < 0)) or ((Order > 0) <> (Expected > 0)))) then
    RaiseException('Wrong version order for ' + Previous + ' -> ' + Candidate);
end;

procedure CheckCases;
begin
  CheckVersion('2.0.3-beta.2', '2.0.4', -1);
  CheckVersion('2.0.4-beta.1', '2.0.4', -1);
  CheckVersion('2.0.4', '2.0.4', 0);
  CheckVersion('2.0.5-beta.1', '2.0.4', 1);
  CheckVersion('1.1.6', '2.0.3-beta.2', -1);
  CheckVersion('2.0.2', '2.0.3-beta.2', -1);
  CheckVersion('2.0.3-beta.1', '2.0.3-beta.2', -1);
  CheckVersion('2.0.3-beta.2', '2.0.3-beta.2', 0);
  CheckVersion('2.0.3-beta.10', '2.0.3-beta.2', 1);
  CheckVersion('2.0.3-beta.2', '2.0.3-beta.10', -1);
  CheckVersion('2.0.3-beta.10', '2.0.3', -1);
  CheckVersion('2.0.3', '2.0.3-beta.2', 1);
  CheckVersion('2.0.3', '2.0.3', 0);
  CheckVersion('2.0.4-beta.1', '2.0.3', 1);
  CheckVersion('2.10.1', '2.9.8', 1);
  { 2 denotes an invalid version. Never silently coerce it to an older one. }
  CheckVersion('', '2.0.3', 2);
  CheckVersion('2.0', '2.0.3', 2);
  CheckVersion('2.0.3.4', '2.0.3', 2);
  CheckVersion('2.0.3-beta.0', '2.0.3', 2);
  CheckVersion('2.0.3-beta.1x', '2.0.3', 2);
  CheckVersion('2.0.3', '2.0.3-rc.1', 2);

  Reset; Present := False; Check('missing', True, 0, 0);
  Reset; FreeAt := 0; Check('idle', True, 0, 0);
  Reset; Regular := False; Check('link', False, 0, 0);
  Reset; ProtectedInstall := False; Check('unknown', False, 0, 0);
  Reset; Choice := IDCANCEL; Check('cancel', False, 1, 0);
  if not CloseQueued then RaiseException('Cancel must exit');
  Reset; Choice := 0; Check('dialog failed', False, 1, 0);
  Reset; ReleaseOnChoice := True; Check('already exited', True, 1, 0);
  Reset; InvalidOnChoice := True; Check('changed path', False, 1, 0);
  Reset; Spawn := False; Check('launch failed', False, 1, 1);
  Reset; ExitStatus := 1; Check('refused', False, 1, 1);
  Reset; FreeAt := 99; Check('still writing', False, 1, 1);
  Reset; SilentMode := True; Check('silent alone', False, 0, 0);
  Reset; SilentMode := True; Launch := True; Check('updater', True, 0, 1);
  Reset; Check('manual quit', True, 1, 1);
  FreeAt := 6;
  if not ReleasedForUpgrade('kept') or (Prompts <> 1) or (Requests <> 2) then
    RaiseException('One consent per attempt');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Report: String;
begin
  Result := '';
  Interactive := ExpandConstant('{param:INTERACTIVE|0}') = '1';
  if Interactive then
  begin
    Reset;
    if ReleasedForUpgrade('installed') then
      Report := 'accepted'
    else begin
      Report := 'declined';
      Result := 'Cancelled';
    end;
    Report := Report + ' prompts=' + IntToStr(Prompts) + ' requests=' + IntToStr(Requests);
  end
  else begin
    CheckCases;
    CheckEntries;
    Report := IntToStr(Checked) + ' cases passed, one prompt for active and kept copies, version ordering passed, six pages passed';
  end;
  if not SaveStringToFile(ExpandConstant('{src}\running-report.txt'), AnsiString(Report), False) then
    RaiseException('Cannot record the outcome');
end;
'@
$strings = ($messages | ForEach-Object { $_.Value.Trim().Substring(5) }) -join [Environment]::NewLine
$script = $script.Replace('@@messages@@', $strings).Replace('@@gate@@', $gate).Replace('@@pages@@', $pages)
$script = $script.Replace('@@appearance@@', $Appearance)
$installerDir = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\installer')).ProviderPath
$images = (100,125,150,175,200 | ForEach-Object { Join-Path $installerDir "wizard-small-$_.bmp" }) -join ','
$progress = Join-Path $installerDir 'upgrade-progress.iss'
$script = $script.Replace('@@comparison@@', (Join-Path $installerDir 'setup-version.iss'))
$version = [regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\Cargo.toml')), '(?m)^version = "([\d.\w-]+)"').Groups[1].Value
if (!$version) {throw 'Missing version'}
$script = $script.Replace('@@assets@@', $images).Replace('@@progress@@', $progress).Replace('@@version@@', $version)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose an unused test directory' }
$lab = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$file = Join-Path $lab 'running-test.iss'
[IO.File]::WriteAllText($file, $script, [Text.UTF8Encoding]::new($true))
& $Iscc /Q "/O$lab" $file
if ($LASTEXITCODE) { throw 'Compilation of running test failed' }
