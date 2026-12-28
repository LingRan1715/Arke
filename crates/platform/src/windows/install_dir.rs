// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Machine installs must not run files that an ordinary user can replace.
//! Inspect the whole path from the drive down, before entering each directory.
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HLOCAL;
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
};
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW, GetVolumeInformationW,
};
use windows::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, FILE_PERSISTENT_ACLS,
};
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::core::{Owned, PCWSTR, w};

use super::elevation::sid_text;

pub mod program;
pub mod users;

fn trusted(sid: PSID) -> bool {
    // Local System, built-in Administrators and the Windows Modules Installer.
    !sid.is_invalid()
        && matches!(
            sid_text(sid).as_deref(),
            Some(
                "S-1-5-18"
                    | "S-1-5-32-544"
                    | "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
            )
        )
}

fn unsafe_grant(mask: u32, flags: u8, ancestor: bool) -> bool {
    // Parents can allow creation of siblings, but not removal or redirection of our path.
    // In the installation itself, include grants inherited by future program files.
    if ancestor && u32::from(flags) & INHERIT_ONLY_ACE.0 != 0 {
        return false;
    }
    // Generic write/all, WRITE_OWNER, WRITE_DAC, DELETE, write attributes, delete child.
    let replace = 0x500d_0140;
    let write = 0x0016; // write/add file, append/add directory, write EA
    mask & (if ancestor { replace } else { replace | write }) != 0
}

fn protected(path: &Path, ancestor: bool) -> bool {
    let name = arke_core::wide(path.as_os_str());
    let mut owner = PSID::default();
    let mut acl = std::ptr::null_mut();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: all outputs are valid and the path remains NUL-terminated for the call.
    let status = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            Some(&raw mut acl),
            None,
            &raw mut sd,
        )
    };
    if status.is_err() {
        return false;
    }
    // SAFETY: the returned descriptor owns the SID and ACL until LocalFree on drop.
    let _memory = unsafe { Owned::new(HLOCAL(sd.0)) };
    if acl.is_null() || !trusted(owner) {
        return false;
    }
    // SAFETY: the OS supplied this non-null ACL in the live descriptor.
    let count = unsafe { (*acl).AceCount };
    for i in 0..u32::from(count) {
        let mut ptr = std::ptr::null_mut();
        // SAFETY: i is in range and ptr is a valid out parameter.
        if unsafe { GetAce(acl, i, &raw mut ptr) }.is_err() {
            return false;
        }
        // SAFETY: every ACE from GetAce starts with this header.
        let header = unsafe { &*ptr.cast::<ACE_HEADER>() };
        match u32::from(header.AceType) {
            ACCESS_DENIED_ACE_TYPE => continue,
            ACCESS_ALLOWED_ACE_TYPE => {}
            _ => return false,
        }
        // SAFETY: a standard access-allowed ACE has a mask and a SID at SidStart.
        let ace = unsafe { &*ptr.cast::<ACCESS_ALLOWED_ACE>() };
        let sid = PSID((&raw const ace.SidStart).cast_mut().cast());
        if unsafe_grant(ace.Mask, header.AceFlags, ancestor) && !trusted(sid) {
            // CREATOR OWNER only expands on creation. Only trusted accounts can create here.
            if u32::from(header.AceFlags) & INHERIT_ONLY_ACE.0 == 0
                || sid_text(sid).as_deref() != Some("S-1-3-0")
            {
                return false;
            }
        }
    }
    true
}

fn fixed_disk(root: &Path) -> bool {
    let wide = arke_core::wide(root.as_os_str());
    let root = PCWSTR(wide.as_ptr());
    let mut flags = 0;
    // SAFETY: root points to a live NUL-terminated drive root.
    if unsafe { GetDriveTypeW(root) } != DRIVE_FIXED {
        return false;
    }
    // SAFETY: the same root is live, flags is writable.
    unsafe { GetVolumeInformationW(root, None, None, None, Some(&raw mut flags), None) }.is_ok()
        && flags & FILE_PERSISTENT_ACLS != 0
}

fn create_private_dir(path: &Path) -> bool {
    // Set the DACL at creation, never change an existing directory's permissions.
    let sddl = w!("O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)");
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: static NUL-terminated SDDL and a writable descriptor pointer.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl,
            SDDL_REVISION_1,
            &raw mut sd,
            None,
        )
    }
    .is_err()
    {
        return false;
    }
    // SAFETY: the OS allocated sd for this call. Owned frees it after creation.
    let _memory = unsafe { Owned::new(HLOCAL(sd.0)) };
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: false.into(),
    };
    let path = arke_core::wide(path.as_os_str());
    // SAFETY: the attributes, descriptor and name remain live throughout the call.
    unsafe { CreateDirectoryW(PCWSTR(path.as_ptr()), Some(&raw const attrs)) }.is_ok()
}

fn local_path(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    if !text.as_bytes().first()?.is_ascii_alphabetic() || !text.get(1..)?.starts_with(":\\") {
        return None;
    }
    for part in text.get(3..)?.split('\\') {
        arke_core::path::validate_file_name(part).ok()?;
    }
    Some(PathBuf::from(text.get(..3)?))
}

fn normal(path: &Path, dir: bool) -> bool {
    path.symlink_metadata().is_ok_and(|m| {
        m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && m.is_dir() == dir
    })
}

/// Upgrade identity shared only with the previous LingRan edition.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{B19CB57D-B67F-427C-A48C-134CD1D8031F}_is1";

/// The location recorded for the all-users edition by this publisher.
#[must_use]
pub fn registered() -> Option<std::path::PathBuf> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let read = |value| super::read_reg_string(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, value);
    if read("Publisher")? != "LingRan1715" {
        return None;
    }
    let dir = std::path::PathBuf::from(read("InstallLocation")?);
    dir.is_absolute().then_some(dir)
}

/// Match the install record, including when a shortcut used a different case.
/// Callers must still check the directory's permissions and program files.
#[must_use]
pub fn is_registered(dir: &Path) -> bool {
    registered().is_some_and(|expected| same_directory(&expected, dir))
}

/// The executable in a per-user backup may use the installer's casing rather
/// than the recovery shortcut's. Check the directory even if the file is lost.
#[must_use]
pub fn same_program(recorded: &Path, expected: &Path) -> bool {
    if local_path(recorded).is_none() || local_path(expected).is_none() {
        return false;
    }
    let (Some(a), Some(b)) = (recorded.parent(), expected.parent()) else {
        return false;
    };
    let (Some(old), Some(name)) = (recorded.file_name(), expected.file_name()) else {
        return false;
    };
    if !old.eq_ignore_ascii_case(name) || !same_directory(a, b) {
        return false;
    }
    old == name
        || (normal(recorded, false)
            && normal(expected, false)
            && matches!(
                (recorded.canonicalize(), expected.canonicalize()),
                (Ok(x), Ok(y)) if x == y
            ))
}

fn same_directory(expected: &Path, actual: &Path) -> bool {
    let (Some(a), Some(b)) = (expected.to_str(), actual.to_str()) else {
        return false;
    };
    let (a, b) = (a.trim_end_matches('\\'), b.trim_end_matches('\\'));
    let (left, right) = (Path::new(a), Path::new(b));
    if local_path(left).is_none() || local_path(right).is_none() {
        return false;
    }
    if a == b {
        return true;
    }
    // A case-sensitive directory can contain two siblings with the same folded name.
    // Never accept arbitrary aliases or two failed lookups as an identity match.
    (a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase())
        && left.ancestors().all(|p| normal(p, true))
        && right.ancestors().all(|p| normal(p, true))
        && matches!((left.canonicalize(), right.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// A fresh install may create only its final directory. Existing installs must
/// already be registered by the caller and contain only protected program files.
pub fn check(dir: &Path, upgrade: bool, create: bool) -> bool {
    trusted_files(dir, upgrade, create)
        && (!upgrade
            || (dir.join("unins000.exe").is_file()
                && ["limen.exe", "arke.exe", "limen-recovery.exe"]
                    .iter()
                    .any(|name| dir.join(name).is_file())))
}

/// During a first install Inno may not have committed its uninstall record yet.
/// Only its own protected copy of the recovery tool can accept a staged executable.
#[must_use]
pub fn setup_allowed(dir: &Path) -> bool {
    trusted_files(dir, true, false) && dir.join("limen-recovery.exe").is_file()
}

/// Offline recovery still needs to check a protected directory after the main file is lost.
#[must_use]
pub fn recovery_allowed(dir: &Path) -> bool {
    setup_allowed(dir)
        && dir.join("unins000.exe").is_file()
        && dir.join("limen.exe.kept").is_file()
        && dir.join("limen.exe.kept.sha256").is_file()
}

fn trusted_files(dir: &Path, upgrade: bool, create: bool) -> bool {
    let Some(root) = local_path(dir) else {
        return false;
    };
    if !fixed_disk(&root) {
        return false;
    }
    let parents: Vec<_> = dir.ancestors().skip(1).collect();
    for parent in parents.into_iter().rev() {
        if !normal(parent, true) || !protected(parent, true) {
            return false;
        }
    }
    if dir
        .symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    {
        if upgrade || !create {
            return !upgrade;
        }
        if !create_private_dir(dir) {
            return false;
        }
    }
    if !normal(dir, true) || !protected(dir, false) {
        return false;
    }
    let Ok(mut files) = dir.read_dir() else {
        return false;
    };
    if !upgrade {
        return files.next().is_none();
    }
    files.all(|entry| {
        entry.is_ok_and(|file| normal(&file.path(), false) && protected(&file.path(), false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_recognizes_the_same_directory_in_shortcut_spelling_only() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("Limen Trial 测试");
        std::fs::create_dir(&dir).unwrap();
        let lower = format!("{}\\", dir.display()).to_lowercase();
        assert!(same_directory(Path::new(&lower), &dir));
        assert!(same_directory(&dir, Path::new(&lower.to_uppercase())));
        assert!(!same_directory(&dir, temp.path()));
        assert!(!same_directory(&dir, &dir.join(r"..\Limen Trial 测试")));
        assert!(!same_directory(&dir.join("Missing"), &dir.join("missing")));
        assert!(!same_directory(
            Path::new(r"\\share\path"),
            Path::new(r"\\SHARE\PATH")
        ));
    }

    #[test]
    fn program_backup_matches_real_casing_but_never_a_different_file_or_alias() {
        let temp = tempfile::tempdir().unwrap();
        let exe = temp.path().join("limen.exe");
        let upper = temp.path().join("LIMEN.EXE");
        assert!(!same_program(&upper, &exe));
        std::fs::write(&exe, b"app").unwrap();
        std::fs::write(temp.path().join("other.exe"), b"app").unwrap();
        assert!(same_program(&upper, &exe));
        assert!(!same_program(&temp.path().join("other.exe"), &exe));
        assert!(!same_program(
            &temp.path().join(r"nested\..\limen.exe"),
            &exe
        ));
        assert!(!same_program(Path::new(r"\\host\share\limen.exe"), &exe));
    }

    #[test]
    fn custom_locations_are_local_and_unambiguous() {
        assert_eq!(
            local_path(Path::new(r"D:\应用 程序\Arke")),
            Some(PathBuf::from(r"D:\"))
        );
        for invalid in [
            r"\\server\share\Arke",
            r"\\?\C:\Apps",
            r"C:\",
            r"relative",
            r"C:\Apps\..\Windows",
            r"C:\Apps:stream",
            r"D:\Apps\NUL",
            r"D:\Apps\Arke*",
            r"C:\Apps. ",
            r"C:\Apps\\Arke",
        ] {
            assert_eq!(local_path(Path::new(invalid)), None, "{invalid}");
        }
    }

    #[test]
    fn writable_and_replaceable_components_are_distinct() {
        assert!(!unsafe_grant(0x1200a9, 0, false));
        assert!(unsafe_grant(0x1301bf, 0, false));
        assert!(!unsafe_grant(4, 0, true));
        assert!(unsafe_grant(4, 0, false));
        for mask in [
            0x10000, 0x40000, 0x80000, 0x40, 0x100, 0x10000000, 0x40000000,
        ] {
            assert!(unsafe_grant(mask, 0, true));
            assert!(!unsafe_grant(mask, 8, true));
            assert!(unsafe_grant(mask, 8, false));
        }
    }

    #[test]
    fn read_only_setup_check_never_creates_a_directory() {
        let programs = std::env::var_os("ProgramFiles").unwrap();
        let dir = PathBuf::from(programs).join(format!("Arke-test-{}", std::process::id()));
        assert!(check(&dir, false, false));
        assert!(!check(&dir, true, false));
        assert!(!dir.exists());
        let temp = tempfile::tempdir().unwrap();
        assert!(!check(&temp.path().join("Arke"), false, false));
    }
}
