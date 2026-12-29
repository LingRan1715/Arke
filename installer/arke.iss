; Limen machine installer. The personal-edition AppId and protected upgrade path are stable.
; Launch, integration and migration of user preferences belong to the original interactive user.
; Stage the new version, run its offline self-test, then commit with the small recovery helper.
; Silent updates never confirm migration prompts or restart Windows.
; See docs/lingran-release.md for build flags and legacy transport names.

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
  #error Pass /DSourceExe=<path to limen.exe>
#endif
#ifndef RecoveryExe
  #error Pass /DRecoveryExe=<path to limen-recovery.exe>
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
AppName=Limen
AppVersion={#AppVersion}
AppVerName={cm:EditionName} {#AppVersion}
AppPublisher=LingRan1715
AppPublisherURL=https://github.com/LingRan1715/Limen/tree/lingran
AppSupportURL=https://github.com/LingRan1715/Limen/blob/lingran/docs/desktop-menu.md
AppUpdatesURL=https://github.com/LingRan1715/Limen/releases
VersionInfoVersion={#Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)}
VersionInfoTextVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoProductName=Limen
VersionInfoDescription=Limen Setup
DefaultDirName={commonpf64}\Limen
DisableDirPage=no
DisableWelcomePage=yes
ShowLanguageDialog=no
UsePreviousAppDir=yes
; 1.1 logged unconditional deletion of the shared Arke class, shortcuts and exe.
; Replace that log. New uninstall actions check ownership before removing a value.
UninstallLogMode=overwrite
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
MinVersion=10.0.17763
OutputBaseFilename=limen-{#AppVersion}{#ArchSuffix}-setup
SetupIconFile=..\crates\app\assets\brand\arke.ico
UninstallDisplayIcon={app}\limen.exe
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
WizardImageBackColor=$f4efec
WizardImageBackColorDynamicDark=$2f2824
Compression=lzma2/max
SolidCompression=yes
; Ask the app to finish its work. Never force-close a file operation.
CloseApplications=no
RestartApplications=no
; Leave a diagnostic log even for an unattended update.
SetupLogging=yes

; Every language of the app that this Inno Setup has a translation for. Some ship as unofficial
; translations, and which ones differ between versions, so each is added only when its file is
; there. The names are the language codes of the app, lower case without the dash (`ptbr`).
#ifndef ExtraLanguages
  #define ExtraLanguages CompilerPath + "Languages"
#endif
#define ZhTw FileExists(ExtraLanguages + "\ChineseTraditional.isl")
#define ZhCn FileExists(ExtraLanguages + "\ChineseSimplified.isl")
#define LangJa FileExists(CompilerPath + "Languages\Japanese.isl")
#define LangDe FileExists(CompilerPath + "Languages\German.isl")
#define LangEs FileExists(CompilerPath + "Languages\Spanish.isl")
#define LangPtBr FileExists(CompilerPath + "Languages\BrazilianPortuguese.isl")
#define LangRu FileExists(CompilerPath + "Languages\Russian.isl")
#define LangFr FileExists(CompilerPath + "Languages\French.isl")
#define LangKo FileExists(CompilerPath + "Languages\Korean.isl")
#define LangTh FileExists(CompilerPath + "Languages\Thai.isl")
#define LangVi FileExists(ExtraLanguages + "\Vietnamese.isl")
#define LangIt FileExists(CompilerPath + "Languages\Italian.isl")
#define LangPl FileExists(CompilerPath + "Languages\Polish.isl")
#define LangUk FileExists(CompilerPath + "Languages\Ukrainian.isl")
#define LangSk FileExists(CompilerPath + "Languages\Slovak.isl")
#define LangCs FileExists(CompilerPath + "Languages\Czech.isl")

; A release build sets ARKE_REQUIRE_ALL_LANGUAGES (the install-inno-setup action does), and then a
; language whose file is missing stops the build instead of being left out of the installer (#2301).
; A local build without it still skips what its Inno Setup lacks.
#define Strict (GetEnv("ARKE_REQUIRE_ALL_LANGUAGES") != "")
#if Strict
#if !ZhTw
#error Languages\ChineseTraditional.isl is missing from Inno Setup
#endif
#if !ZhCn
#error Languages\ChineseSimplified.isl is missing from Inno Setup
#endif
#if !LangJa
#error Languages\Japanese.isl is missing from Inno Setup
#endif
#if !LangDe
#error Languages\German.isl is missing from Inno Setup
#endif
#if !LangEs
#error Languages\Spanish.isl is missing from Inno Setup
#endif
#if !LangPtBr
#error Languages\BrazilianPortuguese.isl is missing from Inno Setup
#endif
#if !LangRu
#error Languages\Russian.isl is missing from Inno Setup
#endif
#if !LangFr
#error Languages\French.isl is missing from Inno Setup
#endif
#if !LangKo
#error Languages\Korean.isl is missing from Inno Setup
#endif
#if !LangTh
#error Languages\Thai.isl is missing from Inno Setup
#endif
#if !LangVi
#error Languages\Vietnamese.isl is missing from Inno Setup
#endif
#if !LangIt
#error Languages\Italian.isl is missing from Inno Setup
#endif
#if !LangPl
#error Languages\Polish.isl is missing from Inno Setup
#endif
#if !LangUk
#error Languages\Ukrainian.isl is missing from Inno Setup
#endif
#if !LangSk
#error Languages\Slovak.isl is missing from Inno Setup
#endif
#if !LangCs
#error Languages\Czech.isl is missing from Inno Setup
#endif
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
#if ZhTw
Name: "zhtw"; MessagesFile: "{#ExtraLanguages}\ChineseTraditional.isl"
#endif
#if ZhCn
Name: "zhcn"; MessagesFile: "{#ExtraLanguages}\ChineseSimplified.isl"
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
Name: "vi"; MessagesFile: "{#ExtraLanguages}\Vietnamese.isl"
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
#if LangSk
Name: "sk"; MessagesFile: "compiler:Languages\Slovak.isl"
#endif
#if LangCs
Name: "cs"; MessagesFile: "compiler:Languages\Czech.isl"
#endif

[Messages]
#if Arch == "arm64"
; What Setup says on a PC `ArchitecturesAllowed` leaves out (a Windows too old has a message of its
; own). Its usual text blames the version of Windows (#1507).
en.WindowsVersionNotSupported=This is the ARM64 version of Limen, for Windows PCs with an ARM processor. This PC needs the other one: limen-{#AppVersion}-setup.exe, on the same download page.
#if ZhTw
zhtw.WindowsVersionNotSupported=這是 Limen 的 ARM64 版，給使用 ARM 處理器的 Windows 電腦。這台電腦要用另一個安裝檔：同一個下載頁的 limen-{#AppVersion}-setup.exe。
#endif
#if ZhCn
zhcn.WindowsVersionNotSupported=这是 Limen 的 ARM64 版，给使用 ARM 处理器的 Windows 电脑。这台电脑要用另一个安装包：同一个下载页的 limen-{#AppVersion}-setup.exe。
#endif
#if LangJa
ja.WindowsVersionNotSupported=これは ARM64 版の Limen です。ARM プロセッサを搭載した Windows PC 用です。この PC には別のインストーラー limen-{#AppVersion}-setup.exe が必要です。同じダウンロードページにあります。
#endif
#if LangDe
de.WindowsVersionNotSupported=Dies ist die ARM64-Version von Limen für Windows-PCs mit ARM-Prozessor. Dieser PC benötigt die andere Version: limen-{#AppVersion}-setup.exe auf derselben Download-Seite.
#endif
#if LangEs
es.WindowsVersionNotSupported=Esta es la versión ARM64 de Limen, para PC con Windows y procesador ARM. Este PC necesita la otra: limen-{#AppVersion}-setup.exe, en la misma página de descarga.
#endif
#if LangPtBr
ptbr.WindowsVersionNotSupported=Esta é a versão ARM64 do Limen, para PCs com Windows e processador ARM. Este PC precisa da outra: limen-{#AppVersion}-setup.exe, na mesma página de download.
#endif
#if LangRu
ru.WindowsVersionNotSupported=Это версия Limen для ARM64, предназначенная для компьютеров Windows с процессором ARM. Для этого компьютера нужна другая версия: limen-{#AppVersion}-setup.exe на той же странице загрузки.
#endif
#if LangFr
fr.WindowsVersionNotSupported=Ceci est la version ARM64 d'Limen, pour les PC Windows à processeur ARM. Ce PC a besoin de l'autre version : limen-{#AppVersion}-setup.exe, sur la même page de téléchargement.
#endif
#if LangKo
ko.WindowsVersionNotSupported=이 설치 파일은 ARM 프로세서를 사용하는 Windows PC용 Limen ARM64 버전입니다. 이 PC에는 같은 다운로드 페이지에 있는 다른 설치 파일인 limen-{#AppVersion}-setup.exe가 필요합니다.
#endif
#if LangTh
th.WindowsVersionNotSupported=นี่คือ Limen รุ่น ARM64 สำหรับพีซี Windows ที่ใช้โปรเซสเซอร์ ARM พีซีเครื่องนี้ต้องใช้อีกรุ่นหนึ่ง คือ limen-{#AppVersion}-setup.exe ในหน้าดาวน์โหลดเดียวกัน
#endif
#if LangVi
vi.WindowsVersionNotSupported=Đây là bản ARM64 của Limen, dành cho PC Windows dùng bộ xử lý ARM. PC này cần bản còn lại: limen-{#AppVersion}-setup.exe, trên cùng trang tải xuống.
#endif
#if LangIt
it.WindowsVersionNotSupported=Questa è la versione ARM64 di Limen, per PC Windows con processore ARM. Questo PC richiede l'altra versione: limen-{#AppVersion}-setup.exe, nella stessa pagina di download.
#endif
#if LangPl
pl.WindowsVersionNotSupported=To jest wersja ARM64 programu Limen, przeznaczona dla komputerów z systemem Windows i procesorem ARM. Ten komputer wymaga drugiej wersji: limen-{#AppVersion}-setup.exe, na tej samej stronie pobierania.
#endif
#if LangUk
uk.WindowsVersionNotSupported=Це версія Limen для ARM64, призначена для комп'ютерів Windows із процесором ARM. Цьому комп'ютеру потрібна інша версія: limen-{#AppVersion}-setup.exe на тій самій сторінці завантаження.
#endif
#if LangSk
sk.WindowsVersionNotSupported=Toto je verzia Limen pre ARM64, určená pre počítače s Windows a procesorom ARM. Tento počítač potrebuje druhú verziu: limen-{#AppVersion}-setup.exe na tej istej stránke na stiahnutie.
#endif
#if LangCs
cs.WindowsVersionNotSupported=Toto je verze Limen pro ARM64, určená pro počítače s Windows a procesorem ARM. Tento počítač potřebuje druhou verzi: limen-{#AppVersion}-setup.exe na stejné stránce ke stažení.
#endif
#endif

[CustomMessages]
en.EditionName=Limen
en.SetupTagline=Browse files side by side with tabs and split panes
en.FirstVersion=Version %1   ·   All users
en.SameVersion=Version %1 is installed. Repair it and keep your settings.
en.NewerVersion=Version %1 is installed. Choose that version or later to avoid a downgrade to %2.
en.UnknownVersion=Could not verify the installed version. Check the installation record before continuing.
en.InstallNow=Install Limen
en.UpgradeNow=Update Limen
en.RepairNow=Repair Limen
en.InstallLocation=Location
en.SetupCaption=Limen Setup
en.LocationSeparator=:
en.ChangeLocation=Change
en.FolderTitle=Change installation folder
en.DefaultLocation=Restore default folder
en.DesktopChoice=Create desktop shortcut
en.UpgradeFrom=Update from %1 to %2 and keep your settings.
en.ExitNotice=Setup will close Limen windows and background processes for this account.%nFile transfers will finish before Limen exits.
en.RepairingLimen=Repairing Limen…
en.StageWait=Waiting for Limen to close…
en.InstallDone=Limen installed
en.UpgradeDone=Limen updated
en.RepairDone=Limen repaired
en.InstalledVersion=Version %1 is ready to use.
en.UpdatedVersion=Updated to %1. Your settings were kept.
en.RepairedVersion=Repaired %1. Your settings were kept.
en.OpenAfter=Open Limen when finished
en.UpdatingLimen=Updating Limen…
en.InstallingLimen=Installing Limen…
en.StageFiles=Preparing files
en.StageCheck=Checking that the new version starts
en.StageReplace=Backing up and applying the new version
en.StageFinish=Finishing setup
en.SelfTestFailed=The new program failed its startup check. The previous program and your settings have been preserved.
en.FoldersBusy=Could not verify the old personal edition's folder registration. Keep your settings and the backup. Restore the folder defaults from the original user account before upgrading.
zhtw.FoldersBusy=無法核對舊個人版的資料夾入口。請保留設定和備份，在原帳戶中將資料夾交還給 Windows 後再升級。
zhcn.FoldersBusy=无法核对旧个人版的文件夹入口。请保留设置和备份，在原账户中将文件夹交还给 Windows 后再升级。
en.MigrateFailed=Could not migrate the previous Arke logon task. Check Task Scheduler and run Setup again from your normal desktop.
en.PriorTitle=Arke needs to migrate from a per-user installation
en.PriorUser=This version installs for all users. Back up your settings and connection details. Uninstall only the per-user copy of Arke, choose to keep settings, then run Setup again. Saved passwords and the search index may be removed. Nothing has been uninstalled.
en.BothScopes=Both installation types were found. Keep the all-users copy.
en.OpenApps=Open installed apps
en.OpenGuide=View migration guide
en.Later=Not now
en.ScopeError=Could not check the original user's installation. Run Setup again from that user's desktop.
en.WrongDir=Limen is already installed for all users. Update it in its registered folder. If the installation record is incomplete, repair the existing installation first.
en.Busy=Limen is still in use. Finish any file operations, exit Limen and retry.
en.RunningTitle=Limen is in use
en.RunningBody=Close the installed app and its background process for this account? Setup will wait for file operations to finish. Cancelling now leaves the app and files untouched.
en.QuitAndInstall=Exit and install
en.CancelSetup=Cancel installation
en.RemovalBlocked=Uninstall paused. Sign in to an administrator's own desktop. Use Limen Recovery to check the program and return folder handling in each affected account. Keep those accounts signed in and retry. If files are missing, repair the installation first.
en.UnsafePath=Use the default location or a new folder on a fixed local drive under an existing protected parent. Avoid links, shared writable folders and unrelated files.
en.KeepSettings=Keep Limen settings, workspaces, local data and saved sign-ins? Choose No to remove them for this account.
#if ZhTw
zhtw.EditionName=Limen
zhtw.SetupTagline=用分頁和分割窗格整理檔案
zhtw.FirstVersion=版本 %1，將為這部電腦的所有使用者安裝。
zhtw.SameVersion=已安裝 %1，修復時會保留你的設定。
zhtw.NewerVersion=已安裝較新版本 %1，無法安裝 %2。
zhtw.UnknownVersion=無法確認已安裝的版本。請檢查安裝記錄後重試。
zhtw.InstallNow=立即安裝
zhtw.UpgradeNow=立即更新
zhtw.RepairNow=修復安裝
zhtw.InstallLocation=安裝位置
zhtw.SetupCaption=Limen 安裝
zhtw.LocationSeparator=：
zhtw.ChangeLocation=變更
zhtw.FolderTitle=變更安裝位置
zhtw.DefaultLocation=還原預設位置
zhtw.DesktopChoice=建立桌面捷徑
zhtw.UpgradeFrom=將從 %1 更新至 %2，保留原有設定。
zhtw.ExitNotice=繼續安裝會關閉目前帳戶的 Limen 視窗及背景程式。%n若有檔案正在傳輸，會等傳輸完成後再結束。
zhtw.RepairingLimen=正在修復 Limen…
zhtw.StageWait=正在等待 Limen 安全結束…
zhtw.InstallDone=Limen 已安裝
zhtw.UpgradeDone=Limen 已更新
zhtw.RepairDone=Limen 已修復
zhtw.InstalledVersion=已安裝 %1，可以開始使用了。
zhtw.UpdatedVersion=已更新至 %1，保留原有設定。
zhtw.RepairedVersion=已修復 %1，保留原有設定。
zhtw.OpenAfter=完成後開啟 Limen
zhtw.UpdatingLimen=正在更新 Limen…
zhtw.InstallingLimen=正在安裝 Limen…
zhtw.StageFiles=正在準備檔案
zhtw.StageCheck=正在檢查新版能否啟動
zhtw.StageReplace=正在備份並套用新版本
zhtw.StageFinish=正在完成安裝
zhtw.SelfTestFailed=無法驗證新程式，安裝已中止。請檢查安裝來源、磁碟空間和安全軟體的提示。
zhtw.MigrateFailed=無法遷移舊版 Arke 的登入工作。請檢查工作排程器，從一般桌面重新執行安裝程式。
zhtw.PriorTitle=需要遷移舊版 Arke
zhtw.PriorUser=新版為所有使用者安裝。請先備份設定和連線資訊，僅解除安裝「僅供目前使用者使用」的 Arke，選擇保留設定，再重新執行安裝程式。解除安裝可能移除已儲存的密碼和搜尋索引。目前尚未解除安裝。
zhtw.BothScopes=偵測到兩種安裝方式，請保留為所有使用者安裝的版本。
zhtw.OpenApps=開啟已安裝的應用程式
zhtw.OpenGuide=檢視遷移說明
zhtw.Later=稍後處理
zhtw.ScopeError=無法確認原使用者的安裝記錄。請從原使用者的桌面重新執行安裝程式。
zhtw.WrongDir=已為所有使用者安裝 Limen。請在原安裝目錄更新。若安裝記錄不完整，請先修復原安裝。
zhtw.Busy=Limen 仍在使用中。請等檔案操作完成，結束 Limen 後重試。
zhtw.RunningTitle=Limen 正在執行
zhtw.RunningBody=是否結束目前帳戶的 Limen 視窗與背景程式並繼續安裝？安裝程式會等待檔案操作完成。現在取消會保留程式與檔案的原有狀態。
zhtw.QuitAndInstall=結束並安裝
zhtw.CancelSetup=取消安裝
zhtw.RemovalBlocked=已暫停解除安裝。請在各受影響帳戶中用 Limen Recovery 核對程式並還原資料夾入口，保留登入狀態。再從系統管理員自己的桌面重試。如有檔案缺失，請先修復安裝。
zhtw.UnsafePath=請使用預設位置，或在本機固定磁碟上已有的受保護目錄下新建專用資料夾。請避開連結、一般使用者可改寫的位置和含有其他檔案的目錄。
zhtw.KeepSettings=保留 Limen 的設定、收藏、工作區、本機資料及已儲存的連線密碼嗎？選擇「否」會刪除目前帳戶的這些資料。
#endif
#if ZhCn
zhcn.EditionName=Limen
zhcn.SetupTagline=用标签页和分栏整理文件
zhcn.FirstVersion=版本 %1，将为这台电脑上的所有用户安装。
zhcn.SameVersion=已安装 %1，修复时会保留你的设置。
zhcn.NewerVersion=已安装更高版本 %1，无法安装 %2。
zhcn.UnknownVersion=无法确认已安装的版本。请检查安装记录后重试。
zhcn.InstallNow=立即安装
zhcn.UpgradeNow=立即更新
zhcn.RepairNow=修复安装
zhcn.InstallLocation=安装位置
zhcn.SetupCaption=Limen 安装
zhcn.LocationSeparator=：
zhcn.ChangeLocation=更改
zhcn.FolderTitle=更改安装位置
zhcn.DefaultLocation=恢复默认位置
zhcn.DesktopChoice=创建桌面快捷方式
zhcn.UpgradeFrom=将从 %1 更新到 %2，保留现有设置。
zhcn.ExitNotice=继续安装将关闭当前账户的 Limen 窗口和后台程序。%n若有文件正在传输，会等传输完成后再退出。
zhcn.RepairingLimen=正在修复 Limen…
zhcn.StageWait=正在等待 Limen 安全退出…
zhcn.InstallDone=Limen 已安装
zhcn.UpgradeDone=Limen 已更新
zhcn.RepairDone=Limen 已修复
zhcn.InstalledVersion=已安装 %1，可以开始使用了。
zhcn.UpdatedVersion=已更新到 %1，原有设置已保留。
zhcn.RepairedVersion=已修复 %1，原有设置已保留。
zhcn.OpenAfter=完成后打开 Limen
zhcn.UpdatingLimen=正在更新 Limen…
zhcn.InstallingLimen=正在安装 Limen…
zhcn.StageFiles=正在准备文件
zhcn.StageCheck=正在检查新版能否启动
zhcn.StageReplace=正在备份并应用新版本
zhcn.StageFinish=正在完成安装
zhcn.SelfTestFailed=未能验证新程序，安装已中止。请检查安装来源、磁盘空间和安全软件的提示。
zhcn.MigrateFailed=无法迁移旧版 Arke 的登录任务。请检查任务计划程序，从普通桌面重新运行安装程序。
zhcn.PriorTitle=需要迁移旧版 Arke
zhcn.PriorUser=新版为所有用户安装。请先备份设置和连接信息，只卸载“仅为当前用户安装”的 Arke，选择保留设置，再重新运行安装包。卸载可能移除已保存的密码和搜索索引。目前尚未卸载任何程序。
zhcn.BothScopes=检测到两种安装方式，请保留为所有用户安装的版本。
zhcn.OpenApps=打开已安装的应用
zhcn.OpenGuide=查看迁移说明
zhcn.Later=稍后处理
zhcn.ScopeError=无法确认原用户的安装记录。请从原用户的桌面重新运行安装程序。
zhcn.WrongDir=已为所有用户安装 Limen，请在原目录更新。如果安装记录不完整，请先修复原安装。
zhcn.Busy=Limen 仍在使用中。请等文件操作完成，退出 Limen 后重试。
zhcn.RunningTitle=Limen 正在运行
zhcn.RunningBody=是否退出当前账户的 Limen 窗口和后台程序并继续安装？安装程序会等待文件操作完成。现在取消会保留程序和文件的原有状态。
zhcn.QuitAndInstall=退出并安装
zhcn.CancelSetup=取消安装
zhcn.RemovalBlocked=已暂停卸载。请在各受影响账户中用 Limen Recovery 核对程序并还原文件夹入口，保持登录。再从管理员自己的桌面重试。如有文件缺失，请先修复安装。
zhcn.UnsafePath=请使用默认位置，或在本地固定磁盘上已有的受保护目录下新建专用文件夹。请避开链接、普通用户可改写的位置和含有其他文件的目录。
zhcn.KeepSettings=保留 Limen 的设置、收藏、工作区、本地数据和已保存的连接密码吗？选择“否”会删除当前账户的这些数据。
#endif
#if LangJa
ja.SetupTagline=タブと分割表示でファイルを並べて整理
ja.FirstVersion=バージョン %1   ·   すべてのユーザー
ja.SameVersion=%1 がインストールされています。修復しても設定は保持されます。
ja.NewerVersion=インストール済みの %1 よりも古い %2 には戻せません。
ja.UnknownVersion=インストール済みのバージョンを確認できません。インストール情報をご確認ください。
ja.InstallNow=Limen をインストール
ja.UpgradeNow=Limen を更新
ja.RepairNow=Limen を修復
ja.InstallLocation=インストール先
ja.SetupCaption=Limen セットアップ
ja.LocationSeparator=：
ja.ChangeLocation=変更
ja.FolderTitle=インストール先を変更
ja.DefaultLocation=既定の場所に戻す
ja.DesktopChoice=デスクトップにショートカットを作成
ja.UpgradeFrom=設定を保持して %1 から %2 に更新します。
ja.RunningTitle=Limen は実行中です
ja.ExitNotice=このアカウントの Limen のウィンドウとバックグラウンド処理を終了します。%nファイルの転送が完了するまで待機します。
ja.QuitAndInstall=終了してインストール
ja.CancelSetup=インストールを中止
ja.RepairingLimen=Limen を修復中…
ja.UpdatingLimen=Limen を更新中…
ja.InstallingLimen=Limen をインストール中…
ja.StageWait=Limen の終了を待っています…
ja.StageFiles=ファイルを準備しています
ja.StageCheck=新しいバージョンの起動を確認しています
ja.StageReplace=バックアップを作成して更新を適用しています
ja.StageFinish=最終処理を行っています
ja.InstallDone=Limen をインストールしました
ja.UpgradeDone=Limen を更新しました
ja.RepairDone=Limen を修復しました
ja.InstalledVersion=バージョン %1 を使用できます。
ja.UpdatedVersion=%1 に更新しました。設定は保持されています。
ja.RepairedVersion=%1 を修復しました。設定は保持されています。
ja.OpenAfter=完了後に Limen を開く
ja.UnsafePath=既定の場所か、固定ディスク上の保護されたフォルダーにある空の専用フォルダーを選択してください。
ja.KeepSettings=次回のために、Limen の設定、ピン留めしたフォルダー、ワークスペースを保持しますか？
#endif
#if LangDe
de.SetupTagline=Dateien in Tabs und geteilten Ansichten organisieren
de.FirstVersion=Version %1   ·   Für alle Benutzer
de.SameVersion=Version %1 ist installiert. Die Reparatur behält Ihre Einstellungen bei.
de.NewerVersion=Version %1 ist installiert. Ein Wechsel zurück auf %2 ist nicht möglich.
de.UnknownVersion=Installierte Version unbekannt. Prüfen Sie die Installationsdaten.
de.InstallNow=Limen installieren
de.UpgradeNow=Limen aktualisieren
de.RepairNow=Limen reparieren
de.InstallLocation=Installationsordner
de.SetupCaption=Limen Setup
de.LocationSeparator=:
de.ChangeLocation=Ändern
de.FolderTitle=Installationsordner ändern
de.DefaultLocation=Standardordner
de.DesktopChoice=Desktopverknüpfung erstellen
de.UpgradeFrom=Von %1 auf %2 aktualisieren. Ihre Einstellungen bleiben erhalten.
de.RunningTitle=Limen wird ausgeführt
de.ExitNotice=Setup schließt die Fenster und Hintergrundprozesse dieses Kontos.%nLaufende Dateiübertragungen werden zuerst abgeschlossen.
de.QuitAndInstall=Beenden und installieren
de.CancelSetup=Installation abbrechen
de.RepairingLimen=Limen wird repariert…
de.UpdatingLimen=Limen wird aktualisiert…
de.InstallingLimen=Limen wird installiert…
de.StageWait=Warten auf das Beenden von Limen…
de.StageFiles=Dateien werden vorbereitet
de.StageCheck=Start der neuen Version wird geprüft
de.StageReplace=Sicherung und Aktualisierung laufen
de.StageFinish=Installation wird abgeschlossen
de.InstallDone=Limen wurde installiert
de.UpgradeDone=Limen wurde aktualisiert
de.RepairDone=Limen wurde repariert
de.InstalledVersion=Version %1 ist einsatzbereit.
de.UpdatedVersion=Auf %1 aktualisiert. Ihre Einstellungen bleiben erhalten.
de.RepairedVersion=%1 repariert. Ihre Einstellungen bleiben erhalten.
de.OpenAfter=Limen nach Abschluss öffnen
de.UnsafePath=Wählen Sie den Standardordner oder einen leeren Ordner in einem geschützten Verzeichnis auf einer lokalen Festplatte.
de.KeepSettings=Sollen Ihre Limen-Einstellungen, angehefteten Ordner und Arbeitsbereiche für das nächste Mal behalten werden?
#endif
#if LangEs
es.SetupTagline=Organiza archivos con pestañas y paneles divididos
es.FirstVersion=Versión %1   ·   Todos los usuarios
es.SameVersion=Ya tienes la versión %1. La reparación conservará tus ajustes.
es.NewerVersion=Ya tienes la versión %1. No se puede instalar una versión anterior como la %2.
es.UnknownVersion=No se pudo verificar la versión instalada. Revisa los datos de instalación.
es.InstallNow=Instalar Limen
es.UpgradeNow=Actualizar Limen
es.RepairNow=Reparar Limen
es.InstallLocation=Carpeta de instalación
es.SetupCaption=Instalación de Limen
es.LocationSeparator=:
es.ChangeLocation=Cambiar
es.FolderTitle=Cambiar carpeta de instalación
es.DefaultLocation=Restaurar ubicación
es.DesktopChoice=Crear acceso en el escritorio
es.UpgradeFrom=Se actualizará de %1 a %2. Se conservará la configuración.
es.RunningTitle=Limen está en uso
es.ExitNotice=Se cerrarán las ventanas y los procesos de Limen de esta cuenta.%nSe esperará a que terminen las transferencias de archivos.
es.QuitAndInstall=Cerrar e instalar
es.CancelSetup=Cancelar instalación
es.RepairingLimen=Reparando Limen…
es.UpdatingLimen=Actualizando Limen…
es.InstallingLimen=Instalando Limen…
es.StageWait=Esperando a que se cierre Limen…
es.StageFiles=Preparando los archivos
es.StageCheck=Comprobando que se inicia la nueva versión
es.StageReplace=Creando una copia y aplicando la nueva versión
es.StageFinish=Finalizando la instalación
es.InstallDone=Limen se ha instalado
es.UpgradeDone=Limen se ha actualizado
es.RepairDone=Limen se ha reparado
es.InstalledVersion=La versión %1 está lista.
es.UpdatedVersion=Se ha actualizado a %1. Tu configuración se ha conservado.
es.RepairedVersion=Se ha reparado %1. Tu configuración se ha conservado.
es.OpenAfter=Abrir Limen al finalizar
es.UnsafePath=Elige la ubicación predeterminada o una carpeta vacía dentro de un directorio protegido en un disco local fijo.
es.KeepSettings=¿Quieres conservar la configuración de Limen, las carpetas ancladas y los espacios de trabajo para la próxima vez?
#endif
#if LangPtBr
ptbr.SetupTagline=Organize arquivos em abas e painéis lado a lado
ptbr.FirstVersion=Versão %1   ·   Todos os usuários
ptbr.SameVersion=A versão %1 está instalada. O reparo manterá suas configurações.
ptbr.NewerVersion=A versão %1 está instalada. Não é possível voltar para a versão %2.
ptbr.UnknownVersion=Não foi possível verificar a versão instalada. Confira os dados da instalação.
ptbr.InstallNow=Instalar Limen
ptbr.UpgradeNow=Atualizar Limen
ptbr.RepairNow=Reparar Limen
ptbr.InstallLocation=Pasta de instalação
ptbr.SetupCaption=Instalação do Limen
ptbr.LocationSeparator=:
ptbr.ChangeLocation=Alterar
ptbr.FolderTitle=Alterar pasta de instalação
ptbr.DefaultLocation=Restaurar local padrão
ptbr.DesktopChoice=Criar atalho na área de trabalho
ptbr.UpgradeFrom=Atualização de %1 para %2. Suas configurações serão mantidas.
ptbr.RunningTitle=Limen está em execução
ptbr.ExitNotice=As janelas e os processos do Limen desta conta serão fechados.%nAs transferências de arquivos terminarão primeiro.
ptbr.QuitAndInstall=Fechar e instalar
ptbr.CancelSetup=Cancelar instalação
ptbr.RepairingLimen=Reparando o Limen…
ptbr.UpdatingLimen=Atualizando o Limen…
ptbr.InstallingLimen=Instalando o Limen…
ptbr.StageWait=Aguardando o encerramento do Limen…
ptbr.StageFiles=Preparando arquivos
ptbr.StageCheck=Verificando a inicialização da nova versão
ptbr.StageReplace=Fazendo backup e aplicando a nova versão
ptbr.StageFinish=Finalizando a instalação
ptbr.InstallDone=Limen instalado
ptbr.UpgradeDone=Limen atualizado
ptbr.RepairDone=Limen reparado
ptbr.InstalledVersion=A versão %1 está pronta para uso.
ptbr.UpdatedVersion=Atualizado para %1. Suas configurações foram mantidas.
ptbr.RepairedVersion=Versão %1 reparada. Suas configurações foram mantidas.
ptbr.OpenAfter=Abrir o Limen ao concluir
ptbr.UnsafePath=Use o local padrão ou uma pasta vazia em um diretório protegido de um disco fixo local.
ptbr.KeepSettings=Manter as configurações do Limen, as pastas fixadas e os espaços de trabalho para a próxima vez?
#endif
#if LangRu
ru.SetupTagline=Упорядочивайте файлы во вкладках и на двух панелях
ru.FirstVersion=Версия %1   ·   Для всех пользователей
ru.SameVersion=Установлена версия %1. При восстановлении настройки сохранятся.
ru.NewerVersion=Установлена версия %1. Переход на более раннюю версию %2 невозможен.
ru.UnknownVersion=Не удалось определить версию. Проверьте сведения об установке.
ru.InstallNow=Установить Limen
ru.UpgradeNow=Обновить Limen
ru.RepairNow=Восстановить Limen
ru.InstallLocation=Папка установки
ru.SetupCaption=Установка Limen
ru.LocationSeparator=:
ru.ChangeLocation=Изменить
ru.FolderTitle=Изменить папку установки
ru.DefaultLocation=Вернуть исходный путь
ru.DesktopChoice=Ярлык на рабочем столе
ru.UpgradeFrom=Обновление с %1 до %2 с сохранением настроек.
ru.RunningTitle=Limen запущен
ru.ExitNotice=Установщик закроет окна и фоновые процессы Limen этой учётной записи.%nСначала завершится передача файлов.
ru.QuitAndInstall=Закрыть и установить
ru.CancelSetup=Отменить установку
ru.RepairingLimen=Восстановление Limen…
ru.UpdatingLimen=Обновление Limen…
ru.InstallingLimen=Установка Limen…
ru.StageWait=Ожидание закрытия Limen…
ru.StageFiles=Подготовка файлов
ru.StageCheck=Проверка запуска новой версии
ru.StageReplace=Создание резервной копии и установка новой версии
ru.StageFinish=Завершение установки
ru.InstallDone=Limen установлен
ru.UpgradeDone=Limen обновлён
ru.RepairDone=Limen восстановлен
ru.InstalledVersion=Версия %1 готова к работе.
ru.UpdatedVersion=Версия обновлена до %1. Настройки сохранены.
ru.RepairedVersion=Версия %1 восстановлена. Настройки сохранены.
ru.OpenAfter=Открыть Limen после завершения
ru.UnsafePath=Выберите стандартный путь или пустую папку в защищённом каталоге на локальном несъёмном диске.
ru.KeepSettings=Сохранить параметры Limen, закреплённые папки и рабочие области для следующего раза?
#endif
#if LangFr
fr.SetupTagline=Organisez vos fichiers avec des onglets et des volets côte à côte
fr.FirstVersion=Version %1   ·   Tous les utilisateurs
fr.SameVersion=La version %1 est installée. La réparation conserve vos réglages.
fr.NewerVersion=La version %1 est installée. Impossible de revenir à la version %2.
fr.UnknownVersion=Version installée inconnue. Vérifiez les informations d’installation.
fr.InstallNow=Installer Limen
fr.UpgradeNow=Mettre à jour Limen
fr.RepairNow=Réparer Limen
fr.InstallLocation=Dossier d’installation
fr.SetupCaption=Installation de Limen
fr.LocationSeparator=:
fr.ChangeLocation=Modifier
fr.FolderTitle=Modifier le dossier d’installation
fr.DefaultLocation=Emplacement par défaut
fr.DesktopChoice=Créer un raccourci sur le bureau
fr.UpgradeFrom=Mise à jour de %1 vers %2 en conservant vos paramètres.
fr.RunningTitle=Limen est en cours d’utilisation
fr.ExitNotice=Les fenêtres et processus de Limen de ce compte vont se fermer.%nLes transferts de fichiers se termineront d’abord.
fr.QuitAndInstall=Fermer et installer
fr.CancelSetup=Annuler l’installation
fr.RepairingLimen=Réparation de Limen…
fr.UpdatingLimen=Mise à jour de Limen…
fr.InstallingLimen=Installation de Limen…
fr.StageWait=En attente de la fermeture de Limen…
fr.StageFiles=Préparation des fichiers
fr.StageCheck=Vérification du lancement de la nouvelle version
fr.StageReplace=Sauvegarde et application de la nouvelle version
fr.StageFinish=Fin de l’installation
fr.InstallDone=Limen a été installé
fr.UpgradeDone=Limen a été mis à jour
fr.RepairDone=Limen a été réparé
fr.InstalledVersion=La version %1 est prête.
fr.UpdatedVersion=Mise à jour vers %1. Vos paramètres ont été conservés.
fr.RepairedVersion=Version %1 réparée. Vos paramètres ont été conservés.
fr.OpenAfter=Ouvrir Limen à la fin
fr.UnsafePath=Choisissez le dossier par défaut ou un dossier vide dans un répertoire protégé sur un disque fixe local.
fr.KeepSettings=Conserver les paramètres d'Limen, les dossiers épinglés et les espaces de travail pour la prochaine fois ?
#endif
#if LangKo
ko.SetupTagline=탭과 분할 화면에서 파일을 나란히 정리하세요
ko.FirstVersion=버전 %1   ·   모든 사용자
ko.SameVersion=%1 버전이 설치되어 있습니다. 복구해도 설정은 유지됩니다.
ko.NewerVersion=이미 %1 버전이 설치되어 있어 이전 버전인 %2 버전은 설치할 수 없습니다.
ko.UnknownVersion=설치된 버전을 확인할 수 없습니다. 설치 정보를 확인하세요.
ko.InstallNow=Limen 설치
ko.UpgradeNow=Limen 업데이트
ko.RepairNow=Limen 복구
ko.InstallLocation=설치 위치
ko.SetupCaption=Limen 설치
ko.LocationSeparator=:
ko.ChangeLocation=변경
ko.FolderTitle=설치 위치 변경
ko.DefaultLocation=기본 위치로 복원
ko.DesktopChoice=바탕 화면에 바로 가기 만들기
ko.UpgradeFrom=설정을 유지하고 %1에서 %2 버전으로 업데이트합니다.
ko.RunningTitle=Limen 실행 중
ko.ExitNotice=이 계정의 Limen 창과 백그라운드 프로세스를 종료합니다.%n진행 중인 파일 전송이 끝날 때까지 기다립니다.
ko.QuitAndInstall=종료 후 설치
ko.CancelSetup=설치 취소
ko.RepairingLimen=Limen 복구 중…
ko.UpdatingLimen=Limen 업데이트 중…
ko.InstallingLimen=Limen 설치 중…
ko.StageWait=Limen이 종료되기를 기다리는 중…
ko.StageFiles=파일 준비 중
ko.StageCheck=새 버전 시작 확인 중
ko.StageReplace=백업 및 새 버전 적용 중
ko.StageFinish=설치 마무리 중
ko.InstallDone=Limen 설치 완료
ko.UpgradeDone=Limen 업데이트 완료
ko.RepairDone=Limen 복구 완료
ko.InstalledVersion=%1 버전을 사용할 수 있습니다.
ko.UpdatedVersion=%1 버전으로 업데이트했습니다. 기존 설정은 유지됩니다.
ko.RepairedVersion=%1 버전을 복구했습니다. 기존 설정은 유지됩니다.
ko.OpenAfter=완료 후 Limen 열기
ko.UnsafePath=기본 위치 또는 로컬 고정 디스크의 보호된 디렉터리 아래에 있는 비어 있는 전용 폴더를 선택하세요.
ko.KeepSettings=다음에 사용할 수 있도록 Limen 설정, 고정한 폴더, 작업 영역을 보관하시겠습니까?
#endif
#if LangTh
th.SetupTagline=จัดระเบียบไฟล์ด้วยแท็บและมุมมองแบ่งหน้าต่าง
th.FirstVersion=เวอร์ชัน %1   ·   สำหรับผู้ใช้ทุกคน
th.SameVersion=ติดตั้งเวอร์ชัน %1 แล้ว การซ่อมแซมจะเก็บการตั้งค่าไว้
th.NewerVersion=ติดตั้งเวอร์ชัน %1 แล้ว ไม่สามารถย้อนกลับไปใช้เวอร์ชัน %2 ได้
th.UnknownVersion=ตรวจสอบเวอร์ชันที่ติดตั้งไม่ได้ โปรดตรวจสอบข้อมูลการติดตั้ง
th.InstallNow=ติดตั้ง Limen
th.UpgradeNow=อัปเดต Limen
th.RepairNow=ซ่อมแซม Limen
th.InstallLocation=ตำแหน่งติดตั้ง
th.SetupCaption=ติดตั้ง Limen
th.LocationSeparator=:
th.ChangeLocation=เปลี่ยน
th.FolderTitle=เปลี่ยนตำแหน่งติดตั้ง
th.DefaultLocation=คืนค่าตำแหน่งเริ่มต้น
th.DesktopChoice=สร้างทางลัดบนเดสก์ท็อป
th.UpgradeFrom=อัปเดตจาก %1 เป็น %2 โดยเก็บการตั้งค่าเดิมไว้
th.RunningTitle=Limen กำลังทำงาน
th.ExitNotice=ระบบจะปิดหน้าต่างและกระบวนการเบื้องหลังของ Limen ในบัญชีนี้%nหากกำลังถ่ายโอนไฟล์ ระบบจะรอจนเสร็จก่อน
th.QuitAndInstall=ปิดแล้วติดตั้ง
th.CancelSetup=ยกเลิกการติดตั้ง
th.RepairingLimen=กำลังซ่อมแซม Limen…
th.UpdatingLimen=กำลังอัปเดต Limen…
th.InstallingLimen=กำลังติดตั้ง Limen…
th.StageWait=กำลังรอให้ Limen ปิด…
th.StageFiles=กำลังเตรียมไฟล์
th.StageCheck=กำลังตรวจสอบการเปิดเวอร์ชันใหม่
th.StageReplace=กำลังสำรองข้อมูลและใช้เวอร์ชันใหม่
th.StageFinish=กำลังดำเนินการขั้นสุดท้าย
th.InstallDone=ติดตั้ง Limen แล้ว
th.UpgradeDone=อัปเดต Limen แล้ว
th.RepairDone=ซ่อมแซม Limen แล้ว
th.InstalledVersion=เวอร์ชัน %1 พร้อมใช้งานแล้ว
th.UpdatedVersion=อัปเดตเป็น %1 และเก็บการตั้งค่าเดิมไว้แล้ว
th.RepairedVersion=ซ่อมแซมเวอร์ชัน %1 และเก็บการตั้งค่าเดิมไว้แล้ว
th.OpenAfter=เปิด Limen เมื่อเสร็จสิ้น
th.UnsafePath=เลือกตำแหน่งเริ่มต้นหรือโฟลเดอร์ว่างในไดเรกทอรีที่มีการป้องกันบนดิสก์ภายในเครื่อง
th.KeepSettings=เก็บการตั้งค่า Limen โฟลเดอร์ที่ปักหมุด และพื้นที่ทำงานไว้สำหรับครั้งถัดไปหรือไม่
#endif
#if LangVi
vi.SetupTagline=Sắp xếp tệp bằng các thẻ và ngăn đặt cạnh nhau
vi.FirstVersion=Phiên bản %1   ·   Tất cả người dùng
vi.SameVersion=Đã cài phiên bản %1. Việc sửa chữa sẽ giữ nguyên thiết lập.
vi.NewerVersion=Đã cài bản %1. Không thể quay về phiên bản cũ hơn là %2.
vi.UnknownVersion=Không xác định được phiên bản đã cài. Hãy kiểm tra thông tin cài đặt.
vi.InstallNow=Cài đặt Limen
vi.UpgradeNow=Cập nhật Limen
vi.RepairNow=Sửa chữa Limen
vi.InstallLocation=Thư mục cài đặt
vi.SetupCaption=Cài đặt Limen
vi.LocationSeparator=:
vi.ChangeLocation=Đổi
vi.FolderTitle=Đổi thư mục cài đặt
vi.DefaultLocation=Khôi phục mặc định
vi.DesktopChoice=Tạo lối tắt trên màn hình
vi.UpgradeFrom=Cập nhật từ %1 lên %2 và giữ nguyên các tùy chọn.
vi.RunningTitle=Limen đang chạy
vi.ExitNotice=Trình cài đặt sẽ đóng các cửa sổ và tiến trình nền của Limen trong tài khoản này.%nQuá trình truyền tệp sẽ hoàn tất trước khi đóng.
vi.QuitAndInstall=Thoát và cài đặt
vi.CancelSetup=Hủy cài đặt
vi.RepairingLimen=Đang sửa chữa Limen…
vi.UpdatingLimen=Đang cập nhật Limen…
vi.InstallingLimen=Đang cài đặt Limen…
vi.StageWait=Đang chờ Limen đóng…
vi.StageFiles=Đang chuẩn bị tệp
vi.StageCheck=Đang kiểm tra khả năng khởi động phiên bản mới
vi.StageReplace=Đang sao lưu và áp dụng phiên bản mới
vi.StageFinish=Đang hoàn tất cài đặt
vi.InstallDone=Đã cài đặt Limen
vi.UpgradeDone=Đã cập nhật Limen
vi.RepairDone=Đã sửa chữa Limen
vi.InstalledVersion=Phiên bản %1 đã sẵn sàng.
vi.UpdatedVersion=Đã cập nhật lên %1 và giữ nguyên các tùy chọn.
vi.RepairedVersion=Đã sửa chữa phiên bản %1 và giữ nguyên các tùy chọn.
vi.OpenAfter=Mở Limen khi hoàn tất
vi.UnsafePath=Chọn vị trí mặc định hoặc một thư mục trống trong thư mục được bảo vệ trên ổ đĩa cố định cục bộ.
vi.KeepSettings=Giữ lại cài đặt Limen, các thư mục đã ghim và không gian làm việc cho lần sau?
#endif
#if LangIt
it.SetupTagline=Organizza i file con schede e riquadri affiancati
it.FirstVersion=Versione %1   ·   Tutti gli utenti
it.SameVersion=È installata la versione %1. Il ripristino manterrà le impostazioni.
it.NewerVersion=È installata la versione %1. Non è possibile tornare alla versione %2.
it.UnknownVersion=Impossibile verificare la versione installata. Controlla i dati di installazione.
it.InstallNow=Installa Limen
it.UpgradeNow=Aggiorna Limen
it.RepairNow=Ripristina Limen
it.InstallLocation=Cartella di installazione
it.SetupCaption=Installazione di Limen
it.LocationSeparator=:
it.ChangeLocation=Cambia
it.FolderTitle=Cambia cartella di installazione
it.DefaultLocation=Ripristina percorso
it.DesktopChoice=Crea un collegamento sul desktop
it.UpgradeFrom=Aggiornamento da %1 a %2 mantenendo le impostazioni.
it.RunningTitle=Limen è in esecuzione
it.ExitNotice=Verranno chiusi finestre e processi di Limen di questo account.%nIl programma attenderà la fine dei trasferimenti di file.
it.QuitAndInstall=Chiudi e installa
it.CancelSetup=Annulla installazione
it.RepairingLimen=Riparazione di Limen…
it.UpdatingLimen=Aggiornamento di Limen…
it.InstallingLimen=Installazione di Limen…
it.StageWait=In attesa della chiusura di Limen…
it.StageFiles=Preparazione dei file
it.StageCheck=Verifica dell’avvio della nuova versione
it.StageReplace=Backup e applicazione della nuova versione
it.StageFinish=Completamento dell’installazione
it.InstallDone=Limen è installato
it.UpgradeDone=Limen è aggiornato
it.RepairDone=Limen è stato riparato
it.InstalledVersion=La versione %1 è pronta.
it.UpdatedVersion=Aggiornamento a %1 completato. Impostazioni mantenute.
it.RepairedVersion=Versione %1 riparata. Impostazioni mantenute.
it.OpenAfter=Apri Limen al termine
it.UnsafePath=Usa il percorso predefinito o una cartella vuota all’interno di una directory protetta su un disco fisso locale.
it.KeepSettings=Mantenere le impostazioni di Limen, le cartelle fissate e le aree di lavoro per la prossima volta?
#endif
#if LangPl
pl.SetupTagline=Porządkuj pliki na kartach i w sąsiednich panelach
pl.FirstVersion=Wersja %1   ·   Wszyscy użytkownicy
pl.SameVersion=Zainstalowano wersję %1. Naprawa zachowa ustawienia.
pl.NewerVersion=Zainstalowano wersję %1. Nie można wrócić do starszej wersji %2.
pl.UnknownVersion=Nie można ustalić wersji programu. Sprawdź informacje o instalacji.
pl.InstallNow=Zainstaluj Limen
pl.UpgradeNow=Zaktualizuj Limen
pl.RepairNow=Napraw Limen
pl.InstallLocation=Folder instalacji
pl.SetupCaption=Instalator Limen
pl.LocationSeparator=:
pl.ChangeLocation=Zmień
pl.FolderTitle=Zmień folder instalacji
pl.DefaultLocation=Przywróć domyślny folder
pl.DesktopChoice=Utwórz skrót na pulpicie
pl.UpgradeFrom=Aktualizacja z %1 do %2 z zachowaniem ustawień.
pl.RunningTitle=Limen jest uruchomiony
pl.ExitNotice=Instalator zamknie okna i procesy Limen na tym koncie.%nNajpierw poczeka na zakończenie przesyłania plików.
pl.QuitAndInstall=Zamknij i zainstaluj
pl.CancelSetup=Anuluj instalację
pl.RepairingLimen=Naprawianie Limen…
pl.UpdatingLimen=Aktualizowanie Limen…
pl.InstallingLimen=Instalowanie Limen…
pl.StageWait=Oczekiwanie na zamknięcie Limen…
pl.StageFiles=Przygotowywanie plików
pl.StageCheck=Sprawdzanie uruchamiania nowej wersji
pl.StageReplace=Tworzenie kopii i wdrażanie nowej wersji
pl.StageFinish=Kończenie instalacji
pl.InstallDone=Zainstalowano Limen
pl.UpgradeDone=Zaktualizowano Limen
pl.RepairDone=Naprawiono Limen
pl.InstalledVersion=Wersja %1 jest gotowa do użycia.
pl.UpdatedVersion=Zaktualizowano do %1. Ustawienia zostały zachowane.
pl.RepairedVersion=Naprawiono wersję %1. Ustawienia zostały zachowane.
pl.OpenAfter=Otwórz Limen po zakończeniu
pl.UnsafePath=Wybierz domyślną lokalizację lub pusty folder w chronionym katalogu na lokalnym dysku stałym.
pl.KeepSettings=Zachować ustawienia Limen, przypięte foldery i obszary robocze na następny raz?
#endif
#if LangUk
uk.SetupTagline=Упорядковуйте файли у вкладках і суміжних панелях
uk.FirstVersion=Версія %1   ·   Для всіх користувачів
uk.SameVersion=Встановлено версію %1. Після відновлення налаштування збережуться.
uk.NewerVersion=Встановлено версію %1. Повернутися до попередньої версії %2 неможливо.
uk.UnknownVersion=Не вдалося визначити версію. Перевірте відомості про встановлення.
uk.InstallNow=Встановити Limen
uk.UpgradeNow=Оновити Limen
uk.RepairNow=Відновити Limen
uk.InstallLocation=Папка встановлення
uk.SetupCaption=Встановлення Limen
uk.LocationSeparator=:
uk.ChangeLocation=Змінити
uk.FolderTitle=Змінити папку встановлення
uk.DefaultLocation=Типове розташування
uk.DesktopChoice=Створити ярлик на робочому столі
uk.UpgradeFrom=Оновлення з %1 до %2 зі збереженням налаштувань.
uk.RunningTitle=Limen працює
uk.ExitNotice=Інсталятор закриє вікна та фонові процеси Limen цього облікового запису.%nСпершу він дочекається завершення передавання файлів.
uk.QuitAndInstall=Закрити й установити
uk.CancelSetup=Скасувати встановлення
uk.RepairingLimen=Відновлення Limen…
uk.UpdatingLimen=Оновлення Limen…
uk.InstallingLimen=Встановлення Limen…
uk.StageWait=Очікування закриття Limen…
uk.StageFiles=Підготовка файлів
uk.StageCheck=Перевірка запуску нової версії
uk.StageReplace=Резервне копіювання та застосування нової версії
uk.StageFinish=Завершення встановлення
uk.InstallDone=Limen встановлено
uk.UpgradeDone=Limen оновлено
uk.RepairDone=Limen відновлено
uk.InstalledVersion=Версія %1 готова до роботи.
uk.UpdatedVersion=Оновлено до %1. Налаштування збережено.
uk.RepairedVersion=Відновлено версію %1. Налаштування збережено.
uk.OpenAfter=Відкрити Limen після завершення
uk.UnsafePath=Виберіть типове розташування або порожню папку в захищеному каталозі на локальному незнімному диску.
uk.KeepSettings=Зберегти параметри Limen, закріплені папки та робочі області на наступний раз?
#endif
#if LangSk
sk.SetupTagline=Usporiadajte súbory na kartách a v paneloch vedľa seba
sk.FirstVersion=Verzia %1   ·   Všetci používatelia
sk.SameVersion=Je nainštalovaná verzia %1. Oprava zachová vaše nastavenia.
sk.NewerVersion=Je nainštalovaná verzia %1. Návrat na staršiu verziu %2 nie je možný.
sk.UnknownVersion=Nainštalovanú verziu sa nepodarilo overiť. Skontrolujte údaje o inštalácii.
sk.InstallNow=Inštalovať Limen
sk.UpgradeNow=Aktualizovať Limen
sk.RepairNow=Opraviť Limen
sk.InstallLocation=Priečinok inštalácie
sk.SetupCaption=Inštalácia Limen
sk.LocationSeparator=:
sk.ChangeLocation=Zmeniť
sk.FolderTitle=Zmeniť priečinok inštalácie
sk.DefaultLocation=Obnoviť predvolené
sk.DesktopChoice=Vytvoriť odkaz na ploche
sk.UpgradeFrom=Aktualizácia z %1 na %2 so zachovaním nastavení.
sk.RunningTitle=Limen je spustený
sk.ExitNotice=Inštalátor zavrie okná aj procesy Limen na pozadí tohto konta.%nPredtým počká na dokončenie prenosu súborov.
sk.QuitAndInstall=Ukončiť a nainštalovať
sk.CancelSetup=Zrušiť inštaláciu
sk.RepairingLimen=Opravuje sa Limen…
sk.UpdatingLimen=Aktualizuje sa Limen…
sk.InstallingLimen=Inštaluje sa Limen…
sk.StageWait=Čaká sa na ukončenie Limen…
sk.StageFiles=Pripravujú sa súbory
sk.StageCheck=Kontroluje sa spustenie novej verzie
sk.StageReplace=Zálohujú sa súbory a nasadzuje sa nová verzia
sk.StageFinish=Dokončuje sa inštalácia
sk.InstallDone=Limen je nainštalovaný
sk.UpgradeDone=Limen je aktualizovaný
sk.RepairDone=Limen je opravený
sk.InstalledVersion=Verzia %1 je pripravená.
sk.UpdatedVersion=Aktualizované na %1. Nastavenia sa zachovali.
sk.RepairedVersion=Verzia %1 bola opravená. Nastavenia sa zachovali.
sk.OpenAfter=Po dokončení otvoriť Limen
sk.UnsafePath=Vyberte predvolené umiestnenie alebo prázdny priečinok v chránenom adresári na lokálnom pevnom disku.
sk.KeepSettings=Ponechať nastavenia Limen, pripnuté priečinky a pracovné priestory na budúce?
#endif
#if LangCs
cs.SetupTagline=Uspořádejte soubory na kartách a v panelech vedle sebe
cs.FirstVersion=Verze %1   ·   Všichni uživatelé
cs.SameVersion=Je nainstalována verze %1. Oprava zachová vaše nastavení.
cs.NewerVersion=Je nainstalována verze %1. Návrat ke starší verzi %2 není možný.
cs.UnknownVersion=Nainstalovanou verzi nelze ověřit. Zkontrolujte údaje o instalaci.
cs.InstallNow=Nainstalovat Limen
cs.UpgradeNow=Aktualizovat Limen
cs.RepairNow=Opravit Limen
cs.InstallLocation=Instalační složka
cs.SetupCaption=Instalace Limen
cs.LocationSeparator=:
cs.ChangeLocation=Změnit
cs.FolderTitle=Změnit instalační složku
cs.DefaultLocation=Obnovit výchozí umístění
cs.DesktopChoice=Vytvořit zástupce na ploše
cs.UpgradeFrom=Aktualizace z %1 na %2 se zachováním nastavení.
cs.RunningTitle=Limen je spuštěný
cs.ExitNotice=Instalátor zavře okna a procesy Limen na pozadí tohoto účtu.%nNejprve počká na dokončení přenosu souborů.
cs.QuitAndInstall=Ukončit a nainstalovat
cs.CancelSetup=Zrušit instalaci
cs.RepairingLimen=Opravuje se Limen…
cs.UpdatingLimen=Aktualizuje se Limen…
cs.InstallingLimen=Instaluje se Limen…
cs.StageWait=Čeká se na ukončení Limen…
cs.StageFiles=Příprava souborů
cs.StageCheck=Kontrola spuštění nové verze
cs.StageReplace=Zálohování a nasazení nové verze
cs.StageFinish=Dokončování instalace
cs.InstallDone=Limen je nainstalovaný
cs.UpgradeDone=Limen je aktualizovaný
cs.RepairDone=Limen je opravený
cs.InstalledVersion=Verze %1 je připravena.
cs.UpdatedVersion=Aktualizováno na %1. Nastavení zůstala zachována.
cs.RepairedVersion=Verze %1 byla opravena. Nastavení zůstala zachována.
cs.OpenAfter=Po dokončení otevřít Limen
cs.UnsafePath=Vyberte výchozí umístění nebo prázdnou složku v chráněném adresáři na místním pevném disku.
cs.KeepSettings=Ponechat nastavení Limen, připnuté složky a pracovní prostory pro příště?
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Only this bundled copy checks the destination. Never probe it by running a file there.
Source: "{#SourceExe}"; DestName: "arke-setup-check.exe"; Flags: dontcopy
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\legal\TRADEMARK.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\legal\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\legal\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\desktop-menu.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\admin-preview.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\limen-recovery.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RecoveryExe}"; DestDir: "{app}"; DestName: "limen-recovery.exe"; Flags: ignoreversion
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "limen.exe.new"; Flags: ignoreversion; AfterInstall: PutNewIn

[UninstallDelete]
; Setup only knows limen.exe.new.
Type: files; Name: "{app}\limen.exe"
Type: files; Name: "{app}\limen.exe.sha256"
Type: files; Name: "{app}\limen.exe.kept"
Type: files; Name: "{app}\limen.exe.kept.sha256"

[Icons]
; The installed copy's AppUserModelID (`crates/platform/src/windows/app_id.rs`): pinned from
; these, Limen shares the taskbar button of its windows (#589).
Name: "{autoprograms}\Limen"; Filename: "{app}\limen.exe"; AppUserModelID: "LingRan1715.Limen"; Check: NeedsStartMenu
Name: "{autodesktop}\Limen"; Filename: "{app}\limen.exe"; AppUserModelID: "LingRan1715.Limen"; Check: NeedsDesktopLink

Name: "{autoprograms}\Limen Recovery"; Filename: "{app}\limen-recovery.exe"; Check: NeedsRecoveryLink

[Registry]
; All users only (#451): "Open folders in Limen" points folders at Limen's COM class from HKCU, but a
; program running as administrator doesn't read per-user COM classes, so it got "Class not
; registered". The class in HKLM lets it reach Limen; RunAs "Interactive User" makes COM start
; limen.exe as the signed-in user, never as administrator. On its own (the setting off) nothing uses
; it. Uninstalling deletes both keys.
Root: HKLM; Subkey: "Software\Classes\CLSID\{{ACD21053-6455-4D81-966D-10873FE3DDE9}"; ValueType: string; ValueName: ""; ValueData: "Limen"; Check: CanWriteClass
Root: HKLM; Subkey: "Software\Classes\CLSID\{{ACD21053-6455-4D81-966D-10873FE3DDE9}"; ValueType: string; ValueName: "AppID"; ValueData: "{{ACD21053-6455-4D81-966D-10873FE3DDE9}"; Check: CanWriteClass
Root: HKLM; Subkey: "Software\Classes\CLSID\{{ACD21053-6455-4D81-966D-10873FE3DDE9}\LocalServer32"; ValueType: string; ValueName: ""; ValueData: """{app}\limen.exe"""; Check: CanWriteClass
Root: HKLM; Subkey: "Software\Classes\AppID\{{ACD21053-6455-4D81-966D-10873FE3DDE9}"; ValueType: string; ValueName: "RunAs"; ValueData: "Interactive User"; Check: CanWriteClass

[Run]
; Each Limen started here says so (`--from-setup`, and 0 in `--after-update 0`): it starts itself
; again through the desktop shell, or the programs it opens stay tied to Setup (#414).
Filename: "{app}\limen.exe"; Parameters: "--from-setup"; Description: "{cm:LaunchProgram,Limen}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1';
  { Setup's exit code when the old version is back although the files went in. }
  ExitPutBack = 100;
  ClassId = '{ACD21053-6455-4D81-966D-10873FE3DDE9}';
  ClassKey = 'Software\Classes\CLSID\{ACD21053-6455-4D81-966D-10873FE3DDE9}';
  AppKey = 'Software\Classes\AppID\{ACD21053-6455-4D81-966D-10873FE3DDE9}';

var
  KeepSettings, Upgrading, LegacyUpgrade, LegacySaved, BridgeReady, BridgeRecorded: Boolean;
  Recovery, LegacyExe, Digest, PreviousDigest: String;

  { The program file, the name the old one gets, and the version Windows lists for it. }
  Exe, Kept, KeptVersion: String;
  { The new program file is in place and starts. }
  Installed: Boolean;
  { Only after migration succeeds can [Run] restart the user session. }
  ReadyToRun, Attempted, QuitRequested: Boolean;
  QuitApproved, CancelledUpgrade: Boolean;
  CheckExe: String;
  DesktopHash, ProgramsHash: String;
  DesktopChoice: TNewCheckBox;

function MachineInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM64, UninstallKey);
end;

{ The desktop task is offered only on first install. }
function IsFirstInstall: Boolean;
begin
  Result := not Upgrading;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  { The desktop choice lives on the destination page. }
  Result := PageID = wpSelectTasks;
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
    IDNO: Target := 'https://github.com/LingRan1715/Limen/blob/lingran/docs/admin-preview.md';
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

#include "setup-version.iss"

function CheckInstalledVersion(var Previous: String; var Order: Integer): String;
begin
  Previous := '';
  Order := -1;
  Result := '';
  if not MachineInstalled then
    Exit;
  if not RegQueryStringValue(HKLM64, UninstallKey, 'DisplayVersion', Previous) or
     not CompareLimenVersions(Previous, '{#AppVersion}', Order) then
    Result := CustomMessage('UnknownVersion')
  else if Order > 0 then
    Result := FmtMessage(CustomMessage('NewerVersion'), [Previous, '{#AppVersion}']);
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
  Exe := AddBackslash(Dir) + 'limen.exe';
  Result := IsAdminInstallMode and
    RegisteredDir(Dir) and NormalPath(Dir) and
    (not FileExists(Exe) or NormalPath(Exe)) and
    (not FileExists(Exe + '.new') or NormalPath(Exe + '.new')) and
    (not FileExists(Exe + '.kept') or NormalPath(Exe + '.kept'));
end;

{ Only the two original, unmodified public shortcuts from the personal installer.
  Broken links, custom icons, arguments, elevated links and other publishers stay put. }
function DefaultProgramLink(Path, Target, AppId: String): Boolean;
var
  Data: AnsiString;
  Wsh, Shell, Link, Folder, Item: Variant;
  Icon, Identity: String;
  Size: Int64;
begin
  Result := False;
  try
    if not NormalPath(ExtractFileDir(Path)) or not NormalPath(Path) or
       ((FileAttributes(Path) and $17) <> 0) or
       not FileSize64(Path, Size) or (Size < 76) or (Size > 65536) then
      Exit;
    { 76-byte Shell Link header. Exact flags exclude RunAs, custom icons and extra fields. }
    if not LoadStringFromFile(Path, Data) or (Length(Data) < 76) or
       (Ord(Data[1]) <> 76) or (Ord(Data[21]) <> $9B) or (Ord(Data[22]) <> 0) or
       (Ord(Data[23]) <> 0) or (Ord(Data[24]) <> 0) then
      Exit;
    Wsh := CreateOleObject('WScript.Shell');
    Link := Wsh.CreateShortcut(Path);
    Icon := Link.IconLocation;
    if (CompareText(Link.TargetPath, Target) <> 0) or
       (CompareText(Link.WorkingDirectory, ExtractFileDir(Target)) <> 0) or
       (Link.Arguments <> '') or (Link.Description <> '') or (Link.Hotkey <> '') or
       (Link.WindowStyle <> 1) or ((Icon <> '') and (Icon <> ',0')) then
      Exit;
    Shell := CreateOleObject('Shell.Application');
    Folder := Shell.NameSpace(ExtractFileDir(Path));
    Item := Folder.ParseName(ExtractFileName(Path));
    Identity := Item.ExtendedProperty('System.AppUserModel.ID');
    Result := Identity = AppId;
  except
    Log('Could not identify the shortcut. Keeping it unchanged.');
  end;
end;

function LegacyLinkHash(Dir: String): String;
var
  Old: String;
begin
  Result := '';
  Old := AddBackslash(Dir) + 'Arke.lnk';
  try
    if DefaultProgramLink(Old, LegacyExe, 'LingRan1715.Arke') then
      Result := GetSHA256OfFile(Old);
  except
    Log('Could not read the old shortcut. Keeping it unchanged.');
  end;
end;

function LinkNameAvailable(Dir, Name: String): Boolean;
begin
  Result := NormalPath(Dir) and
    (FileAttributes(AddBackslash(Dir) + Name + '.lnk') = $FFFFFFFF);
end;

procedure PlanShortcutUpgrade;
begin
  DesktopHash := '';
  ProgramsHash := '';
  if Upgrading and IsAdminInstallMode and RegisteredDir(ExpandConstant('{app}')) then
  begin
    DesktopHash := LegacyLinkHash(ExpandConstant('{commondesktop}'));
    ProgramsHash := LegacyLinkHash(ExpandConstant('{commonprograms}'));
  end;
end;

function NeedsStartMenu: Boolean;
begin
  Result := (IsFirstInstall or LegacyUpgrade or (ProgramsHash <> '')) and
    LinkNameAvailable(ExpandConstant('{commonprograms}'), 'Limen');
end;

function NeedsRecoveryLink: Boolean;
begin
  Result := (IsFirstInstall or LegacyUpgrade) and
    LinkNameAvailable(ExpandConstant('{commonprograms}'), 'Limen Recovery');
end;

function NeedsDesktopLink: Boolean;
begin
  Result := ((IsFirstInstall and WizardIsTaskSelected('desktopicon')) or (DesktopHash <> '')) and
    LinkNameAvailable(ExpandConstant('{commondesktop}'), 'Limen');
end;

procedure FinishShortcutUpgrade(Dir, Expected: String);
var
  Old, Current: String;
begin
  if not ReadyToRun or not Upgrading or (Expected = '') then
    Exit;
  Old := AddBackslash(Dir) + 'Arke.lnk';
  Current := AddBackslash(Dir) + 'Limen.lnk';
  { Check again after [Icons] and every migration. Never discard the only usable link. }
  if DefaultProgramLink(Current, Exe, 'LingRan1715.Limen') and
     (LegacyLinkHash(Dir) = Expected) then
    if not DeleteFile(Old) then
      Log('Old shortcut is busy. It can be retried on the next upgrade.');
end;

function OwnValueOrMissing(Key, Name, Expected: String): Boolean;
var
  Old: String;
begin
  Result := not RegValueExists(HKLM64, Key, Name) or
    (RegQueryStringValue(HKLM64, Key, Name, Old) and (CompareText(Old, Expected) = 0));
end;

function CanWriteClass: Boolean;
begin
  Result := Installed and IsAdminInstallMode and
    OwnValueOrMissing(ClassKey, '', 'Limen') and
    OwnValueOrMissing(ClassKey, 'AppID', ClassId) and
    OwnValueOrMissing(ClassKey + '\LocalServer32', '', '"' + Exe + '"') and
    OwnValueOrMissing(AppKey, 'RunAs', 'Interactive User');
end;

procedure RemoveOwnClass;
var
  Server: String;
begin
  if not RegQueryStringValue(HKLM64, ClassKey + '\LocalServer32', '', Server) or
    (CompareText(Server, '"' + ExpandConstant('{app}\limen.exe') + '"') <> 0) or
    not OwnValueOrMissing(ClassKey, '', 'Limen') or
    not OwnValueOrMissing(ClassKey, 'AppID', ClassId) or
    not OwnValueOrMissing(AppKey, 'RunAs', 'Interactive User') then
    Exit;
  RegDeleteValue(HKLM64, ClassKey + '\LocalServer32', '');
  RegDeleteKeyIfEmpty(HKLM64, ClassKey + '\LocalServer32');
  RegDeleteValue(HKLM64, ClassKey, 'AppID');
  RegDeleteValue(HKLM64, ClassKey, '');
  RegDeleteKeyIfEmpty(HKLM64, ClassKey);
  RegDeleteValue(HKLM64, AppKey, 'RunAs');
  RegDeleteKeyIfEmpty(HKLM64, AppKey);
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
  Result := ProtectedInstall and Exec(ExpandConstant('{app}\limen.exe'), Params,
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
  if not ExecAsOriginalUser(ExpandConstant('{app}\limen.exe'), '--restore-user-logon',
    ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    Exit;
  { Validate the task again before retiring it. }
  Result := SetupAction('--migrate-legacy-logon', Code) and (Code = 0);
end;

{ The original project shares the old class id. Only release the server value
  with our exact old path. Never delete a shared key, AppID or another server. }
procedure ReleasePreviousServer;
var
  PrevServer, Command: String;
begin
  PrevServer := 'Software\Classes\CLSID\{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}\LocalServer32';
  if BridgeRecorded and RegQueryStringValue(HKLM64, PrevServer, '', Command) and
     (CompareText(Command, '"' + LegacyExe + '"') = 0) then
  begin
    RegDeleteValue(HKLM64, PrevServer, '');
    RegDeleteKeyIfEmpty(HKLM64, PrevServer);
  end;
end;

#include "upgrade-progress.iss"

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
  Params: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  InstallStage(CustomMessage('StageFinish'));
  if Installed then
  begin
    if Upgrading and not MigrateLogon then
      RaiseException(CustomMessage('MigrateFailed'));
    if HasParam('/RESTOREINDEX') and not LegacyUpgrade then
      if not SetupAction('--restore-index', Code) or (Code <> 0) then
        RaiseException(CustomMessage('MigrateFailed'));
    if LegacyUpgrade then
    begin
      if not ExecAsOriginalUser(Recovery, '--retire-personal-folders',
         ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
        RaiseException(CustomMessage('FoldersBusy'));
      ReleasePreviousServer;
    end;
  end;
  ReadyToRun := Installed and FileExists(Exe);
  if not ReadyToRun then
    Exit;
  FinishShortcutUpgrade(ExpandConstant('{commondesktop}'), DesktopHash);
  FinishShortcutUpgrade(ExpandConstant('{commonprograms}'), ProgramsHash);
  RegDeleteValue(HKLM64, UninstallKey, 'FailedSetupVersion');

  { Ordinary [Run] entries run before ssPostInstall. Resume only after the
    candidate and all migrations have succeeded, always as the original user. }
  if WizardSilent and HasParam('/LAUNCH') then
  begin
    if HasParam('/BACKGROUND') then
      Params := '--from-setup --background'
    else
      Params := '--after-update 0';
    if not ExecAsOriginalUser(Exe, Params, ExpandConstant('{app}'),
        SW_SHOWNORMAL, ewNoWait, Code) then
      Log('Limen: update completed, could not reopen as the original user. Error ' + IntToStr(Code))
    else
      Log('Limen: requested restart as the original user ' + Params);
  end;
end;

#include "setup-page.iss"

procedure InitializeWizard;
begin
  WizardForm.ClientWidth := Px(498);
  WizardForm.ClientHeight := Px(356);
end;

function RequestSetupFocus(Wnd: HWND): Boolean;
  external 'SetForegroundWindow@user32.dll stdcall';

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpInstalling then
  begin
    ShowProgress(CustomMessage('StageFiles'));
    Exit;
  end;
  RestoreSetupPage;
  if WizardSilent then Exit;
  if CurPageID = wpSelectDir then
  begin
    ShowSetupPage;
    { UAC for another account can return focus to the previous file window.
      Ask once and respect the user's active window if Windows declines. }
    if not WizardForm.Visible then
      WizardForm.Show;
    if not RequestSetupFocus(WizardForm.Handle) then
      Log('Limen: Windows kept the current window in front.');
  end
  else if (CurPageID = wpFinished) and ReadyToRun and not WizardForm.YesRadio.Visible then
    ShowReadyPage;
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

{ Remove only our two values. Other tools may have added values or subkeys. }
function HandBack(Key, Top, Arguments: String): Boolean;
var
  Command, Delegate: String;
begin
  Result := False;
  Key := Key + '\command';
  if not RegQueryStringValue(HKCU, Key, '', Command) then
    Exit;
  if CompareText(Command, '"' + Exe + '" ' + Arguments) <> 0 then
    Exit;
  if RegValueExists(HKCU, Key, 'DelegateExecute') and
     (not RegQueryStringValue(HKCU, Key, 'DelegateExecute', Delegate) or
      ((Delegate <> '') and (CompareText(Delegate, ClassId) <> 0))) then
    Exit;
  if not RegDeleteValue(HKCU, Key, '') then
    Exit;
  Result := True;
  if RegQueryStringValue(HKCU, Key, 'DelegateExecute', Delegate) and
    ((Delegate = '') or (CompareText(Delegate, ClassId) = 0)) then
    RegDeleteValue(HKCU, Key, 'DelegateExecute');
  while (CompareText(Key, Top) <> 0) and RegDeleteKeyIfEmpty(HKCU, Key) do
    Key := ExtractFileDir(Key);
  Log('Handed back to File Explorer: ' + Key);
end;

{ These three system locations have no program path. Only remove the exact stock
  override when we just returned an entry owned by this installation. }
procedure HandBackHome(Clsid: String);
var
  Key, CommandKey, Text: String;
  Flags: Cardinal;
  Values, Keys: TArrayOfString;
begin
  Key := 'Software\Classes\CLSID\' + Clsid + '\shell\opennewwindow';
  CommandKey := Key + '\command';
  if not RegGetValueNames(HKCU, Key, Values) or (GetArrayLength(Values) <> 3) then
    Exit;
  if not RegGetSubkeyNames(HKCU, Key, Keys) or (GetArrayLength(Keys) <> 1) then
    Exit;
  if not RegQueryDWordValue(HKCU, Key, 'LaunchExplorerFlags', Flags) or (Flags <> 1) then
    Exit;
  if not RegQueryStringValue(HKCU, Key, 'OnlyInBrowserWindow', Text) or (Text <> '') then
    Exit;
  if not RegQueryStringValue(HKCU, Key, 'MultiSelectModel', Text) or (Text <> 'Document') then
    Exit;
  if not RegGetValueNames(HKCU, CommandKey, Values) or (GetArrayLength(Values) <> 1) then
    Exit;
  if not RegGetSubkeyNames(HKCU, CommandKey, Keys) or (GetArrayLength(Keys) <> 0) then
    Exit;
  if not RegQueryStringValue(HKCU, CommandKey, 'DelegateExecute', Text)
    or (CompareText(Text, '{11dbb47c-a525-400b-9e80-a54615a090c0}') <> 0) then
    Exit;
  { Do not remove any other values or subkeys added after this check. }
  if not RegDeleteValue(HKCU, CommandKey, 'DelegateExecute') or
     not RegDeleteKeyIfEmpty(HKCU, CommandKey) then
    Exit;
  RegDeleteValue(HKCU, Key, 'LaunchExplorerFlags');
  RegDeleteValue(HKCU, Key, 'OnlyInBrowserWindow');
  RegDeleteValue(HKCU, Key, 'MultiSelectModel');
  if not RegDeleteKeyIfEmpty(HKCU, Key) then
    Exit;
  repeat
    Key := ExtractFileDir(Key);
  until (CompareText(Key, 'Software\Classes\CLSID') = 0) or not RegDeleteKeyIfEmpty(HKCU, Key);
end;

procedure HandFoldersBack;
var
  Opened, NewWindow: Boolean;
begin
  Opened := HandBack('Software\Classes\Folder\shell\open', 'Software\Classes\Folder', '"%1"');
  HandBack('Software\Classes\Folder\shell\explore', 'Software\Classes\Folder', '"%1"');
  NewWindow := HandBack('Software\Classes\Folder\shell\opennewwindow', 'Software\Classes\Folder', '--new-window "%1"');
  HandBack('Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow',
    'Software\Classes\CLSID', '--home');
  if not (Opened or NewWindow) then
    Exit;
  HandBackHome('{679f85cb-0220-4080-b29b-5540cc05aab6}');
  HandBackHome('{f874310e-b6b7-47dc-bc84-b9e6b38f5903}');
  HandBackHome('{20D04FE0-3AEA-1069-A2D8-08002B30309D}');
end;

{ Never interrupt a transfer or force another user's process to quit. }
function IsFree(Path: String): Boolean;
var
  I: Integer;
begin
  for I := 1 to 30 do
  begin
    Result := not FileExists(Path) or Released(Path);
    if Result then
      Exit;
    Sleep(100);
  end;
end;

{ A refusal cancels this installation. Leave PrepareToInstall with a non-empty
  result first so Setup cannot start writing files while the close is queued. }
procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  if CancelledUpgrade or (CurPageID = wpSelectDir) then
  begin
    Cancel := True;
    Confirm := False;
  end;
end;

function ApproveQuit: Boolean;
begin
  Result := TaskDialogMsgBox(CustomMessage('RunningTitle'), CustomMessage('RunningBody'),
    mbConfirmation, MB_OKCANCEL, [CustomMessage('QuitAndInstall'),
    CustomMessage('CancelSetup')], 0) = IDOK;
  if not Result then
  begin
    CancelledUpgrade := True;
    PostMessage(WizardForm.Handle, $0010, 0, 0); { WM_CLOSE }
  end;
end;

{ Only a verified installed program can be asked to exit. Consent is per
  attempt, not per filename. An old --quit may return zero before files close. }
function ReleasedForUpgrade(Path: String): Boolean;
var
  Code: Integer;
begin
  Result := not FileExists(Path) or Released(Path);
  if Result or CancelledUpgrade or not ProtectedInstall or not NormalPath(Path) then
    Exit;
  if WizardSilent then
  begin
    if not HasParam('/LAUNCH') then
      Exit;
  end
  else if not QuitApproved then
  begin
    if not ApproveQuit then
      Exit;
    QuitApproved := True;
  end;
  Result := not FileExists(Path) or Released(Path);
  if Result or not ProtectedInstall or not NormalPath(Path) then
    Exit;
  Result := ExecAsOriginalUser(Path, '--quit', ExpandConstant('{app}'),
    SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if Result then
  begin
    QuitRequested := True;
    Result := IsFree(Path);
  end;
end;

{ This is a local integrity record in the protected directory checked by Setup.
  It never takes the place of the updater's signature check. }
function RecordedDigest(Path: String): String;
var
  Value: AnsiString;
begin
  Result := '';
  if NormalPath(Path + '.sha256') and LoadStringFromFile(Path + '.sha256', Value) and
     (Length(Value) = 64) then
    Result := Lowercase(String(Value));
end;

function SameProgram(Path, Expected: String): Boolean;
begin
  Result := False;
  if (Expected = '') or not NormalPath(Path) or (RecordedDigest(Path) <> Expected) then
    Exit;
  try
    Result := CompareText(GetSHA256OfFile(Path), Expected) = 0;
  except
    Log('The program is still busy. Cannot verify ' + ExtractFileName(Path));
  end;
end;

{ Check once before leaving the entry page, without launching anything.
  PrepareToInstall revalidates ownership and handles locks acquired later. }
function NeedsExitChoice(Dir, Previous: String): Boolean;
var
  Main, Old, Backup: String;
begin
  Result := False;
  if not RegisteredDir(Dir) or not NormalPath(Dir) then Exit;
  Main := AddBackslash(Dir) + 'limen.exe';
  Backup := Main + '.kept';
  Old := AddBackslash(Dir) + 'arke.exe';
  if FileExists(Main) and NormalPath(Main) and not Released(Main) then
    Result := True
  else if FileExists(Backup) and NormalPath(Backup) and not Released(Backup) then
    Result := SameProgram(Backup, RecordedDigest(Main))
  else if ((Pos('1.1.', Previous) = 1) or (Pos('1.0.', Previous) = 1)) and
    not FileExists(Main) and not FileExists(AddBackslash(Dir) + 'limen-recovery.exe') then
    Result := FileExists(Old) and NormalPath(Old) and not Released(Old);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Problem, Previous: String;
  Order: Integer;
begin
  Result := True;
  if (CurPageID <> wpSelectDir) or WizardSilent then
    Exit;
  Problem := CheckInstalledVersion(Previous, Order);
  if Problem = '' then
    Problem := CheckDirectory(WizardDirValue, False);
  Result := Problem = '';
  if not Result then
    MsgBox(Problem, mbError, MB_OK)
  else if Previous <> '' then
  begin
    if (AwaitingExit <> '') and (CompareText(AwaitingExit, WizardDirValue) = 0) then
    begin
      ApprovedDirectory := AwaitingExit;
      AwaitingExit := '';
    end
    else if NeedsExitChoice(WizardDirValue, Previous) then
    begin
      ShowRunningPage;
      Result := False;
    end;
  end
  else if DesktopChoice <> nil then
  begin
    if DesktopChoice.Checked then
      WizardSelectTasks('desktopicon')
    else
      WizardSelectTasks('!desktopicon');
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Order: Integer;
begin
  Result := CustomMessage('PriorUser');
  if not CheckScope then
    Exit;
  QuitApproved := not WizardSilent and (ApprovedDirectory <> '') and
    (CompareText(ApprovedDirectory, ExpandConstant('{app}')) = 0);
  ApprovedDirectory := '';
  PreviousDigest := '';
  Upgrading := MachineInstalled;
  { Recheck before the directory helper, app shutdown or file writes, including silent updates. }
  Result := CheckInstalledVersion(KeptVersion, Order);
  if Result <> '' then
    Exit;
  Repairing := Upgrading and (Order = 0);
  Result := CheckDirectory(ExpandConstant('{app}'), True);
  if Result <> '' then
  begin
    if WizardSilent then
      MsgBox(Result, mbError, MB_OK);
    Exit;
  end;
  Exe := ExpandConstant('{app}\limen.exe');
  Recovery := ExpandConstant('{app}\limen-recovery.exe');
  LegacyExe := ExpandConstant('{app}\arke.exe');
  Kept := Exe + '.kept';
  LegacyUpgrade := Upgrading and ((Pos('1.1.', KeptVersion) = 1) or (Pos('1.0.', KeptVersion) = 1)) and
    FileExists(LegacyExe) and not FileExists(Exe) and not FileExists(Recovery);
  if Upgrading then
  begin
    if QuitApproved then ShowProgress(CustomMessage('StageWait'));
    Result := CustomMessage('Busy');
    if not LegacyUpgrade and ProtectedInstall then
      PreviousDigest := RecordedDigest(Exe);
    if not IsFree(Recovery) or not ReleasedForUpgrade(Exe) or
      ((PreviousDigest <> '') and not IsFree(Kept) and
        (not SameProgram(Kept, PreviousDigest) or not ReleasedForUpgrade(Kept))) or
      (LegacyUpgrade and (FileExists(LegacyExe + '.pre-limen') or
        FileExists(LegacyExe + '.sha256') or not ReleasedForUpgrade(LegacyExe))) then
      Exit;
  end;
  PlanShortcutUpgrade;
  Result := '';
end;

{ Only a protected, regular local file is eligible. The helper writes and flushes the
  verified previous version before atomically replacing the active program. }
procedure PutNewIn;
var
  New: String;
  Code: Integer;
begin
  Attempted := True;
  New := Exe + '.new';
  if not NormalPath(New) or not NormalPath(Recovery) then
    RaiseException(CustomMessage('UnsafePath'));
  InstallStage(CustomMessage('StageCheck'));
  Digest := GetSHA256OfFile(New);
  if not ExecAsOriginalUser(New, '--candidate-check {#AppVersion}', ExpandConstant('{app}'), SW_HIDE,
      ewWaitUntilTerminated, Code) or (Code <> 0) or (GetSHA256OfFile(New) <> Digest) then
  begin
    Log(Format('Limen startup check failed or the candidate changed. Result %d.', [Code]));
    RaiseException(CustomMessage('SelfTestFailed'));
  end;
  InstallStage(CustomMessage('StageReplace'));
  Installed := Exec(Recovery, '--accept-candidate ' + Digest, ExpandConstant('{app}'),
    SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if not Installed or not FileExists(Exe) or (GetSHA256OfFile(Exe) <> Digest) then
  begin
    Log(Format('Limen recovery helper failed or the installed image changed. Result %d.', [Code]));
    RaiseException(CustomMessage('SelfTestFailed'));
  end;
  DeleteFile(New);
  if LegacyUpgrade then
  begin
    LegacySaved := RenamePatiently(LegacyExe, LegacyExe + '.pre-limen');
    if not LegacySaved then
      RaiseException(CustomMessage('Busy'));
    BridgeReady := CopyFile(Recovery, LegacyExe, True);
    if not BridgeReady or (GetSHA256OfFile(LegacyExe) <> GetSHA256OfFile(Recovery)) then
      RaiseException(CustomMessage('SelfTestFailed'));
    BridgeRecorded := SaveStringToFile(LegacyExe + '.sha256', AnsiString(GetSHA256OfFile(Recovery)), False);
    if not BridgeRecorded then
      RaiseException(CustomMessage('SelfTestFailed'));
  end;
end;

{ Only the in-app update requests a restart. If the old program name is pending
  deletion, start the verified backup right away. The protected helper waits
  separately and can only create a missing name, never replace a newer version. }
function ResumePrevious(var UsingKept: Boolean): Boolean;
var
  Path, Params: String;
  Code: Integer;
begin
  Result := False;
  if not Upgrading or LegacyUpgrade or (PreviousDigest = '') or not ProtectedInstall then
    Exit;
  Path := Exe;
  if not SameProgram(Exe, PreviousDigest) then
  begin
    if (RecordedDigest(Exe) <> PreviousDigest) or not SameProgram(Kept, PreviousDigest) then
      Exit;
    Path := Kept;
    UsingKept := True;
    if NormalPath(Recovery) and
       not Exec(Recovery, '--restore-missing ' + PreviousDigest, ExpandConstant('{app}'),
         SW_HIDE, ewNoWait, Code) then
      Log('Limen Recovery could not wait for the previous program name.');
  end;
  Result := True;
  if not WizardSilent or not HasParam('/LAUNCH') then
    Exit;
  Params := '--from-setup';
  if HasParam('/BACKGROUND') then
    Params := Params + ' --background';
  if not ExecAsOriginalUser(Path, Params, ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code) then
    Log('Could not resume Limen as the original user. Error ' + IntToStr(Code));
end;

{ Never touch the calling user's update files from an elevated process. The updater
  reads the failure from this installation's machine key on its next launch. }
procedure DeinitializeSetup;
var
  Code: Integer;
  Back, UsingKept: Boolean;
begin
  if (not Attempted and (not QuitRequested or not WizardSilent)) or
     (Installed and ReadyToRun and FileExists(Exe)) then
    Exit;
  if Upgrading and RegisteredDir(ExpandConstant('{app}')) then
    RegWriteStringValue(HKLM64, UninstallKey, 'FailedSetupVersion', '{#AppVersion}');
  Back := False;
  if LegacySaved then
  begin
    if BridgeReady and FileExists(Recovery) and FileExists(LegacyExe) and
      (GetSHA256OfFile(LegacyExe) = GetSHA256OfFile(Recovery)) then
      DeleteFile(LegacyExe);
    if BridgeRecorded and not FileExists(LegacyExe) then
      DeleteFile(LegacyExe + '.sha256');
    if not FileExists(LegacyExe) then
      Back := RenamePatiently(LegacyExe + '.pre-limen', LegacyExe);
  end
  else if Installed and Upgrading and FileExists(Recovery) and FileExists(Kept) then
    Back := Exec(Recovery, '--rollback-candidate ' + Digest, ExpandConstant('{app}'),
      SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  UsingKept := False;
  if not LegacyUpgrade then
    Back := ResumePrevious(UsingKept) or Back;
  if Upgrading and (KeptVersion <> '') and (Back or (LegacyUpgrade and FileExists(LegacyExe))) then
    RegWriteStringValue(HKLM64, UninstallKey, 'DisplayVersion', KeptVersion);
  if Upgrading and (UsingKept or not Back) and not FileExists(Exe) and not FileExists(LegacyExe) then
    HandFoldersBack;
  Log(Format('Limen installation stopped. Verified fallback attempted: %d', [Ord(Back)]));
  Installed := False;
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := 0;
  if not Installed or not FileExists(Exe) then
    Result := ExitPutBack;
end;

{ Check before any logon, service, per-user or program removal. Returning False
  from InitializeUninstall cancels Inno's own file-removal phase as well. }
function RemovalAllowed: Boolean;
var
  Tool: String;
  Code: Integer;
begin
  Tool := ExpandConstant('{app}\limen-recovery.exe');
  Result := ProtectedInstall and NormalPath(Tool) and
            Exec(Tool, '--check-removal', ExpandConstant('{app}'), SW_HIDE,
                 ewWaitUntilTerminated, Code) and (Code = 0);
end;

function InitializeUninstall: Boolean;
begin
  Result := RemovalAllowed;
  if not Result and (not UninstallSilent or HasParam('/FROMAPP')) then
    MsgBox(CustomMessage('RemovalBlocked'), mbError, MB_OK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Params: String;
  LegacyHash: AnsiString;
  Code, I: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if not RemovalAllowed then
      RaiseException(CustomMessage('RemovalBlocked'));
    Exe := ExpandConstant('{app}\limen.exe');
    LegacyExe := ExpandConstant('{app}\arke.exe');
    Recovery := ExpandConstant('{app}\limen-recovery.exe');
    if not IsFree(Exe) or not IsFree(Exe + '.kept') or not IsFree(Recovery) then
      RaiseException(CustomMessage('Busy'));
    if ProtectedInstall and FileExists(ExpandConstant('{app}\limen.exe')) then
      if not SetupAction('--migrate-legacy-logon', Code) or (Code <> 0) then
        RaiseException(CustomMessage('MigrateFailed'));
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
      Params := Params + ' --keep-settings'
    else
      Params := Params + ' --remove-settings';
    if FileExists(Exe) and
      (not Exec(Exe, Params, '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0)) then
      RaiseException(CustomMessage('Busy'));
    RemoveOwnClass;
    if FileExists(LegacyExe + '.pre-limen') and NormalPath(LegacyExe) and
       NormalPath(LegacyExe + '.sha256') and LoadStringFromFile(LegacyExe + '.sha256', LegacyHash) and
       (CompareText(GetSHA256OfFile(LegacyExe), String(LegacyHash)) = 0) and DeleteFile(LegacyExe) then
      DeleteFile(LegacyExe + '.sha256');
    for I := 1 to 30 do
    begin
      if not FileExists(ExpandConstant('{app}\limen.exe')) then
        Break;
      if DeleteFile(ExpandConstant('{app}\limen.exe')) then
        Break;
      Sleep(500);
    end;
  end;
  { There was no arke.exe to undo it (#1723): folders would stay with a program that is gone. }
  if CurUninstallStep = usPostUninstall then
  begin
    Exe := ExpandConstant('{app}\limen.exe');
    if not FileExists(Exe) then
      HandFoldersBack;
  end;
end;
