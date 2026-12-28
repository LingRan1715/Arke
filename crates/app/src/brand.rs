// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Limen's mark in the sidebar and on the About page.
//!
//! The PNGs preserve both black and white across themes. The asset names
//! stay compatible with the icon generator (`cargo run -p genicon -- --windows`).

use std::sync::{Arc, LazyLock};

use gpui::{AnyElement, Image, ImageFormat, IntoElement, ParentElement, Styled, div, img};

use crate::theme;

static SMALL: LazyLock<Arc<Image>> =
    LazyLock::new(|| png(include_bytes!("../assets/brand/arke-32.png")));
static LARGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| png(include_bytes!("../assets/brand/arke-96.png")));

fn png(bytes: &'static [u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

/// Sidebar mark: 16 px, centered on the sidebar's icon column (the Home row and the tree icons
/// below it), with a little more room before the back button than between the nav buttons.
pub(crate) fn sidebar_mark() -> impl IntoElement {
    div()
        .flex_none()
        .ml(theme::s_4())
        .mr(theme::s_8())
        .child(img(SMALL.clone()).size(theme::icon()))
}

pub(crate) fn release_mark() -> AnyElement {
    img(LARGE.clone())
        .size(theme::scaled_px(38.))
        .flex_none()
        .into_any_element()
}

/// About page mark, shown next to the app name and version.
pub(crate) fn about_mark() -> AnyElement {
    img(LARGE.clone())
        .size(crate::theme::scaled_px(62.))
        .flex_none()
        .into_any_element()
}
