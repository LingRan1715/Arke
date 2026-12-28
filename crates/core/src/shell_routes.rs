// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! One owner per external entry point. The application constructs only
//! Windows sessions. The private desktop is a contract for the guest kit,
//! never a preference, a command-line switch or a fallback for failed hooks.

/// A request from outside the current file window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Context menu for the current selection or desktop background.
    DesktopMenu,
    /// An incoming directory activation, excluding explicit native opens.
    Folder,
    /// Selection in a directory opened by another application.
    Locate,
    /// Windows key + E or the corresponding registered launch verb.
    WinE,
    /// Visibility of our own icon in the existing notification area.
    TrayIcon,
    /// Reverse only owned file-manager registrations.
    RestoreFolders,
    /// Change the login shell back. No shipping backend implements it.
    RestoreSession,
}

/// The only destination allowed to handle the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// Leave this request with the operating system.
    Windows,
    /// The installed or opted-in portable file manager.
    Application,
    /// The separate test surface on the private desktop.
    Guest,
    /// Report an unsupported action. Never delegate implicitly.
    Unavailable,
}

/// Folder registration and per-process desktop menus have different lifetimes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    /// Installed program in a normal interactive session.
    Installed,
    /// Self-contained data with no permanent registrations.
    Portable,
    /// A single matching, explicitly selected portable test session.
    TemporaryTest,
    /// An isolated process without permission to integrate.
    Isolated,
}

/// User intent. A pending request cannot give a feature permission.
#[derive(Clone, Copy, Debug, Default)]
pub struct Choices {
    /// May continue running after the last window closes.
    pub background: bool,
    /// Show our menu on the current desktop.
    pub desktop_menu: bool,
    /// Only the folder handler can receive shortcut and location requests.
    pub folders: Option<FolderOptions>,
    /// Show the background icon.
    pub tray_icon: bool,
}

/// Effective folder options. Pausing the handler never erases preferences.
#[derive(Clone, Copy, Debug)]
pub struct FolderOptions {
    /// Allow selection from a supported external program.
    pub locate: bool,
    /// Include the system file-manager shortcut.
    pub win_e: bool,
}

/// The two backends share a decision boundary, not Windows window handles.
pub trait Session {
    /// Resolve the current owner without starting a process.
    fn owner(&self, entry: Entry) -> Owner;
}

/// Windows still owns the desktop. Individual entry points can be enabled.
#[derive(Clone, Copy, Debug)]
pub struct Native {
    installation: Installation,
    choices: Choices,
}

impl Native {
    /// Bind an installation context and a snapshot of the current choices.
    pub const fn new(installation: Installation, choices: Choices) -> Self {
        Self {
            installation,
            choices,
        }
    }

    /// Whether this file manager may respond now.
    pub fn handles(&self, entry: Entry) -> bool {
        self.owner(entry) == Owner::Application
    }
}

impl Session for Native {
    fn owner(&self, entry: Entry) -> Owner {
        use Installation::{Installed, Isolated, TemporaryTest};
        let s = self.choices;
        let temporary = self.installation == TemporaryTest;
        let installed = self.installation == Installed;
        let folders = s.folders.filter(|_| installed && s.background);
        let test = temporary && s.background;
        let handle = match entry {
            // Undo remains available with the preference off. The owner
            // and original values are checked separately by the registry layer.
            Entry::RestoreFolders => installed,
            Entry::RestoreSession => return Owner::Unavailable,
            Entry::DesktopMenu => self.installation != Isolated && s.background && s.desktop_menu,
            Entry::Folder => test || folders.is_some(),
            Entry::Locate => folders.is_some_and(|f| f.locate),
            Entry::WinE => test || folders.is_some_and(|f| f.win_e),
            Entry::TrayIcon => self.installation != Isolated && s.tray_icon,
        };
        if handle {
            Owner::Application
        } else {
            Owner::Windows
        }
    }
}

/// The guest has its own two windows and a read-only fixture. No Windows
/// shell fallback: unsupported actions are reported and remain unhandled.
pub struct GuestFixture {
    /// The two known sample entries were read successfully.
    pub folder_loaded: bool,
}

impl Session for GuestFixture {
    fn owner(&self, entry: Entry) -> Owner {
        match entry {
            Entry::Folder | Entry::Locate if self.folder_loaded => Owner::Guest,
            // A recovery instruction panel does not restore a login policy.
            _ => Owner::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Entry::*;

    const ALL: [Entry; 7] = [
        DesktopMenu,
        Folder,
        Locate,
        WinE,
        TrayIcon,
        RestoreFolders,
        RestoreSession,
    ];

    fn enabled() -> Choices {
        Choices {
            background: true,
            desktop_menu: true,
            tray_icon: true,
            folders: Some(FolderOptions {
                locate: true,
                win_e: true,
            }),
        }
    }

    #[test]
    fn only_the_chosen_provider_answers_and_unsupported_never_calls_windows() {
        let standard = Native::new(Installation::Installed, Choices::default());
        let enhanced = Native::new(Installation::Installed, enabled());
        let guest = GuestFixture {
            folder_loaded: true,
        };
        let lost = GuestFixture {
            folder_loaded: false,
        };
        let providers: [&dyn Session; 4] = [&standard, &enhanced, &guest, &lost];
        let calls = providers.map(|p| {
            let mut totals = [0usize; 3];
            for entry in ALL {
                match p.owner(entry) {
                    Owner::Windows => totals[0] += 1,
                    Owner::Application => totals[1] += 1,
                    Owner::Guest => totals[2] += 1,
                    Owner::Unavailable => {}
                }
            }
            totals
        });
        assert_eq!(calls, [[5, 1, 0], [0, 6, 0], [0, 0, 2], [0, 0, 0]]);
        for entry in ALL {
            assert_eq!(
                guest.owner(entry) == Owner::Guest,
                matches!(entry, Folder | Locate)
            );
            assert_eq!(lost.owner(entry), Owner::Unavailable);
            assert_eq!(standard.handles(entry), entry == RestoreFolders);
        }
    }

    #[test]
    fn a_saved_preference_cannot_bypass_the_portable_boundary() {
        let portable = Native::new(Installation::Portable, enabled());
        let temporary = Native::new(Installation::TemporaryTest, enabled());
        let isolated = Native::new(Installation::Isolated, enabled());
        for entry in ALL {
            assert!(!isolated.handles(entry));
            assert_eq!(
                portable.handles(entry),
                matches!(entry, DesktopMenu | TrayIcon)
            );
            assert_eq!(
                temporary.handles(entry),
                matches!(entry, DesktopMenu | TrayIcon | Folder | WinE)
            );
        }
    }

    #[test]
    fn pausing_background_keeps_preferences_without_processing_queued_calls() {
        for mask in 0..64 {
            let s = Choices {
                background: mask & 1 != 0,
                folders: (mask & 2 != 0).then_some(FolderOptions {
                    locate: mask & 4 != 0,
                    win_e: mask & 0x10 != 0,
                }),
                desktop_menu: mask & 8 != 0,
                tray_icon: mask & 0x20 != 0,
            };
            let route = Native::new(Installation::Installed, s);
            assert_eq!(route.handles(Folder), mask & 3 == 3);
            assert_eq!(route.handles(Locate), mask & 7 == 7);
            assert_eq!(route.handles(DesktopMenu), mask & 9 == 9);
            assert_eq!(route.handles(WinE), mask & 0x13 == 0x13);
            assert_eq!(route.handles(TrayIcon), mask & 0x20 == 0x20);
            assert!(route.handles(RestoreFolders));
            assert_eq!(route.owner(RestoreSession), Owner::Unavailable);
        }
    }
}
