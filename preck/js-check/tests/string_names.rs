// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the shared converters of `script_bindings` use for strings and for the boundary of
//! a native function, on both engines (issue 9 of `docs/design/boa-swap/milestone-3.md`):
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `ToString` | `mozjs::rust::ToString` |
//! | `jsstr_to_string` | `mozjs::conversions::jsstr_to_string` |
//! | `wrap_panic`, `maybe_resume_unwind` | `mozjs::panic` |

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

use js::context::JSContext;
use js::conversions::{ToJSValConvertible, jsstr_to_string};
use js::jsval::{BooleanValue, DoubleValue, Int32Value, NullValue, ObjectValue, UndefinedValue};
use js::panic::{maybe_resume_unwind, wrap_panic};
use js::rooted;
use js::rust::ToString;
use js::rust::wrappers2::JS_NewPlainObject;

/// `ToString` of `value` as a Rust string, by the two names.
fn to_string(cx: &mut JSContext, value: js::jsval::JSVal) -> String {
    rooted!(&in(cx) let value = value);
    // SAFETY: the handle is rooted.
    let string = unsafe { ToString(cx, value.handle()) };
    let string = NonNull::new(string).expect("a string for a value that has one");
    // SAFETY: the string is alive: nothing has run since `ToString`.
    unsafe { jsstr_to_string(cx, string) }
}

fn the_string_of_a_value(cx: &mut JSContext) {
    assert_eq!(to_string(cx, Int32Value(5)), "5");
    assert_eq!(to_string(cx, DoubleValue(1.5)), "1.5");
    assert_eq!(to_string(cx, BooleanValue(true)), "true");
    assert_eq!(to_string(cx, NullValue()), "null");
    assert_eq!(to_string(cx, UndefinedValue()), "undefined");
    // A string is its own: what is written to the engine is what is read back, whatever it holds.
    for sample in ["", "plain", "héllo ☃", "𝄞 clef", "nul\0inside"] {
        rooted!(&in(cx) let mut value = UndefinedValue());
        sample.to_jsval(cx, value.handle_mut());
        assert_eq!(to_string(cx, value.get()), sample);
    }
    // An object has the string of its `toString`.
    // SAFETY: rooted as it is made.
    rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
    assert_eq!(to_string(cx, ObjectValue(object.get())), "[object Object]");
}

fn the_payload_of_a_panic(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .expect("a message")
}

#[test]
fn strings_by_the_names_of_mozjs() {
    preck_js_check::run(the_string_of_a_value);
}

/// A panic that `wrap_panic` caught is kept on the thread (script does not see it) and `maybe_resume_unwind`
/// continues it, once, with the payload it had; with none pending, it does nothing.
#[test]
fn a_panic_is_kept_by_wrap_panic_and_resumed_by_maybe_resume_unwind() {
    // Nothing is pending to begin with.
    maybe_resume_unwind();

    // A body that does not panic is run, once.
    let mut runs = 0;
    wrap_panic(&mut || runs += 1);
    assert_eq!(runs, 1);
    maybe_resume_unwind();

    // A body that panics does not unwind out of `wrap_panic`.
    wrap_panic(&mut || panic!("kept on the thread"));
    let resumed = catch_unwind(AssertUnwindSafe(maybe_resume_unwind))
        .expect_err("the panic is resumed on the Rust side");
    assert_eq!(the_payload_of_a_panic(&*resumed), "kept on the thread");
    // Once: the next call has nothing to resume.
    maybe_resume_unwind();
}
