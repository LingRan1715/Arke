// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Commit only the candidate just tested by Setup. Prepare the replacement and its
//! integrity record beside the destination so neither a short copy nor an interrupted
//! download can truncate the active file. No user-selected source or destination.
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use arke_platform::windows::{elevation, install_dir};
use tempfile::NamedTempFile;

use super::program::{CURRENT, SAVED, expected, fingerprint, verified};

const NEW: &str = "limen.exe.new";
pub(super) const LEGACY: &str = "arke.exe";

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn commit(
    dir: &Path,
    src: &str,
    dest: &str,
    digest: &str,
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let mut pending = NamedTempFile::new_in(dir)?;
    io::copy(&mut File::open(dir.join(src))?, pending.as_file_mut())?;
    pending.as_file().sync_all()?;
    if fingerprint(pending.path())? != digest {
        return Err(invalid());
    }
    let mut marker = NamedTempFile::new_in(dir)?;
    marker.write_all(digest.as_bytes())?;
    marker.as_file().sync_all()?;
    let record = dir.join(format!("{dest}.sha256"));
    let reserved = super::program::reserve_record(&record)?;
    ready()?;
    pending.persist(dir.join(dest))?;
    drop(reserved);
    marker.persist(record)?;
    if !verified(dir, dest) {
        return Err(invalid());
    }
    Ok(())
}

fn install(dir: &Path, digest: &str, ready: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    if fingerprint(&dir.join(NEW))? != digest {
        return Err(invalid());
    }
    // Keep the previous validated program. On first install keep a second copy of the
    // freshly checked build. Never promote a damaged program to the recovery slot.
    if verified(dir, CURRENT) {
        commit(
            dir,
            CURRENT,
            SAVED,
            &fingerprint(&dir.join(CURRENT))?,
            || Ok(()),
        )?;
    } else if !verified(dir, SAVED) {
        commit(dir, NEW, SAVED, digest, || Ok(()))?;
    }
    commit(dir, NEW, CURRENT, digest, ready)
}

fn rollback(dir: &Path, digest: &str) -> io::Result<()> {
    if !verified(dir, SAVED) || fingerprint(&dir.join(CURRENT))? != digest {
        return Err(invalid());
    }
    commit(dir, SAVED, CURRENT, &fingerprint(&dir.join(SAVED))?, || {
        // A newer successful installation must survive a late rollback.
        if fingerprint(&dir.join(CURRENT))? != digest {
            return Err(invalid());
        }
        Ok(())
    })
}

/// A failed upgrade may leave the name pending deletion (#3043). Only Recovery
/// can write the installation directory. Never consume the permanent backup or
/// replace another upgrade that wins the race for the now vacant name.
fn restore_missing(
    dir: &Path,
    digest: &str,
    trusted: impl Fn() -> bool,
    mut wait: impl FnMut() -> bool,
) -> io::Result<()> {
    let current = dir.join(CURRENT);
    loop {
        match File::open(&current) {
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 303)) && wait() => {}
            Err(e) => return Err(e),
        }
    }
    if !trusted() || expected(dir, CURRENT)? != digest || !verified(dir, SAVED) {
        return Err(invalid());
    }
    let mut pending = NamedTempFile::new_in(dir)?;
    io::copy(&mut File::open(dir.join(SAVED))?, pending.as_file_mut())?;
    pending.as_file().sync_all()?;
    if fingerprint(pending.path())? != digest
        || !trusted()
        || expected(dir, CURRENT)? != digest
        || expected(dir, SAVED)? != digest
    {
        return Err(invalid());
    }
    pending.persist_noclobber(current)?;
    Ok(())
}

pub(super) fn apply(dir: &Path, args: &[OsString]) -> io::Result<()> {
    let [action, hash] = args else {
        return Err(invalid());
    };
    if !elevation::is_elevated() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let digest = hash.to_str().ok_or_else(invalid)?.to_ascii_lowercase();
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    if action == "--restore-missing" && install_dir::is_registered(dir) {
        // A pending deletion can prevent checking the file ACL. Revalidate
        // the protected installation after it clears, before any write.
        let mut delay = std::time::Duration::from_millis(250);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        return restore_missing(
            dir,
            &digest,
            || install_dir::is_registered(dir) && install_dir::recovery_allowed(dir),
            || {
                let left = until.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return false;
                }
                std::thread::sleep(delay.min(left));
                delay = (delay * 2).min(std::time::Duration::from_secs(5));
                true
            },
        );
    }
    if !install_dir::setup_allowed(dir) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if action == "--accept-candidate" {
        install(dir, &digest, || Ok(()))
    } else if action == "--rollback-candidate" && install_dir::is_registered(dir) {
        rollback(dir, &digest)
    } else {
        Err(invalid())
    }
}

// The first machine upgrade may leave old pins and folder commands pointing at arke.exe.
// A copy of this small helper is placed there only by Setup. Accept navigation only.
// Ignore the old startup shortcut: the user decides again on the dedicated setup page.
fn navigation(args: &[OsString]) -> bool {
    let path = |a: &OsString| Path::new(a).is_absolute();
    match args {
        [] => true,
        [one] => path(one) || one == "--home" || one == "--new-window",
        [op, item] => (op == "--new-window" || op == "--select") && path(item),
        _ => false,
    }
}

pub(super) fn legacy_launcher(me: &Path, args: &[OsString]) -> Option<Result<(), ()>> {
    if !me.file_name()?.eq_ignore_ascii_case(LEGACY) {
        return None;
    }
    let dir = me.parent()?;
    if elevation::is_elevated()
        || !navigation(args)
        || !install_dir::is_registered(dir)
        || !install_dir::check(dir, true, false)
        || !verified(dir, CURRENT)
        || !verified(dir, LEGACY)
    {
        return Some(Err(()));
    }
    Some(
        std::process::Command::new(dir.join(CURRENT))
            .args(args)
            .spawn()
            .map(|_child| ())
            .map_err(|_error| ()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample(dir: &Path, name: &str, bytes: &[u8]) -> String {
        fs::write(dir.join(name), bytes).unwrap();
        fingerprint(&dir.join(name)).unwrap()
    }

    #[test]
    fn fresh_upgrade_rollback_and_retry_keep_a_verified_launch_target() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let v1 = sample(dir, NEW, b"first");
        install(dir, &v1, || Ok(())).unwrap();
        assert!(verified(dir, SAVED) && verified(dir, CURRENT));
        let v2 = sample(dir, NEW, b"second");
        assert!(install(dir, &v1, || Ok(())).is_err());
        for reason in [
            io::ErrorKind::StorageFull,
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::Interrupted,
        ] {
            assert_eq!(
                install(dir, &v2, || Err(reason.into())).unwrap_err().kind(),
                reason
            );
            assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"first");
            assert!(verified(dir, SAVED) && verified(dir, CURRENT));
        }
        install(dir, &v2, || Ok(())).unwrap();
        assert!(
            rollback(dir, &v1).is_err(),
            "a stale failure must not undo a later install"
        );
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"second");
        assert_eq!(fs::read(dir.join(SAVED)).unwrap(), b"first");
        rollback(dir, &v2).unwrap();
        assert!(verified(dir, SAVED) && verified(dir, CURRENT));
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"first");
        install(dir, &v2, || Ok(())).unwrap();
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"second");
    }

    #[test]
    fn a_busy_integrity_record_keeps_the_verified_program_until_retry() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = sample(dir, NEW, b"first");
        install(dir, &first, || Ok(())).unwrap();
        let second = sample(dir, NEW, b"second");
        let marker = dir.join("limen.exe.sha256");
        // A scanner can read this record while denying deletion and replacement.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&marker)
            .unwrap();
        assert!(install(dir, &second, || Ok(())).is_err());
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"first");
        assert_eq!(fs::read(dir.join(SAVED)).unwrap(), b"first");
        assert!(verified(dir, CURRENT) && verified(dir, SAVED));
        assert_eq!(fs::read_dir(dir).unwrap().count(), 5);
        drop(held);
        install(dir, &second, || Ok(())).unwrap();
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"second");
        assert_eq!(fs::read(dir.join(SAVED)).unwrap(), b"first");
        assert!(verified(dir, CURRENT) && verified(dir, SAVED));
        assert_eq!(fs::read_dir(dir).unwrap().count(), 5);
    }

    #[test]
    fn repair_install_never_promotes_a_damaged_version() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let good = sample(dir, NEW, b"first");
        install(dir, &good, || Ok(())).unwrap();
        sample(dir, CURRENT, b"broken");
        let next = sample(dir, NEW, b"second");
        install(dir, &next, || Ok(())).unwrap();
        assert_eq!(fs::read(dir.join(SAVED)).unwrap(), b"first");
        assert!(verified(dir, SAVED));
        sample(dir, SAVED, b"broken");
        assert!(rollback(dir, &next).is_err());
        assert_eq!(fs::read(dir.join(CURRENT)).unwrap(), b"second");
        assert!(apply(dir, &["--accept-candidate".into(), good.into()]).is_err());
    }

    #[test]
    fn recovery_waits_for_a_deleted_but_held_name_and_keeps_both_verified_copies() {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = sample(dir, NEW, b"original");
        install(dir, &first, || Ok(())).unwrap();
        let exe = dir.join(CURRENT);
        let mut held = Some(File::open(&exe).unwrap());
        drop(
            fs::OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                .open(&exe)
                .unwrap(),
        );
        assert!(restore_missing(dir, &first, || true, || false).is_err());
        assert!(verified(dir, SAVED));
        let mut waited = 0;
        restore_missing(
            dir,
            &first,
            || true,
            || {
                assert!(verified(dir, SAVED));
                waited += 1;
                if waited == 2 {
                    held = None;
                }
                waited <= 2
            },
        )
        .unwrap();
        assert_eq!(waited, 2);
        assert!(verified(dir, SAVED) && verified(dir, CURRENT));
        assert_eq!(fs::read(exe).unwrap(), b"original");
        assert_eq!(fs::read(dir.join(SAVED)).unwrap(), b"original");
    }

    #[test]
    fn recovery_refuses_a_new_owner_stale_marker_or_invalid_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = sample(dir, NEW, b"original");
        install(dir, &first, || Ok(())).unwrap();
        let exe = dir.join(CURRENT);
        let waited = std::cell::Cell::new(false);
        let attempt = || {
            restore_missing(
                dir,
                &first,
                || true,
                || {
                    waited.set(true);
                    false
                },
            )
        };
        let second = sample(dir, CURRENT, b"update");
        assert_eq!(attempt().unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert!(!waited.get());
        assert_eq!(fs::read(&exe).unwrap(), b"update");
        fs::remove_file(&exe).unwrap();
        assert!(restore_missing(dir, &first, || false, || false).is_err());
        fs::write(dir.join("limen.exe.sha256"), second).unwrap();
        assert!(attempt().is_err());
        assert!(!exe.exists());
        fs::write(dir.join("limen.exe.sha256"), &first).unwrap();
        let checks = std::cell::Cell::new(0);
        let race = restore_missing(
            dir,
            &first,
            || {
                if checks.replace(1) == 1 {
                    sample(dir, CURRENT, b"won the race");
                }
                true
            },
            || false,
        );
        assert!(race.is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"won the race");
        assert!(verified(dir, SAVED));
        fs::remove_file(&exe).unwrap();
        sample(dir, SAVED, b"damaged");
        assert!(attempt().is_err());
        assert!(!exe.exists());
        assert_eq!(
            fs::read_dir(dir).unwrap().count(),
            4,
            "no abandoned temporary copies"
        );
    }

    #[test]
    fn old_pins_can_only_launch_an_ordinary_window() {
        for safe in [
            vec![],
            vec!["--home"],
            vec![r"D:\My documents"],
            vec!["--new-window", r"D:\"],
        ] {
            assert!(navigation(
                &safe.into_iter().map(OsString::from).collect::<Vec<_>>()
            ));
        }
        for blocked in [
            vec!["--api", "quit"],
            vec!["--background"],
            vec!["--uninstall"],
            vec!["--accept-candidate", "anything"],
            vec!["../other"],
            vec!["-Embedding"],
        ] {
            assert!(!navigation(
                &blocked.into_iter().map(OsString::from).collect::<Vec<_>>()
            ));
        }
    }
}
