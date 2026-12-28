// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The installer records digests while both files are in a protected directory. These
//! detect damaged files. Authenticity of downloads remains the signed updater's job.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

pub(super) use arke_platform::windows::install_dir::program::{
    CURRENT, SAVED, expected, fingerprint, verified,
};
use tempfile::NamedTempFile;

/// Keep delete access to the old integrity record until the executable has been
/// replaced. Otherwise a reader denying delete can strand the new program next
/// to the old digest after Setup reports failure. The open itself changes nothing.
pub(super) fn reserve_record(path: &Path) -> io::Result<Option<File>> {
    use std::os::windows::fs::OpenOptionsExt as _;
    const DELETE: u32 = 0x0001_0000;
    match File::options().access_mode(DELETE).open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Remember a manual rollback in the same protected value Setup uses for failed
/// upgrades. No version number or registry destination comes from a command line.
fn hold_update(dir: &Path) -> io::Result<()> {
    use arke_platform::windows::{install_dir, read_reg_string};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, REG_SZ, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::{Owned, PCWSTR, w};

    let version = env!("CARGO_PKG_VERSION");
    if !install_dir::is_registered(dir)
        || read_reg_string(
            HKEY_LOCAL_MACHINE,
            install_dir::UNINSTALL_KEY,
            "DisplayVersion",
        )
        .as_deref()
            != Some(version)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let key = arke_core::wide(install_dir::UNINSTALL_KEY);
    let mut raw = HKEY::default();
    // SAFETY: open only the existing record. The key is null terminated.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            None,
            KEY_SET_VALUE,
            &raw mut raw,
        )
    };
    if opened.is_err() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // SAFETY: a successful open returned a handle that this scope owns.
    let handle = unsafe { Owned::new(raw) };
    let bytes = arke_core::folder_handler::RegValue::sz(version).data;
    // SAFETY: bytes contain a terminated UTF-16 value. All data outlives this call.
    let saved = unsafe {
        RegSetValueExW(
            *handle,
            w!("FailedSetupVersion"),
            None,
            REG_SZ,
            Some(&bytes),
        )
    };
    if saved.is_err() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// A valid digest cannot guarantee that the program is usable on this device.
/// A first install only has a duplicate of the current file.
pub(super) fn can_go_back(dir: &Path) -> bool {
    verified(dir, CURRENT)
        && verified(dir, SAVED)
        && expected(dir, CURRENT).ok() != expected(dir, SAVED).ok()
}

pub(super) fn restore(dir: &Path, allow_previous: bool) -> io::Result<()> {
    // No command-line paths: the helper only considers its own registered installation.
    if !arke_platform::windows::elevation::is_elevated()
        || !arke_platform::windows::install_dir::recovery_allowed(dir)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    replace(dir, allow_previous, || hold_update(dir))
}

fn replace(
    dir: &Path,
    allow_previous: bool,
    before_commit: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    if allow_previous && !can_go_back(dir) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if !allow_previous && verified(dir, CURRENT) {
        return Ok(());
    }
    let wanted = expected(dir, SAVED)?;
    let mut staged = NamedTempFile::new_in(dir)?;
    io::copy(&mut File::open(dir.join(SAVED))?, staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    if fingerprint(staged.path())? != wanted {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut marker = NamedTempFile::new_in(dir)?;
    marker.write_all(wanted.as_bytes())?;
    marker.as_file().sync_all()?;
    let current = dir.join(CURRENT);
    let prior = if current.is_file() {
        let mut copy = tempfile::Builder::new()
            .prefix("limen-before-repair-")
            .suffix(".bak")
            .tempfile_in(dir)?;
        io::copy(&mut File::open(&current)?, copy.as_file_mut())?;
        copy.as_file().sync_all()?;
        Some(copy)
    } else {
        None
    };
    let record = dir.join("limen.exe.sha256");
    let reserved = reserve_record(&record)?;
    before_commit()?;
    if let Some(copy) = prior {
        copy.keep()?;
    }
    staged.persist(&current)?;
    drop(reserved);
    marker.persist(record)?;
    if !verified(dir, CURRENT) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join(SAVED);
        fs::write(&old, b"known-good").unwrap();
        fs::write(
            dir.path().join("limen.exe.kept.sha256"),
            fingerprint(&old).unwrap(),
        )
        .unwrap();
        dir
    }

    #[test]
    fn missing_program_can_be_recovered_and_retries_keep_the_verified_copy() {
        let d = fixture();
        let root = d.path();
        assert!(!verified(root, CURRENT));
        replace(root, false, || Ok(())).unwrap();
        assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"known-good");
        assert!(verified(root, SAVED) && verified(root, CURRENT));
        replace(root, false, || Err(io::ErrorKind::Interrupted.into())).unwrap();
        assert_eq!(fs::read_dir(root).unwrap().count(), 4);
    }

    #[test]
    fn broken_backup_disk_full_or_interruption_never_replace_the_only_program() {
        for failure in [
            io::ErrorKind::StorageFull,
            io::ErrorKind::Interrupted,
            io::ErrorKind::PermissionDenied,
        ] {
            let d = fixture();
            let root = d.path();
            fs::write(root.join(CURRENT), b"current").unwrap();
            assert_eq!(
                replace(root, false, || Err(failure.into()))
                    .unwrap_err()
                    .kind(),
                failure
            );
            assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"current");
            assert_eq!(fs::read(root.join(SAVED)).unwrap(), b"known-good");
            fs::write(root.join(SAVED), b"damaged").unwrap();
            assert!(replace(root, false, || Ok(())).is_err());
            assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"current");
            assert_eq!(fs::read(root.join(SAVED)).unwrap(), b"damaged");
        }
    }

    #[test]
    fn intact_but_unusable_build_needs_confirmation_and_a_distinct_verified_copy() {
        let d = fixture();
        let root = d.path();
        fs::write(root.join(CURRENT), b"failed-start").unwrap();
        let hash = fingerprint(&root.join(CURRENT)).unwrap();
        fs::write(root.join("limen.exe.sha256"), hash).unwrap();
        assert!(can_go_back(root));
        replace(root, false, || Err(io::ErrorKind::PermissionDenied.into())).unwrap();
        assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"failed-start");
        assert!(replace(root, true, || Err(io::ErrorKind::PermissionDenied.into())).is_err());
        assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"failed-start");
        let mut held = false;
        replace(root, true, || {
            held = true;
            Ok(())
        })
        .unwrap();
        assert!(held && verified(root, CURRENT) && verified(root, SAVED));
        assert_eq!(fs::read(root.join(CURRENT)).unwrap(), b"known-good");
        assert!(!can_go_back(root));
        assert!(fs::read_dir(root).unwrap().flatten().any(|entry| {
            entry.file_name().to_string_lossy().ends_with(".bak")
                && fs::read(entry.path()).unwrap() == b"failed-start"
        }));
    }

    #[test]
    fn directory_with_arbitrary_files_is_not_an_installation() {
        let d = fixture();
        let root = d.path();
        fs::write(root.join("limen-recovery.exe"), b"sample").unwrap();
        assert!(!arke_platform::windows::install_dir::recovery_allowed(root));
        assert!(restore(root, false).is_err());
        assert!(!root.join(CURRENT).exists());
    }
}
