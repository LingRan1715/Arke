// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Home and Settings share the file tab strip and caption geometry.

use super::*;
use gpui::{Bounds, Pixels, ScrollDelta, ScrollEvent, point, px, size};

fn window(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    for dir in [r"C:\alpha", r"C:\beta"] {
        fs.insert_many(dir, 10);
    }
    let (ws, cx) = setup_workspace(cx, fs, r"C:\alpha");
    let view = ws.update(cx, |w, _| w.active_view().clone());
    wait_until(cx, &view, "first folder", loaded(r"C:\alpha"));
    cx.simulate_resize(size(px(1500.), px(820.)));
    cx.run_until_parked();
    (ws, cx)
}

fn drawn(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("expected {name}"))
}

fn wheel(cx: &mut VisualTestContext, at: &'static str, by: f32) {
    let position = drawn(cx, at).center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        ..ScrollEvent::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
#[ignore = "manual comparison of the same simulated settings frames"]
fn limen_scroll_sample(cx: &mut TestAppContext) {
    use std::io::Write as _;
    let (_ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    settings_category(cx, &t!("studio.history"));
    let heading = |cx: &mut VisualTestContext| drawn(cx, "studio-section-History").top();
    let origin = heading(cx);
    let position = drawn(cx, "settings-body").center();
    crate::motion::force_for_test(true);
    let mut samples = Vec::new();
    for round in 0..9 {
        let started = std::time::Instant::now();
        for lines in [6., -6.] {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Lines(point(0., lines)),
                ..ScrollEvent::default()
            });
            cx.run_until_parked();
            for _ in 0..8 {
                cx.executor().advance_clock(crate::motion::FAST / 7);
                cx.update(gpui::Window::simulate_next_frame);
                cx.run_until_parked();
            }
            if lines > 0. {
                assert!(heading(cx) > origin + px(60.));
            }
        }
        if round > 0 {
            samples.push(started.elapsed().as_micros());
        }
        assert!((heading(cx) - origin).abs() <= px(1.));
    }
    crate::motion::force_for_test(false);
    samples.sort_unstable();
    writeln!(std::io::stderr().lock(), "round_trip_us: {samples:?}").unwrap();
}

fn folder(ws: &Entity<Workspace>, cx: &mut VisualTestContext, path: &str) {
    ws.update_in(cx, |w, window, cx| {
        let at = w.tab_views().count();
        w.open_folder_tab(PathBuf::from(path), at, true, window, cx);
    });
    let view = ws.update(cx, |w, _| w.active_view().clone());
    wait_until(cx, &view, path, loaded(path));
    cx.run_until_parked();
}

#[gpui::test]
fn home_and_settings_are_reusable_tabs_and_preserve_folder_selection(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    let view = ws.update(cx, |w, _| w.active_view().clone());
    cx.simulate_keystrokes("end");
    let selected = view
        .read_with(cx, |v, _| selected_name(v))
        .expect("a selection");
    let home = t!("home.title").into_owned();
    let settings = t!("settings.title").into_owned();
    assert_eq!(tab_names(cx), ["alpha"]);
    for _ in 0..2 {
        click_drawn(cx, "open-home");
        assert_eq!(
            tabs_read(cx),
            [("alpha".into(), false), (home.clone(), true)]
        );
    }
    let sheet = drawn(cx, "home-sheet");
    assert!(drawn(cx, "open-home").right() < sheet.left());
    assert!(drawn(cx, "tab-1").bottom() <= drawn(cx, "home-path-row").top());
    let snapshot = ws.update(cx, |w, cx| w.session_snapshot(cx));
    assert!(snapshot.tabs[1].home);
    click_drawn(cx, "strip-new-tab");
    assert!(ws.update(cx, |w, _| w.palette.open.is_some()));
    cx.simulate_keystrokes("escape");
    assert_eq!(ws.update(cx, |w, cx| w.session_snapshot(cx)), snapshot);
    for _ in 0..2 {
        click_drawn(cx, "open-settings");
        assert_eq!(
            tabs_read(cx),
            [
                ("alpha".into(), false),
                (home.clone(), false),
                (settings.clone(), true)
            ]
        );
    }
    let sheet = drawn(cx, "settings-sheet");
    assert!(drawn(cx, "open-settings").right() < sheet.left());
    assert!(drawn(cx, "tab-2").bottom() <= sheet.top());
    let session = ws.update(cx, |w, cx| w.session_snapshot(cx));
    assert_eq!(
        session.tabs[2].page,
        Some(crate::settings::SessionPage::Settings)
    );
    click_drawn(cx, "tab-0");
    assert!(shown_page(cx).is_none());
    assert_eq!(
        view.read_with(cx, |v, _| selected_name(v)),
        Some(selected.clone())
    );
    assert_eq!(tabs_read(cx)[0], ("alpha".into(), true));
    click_drawn(cx, "open-home");
    assert_eq!(shown_page(cx), Some(home));
    click_drawn(cx, "open-settings");
    assert_eq!(shown_page(cx), Some(settings));
    assert_eq!(tab_names(cx).len(), 3);
    middle_click_drawn(cx, "tab-2");
    middle_click_drawn(cx, "tab-1");
    assert_eq!(tabs_read(cx), [("alpha".into(), true)]);
    assert_eq!(view.read_with(cx, |v, _| selected_name(v)), Some(selected));
}

#[gpui::test]
fn home_and_settings_share_caption_bounds_and_leave_room_for_search(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    click_drawn(cx, "open-home");
    click_drawn(cx, "open-settings");
    for width in [1500., 1100., 850., 640.] {
        cx.simulate_resize(size(px(width), px(680.)));
        cx.run_until_parked();
        // The strip scrolls at narrow widths. Select even a tab outside its visible part.
        cx.simulate_keystrokes("ctrl-2");
        cx.run_until_parked();
        assert!(cx.debug_bounds("home-sheet").is_some());
        let buttons = |cx: &mut VisualTestContext| {
            ["win-min", "win-max", "win-close"].map(|id| drawn(cx, id))
        };
        let home = buttons(cx);
        let close = home[2];
        assert!(
            (px(width) - close.right() - close.top()).abs() <= px(1.),
            "{width} {home:?}"
        );
        assert!(close.top() >= px(6.));
        cx.simulate_keystrokes("ctrl-3");
        cx.run_until_parked();
        assert_eq!(buttons(cx), home, "caption must stay put at {width}");
        assert!(
            cx.debug_bounds("settings-sheet").is_some(),
            "tabs at {width}: {:?}",
            tabs_read(cx)
        );
        let search = drawn(cx, "settings-search");
        let first = cx.debug_bounds("settings-return").unwrap_or(home[0]);
        assert!(
            search.right() <= first.left(),
            "{width} {search:?} {first:?}"
        );
    }
}

#[gpui::test]
fn settings_sidebar_shortcut_does_not_collapse_the_folder_view(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    let original = ws.update(cx, |w, _| w.settings_panel_for_test().unwrap());
    for files in [false, true, false] {
        cx.dispatch_action(crate::workspace::ToggleSidebar);
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("sidebar-column").is_some(), files);
        assert_eq!(
            ws.update(cx, |w, _| w.settings_panel_for_test().unwrap()),
            original
        );
    }
    click_drawn(cx, "tab-0");
    assert!(cx.debug_bounds("sidebar-column").is_some());
    assert_eq!(
        tabs_read(cx),
        [
            ("alpha".into(), true),
            (t!("settings.title").into_owned(), false)
        ]
    );
}

#[gpui::test]
fn closing_the_last_settings_tab_returns_to_a_visible_home_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    middle_click_drawn(cx, "tab-0");
    assert!(cx.debug_bounds("settings-dock").is_some());
    assert_eq!(tabs_read(cx), [(t!("settings.title").into_owned(), true)]);
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    let home = t!("home.title").into_owned();
    assert_eq!(tabs_read(cx), [(home.clone(), true)]);
    assert!(drawn(cx, "tab-0").bottom() <= drawn(cx, "home-path-row").top());
    folder(&ws, cx, r"C:\beta");
    click_drawn(cx, "open-home");
    folder(&ws, cx, r"C:\alpha");
    click_drawn(cx, "open-home");
    folder(&ws, cx, r"C:\beta");
    assert_eq!(
        tabs_read(cx),
        [
            (home, false),
            ("beta".into(), true),
            ("alpha".into(), false)
        ]
    );
    assert!(cx.debug_bounds("home-sheet").is_none());
}

#[gpui::test]
fn a_wheel_round_trip_across_a_section_boundary_keeps_the_heading(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    settings_category(cx, &t!("studio.history"));
    let heading = |cx: &mut VisualTestContext| drawn(cx, "studio-section-History").top();
    let start = heading(cx);
    let position = drawn(cx, "settings-body").center();
    crate::motion::force_for_test(true);
    for lines in [6., -6.] {
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Lines(point(0., lines)),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
        for _ in 0..5 {
            cx.executor().advance_clock(crate::motion::FAST / 4);
            cx.update(gpui::Window::simulate_next_frame);
            cx.run_until_parked();
        }
        if lines > 0. {
            assert!(heading(cx) > start + px(60.));
        }
    }
    crate::motion::force_for_test(false);
    let end = heading(cx);
    assert!((start - end).abs() <= px(1.), "{start:?} -> {end:?}");
}

#[gpui::test]
fn settings_wheel_respects_pixel_input_and_the_smooth_scrolling_switch(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    let offset =
        |cx: &mut VisualTestContext| read_settings(&ws, cx, |p, _| p.scroll_for_test().0).unwrap();
    crate::motion::force_for_test(true);
    wheel(cx, "settings-body", -47.);
    assert_eq!(offset(cx), px(-47.));
    cx.update(|_, cx| {
        crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(|st| st.studio.smooth = false, cx);
        });
    });
    cx.run_until_parked();
    let position = drawn(cx, "settings-body").center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0., -3.)),
        ..ScrollEvent::default()
    });
    crate::motion::force_for_test(false);
    assert!(
        offset(cx) < px(-70.),
        "the wheel should respond immediately"
    );
}

#[gpui::test]
fn the_floating_bar_tracks_the_window_and_samples_translucent_frames_once(cx: &mut TestAppContext) {
    use crate::settings::{Material, SettingsStore};

    crate::theme::set_mica_available(true);
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    for material in [
        Material::Solid,
        Material::Mica,
        Material::MicaAlt,
        Material::Acrylic,
        Material::Solid,
    ] {
        cx.update(|_, cx| {
            SettingsStore::global(cx).update(cx, |s, cx| s.update(|st| st.material = material, cx));
        });
        cx.run_until_parked();
        assert_eq!(ws.read_with(cx, |ws, _| ws.frame_material.shown), material);
        let layers = cx.update(|window, _| {
            window
                .painted_quads()
                .into_iter()
                .filter(|q| q.background.is_frosted())
                .collect::<Vec<_>>()
        });
        if material == Material::Solid || crate::platform::sys::material_fallback() {
            assert!(layers.is_empty(), "{material:?} should stay opaque");
        } else {
            assert_eq!(
                layers.len(),
                1,
                "{material:?} must sample the backdrop only once"
            );
            assert_eq!(
                layers[0].background.as_solid(),
                Some(crate::theme::frame().into())
            );
        }
    }
    crate::theme::set_mica_available(false);
}

#[gpui::test]
fn glass_floats_over_the_content_and_each_hub_remembers_its_place(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-settings");
    let dock = drawn(cx, "settings-dock");
    assert!((dock.center().x - px(750.)).abs() <= px(2.), "{dock:?}");
    assert!(drawn(cx, "settings-body").bottom() > dock.bottom());
    let close = drawn(cx, "win-close");
    let inset = px(1500.) - close.right();
    assert!(
        inset >= px(6.) && (inset - close.top()).abs() <= px(1.),
        "{close:?}"
    );
    settings_category(cx, &t!("settings.page_tabs_windows"));
    wheel(cx, "settings-dock", -111.);
    let offset =
        |cx: &mut VisualTestContext| read_settings(&ws, cx, |p, _| p.scroll_for_test().0).unwrap();
    let at = offset(cx);
    assert!(
        at < px(-80.),
        "wheel over the glass should scroll the page: {at:?}"
    );
    click_drawn(cx, "settings-hub-ContextMenu");
    assert!(cx.debug_bounds("order-sample").is_some());
    click_drawn(cx, "settings-hub-About");
    settings_category(cx, &t!("studio.licenses"));
    wheel(cx, "settings-body", -3000.);
    let end = drawn(cx, "settings-last-group");
    assert!(end.bottom() < dock.top() - px(8.), "{end:?} {dock:?}");
    assert_eq!(drawn(cx, "settings-dock"), dock);
    click_drawn(cx, "settings-hub-Appearance");
    assert!(cx.debug_bounds("studio-section-TabsWindows").is_some());
    assert!(
        (offset(cx) - at).abs() < px(2.),
        "restored {:?} expected {at:?}",
        offset(cx)
    );
    click_drawn(cx, "tab-0");
    click_drawn(cx, "open-settings");
    assert!((offset(cx) - at).abs() < px(2.));
    click_drawn(cx, "open-settings");
    assert!((offset(cx) - at).abs() < px(2.));
    click_drawn(cx, "settings-hub-Appearance");
    assert!(cx.debug_bounds("studio-section-Appearance").is_some());
    assert_eq!(offset(cx), px(0.));
    cx.simulate_resize(size(px(765.), px(480.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sidebar-column").is_none());
    assert!(drawn(cx, "settings-body").bottom() > drawn(cx, "settings-dock").bottom());
    click_drawn(cx, "settings-hub-About");
    settings_category(cx, &t!("studio.licenses"));
    wheel(cx, "settings-body", -3000.);
    assert!(drawn(cx, "settings-last-group").bottom() < drawn(cx, "settings-dock").top());
}

#[gpui::test]
fn history_revisits_the_home_tab_and_its_neighbours(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-home");
    folder(&ws, cx, r"C:\beta");
    for (key, expected) in [
        ("alt-left", None),
        ("alt-left", Some("alpha")),
        ("alt-right", None),
        ("alt-right", Some("beta")),
    ] {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        if let Some(name) = expected {
            assert_eq!(shown_page(cx), None, "{key}");
            assert_eq!(
                tabs_read(cx),
                [
                    ("alpha".into(), name == "alpha"),
                    (t!("home.title").into_owned(), false),
                    ("beta".into(), name == "beta")
                ]
            );
        } else {
            assert!(cx.debug_bounds("home-sheet").is_some(), "{key}");
            assert_eq!(tabs_read(cx)[1], (t!("home.title").into_owned(), true));
        }
    }
}

#[gpui::test]
fn toolbar_history_keeps_the_home_route_after_a_bad_address(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    click_drawn(cx, "open-home");
    cx.simulate_keystrokes("ctrl-l");
    cx.simulate_input(r"C:\missing\deep");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let failed = ws.update(cx, |w, _| w.active_view().clone());
    wait_until(cx, &failed, "missing folder", |v| {
        v.error.is_some() || v.failed.is_some()
    });
    cx.run_until_parked();
    // A failed navigation from a Home tab leaves the error on Home.
    assert_eq!(shown_page(cx), Some(t!("home.title").into_owned()));
    assert!(cx.debug_bounds("home-sheet").is_some());
    click_drawn(cx, "back");
    assert_eq!(tabs_read(cx)[0], ("alpha".into(), true));
    click_drawn(cx, "forward");
    assert!(cx.debug_bounds("home-sheet").is_some());
    assert_eq!(ws.update(cx, |w, _| w.active_view().clone()), failed);
    assert!(!failed.update(cx, |v, _| v.nav_state().1));
    folder(&ws, cx, r"C:\beta");
    let view = ws.update(cx, |w, _| w.active_view().clone());
    assert!(view.update(cx, |v, _| selected_names(v)).is_empty());
    assert!(!view.update(cx, |v, _| v.nav_state().1));
}
