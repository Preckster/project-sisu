// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `FinalizationRegistry` over `js::jobs` (issue #705): what the host is told after a collection, and what it runs.
//! What `script` does with it, in the event loop of a page, is tested in `tests/unit/script/glue.rs`. The second part
//! is `GetPropertyKeys` of long arrays, which `console.log` calls.
//!
//! Every test runs on a thread of its own with a runtime, so with the feature `gc-stress` every allocation
//! collects as well. Boa only.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::ptr;

use js::context::JSContext;
use js::dom::testing;
use js::jobs::{cleanup_callback, pending_jobs, run_cleanup, run_jobs, take_ready_cleanups};
use js::jsapi::{JSITER_OWNONLY, JSITER_SYMBOLS, OnNewGlobalHookOption};
use js::jsval::UndefinedValue;
use js::realm::{AutoRealm, CurrentRealm};
use js::rooted;
use js::rust::wrappers2::{GetPropertyKeys, JS_NewGlobalObject};
use js::rust::{
    IdVector, JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS, compile_script, execute_script,
    heap, microtasks,
};

/// Runs `test` in the realm of a new global.
fn in_a_realm(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        {
            let cx = runtime.cx();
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
            let mut realm = AutoRealm::new_from_handle(cx, global.handle());
            test(&mut realm);
        }
        drop(runtime);
    });
}

/// A handle to the engine, which starts once in a process and stays for the rest of it.
fn engine_handle() -> js::rust::JSEngineHandle {
    static HANDLE: std::sync::OnceLock<std::sync::Mutex<js::rust::JSEngineHandle>> =
        std::sync::OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let engine = JSEngine::init().expect("the engine starts once in a process");
            let handle = engine.handle();
            std::mem::forget(engine);
            std::sync::Mutex::new(handle)
        })
        .lock()
        .expect("the handle is not poisoned")
        .clone()
}

fn run(cx: &mut JSContext, code: &str) {
    let script = compile_script(cx, code, "a.js", 1);
    execute_script(cx, &script, None).expect("the script runs");
}

/// Whether `code` gives `true`.
fn is_true(cx: &mut JSContext, code: &str) -> bool {
    let script = compile_script(cx, code, "a.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rval.get().is_boolean() && rval.get().to_boolean()
}

/// What only the last script held is let go, as at the end of a checkpoint, and collected.
fn collect(cx: &mut JSContext) {
    microtasks::clear_kept_objects(cx);
    run(cx, "undefined");
    testing::collect();
}

#[test]
fn a_registry_is_ready_after_a_collection_and_is_given_once() {
    in_a_realm(|cx| {
        run(
            cx,
            "globalThis.log = []; globalThis.kept = {};
             globalThis.registry = new FinalizationRegistry(held => log.push(held));
             registry.register(kept, 'kept');",
        );
        collect(cx);
        assert!(take_ready_cleanups(cx).is_empty());
        run(cx, "registry.register({}, 'gone');");
        collect(cx);

        // It is not in the queue of the microtasks.
        assert_eq!(pending_jobs(cx), 0);
        assert!(run_jobs(cx));
        assert!(is_true(cx, "log.length === 0"));

        let ready = take_ready_cleanups(cx);
        assert_eq!(ready.len(), 1);
        let (id, global) = &ready[0];
        let current = CurrentRealm::assert(cx).global().get();
        assert_eq!(global.get(), current);
        assert!(cleanup_callback(cx, *id).is_some());
        assert!(
            take_ready_cleanups(cx).is_empty(),
            "it is given once until it has run"
        );

        assert!(run_cleanup(cx, *id));
        assert!(is_true(cx, "log.join() === 'gone'"));
        // The number has been used, and the registry goes on under another.
        assert!(run_cleanup(cx, *id) && cleanup_callback(cx, *id).is_none());
        run(cx, "kept = null;");
        collect(cx);
        let ready = take_ready_cleanups(cx);
        assert_eq!(ready.len(), 1);
        assert!(run_cleanup(cx, ready[0].0));
        assert!(is_true(cx, "log.join() === 'gone,kept'"));
    });
}

#[test]
fn a_callback_that_throws_leaves_its_exception_and_the_other_objects() {
    in_a_realm(|cx| {
        run(
            cx,
            "globalThis.calls = 0;
             globalThis.registry = new FinalizationRegistry(() => { calls++; throw new Error('no'); });
             registry.register({}, 1); registry.register({}, 2);",
        );
        collect(cx);
        for calls in 1..=2 {
            let ready = take_ready_cleanups(cx);
            assert_eq!(ready.len(), 1);
            assert!(!run_cleanup(cx, ready[0].0));
            rooted!(&in(cx) let mut exception = UndefinedValue());
            let info = js::rust::error_info_from_exception_stack(cx, exception.handle_mut());
            assert!(
                info.expect("an exception is pending")
                    .message
                    .contains("no")
            );
            assert!(is_true(cx, &format!("calls === {calls}")));
        }
    });
}

#[test]
fn a_registry_that_was_collected_is_not_given() {
    in_a_realm(|cx| {
        run(
            cx,
            "globalThis.log = [];
             (() => { new FinalizationRegistry(held => log.push(held)).register({}, 'gone'); })();",
        );
        collect(cx);
        assert!(take_ready_cleanups(cx).is_empty());
        // One that is collected after it was given does nothing.
        run(
            cx,
            "globalThis.registry = new FinalizationRegistry(held => log.push(held)); registry.register({}, 'gone');",
        );
        collect(cx);
        let ready = take_ready_cleanups(cx);
        assert_eq!(ready.len(), 1);
        run(cx, "registry = null;");
        collect(cx);
        assert!(cleanup_callback(cx, ready[0].0).is_none());
        assert!(run_cleanup(cx, ready[0].0));
        assert!(is_true(cx, "log.length === 0"));
    });
}

/// The number of enumerable own keys that `GetPropertyKeys` gives for the object that `code` makes, and the bytes by
/// which the collector's heap grew.
fn keys(cx: &mut JSContext, code: &str) -> (usize, usize) {
    let script = compile_script(cx, code, "a.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rooted!(&in(cx) let object = rval.get().to_object());
    testing::collect();
    let before = heap::bytes_allocated();
    let mut ids = IdVector::new(cx);
    // SAFETY: the object is rooted, and the list outlives the call.
    assert!(unsafe {
        GetPropertyKeys(
            cx,
            object.handle(),
            JSITER_OWNONLY | JSITER_SYMBOLS,
            ids.handle_mut(),
        )
    });
    (ids.len(), heap::bytes_allocated().saturating_sub(before))
}

/// Asking for the keys of an array makes no object for each element: it did, and `console.log` of an array of ten
/// million elements took minutes in a debug build.
#[test]
fn the_keys_of_an_array_are_listed_without_an_object_for_each() {
    in_a_realm(|cx| {
        // The one object that is made is for `length`, whatever the number of elements.
        let (_, for_one_element) = keys(cx, "['x']");
        assert_eq!(
            keys(cx, "new Array(1000).fill('x')"),
            (1000, for_one_element)
        );
        assert_eq!(keys(cx, "new Uint8Array(1000)"), (1000, 0));
        // Holes are no keys, an element that is not enumerable is left out, and other keys are still listed.
        assert_eq!(keys(cx, "[1, , 3]").0, 2);
        assert_eq!(
            keys(
                cx,
                "const a = [1, 2, 3]; Object.defineProperty(a, 1, { enumerable: false }); a.b = 1; a"
            )
            .0,
            3
        );
        assert_eq!(keys(cx, "({ 0: 1, b: 2 })").0, 2);
    });
}
