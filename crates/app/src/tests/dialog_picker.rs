//! Picker windows use the regular workspace, but report paths instead of launching files.
use super::*;
use crate::dialog_picker::Picker;
use crate::platform::dialog_picker::{Dialog, Kind};
use crate::settings::SettingsStore;
use gpui::AppContext as _;

struct Fixture {
    workspace: Entity<Workspace>,
    view: Entity<Explorer>,
    result: flume::Receiver<Vec<PathBuf>>,
    shell: Arc<FakeShell>,
}

fn picker(cx: &mut TestAppContext, kind: Kind) -> (Fixture, &mut VisualTestContext) {
    arke_core::fs::mark_ui_thread();
    rust_i18n::set_locale("en");
    crate::text_input::set_edit_labels(crate::cli::edit_label);
    cx.executor().allow_parking();
    cx.update(|cx| {
        let settings = SettingsStore::global(cx);
        settings.update(cx, |s, cx| {
            s.loaded = true;
            s.update(
                |st| {
                    st.keep_running = true;
                    st.dialog_picker.enabled = true;
                    st.dialog_picker.save = true;
                },
                cx,
            );
        });
        crate::commands::init(&settings, cx);
    });
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\pick", vec![file("a 1.txt", 2), file("b文.txt", 3)]);
    fs.insert_dir(r"C:\folder", vec![dir("child"), file("no.txt", 1)]);
    fs.insert_dir(r"C:\folder\child", Vec::new());
    let shell = Arc::new(FakeShell::default());
    let services = Services {
        fs,
        shell: Arc::<FakeShell>::clone(&shell),
        remotes: crate::remote_shell::test_remotes(),
    };
    let start = if kind == Kind::Files {
        r"C:\pick"
    } else {
        r"C:\folder"
    };
    let (tx, result) = flume::bounded(1);
    let mut selected = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let ws = cx.new(|cx| {
            Workspace::new(
                services,
                PathBuf::from(start),
                false,
                None,
                None,
                Instant::now(),
                window,
                cx,
            )
        });
        selected = Some(ws.clone());
        Picker::new(ws, Dialog::for_ui_test(kind), tx, window, cx)
    });
    let workspace = selected.unwrap();
    let view = workspace.update(cx, |ws, _| ws.active_view().clone());
    cx.simulate_resize(gpui::size(gpui::px(1140.), gpui::px(760.)));
    wait_until(cx, &view, "picker contents", loaded(start));
    view.update(cx, |v, _| assert!(v.picker.is_some()));
    (
        Fixture {
            workspace,
            view,
            result,
            shell,
        },
        cx,
    )
}

#[gpui::test]
fn picker_enter_sends_once_without_launching(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    cx.simulate_keystrokes("home enter");
    cx.run_until_parked();
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\pick\a 1.txt")]
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(f.result.is_empty());
    assert!(f.shell.opened.lock().is_empty());
    assert!(settings(cx).session_windows.is_empty());
}

#[gpui::test]
fn picker_click_selects_and_double_click_returns_a_file(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    click_parity::store_single_click(cx);
    cx.run_until_parked();
    let (bounds, row) = f
        .view
        .update(cx, |v, _| (v.list_bounds_for_test(), v.row_height()));
    let at = gpui::point(bounds.left() + gpui::px(60.), bounds.top() + row * 0.5);
    click_parity::click(cx, at, gpui::Modifiers::none(), 1);
    assert!(f.result.is_empty());
    let path = [PathBuf::from(r"C:\pick\a 1.txt")];
    assert_eq!(f.view.update(cx, |v, _| v.picker_paths(false)), path);
    click_parity::click(cx, at, gpui::Modifiers::none(), 2);
    click_parity::single_click(false, cx);
    assert_eq!(f.result.try_recv().unwrap(), path);
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_context_open_selects_the_requested_file(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    right_click(&f.view, cx, Some(1));
    run_command(&f.view, cx, MenuCommand::Open);
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\pick\b文.txt")]
    );
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_selects_multiple_files_with_the_button(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    cx.simulate_keystrokes("ctrl-a");
    click_drawn_with(cx, "picker-confirm", gpui::Modifiers::none());
    cx.run_until_parked();
    let mut paths = f.result.try_recv().unwrap();
    paths.sort();
    assert_eq!(
        paths,
        [
            PathBuf::from(r"C:\pick\a 1.txt"),
            PathBuf::from(r"C:\pick\b文.txt")
        ]
    );
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_folder_navigation_and_shift_tab_confirm_the_current_folder(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Folder);
    cx.simulate_keystrokes("home enter");
    wait_until(cx, &f.view, "child folder", loaded(r"C:\folder\child"));
    assert!(f.result.is_empty());
    screen::connect(cx);
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    let screen = screen::Screen::read(cx);
    let target = screen.focus_holder().expect("footer focus");
    assert_eq!(target.label(), &*t!("settings.picker_folders"));
    assert_eq!(
        f.view.update(cx, |v, _| v.picker_paths(true)),
        [PathBuf::from(r"C:\folder\child")]
    );
    cx.simulate_keystrokes("enter");
    dialog_keys::release(cx, "enter");
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\folder\child")]
    );
}

#[gpui::test]
fn picker_filter_drops_a_hidden_selection_and_opens_the_visible_result(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    cx.simulate_keystrokes("home ctrl-f");
    cx.simulate_input("b文");
    cx.run_until_parked();
    f.view.update(cx, |v, _| {
        assert_eq!(view_names(v), ["b文.txt"]);
        assert!(v.picker_paths(false).is_empty());
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\pick\b文.txt")]
    );
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_confirms_the_active_tab_without_saving_it(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Folder);
    cx.simulate_keystrokes("home ctrl-enter");
    cx.run_until_parked();
    let active = f.workspace.update(cx, |ws, cx| {
        assert_eq!(tab_paths(ws, cx).len(), 2);
        ws.active_view().clone()
    });
    wait_until(cx, &active, "picker child tab", loaded(r"C:\folder\child"));
    assert!(active.update(cx, |v, _| v.picker.is_some()));
    click_drawn_with(cx, "picker-confirm", gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\folder\child")]
    );
    assert!(settings(cx).session_windows.is_empty());
}

#[gpui::test]
fn picker_uses_the_active_split_pane(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Folder);
    cx.simulate_keystrokes("home");
    cx.dispatch_action(crate::explorer::OpenInSplit);
    cx.run_until_parked();
    let other = f.workspace.update(cx, |ws, _| {
        let panes = ws.pane_views();
        assert_eq!(panes.len(), 2);
        panes[1].clone()
    });
    wait_until(cx, &other, "picker second pane", loaded(r"C:\folder\child"));
    assert!(other.update(cx, |v, _| v.picker.is_some()));
    cx.update(|window, cx| {
        use gpui::Focusable as _;
        window.focus(&other.read(cx).focus_handle(cx), cx);
    });
    cx.run_until_parked();
    assert_eq!(
        f.workspace.update(cx, |ws, _| ws.active_view().clone()),
        other
    );
    click_drawn_with(cx, "picker-confirm", gpui::Modifiers::none());
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\folder\child")]
    );
}

#[gpui::test]
fn picker_preview_takes_the_first_escape(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    cx.simulate_keystrokes("home space");
    cx.run_until_parked();
    assert!(f.view.update(cx, |v, _| v.quick_look.open));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!f.view.update(cx, |v, _| v.quick_look.open));
    assert!(!f.result.is_disconnected());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(f.result.is_disconnected() && f.result.is_empty());
}

#[gpui::test]
fn picker_tab_cycles_to_the_list_and_space_returns_to_windows(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    screen::connect(cx);
    cx.simulate_keystrokes("home shift-tab shift-tab");
    cx.run_until_parked();
    let focus = screen::Screen::read(cx);
    let back = focus.focus_holder().unwrap();
    assert_eq!(back.role(), "Button");
    assert_eq!(back.label(), &*t!("settings.picker_return"));
    cx.simulate_keystrokes("tab tab end");
    cx.run_until_parked();
    assert_eq!(
        f.view.update(cx, |v, _| v.picker_paths(false)),
        [PathBuf::from(r"C:\pick\b文.txt")]
    );
    cx.simulate_keystrokes("shift-tab shift-tab space");
    dialog_keys::release(cx, "space");
    assert!(f.result.is_disconnected() && f.result.is_empty());
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_rejects_mixed_selection_and_can_recover(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Save);
    screen::connect(cx);
    cx.simulate_keystrokes("ctrl-a enter");
    cx.run_until_parked();
    assert!(f.result.is_empty() && !f.result.is_disconnected());
    assert!(f.view.update(cx, |v, _| v.picker_paths(true).is_empty()
        && v.picker_paths(false).is_empty()));
    right_click(&f.view, cx, Some(0));
    run_command(&f.view, cx, MenuCommand::Open);
    assert!(f.result.is_empty());
    assert!(
        screen::Screen::read(cx)
            .find(&t!("settings.picker_invalid"))
            .is_some()
    );
    cx.simulate_keystrokes("home");
    click_drawn_with(cx, "picker-confirm", gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        f.result.try_recv().unwrap(),
        [PathBuf::from(r"C:\folder\child")]
    );
    assert!(f.shell.opened.lock().is_empty());
}

#[gpui::test]
fn picker_escape_never_submits(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Files);
    cx.simulate_keystrokes("home escape");
    cx.run_until_parked();
    assert!(f.result.is_empty());
    assert!(f.result.is_disconnected());
}

#[gpui::test]
fn picker_returns_to_windows_on_disable(cx: &mut TestAppContext) {
    let (f, cx) = picker(cx, Kind::Save);
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(|s| s.dialog_picker.enabled = false, cx);
        });
    });
    cx.run_until_parked();
    assert!(f.result.is_disconnected());
    assert!(f.result.is_empty());
}

#[gpui::test]
fn integration_switches_keep_the_existing_background_contract(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\pick", Vec::new());
    let (_ws, cx) = setup_workspace(cx, fs, r"C:\pick");
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(1600.)));
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| s.update(|s| s.keep_running = false, cx));
    });
    cx.dispatch_action(crate::workspace::OpenSettings);
    settings_category(cx, &t!("settings.page_integration"));
    for id in [
        "dialog-picker",
        "picker-chrome",
        "picker-edge",
        "picker-folders",
        "picker-save",
    ] {
        click_drawn_with(cx, id, gpui::Modifiers::none());
    }
    let s = settings(cx);
    let d = s.dialog_picker;
    assert!(s.keep_running && d.enabled && d.files && !d.folders && d.save);
    assert!(d.chrome && d.edge && d.codex);
    settings_category(cx, &t!("settings.page_general"));
    click_drawn_with(cx, "keep-running", gpui::Modifiers::none());
    let s = settings(cx);
    assert!(!s.keep_running && !s.dialog_picker.enabled);
}

/// Run separately from the headless suite. Only the test and its child own visible windows.
#[test]
#[ignore = "requires an interactive Windows desktop and a GPUI renderer"]
fn native_dialog_picker_window() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("中文 test.txt");
    std::fs::write(&path, "picker").unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(dir.path(), vec![file("中文 test.txt", 6)]);
    let services = Services {
        fs,
        shell: Arc::new(FakeShell::default()),
        remotes: crate::remote_shell::test_remotes(),
    };
    let (request, dialog) = flume::bounded(1);
    let (start, ready) = flume::bounded(1);
    let (record, outcome) = flume::bounded(1);
    let source = std::thread::spawn(move || {
        ready.recv_timeout(Duration::from_secs(15)).unwrap();
        Dialog::test_source(dir.path(), request);
    });
    arke_core::fs::mark_ui_thread();
    rust_i18n::set_locale("zh-CN");
    crate::text_input::set_edit_labels(crate::cli::edit_label);
    gpui_platform::application()
        .with_assets(crate::Assets)
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(move |cx| {
            let store = SettingsStore::init(None, cx);
            store.update(cx, |s, cx| {
                s.loaded = true;
                s.update(
                    |st| {
                        st.keep_running = true;
                        st.dialog_picker.enabled = true;
                    },
                    cx,
                );
            });
            crate::commands::init(&store, cx);
            let (closed, close) = flume::bounded(1);
            cx.spawn(async move |cx| {
                if let Ok(target) = dialog.recv_async().await {
                    crate::dialog_picker::open(&services, target, cx).await;
                }
                let _ = closed.send(());
            })
            .detach();
            cx.spawn(async move |cx| {
                let _ = start.send(());
                let until = Instant::now() + Duration::from_secs(8);
                let mut active_since = None;
                let mut sent = false;
                while close.is_empty() && Instant::now() < until {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                    if !sent {
                        cx.update(|cx| {
                            let Some(handle) = cx
                                .windows()
                                .into_iter()
                                .find(|w| w.downcast::<Picker>().is_some())
                            else {
                                return;
                            };
                            let _ = handle.update(cx, |_, window, cx| {
                                if window.is_window_active()
                                    && active_since.get_or_insert_with(Instant::now).elapsed()
                                        > Duration::from_millis(350)
                                {
                                    for key in ["home", "enter"] {
                                        window.dispatch_keystroke(
                                            gpui::Keystroke::parse(key).unwrap(),
                                            cx,
                                        );
                                    }
                                    sent = true;
                                }
                            });
                        });
                    }
                }
                let _ = record.send((active_since.is_some(), sent, !close.is_empty()));
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    source.join().unwrap();
    assert_eq!(
        outcome.try_recv().unwrap(),
        (true, true, true),
        "activated, keys sent, picker closed"
    );
}
