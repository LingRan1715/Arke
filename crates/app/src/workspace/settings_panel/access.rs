// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The status of the running copy and its own service, independent of preferences.
//! Never elevate, start an indexer or contact a network location to populate the page.
use gpui::{AnyElement, ClickEvent, Context, div, prelude::*};
use std::borrow::Cow;

use super::{Page, SettingsPanel};
#[cfg(windows)]
use super::{
    registry::PageId,
    rows::{card, icon_col, readable, surface},
};
#[cfg(windows)]
use crate::assets::Icon;
use crate::components::{Button, ButtonSize};
use crate::global_search::{GlobalSearch, ServiceAction};
#[cfg(windows)]
use crate::platform::sys::{self, AccessLevels, ServiceState};
use crate::theme;

#[derive(Default)]
pub(in crate::workspace) struct Access {
    pending: bool,
    refresh_again: bool,
    requested: Option<ServiceAction>,
    outcome: Option<(ServiceAction, bool)>,
    #[cfg(windows)]
    levels: AccessLevels,
    #[cfg(windows)]
    service: ServiceState,
    version: Option<String>,
    accounts: usize,
    #[cfg(windows)]
    folders: sys::FolderStatus,
    installed: bool,
}

fn status(value: Option<bool>, yes: Cow<'static, str>, no: Cow<'static, str>) -> Cow<'static, str> {
    match value {
        Some(true) => yes,
        Some(false) => no,
        None => t!("group.unknown"),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Signal {
    Neutral,
    Normal,
    Attention,
    Active,
}

struct Reading {
    value: Cow<'static, str>,
    signal: Signal,
}

impl Reading {
    fn new(value: Cow<'static, str>, signal: Signal, refreshing: bool) -> Self {
        if refreshing {
            Self {
                value: t!("info.loading"),
                signal: Signal::Neutral,
            }
        } else {
            Self { value, signal }
        }
    }

    fn badge(self, id: &'static str) -> AnyElement {
        let color = match self.signal {
            Signal::Active => theme::synced(),
            Signal::Normal => theme::AccentArea::Navigation.color(),
            Signal::Neutral => theme::text_disabled(),
            Signal::Attention => theme::tag(arke_core::tags::TagColor::Orange),
        };
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .rounded(theme::r_12())
            .px(theme::s_8())
            .py(theme::s_4())
            .flex()
            .items_center()
            .gap(theme::s_6())
            .max_w_full()
            .border_1()
            .border_color(theme::line())
            .bg(theme::paper())
            .text_size(theme::fs_12())
            .child(
                div()
                    .flex_none()
                    .rounded(theme::R_FULL)
                    .size(theme::s_8())
                    .bg(color),
            )
            .child(div().min_w_0().child(readable(self.value.into_owned())))
            .into_any_element()
    }
}

#[cfg(windows)]
fn registration(
    value: Option<arke_core::folder_handler::ownership::Registration>,
    pending: bool,
) -> Reading {
    use arke_core::folder_handler::ownership::Registration;
    let (label, tone) = match value {
        None => (t!("group.unknown"), Signal::Neutral),
        Some(Registration::Absent) => (t!("limen.none"), Signal::Neutral),
        Some(Registration::Partial) => (t!("limen.incomplete"), Signal::Attention),
        Some(Registration::Conflict) => (t!("limen.foreign"), Signal::Attention),
        Some(Registration::Complete) => (t!("limen.owned"), Signal::Active),
    };
    Reading::new(label, tone, pending)
}

impl Access {
    pub(super) fn process_label(&self) -> Cow<'static, str> {
        self.process().value
    }

    #[cfg(windows)]
    pub(super) fn product_line(&self) -> String {
        let [_, _, installed] = self.identity();
        format!(
            "{}  ·  {}  ·  {}",
            installed,
            self.process_label(),
            std::env::consts::ARCH
        )
    }

    #[cfg(not(windows))]
    pub(super) fn product_line(&self) -> String {
        std::env::consts::ARCH.to_owned()
    }

    fn process(&self) -> Reading {
        #[cfg(windows)]
        let level = self.levels.process;
        #[cfg(not(windows))]
        let level = None;
        Reading::new(
            status(level, t!("limen.elevated"), t!("limen.standard")),
            match level {
                Some(true) => Signal::Attention,
                Some(false) => Signal::Normal,
                None => Signal::Neutral,
            },
            self.pending,
        )
    }

    #[cfg(windows)]
    fn service_status(&self) -> Reading {
        let (value, signal) = match self.service {
            ServiceState::Unknown => (t!("group.unknown"), Signal::Neutral),
            ServiceState::Unverified => (t!("limen.foreign"), Signal::Attention),
            ServiceState::OtherAccount => (t!("limen.other_account"), Signal::Attention),
            ServiceState::Missing => (t!("limen.missing"), Signal::Neutral),
            ServiceState::Stopped => (t!("limen.stopped"), Signal::Neutral),
            ServiceState::Pending => (t!("search.service_busy"), Signal::Neutral),
            ServiceState::Running(None) => (t!("limen.incompatible"), Signal::Attention),
            ServiceState::Running(Some(protocol)) => (
                Cow::Owned(format!("{} · IPC v{protocol}", t!("limen.running"))),
                Signal::Active,
            ),
        };
        Reading::new(value, signal, self.pending)
    }

    #[cfg(windows)]
    fn identity(&self) -> [Cow<'static, str>; 3] {
        let mode = if crate::paths::is_portable() {
            t!("studio.portable")
        } else if self.installed {
            t!("limen.machine")
        } else {
            t!("limen.standalone")
        };
        [
            status(
                self.levels.administrator,
                t!("limen.admin"),
                t!("limen.standard"),
            ),
            status(
                self.levels.desktop,
                t!("limen.elevated"),
                t!("limen.standard"),
            ),
            mode,
        ]
        .map(|label| {
            if self.pending {
                t!("info.loading")
            } else {
                label
            }
        })
    }

    #[cfg(windows)]
    fn response(&self) -> Option<Reading> {
        self.folders.responding.map(|alive| {
            let (value, tone) = if alive {
                (t!("limen.running"), Signal::Active)
            } else {
                (t!("limen.incompatible"), Signal::Attention)
            };
            Reading::new(value, tone, self.pending)
        })
    }

    #[cfg(windows)]
    pub(super) fn folder_badge(&self, win_e: bool) -> AnyElement {
        let (actual, id) = if win_e {
            (self.folders.win_e, "registration-win-e")
        } else {
            (self.folders.folders, "registration-folders")
        };
        registration(actual, self.pending).badge(id)
    }

    #[cfg(windows)]
    fn observe() -> Self {
        let (service, version, accounts) = sys::index_observation();
        Self {
            levels: sys::access_levels(),
            folders: sys::read_folder_status(),
            installed: std::env::current_exe().is_ok_and(|exe| sys::machine_install(&exe)),
            service,
            version,
            accounts,
            ..Self::default()
        }
    }

    #[cfg(not(windows))]
    fn observe() -> Self {
        Self::default()
    }

    pub(in crate::workspace) fn refresh<V: 'static>(
        &mut self,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        self.outcome = None;
        if self.pending {
            self.refresh_again = true;
            return;
        }
        self.pending = true;
        let (tx, rx) = flume::bounded(1);
        if cfg!(test) {
            // GPUI tests use a simulated desktop. Keep the update on their executor
            // and don't probe the host's user registrations or service.
            #[cfg(all(test, windows))]
            let observed = {
                let mut sample = Self::default();
                if let Some(fake) = cx.try_global::<crate::global_search::TestIndexService>() {
                    sample.service = fake.state;
                    sample.accounts = usize::from(fake.state != ServiceState::Missing);
                }
                sample
            };
            #[cfg(not(all(test, windows)))]
            let observed = Self::default();
            let _ = tx.send(observed);
        } else {
            crate::explorer::spawn_thread("limen-access", move || {
                let _ = tx.send(Self::observe());
            });
        }
        cx.spawn(async move |this, cx| {
            let read = rx.recv_async().await.unwrap_or_default();
            let _ = this.update(cx, |view, cx| {
                let state = get(view);
                let again = state.refresh_again;
                let (requested, outcome) = (state.requested, state.outcome);
                *state = read;
                if again {
                    state.refresh(cx, get);
                }
                state.requested = requested;
                state.outcome = outcome;
                cx.notify();
            });
        })
        .detach();
    }
    // Refresh both pages when a service action ends, but give feedback only to
    // the page that requested it. A freshly opened guide has no previous error.
    pub(in crate::workspace) fn watch<V: 'static>(
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> Option<gpui::Subscription> {
        let global = GlobalSearch::global(cx)?;
        let mut busy = global.read(cx).service_busy;
        Some(cx.observe(&global, move |view, global, cx| {
            let now = global.read(cx).service_busy;
            if now == busy {
                return;
            }
            busy = now;
            let state = get(view);
            state.outcome = None;
            if !now {
                let result = state.requested.take().zip(global.read(cx).service_result);
                state.refresh(cx, get);
                state.outcome = result;
            }
            cx.notify();
        }))
    }

    #[cfg(windows)]
    fn verified_outcome(&self) -> Option<bool> {
        use ServiceAction::{Install, Remove, Start, Stop};
        if self.pending {
            return None;
        }
        let (action, ok) = self.outcome?;
        let reached = match action {
            // The installer creates a demand-start service. With indexing off it stays stopped.
            Install => matches!(
                self.service,
                ServiceState::Stopped | ServiceState::Running(Some(_))
            ),
            Start => matches!(self.service, ServiceState::Running(Some(_))),
            Stop => self.service == ServiceState::Stopped,
            Remove => self.service == ServiceState::Missing,
        };
        Some(ok && reached)
    }

    pub(super) fn unavailable(&self) -> Option<Cow<'static, str>> {
        #[cfg(windows)]
        match self.service {
            ServiceState::Unknown => return Some(t!("limen.service_unknown")),
            ServiceState::OtherAccount => return Some(t!("limen.other_account")),
            ServiceState::Unverified => return Some(t!("limen.foreign")),
            ServiceState::Pending => return Some(t!("search.service_busy")),
            _ if self.accounts > 1 => return Some(t!("limen.shared")),
            _ => {}
        }
        None
    }

    #[cfg(windows)]
    fn actions(&self) -> Vec<ServiceAction> {
        use ServiceAction::{Install, Remove, Start, Stop};
        if self.pending {
            return vec![];
        }
        [Start, Stop, Install, Remove]
            .into_iter()
            .filter(|action| action.available(self.service, self.accounts))
            .collect()
    }
}

impl SettingsPanel {
    #[cfg(all(test, windows))]
    pub(crate) fn use_test_index_service(&mut self, cx: &mut Context<Self>) {
        self.access.service = ServiceState::Running(Some(2));
        self.access.accounts = 1;
        self.access.pending = false;
        cx.notify();
    }
    pub(super) fn read_access(&mut self, cx: &mut Context<Self>) {
        self.access.refresh(cx, |view| &mut view.access);
    }
}

#[cfg(windows)]
fn runtime(state: &Access) -> AnyElement {
    let info = [
        t!("limen.account"),
        t!("limen.shell"),
        t!("studio.installation"),
    ]
    .into_iter()
    .zip(state.identity())
    .map(|(label, value)| {
        div()
            .flex()
            .flex_col()
            .gap(theme::s_4())
            .min_w(theme::width_for_text(112.))
            .child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(readable(label.into_owned())),
            )
            .child(readable(value.into_owned()))
    });
    surface(
        div()
            .flex()
            .flex_col()
            .child(card(
                Icon::Lock,
                t!("studio.runtime"),
                Some(t!("studio.on_demand")),
                state.process().badge("runtime-access"),
            ))
            .child(
                div()
                    .border_t_1()
                    .border_color(theme::line())
                    .pl(theme::s_16() + icon_col() + theme::s_16())
                    .pr(theme::s_16())
                    .py(theme::s_12())
                    .flex()
                    .flex_wrap()
                    .gap(theme::s_16())
                    .children(info),
            )
            .into_any_element(),
    )
}

#[cfg(windows)]
fn service_control<V: 'static>(
    state: &Access,
    action: ServiceAction,
    old: bool,
    cx: &Context<V>,
    get: fn(&mut V) -> &mut Access,
    focus: &gpui::FocusHandle,
) -> AnyElement {
    let (label, id) = match action {
        ServiceAction::Install if state.accounts == 0 => {
            (t!("settings.service_install"), "access-install")
        }
        ServiceAction::Install if old => (t!("settings.service_update"), "search-service-update"),
        ServiceAction::Install => (t!("settings.takeover_admin_fix"), "access-repair"),
        ServiceAction::Remove => (t!("settings.service_remove"), "access-remove"),
        ServiceAction::Start => (t!("limen.start_service"), "access-start"),
        ServiceAction::Stop => (t!("props.stop"), "access-stop"),
    };
    let focus = focus.clone();
    Button::new(id, label.into_owned())
        .size(ButtonSize::Regular)
        .key_stop()
        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
            let state = get(view);
            if !state.actions().contains(&action) {
                return;
            }
            if let Some(global) = GlobalSearch::global(cx) {
                global.update(cx, |service, cx| {
                    if !service.service_busy {
                        service.manage_service(action, cx);
                        if service.service_busy {
                            state.requested = Some(action);
                            // The action is removed while busy and may not be valid afterwards.
                            window.focus(&focus, cx);
                        } else {
                            state.outcome = Some((action, false));
                        }
                    }
                });
                cx.notify();
            }
        }))
        .into_any_element()
}

#[cfg(windows)]
fn service_note(state: &Access, busy: bool, old: bool, outcome: Option<bool>) -> Cow<'static, str> {
    if crate::paths::is_portable() {
        t!("limen.portable")
    } else if busy {
        t!("search.service_busy")
    } else if state.pending {
        t!("info.loading")
    } else if let Some(reason) = state.unavailable() {
        reason
    } else if outcome == Some(false) {
        t!("limen.denied")
    } else if old {
        t!("settings.service_outdated")
    } else if outcome == Some(true) {
        t!("limen.granted")
    } else {
        t!("settings.service_desc")
    }
}

#[cfg(windows)]
fn service_card<V: 'static>(
    state: &Access,
    cx: &Context<V>,
    get: fn(&mut V) -> &mut Access,
    focus: &gpui::FocusHandle,
) -> AnyElement {
    let global = GlobalSearch::global(cx);
    let service = global.as_ref().map(|g| g.read(cx));
    let busy = service.is_some_and(|s| s.service_busy);
    let outcome = state.verified_outcome();
    let old = service.is_some_and(|s| s.service_outdated.is_some());
    let mut buttons = vec![
        Button::new("access-refresh", t!("nav.refresh").into_owned())
            .icon(Icon::Refresh)
            .size(ButtonSize::Regular)
            .key_stop()
            .disabled(state.pending || busy)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                get(view).refresh(cx, get);
                cx.notify();
            }))
            .into_any_element(),
    ];
    if service.is_some()
        && !busy
        && !crate::paths::is_portable()
        && !crate::global_search::service_from_config()
    {
        for action in state.actions() {
            buttons.push(service_control(state, action, old, cx, get, focus));
        }
    }
    let note = service_note(state, busy, old, outcome);
    let version = if state.pending {
        None
    } else {
        state.version.as_deref()
    };
    let details = version.map_or_else(|| "LimenIndex".to_owned(), |v| format!("LimenIndex · {v}"));
    let badge = if busy {
        Reading::new(t!("search.service_busy"), Signal::Neutral, false)
    } else {
        state.service_status()
    };
    surface(
        div()
            .flex()
            .flex_col()
            .child(card(
                Icon::Search,
                t!("studio.service"),
                Some(t!("studio.optional_index")),
                badge.badge("index-status"),
            ))
            .child(
                div()
                    .border_t_1()
                    .border_color(theme::line())
                    .pl(theme::s_16() + icon_col() + theme::s_16())
                    .pr(theme::s_16())
                    .py(theme::s_12())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_12())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme::s_4())
                            .min_w(theme::width_for_text(150.))
                            .flex_1()
                            .child(readable(details))
                            .child(
                                div()
                                    .text_size(theme::fs_12())
                                    .text_color(theme::text_muted())
                                    .debug_selector(move || match outcome {
                                        Some(true) => "service-complete".into(),
                                        Some(false) => "service-failed".into(),
                                        None => "service-note".into(),
                                    })
                                    .child(readable(note.into_owned())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(theme::s_8())
                            .children(buttons),
                    ),
            )
            .into_any_element(),
    )
}

#[cfg(windows)]
fn connections(state: &Access, open: AnyElement) -> AnyElement {
    let routes = [
        (t!("limen.registration"), Some(state.folder_badge(false))),
        (
            t!("limen.win_e_registration"),
            Some(state.folder_badge(true)),
        ),
        (
            t!("limen.receiver"),
            state.response().map(|v| v.badge("folder-receiver")),
        ),
    ];
    surface(
        div()
            .flex()
            .flex_col()
            .child(card(
                Icon::WindowStart,
                t!("studio.routes"),
                Some(t!("studio.routes_help")),
                open,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(theme::s_12())
                    .border_t_1()
                    .border_color(theme::line())
                    .children(routes.into_iter().filter_map(|(label, badge)| {
                        badge.map(|b| super::rows::sub_row(label, b))
                    })),
            )
            .into_any_element(),
    )
}
#[cfg(windows)]
impl Access {
    pub(in crate::workspace) fn cards<V: 'static>(
        &self,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
        focus: &gpui::FocusHandle,
        open: AnyElement,
    ) -> AnyElement {
        div()
            .id("limen-access")
            .debug_selector(|| "limen-access".to_owned())
            .flex()
            .flex_col()
            .gap(theme::s_8())
            .text_size(theme::fs_13())
            .child(runtime(self))
            .child(service_card(self, cx, get, focus))
            .child(connections(self, open))
            .into_any_element()
    }
}

#[cfg(windows)]
pub(super) fn draw(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let open = super::rows::text_button(
        "open-integration",
        t!("settings.page_integration"),
        cx.listener(|this, _, _, cx| this.show_category(PageId::Integration.ix(), cx)),
    );
    p.panel
        .access
        .cards(cx, |view| &mut view.access, &p.panel.focus, open)
}

#[cfg(not(windows))]
pub(super) fn draw(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    div().into_any_element()
}

#[cfg(windows)]
pub(super) fn search_link(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let state = &p.panel.access;
    let open = super::rows::text_button(
        "search-service",
        t!("limen.access"),
        cx.listener(|this, _, _, cx| this.show_category(PageId::Permissions.ix(), cx)),
    );
    card(
        Icon::Bolt,
        t!("settings.service"),
        Some(t!("studio.optional_index")),
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::s_8())
            .child(state.service_status().badge("index-summary"))
            .child(open)
            .into_any_element(),
    )
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn refreshing_keeps_the_permission_rows_but_disables_stale_actions() {
        let mut state = Access {
            service: ServiceState::Stopped,
            version: Some("1.2.0".into()),
            accounts: 1,
            ..Access::default()
        };
        assert_eq!(state.service_status().value, t!("limen.stopped"));
        assert!(state.actions().contains(&ServiceAction::Start));
        state.pending = true;
        assert_eq!(state.service_status().value, t!("info.loading"));
        assert_eq!(state.process_label(), t!("info.loading"));
        assert_eq!(
            state.identity(),
            std::array::from_fn(|_| t!("info.loading"))
        );
        assert!(state.actions().is_empty());
    }

    #[test]
    fn unknown_owner_and_shared_service_cannot_be_removed_or_stopped() {
        let mut status = Access::default();
        assert!(status.actions().is_empty());
        status.service = ServiceState::Unverified;
        assert!(status.actions().is_empty());
        status.service = ServiceState::OtherAccount;
        status.accounts = 1;
        assert!(status.actions().is_empty());
        assert_eq!(status.service_status().value, t!("limen.other_account"));
        status.service = ServiceState::Running(Some(2));
        status.accounts = 0;
        assert!(status.actions().is_empty());
        status.accounts = 2;
        assert!(status.actions().is_empty());
        status.accounts = 1;
        assert!(status.actions().contains(&ServiceAction::Stop));
        status.service = ServiceState::Stopped;
        assert!(status.actions().contains(&ServiceAction::Start));
        status.service = ServiceState::Missing;
        assert_eq!(status.actions(), vec![ServiceAction::Install]);
    }

    #[test]
    fn a_partial_route_and_an_unresponsive_copy_are_not_shown_as_working() {
        use arke_core::folder_handler::ownership::Registration;
        let profile = Access {
            folders: sys::FolderStatus {
                folders: Some(Registration::Partial),
                win_e: Some(Registration::Complete),
                responding: Some(false),
            },
            ..Access::default()
        };
        assert_eq!(
            registration(profile.folders.folders, false).value,
            t!("limen.incomplete")
        );
        assert_eq!(
            registration(profile.folders.win_e, false).value,
            t!("limen.owned")
        );
        assert_eq!(profile.response().unwrap().value, t!("limen.incompatible"));
    }

    #[test]
    fn filtered_administrator_and_unknown_desktop_are_never_conflated() {
        let status = Access {
            levels: AccessLevels {
                administrator: Some(true),
                process: Some(false),
                desktop: None,
            },
            service: ServiceState::Running(None),
            ..Access::default()
        };
        let [account, desktop, _] = status.identity();
        assert_eq!(account, t!("limen.admin"));
        assert_eq!(status.process_label(), t!("limen.standard"));
        assert_eq!(desktop, t!("group.unknown"));
        assert_eq!(status.service_status().value, t!("limen.incompatible"));
    }

    #[test]
    fn service_feedback_requires_a_local_request_and_a_fresh_matching_observation() {
        use ServiceAction::{Install, Remove, Start, Stop};
        let mut status = Access::default();
        assert_eq!(status.verified_outcome(), None);
        for (action, expected) in [
            (Install, ServiceState::Running(Some(2))),
            (Start, ServiceState::Running(Some(2))),
            (Stop, ServiceState::Stopped),
            (Remove, ServiceState::Missing),
        ] {
            status.service = ServiceState::Unknown;
            status.outcome = Some((action, true));
            assert_eq!(status.verified_outcome(), Some(false));
            status.pending = true;
            status.service = expected;
            assert_eq!(status.verified_outcome(), None);
            status.pending = false;
            assert_eq!(status.verified_outcome(), Some(true));
            status.outcome = Some((action, false));
            assert_eq!(status.verified_outcome(), Some(false));
        }
    }
}
