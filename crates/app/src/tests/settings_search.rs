// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for the Settings search box (#400, `workspace/settings_panel/search.rs`).

// A few frames: the lit row scrolls into view on the frame after it is first drawn.
use super::kit::refresh as settle;
use super::*;

/// A window on `C:\s`, a little shorter than the Browsing page, with Settings open.
fn settings_window(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\s", vec![file("a.txt", 1)]);
    let (ws, cx) = setup_workspace(cx, fs, r"C:\s");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\s"));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(700.)));
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    (ws, cx)
}

/// The search box as a screen reader finds it: whether it has the focus, and its text.
fn search_box(cx: &mut VisualTestContext) -> (bool, String) {
    screen::connect(cx);
    let screen = screen::Screen::read(cx);
    let name = t!("settings.find_setting");
    let input = screen
        .with_role("TextInput")
        .find(|n| n.label() == name)
        .expect("Settings shows its search box");
    let focused = screen.focused().is_some_and(|f| f.id() == input.id());
    let text = input
        .children()
        .into_iter()
        .find(|n| n.role() == "TextRun")
        .map_or_default(|n| n.value().to_owned());
    (focused, text)
}

fn in_box(cx: &mut VisualTestContext) -> bool {
    search_box(cx).0
}

fn typed(cx: &mut VisualTestContext) -> String {
    search_box(cx).1
}

/// Ctrl+F, then `query` typed into the box.
fn search(cx: &mut VisualTestContext, query: &str) -> Vec<(usize, String)> {
    cx.simulate_keystrokes("ctrl-f");
    cx.run_until_parked();
    assert!(in_box(cx), "Ctrl+F puts the cursor in the search box");
    cx.simulate_input(query);
    settle(cx);
    hits(cx)
}

/// The hits as a screen reader reads the list, in order: each one's page (its index) and title.
/// Each is read as "title, page".
fn hits(cx: &mut VisualTestContext) -> Vec<(usize, String)> {
    screen::connect(cx);
    let screen = screen::Screen::read(cx);
    let pages = page_names();
    let results = t!("a11y.results");
    let Some(list) = screen.nodes().find(|n| {
        n.label() == results && n.descendants().iter().any(|d| d.role() == "ListBoxOption")
    }) else {
        return Vec::new();
    };
    list.descendants()
        .into_iter()
        .filter(|n| n.role() == "ListBoxOption")
        .map(|n| {
            let label = n.label();
            pages
                .iter()
                .enumerate()
                .find_map(|(ix, page)| {
                    let title = label.strip_suffix(page.as_str())?.strip_suffix(", ")?;
                    Some((ix, title.to_owned()))
                })
                .unwrap_or_else(|| panic!("a hit names its page: {label:?}"))
        })
        .collect()
}

fn target(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (usize, Option<String>) {
    read_settings(ws, cx, |p, _| p.search_target_for_test()).expect("Settings is open")
}

/// The pages' locale keys, in order.
pub(super) const PAGES: [&str; 25] = [
    "settings.appearance",
    "settings.group_startup",
    "settings.page_browsing",
    "settings.page_tabs_windows",
    "settings.page_sidebar_home",
    "settings.page_file_ops",
    "settings.search",
    "settings.shortcuts",
    "limen.access",
    "settings.page_integration",
    "studio.animation",
    "studio.history",
    "studio.rules",
    "settings.page_general",
    "settings.context_menu",
    "studio.accessory",
    "studio.transfers",
    "studio.quick",
    "studio.thresholds",
    "studio.version",
    "studio.updates",
    "studio.download",
    "studio.support",
    "studio.maintenance",
    "studio.licenses",
];

pub(super) fn hub_for(page: &str) -> String {
    let index = PAGES
        .iter()
        .position(|key| t!(*key) == page)
        .expect("known settings page");
    match index {
        0..14 => t!("settings.title"),
        14..19 => t!("studio.components"),
        _ => t!("settings.about"),
    }
    .into_owned()
}

/// The names of the pages, in order.
fn page_names() -> Vec<String> {
    PAGES.iter().map(|key| t!(*key).into_owned()).collect()
}

/// The same setting is found by its name in Traditional Chinese and by its English name, so an
/// English "search X in Settings" works in a Chinese UI.
#[gpui::test]
fn chinese_and_english_find_the_same_setting(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\s", vec![file("a.txt", 1)]);
    let (ws, cx) = setup_workspace(cx, fs, r"C:\s");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\s"));
    rust_i18n::set_locale("zh-TW");
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    let shown = t!("settings.show_hidden").into_owned();
    assert_eq!(shown, "顯示隱藏的項目", "the UI is in Traditional Chinese");
    let want = (2, shown.clone());

    // Part of the Chinese name: the words after "show".
    let part: String = shown.chars().skip(2).collect();
    let chinese = search(cx, &part);
    assert!(chinese.contains(&want), "found in Chinese: {chinese:?}");

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(typed(cx), "");
    cx.simulate_input("hidden ITEMS");
    settle(cx);
    let english = hits(cx);
    assert!(english.contains(&want), "found in English: {english:?}");
    assert_eq!(
        english.first(),
        chinese.first(),
        "both put the same setting first"
    );
    rust_i18n::set_locale("en");
}

/// Someone whose pictures don't show on a NAS (#1387, #1317) looks for the setting by what they
/// have: a NAS, a share, a mapped network drive.
#[gpui::test]
fn the_network_thumbnails_setting_is_found_by_nas_and_network_drive(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    let want = (2, t!("settings.network_thumbnails").into_owned());
    for query in ["nas", "network drive", "smb", "share"] {
        let found = search(cx, query);
        assert!(found.contains(&want), "{query:?} finds it: {found:?}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
}

/// Each hub lists its own categories, in order.
#[gpui::test]
fn the_pages_are_listed_in_order(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    screen::connect(cx);
    let tabs = |cx: &mut VisualTestContext, list: &str| {
        screen::Screen::read(cx)
            .with_role("TabList")
            .find(|n| n.label() == list)
            .expect("a named settings list")
            .descendants()
            .into_iter()
            .filter(|n| n.role() == "Tab")
            .map(|n| n.label().to_owned())
            .collect::<Vec<_>>()
    };
    let hubs = [
        "studio.common",
        "settings.title",
        "studio.components",
        "settings.about",
    ]
    .map(|k| t!(k).into_owned());
    press_as(cx, "Tab", &hubs[0]);
    assert_eq!(tabs(cx, &t!("studio.hubs")), hubs);
    assert_eq!(
        tabs(cx, &t!("settings.title")),
        [t!("studio.favorites"), t!("studio.modified")]
    );
    for (hub, sections) in hubs[1..].iter().zip([0..14, 14..19, 19..25]) {
        press_as(cx, "Tab", hub);
        assert_eq!(tabs(cx, &t!("studio.hubs")), hubs);
        assert_eq!(tabs(cx, &t!("settings.title")), page_names()[sections]);
    }
}

/// The names of the start at login and application menu rows, in each system's words (as
/// `settings_panel/startup.rs` picks them).
const AUTOSTART: &str = if cfg!(windows) {
    "settings.autostart"
} else {
    "settings.autostart_linux"
};
const START_MENU: &str = if cfg!(windows) {
    "settings.start_menu"
} else {
    "settings.start_menu_linux"
};

/// The rows that change only what Windows does: other systems don't show them, so their search
/// doesn't find them either.
const WINDOWS_ONLY: &[&str] = &[
    "limen.access",
    "settings.fast_copy",
    "settings.fast_recycle",
    "settings.win_e",
];

/// Every row the pages had before they were rearranged is found by its name, on the page it
/// moved to (each page notes its rows under its own index).
#[gpui::test]
#[expect(
    clippy::too_many_lines,
    reason = "one table with the rows of every page"
)]
fn every_page_is_searched(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    let cases: &[(usize, &[&str])] = &[
        (1, &[AUTOSTART, "settings.keep_running"]),
        (13, &["backup.title", "settings.reset_all"]),
        (15, &["settings.tray"]),
        (
            0,
            &[
                "settings.language",
                "settings.theme",
                "settings.dark_style",
                "settings.accent",
                "settings.tint",
                "settings.background",
                "settings.font",
                "settings.ui_scale",
                "settings.list_density",
                "settings.layout",
            ],
        ),
        (
            2,
            &[
                "settings.show_hidden",
                "settings.hide_dotfiles",
                "settings.show_protected",
                "settings.show_extensions",
                "settings.show_thumbnails",
                "settings.network_thumbnails",
                "settings.folder_sizes",
                "settings.single_click",
                "settings.checkboxes",
                "settings.status_chip",
                "settings.double_click_up",
                "settings.nav_scope",
                "settings.swipe_nav",
                "settings.preview",
                "settings.default_view",
                "settings.sort_by",
                "settings.sort_direction",
                "settings.folders",
                "settings.columns",
                "settings.group_rows",
                "settings.details_tree",
            ],
        ),
        (
            3,
            &[
                "settings.tabs",
                "settings.one_tab_per_folder",
                "settings.new_tab",
                "settings.last_tab",
                "settings.start",
                "settings.single_window",
            ],
        ),
        (
            4,
            &[
                "settings.sidebar_peek",
                "settings.sidebar_follow",
                "settings.recycle_pinned",
                "home.title",
                "home.drives",
                "home.recent",
            ],
        ),
        (
            5,
            &[
                "settings.drag_default",
                "settings.fast_copy",
                "settings.queue_same_drive",
                "settings.verify_copies",
                "settings.fast_recycle",
                "settings.confirm_recycle",
                "settings.warn_extension",
            ],
        ),
        (
            6,
            &[
                "settings.global_search",
                "settings.search_default",
                "settings.skip_build_dirs",
                "settings.service",
                "settings.search_network_auto",
            ],
        ),
        (7, &["settings.shortcuts"]),
        (8, &["limen.access"]),
        (10, &["studio.motion"]),
        (
            11,
            &[
                "settings.size_units",
                "settings.kb_sizes",
                "studio.net_unit",
                "settings.dates",
                "settings.search_history",
            ],
        ),
        (12, &["settings.folder_views"]),
        (14, &["openwith.title"]),
        (9, &["settings.takeover", "settings.win_e", START_MENU]),
        (16, &["settings.external_copy"]),
        (17, &["settings.external_preview"]),
        (
            18,
            &[
                "studio.disk_level",
                "studio.warn_stall",
                "studio.transfer_failures",
            ],
        ),
        (19, &["whats_new.link"]),
        (20, &["whats_new.auto"]),
        (22, &["report.title"]),
        (23, &["settings.settings_file", "onboarding.settings_title"]),
    ];
    cx.simulate_keystrokes("ctrl-f");
    for (page, keys) in cases {
        for key in *keys {
            let title = t!(*key).into_owned();
            cx.simulate_keystrokes("ctrl-a");
            cx.simulate_input(&title);
            settle(cx);
            let found = hits(cx);
            if cfg!(windows) || !WINDOWS_ONLY.contains(key) {
                assert!(
                    found.contains(&(*page, title.clone())),
                    "{title} on page {page}: {found:?}"
                );
            } else {
                assert!(
                    !found.iter().any(|(_, hit)| *hit == title),
                    "{title} is Windows' own: {found:?}"
                );
            }
        }
    }
}

/// The words a row is also found by: "quicklook" finds the program Space hands items to, under
/// Integration.
#[gpui::test]
fn a_row_is_found_by_its_extra_words(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    let found = search(cx, "quicklook");
    assert_eq!(
        found,
        [(17, t!("settings.external_preview").into_owned())],
        "{found:?}"
    );
}

/// Enter goes to the hit: its page shows, the box empties, and the row is lit and scrolled into
/// view.
#[gpui::test]
fn enter_shows_the_page_and_lights_the_setting(cx: &mut TestAppContext) {
    let (ws, cx) = settings_window(cx);
    assert_eq!(target(&ws, cx), (0, None), "Appearance first");
    // The last row of the longest page.
    let title = t!("settings.details_tree").into_owned();
    let found = search(cx, &title.to_lowercase());
    assert_eq!(found.first(), Some(&(2, title.clone())), "{found:?}");
    assert!(cx.debug_bounds("settings-search-results").is_some());
    assert!(cx.debug_bounds("settings-search-target").is_none());

    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(
        target(&ws, cx),
        (2, Some(title)),
        "Browsing, with the row lit"
    );
    assert_eq!(typed(cx), "", "the box empties");
    assert!(cx.debug_bounds("settings-search-results").is_none());
    let lit = cx
        .debug_bounds("settings-search-target")
        .expect("the row is lit");
    let viewport = cx.update(|window, _| window.viewport_size());
    assert!(
        lit.top() >= gpui::px(0.) && lit.bottom() <= viewport.height,
        "the row is scrolled into view: {lit:?} in {viewport:?}"
    );
    let (scrolled, _) = read_settings(&ws, cx, |p, _| p.scroll_for_test()).unwrap();
    assert!(scrolled < gpui::px(0.), "the page scrolled down to it");

    // Another page from the categories: nothing is lit there.
    settings_category(cx, &t!("settings.page_file_ops"));
    settle(cx);
    assert!(cx.debug_bounds("settings-search-target").is_none());
}

/// Up and Down move through the hits; Enter goes to the one picked. Clicking a hit goes there too.
#[gpui::test]
fn arrows_pick_a_hit_and_a_click_goes_there(cx: &mut TestAppContext) {
    let (ws, cx) = settings_window(cx);
    let found = search(cx, "sort");
    assert!(found.len() >= 2, "{found:?}");
    cx.simulate_keystrokes("down down up");
    cx.run_until_parked();
    assert!(in_box(cx), "the arrows leave the cursor in the box");
    cx.simulate_keystrokes("enter");
    settle(cx);
    let (page, title) = found[1].clone();
    let lit = (!page_names().contains(&title)).then_some(title);
    assert_eq!(target(&ws, cx), (page, lit));

    let found = search(cx, &t!(AUTOSTART).to_lowercase());
    assert_eq!(found.first().map(|h| h.0), Some(1), "{found:?}");
    let bounds = cx
        .debug_bounds("settings-search-hit 0")
        .expect("the first hit is drawn");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    settle(cx);
    assert_eq!(target(&ws, cx), (1, Some(t!(AUTOSTART).into_owned())));
}

/// Esc empties the box and the page shows again; Esc in the empty box gives the focus back to the
/// page, and the next Esc closes Settings as before.
#[gpui::test]
fn escape_clears_then_leaves(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    let found = search(cx, "theme");
    assert!(!found.is_empty());
    assert!(cx.debug_bounds("settings-search-results").is_some());

    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(typed(cx), "");
    assert!(cx.debug_bounds("settings-search-results").is_none());
    assert!(in_box(cx), "the cursor stays in the box");
    assert!(shown_page(cx).is_some());

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!in_box(cx));
    assert!(shown_page(cx).is_some(), "Settings stays open");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(shown_page(cx), None);
}

/// Picking a category while searching shows that page (the box empties); nothing matching shows
/// a line saying so.
#[gpui::test]
fn a_category_ends_the_search(cx: &mut TestAppContext) {
    let (ws, cx) = settings_window(cx);
    assert!(search(cx, "zzzz no such setting").is_empty());
    assert!(cx.debug_bounds("settings-search-results").is_some());
    settings_category(cx, &t!("settings.page_browsing"));
    settle(cx);
    assert_eq!(typed(cx), "");
    assert!(cx.debug_bounds("settings-search-results").is_none());
    assert_eq!(target(&ws, cx), (2, None), "the Browsing page is shown");
}

/// What a drag with no key does is found by its name, on the File operations page.
#[gpui::test]
fn the_drag_default_setting_is_found(cx: &mut TestAppContext) {
    let (ws, cx) = settings_window(cx);
    let title = t!("settings.drag_default").into_owned();
    let found = search(cx, &title.to_lowercase());
    assert_eq!(found.first(), Some(&(5, title.clone())), "{found:?}");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(
        target(&ws, cx),
        (5, Some(title)),
        "File operations, with the row lit"
    );
}

#[gpui::test]
fn closed_dropdown_leaves_home_and_end_to_the_search_field(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("is");
    cx.simulate_keystrokes("home");
    cx.simulate_input("d");
    cx.simulate_keystrokes("end");
    cx.simulate_input("k");
    settle(cx);
    assert_eq!(typed(cx), "disk");
    assert!(in_box(cx));
}

#[gpui::test]
fn a_conditional_setting_enters_and_leaves_an_active_query(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    let title = t!("settings.point_to_select").into_owned();
    let target = (2, title.clone());
    assert!(!search(cx, &title).contains(&target));
    for on in [true, false] {
        cx.update(|_, cx| {
            crate::settings::SettingsStore::global(cx).update(cx, |store, cx| {
                store.update(|s| s.single_click = on, cx);
            });
        });
        settle(cx);
        assert_eq!(typed(cx), title);
        assert_eq!(hits(cx).contains(&target), on);
    }
}

#[cfg(windows)]
#[gpui::test]
fn finding_the_eyedropper_opens_the_controls_but_never_samples(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_window(cx);
    assert!(cx.debug_bounds("pick-screen-color").is_none());
    let found = search(cx, "eyedropper");
    assert_eq!(found, [(0, t!("studio.eyedropper").into_owned())]);
    cx.simulate_keystrokes("enter");
    settle(cx);
    let button = cx.debug_bounds("pick-screen-color").unwrap();
    let body = cx.debug_bounds("settings-body").unwrap();
    assert!(
        body.contains(&button.center()),
        "{button:?} outside {body:?}"
    );
    assert!(cx.debug_bounds("picker-overlay").is_none());
}
