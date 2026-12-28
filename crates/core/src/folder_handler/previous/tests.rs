// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::*;
use crate::folder_handler::{BackupEntry, MemoryRegistry, OPEN_ARGS, verb_key};

fn exe() -> &'static Path {
    if cfg!(windows) {
        Path::new(r"C:\Program Files\Arke\arke.exe")
    } else {
        Path::new("/installed/arke.exe")
    }
}

fn fixture(com: bool) -> (MemoryRegistry, Backup) {
    let reg = MemoryRegistry::default();
    let mut saved = Backup {
        version: 1,
        ..Backup::default()
    };
    for mut spec in previous(exe()) {
        if !com && spec.pattern == Pattern::Delegate {
            spec.data.clear();
        }
        reg.put_raw(&spec.key, spec.value, spec.data());
        saved.created_keys.extend(chain(&spec.key));
        saved.entries.push(BackupEntry {
            key: spec.key,
            value: spec.value.into(),
            prior: None,
            ours: spec.pattern,
        });
    }
    (reg, saved)
}

#[test]
fn exact_old_install_restores_both_verbs_win_e_and_its_class_once() {
    for mode in [true, false] {
        let (reg, mut saved) = fixture(mode);
        let undo = saved
            .entries
            .iter_mut()
            .find(|u| u.key == verb_key("open") && u.value == "DelegateExecute")
            .unwrap();
        undo.prior = Some(RegValue::sz(STOCK_CLSID));
        let copy = saved.clone();
        assert!(points_here(&reg, exe()).unwrap());
        assert_eq!(retire(&reg, exe(), &saved).unwrap(), saved.entries.len());
        assert_eq!(
            reg.text(&verb_key("open"), "DelegateExecute").as_deref(),
            Some(STOCK_CLSID)
        );
        let pristine = MemoryRegistry::default();
        pristine.put(&verb_key("open"), "DelegateExecute", STOCK_CLSID);
        assert_eq!(reg.snapshot(), pristine.snapshot());
        let writes = reg.writes();
        assert_eq!(retire(&reg, exe(), &saved).unwrap(), 0);
        assert_eq!(reg.writes(), writes);
        assert_eq!(saved, copy);
    }
}

#[test]
fn same_file_name_or_shared_clsid_never_identifies_an_install() {
    let (reg, saved) = fixture(true);
    let other = exe().parent().unwrap().join("Upstream").join("arke.exe");
    assert!(!points_here(&reg, &other).unwrap());
    assert_eq!(retire(&reg, &other, &saved).unwrap(), 0);
    assert_eq!(reg.writes(), 0);
    assert!(points_here(&reg, Path::new("arke.exe")).is_err());
    assert!(points_here(&reg, &exe().with_file_name("limen.exe")).is_err());
}

#[test]
fn any_unverified_backup_or_partial_foreign_change_leaves_all_values_alone() {
    for failure in 0..8 {
        let (reg, mut saved) = fixture(true);
        match failure {
            0 => reg.put(
                &verb_key("explore"),
                "",
                &format!(r#""some-other/arke.exe"{OPEN_ARGS}"#),
            ),
            1 => reg.put(&verb_key("open"), "DelegateExecute", "third party"),
            2 => saved.entries[0].key = r"Software\Classes\unrelated".into(),
            3 => saved.entries[0].prior = Some(RegValue::sz("untrusted program")),
            4 => saved.created_keys.push(r"Software\Classes\Anything".into()),
            5 => saved.entries.clear(),
            6 => saved.entries[0].ours = Pattern::Command(" --home".into()),
            _ => saved.entries[1] = saved.entries[0].clone(),
        }
        let before = reg.snapshot();
        assert!(retire(&reg, exe(), &saved).is_err());
        assert_eq!(reg.snapshot(), before);
        assert_eq!(reg.writes(), 0);
    }
}

struct Interrupt(MemoryRegistry, std::sync::atomic::AtomicUsize);
impl Registry for Interrupt {
    fn read(&self, k: &str, v: &str) -> Result<Option<RegValue>, Error> {
        self.0.read(k, v)
    }
    fn key_exists(&self, k: &str) -> Result<bool, Error> {
        self.0.key_exists(k)
    }
    fn write(&self, k: &str, v: &str, d: &RegValue) -> Result<(), Error> {
        self.0.write(k, v, d)
    }
    fn delete_value(&self, k: &str, v: &str) -> Result<(), Error> {
        if self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 5 {
            return Err(Error::Registry("access denied".into()));
        }
        self.0.delete_value(k, v)
    }
    fn delete_key_if_empty(&self, k: &str) -> Result<bool, Error> {
        self.0.delete_key_if_empty(k)
    }
}

#[test]
fn denied_midway_puts_back_only_the_rows_it_changed_and_can_retry() {
    let (reg, saved) = fixture(false);
    let reg = Interrupt(reg, 0.into());
    let before = reg.0.snapshot();
    assert!(retire(&reg, exe(), &saved).is_err());
    assert_eq!(reg.0.snapshot(), before);
    assert_eq!(retire(&reg, exe(), &saved).unwrap(), saved.entries.len());
    assert!(reg.0.snapshot().is_empty());
}
