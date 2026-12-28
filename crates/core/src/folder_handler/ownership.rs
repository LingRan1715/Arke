// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Read-only ownership checks shared by setup, the independent recovery tool and the app.

use super::{
    Backup, BackupEntry, BackupStore, Error, MemoryBackup, Pattern, Registry, Restored,
    STOCK_CLSID, VerbMode, chain, command_exe, same_exe, specs,
};
use std::path::Path;

/// Summarizes a user's current registration without exposing any paths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ownership {
    /// How many commands resolve to this exact executable.
    pub ours: usize,
    /// How many entries belong to another handler or are not recognized.
    pub foreign: usize,
}

/// The state of one entry point, separate from the preference and process health.
/// Partial registrations can remain after a crash between writing the server and the verbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    /// No matching command or delegate.
    Absent,
    /// Only some required values were found.
    Partial,
    /// Every command and delegate currently points to this copy.
    Complete,
    /// Another handler or unrecognized value was found.
    Conflict,
}

/// Check the folder verbs and Win+E separately without changing either.
/// A COM server alone is insufficient. The stock home verbs are not routing commands.
///
/// # Errors
/// A registry value could not be read.
pub fn registrations(
    reg: &dyn Registry,
    exe: &Path,
) -> Result<(Registration, Registration), Error> {
    let inspect = |items: Vec<super::Spec>| -> Result<_, Error> {
        let mut any = false;
        let mut complete = true;
        for item in items.into_iter().filter(|item| !item.stock) {
            let Some(value) = reg.read(&item.key, item.value)? else {
                complete = false;
                continue;
            };
            let Some(text) = value.as_sz() else {
                return Ok(Registration::Conflict);
            };
            if item.value == "DelegateExecute" && text.eq_ignore_ascii_case(STOCK_CLSID) {
                complete = false;
                continue;
            }
            let matches = match &item.pattern {
                Pattern::Command(args) => {
                    command_exe(&text, args).is_some_and(|p| same_exe(&p, exe))
                }
                _ => item.pattern.matches(&value),
            };
            if !matches {
                return Ok(Registration::Conflict);
            }
            any |= !text.is_empty();
        }
        Ok(if complete {
            Registration::Complete
        } else if any {
            Registration::Partial
        } else {
            Registration::Absent
        })
    };
    Ok((
        inspect(specs(exe, false, VerbMode::Com))?,
        inspect(super::win_e_specs(exe))?,
    ))
}

/// Does a profile still route folders, Win+E or its registered server to this
/// installation? Only fixed command keys and delegates are queried, never settings.
/// The old personal edition server may still be a compatibility launcher.
///
/// # Errors
/// A required registration could not be inspected.
pub fn references_install<E>(
    dir: &Path,
    legacy: bool,
    mut read: impl FnMut(&str, &str) -> Result<Option<String>, E>,
) -> Result<bool, E> {
    let current = dir.join("limen.exe");
    let old = dir.join("arke.exe");
    for item in specs(&current, true, VerbMode::Com)
        .iter()
        .filter(|s| !s.stock)
    {
        if let Pattern::Command(args) = &item.pattern {
            if read(&item.key, "")?
                .and_then(|text| command_exe(&text, args))
                .is_some_and(|p| same_exe(&p, &current) || (legacy && same_exe(&p, &old)))
            {
                return Ok(true);
            }
        } else if read(&item.key, item.value)?
            .is_some_and(|v| v.eq_ignore_ascii_case(super::ARKE_CLSID))
        {
            return Ok(true);
        }
    }
    if legacy {
        let legacy_server =
            super::com_class_key().replace(super::ARKE_CLSID, super::previous::CLASS);
        return Ok(read(&legacy_server, "")?
            .and_then(|value| command_exe(&value, ""))
            .is_some_and(|p| same_exe(&p, &old)));
    }
    Ok(false)
}

/// Count commands pointing at this exact copy. A product name or filename is insufficient.
/// A delegate that points elsewhere also makes its verb foreign.
///
/// # Errors
/// A registry value could not be read.
pub fn inspect(reg: &dyn Registry, exe: &Path, win_e: bool) -> Result<Ownership, Error> {
    inspect_copy(reg, exe, exe, win_e)
}

fn inspect_copy(
    reg: &dyn Registry,
    exe: &Path,
    class: &Path,
    win_e: bool,
) -> Result<Ownership, Error> {
    let mut seen = Ownership::default();
    let class_key = super::com_class_key();
    for item in specs(exe, win_e, VerbMode::Com) {
        let Some(value) = reg.read(&item.key, item.value)? else {
            continue;
        };
        if item.stock {
            if value != item.data() {
                seen.foreign += 1;
            }
            continue;
        }
        if item.value == "DelegateExecute"
            && value
                .as_sz()
                .is_some_and(|s| s.eq_ignore_ascii_case(STOCK_CLSID))
        {
            continue;
        }
        if let Pattern::Command(suffix) = &item.pattern {
            let exe = if item.key == class_key { class } else { exe };
            if value
                .as_sz()
                .and_then(|v| command_exe(&v, suffix))
                .is_some_and(|path| same_exe(&path, exe))
            {
                seen.ours += 1;
            } else {
                seen.foreign += 1;
            }
        } else if !item.pattern.matches(&value) {
            seen.foreign += 1;
        }
    }
    Ok(seen)
}

/// Check a proposed automatic repair against the exact copy that last registered the verbs.
/// An unrelated program, including one with the same filename, is never a moved copy.
///
/// # Errors
/// A saved record or registry value could not be read.
pub fn can_register(
    reg: &dyn Registry,
    store: &dyn BackupStore,
    exe: &Path,
    win_e: bool,
) -> Result<bool, Error> {
    let saved = store.load()?;
    if saved.as_ref().is_some_and(|record| !valid_backup(record)) {
        return Ok(false);
    }
    let previous = saved.as_ref().and_then(|record| record.owner.as_deref());
    let scope = win_e
        || saved.as_ref().is_some_and(|record| {
            record
                .entries
                .iter()
                .any(|entry| entry.key.contains(super::WIN_E_CLSID))
        });
    let active = inspect(reg, exe, scope)?;
    if active.foreign == 0 {
        return Ok(true);
    }
    let Some(previous) = previous else {
        return Ok(false);
    };
    if !previous.is_absolute() || previous.try_exists().unwrap_or(true) {
        return Ok(false);
    }
    let class = saved
        .as_ref()
        .and_then(|b| b.class_owner.as_deref())
        .unwrap_or(previous);
    if !same_exe(class, previous) && !same_exe(class, exe) {
        return Ok(false);
    }
    Ok(inspect_copy(reg, previous, class, scope)?.foreign == 0)
}

/// Restore only the exact registered copy. Without a backup, leave Windows compatibility
/// values in place and remove a delegate only alongside a command known to belong to us.
///
/// # Errors
/// The record, ownership or a write could not be verified.
pub fn restore_for(
    reg: &dyn Registry,
    store: &dyn BackupStore,
    exe: &Path,
) -> Result<Restored, Error> {
    let conflict = || Error::Backup("registration ownership cannot be verified".into());
    if let Some(mut backup) = store.load()? {
        if !valid_backup(&backup) {
            return Err(conflict());
        }
        let owner = backup.owner.as_deref().unwrap_or(exe);
        if !same_exe(owner, exe) && (!owner.is_absolute() || owner.try_exists().unwrap_or(true)) {
            return Err(conflict());
        }
        let scope = backup
            .entries
            .iter()
            .any(|entry| entry.key.contains(super::WIN_E_CLSID));
        let class = backup.class_owner.as_deref().unwrap_or(owner);
        if (!same_exe(class, owner) && !same_exe(class, exe))
            || inspect_copy(reg, owner, class, scope)?.foreign != 0
        {
            return Err(conflict());
        }
        if backup.owner.is_none() {
            backup.owner = Some(exe.to_path_buf());
        }
        let temp = MemoryBackup::default();
        temp.save(&backup)?;
        let result = super::restore(reg, &temp)?;
        if result.left_alone == 0 {
            store.remove()?;
        }
        return Ok(result);
    }
    let mut safe = Backup {
        version: 1,
        owner: Some(exe.to_path_buf()),
        ..Backup::default()
    };
    for item in specs(exe, true, VerbMode::Command) {
        if item.stock {
            continue;
        }
        let Some(value) = reg.read(&item.key, item.value)? else {
            continue;
        };
        if let Pattern::Command(suffix) = &item.pattern {
            if !value
                .as_sz()
                .and_then(|v| command_exe(&v, suffix))
                .is_some_and(|p| same_exe(&p, exe))
            {
                continue;
            }
            if let Some(delegate) = reg.read(&item.key, "DelegateExecute")?
                && !Pattern::Delegate.matches(&delegate)
            {
                return Err(conflict());
            }
        } else if !safe
            .entries
            .iter()
            .any(|e| e.key == item.key && e.value.is_empty())
            || !item.pattern.matches(&value)
        {
            continue;
        }
        safe.entries.push(BackupEntry {
            key: item.key,
            value: item.value.into(),
            ours: item.pattern,
            prior: None,
        });
    }
    if safe.entries.is_empty() {
        return Ok(Restored::default());
    }
    let temp = MemoryBackup::default();
    temp.save(&safe)?;
    let mut done = super::restore(reg, &temp)?;
    done.had_backup = false;
    Ok(done)
}

/// Recovery may only undo values and remove empty keys in the exact set the handler can create.
/// Never accept a wider set of HKCU keys just because a saved file lists it.
#[must_use]
pub fn valid_backup(backup: &Backup) -> bool {
    let allowed = specs(Path::new("limen.exe"), true, VerbMode::Com);
    backup.version == 1
        && !backup.entries.is_empty()
        && backup.entries.len() <= allowed.len()
        && backup.entries.iter().enumerate().all(|(i, entry)| {
            !backup.entries[..i]
                .iter()
                .any(|other| entry.key == other.key && entry.value == other.value)
                && allowed.iter().any(|item| {
                    entry.key == item.key && entry.value == item.value && entry.ours == item.pattern
                })
        })
        && backup
            .created_keys
            .iter()
            .all(|key| allowed.iter().any(|item| chain(&item.key).contains(key)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder_handler::{MemoryRegistry, apply};

    #[test]
    fn the_server_alone_or_a_stale_delegate_is_not_a_complete_registration() {
        use Registration::{Absent, Complete, Conflict, Partial};
        let reg = MemoryRegistry::default();
        let store = MemoryBackup::default();
        let exe = Path::new(r"C:\Limen\limen.exe");
        let status = || registrations(&reg, exe).unwrap();
        assert_eq!(status(), (Absent, Absent));
        super::super::register_com_class(&reg, &store, exe).unwrap();
        assert_eq!(status(), (Partial, Absent));
        super::super::apply_mode(&reg, &store, exe, false, VerbMode::Com).unwrap();
        assert_eq!(status(), (Complete, Absent));
        super::super::apply_mode(&reg, &store, exe, true, VerbMode::Command).unwrap();
        assert_eq!(status(), (Complete, Complete));
        let key = &super::super::win_e_specs(exe)[0].key;
        reg.delete_value(key, "DelegateExecute").unwrap();
        assert_eq!(status(), (Complete, Partial));
        reg.put(key, "DelegateExecute", "{foreign}");
        assert_eq!(status(), (Complete, Conflict));
        let open = r"Software\Classes\Folder\shell\open\command";
        reg.put(open, "DelegateExecute", STOCK_CLSID);
        assert_eq!(status(), (Partial, Conflict));
        reg.put(open, "", r#""D:\Other\limen.exe" "%1""#);
        let writes = reg.writes();
        assert_eq!(status(), (Conflict, Conflict));
        assert_eq!(reg.writes(), writes);
    }

    #[test]
    fn removal_checks_other_profiles_for_this_installation_and_its_previous_bridge() {
        let dir = Path::new(r"C:\Limen");
        let reg = MemoryRegistry::default();
        let check = |bridge| {
            references_install(dir, bridge, |key, name| -> Result<_, ()> {
                Ok(reg.text(key, name))
            })
            .unwrap()
        };
        assert!(!check(true));
        let key = &super::super::win_e_specs(&dir.join("limen.exe"))[0].key;
        reg.put(key, "", r#""D:\Other\limen.exe" --home"#);
        assert!(!check(true));
        reg.put(key, "", r#""c:\limen\limen.exe" --home"#);
        assert!(check(false));
        reg.put(key, "", r#""C:\Limen\arke.exe" --home"#);
        assert!(!check(false));
        assert!(check(true));
        let open = r"Software\Classes\Folder\shell\open\command";
        reg.put(open, "DelegateExecute", super::super::ARKE_CLSID);
        assert!(check(false));
        assert!(references_install(dir, false, |_, _| Err(())).is_err());
    }

    #[test]
    fn registration_refuses_a_competing_owner_but_follows_our_verified_move() {
        let dir = tempfile::tempdir().unwrap();
        let reg = MemoryRegistry::default();
        let store = MemoryBackup::default();
        let exe = dir.path().join("limen.exe");
        let moved = dir.path().join("new").join("limen.exe");
        let key = r"Software\Classes\Folder\shell\open\command";
        assert!(can_register(&reg, &store, &exe, true).unwrap());
        std::fs::write(&exe, b"present").unwrap();
        apply(&reg, &store, &exe).unwrap();
        assert!(!can_register(&reg, &store, &moved, false).unwrap());
        std::fs::remove_file(&exe).unwrap();
        assert!(can_register(&reg, &store, &moved, true).unwrap());
        reg.put(key, "", r#""D:\Other\limen.exe" "%1""#);
        let snapshot = reg.snapshot();
        assert!(!can_register(&reg, &store, &moved, true).unwrap());
        assert!(restore_for(&reg, &store, &exe).is_err());
        assert_eq!(reg.snapshot(), snapshot);
        assert!(store.load().unwrap().is_some());
        reg.put(key, "", r#""D:\Other\fm.exe" "%1""#);
        assert!(!can_register(&reg, &MemoryBackup::default(), &exe, true).unwrap());
    }

    #[test]
    fn a_move_interrupted_after_repairing_only_com_remains_recoverable() {
        let dir = tempfile::tempdir().unwrap();
        let reg = MemoryRegistry::default();
        let store = MemoryBackup::default();
        let old = dir.path().join("old").join("limen.exe");
        let new = dir.path().join("limen.exe");
        let other = dir.path().join("third").join("limen.exe");
        apply(&reg, &store, &old).unwrap();
        super::super::repair_com_class(&reg, &store, &new).unwrap();
        assert!(can_register(&reg, &store, &new, true).unwrap());
        assert!(!can_register(&reg, &store, &other, true).unwrap());
        assert!(restore_for(&reg, &store, &other).is_err());
        assert!(restore_for(&reg, &store, &new).is_ok());
        assert!(reg.snapshot().is_empty());
    }

    #[test]
    fn missing_backup_does_not_delete_stock_or_another_copys_values() {
        let reg = MemoryRegistry::default();
        let store = MemoryBackup::default();
        let exe = Path::new(r"C:\Limen\limen.exe");
        let other = Path::new(r"D:\Other\limen.exe");
        apply(&reg, &store, other).unwrap();
        store.remove().unwrap();
        let snapshot = reg.snapshot();
        assert_eq!(restore_for(&reg, &store, exe).unwrap().values, 0);
        assert_eq!(reg.snapshot(), snapshot);
        let done = restore_for(&reg, &store, other).unwrap();
        assert!(done.values > 0 && !done.had_backup);
        assert!(!super::super::handled_by(&reg, other));
        assert!(reg.snapshot().iter().any(|(_, _, v)| v == STOCK_CLSID));
    }

    #[test]
    fn changed_verb_or_delegate_is_visible_and_a_foreign_backup_is_not_trusted() {
        let reg = MemoryRegistry::default();
        let store = MemoryBackup::default();
        let exe = Path::new(r"C:\Limen\limen.exe");
        let key = r"Software\Classes\Folder\shell\open\command";
        assert_eq!(inspect(&reg, exe, true).unwrap(), Ownership::default());
        apply(&reg, &store, exe).unwrap();
        let active = inspect(&reg, exe, true).unwrap();
        assert!(active.ours > 1 && active.foreign == 0);
        let b = store.0.lock().clone().unwrap();
        assert!(valid_backup(&b));
        let mut changed = b.clone();
        changed.entries[0].key = r"Software\Classes\Unrelated".into();
        assert!(!valid_backup(&changed));
        let mut changed = b.clone();
        changed.entries[0].ours = Pattern::Literal("unrelated".into());
        assert!(!valid_backup(&changed));
        let mut changed = b;
        changed
            .created_keys
            .push(r"Software\Classes\Unrelated".into());
        assert!(!valid_backup(&changed));
        let count = reg.writes();
        reg.put(key, "", r#""D:\Other\limen.exe" "%1""#);
        reg.put(key, "DelegateExecute", "{other}");
        let changed = inspect(&reg, exe, true).unwrap();
        assert_eq!(changed.ours + 1, active.ours);
        assert_eq!(changed.foreign, 2);
        assert_eq!(reg.writes(), count);
    }
}
