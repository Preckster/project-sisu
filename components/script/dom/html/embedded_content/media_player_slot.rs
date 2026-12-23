// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The limit on the media players of one content process (issue #661).
//!
//! A media player holds decoders, their threads and decoded frames: about 340 MiB for a video of
//! 2560x1726, also when the element is not in the document and does not play. The garbage
//! collector does not see that memory, so a page that keeps making media elements could take all
//! the memory of the machine before anything was collected.

use std::sync::atomic::{AtomicUsize, Ordering};

/// How many media players one content process may hold at the same time.
const MEDIA_PLAYER_LIMIT: usize = 8;

static MEDIA_PLAYERS: AtomicUsize = AtomicUsize::new(0);

/// The place of one media player. Dropping it gives the place back.
#[derive(MallocSizeOf)]
pub(crate) struct MediaPlayerSlot(());

impl MediaPlayerSlot {
    /// `None` when the process already holds as many media players as it may.
    pub(crate) fn take() -> Option<Self> {
        // A loop of our own: `fetch_update` is deprecated in new compilers, and its successor
        // `try_update` is newer than the oldest compiler we support.
        let mut count = MEDIA_PLAYERS.load(Ordering::Relaxed);
        while count < MEDIA_PLAYER_LIMIT {
            match MEDIA_PLAYERS.compare_exchange_weak(
                count,
                count + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(Self(())),
                Err(current) => count = current,
            }
        }
        None
    }
}

impl Drop for MediaPlayerSlot {
    fn drop(&mut self) {
        MEDIA_PLAYERS.fetch_sub(1, Ordering::Relaxed);
    }
}
