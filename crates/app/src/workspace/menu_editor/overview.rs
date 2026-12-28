// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The editor's non-executing preview and shared undo history. No file or shell
//! command is queried or executed when switching preview scenes.

use super::*;
use crate::components::IconButton;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Scene {
    #[default]
    File,
    Folder,
    Several,
    Desktop,
    Icon,
    Blank,
    Shortcut,
    Other(MenuKind),
}

impl Scene {
    fn from_kind(kind: MenuKind) -> Self {
        match kind {
            MenuKind::File => Self::File,
            MenuKind::Folder => Self::Folder,
            MenuKind::Several => Self::Several,
            MenuKind::Background => Self::Blank,
            other => Self::Other(other),
        }
    }

    fn kind(self) -> MenuKind {
        match self {
            Self::Folder => MenuKind::Folder,
            Self::Several => MenuKind::Several,
            Self::File | Self::Icon | Self::Shortcut => MenuKind::File,
            Self::Desktop | Self::Blank => MenuKind::Background,
            Self::Other(kind) => kind,
        }
    }

    fn projection(self, s: &Settings) -> (Vec<Shown>, Vec<Token>) {
        self.kind().preview(
            s,
            matches!(self, Self::Icon | Self::Desktop),
            self == Self::Shortcut,
        )
    }
    #[cfg(test)]
    fn rows(self, s: &Settings) -> Vec<Shown> {
        self.projection(s).0
    }
}

impl EditableMenu for Scene {
    fn editing(self, s: &Settings) -> (Vec<Shown>, Change) {
        let (rows, layout) = self.projection(s);
        (rows, Change::with_layout(s, self.kind(), layout))
    }
}

#[derive(Default)]
pub(in crate::workspace) struct Overview {
    scene: Scene,
    undo: Vec<Snapshot>,
    expected: Option<Snapshot>,
    trail: Vec<usize>,
}

impl Overview {
    fn current(&self, s: &Settings) -> bool {
        self.expected
            .as_ref()
            .is_some_and(|state| *state == Snapshot::of(s))
    }

    pub(in crate::workspace) fn can_undo(&self, s: &Settings) -> bool {
        !self.undo.is_empty() && self.current(s)
    }

    pub(in crate::workspace) fn editor_kind(&self) -> MenuKind {
        self.scene.kind()
    }

    pub(super) fn follow(&mut self, kind: MenuKind) {
        self.scene = Scene::from_kind(kind);
        self.trail.clear();
    }

    pub(in crate::workspace) fn undo(&mut self, cx: &mut App) -> bool {
        let store = SettingsStore::global(cx);
        // Never roll back a later edit from another settings window or the full editor.
        if self.current(&store.read(cx).settings)
            && let Some(before) = self.undo.pop()
        {
            store.update(cx, |store, cx| {
                store.update(move |s| before.put_back(s), cx);
            });
            self.expected = Some(Snapshot::of(&store.read(cx).settings));
            self.trail.clear();
            return true;
        }
        false
    }

    pub(super) fn record(&mut self, before: Snapshot, after: Snapshot) {
        if after == before {
            return;
        }
        if self.expected.as_ref() != Some(&before) {
            self.undo.clear();
        }
        if self.undo.len() >= 32 {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.expected = Some(after);
        self.trail.clear();
    }
}

fn scene_picker(scene: Scene, ui: &Ui, weak: &WeakEntity<SettingsPanel>) -> AnyElement {
    let options = [
        (Scene::Folder, MenuKind::Folder.sentence()),
        (Scene::File, MenuKind::File.sentence()),
        (Scene::Several, MenuKind::Several.sentence()),
        (Scene::Desktop, t!("studio.desktop_space")),
        (Scene::Icon, t!("studio.desktop_item")),
        (Scene::Blank, MenuKind::Background.sentence()),
        (Scene::Shortcut, t!("studio.link_item")),
        (
            Scene::Other(MenuKind::Archive),
            MenuKind::Archive.sentence(),
        ),
        (Scene::Other(MenuKind::Remote), MenuKind::Remote.sentence()),
        (Scene::Other(MenuKind::Search), MenuKind::Search.sentence()),
        (Scene::Other(MenuKind::Side), MenuKind::Side.sentence()),
    ];
    let weak = weak.clone();
    choice_with(
        "menu-scene",
        &options,
        scene,
        move |next, cx| {
            let _ = weak.update(cx, |panel, cx| {
                panel.overview.scene = next;
                panel.overview.trail.clear();
                cx.notify();
            });
        },
        None,
        ui,
    )
}

fn mini(id: String, glyph: Icon, label: String) -> IconButton {
    IconButton::new(SharedString::from(id.clone()), glyph, label.clone())
        .size(crate::components::IconButtonSize::Compact)
        .key_stop()
        .quiet()
        .selector(id)
        .tooltip(super::super::tooltip(label))
}

fn arrow(
    weak: &WeakEntity<SettingsPanel>,
    owner: &MenuOwner,
    earlier: bool,
    label: &str,
    at_edge: bool,
) -> impl IntoElement {
    let (glyph, key) = if earlier {
        (Icon::ArrowLeft, "layout.move_left")
    } else {
        (Icon::ArrowRight, "layout.move_right")
    };
    let (weak, owner) = (weak.clone(), owner.clone());
    mini(
        format!("order-{key} {}", owner_key(&owner)),
        glyph,
        format!("{} · {label}", t!(key)),
    )
    .on_click(move |_, _, cx| {
        cx.stop_propagation();
        edit(&weak, cx, |s, _| {
            let to = if earlier {
                KeyMove::Earlier
            } else {
                KeyMove::Later
            };
            move_by_key(s, MenuKind::File, &owner, to);
            None
        });
    })
    .disabled(at_edge)
    .into_div()
    // Reaching the end disables the arrow. Keep existing focus for undo, but skip it on Tab.
    .when(at_edge, |d| d.tab_index(0).tab_stop(false))
}

/// Toggle visibility with a single click. The row itself already handles Space,
/// Delete and drag, so this extra pointer affordance adds no Tab stop.
pub(super) fn visibility(weak: &WeakEntity<SettingsPanel>, row: &DraggedRow) -> Option<AnyElement> {
    if row.always_shown() {
        return None;
    }
    let id = format!("order-visibility {}", owner_key(&row.owner));
    let (icon, title) = if row.hidden {
        (Icon::Plus, t!("layout.show_hidden"))
    } else {
        (
            Icon::EyeOff,
            t!("layout.hide_item", name = row.label.clone()),
        )
    };
    let (weak, drag) = (weak.clone(), row.clone());
    Some(
        div()
            .flex_none()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                IconButton::new(SharedString::from(id.clone()), icon, title.clone())
                    .size(crate::components::IconButtonSize::Compact)
                    .quiet()
                    .selector(id)
                    .tooltip(super::super::tooltip(title.into_owned()))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        // The visibility button consumes mouse-down, so the row cannot take focus.
                        if let Some(page) = weak.upgrade().and_then(|panel| {
                            Some(panel.read(cx).menu_editor.as_ref()?.page.clone())
                        }) {
                            window.focus(&page, cx);
                        }
                        edit(&weak, cx, |s, kind| {
                            if drag.hidden {
                                show_hidden(s, kind, &drag.owner);
                                None
                            } else {
                                Some(hide(s, kind, &drag))
                            }
                        });
                    }),
            )
            .into_any_element(),
    )
}

fn heading(title: String) -> gpui::Div {
    div()
        .px(theme::s_12())
        .flex_none()
        .min_h(theme::h_ctl_md() + theme::s_12())
        .border_b_1()
        .border_color(theme::line())
        .gap(theme::s_8())
        .flex()
        .items_center()
        .flex_wrap()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .id(gpui::SharedString::from(format!("menu-heading-{title}")))
                .child(title.clone())
                .a11y_text_only(move || title),
        )
}

fn sample_item(item: &Shown, ix: usize, weak: &WeakEntity<SettingsPanel>) -> AnyElement {
    let look = menu_style();
    match item {
        Shown::Line(_) => div()
            .h(px(1.))
            .my(theme::s_4())
            .bg(theme::line())
            .into_any_element(),
        Shown::Icons(buttons) => div()
            .flex()
            .w_full()
            .min_h(look.row_height())
            .flex_wrap()
            .items_center()
            .justify_around()
            .children(buttons.iter().map(|b| mark(b.glyph, b.image.clone())))
            .into_any_element(),
        Shown::Row(r) => {
            let weak = weak.clone();
            let enabled = r.enabled;
            let has_children = r.inside.is_some();
            div()
                .id(("sample-item", ix))
                .flex()
                .items_center()
                .gap(theme::s_6())
                .text_size(look.font_px())
                .h(look.row_height())
                .px(theme::s_8())
                .rounded(theme::r_4())
                .when(!enabled, |d| {
                    d.text_color(theme::text_disabled()).opacity(0.68)
                })
                .when(enabled, |d| d.hover(|s| s.bg(theme::wash())))
                .when(enabled && has_children, |d| {
                    d.cursor_pointer().on_click(move |_, _, cx| {
                        let _ = weak.update(cx, |panel, cx| {
                            panel.overview.trail.push(ix);
                            cx.notify();
                        });
                    })
                })
                .child(mark(r.glyph, r.image.clone()))
                .child(div().min_w_0().flex_1().truncate().child(r.label.clone()))
                .children(r.shortcut.map(|k| {
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_subtle())
                        .child(k)
                }))
                .children(r.submenu.then(|| {
                    svg()
                        .path(Icon::ChevronRight.path())
                        .flex_none()
                        .size(theme::icon_sm())
                }))
                .into_any_element()
        }
    }
}

fn preview(state: &Overview, mut rows: &[Shown], weak: &WeakEntity<SettingsPanel>) -> AnyElement {
    for &ix in &state.trail {
        if let Some(Shown::Row(row)) = rows.get(ix)
            && let Some(child) = &row.inside
        {
            rows = &child.rows;
        } else {
            break;
        }
    }
    let mut panel = div()
        .id("order-sample")
        .debug_selector(|| "order-sample".to_owned())
        .max_w(menu_w())
        .w_full()
        .overflow_hidden()
        .rounded(menu_style().radius_px())
        .p(theme::s_4())
        .bg(menu_style().background())
        .shadow(theme::elev_menu())
        .border_1()
        .border_color(theme::line());
    if !state.trail.is_empty() {
        let weak = weak.clone();
        panel = panel.child(
            Button::new("menu-sample-back", t!("nav.back").into_owned())
                .variant(ButtonVariant::Quiet)
                .icon(Icon::ArrowLeft)
                .key_stop()
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |panel, cx| {
                        panel.overview.trail.pop();
                        cx.notify();
                    });
                }),
        );
    }
    if rows.is_empty() {
        panel = panel.child(
            div()
                .p(theme::s_8())
                .text_color(theme::text_subtle())
                .child(t!("menuorder.more_unknown").into_owned()),
        );
    }
    let panel = panel.children(
        rows.iter()
            .enumerate()
            .map(|(i, r)| sample_item(r, i, weak)),
    );
    div()
        .id(SharedString::from(format!(
            "sample-scene-{:?}-{}",
            state.scene,
            state.trail.len()
        )))
        .flex_none()
        .bg(theme::frame_solid())
        .child(div().p(theme::s_12()).flex().justify_center().child(panel))
        .into_any_element()
}

pub(in crate::workspace) fn render(
    state: &Overview,
    s: &Settings,
    ui: &Ui,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    let weak = cx.weak_entity();
    let (sample, _) = state.scene.projection(s);
    let selector = |title: String| {
        heading(title)
            .when(crate::a11y::active(), |d| {
                d.child(crate::a11y::label_scope(
                    t!("studio.preview").into_owned().into(),
                ))
            })
            .child(scene_picker(state.scene, ui, &weak))
            .when(crate::a11y::active(), |d| {
                d.child(crate::a11y::end_label_scope())
            })
    };
    div()
        .min_w_0()
        .w_full()
        .flex_none()
        .rounded(theme::r_8())
        .border_1()
        .border_color(theme::line())
        .overflow_hidden()
        .child(selector(t!("studio.preview").into_owned()))
        .child(preview(state, &sample, &weak))
        .into_any_element()
}

pub(in crate::workspace) fn quick(s: &Settings, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let weak = cx.weak_entity();
    let shown = menu_sample(MenuKind::File, s);
    let buttons = icons_of(&shown);
    // This row is a sibling of the editor, so its arrows need the same local undo binding.
    let mut strip = div()
        .key_context(PAGE_CONTEXT)
        .on_action(cx.listener(|panel, _: &UndoMenuChange, window, cx| undo(panel, window, cx)))
        .flex()
        .flex_wrap()
        .items_center()
        .px(theme::s_16())
        .pb(theme::s_12())
        .gap(theme::s_8());
    for (i, b) in buttons.iter().enumerate() {
        let last = i + 1 == buttons.len();
        strip = strip.child(
            div()
                .flex()
                .items_center()
                .gap(theme::s_2())
                .bg(theme::wash())
                .px(theme::s_4())
                .rounded(theme::r_4())
                .child(mark(b.glyph, b.image.clone()))
                .child(b.label.clone())
                .child(arrow(&weak, &b.owner, true, &b.label, i == 0))
                .child(arrow(&weak, &b.owner, false, &b.label, last)),
        );
    }
    strip.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::style::ButtonsAt;

    fn has(items: &[Shown], key: &str) -> bool {
        items
            .iter()
            .any(|i| matches!(owner_of(i), Some(MenuOwner::Entry(v)) if v==key))
    }

    #[test]
    fn one_layout_projects_distinct_contexts_without_modifying_it() {
        let mut s = Settings::default();
        let before = Snapshot::of(&s);
        assert!(has(&Scene::Folder.rows(&s), "search_folder"));
        assert!(!has(&Scene::File.rows(&s), "target"));
        assert!(has(&Scene::Shortcut.rows(&s), "target"));
        assert!(has(&Scene::Blank.rows(&s), "new"));
        assert!(has(&Scene::Desktop.rows(&s), "new"));
        assert!(!has(&Scene::Several.rows(&s), "search_folder"));
        assert!(has(&Scene::Icon.rows(&s), "copy_path"));
        assert!(before == Snapshot::of(&s));
        s.menu_hidden.push("copy_path".to_owned());
        for scene in [
            Scene::Icon,
            Scene::Folder,
            Scene::File,
            Scene::Shortcut,
            Scene::Several,
        ] {
            assert!(!has(&scene.rows(&s), "copy_path"));
        }
    }

    #[test]
    fn shortcut_moves_skip_commands_for_unrelated_file_types() {
        let scene = Scene::Shortcut;
        let mut s = Settings::default();
        let (shown, _) = scene.editing(&s);
        for key in [
            "extract",
            "set_background",
            "open_as_folder",
            "open_with",
            "import_settings",
        ] {
            assert!(!has(&shown, key));
        }
        let before = groups::owners_at(&shown, None);
        let owner = MenuOwner::Entry("pin");
        let place = before.iter().position(|o| *o == owner).unwrap();
        assert!(place > 0);
        move_by_key(&mut s, scene, &owner, KeyMove::Earlier).unwrap();
        let after = groups::owners_at(&scene.rows(&s), None);
        assert!(after.iter().position(|o| *o == owner).unwrap() < place);
        assert!(has(&menu_sample(MenuKind::File, &s), "extract"));
        assert!(!has(&scene.rows(&s), "extract"));
    }

    #[test]
    fn a_drop_uses_the_visible_projection_even_before_the_first_edit() {
        let scene = Scene::Shortcut;
        let mut s = Settings::default();
        let (rows, _) = scene.editing(&s);
        let owner = MenuOwner::Entry("target");
        let moved = rows
            .iter()
            .find_map(|v| match v {
                Shown::Row(row) if row.owner.as_ref() == Some(&owner) => {
                    Some(DraggedRow::of(row, &owner))
                }
                _ => None,
            })
            .unwrap();
        let dest = rows_of(&rows)
            .iter()
            .position(|entry| matches!(owner_of(entry), Some(MenuOwner::Entry("archive"))))
            .unwrap();
        drop_row(&mut s, scene, &moved, (None, dest));
        let updated = groups::owners_at(&scene.rows(&s), None);
        let ix = updated.iter().position(|o| *o == owner).unwrap();
        assert!(matches!(
            updated.get(ix + 1),
            Some(MenuOwner::Entry("archive"))
        ));
    }

    #[test]
    fn moving_strip_or_turning_it_into_rows_preserves_core_commands() {
        let mut s = Settings::default();
        let strip = icon_owners(&Scene::File.rows(&s));
        assert_eq!(strip.len(), 4);
        s.studio.buttons_at = ButtonsAt::Bottom;
        assert!(matches!(Scene::File.rows(&s).last(), Some(Shown::Icons(_))));
        s.studio.buttons_at = ButtonsAt::Rows;
        let as_rows = Scene::File.rows(&s);
        assert!(icons_of(&as_rows).is_empty());
        for key in menu_layout::BUTTONS {
            assert!(has(&as_rows, key));
        }
        s.studio.buttons_at = ButtonsAt::Top;
        assert_eq!(icon_owners(&Scene::File.rows(&s)), strip);
        assert!(s.menu_layout.is_empty());
    }

    #[test]
    fn unknown_pinned_extension_is_disabled_in_preview() {
        let mut s = Settings::default();
        s.menu_pinned.push("Missing sample extension".to_owned());
        let sample = Scene::File.rows(&s);
        assert!(sample.iter().any(|entry|matches!(entry,Shown::Row(row) if !row.enabled && matches!(&row.owner,Some(MenuOwner::Pin(k)) if k=="Missing sample extension"))));
    }
}
