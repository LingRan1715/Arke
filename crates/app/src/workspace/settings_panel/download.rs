// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Only an explicit save changes the updater. A probe belongs to the exact saved
//! configuration it tested, and never starts a normal update check or a download.
use super::rows::{card, choice, choice_with, set, text_button};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::components::{Button, ButtonVariant, field_frame};
use crate::settings::{Settings, SettingsStore};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;
use crate::update_route::Route;
use gpui::{AnyElement, Context, Entity, Focusable as _, Window, div, prelude::*};
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Direct,
    Mirror,
    Proxy,
}

impl Way {
    fn of(route: &Route) -> Self {
        match route {
            Route::Direct => Self::Direct,
            Route::Prefix(_) => Self::Mirror,
            Route::Proxy(_) => Self::Proxy,
        }
    }
    fn from_text(value: &str) -> Self {
        Route::parse(value).as_ref().map_or_else(
            |_| {
                if value.contains("://") {
                    Self::Mirror
                } else {
                    Self::Proxy
                }
            },
            Self::of,
        )
    }
    fn label(self) -> Cow<'static, str> {
        match self {
            Self::Direct => t!("studio.direct"),
            Self::Mirror => t!("studio.mirror"),
            Self::Proxy => t!("studio.named_proxy"),
        }
    }
    fn valid(self, line: &str) -> bool {
        Route::parse(line).is_ok_and(|parsed| Self::of(&parsed) == self)
    }
}

struct Probe {
    route: String,
    bypass: bool,
    result: Option<bool>,
}
impl Probe {
    fn matches(&self, s: &Settings) -> bool {
        self.route == s.update_route && self.bypass == s.update_without_proxy
    }
}

#[derive(Default)]
pub(super) struct Editor {
    editing: Option<Way>,
    probe: Option<Probe>,
    ticket: usize,
}

pub(super) fn via(s: &Settings) -> Cow<'static, str> {
    Way::from_text(&s.update_route).label()
}
pub(super) fn proxy_label(s: &Settings) -> Cow<'static, str> {
    if s.update_without_proxy {
        t!("studio.no_proxy")
    } else {
        t!("studio.inherit_proxy")
    }
}

impl SettingsPanel {
    fn choose_route(&mut self, way: Option<Way>, cx: &mut Context<Self>) {
        let saved = &SettingsStore::global(cx).read(cx).settings.update_route;
        let value = if way.is_none_or(|kind| kind == Way::from_text(saved)) {
            saved.clone()
        } else {
            String::new()
        };
        self.download.editing = way;
        self.route_input.update(cx, |i, cx| i.set_text(value, cx));
        cx.notify();
    }

    fn finish_route(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        if save && let Some(way) = self.download.editing {
            let text = self.route_input.read(cx).committed_text().trim().to_owned();
            if !way.valid(&text) {
                return;
            }
            set(cx, move |s| s.update_route = text);
            self.download.probe = None;
        }
        self.choose_route(None, cx);
        window.focus(&self.focus, cx);
    }

    pub(super) fn on_route_input(
        &mut self,
        _: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => self.finish_route(true, window, cx),
            InputEvent::Cancel => self.finish_route(false, window, cx),
            InputEvent::Changed => {
                let saved = &SettingsStore::global(cx).read(cx).settings.update_route;
                self.download
                    .editing
                    .get_or_insert_with(|| Way::from_text(saved));
                cx.notify();
            }
        }
    }

    pub(super) fn sync_route(&mut self, window: &Window, cx: &mut Context<Self>) {
        let s = &SettingsStore::global(cx).read(cx).settings;
        if self
            .download
            .probe
            .as_ref()
            .is_some_and(|probe| !probe.matches(s))
        {
            self.download.probe = None;
        }
        if self.download.editing.is_none()
            && !self.route_input.focus_handle(cx).is_focused(window)
            && self.route_input.read(cx).text() != s.update_route
        {
            let text = s.update_route.clone();
            self.route_input.update(cx, |i, cx| i.set_text(text, cx));
        }
    }

    fn probe_route(&mut self, cx: &mut Context<Self>) {
        let settings = SettingsStore::global(cx);
        let s = &settings.read(cx).settings;
        let Ok(route) = Route::parse(&s.update_route) else {
            return;
        };
        if self.download.editing.is_some()
            || self
                .download
                .probe
                .as_ref()
                .is_some_and(|probe| probe.result.is_none())
        {
            return;
        }
        let bypass = s.update_without_proxy;
        self.download.ticket = self.download.ticket.wrapping_add(1);
        let ticket = self.download.ticket;
        self.download.probe = Some(Probe {
            route: s.update_route.clone(),
            bypass,
            result: None,
        });
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let ok = cx
                .background_spawn(async move { crate::update_route::probe(route, bypass) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.download.ticket == ticket
                    && let Some(probe) = &mut this.download.probe
                    && probe.matches(&settings.read(cx).settings)
                {
                    probe.result = Some(ok);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

pub(super) fn route(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let state = &p.panel.download;
    let kind = state
        .editing
        .unwrap_or_else(|| Way::from_text(&p.s.update_route));
    let list = [Way::Direct, Way::Mirror, Way::Proxy].map(|way| (way, way.label()));
    let weak = cx.weak_entity();
    let menu = choice_with(
        "update-route",
        &list,
        kind,
        move |picked, cx| {
            let _ = weak.update(cx, |this, cx| this.choose_route(Some(picked), cx));
        },
        None,
        p.ui,
    );
    let input = &p.panel.route_input;
    let focused = input.focus_handle(cx).is_focused(p.window);
    let value = input.read(cx).committed_text();
    let text = value.trim();
    let valid = kind.valid(text);
    let desc = match kind {
        Way::Direct => None,
        Way::Proxy | Way::Mirror => Some(t!("limen.secure_update")),
    };
    let mut content =
        div()
            .flex()
            .flex_col()
            .child(card(Icon::Globe, t!("update.route"), desc, menu));
    if kind != Way::Direct {
        let hint = match kind {
            Way::Mirror => "https://mirror.example/",
            Way::Proxy => "127.0.0.1:8080",
            Way::Direct => "",
        };
        let error = (!valid && !text.is_empty()).then(|| {
            Route::parse(text).err().map_or_else(
                || t!("update.route_bad").into_owned(),
                |err| err.to_string(),
            )
        });
        let field = div()
            .flex()
            .flex_col()
            .gap(theme::s_4())
            .pl(theme::s_16() + super::rows::icon_col() + theme::s_16())
            .pr(theme::s_16())
            .pb(theme::s_12())
            .child(
                field_frame(focused)
                    .w_full()
                    .debug_selector(|| "route-address".to_owned())
                    .child(input.clone()),
            )
            .child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(if error.is_some() {
                        theme::danger()
                    } else {
                        theme::text_muted()
                    })
                    .child(error.unwrap_or_else(|| hint.to_owned())),
            );
        content = content.child(field);
    }
    content
        .when(state.editing.is_some(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(theme::s_8())
                    .pr(theme::s_16())
                    .pb(theme::s_12())
                    .child(text_button(
                        "cancel-route",
                        t!("confirm.cancel"),
                        cx.listener(|this, _, w, cx| this.finish_route(false, w, cx)),
                    ))
                    .child(
                        Button::new("save-route", t!("owncmd.save").into_owned())
                            .selector("save-route")
                            .variant(ButtonVariant::Primary)
                            .key_stop()
                            .disabled(!valid)
                            .on_click(cx.listener(|this, _, w, cx| this.finish_route(true, w, cx))),
                    ),
            )
        })
        .into_any_element()
}

pub(super) fn proxy(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let fixed = matches!(Route::parse(&p.s.update_route), Ok(Route::Proxy(_)));
    let control = if fixed {
        super::rows::readable(t!("studio.named_proxy").into_owned())
    } else {
        choice(
            "update-proxy",
            &[
                (false, t!("studio.inherit_proxy")),
                (true, t!("studio.no_proxy")),
            ],
            p.s.update_without_proxy,
            |s, bypass| s.update_without_proxy = bypass,
            p.ui,
        )
    };
    card(
        Icon::Lock,
        t!("studio.proxy"),
        fixed.then(|| t!("studio.proxy_set")),
        control,
    )
}

pub(super) fn test_connection(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let state = &p.panel.download;
    let result = state
        .probe
        .as_ref()
        .filter(|q| q.matches(p.s))
        .map(|q| q.result);
    let pending = result == Some(None);
    let desc = match result {
        Some(None) => t!("update.checking"),
        Some(Some(true)) => t!("studio.probe_ok"),
        Some(Some(false)) => t!("studio.probe_bad"),
        None => t!("studio.probe_note"),
    };
    let control = Button::new("test-route", t!("studio.test_route").into_owned())
        .selector("test-route")
        .in_row()
        .key_stop()
        .disabled(pending || state.editing.is_some() || Route::parse(&p.s.update_route).is_err())
        .on_click(cx.listener(|this, _, _, cx| this.probe_route(cx)));
    card(
        Icon::Refresh,
        t!("studio.test_route"),
        Some(desc),
        control.into_any_element(),
    )
}
