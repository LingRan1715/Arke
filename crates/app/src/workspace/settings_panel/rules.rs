// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::{Browse, Page, SettingsEvent, SettingsPanel, rows, sorting};
use crate::assets::Icon;
use crate::components::{Button, IconButton, Switch};
use crate::folder_views::{FolderView, FolderViewStore, Rule, RuleEdit};
use crate::settings::SettingsStore;
use crate::theme;
use gpui::{AnyElement, App, Context, SharedString, div, prelude::*};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

// Keep the number of drop-downs and keyboard stops bounded even with 1,000 entries.
const PICKS: [&str; 6] = ["rule-1", "rule-2", "rule-3", "rule-4", "rule-5", "rule-6"];

#[derive(Default)]
pub(super) struct Editor {
    page: usize,
    forget: Option<Forget>,
}

enum Forget {
    All,
    One(PathBuf),
}

fn edit(path: &Path, action: RuleEdit, cx: &mut App) {
    FolderViewStore::global(cx).update(cx, |store, cx| store.edit(path, action, cx));
}

impl SettingsPanel {
    pub(super) fn picked_rule(&mut self, path: &Path, cx: &mut Context<Self>) {
        let store = SettingsStore::global(cx);
        let s = &store.read(cx).settings;
        if !s.remember_folder_views || !path.is_absolute() {
            return;
        }
        let sort = s.default_sort();
        let view = FolderView {
            view: s.default_view,
            icons: s.default_icon_size,
            column: sort.column,
            ascending: sort.ascending,
            then: sort.then,
            picked: crate::folder_views::Picked::default(),
        };
        edit(path, RuleEdit::Add(view), cx);
        self.rules = Editor::default();
        cx.notify();
    }
}

fn removal(what: &Forget, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let title = t!("studio.rule_ask");
    let (label, path) = match what {
        Forget::All => (t!("settings.folder_views_reset"), None),
        Forget::One(path) => (
            t!("filter.remove"),
            Some(Cow::Owned(arke_core::path::shown_text(path))),
        ),
    };
    let buttons = div()
        .flex()
        .gap(theme::s_8())
        .child(rows::text_button(
            "cancel-rule",
            t!("confirm.cancel"),
            cx.listener(|this, _, _, cx| {
                this.rules.forget = None;
                cx.notify();
            }),
        ))
        .child(
            Button::new("forget-rule", label.into_owned())
                .selector("forget-rule")
                .key_stop()
                .on_click(cx.listener(|this, _, _, cx| {
                    match this.rules.forget.take() {
                        Some(Forget::One(path)) => edit(&path, RuleEdit::Forget, cx),
                        Some(Forget::All) => {
                            FolderViewStore::global(cx).update(cx, FolderViewStore::clear);
                            this.rules.page = 0;
                        }
                        None => {}
                    }
                    cx.notify();
                })),
        );
    rows::card(Icon::Info, title, path, buttons.into_any_element())
}

fn rule_row(rule: Rule, index: usize, p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let Rule {
        path,
        view,
        enabled,
        subfolders,
    } = rule;
    let name = arke_core::path::shown_text(&path);
    let mode = sorting::DefaultView::from_mode(view);
    let selected = path.clone();
    let picker = rows::choice_with(
        PICKS[index],
        &sorting::default_view_options(),
        mode,
        move |value, cx| edit(&selected, RuleEdit::Mode(value.mode()), cx),
        None,
        p.ui,
    );
    let mode_path = path.clone();
    let on = Switch::new(SharedString::from(format!("rule-on-{index}")), enabled)
        .label(name.clone())
        .key_stop()
        .on_toggle(move |on, _, cx| edit(&mode_path, RuleEdit::Enabled(on), cx));
    let inherit = path.clone();
    let children = Switch::new(
        SharedString::from(format!("rule-below-{index}")),
        subfolders,
    )
    .label(format!("{} · {name}", t!("sort.subfolders")))
    .key_stop()
    .disabled(!enabled)
    .on_toggle(move |on, _, cx| edit(&inherit, RuleEdit::Descendants(on), cx));
    let remove = IconButton::new(
        ("forget-view", index),
        Icon::Trash,
        format!("{} · {name}", t!("filter.remove")),
    )
    .quiet()
    .key_stop()
    .selector(format!("rule-remove-{index}"))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.rules.forget = Some(Forget::One(path.clone()));
        cx.notify();
    }));
    let wide = p.ui.viewport.width >= theme::width_for_text(1080.);
    let controls = div()
        .flex()
        .items_center()
        .gap(theme::s_12())
        .child(on)
        .child(remove);
    let fields = div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .flex_wrap()
        .child(picker)
        .child(rows::readable(t!("sort.subfolders").into_owned()))
        .child(children);
    let title = div()
        .min_w_0()
        .flex_1()
        .flex()
        .items_center()
        .gap(theme::s_12())
        .child(
            gpui::svg()
                .path(Icon::Folder.path())
                .size(theme::icon())
                .text_color(theme::text_muted()),
        )
        .child(div().flex_1().min_w_0().child(rows::readable(name)));
    let line = div().flex().items_center().gap(theme::s_12()).child(title);
    let mut row = div()
        .border_t_1()
        .border_color(theme::line())
        .flex()
        .flex_col()
        .px(theme::s_16())
        .py(theme::s_12())
        .gap(theme::s_12());
    row = if wide {
        row.child(line.child(fields).child(controls))
    } else {
        row.child(line.child(controls)).child(fields)
    };
    row.into_any_element()
}

pub(super) fn draw(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let store = FolderViewStore::global(cx);
    let enabled = p.s.remember_folder_views;
    let data = store.read(cx);
    let count = data.len();
    let loaded = data.loaded();
    let pages = count.div_ceil(PICKS.len()).max(1);
    let page = p.panel.rules.page.min(pages - 1);
    let rules = data.rules(page * PICKS.len(), PICKS.len());
    let toggle = rows::switch("folder-views", enabled, |s| s.remember_folder_views ^= true);
    let title = rows::card(
        Icon::Folder,
        t!("settings.folder_views"),
        Some(if enabled {
            t!("settings.folder_views_desc")
        } else {
            t!("studio.rule_off")
        }),
        toggle,
    );
    let mut result = div().flex().flex_col().child(title);
    if !enabled {
        return result.into_any_element();
    }
    let controls = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_8())
        .px(theme::s_16())
        .pb(theme::s_12())
        .child(
            Button::new("add-rule", t!("studio.add_rule").into_owned())
                .key_stop()
                .icon(Icon::Plus)
                .selector("add-rule")
                .disabled(!loaded)
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.emit(SettingsEvent::Browse(Browse::RuleFolder));
                })),
        )
        .when(count != 0, |d| {
            d.child(
                Button::new(
                    "reset-folder-views",
                    t!("settings.folder_views_reset").into_owned(),
                )
                .key_stop()
                .disabled(!loaded)
                .selector("reset-folder-views")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.rules.forget = Some(Forget::All);
                    cx.notify();
                })),
            )
        })
        .child(div().flex_1())
        .when(count == 0, |d| {
            d.child(rows::readable(
                t!("settings.folder_views_none").into_owned(),
            ))
        })
        .when(pages > 1, |d| {
            d.child(
                IconButton::new("rules-prev", Icon::ArrowLeft, t!("nav.back").into_owned())
                    .disabled(page == 0)
                    .key_stop()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rules.page = page.saturating_sub(1);
                        cx.notify();
                    })),
            )
            .child(rows::readable(format!("{} / {pages}", page + 1)))
            .child(
                IconButton::new(
                    "rules-next",
                    Icon::ArrowRight,
                    t!("nav.forward").into_owned(),
                )
                .disabled(page + 1 == pages)
                .key_stop()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rules.page = page + 1;
                    cx.notify();
                })),
            )
        });
    result = result.child(controls);
    if let Some(Forget::All) = p.panel.rules.forget {
        result = result.child(removal(&Forget::All, cx));
    }
    for (index, rule) in rules.into_iter().enumerate() {
        if let Some(what @ Forget::One(path)) = &p.panel.rules.forget
            && *path == rule.path
        {
            result = result.child(removal(what, cx));
        } else {
            result = result.child(rule_row(rule, index, p, cx));
        }
    }
    result.into_any_element()
}
