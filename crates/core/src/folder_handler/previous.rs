// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Retire folder verbs from the **verified personal** 1.1 installation only.
//! Other copies of Arke share its old CLSID and backup directory. Neither is
//! ownership evidence by itself. Never register Limen here or edit that backup.

use super::{
    ARKE_CLSID, Backup, Error, Pattern, RegValue, Registry, STOCK_CLSID, VerbMode, chain,
    command_exe, delete_empty, same_exe, specs,
};
use std::path::Path;

/// The shared identifier used before 1.2. Never install, claim or listen on it.
pub const CLASS: &str = "{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}";

fn conflict() -> Error {
    Error::Backup("cannot confirm the previous personal edition's folder settings".into())
}

fn previous(exe: &Path) -> Vec<super::Spec> {
    let mut keys = specs(exe, true, VerbMode::Com);
    for spec in &mut keys {
        spec.key = spec.key.replace(ARKE_CLSID, CLASS);
        if spec.data == ARKE_CLSID {
            spec.data = CLASS.into();
        }
    }
    keys
}

/// Detect only exact old navigation or per-user COM commands in this install.
pub fn points_here(reg: &dyn Registry, exe: &Path) -> Result<bool, Error> {
    if !exe.is_absolute()
        || !exe
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("arke.exe"))
    {
        return Err(conflict());
    }
    for spec in previous(exe) {
        if let Pattern::Command(suffix) = &spec.pattern
            && let Some(value) = reg.read(&spec.key, spec.value)?
            && value
                .as_sz()
                .and_then(|v| command_exe(&v, suffix))
                .is_some_and(|p| same_exe(&p, exe))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

struct Undo {
    key: String,
    value: String,
    current: RegValue,
    prior: Option<RegValue>,
}

fn plan(reg: &dyn Registry, exe: &Path, backup: &Backup) -> Result<Vec<Undo>, Error> {
    let allowed = previous(exe);
    if backup.version != 1
        || backup.owner.is_some()
        || backup.class_owner.is_some()
        || backup.entries.is_empty()
        || backup.entries.len() > allowed.len()
        || !backup
            .created_keys
            .iter()
            .all(|k| allowed.iter().any(|a| chain(&a.key).contains(k)))
    {
        return Err(conflict());
    }
    let mut work = Vec::new();
    for (index, entry) in backup.entries.iter().enumerate() {
        let spec = allowed
            .iter()
            .find(|a| a.key == entry.key && a.value == entry.value && a.pattern == entry.ours)
            .ok_or_else(conflict)?;
        if backup.entries[..index]
            .iter()
            .any(|e| entry.key == e.key && entry.value == e.value)
        {
            return Err(conflict());
        }
        let Some(current) = reg.read(&entry.key, &entry.value)? else {
            continue;
        };
        if Some(&current) == entry.prior.as_ref() {
            continue;
        }
        // A user-writable legacy file must never supply a command to execute.
        if let Some(prior) = &entry.prior
            && (entry.value != "DelegateExecute" || *prior != RegValue::sz(STOCK_CLSID))
        {
            return Err(conflict());
        }
        let ours = match &spec.pattern {
            Pattern::Command(suffix) => current
                .as_sz()
                .and_then(|s| {
                    command_exe(&s, suffix)
                        .filter(|p| same_exe(p, exe) && current == RegValue::sz(&s))
                })
                .is_some(),
            Pattern::Delegate => current == RegValue::sz("") || current == RegValue::sz(CLASS),
            Pattern::Literal(_) => current == spec.data(),
        };
        if !ours {
            return Err(conflict());
        }
        work.push(Undo {
            key: entry.key.clone(),
            value: entry.value.clone(),
            current,
            prior: entry.prior.clone(),
        });
    }
    for spec in &allowed {
        if !spec.stock
            && reg.read(&spec.key, spec.value)?.is_some_and(|value| {
                value != RegValue::sz(STOCK_CLSID)
                    && !work
                        .iter()
                        .any(|u| u.key == spec.key && u.value == spec.value && u.current == value)
            })
        {
            return Err(conflict());
        }
    }
    // Remove the shared COM server last. If interrupted, the remaining command
    // is still attributable to this exact installation and retryable.
    work.sort_by_key(|u| {
        if u.key.contains(CLASS) {
            2
        } else {
            u8::from(u.value.is_empty())
        }
    });
    Ok(work)
}

/// Restore the current user's previous defaults only. The caller authenticates
/// the prior install and account. The old profile remains a read-only input.
pub fn retire(reg: &dyn Registry, exe: &Path, backup: &Backup) -> Result<usize, Error> {
    if !points_here(reg, exe)? {
        return Ok(0);
    }
    let work = plan(reg, exe, backup)?;
    let mut changed = 0;
    for item in &work {
        let result = (|| {
            if reg.read(&item.key, &item.value)?.as_ref() != Some(&item.current) {
                return Err(conflict());
            }
            match &item.prior {
                Some(old) => reg.write(&item.key, &item.value, old),
                None => reg.delete_value(&item.key, &item.value),
            }
        })();
        if let Err(error) = result {
            // Preserve any changes made by another handler in the meantime.
            for undo in work[..changed].iter().rev() {
                if reg
                    .read(&undo.key, &undo.value)
                    .is_ok_and(|v| v == undo.prior)
                {
                    let _ = reg.write(&undo.key, &undo.value, &undo.current);
                }
            }
            return Err(error);
        }
        changed += 1;
    }
    delete_empty(reg, backup.created_keys.clone())?;
    if points_here(reg, exe)? {
        return Err(conflict());
    }
    Ok(changed)
}

#[cfg(test)]
mod tests;
