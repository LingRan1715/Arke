// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::*;
use crate::settings::studio::{Components, TrayAction, TrayOpen};
use crate::settings::{Accent, SettingsStore};

fn studio(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_dir(
        r"C:\demo",
        vec![file("photo.jpg", 1), file("notes.txt", 20)],
    );
    let (ws, cx) = setup_workspace(cx, fs, r"C:\demo");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\demo"));
    cx.simulate_resize(gpui::size(gpui::px(1560.), gpui::px(1660.)));
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    (ws, cx)
}

#[gpui::test]
fn settings_categories_glide_in_place_and_stop_at_list_boundaries(cx: &mut TestAppContext) {
    crate::motion::force_for_test(true);
    let (ws, cx) = studio(cx);
    let panel = ws.update(cx, |ws, _| ws.settings_panel_for_test().unwrap());
    let from = |cx: &mut VisualTestContext| panel.update(cx, |p, _| p.category_glide_for_test());
    let initial = cx.debug_bounds("settings-category-0").unwrap();
    let target = cx.debug_bounds("settings-category-4").unwrap();
    click_drawn(cx, "settings-category-4");
    let start = from(cx).expect("selection travels from the visible row");
    assert!((start.top() - initial.top()).abs() < gpui::px(1.));
    assert_eq!(cx.debug_bounds("settings-category-4"), Some(target));
    click_drawn(cx, "settings-category-2");
    let redirected = from(cx).expect("retarget without jumping");
    assert!(redirected.top() >= initial.top() && redirected.top() <= target.top());
    click_drawn(cx, "settings-hub-Common");
    assert_eq!(from(cx), None, "do not fly between different lists");
    click_drawn(cx, "studio-changed");
    assert!(from(cx).is_some());
    click_drawn(cx, "settings-hub-Appearance");
    assert_eq!(from(cx), None);
    crate::motion::set_user_motion(true, true);
    click_drawn(cx, "settings-category-1");
    assert_eq!(from(cx), None);
    crate::motion::set_user_motion(true, false);
    crate::motion::force_for_test(false);
    click_drawn(cx, "settings-category-3");
    assert_eq!(from(cx), None);
}

#[gpui::test]
fn the_settings_marker_slides_from_the_visible_button_and_rests_for_reduced_motion(
    cx: &mut TestAppContext,
) {
    crate::motion::force_for_test(true);
    let (ws, cx) = studio(cx);
    let panel = ws.update(cx, |ws, _| ws.settings_panel_for_test().unwrap());
    let initial = cx.debug_bounds("settings-hub-Appearance").unwrap();
    click_drawn(cx, "settings-hub-Common");
    let from = panel
        .update(cx, |p, _| p.dock_glide_for_test())
        .expect("moving highlight");
    assert!((from.left() - initial.left()).abs() < gpui::px(1.));
    assert!((from.size.width - initial.size.width).abs() < gpui::px(1.));
    assert!(cx.debug_bounds("studio-changed").is_some());
    click_drawn(cx, "settings-hub-About");
    let redirect = panel
        .update(cx, |p, _| p.dock_glide_for_test())
        .expect("retarget from the painted position");
    let common = cx.debug_bounds("settings-hub-Common").unwrap();
    assert!(
        redirect.left() >= common.left() - gpui::px(1.)
            && redirect.left() <= initial.left() + gpui::px(1.)
    );
    crate::motion::set_user_motion(true, true);
    click_drawn(cx, "settings-hub-ContextMenu");
    assert_eq!(panel.update(cx, |p, _| p.dock_glide_for_test()), None);
    crate::motion::set_user_motion(true, false);
    crate::motion::force_for_test(false);
    click_drawn(cx, "settings-hub-Appearance");
    assert_eq!(panel.update(cx, |p, _| p.dock_glide_for_test()), None);
}

#[gpui::test]
fn standalone_settings_cards_center_their_controls(cx: &mut TestAppContext) {
    use gpui::{px, size};

    let (_ws, cx) = studio(cx);
    cx.simulate_resize(size(px(1500.), px(2700.)));
    cx.run_until_parked();
    let normal = cx.debug_bounds("settings-card ui-scale").unwrap();
    for (key, title) in [
        ("density", t!("settings.list_density")),
        ("layout", t!("settings.layout")),
        ("tint", t!("settings.tint")),
    ] {
        let card = cx
            .debug_bounds(format!("settings-card {key}").leak())
            .unwrap();
        let label = cx.debug_bounds(format!("row-text {title}").leak()).unwrap();
        assert!(
            card.size.height >= normal.size.height,
            "{key}: {card:?} vs {normal:?}"
        );
        assert!(
            (card.center().y - label.center().y).abs() <= px(1.),
            "{key}: {label:?} in {card:?}"
        );
    }
    let startup = cx.debug_bounds("settings-card autostart").unwrap();
    let pin = cx.debug_bounds("pin autostart").unwrap();
    assert!(pin.right() < startup.left());
    assert!((pin.center().y - startup.center().y).abs() <= px(1.));
    let layout = cx.debug_bounds("settings-card layout").unwrap();
    for button in ["settings-layout-edit", "settings-layout-reset"] {
        let control = cx.debug_bounds(button).unwrap();
        assert!((control.center().y - layout.center().y).abs() <= px(1.));
    }
}

#[gpui::test]
fn pins_follow_the_subrow_and_the_header_of_an_expanded_card(cx: &mut TestAppContext) {
    use gpui::{px, size};

    let (_ws, cx) = studio(cx);
    cx.simulate_resize(size(px(1500.), px(2800.)));
    let store = cx.update(|_, cx| SettingsStore::global(cx));
    for compact in [false, true] {
        store.update(cx, |s, cx| {
            s.update(|s| s.studio.compact_rows = compact, cx);
        });
        cx.run_until_parked();
        let text = cx
            .debug_bounds(format!("row-text {}", t!("settings.text_size")).leak())
            .unwrap();
        let sub = cx.debug_bounds("pin text-size").unwrap();
        let main = cx.debug_bounds("pin font").unwrap();
        let mono = cx.debug_bounds("pin mono-font").unwrap();
        assert!(main.bottom() < sub.top() && sub.bottom() < mono.top());
        assert!((sub.center().y - text.center().y).abs() <= px(1.));
        let editor = cx.debug_bounds("settings-card accent").unwrap();
        let pin = cx.debug_bounds("pin accent").unwrap();
        let swatch = cx.debug_bounds("palette-color-0").unwrap();
        assert!(pin.right() < editor.left() && pin.bottom() < swatch.top());
        assert!(editor.bottom() > swatch.bottom());
    }
}

#[gpui::test]
fn settings_pin_stays_outside_the_card_and_clicks_only_the_pin(cx: &mut TestAppContext) {
    use gpui::{Modifiers, px, size};

    let (_ws, cx) = studio(cx);
    let state = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let s = &SettingsStore::global(cx).read(cx).settings;
            (s.studio.pinned("density"), s.density)
        })
    };
    let original = state(cx);
    for width in [1500., 500.] {
        cx.simulate_resize(size(px(width), px(3000.)));
        cx.run_until_parked();
        let body = cx.debug_bounds("settings-body").unwrap();
        let card = cx.debug_bounds("settings-card density").unwrap();
        cx.simulate_mouse_move(card.center(), None, Modifiers::none());
        cx.run_until_parked();
        let pin = cx.debug_bounds("pin density").unwrap();
        assert!(
            pin.left() >= body.left() && pin.right() < card.left(),
            "{width}: {pin:?} vs {card:?} in {body:?}"
        );
        assert!((pin.center().y - card.center().y).abs() <= px(1.));
        cx.simulate_mouse_move(pin.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("settings-card density"), Some(card));
        click_drawn(cx, "pin density");
        assert_eq!(state(cx), (!original.0, original.1));
        click_drawn(cx, "pin density");
        assert_eq!(state(cx), original);
    }
}

#[gpui::test]
fn hubs_reveal_pins_and_keep_the_same_editor_when_the_files_rail_changes(cx: &mut TestAppContext) {
    let (ws, cx) = studio(cx);
    let original = ws.update(cx, |s, _| s.settings_panel_for_test().unwrap());
    click_drawn(cx, "settings-hub-ContextMenu");
    assert!(cx.debug_bounds("menu-editor-menu").is_some());
    assert!(cx.debug_bounds("order-sample").is_some());
    click_drawn(cx, "settings-files-toggle");
    click_drawn(cx, "settings-files-toggle");
    assert_eq!(
        ws.update(cx, |s, _| s.settings_panel_for_test()),
        Some(original)
    );
    click_drawn(cx, "settings-hub-About");
    click_drawn(cx, "settings-pins");
    click_drawn(cx, "jump accent");
    assert!(cx.debug_bounds("palette-color-47").is_some());
    click_drawn(cx, "palette-color-47");
    let picked = crate::theme::ACCENT_GRID[5][7];
    assert_eq!(
        cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.accent),
        Accent::Color(picked)
    );
    click_drawn(cx, "favorite-color");
    assert!(cx.update(|_, cx| {
        SettingsStore::global(cx)
            .read(cx)
            .settings
            .studio
            .swatches
            .contains(&picked)
    }));
    assert!(cx.debug_bounds("studio-changed").is_none());
    click_drawn(cx, "settings-hub-Common");
    click_drawn(cx, "studio-changed");
    assert!(cx.debug_bounds("jump accent").is_some());
    click_drawn(cx, "jump accent");
    click_drawn(cx, "pin accent");
    click_drawn(cx, "settings-pins");
    assert!(cx.debug_bounds("jump accent").is_none());
    click_drawn(cx, "settings-prev");
    assert!(cx.debug_bounds("palette-color-47").is_some());
}

#[gpui::test]
fn preview_and_transfer_switches_keep_their_children_and_jump_to_the_correct_section(
    cx: &mut TestAppContext,
) {
    let (_ws, cx) = studio(cx);
    settings_category(cx, &t!("studio.quick"));
    click_drawn(cx, "preview-media");
    click_drawn(cx, "quick-preview");
    assert!(cx.debug_bounds("preview-media").is_none());
    let prefs = |cx: &mut VisualTestContext| cx.update(|_, cx| Components::current(cx));
    assert!(!prefs(cx).preview);
    click_drawn(cx, "quick-preview");
    assert!(prefs(cx).preview && !prefs(cx).media);
    click_drawn(cx, "preview-program");
    assert!(cx.debug_bounds("preview-notify").is_none());
    settings_category(cx, &t!("studio.transfers"));
    click_drawn(cx, "transfer-speed");
    click_drawn(cx, "transfer-compact");
    click_drawn(cx, "goto-thresholds");
    assert!(cx.debug_bounds("space-warning").is_some());
    click_drawn(cx, "transfer-stall");
    assert!(prefs(cx).compact && !prefs(cx).speed && !prefs(cx).stalled.enabled);
    assert!(cx.debug_bounds("studio-changed").is_none());
    click_drawn(cx, "settings-hub-Common");
    press_as(cx, "Tab", &t!("studio.modified"));
    click_drawn(cx, "jump preview-media");
    assert!(cx.debug_bounds("preview-media").is_some());
}

#[gpui::test]
fn a_transfer_click_from_settings_keeps_the_folder_and_settings_location(cx: &mut TestAppContext) {
    let (ws, cx) = studio(cx);
    click_drawn(cx, "settings-hub-About");
    let original = ws.update(cx, |s, cx| s.session_snapshot(cx));
    let invoke = |action, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            ws.update(cx, |s, cx| {
                s.open_from_tray(action, TrayOpen::Restore, true, window, cx);
            });
        });
        cx.run_until_parked();
    };
    invoke(TrayAction::Window, cx);
    assert!(cx.debug_bounds("settings-hub-About").is_some());
    invoke(TrayAction::Transfers, cx);
    assert!(cx.debug_bounds("op-center-panel").is_some());
    let transfer = ws.update(cx, |s, cx| s.session_snapshot(cx));
    assert_eq!(transfer.tabs, original.tabs);
    assert_eq!(transfer.active, 0, "transfers open in the existing folder");
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    assert!(cx.debug_bounds("studio-section-About").is_some());
    assert_eq!(ws.update(cx, |s, cx| s.session_snapshot(cx)), original);
    invoke(TrayAction::Places, cx);
    assert!(ws.update(cx, |s, _| s.palette.open.is_some()));
}

#[test]
fn preview_types_are_applied_independently() {
    let allowed =
        |cfg: Components, name: &str| cfg.allows(&Path::new(r"C:\demo").join(name), &file(name, 1));
    let mut prefs = Components {
        media: false,
        ..Default::default()
    };
    assert!(!allowed(prefs, "photo.jpg"));
    assert!(allowed(prefs, "report.txt"));
    prefs.text = false;
    assert!(!allowed(prefs, "report.docx"));
    assert!(allowed(prefs, "Sample.ZIP"));
    prefs.archives = false;
    assert!(!allowed(prefs, "Sample.ZIP"));
    prefs.preview = false;
    prefs.media = true;
    assert!(!allowed(prefs, "photo.jpg"));
}

#[gpui::test]
fn only_opted_in_searches_are_recorded_and_only_checked_history_is_cleared(
    cx: &mut TestAppContext,
) {
    use crate::search_history::SearchHistory;
    use crate::session_state::{recent_terms, used_term};
    let (_ws, cx) = studio(cx);
    let stored = cx.update(|_, cx| {
        let stored = SettingsStore::global(cx);
        stored.update(cx, |s, cx| {
            s.mark_loaded(cx);
            s.update(|s| s.recent_commands = vec!["refresh".into()], cx);
            s.state
                .change(|state| state.recent = vec![PathBuf::from(r"C:\demo")]);
        });
        SearchHistory::init(None, cx);
        used_term("private", cx);
        assert!(stored.read(cx).state.get().terms.is_empty());
        stored
    });
    settings_category(cx, &t!("studio.history"));
    click_drawn(cx, "keep-terms");
    cx.update(|_, cx| {
        for term in [
            "Reports",
            "garden",
            "Holiday",
            "garden",
            "notes",
            "calendar",
            "ftp://example",
            r"D:\a",
            "name@example.edu",
            "0123456789",
            "-option=value",
            "aVeryLongTokenBeyondLimit",
        ] {
            used_term(term, cx);
        }
        assert_eq!(recent_terms(cx), ["calendar", "notes", "garden"]);
        SearchHistory::record(Path::new(r"C:\demo\notes.txt"), false, cx);
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 1);
    });
    click_drawn(cx, "record-history");
    click_drawn(cx, "keep-terms");
    assert!(cx.update(|_, cx| stored.read(cx).settings.studio.history.terms));
    cx.update(|_, cx| {
        used_term("hidden", cx);
        SearchHistory::record(Path::new(r"C:\demo\photo.jpg"), false, cx);
        assert!(recent_terms(cx).is_empty());
        assert_eq!(stored.read(cx).state.get().terms[0], "calendar");
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 1);
        assert!(SearchHistory::snapshot_for_search(cx).is_none());
    });
    click_drawn(cx, "record-history");
    click_drawn(cx, "history-review");
    click_drawn(cx, "clear-items-0");
    click_drawn(cx, "history-cancel");
    click_drawn(cx, "history-review");
    click_drawn(cx, "clear-items-2");
    click_drawn(cx, "history-confirm");
    cx.update(|_, cx| {
        assert!(recent_terms(cx).is_empty());
        assert_eq!(
            stored.read(cx).state.get().recent,
            [PathBuf::from(r"C:\demo")]
        );
        assert_eq!(stored.read(cx).settings.recent_commands, ["refresh"]);
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 1);
    });
}

#[gpui::test]
fn undoing_history_keeps_new_visits_and_expires_or_yields_to_another_clear(
    cx: &mut TestAppContext,
) {
    use crate::search_history::SearchHistory;
    use crate::session_state::{recent_terms, used_term};
    let (_ws, cx) = studio(cx);
    let stored = cx.update(|_, cx| {
        let store = SettingsStore::global(cx);
        store.update(cx, |s, cx| {
            s.mark_loaded(cx);
            s.update(
                |s| {
                    s.recent_commands = vec!["refresh".into()];
                    s.studio.history.terms = true;
                },
                cx,
            );
            s.state
                .change(|state| state.recent = vec![PathBuf::from(r"C:\demo")]);
        });
        used_term("winter", cx);
        // The workspace has already visited the initial folder.
        SearchHistory::global(cx).update(cx, SearchHistory::clear);
        SearchHistory::record(Path::new(r"C:\demo\old.txt"), false, cx);
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 1);
        store
    });
    settings_category(cx, &t!("studio.history"));
    let clear_all = |cx: &mut VisualTestContext| {
        click_drawn(cx, "history-review");
        for id in [
            "clear-items-0",
            "clear-items-1",
            "clear-items-2",
            "clear-items-3",
        ] {
            click_drawn(cx, id);
        }
        click_drawn(cx, "history-confirm");
        assert!(cx.debug_bounds("history-undo").is_some());
        cx.update(|_, cx| {
            assert!(recent_terms(cx).is_empty());
            assert!(stored.read(cx).state.get().recent.is_empty());
            assert!(stored.read(cx).settings.recent_commands.is_empty());
            assert_eq!(SearchHistory::global(cx).read(cx).len(), 0);
        });
    };
    clear_all(cx);
    cx.update(|_, cx| {
        used_term("spring", cx);
        stored.update(cx, |s, cx| {
            s.update(
                |s| crate::commands::remember(&mut s.recent_commands, "copy"),
                cx,
            );
            s.state
                .change(|state| state.remember(Path::new(r"C:\new"), true));
        });
        SearchHistory::record(Path::new(r"C:\new\a.txt"), false, cx);
    });
    click_drawn(cx, "history-undo");
    cx.update(|_, cx| {
        assert_eq!(recent_terms(cx), ["spring", "winter"]);
        assert_eq!(
            stored.read(cx).state.get().recent,
            [PathBuf::from(r"C:\new"), PathBuf::from(r"C:\demo")]
        );
        assert_eq!(
            stored.read(cx).settings.recent_commands,
            ["copy", "refresh"]
        );
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 2);
    });
    clear_all(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(9));
    cx.run_until_parked();
    assert!(cx.debug_bounds("history-undo").is_none());
    cx.update(|window, cx| {
        used_term("summer", cx);
        window.refresh();
    });
    cx.run_until_parked();
    click_drawn(cx, "history-review");
    click_drawn(cx, "clear-items-2");
    click_drawn(cx, "history-confirm");
    assert!(cx.debug_bounds("history-undo").is_some());
    cx.update(|_, cx| crate::session_state::clear_recent_folders(cx));
    if cx.debug_bounds("history-undo").is_some() {
        click_drawn(cx, "history-undo");
    }
    assert!(cx.update(|_, cx| recent_terms(cx).is_empty()));
}

#[gpui::test]
fn side_navigation_and_motion_settings_reach_their_real_controls(cx: &mut TestAppContext) {
    use crate::settings::studio::Motion;
    let (_ws, cx) = studio(cx);
    let visual = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.studio.clone())
    };
    click_drawn(cx, "settings-pins");
    click_drawn(cx, "jump accent");
    settings_category(cx, &t!("studio.animation"));
    click_drawn(cx, "studio-motion-1");
    assert_eq!(visual(cx).motion, Motion::Reduced);
    click_drawn(cx, "smooth-scroll");
    assert!(visual(cx).smooth);
    click_drawn(cx, "studio-motion-0");
    click_drawn(cx, "smooth-scroll");
    click_drawn(cx, "window-motion-1");
    assert!(!visual(cx).smooth && !visual(cx).window_transitions);
    let store = cx.update(|_, cx| SettingsStore::global(cx));
    store.update(cx, |s, cx| s.update(|s| s.studio.side_hubs = true, cx));
    cx.run_until_parked();
    let first = cx.debug_bounds("settings-hub-Appearance").unwrap();
    let last = cx.debug_bounds("settings-hub-About").unwrap();
    assert!(last.top() > first.bottom() && last.left() == first.left());
    click_drawn(cx, "settings-hub-ContextMenu");
    assert!(cx.debug_bounds("order-sample").is_some());
    click_drawn(cx, "settings-hub-About");
    assert!(cx.debug_bounds("settings-nav").is_some());
}

#[gpui::test]
fn route_edits_require_a_valid_matching_address_and_do_not_save_on_escape(cx: &mut TestAppContext) {
    let (_ws, cx) = studio(cx);
    let route = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let prefs = &SettingsStore::global(cx).read(cx).settings;
            (prefs.update_route.clone(), prefs.update_without_proxy)
        })
    };
    settings_category(cx, &t!("studio.download"));
    assert!(cx.debug_bounds("route-address").is_none());
    assert!(cx.debug_bounds("test-route").is_some());
    click_drawn(cx, "update-proxy");
    cx.simulate_keystrokes("down enter");
    assert_eq!(route(cx), (String::new(), true));
    click_drawn(cx, "update-route");
    cx.simulate_keystrokes("down enter");
    click_drawn(cx, "route-address");
    cx.simulate_input("https://user:sample@mirror.invalid/");
    cx.simulate_keystrokes("enter");
    assert!(route(cx).0.is_empty());
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("127.0.0.1:7890");
    cx.simulate_keystrokes("enter");
    assert!(route(cx).0.is_empty(), "a proxy address cannot be a mirror");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("https://mirror.invalid/");
    assert!(route(cx).0.is_empty());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("route-address").is_none());
    assert!(route(cx).0.is_empty());
    click_drawn(cx, "update-route");
    cx.simulate_keystrokes("down down enter");
    click_drawn(cx, "route-address");
    cx.simulate_input("127.0.0.1:7890");
    click_drawn(cx, "save-route");
    assert_eq!(route(cx), ("127.0.0.1:7890".to_owned(), true));
    assert!(cx.debug_bounds("update-proxy").is_none());
    click_drawn(cx, "update-route");
    cx.simulate_keystrokes("up up enter");
    assert_eq!(route(cx).0, "127.0.0.1:7890");
    click_drawn(cx, "save-route");
    assert_eq!(route(cx), (String::new(), true));
    assert!(cx.debug_bounds("update-proxy").is_some());
}

#[gpui::test]
fn support_links_and_the_inline_quit_button_are_available_without_expanding(
    cx: &mut TestAppContext,
) {
    let (_ws, cx) = studio(cx);
    settings_category(cx, &t!("studio.support"));
    assert!(cx.debug_bounds("help-shortcuts").is_some());
    click_drawn(cx, "help-guide");
    assert!(cx.debug_bounds("setup-guide-open").is_some());
    let card = cx.debug_bounds("settings-card quit-limen").unwrap();
    let button = cx.debug_bounds("quit-limen").unwrap();
    assert!(button.left() > card.center().x);
    assert!((button.center().y - card.center().y).abs() <= gpui::px(1.));
    click_drawn(cx, "settings-card quit-limen");
    assert_eq!(cx.debug_bounds("quit-limen"), Some(button));
    click_drawn(cx, "settings-prev");
    assert!(cx.debug_bounds("help-guide").is_some());
    settings_category(cx, &t!("studio.licenses"));
    assert!(cx.debug_bounds("open-library-notices").is_some());
}

#[gpui::test]
fn automatic_rail_yields_space_when_switching_between_components_and_settings(
    cx: &mut TestAppContext,
) {
    let (_ws, cx) = studio(cx);
    cx.simulate_resize(gpui::size(gpui::px(1920.), gpui::px(1080.)));
    cx.run_until_parked();
    click_drawn(cx, "settings-hub-ContextMenu");
    cx.simulate_resize(gpui::size(gpui::px(790.), gpui::px(850.)));
    cx.run_until_parked();
    click_drawn(cx, "settings-hub-Appearance");
    assert!(cx.debug_bounds("palette-color-47").is_some());
    settings_category(cx, &t!("settings.page_integration"));
    assert!(cx.debug_bounds("settings-page-title").is_some());
}

#[gpui::test]
fn clicking_menu_visibility_keeps_undo_inside_the_editor(cx: &mut TestAppContext) {
    let (_ws, cx) = studio(cx);
    click_drawn(cx, "settings-hub-ContextMenu");
    let original = settings(cx).menu_hidden;
    click_drawn(cx, "order-visibility entry shelf");
    assert!(settings(cx).menu_hidden.iter().any(|key| key == "shelf"));
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(settings(cx).menu_hidden, original);
    assert!(cx.debug_bounds("menu-editor entry shelf").is_some());
}

#[gpui::test]
fn changing_the_menu_is_listed_and_only_an_explicit_reset_clears_it(cx: &mut TestAppContext) {
    let (_ws, cx) = studio(cx);
    click_drawn(cx, "settings-hub-ContextMenu");
    click_drawn(cx, "order-visibility entry shelf");
    let before = settings(cx);
    assert!(before.menu_hidden.iter().any(|key| key == "shelf"));
    assert!(before.menu_layout.is_empty());
    assert!(cx.debug_bounds("studio-changed").is_none());
    click_drawn(cx, "settings-hub-Common");
    click_drawn(cx, "studio-changed");
    click_drawn(cx, "jump menu-order");
    click_drawn(cx, "order-reset");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(settings(cx).menu_hidden, before.menu_hidden);
    click_drawn(cx, "order-reset");
    click_drawn(cx, "settings-reset-confirm");
    assert!(settings(cx).menu_hidden.is_empty());
    click_drawn(cx, "settings-reset-undo");
    assert_eq!(settings(cx).menu_hidden, before.menu_hidden);
}

#[gpui::test]
fn preview_is_local_and_the_two_thresholds_remain_ordered_after_edits(cx: &mut TestAppContext) {
    let (_ws, cx) = studio(cx);
    settings_category(cx, &t!("studio.thresholds"));
    let prefs = |cx: &mut VisualTestContext| cx.update(|_, cx| Components::current(cx));
    let before = prefs(cx);
    assert!(cx.debug_bounds("failure-delay").is_none());
    click_drawn(cx, "alert-preview");
    assert_eq!(prefs(cx), before);
    click_drawn(cx, "space-warn");
    cx.simulate_keystrokes("home enter");
    assert_eq!(prefs(cx).disk.warn, before.disk.severe + 1);
    click_drawn(cx, "space-warn");
    cx.simulate_keystrokes("end enter");
    assert_eq!(prefs(cx).disk.warn, 99);
    click_drawn(cx, "space-delay");
    cx.simulate_keystrokes("down enter");
    assert_eq!(prefs(cx).disk.delay, 10);
    click_drawn(cx, "transfer-failures");
    assert!(prefs(cx).failed.enabled);
    click_drawn(cx, "failure-severe");
    cx.simulate_keystrokes("home enter");
    assert_eq!(prefs(cx).failed.severe, 2);
    click_drawn(cx, "transfer-failures");
    assert!(cx.debug_bounds("failure-delay").is_none());
    click_drawn(cx, "transfer-failures");
    assert_eq!(prefs(cx).failed.severe, 2);
    click_drawn(cx, "space-warning");
    assert!(cx.debug_bounds("space-warn").is_none());
    assert_eq!(prefs(cx).stalled, before.stalled);
}

#[gpui::test]
fn failure_count_tracks_retained_transfers_without_hiding_individual_errors(
    cx: &mut TestAppContext,
) {
    use crate::alerts::Level;
    use crate::op_center::OpCenter;
    let (ws, cx) = studio(cx);
    cx.update(|_, cx| {
        let store = SettingsStore::global(cx);
        crate::alerts::init(&store, cx);
        store.update(cx, |s, cx| {
            s.update(|s| s.studio.components.failed.enabled = true, cx);
        });
    });
    let fail = |verb, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let (id, _) = OpCenter::begin(cx, verb, None);
            OpCenter::finish(cx, id, verb, &Err("sample"));
            id
        })
    };
    let count = |cx: &mut VisualTestContext| cx.update(|_, cx| crate::alerts::failures(cx));
    fail("op.rename", cx);
    assert_eq!(count(cx), None);
    let id = fail("op.copy", cx);
    assert_eq!(count(cx), Some((1, Level::Warning)));
    fail("op.move", cx);
    fail("op.extract", cx);
    assert_eq!(count(cx), Some((3, Level::Severe)));
    cx.update(|window, cx| {
        ws.update(cx, |s, cx| {
            s.open_from_tray(TrayAction::Transfers, TrayOpen::Restore, true, window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("op-failure-alert").is_some());
    cx.update(|_, cx| OpCenter::forget(cx, id));
    assert_eq!(count(cx), Some((2, Level::Warning)));
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(|s| s.studio.components.failed.enabled = false, cx);
        });
    });
    assert_eq!(count(cx), None);
    assert_eq!(cx.update(|_, cx| OpCenter::jobs(cx).len()), 3);
    cx.update(|_, cx| OpCenter::clear_finished(cx));
    assert_eq!(count(cx), None);
}

#[gpui::test]
fn scrolling_tracks_the_section_and_stays_in_one_hub(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollEvent, point, px};
    let (_ws, cx) = studio(cx);
    let current = |cx: &mut VisualTestContext| {
        screen::connect(cx);
        let tree = screen::Screen::read(cx);
        let label = tree
            .with_role("TabList")
            .find(|l| l.label() == t!("settings.title"))
            .and_then(|l| {
                l.descendants()
                    .into_iter()
                    .find(|n| n.role() == "Tab" && n.selected() == Some(true))
            })
            .expect("the current section is selected");
        settings_search::PAGES
            .iter()
            .position(|key| t!(*key) == label.label())
            .unwrap()
    };
    settings_category(cx, &t!("studio.version"));
    let at = current(cx);
    let body = cx.debug_bounds("settings-body").unwrap();
    let next = cx
        .debug_bounds("studio-section-Updates")
        .expect("the next heading is already in view");
    let through = next.top() - body.top() + px(18.);
    let wheel = |cx: &mut VisualTestContext, amount| {
        cx.simulate_event(ScrollEvent {
            position: body.center(),
            delta: ScrollDelta::Pixels(point(px(0.), amount)),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
    };
    wheel(cx, -through);
    assert_eq!(current(cx), at + 1);
    wheel(cx, through);
    assert_eq!(current(cx), at);
    settings_category(cx, &t!("studio.licenses"));
    assert_eq!(current(cx), at + 5);
    wheel(cx, px(-4096.));
    assert_eq!(current(cx), at + 5);
    wheel(cx, px(216.));
    assert!(current(cx) < at + 5);
    settings_category(cx, &t!("studio.version"));
    assert_eq!(current(cx), at);
    assert!(cx.debug_bounds("studio-section-Appearance").is_none());
}

#[cfg(windows)]
#[gpui::test]
fn screen_picker_only_reads_on_release_and_esc_keeps_the_previous_color(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton};
    let (_ws, cx) = studio(cx);
    click_drawn(cx, "accent-custom");
    let before = settings(cx).accent;
    let at = cx.debug_bounds("palette-color-47").unwrap().center();
    click_drawn(cx, "pick-screen-color");
    assert!(cx.debug_bounds("picker-overlay").unwrap().contains(&at));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("picker-overlay").is_none());
    assert_eq!(settings(cx).accent, before);
    click_drawn(cx, "pick-screen-color");
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("picker-overlay").is_none());
    // A test window returns no screen color. It must not activate the swatch underneath.
    assert_eq!(settings(cx).accent, before);
    click_drawn(cx, "palette-color-47");
    assert_eq!(
        settings(cx).accent,
        Accent::Color(crate::theme::ACCENT_GRID[5][7])
    );
}
