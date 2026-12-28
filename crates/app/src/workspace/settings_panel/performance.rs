// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::{
    Page, SettingsPanel,
    colors::mode_options,
    rows::{card, choice, switch_if},
};
use crate::assets::Icon;
use crate::settings::studio::{CacheRelease, Motion};
use gpui::{AnyElement, Context};
use std::borrow::Cow;

pub(super) fn motion_label(motion: Motion) -> Cow<'static, str> {
    match motion {
        Motion::System => t!("settings.theme_system"),
        Motion::Reduced => t!("studio.reduced"),
        Motion::Off => t!("onboarding.off"),
    }
}

pub(super) fn animations(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let options = [Motion::System, Motion::Reduced, Motion::Off].map(|m| (m, motion_label(m)));
    card(
        Icon::Sun,
        t!("studio.motion"),
        Some(t!("studio.motion_help")),
        mode_options(
            p,
            "studio-motion",
            5,
            &options,
            p.s.studio.motion,
            |s, v| s.studio.motion = v,
            t!("studio.motion"),
        ),
    )
}

pub(super) fn window_motion(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let options = [
        (true, t!("settings.theme_system")),
        (false, t!("onboarding.off")),
    ];
    card(
        Icon::Window,
        t!("studio.window_motion"),
        Some(t!("studio.window_motion_tip")),
        mode_options(
            p,
            "window-motion",
            6,
            &options,
            p.s.studio.window_transitions,
            |s, v| s.studio.window_transitions = v,
            t!("studio.window_motion"),
        ),
    )
}

pub(super) fn smooth(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::History,
        t!("studio.smooth"),
        Some(t!("studio.smooth_tip")),
        switch_if(
            p.s.studio.motion == Motion::System,
            "smooth-scroll",
            p.s.studio.smooth,
            |s| s.studio.smooth ^= true,
        ),
    )
}

pub(super) fn release_label(delay: CacheRelease) -> Cow<'static, str> {
    match delay.minutes() {
        None => t!("studio.never"),
        Some(0) => t!("studio.immediate"),
        Some(n) => t!("studio.minutes", n = n),
    }
}

pub(super) fn release(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    use CacheRelease::{Immediate, Never, One, Ten, Thirty};
    let options = [Immediate, One, Ten, Thirty, Never].map(|m| (m, release_label(m)));
    card(
        Icon::Clock,
        t!("studio.release"),
        Some(t!("studio.release_tip")),
        choice(
            "release-cache",
            &options,
            p.s.studio.release,
            |s, v| s.studio.release = v,
            p.ui,
        ),
    )
}

pub(super) fn reveal(
    bounds: gpui::Bounds<gpui::Pixels>,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let prefs = &crate::settings::SettingsStore::global(cx)
        .read(cx)
        .settings
        .studio;
    crate::keynav::show_with_motion(
        bounds,
        window,
        prefs.smooth && prefs.motion == Motion::System,
    );
}
