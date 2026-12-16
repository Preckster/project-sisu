// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::custom_trace!` reports what the body hands to `mark`, in the order of the body, to the
//! `Traceable` of whichever engine is on.
//!
//! The leaves below only record their name, and never touch the tracer, so no collector is
//! needed: what is checked is which fields are reported and in which order, not a collection.
//! Each engine is called the way its collector calls: SpiderMonkey's `trace` with a null tracer
//! (the leaves ignore it), and Boa's `trace_non_roots`, which takes no tracer; the macro writes
//! the same body into `run_finalizer` as well, which one test calls. The test is otherwise the
//! same under both features.

#![cfg(any(feature = "spidermonkey", feature = "boa"))]

use std::cell::RefCell;

use js::gc::Traceable;

thread_local! {
    static SEEN: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` and returns the names that the leaves recorded meanwhile.
fn seen_during(f: impl FnOnce()) -> Vec<&'static str> {
    SEEN.with(|seen| seen.borrow_mut().clear());
    f();
    SEEN.with(|seen| seen.borrow().clone())
}

fn record(name: &'static str) {
    SEEN.with(|seen| seen.borrow_mut().push(name));
}

/// A leaf that records its name when it is traced.
#[derive(Clone)]
struct Leaf(&'static str);

// SAFETY: the leaf holds nothing that the collector must see.
#[cfg(feature = "spidermonkey")]
unsafe impl Traceable for Leaf {
    unsafe fn trace(&self, _: *mut js::jsapi::JSTracer) {
        record(self.0);
    }
}

// SAFETY: the leaf holds nothing that the collector must see. `trace` has no tracer to use here
// and records nothing, so that each of the calls below sees a name once.
#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
unsafe impl Traceable for Leaf {
    unsafe fn trace(&self, _: &mut js::gc::Tracer) {}

    unsafe fn trace_non_roots(&self) {
        record(self.0);
    }

    fn run_finalizer(&self) {
        record(self.0);
    }
}

js::impl_finalize!(Leaf);

/// Makes the collector's call that reports `value`'s fields, as far as a test can.
fn report<T: Traceable>(value: &T) -> Vec<&'static str> {
    #[cfg(feature = "spidermonkey")]
    // SAFETY: the leaves never use the tracer.
    let seen = seen_during(|| unsafe { value.trace(std::ptr::null_mut()) });
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    // SAFETY: the leaves hold nothing; `trace_non_roots` takes no tracer.
    let seen = seen_during(|| unsafe { value.trace_non_roots() });
    seen
}

/// Three fields, of which the body reports two, and not in the order of the fields.
#[derive(Clone)]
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

js::impl_finalize!(Triple);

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

js::impl_finalize!([<T: Traceable>] [] Many<T>);

/// A body that marks nothing, as the no-op impls of Servo's files have.
struct Nothing;

// SAFETY: there is nothing to report.
unsafe impl Traceable for Nothing {
    js::custom_trace!(this, mark, {});
}

js::impl_finalize!(Nothing);

#[test]
fn reports_in_the_order_of_the_body() {
    let triple = Triple {
        first: Leaf("first"),
        skipped: Leaf("skipped"),
        last: Leaf("last"),
    };
    assert_eq!(triple.skipped.0, "skipped");
    assert_eq!(report(&triple), ["last", "first"]);
}

#[test]
fn a_loop_and_an_early_return_work_in_the_body() {
    let many = Many {
        leaves: vec![Leaf("a"), Leaf("b"), Leaf("c"), Leaf("d")],
        stop_after: 3,
    };
    assert_eq!(report(&many), ["a", "b", "c"]);
}

#[test]
fn an_empty_body_reports_nothing() {
    assert!(report(&Nothing).is_empty());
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
    js::impl_finalize!(Outer);
    let outer = Outer {
        inner: Triple {
            first: Leaf("first"),
            skipped: Leaf("skipped"),
            last: Leaf("last"),
        },
        extra: Leaf("extra"),
    };
    assert_eq!(outer.inner.skipped.0, "skipped");
    assert_eq!(report(&outer), ["last", "first", "extra"]);
}

/// A trait of the kind `script_bindings` has in `CustomTraceable`: a type that cannot be
/// `Traceable` (a foreign one) is traced through a trait of the crate's own. On Boa it has the
/// three methods of `Trace` and no `Finalize`.
trait Custom {
    #[cfg(feature = "spidermonkey")]
    unsafe fn trace(&self, trc: *mut js::jsapi::JSTracer);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    unsafe fn trace(&self, tracer: &mut js::gc::Tracer);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    unsafe fn trace_non_roots(&self);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    fn run_finalizer(&self);
}

/// A foreign type, as far as this test is concerned: it is `Custom` and not `Traceable`, and
/// holds a leaf that it reports.
struct Foreign(Leaf);

#[cfg(feature = "spidermonkey")]
impl Custom for Foreign {
    js::custom_trace!(this, mark, {
        mark(&this.0);
    });
}

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
impl Custom for Foreign {
    // SAFETY (all three calls): the leaf holds nothing, and each call is handed on as it came.
    unsafe fn trace(&self, tracer: &mut js::gc::Tracer) {
        unsafe { Traceable::trace(&self.0, tracer) }
    }

    unsafe fn trace_non_roots(&self) {
        unsafe { Traceable::trace_non_roots(&self.0) }
    }

    fn run_finalizer(&self) {
        Traceable::run_finalizer(&self.0);
    }
}

/// A struct with a field that is only `Custom`, reported through `mark_custom` between two that
/// are `Traceable`.
struct WithCustom {
    before: Leaf,
    foreign: Foreign,
    after: Leaf,
}

// SAFETY: the body reports every field.
unsafe impl Traceable for WithCustom {
    js::custom_trace!(this, mark, mark_custom: Custom, {
        mark(&this.before);
        mark_custom(&this.foreign);
        mark(&this.after);
    });
}

js::impl_finalize!(WithCustom);

fn with_custom() -> WithCustom {
    WithCustom {
        before: Leaf("before"),
        foreign: Foreign(Leaf("foreign")),
        after: Leaf("after"),
    }
}

#[test]
fn a_custom_field_is_reported_in_its_place_between_the_others() {
    assert_eq!(report(&with_custom()), ["before", "foreign", "after"]);
}

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
#[test]
fn boa_runs_the_body_for_every_call_of_the_collector() {
    // The macro writes the body into `trace_non_roots` and `run_finalizer` as well as into
    // `trace`: a field left out of one would be left out of what the collector does there.
    let value = with_custom();
    assert_eq!(
        seen_during(|| value.run_finalizer()),
        ["before", "foreign", "after"]
    );
    let plain = Triple {
        first: Leaf("one"),
        skipped: Leaf("two"),
        last: Leaf("three"),
    };
    assert_eq!(seen_during(|| plain.run_finalizer()), ["three", "one"]);
}

#[test]
fn a_generic_type_with_a_where_clause_gets_its_finalize() {
    struct Wrapper<T> {
        value: T,
    }
    // SAFETY: the body reports the one field.
    unsafe impl<T> Traceable for Wrapper<T>
    where
        T: Traceable + Clone,
    {
        js::custom_trace!(this, mark, {
            mark(&this.value);
        });
    }
    js::impl_finalize!([<T>] [where T: Traceable + Clone] Wrapper<T>);

    let wrapper = Wrapper {
        value: Triple {
            first: Leaf("one"),
            skipped: Leaf("two"),
            last: Leaf("three"),
        },
    };
    assert_eq!(wrapper.value.clone().skipped.0, "two");
    assert_eq!(report(&wrapper), ["three", "one"]);
}
