// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! A read-only folder inside the guide. The sample stays above the footer, so
//! controls below the fold still have an immediately visible effect.
use arke_core::filetype::FileKind;
use gpui::{AnyElement, Window, div, prelude::*};

use super::{Density, FileIcons, Item, Settings, Step, TabLayout, TileLook, WelcomePage, theme};
use crate::a11y::A11yExt as _;
use crate::explorer::ViewMode;

fn file_name(base: &str, ext: &str, show: bool) -> String {
    if show && !ext.is_empty() {
        format!("{base}.{ext}")
    } else {
        base.to_owned()
    }
}

fn example(
    s: &Settings,
    look: TileLook,
    index: usize,
    name: &str,
    ext: &'static str,
    kind: FileKind,
) -> AnyElement {
    let title = file_name(name, ext, s.show_extensions);
    let detail = s.default_view == ViewMode::Details;
    let gallery = s.default_view == ViewMode::Photos;
    let stacked = gallery || s.default_view == ViewMode::Icons;
    let size = if stacked {
        26. + s.default_icon_size.fraction().sqrt() * 26.
    } else {
        14. + s.default_icon_size.fraction().sqrt() * 6.
    };
    let icon = match s.file_icons {
        FileIcons::Arke => crate::explorer::arke_icon(kind, ext, theme::scaled_px(size)),
        FileIcons::System => crate::explorer::system_icon(kind, ext, theme::scaled_px(size)),
    };
    let gap = match s.density {
        Density::Compact => 1.,
        Density::Standard => 3.,
        Density::Comfortable => 5.,
    };
    let selected = index == 0;
    let hidden = index == 2;
    let key = match index {
        0 => "guide-example-first",
        1 => "guide-example-next",
        _ => "guide-example-hidden",
    };
    div()
        .id(key)
        .debug_selector(move || key.to_owned())
        .a11y_text_only({
            let title = title.clone();
            move || title
        })
        .flex()
        .when(stacked, |d| d.flex_col().justify_center())
        .when(!detail, gpui::Styled::flex_1)
        .min_w_0()
        .overflow_hidden()
        .items_center()
        .rounded(theme::r_4())
        .px(theme::s_8())
        .py(theme::scaled_px(gap))
        .gap(theme::scaled_px(gap + 2.))
        .when(selected, |d| {
            d.bg(theme::blend(look.paper, look.accent, 0.14))
        })
        .when(hidden, |d| d.opacity(0.6))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .when(gallery, |d| {
                    d.w(theme::scaled_px(if selected { 88. } else { 64. }))
                        .bg(look.frame)
                        .rounded(theme::r_4())
                })
                .child(icon),
        )
        .child(div().min_w_0().truncate().child(title))
        .when(detail, |d| {
            d.child(div().flex_1()).child(
                div()
                    .text_color(look.ink)
                    .child(["2.1 MB", "62 KB", "1 KB"][index]),
            )
        })
        .into_any_element()
}

fn examples(s: &Settings, look: TileLook) -> AnyElement {
    let gallery = s.default_view == ViewMode::Photos;
    let columns = s.default_view == ViewMode::Columns;
    let pic = t!("studio.sample_pic");
    let doc = t!("studio.sample_doc");
    let files = div()
        .flex()
        .when(s.default_view == ViewMode::Details || columns, |d| {
            d.flex_col()
        })
        .flex_1()
        .min_w_0()
        .gap(theme::s_2())
        .child(example(s, look, 0, &pic, "png", FileKind::Image))
        .child(if gallery {
            example(s, look, 1, &format!("{pic} 2"), "jpg", FileKind::Image)
        } else {
            example(s, look, 1, &doc, "pdf", FileKind::Pdf)
        })
        .when(s.show_hidden, |d| {
            d.child(if gallery {
                example(s, look, 2, ".cover", "png", FileKind::Image)
            } else {
                example(s, look, 2, ".draft", "pdf", FileKind::Pdf)
            })
        });
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .p(theme::s_6())
        .bg(look.paper)
        .rounded(theme::r_4())
        .items_center()
        .when(columns, |d| {
            d.child(
                div()
                    .max_w(theme::scaled_px(96.))
                    .truncate()
                    .child(t!("place.documents").into_owned())
                    .pr(theme::s_8())
                    .mr(theme::s_8())
                    .border_r_1()
                    .border_color(look.faint),
            )
        })
        .child(files)
        .into_any_element()
}

impl WelcomePage {
    pub(super) fn sample(&self, s: &Settings, window: &Window) -> Option<AnyElement> {
        if !matches!(self.step, Step::Welcome | Step::Habits | Step::Browse) {
            return None;
        }
        let look = self.preview_colors(window);
        let top = s.tab_layout == TabLayout::Horizontal;
        let label = div()
            .flex()
            .gap(theme::s_6())
            .when(!top, |d| d.flex_col().max_w(theme::scaled_px(102.)))
            .min_w_0()
            .child(
                div()
                    .font_weight(theme::FW_STRONG)
                    .truncate()
                    .child(t!("studio.preview").into_owned()),
            )
            .child(
                div()
                    .truncate()
                    .child(Item::View(s.default_view).value().into_owned()),
            );
        let panel = div()
            .id("guide-file-preview")
            .debug_selector(|| "guide-file-preview".to_owned())
            .flex()
            .when(top, gpui::Styled::flex_col)
            .min_w_0()
            .flex_none()
            .mx(theme::s_16())
            .mb(theme::s_8())
            .gap(theme::s_6())
            .text_size(theme::fs_12())
            .text_color(look.ink)
            .bg(look.frame)
            .border_1()
            .border_color(theme::line())
            .rounded(theme::r_8())
            .p(theme::s_8())
            .child(label)
            .child(examples(s, look))
            .into_any_element();
        Some(panel)
    }
}
