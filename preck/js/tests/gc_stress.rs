// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Collecting at every allocation (issue 15 of `docs/design/boa-swap/milestone-2.md`): the proof
//! that the mode is on when it is meant to be, and that it does what it says.
//!
//! A run of the other tests in the mode proves nothing if the mode is not on. These tests are
//! what says that it is:
//!
//! - after `N` allocations in the mode, the collector's own counter has gone up by `N` or more;
//! - without the mode, the same allocations do not run a collection each;
//! - an object that nothing holds is freed by the very next allocation, with no collection asked
//!   for;
//! - a thread that `js::dom::testing::on_a_thread_of_its_own` starts is in the mode if, and only
//!   if, the build has the feature `gc-stress`, so the command of the issue runs every other test
//!   in it. Run with `--nocapture` to see the numbers.
//!
//! Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::Cell;
use std::rc::Rc;

use boa_engine::gc::{Gc, control, empty_trace};
use boa_engine::prelude::{Finalize, Trace};
use js::dom::{
    Dom, DomStruct, collect_at_every_allocation, collecting_at_every_allocation, gc_stress_feature,
    testing, without_collecting_at_every_allocation,
};

/// Sets a flag when the allocation it sits in is freed. It holds no handle.
struct Flag(Rc<Cell<bool>>);

impl Drop for Flag {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

impl Finalize for Flag {}

// SAFETY: a flag holds no handle of the collector.
unsafe impl Trace for Flag {
    empty_trace!();
}

/// A DOM object with nothing in it but a flag that says when its allocation is freed.
#[repr(C)]
#[derive(Trace, Finalize)]
struct Leaf {
    freed: Flag,
}

// SAFETY: `#[repr(C)]`, aligned to 8, and made only by `Dom::new` below, which puts it in the
// collector at once.
unsafe impl DomStruct for Leaf {}

/// A value that the collector can own and that has no flag.
#[derive(Trace, Finalize)]
struct Plain {
    #[unsafe_ignore_trace]
    _number: usize,
}

fn leaf() -> (Dom<Leaf>, Rc<Cell<bool>>) {
    let freed = Rc::new(Cell::new(false));
    (
        Dom::new(Leaf {
            freed: Flag(freed.clone()),
        }),
        freed,
    )
}

/// The number of allocations in each of the loops below.
const N: usize = 200;

/// After `N` allocations in the mode, the number of collections is `N` or more: through
/// `Dom::new` (what a DOM object goes in by) and through `Gc::new` (what Boa's own objects go in
/// by, so that this does not depend on the DOM). The heap is not empty when the count starts:
/// Boa says that an allocation into an empty heap has nothing to collect.
#[test]
fn after_n_allocations_the_number_of_collections_is_n_or_more() {
    testing::on_a_thread_of_its_own(|| {
        // The thread's own rule, whatever it started in.
        collect_at_every_allocation(false);
        let default_threshold = control::threshold();
        let default_growth = control::growth();
        assert!(default_threshold > 0 && default_growth, "Boa's own rule");
        collect_at_every_allocation(true);
        assert!(collecting_at_every_allocation());
        assert_eq!(control::threshold(), 0);
        assert!(!control::growth());

        let (first, _) = leaf();
        let before = control::collections();
        let mut held = Vec::new();
        for _ in 0..N {
            held.push(leaf().0);
        }
        let through_dom = control::collections() - before;
        assert!(
            through_dom >= N,
            "{N} allocations of DOM objects ran {through_dom} collections"
        );

        let before = control::collections();
        let mut plain = Vec::new();
        for number in 0..N {
            plain.push(Gc::new(Plain { _number: number }));
        }
        let through_gc = control::collections() - before;
        assert!(
            through_gc >= N,
            "{N} allocations in Boa's collector ran {through_gc} collections"
        );
        println!(
            "in the mode: {N} Dom::new ran {through_dom} collections, {N} Gc::new ran {through_gc} \
             (threshold {}, growth {})",
            control::threshold(),
            control::growth()
        );

        // And back: the threshold and the rule that the thread had, and no collection to speak of.
        drop((first, held, plain));
        collect_at_every_allocation(false);
        assert!(!collecting_at_every_allocation());
        assert_eq!(control::threshold(), default_threshold);
        assert_eq!(control::growth(), default_growth);
        let before = control::collections();
        let mut held = Vec::new();
        for _ in 0..N {
            held.push(leaf().0);
        }
        let without = control::collections() - before;
        assert!(
            without < N / 10,
            "{N} allocations out of the mode ran {without} collections"
        );
        println!("out of the mode: {N} Dom::new ran {without} collections");
        drop(held);
    });
}

/// In the mode, an object that nothing holds any more is freed by the next allocation, with no
/// collection asked for. Out of the mode it is not.
#[test]
fn an_object_that_nothing_holds_is_freed_by_the_next_allocation() {
    testing::on_a_thread_of_its_own(|| {
        // Out of the mode (whatever the thread started in).
        collect_at_every_allocation(false);
        let (object, freed) = leaf();
        drop(object);
        let (next, _) = leaf();
        assert!(
            !freed.get(),
            "an allocation out of the mode does not collect"
        );
        drop(next);

        // In it.
        collect_at_every_allocation(true);
        let (object, freed) = leaf();
        drop(object);
        assert!(!freed.get(), "nothing has allocated since the drop");
        let (next, _) = leaf();
        assert!(freed.get(), "the next allocation collected, and freed it");
        drop(next);
    });
}

/// A thread of a test starts in the mode when the build has the feature `gc-stress`, and only
/// then. This is what makes the command of the issue run every other test in the mode.
#[test]
fn a_thread_of_a_test_starts_in_the_mode_with_the_feature_and_only_then() {
    testing::on_a_thread_of_its_own(|| {
        assert_eq!(gc_stress_feature(), cfg!(feature = "gc-stress"));
        assert_eq!(
            collecting_at_every_allocation(),
            cfg!(feature = "gc-stress")
        );
        assert_eq!(control::threshold() == 0, cfg!(feature = "gc-stress"));
        assert_eq!(!control::growth(), cfg!(feature = "gc-stress"));
        println!(
            "gc-stress feature: {}; this thread starts with threshold {} and growth {}",
            gc_stress_feature(),
            control::threshold(),
            control::growth()
        );
    });
}

/// The set-up that is not what the mode is for runs outside it, and the mode comes back.
#[test]
fn the_mode_can_be_left_for_a_set_up_and_comes_back() {
    testing::on_a_thread_of_its_own(|| {
        collect_at_every_allocation(true);
        let inside = without_collecting_at_every_allocation(|| {
            assert!(!collecting_at_every_allocation());
            assert!(control::threshold() > 0);
            let before = control::collections();
            let mut held = Vec::new();
            for _ in 0..N {
                held.push(leaf().0);
            }
            let collected = control::collections() - before;
            drop(held);
            collected
        });
        assert!(inside < N / 10, "{inside} collections outside the mode");
        assert!(collecting_at_every_allocation());
        assert_eq!(control::threshold(), 0);
        assert!(!control::growth());
    });
}
