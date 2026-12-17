// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `JSContext` for a native function of Boa (issue 3 of `docs/design/boa-swap/milestone-3.md`;
//! decision record 0006).
//!
//! - **Re-entrancy.** Script calls a native function that makes its `JSContext` with
//!   `js::context::in_native_function`, roots an object, collects, runs script that calls the
//!   same native function again, collects again, and reads its object back. A collection runs
//!   inside every level, and an object of a class that counts its finalizations shows that it
//!   frees what is not rooted while it keeps what is.
//! - **One `&mut JSContext` at a time.** Inside a native function, a second `JSContext` for the
//!   context is refused, with an assertion that names the cause: one made with
//!   `JSContext::from_ptr(Runtime::get())`, and one made before the native function ran and used
//!   while it runs.
//! - **A realm entered inside a native function.** Generated glue enters the realm of its object
//!   with `AutoRealm::new(cx, …)` on the native function's `JSContext`; the realm's `JSContext`
//!   is a reborrow that is allowed while the native function runs, for allocation, collection,
//!   script that calls the native function again, and `CurrentRealm::assert`.
//! - **A panic in a native function.** The count of running native functions is put back while
//!   the panic unwinds, so the runtime's `JSContext` can be used once it has been caught.
//! - **Exceptions.** An exception left pending through the native function's `JSContext` is
//!   thrown to script when the function returns; an error that script throws through a call made
//!   with that `JSContext` is pending on it afterwards, and is thrown on in turn; one that was
//!   pending before the native function ran is still pending after it.
//! - **`Runtime::get()`.** `None` without a runtime, the runtime's context while there is one.
//!
//! Every test runs on a thread of its own with a runtime, through
//! `js::dom::testing::on_a_thread_of_its_own`, so with the feature `gc-stress` every allocation
//! collects as well. Boa only: the native functions are Boa's.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::cell::Cell;
use std::ffi::CStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};

use boa_engine::object::JsObject;
use boa_engine::{Context, JsArgs, JsResult, JsString, JsValue, NativeFunction, Source, js_string};
use js::context::{JSContext, in_native_function, native_functions_running};
use js::dom::testing;
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::{GCContext, GCReason, JSCLASS_FOREGROUND_FINALIZE, JSClass, JSClassOps, JSObject};
use js::jsval::{Int32Value, UndefinedValue};
use js::realm::{AutoRealm, CurrentRealm};
use js::rooted;
use js::rust::wrappers2::{
    JS_ClearPendingException, JS_GC, JS_GetProperty, JS_IsExceptionPending, JS_NewObject,
    JS_NewPlainObject, JS_SetProperty,
};
use js::rust::{HandleObject, JSEngine, JSEngineHandle, Runtime};

// --- Objects that count their finalizations ----------------------------------------------------

thread_local! {
    /// How many objects of `COUNTED` this thread's collections have freed.
    static FINALIZED: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "C" fn finalize(_context: *mut GCContext, _object: *mut JSObject) {
    FINALIZED.set(FINALIZED.get() + 1);
}

static OPS: JSClassOps = JSClassOps {
    addProperty: None,
    delProperty: None,
    enumerate: None,
    newEnumerate: None,
    resolve: None,
    mayResolve: None,
    finalize: Some(finalize),
    call: None,
    construct: None,
    trace: None,
};

static COUNTED: JSClass = JSClass {
    name: c"Counted".as_ptr(),
    flags: JSCLASS_FOREGROUND_FINALIZE,
    cOps: &OPS,
    spec: ptr::null(),
    ext: ptr::null(),
    oOps: ptr::null(),
};

// --- The harness --------------------------------------------------------------------------------

/// A handle to the engine, which starts once in a process: a thread of its own owns it for as
/// long as the process lives, and every test thread takes a handle for its runtime.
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

/// Runs `test` on a thread of its own with a runtime whose global has the native functions of
/// this file, then ends the runtime and checks that the thread ends in order.
#[track_caller]
fn with_runtime(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        install(js::interop::context(runtime.cx())).expect("the native functions can be installed");
        test(runtime.cx());
        assert_eq!(native_functions_running(), 0);
        drop(runtime);
    });
}

fn install(context: &mut Context) -> JsResult<()> {
    let functions: [(&str, usize, NativeFunction); 8] = [
        ("reenter", 1, NativeFunction::from_fn_ptr(reenter)),
        (
            "makeSecondFromRuntime",
            0,
            NativeFunction::from_fn_ptr(make_second_from_runtime),
        ),
        ("useOuter", 0, NativeFunction::from_fn_ptr(use_outer)),
        (
            "throwFromRust",
            0,
            NativeFunction::from_fn_ptr(throw_from_rust),
        ),
        (
            "readProperty",
            2,
            NativeFunction::from_fn_ptr(read_property),
        ),
        (
            "readAndClear",
            2,
            NativeFunction::from_fn_ptr(read_and_clear),
        ),
        ("enterRealm", 1, NativeFunction::from_fn_ptr(enter_realm)),
        ("panics", 0, NativeFunction::from_fn_ptr(panics)),
    ];
    for (name, length, function) in functions {
        context.register_global_builtin_callable(JsString::from(name), length, function)?;
    }
    Ok(())
}

/// Evaluates `code` with the context behind `cx`.
fn eval(cx: &mut JSContext, code: &str) -> JsResult<JsValue> {
    js::interop::context(cx).eval(Source::from_bytes(code))
}

/// Evaluates `code`, which must give `true`. The code runs in a block of its own, so that the
/// names that two checks of one test declare do not meet.
#[track_caller]
fn check(cx: &mut JSContext, code: &str) {
    match eval(cx, &format!("{{\n{code}\n}}")) {
        Ok(value) => assert_eq!(value.as_boolean(), Some(true), "{code}"),
        Err(error) => panic!("script failed: {error}\n{code}"),
    }
}

/// The message of a panic, as a string.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .unwrap_or_default(),
    }
}

/// The object that a native function was given as argument `index`.
fn argument_object(args: &[JsValue], index: usize) -> JsObject {
    args.get_or_undefined(index)
        .as_object()
        .expect("the argument is an object")
}

// --- Re-entrancy --------------------------------------------------------------------------------

thread_local! {
    /// The most native functions that ran inside each other.
    static DEEPEST: Cell<u32> = const { Cell::new(0) };
}

/// `reenter(n)`: roots an object that holds `n`, makes an object that nothing roots, collects,
/// calls `reenter(n - 1)` from script if `n > 0`, collects again, and returns the sum of `n` and
/// what the inner call returned, read back from the rooted object.
fn reenter(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let n = args.get_or_undefined(0).to_i32(context)?;
    in_native_function(context, |cx| {
        let depth = native_functions_running();
        DEEPEST.set(DEEPEST.get().max(depth));

        // SAFETY: every pointer is rooted before the next call that can collect.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        rooted!(&in(cx) let value = Int32Value(n));
        // SAFETY: the handles are rooted, and the name is a C string.
        assert!(unsafe { JS_SetProperty(cx, object.handle(), c"n".as_ptr(), value.handle()) });

        // An object that nothing roots is freed by the collection inside this level (or, with
        // `gc-stress`, by an allocation before it), and the rooted one is not.
        let before = FINALIZED.get();
        // SAFETY: the result is not used, so it need not be rooted.
        assert!(!unsafe { JS_NewObject(cx, &COUNTED) }.is_null());
        // SAFETY: everything that is used later is rooted.
        unsafe { JS_GC(cx, GCReason::API) };
        assert!(
            FINALIZED.get() > before,
            "the collection at depth {depth} freed the object that nothing roots"
        );

        let inner = if n > 0 {
            let result = eval(cx, &format!("reenter({})", n - 1))
                .expect("the inner call returns")
                .as_number()
                .expect("a number");
            // The inner native function has returned: this level's `JSContext` is the one in use
            // again.
            assert_eq!(native_functions_running(), depth);
            result as i32
        } else {
            0
        };

        // SAFETY: as above.
        unsafe { JS_GC(cx, GCReason::API) };
        rooted!(&in(cx) let mut out = UndefinedValue());
        // SAFETY: as above.
        assert!(unsafe { JS_GetProperty(cx, object.handle(), c"n".as_ptr(), out.handle_mut()) });
        assert_eq!(
            out.get().to_int32(),
            n,
            "the rooted object of depth {depth} kept its property"
        );
        JsValue::from(n + inner)
    })
}

#[test]
fn script_calls_a_native_function_that_calls_script_that_calls_it_again() {
    with_runtime(|cx| {
        DEEPEST.set(0);
        let finalized = FINALIZED.get();
        // 3 + 2 + 1 + 0: four levels, each one inside the one before.
        check(cx, "reenter(3) === 6");
        assert_eq!(
            DEEPEST.get(),
            4,
            "four native functions ran inside each other"
        );
        assert!(
            FINALIZED.get() >= finalized + 4,
            "each level freed its own object"
        );
        // And the runtime's own `JSContext` is the one in use again.
        // SAFETY: the result is rooted at once.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        assert!(!object.get().is_null());
        // SAFETY: as before.
        unsafe { JS_GC(cx, GCReason::API) };
    });
}

// --- One `&mut JSContext` at a time -------------------------------------------------------------

thread_local! {
    /// Which refusal `makeSecondFromRuntime` or `useOuter` saw.
    static REFUSED: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// A `JSContext` that was made before the native function ran, for `useOuter`.
    static OUTER: Cell<*const JSContext> = const { Cell::new(ptr::null()) };
}

/// Makes a second `JSContext` from `Runtime::get()` while its own is alive. Refused.
fn make_second_from_runtime(
    _this: &JsValue,
    _args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    in_native_function(context, |cx| {
        let runtime = Runtime::get().expect("the thread has a runtime");
        // SAFETY: none: this is the misuse that `from_ptr` refuses, and it panics before it
        // makes anything.
        let second = catch_unwind(AssertUnwindSafe(|| unsafe { JSContext::from_ptr(runtime) }));
        let message = panic_message(second.err().expect("a second JSContext is refused"));
        assert!(
            message.contains("a second JSContext") && message.contains("native function"),
            "the assertion names the cause: {message}"
        );
        REFUSED.set(Some("from_ptr"));
        // The native function's own `JSContext` is still the one to use.
        // SAFETY: the result is rooted at once.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        assert!(!object.get().is_null());
        JsValue::undefined()
    })
}

/// Uses a `JSContext` that was made before the native function ran. Refused.
fn use_outer(_this: &JsValue, _args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    in_native_function(context, |_cx| {
        let outer = OUTER.get();
        assert!(!outer.is_null(), "the test left its JSContext");
        // SAFETY: none: the `JSContext` is alive (the test holds it), and using it here is the
        // misuse that every `JSContext` refuses; it panics before it touches the context.
        let used = catch_unwind(AssertUnwindSafe(|| unsafe {
            JS_IsExceptionPending(&*outer)
        }));
        let message = panic_message(used.expect_err("the outer JSContext is refused"));
        assert!(
            message.contains("a second `&mut JSContext`") && message.contains("native function"),
            "the assertion names the cause: {message}"
        );
        REFUSED.set(Some("use"));
        JsValue::undefined()
    })
}

#[test]
fn a_second_jscontext_made_inside_a_native_function_is_refused() {
    with_runtime(|cx| {
        REFUSED.set(None);
        check(cx, "makeSecondFromRuntime() === undefined");
        assert_eq!(REFUSED.get(), Some("from_ptr"));
        // Outside every native function the same call is allowed, as on SpiderMonkey, where a
        // `JSContext` is made from `Runtime::get()` where none is at hand.
        let runtime = Runtime::get().expect("the thread has a runtime");
        // SAFETY: the context is alive, and `cx` is not used while `second` is.
        let mut second = unsafe { JSContext::from_ptr(runtime) };
        // SAFETY: the result is rooted at once.
        rooted!(&in(second) let object = unsafe { JS_NewPlainObject(&mut second) });
        assert!(!object.get().is_null());
    });
}

#[test]
fn a_jscontext_made_before_a_native_function_ran_is_refused_while_it_runs() {
    with_runtime(|cx| {
        REFUSED.set(None);
        let runtime = Runtime::get().expect("the thread has a runtime");
        // SAFETY: the context is alive. `outer` is only read through `OUTER` by `useOuter`, which
        // is the misuse that is refused.
        let outer = unsafe { JSContext::from_ptr(runtime) };
        OUTER.set(&raw const outer);
        check(cx, "useOuter() === undefined");
        OUTER.set(ptr::null());
        assert_eq!(REFUSED.get(), Some("use"));
        // Once the native function has returned, the outer `JSContext` may be used again.
        // SAFETY: nothing else uses the context meanwhile.
        assert!(!unsafe { JS_IsExceptionPending(&outer) });
    });
}

// --- A realm entered inside a native function ---------------------------------------------------

/// `enterRealm(n)`: enters the realm of a new object with `AutoRealm::new` on its `JSContext`, as
/// generated glue does; through the realm it allocates, collects, calls `enterRealm(n - 1)` from
/// script if `n > 0`, and asks for the current realm. Returns `n`.
fn enter_realm(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let n = args.get_or_undefined(0).to_i32(context)?;
    in_native_function(context, |cx| {
        // SAFETY: the result is rooted at once.
        rooted!(&in(cx) let target = unsafe { JS_NewPlainObject(cx) });
        let target = ptr::NonNull::new(target.get()).expect("an object");
        let mut realm = AutoRealm::new(cx, target);
        // SAFETY: the result is rooted at once.
        rooted!(&in(realm) let inner = unsafe { JS_NewPlainObject(&mut realm) });
        // SAFETY: everything that is used later is rooted.
        unsafe { JS_GC(&mut realm, GCReason::API) };
        assert!(!inner.get().is_null());
        if n > 0 {
            let value = eval(&mut realm, &format!("enterRealm({})", n - 1))
                .expect("the inner call returns");
            assert_eq!(value.as_number(), Some(f64::from(n - 1)));
        }
        let current = CurrentRealm::assert(&mut realm);
        assert!(!current.global().get().is_null());
        JsValue::from(n)
    })
}

#[test]
fn a_native_function_enters_a_realm_with_its_jscontext() {
    with_runtime(|cx| {
        // Three levels, each of which enters a realm and calls the next one through it.
        check(cx, "enterRealm(2) === 2");
        // SAFETY: the result is rooted at once.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        assert!(!object.get().is_null());
    });
}

// --- A panic in a native function ---------------------------------------------------------------

/// Panics inside `in_native_function`.
fn panics(_this: &JsValue, _args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    in_native_function(context, |_cx| -> JsValue {
        panic!("a native function panics")
    })
}

#[test]
fn the_count_is_put_back_when_a_native_function_panics() {
    with_runtime(|cx| {
        let result = catch_unwind(AssertUnwindSafe(|| eval(cx, "panics()")));
        let message = panic_message(result.expect_err("the panic comes through Boa"));
        assert_eq!(message, "a native function panics");
        assert_eq!(
            native_functions_running(),
            0,
            "the count was put back while the panic unwound"
        );
        // The runtime's own `JSContext` can be used again.
        // SAFETY: the result is rooted at once.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        assert!(!object.get().is_null());
        // SAFETY: a live context.
        assert!(!unsafe { JS_IsExceptionPending(cx) });
        check(cx, "1 + 1 === 2");
    });
}

// --- Exceptions ---------------------------------------------------------------------------------

/// Leaves a `TypeError` pending through its `JSContext` and returns normally.
fn throw_from_rust(_this: &JsValue, _args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    in_native_function(context, |cx| {
        throw_type_error(cx, c"thrown through the JSContext");
        // SAFETY: a live context.
        assert!(unsafe { JS_IsExceptionPending(cx) });
        JsValue::from(1)
    })
}

/// Reads the property of its first argument named by its second, with `JS_GetProperty` and its
/// `JSContext`, and returns what it read. If script throws, the error is pending on the
/// `JSContext`, and the native function returns with it pending.
fn read_property(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    read(args, context, false)
}

/// As `readProperty`, but clears an exception that the read leaves pending, and says whether
/// there was one.
fn read_and_clear(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    read(args, context, true)
}

fn read(args: &[JsValue], context: &mut Context, clear: bool) -> JsResult<JsValue> {
    let object = argument_object(args, 0);
    let name = args.get_or_undefined(1).to_string(context)?;
    let name = std::ffi::CString::new(name.to_std_string_escaped()).expect("no NUL in the name");
    in_native_function(context, |cx| {
        rooted!(&in(cx) let target = object_to_pointer(cx, &object));
        rooted!(&in(cx) let mut out = UndefinedValue());
        let read = read_into(cx, target.handle(), &name, &mut out);
        if read {
            // SAFETY: a live context.
            assert!(!unsafe { JS_IsExceptionPending(cx) });
            return JsValue::from(out.get().to_int32());
        }
        // SAFETY: a live context.
        assert!(
            unsafe { JS_IsExceptionPending(cx) },
            "what script threw is pending on the JSContext"
        );
        if clear {
            // SAFETY: a live context.
            unsafe { JS_ClearPendingException(cx) };
            return JsValue::from(js_string!("cleared"));
        }
        JsValue::undefined()
    })
}

fn read_into(
    cx: &mut JSContext,
    object: HandleObject,
    name: &CStr,
    out: &mut js::gc::RootedGuard<'_, js::jsval::JSVal>,
) -> bool {
    // SAFETY: the handles are rooted, and the name is a C string.
    unsafe { JS_GetProperty(cx, object, name.as_ptr(), out.handle_mut()) }
}

#[test]
fn an_exception_left_pending_in_a_native_function_is_thrown_to_script() {
    with_runtime(|cx| {
        check(
            cx,
            r#"
            let caught;
            try { throwFromRust(); caught = "nothing"; } catch (e) { caught = e; }
            caught instanceof TypeError && caught.message === "thrown through the JSContext"
            "#,
        );
        // It was thrown, so it is no longer pending.
        // SAFETY: a live context.
        assert!(!unsafe { JS_IsExceptionPending(cx) });
    });
}

#[test]
fn an_error_that_script_throws_through_a_call_is_pending_and_thrown_on() {
    with_runtime(|cx| {
        // A read that succeeds.
        check(cx, "readProperty({ answer: 42 }, 'answer') === 42");
        // A getter that throws: the error is pending on the native function's `JSContext` after
        // `JS_GetProperty`, and is thrown on to the script that called the native function, the
        // same error and not a copy.
        check(
            cx,
            r#"
            const thrown = new RangeError("thrown by script");
            let caught;
            try {
                readProperty({ get boom() { throw thrown; } }, "boom");
                caught = "nothing";
            } catch (e) { caught = e; }
            caught === thrown
            "#,
        );
        // A native function that clears it returns normally.
        check(
            cx,
            "readAndClear({ get boom() { throw new Error('dropped'); } }, 'boom') === 'cleared'",
        );
        // A native function that runs script inside another one: the inner error is thrown
        // through both.
        check(
            cx,
            r#"
            const inner = new SyntaxError("from the innermost getter");
            const outer = { get value() { return readProperty({ get boom() { throw inner; } }, "boom"); } };
            let caught;
            try { readProperty(outer, "value"); caught = "nothing"; } catch (e) { caught = e; }
            caught === inner
            "#,
        );
        // SAFETY: a live context.
        assert!(!unsafe { JS_IsExceptionPending(cx) });
    });
}

#[test]
fn an_exception_pending_before_a_native_function_runs_is_pending_after_it() {
    with_runtime(|cx| {
        // An exception pending on the runtime's `JSContext`, from a read that threw.
        eval(
            cx,
            "globalThis.throwing = { get boom() { throw new Error('before'); } };",
        )
        .expect("script runs");
        let global = eval(cx, "throwing").expect("script runs");
        let global = global.as_object().expect("an object");
        rooted!(&in(cx) let target = object_to_pointer(cx, &global));
        rooted!(&in(cx) let mut out = UndefinedValue());
        assert!(!read_into(cx, target.handle(), c"boom", &mut out));
        // SAFETY: a live context.
        assert!(unsafe { JS_IsExceptionPending(cx) });

        // A native function that succeeds does not throw it, and one that throws throws its own.
        check(cx, "readProperty({ answer: 7 }, 'answer') === 7");
        check(
            cx,
            r#"
            let caught;
            try { throwFromRust(); } catch (e) { caught = e; }
            caught instanceof TypeError
            "#,
        );
        // It is still pending afterwards.
        // SAFETY: a live context.
        assert!(unsafe { JS_IsExceptionPending(cx) });
        // SAFETY: a live context.
        unsafe { JS_ClearPendingException(cx) };
        // SAFETY: a live context.
        assert!(!unsafe { JS_IsExceptionPending(cx) });
    });
}

// --- `Runtime::get()` ---------------------------------------------------------------------------

#[test]
fn runtime_get_gives_the_context_of_the_threads_runtime() {
    testing::on_a_thread_of_its_own(|| {
        assert!(Runtime::get().is_none(), "no runtime, no context");
        let mut runtime = Runtime::new(engine_handle());
        let context = Runtime::get().expect("the thread has a runtime");
        // SAFETY: the pointer is not kept.
        assert_eq!(context.as_ptr(), unsafe { runtime.cx().raw_cx() });

        // A `JSContext` made from it reaches the same context: a global written through one is
        // read through the other.
        {
            // SAFETY: the context is alive, and the runtime's `JSContext` is not used while this
            // one is.
            let mut second = unsafe { JSContext::from_ptr(context) };
            eval(&mut second, "globalThis.marker = 5;").expect("script runs");
        }
        assert_eq!(
            eval(runtime.cx(), "marker").expect("script runs").as_i32(),
            Some(5)
        );

        // Another thread has none.
        std::thread::spawn(|| assert!(Runtime::get().is_none()))
            .join()
            .expect("the other thread ends");

        drop(runtime);
        assert!(Runtime::get().is_none(), "the runtime has ended");
    });
}

/// `Runtime::get()` keeps its pointer valid for the runtime's life: `NonNull` from the context's
/// allocation, not from a `Box` that moves with the runtime.
#[test]
fn runtime_get_survives_moving_the_runtime() {
    testing::on_a_thread_of_its_own(|| {
        let runtime = Runtime::new(engine_handle());
        let before = Runtime::get().expect("a runtime");
        let mut moved = Box::new(runtime);
        assert_eq!(Runtime::get(), Some(before));
        // SAFETY: the pointer is not kept.
        assert_eq!(unsafe { moved.cx().raw_cx() }, before.as_ptr());
        check(moved.cx(), "1 + 1 === 2");
        drop(moved);
        assert!(Runtime::get().is_none());
    });
}

// --- The context of the thread -----------------------------------------------------------------

/// Reads `1 + 1` with the context that `JSContext::get_from_thread` gives, as `global_from_reflector` does, inside
/// a native function that is not using its own `JSContext` meanwhile.
fn read_with_thread_context(
    _this: &JsValue,
    _args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    in_native_function(context, |_cx| {
        // SAFETY: the native function's own `JSContext` is not used while this one is.
        let mut found = unsafe { JSContext::get_from_thread() }.expect("a runtime");
        let value = eval(&mut found, "1 + 1").expect("script runs through the thread's context");
        JsValue::from(value.as_number().expect("a number") + f64::from(native_functions_running()))
    })
}

#[test]
fn the_context_of_the_thread_is_the_runtimes_and_inside_a_native_function_that_functions() {
    testing::on_a_thread_of_its_own(|| {
        // SAFETY: nothing else uses a context.
        assert!(
            unsafe { JSContext::get_from_thread() }.is_none(),
            "no runtime yet"
        );
        let mut runtime = Runtime::new(engine_handle());
        js::interop::context(runtime.cx())
            .register_global_builtin_callable(
                js_string!("readWithThreadContext"),
                0,
                NativeFunction::from_fn_ptr(read_with_thread_context),
            )
            .expect("the function can be installed");
        // SAFETY: the runtime's own `JSContext` is not used while this one is.
        let mut found = unsafe { JSContext::get_from_thread() }.expect("the runtime's context");
        assert_eq!(
            // SAFETY: the pointer is not kept.
            unsafe { found.raw_cx() },
            // SAFETY: the pointer is not kept.
            unsafe { runtime.cx().raw_cx() }
        );
        // Inside a native function that runs: the same context, with the depth of that function (1), so that
        // the answer is `2 + 1`.
        check(runtime.cx(), "readWithThreadContext() === 3");
        assert_eq!(native_functions_running(), 0);
        drop(runtime);
        // SAFETY: nothing else uses a context.
        assert!(
            unsafe { JSContext::get_from_thread() }.is_none(),
            "the runtime has ended"
        );
    });
}
