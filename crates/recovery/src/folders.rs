// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Recovery is intentionally narrower than normal setup. A mixed association or an
//! unrecognized record is left alone, including the old Arke profile and its credentials.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use arke_core::folder_handler::{self, Backup, BackupStore, MemoryBackup, Registry, ownership};
use arke_platform::windows::install_dir::same_program;
use arke_platform::windows::profile::{link, read_item};
use serde_json::Value;
use tempfile::NamedTempFile;

// The old profile may belong to another Arke copy. Its backup alone is never
// evidence of ownership. A verified, protected compatibility launcher is required.
pub(super) fn previous_active(reg: &dyn Registry, dir: &Path) -> Result<bool, ()> {
    if !dir.join("arke.exe.pre-limen").is_file() {
        return Ok(false);
    }
    let old = dir.join(super::setup::LEGACY);
    if !folder_handler::previous::points_here(reg, &old).map_err(|_error| ())? {
        return Ok(false);
    }
    super::program::verified(dir, super::setup::LEGACY)
        .then_some(true)
        .ok_or(())
}

pub(super) fn retire_previous(reg: &dyn Registry, dir: &Path) -> Result<(), ()> {
    if !previous_active(reg, dir)? {
        return Ok(());
    }
    let profile = arke_platform::paths::roaming_root()
        .filter(|p| p.is_absolute())
        .ok_or(())?
        .join("Arke");
    let meta = fs::symlink_metadata(&profile).map_err(|_error| ())?;
    if link(&meta) || !meta.is_dir() {
        return Err(());
    }
    let raw = read_item(&profile.join(folder_handler::BACKUP_FILE)).map_err(|_error| ())?;
    let backup = serde_json::from_slice(&raw).map_err(|_error| ())?;
    folder_handler::previous::retire(reg, &dir.join(super::setup::LEGACY), &backup)
        .map(|_count| ())
        .map_err(|_error| ())
}

fn checked_backup(dir: &Path) -> Option<Backup> {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !link(&m)) {
        return None;
    }
    let raw = read_item(&dir.join(folder_handler::BACKUP_FILE)).ok()?;
    serde_json::from_slice(&raw)
        .ok()
        .filter(ownership::valid_backup)
}

fn turn_off(dir: &Path) -> io::Result<()> {
    let path = dir.join("settings.json");
    let original = match read_item(&path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    let bytes = original.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&original);
    let mut settings: Value = serde_json::from_slice(bytes)?;
    let map = settings.as_object_mut().ok_or(io::ErrorKind::InvalidData)?;
    if !map.get("open_folders_in_arke").is_some_and(|v| v == true) {
        return Ok(());
    }
    map.insert("open_folders_in_arke".into(), Value::Bool(false));
    let mut pending = NamedTempFile::new_in(dir)?;
    pending.write_all(&serde_json::to_vec_pretty(&settings)?)?;
    pending.as_file().sync_all()?;
    if read_item(&path)? != original {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    pending.persist(path)?;
    Ok(())
}

pub(super) fn restore(reg: &dyn Registry, dir: &Path, exe: &Path) -> Result<(), ()> {
    let state = ownership::inspect(reg, exe, true).map_err(|_error| ())?;
    if state.foreign != 0 || state.ours == 0 {
        return Err(());
    }
    let backup = checked_backup(dir).ok_or(())?;
    if !backup
        .owner
        .as_deref()
        .is_some_and(|owner| same_program(owner, exe))
        || backup
            .class_owner
            .as_deref()
            .is_some_and(|other| !same_program(other, exe))
    {
        return Err(());
    }
    // Temporarily stage the vetted record in memory. A corrupt record must never be
    // reinterpreted as "the original values did not exist".
    let store = MemoryBackup::default();
    store.save(&backup).map_err(|_error| ())?;
    turn_off(dir).map_err(|_error| ())?;
    let done = ownership::restore_for(reg, &store, exe).map_err(|_error| ())?;
    if done.left_alone > 0
        || folder_handler::handled_by(reg, exe)
        || checked_backup(dir).as_ref() != Some(&backup)
    {
        return Err(());
    }
    let record = dir.join(folder_handler::BACKUP_FILE);
    let keep = tempfile::Builder::new()
        .prefix("folder-handler-restored-")
        .suffix(".json")
        .tempfile_in(dir)
        .map_err(|_error| ())?;
    let (_, dest) = keep.keep().map_err(|_error| ())?;
    fs::rename(record, dest).map_err(|_error| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use arke_core::folder_handler::{FileBackup, MemoryRegistry};

    #[test]
    fn restore_accepts_case_variants_of_the_same_install_even_when_main_is_missing() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("Limen Trial");
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("limen.exe");
        let recorded = temp.path().join(r"limen trial\limen.exe");
        let reg = MemoryRegistry::default();
        let store = FileBackup(dir.join(folder_handler::BACKUP_FILE));
        let original = reg.snapshot();
        folder_handler::apply(&reg, &store, &recorded).unwrap();
        let mut data = store.load().unwrap().unwrap();
        data.class_owner = Some(temp.path().join(r"other\limen.exe"));
        store.save(&data).unwrap();
        let active = reg.snapshot();
        assert!(restore(&reg, &dir, &exe).is_err());
        assert_eq!(active, reg.snapshot());
        data.class_owner = Some(recorded);
        store.save(&data).unwrap();
        restore(&reg, &dir, &exe).unwrap();
        assert_eq!(reg.snapshot(), original);
        assert!(!store.0.exists());
    }

    #[test]
    fn missing_main_and_offline_service_do_not_prevent_restoring_the_exact_original() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let exe = p.join("limen.exe");
        let reg = MemoryRegistry::default();
        let key = r"Software\Classes\Folder\shell\open\command";
        reg.put(key, "", r#""D:\Other\old.exe" "%1""#);
        let original = reg.snapshot();
        let settings = p.join("settings.json");
        fs::write(
            &settings,
            br#"{"open_folders_in_arke":true,"win_e_opens_arke":true,"personal":1}"#,
        )
        .unwrap();
        let backup = FileBackup(p.join(folder_handler::BACKUP_FILE));
        folder_handler::apply(&reg, &backup, &exe).unwrap();
        assert!(!exe.exists());
        restore(&reg, p, &exe).unwrap();
        assert_eq!(original, reg.snapshot());
        let value: Value = serde_json::from_slice(&fs::read(settings).unwrap()).unwrap();
        assert_eq!(value["open_folders_in_arke"], false);
        assert_eq!(value["win_e_opens_arke"], true);
        assert_eq!(value["personal"], 1);
        assert!(!backup.0.exists());
        assert!(fs::read_dir(p).unwrap().flatten().any(|f| {
            f.file_name()
                .to_string_lossy()
                .starts_with("folder-handler-restored-")
        }));
    }

    #[test]
    fn unknown_copies_damaged_records_and_third_party_changes_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let exe = p.join("limen.exe");
        let reg = MemoryRegistry::default();
        let backup = FileBackup(p.join(folder_handler::BACKUP_FILE));
        folder_handler::apply(&reg, &backup, &exe).unwrap();
        let active = reg.snapshot();
        assert!(restore(&reg, p, &p.join("other.exe")).is_err());
        let raw = fs::read(&backup.0).unwrap();
        fs::write(&backup.0, b"{").unwrap();
        assert!(restore(&reg, p, &exe).is_err());
        assert_eq!(reg.snapshot(), active);
        assert_eq!(fs::read(&backup.0).unwrap(), b"{");
        let mut stale: Backup = serde_json::from_slice(&raw).unwrap();
        stale.owner = Some(p.join("other.exe"));
        backup.save(&stale).unwrap();
        assert!(restore(&reg, p, &exe).is_err());
        assert_eq!(reg.snapshot(), active);
        fs::write(&backup.0, &raw).unwrap();
        reg.put(
            r"Software\Classes\Folder\shell\open\command",
            "",
            "different.exe",
        );
        let changed = reg.snapshot();
        assert!(restore(&reg, p, &exe).is_err());
        assert_eq!(reg.snapshot(), changed);
        assert_eq!(fs::read(&backup.0).unwrap(), raw);
    }
}
