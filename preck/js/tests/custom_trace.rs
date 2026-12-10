// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::custom_trace!` reports what the body hands to `mark`, in the order of the body, to the
//! `Traceable` of whichever engine is on.
//!
//! The leaves below only record their name, and never touch the tracer, so a null tracer is
//! enough: what is checked is which fields are reported and in which order, not a collection.
//! The test is the same under both features.

#![cfg(any(feature = "spidermonkey", feature = "boa"))]

use std::cell::RefCell;
use std::ptr;

use js::gc::Traceable;
use js::jsapi::JSTracer;

thread_local! {
    static SEEN: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` and returns the names that the leaves recorded meanwhile.
fn seen_during(f: impl FnOnce()) -> Vec<&'static str> {
    SEEN.with(|seen| seen.borrow_mut().clear());
    f();
    SEEN.with(|seen| seen.borrow().clone())
}

/// A leaf that records its name when it is traced.
struct Leaf(&'static str);

// SAFETY: the leaf holds nothing that the collector must see.
unsafe impl Traceable for Leaf {
    unsafe fn trace(&self, _: *mut JSTracer) {
        SEEN.with(|seen| seen.borrow_mut().push(self.0));
    }
}

/// Three fields, of which the body reports two, and not in the order of the fields.
struct Triple {
    first: Leaf,
    skipped: Leaf,
    last: Leaf,
}

// SAFETY: the body reports every field that matters; `skipped` is deliberately left out.
unsafe impl Traceable for Triple {
    js::custom_trace!(this, mark, {
        mark(&this.last);
        mark(&this.first);
    });
}

/// A generic wrapper that marks in a loop, and returns early.
struct Many<T> {
    leaves: Vec<T>,
    stop_after: usize,
}

// SAFETY: the body reports every leaf up to the one at which it stops, on purpose.
unsafe impl<T: Traceable> Traceable for Many<T> {
    js::custom_trace!(this, mark, {
        for (index, leaf) in this.leaves.iter().enumerate() {
            if index == this.stop_after {
                return;
            }
            mark(leaf);
        }
    });
}

/// A body that marks nothing, as the no-op impls of Servo's files have.
struct Nothing;

// SAFETY: there is nothing to report.
unsafe impl Traceable for Nothing {
    js::custom_trace!(this, mark, {});
}

#[test]
fn reports_in_the_order_of_the_body() {
    let triple = Triple {
        first: Leaf("first"),
        skipped: Leaf("skipped"),
        last: Leaf("last"),
    };
    assert_eq!(triple.skipped.0, "skipped");
    // SAFETY: the leaves never use the tracer.
    let seen = seen_during(|| unsafe { triple.trace(ptr::null_mut()) });
    assert_eq!(seen, ["last", "first"]);
}

#[test]
fn a_loop_and_an_early_return_work_in_the_body() {
    let many = Many {
        leaves: vec![Leaf("a"), Leaf("b"), Leaf("c"), Leaf("d")],
        stop_after: 3,
    };
    // SAFETY: as above.
    let seen = seen_during(|| unsafe { many.trace(ptr::null_mut()) });
    assert_eq!(seen, ["a", "b", "c"]);
}

#[test]
fn an_empty_body_reports_nothing() {
    // SAFETY: as above.
    let seen = seen_during(|| unsafe { Nothing.trace(ptr::null_mut()) });
    assert!(seen.is_empty());
}

#[test]
fn a_nested_one_reports_through_its_parent() {
    struct Outer {
        inner: Triple,
        extra: Leaf,
    }
    // SAFETY: the body reports both fields.
    unsafe impl Traceable for Outer {
        js::custom_trace!(this, mark, {
            mark(&this.inner);
            mark(&this.extra);
        });
    }
    let outer = Outer {
        inner: Triple {
            first: Leaf("first"),
            skipped: Leaf("skipped"),
            last: Leaf("last"),
        },
        extra: Leaf("extra"),
    };
    assert_eq!(outer.inner.skipped.0, "skipped");
    // SAFETY: as above.
    let seen = seen_during(|| unsafe { outer.trace(ptr::null_mut()) });
    assert_eq!(seen, ["last", "first", "extra"]);
}
