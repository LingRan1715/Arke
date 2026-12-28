// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Reading and writing the settings file, and the switches read from it before the settings load.

use std::path::{Path, PathBuf};

use super::migrate::{MIGRATIONS, SETTINGS_VERSION};
use super::{Settings, downgrade_material, read};
use crate::json_store::{self, Parsed};

/// What writing the settings has to know of the file.
#[derive(Default)]
pub(super) struct Written {
    /// The newest change in it.
    pub(super) change: u64,
    /// See [`json_store::Loaded::uncopied`].
    pub(super) uncopied: bool,
    /// Legacy session keys whose destination file could not be written yet.
    pub(super) deferred: serde_json::Map<String, serde_json::Value>,
}

/// What the settings-load thread hands over.
pub(super) struct LoadedFiles {
    pub(super) settings: Settings,
    /// There was no settings file: a first run.
    pub(super) first_run: bool,
    /// See [`json_store::Loaded::uncopied`].
    pub(super) uncopied: bool,
    pub(super) state: crate::session_state::Loaded,
}

/// Reads the settings file and the session file at startup, off the UI thread, by the rules of
/// `json_store.rs`: an error is a file that can't be read now, to be tried again. The settings
/// don't wait for the session's for `long`. A settings file that still held the session state (an
/// older version's) is written again without it once the session file has it.
pub(super) fn read_files_at_start(path: &Path, long: bool) -> std::io::Result<LoadedFiles> {
    let bytes = json_store::bytes(path)?;
    let session_path = crate::session_state::path_beside(path);
    let session = match json_store::bytes(&session_path) {
        Err(err) if !long => return Err(err),
        session => session,
    };
    let state = crate::session_state::from_contents(&session_path, session, bytes.as_deref());
    let mut read = json_store::understood(path, bytes.as_deref(), |bytes| {
        parse_noting(bytes, path).map(|(settings, unread)| Parsed {
            value: settings,
            whole: unread.is_empty() && !state.partial_legacy,
        })
    });
    // Preserve the existing missing-key default, but a new profile is
    // a file manager only until the user opts into background features.
    if read.first {
        read.value.keep_running = false;
        read.value.limen_beta_updates =
            crate::build_info::built_channel() == Some(crate::build_info::Channel::Beta);
    }
    if state.moved_out_of_settings
        && !read.uncopied
        && let Err(err) = save(path, &read.value)
    {
        // The settings file keeps it: the next start finds it there and moves it again.
        log::warn!("failed to write settings {}: {err}", path.display());
    }
    Ok(LoadedFiles {
        settings: read.value,
        first_run: read.first,
        uncopied: read.uncopied,
        state,
    })
}

/// Writes the settings as of change number `change`, unless a newer change is already written
/// (`written`): a write of an older one that finishes later is skipped, so the write at quit is
/// never overwritten by one that started before it. One that fails is written with the next change,
/// or at quit.
pub(super) fn save_change(
    path: &Path,
    settings: &Settings,
    change: u64,
    written: &parking_lot::Mutex<Written>,
) {
    let mut written = written.lock();
    if change <= written.change {
        return;
    }
    let saved = json_store::copy_first(path, &mut written.uncopied);
    match saved.and_then(|()| save_local(path, settings, &written.deferred)) {
        Ok(()) => written.change = change,
        Err(err) => log::warn!("failed to write settings {}: {err}", path.display()),
    }
}

/// `%APPDATA%\Arke\settings.json` (string handling only).
pub(crate) fn default_path() -> Option<PathBuf> {
    crate::paths::settings_file()
}

/// Turns "Open folders in Arke" off in the settings file (for `--restore-explorer`, which runs
/// without the UI). A missing file counts as off; an unreadable one is left untouched.
pub(crate) fn turn_off_takeover(path: &Path) -> bool {
    let bytes = match json_store::bytes(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let Some((mut settings, unread)) = parse_noting(&bytes, path) else {
        return false;
    };
    if !settings.open_folders_in_arke {
        return true;
    }
    settings.open_folders_in_arke = false;
    // Keep the old session here until it is written in full or copied aside.
    let session =
        crate::session_state::read_at_start(&crate::session_state::path_beside(path), Some(&bytes));
    if (!unread.is_empty() || session.partial_legacy) && json_store::keep_aside(path).is_err() {
        return false;
    }
    save_local(path, &settings, &session.deferred).is_ok()
}

/// The "Win+E opens Arke too" switch, read straight from the settings
/// file before anything else starts (the folder handler deciding where Home goes). Off when the
/// file is missing or unreadable; nothing is written.
pub(crate) fn home_opens_arke() -> bool {
    file_switch("win_e_opens_arke")
}

/// `redirection_guard_by_policy`, read straight from the settings file like [`home_opens_arke`]:
/// startup decides with it before the settings are loaded, and only when RedirectionGuard is on.
pub(crate) fn redirection_guard_by_policy() -> bool {
    file_switch("redirection_guard_by_policy")
}

/// One on/off setting from the settings file, without loading the rest. Off when the file is
/// missing or unreadable.
fn file_switch(key: &str) -> bool {
    default_path()
        .and_then(|path| std::fs::read(path).ok())
        .is_some_and(|bytes| switch(&bytes, key))
}

pub(super) fn switch(bytes: &[u8], key: &str) -> bool {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|v| v.get(key).and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// The settings in the file at `path`; `None` when it is missing or can't be read. Not for the UI
/// thread.
pub(crate) fn load(path: &Path) -> Option<Settings> {
    let bytes = std::fs::read(path).ok()?;
    parse_settings(&bytes, path)
}

/// Parses the settings file ([`parse_noting`]).
pub(super) fn parse_settings(bytes: &[u8], path: &Path) -> Option<Settings> {
    parse_noting(bytes, path).map(|(settings, _)| settings)
}

/// Parses the settings file: the settings, and the keys of the ones that can't be read. Strips a
/// leading BOM first: Notepad and PowerShell add one for UTF-8 and serde_json rejects it, which
/// would fall back to defaults and overwrite the user's settings on next save.
pub(super) fn parse_noting(bytes: &[u8], path: &Path) -> Option<(Settings, Vec<String>)> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match decode_noting(bytes) {
        Ok(read) => Some(read),
        Err(err) => {
            // A broken file must not stop startup: keep it for the user and use defaults.
            log::warn!(
                "invalid settings file, using defaults {}: {err}",
                path.display()
            );
            None
        }
    }
}

/// Reads a settings file's contents (without a BOM): the fields, leniently, then the migrations
/// from the file's version up to this one. Shared by the settings file and imported backups.
pub(super) fn decode(bytes: &[u8]) -> serde_json::Result<Settings> {
    decode_noting(bytes).map(|(settings, _)| settings)
}

/// [`decode`], and the keys of the settings that can't be read.
pub(super) fn decode_noting(bytes: &[u8]) -> serde_json::Result<(Settings, Vec<String>)> {
    let (mut settings, unread) = read::from_slice(bytes)?;
    // Not a migration: every version writes Acrylic this way, for 0.10's sake.
    settings.read_backdrop(bytes);
    settings.keep_folders_opening(bytes);
    let from = usize::try_from(settings.version).unwrap_or(usize::MAX);
    // A project portable copy may receive only the menu from a different schema.
    // Consume the marker once, leaving every other migration at the file's version.
    let menu_version = settings
        .other
        .remove("portable_menu_version")
        .and_then(|v| v.as_u64());
    if from >= 3 && menu_version.is_some_and(|v| v < 3) {
        settings.migrate_to_3(bytes);
    }
    for (step, migrate) in MIGRATIONS.iter().enumerate().skip(from) {
        if step == 2 && menu_version.is_some_and(|v| v >= 3) {
            continue;
        }
        migrate(&mut settings, bytes);
    }
    settings.check_favorite_groups();
    // A file from a later version (a higher number) loads as this version understands it and
    // keeps its number when saved here, so that version doesn't run its migrations again on
    // settings it already migrated (its own are kept in `other`). The fields this version knows
    // are written as it understands them: a later version's migration must not change what an
    // existing key means, only move it to a new key.
    settings.version = settings.version.max(SETTINGS_VERSION);
    Ok((settings, unread))
}

pub(super) fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    save_local(path, settings, &serde_json::Map::new())
}

fn save_local(
    path: &Path,
    settings: &Settings,
    deferred: &serde_json::Map<String, serde_json::Value>,
) -> std::io::Result<()> {
    let mut value = to_file(settings).map_err(std::io::Error::other)?;
    if !deferred.is_empty() {
        let object = value
            .as_object_mut()
            .ok_or(std::io::ErrorKind::InvalidData)?;
        object.extend(deferred.clone());
    }
    json_store::write(path, &value)
}

/// The settings as a file holds them, with the list entries this version can't read back in their
/// places ([`Settings::kept`]) and in a form 0.10 can read.
pub(super) fn to_file(settings: &Settings) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(settings)?;
    if let Some(object) = value.as_object_mut() {
        for (key, kept) in &settings.kept {
            // Some lists aren't written while they are empty.
            let list = object
                .entry(key.as_str())
                .or_insert_with(|| serde_json::Value::Array(Vec::new()));
            // Not a list any more: the setting is back at its default, without entries.
            if let serde_json::Value::Array(list) = list {
                for (at, entry) in kept {
                    list.insert((*at).min(list.len()), entry.clone());
                }
            }
        }
    }
    downgrade_material(&mut value);
    Ok(value)
}

#[cfg(windows)]
pub(crate) fn start_at_logon() -> bool {
    file_switch("autostart")
}

/// Background helper processes have no access to the GUI settings entity.
pub(crate) fn external_location_allowed() -> bool {
    !crate::paths::is_portable()
        && default_path()
            .and_then(|path| std::fs::read(path).ok())
            .is_some_and(|b| allows_selection(&b))
}

pub(super) fn allows_selection(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let Ok(doc) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    ["external_location", "open_folders_in_arke", "keep_running"]
        .iter()
        .all(|key| doc.get(*key).is_some_and(|v| v == true))
}

/// Exercise the real settings codec in memory before Setup replaces a working executable.
#[cfg(windows)]
pub(crate) fn candidate_compatible(requested: &[String]) -> bool {
    matches!(requested, [version] if version == crate::build_info::VERSION)
        && serde_json::to_vec(&Settings::default())
            .and_then(|bytes| decode_noting(&bytes))
            .is_ok_and(|(roundtrip, unread)| {
                unread.is_empty() && roundtrip.version == SETTINGS_VERSION
            })
}
