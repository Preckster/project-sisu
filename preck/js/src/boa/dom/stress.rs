// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Collecting at every allocation (issue 15 of `docs/design/boa-swap/milestone-2.md`).
//!
//! A collector that runs when a threshold is passed finds a bug in the code above it only when
//! the threshold happens to be passed at the one place that the bug needs. A test that wants a
//! collection at a given place can ask for one (`force_collect`), but only at the places that its
//! author thought of. This mode asks for one at every place: with a threshold of 0 and the
//! growth rule off (`collector-control`, `boa_gc::control`), every allocation in the thread's
//! heap runs a full collection first, so every object that is not held at that moment is freed
//! at that moment. Code that keeps a value alive by luck, because no allocation came between
//! making it and rooting it, fails here.
//!
//! # The function and the feature
//!
//! [`collect_at_every_allocation`] switches the mode on or off for the calling thread; the
//! collector's state is per thread, so the mode is too. It is there in every build, and a test
//! that wants the mode calls it.
//!
//! The Cargo feature `gc-stress` of `preck-js` makes the mode the default of the tests: a thread
//! that [`testing::on_a_thread_of_its_own`](super::testing::on_a_thread_of_its_own) starts
//! begins in it (through [`start_thread`]), and so does a thread that makes a `Runtime`. A test
//! that makes a thread in another way (`thread::spawn`) calls `start_thread` first in it, or its
//! objects are made outside the mode. The tests that are deliberately outside the mode are
//! listed in `docs/design/boa-swap/gc-stress.md`. The command is
//!
//! ```sh
//! cargo test -p preck-js --no-default-features --features boa,gc-stress
//! ```
//!
//! and, for the model of the DOM and the trial's checks, which are separate packages with a
//! feature of the same name that hands it on: `-p preck-dom-check -p preck-dom-trial`.
//!
//! # What it costs
//!
//! Every allocation runs a collection that visits the whole heap, so the time is that of the
//! allocations times the size of the heap. A test with a context of Boa (which has some tens of
//! thousands of objects) pays for it in every allocation that script makes. The pull request
//! that landed this has the time of a run against the normal one.
//!
//! # What it does not find
//!
//! A handle that the collector is not told about (a field left out of a `trace`) is a root on
//! Boa, not a dangling pointer, so this mode does not free it early: it shows as a leak, which
//! the teardown count (issue 14) finds in the normal mode too. What this mode finds is a value
//! that is held *without* a handle (a raw pointer, a reference into an object whose handles are
//! dropped) across an allocation, and a collector that is run while something is half done (a
//! cell that is borrowed, a table that is being filled).

use std::cell::Cell;

use boa_gc::control;

// Numbers with no destructor, so that they can be read at any point in the life of the thread,
// also while the collector frees what is left as the thread ends.
thread_local! {
    /// Whether this thread is in the mode, as this module set it.
    static ON: Cell<bool> = const { Cell::new(false) };
    /// The threshold and the growth rule that the thread had before the mode was switched on.
    static SAVED: Cell<Option<(usize, bool)>> = const { Cell::new(None) };
}

/// Switches the mode on or off for the calling thread: a threshold of 0 and the growth rule off
/// (every allocation runs a collection first), or the threshold and the rule that the thread had
/// when the mode was switched on.
///
/// Switching it on when it is on, or off when it is off, does nothing. No collection runs in the
/// call. It must not be called from code that the collector runs (a `Drop` of a value that it is
/// freeing, a `Trace`), as `boa_gc::control` says.
pub fn collect_at_every_allocation(on: bool) {
    if on == ON.get() {
        return;
    }
    if on {
        SAVED.set(Some((control::threshold(), control::growth())));
        control::set_growth(false);
        control::set_threshold(0);
    } else if let Some((threshold, growth)) = SAVED.take() {
        control::set_threshold(threshold);
        control::set_growth(growth);
    }
    ON.set(on);
}

/// Whether the calling thread is in the mode that [`collect_at_every_allocation`] switches.
#[must_use]
pub fn collecting_at_every_allocation() -> bool {
    ON.get()
}

/// Whether this build is one with the feature `gc-stress`, in which a thread of a test starts in
/// the mode.
#[must_use]
pub const fn gc_stress_feature() -> bool {
    cfg!(feature = "gc-stress")
}

/// What a thread of a test does first: switches the mode on if the feature `gc-stress` is on.
/// [`testing::on_a_thread_of_its_own`](super::testing::on_a_thread_of_its_own) calls it; a test
/// that makes a thread in another way calls it at the start of the thread.
pub fn start_thread() {
    if gc_stress_feature() {
        collect_at_every_allocation(true);
    }
}

/// Runs `f` with the mode off, and puts it back as it was. For the set-up that a test does of
/// things that are not what the mode is for, and that has so many allocations that every one
/// of them collecting would take minutes (the creation of a context of Boa, with the thousands
/// of objects of its built-ins).
pub fn without_collecting_at_every_allocation<R>(f: impl FnOnce() -> R) -> R {
    let was_on = ON.get();
    collect_at_every_allocation(false);
    let result = f();
    collect_at_every_allocation(was_on);
    result
}
