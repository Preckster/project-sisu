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
//!
//! Not matched: `CallPolicy` and the cross-origin security check (`TargetClassMaybeCrossOrigin`,
//! `CrossOriginCallable`, which are 6e's), `[LegacyLenientThis]` (issue 13), the conversion of an exception to a
//! rejected promise (`EXCEPTION_TO_REJECTION`, issue 18), and the `JSJitInfo` that SpiderMonkey's compiler
//! reads (Boa has none).

use std::rc::Rc;

use js::context::JSContext;
use js::dom::interface::{Arguments, Context, JsResult, JsValue, native_call, value_of};
use js::dom::{
    DomObject, DomRoot, HasPrototype, MaybeUnreflectedDom, PrototypeInitializer,
    reflect_dom_object, unwrap_dom_value,
};
use js::jsval::UndefinedValue;
use js::rooted;
use js::rust::{HandleObject, MutableHandleValue};

use crate::error::throw_invalid_this;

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
    if given_proto.is_some() {
        js::boa_stub!("the wrapper of a constructor's `new.target`", "issue 11")
    }
    MaybeUnreflectedDom::from_rc(object).reflect_in(cx, global)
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
    if given_proto.is_some() {
        js::boa_stub!("the wrapper of a constructor's `new.target`", "issue 11")
    }
    reflect_dom_object(cx, object, global)
}
