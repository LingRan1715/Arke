// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Display-only notices. Reuse the places list and operation history; a timer is only
//! needed when an observed condition has a pending delay. No drive I/O or polling.

use crate::op_center::{JobState, OpCenter};
use crate::settings::SettingsStore;
use crate::settings::studio::{Components, Limit, Metric};
use crate::shell::{Place, PlaceKind};
use arke_ui::theme;
use gpui::{App, Entity, Global, Rgba, Task};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    Warning,
    Severe,
}

impl Level {
    pub(crate) fn color(self) -> Rgba {
        match self {
            Self::Warning => theme::warning(),
            Self::Severe => theme::danger(),
        }
    }

    pub(crate) fn label(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Warning => t!("studio.warning"),
            Self::Severe => t!("studio.severe"),
        }
    }

    pub(crate) fn describe(self, text: &str) -> String {
        format!("{}{}{text}", self.label(), t!("ops.separator"))
    }
}

fn percent(free: u64, total: u64) -> Option<u16> {
    if total == 0 || free > total {
        return None;
    }
    u16::try_from(u128::from(free) * 100 / u128::from(total)).ok()
}

pub(crate) fn stalled(elapsed: u64, prefs: Components) -> Option<bool> {
    let limit = Metric::Stalled.limit(prefs);
    let crossed = |value| elapsed >= u64::from(value) + u64::from(limit.delay);
    (limit.enabled && crossed(limit.warn)).then(|| crossed(limit.severe))
}

fn failed_transfers(cx: &App) -> u16 {
    let count = OpCenter::jobs(cx)
        .iter()
        .filter(|job| {
            matches!(
                job.verb,
                "op.copy" | "op.move" | "op.compress" | "op.extract"
            ) && matches!(job.state, JobState::Failed(_))
                && job.admin_shown().is_none()
        })
        .count();
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// The warning stays visible while a newly crossed severe condition is pending.
/// Falling back below a threshold drops its deadline, including on disconnection.
#[derive(Default)]
struct Reading {
    value: u16,
    warn: Option<Instant>,
    severe: Option<Instant>,
}

impl Reading {
    fn update(&mut self, value: u16, metric: Metric, limit: Limit, now: Instant) {
        self.value = value;
        let update = |since: &mut Option<Instant>, threshold| {
            let reached = if metric == Metric::Space {
                value < threshold
            } else {
                value >= threshold
            };
            if limit.enabled && reached {
                since.get_or_insert(now + Duration::from_secs(limit.delay.into()));
            } else {
                *since = None;
            }
        };
        update(&mut self.warn, limit.warn);
        update(&mut self.severe, limit.severe);
    }

    fn level(&self, now: Instant) -> Option<Level> {
        if self.severe.is_some_and(|at| at <= now) {
            Some(Level::Severe)
        } else if self.warn.is_some_and(|at| at <= now) {
            Some(Level::Warning)
        } else {
            None
        }
    }
}

#[derive(Default)]
pub(crate) struct Monitor {
    drives: HashMap<PathBuf, Reading>,
    failures: Reading,
    prefs: Components,
    wake: Option<(Instant, Task<()>)>,
}
impl Global for Monitor {}

fn schedule(cx: &mut App) {
    let now = Instant::now();
    let monitor = cx.global::<Monitor>();
    let deadline = monitor
        .drives
        .values()
        .chain([&monitor.failures])
        .flat_map(|r| [r.warn, r.severe])
        .flatten()
        .filter(|&at| at > now)
        .min();
    if deadline == monitor.wake.as_ref().map(|(at, _)| *at) {
        return;
    }
    let wake = deadline.map(|at| {
        let timer = cx
            .background_executor()
            .timer(at.saturating_duration_since(now));
        let task = cx.spawn(async move |cx| {
            timer.await;
            cx.update(|cx| {
                cx.defer(|cx| {
                    cx.default_global::<Monitor>().wake = None;
                    schedule(cx);
                });
            });
        });
        (at, task)
    });
    cx.default_global::<Monitor>().wake = wake;
}

fn failures_changed(cx: &mut App) {
    let count = failed_transfers(cx);
    if cx.global::<Monitor>().failures.value == count {
        return;
    }
    let monitor = cx.default_global::<Monitor>();
    monitor.failures.update(
        count,
        Metric::Failures,
        Metric::Failures.limit(monitor.prefs),
        Instant::now(),
    );
    schedule(cx);
}

pub(crate) fn init(store: &Entity<SettingsStore>, cx: &mut App) {
    let prefs = store.read(cx).settings.studio.components;
    cx.default_global::<Monitor>().prefs = prefs;
    cx.observe_global::<OpCenter>(failures_changed).detach();
    cx.observe(store, |store, cx| {
        let prefs = store.read(cx).settings.studio.components;
        let old = cx.global::<Monitor>().prefs;
        if prefs.disk == old.disk && prefs.failed == old.failed && prefs.stalled == old.stalled {
            return;
        }
        let monitor = cx.default_global::<Monitor>();
        monitor.prefs = prefs;
        let now = Instant::now();
        if prefs.disk != old.disk {
            for reading in monitor.drives.values_mut() {
                let value = reading.value;
                *reading = Reading::default();
                reading.update(value, Metric::Space, Metric::Space.limit(prefs), now);
            }
        }
        if prefs.failed != old.failed {
            let count = monitor.failures.value;
            monitor.failures = Reading::default();
            monitor
                .failures
                .update(count, Metric::Failures, Metric::Failures.limit(prefs), now);
        }
        schedule(cx);
    })
    .detach();
}

pub(crate) fn drives(places: &[Place], cx: &mut App) {
    let now = Instant::now();
    let prefs = Components::current(cx);
    let monitor = cx.default_global::<Monitor>();
    let mut old = std::mem::take(&mut monitor.drives);
    for place in places {
        let PlaceKind::Drive {
            space: Some((free, total)),
            ..
        } = place.kind
        else {
            continue;
        };
        let Some(remaining) = percent(free, total) else {
            continue;
        };
        let mut reading = old.remove(&place.path).unwrap_or_default();
        reading.update(remaining, Metric::Space, Metric::Space.limit(prefs), now);
        monitor.drives.insert(place.path.clone(), reading);
    }
    schedule(cx);
}

pub(crate) fn disk(cx: &App, root: &Path, free: u64, total: u64) -> Option<Level> {
    let value = percent(free, total)?;
    let limit = Metric::Space.limit(Components::current(cx));
    if !limit.enabled || value >= limit.warn || crate::drive_looks::kind(root).is_disc() {
        return None;
    }
    if limit.delay == 0 {
        return Some(if value < limit.severe {
            Level::Severe
        } else {
            Level::Warning
        });
    }
    let reading = cx.try_global::<Monitor>()?.drives.get(root)?;
    if value != reading.value {
        return None;
    }
    reading.level(Instant::now())
}

pub(crate) fn failures(cx: &App) -> Option<(u16, Level)> {
    let limit = Metric::Failures.limit(Components::current(cx));
    if !limit.enabled {
        return None;
    }
    let count = failed_transfers(cx);
    if count < limit.warn {
        return None;
    }
    if limit.delay == 0 {
        return Some((
            count,
            if count >= limit.severe {
                Level::Severe
            } else {
                Level::Warning
            },
        ));
    }
    let reading = &cx.try_global::<Monitor>()?.failures;
    if count != reading.value {
        return None;
    }
    Some((count, reading.level(Instant::now())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_is_strictly_below_the_threshold_and_handles_large_or_missing_volumes() {
        assert_eq!(percent(15, 100), Some(15));
        assert_eq!(percent(1499, 10000), Some(14));
        assert_eq!(percent(1, 0), None);
        assert_eq!(percent(130, 100), None);
        assert_eq!(percent(u64::MAX, u64::MAX), Some(100));
        let mut disk = Reading::default();
        let now = Instant::now();
        for (value, expected) in [
            (15, None),
            (14, Some(Level::Warning)),
            (5, Some(Level::Warning)),
            (4, Some(Level::Severe)),
            (40, None),
        ] {
            disk.update(value, Metric::Space, Components::default().disk, now);
            assert_eq!(disk.level(now), expected);
        }
    }

    #[test]
    fn independent_deadlines_cancel_on_recovery_and_do_not_rearm_on_every_event() {
        let origin = Instant::now();
        let at = |n| origin + Duration::from_secs(n);
        let mut reading = Reading::default();
        let limit = Limit {
            enabled: true,
            delay: 10,
            ..Components::default().failed
        };
        for (t, count, expected) in [
            (0, 1, None),
            (9, 2, None),
            (10, 3, Some(Level::Warning)),
            (12, 1, Some(Level::Warning)),
            (18, 3, Some(Level::Warning)),
            (21, 3, Some(Level::Warning)),
            (28, 4, Some(Level::Severe)),
            (29, 1, Some(Level::Warning)),
            (30, 0, None),
            (31, 3, None),
            (41, 3, Some(Level::Severe)),
        ] {
            reading.update(count, Metric::Failures, limit, at(t));
            assert_eq!(reading.level(at(t)), expected);
        }
        reading.update(4, Metric::Failures, Components::default().failed, at(42));
        assert_eq!(reading.level(at(99)), None);
    }

    #[test]
    fn invalid_limits_cannot_reverse_the_two_signals() {
        let mut prefs = Components::default();
        for metric in [Metric::Space, Metric::Stalled, Metric::Failures] {
            for extreme in [0, u16::MAX] {
                *metric.limit_mut(&mut prefs) = Limit {
                    enabled: true,
                    warn: extreme,
                    severe: extreme,
                    delay: extreme,
                };
                let limit = metric.limit(prefs);
                assert!((1..=metric.max()).contains(&limit.warn));
                assert!((1..=metric.max()).contains(&limit.severe));
                assert!(limit.delay <= 60);
                if metric == Metric::Space {
                    assert!(limit.warn > limit.severe);
                } else {
                    assert!(limit.warn < limit.severe);
                }
            }
        }
    }
}
