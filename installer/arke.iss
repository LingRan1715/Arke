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
;
; The program file goes in as arke.exe.new, is started once to see that it runs, and takes the name
; arke.exe by two renames, the old one becoming arke.exe.kept (`PutNewIn`). Left to Inno Setup, the
; old file is deleted before the new one takes its name, and rolling back doesn't bring it back, so
; a rename that failed left no Arke at all (#1723); and whatever runs from arke.exe had to be ended
; first, with the windows of the programs in Arke's menu helper (#1739). A running program can be
; renamed, and goes on with the file it started from.
; When an update fails, the old version is there or goes back, and is started again. If no arke.exe
; can be had at all, folders are handed back to File Explorer. Setup's log is kept as
; setup-failed.log beside Arke's own log, and the download's signature is renamed to .failed: no
; Arke runs a download without its signature, and one that knows the mark doesn't put that version
; in by itself again (crates/app/src/update.rs, `failed_setups`).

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
DisableDirPage=auto
UsePreviousAppDir=yes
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
; A log in the temp folder every time: an update runs unseen, and its log says why it failed.
SetupLogging=yes

; Every language of the app that this Inno Setup has a translation for. Some ship as unofficial
; translations, and which ones differ between versions, so each is added only when its file is
; there. The names are the language codes of the app, lower case without the dash (`ptbr`).
#define ZhTw FileExists(CompilerPath + "Languages\ChineseTraditional.isl")
#define ZhCn FileExists(CompilerPath + "Languages\ChineseSimplified.isl")
#define LangJa FileExists(CompilerPath + "Languages\Japanese.isl")
#define LangDe FileExists(CompilerPath + "Languages\German.isl")
#define LangEs FileExists(CompilerPath + "Languages\Spanish.isl")
#define LangPtBr FileExists(CompilerPath + "Languages\BrazilianPortuguese.isl")
#define LangRu FileExists(CompilerPath + "Languages\Russian.isl")
#define LangFr FileExists(CompilerPath + "Languages\French.isl")
#define LangKo FileExists(CompilerPath + "Languages\Korean.isl")
#define LangTh FileExists(CompilerPath + "Languages\Thai.isl")
#define LangVi FileExists(CompilerPath + "Languages\Vietnamese.isl")
#define LangIt FileExists(CompilerPath + "Languages\Italian.isl")
#define LangPl FileExists(CompilerPath + "Languages\Polish.isl")
#define LangUk FileExists(CompilerPath + "Languages\Ukrainian.isl")

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
#if ZhTw
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
#endif
#if ZhCn
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif
#if LangJa
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
#endif
#if LangDe
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
#endif
#if LangEs
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
#endif
#if LangPtBr
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
#endif
#if LangRu
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
#endif
#if LangFr
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
#endif
#if LangKo
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"
#endif
#if LangTh
Name: "th"; MessagesFile: "compiler:Languages\Thai.isl"
#endif
#if LangVi
Name: "vi"; MessagesFile: "compiler:Languages\Vietnamese.isl"
#endif
#if LangIt
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
#endif
#if LangPl
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
#endif
#if LangUk
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"
#endif

[Messages]
; The tasks page starts the install (no Ready page), and its button says so.
en.SelectTasksLabel2=Select the additional tasks you would like Setup to perform while installing [name], then click Install.
#if Arch == "arm64"
; What Setup says on a PC `ArchitecturesAllowed` leaves out (a Windows too old has a message of its
; own). Its usual text blames the version of Windows (#1507).
en.WindowsVersionNotSupported=This is the ARM64 version of Arke, for Windows PCs with an ARM processor. This PC needs the other one: arke-setup.exe, on the same download page.
#if ZhTw
zhtw.WindowsVersionNotSupported=這是 Arke 的 ARM64 版，給使用 ARM 處理器的 Windows 電腦。這台電腦要用另一個安裝檔：同一個下載頁的 arke-setup.exe。
#endif
#if ZhCn
zhcn.WindowsVersionNotSupported=这是 Arke 的 ARM64 版，给使用 ARM 处理器的 Windows 电脑。这台电脑要用另一个安装包：同一个下载页的 arke-setup.exe。
#endif
#if LangJa
ja.WindowsVersionNotSupported=これは ARM64 版の Arke です。ARM プロセッサを搭載した Windows PC 用です。この PC には別のインストーラー arke-setup.exe が必要です。同じダウンロードページにあります。
#endif
#if LangDe
de.WindowsVersionNotSupported=Dies ist die ARM64-Version von Arke für Windows-PCs mit ARM-Prozessor. Dieser PC benötigt die andere Version: arke-setup.exe auf derselben Download-Seite.
#endif
#if LangEs
es.WindowsVersionNotSupported=Esta es la versión ARM64 de Arke, para PC con Windows y procesador ARM. Este PC necesita la otra: arke-setup.exe, en la misma página de descarga.
#endif
#if LangPtBr
ptbr.WindowsVersionNotSupported=Esta é a versão ARM64 do Arke, para PCs com Windows e processador ARM. Este PC precisa da outra: arke-setup.exe, na mesma página de download.
#endif
#if LangRu
ru.WindowsVersionNotSupported=Это версия Arke для ARM64, предназначенная для компьютеров Windows с процессором ARM. Для этого компьютера нужна другая версия: arke-setup.exe на той же странице загрузки.
#endif
#if LangFr
fr.WindowsVersionNotSupported=Ceci est la version ARM64 d'Arke, pour les PC Windows à processeur ARM. Ce PC a besoin de l'autre version : arke-setup.exe, sur la même page de téléchargement.
#endif
#if LangKo
ko.WindowsVersionNotSupported=이 설치 파일은 ARM 프로세서를 사용하는 Windows PC용 Arke ARM64 버전입니다. 이 PC에는 같은 다운로드 페이지에 있는 다른 설치 파일인 arke-setup.exe가 필요합니다.
#endif
#if LangTh
th.WindowsVersionNotSupported=นี่คือ Arke รุ่น ARM64 สำหรับพีซี Windows ที่ใช้โปรเซสเซอร์ ARM พีซีเครื่องนี้ต้องใช้อีกรุ่นหนึ่ง คือ arke-setup.exe ในหน้าดาวน์โหลดเดียวกัน
#endif
#if LangVi
vi.WindowsVersionNotSupported=Đây là bản ARM64 của Arke, dành cho PC Windows dùng bộ xử lý ARM. PC này cần bản còn lại: arke-setup.exe, trên cùng trang tải xuống.
#endif
#if LangIt
it.WindowsVersionNotSupported=Questa è la versione ARM64 di Arke, per PC Windows con processore ARM. Questo PC richiede l'altra versione: arke-setup.exe, nella stessa pagina di download.
#endif
#if LangPl
pl.WindowsVersionNotSupported=To jest wersja ARM64 programu Arke, przeznaczona dla komputerów z systemem Windows i procesorem ARM. Ten komputer wymaga drugiej wersji: arke-setup.exe, na tej samej stronie pobierania.
#endif
#if LangUk
uk.WindowsVersionNotSupported=Це версія Arke для ARM64, призначена для комп'ютерів Windows із процесором ARM. Цьому комп'ютеру потрібна інша версія: arke-setup.exe на тій самій сторінці завантаження.
#endif
#endif

[CustomMessages]
en.EditionName=Arke (LingRan Edition)
en.MigrateFailed=Could not migrate the previous Arke logon task. Check Task Scheduler and run Setup again from your normal desktop.
en.PriorTitle=Arke needs to migrate from a per-user installation
en.PriorUser=This version installs for all users. Back up your settings and connection details. Uninstall only the per-user copy of Arke, choose to keep settings, then run Setup again. Saved passwords and the search index may be removed. Nothing has been uninstalled.
en.BothScopes=Both installation types were found. Keep the all-users copy.
en.OpenApps=Open installed apps
en.OpenGuide=View migration guide
en.Later=Not now
en.ScopeError=Could not check the original user's installation. Run Setup again from that user's desktop.
en.WrongDir=Arke is already installed for all users. Update it in its registered folder. If the installation record is incomplete, repair the existing installation first.
en.Busy=Arke is still in use. Finish any file operations, exit Arke and retry.
en.UnsafePath=Use the default location or a new folder on a fixed local drive under an existing protected parent. Avoid links, shared writable folders and unrelated files.
en.KeepSettings=Keep your Arke settings, pinned folders and workspaces for next time?
#if ZhTw
zhtw.EditionName=Arke 桌面增強版
zhtw.MigrateFailed=無法遷移舊版 Arke 的登入工作。請檢查工作排程器，從一般桌面重新執行安裝程式。
zhtw.PriorTitle=需要遷移舊版 Arke
zhtw.PriorUser=新版為所有使用者安裝。請先備份設定和連線資訊，僅解除安裝「僅供目前使用者使用」的 Arke，選擇保留設定，再重新執行安裝程式。解除安裝可能移除已儲存的密碼和搜尋索引。目前尚未解除安裝。
zhtw.BothScopes=偵測到兩種安裝方式，請保留為所有使用者安裝的版本。
zhtw.OpenApps=開啟已安裝的應用程式
zhtw.OpenGuide=檢視遷移說明
zhtw.Later=稍後處理
zhtw.ScopeError=無法確認原使用者的安裝記錄。請從原使用者的桌面重新執行安裝程式。
zhtw.WrongDir=已為所有使用者安裝 Arke。請在原安裝目錄更新。若安裝記錄不完整，請先修復原安裝。
zhtw.Busy=Arke 仍在使用中。請等檔案操作完成，結束 Arke 後重試。
zhtw.UnsafePath=請使用預設位置，或在本機固定磁碟上已有的受保護目錄下新建專用資料夾。請避開連結、一般使用者可改寫的位置和含有其他檔案的目錄。
zhtw.KeepSettings=要保留 Arke 的設定、釘選的資料夾和工作區，下次安裝時繼續使用嗎？
#endif
#if ZhCn
zhcn.EditionName=Arke 桌面增强版
zhcn.MigrateFailed=无法迁移旧版 Arke 的登录任务。请检查任务计划程序，从普通桌面重新运行安装程序。
zhcn.PriorTitle=需要迁移旧版 Arke
zhcn.PriorUser=新版为所有用户安装。请先备份设置和连接信息，只卸载“仅为当前用户安装”的 Arke，选择保留设置，再重新运行安装包。卸载可能移除已保存的密码和搜索索引。目前尚未卸载任何程序。
zhcn.BothScopes=检测到两种安装方式，请保留为所有用户安装的版本。
zhcn.OpenApps=打开已安装的应用
zhcn.OpenGuide=查看迁移说明
zhcn.Later=稍后处理
zhcn.ScopeError=无法确认原用户的安装记录。请从原用户的桌面重新运行安装程序。
zhcn.WrongDir=已为所有用户安装 Arke，请在原目录更新。如果安装记录不完整，请先修复原安装。
zhcn.Busy=Arke 仍在使用中。请等文件操作完成，退出 Arke 后重试。
zhcn.UnsafePath=请使用默认位置，或在本地固定磁盘上已有的受保护目录下新建专用文件夹。请避开链接、普通用户可改写的位置和含有其他文件的目录。
zhcn.KeepSettings=要保留 Arke 的设置、固定的文件夹和工作区，下次安装时继续使用吗？
#endif
#if LangJa
ja.KeepSettings=次回のために、Arke の設定、ピン留めしたフォルダー、ワークスペースを保持しますか？
#endif
#if LangDe
de.KeepSettings=Sollen Ihre Arke-Einstellungen, angehefteten Ordner und Arbeitsbereiche für das nächste Mal behalten werden?
#endif
#if LangEs
es.KeepSettings=¿Quieres conservar la configuración de Arke, las carpetas ancladas y los espacios de trabajo para la próxima vez?
#endif
#if LangPtBr
ptbr.KeepSettings=Manter as configurações do Arke, as pastas fixadas e os espaços de trabalho para a próxima vez?
#endif
#if LangRu
ru.KeepSettings=Сохранить параметры Arke, закреплённые папки и рабочие области для следующего раза?
#endif
#if LangFr
fr.KeepSettings=Conserver les paramètres d'Arke, les dossiers épinglés et les espaces de travail pour la prochaine fois ?
#endif
#if LangKo
ko.KeepSettings=다음에 사용할 수 있도록 Arke 설정, 고정한 폴더, 작업 영역을 보관하시겠습니까?
#endif
#if LangTh
th.KeepSettings=เก็บการตั้งค่า Arke โฟลเดอร์ที่ปักหมุด และพื้นที่ทำงานไว้สำหรับครั้งถัดไปหรือไม่
#endif
#if LangVi
vi.KeepSettings=Giữ lại cài đặt Arke, các thư mục đã ghim và không gian làm việc cho lần sau?
#endif
#if LangIt
it.KeepSettings=Mantenere le impostazioni di Arke, le cartelle fissate e le aree di lavoro per la prossima volta?
#endif
#if LangPl
pl.KeepSettings=Zachować ustawienia Arke, przypięte foldery i obszary robocze na następny raz?
#endif
#if LangUk
uk.KeepSettings=Зберегти параметри Arke, закріплені папки та робочі області на наступний раз?
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Only this bundled copy checks the destination. Never probe it by running a file there.
Source: "{#SourceExe}"; DestName: "arke-setup-check.exe"; Flags: dontcopy
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\desktop-menu.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\admin-preview.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "arke.exe.new"; Flags: ignoreversion; AfterInstall: PutNewIn

[UninstallDelete]
; Setup only knows arke.exe.new.
Type: files; Name: "{app}\arke.exe"
Type: files; Name: "{app}\arke.exe.kept*"

[Icons]
; The installed copy's AppUserModelID (`crates/platform/src/windows/app_id.rs`): pinned from
; these, Arke shares the taskbar button of its windows (#589).
Name: "{autoprograms}\Arke"; Filename: "{app}\arke.exe"; AppUserModelID: "LingRan1715.Arke"; Check: IsFirstInstall
Name: "{autodesktop}\Arke"; Filename: "{app}\arke.exe"; AppUserModelID: "LingRan1715.Arke"; Check: IsFirstInstall; Tasks: desktopicon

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
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1';
  { Setup's exit code when the old version is back although the files went in. }
  ExitPutBack = 100;

var
  KeepSettings, Upgrading: Boolean;

  { The program file, the name the old one gets, and the version Windows lists for it. }
  Exe, Kept, KeptVersion: String;
  { The new program file is in place and starts. }
  Installed: Boolean;
  { Only after migration succeeds can [Run] restart the user session. }
  ReadyToRun: Boolean;
  CheckExe: String;

function MachineInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM64, UninstallKey);
end;

{ Upgrades leave shortcuts where the user put them, including deleted shortcuts. }
function IsFirstInstall: Boolean;
begin
  Result := not Upgrading;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectTasks) and MachineInstalled;
end;

function RegisteredDir(Dir: String): Boolean;
var
  Previous, Publisher: String;
begin
  Result := RegQueryStringValue(HKLM64, UninstallKey, 'Publisher', Publisher) and
    (Publisher = 'LingRan1715') and
    RegQueryStringValue(HKLM64, UninstallKey, 'InstallLocation', Previous) and
    (Previous <> '') and (CompareText(RemoveBackslashUnlessRoot(Previous), Dir) = 0);
end;

function PriorUserInstall(var Found: Boolean): Boolean;
var
  Code: Integer;
begin
  Result := True;
  Found := RegKeyExists(HKCU64, UninstallKey) or RegKeyExists(HKCU32, UninstallKey);
  if Found then
    Exit;
  { UAC may have switched accounts. Query the original user's hive without
    running any program from it. HKCU\Software\Microsoft is shared across views. }
  Result := ExecAsOriginalUser(ExpandConstant('{sys}\reg.exe'),
    'query "HKCU\' + UninstallKey + '" /reg:64', ExpandConstant('{sys}'),
    SW_HIDE, ewWaitUntilTerminated, Code) and ((Code = 0) or (Code = 1));
  Found := Result and (Code = 0);
end;

procedure ExplainMigration(Both: Boolean);
var
  Body, Target: String;
  Choice, Code: Integer;
begin
  Body := CustomMessage('PriorUser');
  if Both then
    Body := CustomMessage('BothScopes') + #13#10#13#10 + Body;
  { 1.0.x passes /VERYSILENT /SUPPRESSMSGBOXES. This dialog must remain visible. }
  Choice := TaskDialogMsgBox(CustomMessage('PriorTitle'), Body, mbInformation,
    MB_YESNOCANCEL, [CustomMessage('OpenApps'), CustomMessage('OpenGuide'),
    CustomMessage('Later')], 0);
  case Choice of
    IDYES: Target := 'ms-settings:appsfeatures';
    IDNO: Target := 'https://github.com/LingRan1715/Arke/blob/lingran/docs/admin-preview.md';
  else
    Exit;
  end;
  ShellExecAsOriginalUser('open', Target, '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

function CheckScope: Boolean;
var
  Found: Boolean;
begin
  Result := False;
  if not PriorUserInstall(Found) then
    MsgBox(CustomMessage('ScopeError'), mbError, MB_OK)
  else if Found then
  begin
    Log('Arke: per-user installation requires migration');
    ExplainMigration(MachineInstalled);
  end
  else
    Result := True;
end;

function InitializeSetup: Boolean;
begin
  Result := CheckScope;
end;

function CheckDirectory(Dir: String; CreateNew: Boolean): String;
var
  Mode: String;
  Code: Integer;
begin
  Result := CustomMessage('UnsafePath');
  if not IsAdminInstallMode or (Pos('"', Dir) <> 0) then
    Exit;
  if MachineInstalled then
  begin
    if not RegisteredDir(Dir) then
    begin
      Result := CustomMessage('WrongDir');
      Exit;
    end;
    Mode := '--setup-upgrade-dir';
  end
  else if CreateNew then
    Mode := '--setup-create-dir'
  else
    Mode := '--setup-check-dir';
  if CheckExe = '' then
  begin
    ExtractTemporaryFile('arke-setup-check.exe');
    CheckExe := ExpandConstant('{tmp}\arke-setup-check.exe');
  end;
  if Exec(CheckExe, Mode + ' "' + Dir + '"', ExpandConstant('{tmp}'),
    SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0) then
    Result := '';
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Problem: String;
begin
  Result := True;
  if (CurPageID <> wpSelectDir) or WizardSilent then
    Exit;
  Problem := CheckDirectory(WizardDirValue, False);
  Result := Problem = '';
  if not Result then
    MsgBox(Problem, mbError, MB_OK);
end;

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
    RegisteredDir(Dir) and NormalPath(Dir) and
    (not FileExists(Exe) or NormalPath(Exe)) and
    (not FileExists(Exe + '.new') or NormalPath(Exe + '.new')) and
    (not FileExists(Exe + '.kept') or NormalPath(Exe + '.kept'));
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
  if CurStep <> ssPostInstall then
    Exit;
  if Installed then
  begin
    if Upgrading and not MigrateLogon then
      RaiseException(CustomMessage('MigrateFailed'));
    if HasParam('/RESTOREINDEX') then
      if not SetupAction('--restore-index', Code) or (Code <> 0) then
        RaiseException(CustomMessage('MigrateFailed'));
  end;
  ReadyToRun := FileExists(Exe);
end;

{ Arke's updater passes /LAUNCH so the new version starts when the silent update is done. }
function LaunchAfterUpdate: Boolean;
begin
  Result := ReadyToRun and WizardSilent and HasParam('/LAUNCH') and not HasParam('/BACKGROUND');
end;

{ /LAUNCH /BACKGROUND: Arke ran in the background with no window, and goes back to that. }
function LaunchInBackground: Boolean;
begin
  Result := ReadyToRun and WizardSilent and HasParam('/LAUNCH') and HasParam('/BACKGROUND');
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

{ Renames a file, trying for up to 10 s: security software may have it open for a moment. }
function RenamePatiently(From, Target: String): Boolean;
var
  I: Integer;
begin
  for I := 1 to 20 do
  begin
    Result := RenameFile(From, Target);
    if Result then
      Break;
    Sleep(500);
  end;
  Log(Format('%s to %s: %d', [ExtractFileName(From), ExtractFileName(Target), Ord(Result)]));
end;

{ Frees the name arke.exe.kept. What an update before left there is deleted, or moved aside while
  something still runs from it; the next Arke that starts deletes those too
  (crates/app/src/update.rs, `clean_up_old`). }
procedure FreeKept;
var
  I: Integer;
begin
  for I := 1 to 99 do
    DeleteFile(Kept + IntToStr(I));
  if not FileExists(Kept) or DeleteFile(Kept) then
    Exit;
  for I := 1 to 99 do
    if not FileExists(Kept + IntToStr(I)) and RenameFile(Kept, Kept + IntToStr(I)) then
      Break;
end;

{ Puts the old program file back when there is none. Returns whether there is one now. }
function PutOldBack: Boolean;
begin
  Result := FileExists(Exe) or (FileExists(Kept) and RenamePatiently(Kept, Exe));
end;

{ Remove only our two values. Other tools may have added values or subkeys. }
procedure HandBack(Key, Top, Arguments: String);
var
  Command, Delegate: String;
begin
  Key := Key + '\command';
  if not RegQueryStringValue(HKCU, Key, '', Command) then
    Exit;
  if CompareText(Command, '"' + Exe + '" ' + Arguments) <> 0 then
    Exit;
  if not RegDeleteValue(HKCU, Key, '') then
    Exit;
  if RegQueryStringValue(HKCU, Key, 'DelegateExecute', Delegate) and
    ((Delegate = '') or (CompareText(Delegate, '{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}') = 0)) then
    RegDeleteValue(HKCU, Key, 'DelegateExecute');
  while (CompareText(Key, Top) <> 0) and RegDeleteKeyIfEmpty(HKCU, Key) do
    Key := ExtractFileDir(Key);
  Log('Handed back to File Explorer: ' + Key);
end;

{ No Arke is left to open folders with: File Explorer opens them again, and Win+E. What
  `arke --restore-explorer` does, for when there is no program to run
  (crates/core/src/folder_handler.rs). The setting and Arke's own record of what was there before
  stay, so an Arke installed later takes folders over again. }
procedure HandFoldersBack;
begin
  HandBack('Software\Classes\Folder\shell\open', 'Software\Classes\Folder', '"%1"');
  HandBack('Software\Classes\Folder\shell\explore', 'Software\Classes\Folder', '"%1"');
  HandBack('Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow',
    'Software\Classes\CLSID', '--home');
end;

{ Ask a running Arke to quit. Nothing happens when none is running. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code, I: Integer;
begin
  Result := CustomMessage('PriorUser');
  if not CheckScope then
    Exit;
  Upgrading := MachineInstalled;
  Result := CheckDirectory(ExpandConstant('{app}'), True);
  if Result <> '' then
  begin
    if WizardSilent then
      MsgBox(Result, mbError, MB_OK);
    Exit;
  end;
  Exe := ExpandConstant('{app}\arke.exe');
  Kept := Exe + '.kept';
  if not RegQueryStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion) then
    KeptVersion := '';
  if Upgrading then
  begin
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

{ The new program file is there as arke.exe.new (before [Run]): it takes the place of the old one if
  it starts, which security software may prevent. On a first install there is nothing to lose. }
procedure PutNewIn;
var
  New: String;
  Code: Integer;
begin
  New := Exe + '.new';
  if Exec(New, '--version', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0)
    or not FileExists(Exe) and not FileExists(Kept) then
  begin
    if not FileExists(Exe) then
      Installed := RenamePatiently(New, Exe)
    else
    begin
      FreeKept;
      Installed := RenamePatiently(Exe, Kept) and RenamePatiently(New, Exe);
    end;
  end
  else
    Log(Format('The new version does not start: %d', [Code]));
  if Installed then
    Exit;
  PutOldBack;
  DeleteFile(New);
  { By hand: the last page says Arke was installed. }
  if not WizardSilent then
    MsgBox(SetupMessage(msgSetupAborted), mbError, MB_OK);
end;

{ What is done after a failure, with the old version back or not. }
procedure AfterFailure(Back: Boolean);
var
  Code: Integer;
  Source, Arguments: String;
begin
  { Arke would find the download again and put it in by itself, over and over. The file itself is
    in use while Setup runs. }
  Source := ExpandConstant('{srcexe}');
  if Pos('\arke\updates\', Lowercase(Source)) > 0 then
  begin
    DeleteFile(Source + '.failed');
    RenameFile(Source + '.minisig', Source + '.failed');
  end;
  { Windows' list of apps got the new version's number when the files went in. }
  if Back and (KeptVersion <> '') then
    RegWriteStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion);
  if not Back then
    HandFoldersBack
  else if not ReadyToRun and WizardSilent and HasParam('/LAUNCH') then
  begin
    Arguments := '--after-update 0';
    if HasParam('/BACKGROUND') then
      Arguments := '--from-setup --background';
    ExecAsOriginalUser(Exe, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code);
  end;
  Log(Format('Arke was not installed. The version from before is there: %d', [Ord(Back)]));
  if DirExists(ExpandConstant('{localappdata}\Arke')) then
    CopyFile(ExpandConstant('{log}'), ExpandConstant('{localappdata}\Arke\setup-failed.log'), False);
end;

{ The last thing Setup does, after a failure and a cancel too. }
procedure DeinitializeSetup;
var
  Back: Boolean;
begin
  if Exe = '' then
    Exit;
  { Setup can still fail after the rename, e.g. during logon migration.
    Keep a usable executable even if restoring the old one fails. }
  if Installed and Upgrading and not ReadyToRun and FileExists(Kept) then
  begin
    if RenamePatiently(Exe, Exe + '.new') then
    begin
      if PutOldBack then
      begin
        Installed := False;
        DeleteFile(Exe + '.new');
      end
      else
        RenamePatiently(Exe + '.new', Exe);
    end;
  end;
  { Looked at again: the new one may be gone by now, before or after [Run] tried to start it. }
  if not FileExists(Exe) then
  begin
    Installed := False;
    ReadyToRun := False;
  end;
  Back := PutOldBack;
  { Stays while something still runs from it. }
  if Installed and Back and ReadyToRun then
    DeleteFile(Kept);
  if not Installed or not Back then
    AfterFailure(Back);
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := 0;
  if not Installed or not FileExists(Exe) then
    Result := ExitPutBack;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Params: String;
  Code, I: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if not ProtectedInstall then
      RaiseException(CustomMessage('UnsafePath'));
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
  { There was no arke.exe to undo it (#1723): folders would stay with a program that is gone. }
  if CurUninstallStep = usPostUninstall then
  begin
    Exe := ExpandConstant('{app}\arke.exe');
    if not FileExists(Exe) then
      HandFoldersBack;
  end;
end;
