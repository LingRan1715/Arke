// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Desktop integration belongs to the resident Arke. Toggling the setting drops the
//! listener, including its mouse hook. No extra application, tray icon or settings store.
use crate::{
    Services,
    explorer::Explorer,
    open_request,
    platform::{desktop as win, spawn_thread},
    settings::{CopyPathStyle, SettingsStore},
    shell::{ClipboardFiles, Shell},
};
use arke_core::shell_routes::Entry;
use arke_core::takeover::Target;
use gpui::{App, AppContext, Entity, Task, WindowOptions};
use std::path::PathBuf;

pub(crate) fn follow(store: &Entity<SettingsStore>, services: &Services, cx: &mut App) {
    let installation = crate::entry_points::installation();
    let mut listener = None;
    let services = services.clone();
    let mut apply = move |store: &Entity<SettingsStore>, cx: &mut App| {
        let state = store.read(cx);
        if !state.loaded {
            return;
        }
        let enabled =
            crate::entry_points::route(&state.settings, installation).handles(Entry::DesktopMenu);
        if enabled && listener.is_none() {
            listener = Some(listen(services.clone(), cx));
        } else if !enabled {
            listener = None;
        }
    };
    apply(store, cx);
    cx.observe(store, move |store, cx| apply(&store, cx))
        .detach();
}

fn listen(services: Services, cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        let Some((_hook, rx)) = cx
            .background_executor()
            .spawn(async move { win::install() })
            .await
        else {
            log::warn!("desktop menu: mouse hook unavailable");
            spawn_thread("desktop-error", || win::info(&t!("desktop.unavailable")));
            return;
        };
        let mut previous: Option<gpui::WindowHandle<Explorer>> = None;
        while let Ok(ticket) = rx.recv_async().await {
            let click = ticket.click;
            if !ticket.current() {
                log::info!("desktop menu: superseded or expired while queued");
                continue;
            }
            // The hook consumes the outside click, so focus loss alone cannot
            // dismiss the last popup while the next selection is being read.
            if let Some(host) = previous.take() {
                let _ = host.update(cx, Explorer::close_menu);
            }
            // Shell selection and redirected folders can be slow. Neither the UI nor
            // the hook thread should wait for COM.
            let (send, receive) = flume::bounded(1);
            let pending = ticket.clone();
            spawn_thread("desktop-selection", move || {
                let request = win::on_sta(|| win::select_at(click, || pending.current()))
                    .unwrap_or_else(|err| {
                        if pending.current() {
                            log::info!("desktop menu: selection failed ({:?})", err.code());
                        }
                        None
                    });
                let _ = send.send(request.zip(win::desktop_path()));
            });
            let result = receive.recv_async().await;
            if !ticket.current() {
                log::info!("desktop menu: selection superseded or expired");
                continue;
            }
            let shown = if let Ok(Some((selection, root))) = result {
                cx.update(|cx| {
                    with_desktop_owner(cx, |cx| {
                        previous = show(&services, root, ticket.clone(), selection, cx);
                        previous.is_some()
                    })
                })
            } else {
                false
            };
            if !shown && click.drag_from.is_none() && ticket.current() {
                // Only a failure before showing Arke's first menu falls back to Windows.
                log::info!("desktop menu: initial menu unavailable, requesting Windows menu");
                win::native(&ticket);
            }
        }
    })
}

/// The desktop's temporary menu owner isn't a Workspace. It may be the first
/// request after unlock, before the user-presence notification arrives.
pub(crate) fn with_desktop_owner(cx: &mut App, open: impl FnOnce(&mut App) -> bool) -> bool {
    crate::resident::leave();
    let shown = open(cx);
    if !shown {
        crate::resident::enter_without_window(cx);
    }
    shown
}

fn show(
    services: &Services,
    root: PathBuf,
    ticket: win::Ticket,
    request: win::Request,
    cx: &mut App,
) -> Option<gpui::WindowHandle<Explorer>> {
    let services = services.clone();
    let host = cx
        .open_window(
            WindowOptions {
                show: false,
                focus: false,
                titlebar: None,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |window, cx| {
                crate::workspace::apply_theme(window, cx);
                cx.new(|cx| Explorer::new_desktop(services, root, window, cx))
            },
        )
        .ok()?;
    let owner = host
        .update(cx, |_, window, _| {
            let owner = crate::shell::window_ref(window);
            if owner.is_none() {
                window.remove_window();
            }
            owner
        })
        .ok()??;
    // Positioning sends synchronous move/resize messages. Let GPUI process them
    // without a live App borrow before the menu starts watching its owner's bounds.
    cx.spawn(async move |cx| {
        let pending = ticket.clone();
        let ready = cx
            .background_executor()
            .spawn(async move { win::show_owner(owner, &pending) })
            .await;
        let _ = host.update(cx, |this, window, cx| {
            let settings = &SettingsStore::global(cx).read(cx).settings;
            if !ready
                || !ticket.current()
                || !crate::entry_points::route(settings, crate::entry_points::installation())
                    .handles(Entry::DesktopMenu)
            {
                log::info!(
                    "desktop menu: owner cancelled (ready={ready}, current={})",
                    ticket.current()
                );
                window.remove_window();
                return;
            }
            let at = ticket.click.at;
            match request {
                win::Request::Menu(sel) => this.desktop_menu(at, sel, window, cx),
                win::Request::Drop { sources, dest } => {
                    this.desktop_drop_menu(at, sources, dest, window, cx);
                }
            }
        });
    })
    .detach();
    Some(host)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Display,
    Personalize,
    Refresh,
    Size(i32),
    Sort(usize),
    Desktop,
    Open,
    Copy,
    Cut,
    Rename,
    Paste,
    NewFolder,
    NewText,
    CopyPath,
    Terminal,
    Properties,
    ChooseApp,
    VirtualOpen,
    VirtualProperties,
}

/// Use the resident app's entry points after closing the transient menu.
/// Only shell and filesystem operations belong on a worker thread.
pub(crate) fn invoke(
    action: Action,
    targets: Vec<(PathBuf, bool)>,
    root: PathBuf,
    services: &Services,
    cx: &mut App,
) {
    use Action as A;
    let handled = match (action, targets.as_slice()) {
        (A::Desktop, _) => open_request::open_target(cx, services, Target::Folder(root), &[], None),
        (A::Open, [(folder, true)]) => {
            open_request::open_target(cx, services, Target::Folder(folder.clone()), &[], None)
        }
        (A::Properties, _) => open_request::show_properties(cx, services, targets),
        _ => {
            let style = SettingsStore::global(cx).read(cx).settings.copy_path_style;
            let shell = std::sync::Arc::clone(&services.shell);
            spawn_thread("desktop-command", move || {
                if !execute(action, &targets, root, style, shell.as_ref()) {
                    win::info(&t!("desktop.failed"));
                }
            });
            true
        }
    };
    if !handled {
        spawn_thread("desktop-error", || win::info(&t!("desktop.failed")));
    }
}

fn execute(
    action: Action,
    targets: &[(PathBuf, bool)],
    dir: PathBuf,
    style: CopyPathStyle,
    shell: &dyn Shell,
) -> bool {
    use Action as A;
    let files = || targets.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    let first = || targets.first().map_or(&dir, |t| &t.0);
    match action {
        A::Open if !targets.is_empty() => {
            let mut ok = true;
            for (path, dir) in targets {
                if !dir {
                    ok &= shell.open(path, None).is_ok();
                }
            }
            ok
        }
        A::Cut | A::Copy if !targets.is_empty() => shell
            .set_clipboard_files(&ClipboardFiles {
                paths: files(),
                cut: action == A::Cut,
            })
            .is_ok(),
        A::CopyPath => {
            let paths = if targets.is_empty() {
                vec![dir]
            } else {
                files()
            };
            let text = paths
                .iter()
                .map(|p| style.format(&p.display().to_string()))
                .collect::<Vec<_>>()
                .join("\r\n");
            shell.set_clipboard_text(&text).is_ok()
        }
        A::Terminal => shell.open_terminal(first()).is_ok(),
        A::ChooseApp if matches!(targets, [(_, false)]) => shell.choose_app(first(), None).is_ok(),
        A::NewFolder | A::NewText => new_entry(&dir, action == A::NewFolder).is_ok(),
        _ => win::on_sta(|| win::desktop_action(action, targets)).is_ok(),
    }
}

fn new_entry(dir: &std::path::Path, folder: bool) -> Result<(), ()> {
    let stem = if folder {
        t!("ops.new_folder_name")
    } else {
        t!("ops.new_text_file_name")
    };
    for n in 1..=1000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let name = if folder {
            format!("{stem}{suffix}")
        } else {
            format!("{stem}{suffix}.txt")
        };
        let path = dir.join(name);
        let result = if folder {
            std::fs::create_dir(&path)
        } else {
            std::fs::File::create_new(&path).map(drop)
        };
        match result {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(()),
        }
    }
    Err(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_menu_new_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let text = t!("ops.new_text_file_name");
        let folder = t!("ops.new_folder_name");
        let first = dir.join(format!("{text}.txt"));
        std::fs::write(&first, b"keep").unwrap();
        new_entry(dir, false).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), b"keep");
        assert_eq!(
            std::fs::metadata(dir.join(format!("{text} (2).txt")))
                .unwrap()
                .len(),
            0
        );
        new_entry(dir, true).unwrap();
        new_entry(dir, true).unwrap();
        assert!(dir.join(folder.as_ref()).is_dir() && dir.join(format!("{folder} (2)")).is_dir());
    }
}
