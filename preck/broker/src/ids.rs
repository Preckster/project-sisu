// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who made an identifier that another process could name.
//!
//! A request is named by a random 128-bit number, and a file token by two of them: a process that
//! has not been given one cannot guess it. A **history state** and a **cookie listener** are named
//! by a pair of 32-bit counters (the process's namespace and the next index), which a process can
//! write for any other process's. Whoever uses such a number first, through the first process, owns
//! it: another process that names it is refused (check 20 and check 21 of
//! `docs/design/process-broker.md`).
//!
//! An answer that the network **keeps** (a preload) is named by a random number that the process
//! makes, and the network has one store of them for all processes. No process should be safe only
//! because nobody guesses its numbers, so their owners are kept here too (check 12).
//!
//! The owners are kept for the whole first process, not for one record, because the question is
//! asked of a record about the **other** records' numbers.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use net_traits::request::PreloadId;
use servo_base::id::{CookieStoreId, HistoryStateId};

/// The number of a record, which says whose a thing is. One for each record, never reused.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Owner(u64);

impl Owner {
    pub(crate) fn next() -> Owner {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Owner(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// The owner of each number of one kind.
pub(crate) struct Owners<T> {
    owners: Mutex<HashMap<T, Owner>>,
}

impl<T: Eq + Hash> Owners<T> {
    fn new() -> Self {
        Owners {
            owners: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<T, Owner>> {
        self.owners.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `owner` uses `id`. It becomes the owner if nobody is; says whether `owner` is the owner.
    pub(crate) fn claim(&self, id: T, owner: Owner) -> bool {
        *self.lock().entry(id).or_insert(owner) == owner
    }

    /// `owner` uses `id` for the first time. It becomes the owner only if nobody is, not even
    /// `owner` itself; says whether it did.
    pub(crate) fn claim_unused(&self, id: T, owner: Owner) -> bool {
        match self.lock().entry(id) {
            Entry::Vacant(free) => {
                free.insert(owner);
                true
            },
            Entry::Occupied(_) => false,
        }
    }

    /// Whether anybody owns `id`.
    pub(crate) fn is_owned(&self, id: &T) -> bool {
        self.lock().contains_key(id)
    }

    /// Whether somebody other than `owner` owns `id`.
    pub(crate) fn taken_by_another(&self, id: &T, owner: Owner) -> bool {
        self.lock().get(id).is_some_and(|held_by| *held_by != owner)
    }

    /// Whether `owner` owns `id`.
    pub(crate) fn owns(&self, id: &T, owner: Owner) -> bool {
        self.lock().get(id) == Some(&owner)
    }

    /// `owner` lets go of `id`, if it owns it.
    pub(crate) fn release(&self, id: &T, owner: Owner) {
        let mut owners = self.lock();
        if owners.get(id) == Some(&owner) {
            owners.remove(id);
        }
    }

    /// `owner` lets go of everything it owns (the process is gone).
    pub(crate) fn release_all(&self, owner: Owner) {
        self.lock().retain(|_, held_by| *held_by != owner);
    }
}

/// The history states that a process has set. They stay with their owner until the owner removes
/// them: a state outlives the process that made it (it is in the network thread), so does its
/// owner.
pub(crate) static HISTORY_STATES: LazyLock<Owners<HistoryStateId>> = LazyLock::new(Owners::new);

/// The cookie listeners that a process has registered. They go with the process.
pub(crate) static COOKIE_LISTENERS: LazyLock<Owners<CookieStoreId>> = LazyLock::new(Owners::new);

/// The answers that a process has had kept. They stay with their owner when the process is gone,
/// because the network does not let go of them then either: a number that was freed could be
/// registered by another process while the first one's answer is still on its way to it.
pub(crate) static KEPT_ANSWERS: LazyLock<Owners<PreloadId>> = LazyLock::new(Owners::new);
