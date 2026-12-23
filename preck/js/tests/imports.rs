// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `import()` on Boa before modules are ported (issue #631, decision D6 of
//! `docs/design/boa-swap/milestone-5.md`): it rejects, it ends no process, and it reads no file.
//!
//! Every test runs on a thread of its own with a runtime, so with the feature `gc-stress` every allocation
//! collects as well. Boa only.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::ptr;

use js::context::JSContext;
use js::dom::testing;
use js::jobs::{refuse_modules_with, run_jobs};
use js::jsapi::OnNewGlobalHookOption;
use js::jsval::UndefinedValue;
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::JS_NewGlobalObject;
use js::rust::{
    JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS, compile_script, execute_script,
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

const IMPORT: &str = "
    globalThis.outcome = 'none';
    import('tests/a_module.js').then(
        module => { outcome = 'read: ' + module.read; },
        error => { outcome = error; });
";

#[test]
fn an_import_rejects_and_reads_no_file() {
    // The file is there, below the directory that Boa's own loader would read from.
    assert!(std::path::Path::new("tests/a_module.js").is_file());
    in_a_realm(|cx| {
        run(cx, IMPORT);
        assert!(is_true(cx, "outcome === 'none'"));
        assert!(run_jobs(cx));
        assert!(is_true(
            cx,
            "outcome instanceof TypeError && outcome.message === 'modules are not supported'"
        ));
    });
}

#[test]
fn an_import_rejects_with_what_the_host_throws() {
    in_a_realm(|cx| {
        refuse_modules_with(cx, |cx| {
            js::error::throw_range_error(cx, c"the host's own");
        });
        run(cx, IMPORT);
        assert!(run_jobs(cx));
        assert!(is_true(
            cx,
            "outcome instanceof RangeError && outcome.message === `the host's own`"
        ));
        // The jobs after it run, and a second import is refused too.
        run(cx, "globalThis.after = 0;");
        run(cx, IMPORT);
        run(cx, "Promise.resolve().then(() => { after = 1; });");
        assert!(run_jobs(cx));
        assert!(is_true(cx, "after === 1 && outcome instanceof RangeError"));
    });
}
