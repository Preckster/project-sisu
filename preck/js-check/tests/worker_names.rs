// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the worker and worklet files of `script` use and issue 12 of
//! `docs/design/boa-swap/milestone-4.md` adds, on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `NewArrayObject` (`paintworkletglobalscope.rs`), `JS_GetGCParameter` (`worklet.rs`) | `mozjs::rust::wrappers2` |
//!
//! `NewArrayObject` is given the values as `paintworkletglobalscope.rs` gives them (a rooted vector of values made
//! into a `HandleValueArray`), and the array that it makes is read from script. `JS_GetGCParameter` is asked for
//! the bytes that the collector holds, as a worklet's thread asks to decide when to collect, and must say that some
//! are held; the other parameters have no counterpart on Boa and are a stub marked `7` there.

use std::ffi::CString;

use js::context::JSContext;
use js::jsapi::{HandleValueArray, JSGCParamKey};
use js::jsval::{BooleanValue, DoubleValue, Int32Value, ObjectValue, UndefinedValue};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{GetArrayLength, JS_GetGCParameter, JS_SetProperty, NewArrayObject};
use js::rust::{CompileOptionsWrapper, HandleObject, evaluate_script};

/// Evaluates `code`, which must make `true`.
fn check(cx: &mut JSContext, global: HandleObject, code: &str) {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("worker_names").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code} throws"
    );
    assert!(
        value.get().is_boolean() && value.get().to_boolean(),
        "{code} is not true"
    );
}

fn names(cx: &mut JSContext) {
    let current_global = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current_global);

    // An array of three values, made from a rooted vector as `paintworkletglobalscope.rs` makes the arguments of
    // a paint function.
    rooted!(&in(cx) let mut values = vec![]);
    values.extend([Int32Value(7), DoubleValue(1.5), BooleanValue(true)].into_iter());
    let list = HandleValueArray::from(&values);
    // SAFETY: the values are rooted by the vector, and the list is of it.
    rooted!(&in(cx) let array = unsafe { NewArrayObject(cx, &list) });
    assert!(!array.get().is_null());

    let mut length = 0;
    // SAFETY: the handle holds a live array.
    assert!(unsafe { GetArrayLength(cx, array.handle(), &mut length) });
    assert_eq!(length, 3);

    // An empty list gives an empty array.
    let empty = HandleValueArray::empty();
    // SAFETY: the list has no values.
    rooted!(&in(cx) let empty_array = unsafe { NewArrayObject(cx, &empty) });
    assert!(!empty_array.get().is_null());

    // What script finds in them.
    rooted!(&in(cx) let array_value = ObjectValue(array.get()));
    rooted!(&in(cx) let empty_value = ObjectValue(empty_array.get()));
    let name = CString::new("paintArguments").unwrap();
    // SAFETY: a live context, a rooted global and a rooted value.
    assert!(unsafe { JS_SetProperty(cx, global.handle(), name.as_ptr(), array_value.handle()) });
    let name = CString::new("noArguments").unwrap();
    // SAFETY: as above.
    assert!(unsafe { JS_SetProperty(cx, global.handle(), name.as_ptr(), empty_value.handle()) });
    check(
        cx,
        global.handle(),
        "Array.isArray(paintArguments) && paintArguments.length === 3 && paintArguments[0] === 7 \
         && paintArguments[1] === 1.5 && paintArguments[2] === true",
    );
    check(
        cx,
        global.handle(),
        "Array.isArray(noArguments) && noArguments.length === 0",
    );

    // The collector holds some bytes: the parameter that a worklet's thread asks for.
    // SAFETY: a live context.
    assert!(unsafe { JS_GetGCParameter(cx, JSGCParamKey::JSGC_BYTES) } > 0);
}

#[test]
fn the_names_of_the_workers_and_worklets_files() {
    preck_js_check::run(names);
}
