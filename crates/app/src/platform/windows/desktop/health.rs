// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! One hook thread per listener. Never format a log or replace a hook inside
//! the input callback, including when a downstream hook kept Windows waiting.
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::POINT, System::SystemInformation::GetTickCount,
    UI::WindowsAndMessaging::GetCursorPos,
};

const MIN_GAP: Duration = Duration::from_secs(10);
const BACKSTOP: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Stats {
    pub captured: u32,
    pub rechecked: u32,
    pub missed: u32,
    pub modified: u32,
    pub other: u32,
    pub outside: u32,
    pub queued: u32,
    pub cancelled: u32,
    pub handed_off: u32,
    late_ms: u32,
    slow_ms: u32,
}

thread_local! {
    static STATS: Cell<Stats> = Cell::default();
    static RECEIVED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn record(change: impl FnOnce(&mut Stats)) {
    let mut stats = STATS.get();
    change(&mut stats);
    STATS.set(stats);
}

pub(super) fn now() -> u32 {
    // SAFETY: same wrapping millisecond clock as MSLLHOOKSTRUCT.time.
    unsafe { GetTickCount() }
}

fn delay(start: u32, end: u32) -> u32 {
    let ms = end.wrapping_sub(start);
    if (200..=60_000).contains(&ms) { ms } else { 0 }
}

pub(super) fn timing(sent: u32, start: u32) {
    RECEIVED.set(true);
    let late = if sent == 0 { 0 } else { delay(sent, start) };
    let slow = delay(start, now());
    if late | slow != 0 {
        record(|s| {
            s.late_ms = s.late_ms.max(late);
            s.slow_ms = s.slow_ms.max(slow);
        });
    }
}

pub(super) struct Monitor {
    last_attempt: Instant,
    retry: bool,
    silent: Silence,
}

// A silently removed hook cannot report its own delay. Compare only adjacent
// samples in memory. A still mouse or an inaccessible desktop is not a failure.
#[derive(Default)]
struct Silence {
    last: Option<POINT>,
    missed: bool,
}

impl Silence {
    fn suspect(&mut self, point: Option<POINT>, received: bool) -> bool {
        let missed = !received && self.last.zip(point).is_some_and(|(a, b)| a != b);
        self.last = point;
        std::mem::replace(&mut self.missed, missed) && missed
    }
}

impl Monitor {
    pub(super) fn new() -> Self {
        Self {
            last_attempt: Instant::now(),
            retry: false,
            silent: Silence::default(),
        }
    }

    fn due(&self, elapsed: Duration) -> bool {
        elapsed >= BACKSTOP || (self.retry && elapsed >= MIN_GAP)
    }

    /// Only repeated motion without callbacks indicates a possible gap in a press.
    /// A slow event or a periodic hook replacement alone is not a gap.
    pub(super) fn tick(&mut self, replace: impl FnOnce() -> windows::core::Result<()>) -> bool {
        let mut point = POINT::default();
        // SAFETY: read only the current position into local storage, never log it.
        let sample = unsafe { GetCursorPos(&raw mut point) }.ok().map(|()| point);
        let interrupted = self.silent.suspect(sample, RECEIVED.take());
        if interrupted && !self.retry {
            log::info!("desktop menu: mouse moved without hook events");
            self.retry = true;
        }
        self.maintain(replace);
        interrupted
    }

    fn maintain(&mut self, replace: impl FnOnce() -> windows::core::Result<()>) {
        let stats = STATS.take();
        let delayed = stats.late_ms | stats.slow_ms != 0;
        self.retry |= delayed;
        if stats != Stats::default() {
            log::info!("desktop menu: mouse {stats:?}");
        }
        if self.due(self.last_attempt.elapsed()) {
            self.last_attempt = Instant::now();
            let reason = if self.retry {
                "delay, silence or failed refresh"
            } else {
                "periodic"
            };
            self.retry = match replace() {
                Ok(()) => {
                    self.silent = Silence::default();
                    log::info!("desktop menu: mouse hook refreshed ({reason})");
                    false
                }
                Err(err) => {
                    log::warn!("desktop menu: mouse hook refresh failed ({:?})", err.code());
                    true
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_menu_health_ignores_clock_skew_and_handles_wrap() {
        assert_eq!(delay(100, 299), 0);
        assert_eq!(delay(100, 300), 200);
        assert_eq!(delay(u32::MAX - 99, 150), 250);
        assert_eq!(delay(200, 100), 0);
        assert_eq!(delay(10, 70_010), 0);
    }

    #[test]
    fn desktop_menu_refresh_is_periodic_rate_limited_and_retries_failure() {
        let mut monitor = Monitor::new();
        assert!(!monitor.due(MIN_GAP));
        assert!(monitor.due(BACKSTOP));
        record(|stats| stats.slow_ms = 350);
        monitor.maintain(|| panic!("too soon"));
        assert!(monitor.due(MIN_GAP));
        assert_eq!(STATS.get(), Stats::default());
        monitor.last_attempt -= MIN_GAP;
        monitor.maintain(|| Err(windows::Win32::Foundation::E_FAIL.into()));
        assert!(monitor.due(MIN_GAP));
        monitor.maintain(|| panic!("failed refresh should be throttled"));
        monitor.last_attempt -= MIN_GAP;
        monitor.maintain(|| Ok(()));
        assert!(!monitor.due(MIN_GAP));
        assert!(monitor.due(BACKSTOP));
    }

    #[test]
    fn desktop_menu_silence_needs_repeated_motion_without_events() {
        let mut watch = Silence::default();
        let at = |x| Some(POINT { x, y: 7 });
        assert!(!watch.suspect(at(0), false));
        assert!(!watch.suspect(at(0), false));
        assert!(!watch.suspect(at(1), false));
        assert!(!watch.suspect(at(2), true));
        assert!(!watch.suspect(at(3), false));
        assert!(!watch.suspect(None, false));
        assert!(!watch.suspect(at(4), false));
        assert!(!watch.suspect(at(5), false));
        assert!(watch.suspect(at(6), false));
    }

    #[test]
    fn desktop_menu_diagnostics_distinguish_bypass_retry_and_miss() {
        use super::super::capture;
        capture(true, || panic!());
        capture(false, || (None, false));
        capture(false, || (None, true));
        capture(false, || (Some(99), true));
        capture(false, || (Some(42), false));
        let stats = STATS.take();
        assert_eq!((stats.modified, stats.other, stats.missed), (1, 1, 1));
        assert_eq!((stats.captured, stats.rechecked), (2, 1));
    }
}
