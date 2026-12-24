// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use malloc_size_of_derive::MallocSizeOf;

/// What the player plays of one kind of track, audio or video.
///
/// GstPlay sends a new stream selection to the pipeline for every call that names a track, also
/// when the selection stays the same. A media element names its tracks as soon as it knows them,
/// and `decodebin3` of GStreamer 1.26 can end the process with an assertion when a selection
/// arrives while it is still setting up the streams (issue #1127). So only a change is passed on.
#[derive(Clone, Copy, Debug, MallocSizeOf, PartialEq)]
pub(crate) struct TrackChoice {
    pub index: i32,
    pub enabled: bool,
}

impl TrackChoice {
    /// What GstPlay plays when nothing was asked of it: the first track.
    pub fn first(enabled: bool) -> Self {
        Self { index: 0, enabled }
    }

    /// Calls `apply` if `wanted` differs from the present choice, and keeps `wanted` if `apply`
    /// succeeds.
    pub fn change<E>(
        &mut self,
        wanted: Self,
        apply: impl FnOnce() -> Result<(), E>,
    ) -> Result<(), E> {
        if *self != wanted {
            apply()?;
            *self = wanted;
        }
        Ok(())
    }

    /// GstPlay forgets which track was chosen when it stops, but not whether the kind is enabled.
    pub fn player_stopped(&mut self) {
        self.index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::TrackChoice;

    /// Returns whether `choice` passed `index` and `enabled` on to the player.
    fn passed_on(choice: &mut TrackChoice, index: i32, enabled: bool) -> bool {
        let mut called = false;
        choice
            .change(TrackChoice { index, enabled }, || {
                called = true;
                Ok::<(), ()>(())
            })
            .unwrap();
        called
    }

    #[test]
    fn the_default_selection_is_not_sent_again() {
        assert!(!passed_on(&mut TrackChoice::first(true), 0, true));
        assert!(!passed_on(&mut TrackChoice::first(false), 0, false));
    }

    #[test]
    fn a_change_is_passed_on_once() {
        let mut choice = TrackChoice::first(true);
        assert!(passed_on(&mut choice, 1, true));
        assert!(!passed_on(&mut choice, 1, true));
        assert!(passed_on(&mut choice, 1, false));
        assert!(passed_on(&mut choice, 0, false));
        assert!(passed_on(&mut choice, 0, true));
    }

    #[test]
    fn a_failed_change_is_tried_again() {
        let mut choice = TrackChoice::first(true);
        let wanted = TrackChoice {
            index: 1,
            enabled: true,
        };
        assert_eq!(
            choice.change(wanted, || Err("no such track")),
            Err("no such track")
        );
        assert!(passed_on(&mut choice, 1, true));
    }

    #[test]
    fn a_stopped_player_is_back_at_the_first_track() {
        let mut choice = TrackChoice::first(true);
        assert!(passed_on(&mut choice, 1, false));
        choice.player_stopped();
        assert_eq!(choice, TrackChoice::first(false));
        assert!(passed_on(&mut choice, 1, false));
    }
}
