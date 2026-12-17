// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Callback functions and callback interfaces on Boa (issue 17 of `docs/design/boa-swap/milestone-3.md`).
//!
//! The interface `TestCallbacks` of the test set, and the five callbacks that it uses, written by hand in the text
//! that the Boa back end writes for them (the goldens `TestCallbacksBinding.rs`, `TestObserverBinding.rs` and
//! `TestListenerBinding.rs`, in `codegen/tests/golden/boa/Bindings/`). The text differs from the generated one in
//! two places, and in no other:
//!
//! - **`D` is not written.** A callback is generic over `D: DomTypes` (`CallbackObject<D>` has the incumbent global
//!   of the `D`), and the test build has no `DomTypes` on Boa before issue 21. So `CallbackObject` here is the same
//!   struct without the incumbent (a `Heap` of the function), and `call_setup` is the library's engine half,
//!   [`in_callback_realm`], with the report of an exception written as the test needs it ([`report`]): it enters
//!   the realm that `AutoRealm::new` enters for the callback, which is what `call_setup` does through
//!   `enter_auto_realm::<D>(cx, GlobalScope::from_object(callback))`, and writes down which world that is.
//!   `RootedCallback` and `TracedCallback` are the library's own (`from_parts` makes one without a `D`), and so is
//!   what `CallbackInterface::get_callable_property` does ([`get_callable_property_of`], which that method calls).
//! - **The settings stack is not entered:** `run_a_script` and `run_a_callback` ask for the `DomHelpers` of a `D`.
//!   `settings_stack.rs` is compiled on Boa, and its two functions run in the browser's build.
//!
//! ```webidl
//! callback TestCallback = undefined (DOMString message);
//! callback TestResultCallback = DOMString (long first, optional DOMString second, any... rest);
//! [LegacyTreatNonObjectAsNull] callback TestHandlerNonNull = any (DOMString event);
//! callback interface TestObserver { undefined handle(DOMString message); };
//! callback interface TestListener { undefined start(); DOMString finish(long code); DOMString describe(sequence<DOMString> items); };
//!
//! interface TestCallbacks {
//!   [Throws] undefined each(TestCallback callback);               // calls it, rethrowing what it throws
//!   undefined observe(TestObserver observer);                     // calls it, reporting what it throws
//!   [Throws] DOMString listen(TestListener listener);             // start (reported), then finish(7)
//!   [Throws] DOMString compute(TestResultCallback callback);      // three calls with different arguments
//!   [Throws] DOMString describe(TestListener listener);           // describe(["alpha", "beta", "gamma"])
//!   [Throws] DOMString fire(DOMString event);                     // calls `onhandler`, if it can be called
//!   TestCallback? current();
//!   attribute TestCallback? onmessage;                            // kept in a field, traced by the object
//!   attribute TestHandler onhandler;                              // TestHandlerNonNull?, LegacyTreatNonObjectAsNull
//! };
//! ```
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return,
    clippy::unnecessary_cast
)]

use std::cell::{Cell, RefCell};
use std::ptr::{self, NonNull};

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, NativeFn, prototype_object,
};
use js::dom::{set_world_prototype, world_number, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::{HandleValueArray, Heap, IsCallable, JSObject, Value};
use js::jsval::{BooleanValue, DoubleValue, Int32Value, JSVal, ObjectValue, UndefinedValue};
use js::panic::maybe_resume_unwind;
use js::realm::AutoRealm;
use js::rooted;
use js::rust::{HandleValue, MutableHandle, MutableHandleValue};
use script_bindings::callback::{
    CallbackContainer, ExceptionHandling, RootedCallback, TracedCallback, get_callable_property_of,
    in_callback_realm,
};
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::Globals::Globals;
use script_bindings::conversions::StringificationBehavior;
use script_bindings::error::Error::JSFailed;
use script_bindings::error::{Error, ErrorResult, Fallible};
use script_bindings::js::{Call, JS_ClearPendingException, JS_GetPendingException, JS_GetProperty};
use script_bindings::root::MaybeUnreflectedDom;
use script_bindings::str::DOMString;
use script_bindings::utils::{generic_getter, generic_method, generic_setter};

use crate::arguments::throw_dom_exception;
use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The callbacks -------------------------------------------------------------------------------

/// What `CallbackObject<D>` is, without the incumbent global: the function, in a `Heap` that the collector traces.
/// It tells the thread when it is dropped, which is what "freed with its owner" is seen by.
#[derive(JSTraceable)]
struct CallbackObject {
    callback: Heap<*mut JSObject>,
}

thread_local! {
    /// The number of callbacks (the `Rc`s that hold them) that were dropped on this thread.
    static DROPPED: Cell<usize> = const { Cell::new(0) };
}

impl Drop for CallbackObject {
    fn drop(&mut self) {
        // The thread ends in order, which frees what is left while the thread's state is going: the count may be
        // gone by then.
        let _ = DROPPED.try_with(|dropped| dropped.set(dropped.get() + 1));
    }
}

/// Makes the struct of a callback, with what `CGCallback` writes for every one: `new`, the conversion to a value.
macro_rules! callback_type {
    ($name:ident) => {
        #[derive(JSTraceable)]
        struct $name {
            parent: CallbackObject,
        }

        impl $name {
            fn empty() -> Self {
                $name {
                    parent: CallbackObject {
                        callback: Heap::default(),
                    },
                }
            }

            fn callback(&self) -> *mut JSObject {
                self.parent.callback.get()
            }

            /// The generated `new`: the callback is rooted for as long as it lives.
            unsafe fn new(cx: &JSContext, callback: *mut JSObject) -> RootedCallback<$name> {
                let obj = $name::empty();
                unsafe {
                    RootedCallback::from_parts(cx, obj, callback, |obj| {
                        obj.parent.callback.set(callback)
                    })
                }
            }

            /// `RootedCallback::to_traced`: a copy that only a traced place may hold.
            #[allow(dead_code)]
            fn to_traced(rooted: &RootedCallback<$name>) -> TracedCallback<$name> {
                let function = rooted.callback();
                TracedCallback::from_parts($name::empty(), |obj| obj.parent.callback.set(function))
            }
        }

        impl CallbackContainer for $name {
            unsafe fn new(cx: &JSContext, callback: *mut JSObject) -> RootedCallback<$name> {
                unsafe { $name::new(cx, callback) }
            }
        }

        impl ToJSValConvertible for $name {
            fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue) {
                self.callback().to_jsval(cx, rval);
            }
        }
    };
}

callback_type!(TestCallback);
callback_type!(TestResultCallback);
callback_type!(TestHandlerNonNull);
callback_type!(TestObserver);
callback_type!(TestListener);

/// What `TracedCallback::root` is, in a build that has no `D`.
unsafe fn root<T: CallbackContainer + HasFunction>(
    cx: &JSContext,
    traced: &TracedCallback<T>,
) -> RootedCallback<T> {
    unsafe { T::new(cx, traced.function()) }
}

trait HasFunction {
    fn function(&self) -> *mut JSObject;
}

macro_rules! has_function {
    ($($name:ident),*) => {
        $(impl HasFunction for $name {
            fn function(&self) -> *mut JSObject {
                self.callback()
            }
        })*
    };
}

has_function!(
    TestCallback,
    TestResultCallback,
    TestHandlerNonNull,
    TestObserver,
    TestListener
);

// --- The report of an exception ------------------------------------------------------------------

/// An exception that `call_setup` was told to report, and the world of the realm that it was reported in.
#[derive(Debug, PartialEq)]
struct Reported {
    message: String,
    world: Option<u32>,
}

thread_local! {
    static REPORTED: RefCell<Vec<Reported>> = const { RefCell::new(Vec::new()) };
}

fn take_reported() -> Vec<Reported> {
    REPORTED.with(|reported| std::mem::take(&mut *reported.borrow_mut()))
}

/// What `call_setup` does with `ExceptionHandling::Report`: enters the realm of the global of the callback, and
/// reports the exception there (the test build's `report_pending_exception` is `unused()`, so this one writes the
/// exception down, with the world of the realm it is in, and clears it).
fn report(cx: &mut JSContext, callback: *mut JSObject) {
    let mut realm = AutoRealm::new(cx, NonNull::new(callback).expect("a callback"));
    let world = world_number(&mut realm);
    let cx: &mut JSContext = &mut realm;
    rooted!(&in(cx) let mut exception = UndefinedValue());
    // Nothing pending (the call failed before anything ran: an operation that is not there): nothing to report,
    // as `report_pending_exception` of the browser does.
    if !JS_GetPendingException(cx, exception.handle_mut()) {
        return;
    }
    JS_ClearPendingException(cx);
    let message = describe(cx, exception.handle());
    REPORTED.with(|reported| reported.borrow_mut().push(Reported { message, world }));
}

/// The `message` of an error, or the string that a value that is not an object is.
fn describe(cx: &mut JSContext, exception: HandleValue) -> String {
    rooted!(&in(cx) let mut text = UndefinedValue());
    if exception.get().is_object() {
        rooted!(&in(cx) let object = exception.get().to_object());
        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"message",
            text.handle_mut()
        ));
    } else {
        text.set(exception.get());
    }
    let converted: Result<ConversionResult<DOMString>, ()> =
        FromJSValConvertible::from_jsval(cx, text.handle(), StringificationBehavior::Default);
    match converted {
        Ok(ConversionResult::Success(value)) => value.to_string(),
        _ => "(no message)".to_owned(),
    }
}

/// `call_setup` of `callback.rs`, without the settings stack and the incumbent global (see the module's text).
fn call_setup<R>(
    cx: &mut JSContext,
    callback: &CallbackObject,
    handling: ExceptionHandling,
    f: impl FnOnce(&mut JSContext) -> R,
) -> R {
    let function = callback.callback.get();
    // SAFETY: the callback is rooted by the caller (a `RootedCallback`), and the function is not collected.
    unsafe { in_callback_realm(cx, function, handling, |cx| report(cx, function), f) }
}

// --- The text that `CGCallbackFunction` and `CGCallbackInterface` write ----------------------------

impl TestCallback {
    fn Call__(
        &self,
        cx: &mut JSContext,
        message: DOMString,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<()> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Call(cx, HandleValue::undefined(), message)
        })
    }

    unsafe fn Call(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        message: DOMString,
    ) -> Fallible<()> {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..1).map(|_| JSVal::default()));

        let argc = 1;

        (message).to_jsval(cx, argv.handle_mut_at(0));

        rooted!(&in(cx) let callable = ObjectValue(self.callback()));
        rooted!(&in(cx) let rootedThis = aThisObj.get());
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: argc as usize,
                    elements_: std::ops::Deref::deref(&argv).as_ptr(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }

        Ok(())
    }
}

impl TestResultCallback {
    fn Call__(
        &self,
        cx: &mut JSContext,
        first: i32,
        second: Option<DOMString>,
        rest: Vec<HandleValue>,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<DOMString> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Call(cx, HandleValue::undefined(), first, second, rest)
        })
    }

    unsafe fn Call(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        first: i32,
        second: Option<DOMString>,
        rest: Vec<HandleValue>,
    ) -> Fallible<DOMString> {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..2 + rest.len()).map(|_| JSVal::default()));

        let mut argc = 2 + rest.len();

        for (idx, rest) in rest.iter().enumerate() {
            (rest.get()).to_jsval(cx, argv.handle_mut_at(2 + idx));
        }

        if let Some(second) = second {
            (second).to_jsval(cx, argv.handle_mut_at(1));
        } else if argc == 2 {
            // This is our current trailing argument; reduce argc
            argc -= 1;
        } else {
            argv.set_index(1, Default::default());
        }

        (first).to_jsval(cx, argv.handle_mut_at(0));

        rooted!(&in(cx) let callable = ObjectValue(self.callback()));
        rooted!(&in(cx) let rootedThis = aThisObj.get());
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: argc as usize,
                    elements_: std::ops::Deref::deref(&argv).as_ptr(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }
        let retval: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            rval.handle(),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return Err(JSFailed);
            },
            _ => {
                return Err(JSFailed);
            },
        };
        Ok(retval)
    }
}

impl TestHandlerNonNull {
    fn Call__(
        &self,
        cx: &mut JSContext,
        event: DOMString,
        rval: MutableHandle<Value>,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<()> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Call(cx, HandleValue::undefined(), event, rval)
        })
    }

    unsafe fn Call(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        event: DOMString,
        rval: MutableHandle<Value>,
    ) -> Fallible<()> {
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..1).map(|_| JSVal::default()));

        let argc = 1;

        (event).to_jsval(cx, argv.handle_mut_at(0));

        rooted!(&in(cx) let callable = ObjectValue(self.callback()));
        rooted!(&in(cx) let rootedThis = aThisObj.get());
        // `[LegacyTreatNonObjectAsNull]`: an object that cannot be called is not called, and is not an error.
        let ok = unsafe {
            !IsCallable(self.callback()) ||
                Call(
                    cx,
                    rootedThis.handle(),
                    callable.handle(),
                    &HandleValueArray {
                        length_: argc as usize,
                        elements_: std::ops::Deref::deref(&argv).as_ptr(),
                    },
                    rval,
                )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }

        Ok(())
    }
}

impl TestObserver {
    fn Handle__(
        &self,
        cx: &mut JSContext,
        message: DOMString,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<()> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Handle(cx, HandleValue::undefined(), message)
        })
    }

    unsafe fn Handle(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        message: DOMString,
    ) -> Fallible<()> {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..1).map(|_| JSVal::default()));

        let argc = 1;

        (message).to_jsval(cx, argv.handle_mut_at(0));

        let isCallable = unsafe { IsCallable(self.callback()) };
        rooted!(&in(cx) let callable =
        if isCallable {
            ObjectValue(self.callback())
        } else {
            get_callable_property_of(cx, self.callback(), c"handle")?
        });
        rooted!(&in(cx) let rootedThis = if isCallable { aThisObj.get() } else { ObjectValue(self.callback()) });
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: argc as usize,
                    elements_: std::ops::Deref::deref(&argv).as_ptr(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }

        Ok(())
    }
}

impl TestListener {
    fn Start__(&self, cx: &mut JSContext, aExceptionHandling: ExceptionHandling) -> Fallible<()> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Start(cx, HandleValue::undefined())
        })
    }

    unsafe fn Start(&self, cx: &mut JSContext, aThisObj: HandleValue) -> Fallible<()> {
        rooted!(&in(cx) let mut rval = UndefinedValue());

        rooted!(&in(cx) let callable =
        get_callable_property_of(cx, self.callback(), c"start")?);
        rooted!(&in(cx) let rootedThis = ObjectValue(self.callback()));
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: 0 as usize,
                    elements_: ptr::null_mut(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }

        Ok(())
    }

    fn Finish__(
        &self,
        cx: &mut JSContext,
        code: i32,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<DOMString> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Finish(cx, HandleValue::undefined(), code)
        })
    }

    unsafe fn Finish(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        code: i32,
    ) -> Fallible<DOMString> {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..1).map(|_| JSVal::default()));

        let argc = 1;

        (code).to_jsval(cx, argv.handle_mut_at(0));

        rooted!(&in(cx) let callable =
        get_callable_property_of(cx, self.callback(), c"finish")?);
        rooted!(&in(cx) let rootedThis = ObjectValue(self.callback()));
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: argc as usize,
                    elements_: std::ops::Deref::deref(&argv).as_ptr(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }
        let retval: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            rval.handle(),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return Err(JSFailed);
            },
            _ => {
                return Err(JSFailed);
            },
        };
        Ok(retval)
    }

    fn Describe__(
        &self,
        cx: &mut JSContext,
        items: Vec<DOMString>,
        aExceptionHandling: ExceptionHandling,
    ) -> Fallible<DOMString> {
        call_setup(cx, &self.parent, aExceptionHandling, |cx| unsafe {
            self.Describe(cx, HandleValue::undefined(), items)
        })
    }

    unsafe fn Describe(
        &self,
        cx: &mut JSContext,
        aThisObj: HandleValue,
        items: Vec<DOMString>,
    ) -> Fallible<DOMString> {
        rooted!(&in(cx) let mut rval = UndefinedValue());
        rooted!(&in(cx) let mut argv = vec![]);
        argv.extend((0..1).map(|_| JSVal::default()));

        let argc = 1;

        // The array that this makes is held by `argv` and by nothing else, until the call.
        (items).to_jsval(cx, argv.handle_mut_at(0));

        // Reading the operation runs script when it is a getter: a collection can happen here.
        rooted!(&in(cx) let callable =
        get_callable_property_of(cx, self.callback(), c"describe")?);
        rooted!(&in(cx) let rootedThis = ObjectValue(self.callback()));
        let ok = unsafe {
            Call(
                cx,
                rootedThis.handle(),
                callable.handle(),
                &HandleValueArray {
                    length_: argc as usize,
                    elements_: std::ops::Deref::deref(&argv).as_ptr(),
                },
                rval.handle_mut(),
            )
        };
        maybe_resume_unwind();
        if !ok {
            return Err(JSFailed);
        }
        let retval: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            rval.handle(),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return Err(JSFailed);
            },
            _ => {
                return Err(JSFailed);
            },
        };
        Ok(retval)
    }
}

// --- The interface -------------------------------------------------------------------------------

#[dom_struct]
struct TestCallbacks {
    reflector_: Reflector,
    /// What `onmessage` was set to: a callback that only a traced place holds, so the object keeps it alive.
    #[ignore_malloc_size_of = "a test struct"]
    onmessage: DomRefCell<Option<TracedCallback<TestCallback>>>,
    #[ignore_malloc_size_of = "a test struct"]
    onhandler: DomRefCell<Option<TracedCallback<TestHandlerNonNull>>>,
}

script_bindings::bridge!(unsafe TestCallbacks);

impl TestCallbacks {
    fn new() -> Self {
        TestCallbacks {
            reflector_: Reflector::new(),
            onmessage: DomRefCell::new(None),
            onhandler: DomRefCell::new(None),
        }
    }

    /// Calls the callback, and gives what it throws to the caller.
    fn Each(&self, cx: &mut JSContext, callback: RootedCallback<TestCallback>) -> ErrorResult {
        callback.Call__(cx, DOMString::from("each"), ExceptionHandling::Rethrow)
    }

    /// Calls the callback, and reports what it throws.
    fn Observe(&self, cx: &mut JSContext, observer: RootedCallback<TestObserver>) {
        let _ = observer.Handle__(cx, DOMString::from("observed"), ExceptionHandling::Report);
    }

    /// `start` (an exception of it is reported), then `finish(7)`, whose result is the result.
    fn Listen(
        &self,
        cx: &mut JSContext,
        listener: RootedCallback<TestListener>,
    ) -> Fallible<DOMString> {
        let _ = listener.Start__(cx, ExceptionHandling::Report);
        listener.Finish__(cx, 7, ExceptionHandling::Rethrow)
    }

    /// Three calls: with all the arguments (and two that are `rest`), with the optional one left out (the
    /// trailing argument is dropped, `arguments.length` is 1), and with it left out and a `rest` after it (it
    /// is `undefined`). The results are joined with `;`.
    fn Compute(
        &self,
        cx: &mut JSContext,
        callback: RootedCallback<TestResultCallback>,
    ) -> Fallible<DOMString> {
        rooted!(&in(cx) let truth = BooleanValue(true));
        rooted!(&in(cx) let half = DoubleValue(3.5));
        rooted!(&in(cx) let one = Int32Value(1));
        let handling = ExceptionHandling::Rethrow;
        let all = callback.Call__(
            cx,
            5,
            Some(DOMString::from("two")),
            vec![truth.handle(), half.handle()],
            handling,
        )?;
        let dropped = callback.Call__(cx, 6, None, vec![], handling)?;
        let skipped = callback.Call__(cx, 7, None, vec![one.handle()], handling)?;
        Ok(DOMString::from(format!("{all};{dropped};{skipped}")))
    }

    /// `describe(["alpha", "beta", "gamma"])` of the listener, whose result is the result: the argument is an array
    /// that the call makes, and that nothing but the call's arguments holds.
    fn Describe(
        &self,
        cx: &mut JSContext,
        listener: RootedCallback<TestListener>,
    ) -> Fallible<DOMString> {
        let items = ["alpha", "beta", "gamma"].map(DOMString::from).to_vec();
        listener.Describe__(cx, items, ExceptionHandling::Rethrow)
    }

    /// Calls the handler of `onhandler` with `event`, if there is one, and gives its result as a string; with no
    /// handler, or a handler that cannot be called, the result is `undefined`'s.
    fn Fire(&self, cx: &mut JSContext, event: DOMString) -> Fallible<DOMString> {
        let handler = self
            .onhandler
            .borrow()
            .as_ref()
            .map(|handler| unsafe { root(cx, handler) });
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if let Some(handler) = handler {
            handler.Call__(cx, event, rval.handle_mut(), ExceptionHandling::Rethrow)?;
        }
        match FromJSValConvertible::from_jsval(cx, rval.handle(), StringificationBehavior::Default)
        {
            Ok(ConversionResult::Success(value)) => Ok(value),
            _ => Err(JSFailed),
        }
    }

    fn Current(&self, cx: &mut JSContext) -> Option<RootedCallback<TestCallback>> {
        self.GetOnmessage(cx)
    }

    fn GetOnmessage(&self, cx: &mut JSContext) -> Option<RootedCallback<TestCallback>> {
        self.onmessage
            .borrow()
            .as_ref()
            .map(|callback| unsafe { root(cx, callback) })
    }

    fn SetOnmessage(&self, value: Option<RootedCallback<TestCallback>>) {
        *self.onmessage.borrow_mut() = value.as_ref().map(TestCallback::to_traced);
    }

    fn GetOnhandler(&self, cx: &mut JSContext) -> Option<RootedCallback<TestHandlerNonNull>> {
        self.onhandler
            .borrow()
            .as_ref()
            .map(|callback| unsafe { root(cx, callback) })
    }

    fn SetOnhandler(&self, value: Option<RootedCallback<TestHandlerNonNull>>) {
        *self.onhandler.borrow_mut() = value.as_ref().map(TestHandlerNonNull::to_traced);
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

fn each(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.each\".");
            return false;
        }
        let arg0: RootedCallback<TestCallback> = if args.get(0).get().is_object() {
            if unsafe { IsCallable(args.get(0).get().to_object()) } {
                unsafe { TestCallback::new(cx, args.get(0).get().to_object()) }
            } else {
                throw_type_error(cx, c"Value is not callable.");
                return false;
            }
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: Result<(), Error> = this.Each(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn observe(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.observe\".");
            return false;
        }
        let arg0: RootedCallback<TestObserver> = if args.get(0).get().is_object() {
            unsafe { TestObserver::new(cx, args.get(0).get().to_object()) }
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: () = this.Observe(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn listen(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.listen\".");
            return false;
        }
        let arg0: RootedCallback<TestListener> = if args.get(0).get().is_object() {
            unsafe { TestListener::new(cx, args.get(0).get().to_object()) }
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: Result<DOMString, Error> = this.Listen(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn compute(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.compute\".");
            return false;
        }
        let arg0: RootedCallback<TestResultCallback> = if args.get(0).get().is_object() {
            if unsafe { IsCallable(args.get(0).get().to_object()) } {
                unsafe { TestResultCallback::new(cx, args.get(0).get().to_object()) }
            } else {
                throw_type_error(cx, c"Value is not callable.");
                return false;
            }
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: Result<DOMString, Error> = this.Compute(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn describe_listener(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.describe\".");
            return false;
        }
        let arg0: RootedCallback<TestListener> = if args.get(0).get().is_object() {
            unsafe { TestListener::new(cx, args.get(0).get().to_object()) }
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: Result<DOMString, Error> = this.Describe(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn fire(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestCallbacks.fire\".");
            return false;
        }
        let arg0: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            args.get(0),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => {
                return false;
            },
        };
        let result: Result<DOMString, Error> = this.Fire(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn current(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestCallbacks>(this, args, context, 0, |cx, this, args, rval| {
        let argc = args.argc();
        let result: Option<RootedCallback<TestCallback>> = this.Current(cx);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn get_onmessage(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_getter::<TestCallbacks>(this, args, context, |cx, this, rval| {
        let result: Option<RootedCallback<TestCallback>> = this.GetOnmessage(cx);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn set_onmessage(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_setter::<TestCallbacks>(this, args, context, |cx, this, args| {
        let arg0: Option<RootedCallback<TestCallback>> = if args.get(0).get().is_object() {
            if unsafe { IsCallable(args.get(0).get().to_object()) } {
                Some(unsafe { TestCallback::new(cx, args.get(0).get().to_object()) })
            } else {
                throw_type_error(cx, c"Value is not callable.");
                return false;
            }
        } else if args.get(0).get().is_null_or_undefined() {
            None
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: () = this.SetOnmessage(arg0);

        true
    })
}

fn get_onhandler(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_getter::<TestCallbacks>(this, args, context, |cx, this, rval| {
        let result: Option<RootedCallback<TestHandlerNonNull>> = this.GetOnhandler(cx);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn set_onhandler(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_setter::<TestCallbacks>(this, args, context, |cx, this, args| {
        let arg0: Option<RootedCallback<TestHandlerNonNull>> = if args.get(0).get().is_object() {
            Some(unsafe { TestHandlerNonNull::new(cx, args.get(0).get().to_object()) })
        } else {
            None
        };
        let result: () = this.SetOnhandler(arg0);

        true
    })
}

/// Not generated, and not in the WebIDL: `t.collect()` runs a full collection, so that a test can make one happen in
/// the middle of a call (in a getter that the call reads).
fn collect(_this: &JsValue, _args: &[JsValue], _context: &mut Context) -> JsResult<JsValue> {
    js::dom::testing::collect();
    Ok(JsValue::undefined())
}

const fn operation(name: &'static str, length: u32, function: NativeFn) -> Member {
    Member {
        name,
        length,
        function: Function::Method(function),
        attributes: Attributes::OPERATION,
        condition: None,
    }
}

const fn attribute(name: &'static str, getter: NativeFn, setter: NativeFn) -> Member {
    Member {
        name,
        length: 0,
        function: Function::Accessor {
            getter,
            setter: Some(setter),
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }
}

const MEMBERS: &[Member] = &[
    operation("each", 1, each),
    operation("observe", 1, observe),
    operation("listen", 1, listen),
    operation("compute", 1, compute),
    operation("describe", 1, describe_listener),
    operation("fire", 1, fire),
    operation("current", 0, current),
    attribute("onmessage", get_onmessage, set_onmessage),
    attribute("onhandler", get_onhandler, set_onhandler),
    operation("collect", 0, collect),
];

// --- The page ------------------------------------------------------------------------------------

/// The page with an object of the interface as `t`.
fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let global = page.global_object();
        let (root, objects) = page.in_the_realm(|realm| {
            let prototype = prototype_object(realm, &global, None, MEMBERS);
            set_world_prototype(realm, ID::TestCallbacks as u16, &prototype);
            let object = MaybeUnreflectedDom::from_box(Box::new(TestCallbacks::new())).into_root();
            let wrapper = wrap_object(&*object, realm);
            let objects = [
                ("t", object_to_pointer(realm, &wrapper)),
                ("tProto", object_to_pointer(realm, &prototype)),
            ];
            (object, objects)
        });
        for (name, object) in objects {
            page.define_object(name, object);
        }
        drop(root);
        let _ = take_reported();
        test(page);
        // What a test leaves reported is not the next one's.
        let _ = take_reported();
    });
}

/// Whether `code` throws an error of the kind `kind`.
#[track_caller]
fn error_kind(page: &mut Page<'_>, kind: &str, code: &str) {
    assert!(page.throws(kind, code), "{code} does not throw a {kind}");
}

/// Whether `code` throws an error of the kind `kind`, with the message `message`.
#[track_caller]
fn error_is(page: &mut Page<'_>, kind: &str, message: &str, code: &str) {
    page.check(&format!(
        "try {{ {code}; }} catch (e) {{
            return e instanceof {kind} && e.message === {message:?};
        }}
        return false;"
    ));
}

// --- A callback function -------------------------------------------------------------------------

#[test]
fn a_callback_function_is_called_with_its_argument_and_no_this() {
    with_the_interface(|page| {
        page.check(
            "'use strict';
            const log = [];
            t.each(function (message) { log.push([message, this === undefined, arguments.length]); });
            t.each((message) => { log.push(message); });
            return log.length === 2 && log[0].join() === 'each,true,1' && log[1] === 'each';",
        );
        // A bound function and a method are callable too, and a class constructor is not (it throws when called).
        page.check(
            "const log = [];
            t.each(function (m) { log.push(this.tag + m); }.bind({ tag: 'bound:' }));
            t.each(Math.abs);
            return log.join() === 'bound:each';",
        );
        // A value that is not a callable object is a TypeError, before the call: the standard's conversion.
        error_is(page, "TypeError", "Value is not an object.", "t.each(5)");
        error_is(page, "TypeError", "Value is not an object.", "t.each(null)");
        error_is(page, "TypeError", "Value is not callable.", "t.each({})");
        error_is(
            page,
            "TypeError",
            "Not enough arguments to \"TestCallbacks.each\".",
            "t.each()",
        );
    });
}

#[test]
fn a_callback_function_has_optional_and_variadic_arguments_and_gives_a_result() {
    with_the_interface(|page| {
        page.check(
            "'use strict';
            const seen = [];
            const result = t.compute(function () {
                seen.push(arguments.length);
                return [arguments.length, ...arguments].join('/');
            });
            return result === '4/5/two/true/3.5;1/6;3/7//1' && seen.join() === '4,1,3';",
        );
        // The result is converted as the standard says: a number is its string, and a throw in the conversion is
        // the exception of the call.
        page.check("return t.compute(() => 42) === '42;42;42';");
        error_kind(page, "TypeError", "t.compute(() => Symbol('s'))");
    });
}

// --- A callback interface ------------------------------------------------------------------------

#[test]
fn a_callback_interface_with_one_operation_is_an_object_or_a_function() {
    with_the_interface(|page| {
        // An object: the operation is called on it, by name, with the object as `this`.
        page.check(
            "'use strict';
            const log = [];
            const observer = { tag: 'o', handle(message) { log.push(this.tag + ':' + message); } };
            t.observe(observer);
            return log.join() === 'o:observed';",
        );
        // A function: it is the operation itself, and `this` is undefined.
        page.check(
            "'use strict';
            const log = [];
            t.observe(function (message) { log.push(this === undefined, message); });
            return log.join() === 'true,observed';",
        );
        // A callable object that has an operation of the name is called through the operation, not itself.
        page.check(
            "const log = [];
            const both = function () { log.push('itself'); };
            both.handle = () => log.push('handle');
            t.observe(both);
            return log.join() === 'itself';",
        );
        // An object with no such operation, and one whose property cannot be called: the call fails with the error
        // that `get_callable_property_of` gives, before anything is called, so there is no exception to report (this
        // operation ignores the result, as `observe` of the standard does).
        page.check("t.observe({}); t.observe({ handle: 5 }); return true;");
        assert!(take_reported().is_empty());
        // Not an object.
        error_is(page, "TypeError", "Value is not an object.", "t.observe(5)");
        error_is(
            page,
            "TypeError",
            "Value is not an object.",
            "t.observe(null)",
        );
    });
}

#[test]
fn a_callback_interface_with_several_operations_is_asked_for_each_by_name() {
    with_the_interface(|page| {
        page.check(
            "'use strict';
            const log = [];
            const listener = {
                tag: 'l',
                start() { log.push('start:' + this.tag); },
                finish(code) { log.push('finish:' + code + ':' + this.tag); return 'done' + code; },
            };
            const result = t.listen(listener);
            return result === 'done7' && log.join() === 'start:l,finish:7:l';",
        );
        // A function is not enough: the operations are not looked up on the function's call.
        error_is(
            page,
            "TypeError",
            "The value of the finish property is not callable",
            "t.listen(function () { return 'x'; })",
        );
        // `start` is missing: this operation ignores that, and `finish` still runs.
        page.check("return t.listen({ finish: () => 'ok' }) === 'ok';");
        // `finish` is missing: it is rethrown (this operation rethrows), and nothing is reported for it.
        error_is(
            page,
            "TypeError",
            "The value of the finish property is not callable",
            "t.listen({ start() {} })",
        );
        assert!(take_reported().is_empty());
        // An operation that is an object and cannot be called is the same error: the property is there, and is not
        // a function. `start` is reported (it is called, and does nothing), `finish` is rethrown.
        error_is(
            page,
            "TypeError",
            "The value of the finish property is not callable",
            "t.listen({ start() {}, finish: {} })",
        );
        assert!(take_reported().is_empty());
        // The operations are read when they are called: one that script adds after `listen` began is found.
        page.check(
            "const listener = { start() { this.finish = () => 'late'; } };
            return t.listen(listener) === 'late';",
        );
    });
}

// --- An argument that only the call holds --------------------------------------------------------

/// The arguments of a call are held by the vector that the call makes for them, and by nothing else, between their
/// conversion and the call: an array that `sequence<DOMString>` is converted to is new, and script has no reference
/// to it. A collection that runs then (here, in the getter that gives the operation, which the call reads after the
/// conversion) must not free it, and the item that `handle_mut_at` wrote last is the one that no earlier write keeps.
#[test]
fn an_argument_that_only_the_call_holds_survives_a_collection_before_the_call() {
    with_the_interface(|page| {
        // The plain case: the array has the strings.
        page.check(
            "const listener = { describe(items) { return Array.isArray(items) + ':' + items.join('+'); } };
            return t.describe(listener) === 'true:alpha+beta+gamma';",
        );
        // The operation is a getter: it collects three times, and makes garbage between, so that what was freed is
        // made again, and then gives the function.
        page.check(
            "'use strict';
            let reads = 0;
            const listener = {
                get describe() {
                    reads++;
                    for (let round = 0; round < 3; round++) {
                        for (let i = 0; i < 200; i++) { ({ garbage: [i, 'garbage' + i, new Uint8Array(4)] }); }
                        t.collect();
                    }
                    return function (items) { return Array.isArray(items) + ':' + items.join('+'); };
                },
            };
            return t.describe(listener) === 'true:alpha+beta+gamma' && reads === 1;",
        );
        // The result is converted after the call: a number is its string.
        page.check("return t.describe({ describe: (items) => items.length }) === '3';");
        error_is(
            page,
            "TypeError",
            "The value of the describe property is not callable",
            "t.describe({ describe: 5 })",
        );
    });
}

// --- A callback that throws ----------------------------------------------------------------------

#[test]
fn an_exception_is_rethrown_to_the_caller_or_reported_as_the_operation_says() {
    with_the_interface(|page| {
        // Rethrown: the same object, not a copy and not a message.
        page.check(
            "const error = new RangeError('boom');
            try { t.each(() => { throw error; }); } catch (e) { return e === error; }
            return false;",
        );
        // A value that is not an error is thrown too.
        page.check(
            "try { t.each(() => { throw 5; }); } catch (e) { return e === 5; }
            return false;",
        );
        assert!(take_reported().is_empty());
        // Reported: the call returns, nothing is thrown, and the exception was told to the report, once, with the
        // realm of the callback's global entered (the page's: world 0).
        page.check("t.observe(() => { throw new RangeError('reported'); }); return true;");
        assert_eq!(
            take_reported(),
            vec![Reported {
                message: "reported".to_owned(),
                world: Some(js::dom::PAGE_WORLD),
            }]
        );
        // Nothing is pending afterwards: the page runs on.
        page.check("return 1 + 1 === 2;");
        // A callback that ran fine reports nothing.
        page.check("t.observe(() => {}); return true;");
        assert!(take_reported().is_empty());
        // The exception is the one of the call that threw: a second call is not affected by the first.
        page.check(
            "let n = 0;
            t.observe(() => { if (n++ === 0) throw new Error('first'); });
            t.observe(() => { if (n++ === 1) throw new Error('second'); });
            return true;",
        );
        let reported = take_reported();
        assert_eq!(
            reported
                .iter()
                .map(|r| r.message.as_str())
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
    });
}

// --- The event handlers: LegacyTreatNonObjectAsNull ----------------------------------------------

#[test]
fn a_handler_that_is_not_callable_is_null_and_not_an_error() {
    with_the_interface(|page| {
        page.check(
            "t.onhandler = (event) => 'got ' + event;
            return t.fire('x') === 'got x';",
        );
        // An object that cannot be called is kept, and is not called: the handler is as if it were null.
        page.check(
            "const plain = {};
            t.onhandler = plain;
            return t.onhandler === plain && t.fire('x') === 'undefined';",
        );
        // A value that is not an object is null.
        page.check(
            "t.onhandler = 5;
            return t.onhandler === null && t.fire('x') === 'undefined';",
        );
        page.check(
            "t.onhandler = () => 'back';
            t.onhandler = null;
            return t.onhandler === null && t.fire('x') === 'undefined';",
        );
        // A handler that throws, called with `Rethrow`, throws to the caller.
        error_is(
            page,
            "SyntaxError",
            "no handler",
            "t.onhandler = () => { throw new SyntaxError('no handler'); }; t.fire('x')",
        );
        // The same attribute declared without the extended attribute (`onmessage`) throws for a plain object.
        error_is(
            page,
            "TypeError",
            "Value is not callable.",
            "t.onmessage = {}",
        );
        error_is(
            page,
            "TypeError",
            "Value is not an object.",
            "t.onmessage = 5",
        );
        page.check("t.onmessage = null; return t.onmessage === null;");
    });
}

// --- A callback kept in a field ------------------------------------------------------------------

#[test]
fn a_callback_that_a_field_keeps_is_alive_across_collections_and_is_the_same_function() {
    with_the_interface(|page| {
        page.check(
            "globalThis.original = function () { return 'kept'; };
            t.onmessage = original;
            return t.onmessage === original && t.current() === original;",
        );
        // Script lets go of it: the field alone holds it, across collections.
        page.check(
            "delete globalThis.original;
            for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Uint8Array(4)] }); }
            const back = t.onmessage;
            return typeof back === 'function' && back() === 'kept' && t.current() === back;",
        );
        js::dom::testing::collect();
        page.check("return t.onmessage() === 'kept';");
        // A second set replaces the first, and the first is let go of: two callbacks are dropped, the one that
        // the replaced field held and the rooted one that the setter was given (the field keeps a copy).
        let before = DROPPED.with(Cell::get);
        page.check("t.onmessage = () => 'second'; return true;");
        assert_eq!(
            DROPPED.with(Cell::get),
            before + 2,
            "the callback that was replaced was not dropped"
        );
        page.check("return t.onmessage() === 'second';");
    });
}

#[test]
fn a_callback_is_freed_with_the_object_that_holds_it() {
    with_the_interface(|page| {
        let before = DROPPED.with(Cell::get);
        // An owner of its own, that script does not see: it holds a callback and nothing else does.
        let function = page.eval_object("(function () { return 1; })");
        let cx = page.cx();
        let owner = {
            rooted!(&in(cx) let function = function);
            let owner = MaybeUnreflectedDom::from_box(Box::new(TestCallbacks::new())).into_root();
            let callback = unsafe { TestCallback::new(cx, function.get()) };
            owner.SetOnmessage(Some(callback));
            owner
        };
        // The callback that `SetOnmessage` was given is dropped with the argument; the owner's copy is the
        // traced one, and is alive as long as the owner is, and the function with it.
        for _ in 0..3 {
            js::dom::testing::collect();
        }
        assert_eq!(DROPPED.with(Cell::get) - before, 1);
        assert!(owner.GetOnmessage(cx).is_some());
        let before = DROPPED.with(Cell::get);
        drop(owner);
        for _ in 0..3 {
            js::dom::testing::collect();
        }
        assert_eq!(
            DROPPED.with(Cell::get) - before,
            1,
            "the owner's callback was not dropped with the owner"
        );
    });
}

// --- The function's realm (the topic `function-realm`) -------------------------------------------

/// What the call of a callback that script made in a second realm (world 1), from the first (world 0), did: the
/// world that the call ran in, and the world that the exception was reported to.
///
/// This is the test that decides the topic `function-realm` of the fork (`docs/design/boa-swap/milestone-3.md`,
/// section 5). `docs/design/boa-swap/script-bindings-callbacks.md` says what it found.
fn call_a_function_of_the_second_realm() -> (Option<u32>, Option<u32>) {
    let found = std::sync::Arc::new(std::sync::Mutex::new(None));
    let slot = found.clone();
    with_the_interface(move |page| {
        let first = page.global_handle();
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |second| {
            // The function is made by script of the second realm, and so is its `Error`.
            let function =
                second.eval_object("(function () { throw new Error('from the second realm'); })");
            let cx = second.cx();
            rooted!(&in(cx) let function = function);
            let callback = unsafe { TestCallback::new(cx, function.get()) };
            // The call is made from the first realm: the page's world, 0.
            let mut realm = AutoRealm::new_from_handle(cx, first);
            assert_eq!(world_number(&mut realm), Some(js::dom::PAGE_WORLD));
            let cx: &mut JSContext = &mut realm;

            // In which realm does the call run? (What `EnterRealm` entered, which is what a native function that
            // the callee calls would see as the current realm.)
            // SAFETY: the function is rooted above.
            let during = unsafe {
                in_callback_realm(
                    cx,
                    function.get(),
                    ExceptionHandling::Rethrow,
                    |_| unreachable!(),
                    |cx| world_number(cx),
                )
            };
            // Rethrown: the exception is the callee's own, and the callee runs in its own realm either way.
            let result = callback.Call__(cx, DOMString::from("x"), ExceptionHandling::Rethrow);
            assert!(result.is_err());
            rooted!(&in(cx) let mut exception = UndefinedValue());
            assert!(JS_GetPendingException(cx, exception.handle_mut()));
            assert_eq!(describe(cx, exception.handle()), "from the second realm");
            JS_ClearPendingException(cx);

            // Reported: to which world's global?
            let result = callback.Call__(cx, DOMString::from("x"), ExceptionHandling::Report);
            assert!(result.is_err());
            let reported = take_reported();
            assert_eq!(reported.len(), 1, "{reported:?}");
            assert_eq!(reported[0].message, "from the second realm");
            // And the realm that was current is current again after the calls (`LeaveRealm`).
            assert_eq!(world_number(cx), Some(js::dom::PAGE_WORLD));
            *slot.lock().unwrap() = Some((during, reported[0].world));
        });
    });
    let result = found.lock().unwrap().take();
    result.expect("the test ran")
}

/// What Boa does today: a function that script made is entered, and its exception reported, in the realm that
/// is current, which is the caller's (world 0), and not in the function's own (world 1). `AutoRealm::new` on the
/// function enters the current realm (`realm_of`: Boa keeps `get_function_realm` to itself), so `EnterRealm`
/// and the realm of the report are the current one, and `call_setup` reports to the wrong global.
///
/// The request for the fork is in the pull request and in `script-bindings-callbacks.md`: make
/// `JsObject::get_function_realm` public. When that is in the pin, this test fails, and `realm_of` is made to use
/// it; then the test below is run without `--ignored` (and this one is deleted).
#[test]
fn a_callback_made_in_a_second_realm_is_entered_and_reported_in_the_current_realm_until_the_fork_says_better()
 {
    assert_eq!(
        call_a_function_of_the_second_realm(),
        (Some(0), Some(0)),
        "Boa now says the function's realm: take `function-realm` into the pin, and let `realm_of` use it"
    );
}

/// What the standard asks for: the call runs in the function's realm (world 1) and its exception is reported to
/// that realm's global. It fails today (see above), which is the answer to the topic `function-realm`.
#[test]
#[ignore = "waits for the topic `function-realm` of the fork: JsObject::get_function_realm public"]
fn a_callback_made_in_a_second_realm_is_called_in_that_realm_and_reported_to_its_global() {
    assert_eq!(
        call_a_function_of_the_second_realm(),
        (Some(1), Some(1)),
        "the world that the call ran in, and the world that the exception was reported to (the function was \
         made in world 1, and called from world 0)"
    );
}
