# Limen 独立桌面实验手册

本目录只供开发和验收。日常版与便携版均不携带实验宿主或采集程序，不注册登录外壳。实验不会安装驱动、注入进程或取代系统文件。实验结果见[当前验证记录](../../openspec/changes/build-independent-windows-shell/verification.md)。

## 专业版实测边界

在[断网 Windows 11 专业版客体](../../openspec/changes/build-independent-windows-shell/vm-pro.md)中，分别记录原生登录、实验宿主、外部程序定位和恢复。实验宿主只在当前会话初始化文字服务并尝试注册 Win+E，退出时释放。Win+E 打开实验目录，单按 Win 暂无开始菜单。拼音能提交文字，仍需核实候选列表。保留能调出任务管理器、注销的系统入口。

复查定位必须记录所用程序、是否便携、文件夹接管和外部定位是否开启。关闭接管的便携样本触发过 Explorer，即使最后窗口消失仍判失败。另一轮安装版在打开文件夹和外部定位均启用时，连续定位和冷启动定位未出现 Explorer。此结果不覆盖其他入口。宿主丢失后的正常桌面属于独立恢复对照，不能计入无 Explorer 登录。

读取退出事件时按字段的实际字符串类型解码。仅在会话、进程号、创建时间和完整启动程序可核实时，接受退出名称被系统截断的特例。只要有未配对进程，保留原轨迹并单列，勿把缺日志当作进程没有运行。

## 本机可做的隔离检查

用普通权限的 PowerShell 7.2 以上版本，在已安装 Visual C++ x64 编译工具的开发机执行。

```powershell
./tools/shell-lab/Test-IsolatedDesktop.ps1 -Repeat 30
./tools/shell-lab/Test-SessionEvidence.ps1
```

- 第一条建立随机命名的非输入桌面对象。监督程序不切换桌面。在新桌面启动独立宿主和故障样本，检查窗口数量、目录、焦点、回退说明、消息超时及关闭。使用真实的 Win32 控件。输入框写入中文字符串无法验证输入法组字或读屏。
- 每轮另做一次完整宿主丢失实验。确认宿主已能响应后，让这个实验进程以约定的错误码 47 直接退出。监督程序先核对桌面上没有残留窗口，随后启动另一个进程，不提供文件样本，验证恢复按钮能获得焦点、接受点击并显示检查点说明。输出 `recovery_roundtrip_ms` 从发现退出计到救援自检进程结束。两次运行使用同一个实验程序，真实登录程序损坏、备用账户和离线恢复仍须在虚拟机内验证。
- [托盘样本](TrayProbe.h)用自建窗口测试[图标标识、版本和回调格式](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-notifyicondataw)。图标发送和接收两端均由测试构造，定向通知重建。尚未证明能接收第三方软件的 [Shell_NotifyIconW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw)，也没有验证真实系统通知。对未重新登记的应用保留明确缺口。
- 第二条只处理合成事件，检查错误输入、丢失统计和对照有效性。两条命令都不会启动实时跟踪。临时测试目录在结束时移除，监督程序会检查宿主退出后桌面不再有窗口。失败时先看错误阶段和系统错误码，不结束日常 Explorer。
- [生成实验目录](Build-GuestKit.ps1)使用 `-OutputDirectory` 指定新的空路径。目录包含主界面、观察器、短进程、离线判定脚本和两个样本项。脚本不复制到另一台机器，也不配置登录项。

## 文件窗口使用安装版验证

从本次完整安装包在指定断网测试机升级，核对安装登记、开始菜单目标、程序版本及校验值。自动检查使用单独的临时配置。手动双击「启动 Limen 测试机」后，在开始菜单打开 Limen。详见[安装版测试流程](../../docs/installation.md#项目安装版测试)。

旧的 [Build-SandboxSample.ps1](Build-SandboxSample.ps1) 会提示改用安装包，不再生成独立可执行文件或 Windows 沙盒配置。原有样本与用户数据留在原位置。

## 仅在获得单独授权的可还原虚拟机内

1. 先核实 Hyper-V 启用后已经重启、镜像来源、客体版本和补丁。断开不需要的网络和主机共享。保留未切换的备用管理员账户、已验证可回滚的检查点和可信恢复副本。先演练从系统外恢复，记录恢复前后原值和原生登录可用性。任一项缺失就停止切换。
2. 记录当前策略归属，受管设备不做改动。专业版仅评估按用户的 [Custom User Interface](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-winlogon#customshell)。[Shell Launcher](https://learn.microsoft.com/en-us/windows/configuration/shell-launcher/) 在适用的其他版本另测，不能用专业版实验代替。家庭版与尚未验证的组合继续运行现有 Windows 桌面。
3. 仅使用独立本地普通测试账户 `LimenLabUser`。宿主和对照程序都会核对 [Windows 令牌类型](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ne-winnt-token_elevation_type)和[管理员组状态](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-checktokenmembership)。以普通权限启动的管理员仍不符合要求。实验宿主 `limen-session.exe` 在 Hyper-V 客体、同一普通测试账户、未运行原生桌面的条件下提供只读目录、中文输入框、样本定位、切回窗口和救援说明。样本缺失时保留说明。主机结论不能由此推出。它自身不切换外壳，也不会替用户注销。没有通过系统外回滚演练前禁止把它作为登录程序。
4. 观察器在另一会话运行。先做一轮原生登录。在该测试账户的 PowerShell 里运行一次 `.\LimenPulse.exe`，下一行立即读取 `$LASTEXITCODE`，单独记录这个退出码。只有返回数字 0 才能继续。返回 2 表示未满足隔离或账户要求，缺少结果也要停止。正常注销后，再单独做实验旅程。两个会话都必须从建立前开始至注销后结束。记录客体、补丁、运行文件版本和散列、账户类型、目标会话、观察会话、时段、输入与界面操作结果。会话号预测错误、同一会话或账户不明都判未验证。
5. `LimenObserver.exe --hyper-v-session <目标会话号> <观察秒数>` 接受 30 至 1800 秒，需客体内的跟踪权限。标准输出单独保留为脱敏 JSON。仅在客体中短时使用实时 [Windows 事件跟踪](https://learn.microsoft.com/en-us/windows/win32/etw/about-event-tracing)。不写入原始 ETL，不保存真实用户名、SID、命令行、文件内容或完整路径。只保留目标会话和进程关系，识别 Explorer、实验宿主与对照，其余程序合并显示为 other.exe。会话归属来自本地登录账户观测，事件镜像依据系统提供方报告的文件名，无法据此证明第三方代码身份。
6. 发生中断时先用 Ctrl+C 等待退出。检查本轮 `Limen-Guest-Process-Lab` 跟踪是否正常释放。启动时若同名跟踪已存在则拒绝，不停止其他会话。观察失败、丢失、重用编号无法匹配或初始已有目标进程时，不能发放通过结论。正常路径里看到 Explorer 即使一闪而过也记录失败。
7. 分别导入两份 JSON（`ConvertFrom-Json -AsHashtable`），调用 [Compare-LimenSession](Measure-Session.ps1)。第三个参数 `Witness` 必须来自独立的登录记录和操作观察。`controlLogon`、`controlLogoff`、`logon`、`logoff` 用相同 UTC FILETIME 时基，`pulseExitCode` 是原生对照记录的整数退出码，`mode` 为 normal 或 recovery，`sameGuestAndBuild`、`delegate` 和 `rescue` 分别记录同机同版、由其他进程代办、是否紧急回退。缺值不得补成成功。只有原生对照同时记录到 Explorer 和一秒内启动结束的短进程，且对照先于实验，才能判定后续数据有效。
8. `trace-clear` 只说明事件记录没有命中已识别的 Explorer。`recovery-observed` 只说明单独的恢复记录里观察到原生进程启动。还须复核用户能操作、真实输入法、键盘、托盘、其他账户、原值和注销恢复。两类结论都不能视为完整外壳已验收。
