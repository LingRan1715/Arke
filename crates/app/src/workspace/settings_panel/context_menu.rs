// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Context menu: the menus' "More options" and "Copy path", the way to the page that
//! arranges the menus (`menu_editor.rs`), and the extra "Open with" programs (`menuprefs.rs`
//! draws them). The page's own state is the box a program's path is typed into.

use std::borrow::Cow;

use gpui::{AnyElement, Context, Entity, Window, div, prelude::*};

use super::super::menu_editor::overview;
use super::rows::{card, choice, sub_row, switch};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::settings::{CopyPathStyle, SettingsStore};
use crate::settings::{
    Density,
    style::{ButtonsAt, MenuStyle, MenuSurface},
};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;

/// "Show More options in the menu itself": the switch that puts the Windows and other programs'
/// items in the main menu.
pub(super) fn expand_more(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Menu,
        t!("settings.expand_more_options"),
        Some(t!("settings.expand_more_options_desc")),
        switch("expand-more-options", p.s.expand_more_options, |st| {
            st.expand_more_options = !st.expand_more_options;
        }),
    )
}

/// How "Copy path" writes a path (#408 #391).
pub(super) fn copy_path_options() -> [(CopyPathStyle, Cow<'static, str>); 3] {
    [
        (CopyPathStyle::Quoted, t!("settings.copy_path_quoted")),
        (CopyPathStyle::Plain, t!("settings.copy_path_plain")),
        (CopyPathStyle::Slash, t!("settings.copy_path_slash")),
    ]
}

/// "Copy path" as text: in quotes, as it is, or with forward slashes.
pub(super) fn copy_path_style(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::CopyPath,
        t!("settings.copy_path_style"),
        Some(t!("settings.copy_path_style_desc")),
        choice(
            "copy-path-style",
            &copy_path_options(),
            p.s.copy_path_style,
            |st, v| st.copy_path_style = v,
            p.ui,
        ),
    )
}

/// The complete editor, the hidden items and an inert sample all scroll with this card.
pub(super) fn customize(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let editor = p.panel.menu_editor.as_ref();
    let icon = |id: &'static str, glyph: Icon, key: &'static str| {
        let name = t!(key).into_owned();
        crate::components::IconButton::new(id, glyph, name.clone())
            .quiet()
            .key_stop()
            .selector(id)
            .tooltip(super::super::tooltip(name))
    };
    let mut tools = div().flex().items_center().gap(theme::s_4());
    if editor.is_some() {
        tools = tools.child(
            icon("order-undo", Icon::Undo, "menu.undo")
                .disabled(!p.panel.overview.can_undo(p.s))
                .on_click(cx.listener(|this, _, window, cx| {
                    super::super::menu_editor::undo(this, window, cx);
                })),
        );
    }
    tools = tools.child(
        icon("order-fold", Icon::ChevronRight, "studio.edit_menu")
            .expanded(editor.is_some())
            .turn(if editor.is_some() {
                std::f32::consts::FRAC_PI_2
            } else {
                0.
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_menu_editor(cx))),
    );
    if super::registry::custom_order(p.s) {
        tools = tools.child(
            icon("order-reset", Icon::Restore, "menupref.reset").on_click(cx.listener(
                |this, _: &gpui::ClickEvent, window, cx| {
                    this.ask_reset(super::reset::Scope::MenuOrder, window, cx);
                },
            )),
        );
    }
    let head = card(
        Icon::ViewList,
        t!("studio.edit_menu"),
        Some(t!("studio.menu_mix")),
        tools.into_any_element(),
    );
    div()
        .id("menu-order-card")
        .tab_group()
        .flex()
        .flex_col()
        .child(head)
        .when_some(editor, |d, editor| {
            d.child(super::super::menu_editor::draw(
                editor,
                &p.panel.overview,
                p.s,
                p.ui,
                p.window,
                cx,
            ))
        })
        .into_any_element()
}

pub(super) fn place_options() -> [(ButtonsAt, Cow<'static, str>); 4] {
    [
        (ButtonsAt::Pointer, t!("studio.near")),
        (ButtonsAt::Top, t!("studio.above")),
        (ButtonsAt::Bottom, t!("studio.below")),
        (ButtonsAt::Rows, t!("studio.rows")),
    ]
}

pub(super) fn actions(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let place = choice(
        "menu-actions",
        &place_options(),
        p.s.studio.buttons_at,
        |s, v| s.studio.buttons_at = v,
        p.ui,
    );
    div()
        .flex()
        .flex_col()
        .child(card(Icon::Menu, t!("studio.quick_bar"), None, place))
        .child(overview::quick(p.s, cx))
        .into_any_element()
}

pub(super) fn surface_options() -> [(MenuSurface, Cow<'static, str>); 4] {
    [
        (MenuSurface::Window, t!("studio.match_window")),
        (MenuSurface::Mica, t!("material.mica")),
        (MenuSurface::Acrylic, t!("material.acrylic")),
        (MenuSurface::Solid, t!("material.solid")),
    ]
}

pub(super) fn appearance(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let menu = p.s.studio.menu.bounded();
    let surface = choice(
        "menu-surface",
        &surface_options(),
        menu.surface,
        |s, v| s.studio.menu.surface = v,
        p.ui,
    );
    let density = choice(
        "menu-spacing",
        &[
            (Density::Compact, t!("density.compact")),
            (Density::Standard, t!("density.standard")),
            (Density::Comfortable, t!("density.comfortable")),
        ],
        menu.density,
        |s, v| s.studio.menu.density = v,
        p.ui,
    );
    let number = |id: &'static str,
                  range: std::ops::RangeInclusive<u8>,
                  value: u8,
                  unit: &str,
                  set: fn(&mut MenuStyle, u8)| {
        let options: Vec<_> = range
            .map(|v| (v, Cow::Owned(format!("{v} {unit}"))))
            .collect();
        choice(
            id,
            &options,
            value,
            move |s, v| set(&mut s.studio.menu, v),
            p.ui,
        )
    };
    let waits: Vec<_> = (100u16..=800)
        .step_by(20)
        .map(|v| (v, Cow::Owned(format!("{v} ms"))))
        .collect();
    let wait = choice(
        "menu-delay",
        &waits,
        p.s.studio.delay_ms.clamp(100, 800),
        |s, v| s.studio.delay_ms = v,
        p.ui,
    );
    div()
        .flex()
        .flex_col()
        .child(card(
            Icon::Theme,
            t!("studio.menu_look"),
            Some(t!("settings.material")),
            surface,
        ))
        .when(menu.surface != MenuSurface::Solid, |d| {
            d.child(sub_row(
                t!("settings.background_opacity"),
                number("menu-opacity", 65..=100, menu.opacity, "%", |m, v| {
                    m.opacity = v;
                }),
            ))
        })
        .child(sub_row(
            t!("studio.radius"),
            number("menu-radius", 0..=20, menu.radius, "px", |m, v| {
                m.radius = v;
            }),
        ))
        .child(sub_row(t!("view.density"), density))
        .child(sub_row(
            t!("view.icon_size"),
            number("menu-icon-size", 12..=24, menu.icon, "px", |m, v| {
                m.icon = v;
            }),
        ))
        .child(sub_row(
            t!("settings.text_size"),
            number("menu-font-size", 11..=20, menu.font, "px", |m, v| {
                m.font = v;
            }),
        ))
        .child(sub_row(t!("studio.delay"), wait))
        .into_any_element()
}

/// The "Open with" programs, one under the other as a page's groups are.
pub(super) fn draw(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let sections = super::super::menuprefs::menu_section(
        p.s,
        &p.panel.app_input,
        (&p.panel.menu_rows, &p.panel.focus),
        p.window,
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap(theme::s_8())
        .children(sections)
        .into_any_element()
}

impl SettingsPanel {
    /// New app path field. Enter adds it (quotes from Explorer's "Copy as path" are stripped), Esc cancels.
    pub(super) fn on_app_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *event == InputEvent::Changed {
            return;
        }
        if *event == InputEvent::Confirm {
            let text = input.read(cx).committed_text();
            let text = text.trim().trim_matches('"').trim().to_string();
            if !text.is_empty() {
                let exe = std::path::PathBuf::from(text);
                input.update(cx, |input, cx| input.set_text("", cx));
                SettingsStore::global(cx).update(cx, |store, cx| {
                    store.update(
                        |st| {
                            if !st.open_with_extra.contains(&exe) {
                                st.open_with_extra.push(exe);
                            }
                        },
                        cx,
                    );
                });
            }
        }
        window.focus(&self.focus, cx);
    }
}
