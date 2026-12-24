// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which `id` and `name` values the elements of a document have (issue #1147). Looking a name up in the
//! document's maps takes an atom, and making one for every read of a member of `document` costs more than the rest
//! of the lookup.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::hash::BuildHasher;

use rustc_hash::{FxBuildHasher, FxHashMap};

/// How many `id` and `name` values of each 64-bit hash the maps hold. A name whose hash is not here is in neither
/// map; only a name that shares the whole hash with one that is here is looked up in vain. Each value that goes into
/// a map is added here, and each one that leaves a map is removed.
#[derive(Default, MallocSizeOf)]
pub(crate) struct NameFilter(RefCell<FxHashMap<u64, u32>>);

impl NameFilter {
    pub(crate) fn add(&self, name: &str) {
        // The maps hold no empty name.
        if name.is_empty() {
            return;
        }
        *self
            .0
            .borrow_mut()
            .entry(FxBuildHasher.hash_one(name))
            .or_insert(0) += 1;
    }

    pub(crate) fn remove(&self, name: &str) {
        if name.is_empty() {
            return;
        }
        if let Entry::Occupied(mut entry) =
            self.0.borrow_mut().entry(FxBuildHasher.hash_one(name))
        {
            *entry.get_mut() -= 1;
            if *entry.get() == 0 {
                entry.remove();
            }
        }
    }

    pub(crate) fn may_contain(&self, name: &str) -> bool {
        self.0.borrow().contains_key(&FxBuildHasher.hash_one(name))
    }
}
