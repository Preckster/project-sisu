// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The count of live DOM objects, and the one place where a DOM object is allocated.
//!
//! A forgotten trace is a leak on Boa, not a dangling pointer (the plan, 4.1), so the guard
//! against it is a count: how many DOM objects of this thread have been allocated and not yet
//! freed. It goes up in [`Dom::new`](super::Dom::new) and down when the collector frees the
//! allocation, which is later than the drop of the last handle: an object that nothing refers
//! to is counted until a collection has run. A thread that has dropped its roots and collected
//! must read zero (issue 14 of `docs/design/boa-swap/milestone-2.md` makes that a check).
//!
//! The count is kept in debug builds, which is what tests are, and in any build with the feature
//! `dom-live-count` of `preck-js`. A release build without the feature keeps none and allocates
//! the value as it is. The feature exists so that the cost can be measured: build the same
//! release program with and without it (`preck/js/examples/dom_handles.rs` does).
//!
//! A debug build also keeps a registry: the name of the Rust type of each live object, and how
//! many there are of it, so that [`shut_down_thread`](super::shut_down_thread) can say *which*
//! objects were left. A release build has the count and no names, so that the cost measured
//! with the feature is that of the number alone.

use boa_gc::{Gc, Trace};

/// The number of DOM objects of the calling thread that [`Dom::new`](super::Dom::new) has
/// allocated and the collector has not freed yet, or `None` in a build that does not count (a
/// release build without the feature `dom-live-count`).
///
/// An object that nothing refers to any more is still counted until a collection frees it.
#[must_use]
pub fn live_objects() -> Option<usize> {
    #[cfg(any(debug_assertions, feature = "dom-live-count"))]
    {
        Some(counted::live())
    }
    #[cfg(not(any(debug_assertions, feature = "dom-live-count")))]
    {
        None
    }
}

/// The number of wrappers (the objects of the engine that [`wrap`](super::wrap) makes) of the
/// calling thread that have been made and not freed yet, or `None` in a build that does not
/// count. It is kept where [`live_objects`] is, and for the same reason: a wrapper that is never
/// freed is a leak.
#[must_use]
pub fn live_wrappers() -> Option<usize> {
    #[cfg(any(debug_assertions, feature = "dom-live-count"))]
    {
        Some(counted::wrappers())
    }
    #[cfg(not(any(debug_assertions, feature = "dom-live-count")))]
    {
        None
    }
}

/// The Rust types of the DOM objects of the calling thread that are alive, with how many there
/// are of each, in the order of the names. Empty in a build that keeps no names (a release
/// build, with or without the feature `dom-live-count`), and also when nothing is alive.
#[must_use]
pub(super) fn live_types() -> Vec<(&'static str, usize)> {
    #[cfg(debug_assertions)]
    {
        counted::types()
    }
    #[cfg(not(debug_assertions))]
    {
        Vec::new()
    }
}

/// Counts a wrapper as made. Used by the data of a wrapper.
pub(super) fn wrapper_made() {
    #[cfg(any(debug_assertions, feature = "dom-live-count"))]
    counted::wrapper_made();
}

/// Counts a wrapper as freed. Used by the data of a wrapper, in its `Drop`.
pub(super) fn wrapper_freed() {
    #[cfg(any(debug_assertions, feature = "dom-live-count"))]
    counted::wrapper_freed();
}

/// Puts `value` into the collector, as the one allocation of a DOM object, and counts it where
/// the build counts.
#[cfg(any(debug_assertions, feature = "dom-live-count"))]
pub(super) fn allocate<T: Trace + 'static>(value: T) -> Gc<T> {
    let counted = Gc::new(counted::Counted::new(value));
    // SAFETY: `Counted<T>` is `#[repr(transparent)]` over a `T`, so the allocation holds a `T`
    // at the place where a `Gc<T>` looks for it. Tracing, finalizing and dropping go on using
    // the functions of `Counted<T>`, which the allocation remembers (`Gc::cast_unchecked`), and
    // that is how its `Drop` gets to count down.
    unsafe { Gc::cast_unchecked::<T>(counted) }
}

/// Puts `value` into the collector, as the one allocation of a DOM object. This build does not
/// count.
#[cfg(not(any(debug_assertions, feature = "dom-live-count")))]
pub(super) fn allocate<T: Trace + 'static>(value: T) -> Gc<T> {
    Gc::new(value)
}

#[cfg(any(debug_assertions, feature = "dom-live-count"))]
mod counted {
    use std::cell::Cell;

    #[cfg(debug_assertions)]
    use std::cell::RefCell;
    #[cfg(debug_assertions)]
    use std::collections::BTreeMap;

    use boa_gc::{Finalize, Trace, Tracer};

    // A number with no destructor, so it can be read and written at any point in the life of
    // the thread, also while the collector frees what is left as the thread ends.
    thread_local!(static LIVE: Cell<usize> = const { Cell::new(0) });
    thread_local!(static WRAPPERS: Cell<usize> = const { Cell::new(0) });

    // The registry of type names. Unlike the numbers above it has a destructor, so it can be gone
    // while the collector frees what is left as the thread ends: every use is `try_with`, and a
    // registry that is gone has nothing left to say. The number is what counts.
    #[cfg(debug_assertions)]
    thread_local!(static TYPES: RefCell<BTreeMap<&'static str, usize>> = const { RefCell::new(BTreeMap::new()) });

    #[cfg(debug_assertions)]
    pub(super) fn types() -> Vec<(&'static str, usize)> {
        TYPES
            .try_with(|types| {
                types
                    .borrow()
                    .iter()
                    .map(|(&name, &count)| (name, count))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn live() -> usize {
        LIVE.get()
    }

    pub(super) fn wrappers() -> usize {
        WRAPPERS.get()
    }

    pub(super) fn wrapper_made() {
        WRAPPERS.set(WRAPPERS.get() + 1);
    }

    pub(super) fn wrapper_freed() {
        WRAPPERS.set(WRAPPERS.get().saturating_sub(1));
    }

    /// The value of a counted allocation. It is the value and nothing else, so a handle to the
    /// allocation can be read as a handle to the value.
    #[repr(transparent)]
    pub(super) struct Counted<T>(T);

    impl<T> Counted<T> {
        pub(super) fn new(value: T) -> Counted<T> {
            LIVE.set(LIVE.get() + 1);
            #[cfg(debug_assertions)]
            let _ = TYPES.try_with(|types| {
                *types
                    .borrow_mut()
                    .entry(std::any::type_name::<T>())
                    .or_default() += 1;
            });
            Counted(value)
        }
    }

    impl<T> Drop for Counted<T> {
        fn drop(&mut self) {
            LIVE.set(LIVE.get() - 1);
            #[cfg(debug_assertions)]
            let _ = TYPES.try_with(|types| {
                let mut types = types.borrow_mut();
                let name = std::any::type_name::<T>();
                if let Some(count) = types.get_mut(name) {
                    *count -= 1;
                    if *count == 0 {
                        types.remove(name);
                    }
                }
            });
        }
    }

    impl<T: Trace> Finalize for Counted<T> {}

    // SAFETY: the one thing in a `Counted` is the value, and each method hands the call on to
    // it. `run_finalizer` must be handed on too: it is where the handles of a value that is
    // being swept are given back (`Gc::drop` does nothing during a sweep).
    unsafe impl<T: Trace> Trace for Counted<T> {
        unsafe fn trace(&self, tracer: &mut Tracer) {
            // SAFETY: as for the caller, which is the collector.
            unsafe { Trace::trace(&self.0, tracer) }
        }

        unsafe fn trace_non_roots(&self) {
            // SAFETY: as above.
            unsafe { Trace::trace_non_roots(&self.0) }
        }

        fn run_finalizer(&self) {
            Finalize::finalize(self);
            Trace::run_finalizer(&self.0);
        }
    }
}
