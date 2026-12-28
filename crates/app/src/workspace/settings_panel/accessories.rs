// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::rows::{card, choice, switch, text_button};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::settings::studio::{PanelMode, TrayAction, TrayOpen};
use gpui::{AnyElement, Context};
use std::borrow::Cow;

pub(super) fn preview_keys(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let key = crate::commands::key_now("quick_look", cx)
        .unwrap_or_else(|| t!("shortcuts.none").into_owned());
    card(
        Icon::Bolt,
        t!("studio.preview_keys"),
        Some(Cow::Owned(key)),
        text_button(
            "edit-preview-key",
            t!("shortcuts.change"),
            cx.listener(|this, _, _, cx| {
                this.show_preview_key(cx);
            }),
        ),
    )
}

pub(super) fn options_from_tray() -> [(TrayOpen, Cow<'static, str>); 3] {
    [
        (TrayOpen::Restore, t!("studio.restore_window")),
        (TrayOpen::Home, t!("home.title")),
        (TrayOpen::NewTab, t!("sidebar.new_tab")),
    ]
}

pub(super) fn from_tray(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Window,
        t!("studio.tray_route"),
        None,
        choice(
            "tray-reopen",
            &options_from_tray(),
            p.s.studio.components.from_tray,
            |s, v| s.studio.components.from_tray = v,
            p.ui,
        ),
    )
}

pub(super) fn options_tray_action() -> [(TrayAction, Cow<'static, str>); 3] {
    [
        (TrayAction::Window, t!("tray.open")),
        (TrayAction::Transfers, t!("studio.transfers")),
        (TrayAction::Places, t!("sidebar.favorites")),
    ]
}

pub(super) fn tray_action(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Tray,
        t!("studio.tray_click"),
        None,
        choice(
            "tray-click",
            &options_tray_action(),
            p.s.studio.components.tray_action,
            |s, v| s.studio.components.tray_action = v,
            p.ui,
        ),
    )
}

pub(super) fn summary(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Info,
        t!("studio.tray_hover"),
        None,
        switch("tray-summary", p.s.studio.components.summary, |s| {
            s.studio.components.summary ^= true;
        }),
    )
}

pub(super) fn options_interval() -> [(u8, Cow<'static, str>); 4] {
    [
        (1, Cow::Owned(format!("{} s", 1))),
        (5, Cow::Owned(format!("{} s", 5))),
        (10, Cow::Owned(format!("{} s", 10))),
        (30, Cow::Owned(format!("{} s", 30))),
    ]
}

pub(super) fn interval(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Clock,
        t!("studio.tray_period"),
        None,
        choice(
            "tray-period",
            &options_interval(),
            p.s.studio.components.interval,
            |s, v| s.studio.components.interval = v,
            p.ui,
        ),
    )
}

pub(super) fn options_panel() -> [(PanelMode, Cow<'static, str>); 3] {
    [
        (PanelMode::Activity, t!("studio.active_only")),
        (PanelMode::Always, t!("studio.always")),
        (PanelMode::Manual, t!("studio.manual")),
    ]
}

pub(super) fn panel(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Copy,
        t!("studio.panel_mode"),
        None,
        choice(
            "transfer-panel",
            &options_panel(),
            p.s.studio.components.panel,
            |s, v| s.studio.components.panel = v,
            p.ui,
        ),
    )
}

pub(super) fn compact(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::ViewList,
        t!("studio.compact"),
        None,
        switch("transfer-compact", p.s.studio.components.compact, |s| {
            s.studio.components.compact ^= true;
        }),
    )
}

pub(super) fn speed(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Bolt,
        t!("studio.speed"),
        None,
        switch("transfer-speed", p.s.studio.components.speed, |s| {
            s.studio.components.speed ^= true;
        }),
    )
}

pub(super) fn eta(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Clock,
        t!("studio.eta"),
        None,
        switch("transfer-eta", p.s.studio.components.eta, |s| {
            s.studio.components.eta ^= true;
        }),
    )
}

pub(super) fn notify(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Tray,
        t!("studio.notify_job"),
        None,
        switch("transfer-notify", p.s.studio.components.notify, |s| {
            s.studio.components.notify ^= true;
        }),
    )
}

pub(super) fn taskbar(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Window,
        t!("studio.progress"),
        None,
        switch("taskbar-progress", p.s.studio.components.taskbar, |s| {
            s.studio.components.taskbar ^= true;
        }),
    )
}

pub(super) fn preview(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Preview,
        t!("studio.quick"),
        None,
        switch("quick-preview", p.s.studio.components.preview, |s| {
            s.studio.components.preview ^= true;
        }),
    )
}

pub(super) fn media(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Image,
        t!("studio.media"),
        None,
        switch("preview-media", p.s.studio.components.media, |s| {
            s.studio.components.media ^= true;
        }),
    )
}

pub(super) fn text(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::FileExt,
        t!("studio.documents"),
        None,
        switch("preview-text", p.s.studio.components.text, |s| {
            s.studio.components.text ^= true;
        }),
    )
}

pub(super) fn archives(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Zip,
        t!("studio.archive_list"),
        None,
        switch("preview-archives", p.s.studio.components.archives, |s| {
            s.studio.components.archives ^= true;
        }),
    )
}

pub(super) fn allow_external(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Window,
        t!("studio.custom_viewer"),
        None,
        switch(
            "preview-program",
            p.s.studio.components.allow_external,
            |s| s.studio.components.allow_external ^= true,
        ),
    )
}

pub(super) fn send_selection(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Bolt,
        t!("studio.send_change"),
        None,
        switch(
            "preview-notify",
            p.s.studio.components.send_selection,
            |s| s.studio.components.send_selection ^= true,
        ),
    )
}
