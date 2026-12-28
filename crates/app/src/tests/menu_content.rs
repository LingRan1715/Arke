// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for what the context menu holds: Windows' rows Arke has its own of (#702, #735),
//! "New" from the file types Windows registers (#735), packaged apps' commands the classic menu
//! leaves out (#809), blocked ones (#731), the access keys of "New" (M-1), Shift+F10 (M-3) and
//! Delete with the menu open.

use super::*;
use crate::explorer::MenuEntryForTest as E;
use crate::shell::{MenuHandler, NewFill, NewType, NewTypes, ShellMenuEntry};

const TERMINAL: &str = "{9F156763-7844-4DC4-B2B1-901F640F5155}";
const SCANNER: &str = "{325C7BE3-E00C-4943-ADC1-2387FD06E08E}";
const COPILOT: &str = "{CB3B0003-8088-4EDE-8769-8B354AB2FF8C}";
const EVERY_FILE: &str = "{11111111-2222-3333-4444-555555555555}";
/// For every file too, but not in the classic menu.
const LEFT_OUT: &str = "{11111111-2222-3333-4444-66666666666A}";
/// A packaged submenu of the commands its program also adds as rows (Bandizip's, #941).
const REPEATS: &str = "{11111111-2222-3333-4444-77777777777B}";
/// A packaged submenu with more than those rows.
const MORE: &str = "{11111111-2222-3333-4444-88888888888C}";

fn shell_item(id: u32, label: &str, verb: Option<&str>) -> ShellMenuEntry {
    ShellMenuEntry::Item {
        access: None,
        id,
        verb: verb.map(Into::into),
        label: label.into(),
        enabled: true,
        checked: false,
        default: false,
        icon: None,
    }
}

fn shell_submenu(label: &str, children: Vec<ShellMenuEntry>) -> ShellMenuEntry {
    ShellMenuEntry::Submenu {
        access: None,
        label: label.into(),
        enabled: true,
        icon: None,
        children,
        lazy: None,
    }
}

/// The rows under "More options" of the open menu.
#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "the menu type is private to the explorer module"
)]
fn more_options(view: &Entity<Explorer>, cx: &mut VisualTestContext) -> Vec<String> {
    view.update(cx, |v, _| {
        v.context_menu
            .open
            .as_ref()
            .map_or_else(Vec::new, |m| m.more_options_labels())
    })
}

/// Waits for the whole Windows menu to be under "More options".
fn wait_whole(view: &Entity<Explorer>, cx: &mut VisualTestContext) {
    wait_until(cx, view, "more options read", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.shell_state().1.is_some())
    });
}

/// The rows of the open menu's "New".
fn new_labels(v: &Explorer) -> Vec<String> {
    let Some(menu) = v.context_menu.open.as_ref() else {
        return Vec::new();
    };
    menu.entries
        .iter()
        .find_map(|e| match e {
            E::Submenu {
                key: Some("new"),
                children,
                ..
            } => Some(
                children
                    .iter()
                    .map(|c| match c {
                        E::Item(i) => i.label.to_string(),
                        E::Submenu { label, .. } => format!("{label} ›"),
                        E::Actions(_) => "[…]".to_owned(),
                        E::Separator => "—".to_owned(),
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

fn count(rows: &[String], label: &str) -> usize {
    rows.iter().filter(|r| *r == label).count()
}

#[cfg(windows)]
fn desktop_background(
    cx: &mut TestAppContext,
    shell: Arc<FakeShell>,
    expanded: bool,
) -> (Entity<Explorer>, &mut VisualTestContext) {
    desktop_targets(cx, shell, expanded, vec![])
}

#[cfg(windows)]
fn desktop_targets(
    cx: &mut TestAppContext,
    shell: Arc<dyn crate::shell::Shell>,
    expanded: bool,
    targets: Vec<(PathBuf, bool)>,
) -> (Entity<Explorer>, &mut VisualTestContext) {
    arke_core::fs::mark_ui_thread();
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::text_input::bind_keys(cx);
        crate::explorer::bind_keys(cx);
        crate::workspace::bind_keys(cx);
    });
    let services = Services {
        fs: FakeFs::new(),
        shell,
        remotes: crate::remote_shell::test_remotes(),
    };
    let root = PathBuf::from(r"D:\Redirected\用户 桌面");
    let (view, cx) =
        cx.add_window_view(move |window, cx| Explorer::new_desktop(services, root, window, cx));
    cx.update(|window, cx| {
        if expanded {
            crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
                s.update(|st| st.expand_more_options = true, cx);
            });
        }
        view.update(cx, |v, cx| {
            v.desktop_menu(
                (320, 200),
                crate::platform::desktop::Selection {
                    targets,
                    virtual_items: false,
                    size: 48,
                },
                window,
                cx,
            );
        });
    });
    (view, cx)
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_zip_matches_tab_and_honors_hidden_rows(cx: &mut TestAppContext) {
    let root = r"D:\Redirected\用户 桌面";
    let path = PathBuf::from(root).join("精选笔记1.zip");
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("精选笔记1.zip", 1)]);
    let (view, tab) = setup(cx, fs, Arc::default(), root);
    wait_until(tab, &view, "load archive", loaded(root));
    right_click(&view, tab, Some(0));
    let expected = menu_labels(&view, tab).unwrap();
    tab.simulate_keystrokes("escape");
    let (view, cx) = desktop_targets(
        cx,
        Arc::new(FakeShell::default()),
        false,
        vec![(path.clone(), false)],
    );
    assert_eq!(menu_labels(&view, cx).unwrap(), expected);
    let commands = view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().commands());
    for command in [
        MenuCommand::ExtractToFolder,
        MenuCommand::ExtractHere,
        MenuCommand::Compress,
        MenuCommand::MoveToNewFolder,
        MenuCommand::AddToShelf,
        MenuCommand::TogglePin,
    ] {
        assert!(commands.contains(&command), "{commands:?}");
    }
    cx.update(|window, cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(
                |st| st.menu_hidden = vec!["extract".into(), "shelf".into()],
                cx,
            );
        });
        view.update(cx, |v, cx| {
            v.desktop_menu(
                (320, 200),
                crate::platform::desktop::Selection {
                    targets: vec![(path, false)],
                    virtual_items: false,
                    size: 48,
                },
                window,
                cx,
            );
        });
    });
    let commands = view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().commands());
    assert!(!commands.contains(&MenuCommand::ExtractHere));
    assert!(commands.contains(&MenuCommand::Compress));
    assert!(!commands.contains(&MenuCommand::AddToShelf));
    assert!(commands.contains(&MenuCommand::MoveToNewFolder));
}

#[cfg(windows)]
#[gpui::test]
fn desktop_folder_search_and_paste_have_separate_positions(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    *shell.clipboard.lock() = Some((
        ClipboardFiles {
            paths: vec![r"C:\example.txt".into()],
            cut: false,
        },
        1,
    ));
    let targets = vec![(PathBuf::from(r"C:\Users\Public\Desktop\工作"), true)];
    let (view, cx) = desktop_targets(cx, shell, false, targets.clone());
    let commands = view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().commands());
    assert!(commands.contains(&MenuCommand::SearchInFolder));
    assert!(commands.contains(&MenuCommand::PasteInto));
    for hidden in ["paste", "search_folder", "paste_into"] {
        cx.update(|window, cx| {
            crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
                s.update(
                    |st| {
                        st.menu_hidden = vec![hidden.into()];
                        let mut layout = vec!["paste_into".to_owned(), "-".into()];
                        layout.extend(
                            crate::menu_layout::DEFAULT
                                .iter()
                                .copied()
                                .filter(|key| *key != "paste_into")
                                .map(str::to_owned),
                        );
                        st.menu_layout = layout;
                    },
                    cx,
                );
            });
            view.update(cx, |v, cx| {
                v.desktop_menu(
                    (320, 200),
                    crate::platform::desktop::Selection {
                        targets: targets.clone(),
                        virtual_items: false,
                        size: 48,
                    },
                    window,
                    cx,
                );
            });
        });
        let commands = view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().commands());
        assert_eq!(
            commands.contains(&MenuCommand::SearchInFolder),
            hidden != "search_folder"
        );
        assert_eq!(
            commands.contains(&MenuCommand::PasteInto),
            hidden != "paste_into"
        );
        if hidden != "paste_into" {
            assert_eq!(menu_labels(&view, cx).unwrap()[0], t!("menu.paste"));
        }
    }
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_folder_supports_new_tab_and_subfolder(cx: &mut TestAppContext) {
    let (view, cx) = desktop_targets(
        cx,
        Arc::new(FakeShell::default()),
        false,
        vec![(r"C:\Users\Public\Desktop\工作".into(), true)],
    );
    let commands = view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().commands());
    assert!(commands.contains(&MenuCommand::OpenInNewTab));
    assert!(commands.contains(&MenuCommand::Desktop(crate::desktop::Action::Terminal)));
    assert!(
        view.update(cx, |v, _| new_labels(v))
            .contains(&t!("menu.new_folder_in").into_owned())
    );
    assert!(!commands.contains(&MenuCommand::ExtractHere));
    assert!(commands.contains(&MenuCommand::Compress));
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_multi_selection_copies_actual_public_and_user_paths(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    let paths = [
        PathBuf::from(r"D:\Desktop\a.zip"),
        PathBuf::from(r"C:\Users\Public\Desktop\b.zip"),
    ];
    let targets = paths.iter().cloned().map(|p| (p, false)).collect();
    let (view, cx) = desktop_targets(cx, Arc::<FakeShell>::clone(&shell), false, targets);
    view.update(cx, |v,_| {
        let menu = v.context_menu.open.as_ref().unwrap();
        assert!(menu.entries.iter().any(|e| matches!(e, E::Item(i) if i.command == MenuCommand::Compress && !i.enabled)));
        assert!(menu.entries.iter().any(|e| matches!(e, E::Actions(items) if items.iter().any(|i| i.command == MenuCommand::Delete))));
    });
    cx.simulate_keystrokes("ctrl-c");
    wait_shell("copy both desktop files", || {
        shell.clipboard.lock().is_some()
    });
    assert_eq!(shell.clipboard.lock().as_ref().unwrap().0.paths, paths);
}

#[cfg(windows)]
fn real_tab_rows(cx: &mut TestAppContext, path: &std::path::Path) -> Vec<String> {
    let root = path.parent().unwrap().to_str().unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(
        root,
        vec![file(path.file_name().unwrap().to_str().unwrap(), 1)],
    );
    let (view, cx) = setup(cx, fs, Arc::default(), root);
    wait_until(cx, &view, "load desktop in tab", loaded(root));
    view.update(cx, |v, _| {
        v.services.shell = Arc::new(crate::platform::SystemShell);
    });
    right_click(&view, cx, Some(0));
    if !crate::shell_host::isolated() {
        super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
        cx.simulate_keystrokes("right");
    }
    wait_whole(&view, cx);
    wait_until(cx, &view, "tab shortcut loaded", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| !m.labels().contains(&t!("menu.loading").into_owned()))
    });
    let rows = menu_labels(&view, cx).unwrap();
    if !crate::shell_host::isolated() {
        cx.simulate_keystrokes("escape");
    }
    cx.simulate_keystrokes("escape");
    assert!(menu_labels(&view, cx).is_none());
    rows
}

#[cfg(windows)]
#[gpui::test]
#[ignore = "requires a desktop link in ARKE_TEST_DESKTOP_SHORTCUT"]
#[expect(
    clippy::print_stderr,
    reason = "optional local inventory for the test operator"
)]
fn desktop_menu_real_shortcut_commands(cx: &mut TestAppContext) {
    let path =
        PathBuf::from(std::env::var_os("ARKE_TEST_DESKTOP_SHORTCUT").expect("test shortcut"));
    let isolated = crate::shell_host::isolated();
    let extension = path.extension().unwrap();
    let link = extension.eq_ignore_ascii_case("lnk");
    assert!(path.is_file() && (link || extension.eq_ignore_ascii_case("url")));
    let tab = real_tab_rows(cx, &path);
    std::thread::spawn(crate::platform::desktop::verify_desktop_menu_list)
        .join()
        .unwrap()
        .expect("the desktop gesture must target Explorer's desktop list");
    let expected = std::env::var("ARKE_TEST_DESKTOP_COMMANDS").unwrap_or_default();
    let (view, cx) = desktop_targets(
        cx,
        Arc::new(crate::platform::SystemShell),
        false,
        vec![(path, false)],
    );
    // The normal isolated host must populate the main menu without opening More.
    if !isolated {
        super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
        cx.simulate_keystrokes("right");
    }
    wait_whole(&view, cx);
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        cx.run_until_parked();
        let rows = menu_labels(&view, cx).unwrap();
        let more = more_options(&view, cx);
        let missing: Vec<_> = expected
            .split('|')
            .filter(|s| !s.is_empty() && count(&rows, s) != 1 && count(&more, s) != 1)
            .collect();
        if missing.is_empty() && !rows.contains(&t!("menu.loading").into_owned()) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Missing or repeated {missing:?} in {rows:?}, more {more:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    if !isolated {
        cx.simulate_keystrokes("escape");
    }
    let items = menu_labels(&view, cx).unwrap();
    let more = more_options(&view, cx);
    eprintln!("desktop shortcut {items:?}\nmore {more:?}");
    assert_eq!(items, tab, "same file should have the same primary menu");
    assert_eq!(
        items.contains(&t!("menu.open_file_location").into_owned()),
        link
    );
    let locale = crate::platform::sys::system_display_locale().unwrap_or("en");
    let rename = t!("menu.rename", locale = locale);
    assert!(!items.iter().chain(&more).any(|label| label == &*rename));
    assert!(view.update(cx, |v, _| {
        v.context_menu
            .open
            .as_ref()
            .unwrap()
            .icon_row_for_test()
            .iter()
            .any(|(label, _)| label == &*t!("menu.rename"))
    }));
    for group in expected.split('|').filter_map(|s| s.strip_suffix(" ›")) {
        let nested = !items.contains(&format!("{group} ›"));
        if nested {
            super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
            cx.simulate_keystrokes("right");
        }
        super::popup_menus::highlight_row(cx, group);
        cx.simulate_keystrokes("right");
        let commands = view.update(cx, |v, _| {
            let menu = v.context_menu.open.as_ref().unwrap();
            assert_eq!(menu.depth(), 1 + usize::from(nested), "{group}");
            menu.labels_at(menu.depth())
        });
        assert!(
            commands.iter().any(|c| c != "—" && !c.is_empty()),
            "{group}"
        );
        eprintln!("desktop group {group} {commands:?}");
        cx.simulate_keystrokes("escape");
        if nested {
            cx.simulate_keystrokes("escape");
        }
    }
    cx.simulate_keystrokes("escape");
    assert!(menu_labels(&view, cx).is_none());
}

#[cfg(windows)]
fn shortcut_shell() -> Arc<FakeShell> {
    let shell = Arc::new(FakeShell::default());
    let mut disabled = shell_item(39, "Disabled", Some("disabled"));
    if let ShellMenuEntry::Item { enabled, .. } = &mut disabled {
        *enabled = false;
    }
    shell.extra_menu.lock().extend([
        shell_item(28, "Open target folder", Some("opencontaining")),
        shell_item(29, "Run as administrator", Some("runas")),
        shell_item(30, "Unpin from Start", Some("UnpinFromStartScreen")),
        shell_item(31, "Add to Favorites", Some("pintohomefile")),
        shell_item(32, "Share", Some("Windows.ModernShare")),
        shell_item(33, "Delete", Some("delete")),
        shell_item(34, "Archive", None),
        shell_submenu("Bandizip", vec![shell_item(35, "Archive", None)]),
        shell_item(36, "Copy as path", Some("copyaspath")),
        shell_item(37, "Blocked", Some(COPILOT)),
        shell_item(38, "Troubleshoot", Some("Troubleshoot")),
        shell_item(40, "Scan link", None),
        disabled,
    ]);
    shell.blocked_extensions.lock().push(COPILOT.into());
    shell.packaged_types.lock().extend([
        (EVERY_FILE.into(), vec!["*".into()]),
        (LEFT_OUT.into(), vec!["*".into()]),
        (COPILOT.into(), vec!["*".into()]),
        (REPEATS.into(), vec!["*".into()]),
    ]);
    shell.extensions.lock().extend([
        (
            MenuHandler::desktop_shortcut(),
            vec![
                shell_item(1, "Unpin from Start", None),
                shell_item(2, "Add to Favorites", None),
                shell_item(3, "Pin to taskbar", None),
                shell_item(4, "Share", None),
                shell_item(5, "Copy as path", None),
                shell_item(6, "Edit in Notepad", None),
                shell_item(7, "Blocked", None),
                shell_item(8, "Disabled", None),
                shell_item(9, "Archive", None),
            ],
        ),
        (
            MenuHandler::command(EVERY_FILE),
            vec![shell_item(10, "Open with Code", Some(EVERY_FILE))],
        ),
        (
            MenuHandler::command(LEFT_OUT),
            vec![shell_submenu(
                "QQ",
                vec![shell_item(11, "Send to contact", None)],
            )],
        ),
        (
            MenuHandler::command(COPILOT),
            vec![shell_item(12, "Blocked", Some(COPILOT))],
        ),
        (
            MenuHandler::command(REPEATS),
            vec![shell_submenu(
                "Security app",
                vec![shell_item(13, "Scan link", None)],
            )],
        ),
    ]);
    shell
}

#[cfg(windows)]
fn desktop_link<'a>(
    cx: &'a mut TestAppContext,
    shell: &Arc<FakeShell>,
    expanded: bool,
) -> (Entity<Explorer>, &'a mut VisualTestContext) {
    let path = PathBuf::from(r"C:\Users\Public\Desktop\QQ 试.LNK");
    let (view, cx) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(shell),
        expanded,
        vec![(path.clone(), false)],
    );
    wait_until(cx, &view, "desktop shortcut sources", |v| {
        v.context_menu.open.as_ref().is_some_and(|m| {
            m.shell_state().1.is_some() && m.parts_read() == 4 && m.shortcut_finished()
        })
    });
    assert_eq!(*shell.system_menus.lock(), [vec![path]]);
    assert!(!shell.extensions_read.lock().iter().any(|e| e == COPILOT));
    (view, cx)
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_regular_icon_keeps_height_when_pinned_rows_arrive(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    shell
        .extra_menu
        .lock()
        .push(shell_item(45, "Scan file", None));
    let (send, file) = flume::bounded(1);
    *shell.menu_gate.lock() = Some(file);
    cx.update(|cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(|st| st.menu_pinned = vec!["Scan file".into()], cx);
        });
    });
    let (view, cx) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(PathBuf::from(r"C:\Desktop\report.txt"), false)],
    );
    let bounds = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.update(cx, |v, _| {
            v.context_menu.open.as_ref()?.popup_for_test(0)?.1
        })
        .expect("visible menu")
    };
    let first = bounds(cx);
    assert!(
        !menu_labels(&view, cx)
            .unwrap()
            .iter()
            .any(|s| s == "Scan file")
    );
    send.send(()).unwrap();
    wait_whole(&view, cx);
    assert!(
        menu_labels(&view, cx)
            .unwrap()
            .iter()
            .any(|s| s == "Scan file")
    );
    assert_eq!(bounds(cx), first);
    cx.simulate_keystrokes("escape");
    assert!(menu_labels(&view, cx).is_none());
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_stays_put_while_sources_arrive(cx: &mut TestAppContext) {
    shortcut_layout(cx, false);
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_keeps_height_with_extra_extensions(cx: &mut TestAppContext) {
    shortcut_layout(cx, true);
}

#[cfg(windows)]
fn shortcut_layout(cx: &mut TestAppContext, extra: bool) {
    let shell = shortcut_shell();
    // This fixture has nine direct commands (as on the first open of a typical link).
    if !extra {
        shell.packaged_types.lock().retain(|(id, _)| id == LEFT_OUT);
    }
    let (send, file) = flume::bounded(1);
    *shell.menu_gate.lock() = Some(file);
    let (view, cx) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(PathBuf::from(r"C:\Desktop\one.lnk"), false)],
    );
    wait_shell_in(cx, "desktop verbs before the file menu", || {
        shell
            .extensions_read
            .lock()
            .contains(&MenuHandler::desktop_shortcut().name)
    });
    assert!(shell.system_menus.lock().is_empty());
    let bounds = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.update(cx, |v, _| {
            v.context_menu.open.as_ref()?.popup_for_test(0)?.1
        })
        .expect("visible shortcut menu")
    };
    let first = bounds(cx);
    let pending = t!("menu.loading").into_owned();
    let rows = menu_labels(&view, cx).unwrap();
    assert!(rows.contains(&pending));
    assert!(!rows.iter().any(|s| s == "Pin to taskbar"));
    super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
    let (more, packaged) = flume::bounded(1);
    *shell.part_gate.lock() = Some(packaged);
    send.send(()).unwrap();
    wait_until(cx, &view, "desktop rows", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.parts_read() == 1)
    });
    assert_eq!(bounds(cx), first, "desktop commands moved the panel");
    for count in 2..=if extra { 4 } else { 2 } {
        more.send(()).unwrap();
        wait_until(cx, &view, "packaged rows", |v| {
            v.context_menu
                .open
                .as_ref()
                .is_some_and(|m| m.parts_read() == count)
        });
        assert_eq!(
            bounds(cx),
            first,
            "extension {count} resized the shortcut menu"
        );
    }
    let ready = more_options(&view, cx);
    if extra {
        assert!(ready.iter().any(|s| s == "Open with Code"));
    }
    assert!(ready.iter().any(|s| s == "Pin to taskbar"));
    assert!(ready.iter().any(|s| s == "QQ ›"));
    assert_eq!(
        bounds(cx),
        first,
        "packaged commands moved the panel: {ready:?}"
    );
    cx.simulate_keystrokes("right");
    assert_eq!(
        view.update(cx, |v, _| v.context_menu.open.as_ref().unwrap().depth()),
        1
    );
    cx.simulate_keystrokes("escape escape");
    assert!(menu_labels(&view, cx).is_none());
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_early_escape_releases_prefetched_desktop(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (send, file) = flume::bounded(1);
    *shell.menu_gate.lock() = Some(file);
    let (view, cx) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(PathBuf::from(r"C:\Desktop\soon-gone.lnk"), false)],
    );
    wait_shell_in(cx, "prefetched desktop", || {
        shell
            .extensions_read
            .lock()
            .contains(&MenuHandler::desktop_shortcut().name)
    });
    cx.simulate_keystrokes("escape");
    assert!(menu_labels(&view, cx).is_none());
    drop(view);
    cx.run_until_parked();
    wait_shell_in(cx, "cancelled desktop lookup", || {
        shell.shell_released.lock().contains(&100)
    });
    send.send(()).unwrap();
    wait_shell_in(cx, "late file menu", || {
        shell.shell_released.lock().contains(&7)
    });
    assert_eq!(&*shell.shell_released.lock(), &[100, 7]);
    assert_eq!(shell.extensions_read.lock().len(), 1);
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_groups_apps_and_releases_every_session(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (view, cx) = desktop_link(cx, &shell, false);
    let rows = menu_labels(&view, cx).unwrap();
    let more = more_options(&view, cx);
    for label in [&*t!("menu.open_file_location"), "Run as administrator"] {
        assert_eq!(count(&rows, label), 1, "{rows:?}");
    }
    assert_eq!(count(&more, "Open target folder"), 0);
    for label in [
        "Edit in Notepad",
        "Open with Code",
        "Unpin from Start",
        "Add to Favorites",
        "Pin to taskbar",
        "Bandizip ›",
        "Security app ›",
        "QQ ›",
    ] {
        assert_eq!(count(&rows, label), 0, "{rows:?}");
        assert_eq!(count(&more, label), 1, "{more:?}");
    }
    for label in ["Blocked", "Copy as path", "Archive"] {
        assert_eq!(count(&more, label), 0, "{more:?}");
    }
    assert_eq!(count(&more, "Troubleshoot"), 1);
    assert_eq!(count(&more, "Disabled"), 1);
    let buttons = view.update(cx, |v, _| {
        v.context_menu.open.as_ref().unwrap().icon_row_for_test()
    });
    assert_eq!(buttons.len(), 5);
    assert_eq!(buttons[3].0, "Share");
    assert_eq!(buttons[4].0, "Delete");
    super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
    cx.simulate_keystrokes("right");
    super::popup_menus::highlight_row(cx, "QQ");
    cx.simulate_keystrokes("right escape escape");
    assert!(menu_labels(&view, cx).is_some());
    cx.simulate_keystrokes("escape");
    wait_shell("desktop shortcut release", || {
        shell.shell_released.lock().len() == 5
    });
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
fn tab_file_menu<'a>(
    cx: &'a mut TestAppContext,
    shell: &Arc<FakeShell>,
    root: &str,
    name: &str,
) -> (Entity<Explorer>, &'a mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file(name, 1)]);
    let (view, cx) = setup(cx, fs, Arc::clone(shell), root);
    wait_until(cx, &view, "load menu target", loaded(root));
    right_click(&view, cx, Some(0));
    wait_whole(&view, cx);
    (view, cx)
}

#[cfg(windows)]
#[gpui::test]
fn shortcut_menu_matches_the_tab_with_custom_order_and_pins(cx: &mut TestAppContext) {
    let root = r"C:\Users\Public\Desktop";
    let name = "QQ 试.LNK";
    let shell = shortcut_shell();
    cx.update(|cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(
                |st| {
                    st.menu_hidden = vec!["shelf".into()];
                    st.menu_layout = crate::menu_layout::DEFAULT
                        .iter()
                        .map(|&s| s.to_owned())
                        .collect();
                    let open = st.menu_layout.iter().position(|s| s == "open").unwrap();
                    st.menu_layout
                        .insert(open, "pin:Run as administrator".into());
                    st.menu_pinned = vec!["Run as administrator".into()];
                },
                cx,
            );
        });
    });
    let (tab, app) = tab_file_menu(cx, &shell, root, name);
    wait_until(app, &tab, "shortcut sources in tab", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.parts_read() == 4 && m.shortcut_finished())
    });
    let rows = menu_labels(&tab, app).unwrap();
    let actions = tab.update(app, |v, _| {
        let menu = v.context_menu.open.as_ref().unwrap();
        assert_eq!(
            menu.shortcut_of(&t!("menu.copy_path")),
            Some("Ctrl+Shift+C")
        );
        menu.icon_row_for_test()
    });
    assert_eq!(count(&rows, "Run as administrator"), 1);
    assert_eq!(
        rows[0], "Run as administrator",
        "custom pin comes before Open"
    );
    assert_eq!(count(&rows, &t!("menu.add_to_shelf")), 0);
    assert_eq!(count(&rows, &t!("menu.reveal_in_explorer")), 1);
    assert_eq!(actions.len(), 5);
    assert_eq!(actions[3].0, "Share");
    assert_eq!(count(&more_options(&tab, app), "Pin to taskbar"), 1);
    app.simulate_keystrokes("escape");
    assert!(menu_labels(&tab, app).is_none());
    assert!(shell.shell_invoked.lock().is_empty());

    let desktop = shortcut_shell();
    let (popup, app) = desktop_link(cx, &desktop, false);
    assert_eq!(menu_labels(&popup, app).unwrap(), rows);
    assert_eq!(
        popup.update(app, |v, _| {
            v.context_menu.open.as_ref().unwrap().icon_row_for_test()
        }),
        actions
    );
    app.simulate_keystrokes("escape");
    assert!(desktop.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_layout_handles_detached_buttons_hidden_apps_and_remapped_keys(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(
                |st| {
                    let mut layout = vec!["rename".to_owned(), "-".to_owned()];
                    layout.extend(
                        crate::menu_layout::DEFAULT
                            .iter()
                            .copied()
                            .filter(|key| !key.starts_with("icon:"))
                            .map(str::to_owned),
                    );
                    layout.extend(["cut", "copy", "delete"].map(str::to_owned));
                    st.menu_layout = layout;
                    st.menu_hidden = vec![crate::menu_layout::hidden_item("Run as administrator")];
                    st.shortcuts
                        .insert("copy_as_path".into(), vec!["ctrl-shift-p".into()]);
                },
                cx,
            );
        });
    });
    let shell = shortcut_shell();
    let (tab, app) = tab_file_menu(cx, &shell, r"C:\Users\Public\Desktop", "QQ 试.LNK");
    let rows = menu_labels(&tab, app).unwrap();
    assert_eq!(rows[0], t!("menu.rename"));
    assert_eq!(count(&rows, "Run as administrator"), 0);
    assert_eq!(count(&rows, "Share"), 1);
    app.simulate_keystrokes("escape");
    let desktop = shortcut_shell();
    let (view, app) = desktop_link(cx, &desktop, false);
    assert_eq!(menu_labels(&view, app).unwrap(), rows);
    view.update(app, |v, _| {
        let menu = v.context_menu.open.as_ref().unwrap();
        assert_eq!(
            menu.shortcut_of(&t!("menu.copy_path")),
            Some("Ctrl+Shift+P")
        );
        assert!(matches!(menu.entries[1], E::Separator));
    });
    app.simulate_keystrokes("ctrl-shift-c");
    assert!(desktop.clipboard_text.lock().is_none());
    app.simulate_keystrokes("ctrl-shift-p");
    wait_shell_in(app, "custom copy path", || {
        desktop.clipboard_text.lock().is_some()
    });
    assert!(
        desktop
            .clipboard_text
            .lock()
            .as_deref()
            .unwrap()
            .contains("QQ 试.LNK")
    );
}

#[cfg(windows)]
#[gpui::test]
fn desktop_background_respects_the_shared_hidden_and_ordered_groups(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(
                |st| {
                    st.menu_hidden = vec!["view".into(), "terminal".into(), "paste_into".into()];
                    let mut layout = vec!["copy_path".to_owned(), "-".into()];
                    layout.extend(
                        crate::menu_layout::DEFAULT
                            .iter()
                            .copied()
                            .filter(|key| *key != "copy_path")
                            .map(str::to_owned),
                    );
                    st.menu_layout = layout;
                },
                cx,
            );
        });
    });
    let (view, app) = desktop_background(cx, Arc::default(), false);
    let rows = menu_labels(&view, app).unwrap();
    assert!(rows.contains(&t!("menu.paste").into_owned()));
    assert_eq!(rows[0], t!("menu.copy_path"));
    for key in [
        "menu.view",
        "settings.sort_by",
        "menu.refresh",
        "menu.open_terminal",
    ] {
        assert!(
            !rows.iter().any(|row| row.starts_with(&*t!(key))),
            "{rows:?}"
        );
    }
    app.simulate_keystrokes("escape");
}

#[cfg(windows)]
#[gpui::test]
fn tab_shortcut_runs_only_the_supplied_admin_command(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (view, cx) = tab_file_menu(cx, &shell, r"C:\home\Desktop", "ASUS DriverHub.lnk");
    assert_eq!(
        count(&menu_labels(&view, cx).unwrap(), "Run as administrator"),
        1
    );
    super::popup_menus::highlight_row(cx, "Run as administrator");
    cx.simulate_keystrokes("enter");
    wait_shell("runas", || !shell.shell_invoked.lock().is_empty());
    assert_eq!(*shell.shell_invoked.lock(), [(7, 29)]);
    assert!(menu_labels(&view, cx).is_none());
}

#[cfg(windows)]
#[gpui::test]
fn tab_shortcut_does_not_enable_disabled_or_missing_actions(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    let mut admin = shell_item(23, "Unavailable", Some("RunAs"));
    if let ShellMenuEntry::Item { enabled, .. } = &mut admin {
        *enabled = false;
    }
    shell.extra_menu.lock().push(admin);
    let (view, cx) = tab_file_menu(cx, &shell, r"C:\Programs", "Tool.lnk");
    view.update(cx, |v, _| {
        let menu = v.context_menu.open.as_ref().unwrap();
        assert!(menu.entries.iter().any(|e| {
            matches!(e, E::Item(i) if i.label.as_ref() == "Unavailable" && !i.enabled)
        }));
        assert_eq!(menu.icon_row_for_test().len(), 4);
    });
    cx.simulate_keystrokes("escape");
    shell.extra_menu.lock().clear();
    right_click(&view, cx, Some(0));
    wait_whole(&view, cx);
    let rows = menu_labels(&view, cx).unwrap();
    assert_eq!(count(&rows, "Unavailable"), 0);
    assert_eq!(count(&rows, "Run as administrator"), 0);
    cx.simulate_keystrokes("escape");
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn url_menu_stays_a_regular_file_on_desktop_and_in_tab(cx: &mut TestAppContext) {
    let root = r"C:\home\Desktop";
    let shell = Arc::new(FakeShell::default());
    let (view, app) = tab_file_menu(cx, &shell, root, "Blender.url");
    let expected = menu_labels(&view, app).unwrap();
    assert_eq!(count(&expected, &t!("menu.open_file_location")), 0);
    assert_eq!(count(&expected, "Run as administrator"), 0);
    app.simulate_keystrokes("ctrl-shift-c");
    wait_shell_in(app, "copied url path", || {
        shell.clipboard_text.lock().is_some()
    });
    assert_eq!(
        shell.clipboard_text.lock().as_deref(),
        Some(r#""C:\home\Desktop\Blender.url""#)
    );
    let (popup, app) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(PathBuf::from(root).join("Blender.url"), false)],
    );
    wait_whole(&popup, app);
    assert_eq!(menu_labels(&popup, app).unwrap(), expected);
    assert!(
        !shell
            .extensions_read
            .lock()
            .contains(&MenuHandler::desktop_shortcut().name)
    );
    app.simulate_keystrokes("escape");
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_copies_the_link_path_with_shift(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (view, cx) = desktop_link(cx, &shell, false);
    cx.simulate_keystrokes("ctrl-shift-c");
    wait_shell("copy shortcut path", || {
        shell.clipboard_text.lock().is_some()
    });
    assert_eq!(
        shell.clipboard_text.lock().as_deref(),
        Some(r#""C:\Users\Public\Desktop\QQ 试.LNK""#)
    );
    assert!(menu_labels(&view, cx).is_none());
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_submenu_keys_do_not_delete_the_parent_selection(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (view, menu) = desktop_link(cx, &shell, false);
    super::popup_menus::highlight_row(menu, &t!("menu.more_options"));
    menu.simulate_keystrokes("right delete");
    assert_eq!(
        view.update(menu, |v, _| v.context_menu.open.as_ref().unwrap().depth()),
        1
    );
    menu.simulate_keystrokes("escape escape");
    assert!(shell.ops.lock().is_empty());
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_invokes_the_explorer_verb_once(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (_view, cx) = desktop_link(cx, &shell, false);
    super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
    cx.simulate_keystrokes("right");
    super::popup_menus::highlight_row(cx, "Pin to taskbar");
    cx.simulate_keystrokes("enter");
    wait_shell("desktop verb", || !shell.shell_invoked.lock().is_empty());
    assert_eq!(*shell.shell_invoked.lock(), [(100, 3)]);
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_expanded_keeps_subcommand_session(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let (view, cx) = desktop_link(cx, &shell, true);
    let rows = menu_labels(&view, cx).unwrap();
    for label in [
        "Open with Code",
        "QQ ›",
        "Pin to taskbar",
        "Run as administrator",
    ] {
        assert_eq!(count(&rows, label), 1, "{rows:?}");
    }
    assert_eq!(count(&rows, "Share") + count(&rows, "Delete"), 0);
    super::popup_menus::highlight_row(cx, "QQ");
    cx.simulate_keystrokes("right enter");
    wait_shell("desktop packaged submenu", || {
        !shell.shell_invoked.lock().is_empty()
    });
    assert_eq!(*shell.shell_invoked.lock(), [(102, 11)]);
}

#[cfg(windows)]
#[gpui::test]
fn delayed_share_keeps_keyboard_focus_on_delete(cx: &mut TestAppContext) {
    let root = r"C:\home\Desktop";
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("App.lnk", 1)]);
    let shell = shortcut_shell();
    let (send, gate) = flume::bounded(1);
    *shell.menu_gate.lock() = Some(gate);
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), root);
    wait_until(cx, &view, "load shortcut", loaded(root));
    right_click(&view, cx, Some(0));
    screen::connect(cx);
    let top = view.update(cx, |v, _| {
        v.context_menu.open.as_ref().unwrap().icon_row_on_top(0)
    });
    cx.simulate_keystrokes(if top { "home up" } else { "end down" });
    cx.simulate_keystrokes("right right right");
    let delete = screen::Screen::read(cx)
        .focused()
        .unwrap()
        .label()
        .to_owned();
    assert_eq!(delete, "Delete");
    send.send(()).unwrap();
    wait_until(cx, &view, "share available", |v| {
        v.context_menu.open.as_ref().is_some_and(|m| {
            m.icon_row_for_test()
                .iter()
                .any(|(label, _)| label == "Share")
        })
    });
    assert_eq!(screen::Screen::read(cx).focused().unwrap().label(), delete);
    cx.simulate_keystrokes("escape");
    assert!(shell.ops.lock().is_empty());
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_shortcut_shares_the_link_in_a_workspace(cx: &mut TestAppContext) {
    let shell = shortcut_shell();
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\other", vec![]);
    let (_workspace, _) = setup_workspace_with(cx, fs, Arc::clone(&shell), r"C:\other");
    let (view, cx) = desktop_link(cx, &shell, false);
    screen::connect(cx);
    let top = view.update(cx, |v, _| {
        v.context_menu.open.as_ref().unwrap().icon_row_on_top(0)
    });
    cx.simulate_keystrokes(if top { "home up" } else { "end down" });
    assert_eq!(
        screen::Screen::read(cx).focused().unwrap().label(),
        &*t!("menu.cut")
    );
    cx.simulate_keystrokes("right right right");
    assert_eq!(screen::Screen::read(cx).focused().unwrap().label(), "Share");
    cx.simulate_keystrokes("right");
    assert_eq!(
        screen::Screen::read(cx).focused().unwrap().label(),
        "Delete"
    );
    cx.simulate_keystrokes("left enter");
    cx.run_until_parked();
    assert_eq!(
        *shell.shared.lock(),
        [(
            vec![PathBuf::from(r"C:\Users\Public\Desktop\QQ 试.LNK")],
            "QQ 试.LNK".to_owned(),
        )]
    );
    assert!(shell.shell_invoked.lock().is_empty());
    assert!(shell.shell_released.lock().contains(&7));
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_right_drag_is_explicit_and_cancellable(cx: &mut TestAppContext) {
    use MenuCommand as C;
    let shell = Arc::new(FakeShell::default());
    let root = PathBuf::from(r"D:\Redirected\用户 桌面");
    let sources = vec![root.join("a.txt"), root.join("名字.zip")];
    for (dest, cancel) in [(root.clone(), true), (root.join("目标"), false)] {
        let (view, menu) = desktop_background(cx, Arc::<FakeShell>::clone(&shell), false);
        menu.update(|window, cx| {
            view.update(cx, |v, cx| {
                v.desktop_drop_menu((-131, 22), sources.clone(), dest.clone(), window, cx);
            });
        });
        let commands = view.update(menu, |v, _| {
            let drop = v.pending_drop.as_ref().unwrap();
            assert_eq!(drop.sources, sources);
            assert_eq!(drop.dest.as_ref(), Some(&dest));
            v.context_menu.open.as_ref().unwrap().commands()
        });
        assert_eq!(commands.contains(&C::DropMove), dest != root);
        assert!(commands.contains(&C::DropCopy) && commands.contains(&C::DropShortcut));
        assert_eq!(commands.last(), Some(&C::DropCancel));
        if cancel {
            menu.simulate_keystrokes("escape");
        } else {
            run_command(&view, menu, C::DropCancel);
        }
        menu.run_until_parked();
        assert!(view.update(menu, |v, _| v.pending_drop.is_none()
            && v.context_menu.open.is_none()));
        assert!(shell.ops.lock().is_empty() && shell.shortcuts_made.lock().is_empty());
    }
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_drop_transfers_the_original_paths_once(cx: &mut TestAppContext) {
    use MenuCommand as C;
    let shell = Arc::new(FakeShell::default());
    let root = PathBuf::from(r"D:\Redirected\用户 桌面");
    let dest = root.join("目标");
    let fs = FakeFs::new();
    fs.insert_dir(&dest, vec![]);
    let (ws, tab) = setup_workspace_with(
        cx,
        fs,
        Arc::<FakeShell>::clone(&shell),
        dest.to_str().unwrap(),
    );
    let explorer = ws.update(tab, |ws, _| ws.active_view().clone());
    wait_until(
        tab,
        &explorer,
        "drop destination",
        loaded(dest.to_str().unwrap()),
    );
    tab.update(|_, cx| {
        crate::settings::SettingsStore::global(cx)
            .update(cx, |s, cx| s.update(|st| st.single_window = true, cx));
    });
    let sources = vec![root.join("中文 路径.zip"), root.join("file.txt")];
    let (view, menu) = desktop_background(cx, Arc::<FakeShell>::clone(&shell), false);
    menu.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.desktop_drop_menu((77, 98), sources.clone(), dest.clone(), window, cx);
        });
    });
    assert!(shell.ops.lock().is_empty());
    run_command(&view, menu, C::DropCopy);
    wait_shell_in(menu, "drop copy", || !shell.ops.lock().is_empty());
    assert_eq!(
        shell.ops.lock().as_slice(),
        &[FileOp::Copy { sources, dest }]
    );
    assert!(menu_labels(&view, menu).is_none());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_archive_round_trip_survives_popup_close(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let input = root.join("项目 测试.txt");
    let zip = root.join("项目 测试.zip");
    std::fs::write(&input, "desktop archive").unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("项目 测试.txt", 15)]);
    let shell = Arc::new(FakeShell::default());
    let (ws, tab) = setup_workspace_with(
        cx,
        Arc::clone(&fs),
        Arc::<FakeShell>::clone(&shell),
        root.to_str().unwrap(),
    );
    let explorer = ws.update(tab, |ws, _| ws.active_view().clone());
    wait_until(
        tab,
        &explorer,
        "desktop folder",
        loaded(root.to_str().unwrap()),
    );
    tab.update(|_, cx| {
        crate::settings::SettingsStore::global(cx)
            .update(cx, |s, cx| s.update(|st| st.single_window = true, cx));
    });
    let (view, menu) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(input, false)],
    );
    run_command(&view, menu, MenuCommand::Compress);
    wait_until(menu, &explorer, "desktop ZIP", |v| {
        zip.is_file() && v.archives.jobs.is_empty()
    });
    assert!(menu_labels(&view, menu).is_none());
    fs.add_entry(root, file("项目 测试.zip", 100));
    fs.emit_changed(root, &["项目 测试.zip"]);
    wait_until(menu, &explorer, "ZIP in window", |v| {
        view_names(v).iter().any(|name| name == "项目 测试.zip")
    });
    let (view, menu) = desktop_targets(cx, shell, false, vec![(zip, false)]);
    run_command(&view, menu, MenuCommand::ExtractToFolder);
    let extracted = root.join("项目 测试").join("项目 测试.txt");
    wait_until(menu, &explorer, "desktop extract", |v| {
        extracted.is_file() && v.archives.jobs.is_empty()
    });
    assert_eq!(
        std::fs::read_to_string(extracted).unwrap(),
        "desktop archive"
    );
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_delete_recycles_captured_paths_in_the_window(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    let root = r"D:\Redirected\用户 桌面";
    let path = PathBuf::from(root).join("QQ.lnk");
    fs.insert_dir(root, vec![file("QQ.lnk", 1), file("other.txt", 2)]);
    let shell = Arc::new(FakeShell::default());
    let (ws, tab) = setup_workspace_with(cx, fs, Arc::<FakeShell>::clone(&shell), root);
    let explorer = ws.update(tab, |ws, _| ws.active_view().clone());
    wait_until(tab, &explorer, "load desktop", loaded(root));
    tab.update(|_, cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(
                |st| {
                    st.single_window = true;
                    st.confirm_recycle = false;
                },
                cx,
            );
        });
    });
    let (view, cx) = desktop_targets(
        cx,
        Arc::<FakeShell>::clone(&shell),
        false,
        vec![(path.clone(), false)],
    );
    run_command(&view, cx, MenuCommand::Delete);
    wait_shell_in(cx, "file operation", || !shell.ops.lock().is_empty());
    assert!(
        matches!(shell.ops.lock().as_slice(), [FileOp::Delete { paths, recycle: true }] if paths == std::slice::from_ref(&path))
    );
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_another_press_closes_the_previous_submenu_without_a_command(
    cx: &mut TestAppContext,
) {
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), false);
    let owner = cx.update(|window, _| window.window_handle());
    super::popup_menus::highlight_row(cx, &t!("menu.new"));
    cx.simulate_keystrokes("right");
    assert!(menu_labels(&view, cx).is_some());
    cx.update(|window, cx| view.update(cx, |this, cx| this.close_menu(window, cx)));
    cx.run_until_parked();
    assert!(!cx.windows().contains(&owner));
    assert!(cx.cx.update(|cx| crate::popup::open_popups(cx).is_empty()));
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_closed_before_windows_replies_releases_late_sessions(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    let (send, gate) = flume::bounded(2);
    *shell.menu_gate.lock() = Some(gate.clone());
    *shell.part_gate.lock() = Some(gate);
    shell.extensions.lock().push((
        MenuHandler::desktop_background(),
        vec![shell_item(1, "Graphics settings", None)],
    ));
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), false);
    let owner = cx.update(|window, _| window.window_handle());
    super::popup_menus::highlight_row(cx, &t!("menu.new"));
    cx.simulate_keystrokes("right escape escape");
    assert!(menu_labels(&view, cx).is_none());
    let weak = view.downgrade();
    drop(view);
    cx.run_until_parked();
    assert!(!cx.windows().contains(&owner));
    assert!(cx.cx.update(|cx| crate::popup::open_popups(cx).is_empty()));
    assert!(weak.upgrade().is_none());
    send.send(()).unwrap();
    send.send(()).unwrap();
    wait_shell_in(cx, "both sessions released", || {
        shell.shell_released.lock().len() == 2
    });
    let mut sessions = shell.shell_released.lock().clone();
    sessions.sort_unstable();
    assert_eq!(sessions, [7, 100]);
    assert!(shell.shell_invoked.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_new_uses_the_original_shell_command(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    shell.extra_menu.lock().push(shell_submenu(
        "新建",
        vec![
            shell_item(19, "文件夹", Some("NewFolder")),
            shell_item(20, "快捷方式", Some("NewLink")),
            shell_item(26, "PDF 文档", Some(".pdfnewcommand")),
            shell_item(31, "文本文档", Some(".txt")),
            shell_item(34, "ZIP 压缩文件", Some(".zip")),
        ],
    ));
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), false);
    wait_whole(&view, cx);
    assert_eq!(
        *shell.background_menus.lock(),
        [vec![PathBuf::from(r"D:\Redirected\用户 桌面")]]
    );
    assert_eq!(
        view.update(cx, |v, _| new_labels(v)),
        ["文件夹", "快捷方式", "PDF 文档", "文本文档", "ZIP 压缩文件"]
    );
    assert!(!more_options(&view, cx).iter().any(|row| row == "新建 ›"));
    super::popup_menus::highlight_row(cx, &t!("menu.new"));
    cx.simulate_keystrokes("right down down enter");
    wait_shell("desktop template", || {
        !shell.shell_invoked.lock().is_empty()
    });
    assert_eq!(*shell.shell_invoked.lock(), [(7, 26)]);
    assert!(cx.cx.update(|cx| crate::popup::open_popups(cx).is_empty()));
    assert!(shell.filled.lock().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_reads_a_deferred_new_without_duplicating_or_losing_it(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    let label = t!("menu.new").into_owned();
    shell.lazy_submenus.lock().push((
        label.clone(),
        vec![
            shell_item(1, "Folder", Some("NewFolder")),
            shell_item(2, "Shortcut", Some("NewLink")),
            shell_item(3, "Bitmap", Some(".bmp")),
        ],
    ));
    shell.filling_menu.lock().push((0, label.clone()));
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), false);
    wait_whole(&view, cx);
    super::popup_menus::highlight_row(cx, &label);
    cx.simulate_keystrokes("right");
    wait_until(cx, &view, "desktop New filled", |v| {
        new_labels(v).len() == 4
    });
    assert_eq!(*shell.submenus_filled.lock(), [(7, 0)]);
    assert!(!more_options(&view, cx).contains(&format!("{label} ›")));
    assert_eq!(
        view.update(cx, |v, _| new_labels(v)),
        ["Folder", "Shortcut", "Bitmap", &*t!("menu.new_text_file")]
    );
    cx.simulate_keystrokes("home down enter");
    wait_shell("shortcut wizard", || !shell.shell_invoked.lock().is_empty());
    assert_eq!(*shell.shell_invoked.lock(), [(7, 2)]);
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_merges_desktop_and_folder_commands(cx: &mut TestAppContext) {
    let shell = Arc::new(FakeShell::default());
    shell.extra_menu.lock().extend([
        shell_item(12, "Git Bash", Some("git_shell")),
        shell_item(13, "Properties", Some("properties")),
    ]);
    shell.blocked_extensions.lock().push(COPILOT.into());
    shell
        .packaged_types
        .lock()
        .push((SCANNER.into(), vec![r"Directory\Background".into()]));
    shell.extensions.lock().extend([
        (
            MenuHandler::desktop_background(),
            vec![
                shell_item(1, "Graphics settings", None),
                shell_item(2, "Git Bash", Some("git_shell")),
                shell_item(3, "Display settings", Some("Display")),
                shell_item(4, "Personalize", Some("Personalize")),
                shell_item(5, "Terminal", Some(TERMINAL)),
                shell_item(6, "Code", Some(SCANNER)),
                shell_item(7, "Blocked", Some(COPILOT)),
            ],
        ),
        (
            MenuHandler::command(SCANNER),
            vec![shell_item(8, "Code", Some(SCANNER))],
        ),
    ]);
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), false);
    wait_whole(&view, cx);
    wait_until(cx, &view, "both desktop sources", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|menu| menu.parts_read() == 2)
    });
    let rows = more_options(&view, cx);
    for label in ["Git Bash", "Properties", "Graphics settings", "Code"] {
        assert_eq!(count(&rows, label), 1, "{rows:?}");
    }
    for label in ["Display settings", "Personalize", "Terminal", "Blocked"] {
        assert_eq!(count(&rows, label), 0, "{rows:?}");
    }
    super::popup_menus::highlight_row(cx, &t!("menu.more_options"));
    cx.simulate_keystrokes("right");
    super::popup_menus::highlight_row(cx, "Graphics settings");
    cx.simulate_keystrokes("enter");
    wait_shell("desktop-only command", || {
        shell.shell_released.lock().contains(&7)
    });
    assert_eq!(*shell.shell_invoked.lock(), [(100, 1)]);
}

#[cfg(windows)]
#[gpui::test]
fn desktop_menu_new_keeps_focus_when_loading_and_escape_releases_both_sources(
    cx: &mut TestAppContext,
) {
    let shell = Arc::new(FakeShell::default());
    let (send, gate) = flume::bounded(1);
    *shell.part_gate.lock() = Some(gate);
    shell.extensions.lock().push((
        MenuHandler::desktop_background(),
        vec![
            shell_item(1, "Graphics settings", None),
            shell_submenu(
                "Create",
                vec![
                    shell_item(2, "Folder", Some("NewFolder")),
                    shell_item(3, "Shortcut", Some("NewLink")),
                    shell_item(4, "Bitmap", Some(".bmp")),
                    shell_item(5, "Text", Some(".txt")),
                ],
            ),
        ],
    ));
    let (view, cx) = desktop_background(cx, Arc::clone(&shell), true);
    wait_whole(&view, cx);
    super::popup_menus::highlight_row(cx, &t!("menu.new"));
    cx.simulate_keystrokes("right down");
    assert_eq!(
        screen::Screen::read(cx).focused().unwrap().label(),
        &*t!("menu.new_text_file")
    );
    send.send(()).unwrap();
    wait_until(cx, &view, "added types", |v| new_labels(v).len() == 4);
    assert_eq!(screen::Screen::read(cx).focused().unwrap().label(), "Text");
    cx.simulate_keystrokes("escape");
    let main = menu_labels(&view, cx).unwrap();
    assert_eq!(count(&main, "Graphics settings"), 1);
    assert!(!main.contains(&format!("{} ›", t!("menu.more_options"))));
    assert!(!main.contains(&"Create ›".to_string()));
    assert_eq!(
        screen::Screen::read(cx).focused().unwrap().label(),
        &*t!("menu.new")
    );
    cx.simulate_keystrokes("escape");
    assert!(shell.shell_invoked.lock().is_empty());
    let released = shell.shell_released.lock().clone();
    assert!(released.contains(&7) && released.contains(&100));
}

/// #702, #735: under "More options", Windows' Open in Terminal goes from a folder's menu (Arke
/// has its own), also when it comes as a packaged command read on its own (#809), and so does
/// Windows' "New". Windows' "Open with" goes from a file's menu, which has Arke's "Open with"
/// submenu (#821), and stays elsewhere.
#[gpui::test]
fn windows_rows_arke_has_leave_more_options(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\m", vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    *shell.extra_menu.lock() = vec![
        shell_item(30, "Open in Terminal", Some(TERMINAL)),
        shell_submenu(
            "Open with",
            vec![
                shell_item(32, "Photos", None),
                shell_item(33, "Choose another app", Some("openas")),
            ],
        ),
        shell_submenu(
            "Windows New",
            vec![shell_item(50, "Folder", Some("NewFolder"))],
        ),
    ];
    let background = r"Directory\Background".to_owned();
    *shell.packaged_types.lock() = vec![
        (TERMINAL.into(), vec![background.clone()]),
        (SCANNER.into(), vec![background]),
    ];
    shell.extensions.lock().extend([
        (
            MenuHandler::command(TERMINAL),
            vec![shell_item(1, "Open in Terminal", Some(TERMINAL))],
        ),
        (
            MenuHandler::command(SCANNER),
            vec![shell_item(1, "Scan with the scanner", Some(SCANNER))],
        ),
    ]);
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\m");
    wait_until(cx, &view, "load", loaded(r"C:\m"));

    // A folder's empty space: Arke has Open in Terminal and New.
    right_click(&view, cx, None);
    wait_whole(&view, cx);
    wait_until(cx, &view, "both packaged commands", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.parts_read() == 2)
    });
    let rows = more_options(&view, cx);
    assert_eq!(count(&rows, "Scan with the scanner"), 1, "{rows:?}");
    assert_eq!(count(&rows, "Open in Terminal"), 0, "{rows:?}");
    assert_eq!(count(&rows, "Windows New ›"), 0, "{rows:?}");
    assert_eq!(count(&rows, "Open with ›"), 1, "{rows:?}");
    cx.simulate_keystrokes("escape");

    // A file: Arke's "Open with" submenu takes the place of Windows'.
    right_click(&view, cx, Some(0));
    wait_whole(&view, cx);
    let rows = more_options(&view, cx);
    assert_eq!(count(&rows, "Open with ›"), 0, "{rows:?}");
    assert_eq!(count(&rows, "Open in Terminal"), 1, "{rows:?}");
}

/// What the fake registry has for "New": a zip's bytes, Word's template, the text document, and
/// the shortcut's wizard.
fn registered() -> NewTypes {
    let kind = |ext: &str, label: &str, fill: NewFill| NewType {
        ext: ext.into(),
        label: label.into(),
        item_name: None,
        fill,
        rename: true,
        icon: None,
    };
    NewTypes {
        types: vec![
            kind(
                ".zip",
                "Compressed (zipped) Folder",
                NewFill::Data(vec![0x50, 0x4b, 5, 6]),
            ),
            kind(
                ".docx",
                "Microsoft Word Document",
                NewFill::Template(PathBuf::from(r"C:\Windows\ShellNew\w.docx")),
            ),
            kind(".txt", "Text Document", NewFill::Empty),
        ],
        shortcut: Some(NewType {
            ext: ".lnk".into(),
            label: "Shortcut".into(),
            item_name: Some("New Shortcut".into()),
            fill: NewFill::Command("rundll32.exe appwiz.cpl,NewLinkHere %1".into()),
            rename: false,
            icon: None,
        }),
    }
}

/// #735: a folder's "New" lists Folder, Shortcut and the file types Windows registers, read in
/// the background once and kept. A type's file is made by Arke, given its template once it is
/// there, and renamed; the shortcut is given to its wizard and not renamed.
#[gpui::test]
fn new_lists_the_file_types_windows_registers(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    let dir = Path::new(r"C:\n");
    fs.insert_dir(dir, vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    *shell.new_types.lock() = registered();
    apply_to_fake_fs(&fs, &shell);
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\n");
    wait_until(cx, &view, "load", loaded(r"C:\n"));
    wait_watcher(&fs, dir);

    let all = [
        t!("menu.new_sub_folder").into_owned(),
        t!("menu.new_shortcut").into_owned(),
        "—".to_owned(),
        "Compressed (zipped) Folder".to_owned(),
        "Microsoft Word Document".to_owned(),
        "Text Document".to_owned(),
    ];
    // The first menu asks for them and takes them as they come.
    right_click(&view, cx, None);
    wait_until(cx, &view, "the open menu lists them", |v| {
        new_labels(v) == all
    });
    assert_eq!(shell.new_types_read.load(Ordering::Relaxed), 1);

    run_command(&view, cx, MenuCommand::NewOfType(1));
    let word = format!(
        "{}.docx",
        t!("ops.new_file_of_type", kind = "Microsoft Word Document")
    );
    let word = word.as_str();
    wait_until(cx, &view, "the new document is renamed", |v| {
        v.renaming.as_ref().is_some_and(|r| &*r.name == word)
    });
    assert_eq!(
        shell.ops(),
        [FileOp::NewFile {
            parent: dir.to_path_buf(),
            name: word.to_owned(),
        }]
    );
    assert_eq!(
        *shell.filled.lock(),
        [(
            dir.join(word),
            NewFill::Template(PathBuf::from(r"C:\Windows\ShellNew\w.docx"))
        )]
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // The next menu lists them at once, without reading them again.
    right_click(&view, cx, None);
    assert_eq!(view.update(cx, |v, _| new_labels(v)), all);
    run_command(&view, cx, MenuCommand::NewShortcut);
    wait_shell_in(cx, "the shortcut is given to its wizard", || {
        shell.filled.lock().len() == 2
    });
    let shortcut = dir.join("New Shortcut.lnk");
    assert_eq!(
        shell.filled.lock()[1],
        (
            shortcut,
            NewFill::Command("rundll32.exe appwiz.cpl,NewLinkHere %1".into())
        )
    );
    cx.run_until_parked();
    assert!(
        view.update(cx, |v, _| v.renaming.is_none()),
        "the wizard names the shortcut"
    );
    assert_eq!(shell.new_types_read.load(Ordering::Relaxed), 1);
}

/// M-1: in a folder's "New", F makes a folder and S a shortcut, as in File Explorer; W opens
/// "New".
#[gpui::test]
fn new_takes_file_explorers_letters(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    let dir = Path::new(r"C:\k");
    fs.insert_dir(dir, vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    *shell.new_types.lock() = registered();
    apply_to_fake_fs(&fs, &shell);
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\k");
    wait_until(cx, &view, "load", loaded(r"C:\k"));
    wait_watcher(&fs, dir);
    // The types read once, so the menu has Shortcut.
    let shortcut = t!("menu.new_shortcut").into_owned();
    right_click(&view, cx, None);
    wait_until(cx, &view, "the types are read", |v| {
        new_labels(v).contains(&shortcut)
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // From the keyboard, nothing selected: the folder's menu.
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    cx.simulate_keystrokes("w");
    cx.simulate_keystrokes("s");
    wait_shell_in(cx, "a shortcut", || !shell.ops().is_empty());
    assert!(matches!(
        &shell.ops()[0],
        FileOp::NewFile { name, .. } if name == "New Shortcut.lnk"
    ));
    cx.run_until_parked();

    // The new shortcut is selected now: the folder's menu with the mouse, its keys the same.
    right_click(&view, cx, None);
    cx.simulate_keystrokes("w");
    cx.simulate_keystrokes("f");
    wait_shell_in(cx, "a folder", || shell.ops().len() == 2);
    assert!(matches!(&shell.ops()[1], FileOp::NewFolder { .. }));
}

/// M-3: Shift+F10 is the menu's own key, so it reads the plain Windows menu, as File Explorer's
/// does; Shift+Menu, like a right click with Shift held, the extended one.
#[gpui::test]
fn shift_f10_reads_the_plain_windows_menu(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\t", vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\t");
    wait_until(cx, &view, "load", loaded(r"C:\t"));

    // Shift is held for the key, as a user's hand holds it.
    cx.simulate_modifiers_change(gpui::Modifiers::shift());
    cx.simulate_keystrokes("shift-f10");
    wait_shell("plain menu", || shell.menu_extended.lock().len() == 1);
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("shift-menu");
    wait_shell("extended menu", || shell.menu_extended.lock().len() == 2);
    assert_eq!(*shell.menu_extended.lock(), [false, true]);
    assert!(view.update(cx, |v, _| v.context_menu.open.is_some()));
}

/// #845: with the menu open, Delete and Shift+Delete do nothing, as in File Explorer; the
/// menu's own D still deletes.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn delete_does_nothing_while_the_menu_is_open(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\d", vec![file("a.txt", 1), file("b.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\d");
    wait_until(cx, &view, "load", loaded(r"C:\d"));

    right_click(&view, cx, Some(0));
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-delete");
    cx.run_until_parked();
    assert!(shell.ops().is_empty(), "{:?}", shell.ops());
    assert!(view.update(cx, |v, _| v.confirm_title().is_none()));
    assert!(view.update(cx, |v, _| v.context_menu.open.is_some()));

    cx.simulate_keystrokes("d");
    wait_shell_in(cx, "deleted with D", || !shell.ops().is_empty());
    assert_eq!(
        shell.ops(),
        [FileOp::Delete {
            paths: vec![PathBuf::from(r"C:\d\a.txt")],
            recycle: true,
        }]
    );
}

/// #2428: an open menu has the keyboard, as a Windows menu does: no shortcut reaches the list or
/// the window behind it.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn shortcuts_do_nothing_while_the_menu_is_open(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\d", vec![file("a.txt", 1), file("b.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    let (view, cx) = setup(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\d");
    wait_until(cx, &view, "load", loaded(r"C:\d"));
    let mode = view.update(cx, |v, _| v.view_mode);

    right_click(&view, cx, Some(0));
    cx.simulate_keystrokes("f2 ctrl-shift-n ctrl-a ctrl-x ctrl-v ctrl-shift-2 f5 backspace");
    cx.run_until_parked();
    view.update(cx, |v, _| {
        assert!(v.renaming.is_none(), "no name box");
        assert_eq!(selected_names(v), ["a.txt"]);
        assert_eq!(v.view_mode, mode);
        assert!(v.context_menu.open.is_some(), "the menu stays");
    });
    assert!(shell.ops().is_empty(), "{:?}", shell.ops());

    // Closed, the list has its keys back.
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("f2");
    assert!(view.update(cx, |v, _| v.renaming.is_some()));
}

/// #809, #731: a packaged app's command the classic menu leaves out (a scanner registered for
/// `.txt`) comes under "More options" once, beside the whole menu, and runs in its own menu; one
/// the classic menu has too (Terminal) isn't doubled; one registered only for every file (`*`)
/// isn't read on its own when the classic menu brings it, so the menu costs no more, and comes
/// once when it doesn't (Bitdefender's); one blocked for File Explorer (Copilot) is neither read
/// nor shown, from either source.
#[gpui::test]
fn packaged_commands_come_once_and_blocked_ones_stay_out(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\p", vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    *shell.extra_menu.lock() = vec![
        shell_item(40, "Open in Terminal", Some(TERMINAL)),
        shell_item(41, "Ask Copilot", Some(COPILOT)),
        shell_item(42, "For every file", Some(EVERY_FILE)),
    ];
    // As the registry may have it: no braces, lower case.
    *shell.blocked_extensions.lock() = vec![COPILOT.trim_matches(['{', '}']).to_lowercase()];
    *shell.packaged_types.lock() = vec![
        (SCANNER.into(), vec![".txt".into()]),
        (TERMINAL.into(), vec![".txt".into(), "Directory".into()]),
        (COPILOT.into(), vec![".txt".into()]),
        (EVERY_FILE.into(), vec!["*".into()]),
        (LEFT_OUT.into(), vec!["*".into(), "Directory".into()]),
    ];
    shell.extensions.lock().extend([
        (
            MenuHandler::command(SCANNER),
            vec![shell_item(1, "Scan with the scanner", Some(SCANNER))],
        ),
        (
            MenuHandler::command(TERMINAL),
            vec![shell_item(1, "Open in Terminal", Some(TERMINAL))],
        ),
        (
            MenuHandler::command(COPILOT),
            vec![shell_item(1, "Ask Copilot", Some(COPILOT))],
        ),
        (
            MenuHandler::command(EVERY_FILE),
            vec![shell_item(1, "For every file", Some(EVERY_FILE))],
        ),
        (
            MenuHandler::command(LEFT_OUT),
            vec![shell_item(1, "Left out", Some(LEFT_OUT))],
        ),
    ]);
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\p");
    wait_until(cx, &view, "load", loaded(r"C:\p"));

    right_click(&view, cx, Some(0));
    wait_whole(&view, cx);
    wait_until(cx, &view, "the scanner's command", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.more_options_command("Scan with the scanner").is_some())
    });
    wait_until(cx, &view, "the command left out", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.more_options_command("Left out").is_some())
    });
    // Terminal's read on its own too, then left out as the whole menu has it.
    wait_shell_in(cx, "terminal read", || {
        shell.extensions_read.lock().contains(&TERMINAL.to_owned())
    });
    let rows = more_options(&view, cx);
    assert_eq!(count(&rows, "Scan with the scanner"), 1, "{rows:?}");
    assert_eq!(count(&rows, "Open in Terminal"), 1, "{rows:?}");
    assert_eq!(count(&rows, "Ask Copilot"), 0, "{rows:?}");
    assert!(!shell.extensions_read.lock().contains(&COPILOT.to_owned()));
    assert!(
        !shell
            .extensions_read
            .lock()
            .contains(&EVERY_FILE.to_owned())
    );
    assert_eq!(count(&rows, "For every file"), 1, "{rows:?}");
    assert_eq!(count(&rows, "Left out"), 1, "{rows:?}");

    let scan = view
        .update(cx, |v, _| {
            v.context_menu
                .open
                .as_ref()
                .and_then(|m| m.more_options_command("Scan with the scanner"))
        })
        .expect("the row");
    run_command(&view, cx, scan);
    wait_shell("ran in its own menu", || {
        !shell.shell_invoked.lock().is_empty()
    });
    assert_eq!(*shell.shell_invoked.lock(), [(100, 1)]);
}

/// #941: Bandizip adds its commands as rows and, as a packaged app, as a submenu of them too.
/// The whole menu's copy of that submenu stays out, but the first menu after Arke starts also
/// reads the packaged command on its own, and that copy came at the bottom, beside the rows it
/// repeats. It stays out too. A packaged submenu with more than the rows still comes.
#[gpui::test]
fn a_packaged_submenu_that_only_repeats_rows_stays_out(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\z", vec![file("a.txt", 1)]);
    let shell = Arc::new(FakeShell::default());
    let rows = || {
        vec![
            shell_item(60, "Extract here", None),
            shell_item(61, "Extract to folder", None),
        ]
    };
    let mut whole = rows();
    whole.push(shell_submenu("Bandizip", rows()));
    *shell.extra_menu.lock() = whole;
    *shell.packaged_types.lock() = vec![
        (REPEATS.into(), vec![".txt".into()]),
        (MORE.into(), vec![".txt".into()]),
    ];
    let mut more = rows();
    more.push(shell_item(62, "Test archive", None));
    shell.extensions.lock().extend([
        (
            MenuHandler::command(REPEATS),
            vec![shell_submenu("Bandizip", rows())],
        ),
        (
            MenuHandler::command(MORE),
            vec![shell_submenu("Other tool", more)],
        ),
    ]);
    let (view, cx) = setup(cx, fs, Arc::clone(&shell), r"C:\z");
    wait_until(cx, &view, "load", loaded(r"C:\z"));

    right_click(&view, cx, Some(0));
    wait_whole(&view, cx);
    wait_until(cx, &view, "both packaged commands read", |v| {
        v.context_menu
            .open
            .as_ref()
            .is_some_and(|m| m.parts_read() >= 2)
    });
    let rows = more_options(&view, cx);
    assert_eq!(count(&rows, "Bandizip ›"), 0, "{rows:?}");
    assert_eq!(count(&rows, "Extract here"), 1, "{rows:?}");
    assert_eq!(count(&rows, "Other tool ›"), 1, "{rows:?}");
}
