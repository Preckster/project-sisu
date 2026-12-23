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

use std::collections::VecDeque;

use rustc_hash::FxHashSet;

use crate::request::RequestId;

/// How many requests a content process has under way at once. Those that a script or a page load
/// waits for, and `keepalive` requests, do not count and do not wait.
pub const MOST_FETCHES_AT_ONCE: usize = 100;

/// Public for its test (`tests/turns.rs`) only.
pub struct Turns<T> {
    most: usize,
    under_way: FxHashSet<RequestId>,
    waiting: VecDeque<(RequestId, T)>,
}

impl<T> Turns<T> {
    pub fn new(most: usize) -> Turns<T> {
        Turns {
            most,
            under_way: FxHashSet::default(),
            waiting: VecDeque::new(),
        }
    }

    /// `item` asks for a turn: it is given back if it may start now, and kept if not.
    pub fn arrive(&mut self, id: RequestId, item: T) -> Option<T> {
        if self.under_way.len() < self.most {
            self.under_way.insert(id);
            return Some(item);
        }
        self.waiting.push_back((id, item));
        None
    }

    /// These requests are over (or were never counted): those that start now, the longest
    /// waiting first.
    pub fn end(&mut self, ids: &[RequestId]) -> Vec<T> {
        for id in ids {
            self.under_way.remove(id);
        }
        let mut next = Vec::new();
        while self.under_way.len() < self.most {
            let Some((id, item)) = self.waiting.pop_front() else {
                break;
            };
            self.under_way.insert(id);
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
