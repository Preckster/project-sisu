// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::jsapi::CallArgs` on Boa (issue 9 of `docs/design/boa-swap/milestone-4.md`): the arguments of a native
//! function of Boa, as SpiderMonkey's `CallArgs` has them.
//!
//! A native function of Boa is given `this`, a slice and the context, where SpiderMonkey's is given `vp` and
//! `argc`, so the type is the same and the way to make one is not: `js::jsapi::NativeCall::new` copies the values
//! into slots that something roots, and `args()` is the `CallArgs` that points at them. The names that both
//! engines have (`get`, `rval`, `thisv`, `callee`, `is_constructing`, `new_target`, `argc_`) are used, from the
//! raw handles that `mozjs`'s version gives, in `preck-js-check` (`tests/values_names.rs`), which builds on both.
//! This file is what only Boa can do: make one from a call, and read the result back.
//!
//! Every test runs on a thread of its own with a runtime, through `js::dom::testing::on_a_thread_of_its_own`, so
//! with the feature `gc-stress` every allocation collects as well.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::sync::{Mutex, OnceLock, mpsc};

use boa_engine::{JsValue, js_string};
use js::context::JSContext;
use js::dom::testing;
use js::jsapi::{CallArgs, NativeCall};
use js::jsval::Int32Value;
use js::rooted;
use js::rust::wrappers2::JS_NewPlainObject;
use js::rust::{HandleValue, JSEngine, JSEngineHandle, MutableHandleValue, Runtime};

/// A handle to the engine, which starts once in a process: a thread of its own owns it for as long as the process
/// lives, and every test thread takes a handle for its runtime.
fn engine_handle() -> JSEngineHandle {
    static HANDLE: OnceLock<Mutex<JSEngineHandle>> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let engine = JSEngine::init().expect("the engine starts once in a process");
                sender.send(engine.handle()).expect("the test is waiting");
                loop {
                    std::thread::park();
                }
            });
            Mutex::new(receiver.recv().expect("the engine thread sends a handle"))
        })
        .lock()
        .expect("the handle is not poisoned")
        .clone()
}

/// Runs `test` on a thread of its own with a runtime, then ends the runtime and checks that the thread ends in
/// order.
#[track_caller]
fn with_runtime(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        test(runtime.cx());
        drop(runtime);
    });
}

/// What a native function that is given the arguments does with them: reads two, answers with their sum.
fn add(args: CallArgs) -> bool {
    let a = HandleValue::from_raw(args.get(0)).get();
    let b = HandleValue::from_raw(args.get(1)).get();
    // SAFETY: the handle is the call's, which is alive.
    let mut rval = unsafe { MutableHandleValue::from_raw(args.rval()) };
    rval.set(Int32Value(a.to_int32() + b.to_int32()));
    true
}

#[test]
fn the_arguments_of_a_call_are_read_and_the_result_is_written() {
    with_runtime(|cx| {
        // SAFETY: the object is rooted at once.
        rooted!(&in(cx) let callee = unsafe { JS_NewPlainObject(cx) });
        let callee_object =
            // SAFETY: the object is rooted and alive.
            unsafe { js::interop::pointer_to_object(std::ptr::NonNull::new(callee.get()).unwrap()) };
        let call = NativeCall::new(
            cx,
            &callee_object,
            &JsValue::undefined(),
            &[JsValue::from(20), JsValue::from(22)],
            None,
        )
        .expect("the values have values");
        // SAFETY: `call` is alive to the end of the test, and is not moved.
        let args = unsafe { call.args() };
        assert_eq!(args.argc_, 2);
        assert!(!args.is_constructing());
        assert!(add(args));
        assert_eq!(call.result().as_i32(), Some(42));
        // The argument that the call did not have is `undefined`, and the ones it had are as they were.
        assert!(HandleValue::from_raw(args.get(2)).get().is_undefined());
        assert_eq!(HandleValue::from_raw(args.get(1)).get().to_int32(), 22);
        assert_eq!(HandleValue::from_raw(args.index(0)).get().to_int32(), 20);
        // `this` is what the call was given, and the callee is the function.
        assert!(args.thisv().get().is_undefined());
        assert_eq!(args.callee(), callee.get());
    });
}

#[test]
fn a_call_that_writes_nothing_gives_undefined() {
    with_runtime(|cx| {
        // SAFETY: the object is rooted at once.
        rooted!(&in(cx) let callee = unsafe { JS_NewPlainObject(cx) });
        let callee_object =
            // SAFETY: the object is rooted and alive.
            unsafe { js::interop::pointer_to_object(std::ptr::NonNull::new(callee.get()).unwrap()) };
        let call = NativeCall::new(cx, &callee_object, &JsValue::null(), &[], None)
            .expect("the values have values");
        // SAFETY: as above.
        assert_eq!(unsafe { call.args() }.argc_, 0);
        assert!(call.result().is_undefined());
        // SAFETY: as above.
        assert!(unsafe { call.args() }.thisv().get().is_null());
    });
}

#[test]
fn a_construction_has_a_new_target() {
    with_runtime(|cx| {
        // SAFETY: the object is rooted at once.
        rooted!(&in(cx) let callee = unsafe { JS_NewPlainObject(cx) });
        let callee_object =
            // SAFETY: the object is rooted and alive.
            unsafe { js::interop::pointer_to_object(std::ptr::NonNull::new(callee.get()).unwrap()) };
        let new_target = JsValue::from(callee_object.clone());
        let call = NativeCall::new(
            cx,
            &callee_object,
            &new_target,
            &[JsValue::from(js_string!("x"))],
            Some(&new_target),
        )
        .expect("the values have values");
        // SAFETY: `call` is alive to the end of the test, and is not moved.
        let args = unsafe { call.args() };
        assert!(args.is_constructing());
        assert!(args.new_target().get().is_object());
        assert_eq!(args.new_target().get().to_object(), callee.get());
        // A string argument is a value of the call, read back as the string.
        assert!(HandleValue::from_raw(args.get(0)).get().is_string());
    });
}

#[test]
#[should_panic(expected = "the call is not a construction")]
fn new_target_of_a_call_that_is_not_a_construction_is_refused() {
    // The panic of the thread is the test's: `on_a_thread_of_its_own` resumes it.
    with_runtime(|cx| {
        // SAFETY: the object is rooted at once.
        rooted!(&in(cx) let callee = unsafe { JS_NewPlainObject(cx) });
        let callee_object =
            // SAFETY: the object is rooted and alive.
            unsafe { js::interop::pointer_to_object(std::ptr::NonNull::new(callee.get()).unwrap()) };
        let call = NativeCall::new(cx, &callee_object, &JsValue::undefined(), &[], None)
            .expect("the values have values");
        // SAFETY: as above.
        let _ = unsafe { call.args() }.new_target();
    });
}

#[test]
fn a_value_that_has_no_jsval_is_a_type_error_and_no_call() {
    with_runtime(|cx| {
        // SAFETY: the object is rooted at once.
        rooted!(&in(cx) let callee = unsafe { JS_NewPlainObject(cx) });
        let callee_object =
            // SAFETY: the object is rooted and alive.
            unsafe { js::interop::pointer_to_object(std::ptr::NonNull::new(callee.get()).unwrap()) };
        // A big integer, which the stand-in has no `JSVal` for.
        let big = JsValue::from(boa_engine::JsBigInt::from(7));
        let call = NativeCall::new(cx, &callee_object, &JsValue::undefined(), &[big], None);
        assert!(call.is_none());
        // SAFETY: a live context.
        assert!(unsafe { js::rust::wrappers2::JS_IsExceptionPending(cx) });
        // SAFETY: a live context.
        unsafe { js::rust::wrappers2::JS_ClearPendingException(cx) };
    });
}
