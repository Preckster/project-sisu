// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::jobs::check_compiled_strings_with` (issue #630): what the host is asked when script compiles a string,
//! and what its answer does.

#![cfg(feature = "boa")]

use std::cell::{Cell, RefCell};
use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};

use js::context::JSContext;
use js::dom::testing;
use js::jobs::{StringsToCompile, check_compiled_strings_with};
use js::jsapi::{CompilationType, JSObject, OnNewGlobalHookOption};
use js::jsval::UndefinedValue;
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{JS_NewGlobalObject, JS_SetProperty};
use js::rust::{
    JSEngine, JSEngineHandle, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS, compile_script,
    execute_script,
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

thread_local! {
    /// One line for each question.
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ALLOWED: Cell<bool> = const { Cell::new(true) };
    /// The object that stands for the text `6 * 7`.
    static CODE: Cell<*mut JSObject> = const { Cell::new(ptr::null_mut()) };
}

fn allows(_cx: &mut JSContext, strings: &StringsToCompile) -> bool {
    let kind = match strings.compilation_type {
        CompilationType::DirectEval => "direct",
        CompilationType::IndirectEval => "indirect",
        CompilationType::Function => "function",
        CompilationType::Undefined => "undefined",
    };
    let objects: Vec<bool> = strings
        .parameter_objects
        .iter()
        .map(|object| !object.is_null())
        .collect();
    ASKED.with_borrow_mut(|asked| {
        asked.push(format!(
            "{kind} {:?} {objects:?} {:?} {:?} {}",
            strings.parameter_strings,
            strings.body_string,
            strings.code_string,
            !strings.body_object.is_null(),
        ));
    });
    ALLOWED.get()
}

/// Leaves an exception pending, as a default policy that throws does, and says yes.
fn allows_and_throws(cx: &mut JSContext, _strings: &StringsToCompile) -> bool {
    let script = compile_script(cx, "throw 1", "policy.js", 1);
    assert!(execute_script(cx, &script, None).is_err());
    true
}

fn code_of(_cx: &mut JSContext, object: *mut JSObject) -> Option<String> {
    (object == CODE.get()).then(|| "6 * 7".to_owned())
}

/// Runs `test` in the realm of a new global, with the two functions registered.
fn in_a_realm(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        {
            let cx = runtime.cx();
            check_compiled_strings_with(cx, allows, code_of);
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

/// Whether `code`, which must not throw, gives `true`.
fn holds(cx: &mut JSContext, code: &str) -> bool {
    let script = compile_script(cx, code, "test.js", 1);
    rooted!(&in(cx) let mut rval = UndefinedValue());
    execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
    rval.get().to_boolean()
}

fn asked() -> Vec<String> {
    ASKED.with_borrow_mut(std::mem::take)
}

#[test]
fn the_host_is_told_what_is_compiled() {
    in_a_realm(|cx| {
        assert!(holds(
            cx,
            "eval('1') === 1 && (0, eval)('2') === 2 && Function('a', {toString() { return 'return a' }})(3) === 3"
        ));
        assert_eq!(
            asked(),
            [
                r#"direct [] [] "1" "1" false"#,
                r#"indirect [] [] "2" "2" false"#,
                concat!(
                    r#"function ["a"] [false] "return a" "#,
                    r#""function anonymous(a\n) {\nreturn a\n}" true"#
                ),
            ]
        );
        // A parameter that is an object is passed on: the host looks whether it is a `TrustedScript`.
        assert!(holds(
            cx,
            "Function({toString() { return 'a' }}, 'return a')(4) === 4"
        ));
        let asked = asked();
        assert!(
            asked[0].starts_with(r#"function ["a"] [true] "return a" "#),
            "{asked:?}"
        );
    });
}

#[test]
fn a_refusal_is_an_eval_error_and_nothing_runs() {
    in_a_realm(|cx| {
        ALLOWED.set(false);
        assert!(holds(
            cx,
            "var ran = false, seen = [];
             for (const one of [() => eval('ran = true'), () => (0, eval)('ran = true'),
                                () => Function('ran = true')()]) {
                 try { one() } catch (error) { seen.push(error.name + ': ' + error.message) }
             }
             !ran && seen.join() === 'EvalError: call to eval() blocked by CSP,' +
                 'EvalError: call to eval() blocked by CSP,EvalError: call to Function() blocked by CSP'"
        ));
        assert_eq!(asked().len(), 3);
    });
}

#[test]
fn an_exception_that_the_host_leaves_refuses() {
    in_a_realm(|cx| {
        check_compiled_strings_with(cx, allows_and_throws, code_of);
        assert!(holds(
            cx,
            "var ran = false, name;
             try { eval('ran = true') } catch (error) { name = error.name }
             !ran && name === 'EvalError'"
        ));
    });
}

#[test]
fn eval_compiles_the_text_that_the_host_gives_for_an_object() {
    in_a_realm(|cx| {
        let script = compile_script(cx, "var code = {}; code", "test.js", 1);
        rooted!(&in(cx) let mut rval = UndefinedValue());
        execute_script(cx, &script, Some(rval.handle_mut())).expect("the script runs");
        CODE.set(rval.get().to_object());
        assert!(holds(
            cx,
            "var other = {}; eval(code) === 42 && (0, eval)(code) === 42 && eval(other) === other"
        ));
        assert_eq!(
            asked(),
            [
                r#"direct [] [] "6 * 7" "6 * 7" true"#,
                r#"indirect [] [] "6 * 7" "6 * 7" true"#,
            ]
        );
    });
}

/// Says yes, and records the realm that it is asked in, by that realm's variable `which`.
fn allows_and_notes_the_realm(cx: &mut JSContext, _strings: &StringsToCompile) -> bool {
    let script = compile_script(cx, "which", "policy.js", 1);
    rooted!(&in(cx) let mut which = UndefinedValue());
    execute_script(cx, &script, Some(which.handle_mut())).expect("the realm has a `which`");
    ASKED.with_borrow_mut(|asked| asked.push(which.get().to_int32().to_string()));
    true
}

#[test]
fn the_host_is_asked_in_the_realm_of_the_eval_or_the_constructor() {
    in_a_realm(|cx| {
        check_compiled_strings_with(cx, allows_and_notes_the_realm, code_of);
        let options = RealmOptions::default();
        // SAFETY: the global is rooted at once.
        rooted!(&in(cx) let other = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                ptr::null_mut(),
                OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        });
        rooted!(&in(cx) let mut other_this = UndefinedValue());
        {
            let mut realm = AutoRealm::new_from_handle(cx, other.handle());
            let script = compile_script(&mut realm, "var which = 2; globalThis", "test.js", 1);
            execute_script(&mut realm, &script, Some(other_this.handle_mut()))
                .expect("the script runs");
        }
        let script = compile_script(cx, "var which = 1; globalThis", "test.js", 1);
        rooted!(&in(cx) let mut this = UndefinedValue());
        execute_script(cx, &script, Some(this.handle_mut())).expect("the script runs");
        rooted!(&in(cx) let this = this.get().to_object());
        // SAFETY: a valid name, a live object and a live value.
        assert!(unsafe { JS_SetProperty(cx, this.handle(), c"B".as_ptr(), other_this.handle()) });
        assert!(holds(
            cx,
            "B.eval('1') === 1 && B.Function('return 1')() === 1 \
             && Reflect.construct(Function, ['return 1'], B.Function)() === 1"
        ));
        // The last one is this realm's constructor, with the other realm's only as `new.target`.
        assert_eq!(asked(), ["2", "2", "1"]);
    });
}
