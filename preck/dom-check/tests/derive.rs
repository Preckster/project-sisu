// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `#[derive(JSTraceable)]`, with `#[no_trace]` and `#[custom_trace]`, on both engines (issue 10
//! of `docs/design/boa-swap/milestone-2.md`).
//!
//! The leaves only record their name when the struct that holds them reports them, so that no
//! collector is needed. What is checked is the derive's output: which fields it reports, and in
//! which order. The order is the one that the derive wrote before it went through
//! `js::custom_trace!`: the fields of a struct in the order of the struct, and for an enum the
//! fields of the variant that the value is.
//!
//! SpiderMonkey's `trace` is called with a null tracer, which the leaves ignore; Boa's
//! `trace_non_roots` takes no tracer, and its `run_finalizer` is the third place where the
//! derive's output has the body, which one test calls. The test is otherwise the same under both
//! features.

#![deny(unsafe_code)]

// As in `script` and `script_bindings`: this is how `#[derive(JSTraceable)]` is found, next to the
// trait of the same name, which on Boa comes with that derive too (`js::gc::Traceable`).
// Not needed on Boa, where the import of `JSTraceable` below brings the derive too.
#[cfg_attr(not(feature = "spidermonkey"), allow(unused_imports))]
#[macro_use]
extern crate jstraceable_derive;

use std::cell::RefCell;

use preck_dom_check::JSTraceable;

thread_local! {
    static SEEN: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn seen_during(f: impl FnOnce()) -> Vec<&'static str> {
    SEEN.with(|seen| seen.borrow_mut().clear());
    f();
    SEEN.with(|seen| seen.borrow().clone())
}

fn record(name: &'static str) {
    SEEN.with(|seen| seen.borrow_mut().push(name));
}

/// A leaf that records its name when it is reported.
#[derive(Clone)]
struct Leaf(&'static str);

#[cfg(feature = "spidermonkey")]
#[expect(unsafe_code)]
// SAFETY: the leaf holds nothing that the collector must see.
unsafe impl JSTraceable for Leaf {
    #[expect(unsafe_code)]
    unsafe fn trace(&self, _: *mut js::jsapi::JSTracer) {
        record(self.0);
    }
}

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
#[expect(unsafe_code)]
// SAFETY: the leaf holds nothing that the collector must see. `trace` has no tracer to use and
// records nothing, so that each of the calls below sees a name once.
unsafe impl JSTraceable for Leaf {
    #[expect(unsafe_code)]
    unsafe fn trace(&self, _: &mut js::gc::Tracer) {}

    #[expect(unsafe_code)]
    unsafe fn trace_non_roots(&self) {
        record(self.0);
    }

    fn run_finalizer(&self) {
        record(self.0);
    }
}

js::impl_finalize!(Leaf);

/// Makes the call that the collector makes, as far as a test can.
fn report<T: JSTraceable>(value: &T) -> Vec<&'static str> {
    #[cfg(feature = "spidermonkey")]
    #[expect(unsafe_code)]
    // SAFETY: the leaves never use the tracer.
    let seen = seen_during(|| unsafe { value.trace(std::ptr::null_mut()) });
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[expect(unsafe_code)]
    // SAFETY: the leaves hold nothing; `trace_non_roots` takes no tracer.
    let seen = seen_during(|| unsafe { value.trace_non_roots() });
    seen
}

/// A type that is not traceable on either engine.
struct Plain(#[expect(dead_code)] u32);

/// A trait of the kind `script_bindings` has in `CustomTraceable`, for the fields that are
/// marked `#[custom_trace]`. The derive names it as `crate::CustomTraceable`. On Boa it has the
/// three methods of `Trace` and no `Finalize`.
trait CustomTraceable {
    #[cfg(feature = "spidermonkey")]
    #[expect(unsafe_code)]
    unsafe fn trace(&self, trc: *mut js::jsapi::JSTracer);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[expect(unsafe_code)]
    unsafe fn trace(&self, tracer: &mut js::gc::Tracer);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    #[expect(unsafe_code)]
    unsafe fn trace_non_roots(&self);
    #[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
    fn run_finalizer(&self);
}

/// A type that is only `CustomTraceable`, as a foreign type is in Servo. It holds two leaves.
struct Foreign(Leaf, Leaf);

#[cfg(feature = "spidermonkey")]
impl CustomTraceable for Foreign {
    js::custom_trace!(this, mark, {
        mark(&this.0);
        mark(&this.1);
    });
}

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
impl CustomTraceable for Foreign {
    #[expect(unsafe_code)]
    unsafe fn trace(&self, tracer: &mut js::gc::Tracer) {
        // SAFETY: handed on as it came, to leaves that hold nothing.
        unsafe {
            JSTraceable::trace(&self.0, tracer);
            JSTraceable::trace(&self.1, tracer);
        }
    }

    #[expect(unsafe_code)]
    unsafe fn trace_non_roots(&self) {
        // SAFETY: as above.
        unsafe {
            JSTraceable::trace_non_roots(&self.0);
            JSTraceable::trace_non_roots(&self.1);
        }
    }

    fn run_finalizer(&self) {
        JSTraceable::run_finalizer(&self.0);
        JSTraceable::run_finalizer(&self.1);
    }
}

#[derive(JSTraceable)]
struct Named {
    first: Leaf,
    #[no_trace]
    skipped: Plain,
    last: Leaf,
}

#[derive(JSTraceable)]
struct Tuple(Leaf, #[no_trace] Plain, Leaf);

#[derive(JSTraceable)]
struct Unit;

#[derive(JSTraceable)]
enum Choice {
    Two(Leaf, Leaf),
    Named {
        a: Leaf,
        #[no_trace]
        b: Plain,
        c: Leaf,
    },
    Nothing,
}

#[derive(JSTraceable)]
struct Generic<T> {
    first: T,
    second: Leaf,
}

#[derive(JSTraceable)]
struct WithWhere<T>
where
    T: Clone,
{
    value: T,
}

#[derive(JSTraceable)]
struct Nested {
    before: Leaf,
    inner: Named,
    after: Leaf,
}

#[derive(JSTraceable)]
struct Bypassed {
    traced: Leaf,
    // `Leaf` is traceable, so a bare `#[no_trace]` would be refused. With a reason the derive
    // trusts the author, and does not report the field.
    #[no_trace = "a leaf that is left out on purpose, to show that a reason is accepted"]
    left_out: Leaf,
}

#[derive(JSTraceable)]
struct WithCustom {
    before: Leaf,
    #[custom_trace]
    foreign: Foreign,
    after: Leaf,
}

#[derive(JSTraceable)]
enum CustomInAVariant {
    Plain(Leaf),
    Custom(#[custom_trace] Foreign, Leaf),
}

fn named() -> Named {
    Named {
        first: Leaf("first"),
        skipped: Plain(1),
        last: Leaf("last"),
    }
}

#[test]
fn a_struct_reports_its_fields_in_the_order_of_the_struct() {
    assert_eq!(report(&named()), ["first", "last"]);
}

#[test]
fn a_tuple_struct_and_a_unit_struct() {
    assert_eq!(report(&Tuple(Leaf("0"), Plain(1), Leaf("2"))), ["0", "2"]);
    assert!(report(&Unit).is_empty());
}

#[test]
fn an_enum_reports_the_fields_of_the_variant_that_it_is() {
    assert_eq!(report(&Choice::Two(Leaf("x"), Leaf("y"))), ["x", "y"]);
    assert_eq!(
        report(&Choice::Named {
            a: Leaf("a"),
            b: Plain(0),
            c: Leaf("c"),
        }),
        ["a", "c"]
    );
    assert!(report(&Choice::Nothing).is_empty());
}

#[test]
fn a_generic_struct_reports_the_field_of_its_parameter_first() {
    let value = Generic {
        first: named(),
        second: Leaf("second"),
    };
    assert_eq!(report(&value), ["first", "last", "second"]);
}

#[test]
fn a_struct_with_a_where_clause() {
    let value = WithWhere {
        value: Leaf("value"),
    };
    assert_eq!(report(&value), ["value"]);
}

#[test]
fn one_struct_inside_another_reports_in_place() {
    let value = Nested {
        before: Leaf("before"),
        inner: named(),
        after: Leaf("after"),
    };
    assert_eq!(report(&value), ["before", "first", "last", "after"]);
}

#[test]
fn no_trace_with_a_reason_is_accepted_for_a_traceable_type_and_leaves_the_field_out() {
    let value = Bypassed {
        traced: Leaf("traced"),
        left_out: Leaf("left out"),
    };
    assert_eq!(report(&value), ["traced"]);
}

#[test]
fn a_custom_trace_field_is_reported_in_its_place_through_its_own_trait() {
    let value = WithCustom {
        before: Leaf("before"),
        foreign: Foreign(Leaf("foreign 0"), Leaf("foreign 1")),
        after: Leaf("after"),
    };
    assert_eq!(
        report(&value),
        ["before", "foreign 0", "foreign 1", "after"]
    );

    let in_a_variant = CustomInAVariant::Custom(Foreign(Leaf("c0"), Leaf("c1")), Leaf("c2"));
    assert_eq!(report(&in_a_variant), ["c0", "c1", "c2"]);
    assert_eq!(report(&CustomInAVariant::Plain(Leaf("p"))), ["p"]);
}

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
#[test]
fn on_boa_the_other_two_methods_have_the_same_body() {
    // The derive's output has the body in `trace_non_roots` and in `run_finalizer`, and a field
    // that was left out of one would be left out of what the collector does there.
    let value = WithCustom {
        before: Leaf("before"),
        foreign: Foreign(Leaf("foreign 0"), Leaf("foreign 1")),
        after: Leaf("after"),
    };
    assert_eq!(
        seen_during(|| JSTraceable::run_finalizer(&value)),
        ["before", "foreign 0", "foreign 1", "after"]
    );
    let value = Choice::Named {
        a: Leaf("a"),
        b: Plain(0),
        c: Leaf("c"),
    };
    assert_eq!(
        seen_during(|| JSTraceable::run_finalizer(&value)),
        ["a", "c"]
    );
}
