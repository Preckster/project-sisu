// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that promises and the native functions of `script` use (issue 8 of
//! `docs/design/boa-swap/milestone-4.md`: `dom/promise/promise.rs` and `dom/bindings/function.rs`), on both
//! engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `JS_GetFunctionObject`, `GetFunctionNativeReserved`, `SetFunctionNativeReserved`, `GetPromiseUserInputEventHandlingState` | `mozjs::jsapi` |
//! | `JS_NewFunction`, `NewFunctionWithReserved`, `IsPromiseObject`, `AddPromiseReactions`, `GetPromiseIsHandled`, `SetAnyPromiseIsHandled`, `SetPromiseUserInputEventHandlingState` | `mozjs::rust::wrappers2` |
//!
//! A native function is written twice, as `promise.rs` and `function.rs` write theirs: SpiderMonkey's is
//! `unsafe extern "C" fn(cx, argc, vp)` and builds its `CallArgs` with `from_vp`; Boa's is `fn(&mut JSContext,
//! CallArgs)` (the module documentation of `preck/js/src/boa/script/promises.rs` says why). The body is the same.
//!
//! What the test does, step for step as `script` does it: a function that is called from script, with its
//! arguments, `this`'s callee and a result; one that throws; reserved slots that a function reads on its own,
//! and that keep an object alive that nothing else does (under `gc-stress` the collector runs at every
//! allocation); `IsPromiseObject`; reactions that are added to a promise, which makes it handled; and, on Boa,
//! where `js::jobs` runs the jobs (SpiderMonkey has no job queue in this test, and a job queued without one
//! crashes it), the reactions that run when the promise is settled, with the value and the reason.

// The macros below have their own `unsafe` blocks, and the test calls them inside a larger one.
#![allow(unused_unsafe)]
// What only Boa runs here (the reactions of a promise, which need a job queue) leaves names unused on SpiderMonkey.
#![cfg_attr(feature = "spidermonkey", allow(dead_code, unused_imports))]

use std::ffi::CString;
use std::ptr;

use js::context::JSContext;
use js::jsapi::{
    CallArgs, ExceptionStackBehavior, GetFunctionNativeReserved, JS_GetFunctionObject, JSObject,
    PromiseState, PromiseUserInputEventHandlingState, SetFunctionNativeReserved,
};
use js::jsval::{Int32Value, JSVal, ObjectValue, UndefinedValue};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{
    AddPromiseReactions, GetPromiseIsHandled, GetPromiseState, IsPromiseObject,
    JS_ClearPendingException, JS_IsExceptionPending, JS_NewFunction, JS_SetPendingException,
    JS_SetProperty, NewFunctionWithReserved, NewPromiseObject, SetAnyPromiseIsHandled,
    SetPromiseUserInputEventHandlingState,
};
// Settled only on Boa (see the end of `names`).
#[cfg(feature = "boa")]
use js::rust::wrappers2::{RejectPromise, ResolvePromise};
use js::rust::{CompileOptionsWrapper, HandleObject, HandleValue, evaluate_script};

/// Defines a native function for both engines: `native!(name, |cx, args| body)`. The body is given the
/// `&mut JSContext` and the `CallArgs`, and returns whether the call succeeded.
macro_rules! native {
    ($name:ident, |$cx:ident, $args:ident| $body:block) => {
        #[cfg(feature = "spidermonkey")]
        unsafe extern "C" fn $name(
            raw_cx: *mut js::jsapi::JSContext,
            argc: u32,
            vp: *mut JSVal,
        ) -> bool {
            // SAFETY: the engine calls a native function with its own context.
            let mut context = unsafe { JSContext::from_ptr(ptr::NonNull::new(raw_cx).unwrap()) };
            #[allow(unused_variables)]
            let $cx = &mut context;
            // SAFETY: the engine gives the values of this call.
            let $args = unsafe { CallArgs::from_vp(vp, argc) };
            $body
        }

        #[cfg(feature = "boa")]
        fn $name($cx: &mut JSContext, $args: CallArgs) -> bool {
            $body
        }
    };
}

// `addOne(n)`: `n + 1`.
native!(add_one, |_cx, args| {
    args.rval()
        .set(Int32Value(first_argument(&args).to_int32() + 1));
    true
});

// `returnCallee()`: the function itself.
native!(return_callee, |_cx, args| {
    args.rval().set(ObjectValue(args.callee()));
    true
});

// `throwNine()`: throws 9.
native!(throw_nine, |cx, args| {
    let _ = args;
    rooted!(&in(cx) let nine = Int32Value(9));
    // SAFETY: a live context and a rooted value.
    unsafe { JS_SetPendingException(cx, nine.handle(), ExceptionStackBehavior::Capture) };
    false
});

// `readReserved0()`, `readReserved1()`: what the function's own reserved slots hold.
native!(read_reserved_0, |_cx, args| {
    // SAFETY: the callee is a function that `NewFunctionWithReserved` made.
    args.rval()
        .set(unsafe { *GetFunctionNativeReserved(args.callee(), 0) });
    true
});
native!(read_reserved_1, |_cx, args| {
    // SAFETY: as above.
    args.rval()
        .set(unsafe { *GetFunctionNativeReserved(args.callee(), 1) });
    true
});

// A reaction: keeps what it was called with in its slot 0, and counts its calls in slot 1.
native!(keep_argument, |_cx, args| {
    // SAFETY: the callee is a function that `NewFunctionWithReserved` made, and the values are live.
    unsafe {
        let calls = *GetFunctionNativeReserved(args.callee(), 1);
        let calls = if calls.is_int32() {
            calls.to_int32()
        } else {
            0
        };
        SetFunctionNativeReserved(args.callee(), 0, &first_argument(&args));
        SetFunctionNativeReserved(args.callee(), 1, &Int32Value(calls + 1));
    }
    args.rval().set(UndefinedValue());
    true
});

/// The first argument of the call.
fn first_argument(args: &CallArgs) -> JSVal {
    // The handle of a call is the raw one on SpiderMonkey and `js::rust`'s on Boa, which `from_raw` makes of
    // either (and which is safe on Boa).
    #[allow(unused_unsafe)]
    // SAFETY: the handle holds a value of the call.
    unsafe { HandleValue::from_raw(args.get(0)) }.get()
}

/// A native function that `JS_NewFunction` made, as a rooted object.
macro_rules! function {
    ($cx:expr, $native:ident, $nargs:expr, $name:expr) => {{
        let name = CString::new($name).unwrap();
        // SAFETY: a live context; the result is rooted by the caller before anything allocates.
        unsafe {
            JS_GetFunctionObject(JS_NewFunction($cx, Some($native), $nargs, 0, name.as_ptr()))
        }
    }};
}

/// A native function with two reserved slots, as a rooted object.
macro_rules! function_with_reserved {
    ($cx:expr, $native:ident, $nargs:expr, $name:expr) => {{
        let name = CString::new($name).unwrap();
        // SAFETY: as above.
        unsafe {
            JS_GetFunctionObject(NewFunctionWithReserved(
                $cx,
                Some($native),
                $nargs,
                0,
                name.as_ptr(),
            ))
        }
    }};
}

/// Defines the property `name` of the global with `object`.
fn define(cx: &mut JSContext, global: HandleObject, name: &str, object: *mut JSObject) {
    rooted!(&in(cx) let value = ObjectValue(object));
    let name = CString::new(name).unwrap();
    // SAFETY: a live context, a rooted global and a rooted value.
    assert!(unsafe { JS_SetProperty(cx, global, name.as_ptr(), value.handle()) });
}

/// Evaluates `code` in `global` and gives the value that it makes, rooted by the caller of `read`.
fn evaluate<R>(
    cx: &mut JSContext,
    global: HandleObject,
    code: &str,
    read: impl FnOnce(&mut JSContext, JSVal) -> R,
) -> R {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("function_names").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code} throws"
    );
    read(cx, value.get())
}

/// Evaluates `code`, which must make `true`.
fn check(cx: &mut JSContext, global: HandleObject, code: &str) {
    let result = evaluate(cx, global, code, |_, value| value);
    assert!(
        result.is_boolean() && result.to_boolean(),
        "{code} is not true"
    );
}

/// Allocates, and lets the collector run, with script (under `gc-stress` it runs at every allocation anyway).
fn churn(cx: &mut JSContext, global: HandleObject) {
    check(
        cx,
        global,
        "(() => { let all = []; for (let i = 0; i < 2000; i++) all.push({ i, text: 'x' + i }); return all.length === 2000; })()",
    );
}

fn state(promise: HandleObject) -> PromiseState {
    // SAFETY: the handle holds a live promise.
    unsafe { GetPromiseState(promise) }
}

fn names(cx: &mut JSContext) {
    let current_global = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current_global);

    // A native function is called from script with its arguments; it has the `name` and the `length` that it
    // was given, and is its own callee.
    rooted!(&in(cx) let add_one_function = function!(cx, add_one, 1, "addOne"));
    assert!(!add_one_function.get().is_null());
    define(cx, global.handle(), "addOne", add_one_function.get());
    check(cx, global.handle(), "addOne(41) === 42");
    check(
        cx,
        global.handle(),
        "addOne.name === 'addOne' && addOne.length === 1",
    );
    check(cx, global.handle(), "typeof addOne === 'function'");

    rooted!(&in(cx) let callee_function = function!(cx, return_callee, 0, "returnCallee"));
    define(cx, global.handle(), "returnCallee", callee_function.get());
    check(cx, global.handle(), "returnCallee() === returnCallee");
    check(
        cx,
        global.handle(),
        "returnCallee.call({}) === returnCallee",
    );

    // One that returns false with an exception pending throws it, and the script goes on.
    rooted!(&in(cx) let throwing_function = function!(cx, throw_nine, 0, "throwNine"));
    define(cx, global.handle(), "throwNine", throwing_function.get());
    check(
        cx,
        global.handle(),
        "(() => { try { throwNine(); return false; } catch (e) { return e === 9; } })()",
    );

    // Reserved slots are `undefined` at first, hold what is put in them, and keep an object alive that nothing
    // else does.
    rooted!(&in(cx) let slot_0 = function_with_reserved!(cx, read_reserved_0, 0, "readReserved0"));
    rooted!(&in(cx) let slot_1 = function_with_reserved!(cx, read_reserved_1, 0, "readReserved1"));
    define(cx, global.handle(), "readReserved0", slot_0.get());
    define(cx, global.handle(), "readReserved1", slot_1.get());
    check(
        cx,
        global.handle(),
        "readReserved0() === undefined && readReserved1() === undefined",
    );
    // SAFETY: both are functions that `NewFunctionWithReserved` made, and the values are live.
    unsafe {
        SetFunctionNativeReserved(slot_0.get(), 0, &Int32Value(7));
        assert_eq!((*GetFunctionNativeReserved(slot_0.get(), 0)).to_int32(), 7);
        assert!((*GetFunctionNativeReserved(slot_0.get(), 1)).is_undefined());
    }
    check(cx, global.handle(), "readReserved0() === 7");
    evaluate(
        cx,
        global.handle(),
        "({ answer: 42, list: [1, 2, 3] })",
        |cx, value| {
            rooted!(&in(cx) let kept = value);
            // SAFETY: as above; the object is rooted until the end of this closure.
            unsafe { SetFunctionNativeReserved(slot_1.get(), 1, &kept.get()) };
        },
    );
    churn(cx, global.handle());
    check(
        cx,
        global.handle(),
        "readReserved1().answer === 42 && readReserved1().list.length === 3",
    );

    // `IsPromiseObject`: a promise is one, an ordinary object and a function are not (null is not either on Boa;
    // SpiderMonkey does not take it).
    // SAFETY: a live context, and rooted values, throughout.
    unsafe {
        rooted!(&in(cx) let no_executor = ptr::null_mut::<JSObject>());
        rooted!(&in(cx) let promise = NewPromiseObject(cx, no_executor.handle()));
        assert!(IsPromiseObject(promise.handle()));
        rooted!(&in(cx) let plain = evaluate(cx, global.handle(), "({})", |_, value| value.to_object()));
        assert!(!IsPromiseObject(plain.handle()));
        assert!(!IsPromiseObject(add_one_function.handle()));
        define(cx, global.handle(), "pending", promise.get());
        check(cx, global.handle(), "pending instanceof Promise");

        // A promise has no handler until it is marked handled, or reactions are added to it (below, on Boa).
        assert!(!GetPromiseIsHandled(promise.handle()));
        // `AddPromiseReactions` has the signature of `mozjs`'s. SpiderMonkey does not add reactions in this test:
        // it asks the embedder's job queue for the incumbent global, and this test has no job queue.
        let _: unsafe fn(&mut JSContext, HandleObject, HandleObject, HandleObject) -> bool =
            AddPromiseReactions;

        // Marking a promise handled; its state of user input is what was set.
        rooted!(&in(cx) let other = NewPromiseObject(cx, no_executor.handle()));
        assert!(!GetPromiseIsHandled(other.handle()));
        assert!(SetAnyPromiseIsHandled(cx, other.handle()));
        assert!(GetPromiseIsHandled(other.handle()));
        assert_eq!(
            js::jsapi::GetPromiseUserInputEventHandlingState(other.get()),
            PromiseUserInputEventHandlingState::DontCare
        );
        assert!(SetPromiseUserInputEventHandlingState(
            other.handle(),
            PromiseUserInputEventHandlingState::HadUserInteractionAtCreation
        ));
        assert_eq!(
            js::jsapi::GetPromiseUserInputEventHandlingState(other.get()),
            PromiseUserInputEventHandlingState::HadUserInteractionAtCreation
        );
        // It stays handled.
        assert!(GetPromiseIsHandled(other.handle()));

        // When the promise is settled, the reactions run as jobs with its value, or its reason. SpiderMonkey has
        // no job queue in this test, and a job queued without one crashes it: only Boa adds and runs them here.
        #[cfg(feature = "boa")]
        {
            rooted!(&in(cx) let on_value = function_with_reserved!(cx, keep_argument, 1, "onValue"));
            rooted!(&in(cx) let on_reason = function_with_reserved!(cx, keep_argument, 1, "onReason"));
            assert!(AddPromiseReactions(
                cx,
                promise.handle(),
                on_value.handle(),
                on_reason.handle()
            ));
            assert!(GetPromiseIsHandled(promise.handle()));
            assert_eq!(state(promise.handle()), PromiseState::Pending);

            // Not a promise: refused, with an exception pending.
            assert!(!AddPromiseReactions(
                cx,
                plain.handle(),
                on_value.handle(),
                on_reason.handle()
            ));
            assert!(JS_IsExceptionPending(cx));
            JS_ClearPendingException(cx);
            rooted!(&in(cx) let five = Int32Value(5));
            assert!(ResolvePromise(cx, promise.handle(), five.handle()));
            assert_eq!(state(promise.handle()), PromiseState::Fulfilled);
            rooted!(&in(cx) let rejected = NewPromiseObject(cx, no_executor.handle()));
            rooted!(&in(cx) let on_rejected_value = function_with_reserved!(cx, keep_argument, 1, "onValue"));
            rooted!(&in(cx) let on_rejected_reason = function_with_reserved!(cx, keep_argument, 1, "onReason"));
            assert!(AddPromiseReactions(
                cx,
                rejected.handle(),
                on_rejected_value.handle(),
                on_rejected_reason.handle()
            ));
            rooted!(&in(cx) let reason = Int32Value(6));
            assert!(RejectPromise(cx, rejected.handle(), reason.handle()));
            assert_eq!(state(rejected.handle()), PromiseState::Rejected);
            assert!(js::jobs::run_jobs(cx));
            assert_eq!(
                (*GetFunctionNativeReserved(on_value.get(), 0)).to_int32(),
                5
            );
            assert_eq!(
                (*GetFunctionNativeReserved(on_value.get(), 1)).to_int32(),
                1
            );
            assert!((*GetFunctionNativeReserved(on_reason.get(), 0)).is_undefined());
            assert_eq!(
                (*GetFunctionNativeReserved(on_rejected_reason.get(), 0)).to_int32(),
                6
            );
            assert_eq!(
                (*GetFunctionNativeReserved(on_rejected_reason.get(), 1)).to_int32(),
                1
            );
            assert!((*GetFunctionNativeReserved(on_rejected_value.get(), 0)).is_undefined());
            // The reactions of a promise that is rejected with a handler are not unhandled rejections.
            assert!(js::jobs::take_rejections(cx).is_empty());
        }

        assert!(!JS_IsExceptionPending(cx));
    }
}

#[test]
fn promises_and_native_functions_by_the_names_of_mozjs() {
    preck_js_check::run(names);
}
