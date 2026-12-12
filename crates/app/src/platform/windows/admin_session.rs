//! One opt-in administrator session for the signed-in account. Only elevated setup
//! registers it. Task Scheduler receives no password, path from the caller, or
//! substitution parameters. Ordinary launches can run only the fixed desktop app.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL, ERROR_FILE_NOT_FOUND, VARIANT_BOOL};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, IRegisteredTask, ITaskDefinition, ITaskFolder, ITaskService,
    TASK_ACTION_EXEC, TASK_CREATE, TASK_DONT_ADD_PRINCIPAL_ACE, TASK_INSTANCES_IGNORE_NEW,
    TASK_LOGON_INTERACTIVE_TOKEN, TASK_LOGON_TYPE, TASK_RUNLEVEL_HIGHEST, TASK_RUNLEVEL_TYPE,
    TASK_TRIGGER_LOGON, TASK_UPDATE, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::FOLDERID_ProgramFiles;
use windows::core::{BSTR, Error, Interface, Result};

use super::{elevation, fileops::Com, pipe};

const SESSION: &str = "--admin-session";
const ENABLE: &str = "--admin-enable";
const DISABLE: &str = "--admin-disable";

fn protected_exe() -> Option<PathBuf> {
    use std::os::windows::fs::MetadataExt as _;
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let exe = std::env::current_exe().ok()?;
    if !crate::update::installed_by_setup() || crate::paths::is_portable() {
        return None;
    }
    let expected = super::known_folder(&FOLDERID_ProgramFiles)?
        .join("Arke-Integrated")
        .join("arke.exe");
    if !same_path(&exe, &expected) {
        return None;
    }
    for path in [exe.parent()?, exe.as_path()] {
        if path.symlink_metadata().ok()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return None;
        }
    }
    Some(exe)
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn task_name(sid: &str) -> String {
    format!(
        "Arke - LingRan ({:016x})",
        arke_core::hash::fnv1a(sid.as_bytes())
    )
}

struct Scheduler {
    service: ITaskService,
    root: ITaskFolder,
    sid: String,
    name: BSTR,
    exe: PathBuf,
    // Drop the COM references before uninitializing this apartment.
    _com: Com,
}

impl Scheduler {
    fn connect(exe: PathBuf) -> Result<Self> {
        let com = Com::init().map_err(|err| Error::new(E_FAIL, err.to_string()))?;
        let sid = arke_indexd::sec::current_user_sid().ok_or(E_ACCESSDENIED)?;
        let empty = VARIANT::default();
        // SAFETY: COM is initialized and the service is a built-in Windows component.
        let service: ITaskService =
            unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)? };
        // SAFETY: empty parameters connect to the local scheduler as ourselves.
        unsafe { service.Connect(&empty, &empty, &empty, &empty)? };
        // SAFETY: the connected service and the root path are valid for the call.
        let root = unsafe { service.GetFolder(&BSTR::from("\\"))? };
        Ok(Self {
            service,
            root,
            name: BSTR::from(task_name(&sid)),
            sid,
            exe,
            _com: com,
        })
    }

    /// A name collision is not permission to replace, start or delete someone else's task.
    fn existing(&self) -> Result<Option<IRegisteredTask>> {
        // SAFETY: the connected COM folder and task name remain valid for this call.
        let task = match unsafe { self.root.GetTask(&self.name) } {
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(None),
            other => other?,
        };
        // SAFETY: task belongs to this apartment.
        let def = unsafe { task.Definition()? };
        self.validate(&def)?;
        Ok(Some(task))
    }

    fn validate(&self, def: &ITaskDefinition) -> Result<()> {
        // SAFETY: the definition belongs to this apartment.
        let actions = unsafe { def.Actions()? };
        let mut count = 0;
        // SAFETY: valid out parameter on the live collection.
        unsafe { actions.Count(&raw mut count)? };
        // SAFETY: collections are one-based. A missing action returns an error.
        let action: IExecAction = unsafe { actions.get_Item(1)? }.cast()?;
        let mut path = BSTR::new();
        let mut args = BSTR::new();
        // SAFETY: each output is an empty owned BSTR.
        unsafe { action.Path(&raw mut path)? };
        // SAFETY: as above for arguments.
        unsafe { action.Arguments(&raw mut args)? };
        // SAFETY: the definition belongs to this apartment.
        let principal = unsafe { def.Principal()? };
        let mut level = TASK_RUNLEVEL_TYPE::default();
        let mut logon = TASK_LOGON_TYPE::default();
        // SAFETY: both outputs below are valid for the duration of their call.
        unsafe { principal.RunLevel(&raw mut level)? };
        // SAFETY: as above for logon.
        unsafe { principal.LogonType(&raw mut logon)? };
        if count != 1
            || !same_path(Path::new(&path.to_string()), &self.exe)
            || args != SESSION
            || level != TASK_RUNLEVEL_HIGHEST
            || logon != TASK_LOGON_INTERACTIVE_TOKEN
        {
            return Err(E_ACCESSDENIED.into());
        }
        Ok(())
    }

    fn definition(&self, at_logon: bool) -> Result<ITaskDefinition> {
        let user = BSTR::from(self.sid.as_str());
        let dir = self.exe.parent().ok_or(E_FAIL)?;
        // SAFETY: connected service, reserved flags zero.
        let def = unsafe { self.service.NewTask(0)? };
        // SAFETY: this fresh task and all its interfaces belong to this apartment.
        let info = unsafe { def.RegistrationInfo()? };
        // SAFETY: the BSTR is live for this call.
        unsafe { info.SetAuthor(&BSTR::from("LingRan1715"))? };
        let description = BSTR::from(rust_i18n::t!("title.admin_task").as_ref());
        // SAFETY: the task description stays alive for the call.
        unsafe { info.SetDescription(&description)? };
        // SAFETY: same task, no out pointers.
        let principal = unsafe { def.Principal()? };
        // SAFETY: user is the current account's SID, kept alive for the call.
        unsafe { principal.SetUserId(&user)? };
        // SAFETY: documented logon type, no password.
        unsafe { principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)? };
        // SAFETY: valid run level for an interactive task.
        unsafe { principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)? };
        // SAFETY: settings belong to this task.
        let settings = unsafe { def.Settings()? };
        // SAFETY: COM boolean value passed by value.
        unsafe { settings.SetAllowDemandStart(true.into())? };
        // SAFETY: valid policy, no external pointer.
        unsafe { settings.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW)? };
        // SAFETY: COM boolean value passed by value.
        unsafe { settings.SetStopIfGoingOnBatteries(false.into())? };
        // SAFETY: as above.
        unsafe { settings.SetDisallowStartIfOnBatteries(false.into())? };
        // SAFETY: valid duration, live for the call. No three-day timeout for a resident.
        unsafe { settings.SetExecutionTimeLimit(&BSTR::from("PT0S"))? };
        // SAFETY: the returned collection belongs to the definition.
        let triggers = unsafe { def.Triggers()? };
        // SAFETY: supported trigger kind.
        let trigger = unsafe { triggers.Create(TASK_TRIGGER_LOGON)? };
        let logon: ILogonTrigger = trigger.cast()?;
        // SAFETY: the SID outlives the call.
        unsafe { logon.SetUserId(&user)? };
        // SAFETY: valid COM boolean.
        unsafe { trigger.SetEnabled(at_logon.into())? };
        // SAFETY: same task, no out pointers.
        let actions = unsafe { def.Actions()? };
        // SAFETY: the collection accepts executable actions.
        let action: IExecAction = unsafe { actions.Create(TASK_ACTION_EXEC)? }.cast()?;
        // SAFETY: each string is live throughout the corresponding call.
        unsafe { action.SetPath(&BSTR::from(self.exe.to_string_lossy().as_ref()))? };
        // SAFETY: the working directory is the same protected directory.
        unsafe { action.SetWorkingDirectory(&BSTR::from(dir.to_string_lossy().as_ref()))? };
        // SAFETY: constant argument without substitutions.
        unsafe { action.SetArguments(&BSTR::from(SESSION))? };
        Ok(def)
    }

    fn configure(&self, at_logon: bool, update: bool) -> Result<()> {
        let def = self.definition(at_logon)?;
        self.validate(&def)?;
        // The user may start the task but only administrators can edit it.
        let permissions = VARIANT::from(BSTR::from(format!(
            "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;{})",
            self.sid
        )));
        let op = if update { TASK_UPDATE } else { TASK_CREATE };
        let user = VARIANT::from(BSTR::from(self.sid.as_str()));
        // SAFETY: local task, no credentials, live interfaces and arguments.
        unsafe {
            self.root.RegisterTaskDefinition(
                &self.name,
                &def,
                op.0 | TASK_DONT_ADD_PRINCIPAL_ACE.0,
                &user,
                &VARIANT::default(),
                TASK_LOGON_INTERACTIVE_TOKEN,
                &permissions,
            )?
        };
        Ok(())
    }
}

fn logon_enabled(def: &ITaskDefinition) -> Result<bool> {
    let mut enabled = VARIANT_BOOL::default();
    // SAFETY: the collection belongs to the definition in this apartment.
    let triggers = unsafe { def.Triggers()? };
    // SAFETY: one-based index, a missing trigger is an error.
    let trigger = unsafe { triggers.get_Item(1)? };
    // SAFETY: initialized out parameter.
    unsafe { trigger.Enabled(&raw mut enabled)? };
    Ok(enabled.as_bool())
}

/// Setup is the only place which creates the task. A later change in Settings
/// can toggle its logon trigger, never recreate a task someone removed.
pub(super) fn set_logon(wanted: bool) -> std::io::Result<()> {
    fn apply(wanted: bool) -> Result<()> {
        let schedule = Scheduler::connect(protected_exe().ok_or(E_ACCESSDENIED)?)?;
        let task = schedule.existing()?.ok_or(E_FAIL)?;
        // SAFETY: the registered task belongs to this COM apartment.
        let def = unsafe { task.Definition()? };
        if logon_enabled(&def)? != wanted {
            schedule.configure(wanted, true)?;
        }
        Ok(())
    }
    apply(wanted).map_err(std::io::Error::other)
}

fn configure_session(action: &str) -> Result<()> {
    let exe = protected_exe().ok_or(E_ACCESSDENIED)?;
    if !elevation::is_elevated() {
        return Err(E_ACCESSDENIED.into());
    }
    // At sign-in Explorer can still be starting. Never switch to a different account.
    if action == SESSION {
        let deadline = Instant::now() + Duration::from_secs(25);
        while !elevation::same_desktop_admin() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    if !elevation::same_desktop_admin() {
        return Err(E_ACCESSDENIED.into());
    }
    let scheduler = Scheduler::connect(exe)?;
    let existing = scheduler.existing()?;
    match action {
        ENABLE => scheduler.configure(crate::settings::start_at_logon(), existing.is_some())?,
        DISABLE => {
            if existing.is_some() {
                // SAFETY: the account-specific task and its action were checked above.
                unsafe { scheduler.root.DeleteTask(&scheduler.name, 0)? };
            }
        }
        SESSION if existing.is_some() => super::super::sys::mark_admin_session(),
        _ => return Err(E_ACCESSDENIED.into()),
    }
    Ok(())
}

pub(crate) fn admin_command(args: &[String]) -> Option<ExitCode> {
    let action = args.get(1)?.as_str();
    if !matches!(action, ENABLE | DISABLE | SESSION) {
        return None;
    }
    // A clean upgrade can restore an existing search service in the same
    // approved Setup process. Never pass caller-supplied identities to it.
    let restore_index = action == ENABLE && args.len() == 3 && args[2] == "--restore-index";
    if (args.len() != 2 && !restore_index) || cfg!(feature = "admin-resident") {
        return Some(ExitCode::FAILURE);
    }
    rust_i18n::set_locale(&super::ui_locale());
    match configure_session(action) {
        Ok(()) if action == SESSION => None,
        Ok(()) if restore_index => {
            let Some(sid) = arke_indexd::sec::current_user_sid() else {
                return Some(ExitCode::FAILURE);
            };
            Some(arke_indexd::cli::run(
                vec!["install".into(), "--user".into(), sid],
                Some(crate::INDEXD_ARG),
            ))
        }
        Ok(()) => Some(ExitCode::SUCCESS),
        Err(err) => {
            log::error!("administrator session {action}: {err}");
            Some(ExitCode::FAILURE)
        }
    }
}

fn request_session(exe: PathBuf) -> Result<bool> {
    let scheduler = Scheduler::connect(exe)?;
    let Some(task) = scheduler.existing()? else {
        return Ok(true);
    };
    // SAFETY: Task Scheduler gets no arguments. A caller never supplies an elevated command.
    unsafe { task.Run(&VARIANT::default())? };
    let deadline = Instant::now() + Duration::from_secs(12);
    while !pipe::resident_exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(60));
    }
    Ok(pipe::resident_exists())
}

/// Called before taking the ordinary pipe. Once opted in, never silently create
/// another resident just because the scheduled one is still warming up.
pub(crate) fn start_if_configured() -> bool {
    let Some(exe) = protected_exe() else {
        return true;
    };
    match request_session(exe) {
        Ok(true) => return true,
        Ok(false) => log::warn!("administrator session did not become ready"),
        Err(err) => log::warn!("checking administrator session: {err}"),
    }
    super::desktop::info(&rust_i18n::t!("title.admin_session_unavailable"));
    false
}

/// An ordinary launch normally falls back to a separate window if the pipe
/// times out. In administrator mode this would unexpectedly change privileges.
pub(crate) fn administrator_configured() -> bool {
    protected_exe().is_some_and(|exe| {
        Scheduler::connect(exe)
            .and_then(|scheduler| scheduler.existing())
            .is_ok_and(|task| task.is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_administrator_actions_are_accepted() {
        for flag in [ENABLE, DISABLE, SESSION] {
            assert_eq!(
                admin_command(&["arke".into(), flag.into(), "extra".into()]),
                Some(ExitCode::FAILURE)
            );
        }
        for ordinary in [
            "--background",
            "--indexd",
            "-Embedding",
            "--version",
            "--quit",
            "--home",
        ] {
            assert!(admin_command(&["arke".into(), ordinary.into()]).is_none());
        }
        assert!(protected_exe().is_none());
    }

    #[test]
    fn task_definition_is_account_scoped_and_has_no_dynamic_arguments() {
        // Build in memory only. Never register, edit or start a task from a test.
        let mut scheduler = Scheduler::connect(std::env::current_exe().unwrap()).unwrap();
        for at_logon in [true, false] {
            let task = scheduler.definition(at_logon).unwrap();
            scheduler.validate(&task).unwrap();
            assert_eq!(logon_enabled(&task).unwrap(), at_logon);
        }
        let task = scheduler.definition(true).unwrap();
        scheduler.exe.set_file_name("other.exe");
        assert!(scheduler.validate(&task).is_err());
    }

    #[test]
    fn account_and_executable_are_not_interchangeable() {
        assert_ne!(task_name("account1"), task_name("account2"));
        let installed = Path::new(r"C:\Program Files\Arke-Integrated\arke.exe");
        assert!(same_path(
            installed,
            Path::new(r"c:\program files\arke-integrated\Arke.exe")
        ));
        assert!(!same_path(installed, Path::new(r"C:\Arke\arke.exe")));
        assert!(!same_path(
            installed,
            Path::new(r"C:\Program Files\Arke-Integrated\other.exe")
        ));
    }
}
