// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Resolved once for each integration subscription. No data file, import
//! or command-line switch can opt the current Windows session into a guest.

use crate::settings::{Settings, SettingsStore};
use arke_core::shell_routes::{Choices, Entry, FolderOptions, Installation, Native};

pub(crate) fn installation() -> Installation {
    if std::env::var_os("ARKE_UNINSTALL_SANDBOX").is_some() {
        return Installation::Isolated;
    }
    if crate::platform::takeover::portable_test() {
        return Installation::TemporaryTest;
    }
    if crate::paths::is_portable() {
        return Installation::Portable;
    }
    Installation::Installed
}

pub(crate) fn route(s: &Settings, installation: Installation) -> Native {
    Native::new(
        installation,
        Choices {
            background: s.keep_running,
            desktop_menu: s.desktop_menu,
            folders: s.open_folders_in_arke.then_some(FolderOptions {
                win_e: s.win_e_opens_arke,
                locate: s.external_location,
            }),
            tray_icon: s.tray_icon,
        },
    )
}

/// Recheck on the UI thread, including after waiting for a network drive.
/// Once the native launcher has exited we owe the caller one answer.
pub(crate) fn accepts(cx: &gpui::App, installation: Installation, entry: Entry) -> bool {
    SettingsStore::try_global(cx).is_some_and(|store| {
        let store = store.read(cx);
        store.loaded && route(&store.settings, installation).handles(entry)
    })
}
