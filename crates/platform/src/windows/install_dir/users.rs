// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Only the interactive account may uninstall. Check other local profiles for
//! file-manager dependencies, without opening offline hives or reading their settings.

use std::path::Path;

use arke_core::folder_handler::{BACKUP_FILE, CLASSES, ownership};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, RRF_NOEXPAND, RRF_RT_REG_SZ, RegGetValueW,
    RegOpenKeyExW,
};
use windows::core::{Owned, PCWSTR};

use super::super::{elevation, enumerated_subkeys, read_reg_string};

const PROFILES: &str = r"Software\Microsoft\Windows NT\CurrentVersion\ProfileList";

/// Counts only. No identifiers, profile paths or commands are exposed.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Dependencies {
    /// Other loaded accounts still using this install.
    pub active: usize,
    /// Offline backups, unreadable records or redirected directories.
    pub uncertain: usize,
}

fn personal(sid: &str) -> bool {
    (sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-"))
        && sid[2..].split('-').all(|p| p.parse::<u32>().is_ok())
}

fn count(
    current: &str,
    profiles: &[String],
    check: impl Fn(&str) -> Option<bool>,
) -> Option<Dependencies> {
    if !personal(current) || !profiles.iter().any(|id| id == current) {
        return None;
    }
    let mut found = Dependencies::default();
    for sid in profiles.iter().filter(|id| **id != current && personal(id)) {
        match check(sid) {
            Some(true) => found.active += 1,
            None => found.uncertain += 1,
            Some(false) => {}
        }
    }
    Some(found)
}

fn command(hive: HKEY, key: &str, value: &str) -> Result<Option<String>, ()> {
    let key = key
        .strip_prefix(CLASSES)
        .and_then(|s| s.strip_prefix('\\'))
        .ok_or(())?;
    let key = arke_core::wide(key);
    let name = arke_core::wide(value);
    let mut text = vec![0u16; 32768];
    let mut bytes = u32::try_from(size_of_val(text.as_slice())).map_err(|_error| ())?;
    // SAFETY: the loaded class hive is held throughout this bounded, read-only query.
    let code = unsafe {
        RegGetValueW(
            hive,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_NOEXPAND | RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            let n = text.iter().position(|&c| c == 0).ok_or(())?;
            String::from_utf16(&text[..n])
                .map(Some)
                .map_err(|_error| ())
        }
        _ => Err(()),
    }
}

// A backup is evidence that we cannot safely conclude that this profile has
// relinquished its handler. Let that user sign in and check the live values.
fn offline(profile: &Path, legacy: bool) -> Option<bool> {
    let root = super::local_path(profile)?;
    if !super::fixed_disk(&root)
        || !profile
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .all(|p| super::normal(p, true))
    {
        return None;
    }
    let mut parent = profile.to_owned();
    for child in ["AppData", "Roaming"] {
        parent.push(child);
        if !super::normal(&parent, true) {
            return None;
        }
    }
    for name in if legacy {
        &["Limen", "Arke"][..]
    } else {
        &["Limen"][..]
    } {
        let folder = parent.join(name);
        match folder.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(m) if m.is_dir() && !crate::windows::profile::link(&m) => {}
            _ => return None,
        }
        match folder.join(BACKUP_FILE).symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return None,
        }
    }
    Some(false)
}

fn probe(sid: &str, dir: &Path, legacy: bool) -> Option<bool> {
    let key = arke_core::wide(format!("{sid}_Classes"));
    let mut raw = HKEY::default();
    // SAFETY: only a SID from the profile list is used. This cannot load an offline hive.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_USERS,
            PCWSTR(key.as_ptr()),
            None,
            KEY_READ,
            &raw mut raw,
        )
    };
    if opened == ERROR_FILE_NOT_FOUND || opened == ERROR_PATH_NOT_FOUND {
        let path = read_reg_string(
            HKEY_LOCAL_MACHINE,
            &format!(r"{PROFILES}\{sid}"),
            "ProfileImagePath",
        )?;
        return offline(Path::new(&path), legacy);
    }
    if opened.is_err() {
        return None;
    }
    // SAFETY: the successful open owns this handle.
    let hive = unsafe { Owned::new(raw) };
    ownership::references_install(dir, legacy, |k, v| command(*hive, k, v)).ok()
}

/// Read only the accounts relevant to this protected install. An unverified caller,
/// incomplete profile inventory or unavailable desktop must not authorize removal.
#[must_use]
pub fn other_profiles(dir: &Path) -> Option<Dependencies> {
    if !elevation::same_desktop_admin() || !super::is_registered(dir) || !super::setup_allowed(dir)
    {
        return None;
    }
    let current = elevation::user_sid()?;
    let (profiles, complete) = enumerated_subkeys(HKEY_LOCAL_MACHINE, PROFILES);
    if !complete {
        return None;
    }
    let legacy = dir.join("arke.exe.pre-limen").try_exists().ok()?;
    count(&current, &profiles, |sid| probe(sid, dir, legacy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_user_system_accounts_and_uncertain_profiles_are_distinct() {
        let me = "S-1-5-21-1-2-3-1001";
        let profiles: Vec<String> = [me, "S-1-5-18", "S-1-5-21-1-2-3-1002", "S-1-12-1-1-2-3-4"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(count("unknown", &profiles, |_| panic!()), None);
        assert_eq!(count(me, &[], |_| panic!()), None);
        assert_eq!(
            count(me, &profiles, |id| match id {
                "S-1-5-21-1-2-3-1002" => Some(true),
                "S-1-12-1-1-2-3-4" => None,
                _ => panic!("not another personal profile"),
            }),
            Some(Dependencies {
                active: 1,
                uncertain: 1
            })
        );
        assert_eq!(
            count(me, &profiles, |_| Some(false)),
            Some(Dependencies::default())
        );
    }

    #[test]
    fn offline_profile_requires_an_unambiguous_local_backup_check() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("AppData").join("Roaming");
        assert_eq!(offline(tmp.path(), false), None);
        std::fs::create_dir_all(base.join("Arke")).unwrap();
        std::fs::write(base.join("Arke").join(BACKUP_FILE), b"prior").unwrap();
        assert_eq!(offline(tmp.path(), false), Some(false));
        assert_eq!(offline(tmp.path(), true), None);
        std::fs::create_dir(base.join("Limen")).unwrap();
        let file = base.join("Limen").join(BACKUP_FILE);
        std::fs::write(&file, b"old").unwrap();
        assert_eq!(offline(tmp.path(), false), None);
        assert_eq!(std::fs::read(file).unwrap(), b"old");
        assert_eq!(offline(Path::new(r"\\host\path"), false), None);
    }
}
