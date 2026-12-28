// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::rows::{card, choice, readable, switch};
use super::{Page, SettingsPanel};
use crate::alerts::Level;
use crate::assets::Icon;
use crate::settings::studio::{Limit, Metric};
use crate::theme;
use gpui::{AnyElement, Context, div, prelude::*};
use std::borrow::Cow;

pub(super) fn preview(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let view = cx.entity().downgrade();
    let control = crate::components::Switch::new("alert-preview", p.panel.preview_limits)
        .key_stop()
        .on_toggle(move |_, _, cx| {
            let _ = view.update(cx, |this, cx| {
                this.preview_limits ^= true;
                cx.notify();
            });
        });
    card(
        Icon::Preview,
        t!("studio.alert_preview"),
        Some(t!("studio.alert_sample")),
        control.into_any_element(),
    )
}

#[derive(Clone, Copy)]
enum Column {
    Warning,
    Severe,
    Duration,
}

impl Column {
    fn value(self, limit: &mut Limit) -> &mut u16 {
        match self {
            Self::Warning => &mut limit.warn,
            Self::Severe => &mut limit.severe,
            Self::Duration => &mut limit.delay,
        }
    }

    fn choices(self, metric: Metric, limit: Limit) -> Vec<u16> {
        let (first, last) = match (self, metric) {
            (Self::Duration, _) => return vec![0, 10, 30, 60],
            (Self::Warning, Metric::Space) | (Self::Severe, Metric::Stalled | Metric::Failures) => {
                let min = if metric == Metric::Space {
                    limit.severe
                } else {
                    limit.warn
                };
                (min + 1, metric.max())
            }
            (Self::Severe, Metric::Space) => (1, limit.warn - 1),
            (Self::Warning, _) => (1, limit.severe - 1),
        };
        (first..=last)
            .filter(|&v| {
                metric != Metric::Stalled
                    || v <= 10
                    || (v <= 60 && v % 5 == 0)
                    || v % 15 == 0
                    || v == first
                    || v == last
            })
            .collect()
    }

    fn draw(self, metric: Metric, id: &'static str, p: &Page<'_>) -> AnyElement {
        let mut limit = metric.limit(p.s.studio.components);
        let (label, color) = match self {
            Self::Warning => (t!("studio.warning"), theme::warning()),
            Self::Severe => (t!("studio.severe"), theme::danger()),
            Self::Duration => (t!("studio.duration"), theme::text_muted()),
        };
        let current = *self.value(&mut limit);
        let mut values = self.choices(metric, limit);
        if !values.contains(&current) {
            values.push(current);
            values.sort_unstable();
        }
        let entries = values
            .into_iter()
            .map(|v| {
                let text = match self {
                    Self::Duration if v == 0 => t!("studio.immediate"),
                    Self::Duration => seconds(v),
                    _ => format(metric, v),
                };
                (v, text)
            })
            .collect::<Vec<_>>();
        let menu = choice(
            id,
            &entries,
            current,
            move |s, n| {
                let components = &mut s.studio.components;
                let mut adjusted = metric.limit(*components);
                *self.value(&mut adjusted) = n;
                *metric.limit_mut(components) = adjusted;
                let normalized = metric.limit(*components);
                *metric.limit_mut(components) = normalized;
            },
            p.ui,
        );
        let a11y = crate::a11y::active();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(theme::s_4())
            .child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(color)
                    .child(readable(label.clone().into_owned())),
            )
            .when(a11y, |d| {
                d.child(crate::a11y::described_scope(
                    label.into_owned().into(),
                    None,
                ))
            })
            .child(menu)
            .when(a11y, |d| d.child(crate::a11y::end_label_scope()))
            .into_any_element()
    }
}

fn seconds(v: u16) -> Cow<'static, str> {
    t!("ops.seconds", s = v)
}

fn format(metric: Metric, value: u16) -> Cow<'static, str> {
    match metric {
        Metric::Space => Cow::Owned(format!("{value}%")),
        Metric::Stalled => seconds(value),
        Metric::Failures => Cow::Owned(value.to_string()),
    }
}

fn sample(metric: Metric, limit: Limit) -> String {
    let value = match metric {
        Metric::Space => 12,
        Metric::Stalled => 42,
        Metric::Failures => 1,
    };
    let hit = |threshold| {
        if metric == Metric::Space {
            value < threshold
        } else {
            value >= threshold
        }
    };
    let label = format(metric, value);
    let status = if !limit.enabled {
        t!("onboarding.off")
    } else if hit(limit.severe) {
        Level::Severe.label()
    } else if hit(limit.warn) {
        Level::Warning.label()
    } else {
        t!("studio.normal")
    };
    let delay = if limit.enabled && hit(limit.warn) && limit.delay > 0 {
        format!(" (+{})", seconds(limit.delay))
    } else {
        String::new()
    };
    format!("{label}{}{status}{delay}", t!("ops.separator"))
}

fn line(metric: Metric, p: &Page<'_>) -> AnyElement {
    let (icon, title, desc, ids) = match metric {
        Metric::Space => (
            Icon::Drive,
            t!("studio.disk_level"),
            t!("studio.disk_conditions"),
            ["space-warning", "space-warn", "space-severe", "space-delay"],
        ),
        Metric::Stalled => (
            Icon::Clock,
            t!("studio.warn_stall"),
            t!("studio.idle_conditions"),
            [
                "transfer-stall",
                "transfer-warn",
                "transfer-severe",
                "transfer-delay",
            ],
        ),
        Metric::Failures => (
            Icon::Copy,
            t!("studio.transfer_failures"),
            t!("studio.failure_conditions"),
            [
                "transfer-failures",
                "failure-warn",
                "failure-severe",
                "failure-delay",
            ],
        ),
    };
    let limit = metric.limit(p.s.studio.components);
    let enabled = switch(ids[0], limit.enabled, move |s| {
        metric.limit_mut(&mut s.studio.components).enabled ^= true;
    });
    let description = if p.panel.preview_limits {
        Cow::Owned(format!("{desc}\n{}", sample(metric, limit)))
    } else {
        desc
    };
    let header = card(icon, title, Some(description), enabled);
    if !limit.enabled {
        return header;
    }
    div()
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .px(theme::s_16())
                .pb(theme::s_12())
                .gap_x(theme::s_16())
                .gap_y(theme::s_8())
                .child(Column::Warning.draw(metric, ids[1], p))
                .child(Column::Severe.draw(metric, ids[2], p))
                .child(Column::Duration.draw(metric, ids[3], p)),
        )
        .into_any_element()
}

pub(super) fn space(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    line(Metric::Space, p)
}
pub(super) fn stalled(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    line(Metric::Stalled, p)
}
pub(super) fn failures(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    line(Metric::Failures, p)
}
