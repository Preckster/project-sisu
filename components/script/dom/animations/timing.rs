/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The calculations of the timing model of an animation effect, in milliseconds.
//!
//! <https://drafts.csswg.org/web-animations-1/#timing-model>

use style::values::computed::TimingFunction;
use style::values::generics::easing::BeforeFlag;

use crate::dom::bindings::codegen::Bindings::AnimationEffectBinding::{
    FillMode, PlaybackDirection,
};

/// The timing properties of an animation effect, with `auto` resolved.
#[derive(Clone)]
pub(crate) struct Timing {
    pub(crate) delay: f64,
    pub(crate) end_delay: f64,
    pub(crate) fill: FillMode,
    pub(crate) iteration_start: f64,
    pub(crate) iterations: f64,
    pub(crate) duration: f64,
    pub(crate) direction: PlaybackDirection,
    pub(crate) easing: TimingFunction,
}

/// What an effect does at one local time.
pub(crate) struct Sample {
    /// The transformed progress, or `None` when the effect is not in effect.
    pub(crate) progress: Option<f64>,
}

impl Timing {
    /// <https://drafts.csswg.org/web-animations-1/#active-duration>
    pub(crate) fn active_duration(&self) -> f64 {
        if self.duration == 0. || self.iterations == 0. {
            0.
        } else {
            self.duration * self.iterations
        }
    }

    /// <https://drafts.csswg.org/web-animations-1/#end-time>
    pub(crate) fn end_time(&self) -> f64 {
        (self.delay + self.active_duration() + self.end_delay).max(0.)
    }

    /// Run the steps from the local time to the transformed progress.
    pub(crate) fn sample(&self, local_time: Option<f64>, backwards: bool) -> Sample {
        let idle = Sample { progress: None };
        let Some(local_time) = local_time else {
            return idle;
        };

        // https://drafts.csswg.org/web-animations-1/#animation-effect-phases-and-states
        let active_duration = self.active_duration();
        let end_time = self.end_time();
        let before_boundary = self.delay.min(end_time).max(0.);
        let after_boundary = (self.delay + active_duration).min(end_time).max(0.);
        let before = local_time < before_boundary || (backwards && local_time == before_boundary);
        let after = !before &&
            (local_time > after_boundary || (!backwards && local_time == after_boundary));

        // https://drafts.csswg.org/web-animations-1/#calculating-the-active-time
        let active_time = if before {
            if !matches!(self.fill, FillMode::Backwards | FillMode::Both) {
                return idle;
            }
            (local_time - self.delay).max(0.)
        } else if after {
            if !matches!(self.fill, FillMode::Forwards | FillMode::Both) {
                return idle;
            }
            (local_time - self.delay).min(active_duration).max(0.)
        } else {
            local_time - self.delay
        };

        // https://drafts.csswg.org/web-animations-1/#calculating-the-overall-progress
        let overall = if self.duration == 0. {
            if before { 0. } else { self.iterations }
        } else {
            active_time / self.duration
        } + self.iteration_start;

        // https://drafts.csswg.org/web-animations-1/#calculating-the-simple-iteration-progress
        let mut simple = if overall.is_infinite() {
            self.iteration_start % 1.
        } else {
            overall % 1.
        };
        if simple == 0. && !before && active_time == active_duration && self.iterations != 0. {
            simple = 1.;
        }

        // https://drafts.csswg.org/web-animations-1/#calculating-the-current-iteration
        let current_iteration = if after && self.iterations.is_infinite() {
            f64::INFINITY
        } else if simple == 1. {
            overall.floor() - 1.
        } else {
            overall.floor()
        };

        // https://drafts.csswg.org/web-animations-1/#calculating-the-directed-progress
        let forwards = match self.direction {
            PlaybackDirection::Normal => true,
            PlaybackDirection::Reverse => false,
            PlaybackDirection::Alternate | PlaybackDirection::Alternate_reverse => {
                let mut iteration = current_iteration;
                if self.direction == PlaybackDirection::Alternate_reverse {
                    iteration += 1.;
                }
                iteration.is_infinite() || iteration % 2. == 0.
            },
        };
        let directed = if forwards { simple } else { 1. - simple };

        // https://drafts.csswg.org/web-animations-1/#calculating-the-transformed-progress
        let before_flag = if (forwards && before) || (!forwards && after) {
            BeforeFlag::Set
        } else {
            BeforeFlag::Unset
        };
        let epsilon = 1. / (self.duration.max(1.) / 5.);
        Sample {
            progress: Some(
                self.easing
                    .calculate_output(directed, before_flag, epsilon.min(0.001)),
            ),
        }
    }
}
