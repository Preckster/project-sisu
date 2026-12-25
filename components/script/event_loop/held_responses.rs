/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The parts of navigation responses that wait for their document to be fully active again (issue
//! #736), with a bound on how much is kept for one document.

use std::collections::VecDeque;
use std::hash::Hash;

use rustc_hash::FxHashMap;

/// The most bytes of a response that are kept for one document.
pub const HELD_RESPONSE_LIMIT: usize = 4 * 1024 * 1024;

/// What each held message counts on top of its bytes: the message itself and the task that feeds
/// it. Without this a response that comes a byte at a time would be kept by the million.
pub const HELD_MESSAGE_COST: usize = 1024;

/// The most tasks that are held for a document that is not fully active: timers, messages of other
/// pages and the parts of a response (issue #795).
pub const HELD_TASK_LIMIT: usize = 10_000;

/// What is held for each document `K`: messages `M` in the order of their arrival.
pub struct HeldResponses<K, M>(FxHashMap<K, (VecDeque<M>, usize)>);

impl<K, M> Default for HeldResponses<K, M> {
    fn default() -> Self {
        Self(FxHashMap::default())
    }
}

impl<K: Eq + Hash, M> HeldResponses<K, M> {
    /// Keeps a message that carries `bytes` bytes of the response. Returns `false` if that makes
    /// more than the limit, counting [`HELD_MESSAGE_COST`] for each message: then nothing is kept
    /// for this document any more.
    pub fn push(&mut self, key: K, message: M, bytes: usize) -> bool {
        let held = self.counted(&key) + bytes + HELD_MESSAGE_COST;
        if held > HELD_RESPONSE_LIMIT {
            self.0.remove(&key);
            return false;
        }
        let entry = self.0.entry(key).or_default();
        entry.0.push_back(message);
        entry.1 = held;
        true
    }

    /// The oldest message of a document, which is then no longer held. `size` says how many bytes
    /// of the response a message carries.
    pub fn pop(&mut self, key: &K, size: impl Fn(&M) -> usize) -> Option<M> {
        let (messages, held) = self.0.get_mut(key)?;
        let message = messages.pop_front()?;
        *held -= size(&message) + HELD_MESSAGE_COST;
        if messages.is_empty() {
            self.0.remove(key);
        }
        Some(message)
    }

    /// Drops what is held for a document.
    pub fn remove(&mut self, key: &K) {
        self.0.remove(key);
    }

    /// What is held for a document, as counted against the limit.
    pub fn counted(&self, key: &K) -> usize {
        self.0.get(key).map_or(0, |(_, held)| *held)
    }
}
