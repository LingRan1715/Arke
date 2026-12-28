// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The picture tiles of the theme choice, the accent's round swatches, and the radio group they
//! sit in; the setup guide draws the same theme tiles (`welcome.rs`).

use std::borrow::Cow;
use std::rc::Rc;

use gpui::{AnyElement, App, FocusHandle, div, prelude::*, px};

use super::rows::set;
use crate::a11y::A11yExt as _;
use crate::keynav::KeyStop as _;
use crate::settings::{DarkShade, Settings, ThemeMode};
use crate::theme;

/// Colors of a preview tile's mini window.
#[derive(Clone, Copy)]
pub(in crate::workspace) struct TileLook {
    pub(in crate::workspace) frame: gpui::Rgba,
    pub(in crate::workspace) paper: gpui::Rgba,
    /// Selected row label.
    pub(in crate::workspace) ink: gpui::Rgba,
    /// Sidebar and secondary lines.
    pub(in crate::workspace) faint: gpui::Rgba,
    pub(in crate::workspace) accent: gpui::Rgba,
}

impl TileLook {
    /// Current theme with these surfaces (`frame`, `paper`) and accent.
    pub(in crate::workspace) fn current(
        (frame, paper): (gpui::Rgba, gpui::Rgba),
        accent: gpui::Rgba,
    ) -> Self {
        Self {
            frame,
            paper,
            ink: theme::text_muted(),
            faint: theme::text_disabled(),
            accent,
        }
    }

    /// The light theme (`None`) or a dark one, whatever the current one is.
    pub(in crate::workspace) fn mode(dark: Option<DarkShade>) -> Self {
        let look = theme::mode_preview(dark.map(crate::workspace::look::dark_style));
        Self {
            frame: look.frame,
            paper: look.paper,
            ink: look.ink,
            faint: look.ink_faint,
            accent: look.accent,
        }
    }
}

/// A mini window (frame, sidebar, paper with a selected row, text lines and an on switch),
/// `width` wide and as tall as the tile's preview area.
pub(super) fn mini_window(look: TileLook, width: f32) -> gpui::Div {
    let bar = |width: f32, color: gpui::Rgba| {
        div()
            .h(crate::theme::scaled_px(3.))
            .w(px(width))
            .rounded(theme::R_FULL)
            .bg(color)
    };
    div()
        .w(px(width))
        .h_full()
        .flex_none()
        .p(theme::s_6())
        .flex()
        .gap(theme::s_6())
        .bg(look.frame)
        // Sidebar.
        .child(
            div()
                .w(crate::theme::scaled_px(20.))
                .pt(theme::s_4())
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .child(bar(18., look.faint))
                .child(bar(13., look.faint))
                .child(bar(16., look.faint)),
        )
        // Paper: selected row, two text lines, and an on switch in the corner.
        .child(
            div()
                .flex_1()
                .p(theme::s_6())
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .rounded(theme::r_4())
                .bg(look.paper)
                // Selected row: the accent wash, as in the file list.
                .child(
                    div()
                        .flex()
                        .px(theme::s_4())
                        .py(theme::s_2())
                        .rounded(theme::r_4())
                        .bg(gpui::Rgba {
                            a: 0.2,
                            ..look.accent
                        })
                        .child(bar(34., look.ink)),
                )
                .child(bar(42., look.faint))
                .child(bar(28., look.faint))
                .child(
                    div().flex().justify_end().child(
                        div()
                            .w(crate::theme::scaled_px(16.))
                            .h(crate::theme::scaled_px(8.))
                            .rounded(theme::R_FULL)
                            .bg(look.accent),
                    ),
                ),
        )
}

/// Sets what a tile stands for.
pub(super) type Apply = Rc<dyn Fn(&mut Settings)>;

/// Whether a tile group has the focus, and whether by keyboard.
pub(in crate::workspace) type Held = (bool, bool);

/// What picking a tile does, when it is not a setting of its own (the setup guide's choices,
/// held until a step is confirmed).
pub(in crate::workspace) type OnPick = Rc<dyn Fn(&mut App)>;

/// Tiles of one choice (theme, accent, tint), as a Windows radio group: one tab stop, the arrows
/// pick the previous or next tile (round from the last to the first), Home and End the first and
/// last, and a screen reader reads the picked tile as focused (#322).
pub(super) fn radio_group(
    id: &'static str,
    label: Cow<'static, str>,
    focus: &FocusHandle,
    picks: Vec<Apply>,
    selected: Option<usize>,
    tiles: Vec<AnyElement>,
) -> gpui::Stateful<gpui::Div> {
    let picks = picks
        .into_iter()
        .map(|apply| -> OnPick { Rc::new(move |cx: &mut App| set(cx, |s| apply(s))) })
        .collect();
    radio_group_with(id, label, focus, picks, selected, tiles)
}

/// [`radio_group`] whose tiles do `picks` instead of setting a setting each.
pub(in crate::workspace) fn radio_group_with(
    id: &'static str,
    label: Cow<'static, str>,
    focus: &FocusHandle,
    picks: Vec<OnPick>,
    selected: Option<usize>,
    tiles: Vec<AnyElement>,
) -> gpui::Stateful<gpui::Div> {
    let count = picks.len();
    div()
        .id(id)
        .a11y(gpui::Role::RadioGroup, label.into_owned())
        .track_focus(focus)
        .key_stop_plain()
        .on_key_down(move |event: &gpui::KeyDownEvent, _, cx| {
            if event.keystroke.modifiers.modified() || count == 0 {
                return;
            }
            let at = selected.unwrap_or(0);
            let to = match event.keystroke.key.as_str() {
                // None picked yet (a custom color): the first.
                "left" | "up" | "right" | "down" if selected.is_none() => 0,
                "left" | "up" => (at + count - 1) % count,
                "right" | "down" => (at + 1) % count,
                "home" => 0,
                "end" => count - 1,
                _ => return,
            };
            cx.stop_propagation();
            picks[to](cx);
        })
        .flex()
        .flex_wrap()
        .gap(theme::s_8())
        .children(tiles)
}

/// Tile shared by the theme, accent and tint options: `preview` on top (`size` is its width and
/// height), the label below, an accent border when selected.
/// Runs `on_pick` when picked; `(claim, ring)`: read as focused, and showing the
/// keyboard ring (see [`Pick`]).
pub(in crate::workspace) fn tile_with(
    id: (&'static str, usize),
    label: String,
    selected: bool,
    (width, height): (f32, f32),
    preview: AnyElement,
    (claim, ring): (bool, bool),
    on_pick: OnPick,
) -> AnyElement {
    let tile = div()
        .id(id)
        .debug_selector(move || format!("{}-{}", id.0, id.1))
        .a11y_lazy(gpui::Role::RadioButton, || label.clone())
        .aria_toggled(crate::a11y::toggled(selected))
        .when(
            claim,
            gpui::StatefulInteractiveElement::aria_active_descendant,
        )
        .w(px(width))
        .flex()
        .flex_col()
        .rounded(theme::r_8())
        .border_2()
        .overflow_hidden()
        .cursor_pointer()
        .when(selected, |d| d.border_color(theme::signal()))
        .when(!selected, |d| {
            d.border_color(theme::line())
                .hover(|s| s.border_color(theme::line_strong()))
        })
        .child(div().h(px(height)).flex().overflow_hidden().child(preview))
        .child(
            div()
                .h(theme::h_ctl_sm())
                .px(theme::s_6())
                .flex()
                .items_center()
                .justify_center()
                .text_size(theme::fs_12())
                .when(selected, |d| d.font_weight(theme::FW_STRONG))
                .when(!selected, |d| d.text_color(theme::text_muted()))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                ),
        )
        .on_click(move |_, _, cx| on_pick(cx));
    // The keyboard ring: outside the tile, whose preview covers its inside, and in the text color,
    // as the accent already marks the picked tile. The frame is always there (clear when not
    // shown) and its room is taken back with a negative margin, so nothing moves.
    let room = px(4.);
    div()
        .m(-room)
        .p(px(2.))
        .rounded(theme::r_8() + room)
        .border_2()
        .border_color(if ring { theme::text() } else { theme::clear() })
        .child(tile)
        .into_any_element()
}

/// The theme tiles at `size` (preview width and height), which the setup guide draws smaller:
/// Light, Dark, Dark gray and System.
type DraftTheme = Rc<dyn Fn(ThemeMode, Option<DarkShade>, &mut App)>;

pub(in crate::workspace) fn theme_tiles(
    s: &Settings,
    focus: &FocusHandle,
    held: Held,
    size: (f32, f32),
    on_change: DraftTheme,
) -> AnyElement {
    themes(s, focus, held, size, Some(on_change))
}

/// The theme tiles; `shades`: Dark and Dark gray as tiles of their own (the setup guide), else
/// one Dark tile that leaves the dark style as it is.
fn themes(
    s: &Settings,
    focus: &FocusHandle,
    held: Held,
    (width, height): (f32, f32),
    draft: Option<DraftTheme>,
) -> AnyElement {
    let window = |dark: Option<DarkShade>| mini_window(TileLook::mode(dark), width);
    // The dark half shows the right side of the same window, so the two halves line up.
    let half = width / 2.;
    let system = div()
        .flex()
        .child(
            div()
                .w(px(half))
                .h_full()
                .overflow_hidden()
                .child(window(None)),
        )
        .child(
            div()
                .w(px(half))
                .h_full()
                .relative()
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(-half))
                        .child(window(Some(s.dark_shade))),
                ),
        )
        .into_any_element();
    // Dark gray is the dark theme with Arke 0.4's gray; System uses whichever dark was picked last.
    let mut options = vec![(
        ThemeMode::Light,
        None,
        t!("settings.theme_light"),
        window(None).into_any_element(),
    )];
    if draft.is_some() {
        // Pure black is only found in Settings; the guide, opened again later, has it in Dark's
        // place while it is the one in use.
        let black = if s.dark_shade == DarkShade::Pure {
            (DarkShade::Pure, t!("settings.theme_pure_black"))
        } else {
            (DarkShade::Black, t!("settings.theme_dark"))
        };
        for (shade, label) in [black, (DarkShade::Gray, t!("settings.theme_gray"))] {
            options.push((
                ThemeMode::Dark,
                Some(shade),
                label,
                window(Some(shade)).into_any_element(),
            ));
        }
    } else {
        options.push((
            ThemeMode::Dark,
            None,
            t!("settings.theme_dark"),
            window(Some(s.dark_shade)).into_any_element(),
        ));
    }
    options.push((ThemeMode::System, None, t!("settings.theme_system"), system));
    let mut picks = Vec::new();
    let mut at = None;
    let tiles = options
        .into_iter()
        .enumerate()
        .map(|(ix, (mode, shade, label, preview))| {
            let selected = s.theme == mode && shade.is_none_or(|shade| s.dark_shade == shade);
            if selected {
                at = Some(ix);
            }
            let draft = draft.clone();
            let pick: OnPick = Rc::new(move |cx| {
                if let Some(change) = &draft {
                    change(mode, shade, cx);
                } else {
                    set(cx, |st| st.theme = mode);
                }
            });
            picks.push(Rc::clone(&pick));
            tile_with(
                ("theme", ix),
                label.into_owned(),
                selected,
                (width, height),
                preview,
                (held.0 && selected, held.1 && selected),
                pick,
            )
        })
        .collect();
    radio_group_with("theme-tiles", t!("settings.theme"), focus, picks, at, tiles)
        .into_any_element()
}
