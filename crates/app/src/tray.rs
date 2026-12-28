// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The resident Arke's notification area icon and its menu.

use std::time::Instant;

use gpui::App;

use crate::app_windows::{bring_to_front, last_window, open_explorer};
use crate::explorer::Services;
use crate::open_request::note_open_by;
use crate::{platform, settings, update, update_quiet, workspace};

/// "Quit" of the icon's menu and of the palette. The icon goes as Arke quits (`install_tray`),
/// which may wait for a copy.
pub(crate) fn quit(cx: &mut App) {
    update_quiet::quit(update_quiet::QuitReason::User, cx);
}

/// "Open folders in Arke" of the icon's menu and of the palette: turns it on or off, and says
/// which it is now. On needs Arke in the background to answer.
pub(crate) fn toggle_takeover(cx: &mut App) -> bool {
    settings::SettingsStore::global(cx).update(cx, |store, cx| {
        let on = !store.settings.folders_open_in_arke();
        store.update(|st| st.open_folders(on), cx);
        on
    })
}

fn open_window(services: &Services, primary: bool, cx: &mut App) {
    platform::tray::apply_activation_token(cx);
    let prefs = settings::studio::Components::current(cx);
    let existing = last_window(cx);
    let window = existing.or_else(|| {
        note_open_by("notification area icon", "clicked with no window open");
        open_explorer(cx, services, None, None, Instant::now())
            .then(|| last_window(cx))
            .flatten()
    });
    if let Some(window) = window {
        let _ = window.update(cx, |ws, window, cx| {
            bring_to_front(window, None);
            let action = if primary {
                prefs.tray_action
            } else {
                settings::studio::TrayAction::Window
            };
            ws.open_from_tray(action, prefs.from_tray, existing.is_some(), window, cx);
        });
        cx.activate(true);
    }
}

#[cfg(windows)]
#[derive(Default)]
struct Summary {
    next: Option<Instant>,
    line: Option<String>,
}

#[cfg(windows)]
impl Summary {
    fn refresh(&mut self, cx: &App, force: bool) {
        use crate::op_center::OpCenter;
        let cfg = settings::studio::Components::current(cx);
        let now = Instant::now();
        let busy = cfg.summary
            && OpCenter::jobs(cx)
                .iter()
                .any(crate::op_center::Job::running);
        if busy && !force && self.next.is_some_and(|at| now < at) {
            return;
        }
        self.next = busy
            .then(|| now + std::time::Duration::from_secs(u64::from(cfg.interval.clamp(1, 30))));
        let line = busy.then(|| OpCenter::tray_progress(cx)).flatten();
        if line != self.line {
            self.line.clone_from(&line);
            platform::tray::set_summary(line);
        }
    }
}

/// Resident mode: a notification area icon so Arke is reachable with all windows closed (left click
/// opens a window, the menu can quit). `ARKE_NO_TRAY` skips it (temporary processes for automated
/// tests and screenshots).
pub(crate) fn install_tray(
    cx: &mut App,
    services: &Services,
    store: &gpui::Entity<settings::SettingsStore>,
) {
    let installation = crate::entry_points::installation();
    if installation == arke_core::shell_routes::Installation::Isolated
        || std::env::var_os("ARKE_NO_TRAY").is_some()
    {
        return;
    }
    let Some(commands) = platform::tray::install() else {
        return;
    };
    // The setting can turn it off: add or remove when settings load or change. This runs on every
    // settings save (folder changes included), so do nothing and log nothing if the state is
    // unchanged.
    let last = std::cell::Cell::new(None);
    let show = move |on: bool| {
        if last.replace(Some(on)) == Some(on) {
            return;
        }
        if !platform::tray::set_visible(on) {
            log::warn!("cannot add notification area icon");
        } else if on {
            log::info!("notification area icon added");
        }
    };
    let visible = move |s: &crate::settings::Settings| {
        crate::entry_points::route(s, installation)
            .handles(arke_core::shell_routes::Entry::TrayIcon)
    };
    show(visible(&store.read(cx).settings));
    #[cfg(windows)]
    let summary = std::rc::Rc::new(std::cell::RefCell::new(Summary::default()));
    #[cfg(windows)]
    {
        let summary = std::rc::Rc::clone(&summary);
        cx.observe_global::<crate::op_center::OpCenter>(move |cx| {
            if visible(&settings::SettingsStore::global(cx).read(cx).settings) {
                summary.borrow_mut().refresh(cx, false);
            }
        })
        .detach();
    }
    cx.observe(store, move |store, cx| {
        let on = visible(&store.read(cx).settings);
        show(on);
        #[cfg(windows)]
        if on {
            summary.borrow_mut().refresh(cx, true);
        } else {
            *summary.borrow_mut() = Summary::default();
        }
    })
    .detach();
    let services = services.clone();
    cx.spawn(async move |cx| {
        while let Ok(command) = commands.recv_async().await {
            cx.update(|cx| match command {
                #[cfg(windows)]
                platform::tray::TrayCommand::Primary => open_window(&services, true, cx),
                platform::tray::TrayCommand::Open => open_window(&services, false, cx),
                platform::tray::TrayCommand::ToggleTakeover => {
                    toggle_takeover(cx);
                }
                platform::tray::TrayCommand::Quit => quit(cx),
                platform::tray::TrayCommand::Update => {
                    platform::tray::apply_activation_token(cx);
                    // The window used last (or a new one) shows the update's notes, with Download.
                    let window = last_window(cx).or_else(|| {
                        open_explorer(cx, &services, None, None, Instant::now())
                            .then(|| last_window(cx))
                            .flatten()
                    });
                    if let (Some(window), update::UpdateState::Available(release)) =
                        (window, update::UpdateState::get(cx))
                    {
                        let _ = window.update(cx, |ws, window, cx| {
                            bring_to_front(window, None);
                            ws.open_whats_new(
                                workspace::whats_new_page::Mode::Available(release),
                                window,
                                cx,
                            );
                        });
                        cx.activate(true);
                    }
                }
            });
        }
    })
    .detach();
    // Quitting from elsewhere (arke --quit, last window closed) also removes the icon, so no ghost
    // icon lingers until hovered.
    cx.on_app_quit(|_| async { platform::tray::remove() })
        .detach();
    watch_updates(cx);
}

fn watch_updates(cx: &mut App) {
    // The menu offers an update that was found (and not yet installed).
    let mut notified: Option<String> = None;
    cx.observe_global::<update::UpdateState>(move |cx| {
        let state = update::UpdateState::get(cx);
        let release = match &state {
            update::UpdateState::Available(r) | update::UpdateState::Ready(r, _) => Some(r),
            _ => None,
        };
        if let Some(release) = release {
            let s = settings::SettingsStore::global(cx);
            if should_alert(
                &s.read(cx).settings,
                cx.active_window().is_none(),
                &release.version,
                notified.as_deref(),
            ) {
                notified = Some(release.version.clone());
                platform::tray::notify(
                    &t!("update.available", version = release.version),
                    &t!("update.notice_body"),
                );
            }
        }
        platform::tray::set_update(match state {
            update::UpdateState::Available(r) if !update_quiet::hidden(cx) => Some(r.version),
            _ => None,
        });
    })
    .detach();
}

fn should_alert(s: &settings::Settings, away: bool, version: &str, notified: Option<&str>) -> bool {
    away && s.update_auto
        && s.update_notify
        && s.keep_running
        && s.tray_icon
        && !version.is_empty()
        && Some(version) != notified
        && s.update_dismissed.as_deref() != Some(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notifications_respect_active_window_tray_and_previous_dismissals() {
        let mut s = settings::Settings {
            keep_running: true,
            tray_icon: true,
            ..Default::default()
        };
        let version = "99.0.1";
        assert!(should_alert(&s, true, version, None));
        assert!(!should_alert(&s, false, version, None));
        assert!(!should_alert(&s, true, version, Some(version)));
        s.update_notify = false;
        assert!(!should_alert(&s, true, version, None));
        s.update_notify = true;
        s.tray_icon = false;
        assert!(!should_alert(&s, true, version, None));
        s.tray_icon = true;
        s.update_dismissed = Some(version.to_owned());
        assert!(!should_alert(&s, true, version, None));
        assert!(should_alert(&s, true, "99.0.2", None));
        s.keep_running = false;
        assert!(!should_alert(&s, true, "99.0.2", None));
    }
}
