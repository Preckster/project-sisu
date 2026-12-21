// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Boa's rejection hook tells the host, with the promises (`js::rust::rejections`, issue 8 of
//! `docs/design/boa-swap/milestone-4.md`): the stand-in's counterpart of `SetPromiseRejectionTrackerCallback`,
//! which `script`'s `boa/promise` reads at the end of each microtask checkpoint. Boa only: SpiderMonkey calls the
//! host's function at once and has no such names.
//!
//! A promise that is rejected with no handler is told as `Unhandled`; one that gets a handler after it was
//! rejected, by script (`catch`), by `AddPromiseReactions` or by `SetAnyPromiseIsHandled`, as `Handled`; both in
//! the order they happened, and the promises are kept alive until they are taken, with nothing else holding them.

#![cfg(feature = "boa")]

use std::ffi::CString;
use std::ptr;

use js::context::JSContext;
use js::jsapi::{CallArgs, JS_GetFunctionObject, JSObject, PromiseRejectionHandlingState};
use js::jsval::{Int32Value, UndefinedValue};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{
    AddPromiseReactions, GetPromiseIsHandled, JS_NewFunction, NewPromiseObject, RejectPromise,
    SetAnyPromiseIsHandled,
};
use js::rust::{CompileOptionsWrapper, HandleObject, evaluate_script, rejections};

fn do_nothing(_cx: &mut JSContext, _args: CallArgs) -> bool {
    true
}

fn evaluate(cx: &mut JSContext, global: HandleObject, code: &str) {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("promise_rejections").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code} throws"
    );
}

/// A promise that `NewPromiseObject` made, rejected with `reason`, rooted by the caller.
fn rejected(cx: &mut JSContext, reason: i32) -> *mut JSObject {
    // SAFETY: a live context and rooted values; the result is rooted by the caller before anything allocates.
    unsafe {
        rooted!(&in(cx) let no_executor = ptr::null_mut::<JSObject>());
        rooted!(&in(cx) let promise = NewPromiseObject(cx, no_executor.handle()));
        rooted!(&in(cx) let reason = Int32Value(reason));
        assert!(RejectPromise(cx, promise.handle(), reason.handle()));
        promise.get()
    }
}

fn rejections_are_told(cx: &mut JSContext) {
    let current_global = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current_global);

    // Nothing is kept before the host asks, and nothing is told while nothing happened.
    assert!(rejections::take(cx).is_empty());
    rejections::track(cx);
    assert!(rejections::take(cx).is_empty());

    // Rejected with no handler: told as unhandled, in order, and the promises are alive.
    rooted!(&in(cx) let first = rejected(cx, 1));
    rooted!(&in(cx) let second = rejected(cx, 2));
    let told = rejections::take(cx);
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].0.get(), first.get());
    assert_eq!(told[0].1, PromiseRejectionHandlingState::Unhandled);
    assert_eq!(told[1].0.get(), second.get());
    assert_eq!(told[1].1, PromiseRejectionHandlingState::Unhandled);
    assert!(
        rejections::take(cx).is_empty(),
        "what was taken is not told again"
    );

    // SAFETY: a live context and rooted values.
    unsafe {
        // `SetAnyPromiseIsHandled` on one that is rejected and unhandled: told as handled, once.
        assert!(!GetPromiseIsHandled(first.handle()));
        assert!(SetAnyPromiseIsHandled(cx, first.handle()));
        assert!(SetAnyPromiseIsHandled(cx, first.handle()));
        assert!(GetPromiseIsHandled(first.handle()));
        let told = rejections::take(cx);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].0.get(), first.get());
        assert_eq!(told[0].1, PromiseRejectionHandlingState::Handled);

        // `AddPromiseReactions` on the other: the engine tells the host, which is the same word.
        rooted!(&in(cx) let reaction = JS_GetFunctionObject(JS_NewFunction(
            cx,
            Some(do_nothing),
            1,
            0,
            c"reaction".as_ptr(),
        )));
        assert!(AddPromiseReactions(
            cx,
            second.handle(),
            reaction.handle(),
            reaction.handle()
        ));
        assert!(GetPromiseIsHandled(second.handle()));
        let told = rejections::take(cx);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].0.get(), second.get());
        assert_eq!(told[0].1, PromiseRejectionHandlingState::Handled);

        // Script: a promise that is rejected with no handler is told as unhandled, and when script handles it,
        // as handled.
    }
    evaluate(cx, global.handle(), "globalThis.lost = Promise.reject(3);");
    let told = rejections::take(cx);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, PromiseRejectionHandlingState::Unhandled);
    let lost = told[0].0.get();
    evaluate(cx, global.handle(), "lost.catch(() => {});");
    let told = rejections::take(cx);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0.get(), lost);
    assert_eq!(told[0].1, PromiseRejectionHandlingState::Handled);
    // SAFETY: the promise is alive: the global holds it.
    unsafe {
        rooted!(&in(cx) let lost = lost);
        assert!(GetPromiseIsHandled(lost.handle()));
    }

    // A promise that is rejected and that nothing else holds is kept until it is taken, however much is
    // allocated meanwhile (`gc-stress` runs the collector at every allocation).
    evaluate(cx, global.handle(), "Promise.reject(4);");
    evaluate(
        cx,
        global.handle(),
        "(() => { let all = []; for (let i = 0; i < 2000; i++) all.push({ i }); return all.length; })()",
    );
    let told = rejections::take(cx);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, PromiseRejectionHandlingState::Unhandled);
    // SAFETY: the slot roots the promise.
    unsafe {
        rooted!(&in(cx) let kept = told[0].0.get());
        assert!(!GetPromiseIsHandled(kept.handle()));
    }
}

#[test]
fn the_host_is_told_of_rejected_promises_with_the_promises() {
    preck_js_check::run(rejections_are_told);
}
