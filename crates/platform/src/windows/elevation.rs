// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Arke doesn't run as administrator alone (#451).
//!
//! A program running as administrator that opens a folder while the folder verbs run the command
//! (not Arke's COM class: registrations from before 0.9.2, or a per-machine install where COM
//! refuses the class) starts `arke.exe` as administrator too. Such an Arke hands the folder to the
//! resident Arke as usual, but never becomes the resident Arke itself: with none running it starts
//! again through the desktop shell, whose programs run as the user, and exits
//! (`redirection_guard::relaunch`). When no standard copy can be had (no shell, or the copy the
//! shell started is elevated again) it opens its window as administrator, without residency, and
//! says so in the log. So does an Arke started as another account (an administrator's, typed into
//! the UAC prompt): the shell would start it as the account signed in (#1036).
//!
//! An already elevated desktop of the same account can host a restricted resident.
//! Never request elevation or change UAC policy to obtain one.

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::Security::{
    GetLengthSid, GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation,
    TokenUser,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::Owned;

/// The desktop shell, as an elevated Arke sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shell {
    /// No desktop shell window (Explorer isn't running, or another shell replaces it).
    Missing,
    /// The shell runs elevated under the same verified user.
    Elevated,
    /// The shell runs as the user: what it starts isn't elevated.
    Standard,
    /// The shell runs as another account or its account cannot be verified.
    OtherUser,
}

/// What a starting Arke does about running as administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Ordinary residency and shell integration.
    Normal,
    /// Already elevated like the desktop. No COM or automation, restricted pipe only.
    ElevatedDesktop,
    /// Elevated alone: never become resident; with no resident Arke to hand over to, start again
    /// through the desktop shell and exit.
    Relaunch,
    /// Elevated alone, and a standard copy can't be had: never become resident; open the window
    /// here.
    Standalone(Why),
}

/// Why [`Plan::Standalone`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// This is the copy the shell started, and it is elevated all the same.
    StillElevated,
    /// No desktop shell runs to start the copy (a shell replacement, a service session).
    NoShell,
    /// The shell runs as another account, and so would the copy.
    OtherUser,
}

/// The plan, from whether this process is `elevated`, whether it is the copy a relaunch started
/// (`relaunched`) and the shell. A relaunched copy never relaunches again, so nothing loops.
pub(crate) const fn decide(elevated: bool, relaunched: bool, shell: Shell) -> Plan {
    match (elevated, relaunched, shell) {
        (false, ..) => Plan::Normal,
        (true, _, Shell::Elevated) => Plan::ElevatedDesktop,
        (true, true, _) => Plan::Standalone(Why::StillElevated),
        (true, false, Shell::Missing) => Plan::Standalone(Why::NoShell),
        (true, false, Shell::OtherUser) => Plan::Standalone(Why::OtherUser),
        (true, false, Shell::Standard) => Plan::Relaunch,
    }
}

/// [`decide`] for this process; the shell is only looked at when this process is elevated.
pub fn plan() -> Plan {
    // SAFETY: GetCurrentProcess returns a borrowed pseudo handle.
    match process_elevated(unsafe { GetCurrentProcess() }) {
        Some(false) => Plan::Normal,
        Some(true) => decide(true, super::redirection_guard::relaunched(), shell()),
        None => Plan::Standalone(Why::StillElevated),
    }
}

/// An elevated Arke ([`plan`] isn't [`Plan::Normal`]) that would become resident: starts again
/// through the desktop shell when that gives a standard copy. `true`: the new copy is starting,
/// this one exits now; `false`: it runs here, without residency (the log says why).
pub fn start_unelevated(plan: Plan) -> bool {
    match plan {
        Plan::Normal | Plan::ElevatedDesktop => false,
        Plan::Relaunch => match super::redirection_guard::relaunch() {
            Ok(()) => {
                log::info!("started as administrator: started again through the desktop shell");
                true
            }
            Err(err) => {
                log::warn!(
                    "started as administrator, and starting again through the desktop shell \
                     failed ({err}): running without residency"
                );
                false
            }
        },
        Plan::Standalone(why) => {
            log::warn!(
                "started as administrator and no standard copy can be started ({why:?}): running \
                 without residency"
            );
            false
        }
    }
}

/// Legacy logon migration must not touch a different account entered in UAC.
/// If either identity cannot be determined, decline to migrate its settings.
pub fn same_desktop_admin() -> bool {
    if !is_elevated() {
        return false;
    }
    let Ok(shell) = shell_process() else {
        return false;
    };
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let ours = process_user(unsafe { GetCurrentProcess() });
    ours.is_some() && ours == process_user(*shell)
}

fn shell_process() -> Result<Owned<HANDLE>, Shell> {
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    // SAFETY: no arguments; it only returns a window handle, or null.
    let window = unsafe { GetShellWindow() };
    if window.is_invalid() {
        return Err(Shell::Missing);
    }
    let mut pid = 0u32;
    // SAFETY: a window handle (a stale one only makes the call fail); pid is a valid out pointer.
    if unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) } == 0 || pid == 0 {
        return Err(Shell::Standard);
    }
    // SAFETY: plain call; no pointers.
    let process = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(process) => process,
        Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() => return Err(Shell::OtherUser),
        Err(_) => return Err(Shell::Standard),
    };
    // SAFETY: OpenProcess returned a new handle that only this function holds.
    Ok(unsafe { Owned::new(process) })
}

/// A shell whose token can't be read counts as standard: the relaunched copy checks again.
fn shell() -> Shell {
    let process = match shell_process() {
        Ok(process) => process,
        Err(state) => return state,
    };
    let elevated = process_elevated(*process);
    let theirs = process_user(*process);
    drop(process);
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let ours = process_user(unsafe { GetCurrentProcess() });
    classify_shell(elevated, ours.as_deref(), theirs.as_deref())
}

fn classify_shell(elevated: Option<bool>, ours: Option<&[u8]>, theirs: Option<&[u8]>) -> Shell {
    if ours.is_none() || ours != theirs {
        Shell::OtherUser
    } else if elevated == Some(true) {
        Shell::Elevated
    } else {
        Shell::Standard
    }
}

/// The account `process` runs as, as its SID's bytes; `None` when it can't be read.
fn process_user(process: HANDLE) -> Option<Vec<u8>> {
    let mut token = HANDLE::default();
    // SAFETY: process is a valid handle; token is a valid out pointer.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }.ok()?;
    // SAFETY: OpenProcessToken returned a new handle that only this function holds.
    let token = unsafe { Owned::new(token) };
    // A TOKEN_USER followed by its SID (68 bytes at most); u64s keep it aligned.
    let mut buf = [0u64; 16];
    let mut len = 0u32;
    // SAFETY: buf and len are valid for the call, and the length passed is buf's size.
    let read = unsafe {
        GetTokenInformation(
            *token,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            size_of_val(&buf) as u32,
            &raw mut len,
        )
    };
    drop(token);
    read.ok()?;
    // SAFETY: the call filled buf with a TOKEN_USER, which starts it.
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    // SAFETY: the SID lies within buf and is valid.
    let size = unsafe { GetLengthSid(sid) } as usize;
    // SAFETY: as above; it is `size` bytes long.
    Some(unsafe { std::slice::from_raw_parts(sid.0.cast::<u8>(), size) }.to_vec())
}

/// Whether this process runs as administrator (its token is elevated).
pub fn is_elevated() -> bool {
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let process = unsafe { GetCurrentProcess() };
    process_elevated(process).unwrap_or(false)
}

/// Whether `process`'s token is elevated; `None` when it can't be read.
fn process_elevated(process: HANDLE) -> Option<bool> {
    let mut token = HANDLE::default();
    // SAFETY: process is a valid handle; token is a valid out pointer.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }.ok()?;
    // SAFETY: OpenProcessToken returned a new handle that only this function holds.
    let token = unsafe { Owned::new(token) };
    token_elevated(*token)
}

/// Read-only diagnostics. A failed query is deliberately distinct from a standard token.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AccessLevels {
    /// Membership, including the filtered token of an administrator using UAC.
    pub administrator: Option<bool>,
    /// The actual token of this process.
    pub process: Option<bool>,
    /// The shell in this session, only if its owner can be matched to the current user.
    pub desktop: Option<bool>,
}

/// Inspect the process and desktop independently. Do not request elevation or a relaunch.
#[must_use]
pub fn access_levels() -> AccessLevels {
    // SAFETY: GetCurrentProcess always supplies a valid pseudo-handle.
    let process = unsafe { GetCurrentProcess() };
    let desktop = shell_process().ok().and_then(|shell| {
        let owner = process_user(*shell)?;
        (owner == process_user(process)?)
            .then(|| process_elevated(*shell))
            .flatten()
    });
    AccessLevels {
        administrator: administrator(process),
        process: process_elevated(process),
        desktop,
    }
}

fn administrator(process: HANDLE) -> Option<bool> {
    use windows::Win32::Security::{
        CheckTokenMembership, CreateWellKnownSid, PSID, TOKEN_ELEVATION_TYPE, TokenElevationType,
        TokenElevationTypeFull, TokenElevationTypeLimited, WinBuiltinAdministratorsSid,
    };
    let mut token = HANDLE::default();
    // SAFETY: the handle is borrowed and the output is writable.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }.ok()?;
    // SAFETY: a successful call transferred ownership.
    let token = unsafe { Owned::new(token) };
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut len = 0;
    // SAFETY: the buffer is exactly one TOKEN_ELEVATION_TYPE.
    unsafe {
        GetTokenInformation(
            *token,
            TokenElevationType,
            Some((&raw mut kind).cast()),
            size_of::<TOKEN_ELEVATION_TYPE>() as u32,
            &raw mut len,
        )
    }
    .ok()?;
    if kind == TokenElevationTypeLimited || kind == TokenElevationTypeFull {
        return Some(true);
    }
    // A default token need not belong to a standard account (e.g. a built-in administrator).
    let mut storage = [0_u32; 17];
    let sid = PSID(storage.as_mut_ptr().cast());
    len = size_of_val(&storage) as u32;
    let mut enabled = windows::core::BOOL::default();
    // SAFETY: the aligned SID storage is live until both calls have returned.
    unsafe { CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(sid), &raw mut len) }
        .ok()?;
    // SAFETY: the successfully initialized SID and the output BOOL both remain valid.
    unsafe { CheckTokenMembership(None, sid, &raw mut enabled) }.ok()?;
    Some(enabled.as_bool())
}

/// Elevation of an open process or impersonation token. Unknown is not authorization.
pub fn token_elevated(token: HANDLE) -> Option<bool> {
    let mut elevation = TOKEN_ELEVATION::default();
    let mut len = 0u32;
    // SAFETY: the buffer is the TOKEN_ELEVATION above and the length passed is its size.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut len,
        )
    };
    read.ok()?;
    Some(elevation.TokenIsElevated != 0)
}

/// The SID (string form, `S-1-5-21-…`) of the account this process runs as; `None` when it can't
/// be read. "Get access permanently" grants this account, and passes it to the elevated run, which
/// may run as another account (an administrator's typed into the UAC prompt).
pub fn user_sid() -> Option<String> {
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let bytes = process_user(unsafe { GetCurrentProcess() })?;
    // Room for the largest SID (68 bytes); u64s keep it aligned.
    let mut sid = [0u64; 16];
    if bytes.len() > size_of_val(&sid) {
        return None;
    }
    // SAFETY: `sid` has room for the bytes (checked above), and the two don't overlap.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), sid.as_mut_ptr().cast::<u8>(), bytes.len());
    }
    sid_text(windows::Win32::Security::PSID(sid.as_mut_ptr().cast()))
}

/// The string form (`S-1-5-21-…`) of the SID at `sid`, a valid SID.
pub(crate) fn sid_text(sid: windows::Win32::Security::PSID) -> Option<String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut text = windows::core::PWSTR::null();
    // SAFETY: `sid` is valid (the caller's word); `text` is a valid out pointer.
    unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.ok()?;
    // SAFETY: the call returned a NUL-terminated string, freed below once read.
    let out = unsafe { text.to_string() }.ok();
    // SAFETY: the string was allocated by the call with LocalAlloc; freed once.
    let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    out
}

/// The SID (string form) of the account signed in to this session's desktop, when it isn't the
/// one this process runs as (an administrator's typed into the UAC prompt, #1036); `None`
/// otherwise or when it can't be told. Read once.
fn other_desktop_user() -> Option<&'static str> {
    use windows::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SESSION, WTSDomainName, WTSFreeMemory, WTSQuerySessionInformationW, WTSUserName,
    };
    static SID: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    SID.get_or_init(|| {
        let query = |class| {
            let mut text = windows::core::PWSTR::null();
            let mut len = 0u32;
            // SAFETY: this session on this server; both out pointers are valid.
            unsafe {
                WTSQuerySessionInformationW(
                    None,
                    WTS_CURRENT_SESSION,
                    class,
                    &raw mut text,
                    &raw mut len,
                )
            }
            .ok()?;
            // SAFETY: the call returned a NUL-terminated string, freed below once read.
            let out = unsafe { text.to_string() }.ok();
            // SAFETY: allocated by the call; freed once.
            unsafe { WTSFreeMemory(text.0.cast()) };
            out.filter(|s| !s.is_empty())
        };
        let user = query(WTSUserName)?;
        let name = match query(WTSDomainName) {
            Some(domain) => format!(r"{domain}\{user}"),
            None => user,
        };
        let desktop = account_sid(&name)?;
        (user_sid()? != desktop).then_some(desktop)
    })
    .as_deref()
}
/// Resolve a Task Scheduler or desktop account name to a SID. Windows can return
/// either a bare name or a qualified account for the same task.
pub fn account_sid(name: &str) -> Option<String> {
    use windows::Win32::Security::{LookupAccountNameW, PSID, SID_NAME_USE};
    if name.is_empty() || name.contains('\0') {
        return None;
    }
    let name = arke_core::wide(name);
    // Room for the largest SID (68 bytes); u64s keep it aligned.
    let mut sid = [0u64; 16];
    let mut sid_len = size_of_val(&sid) as u32;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut kind = SID_NAME_USE::default();
    // SAFETY: every buffer is valid for the length passed with it.
    unsafe {
        LookupAccountNameW(
            None,
            windows::core::PCWSTR(name.as_ptr()),
            Some(PSID(sid.as_mut_ptr().cast())),
            &raw mut sid_len,
            Some(windows::core::PWSTR(domain.as_mut_ptr())),
            &raw mut domain_len,
            &raw mut kind,
        )
    }
    .ok()?;
    let desktop = PSID(sid.as_mut_ptr().cast());
    sid_text(desktop)
}

/// Whether the desktop's account has its apps in light mode (`AppsUseLightTheme`), when Arke runs
/// as another account: "System" then follows the desktop it is drawn on, not its own account's
/// profile, which nobody signs in to (#1118). `None` when Arke runs as the desktop's account, or
/// that profile can't be read. Read at most every two seconds; registry reads only.
pub fn desktop_user_light_theme() -> Option<bool> {
    use std::time::{Duration, Instant};
    use windows::Win32::System::Registry::HKEY_USERS;
    static READ: parking_lot::Mutex<Option<(Instant, Option<bool>)>> =
        parking_lot::Mutex::new(None);
    let sid = other_desktop_user()?;
    let mut read = READ.lock();
    if let Some((at, light)) = *read
        && at.elapsed() < Duration::from_secs(2)
    {
        return light;
    }
    let key = format!(r"{sid}\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let light =
        crate::windows::read_reg_dword(HKEY_USERS, &key, "AppsUseLightTheme").map(|v| v != 0);
    *read = Some((Instant::now(), light));
    light
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run as the desktop's own account (the tests' case), "System" follows Arke's own profile.
    #[test]
    fn the_desktops_own_account_has_no_other_theme() {
        assert_eq!(other_desktop_user(), None);
        assert_eq!(desktop_user_light_theme(), None);
    }

    const SHELLS: [Shell; 4] = [
        Shell::Standard,
        Shell::Missing,
        Shell::Elevated,
        Shell::OtherUser,
    ];

    /// #1036: an administrator's account typed into the UAC prompt stays the one Arke runs as.
    #[test]
    fn another_accounts_start_is_not_handed_to_the_desktop() {
        assert_eq!(
            decide(true, false, Shell::OtherUser),
            Plan::Standalone(Why::OtherUser)
        );
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
        let ours = process_user(unsafe { GetCurrentProcess() });
        assert!(ours.is_some_and(|sid| sid.len() >= 12));
    }

    #[test]
    fn a_standard_start_is_left_alone() {
        for relaunched in [false, true] {
            for shell in SHELLS {
                assert_eq!(decide(false, relaunched, shell), Plan::Normal);
            }
        }
    }

    #[test]
    fn an_elevated_start_relaunches_only_when_the_shell_gives_a_standard_copy() {
        assert_eq!(decide(true, false, Shell::Standard), Plan::Relaunch);
        assert_eq!(
            decide(true, false, Shell::Missing),
            Plan::Standalone(Why::NoShell)
        );
        // The copy the shell started is elevated again: never a second relaunch.
        assert_eq!(
            decide(true, true, Shell::Standard),
            Plan::Standalone(Why::StillElevated)
        );
        assert_eq!(
            decide(true, true, Shell::Missing),
            Plan::Standalone(Why::StillElevated)
        );
    }

    #[test]
    fn only_a_verified_same_user_elevated_desktop_can_host_a_restricted_resident() {
        let me = Some(&[1u8][..]);
        let other = Some(&[2u8][..]);
        for relaunched in [false, true] {
            assert_eq!(
                decide(true, relaunched, classify_shell(Some(true), me, me)),
                Plan::ElevatedDesktop
            );
            for (ours, theirs) in [(me, other), (me, None), (None, me), (None, None)] {
                let shell = classify_shell(Some(true), ours, theirs);
                assert!(matches!(
                    decide(true, relaunched, shell),
                    Plan::Standalone(_)
                ));
            }
        }
        assert_eq!(classify_shell(None, me, me), Shell::Standard);
        assert_eq!(classify_shell(Some(false), me, me), Shell::Standard);
    }
}
