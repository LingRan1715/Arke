// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for the welcome page (`workspace/welcome.rs`, `onboarding.rs`): the first run's
//! first tab with the recommended values picked, Get started writing them at once and turning
//! the tab into Home, leaving it changing nothing, each preset setting exactly its settings, the
//! draft previews without changing live settings, folder handling and Quick access pins held until Get started,
//! the keyboard, opening it again from the command palette and Settings, and the What's new
//! entry after an update.

use std::time::{Duration, Instant};

use gpui::Modifiers;

use super::*;
use crate::build_info::Channel;
use crate::onboarding::Source;
use crate::settings::{Density, Material, Settings, SettingsStore, TabLayout, ThemeMode};

fn start(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    start_with(cx, Arc::new(FakeShell::default()))
}

fn start_with(
    cx: &mut TestAppContext,
    shell: Arc<FakeShell>,
) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\o", vec![file("a.txt", 1)]);
    let (ws, cx) = setup_workspace_with(cx, fs, shell, r"C:\o");
    // Room for the whole page with its sections unfolded, so nothing in it scrolls.
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(3000.)));
    cx.run_until_parked();
    (ws, cx)
}

/// The settings file was missing at startup: a first run.
fn first_run(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| {
            s.set_first_run_for_test(true);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A fresh install records its release for future updates, without changing preferences.
fn first_release_run(cx: &mut VisualTestContext) -> Settings {
    let mut expected = chosen(cx);
    let version = "0.3.0";
    cx.update(|_, cx| Workspace::pretend_build_for_test(version, Some(Channel::Stable), cx));
    first_run(cx);
    expected.whats_new_seen = Some(version.into());
    expected
}

fn change(cx: &mut VisualTestContext, f: impl FnOnce(&mut Settings)) {
    cx.update(|_, cx| SettingsStore::global(cx).update(cx, |s, cx| s.update(f, cx)));
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} should be drawn"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

/// Presses and releases `key`: GPUI presses a focused control on the release of Enter.
fn next(cx: &mut VisualTestContext, steps: usize) {
    for _ in 0..steps {
        assert!(
            cx.debug_bounds("welcome-start").is_none(),
            "cannot finish early"
        );
        click(cx, "welcome-next");
    }
}

fn all_steps_from_keyboard(cx: &mut VisualTestContext) {
    let before = chosen(cx);
    for _ in 0..7 {
        press(cx, "enter");
        assert!(shown(cx));
        assert_eq!(chosen(cx), before);
    }
    assert!(cx.debug_bounds("welcome-start").is_some());
    press(cx, "enter");
}

fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    super::dialog_keys::release(cx, key);
}

/// The settings, which hold nothing the window records as it goes (its tabs, place and recent
/// folders are kept apart, `session_state.rs`): only what the page sets.
fn chosen(cx: &mut VisualTestContext) -> Settings {
    settings(cx)
}

/// `before` as Get started leaves it when nothing else was picked: the page is done, and the
/// Start menu shortcut counts as offered.
fn done(mut before: Settings) -> Settings {
    before.onboarding_done = true;
    before.start_menu_offered = true;
    before
}

/// The welcome page is drawn.
fn shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("welcome-page").is_some()
}

/// A tab of the window is the welcome page.
fn welcome_tab(cx: &mut VisualTestContext) -> bool {
    let title = t!("onboarding.welcome");
    tab_names(cx).iter().any(|name| *name == title)
}

/// What a screen reader reads as focused: its role and name.
fn focused(cx: &mut VisualTestContext) -> Option<(String, String)> {
    screen::connect(cx);
    let screen = screen::Screen::read(cx);
    screen
        .focused()
        .map(|n| (n.role().to_owned(), n.label().to_owned()))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with what the screen reports, which may be nothing"
)]
fn button(label: &str) -> Option<(String, String)> {
    Some(("Button".to_owned(), label.to_owned()))
}

fn wait_for(cx: &mut VisualTestContext, what: &str, done: impl Fn(&mut VisualTestContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn limen_is_the_only_product_name_on_the_welcome_and_about_pages() {
    for locale in arke_lang::codes() {
        let name = t!("settings.fork_title", locale = locale);
        assert_eq!(name, "Limen", "{locale}");
        for key in ["onboarding.welcome", "accent.limen"] {
            let label = t!(key, locale = locale);
            assert_eq!(label.matches("Limen").count(), 1, "{key} in {locale}");
        }
    }
}

/// On a first run (and only then) the window's first and only tab is the welcome page, the
/// keyboard on Next. Confirming the last step turns that same tab into
/// Home, with a note on where the page is found again.
#[gpui::test]
fn a_first_run_starts_on_the_welcome_page_and_enter_gets_started(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    assert!(!shown(cx), "not a first run");
    let before = first_release_run(cx);
    assert!(shown(cx));
    assert_eq!(
        cx.window_title().as_deref(),
        Some(t!("onboarding.welcome").as_ref())
    );
    assert_eq!(
        tab_names(cx),
        vec![t!("onboarding.welcome").into_owned()],
        "one tab"
    );
    let get_started = t!("limen.next");
    assert_eq!(
        focused(cx),
        button(&get_started),
        "the keyboard starts on Next"
    );
    assert_eq!(chosen(cx), before, "nothing changes by opening it");

    all_steps_from_keyboard(cx);
    assert!(!shown(cx));
    assert_eq!(tabs_read(cx), [(t!("home.title").into_owned(), true)]);
    assert_eq!(shown_page(cx), Some(t!("home.title").into_owned()));
    // No preset is picked: Arke's settings stay as they are.
    assert_eq!(chosen(cx), done(before), "nothing but the page being done");
    assert!(
        cx.debug_bounds("welcome-tip").is_some(),
        "where to find it again"
    );
    click(cx, "welcome-tip-close");
    assert!(cx.debug_bounds("welcome-tip").is_none());
}

/// A first run opened on a folder (`arke <folder>`, another program's request) keeps that
/// folder: the welcome page opens in a tab of its own beside it, and Get started closes that tab
/// instead of turning the folder's into Home.
#[gpui::test]
fn a_first_run_on_a_folder_keeps_the_folder(cx: &mut TestAppContext) {
    let (ws, cx) = start(cx);
    // What `open_explorer_window` does for a window opened on a folder asked for.
    cx.update(|_, cx| ws.update(cx, |ws, _| ws.mark_opened_on_folder()));
    let folder_tab = tab_names(cx);
    assert_eq!(folder_tab.len(), 1);
    first_run(cx);
    assert!(shown(cx), "the welcome page still opens");
    assert_eq!(
        tab_names(cx),
        [
            folder_tab.clone(),
            vec![t!("onboarding.welcome").into_owned()]
        ]
        .concat(),
        "in a tab beside the folder"
    );
    all_steps_from_keyboard(cx);
    assert!(!shown(cx));
    assert_eq!(tab_names(cx), folder_tab, "the folder is still there");
}

/// The recommended values change nothing outside Arke: folders stay with File Explorer, no
/// Start menu shortcut and no start at sign-in unless ticked; Quick access pins are all ticked.
#[gpui::test]
fn the_recommended_values_leave_windows_alone(cx: &mut TestAppContext) {
    let a = PathBuf::from(r"C:\w\a");
    let b = PathBuf::from(r"C:\w\b");
    let shell = Arc::new(FakeShell::default());
    *shell.quick_access.lock() = Some(vec![a.clone(), b.clone()]);
    let (_ws, cx) = start_with(cx, shell);
    // Arranged favorites that already know these pins, so the background sync adds nothing.
    change(cx, |s| {
        s.favorites = Some(Vec::new());
        s.quick_access_seen = Some(vec![a.clone(), b.clone()]);
    });
    first_run(cx);
    next(cx, 4);
    screen::connect(cx);
    let screen = screen::Screen::read(cx);
    let takeover = screen
        .with_role("RadioButton")
        .find(|n| n.label() == t!(crate::onboarding::KEEP_TITLE))
        .expect("the folder handling choices are read");
    assert_eq!(
        takeover.toggled(),
        Some("True"),
        "File Explorer keeps folders"
    );
    next(cx, 3);
    wait_for(cx, "the pins", |cx| {
        cx.debug_bounds("welcome-pin-1").is_some()
    });
    let screen = screen::Screen::read(cx);
    let cells = screen.labels("Button");
    for title in [
        t!("welcome.sum_source"),
        t!("welcome.sum_look"),
        t!("welcome.sum_connect"),
        t!(crate::onboarding::SUM_PINS),
    ] {
        assert!(
            cells.iter().any(|c| c.starts_with(&format!("{title}: "))),
            "{title} in {cells:?}"
        );
    }
    click(cx, "welcome-start");
    let s = settings(cx);
    assert!(!s.open_folders_in_arke && !s.win_e_opens_arke);
    assert!(!s.start_menu && !s.autostart);
    assert_eq!(s.favorites, Some(vec![]), "pins require explicit consent");
}

/// Esc leaves the page changing nothing: the tab shows its folder, and the page isn't offered
/// again.
#[gpui::test]
fn leaving_it_changes_nothing(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    let before = first_release_run(cx);
    assert!(shown(cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!shown(cx));
    assert_eq!(shown_page(cx), None, "the folder under it");
    assert_eq!(tab_names(cx).len(), 1);
    assert_eq!(chosen(cx), done(before), "nothing else changes");
}

#[gpui::test]
fn guide_draws_the_chosen_layout_and_files_then_restores_each_tab(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    change(cx, |s| {
        s.tab_layout = TabLayout::Horizontal;
        s.show_hidden = false;
        s.density = Density::Standard;
    });
    cx.dispatch_action(crate::workspace::OpenSetupGuide);
    cx.run_until_parked();
    let before = chosen(cx);
    let height =
        |cx: &mut VisualTestContext| cx.debug_bounds("guide-example-first").unwrap().size.height;
    assert!(cx.debug_bounds("tab-strip").is_some());
    next(cx, 2);
    click(cx, "guide-view-1");
    click(cx, "guide-size-0");
    let small = height(cx);
    assert!(small > gpui::px(20.));
    click(cx, "guide-size-3");
    assert!(height(cx) > small);
    click(cx, "welcome-density-0");
    let compact = height(cx);
    click(cx, "welcome-density-2");
    assert!(height(cx) > compact);
    assert!(cx.debug_bounds("guide-example-hidden").is_none());
    click(cx, "guide-hidden");
    assert!(cx.debug_bounds("guide-example-hidden").is_some());
    click(cx, "welcome-tabs-0");
    assert!(cx.debug_bounds("tab-strip").is_none());
    assert_eq!(chosen(cx), before);
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    assert!(cx.debug_bounds("tab-strip").is_some());
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    assert!(shown(cx));
    assert!(cx.debug_bounds("tab-strip").is_none());
    assert!(cx.debug_bounds("guide-example-hidden").is_some());
    click(cx, "welcome-skip");
    assert!(cx.debug_bounds("tab-strip").is_some());
    assert_eq!(chosen(cx), done(before));
}

/// Immediate service requests never go through the preference draft or real Windows.
#[cfg(windows)]
#[gpui::test]
fn guide_issues_service_requests_immediately_and_only_reports_its_own_result(
    cx: &mut TestAppContext,
) {
    use crate::global_search::{GlobalSearch, Roots, ServiceAction, TestIndexService};
    use crate::platform::sys::ServiceState;

    let (_ws, cx) = start(cx);
    change(cx, |s| s.global_search = false);
    let global = cx.update(|_, cx| {
        cx.set_global(TestIndexService {
            state: ServiceState::Missing,
            requests: Vec::new(),
        });
        let search = GlobalSearch::init(
            FakeFs::new(),
            Arc::new(FakeShell::default()),
            Roots::Fixed(vec![]),
            None,
            cx,
        );
        search.update(cx, |s, _| s.service_result = Some(false));
        search
    });
    first_run(cx);
    let before = chosen(cx);
    next(cx, 5);
    for id in [
        "runtime-access",
        "index-status",
        "registration-win-e",
        "registration-folders",
        "access-refresh",
        "access-install",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id}");
    }
    assert!(cx.debug_bounds("service-failed").is_none());
    let finish = |cx: &mut VisualTestContext, state, result| {
        cx.update(|_, cx| {
            cx.global_mut::<TestIndexService>().state = state;
            global.update(cx, |s, cx| {
                assert!(s.service_busy);
                s.service_busy = false;
                s.service_result = Some(result);
                cx.notify();
            });
        });
        cx.run_until_parked();
    };
    click(cx, "access-install");
    assert!(cx.debug_bounds("access-install").is_none());
    finish(cx, ServiceState::Missing, false);
    assert!(cx.debug_bounds("service-failed").is_some());
    click(cx, "access-refresh");
    assert!(cx.debug_bounds("service-failed").is_none());
    click(cx, "access-install");
    finish(cx, ServiceState::Stopped, true);
    assert!(cx.debug_bounds("service-complete").is_some());
    click(cx, "access-start");
    finish(cx, ServiceState::Running(Some(2)), true);
    assert!(cx.debug_bounds("access-stop").is_some());
    assert!(cx.debug_bounds("access-remove").is_some());
    assert_eq!(chosen(cx), before);
    click(cx, "welcome-skip");
    assert_eq!(chosen(cx), done(before));
    cx.update(|_, cx| {
        let fake = cx.global::<TestIndexService>();
        assert_eq!(fake.state, ServiceState::Running(Some(2)));
        assert_eq!(
            fake.requests,
            [
                ServiceAction::Install,
                ServiceAction::Install,
                ServiceAction::Start
            ]
        );
    });
}

/// The footer supports both keyboard directions, including after changing steps.
#[gpui::test]
fn tab_goes_down_the_page(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    let get_started = t!("limen.next");
    assert_eq!(focused(cx), button(&get_started));
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(focused(cx), button(&t!("limen.skip")));
    cx.simulate_keystrokes("tab");
    assert_eq!(focused(cx), button(&get_started));
    press(cx, "enter");
    assert!(cx.debug_bounds("welcome-source-0").is_some());
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(focused(cx), button(&t!("limen.back")));
    press(cx, "enter");
    assert!(cx.debug_bounds("theme-1").is_some());
    assert!(cx.debug_bounds("welcome-source-0").is_none());
    assert_eq!(focused(cx), button(&get_started));
}

#[gpui::test]
fn review_cards_are_keyboard_buttons_and_do_not_commit_a_draft(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    let before = chosen(cx);
    next(cx, 4);
    click(cx, "welcome-takeover-1");
    next(cx, 3);
    for title in [
        t!("welcome.sum_source"),
        t!("welcome.sum_look"),
        t!("welcome.sum_connect"),
    ] {
        cx.simulate_keystrokes("tab");
        let (role, name) = focused(cx).expect("a focused summary card");
        assert_eq!(role, "Button");
        assert!(name.starts_with(title.as_ref()), "{name}");
    }
    press(cx, "enter");
    assert!(cx.debug_bounds("welcome-takeover-1").is_some());
    assert_eq!(chosen(cx), before);
}

/// A summary cell unfolds the sections.
#[gpui::test]
fn a_summary_cell_unfolds_its_section(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    assert!(cx.debug_bounds("welcome-density-0").is_none());
    next(cx, 7);
    click(cx, "welcome-summary-1");
    assert!(cx.debug_bounds("welcome-density-0").is_some());
}

/// Opened again, no program is picked: Get started changes nothing. Picking one changes
/// nothing either until Get started, which sets exactly that preset's settings.
#[gpui::test]
fn each_preset_applies_exactly_its_settings_on_get_started(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    let tiles = [
        ("welcome-source-0", Some(Source::Explorer)),
        ("welcome-source-1", Some(Source::Commander)),
        ("welcome-source-2", Some(Source::Opus)),
        ("welcome-source-3", Some(Source::Finder)),
        ("welcome-source-4", None),
    ];
    for (tile, source) in tiles {
        // Back to the defaults for each program.
        change(cx, |s| *s = Settings::default());
        cx.dispatch_action(crate::workspace::OpenSetupGuide);
        cx.run_until_parked();
        assert!(shown(cx), "{source:?}");
        let before = chosen(cx);
        next(cx, 1);
        click(cx, tile);
        assert_eq!(chosen(cx), before, "{source:?}: nothing until Get started");
        if let Some(source) = source {
            assert!(
                source.changes(&before).is_empty() || cx.debug_bounds("welcome-changes").is_some(),
                "{source:?}: what it changes is listed"
            );
        }
        next(cx, 6);
        click(cx, "welcome-start");
        assert!(!welcome_tab(cx), "{source:?}: its tab closed");
        let mut expected = done(before);
        if let Some(source) = source {
            source.apply(&mut expected);
        }
        assert_eq!(chosen(cx), expected, "{source:?}");
    }
}

#[gpui::test]
fn material_tracks_the_active_guide_without_changing_other_tabs(cx: &mut TestAppContext) {
    crate::theme::set_mica_available(true);
    let (ws, cx) = start(cx);
    change(cx, |s| s.material = Material::Solid);
    cx.dispatch_action(crate::workspace::OpenSetupGuide);
    cx.run_until_parked();
    let before = chosen(cx);
    let frame = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, _| ws.frame_material.shown);
    for (tile, material) in [
        ("welcome-material-0", Material::Mica),
        ("welcome-material-1", Material::MicaAlt),
        ("welcome-material-2", Material::Acrylic),
        ("welcome-material-3", Material::Solid),
        ("welcome-material-2", Material::Acrylic),
    ] {
        click(cx, tile);
        assert_eq!(frame(cx), material);
        assert_eq!(chosen(cx), before);
        assert!(
            !crate::theme::mica(),
            "other windows keep their solid frame"
        );
    }
    next(cx, 1);
    assert_eq!(frame(cx), Material::Acrylic);
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    assert!(!shown(cx));
    assert_eq!(frame(cx), Material::Solid);
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    assert!(shown(cx));
    assert_eq!(frame(cx), Material::Acrylic);
    change(cx, |s| s.material = Material::MicaAlt);
    assert_eq!(
        frame(cx),
        Material::Acrylic,
        "an external edit leaves the draft alone"
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        frame(cx),
        Material::MicaAlt,
        "restore the latest saved setting"
    );
    assert_eq!(chosen(cx).material, Material::MicaAlt);
    crate::theme::set_mica_available(false);
}

#[gpui::test]
fn material_is_saved_only_on_the_final_step(cx: &mut TestAppContext) {
    crate::theme::set_mica_available(true);
    let (ws, cx) = start(cx);
    first_run(cx);
    let before = chosen(cx);
    click(cx, "welcome-material-3");
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.frame_material.shown),
        Material::Solid
    );
    click(cx, "welcome-skip");
    assert!(!shown(cx));
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.frame_material.shown),
        before.material
    );
    assert_eq!(chosen(cx), done(before));
    cx.dispatch_action(crate::workspace::OpenSetupGuide);
    cx.run_until_parked();
    click(cx, "welcome-material-2");
    next(cx, 7);
    assert_eq!(chosen(cx).material, Material::Mica);
    click(cx, "welcome-start");
    assert!(!shown(cx));
    assert_eq!(chosen(cx).material, Material::Acrylic);
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.frame_material.shown),
        Material::Acrylic
    );
    assert!(crate::theme::acrylic());
    crate::theme::set_mica_available(false);
}

/// Previews stay local. An explicit tab position wins over the
/// preset's (File Explorer's tabs on top).
#[gpui::test]
fn the_look_stays_in_a_draft_until_confirmation(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    let before = chosen(cx);
    click(cx, "theme-1");
    next(cx, 1);
    click(cx, "welcome-source-0");
    next(cx, 1);
    click(cx, "welcome-density-0");
    click(cx, "welcome-tabs-0");
    assert_eq!(chosen(cx), before, "the preview stays local");
    next(cx, 5);
    click(cx, "welcome-start");
    assert_eq!(settings(cx).theme, ThemeMode::Dark);
    let s = settings(cx);
    assert_eq!(s.tab_layout, TabLayout::Vertical, "picked here");
    assert!(s.full_dates, "the rest of File Explorer's preset");
    assert_eq!(s.density, Density::Compact);
}

/// Folder handling, the Start menu shortcut and starting with Windows are only written by Get
/// started, by the same rules as Settings › Integration.
#[gpui::test]
fn folder_handling_waits_for_get_started(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    let before = chosen(cx);
    next(cx, 3);
    click(cx, "welcome-autostart");
    click(cx, "welcome-start-menu");
    next(cx, 1);
    // The most it offers: with Win+E on Windows, folders alone elsewhere.
    if cfg!(windows) {
        click(cx, "welcome-takeover-2");
        click(cx, "guide-location");
    } else {
        assert!(cx.debug_bounds("welcome-takeover-2").is_none(), "no Win+E");
        click(cx, "welcome-takeover-1");
    }
    next(cx, 3);
    assert_eq!(chosen(cx), before, "nothing until Get started");
    assert!(!before.open_folders_in_arke && !before.win_e_opens_arke);
    assert!(
        cx.debug_bounds("welcome-will").is_some(),
        "what it will change is listed"
    );

    click(cx, "welcome-start");
    let s = settings(cx);
    assert!(s.open_folders_in_arke && s.keep_running);
    assert_eq!(s.win_e_opens_arke, cfg!(windows));
    assert_eq!(s.external_location, cfg!(windows));
    assert!(s.autostart && s.start_menu && s.start_menu_offered);
}

/// Keep File Explorer: nothing is registered, and keeping Arke in the background can be turned
/// off; it can't while Arke opens folders.
#[gpui::test]
fn keep_running_can_only_go_off_without_taking_over(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    first_run(cx);
    next(cx, 4);
    click(cx, "welcome-takeover-1");
    click(cx, "welcome-back");
    click(cx, "welcome-keep-running");
    next(cx, 1);
    click(cx, "welcome-takeover-0");
    click(cx, "welcome-back");
    click(cx, "welcome-keep-running");
    next(cx, 4);
    click(cx, "welcome-start");
    let s = settings(cx);
    assert!(!s.open_folders_in_arke && !s.win_e_opens_arke && !s.keep_running);
    assert!(!s.start_menu && s.start_menu_offered);
}

/// A pin unticked isn't added.
#[gpui::test]
fn an_unticked_pin_is_left_out(cx: &mut TestAppContext) {
    let a = PathBuf::from(r"C:\w\a");
    let b = PathBuf::from(r"C:\w\b");
    let shell = Arc::new(FakeShell::default());
    *shell.quick_access.lock() = Some(vec![a.clone(), b.clone()]);
    let (_ws, cx) = start_with(cx, shell);
    change(cx, |s| {
        s.favorites = Some(Vec::new());
        s.quick_access_seen = Some(vec![a.clone(), b.clone()]);
    });
    first_run(cx);
    next(cx, 7);
    wait_for(cx, "the pins", |cx| {
        cx.debug_bounds("welcome-pin-1").is_some()
    });
    assert!(settings(cx).favorites == Some(Vec::new()), "nothing yet");
    click(cx, "welcome-pin-0");
    click(cx, "welcome-start");
    let s = settings(cx);
    assert_eq!(s.favorites, Some(vec![a]));
    assert!(!s.pinned.contains(&b));
    assert!(s.onboarding_done);
}

/// Pins already in the favorites aren't offered again.
#[gpui::test]
fn favorites_already_pinned_are_not_offered(cx: &mut TestAppContext) {
    let a = PathBuf::from(r"C:\w\a");
    let shell = Arc::new(FakeShell::default());
    *shell.quick_access.lock() = Some(vec![a.clone()]);
    let (_ws, cx) = start_with(cx, shell);
    change(cx, |s| {
        s.favorites = Some(vec![a.clone()]);
        s.quick_access_seen = Some(vec![a.clone()]);
    });
    first_run(cx);
    next(cx, 7);
    wait_for(cx, "the read", |cx| {
        cx.debug_bounds("welcome-pins-none").is_some()
    });
    assert!(cx.debug_bounds("welcome-pin-0").is_none());
    click(cx, "welcome-start");
    assert_eq!(settings(cx).favorites, Some(vec![a]), "unchanged");
}

/// Ctrl+Shift+P › Welcome page opens it again, in a tab of its own; Esc closes that tab.
#[gpui::test]
fn opens_again_from_the_palette(cx: &mut TestAppContext) {
    let (ws, cx) = start(cx);
    change(cx, |s| s.onboarding_done = true);
    assert!(!shown(cx));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("welcome");
    cx.run_until_parked();
    let first = ws.update(cx, |ws, cx| {
        ws.palette
            .open
            .as_ref()
            .map(|(p, _)| p.read(cx).row_labels())
            .and_then(|rows| rows.first().cloned())
    });
    assert_eq!(first, Some(t!("cmd.open_setup_guide").into_owned()));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(shown(cx));
    assert_eq!(tab_names(cx).len(), 2, "a tab of its own");
    assert_eq!(focused(cx), button(&t!("limen.next")));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!shown(cx));
    assert_eq!(tab_names(cx).len(), 1, "its tab closed");
}

/// Settings › About › Welcome page opens it again with nothing picked; Get started then
/// changes nothing, and the Settings tab comes back.
#[gpui::test]
fn opens_again_from_settings_about(cx: &mut TestAppContext) {
    let (_ws, cx) = start(cx);
    change(cx, |s| {
        s.onboarding_done = true;
        s.start_menu_offered = true;
    });
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    settings_category(cx, &t!("studio.maintenance"));
    cx.run_until_parked();
    assert!(!shown(cx));
    click(cx, "setup-guide-open");
    assert!(shown(cx));
    assert!(welcome_tab(cx));
    let before = chosen(cx);
    next(cx, 7);
    click(cx, "welcome-start");
    assert!(!welcome_tab(cx));
    assert_eq!(chosen(cx), before, "nothing was picked");
    assert_eq!(shown_page(cx), Some(t!("settings.title").into_owned()));
}

/// Someone who updates gets an entry in What's new, not the page itself; the entry opens it,
/// and is gone once the page was left.
#[gpui::test]
fn copied_profile_keeps_the_requested_folder_in_front(cx: &mut TestAppContext) {
    let (ws, cx) = start(cx);
    let original = tab_names(cx);
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| {
            s.set_first_run_for_test(false);
            s.update(
                |st| {
                    st.onboarding_done = false;
                    st.other.insert(
                        "limen_previous_connections".into(),
                        serde_json::json!({
                            "desktop_menu": true, "autostart": true
                        }),
                    );
                },
                cx,
            );
        });
        ws.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
    assert!(!welcome_tab(cx));
    assert_eq!(tab_names(cx), original);
    assert!(!settings(cx).desktop_menu && !settings(cx).autostart);
}

#[gpui::test]
fn an_update_offers_the_page_in_whats_new(cx: &mut TestAppContext) {
    // Versions with highlights: their pages open by themselves.
    super::whats_new::use_highlights();
    let (ws, cx) = start(cx);
    change(cx, |s| s.whats_new_seen = Some("0.2.0".into()));
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, _| s.set_first_run_for_test(false));
        Workspace::pretend_build_for_test("0.3.0", Some(Channel::Stable), cx);
    });
    ws.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("release-sheet").is_some());
    super::whats_new::click(cx, "release-history");
    assert!(whats_new_tab(cx));
    assert!(!welcome_tab(cx), "not the page itself");
    click(cx, "whats-new-guide-open");
    assert!(shown(cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!welcome_tab(cx));
    assert!(cx.debug_bounds("whats-new-guide").is_none(), "done");
}

/// Whether a tab of the window shows What's new.
fn whats_new_tab(cx: &mut VisualTestContext) -> bool {
    let title = t!("whats_new.title");
    tab_names(cx).iter().any(|name| *name == title)
}

/// The entry shows after the first update that has the page only, even if it wasn't used.
#[gpui::test]
fn the_whats_new_entry_shows_once(cx: &mut TestAppContext) {
    super::whats_new::use_highlights();
    let (ws, cx) = start(cx);
    change(cx, |s| s.whats_new_seen = Some("0.2.0".into()));
    for (version, entry) in [("0.3.0", true), ("0.4.0", false)] {
        cx.update(|_, cx| {
            SettingsStore::global(cx).update(cx, |s, _| s.set_first_run_for_test(false));
            Workspace::pretend_build_for_test(version, Some(Channel::Stable), cx);
        });
        ws.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(cx.debug_bounds("release-sheet").is_some());
        super::whats_new::click(cx, "release-history");
        assert!(whats_new_tab(cx), "{version}: What's new opens");
        assert_eq!(
            cx.debug_bounds("whats-new-guide").is_some(),
            entry,
            "{version}"
        );
    }
    let s = settings(cx);
    assert!(s.onboarding_offered && !s.onboarding_done);
    assert!(!welcome_tab(cx), "an update never opens the page");
}
