//! Setup directory checks and compatibility for the old, per-account high-privilege logon task.
//! This module can inspect and retire an exact match. It cannot start or register a task.
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, IRegisteredTask, ITaskDefinition, ITaskFolder, ITaskService,
    TASK_LOGON_INTERACTIVE_TOKEN, TASK_LOGON_TYPE, TASK_RUNLEVEL_HIGHEST, TASK_RUNLEVEL_TYPE,
    TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Error, Interface, Result};

use super::{elevation, fileops::Com};
use arke_platform::windows::install_dir;

const SESSION: &str = "--admin-session";
const CHECK: &str = "--check-legacy-logon";
const MIGRATE: &str = "--migrate-legacy-logon";
const RESTORE: &str = "--restore-user-logon";
const RESTORE_INDEX: &str = "--restore-index";
const FOUND: u8 = 10;

fn machine_dir() -> Option<PathBuf> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let read = |value| {
        super::read_reg_string(
            HKEY_LOCAL_MACHINE,
            crate::uninstall::SETUP_UNINSTALL_KEY,
            value,
        )
    };
    if read("Publisher")? != "LingRan1715" {
        return None;
    }
    let dir = PathBuf::from(read("InstallLocation")?);
    dir.is_absolute().then_some(dir)
}

pub(crate) fn machine_install(exe: &Path) -> bool {
    machine_dir().is_some_and(|dir| same_path(exe, &dir.join("arke.exe")))
}

fn protected_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if crate::paths::is_portable()
        || !machine_install(&exe)
        || !install_dir::check(exe.parent()?, true, false)
    {
        return None;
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

        let mut user = BSTR::new();
        let mut dir = BSTR::new();
        let mut author = BSTR::new();
        let mut owner = BSTR::new();
        // SAFETY: these COM interfaces belong to this apartment. The caller owns the empty BSTR.
        unsafe { principal.UserId(&raw mut user)? };
        // SAFETY: valid output string for the working directory.
        unsafe { action.WorkingDirectory(&raw mut dir)? };
        // SAFETY: the live task definition owns the registration.
        let info = unsafe { def.RegistrationInfo()? };
        // SAFETY: valid output string for the author.
        unsafe { info.Author(&raw mut author)? };
        // SAFETY: query this definition's trigger collection.
        let triggers = unsafe { def.Triggers()? };
        // SAFETY: count is a writable integer.
        unsafe { triggers.Count(&raw mut count)? };
        // SAFETY: one-based collection. Missing or non-logon triggers fail here.
        let trigger: ILogonTrigger = unsafe { triggers.get_Item(1)? }.cast()?;
        // SAFETY: owner is an empty owned BSTR.
        unsafe { trigger.UserId(&raw mut owner)? };
        if count != 1
            || author != "LingRan1715"
            || !same_path(
                Path::new(&dir.to_string()),
                self.exe.parent().ok_or(E_FAIL)?,
            )
            || !same_account(&user.to_string(), &self.sid)
            || !same_account(&owner.to_string(), &self.sid)
        {
            return Err(E_ACCESSDENIED.into());
        }
        Ok(())
    }
}

fn same_account(name: &str, sid: &str) -> bool {
    if name.starts_with("S-1-") {
        return name == sid;
    }
    elevation::account_sid(name).as_deref() == Some(sid)
}

fn restore_shortcut(enabled: bool, path: &Path) -> Result<()> {
    if enabled {
        super::set_shortcut(path, true, "--background")
            .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    }
    Ok(())
}

/// The logged-in user's shortcut is written only by an ordinary process. Setup can
/// itself have been launched by the old elevated session, even with runasoriginaluser.
fn restore_logon() -> Result<()> {
    match elevation::plan() {
        elevation::Plan::Normal => {
            let appdata = super::appdata().map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            restore_shortcut(
                crate::settings::start_at_logon(),
                &super::autostart_shortcut(&appdata),
            )
        }
        plan if elevation::start_unelevated(plan) => Ok(()),
        _ => Err(E_ACCESSDENIED.into()),
    }
}

fn migrate(action: &str) -> Result<ExitCode> {
    let exe = protected_exe().ok_or(E_ACCESSDENIED)?;
    if action == RESTORE {
        restore_logon()?;
        return Ok(ExitCode::SUCCESS);
    }
    if !elevation::is_elevated() {
        return Err(E_ACCESSDENIED.into());
    }
    if action == RESTORE_INDEX {
        if !elevation::same_desktop_admin() {
            return Err(E_ACCESSDENIED.into());
        }
        let sid = arke_indexd::sec::current_user_sid().ok_or(E_ACCESSDENIED)?;
        return Ok(arke_indexd::cli::run(
            vec!["install".into(), "--user".into(), sid],
            Some(crate::INDEXD_ARG),
        ));
    }
    let scheduler = Scheduler::connect(exe)?;
    if scheduler.existing()?.is_none() {
        return Ok(ExitCode::SUCCESS);
    }
    if !elevation::same_desktop_admin() {
        return Err(E_ACCESSDENIED.into());
    }
    match action {
        CHECK => Ok(ExitCode::from(FOUND)),
        MIGRATE => {
            // SAFETY: existing() just verified the definition for this account and this exe.
            unsafe { scheduler.root.DeleteTask(&scheduler.name, 0)? };
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(E_ACCESSDENIED.into()),
    }
}

pub(crate) fn migration_command(args: &[String]) -> Option<ExitCode> {
    let mut rest = args.get(1..)?;
    // Setup runs its own bundled copy before touching or starting an installed file.
    if matches!(
        rest.first()?.as_str(),
        "--setup-check-dir" | "--setup-create-dir" | "--setup-upgrade-dir"
    ) {
        let [action, dir] = rest else {
            return Some(ExitCode::FAILURE);
        };
        let path = Path::new(dir);
        let upgrade = action == "--setup-upgrade-dir";
        let create = action == "--setup-create-dir";
        let allowed = (!create || elevation::is_elevated())
            && (!upgrade || machine_install(&path.join("arke.exe")))
            && install_dir::check(path, upgrade, create);
        return Some(if allowed {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    if let [first, second] = rest
        && first == super::redirection_guard::RELAUNCHED_ARG
        && second == RESTORE
    {
        rest = &rest[1..];
    }
    let flag = rest.first()?.as_str();
    match flag {
        SESSION | "--admin-enable" | "--admin-disable" => return Some(ExitCode::FAILURE),
        CHECK | MIGRATE | RESTORE | RESTORE_INDEX => {}
        _ => return None,
    }
    if rest.len() != 1 {
        return Some(ExitCode::FAILURE);
    }
    Some(migrate(flag).unwrap_or_else(|err| {
        log::error!("logon migration {flag}: {err}");
        ExitCode::FAILURE
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_probes_reject_missing_extra_or_unregistered_destinations() {
        for action in [
            "--setup-check-dir",
            "--setup-create-dir",
            "--setup-upgrade-dir",
        ] {
            let mut args = vec!["arke".into(), action.into()];
            assert_eq!(migration_command(&args), Some(ExitCode::FAILURE));
            args.push(r"relative\Arke".into());
            assert_eq!(migration_command(&args), Some(ExitCode::FAILURE));
            args.push("extra".into());
            assert_eq!(migration_command(&args), Some(ExitCode::FAILURE));
        }
        assert!(!machine_install(Path::new(r"D:\Other\not-arke.exe")));
    }

    #[test]
    fn no_legacy_action_starts_a_session_or_takes_extra_parameters() {
        for flag in [
            "--admin-enable",
            "--admin-disable",
            SESSION,
            CHECK,
            MIGRATE,
            RESTORE,
            RESTORE_INDEX,
        ] {
            assert_eq!(
                migration_command(&["arke".into(), flag.into(), "extra".into()]),
                Some(ExitCode::FAILURE)
            );
        }
        for flag in ["--admin-enable", "--admin-disable", SESSION] {
            assert_eq!(
                migration_command(&["arke".into(), flag.into()]),
                Some(ExitCode::FAILURE)
            );
        }
        for flag in [
            "--background",
            "--indexd",
            "-Embedding",
            "--version",
            "--quit",
            "--home",
        ] {
            assert!(migration_command(&["arke".into(), flag.into()]).is_none());
        }
        assert!(protected_exe().is_none());
    }

    #[test]
    #[ignore = "read-only inspection of an existing administrator task"]
    fn verify_installed_legacy_definition_without_changes() {
        let exe = machine_dir().unwrap().join("arke.exe");
        let mut scheduler = Scheduler::connect(exe).unwrap();
        let task = scheduler
            .existing()
            .unwrap()
            .expect("no installed legacy task to check");
        // SAFETY: read only the registration returned to our COM apartment.
        let definition = unsafe { task.Definition() }.unwrap();
        scheduler.name = BSTR::from(format!("Arke missing test {}", std::process::id()));
        assert!(scheduler.existing().unwrap().is_none());
        scheduler.exe.set_file_name("other.exe");
        assert!(scheduler.validate(&definition).is_err());
        scheduler.exe.set_file_name("arke.exe");
        scheduler.sid = "S-1-5-21-1-2-3-1001".to_owned();
        assert!(scheduler.validate(&definition).is_err());
    }

    #[test]
    fn startup_preference_only_creates_an_ordinary_shortcut_when_enabled() {
        let temp = tempfile::tempdir().unwrap();
        let link = super::super::autostart_shortcut(temp.path());
        restore_shortcut(false, &link).unwrap();
        assert!(!link.exists());
        restore_shortcut(true, &link).unwrap();
        let before = std::fs::read(&link).unwrap();
        let background = arke_core::wide("--background");
        let bytes: Vec<_> = background[..background.len() - 1]
            .iter()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        assert!(before.windows(bytes.len()).any(|s| s == bytes));
        restore_shortcut(false, &link).unwrap();
        assert_eq!(std::fs::read(link).unwrap(), before);
    }

    #[test]
    fn aliases_must_resolve_to_the_same_account() {
        let sid = arke_indexd::sec::current_user_sid().unwrap();
        assert!(same_account(&sid, &sid));
        assert!(!same_account("", &sid));
        assert!(!same_account("S-1-5-21-1-2-3-1001", &sid));
        if let Ok(name) = std::env::var("USERNAME") {
            assert!(same_account(&name, &sid));
        }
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
