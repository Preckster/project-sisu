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
use std::time::{Duration, Instant};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::request::RequestId;

/// How many requests a content process has under way at once. Those that a script or a page load
/// waits for, and `keepalive` requests, do not count and do not wait.
pub const MOST_FETCHES_AT_ONCE: usize = 100;

/// How long a request that has had no answer counts as under way.
pub const MOST_WAIT_FOR_AN_ANSWER: Duration = Duration::from_secs(30);

/// Public for its test (`tests/turns.rs`) only.
pub struct Turns<T> {
    most: usize,
    /// Since when each has had no answer; `None` once it has had one.
    under_way: FxHashMap<RequestId, Option<Instant>>,
    waiting: VecDeque<(RequestId, T)>,
}

impl<T> Turns<T> {
    pub fn new(most: usize) -> Turns<T> {
        Turns {
            most,
            under_way: FxHashMap::default(),
            waiting: VecDeque::new(),
        }
    }

    /// `item` asks for a turn: it is given back if it may start now, and kept if not.
    pub fn arrive(&mut self, id: RequestId, item: T, now: Instant) -> Option<T> {
        if self.under_way.len() < self.most {
            self.under_way.insert(id, Some(now));
            return Some(item);
        }
        self.waiting.push_back((id, item));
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
            since.is_none_or(|since| {
                now.saturating_duration_since(since) < MOST_WAIT_FOR_AN_ANSWER
            })
        });
        self.start_waiting(now)
    }

    /// When [`expire`](Turns::expire) next has something to do: never while nothing waits.
    pub fn next_expiry(&self) -> Option<Instant> {
        if self.waiting.is_empty() {
            return None;
        }
        let oldest = self.under_way.values().flatten().min()?;
        Some(*oldest + MOST_WAIT_FOR_AN_ANSWER)
    }

    fn start_waiting(&mut self, now: Instant) -> Vec<T> {
        let mut next = Vec::new();
        while self.under_way.len() < self.most {
            let Some((id, item)) = self.waiting.pop_front() else {
                break;
            };
            self.under_way.insert(id, Some(now));
            next.push(item);
        }
        next
    }

    /// Take those of `ids` that still wait out of the queue.
    pub fn leave(&mut self, ids: &[RequestId]) -> Vec<(RequestId, T)> {
        if self.waiting.is_empty() {
            return Vec::new();
        }
        let ids: FxHashSet<&RequestId> = ids.iter().collect();
        let (left, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|(id, _)| ids.contains(id));
        self.waiting = waiting;
        Vec::from(left)
    }
}
