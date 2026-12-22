// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::rust::compile_event_handler` on Boa (issue #628): the function that an event handler content attribute
//! is compiled into, with the objects whose properties its body can name.

#![cfg(feature = "boa")]

use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};

use js::context::JSContext;
use js::dom::testing;
use js::jsapi::{JSObject, OnNewGlobalHookOption};
use js::jsval::{ObjectValue, UndefinedValue};
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{JS_NewGlobalObject, JS_SetProperty};
use js::rust::{
    ErrorInfo, HandleObject, JSEngine, JSEngineHandle, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS,
    compile_event_handler, compile_script, error_info_from_exception_stack, execute_script,
};

/// The engine is made once in a process, on a thread that keeps it for as long as the process lives.
fn engine_handle() -> JSEngineHandle {
    static ENGINE: OnceLock<Mutex<JSEngineHandle>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let engine = JSEngine::init().expect("the engine starts once");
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

/// Runs `test` in the realm of a new global.
fn in_a_realm(test: impl FnOnce(&mut JSContext, HandleObject) + Send + 'static) {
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
            test(&mut realm, global.handle());
        }
        drop(runtime);
    });
}

/// Runs `code`, which must not throw.
fn run(cx: &mut JSContext, code: &str) {
    let script = compile_script(cx, code, "test.js", 1);
    execute_script(cx, &script, None).expect("the script runs");
}

/// Whether `code` gives `true`.
fn holds(cx: &mut JSContext, code: &str) -> bool {
    let script = compile_script(cx, code, "test.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rval.get().to_boolean()
}

/// The object that the global `name` holds.
fn object(cx: &mut JSContext, name: &str) -> *mut JSObject {
    let script = compile_script(cx, name, "test.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rval.get().to_object()
}

/// Compiles `body` as the handler `onclick(event)` whose scopes are the globals named `scopes`, and makes it the
/// global `handler`.
fn compile(
    cx: &mut JSContext,
    global: HandleObject,
    scopes: &[&str],
    body: &str,
    line: u32,
) -> Result<(), Option<ErrorInfo>> {
    // The scopes are globals too, so they stay alive.
    let found = |cx: &mut JSContext, index: usize| {
        scopes
            .get(index)
            .map_or(ptr::null_mut(), |name| object(cx, name))
    };
    rooted!(&in(cx) let first = found(cx, 0));
    rooted!(&in(cx) let second = found(cx, 1));
    rooted!(&in(cx) let third = found(cx, 2));
    let handles = [first.handle(), second.handle(), third.handle()];
    rooted!(&in(cx) let mut function = ptr::null_mut::<JSObject>());
    // SAFETY: the objects are alive: each is in a slot, and only the slots of the given scopes are passed.
    unsafe {
        compile_event_handler(
            cx,
            "onclick",
            &["event"],
            body,
            &handles[..scopes.len()],
            "page.html",
            line,
            function.handle_mut(),
        )
    }?;
    rooted!(&in(cx) let value = ObjectValue(function.get()));
    // SAFETY: the name ends with a NUL, and the global is rooted by the caller.
    assert!(unsafe { JS_SetProperty(cx, global, c"handler".as_ptr(), value.handle()) });
    Ok(())
}

/// The report of the exception that is pending.
fn pending(cx: &mut JSContext) -> ErrorInfo {
    rooted!(&in(cx) let mut value = UndefinedValue());
    error_info_from_exception_stack(cx, value.handle_mut()).expect("an exception is pending")
}

#[test]
fn a_handler_names_the_properties_of_its_scopes_the_nearest_first() {
    in_a_realm(|cx, global| {
        run(
            cx,
            "var a = 'global', b = 'global', c = 'global', d = 'global';
             var doc = { a: 'doc', b: 'doc', c: 'doc', arguments: 'doc' };
             var form = { b: 'form', c: 'form' };
             var element = { c: 'element', own: 1 };",
        );
        compile(
            cx,
            global,
            &["doc", "form", "element"],
            "var seen = [a, b, c, d, (() => c)(), typeof arguments, arguments[0] === event];
             own = 2;
             return seen.join();",
            1,
        )
        .expect("the body compiles");
        assert!(holds(
            cx,
            "handler(7) === 'doc,form,element,global,element,object,true' && element.own === 2"
        ));
        // The name is for the function's own `name` only: in the body it is what the scopes and the global say.
        compile(cx, global, &["element"], "return typeof onclick;", 1).expect("the body compiles");
        assert!(holds(
            cx,
            "handler.name === 'onclick' && handler.length === 1"
        ));
        assert!(holds(cx, "handler() === 'undefined'"));
        run(cx, "element.onclick = 5");
        assert!(holds(cx, "handler() === 'number'"));
    });
}

#[test]
fn a_parameter_and_an_unscopable_name_are_not_taken_from_a_scope() {
    in_a_realm(|cx, global| {
        run(
            cx,
            "var hidden = 'global';
             var element = { event: 'element', hidden: 'element' };
             element[Symbol.unscopables] = { hidden: true };",
        );
        compile(cx, global, &["element"], "return event + ',' + hidden;", 1)
            .expect("the body compiles");
        assert!(holds(cx, "handler('argument') === 'argument,global'"));
    });
}

#[test]
fn a_handler_without_scopes_has_the_global_one() {
    in_a_realm(|cx, global| {
        run(cx, "var a = 'global';");
        compile(
            cx,
            global,
            &[],
            "\"use strict\"; return a + (this === undefined);",
            1,
        )
        .expect("the body compiles");
        assert!(holds(cx, "handler() === 'globaltrue'"));
        compile(
            cx,
            global,
            &[],
            "return 1 // the brace is on a line of its own",
            1,
        )
        .expect("the body compiles");
        assert!(holds(cx, "handler() === 1"));
    });
}

#[test]
fn a_body_that_closes_the_function_is_a_syntax_error_and_runs_nothing() {
    in_a_realm(|cx, global| {
        run(cx, "var runs = 0; var element = {};");
        for body in [
            "} }).onclick, runs = 1, ({ onclick: function () {",
            "} }); runs = 1; ({ x: function () {",
            "}",
            "runs = 1; }, b: function () {",
            "}), runs = 1, (function () {",
            "}); runs = 1; (function () {",
            "}) (runs = 1); (function () {",
            "}) + (runs = 1) + (function () {",
            "}), (function () { runs = 1;",
            // These leave both the function alone and the object that it is compiled in well formed.
            "} && (runs = 1) && function () {",
            "} ? (runs = 1) : function () {",
        ] {
            for scopes in [&[][..], &["element"][..]] {
                let error = compile(cx, global, scopes, body, 4).expect_err(body);
                assert!(error.is_some(), "no place for {body}");
                rooted!(&in(cx) let mut thrown = UndefinedValue());
                error_info_from_exception_stack(cx, thrown.handle_mut())
                    .expect("an exception is pending");
                // SAFETY: the name ends with a NUL, and the global is rooted by the caller.
                assert!(unsafe { JS_SetProperty(cx, global, c"thrown".as_ptr(), thrown.handle()) });
                assert!(holds(cx, "thrown instanceof SyntaxError"), "{body}");
            }
        }
        assert!(holds(cx, "runs === 0 && typeof handler === 'undefined'"));
    });
}

#[test]
fn errors_name_the_line_of_the_file() {
    in_a_realm(|cx, global| {
        for body in ["\nvar = 1;", "\nvar x;\nlet y = ;"] {
            let error = compile(cx, global, &[], body, 10)
                .expect_err(body)
                .expect("a parse error has a place");
            let line = 9 + u32::try_from(body.lines().count()).unwrap();
            assert_eq!(
                (error.filename.as_str(), error.line),
                ("page.html", line),
                "{body}"
            );
            let _ = pending(cx);
        }
        // An early error for which Boa gives no place: the body's first line.
        let error = compile(cx, global, &[], "\nlet event = 1;", 10)
            .expect_err("a parameter is redeclared")
            .expect("a parse error has a place");
        assert_eq!(error.line, 10);
        let _ = pending(cx);
        // A runtime error, on the body's first line and on its second.
        for (body, line) in [("null.x;", 10), ("\nnull.x;", 11)] {
            run(cx, "var element = {};");
            compile(cx, global, &["element"], body, 10).expect("the body compiles");
            let script = compile_script(cx, "handler()", "caller.js", 1);
            assert!(execute_script(cx, &script, None).is_err());
            let report = pending(cx);
            assert_eq!(
                (report.filename.as_str(), report.line),
                ("page.html", line),
                "{body}"
            );
        }
    });
}
