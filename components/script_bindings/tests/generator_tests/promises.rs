// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Promises on Boa (issue 18 of `docs/design/boa-swap/milestone-3.md`).
//!
//! The interface `TestPromises` of the test set, written by hand in the text that the Boa back end writes for it
//! (the golden `codegen/tests/golden/boa/Bindings/TestPromisesBinding.rs` is the record of that text): each entry
//! point is the generated one with `D::TestPromises` written `TestPromises`, `<D::Promise as
//! PromiseHelpers<D>>::StackRoot` written [`PromiseRoot`], and the two lines of the `[Throws]` member that name
//! `D` written as the call of `throw_dom_exception` of `arguments.rs`, which is what the test build's
//! `DomHelpers` does (the test build has no `DomTypes` on Boa before issue 21).
//!
//! ```webidl
//! interface TestPromises {
//!   Promise<undefined> flush();                      // with `cx` (`Bindings.conf`), as `measure` and `ready`
//!   Promise<DOMString> read(Promise<long> size);
//!   readonly attribute Promise<boolean> ready;
//!   [Throws] Promise<long> measure(long size);
//!   static Promise<undefined> later(DOMString text);  // with `cx` (`Bindings.conf`)
//! };
//! ```
//!
//! The static operation `later` is written by hand too, without the two lines of the global that the golden
//! has (the test build has no `D::Window` of its own to give it): what it checks is the entry point
//! `generic_static_promise_method`, whose failure is a rejection and not an exception. The test calls it from
//! a plain object that has it as a method, because it does not use `this`; the interface object that a static
//! member is a property of is checked with `URL` in `small_members.rs`.
//!
//! [`Promise`] is the test build's `D::Promise`, as `script`'s is on SpiderMonkey: a promise object of the engine,
//! made with `NewPromiseObject` and settled with `ResolvePromise` and `RejectPromise`, and a `Promise<T>` argument
//! is `Promise.resolve` of the value (`CallOriginalPromiseResolve`). The jobs run when a test runs them, through
//! the job executor of the runtime, which is the trial's (`js::jobs`), and its rejection hook is the trial's too.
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

use std::cell::RefCell;
use std::ffi::CString;
use std::ops::Deref;
use std::rc::Rc;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{
    ConversionBehavior, ConversionResult, FromJSValConvertible, ToJSValConvertible,
};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, NativeFn, prototype_object,
};
use js::dom::{set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jobs::{Operation, Rejection, unhandled};
use js::jsapi::{Heap, JSObject, PromiseState};
use js::jsval::{JSVal, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::{HandleValue, MutableHandleValue};
use script_bindings::conversions::StringificationBehavior;
use script_bindings::domstring::DOMString;
use script_bindings::error::{Error, Fallible};
use script_bindings::js::{
    CallOriginalPromiseResolve, GetPromiseState, NewPromiseObject, RejectPromise, ResolvePromise,
};
use script_bindings::root::MaybeUnreflectedDom;
use script_bindings::utils::{
    generic_promise_getter, generic_promise_method, generic_static_promise_method,
};

use crate::arguments::throw_dom_exception;
use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The test build's `D::Promise` --------------------------------------------------------------------

/// The test build's `D::Promise`: a promise object of the engine. The `Heap` keeps it alive: on Boa a handle is a
/// root unless an object of the collector reports it, and nothing does (`permanent_root.rs` says why).
struct Promise {
    object: Heap<JSVal>,
}

/// `<D::Promise as PromiseHelpers<D>>::StackRoot`: what a member returns, and what a `Promise<T>` argument is
/// converted to.
#[derive(Clone)]
struct PromiseRoot(Rc<Promise>);

impl Deref for PromiseRoot {
    type Target = Promise;

    fn deref(&self) -> &Promise {
        &self.0
    }
}

impl Promise {
    /// The promise `object`, which the caller has just made and which nothing has collected since.
    fn from_object(object: *mut JSObject) -> PromiseRoot {
        assert!(!object.is_null(), "the promise was made");
        let root = Heap::default();
        root.set(ObjectValue(object));
        PromiseRoot(Rc::new(Promise { object: root }))
    }

    /// A pending promise of the current realm (`PromiseHelpers::new_in_realm`).
    fn new_pending(cx: &mut JSContext) -> PromiseRoot {
        Promise::from_object(NewPromiseObject(cx))
    }

    fn object(&self) -> *mut JSObject {
        self.object.get().to_object()
    }

    /// Resolves the promise with `value` (`PromiseHelpers::resolve_native`), or rejects it with it
    /// (`reject_native`).
    fn settle(&self, cx: &mut JSContext, value: &impl ToJSValConvertible, reject: bool) {
        rooted!(&in(cx) let mut value_root = UndefinedValue());
        value.to_jsval(cx, value_root.handle_mut());
        rooted!(&in(cx) let object = self.object());
        let settled = if reject {
            RejectPromise(cx, object.handle(), value_root.handle())
        } else {
            ResolvePromise(cx, object.handle(), value_root.handle())
        };
        assert!(settled, "the promise was settled");
    }

    fn state(&self, cx: &mut JSContext) -> PromiseState {
        rooted!(&in(cx) let object = self.object());
        GetPromiseState(object.handle())
    }
}

impl FromJSValConvertible for PromiseRoot {
    type Config = ();

    /// `Promise.resolve` of the value, with the current realm's original `Promise` (WebIDL's conversion of a
    /// `Promise<T>`, which `script`'s `Promise` does with the same call).
    fn from_jsval(
        cx: &mut JSContext,
        value: HandleValue,
        _config: (),
    ) -> Result<ConversionResult<PromiseRoot>, ()> {
        let object = CallOriginalPromiseResolve(cx, value);
        if object.is_null() {
            return Err(());
        }
        Ok(ConversionResult::Success(Promise::from_object(object)))
    }
}

impl ToJSValConvertible for PromiseRoot {
    fn to_jsval(&self, _cx: &mut JSContext, mut rval: MutableHandleValue) {
        rval.set(self.object.get());
    }
}

// --- The interface -------------------------------------------------------------------------------------

#[dom_struct]
struct TestPromises {
    reflector_: Reflector,
}

script_bindings::bridge!(unsafe TestPromises);

std::thread_local! {
    /// The promises that `flush` returned, which the test settles.
    static FLUSHES: RefCell<Vec<PromiseRoot>> = const { RefCell::new(Vec::new()) };
    /// The texts that `later` was given, oldest first.
    static LATER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The promises that `flush` returned since the last time this was asked, oldest first.
fn take_flushes() -> Vec<PromiseRoot> {
    FLUSHES.with(|flushes| std::mem::take(&mut *flushes.borrow_mut()))
}

/// What the `…Methods` trait is: the methods that the native functions call.
impl TestPromises {
    /// A pending promise, which the test resolves or rejects later.
    fn Flush(&self, cx: &mut JSContext) -> PromiseRoot {
        let promise = Promise::new_pending(cx);
        FLUSHES.with(|flushes| flushes.borrow_mut().push(promise.clone()));
        promise
    }

    /// The promise that the argument was converted to.
    fn Read(&self, size: &Promise) -> PromiseRoot {
        Promise::from_object(size.object())
    }

    /// A promise fulfilled with `true`.
    fn Ready(&self, cx: &mut JSContext) -> PromiseRoot {
        let promise = Promise::new_pending(cx);
        promise.settle(cx, &true, false);
        promise
    }

    /// An error for a size that is negative or zero, a promise that the method has rejected for one above 100, and
    /// one fulfilled with twice the size for the others.
    fn Measure(&self, cx: &mut JSContext, size: i32) -> Fallible<PromiseRoot> {
        if size < 0 {
            return Err(Error::Range(
                CString::new(format!("{size} is negative")).expect("no nul"),
            ));
        }
        if size == 0 {
            return Err(Error::NotFound(Some("nothing to measure".to_owned())));
        }
        let promise = Promise::new_pending(cx);
        if size > 100 {
            promise.settle(cx, &format!("too big: {size}"), true);
        } else {
            promise.settle(cx, &(size * 2), false);
        }
        Ok(promise)
    }

    /// The static operation: a promise fulfilled with `undefined`, and the text it was given put away.
    fn Later(cx: &mut JSContext, text: DOMString) -> PromiseRoot {
        LATER.with(|later| later.borrow_mut().push(text.to_string()));
        let promise = Promise::new_pending(cx);
        promise.settle(cx, &(), false);
        promise
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

fn flush(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_promise_method::<TestPromises>(this, args, context, 0, |cx, this, args, rval| {
        let argc = args.argc();
        let result: PromiseRoot = this.Flush(cx);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn read(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_promise_method::<TestPromises>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestPromises.read\".");
            return false;
        }
        let arg0: PromiseRoot = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => {
                return false;
            },
        };
        let result: PromiseRoot = this.Read(&arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn measure(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_promise_method::<TestPromises>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestPromises.measure\".");
            return false;
        }
        let arg0: i32 =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ConversionBehavior::Default) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
        let result: Result<PromiseRoot, Error> = this.Measure(cx, arg0);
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

fn get_ready(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_promise_getter::<TestPromises>(this, args, context, |cx, this, rval| {
        let result: PromiseRoot = this.Ready(cx);

        (result).to_jsval(cx, rval);
        return true;
    })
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

/// The static operation, as the generator writes it less the global that the golden makes first.
fn later(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_static_promise_method(this, args, context, 1, |cx, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestPromises.later\".");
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
        let result: PromiseRoot = TestPromises::Later(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

/// The table of the static operations, which the interface object has: the operations, then the attributes.
const STATIC_PROMISES: &[Member] = &[operation("later", 1, later)];

/// The table, as the generator writes it: the operations, then the attribute.
const PROMISES: &[Member] = &[
    operation("flush", 0, flush),
    operation("read", 1, read),
    operation("measure", 1, measure),
    Member {
        name: "ready",
        length: 0,
        function: Function::Accessor {
            getter: get_ready,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    },
];

// --- The page ------------------------------------------------------------------------------------

/// The page with an object of the interface (`promises`) and its prototype (`promisesProto`). The promises that
/// `flush` made and the test did not take are dropped at the end, before the runtime.
fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let global = page.global_object();
        let (root, objects) = page.in_the_realm(|realm| {
            let prototype = prototype_object(realm, &global, None, PROMISES);
            set_world_prototype(realm, ID::TestPromises as u16, &prototype);
            let promises = MaybeUnreflectedDom::from_box(Box::new(TestPromises {
                reflector_: Reflector::new(),
            }))
            .into_root();
            let wrapper = wrap_object(&*promises, realm);
            let statics = prototype_object(realm, &global, None, STATIC_PROMISES);
            let objects = [
                ("promises", object_to_pointer(realm, &wrapper)),
                ("promisesProto", object_to_pointer(realm, &prototype)),
                ("promisesStatic", object_to_pointer(realm, &statics)),
            ];
            (promises, objects)
        });
        for (name, object) in objects {
            page.define_object(name, object);
        }
        drop(root);
        // What the tests before this one on the thread left is not this test's.
        let _ = page.take_rejections();
        test(page);
        drop(take_flushes());
    });
}

/// Runs `code` and then the jobs, and checks that `check` gives `true` after them.
#[track_caller]
fn after_the_jobs(page: &mut Page<'_>, code: &str, check: &str) {
    page.check(&format!("{code}\nreturn true;"));
    page.run_jobs();
    page.check(check);
}

// --- A promise as the result ---------------------------------------------------------------------

#[test]
fn a_promise_that_a_method_returns_settles_later_and_its_reactions_run_at_the_checkpoint() {
    with_the_interface(|page| {
        page.check(
            "globalThis.log = [];
            globalThis.p = promises.flush();
            p.then(value => log.push('fulfilled ' + value));
            return p instanceof Promise && Object.getPrototypeOf(p) === Promise.prototype;",
        );
        let [flushed] = <[PromiseRoot; 1]>::try_from(take_flushes())
            .ok()
            .expect("one flush");
        // Pending: the checkpoint runs nothing for it.
        assert_eq!(flushed.state(page.cx()), PromiseState::Pending);
        page.run_jobs();
        page.check("return log.length === 0;");
        // Resolved from Rust: the reaction is a job, which runs at the next checkpoint and not before.
        flushed.settle(page.cx(), &7, false);
        assert_eq!(flushed.state(page.cx()), PromiseState::Fulfilled);
        page.check("return log.length === 0;");
        assert!(page.pending_jobs() > 0);
        page.run_jobs();
        page.check("return log.join() === 'fulfilled 7';");
        assert_eq!(page.pending_jobs(), 0);

        // Each call makes a promise of its own; one that is rejected later reaches its handler.
        page.check(
            "globalThis.first = promises.flush(); globalThis.second = promises.flush();
            second.catch(reason => log.push('rejected ' + reason));
            return first !== second;",
        );
        let flushes = take_flushes();
        assert_eq!(flushes.len(), 2);
        flushes[1].settle(page.cx(), &"late".to_owned(), true);
        page.run_jobs();
        page.check("return log.join() === 'fulfilled 7,rejected late';");
        // It had a handler when it was rejected, so the hook was told nothing.
        assert!(page.take_rejections().is_empty());
    });
}

#[test]
fn a_getter_of_a_promise_returns_a_promise() {
    with_the_interface(|page| {
        after_the_jobs(
            page,
            "globalThis.ready = undefined; promises.ready.then(value => { ready = value; });",
            "return ready === true && promises.ready !== promises.ready;",
        );
    });
}

#[test]
fn a_promise_that_a_method_rejects_reaches_the_hook_only_if_no_handler_takes_it() {
    with_the_interface(|page| {
        // Rejected by the method, then taken by a handler: the hook is told of both, so the rejection is handled.
        after_the_jobs(
            page,
            "globalThis.reason = null; promises.measure(101).catch(r => { reason = r; });",
            "return reason === 'too big: 101';",
        );
        let log = page.take_rejections();
        assert_eq!(
            log,
            [
                Rejection {
                    operation: Operation::Reject,
                    reason: "too big: 101".to_owned(),
                },
                Rejection {
                    operation: Operation::Handle,
                    reason: "too big: 101".to_owned(),
                },
            ]
        );
        assert!(unhandled(&log).is_empty());
        // With no handler, it is an unhandled rejection.
        page.check("promises.measure(102); return true;");
        page.run_jobs();
        assert_eq!(unhandled(&page.take_rejections()), ["too big: 102"]);
        // A fulfilled one is not a rejection at all.
        after_the_jobs(
            page,
            "globalThis.size = 0; promises.measure(21).then(s => { size = s; });",
            "return size === 42;",
        );
        assert!(page.take_rejections().is_empty());
    });
}

// --- Exceptions are rejections -------------------------------------------------------------------

/// Calls `code`, which must not throw and must give a promise, and checks after the jobs that the promise was
/// rejected with a reason for which `check(reason)` is true.
#[track_caller]
fn rejects(page: &mut Page<'_>, code: &str, check: &str) {
    page.check(&format!(
        "globalThis.rejectedWith = undefined;
        const promise = {code};
        if (!(promise instanceof Promise)) {{ return false; }}
        promise.then(() => {{ rejectedWith = 'fulfilled'; }}, reason => {{ rejectedWith = reason; }});
        return true;"
    ));
    page.run_jobs();
    page.check(&format!("const reason = rejectedWith; return {check};"));
}

#[test]
fn an_error_of_the_method_is_a_rejected_promise_and_not_an_exception() {
    with_the_interface(|page| {
        // `Error::Range` is the language's `RangeError`; another error is the embedder's `DOMException`.
        rejects(
            page,
            "promises.measure(-1)",
            "reason instanceof RangeError && reason.message === '-1 is negative'",
        );
        rejects(
            page,
            "promises.measure(0)",
            "reason.name === 'NotFoundError' && reason.message === 'nothing to measure'",
        );
        // An error of the glue is a rejection too: too few arguments, and an argument that does not convert.
        rejects(
            page,
            "promises.measure()",
            "reason instanceof TypeError && reason.message === 'Not enough arguments to \"TestPromises.measure\".'",
        );
        rejects(
            page,
            "promises.read()",
            "reason instanceof TypeError && reason.message === 'Not enough arguments to \"TestPromises.read\".'",
        );
        rejects(
            page,
            "promises.measure({ valueOf() { throw new SyntaxError('no number'); } })",
            "reason instanceof SyntaxError && reason.message === 'no number'",
        );
        rejects(
            page,
            "promises.measure(Symbol('s'))",
            "reason instanceof TypeError",
        );
        // Nothing stays pending: the page goes on, and the next call is fulfilled.
        after_the_jobs(
            page,
            "globalThis.size = 0; promises.measure(3).then(s => { size = s; });",
            "return size === 6;",
        );
    });
}

#[test]
fn a_wrong_this_is_a_rejected_promise_and_not_an_exception() {
    with_the_interface(|page| {
        for (call, what) in [
            ("promisesProto.flush.call({})", "flush"),
            ("promisesProto.measure.call(undefined, 1)", "measure"),
            ("promisesProto.read.call(5, 1)", "read"),
            (
                "Object.getOwnPropertyDescriptor(promisesProto, 'ready').get.call({})",
                "ready",
            ),
        ] {
            rejects(
                page,
                call,
                &format!("reason instanceof TypeError /* {what} */"),
            );
        }
        // No promise was made for them.
        assert!(take_flushes().is_empty());
    });
}

// --- A static operation ------------------------------------------------------------------------

#[test]
fn a_static_promise_operation_returns_a_promise_and_needs_no_this() {
    with_the_interface(|page| {
        // The promise is the realm's own, fulfilled with `undefined`, and the argument got to the method.
        after_the_jobs(
            page,
            "globalThis.settled = 'pending'; promisesStatic.later('text').then(v => { settled = v; });",
            "return settled === undefined;",
        );
        assert_eq!(LATER.with(|later| later.borrow().clone()), ["text"]);
        // It does not use `this`: taken off the object, it is the same call.
        after_the_jobs(
            page,
            "const later = promisesStatic.later; globalThis.viaNothing = 'pending';
            later('again').then(v => { viaNothing = typeof v; });",
            "return viaNothing === 'undefined';",
        );
        assert_eq!(
            LATER.with(|later| later.borrow().clone()),
            ["text", "again"]
        );
    });
}

#[test]
fn a_failure_of_a_static_promise_operation_is_a_rejected_promise_and_not_an_exception() {
    with_the_interface(|page| {
        // Too few arguments: the glue's own error is the reason.
        rejects(
            page,
            "promisesStatic.later()",
            "reason instanceof TypeError && reason.message === 'Not enough arguments to \"TestPromises.later\".'",
        );
        // An argument that does not convert (a symbol is not a string), and one whose conversion throws.
        rejects(
            page,
            "promisesStatic.later(Symbol('s'))",
            "reason instanceof TypeError",
        );
        rejects(
            page,
            "promisesStatic.later({ toString() { throw new SyntaxError('no text'); } })",
            "reason instanceof SyntaxError && reason.message === 'no text'",
        );
        // The body did not run for any of them.
        assert!(LATER.with(|later| later.borrow().is_empty()));
        // Nothing stays pending, and the next call is fulfilled.
        after_the_jobs(
            page,
            "globalThis.settled = 'pending'; promisesStatic.later('ok').then(v => { settled = v; });",
            "return settled === undefined;",
        );
        assert_eq!(LATER.with(|later| later.borrow().clone()), ["ok"]);
    });
}

// --- A promise as an argument --------------------------------------------------------------------

#[test]
fn a_promise_argument_is_promise_resolve_of_the_value() {
    with_the_interface(|page| {
        // A promise of the realm's `Promise` is itself, settled or not.
        page.check(
            "const fulfilled = Promise.resolve(3), pending = new Promise(() => {});
            const rejected = Promise.reject(new Error('kept'));
            rejected.catch(() => {});
            return promises.read(fulfilled) === fulfilled && promises.read(pending) === pending &&
                promises.read(rejected) === rejected;",
        );
        // Any other value is a new promise fulfilled with it.
        after_the_jobs(
            page,
            "globalThis.got = []; const made = promises.read(5);
            made.then(v => got.push(v));
            promises.read(undefined).then(v => got.push(v));
            globalThis.isNew = made instanceof Promise;",
            "return isNew && got.length === 2 && got[0] === 5 && got[1] === undefined;",
        );
        // A thenable is followed, through a job.
        after_the_jobs(
            page,
            "globalThis.followed = undefined;
            promises.read({ then(resolve) { resolve(8); } }).then(v => { followed = v; });",
            "return followed === 8;",
        );
        // A promise of another constructor is not the realm's own: it is wrapped, and followed.
        after_the_jobs(
            page,
            "class Other extends Promise {}
            const other = Other.resolve(9);
            globalThis.wrapped = promises.read(other);
            globalThis.isOther = wrapped !== other && Object.getPrototypeOf(wrapped) === Promise.prototype;
            wrapped.then(v => { globalThis.otherValue = v; });",
            "return isOther && otherValue === 9;",
        );
    });
}
