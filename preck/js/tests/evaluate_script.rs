// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::rust::evaluate_script` on Boa (issue 7 of `docs/design/boa-swap/milestone-3.md`, row 16 of
//! `docs/design/boa-swap/stand-in-slice-1.md`): the function that `script_bindings`' test harness runs script
//! with, written in SpiderMonkey's own names so that one harness runs under both engines. The first test is the
//! test of `mozjs`'s own `evaluate`, with the same text.
//!
//! Every test runs on a thread of its own with a runtime, through `js::dom::testing::on_a_thread_of_its_own`, so
//! with the feature `gc-stress` every allocation collects as well. Boa only.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::ffi::CString;
use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};

use js::context::JSContext;
use js::dom::testing;
use js::jsapi::OnNewGlobalHookOption;
use js::jsval::{JSVal, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{JS_ClearPendingException, JS_IsExceptionPending, JS_NewGlobalObject};
use js::rust::{
    CompileOptionsWrapper, HandleObject, JSEngine, JSEngineHandle, RealmOptions, Runtime,
    SIMPLE_GLOBAL_CLASS, evaluate_script,
};

/// A handle to the engine, which starts once in a process: a thread of its own owns it for as long as the
/// process lives, and every test thread takes a handle for its runtime.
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

fn with_runtime(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        test(runtime.cx());
        drop(runtime);
    });
}

/// Runs `code` in `global` and gives what it returned (a number or a boolean: the value is not rooted when
/// this returns), or `Err(())` if it threw.
fn run(cx: &mut JSContext, global: HandleObject, code: &str) -> Result<JSVal, ()> {
    rooted!(&in(cx) let mut rval = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("test").expect("no nul"), 1);
    evaluate_script(cx, global, code, rval.handle_mut(), options)?;
    Ok(rval.get())
}

#[test]
fn a_script_gives_the_value_of_its_last_statement() {
    with_runtime(|cx| {
        let options = RealmOptions::default();
        // SAFETY: the global is rooted at once.
        rooted!(&in(cx) let global = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        let value = run(cx, global.handle(), "1 + 1").expect("the script runs");
        assert_eq!(value.to_int32(), 2);
        let value = run(cx, global.handle(), "var a = 3; a * a === 9").expect("the script runs");
        assert!(value.to_boolean());
        let value = run(cx, global.handle(), "typeof globalThis").expect("the script runs");
        assert!(value.is_string());
    });
}

#[test]
fn a_script_runs_in_the_realm_of_the_global_that_it_is_given() {
    with_runtime(|cx| {
        let options = RealmOptions::default();
        // SAFETY: each global is rooted at once.
        rooted!(&in(cx) let first = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        // SAFETY: as above.
        rooted!(&in(cx) let second = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        run(cx, first.handle(), "var only_in_the_first = 7;").expect("the script runs");
        let seen_in_first = run(cx, first.handle(), "only_in_the_first === 7").expect("runs");
        let seen_in_second = run(
            cx,
            second.handle(),
            "typeof only_in_the_first === 'undefined'",
        )
        .expect("runs");
        assert!(seen_in_first.to_boolean());
        assert!(
            seen_in_second.to_boolean(),
            "the second global has the variable of the first"
        );
        // The realm that was current before is current again after: a script in the first still runs.
        let again = run(cx, first.handle(), "only_in_the_first + 1").expect("the script runs");
        assert_eq!(again.to_int32(), 8);
    });
}

#[test]
fn a_script_that_throws_leaves_the_error_pending_and_the_runtime_usable() {
    with_runtime(|cx| {
        let options = RealmOptions::default();
        // SAFETY: the global is rooted at once.
        rooted!(&in(cx) let global = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        assert!(run(cx, global.handle(), "throw new TypeError('no')").is_err());
        // SAFETY: nothing is used after the call that needs more than a live context.
        assert!(unsafe { JS_IsExceptionPending(cx) });
        // SAFETY: as above.
        unsafe { JS_ClearPendingException(cx) };
        assert!(!unsafe { JS_IsExceptionPending(cx) });
        // A syntax error is one too.
        assert!(run(cx, global.handle(), "let = = ;").is_err());
        // SAFETY: as above.
        unsafe { JS_ClearPendingException(cx) };
        let value = run(cx, global.handle(), "40 + 2").expect("the script runs after the errors");
        assert_eq!(value.to_int32(), 42);
    });
}
