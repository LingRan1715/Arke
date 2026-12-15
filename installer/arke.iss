; Arke's installer (Inno Setup 6.7.4 or later; 6.6 brought dark mode).
;
;   iscc /DAppVersion=0.4.0 /DArch=x64 /DSourceExe=..\dist\arke-0.4.0.exe /O..\dist installer\arke.iss
;
; One machine-wide install in a protected 64-bit directory. Setup alone requests
; elevation. Ordinary launches, the user's preferences and logon shortcut stay
; with the interactive account. Keep the system COM registration for elevated
; clients such as Task Manager.
;
; The updater uses /VERYSILENT /SUPPRESSMSGBOXES /NORESTART. /LAUNCH reopens the
; user session, /BACKGROUND keeps it in the tray. Never auto-approve a prompt.
; Uninstalling runs `arke.exe --uninstall --quiet` first, which undoes what Arke changed itself
; (the search service, "Open folders in Arke", saved passwords, its data folders). Settings are
; kept or removed as asked; /KEEPSETTINGS or /REMOVESETTINGS answer for the in-app "Remove Arke".

; 6.7.0 to 6.7.3 pass RedirectionGuard on to the programs [Run] starts (see above).
#if Ver < EncodeVer(6,7,4)
  #error Inno Setup 6.7.4 or later is needed (6.7.0 to 6.7.3 pass RedirectionGuard on to Arke, #406)
#endif

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
; Previews only: /DWizardMode=light or dark; releases follow Windows (dynamic).
#ifndef WizardMode
  #define WizardMode "dynamic"
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to arke.exe>
#endif
#if Arch == "arm64"
  #define ArchSuffix "-arm64"
  #define ArchAllowed "arm64"
#else
  #define ArchSuffix ""
  #define ArchAllowed "x64compatible"
#endif

[Setup]
AppId={{B19CB57D-B67F-427C-A48C-134CD1D8031F}
AppName=Arke
AppVersion={#AppVersion}
AppVerName={cm:EditionName} {#AppVersion}
AppPublisher=LingRan1715
AppPublisherURL=https://github.com/LingRan1715/Arke/tree/lingran
AppSupportURL=https://github.com/LingRan1715/Arke/blob/lingran/docs/desktop-menu.md
AppUpdatesURL=https://github.com/LingRan1715/Arke/releases
VersionInfoVersion={#Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)}
VersionInfoProductName=Arke
VersionInfoDescription=Arke - LingRan Edition Setup
DefaultDirName={commonpf64}\Arke-Integrated
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
MinVersion=10.0.17763
OutputBaseFilename=arke-{#AppVersion}{#ArchSuffix}-setup
SetupIconFile=..\crates\app\assets\brand\arke.ico
UninstallDisplayIcon={app}\arke.exe
UninstallDisplayName={cm:EditionName}
WizardStyle=modern {#WizardMode}
WizardSizePercent=100
WizardImageFile=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFile=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
; Dynamic mode takes separate images for dark; the transparent ones work on both backgrounds.
WizardImageFileDynamicDark=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
WizardImageAlphaFormat=defined
WizardImageStretch=no
WizardImageBackColor=$fbfbfb
WizardImageBackColorDynamicDark=$272727
Compression=lzma2/max
SolidCompression=yes
; Ask the app to finish its work. Never force-close a file operation.
CloseApplications=no
RestartApplications=no

; Traditional and Simplified Chinese when this Inno Setup has them (they ship as unofficial
; translations in some versions).
#define ZhTw FileExists(CompilerPath + "Languages\ChineseTraditional.isl")
#define ZhCn FileExists(CompilerPath + "Languages\ChineseSimplified.isl")

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
#if ZhTw
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
#endif
#if ZhCn
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif

[Messages]
; The tasks page starts the install (no Ready page), and its button says so.
en.SelectTasksLabel2=Select the additional tasks you would like Setup to perform while installing [name], then click Install.

[CustomMessages]
en.EditionName=Arke (LingRan Edition)
en.MigrateFailed=Could not migrate the previous Arke logon task. Check Task Scheduler and run Setup again from your normal desktop.
en.PriorUser=Uninstall the per-user copy of Arke first, keep your settings, then run this installer again.
en.Busy=Arke is still in use. Finish any file operations, exit Arke and retry.
en.UnsafePath=Install Arke in its default Program Files directory. Choose a normal directory without a link or junction.
en.KeepSettings=Keep your Arke settings, pinned folders and workspaces for next time?
#if ZhTw
zhtw.EditionName=Arke 桌面增強版
zhtw.MigrateFailed=無法遷移舊版 Arke 的登入工作。請檢查工作排程器，從一般桌面重新執行安裝程式。
zhtw.PriorUser=請先解除安裝僅供目前使用者使用的 Arke，保留設定，再重新執行安裝程式。
zhtw.Busy=Arke 仍在使用中。請等檔案操作完成，結束 Arke 後重試。
zhtw.UnsafePath=請使用 Program Files 下的預設安裝目錄，且不要使用連結或接合點。
zhtw.KeepSettings=要保留 Arke 的設定、釘選的資料夾和工作區，下次安裝時繼續使用嗎？
#endif
#if ZhCn
zhcn.EditionName=Arke 桌面增强版
zhcn.MigrateFailed=无法迁移旧版 Arke 的登录任务。请检查任务计划程序，从普通桌面重新运行安装程序。
zhcn.PriorUser=请先卸载仅为当前用户安装的 Arke，选择保留设置，再重新运行安装程序。
zhcn.Busy=Arke 仍在使用中。请等文件操作完成，退出 Arke 后重试。
zhcn.UnsafePath=请使用 Program Files 下的默认安装目录，且不要使用链接或联接点。
zhcn.KeepSettings=要保留 Arke 的设置、固定的文件夹和工作区，下次安装时继续使用吗？
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "arke.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\desktop-menu.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\admin-preview.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; The installed copy's AppUserModelID (`crates/platform/src/windows/app_id.rs`): pinned from
; these, Arke shares the taskbar button of its windows (#589).
Name: "{autoprograms}\Arke"; Filename: "{app}\arke.exe"; AppUserModelID: "LingRan1715.Arke"
Name: "{autodesktop}\Arke"; Filename: "{app}\arke.exe"; AppUserModelID: "LingRan1715.Arke"; Tasks: desktopicon

[Registry]
; All users only (#451): "Open folders in Arke" points folders at Arke's COM class from HKCU, but a
; program running as administrator doesn't read per-user COM classes, so it got "Class not
; registered". The class in HKLM lets it reach Arke; RunAs "Interactive User" makes COM start
; arke.exe as the signed-in user, never as administrator. On its own (the setting off) nothing uses
; it. Uninstalling deletes both keys.
Root: HKLM; Subkey: "Software\Classes\CLSID\{{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}"; ValueType: string; ValueName: ""; ValueData: "Arke"; Flags: uninsdeletekey; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}"; ValueType: string; ValueName: "AppID"; ValueData: "{{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}"; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}\LocalServer32"; ValueType: string; ValueName: ""; ValueData: """{app}\arke.exe"""; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\AppID\{{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}"; ValueType: string; ValueName: "RunAs"; ValueData: "Interactive User"; Flags: uninsdeletekey; Check: IsAdminInstallMode

[Run]
; Each Arke started here says so (`--from-setup`, and 0 in `--after-update 0`): it starts itself
; again through the desktop shell, or the programs it opens stay tied to Setup (#414).
Filename: "{app}\arke.exe"; Parameters: "--from-setup"; Description: "{cm:LaunchProgram,Arke}"; Flags: nowait postinstall skipifsilent runasoriginaluser
; After an update Arke reopens the tabs that were open (`--after-update`; 0: the old process is
; already gone, there is nothing to wait for).
Filename: "{app}\arke.exe"; Parameters: "--after-update 0"; Check: LaunchAfterUpdate; Flags: nowait runasoriginaluser
; Updated while Arke ran in the background with no window open: back in the background.
Filename: "{app}\arke.exe"; Parameters: "--from-setup --background"; Check: LaunchInBackground; Flags: nowait runasoriginaluser

[Code]
var
  KeepSettings, Upgrading: Boolean;

function FileAttributes(Path: String): LongWord;
  external 'GetFileAttributesW@kernel32.dll stdcall';
function OpenExisting(Path: String; Access, Share, Security, Disposition, Flags, Template: LongWord): LongWord;
  external 'CreateFileW@kernel32.dll stdcall';
function CloseExisting(Handle: LongWord): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

function NormalPath(Path: String): Boolean;
var
  Attr: LongWord;
begin
  Attr := FileAttributes(Path);
  Result := (Attr <> $FFFFFFFF) and ((Attr and $400) = 0);
end;

function ProtectedInstall: Boolean;
var
  Dir, Exe: String;
begin
  Dir := ExpandConstant('{app}');
  Exe := AddBackslash(Dir) + 'arke.exe';
  Result := IsAdminInstallMode and
    (CompareText(Dir, ExpandConstant('{commonpf64}\Arke-Integrated')) = 0) and
    (not DirExists(Dir) or NormalPath(Dir)) and
    (not FileExists(Exe) or NormalPath(Exe));
end;

function HasParam(Name: String): Boolean;
var
  I: Integer;
begin
  Result := True;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Exit;
  Result := False;
end;

function SetupAction(Params: String; var Code: Integer): Boolean;
begin
  Result := ProtectedInstall and Exec(ExpandConstant('{app}\arke.exe'), Params,
    ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code);
end;

function MigrateLogon: Boolean;
var
  Code: Integer;
begin
  Result := False;
  if not SetupAction('--check-legacy-logon', Code) then
    Exit;
  { 0 means no task. 10 means this account owns the exact legacy action. }
  if Code = 0 then
  begin
    Result := True;
    Exit;
  end;
  if Code <> 10 then
    Exit;
  if not ExecAsOriginalUser(ExpandConstant('{app}\arke.exe'), '--restore-user-logon',
    ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    Exit;
  { Validate the task again before retiring it. }
  Result := SetupAction('--migrate-legacy-logon', Code) and (Code = 0);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    if Upgrading and not MigrateLogon then
      RaiseException(CustomMessage('MigrateFailed'));
    if HasParam('/RESTOREINDEX') then
      if not SetupAction('--restore-index', Code) or (Code <> 0) then
        RaiseException(CustomMessage('MigrateFailed'));
  end;
end;

{ Arke's updater passes /LAUNCH so the new version starts when the silent update is done. }
function LaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and not HasParam('/BACKGROUND');
end;

{ /LAUNCH /BACKGROUND: Arke ran in the background with no window, and goes back to that. }
function LaunchInBackground: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and HasParam('/BACKGROUND');
end;

{ Without the Ready page, the page before it starts the install: say so on its button. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ Probe exclusive write access without creating, truncating or modifying the file.
  --quit waits for file jobs but older versions also return 0 on timeout. }
function Released(Exe: String): Boolean;
var
  Handle: LongWord;
begin
  Handle := OpenExisting(Exe, $40000000, 0, 0, 3, 0, 0);
  Result := Handle <> $FFFFFFFF;
  if Result then
    CloseExisting(Handle);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code, I: Integer;
  Exe, UninstallKey: String;
begin
  Result := CustomMessage('UnsafePath');
  if not ProtectedInstall then
    Exit;
  UninstallKey := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1';
  if RegKeyExists(HKCU64, UninstallKey) or RegKeyExists(HKCU32, UninstallKey) then
  begin
    Result := CustomMessage('PriorUser');
    Exit;
  end;
  Exe := ExpandConstant('{app}\arke.exe');
  Upgrading := FileExists(Exe);
  if Upgrading then
  begin
    if not FileExists(ExpandConstant('{app}\unins000.exe')) then
      Exit;
    Result := CustomMessage('Busy');
    if not SetupAction('--quit', Code) or (Code <> 0) then
      Exit;
    for I := 1 to 30 do
    begin
      if Released(Exe) then
        Break;
      Sleep(100);
    end;
    if not Released(Exe) then
      Exit;
  end;
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Params: String;
  Code, I: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if ProtectedInstall and FileExists(ExpandConstant('{app}\arke.exe')) then
      if not SetupAction('--migrate-legacy-logon', Code) or (Code <> 0) then
        Log(CustomMessage('MigrateFailed'));
    if HasParam('/KEEPSETTINGS') then
      KeepSettings := True
    else if HasParam('/REMOVESETTINGS') then
      KeepSettings := False
    else if UninstallSilent then
      KeepSettings := True
    else
      KeepSettings := MsgBox(CustomMessage('KeepSettings'), mbConfirmation, MB_YESNO) = IDYES;
    Params := '--uninstall --quiet';
    if KeepSettings then
      Params := Params + ' --keep-settings';
    Exec(ExpandConstant('{app}\arke.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code);
    { Arke has quit, but Windows may hold its exe a moment longer: wait until it can go. }
    for I := 1 to 30 do
    begin
      if not FileExists(ExpandConstant('{app}\arke.exe')) then
        Break;
      if DeleteFile(ExpandConstant('{app}\arke.exe')) then
        Break;
      Sleep(500);
    end;
  end;
end;
