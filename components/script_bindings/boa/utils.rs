// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `utils.rs` on Boa: the generic accessors of the generated glue (milestone 3, issue 9 of
//! `docs/design/boa-swap/milestone-3.md`, decision D5), written fresh over `js::dom::interface`. This is what
//! `utils.rs` includes in place of `generic_method`, `generic_getter` and `generic_setter` under `--features boa`.
//!
//! | `utils.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `generic_getter::<D, Policy, _>(cx, argc, vp)` | [`generic_getter::<T>`](generic_getter): unwraps `this` by prototype id, throws `TypeError` (`throw_invalid_this`) if it is not a `T`, roots a slot for the result, calls the body, gives the slot back as the value |
//! | `generic_setter::<D, Policy>` | [`generic_setter`]: the same, with the first argument as a handle, and `undefined` as the result |
//! | `generic_method::<D, Policy, _>` | [`generic_method`]: the same as the getter, with the arguments as handles (`js::dom::interface::Arguments`) |
//! | `generic_call`: `CallArgs::from_vp`, the `JSJitInfo`, the proto id and depth of the class | `js::dom::unwrap_dom_value`: the prototype id of the wrapper's object against the range of the interface's descendants (`derives`) |
//! | `wrap_panic` around the body | `js::dom::interface::native_call`, which also makes the `JSContext` and turns what is pending into the error that the function returns |
//! | `generic_method::<D, Policy, true>` and `generic_getter::<D, Policy, true>` (`EXCEPTION_TO_REJECTION`), and the `…_promise_wrapper` of a member that returns a promise | [`generic_promise_method`] and [`generic_promise_getter`]: the same, with a rejected promise as the result in place of every exception, by [`exception_to_promise`] (issue 18) |
//! | `exception_to_promise(cx, rval)` | [`exception_to_promise`], with a handle of `js::rust` |
//!
//! Not matched: `CallPolicy` and the cross-origin security check (`TargetClassMaybeCrossOrigin`,
//! `CrossOriginCallable`, which are 6e's), `[LegacyLenientThis]` (issue 13), `generic_static_promise_method`
//! (static members are issue 13's), and the `JSJitInfo` that SpiderMonkey's compiler reads (Boa has none).

use std::rc::Rc;

use js::context::JSContext;
use js::dom::interface::{Arguments, Context, JsResult, JsValue, native_call, value_of};
use js::dom::{
    DomObject, DomRoot, HasPrototype, MaybeUnreflectedDom, PrototypeInitializer,
    reflect_dom_object_with_proto, unwrap_dom_value,
};
use js::jsapi::ExceptionStackBehavior;
use js::jsval::{ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::{HandleObject, MutableHandleValue};

use crate::error::{throw_constructor_without_new, throw_invalid_this};
use crate::js::{
    CallOriginalPromiseReject, JS_ClearPendingException, JS_GetPendingException,
    JS_SetPendingException,
};

/// The `T` that `this` is, or `None` with the `TypeError` pending: the check that `generic_getter` and
/// `generic_method` of SpiderMonkey do first.
fn unwrap_this<T: DomObject + HasPrototype>(
    cx: &mut JSContext,
    this: &JsValue,
) -> Option<DomRoot<T>> {
    let unwrapped = unwrap_dom_value::<T>(this);
    if unwrapped.is_none() {
        throw_invalid_this(cx, T::PROTOTYPE_ID);
    }
    unwrapped
}

/// The generic getter of an interface whose DOM struct is `T`. `body` is the generated text: it converts the
/// result of the member into `rval` and returns `true`, or leaves an exception pending and returns `false`.
pub fn generic_getter<T: DomObject + HasPrototype>(
    this: &JsValue,
    _args: &[JsValue],
    context: &mut Context,
    body: impl FnOnce(&mut JSContext, &T, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let Some(this) = unwrap_this::<T>(cx, this) else {
            return JsValue::undefined();
        };
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if body(cx, &this, rval.handle_mut()) {
            value_of(rval.handle())
        } else {
            JsValue::undefined()
        }
    })
}

/// The generic setter of an interface whose DOM struct is `T`. the body reads its one argument.
pub fn generic_setter<T: DomObject + HasPrototype>(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
    body: impl FnOnce(&mut JSContext, &T, &Arguments) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let Some(this) = unwrap_this::<T>(cx, this) else {
            return;
        };
        let Some(args) = Arguments::new(cx, args, 1) else {
            return;
        };
        // A setter that returns `false` has an exception pending, and the exception is what is thrown.
        body(cx, &this, &args);
    })
    .map(|()| JsValue::undefined())
}

/// The generic method of an interface whose DOM struct is `T`. `used` is how many arguments the body reads
/// (the number of the operation's arguments).
pub fn generic_method<T: DomObject + HasPrototype>(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
    used: usize,
    body: impl FnOnce(&mut JSContext, &T, &Arguments, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let Some(this) = unwrap_this::<T>(cx, this) else {
            return JsValue::undefined();
        };
        let Some(args) = Arguments::new(cx, args, used) else {
            return JsValue::undefined();
        };
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if body(cx, &this, &args, rval.handle_mut()) {
            value_of(rval.handle())
        } else {
            JsValue::undefined()
        }
    })
}

/// The generic constructor of an interface, which every generated constructor and legacy factory function goes
/// through. Boa passes `new.target` as the `this` of a native function that is called with `new` (which
/// `interface_object` and the factory functions make constructors) and `undefined` as the `this` of one that is
/// called without it, so `this` is the `new.target` here: if it is not an object, the function was called without
/// `new`, which is a `TypeError` for every interface (`throw_constructor_without_new`). `name` is the name that the
/// message says (the interface's, or the factory function's). `used` is how many arguments the body reads.
/// `body` gets `new.target`, the arguments and a rooted slot for the result.
pub fn generic_constructor(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
    name: &str,
    used: usize,
    body: impl FnOnce(&mut JSContext, &JsValue, &Arguments, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        // `new` gives the `new.target`, an object. A call of a native function that is a constructor gets
        // `undefined` whatever `this` the caller wrote (`Foo()`, `Foo.call({})`; `native_function_call` in
        // `Preckster/boa`), so `this` is an object exactly when the function was constructed.
        if !this.is_object() {
            throw_constructor_without_new(cx, name);
            return JsValue::undefined();
        }
        let Some(args) = Arguments::new(cx, args, used) else {
            return JsValue::undefined();
        };
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if body(cx, this, &args, rval.handle_mut()) {
            value_of(rval.handle())
        } else {
            JsValue::undefined()
        }
    })
}

/// The exception that is pending, cleared and made the reason of a new promise, which is put in `rval`
/// (`exception_to_promise` of `utils.rs`, with a handle of `js::rust`). Returns false, with the exception
/// pending again, if no promise can be made; false as well if no exception is pending, or if the stand-in has
/// no value for it (a symbol or a big integer that was thrown, whose `TypeError` is then pending).
///
/// <https://searchfox.org/mozilla-central/rev/b220e40ff2ee3d10ce68e07d8a8a577d5558e2a2/dom/bindings/BindingUtils.cpp#3315>
pub fn exception_to_promise(cx: &mut JSContext, mut rval: MutableHandleValue) -> bool {
    rooted!(&in(cx) let mut exception = UndefinedValue());
    if !JS_GetPendingException(cx, exception.handle_mut()) {
        return false;
    }
    JS_ClearPendingException(cx);
    let promise = CallOriginalPromiseReject(cx, exception.handle());
    if promise.is_null() {
        // We just give up. Put the exception back.
        JS_SetPendingException(cx, exception.handle(), ExceptionStackBehavior::Capture);
        return false;
    }
    rval.set(ObjectValue(promise));
    true
}

/// What a member that returns a promise gives for an exception: a promise rejected with it, in place of the
/// exception (WebIDL: such an operation, getter or setter rejects and does not throw). Undefined, with the
/// exception still pending, if no promise can be made.
fn rejection(cx: &mut JSContext) -> JsValue {
    rooted!(&in(cx) let mut rval = UndefinedValue());
    if exception_to_promise(cx, rval.handle_mut()) {
        value_of(rval.handle())
    } else {
        JsValue::undefined()
    }
}

/// [`generic_method`] for an operation that returns a promise (SpiderMonkey's `generic_method` with
/// `EXCEPTION_TO_REJECTION`, and the `…_promise_wrapper` of `CGMethodPromiseWrapper`): a `this` that is not a
/// `T`, too few arguments, an argument that does not convert and an error of the method all give a rejected
/// promise, which is what the call returns.
pub fn generic_promise_method<T: DomObject + HasPrototype>(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
    used: usize,
    body: impl FnOnce(&mut JSContext, &T, &Arguments, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let Some(this) = unwrap_this::<T>(cx, this) else {
            return rejection(cx);
        };
        let Some(args) = Arguments::new(cx, args, used) else {
            return rejection(cx);
        };
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if body(cx, &this, &args, rval.handle_mut()) {
            value_of(rval.handle())
        } else {
            rejection(cx)
        }
    })
}

/// [`generic_getter`] for an attribute whose type is a promise (`CGGetterPromiseWrapper`): a `this` that is
/// not a `T` and an error of the getter give a rejected promise.
pub fn generic_promise_getter<T: DomObject + HasPrototype>(
    this: &JsValue,
    _args: &[JsValue],
    context: &mut Context,
    body: impl FnOnce(&mut JSContext, &T, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let Some(this) = unwrap_this::<T>(cx, this) else {
            return rejection(cx);
        };
        rooted!(&in(cx) let mut rval = UndefinedValue());
        if body(cx, &this, rval.handle_mut()) {
            value_of(rval.handle())
        } else {
            rejection(cx)
        }
    })
}

/// The same as [`wrap_dom_object`], for an interface whose objects are reference-counted (`weakReferenceable`).
///
/// # Safety
/// As for [`wrap_dom_object`]; `object` must be the only owner.
pub unsafe fn wrap_dom_rc<T>(
    cx: &mut JSContext,
    global: HandleObject,
    given_proto: Option<HandleObject>,
    object: Rc<T>,
) -> DomRoot<T>
where
    T: DomObject + HasPrototype + PrototypeInitializer,
{
    MaybeUnreflectedDom::from_rc(object).reflect_in_with_proto(cx, global, given_proto)
}

/// What the generated `Wrap` of a concrete interface does: makes the wrapper of the page world in the realm of
/// `global`, which must be the wrapper of a global object of that world, and returns the object as a root. This
/// is SpiderMonkey's `crate::wrap::wrap`, less the class, the proxy handler and the unforgeable members (issues
/// 11, 20 and 16).
///
/// # Safety
/// `global` must be reflected, and `object` must be a box of a DOM struct that nothing else points at (what
/// `Box::new(Node::new(..))` is).
pub unsafe fn wrap_dom_object<T>(
    cx: &mut JSContext,
    global: HandleObject,
    given_proto: Option<HandleObject>,
    object: Box<T>,
) -> DomRoot<T>
where
    T: DomObject + HasPrototype + PrototypeInitializer,
{
    reflect_dom_object_with_proto(cx, object, global, given_proto)
}
