// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Smooth wheel notches on the settings column. Pixel gestures already have their own timing.
use std::time::{Duration, Instant};

use gpui::{Context, Pixels, ScrollEvent, Window, point, px};

use super::{Settings, SettingsPanel, SettingsStore};
use crate::motion;
use crate::settings::studio::Motion;

struct Notch {
    start: Instant,
    duration: Duration,
    distance: Pixels,
}

#[derive(Default)]
pub(super) struct Wheel {
    pending: Vec<Notch>,
    brake: Option<(Instant, Pixels)>,
    target: Pixels,
    last: Pixels,
}

impl Wheel {
    pub(super) fn stop(&mut self) {
        self.pending.clear();
        self.brake = None;
    }

    // Replacing an estimated section height above the viewport moves the coordinate
    // origin, while the heading on screen and the remaining distance stay the same.
    pub(super) fn reanchor(&mut self, at: Pixels) {
        self.target += at - self.last;
        self.last = at;
    }

    pub(super) fn moving_up(&self) -> bool {
        !self.pending.is_empty() && self.target > self.last
    }

    fn push(&mut self, at: Pixels, delta: Pixels, limit: Pixels, now: Instant) {
        if self.last != at {
            self.stop();
        }
        // Reverse from the visible position. The first opposite notch cancels
        // untravelled distance before moving back, so equal bursts do not drift.
        let mut travel = delta;
        if let Some((when, rest)) = self.brake.take()
            && now.duration_since(when) < motion::FAST
        {
            travel += rest;
        } else if !self.pending.is_empty() && (delta > px(0.)) != self.moving_up() {
            travel += self.target - at;
            self.pending.clear();
        }
        if self.pending.is_empty() {
            self.last = at;
            self.target = at;
        }
        // Many notches may arrive between frames. Stop immediately, carrying any
        // remainder only into the same burst. Never animate in the old direction.
        if travel != px(0.) && (travel > px(0.)) != (delta > px(0.)) {
            self.brake = Some((now, travel));
            return;
        }
        let next = (self.target + travel).clamp(-limit, px(0.));
        if next != self.target {
            // At high wheel speeds overlap about two notches. A fixed 120 ms
            // tail would queue several notches to cancel on every reversal.
            let duration = self.pending.last().map_or(motion::FAST, |previous| {
                let gap = now.duration_since(previous.start);
                if gap.is_zero() {
                    previous.duration
                } else {
                    (gap * 2).clamp(motion::FAST / 3, motion::FAST)
                }
            });
            self.pending.push(Notch {
                start: now,
                duration,
                distance: next - self.target,
            });
            self.target = next;
        }
    }

    fn advance(&mut self, at: Pixels, limit: Pixels, now: Instant) -> Option<Pixels> {
        // Scrollbar drags, focus changes and keyboard navigation have priority.
        if at != self.last {
            self.stop();
        }
        if self.pending.is_empty() {
            return None;
        }
        // Each notch finishes on its own schedule. A burst never restarts a timer
        // or discards distance, even if several events arrive between frames.
        let mut y = self.target;
        self.pending.retain(|notch| {
            let t = now.duration_since(notch.start).as_secs_f32() / notch.duration.as_secs_f32();
            if t >= 1. {
                return false;
            }
            let remaining = 1. - t;
            y -= notch.distance * (remaining * remaining * (1. + 2. * t));
            true
        });
        self.last = y.clamp(-limit, px(0.));
        Some(self.last)
    }
}

fn enabled(s: &Settings) -> bool {
    s.studio.smooth && s.studio.motion == Motion::System && motion::enabled() && !motion::reduced()
}

impl SettingsPanel {
    // The column sees the event after nested controls but before GPUI's scroll container.
    pub(super) fn wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = event.delta.pixel_delta(window.line_height()).y;
        let wheel = &mut self.flow.wheel;
        if event.delta.precise()
            || delta == px(0.)
            || !enabled(&SettingsStore::global(cx).read(cx).settings)
        {
            wheel.stop();
            return;
        }
        wheel.push(
            self.scroll.offset().y,
            delta,
            self.scroll.max_offset().y,
            cx.background_executor().now(),
        );
        cx.stop_propagation();
        if !wheel.pending.is_empty() {
            cx.notify();
        }
    }

    pub(super) fn advance_wheel(&mut self, s: &Settings, window: &Window, now: Instant) {
        let wheel = &mut self.flow.wheel;
        if wheel.pending.is_empty() {
            return;
        }
        if !enabled(s) {
            wheel.stop();
            return;
        }
        let at = self.scroll.offset();
        if let Some(y) = wheel.advance(at.y, self.scroll.max_offset().y, now) {
            self.scroll.set_offset(point(at.x, y));
            if !wheel.pending.is_empty() {
                window.request_animation_frame();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_travel_depends_on_time_and_keeps_every_notch() {
        let start = Instant::now();
        let half = motion::FAST / 2;
        let limit = px(600.);
        let mut w = Wheel::default();
        w.push(px(0.), px(-60.), limit, start);
        let halfway = w.advance(px(0.), limit, start + half).unwrap();
        assert_eq!(halfway, px(-30.));
        for _ in 0..2 {
            w.push(halfway, px(-60.), limit, start + half);
        }
        let y = w.advance(halfway, limit, start + half * 2).unwrap();
        assert_eq!(y, px(-120.));
        let end = w.advance(y, limit, start + half * 4).unwrap();
        assert_eq!(end, px(-180.));
        assert_eq!(w.advance(end, limit, start + half * 5), None);
    }

    #[test]
    fn reversing_before_the_last_notch_finishes_does_not_drift() {
        for spacing in [20, 70] {
            let mut w = Wheel::default();
            let start = Instant::now();
            let limit = px(3000.);
            let origin = px(-600.);
            let mut y = origin;
            let mut stationary = 0;
            for i in 0..32 {
                let now = start + Duration::from_millis(i * spacing);
                let before = y;
                w.push(y, if i < 16 { px(-78.) } else { px(78.) }, limit, now);
                y = w
                    .advance(y, limit, now + Duration::from_millis(16))
                    .unwrap_or(y);
                if i >= 16 {
                    assert!(y >= before, "kept moving the wrong way at {spacing} ms");
                    stationary += usize::from(y == before);
                }
            }
            assert!(stationary <= 1, "lost {stationary} notches at the turn");
            let end = w.advance(y, limit, start + Duration::from_secs(4)).unwrap();
            assert!((end - origin).abs() < px(0.01), "{spacing} ms: {end:?}");
        }
    }

    #[test]
    fn cancelling_fast_motion_does_not_swallow_a_later_gesture() {
        let mut w = Wheel::default();
        let start = Instant::now();
        let limit = px(1000.);
        let at = px(-300.);
        w.push(at, px(-210.), limit, start);
        w.push(at, px(70.), limit, start);
        assert_eq!(w.advance(at, limit, start), None);
        w.push(at, px(70.), limit, start + motion::FAST);
        assert_eq!(
            w.advance(at, limit, start + motion::FAST * 2),
            Some(px(-230.))
        );
    }

    #[test]
    fn reversing_and_other_inputs_take_over_immediately() {
        let start = Instant::now();
        let limit = px(100.);
        let mut w = Wheel::default();
        w.push(px(-60.), px(-300.), limit, start);
        let y = w
            .advance(px(-60.), limit, start + motion::FAST / 2)
            .unwrap();
        assert_eq!(y, px(-80.));
        w.push(y, px(35.), limit, start + motion::FAST / 2);
        assert!(w.moving_up());
        assert_eq!(
            w.advance(y, limit, start + motion::FAST * 2),
            Some(px(-65.))
        );
        w.push(px(-65.), px(90.), limit, start + motion::FAST * 2);
        assert_eq!(w.advance(px(-20.), limit, start + motion::FAST * 3), None);
        assert!(w.pending.is_empty());
    }

    #[test]
    fn a_measured_section_moves_the_origin_but_keeps_the_remaining_distance() {
        let mut w = Wheel::default();
        let start = Instant::now();
        let limit = px(2000.);
        w.push(px(-900.), px(120.), limit, start);
        let y = w
            .advance(px(-900.), limit, start + motion::FAST / 2)
            .unwrap();
        w.reanchor(y - px(300.));
        assert_eq!(
            w.advance(y - px(300.), limit, start + motion::FAST),
            Some(px(-1080.))
        );
        w.push(px(0.), px(80.), limit, start);
        assert!(w.pending.is_empty());
    }
}
