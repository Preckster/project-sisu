// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the error path of the generated glue uses (issue 12 of
//! `docs/design/boa-swap/milestone-3.md`: `Fallible<T>` and the crate's `Error` as exceptions), on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `throw_range_error` | `mozjs::error::throw_range_error` |
//! | `ExceptionStackBehavior` | `mozjs::jsapi::ExceptionStackBehavior` |
//! | `JS_SetPendingException` | `mozjs::rust::wrappers2::JS_SetPendingException` |
//! | `JS_GetPendingException` | `mozjs::rust::wrappers2::JS_GetPendingException` |

use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::error::{throw_range_error, throw_type_error};
use js::jsapi::ExceptionStackBehavior;
use js::jsval::{Int32Value, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{
    JS_ClearPendingException, JS_GetPendingException, JS_GetProperty, JS_IsExceptionPending,
    JS_SetPendingException,
};

/// The string of the property `name` of the object that is pending.
fn pending_property(cx: &mut JSContext, name: &std::ffi::CStr) -> String {
    rooted!(&in(cx) let mut pending = UndefinedValue());
    // SAFETY: a live context, and rooted values.
    unsafe {
        assert!(JS_GetPendingException(cx, pending.handle_mut()));
    }
    assert!(pending.get().is_object(), "an error is an object");
    rooted!(&in(cx) let object = pending.get().to_object());
    rooted!(&in(cx) let mut property = UndefinedValue());
    // SAFETY: the object is rooted and alive.
    assert!(unsafe { JS_GetProperty(cx, object.handle(), name.as_ptr(), property.handle_mut()) });
    match String::from_jsval(cx, property.handle(), ()) {
        Ok(ConversionResult::Success(text)) => text,
        _ => panic!("the property {name:?} is a string"),
    }
}

fn the_pending_exception(cx: &mut JSContext) {
    // SAFETY: a live context, and rooted values, throughout.
    unsafe {
        // Nothing is pending: there is nothing to read, and the value is left as it was.
        assert!(!JS_IsExceptionPending(cx));
        rooted!(&in(cx) let mut read = Int32Value(7));
        assert!(!JS_GetPendingException(cx, read.handle_mut()));
        assert_eq!(read.get().to_int32(), 7);

        // A value made pending is what is read, as often as it is read, until it is cleared.
        rooted!(&in(cx) let mut thrown = UndefinedValue());
        "thrown".to_jsval(cx, thrown.handle_mut());
        JS_SetPendingException(cx, thrown.handle(), ExceptionStackBehavior::Capture);
        assert!(JS_IsExceptionPending(cx));
        for _ in 0..2 {
            rooted!(&in(cx) let mut read = UndefinedValue());
            assert!(JS_GetPendingException(cx, read.handle_mut()));
            assert!(matches!(
                String::from_jsval(cx, read.handle(), ()),
                Ok(ConversionResult::Success(text)) if text == "thrown"
            ));
        }
        // A second value replaces the first; `DoNotCapture` is the same here.
        rooted!(&in(cx) let number = Int32Value(42));
        JS_SetPendingException(cx, number.handle(), ExceptionStackBehavior::DoNotCapture);
        rooted!(&in(cx) let mut read = UndefinedValue());
        assert!(JS_GetPendingException(cx, read.handle_mut()));
        assert_eq!(read.get().to_int32(), 42);
        JS_ClearPendingException(cx);
        assert!(!JS_IsExceptionPending(cx));

        // `throw_range_error` and `throw_type_error` leave an error of their kind pending, with the message,
        // and the error read twice is the same object.
        throw_range_error(cx, c"out of range");
        assert!(JS_IsExceptionPending(cx));
        assert_eq!(pending_property(cx, c"name"), "RangeError");
        assert_eq!(pending_property(cx, c"message"), "out of range");
        rooted!(&in(cx) let mut first = UndefinedValue());
        rooted!(&in(cx) let mut second = UndefinedValue());
        assert!(JS_GetPendingException(cx, first.handle_mut()));
        assert!(JS_GetPendingException(cx, second.handle_mut()));
        assert_eq!(first.get().to_object(), second.get().to_object());
        JS_ClearPendingException(cx);

        throw_type_error(cx, c"not a thing");
        assert_eq!(pending_property(cx, c"name"), "TypeError");
        assert_eq!(pending_property(cx, c"message"), "not a thing");
        JS_ClearPendingException(cx);
        assert!(!JS_IsExceptionPending(cx));
    }
}

#[test]
fn the_pending_exception_by_the_names_of_mozjs() {
    preck_js_check::run(the_pending_exception);
}
