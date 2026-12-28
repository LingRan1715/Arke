// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! One-way copy of the current user's pre-Limen profile. Both Arke editions used this
//! directory. Its existence, an uninstall entry or a setting is never proof of ownership.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::platform::profile::{link, read_item};
use serde::Deserialize;
use serde_json::Value;

const FILES: &[&str] = &[
    "settings.json",
    "session.json",
    "workspaces.json",
    "folder_views.json",
    "search_history.json",
    "shelf.json",
];
pub(crate) const PREVIOUS: &str = "limen_previous_connections";

struct Preview {
    source: PathBuf,
    target: PathBuf,
    names: Vec<&'static str>,
}

fn preview(root: &Path, portable: bool) -> Option<Preview> {
    if portable || !root.is_absolute() {
        return None;
    }
    let source = root.join("Arke");
    let target = root.join(crate::paths::APP_DIR);
    // Never merge into an existing directory, even if one of its files is damaged.
    if !fs::symlink_metadata(&target).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return None;
    }
    let dir = fs::symlink_metadata(&source).ok()?;
    if link(&dir) || !dir.is_dir() || !source.join(FILES[0]).is_file() {
        return None;
    }
    let names = FILES
        .iter()
        .copied()
        .filter(|name| {
            !fs::symlink_metadata(source.join(name))
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        })
        .collect();
    Some(Preview {
        source,
        target,
        names,
    })
}

fn sensitive(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, item)| {
            matches!(
                key.to_ascii_lowercase().as_str(),
                "password"
                    | "passwd"
                    | "private_key"
                    | "token"
                    | "access_token"
                    | "refresh_token"
                    | "secret"
            ) || sensitive(item)
        }),
        Value::Array(values) => values.iter().any(sensitive),
        Value::String(s) => {
            s.contains("PRIVATE KEY-----")
                || s.split_once("://").is_some_and(|(_, tail)| {
                    tail.split(['/', '?', '#'])
                        .next()
                        .and_then(|host| host.rsplit_once('@'))
                        .is_some_and(|(login, _)| login.contains(':'))
                })
        }
        _ => false,
    }
}

fn safe_settings(doc: &mut Value) -> io::Result<()> {
    let map = doc.as_object_mut().ok_or(io::ErrorKind::InvalidData)?;
    if map.get("version").is_some_and(|v| {
        v.as_u64()
            .is_none_or(|n| n > u64::from(super::SETTINGS_VERSION))
    }) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Preserve these choices as a draft. Reading a profile alone must not register an entry,
    // run a program or silently trust a server.
    let mut old = serde_json::Map::new();
    for key in [
        "autostart",
        "open_folders_in_arke",
        "win_e_opens_arke",
        "desktop_menu",
        "keep_running",
    ] {
        old.insert(
            key.into(),
            Value::Bool(map.get(key).and_then(Value::as_bool).unwrap_or(false)),
        );
        map.insert(key.into(), Value::Bool(false));
    }
    // A finished Arke guide is not consent to any Limen integration.
    map.insert("onboarding_done".into(), Value::Bool(false));
    map.insert("onboarding_offered".into(), Value::Bool(false));
    map.insert(PREVIOUS.into(), Value::Object(old));
    for key in [
        "external_location",
        "commands",
        "external_preview",
        "external_preview_switch",
        "external_copy",
        "insecure_http",
        "open_with_extra",
        "redirection_guard_by_policy",
        "start_menu",
        "update_route",
        "limen_beta_updates",
        "recent_commands",
        "dav_redirects",
        "start_menu_offered",
        "taskbar_pins_id",
        "always_admin",
        "start_as_admin",
        "use_teracopy",
        "space_quicklook",
        "global_search",
    ] {
        map.remove(key);
    }
    let (_, unread) = super::file::decode_noting(&serde_json::to_vec(doc)?)?;
    if !unread.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

// Live stores can skip unreadable rows to keep browsing available. During import the old
// profile is still intact, so refuse a partial list and let the user fix it and retry.
fn validate_rows<T: serde::de::DeserializeOwned>(
    doc: &Value,
    key: &str,
    version: u32,
) -> io::Result<()> {
    if doc
        .get("version")
        .is_some_and(|v| v.as_u64().is_none_or(|n| n > u64::from(version)))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for row in doc
        .get(key)
        .and_then(Value::as_array)
        .ok_or(io::ErrorKind::InvalidData)?
    {
        T::deserialize(row)?;
    }
    Ok(())
}

fn prepare(name: &str, doc: &mut Value) -> io::Result<()> {
    use crate::{folder_views, saved_workspaces, search_history, session_state, shelf};
    if !doc.is_object() || sensitive(doc) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    match name {
        "settings.json" => safe_settings(doc),
        "session.json" => {
            session_state::SessionState::deserialize(&*doc)?;
            Ok(())
        }
        "workspaces.json" => {
            if let Some(unsaved) = doc.get("unsaved") {
                Option::<super::Session>::deserialize(unsaved)?;
            }
            validate_rows::<saved_workspaces::SavedWorkspace>(
                doc,
                "workspaces",
                saved_workspaces::FILE_VERSION,
            )
        }
        "folder_views.json" => {
            validate_rows::<folder_views::StoredFolder>(doc, "folders", folder_views::FILE_VERSION)
        }
        "search_history.json" => {
            validate_rows::<search_history::StoredVisit>(doc, "items", search_history::FILE_VERSION)
        }
        "shelf.json" => validate_rows::<shelf::ShelfItem>(doc, "items", shelf::FILE_VERSION),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

impl Preview {
    fn copy(&self, after_write: impl Fn(&str) -> io::Result<()>) -> io::Result<()> {
        let parent = self.target.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let stage = tempfile::Builder::new()
            .prefix(".limen-import-")
            .tempdir_in(parent)?;
        let mut snapshot = Vec::new();
        for name in &self.names {
            let source = self.source.join(name);
            let original = read_item(&source)?;
            let bytes = original.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&original);
            let mut doc: Value = serde_json::from_slice(bytes)?;
            prepare(name, &mut doc)?;
            let dest = stage.path().join(name);
            let data = serde_json::to_vec_pretty(&doc)?;
            let mut writer = File::create_new(&dest)?;
            writer.write_all(&data)?;
            writer.sync_all()?;
            drop(writer);
            if read_item(&dest)? != data {
                return Err(io::ErrorKind::InvalidData.into());
            }
            snapshot.push((source, original));
            after_write(name)?;
        }
        // A running old copy may have written new preferences during the preview.
        if preview(parent, false).is_none_or(|p| p.names != self.names) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        for (file, original) in snapshot {
            if read_item(&file)? != original {
                return Err(io::ErrorKind::WouldBlock.into());
            }
        }
        // Windows cannot rename a directory over an existing one. On any earlier error the
        // temporary directory goes away and the original profile remains the rollback copy.
        fs::rename(stage.path(), &self.target)?;
        let _ = stage.keep();
        Ok(())
    }
}

/// No modal UI for logon, COM, a test or a portable copy. Wait for the first normal launch.
pub(crate) fn allow_start(background: bool) -> bool {
    let Some(copy) =
        crate::paths::roaming_root().and_then(|base| preview(&base, crate::paths::is_portable()))
    else {
        return true;
    };
    if background {
        return false;
    }
    let question = format!("{}\n\n{}", t!("limen.copy_profile"), copy.names.join("\n"));
    if !crate::uninstall::message_box(&question, true, false) {
        return true;
    }
    if copy.copy(|_| Ok(())).is_ok() {
        return true;
    }
    crate::uninstall::message_box(&t!("limen.copy_failed"), false, true);
    false
}

#[cfg(test)]
mod tests;
