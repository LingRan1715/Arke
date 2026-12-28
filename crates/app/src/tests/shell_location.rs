// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::*;
use crate::instance::Reply;
use crate::resident_service::location::submit;
use crate::settings::SettingsStore;

fn permit(cx: &mut VisualTestContext, allow: bool) {
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |store, cx| {
            store.update(
                |s| {
                    s.open_folders(true);
                    s.external_location = allow;
                },
                cx,
            );
        });
    });
}

fn ask(cx: &mut VisualTestContext, folder: &str, file: &str, budget: u64) -> bool {
    let root = PathBuf::from(folder);
    let (reply, receipt) = flume::bounded(1);
    cx.update(|_, cx| {
        submit(
            root.clone(),
            &[root.join(file)],
            Instant::now().checked_add(Duration::from_millis(budget)),
            &reply,
            cx,
        );
    });
    matches!(receipt.try_recv(), Ok(Reply::Status(true)))
}

fn start(cx: &mut TestAppContext) -> (Entity<Explorer>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    for dir in [r"C:\one", r"C:\two"] {
        fs.insert_dir(dir, vec![file("a.txt", 1), file("b.txt", 1)]);
    }
    let (workspace, cx) = setup_workspace(cx, fs, r"C:\one");
    let view = workspace.update(cx, |w, _| w.active_view().clone());
    wait_until(cx, &view, "directory", loaded(r"C:\one"));
    (view, cx)
}

#[gpui::test]
fn location_checks_consent_and_the_actual_selection(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    assert!(!ask(cx, r"C:\one", "a.txt", 1000));
    permit(cx, true);
    assert!(!ask(cx, r"C:\one", "a.txt", 0));
    assert!(ask(cx, r"C:\one", "b.txt", 1000));
    cx.run_until_parked();
    assert_eq!(view.update(cx, |view, _| selected_names(view)), ["b.txt"]);
    assert!(ask(cx, r"C:\one", "missing.txt", 1000));
    cx.run_until_parked();
    assert_eq!(view.update(cx, |view, _| selected_names(view)), ["b.txt"]);
    permit(cx, false);
    assert!(!ask(cx, r"C:\one", "a.txt", 1000));
    assert_eq!(view.update(cx, |view, _| selected_names(view)), ["b.txt"]);
}

#[gpui::test]
fn same_name_elsewhere_and_a_late_selection_never_change_the_visible_folder(
    cx: &mut TestAppContext,
) {
    let (view, cx) = start(cx);
    permit(cx, true);
    assert!(ask(cx, r"C:\two", "b.txt", 2000));
    cx.run_until_parked();
    assert!(view.update(cx, |view, _| selected_names(view)).is_empty());
    assert!(view.update(cx, |v, _| loaded(r"C:\one")(v)));
    assert_eq!(cx.update(|_, cx| cx.windows().len()), 1);
    permit(cx, false);
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.navigate(PathBuf::from(r"C:\two"), NavKind::New, cx);
    });
    wait_until(cx, &view, "second", loaded(r"C:\two"));
    permit(cx, true);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    assert!(view.update(cx, |v, _| selected_names(v)).is_empty());
}

#[gpui::test]
fn the_last_request_for_the_same_visit_wins(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    permit(cx, true);
    assert!(ask(cx, r"C:\one", "a.txt", 1000));
    assert!(ask(cx, r"C:\one", "b.txt", 1000));
    cx.run_until_parked();
    assert_eq!(view.update(cx, |v, _| selected_names(v)), ["b.txt"]);
    assert_eq!(cx.update(|_, cx| cx.windows().len()), 1);
}
