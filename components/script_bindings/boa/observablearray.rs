// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `observablearray.rs` on Boa: what the generated glue of an attribute of type `ObservableArray<T>` calls
//! (milestone 3, issue 20 of `docs/design/boa-swap/milestone-3.md`, decision D6). `lib.rs` includes this file in
//! place of `observablearray.rs` under `--features boa`. The design is in
//! `docs/design/boa-swap/observable-arrays.md`.
//!
//! SpiderMonkey's file is 666 lines of proxy traps over reserved slots (the owner, and a second `Array` that is
//! the backing list), 42 of its 54 names were not on Boa. The traps are the library's here (`js::dom::
//! observable_array`: WebIDL's observable array exotic object, once, over the two algorithms of the attribute),
//! and what remains is what is to the attribute what `generic_getter` and `generic_setter` of `utils.rs` are to an
//! ordinary one.
//!
//! | `observablearray.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `ObservableArrayProxyHandlerConfig` (`on_delete_item`, `set_indexed_value`) | `js::dom::observable_array::ObservableArrayOperations` (`on_delete`, `on_set`), a table that the generator writes for each attribute (`BindingTables::<D>::OBSERVABLE_…`) |
//! | `create_proxy_handler`, `new_proxy_object`, `get_or_create_proxy_object`, `OBSERVABLE_ARRAY_BACKING_LIST_OBJECT_SLOT` | `js::dom::observable_array::observable_array`: the handler (with the backing list) and the proxy of an object's attribute, made when it is first read and kept in a `WeakMap` of the world; nothing is made when the interface's objects are |
//! | `OBSERVABLE_ARRAY_OWNER_SLOT`, `clear_owner_slot` (the finalizer of the owner clears the pointer) | none: the handler holds the owner, which the collector traces |
//! | `set_length(proxy, 0)` and `JS_SetElement` for each item (the setter) | `js::dom::observable_array::assign`, by [`generic_observable_setter`] |
//! | the eight traps, `set_length_from_value`, `get_backing_list_object` | `js::dom::observable_array`'s traps, with the standard's `RangeError` for a length that is not a `ToUint32` of itself, and the stored value that the conversion made |
//!
//! The four functions here unwrap the owner to the interface's DOM struct (a `TypeError` if it is not one, which
//! only a hand-made call can meet), make the `JSContext` and run the body under `wrap_panic`
//! (`js::dom::interface::native_call`), root what crosses, and hand the answer to the library. Each body is the
//! generated text of the attribute's own conversion and call, as `CGObservableArrayProxyHandler_callback`
//! writes them for SpiderMonkey.

use js::context::JSContext;
use js::dom::interface::{Arguments, Context, JsObject, JsResult, JsValue, native_call, value_of};
use js::dom::observable_array::{ObservableArrayOperations, assign, observable_array};
use js::dom::{DomObject, DomRoot, HasPrototype, unwrap_dom, unwrap_dom_value};
use js::jsval::UndefinedValue;
use js::rooted;
use js::rust::{HandleValue, MutableHandleValue};

use crate::error::throw_invalid_this;

/// The object that `this` is, if it is a `T`; or `None` with the `TypeError` pending.
fn owner_of<T: DomObject + HasPrototype>(cx: &mut JSContext, this: &JsValue) -> Option<JsObject> {
    if unwrap_dom_value::<T>(this).is_none() {
        throw_invalid_this(cx, T::PROTOTYPE_ID);
        return None;
    }
    this.as_object()
}

/// The `T` that the owner of an array is, or `None` with the `TypeError` pending.
fn unwrap_owner<T: DomObject + HasPrototype>(
    cx: &mut JSContext,
    owner: &JsObject,
) -> Option<DomRoot<T>> {
    let unwrapped = unwrap_dom::<T>(owner);
    if unwrapped.is_none() {
        throw_invalid_this(cx, T::PROTOTYPE_ID);
    }
    unwrapped
}

/// The getter of an attribute of an observable array type, on an interface whose DOM struct is `T`: the array of
/// the object that `this` is, the same object each time (SpiderMonkey's `get_or_create_proxy_object`).
pub fn generic_observable_getter<T: DomObject + HasPrototype>(
    this: &JsValue,
    context: &mut Context,
    ops: &'static ObservableArrayOperations,
) -> JsResult<JsValue> {
    let owner = native_call(context, |cx| owner_of::<T>(cx, this))?;
    match owner {
        Some(owner) => Ok(observable_array(context, &owner, ops)?.into()),
        None => Ok(JsValue::undefined()),
    }
}

/// The setter of an attribute of an observable array type: `body` converts the one argument (the sequence that
/// script assigned) and puts each item, as the value that script sees, in `values`, or leaves an exception pending
/// and returns `false`. The array is then emptied (the delete steps run on each item, last first) and each value
/// is set at the end (the set steps run on each).
pub fn generic_observable_setter<T: DomObject + HasPrototype>(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
    ops: &'static ObservableArrayOperations,
    body: impl FnOnce(&mut JSContext, &T, &Arguments, &mut Vec<JsValue>) -> bool,
) -> JsResult<JsValue> {
    let converted = native_call(context, |cx| {
        let owner = owner_of::<T>(cx, this)?;
        let this = unwrap_dom::<T>(&owner)?;
        let args = Arguments::new(cx, args, 1)?;
        let mut values = Vec::new();
        // A setter that returns `false` has an exception pending, and the exception is what is thrown.
        body(cx, &this, &args, &mut values).then_some((owner, values))
    })?;
    if let Some((owner, values)) = converted {
        assign(context, &owner, ops, &values)?;
    }
    Ok(JsValue::undefined())
}

/// *Set an indexed value* of an attribute, on an interface whose DOM struct is `T`: `body` is given the value that
/// script gave, the value that the array holds at that index now if there is one, and a slot for the value that
/// the list is to hold. It converts the value, runs the delete steps on the old one and the set steps on the new
/// one (the generated text), and returns `false` with an exception pending if it cannot.
pub fn generic_observable_set<T: DomObject + HasPrototype>(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    replaced: Option<&JsValue>,
    body: impl FnOnce(&mut JSContext, &T, HandleValue, Option<HandleValue>, MutableHandleValue) -> bool,
) -> JsResult<JsValue> {
    native_call(context, |cx| {
        let this = unwrap_owner::<T>(cx, owner)?;
        let mut values = vec![value.clone()];
        values.extend(replaced.cloned());
        let arguments = Arguments::new(cx, &values, values.len())?;
        rooted!(&in(cx) let mut stored = UndefinedValue());
        let old = replaced.map(|_| arguments.get(1));
        body(cx, &this, arguments.get(0), old, stored.handle_mut())
            .then(|| value_of(stored.handle()))
    })
    .map(Option::unwrap_or_default)
}

/// *Delete an indexed value* of an attribute, on an interface whose DOM struct is `T`: `body` converts the value
/// that the list holds and runs the steps, and returns `false` with an exception pending if it cannot.
pub fn generic_observable_delete<T: DomObject + HasPrototype>(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    body: impl FnOnce(&mut JSContext, &T, HandleValue) -> bool,
) -> JsResult<()> {
    native_call(context, |cx| {
        let Some(this) = unwrap_owner::<T>(cx, owner) else {
            return;
        };
        let Some(arguments) = Arguments::new(cx, std::slice::from_ref(value), 1) else {
            return;
        };
        body(cx, &this, arguments.get(0));
    })
}
