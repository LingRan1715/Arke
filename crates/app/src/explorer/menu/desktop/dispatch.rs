// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! A desktop popup has no directory model. Operations with a progress bar,
//! confirmation or editor must run in the tab showing their actual folder.
use super::{A, C};
use crate::{
    Services, app_windows,
    explorer::{Explorer, menu::commands::Invocation, same_folder},
    open_request,
    platform::desktop as win,
};
use arke_core::takeover::Target;
use gpui::{App, Context, Window};
use std::{
    path::Path,
    time::{Duration, Instant},
};

impl Explorer {
    // The transient menu owner is gone when Windows requests the files.
    pub(in crate::explorer::menu) fn share_desktop(
        &self,
        targets: Vec<(std::path::PathBuf, bool)>,
        cx: &mut Context<Self>,
    ) {
        let services = self.services.clone();
        App::defer(cx, move |cx| {
            let host = app_windows::last_window(cx).or_else(|| {
                let folder = targets.first()?.0.parent()?.to_owned();
                open_request::open_target_in(cx, &services, Target::Folder(folder), &[], None, None)
            });
            let Some(host) = host else {
                failed();
                return;
            };
            if host
                .update(cx, |ws, window, cx| {
                    app_windows::bring_to_front(window, None);
                    ws.active_view()
                        .update(cx, |tab, cx| tab.share_files(&targets, cx));
                })
                .is_err()
            {
                failed();
            }
        });
    }

    pub(in crate::explorer::menu) fn dispatch_desktop(
        &mut self,
        mut action: Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action.command {
            C::ChooseApp => action.command = C::Desktop(A::ChooseApp),
            C::OpenInNewTab => {
                for (dir, _) in action
                    .targets
                    .into_iter()
                    .filter(|(_, is_dir)| *is_dir)
                    .take(crate::explorer::search_select::MAX_LOCATION_TABS)
                {
                    let services = self.services.clone();
                    App::defer(cx, move |cx| {
                        if let Some(host) = app_windows::last_window(cx)
                            && host
                                .update(cx, |ws, window, cx| {
                                    ws.open_external(
                                        Target::Folder(dir.clone()),
                                        vec![],
                                        window,
                                        cx,
                                    );
                                    app_windows::bring_to_front(window, None);
                                })
                                .is_ok()
                        {
                            cx.activate(true);
                        } else if !open_request::open_target(
                            cx,
                            &services,
                            Target::Folder(dir),
                            &[],
                            None,
                        ) {
                            failed();
                        }
                    });
                }
                return;
            }
            C::ExtractToFolder
            | C::ExtractHere
            | C::Compress
            | C::MoveToNewFolder
            | C::Rename
            | C::Delete
            | C::DeleteForever
            | C::NewFileIn
            | C::NewFolderIn
            | C::Paste
            | C::SearchInFolder
            | C::OpenInSplit
            | C::ImportSettings
            | C::OpenFileLocation
            | C::GoToLinkTarget
            | C::KeepOnDevice
            | C::FreeUpSpace
            | C::DropCopy
            | C::DropMove
            | C::DropShortcut => {
                let services = self.services.clone();
                App::defer(cx, move |cx| {
                    if in_workspace(action, &services, cx).is_none() {
                        failed();
                    }
                });
                return;
            }
            _ => {}
        }
        self.dispatch_menu(action, window, cx);
    }

    fn run_desktop_selection(
        &mut self,
        action: Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Deletion uses the captured paths, including a mix of personal and public items.
        if matches!(action.command, C::Delete | C::DeleteForever) {
            self.delete_dropped(
                action.targets.into_iter().map(|(path, _)| path).collect(),
                action.command == C::Delete,
                window,
                cx,
            );
            return;
        }
        if matches!(action.command, C::MoveToNewFolder | C::Rename) {
            let selected = self.menu_targets();
            if selected.len() != action.targets.len()
                || !selected.iter().all(|t| action.targets.contains(t))
            {
                failed();
                return;
            }
        }
        self.dispatch_menu(action, window, cx);
    }
}

fn failed() {
    crate::platform::spawn_thread("desktop-error", || win::info(&t!("desktop.failed")));
}

fn action_folder(action: &Invocation) -> Option<&Path> {
    if let Some(drop) = &action.pending_drop {
        return drop.dest.as_deref();
    }
    let parent = action.targets.first()?.0.parent()?;
    if !matches!(action.command, C::Delete | C::DeleteForever)
        && action
            .targets
            .iter()
            .any(|(p, _)| p.parent() != Some(parent))
    {
        return None;
    }
    Some(parent)
}

fn in_workspace(action: Invocation, services: &Services, cx: &mut App) -> Option<()> {
    let folder = action_folder(&action)?.to_owned();
    let names: Vec<_> = action
        .targets
        .iter()
        .filter(|(p, _)| p.parent() == Some(folder.as_path()))
        .filter_map(|(p, _)| p.file_name()?.to_str().map(str::to_owned))
        .collect();
    let host = open_request::open_target_in(
        cx,
        services,
        Target::Folder(folder.clone()),
        &names,
        None,
        None,
    )?;
    let view = host
        .update(cx, |ws, _, _| ws.active_view().downgrade())
        .ok()?;
    let mut job = Some(action);
    cx.spawn(async move |cx| {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let result = host.update(cx, |ws, window, cx| {
                let Some(view) = view.upgrade().filter(|v| v == ws.active_view()) else {
                    return true;
                };
                view.update(cx, |tab, cx| {
                    if tab.search.mode
                        || tab.failed.is_some()
                        || !tab.display_path().is_some_and(|p| same_folder(p, &folder))
                    {
                        return true;
                    }
                    if tab.pending.is_some() || !tab.model.as_ref().is_some_and(|m| m.complete) {
                        return false;
                    }
                    if let Some(action) = job.take() {
                        tab.run_desktop_selection(action, window, cx);
                    }
                    true
                })
            });
            if !matches!(result, Ok(false)) {
                return;
            }
            if Instant::now() >= deadline {
                failed();
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
        }
    })
    .detach();
    Some(())
}
