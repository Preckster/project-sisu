// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which `id` and `name` values the elements of a document may have (issue #1147). Looking a name up in the
//! document's maps takes an atom, and making one for every read of a member of `document` costs more than the rest
//! of the lookup.

use std::cell::Cell;
use std::hash::BuildHasher;

use rustc_hash::FxBuildHasher;

const WORDS: usize = 128;

/// A set of bits, one of them chosen by the hash of each name. A name whose bit is clear was never added; a name
/// whose bit is set may have been. Nothing is taken out again, so a document that has had very many names answers
/// "may have" more often, and the maps are asked.
#[derive(MallocSizeOf)]
pub(crate) struct NameFilter(Box<[Cell<u64>]>);

impl Default for NameFilter {
    fn default() -> Self {
        NameFilter(vec![Cell::new(0); WORDS].into_boxed_slice())
    }
}

impl NameFilter {
    fn place(&self, name: &str) -> (&Cell<u64>, u64) {
        let bit = FxBuildHasher.hash_one(name) as usize % (WORDS * 64);
        (&self.0[bit / 64], 1 << (bit % 64))
    }

    pub(crate) fn add(&self, name: &str) {
        let (word, mask) = self.place(name);
        word.set(word.get() | mask);
    }

    pub(crate) fn may_contain(&self, name: &str) -> bool {
        let (word, mask) = self.place(name);
        word.get() & mask != 0
    }
}
