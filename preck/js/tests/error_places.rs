// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where an error was made, what `console.trace()` is told of the calls, and the rejections of a script with muted
//! errors (issue #629).
//!
//! Every test runs on a thread of its own with a runtime, so with the feature `gc-stress` every allocation
//! collects as well. Boa only.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::RefCell;
use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};

use js::context::JSContext;
use js::dom::testing;
use js::jsapi::{JS_GetFunctionObject, OnNewGlobalHookOption};
use js::jsval::UndefinedValue;
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{JS_DefineProperty, JS_NewFunction, JS_NewGlobalObject};
use js::rust::{
    JSEngine, JSEngineHandle, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS, StackEntry,
    capture_stack, compile_script, describe_scripted_caller, error_info_from_error_object,
    execute_script, mute_rejections_of, rejections,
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

/// What `probe()` saw: the calls, and the scripted caller.
type Seen = (Vec<StackEntry>, String, u32);

thread_local! {
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
}

fn probe(cx: &mut JSContext, _args: js::jsapi::CallArgs) -> bool {
    let caller = describe_scripted_caller(cx).unwrap_or_default();
    let seen = (capture_stack(cx, 3), caller.filename, caller.line);
    SEEN.with_borrow_mut(|slot| *slot = Some(seen));
    true
}

/// Runs `test` in the realm of a new global that has the function `probe`.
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
            // SAFETY: the name is a C string, and the function is rooted at once.
            rooted!(&in(realm) let function = unsafe {
                JS_GetFunctionObject(JS_NewFunction(&mut realm, Some(probe), 0, 0, c"probe".as_ptr()))
            });
            rooted!(&in(realm) let mut value = UndefinedValue());
            value.set(js::jsval::ObjectValue(function.get()));
            // SAFETY: the handles hold live values.
            assert!(unsafe {
                JS_DefineProperty(
                    &mut realm,
                    global.handle(),
                    c"probe".as_ptr(),
                    value.handle(),
                    0,
                )
            });
            test(&mut realm);
        }
        drop(runtime);
    });
}

fn run(cx: &mut JSContext, code: &str, filename: &str) {
    let script = compile_script(cx, code, filename, 1);
    execute_script(cx, &script, None).expect("the script runs");
}

/// The file, the line and the column of the error object that `code` gives.
fn place_of_made(cx: &mut JSContext, code: &str) -> (String, u32, u32) {
    let script = compile_script(cx, code, "made.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rooted!(&in(cx) let object = rval.to_object());
    let info = error_info_from_error_object(cx, object.handle()).expect("an error object");
    (info.filename, info.line, info.col)
}

#[test]
fn an_error_object_tells_where_it_was_made() {
    in_a_realm(|cx| {
        let (file, line, column) = place_of_made(
            cx,
            "1;\n\nfunction f() {\n  return new TypeError('x');\n}\nf();",
        );
        assert_eq!((file.as_str(), line, column), ("made.js", 4, 10));
        // One that the engine made and script caught.
        let (file, line, _) = place_of_made(
            cx,
            "let caught;\ntry {\n  null.f;\n} catch (e) {\n  caught = e;\n}\ncaught;",
        );
        assert_eq!((file.as_str(), line), ("made.js", 3));
    });
}

#[test]
fn the_stack_of_calls_has_the_names_and_the_places() {
    in_a_realm(|cx| {
        run(
            cx,
            "function inner() {\n  probe();\n}\nfunction outer() {\n  inner();\n}\nfunction top() {\n  outer();\n}\ntop();",
            "trace.js",
        );
        let (calls, _, _) = SEEN.take().expect("probe was called");
        let calls: Vec<_> = calls
            .iter()
            .map(|call| {
                (
                    call.function_name.as_str(),
                    call.filename.as_str(),
                    call.line,
                )
            })
            .collect();
        // At most three were asked for.
        assert_eq!(
            calls,
            [
                ("inner", "trace.js", 2),
                ("outer", "trace.js", 5),
                ("top", "trace.js", 8)
            ]
        );
        run(cx, "probe();", "trace.js");
        let (calls, _, _) = SEEN.take().expect("probe was called");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function_name, "<anonymous>");
        assert!(calls[0].col > 0);
        // A script that was compiled without a file name (WebDriver, the embedder) is a call like any other.
        run(cx, "probe();", "");
        let (calls, _, _) = SEEN.take().expect("probe was called");
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].filename.as_str(), calls[0].line), ("", 1));
    });
}

#[test]
fn the_code_of_eval_is_no_file() {
    in_a_realm(|cx| {
        run(cx, "\neval('\\n\\n\\nprobe()');", "page.js");
        let (calls, file, line) = SEEN.take().expect("probe was called");
        assert_eq!((file.as_str(), line), ("page.js", 2));
        assert!(
            calls.iter().all(|call| call.filename == "page.js"),
            "{calls:?}"
        );
    });
}

#[test]
fn a_script_with_muted_errors_tells_no_rejection() {
    in_a_realm(|cx| {
        rejections::track(cx);
        mute_rejections_of(cx, "https://other.example/muted.js");
        run(cx, "Promise.reject(1);", "https://other.example/muted.js");
        assert_eq!(rejections::take(cx).len(), 0);
        // Also through `eval`, which has no file of its own.
        run(
            cx,
            "eval('Promise.reject(2)');",
            "https://other.example/muted.js",
        );
        assert_eq!(rejections::take(cx).len(), 0);
        run(cx, "Promise.reject(3);", "https://example.org/own.js");
        assert_eq!(rejections::take(cx).len(), 1);
    });
}

#[test]
fn the_page_hears_of_its_own_eval_beside_a_muted_script() {
    in_a_realm(|cx| {
        const MUTED: &str = "https://other.example/muted.js";
        const OWN: &str = "https://example.org/own.js";
        rejections::track(cx);
        mute_rejections_of(cx, MUTED);
        run(cx, "eval('globalThis.muted = () => 0');", MUTED);
        for code in [
            "eval('Promise.reject(1)');",
            r#"eval("eval('Promise.reject(2)')");"#,
            "new Function('Promise.reject(3)')();",
            r#"eval("new Function('Promise.reject(4)')")();"#,
        ] {
            run(cx, code, OWN);
            assert_eq!(rejections::take(cx).len(), 1, "{code}");
        }
        // The same through several levels of the muted script.
        for code in [
            r#"eval("eval('Promise.reject(5)')");"#,
            r#"eval("new Function('eval(\"Promise.reject(6)\")')")();"#,
        ] {
            run(cx, code, MUTED);
            assert_eq!(rejections::take(cx).len(), 0, "{code}");
        }
        // No script is running when this `eval` makes its code, so it may be the muted script's.
        run(
            cx,
            // The `0` is what `eval` gives: a promise there would pass its reason on to the one of `then`.
            "Promise.resolve('Promise.reject(7); 0').then(eval);",
            MUTED,
        );
        assert!(js::jobs::run_jobs(cx));
        assert_eq!(rejections::take(cx).len(), 0);
    });
}

#[test]
fn code_that_a_muted_script_made_from_a_string_is_muted() {
    in_a_realm(|cx| {
        const MUTED: &str = "https://other.example/muted.js";
        const OWN: &str = "https://example.org/own.js";
        rejections::track(cx);
        // Before any script with muted errors, the page's own `eval` is told of.
        run(cx, "eval('Promise.reject(0)');", OWN);
        assert_eq!(rejections::take(cx).len(), 1);
        mute_rejections_of(cx, MUTED);
        run(
            cx,
            "eval('globalThis.viaEval = function () { Promise.reject(1); }'); \
             globalThis.viaNew = new Function('Promise.reject(2)');",
            MUTED,
        );
        assert_eq!(rejections::take(cx).len(), 0);
        // Called by the page's own script, whose file must not decide.
        for call in ["viaEval();", "viaNew();"] {
            run(cx, call, OWN);
            assert_eq!(rejections::take(cx).len(), 0, "{call}");
        }
        // With no file on the stack at all: the function is the job.
        run(
            cx,
            "Promise.resolve().then(new Function('Promise.reject(3)'));",
            MUTED,
        );
        assert!(js::jobs::run_jobs(cx));
        assert_eq!(rejections::take(cx).len(), 0);
    });
}
