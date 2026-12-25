// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose turn it is among the requests of a content process.
//!
//! Each request that is under way costs the first process descriptors, and its budget for all
//! content processes is bounded. A page that asks for thousands of images at once must still get
//! all of them, so the requests over [`MOST_FETCHES_AT_ONCE`] wait here, in the process that
//! makes them, until an earlier one has ended.
//!
//! This is a courtesy to the first process, not what enforces its limit (the budget does). So a
//! request that has had **no answer at all** for [`MOST_WAIT_FOR_AN_ANSWER`] stops counting: its
//! message may have been lost (the first process could not read it, and then cannot answer it),
//! and a lost request must not hold its turn for as long as the process lives.

use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::request::{Destination, RequestBuilder, RequestId, RequestMode};

/// How many requests a content process has under way at once.
pub const MOST_FETCHES_AT_ONCE: usize = 100;

/// How many more may be under way for the requests that go ahead of the queue (see
/// [`goes_ahead`]). Above that they wait too.
pub const MOST_FETCHES_AHEAD: usize = 16;

/// Whether a request goes ahead of the ones that wait: a navigation, and one that a script's
/// thread stands still for (a synchronous `XMLHttpRequest`). `synchronous` alone does not say
/// that: the fetches of a page's icons set it, and no thread waits for them.
pub fn goes_ahead(request: &RequestBuilder) -> bool {
    request.mode == RequestMode::Navigate ||
        (request.synchronous && request.destination == Destination::None)
}

/// How long a request that has had no answer counts as under way.
pub const MOST_WAIT_FOR_AN_ANSWER: Duration = Duration::from_secs(30);

static WAIT_OF_A_TEST: OnceLock<Duration> = OnceLock::new();

/// For a test of the fetch thread (`tests/fetch_thread_accepted.rs`), which would otherwise take
/// as long as [`MOST_WAIT_FOR_AN_ANSWER`]: in this process, a request without any answer counts
/// for `wait` only.
pub fn shorten_the_wait_for_a_test(wait: Duration) {
    let _ = WAIT_OF_A_TEST.set(wait);
}

fn wait_for_an_answer() -> Duration {
    WAIT_OF_A_TEST
        .get()
        .copied()
        .unwrap_or(MOST_WAIT_FOR_AN_ANSWER)
}

/// Public for its test (`tests/turns.rs`) only.
pub struct Turns<T> {
    most: usize,
    /// Since when each has had no answer; `None` once it has had one.
    under_way: FxHashMap<RequestId, Option<Instant>>,
    /// Those that go ahead of `waiting`.
    ahead: VecDeque<(RequestId, T)>,
    waiting: VecDeque<(RequestId, T)>,
}

impl<T> Turns<T> {
    pub fn new(most: usize) -> Turns<T> {
        Turns {
            most,
            under_way: FxHashMap::default(),
            ahead: VecDeque::new(),
            waiting: VecDeque::new(),
        }
    }

    /// `item` asks for a turn: it is given back if it may start now, and kept if not. `ahead`
    /// says that it goes before the others ([`goes_ahead`]).
    pub fn arrive(&mut self, id: RequestId, item: T, ahead: bool, now: Instant) -> Option<T> {
        let (most, queue) = if ahead {
            (
                self.most.saturating_add(MOST_FETCHES_AHEAD),
                &mut self.ahead,
            )
        } else {
            (self.most, &mut self.waiting)
        };
        if self.under_way.len() < most {
            self.under_way.insert(id, Some(now));
            return Some(item);
        }
        queue.push_back((id, item));
        None
    }

    /// The network has said something about this request: it keeps its turn until it ends.
    pub fn answered(&mut self, id: RequestId) {
        if let Some(since) = self.under_way.get_mut(&id) {
            *since = None;
        }
    }

    /// These requests are over (or were never counted): those that start now, the longest
    /// waiting first.
    pub fn end(&mut self, ids: &[RequestId], now: Instant) -> Vec<T> {
        for id in ids {
            self.under_way.remove(id);
        }
        self.start_waiting(now)
    }

    /// The requests that have had no answer for too long no longer count: those that start now.
    pub fn expire(&mut self, now: Instant) -> Vec<T> {
        self.under_way.retain(|_, since| {
            since.is_none_or(|since| now.saturating_duration_since(since) < wait_for_an_answer())
        });
        self.start_waiting(now)
    }

    /// When [`expire`](Turns::expire) next has something to do: never while nothing waits.
    pub fn next_expiry(&self) -> Option<Instant> {
        if self.ahead.is_empty() && self.waiting.is_empty() {
            return None;
        }
        let oldest = self.under_way.values().flatten().min()?;
        Some(*oldest + wait_for_an_answer())
    }

    fn start_waiting(&mut self, now: Instant) -> Vec<T> {
        let mut next = Vec::new();
        let most_ahead = self.most.saturating_add(MOST_FETCHES_AHEAD);
        loop {
            let queued = if self.under_way.len() < most_ahead && !self.ahead.is_empty() {
                self.ahead.pop_front()
            } else if self.under_way.len() < self.most {
                self.waiting.pop_front()
            } else {
                None
            };
            let Some((id, item)) = queued else {
                break;
            };
            self.under_way.insert(id, Some(now));
            next.push(item);
        }
        next
    }

    /// Take out of the queue all that waits there, the longest waiting first. Those that go
    /// ahead are not among them.
    pub fn take_waiting(&mut self) -> Vec<T> {
        self.waiting.drain(..).map(|(_, item)| item).collect()
    }

    /// Take those of `ids` that still wait out of the queue.
    pub fn leave(&mut self, ids: &[RequestId]) -> Vec<(RequestId, T)> {
        if self.ahead.is_empty() && self.waiting.is_empty() {
            return Vec::new();
        }
        let ids: FxHashSet<&RequestId> = ids.iter().collect();
        let mut left = Vec::new();
        for queue in [&mut self.ahead, &mut self.waiting] {
            let (leaving, staying): (VecDeque<_>, VecDeque<_>) = std::mem::take(queue)
                .into_iter()
                .partition(|(id, _)| ids.contains(id));
            left.extend(leaving);
            *queue = staying;
        }
        left
    }
}
