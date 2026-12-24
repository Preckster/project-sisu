// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window shows while a page loads (section 8.1 of `docs/design/ux/broken-site.md`,
//! rules NG1 to NG3): a thin line along the lower edge of the toolbar that moves, and two things
//! said once to a screen reader: "Loading example.org" when a load starts and "Page loaded" when
//! it ends, and nothing in between.
//!
//! The line shows that something is happening, not how much is left (NG2): it does not fill up
//! and shows no percentage. Where the person has asked for less motion, or the system is set so,
//! it is shown and stands still. No words are added for a slow page (NG3).
//!
//! While a page loads, the reload button is a button named "Stop" (NG1), and "Loading stopped"
//! is said when the person stops the load with it or with Escape.
//!
//! **What is not here, and why.** A page that is busy after it has loaded (NG4) waits for the
//! engine, as the specification says. The setting `accessibility.motion` does not exist yet
//! (#79), so only the system's own setting is read, where there is one to read
//! (`appearance::reduced_motion`).
//!
//! This file is plain data and rules with no window in it, so its tests need neither Iced nor the
//! engine.

use crate::broken::line;
use crate::strings::broken as words;

/// How long the moving line is, as a part of the toolbar's width. It is not how much is left.
pub const BAR: f32 = 0.25;

/// How far the line moves in one step of the animation, as a part of the toolbar's width, and how
/// long a step is, in milliseconds. About two seconds from one end to the other.
pub const STEP: f32 = 0.03;
pub const STEP_MILLIS: u64 = 60;

/// How a load stands, as a person who cannot see the line is told of it (NG3).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Load {
    /// Nothing is loading, and nothing was said of a load that has ended.
    #[default]
    Idle,
    /// A page is loading.
    Loading,
    /// The page that was loading has loaded.
    Loaded,
    /// The person stopped the load.
    Stopped,
}

impl Load {
    /// What the load does next, given whether the engine says that a page is loading now and
    /// whether the window shows a page of the web that the engine drew (a page of the window's
    /// own, and a page of ours for a failure, are read as pages and say nothing of a load,
    /// rule NA3).
    pub fn next(self, loading: bool, shows_a_page: bool) -> Load {
        match (self, loading, shows_a_page) {
            // What a stop in a new tab leaves is not a page of the web, and it is still said.
            (Load::Stopped, _, false) => Load::Stopped,
            (_, _, false) => Load::Idle,
            (_, true, true) => Load::Loading,
            (Load::Loading, false, true) => Load::Loaded,
            (other, false, true) => other,
        }
    }

    /// The words said once to a screen reader at this stage, if there are some: "Loading
    /// example.org" when a load starts, "Page loaded" when it ends. They change only when the
    /// stage does, so nothing is said in between.
    pub fn said(self, address: &str) -> Option<String> {
        match self {
            Load::Idle => None,
            Load::Loading => {
                let host = line::host_of(address).unwrap_or_else(|| address.to_owned());
                Some(words::fill(words::LOAD_STATUS, &[("host", &host)]))
            },
            Load::Loaded => Some(words::LOAD_DONE.to_owned()),
            Load::Stopped => Some(words::LOAD_STOPPED.to_owned()),
        }
    }

    /// Whether the line is on the toolbar.
    pub fn shows_the_line(self) -> bool {
        self == Load::Loading
    }
}

/// Where the animation is after one more step: from 0.0 at the start of a trip to 1.0 at the end
/// of it, and round again.
pub fn advance(phase: f32) -> f32 {
    let next = phase + STEP;
    if next >= 1.0 { 0.0 } else { next }
}

/// The line, as three parts of the toolbar's width that make up the whole: before the line, the
/// line, and after it (each at least 1, so that each can be given as a share of the width). With
/// less motion the line is where it was at the start, and stands still (NG2).
pub fn portions(phase: f32, less_motion: bool) -> [u16; 3] {
    const WHOLE: f32 = 1000.0;
    // With less motion the line stands where it enters the toolbar, whole.
    let phase = if less_motion {
        BAR / (1.0 + BAR)
    } else {
        phase.clamp(0.0, 1.0)
    };
    // The line enters at the left edge and leaves at the right one: its start runs from -BAR to 1.
    let start = phase * (1.0 + BAR) - BAR;
    let from = start.max(0.0);
    let to = (start + BAR).min(1.0);
    let before = (from * WHOLE).round().clamp(1.0, WHOLE - 2.0);
    let line = ((to - from) * WHOLE)
        .round()
        .clamp(1.0, WHOLE - 1.0 - before);
    let after = WHOLE - before - line;
    [before as u16, line as u16, after as u16]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop is said until the next load, also where the tab has no page of the web to show.
    #[test]
    fn a_stopped_load_is_said_until_another_begins() {
        let stopped = Load::Stopped;
        assert!(!stopped.shows_the_line());
        for (loading, shows_a_page) in [(false, true), (false, false), (true, false)] {
            assert_eq!(stopped.next(loading, shows_a_page), Load::Stopped);
        }
        assert_eq!(stopped.next(true, true), Load::Loading);
        assert_eq!(
            stopped.said("https://example.org/").as_deref(),
            Some("Loading stopped")
        );
    }

    #[test]
    fn the_line_is_there_while_a_page_loads_and_not_otherwise() {
        assert!(Load::Loading.shows_the_line());
        assert!(!Load::Idle.shows_the_line());
        assert!(!Load::Loaded.shows_the_line());
    }

    /// NG3: "Loading example.org" once when a load starts, "Page loaded" once when it ends, and
    /// nothing in between: the words change only when the stage does.
    #[test]
    fn a_screen_reader_is_told_twice_of_a_load_and_not_in_between() {
        let address = "https://www.example.org/guide";
        let mut load = Load::Idle;
        let mut said: Vec<String> = Vec::new();
        let mut last: Option<String> = None;
        // The engine says "loading" for a good many rounds, then "not loading" for some.
        let rounds = [
            false, false, true, true, true, true, true, false, false, false,
        ];
        for loading in rounds {
            load = load.next(loading, true);
            let now = load.said(address);
            if now != last {
                said.extend(now.clone());
                last = now;
            }
        }
        assert_eq!(said, ["Loading www.example.org", "Page loaded"]);
    }

    #[test]
    fn a_load_that_has_ended_says_nothing_more_until_another_starts() {
        let mut load = Load::Loaded;
        for _ in 0..5 {
            load = load.next(false, true);
            assert_eq!(load, Load::Loaded);
        }
        assert_eq!(load.next(true, true), Load::Loading);
    }

    /// Rule NA3: a page of the window's own and a page of ours for a failure are read as pages.
    #[test]
    fn a_page_that_is_not_one_the_engine_drew_says_nothing_of_a_load() {
        assert_eq!(Load::Loading.next(true, false), Load::Idle);
        assert_eq!(Load::Loaded.next(false, false), Load::Idle);
        assert_eq!(Load::Idle.said("about:blank"), None);
    }

    #[test]
    fn an_address_with_no_host_is_said_as_it_is() {
        assert_eq!(
            Load::Loading.said("file:///tmp/one.html").as_deref(),
            Some("Loading file:///tmp/one.html")
        );
    }

    /// NG2: the line shows that something is happening and not how much is left, so it does not
    /// fill up: it is the same length from one end of its trip to the other, but at the ends,
    /// where it is partly out of the toolbar.
    #[test]
    fn the_line_moves_from_one_end_to_the_other_and_does_not_fill_up() {
        let mut phase = 0.0;
        let mut starts = Vec::new();
        for _ in 0..40 {
            let [before, line, after] = portions(phase, false);
            assert_eq!(
                u32::from(before) + u32::from(line) + u32::from(after),
                1000,
                "{phase}"
            );
            assert!(line <= 251, "the line grew to {line} at {phase}");
            starts.push(before);
            phase = advance(phase);
        }
        let middle = &starts[10..25];
        assert!(
            middle.windows(2).all(|pair| pair[0] < pair[1]),
            "{middle:?}"
        );
        // It comes round again, from the left.
        assert!(starts[0] < starts[20]);
        assert!(starts.iter().any(|before| *before > 600));
    }

    #[test]
    fn with_less_motion_the_line_is_shown_and_stands_still() {
        let first = portions(0.0, true);
        for step in 0..30 {
            assert_eq!(portions(step as f32 * STEP, true), first);
        }
        assert!(first[1] > 1, "the line is shown");
    }

    #[test]
    fn the_phase_stays_between_the_ends_of_a_trip() {
        let mut phase = 0.0;
        for _ in 0..200 {
            phase = advance(phase);
            assert!((0.0..1.0).contains(&phase));
        }
    }
}
