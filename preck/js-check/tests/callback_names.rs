// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that callbacks use (issue 17 of `docs/design/boa-swap/milestone-3.md`), on both
//! engines, and what each of them does that is the same on both:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `IsCallable`, `HandleValueArray`, `HideScriptedCaller`, `UnhideScriptedCaller` | `mozjs::jsapi` |
//! | `Call`, `EnterRealm`, `LeaveRealm`, `JS_WrapObject` | `mozjs::rust::wrappers2` |
//!
//! What the stand-in does differently is not asked here, and is listed in
//! `docs/design/boa-swap/script-bindings-callbacks.md`: `EnterRealm` on a function that script made in a realm
//! other than the current one enters the current realm (`realm_of`), which `tests/generator_tests/callbacks.rs`
//! of `script_bindings` decides.

use std::ffi::CString;
use std::ptr;

use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible};
use js::jsapi::{
    HandleValueArray, HideScriptedCaller, IsCallable, JSObject, OnNewGlobalHookOption,
    UnhideScriptedCaller,
};
use js::jsval::{Int32Value, ObjectValue, UndefinedValue};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{
    Call, EnterRealm, JS_ClearPendingException, JS_GetPendingException, JS_IsExceptionPending,
    JS_NewGlobalObject, JS_WrapObject, LeaveRealm,
};
use js::rust::{
    CompileOptionsWrapper, HandleObject, HandleValue, RealmOptions, SIMPLE_GLOBAL_CLASS,
    evaluate_script,
};

/// Evaluates `code` in `global` and gives the object that it makes to `read`, in a rooted slot.
fn with_object<R>(
    cx: &mut JSContext,
    global: HandleObject,
    code: &str,
    read: impl FnOnce(&mut JSContext, HandleObject) -> R,
) -> R {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("callback_names").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code}"
    );
    assert!(value.get().is_object(), "{code}");
    rooted!(&in(cx) let object = value.get().to_object());
    read(cx, object.handle())
}

/// The string that a value is.
fn string(cx: &mut JSContext, value: HandleValue) -> String {
    match FromJSValConvertible::from_jsval(cx, value, ()) {
        Ok(ConversionResult::Success(text)) => text,
        _ => panic!("not a string"),
    }
}

/// What `IsCallable` says is the same as what script can call.
fn callable(cx: &mut JSContext, global: HandleObject) {
    for (code, expected) in [
        ("(function () {})", true),
        ("(() => 1)", true),
        ("Math.abs", true),
        ("(function () {}).bind(null)", true),
        ("(class {})", true),
        ("({})", false),
        ("[]", false),
        ("({ call() {} })", false),
        ("new Date()", false),
    ] {
        with_object(cx, global, code, |_, object| {
            // SAFETY: a live object.
            assert_eq!(unsafe { IsCallable(object.get()) }, expected, "{code}");
        });
    }
}

/// `Call` is a call of the function with a `this` and the values of an array, and gives the result, or false with
/// the exception pending: what the generated callbacks do with it.
fn calling(cx: &mut JSContext, global: HandleObject) {
    // A function that says what it was called with.
    with_object(
        cx,
        global,
        "(function (a, b) { return [this && this.tag, a, b, arguments.length].join('/'); })",
        |cx, function| {
            rooted!(&in(cx) let callable = ObjectValue(function.get()));
            with_object(cx, global, "({ tag: 'object' })", |cx, this| {
                rooted!(&in(cx) let this_value = ObjectValue(this.get()));
                rooted!(&in(cx) let mut argv = vec![]);
                argv.extend((0..2).map(|_| Int32Value(0)));
                argv.set_index(0, Int32Value(1));
                argv.set_index(1, Int32Value(2));
                rooted!(&in(cx) let mut rval = UndefinedValue());
                let ok = unsafe {
                    Call(
                        cx,
                        this_value.handle(),
                        callable.handle(),
                        &HandleValueArray {
                            length_: 2,
                            elements_: std::ops::Deref::deref(&argv).as_ptr(),
                        },
                        rval.handle_mut(),
                    )
                };
                assert!(ok);
                assert!(!unsafe { JS_IsExceptionPending(cx) });
                assert_eq!(string(cx, rval.handle()), "object/1/2/2");
                // One argument less: the function sees the length of the array, not more.
                rooted!(&in(cx) let mut second = UndefinedValue());
                let ok = unsafe {
                    Call(
                        cx,
                        HandleValue::undefined(),
                        callable.handle(),
                        &HandleValueArray {
                            length_: 1,
                            elements_: std::ops::Deref::deref(&argv).as_ptr(),
                        },
                        second.handle_mut(),
                    )
                };
                assert!(ok);
                assert_eq!(string(cx, second.handle()), "/1//1");
            });
        },
    );

    // No arguments at all.
    with_object(
        cx,
        global,
        "(function () { return arguments.length; })",
        |cx, function| {
            rooted!(&in(cx) let callable = ObjectValue(function.get()));
            rooted!(&in(cx) let mut rval = UndefinedValue());
            let ok = unsafe {
                Call(
                    cx,
                    HandleValue::undefined(),
                    callable.handle(),
                    &HandleValueArray {
                        length_: 0,
                        elements_: ptr::null(),
                    },
                    rval.handle_mut(),
                )
            };
            assert!(ok);
            assert_eq!(rval.get().to_int32(), 0);
        },
    );

    // A function that throws: false, and the exception is pending, and is the thrown value.
    with_object(
        cx,
        global,
        "(function () { throw new RangeError('thrown'); })",
        |cx, function| {
            rooted!(&in(cx) let callable = ObjectValue(function.get()));
            rooted!(&in(cx) let mut rval = UndefinedValue());
            let ok = unsafe {
                Call(
                    cx,
                    HandleValue::undefined(),
                    callable.handle(),
                    &HandleValueArray {
                        length_: 0,
                        elements_: ptr::null(),
                    },
                    rval.handle_mut(),
                )
            };
            assert!(!ok);
            assert!(unsafe { JS_IsExceptionPending(cx) });
            rooted!(&in(cx) let mut exception = UndefinedValue());
            assert!(unsafe { JS_GetPendingException(cx, exception.handle_mut()) });
            assert!(exception.get().is_object());
            // The error is a `RangeError` with the message that was thrown.
            rooted!(&in(cx) let error = exception.get().to_object());
            rooted!(&in(cx) let mut message = UndefinedValue());
            assert!(unsafe {
                js::rust::wrappers2::JS_GetProperty(
                    cx,
                    error.handle(),
                    c"message".as_ptr(),
                    message.handle_mut(),
                )
            });
            assert!(message.get().is_string());
            unsafe { JS_ClearPendingException(cx) };
            assert!(!unsafe { JS_IsExceptionPending(cx) });
        },
    );

    // A value that is not a function is a failure with an exception, not a crash.
    with_object(cx, global, "({})", |cx, object| {
        rooted!(&in(cx) let callable = ObjectValue(object.get()));
        rooted!(&in(cx) let mut rval = UndefinedValue());
        let ok = unsafe {
            Call(
                cx,
                HandleValue::undefined(),
                callable.handle(),
                &HandleValueArray {
                    length_: 0,
                    elements_: ptr::null(),
                },
                rval.handle_mut(),
            )
        };
        assert!(!ok);
        assert!(unsafe { JS_IsExceptionPending(cx) });
        unsafe { JS_ClearPendingException(cx) };
    });
}

fn current_global(cx: &mut JSContext) -> *mut JSObject {
    CurrentRealm::assert(cx).global().get()
}

/// `EnterRealm` makes the realm of a global the current one, and `LeaveRealm` goes back to the one that was current;
/// `JS_WrapObject` gives the object back, as it is, where no wrapper is needed.
fn realms(cx: &mut JSContext, global: HandleObject) {
    let options = RealmOptions::default();
    // SAFETY: the global is rooted at once.
    rooted!(&in(cx) let second = unsafe {
        JS_NewGlobalObject(
            cx,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        )
    });
    assert!(!second.get().is_null());
    assert_eq!(current_global(cx), global.get());

    // SAFETY: a live object; the realm that is left is given back below.
    let old = unsafe { EnterRealm(cx, second.get()) };
    assert_eq!(current_global(cx), second.get());
    // Entered a second time and left again, in the order of a stack.
    let inner = unsafe { EnterRealm(cx, global.get()) };
    assert_eq!(current_global(cx), global.get());
    unsafe { LeaveRealm(cx, inner) };
    assert_eq!(current_global(cx), second.get());
    unsafe { LeaveRealm(cx, old) };
    assert_eq!(current_global(cx), global.get());

    // An object is the same object once it is wrapped for the current realm.
    with_object(cx, global, "({})", |cx, object| {
        rooted!(&in(cx) let mut wrapped = object.get());
        // SAFETY: a rooted object.
        assert!(unsafe { JS_WrapObject(cx, wrapped.handle_mut()) });
        assert_eq!(wrapped.get(), object.get());
    });
    // Null stays null.
    rooted!(&in(cx) let mut nothing = ptr::null_mut::<JSObject>());
    assert!(unsafe { JS_WrapObject(cx, nothing.handle_mut()) });
    assert!(nothing.get().is_null());
}

fn names(cx: &mut JSContext) {
    let current = current_global(cx);
    rooted!(&in(cx) let global = current);
    callable(cx, global.handle());
    calling(cx, global.handle());
    realms(cx, global.handle());
    // Hiding the scripted caller and showing it again are calls that nothing is asked after.
    // SAFETY: a live context.
    unsafe {
        HideScriptedCaller(cx.raw_cx());
        UnhideScriptedCaller(cx.raw_cx());
    }
}

#[test]
fn callbacks_by_the_names_of_mozjs() {
    preck_js_check::run(names);
}
