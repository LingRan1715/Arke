// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Exporting the settings as a backup, and importing one.

use std::path::PathBuf;

use super::Settings;
use super::file::{decode, to_file};

// --- Export and import ---

/// Why exporting or importing a settings backup failed. Display is the reason shown in the
/// Backup card.
#[derive(Debug, thiserror::Error)]
pub(crate) enum BackupError {
    /// Settings could not be serialized.
    #[error("{0}")]
    Serialize(#[source] serde_json::Error),
    /// The file to import does not exist.
    #[error("{}", t!("backup.missing"))]
    Missing {
        /// The file that was asked for.
        path: PathBuf,
    },
    /// The file to import could not be read.
    #[error("{source}")]
    Read {
        /// The file being read.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The export could not be written.
    #[error("{source}")]
    Write {
        /// The file being written.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The file is not JSON.
    #[error("{}", t!("backup.not_json"))]
    NotJson(#[source] serde_json::Error),
    /// The file is JSON but not Arke settings.
    #[error("{}", t!("backup.not_arke"))]
    NotArke,
    /// The file looks like Arke settings but a field does not fit.
    #[error("{}", t!("backup.broken", error = .0))]
    Broken(#[source] serde_json::Error),
}

/// What imported settings would have Arke run that the user's own don't: only taken over once they
/// were shown it and said so ([`Settings::offered_by`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Programs {
    pub(crate) commands: Vec<crate::custom_commands::CustomCommand>,
    pub(crate) external_copy: Option<String>,
    /// The external preview program, and what it is sent as the selection moves.
    pub(crate) external_preview: Option<(String, String)>,
    /// Programs for "Open with".
    pub(crate) open_with: Vec<PathBuf>,
}

/// Marker in exported files so import only accepts Arke settings, not arbitrary JSON.
pub(super) const EXPORT_MARK: &str = "arke_settings_export";

impl Settings {
    /// Strips per-machine state for export. The tabs, window places and recent folders aren't
    /// settings at all (`session_state.rs`), so neither exported nor imported.
    pub(super) fn for_export(&self) -> Self {
        let mut out = self.clone();
        out.redirection_guard_by_policy = false;
        out.taskbar_pins_id = None;
        out.other.remove("limen_previous_connections");
        out.insecure_http.clear();
        out.dav_redirects.clear();
        out.update_route.clear();
        out.limen_beta_updates = false;
        out.update_without_proxy = false;
        out.studio.history = super::studio::History::default();
        out.update_idle = false;
        out.recent_commands.clear();
        for key in ["recent_commands", "insecure_http", "dav_redirects"] {
            out.kept.remove(key);
        }
        out
    }

    /// Applies imported settings while keeping this machine's own. What would run a program stays
    /// as it is too: the file's are only taken over when the user says so, having seen them
    /// ([`Self::offered_by`], `settings_panel/backup.rs`).
    pub(crate) fn imported(&self, mut from: Self) -> Self {
        // A file containing layout preferences cannot opt this machine into
        // system integration, redirects or executable paths. Re-enable those
        // in Settings. Custom menu commands have their own explicit preview.
        macro_rules! local {
            ($($name:ident),+ $(,)?) => {
                $(from.$name.clone_from(&self.$name);)+
            };
        }
        local!(
            commands,
            external_location,
            open_with_extra,
            recent_commands,
            redirection_guard_by_policy,
            taskbar_pins_id,
            autostart,
            start_menu,
            start_menu_offered,
            desktop_menu,
            keep_running,
            tray_icon,
            open_folders_in_arke,
            win_e_opens_arke,
            global_search,
            search_network_auto,
            limen_beta_updates,
            update_route,
            update_without_proxy,
            update_idle,
            insecure_http,
            dav_redirects,
            onboarding_done,
            onboarding_offered,
        );
        // An empty choice only disables the feature. New program paths and
        // even changes to the preview command's arguments await confirmation.
        if !from.external_copy.trim().is_empty() {
            from.external_copy.clone_from(&self.external_copy);
        }
        if from.external_preview.trim().is_empty() {
            from.external_preview_switch.clear();
        } else {
            from.external_preview.clone_from(&self.external_preview);
            from.external_preview_switch
                .clone_from(&self.external_preview_switch);
        }
        from.studio.history = self.studio.history;
        from.other.remove("limen_previous_connections");
        if let Some(old) = self.other.get("limen_previous_connections") {
            from.other
                .insert("limen_previous_connections".into(), old.clone());
        }
        from.tags = self.with_tags_of(std::mem::take(&mut from.tags));
        // The entries that can't be read belong to the lists that stay.
        for key in [
            "commands",
            "open_with_extra",
            "tags",
            "recent_commands",
            "insecure_http",
            "dav_redirects",
        ] {
            from.kept.remove(key);
            if let Some(own) = self.kept.get(key) {
                from.kept.insert(key.to_owned(), own.clone());
            }
        }
        from
    }

    /// What of `from`, imported settings, runs a program and isn't here.
    pub(crate) fn offered_by(&self, from: &Self) -> Programs {
        let preview = |s: &Self| {
            (
                s.external_preview.clone(),
                s.external_preview_switch.clone(),
            )
        };
        // Without a program nothing is run: turned off as any setting is.
        let some = |line: &str| !line.trim().is_empty();
        Programs {
            commands: (from.commands.iter())
                .filter(|theirs| !self.commands.iter().any(|own| own.same_as(theirs)))
                .cloned()
                .collect(),
            external_copy: Some(from.external_copy.clone())
                .filter(|theirs| some(theirs) && *theirs != self.external_copy),
            external_preview: Some(preview(from))
                .filter(|theirs| some(&theirs.0) && *theirs != preview(self)),
            open_with: (from.open_with_extra.iter())
                .filter(|theirs| !self.open_with_extra.contains(theirs))
                .cloned()
                .collect(),
        }
    }

    /// Takes over what an imported file offered, once the user said so.
    pub(crate) fn take_programs(&mut self, offered: Programs) {
        for mut command in offered.commands {
            // Its own id keeps its shortcut and place in the menus from the file.
            if self.commands.iter().any(|c| c.id == command.id) {
                command.id = crate::custom_commands::new_id(&self.commands);
            }
            self.commands.push(command);
        }
        if let Some(line) = offered.external_copy {
            self.external_copy = line;
        }
        if let Some((line, switch)) = offered.external_preview {
            self.external_preview = line;
            self.external_preview_switch = switch;
        }
        for program in offered.open_with {
            if !self.open_with_extra.contains(&program) {
                self.open_with_extra.push(program);
            }
        }
    }

    /// Undoes an import: the settings as they were `before` it, what runs programs too.
    pub(crate) fn before_import(&self, before: Self) -> Self {
        let own = before.clone();
        Self {
            commands: own.commands,
            external_copy: own.external_copy,
            external_preview: own.external_preview,
            external_preview_switch: own.external_preview_switch,
            open_with_extra: own.open_with_extra,
            kept: own.kept,
            ..self.imported(before)
        }
    }

    /// This PC's tags with the `imported` ones: what is tagged here refers to them by number, and
    /// the numbers of another PC are its own. One there is here too takes the imported color, the
    /// others are added.
    fn with_tags_of(&self, imported: Vec<arke_core::tags::Tag>) -> Vec<arke_core::tags::Tag> {
        use arke_core::tags::{Tag, TagId, same_name};
        let mut tags = self.tags.clone();
        for new in imported {
            if let Some(own) = tags.iter_mut().find(|own| same_name(&own.name, &new.name)) {
                own.color = new.color;
                continue;
            }
            let id = tags.iter().map(|tag| tag.id.0).max().map_or(1, |id| id + 1);
            tags.push(Tag {
                id: TagId(id),
                ..new
            });
        }
        tags
    }
}

/// Serializes settings for export (pure).
pub(crate) fn export_json(settings: &Settings) -> Result<Vec<u8>, BackupError> {
    let mut value = to_file(&settings.for_export()).map_err(BackupError::Serialize)?;
    if let Some(object) = value.as_object_mut() {
        object.insert(EXPORT_MARK.into(), serde_json::Value::from(1));
    }
    serde_json::to_vec_pretty(&value).map_err(BackupError::Serialize)
}

/// Parses an exported file (pure). Also accepts Arke's own `settings.json` (marker present, or settings-only fields).
pub(crate) fn parse_export(bytes: &[u8]) -> Result<Settings, BackupError> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(BackupError::NotJson)?;
    let arke = value.get(EXPORT_MARK).is_some()
        || (value.get("tab_layout").is_some() && value.get("density").is_some());
    if !value.is_object() || !arke {
        return Err(BackupError::NotArke);
    }
    decode(bytes).map_err(BackupError::Broken)
}
