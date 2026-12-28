// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use gpui::{AnyElement, App, Context, SharedString, div, prelude::*};
use std::borrow::Cow;

use super::{
    Page, SettingsPanel,
    rows::{card, choice_with, readable, set, sub_row, switch, text_button},
};
use crate::assets::Icon;
use crate::components::{Button, Switch};
use crate::search_history::SearchHistory;
use crate::settings::SettingsStore;
use crate::theme;

#[derive(Default)]
pub(super) struct Editor {
    clearing: Option<[bool; 4]>,
    undo: Option<Cleared>,
    limits: Option<(u16, u16)>,
}

pub(super) fn record(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::History,
        t!("studio.record"),
        Some(t!("studio.history_tip")),
        switch("record-history", p.s.studio.history.recording, |s| {
            s.studio.history.recording ^= true;
        }),
    )
}

pub(super) fn files(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row(
        t!("studio.file_rank"),
        super::rows::switch_if(
            p.s.studio.history.recording,
            "rank-files",
            p.s.studio.history.files,
            |s| s.studio.history.files ^= true,
        ),
    )
}

pub(super) fn terms(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Search,
        t!("studio.terms"),
        Some(t!("studio.terms_tip")),
        super::rows::switch_if(
            p.s.studio.history.recording,
            "keep-terms",
            p.s.studio.history.terms,
            |s| s.studio.history.terms ^= true,
        ),
    )
}

pub(super) fn when(days: u16) -> Cow<'static, str> {
    if days == 0 {
        t!("studio.time_free")
    } else {
        t!("studio.days", n = days)
    }
}

pub(super) fn sizes(limit: u16) -> Cow<'static, str> {
    t!("studio.entries", n = limit)
}

pub(super) fn limits(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let config = p.s.studio.history;
    let current = (config.days, config.limit);
    let (days, limit) = p.panel.history.limits.unwrap_or(current);
    let weak = cx.weak_entity();
    let day_options = [0, 7, 30, 90].map(|d| (d, when(d)));
    let time = choice_with(
        "history-days",
        &day_options,
        days,
        move |value, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.history.limits = Some((value, limit));
                cx.notify();
            });
        },
        None,
        p.ui,
    );
    let weak = cx.weak_entity();
    let options = [100, 250, 500].map(|n| (n, sizes(n)));
    let count = choice_with(
        "history-count",
        &options,
        limit,
        move |value, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.history.limits = Some((days, value));
                cx.notify();
            });
        },
        None,
        p.ui,
    );
    let controls = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_8())
        .when(crate::a11y::active(), |d| {
            d.child(crate::a11y::described_scope(
                t!("studio.limit_age").into_owned().into(),
                None,
            ))
        })
        .child(super::rows::readable(t!("studio.limit_age").into_owned()))
        .child(time)
        .when(crate::a11y::active(), |d| {
            d.child(crate::a11y::end_label_scope())
                .child(crate::a11y::described_scope(
                    t!("studio.limit_count").into_owned().into(),
                    None,
                ))
        })
        .child(super::rows::readable(t!("studio.limit_count").into_owned()))
        .child(count)
        .when(crate::a11y::active(), |d| {
            d.child(crate::a11y::end_label_scope())
        })
        .when(current != (days, limit), |d| {
            d.child(text_button(
                "discard-limits",
                t!("confirm.cancel"),
                cx.listener(|this, _, _, cx| {
                    this.history.limits = None;
                    cx.notify();
                }),
            ))
            .child(
                Button::new("keep-limits", t!("owncmd.save").into_owned())
                    .selector("keep-limits")
                    .key_stop()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.history.limits = None;
                        set(cx, move |s| {
                            s.studio.history.days = days;
                            s.studio.history.limit = limit;
                        });
                    })),
            )
        });
    super::rows::row_over(
        Icon::Clock,
        t!("studio.keep_history"),
        Some(t!("studio.keep_tip")),
        None,
        controls.into_any_element(),
    )
}

/// This buffer belongs to the open page only. A newer clear invalidates it
/// across windows. Neither the settings file nor session storage contains it.
struct Cleared {
    revision: u64,
    folders: Vec<std::path::PathBuf>,
    ranks: Option<arke_core::frecency::Frecency>,
    terms: Vec<String>,
    commands: Vec<String>,
}

impl Cleared {
    fn restore(self, cx: &mut App) {
        let state = SettingsStore::global(cx).read(cx).state.clone();
        if self.revision != state.history_clear() {
            return;
        }
        if let Some(ranks) = self.ranks {
            SearchHistory::global(cx).update(cx, |store, cx| store.restore(ranks, cx));
        }
        // Replay intervening activity newest last, using the normal caps and deduplication.
        if !self.commands.is_empty() {
            set(cx, |s| {
                let new = std::mem::replace(&mut s.recent_commands, self.commands);
                for command in new.iter().rev() {
                    crate::commands::remember(&mut s.recent_commands, command);
                }
            });
        }
        if !self.folders.is_empty() || !self.terms.is_empty() {
            state.change(|s| {
                if !self.folders.is_empty() {
                    let new = std::mem::replace(&mut s.recent, self.folders);
                    for path in new.iter().rev() {
                        s.remember(path, true);
                    }
                }
                if !self.terms.is_empty() {
                    let new = std::mem::replace(&mut s.terms, self.terms);
                    for term in new.iter().rev() {
                        s.remember_term(term);
                    }
                }
            });
            crate::session_state::save_soon(cx);
        }
    }
}

fn clear(picked: [bool; 4], cx: &mut Context<SettingsPanel>) -> Option<Cleared> {
    let [folders, files, terms, commands] = picked;
    let ranking = SearchHistory::global(cx);
    let store = SettingsStore::global(cx);
    if !store.read(cx).is_loaded() || (files && !ranking.read(cx).is_loaded()) {
        return None;
    }
    let state = store.read(cx).state.clone();
    let revision = state.begin_history_clear();
    let mut removed = Cleared {
        revision,
        folders: vec![],
        ranks: files.then(|| ranking.update(cx, SearchHistory::take_for_undo)),
        terms: vec![],
        commands: vec![],
    };
    if commands {
        set(cx, |s| {
            removed.commands = std::mem::take(&mut s.recent_commands);
        });
    }
    if folders || terms {
        state.change(|s| {
            if folders {
                removed.folders = std::mem::take(&mut s.recent);
            }
            if terms {
                removed.terms = std::mem::take(&mut s.terms);
            }
        });
        crate::session_state::save_soon(cx);
    }
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(8))
            .await;
        let _ = this.update(cx, |this, cx| {
            if this
                .history
                .undo
                .as_ref()
                .is_some_and(|u| u.revision == revision)
            {
                this.history.undo = None;
                cx.notify();
            }
        });
    })
    .detach();
    Some(removed)
}

fn undo(cx: &mut Context<SettingsPanel>) -> AnyElement {
    Button::new("history-undo", t!("settings.reset_undo").into_owned())
        .selector("history-undo")
        .key_stop()
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(undo) = this.history.undo.take() {
                undo.restore(cx);
            }
            cx.notify();
        }))
        .into_any_element()
}

fn clear_action(
    choosing: Option<[bool; 4]>,
    total: usize,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    if let Some(items) = choosing {
        let cancel = text_button(
            "history-cancel",
            t!("confirm.cancel"),
            cx.listener(|this, _, _, cx| {
                this.history.clearing = None;
                cx.notify();
            }),
        );
        let confirm = Button::new(
            "history-confirm",
            t!("settings.search_history_clear").into_owned(),
        )
        .key_stop()
        .selector("history-confirm")
        .disabled(!items.contains(&true))
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(selection) = this.history.clearing.take() {
                this.history.undo = clear(selection, cx);
            }
            cx.notify();
        }));
        super::rows::two_controls(cancel, theme::s_8(), confirm.into_any_element())
    } else {
        Button::new(
            "history-review",
            t!("settings.search_history_clear").into_owned(),
        )
        .key_stop()
        .disabled(total == 0)
        .selector("history-review")
        .on_click(cx.listener(|this, _, _, cx| {
            this.history.clearing = Some([false; 4]);
            cx.notify();
        }))
        .into_any_element()
    }
}

fn counts(p: &Page<'_>, cx: &mut App) -> [usize; 4] {
    let local = SettingsStore::global(cx);
    let (folders, terms) = {
        let state = local.read(cx).state.get();
        (state.recent.len(), state.terms.len())
    };
    let ranking = SearchHistory::global(cx);
    let ranked = if ranking.read(cx).is_loaded() {
        ranking.read(cx).len()
    } else {
        0
    };
    [folders, ranked, terms, p.s.recent_commands.len()]
}

pub(super) fn saved(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let local = SettingsStore::global(cx);
    let counts = counts(p, cx);
    let total = counts.iter().sum::<usize>();
    let choosing = p.panel.history.clearing;
    let can_undo = choosing.is_none()
        && p.panel
            .history
            .undo
            .as_ref()
            .is_some_and(|u| u.revision == local.read(cx).state.history_clear());
    let (tip, action) = if can_undo {
        let action = if total > 0 {
            super::rows::two_controls(undo(cx), theme::s_8(), clear_action(None, total, cx))
        } else {
            undo(cx)
        };
        (t!("studio.cleared"), action)
    } else {
        (t!("studio.clear_tip"), clear_action(choosing, total, cx))
    };
    let head = card(Icon::History, t!("studio.saved"), Some(tip), action);
    let mut content = div().flex().flex_col().child(head);
    if total == 0 {
        return content
            .child(
                div()
                    .px(theme::s_16())
                    .pb(theme::s_12())
                    .text_color(theme::text_subtle())
                    .child(readable(t!("settings.search_history_none").into_owned())),
            )
            .into_any_element();
    }
    let labels = [
        t!("jumplist.recent"),
        t!("studio.ranking"),
        t!("studio.terms"),
        t!("settings.remember_commands"),
    ];
    let mut grid = div()
        .flex()
        .flex_col()
        .gap(theme::s_8())
        .px(theme::s_16())
        .pb(theme::s_16());
    for (ix, n) in counts.into_iter().enumerate() {
        let title = labels[ix].clone().into_owned();
        grid = grid.child(
            div()
                .flex()
                .items_center()
                .gap(theme::s_12())
                .child(div().flex_1().min_w_0().child(readable(title.clone())))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .rounded(theme::R_FULL)
                        .h(theme::s_4())
                        .bg(theme::wash_strong())
                        .child(
                            div()
                                .h_full()
                                .rounded(theme::R_FULL)
                                .bg(theme::signal())
                                .w(gpui::relative(n as f32 / total.max(1) as f32)),
                        ),
                )
                .child(readable(n.to_string()))
                .when_some(choosing, |d, items| {
                    d.child(
                        Switch::new(SharedString::from(format!("clear-items-{ix}")), items[ix])
                            .key_stop()
                            .label(title)
                            .disabled(n == 0)
                            .on_toggle({
                                let this = cx.weak_entity();
                                move |on, _, cx| {
                                    let _ = this.update(cx, |this, cx| {
                                        if let Some(items) = &mut this.history.clearing {
                                            items[ix] = on;
                                        }
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                }),
        );
    }
    content = content.child(grid);
    content.into_any_element()
}
