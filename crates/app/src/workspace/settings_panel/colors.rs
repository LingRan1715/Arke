// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The palette uses the actual saved RGB for each swatch and the theme's contrast-corrected
//! colours in the sample. Only the sample's private state changes when clicking a sample file.
use super::rows::{card, choice_with, expander, readable, set, sub_row, switch};
use super::{
    Page, SettingsEvent, SettingsPanel,
    appearance::{self, CUSTOM, accent_color, accent_label},
    tiles,
};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::components::{Button, ButtonVariant, IconButton};
use crate::keynav::KeyStop as _;
use crate::settings::{Accent, SettingsStore, Tint};
use crate::text_input::{InputEvent, TextInput};
use crate::theme::{self, AccentArea};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, Focusable as _, Window, div, prelude::*, svg,
};
use std::borrow::Cow;
use std::rc::Rc;

#[cfg(windows)]
mod picker;

#[derive(Default)]
pub(super) struct Sample {
    #[cfg(windows)]
    picker: picker::Picker,
    selection: Option<usize>,
    extensions: Option<bool>,
    // Hue is undefined at zero saturation. Preserve the last pick while editing a gray.
    hue: std::cell::Cell<f32>,
}

fn current(p: &Page<'_>) -> Accent {
    p.s.accent_for(theme::is_dark())
}

fn apply(color: u32, cx: &mut App) {
    set(cx, |s| {
        s.pick_accent(theme::is_dark(), Accent::Color(color));
    });
}

pub(super) fn is_grid(rgb: u32) -> bool {
    theme::ACCENT_GRID.iter().any(|row| row.contains(&rgb))
}

pub(super) fn mode_options<T: Copy + PartialEq + 'static>(
    p: &Page<'_>,
    id: &'static str,
    ix: usize,
    options: &[(T, Cow<'static, str>)],
    value: T,
    change: fn(&mut crate::settings::Settings, T),
    title: Cow<'static, str>,
) -> AnyElement {
    let focus = &p.panel.radios[ix];
    let held = focus.is_focused(p.window);
    let selected = options.iter().position(|(v, _)| *v == value);
    let mut actions = Vec::new();
    let entries = options
        .iter()
        .enumerate()
        .map(|(i, (v, label))| {
            let v = *v;
            let active = Some(i) == selected;
            let apply: tiles::Apply = Rc::new(move |s| change(s, v));
            actions.push(Rc::clone(&apply));
            let name = label.to_string();
            crate::components::segment(
                div()
                    .id((id, i))
                    .debug_selector(move || format!("{id}-{i}"))
                    .a11y(gpui::Role::RadioButton, name.clone())
                    .aria_toggled(crate::a11y::toggled(active))
                    .when(
                        held && active,
                        gpui::StatefulInteractiveElement::aria_active_descendant,
                    )
                    .when(held && active && p.window.last_input_was_keyboard(), |d| {
                        d.shadow(theme::focus_ring())
                    })
                    .h(theme::h_ctl_sm())
                    .px(theme::s_8())
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer(),
                active,
                theme::text_muted(),
            )
            .when(active, |d| d.font_weight(theme::FW_STRONG))
            .child(name)
            .on_click(move |_, _, cx| set(cx, |s| apply(s)))
            .into_any_element()
        })
        .collect();
    tiles::radio_group(id, title, focus, actions, selected, entries)
        .gap(theme::s_2())
        .p(theme::s_2())
        .rounded(theme::r_8())
        .bg(theme::segment_track())
        .border_1()
        .border_color(theme::line())
        .into_any_element()
}

pub(super) fn mode(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    use crate::settings::ThemeMode::{Dark, Light, System};
    let options = [System, Light, Dark].map(|mode| (mode, appearance::theme_label(mode)));
    card(
        Icon::Theme,
        t!("settings.theme"),
        None,
        mode_options(
            p,
            "theme",
            0,
            &options,
            p.s.theme,
            |s, v| s.theme = v,
            t!("settings.theme"),
        ),
    )
}

pub(super) fn material(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Window,
        t!("settings.backdrop"),
        None,
        mode_options(
            p,
            "material",
            3,
            &appearance::material_options(),
            p.s.material,
            |s, v| s.material = v,
            t!("settings.backdrop"),
        ),
    )
}

pub(super) fn separate(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Sun,
        t!("studio.separate"),
        Some(t!("studio.separate_hint")),
        switch("separate-accent", p.s.studio.separate, |s| {
            s.studio.separate ^= true;
        }),
    )
}

const AREAS: [(AccentArea, &str); 9] = [
    (AccentArea::Buttons, "studio.buttons"),
    (AccentArea::Navigation, "studio.navigation"),
    (AccentArea::Selection, "studio.selection"),
    (AccentArea::Marquee, "studio.marquee"),
    (AccentArea::Tabs, "studio.tabs"),
    (AccentArea::Menu, "studio.menu"),
    (AccentArea::Path, "studio.path"),
    (AccentArea::Border, "studio.border"),
    (AccentArea::Folders, "studio.folders"),
];

pub(super) fn scope(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let mask = p.s.studio.areas;
    let tint = p.s.tint == Tint::Accent;
    let on = (mask & 511).count_ones() + u32::from(tint);
    let open = p.panel.expanded.contains("accent-areas");
    let mut items = AREAS
        .map(|(area, key)| {
            sub_row(
                t!(key),
                switch(key, mask & area as u16 != 0, move |s| {
                    s.studio.areas ^= area as u16;
                }),
            )
        })
        .into_iter()
        .collect::<Vec<_>>();
    items.insert(
        8,
        sub_row(
            t!("settings.tint"),
            switch("scope-tint", tint, |s| {
                s.tint = if s.tint == Tint::Accent {
                    Tint::None
                } else {
                    Tint::Accent
                };
            }),
        ),
    );
    let two = p.ui.viewport.width >= theme::width_for_text(980.);
    let body = div()
        .flex()
        .flex_wrap()
        .pt(theme::s_8())
        .children(items.into_iter().map(|row| {
            div()
                .w(gpui::relative(if two { 0.5 } else { 1. }))
                .min_w_0()
                .child(row)
        }));
    expander(
        "accent-areas",
        Icon::Accent,
        t!("studio.scope"),
        t!("studio.scope_hint"),
        readable(format!("{on} / 10")),
        open,
        body.into_any_element(),
        cx,
    )
}

fn grid_dot(
    i: usize,
    color: u32,
    name: String,
    active: bool,
    claim: bool,
    ring: bool,
) -> AnyElement {
    div()
        .id(("palette-color", i))
        .debug_selector(move || format!("palette-color-{i}"))
        .a11y(gpui::Role::RadioButton, name.clone())
        .aria_toggled(crate::a11y::toggled(active))
        .when(
            active && claim,
            gpui::StatefulInteractiveElement::aria_active_descendant,
        )
        .flex_1()
        .min_w_0()
        .h(theme::scaled_px(26.))
        .rounded(theme::r_4())
        .p(theme::s_2())
        .cursor_pointer()
        .border_1()
        .border_color(if active {
            theme::text()
        } else {
            theme::clear()
        })
        .when(ring && active, |d| d.shadow(theme::focus_ring()))
        .hover(|d| d.border_color(theme::text_muted()))
        .child(
            div()
                .size_full()
                .rounded(theme::r_4())
                .border_1()
                .border_color(theme::line())
                .bg(theme::swatch_color(color))
                .flex()
                .items_center()
                .justify_center()
                .when(active, |d| {
                    d.child(
                        svg()
                            .path(Icon::Check.path())
                            .size(theme::icon_sm())
                            .text_color(theme::tick_color(color)),
                    )
                }),
        )
        .tooltip(super::super::tooltip(name))
        .on_click(move |_, _, cx| apply(color, cx))
        .into_any_element()
}

fn grid(p: &Page<'_>) -> AnyElement {
    let focus = &p.panel.radios[1];
    let held = focus.is_focused(p.window);
    let active = current(p);
    let color = accent_color(active);
    let at = theme::ACCENT_GRID
        .into_iter()
        .flatten()
        .position(|v| v == color);
    let at = at.unwrap_or(0);
    let rows = theme::ACCENT_GRID
        .into_iter()
        .enumerate()
        .map(|(row, values)| {
            div()
                .flex()
                .gap(theme::s_2())
                .children(values.into_iter().enumerate().map(|(col, value)| {
                    let i = row * 8 + col;
                    let label = if i == at && !matches!(active, Accent::Color(_)) {
                        accent_label(active)
                    } else {
                        Accent::hex(value)
                    };
                    grid_dot(
                        i,
                        value,
                        label,
                        i == at && value == color,
                        held,
                        held && p.window.last_input_was_keyboard(),
                    )
                }))
        });
    div()
        .id("accent-swatches")
        .a11y(gpui::Role::RadioGroup, t!("studio.swatches"))
        .track_focus(focus)
        .key_stop_plain()
        .flex()
        .flex_col()
        .gap(theme::s_2())
        .when(held && !is_grid(color), |d| d.shadow(theme::focus_ring()))
        .on_key_down(move |event: &gpui::KeyDownEvent, _, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let index = match event.keystroke.key.as_str() {
                "left" => (at + 47) % 48,
                "right" => (at + 1) % 48,
                "up" => (at + 40) % 48,
                "down" => (at + 8) % 48,
                "home" => 0,
                "end" => 47,
                _ => return,
            };
            cx.stop_propagation();
            apply(theme::ACCENT_GRID[index / 8][index % 8], cx);
        })
        .children(rows)
        .into_any_element()
}

fn history(title: &'static str, colors: &[u32]) -> Option<AnyElement> {
    if colors.is_empty() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::s_6())
            .child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(readable(t!(title).into_owned())),
            )
            .children(
                colors
                    .iter()
                    .take(24)
                    .copied()
                    .enumerate()
                    .map(|(i, value)| {
                        let name = Accent::hex(value);
                        div()
                            .id((title, i))
                            .a11y(gpui::Role::Button, format!("{} · {name}", t!(title)))
                            .key_stop_plain()
                            .focus(|d| d.shadow(theme::focus_ring()))
                            .tooltip(super::super::tooltip(name))
                            .size(theme::scaled_px(22.))
                            .rounded(theme::r_4())
                            .bg(theme::swatch_color(value))
                            .cursor_pointer()
                            .border_1()
                            .border_color(theme::line())
                            .hover(|s| s.border_color(theme::text()))
                            .on_click(move |_, _, cx| apply(value, cx))
                    }),
            )
            .into_any_element(),
    )
}

fn source(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let actual = current(p);
    let now = match actual {
        Accent::Limen => 0,
        Accent::Windows => 1,
        Accent::Color(color) if is_grid(color) => 2,
        Accent::Color(_) => 3,
    };
    let choices = [
        (0, t!("accent.limen")),
        (1, t!("settings.accent_windows")),
        (2, t!("studio.swatches")),
        (3, t!("settings.custom")),
    ];
    let panel = cx.weak_entity();
    let first =
        p.s.studio
            .recent
            .iter()
            .copied()
            .find(|&v| is_grid(v))
            .unwrap_or(theme::ACCENT_GRID[4][5]);
    choice_with(
        "accent-source",
        &choices,
        now,
        move |ix, cx| {
            let _ = panel.update(cx, |this, cx| {
                this.expanded.remove("accent-fold");
                if ix == 3 {
                    this.expanded.insert(CUSTOM);
                } else {
                    this.expanded.remove(CUSTOM);
                    let accent = match ix {
                        0 => Accent::Limen,
                        1 => Accent::Windows,
                        _ => Accent::Color(first),
                    };
                    set(cx, |s| s.pick_accent(theme::is_dark(), accent));
                }
                cx.notify();
            });
        },
        None,
        p.ui,
    )
}

fn sample_row(
    i: usize,
    name: String,
    icon: Icon,
    tone: gpui::Rgba,
    selected: bool,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    div()
        .id(("sample-file", i))
        .a11y(gpui::Role::Button, name.clone())
        .key_stop_plain()
        .focus(|d| d.shadow(theme::focus_ring()))
        .cursor_pointer()
        .rounded(theme::r_4())
        .h(theme::h_ctl_sm())
        .px(theme::s_8())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .when(selected, |d| d.bg(theme::list_selection(true)))
        .when(!selected, |d| d.hover(|d| d.bg(theme::wash())))
        .child(
            svg()
                .path(icon.path())
                .size(theme::icon())
                .flex_none()
                .text_color(tone),
        )
        .child(div().min_w_0().truncate().flex_1().child(name))
        .when(selected, |d| {
            d.child(
                svg()
                    .path(Icon::Check.path())
                    .size(theme::icon_sm())
                    .text_color(AccentArea::Selection.color()),
            )
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.sample.selection = Some(i);
            cx.notify();
        }))
        .into_any_element()
}

fn sample_chrome() -> (gpui::Div, gpui::Div) {
    let sample_title = t!("place.documents").into_owned();
    let bar = div()
        .h(theme::h_ctl())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .px(theme::s_12())
        .border_b_1()
        .border_color(theme::line())
        .child(svg().path(Icon::Folder.path()).size(theme::icon_sm()))
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .border_b_2()
                .border_color(AccentArea::Tabs.color())
                .child(sample_title),
        )
        .child(div().flex_1())
        .children([Icon::WinMin, Icon::WinMax, Icon::WinClose].map(|icon| {
            svg()
                .path(icon.path())
                .size(theme::icon_sm())
                .text_color(theme::text_subtle())
        }));
    let side = div()
        .flex_none()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(theme::s_2())
        .w(gpui::relative(0.3))
        .border_r_1()
        .border_color(theme::line())
        .p(theme::s_6())
        .children(
            [
                (Icon::KfHome, "home.title"),
                (Icon::Pin, "sidebar.favorites"),
                (Icon::KfDownload, "place.downloads"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (icon, key))| {
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_6())
                    .h(theme::h_ctl_sm())
                    .pl(theme::s_6())
                    .rounded(theme::r_4())
                    .when(i == 0, |d| {
                        d.bg(theme::card())
                            .border_l_2()
                            .border_color(AccentArea::Navigation.color())
                    })
                    .child(svg().path(icon.path()).size(theme::icon_sm()).flex_none())
                    .child(div().truncate().min_w_0().child(t!(key).into_owned()))
            }),
        );
    (bar, side)
}

fn sample_body(
    side: gpui::Div,
    ext: bool,
    selected: usize,
    cx: &mut Context<SettingsPanel>,
) -> gpui::Div {
    let file = |extn| format!("{}{}", t!("studio.sample_doc"), if ext { extn } else { "" });
    let rows = [
        (
            t!("studio.sample_folder").into_owned(),
            Icon::FolderFront,
            theme::folder_colors().0,
        ),
        (file(".docx"), Icon::FileExt, theme::accent_default()),
        (
            format!(
                "{}{}",
                t!("studio.sample_pic"),
                if ext { ".png" } else { "" }
            ),
            Icon::Image,
            theme::swatch_color(theme::ACCENT_GRID[3][6]),
        ),
    ];
    div().flex().child(side).child(
        div()
            .flex_1()
            .min_w_0()
            .bg(theme::paper())
            .flex()
            .flex_col()
            .p(theme::s_6())
            .gap(theme::s_2())
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(i, (name, icon, color))| {
                        sample_row(i, name, icon, color, i == selected, cx)
                    }),
            ),
    )
}

fn sample_footer(ext: bool, selected: usize, cx: &mut Context<SettingsPanel>) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_8())
        .border_t_1()
        .border_color(theme::line())
        .p(theme::s_8())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(readable(t!("studio.sample_ext").into_owned())),
        )
        .child(
            crate::components::Switch::new("sample-extension", ext)
                .label(t!("studio.sample_ext").into_owned())
                .key_stop()
                .on_toggle({
                    let panel = cx.weak_entity();
                    move |on, _, cx| {
                        let _ = panel.update(cx, |this, cx| {
                            this.sample.extensions = Some(on);
                            cx.notify();
                        });
                    }
                }),
        )
        .child(
            Button::new("sample-try", t!("studio.try").into_owned())
                .variant(ButtonVariant::Primary)
                .key_stop()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sample.selection = Some((selected + 1) % 3);
                    cx.notify();
                })),
        )
}

fn sample(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let selected = p.panel.sample.selection.unwrap_or(1);
    let ext = p.panel.sample.extensions.unwrap_or(p.s.show_extensions);
    let active = current(p);
    let code = Accent::hex(accent_color(active));
    let description = match active {
        Accent::Color(_) => code,
        _ => format!("{}   {code}", accent_label(active)),
    };
    let top = div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .child(
            div()
                .size(theme::icon())
                .rounded(theme::r_4())
                .bg(theme::signal()),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .child(readable(description)),
        )
        .child(
            Button::new("sample-return", t!("studio.files").into_owned())
                .variant(ButtonVariant::Quiet)
                .icon(Icon::External)
                .key_stop()
                .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))),
        );
    let (bar, side) = sample_chrome();
    let body = sample_body(side, ext, selected, cx);
    let foot = sample_footer(ext, selected, cx);
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(theme::s_6())
        .child(top)
        .child(
            div()
                .id("sample-view")
                .debug_selector(|| "sample-view".to_owned())
                .text_size(theme::fs_12())
                .rounded(theme::r_8())
                .border_1()
                .bg(theme::frame())
                .border_color(if AccentArea::Border.enabled() {
                    theme::signal_line()
                } else {
                    theme::line()
                })
                .overflow_hidden()
                .child(bar)
                .child(body)
                .child(foot),
        )
        .child(
            div()
                .text_size(theme::fs_12())
                .text_color(theme::text_muted())
                .child(readable(t!("studio.contrast").into_owned())),
        )
        .into_any_element()
}

fn controls(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let rgb = accent_color(current(p));
    let favorite = p.s.studio.swatches.contains(&rgb);
    let open = p.panel.expanded.contains(CUSTOM);
    let user = t!("settings.custom").into_owned();
    let pin = t!("studio.favorite").into_owned();
    let custom = div()
        .id(CUSTOM)
        .debug_selector(|| CUSTOM.to_owned())
        .a11y(gpui::Role::Button, user.clone())
        .a11y_open_close(open, cx.weak_entity(), |this, _, cx| {
            this.toggle_card(CUSTOM, cx);
        })
        .key_stop()
        .cursor_pointer()
        .border_1()
        .border_color(theme::line())
        .rounded(theme::r_4())
        .flex_1()
        .h(theme::h_ctl())
        .flex()
        .items_center()
        .justify_center()
        .gap(theme::s_6())
        .hover(|d| d.bg(theme::wash()))
        .when(open, |d| d.bg(theme::signal_wash()))
        .child(svg().path(Icon::Brush.path()).size(theme::icon_sm()))
        .child(user)
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_card(CUSTOM, cx)));
    div()
        .flex()
        .items_center()
        .gap(theme::s_6())
        .child(custom)
        .child(
            IconButton::new("favorite-color", Icon::Pin, pin.clone())
                .key_stop()
                .selected(favorite)
                .selector("favorite-color")
                .tooltip(super::super::tooltip(pin))
                .disabled(!favorite && p.s.studio.swatches.len() >= 24)
                .on_click(move |_, _, cx| set(cx, |s| s.studio.favorite_color(rgb))),
        )
        .into_any_element()
}

fn accent_header(p: &Page<'_>, folded: bool, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let title = if folded {
        accent_label(current(p))
    } else {
        t!("settings.accent").into_owned()
    };
    let actions = div()
        .flex()
        .items_center()
        .gap(theme::s_4())
        .child(source(p, cx))
        .child(
            IconButton::new("accent-fold", Icon::ChevronRight, title.clone())
                .quiet()
                .key_stop()
                .selected(!folded)
                .selector("accent-fold")
                .tooltip(super::super::tooltip(title))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_card("accent-fold", cx))),
        );
    card(
        Icon::Accent,
        t!("settings.accent"),
        None,
        actions.into_any_element(),
    )
}

pub(super) fn accent(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let folded = p.panel.expanded.contains("accent-fold");
    let head = accent_header(p, folded, cx);
    #[cfg(windows)]
    let pick_target = {
        super::search::keywords(&["eyedropper", "pipette"]);
        let target = super::search::note(&t!("studio.eyedropper"), None);
        super::search::keywords(&[]);
        target
    };
    if folded {
        return head;
    }
    let count = theme::ACCENT_GRID.len() * theme::ACCENT_GRID[0].len();
    let left = div()
        .flex()
        .flex_col()
        .gap(theme::s_6())
        .w(theme::scaled_px(340.))
        .max_w_full()
        .flex_none()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(theme::h_ctl())
                .child(readable(t!("studio.swatches").into_owned()))
                .child(
                    div()
                        .text_color(theme::text_muted())
                        .text_size(theme::fs_12())
                        .child(count.to_string()),
                ),
        )
        .child(grid(p))
        .child(controls(p, cx));
    let wide =
        p.ui.viewport.width >= theme::width_for_text(if p.panel.nav.files { 1320. } else { 1040. });
    let body = div()
        .flex()
        .flex_col()
        .gap(theme::s_12())
        .border_t_1()
        .border_color(theme::line())
        .pl(if wide {
            theme::scaled_px(50.)
        } else {
            theme::s_16()
        })
        .pr(theme::s_16())
        .py(theme::s_12())
        .child(
            div()
                .flex()
                .when(!wide, gpui::Styled::flex_col)
                .gap(theme::s_24())
                .child(left)
                .child(
                    div()
                        .min_w_0()
                        .when(wide, gpui::Styled::flex_1)
                        .child(sample(p, cx)),
                ),
        )
        .when(p.panel.expanded.contains(CUSTOM), |d| {
            let d = d.child(editor(p, cx));
            #[cfg(windows)]
            let d = d.child(super::search::light(p.panel.screen_picker(cx), pick_target));
            d
        })
        .children(history("palette.recent", &p.s.studio.recent))
        .children(history("sidebar.favorites", &p.s.studio.swatches));
    div()
        .flex()
        .flex_col()
        .child(head)
        .child(body)
        .into_any_element()
}

const CHANNELS: [&str; 6] = ["R", "G", "B", "H°", "S%", "V%"];

fn hsv(rgb: u32, keep: f32) -> [f32; 3] {
    let [r, g, b] = [16, 8, 0].map(|n| ((rgb >> n) & 255_u32) as f32 / 255.);
    let value = r.max(g).max(b);
    let delta = value - r.min(g).min(b);
    let h = if delta <= f32::EPSILON {
        keep
    } else {
        let part = if r >= g && r >= b {
            (g - b) / delta
        } else if g >= b {
            (b - r) / delta + 2.
        } else {
            (r - g) / delta + 4.
        };
        (part * 60.).rem_euclid(360.)
    };
    [h, if value > 0. { delta / value } else { 0. }, value]
}

fn rgb([h, s, v]: [f32; 3]) -> u32 {
    let h = h.rem_euclid(360.) / 60.;
    let c = v * s;
    let x = c * (1. - (h % 2. - 1.).abs());
    let m = v - c;
    let [r, g, b] = match h.floor() as u8 {
        0 => [c, x, 0.],
        1 => [x, c, 0.],
        2 => [0., c, x],
        3 => [0., x, c],
        4 => [x, 0., c],
        _ => [c, 0., x],
    }
    .map(|n| ((n + m).clamp(0., 1.) * 255.).round() as u32);
    (r << 16) | (g << 8) | b
}

fn component(rgb: u32, hsv: [f32; 3], channel: usize) -> u32 {
    match channel {
        0..=2 => (rgb >> ((2 - channel) * 8)) & 255,
        3 => hsv[0].round() as u32 % 360,
        _ => (hsv[channel - 3] * 100.).round() as u32,
    }
}

fn replace_channel(old: u32, keep: f32, index: usize, text: &str) -> Option<(u32, f32)> {
    let n = text.trim().parse::<u32>().ok()?;
    match index {
        0..=2 if n <= 255 => {
            let shift = (2 - index) * 8;
            let new = (old & !(255 << shift)) | (n << shift);
            Some((new, hsv(new, keep)[0]))
        }
        3..=5 if n <= if index == 3 { 360 } else { 100 } => {
            let mut channels = hsv(old, keep);
            channels[index - 3] = if index == 3 {
                (n % 360) as f32
            } else {
                n as f32 / 100.
            };
            Some((rgb(channels), channels[0]))
        }
        _ => None,
    }
}

impl SettingsPanel {
    pub(super) fn on_channel(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(i) = self.channels.iter().position(|field| field == input) else {
            return;
        };
        let text = input.read(cx).committed_text();
        let color = accent_color(
            SettingsStore::global(cx)
                .read(cx)
                .settings
                .accent_for(theme::is_dark()),
        );
        if *event != InputEvent::Cancel
            && let Some((new, h)) = replace_channel(color, self.sample.hue.get(), i, &text)
        {
            self.sample.hue.set(h);
            if new != color {
                apply(new, cx);
            }
        }
        if matches!(event, InputEvent::Confirm | InputEvent::Cancel) {
            window.focus(&self.focus, cx);
            self.sync_accent_input(window, cx);
        }
        cx.notify();
    }

    pub(super) fn sync_channels(&self, color: u32, window: &Window, cx: &mut Context<Self>) {
        let channels = hsv(color, self.sample.hue.get());
        self.sample.hue.set(channels[0]);
        for (i, field) in self.channels.iter().enumerate() {
            if field.focus_handle(cx).is_focused(window) {
                continue;
            }
            let text = component(color, channels, i).to_string();
            if field.read(cx).text() != text {
                field.update(cx, |input, cx| input.set_text(text, cx));
            }
        }
    }
}

fn shade_pad([h, s, v]: [f32; 3]) -> AnyElement {
    let bounds = Rc::new(std::cell::Cell::new(gpui::Bounds::<gpui::Pixels>::default()));
    let rect = Rc::clone(&bounds);
    let black = theme::swatch_color(0);
    let white = theme::swatch_color(theme::ACCENT_GRID[0][7]);
    let shade = theme::swatch_color(rgb([h, 1., 1.]));
    let pick = move |at: gpui::Point<gpui::Pixels>, cx: &mut App| {
        let area = bounds.get();
        if area.size.width <= gpui::px(0.) || area.size.height <= gpui::px(0.) {
            return;
        }
        let x = ((at.x - area.origin.x) / area.size.width).clamp(0., 1.);
        let y = ((at.y - area.origin.y) / area.size.height).clamp(0., 1.);
        apply(rgb([h, x, 1. - y]), cx);
    };
    let drag = pick.clone();
    div()
        .id("shade-pad")
        .w_full()
        .h(theme::scaled_px(120.))
        .relative()
        .overflow_hidden()
        .cursor_pointer()
        .rounded(theme::r_8())
        .bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(white, 0.),
            gpui::linear_color_stop(shade, 1.),
        ))
        .child(div().absolute().inset_0().bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(gpui::Rgba { a: 0., ..black }, 0.),
            gpui::linear_color_stop(black, 1.),
        )))
        .child(
            div()
                .absolute()
                .left(gpui::relative(s))
                .top(gpui::relative(1. - v))
                .m(-theme::s_6())
                .size(theme::s_12())
                .rounded(theme::R_FULL)
                .border_2()
                .border_color(white)
                .shadow(theme::elev_thumb()),
        )
        .child(
            gpui::canvas(move |b, _, _| rect.set(b), |_, (), _, _| {})
                .absolute()
                .inset_0(),
        )
        .on_mouse_down(gpui::MouseButton::Left, move |event, _, cx| {
            pick(event.position, cx);
            cx.stop_propagation();
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button == Some(gpui::MouseButton::Left) {
                drag(event.position, cx);
            }
        })
        .into_any_element()
}

fn editor(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let input = &p.panel.accent_input;
    let value = accent_color(current(p));
    let hsv = hsv(value, p.panel.sample.hue.get());
    let valid = Accent::parse_hex(input.read(cx).text()).is_some();
    let code = crate::components::field(input, p.window, cx)
        .debug_selector(|| "accent-code".to_owned())
        .w(theme::width_for_text(110.))
        .h(theme::h_ctl())
        .when(!valid, |d| d.border_color(theme::danger()));
    let fields = p.panel.channels.iter().enumerate().map(|(i, field)| {
        let valid = replace_channel(value, hsv[0], i, field.read(cx).text()).is_some();
        div()
            .flex()
            .items_center()
            .gap(theme::s_4())
            .child(div().w(theme::width_for_text(22.)).child(CHANNELS[i]))
            .child(
                crate::components::field(field, p.window, cx)
                    .debug_selector(move || format!("color-channel-{i}"))
                    .w(theme::width_for_text(56.))
                    .h(theme::h_ctl_sm())
                    .when(!valid, |d| d.border_color(theme::danger())),
            )
    });
    let line = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(theme::s_8())
        .child("HEX")
        .child(code)
        .child(
            div()
                .size(theme::h_ctl())
                .rounded(theme::r_4())
                .border_1()
                .border_color(theme::line())
                .bg(theme::swatch_color(value)),
        );
    let values = div()
        .flex()
        .flex_col()
        .gap(theme::s_12())
        .w(theme::width_for_text(288.))
        .max_w_full()
        .child(line)
        .child(div().flex().flex_wrap().gap(theme::s_8()).children(fields));
    let hues = div()
        .h(theme::s_16())
        .w_full()
        .flex()
        .overflow_hidden()
        .rounded(theme::r_8())
        .children((0..60).map(|i: usize| {
            let h = i as f32 * 6.;
            div()
                .id(("color-hue", i))
                .h_full()
                .flex_1()
                .cursor_pointer()
                .bg(theme::swatch_color(rgb([h, 1., 1.])))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sample.hue.set(h);
                    apply(rgb([h, hsv[1].max(0.01), hsv[2].max(0.01)]), cx);
                    cx.notify();
                }))
        }));
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_16())
        .text_size(theme::fs_12())
        .child(values)
        .child(
            div()
                .flex_1()
                .min_w(theme::scaled_px(200.))
                .max_w_full()
                .flex()
                .flex_col()
                .gap(theme::s_8())
                .child(shade_pad(hsv))
                .child(hues),
        )
        .into_any_element()
}

pub(super) fn channels(cx: &mut Context<SettingsPanel>) -> [Entity<TextInput>; 6] {
    CHANNELS.map(|channel| cx.new(|cx| TextInput::new(channel, cx).key_stop()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swatches_are_unique_and_round_trip() {
        let grid = theme::ACCENT_GRID
            .into_iter()
            .flatten()
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(grid.len(), 48);
        for c in grid {
            assert_eq!(rgb(hsv(c, 0.)), c);
        }
        assert_eq!(hsv(0, 137.)[0], 137.);
    }
    #[test]
    fn channel_edits_are_bounded() {
        assert_eq!(replace_channel(0, 0., 0, "255").unwrap().0, 255 << 16);
        assert_eq!(
            replace_channel(255 << 16, 0., 3, "120").unwrap().0,
            255 << 8
        );
        assert_eq!(replace_channel(0, 0., 2, "256"), None);
        assert_eq!(replace_channel(0, 0., 3, "-1"), None);
        assert_eq!(replace_channel(0, 0., 4, "101"), None);
    }
}
