// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The limit on media players (issue #661).
//!
//! A media player holds decoders, their threads and decoded frames: about 340 MiB for a video of
//! 2560x1726, also when the element is not in the document and does not play. The garbage
//! collector does not see that memory, so a page that keeps making media elements could take all
//! the memory of the machine before anything was collected.
//!
//! The players are counted for each script thread, that is for each site of a tab: one page cannot
//! use up the places of another, and the collection that runs when the places are taken covers
//! everything that is counted. A page with frames of several sites gets the limit for each site.

use std::cell::Cell;
use std::thread::LocalKey;

/// How many video elements may hold a player at the same time.
const VIDEO_PLAYER_LIMIT: usize = 8;

/// How many audio elements may hold a player at the same time. The player of a sound is small, and
/// pages make a dozen short sounds ahead of time. It is not higher because an audio element with a
/// video file as its source holds as much memory as a video element does.
const AUDIO_PLAYER_LIMIT: usize = 16;

thread_local! {
    static VIDEO_PLAYERS: Cell<usize> = const { Cell::new(0) };
    static AUDIO_PLAYERS: Cell<usize> = const { Cell::new(0) };
}

/// Which of the two counts a player belongs to: that of its element.
#[derive(Clone, Copy, MallocSizeOf, PartialEq)]
pub(crate) enum MediaPlayerKind {
    Audio,
    Video,
}

impl MediaPlayerKind {
    fn count(self) -> &'static LocalKey<Cell<usize>> {
        match self {
            Self::Audio => &AUDIO_PLAYERS,
            Self::Video => &VIDEO_PLAYERS,
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::Audio => AUDIO_PLAYER_LIMIT,
            Self::Video => VIDEO_PLAYER_LIMIT,
        }
    }
}

/// The place of one media player. Dropping it gives the place back, on the script thread that
/// took it.
#[derive(MallocSizeOf)]
pub(crate) struct MediaPlayerSlot(MediaPlayerKind);

impl MediaPlayerSlot {
    /// `None` when this script thread already holds as many players of the kind as it may.
    pub(crate) fn take(kind: MediaPlayerKind) -> Option<Self> {
        (kind.count().get() < kind.limit()).then(|| Self::take_beyond_the_limit(kind))
    }

    /// A place whether there is one left or not: for what a person asks to play.
    pub(crate) fn take_beyond_the_limit(kind: MediaPlayerKind) -> Self {
        kind.count().set(kind.count().get() + 1);
        Self(kind)
    }
}

impl Drop for MediaPlayerSlot {
    fn drop(&mut self) {
        // The count is gone already when the thread ends, and then nobody needs it.
        let _ = self.0.count().try_with(|count| count.set(count.get() - 1));
    }
}
