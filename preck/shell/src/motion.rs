// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How long the window's movements are and how far along one is (`docs/design/ux/motion.md`,
//! issue #1223). Plain sums, with no window, so that its tests need neither Iced nor the engine.
//!
//! A movement starts from where the thing is, so that one that is started in the middle of
//! another never waits for it and never jumps.

use std::time::{Duration, Instant};

/// A colour fades in under the pointer.
pub const HOVER_IN: Duration = Duration::from_millis(100);
/// A colour fades out when the pointer leaves.
pub const HOVER_OUT: Duration = Duration::from_millis(150);
/// A colour fades in when a button is pressed.
pub const PRESS: Duration = Duration::from_millis(50);
/// A tab opens, closes or changes places.
pub const TABS: Duration = Duration::from_millis(150);
/// A menu, a panel, a card or the suggestions come.
pub const COME: Duration = Duration::from_millis(120);
/// And go.
pub const GO: Duration = Duration::from_millis(80);
/// The find bar comes.
pub const BAR_COME: Duration = Duration::from_millis(150);
/// The find bar goes.
pub const BAR_GO: Duration = Duration::from_millis(100);
/// The sidebar comes.
pub const SIDE_COME: Duration = Duration::from_millis(180);
/// The sidebar goes.
pub const SIDE_GO: Duration = Duration::from_millis(150);
/// The knob of a switch moves.
pub const SWITCH: Duration = Duration::from_millis(120);
/// One trip of the line that shows a page is loading.
pub const LOADING_TRIP: Duration = Duration::from_millis(2000);
/// The time between two pictures of a movement.
pub const FRAME: Duration = Duration::from_millis(8);
/// The time between two pictures of the loading line, which goes on for as long as a page loads.
pub const LOADING_FRAME: Duration = Duration::from_millis(16);

/// Every movement that a person's act starts, for the rule that none is over 200 ms.
pub const ALL: [Duration; 11] = [
    HOVER_IN, HOVER_OUT, PRESS, TABS, COME, GO, BAR_COME, BAR_GO, SIDE_COME, SIDE_GO, SWITCH,
];

/// Fast at the start and gentle at the end (a cubic), from 0.0 to 1.0.
fn ease_out(part: f32) -> f32 {
    let left = 1.0 - part.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Where a movement that started at `start` and lasts `duration` is at `now`: from 0.0 to 1.0,
/// eased. A movement of no length is over at once.
pub fn progress(start: Instant, duration: Duration, now: Instant) -> f32 {
    if duration.is_zero() {
        return 1.0;
    }
    ease_out(now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32())
}

/// `from` to `to`, `part` of the way.
pub fn between(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

/// Some numbers on their way from one set of values to another: a place and a width, or the
/// shares of the colours of a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween<const N: usize> {
    from: [f32; N],
    to: [f32; N],
    /// When the movement started; `None` when at rest.
    start: Option<Instant>,
    duration: Duration,
}

impl<const N: usize> Tween<N> {
    /// At rest at `value`.
    pub fn at(value: [f32; N]) -> Self {
        Tween {
            from: value,
            to: value,
            start: None,
            duration: Duration::ZERO,
        }
    }

    /// Where it is going.
    pub fn target(&self) -> [f32; N] {
        self.to
    }

    /// Where it is now.
    pub fn value(&self, now: Instant) -> [f32; N] {
        let Some(start) = self.start else {
            return self.to;
        };
        let part = progress(start, self.duration, now);
        if part >= 1.0 {
            return self.to;
        }
        std::array::from_fn(|at| between(self.from[at], self.to[at], part))
    }

    /// Sends it to `to` from where it is at `now`, in `duration`. Nothing happens if it is
    /// already on its way there.
    pub fn go(&mut self, to: [f32; N], duration: Duration, now: Instant) {
        if to == self.to {
            // A movement that was switched off ends where it was going.
            if duration.is_zero() {
                *self = Tween::at(to);
            }
            return;
        }
        if duration.is_zero() {
            *self = Tween::at(to);
            return;
        }
        *self = Tween {
            from: self.value(now),
            to,
            start: Some(now),
            duration,
        };
    }

    /// Whether another picture is needed.
    pub fn moving(&self, now: Instant) -> bool {
        self.from != self.to && self.value(now) != self.to
    }
}

/// How far along the loading line is, from 0.0 to 1.0 and round again, `since` after it appeared.
pub fn loading_phase(since: Duration) -> f32 {
    let trip = LOADING_TRIP.as_secs_f32();
    (since.as_secs_f32() % trip) / trip
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn nothing_that_a_person_starts_is_over_200_ms() {
        for duration in ALL {
            assert!(duration <= Duration::from_millis(200), "{duration:?}");
            assert!(!duration.is_zero());
        }
    }

    #[test]
    fn a_movement_starts_where_it_was_and_ends_where_it_is_sent() {
        let start = Instant::now();
        let mut tween = Tween::at([0.0, 10.0]);
        assert!(!tween.moving(start));
        tween.go([100.0, 30.0], 100 * MS, start);
        assert_eq!(tween.value(start), [0.0, 10.0]);
        assert!(tween.moving(start));
        let middle = tween.value(start + 50 * MS);
        assert!(middle[0] > 50.0 && middle[0] < 100.0, "{middle:?}");
        assert_eq!(tween.value(start + 100 * MS), [100.0, 30.0]);
        assert!(!tween.moving(start + 100 * MS));
    }

    #[test]
    fn a_second_act_starts_at_once_from_where_the_first_had_come() {
        let start = Instant::now();
        let mut tween = Tween::at([0.0]);
        tween.go([100.0], 100 * MS, start);
        let now = start + 30 * MS;
        let there = tween.value(now);
        tween.go([0.0], 100 * MS, now);
        assert_eq!(tween.value(now), there);
        assert!(tween.value(now + 10 * MS)[0] < there[0]);
        assert_eq!(tween.value(now + 100 * MS), [0.0]);
    }

    #[test]
    fn being_sent_the_same_way_again_does_not_start_again() {
        let start = Instant::now();
        let mut tween = Tween::at([0.0]);
        tween.go([1.0], 100 * MS, start);
        tween.go([1.0], 100 * MS, start + 90 * MS);
        assert_eq!(tween.value(start + 100 * MS), [1.0]);
    }

    #[test]
    fn with_no_length_the_end_is_there_at_once() {
        let start = Instant::now();
        let mut tween = Tween::at([0.0]);
        tween.go([1.0], Duration::ZERO, start);
        assert_eq!(tween.value(start), [1.0]);
        assert!(!tween.moving(start));
        // Also for one that was on its way when motion was switched off.
        tween.go([5.0], 100 * MS, start);
        tween.go([5.0], Duration::ZERO, start + MS);
        assert_eq!(tween.value(start + MS), [5.0]);
    }

    #[test]
    fn the_loading_line_turns_evenly_and_comes_round() {
        let at = |millis| loading_phase(millis * MS);
        assert_eq!(at(0), 0.0);
        for step in 1..20 {
            let gone = at(step * 100) - at((step - 1) * 100);
            assert!((gone - 0.05).abs() < 1e-4, "{step}: {gone}");
        }
        assert!(at(2000).abs() < 1e-4);
    }
}
