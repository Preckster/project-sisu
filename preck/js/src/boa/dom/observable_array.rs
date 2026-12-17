// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Observable arrays: the object that script sees for an attribute of type `ObservableArray<T>` (milestone 3,
//! issue 20 of `docs/design/boa-swap/milestone-3.md`; the one such attribute in the browser is
//! `adoptedStyleSheets` of `Document` and `ShadowRoot`). The design is in
//! `docs/design/boa-swap/observable-arrays.md`.
//!
//! # What script sees
//!
//! WebIDL's *observable array exotic object* (<https://webidl.spec.whatwg.org/#js-observable-array>): a `Proxy`
//! whose target is an `Array` (so `Array.isArray` is true and every method of `Array.prototype` works on it),
//! whose handler has the eight traps below, and whose **backing list** is a list that the handler holds. The
//! traps do what the standard says and, for what is not an index or `length`, hand the work to the target (so
//! `list.foo = 1` puts `foo` on the target, as for any array).
//!
//! - **One handler for each array.** It is an ordinary object with the interface's [`ObservableArrayOperations`],
//!   the backing list and the owner (the object that script sees, whose attribute this is) as its Rust data, and
//!   a prototype that the world makes once and that has the eight traps as its properties: a proxy calls a trap
//!   with the handler as `this`, so the one function serves every array and finds its list in `this`. The
//!   prototype has no prototype, so a function that script puts on `Object.prototype` is not a trap.
//! - **The backing list holds what script gave,** after the conversion to the element type has run and has said
//!   what the value is (the glue's set steps return it): an object of the DOM stays the same object. It is a
//!   Rust `Vec` of values that the handler traces; no property of any object is the list.
//! - **The array of an object is made when the attribute is first read** and kept in a `WeakMap` of the world, one
//!   for each attribute, keyed by the object that script sees (the proxy, for an interface that is a proxy):
//!   `document.adoptedStyleSheets === document.adoptedStyleSheets`, and the array lives while its owner does.
//!   The standard makes it when the interface's properties are defined; nobody can tell the difference. The
//!   handler holds its owner, the owner's entry holds the array, and the map is an ephemeron, so the three are
//!   collected together (`dom_observable_arrays.rs` tests it, with and without `gc-stress`).
//!
//! # What the interface says
//!
//! The two algorithms of the attribute (WebIDL's *set an indexed value* and *delete an indexed value*) are
//! functions that the binding generator writes ([`OnSet`] and [`OnDelete`]): each unwraps the owner, converts the
//! value to the element type (a `TypeError` if it is not one) and calls the interface's `OnSet…` or `OnDelete…`.
//! The set steps return the value to keep in the list, which is the converted value as script sees it.
//!
//! # Where this is not SpiderMonkey's
//!
//! SpiderMonkey keeps the list in a second `Array` of a reserved slot and the owner as a raw pointer that the
//! owner's finalizer clears (`clear_owner_slot`). Neither is needed here: the list is the handler's, and the
//! owner is a handle that the collector traces. The cost is that an array that script keeps alive keeps its
//! owner alive.

use boa_engine::native_function::{NativeFunction, NativeFunctionPointer};
use boa_engine::object::builtins::{JsArray, JsWeakMap};
use boa_engine::object::{FunctionObjectBuilder, JsObject, ObjectInitializer};
use boa_engine::property::{PropertyDescriptor, PropertyKey};
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, js_string};
use boa_gc::{Finalize, GcRefCell, Trace};

use super::proxy::{descriptor_object, key_value, reflect_of};
use super::world::{ObservableCache, WorldData};

/// *Set an indexed value*, as the binding generator writes it for one attribute: given the owner, the value that
/// script gave, the index, and the value that the array holds at that index now (if it holds one: the algorithm
/// of a replacement deletes it first), it converts the value to the element type, runs the *delete an indexed
/// value* steps on the old one, runs the *set an indexed value* steps on the new one, and returns the value that
/// the list is to hold.
///
/// # Errors
/// A `TypeError` for a value that is not of the element type, and what the steps throw. The list is not changed.
pub type OnSet = fn(&mut Context, &JsObject, &JsValue, u32, Option<&JsValue>) -> JsResult<JsValue>;

/// *Delete an indexed value*, as the binding generator writes it: given the owner, the value that the list holds
/// and the index, it converts the value back to the element type and runs the attribute's steps.
///
/// # Errors
/// What the steps throw. The list is not changed.
pub type OnDelete = fn(&mut Context, &JsObject, &JsValue, u32) -> JsResult<()>;

/// What an interface says about one observable array attribute: the two algorithms and which attribute it is
/// (`BindingTables::<D>::OBSERVABLE_ARRAYS`). `prototype_id` and `index` (the position among the interface's
/// observable array attributes) are the key of the world's cache of the attribute's arrays.
pub struct ObservableArrayOperations {
    pub prototype_id: u16,
    pub index: u16,
    pub on_set: OnSet,
    pub on_delete: OnDelete,
}

/// The handler of one array: its Rust data.
#[derive(Trace, Finalize, boa_engine::JsData)]
struct ArrayData {
    /// The object whose attribute this is, as script sees it.
    owner: JsObject,
    /// WebIDL's `[[BackingList]]`.
    backing: GcRefCell<Vec<JsValue>>,
    #[unsafe_ignore_trace]
    ops: &'static ObservableArrayOperations,
}

/// A handler, read out of the `this` of a trap.
struct Handler {
    owner: JsObject,
    ops: &'static ObservableArrayOperations,
    object: JsObject,
}

fn not_a_handler() -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message("not the handler of an observable array")
        .into()
}

impl Handler {
    fn of(this: &JsValue) -> JsResult<Handler> {
        let object = this.as_object().ok_or_else(not_a_handler)?;
        let (owner, ops) = {
            let data = object
                .downcast_ref::<ArrayData>()
                .ok_or_else(not_a_handler)?;
            (data.owner.clone(), data.ops)
        };
        Ok(Handler { owner, ops, object })
    }

    fn with_backing<R>(&self, f: impl FnOnce(&mut Vec<JsValue>) -> R) -> R {
        let data = self
            .object
            .downcast_ref::<ArrayData>()
            .expect("a handler has its data");
        f(&mut data.backing.borrow_mut())
    }

    fn len(&self) -> u32 {
        self.with_backing(|list| list.len() as u32)
    }

    fn item(&self, index: u32) -> Option<JsValue> {
        self.with_backing(|list| list.get(index as usize).cloned())
    }
}

fn is_length(key: &PropertyKey) -> bool {
    matches!(key, PropertyKey::String(name) if *name == js_string!("length"))
}

/// The index that a key is, if it is an array index.
fn index_of(key: &PropertyKey) -> Option<u32> {
    match key {
        PropertyKey::Index(index) => Some(index.get()),
        _ => None,
    }
}

fn key_of(args: &[JsValue], context: &mut Context) -> JsResult<PropertyKey> {
    args.get(1)
        .cloned()
        .unwrap_or_default()
        .to_property_key(context)
}

fn target_of(args: &[JsValue]) -> JsObject {
    args.first()
        .and_then(JsValue::as_object)
        .expect("the target of a trap is an object")
}

// --- The two abstract operations of the standard --------------------------------------------------

/// *Set the length*: `new_len` is what script gave. A length that is not the same number as its `ToUint32` is a
/// `RangeError`; one above the length of the list is refused (`false`); a smaller one runs the delete steps on
/// each item that goes, last first.
fn set_length(handler: &Handler, context: &mut Context, new_len: &JsValue) -> JsResult<bool> {
    let uint32 = new_len.to_u32(context)?;
    let number = new_len.to_number(context)?;
    if f64::from(uint32) != number {
        return Err(JsNativeError::range()
            .with_message("invalid observable array length")
            .into());
    }
    if uint32 > handler.len() {
        return Ok(false);
    }
    // The steps may run script that changes the list, so the length is read again each time round.
    loop {
        let len = handler.len();
        if len <= uint32 {
            return Ok(true);
        }
        let index = len - 1;
        let value = handler.item(index).expect("an index below the length");
        (handler.ops.on_delete)(context, &handler.owner, &value, index)?;
        // What goes is the last item, as it was when its steps ran, unless the steps changed the list.
        handler.with_backing(|list| {
            if list.len() as u32 == len {
                list.pop();
            }
        });
    }
}

/// *Set the indexed value*: an index above the end is refused (`false`); the steps of the interface convert the
/// value, delete the old item if there is one and set the new, and the list then holds what they return.
fn set_indexed_value(
    handler: &Handler,
    context: &mut Context,
    index: u32,
    value: &JsValue,
) -> JsResult<bool> {
    let old_len = handler.len();
    if index > old_len {
        return Ok(false);
    }
    let replaced = if index < old_len {
        handler.item(index)
    } else {
        None
    };
    let stored = (handler.ops.on_set)(context, &handler.owner, value, index, replaced.as_ref())?;
    // The steps may have run script that changed the list: a place that is not there any more is the end.
    handler.with_backing(|list| match list.get_mut(index as usize) {
        Some(place) => *place = stored,
        None => list.push(stored),
    });
    Ok(true)
}

// --- The traps ---------------------------------------------------------------------------------------

/// `defineProperty`: `length` and an index take a data descriptor that does not change what the array is (not
/// configurable, enumerable only for an index, writable), and a value of it is the new length or the indexed
/// value; anything else is defined on the target.
fn define_property(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    let descriptor_object = args.get(2).cloned().unwrap_or_default();
    let descriptor = descriptor_object.to_property_descriptor(context)?;
    if is_length(&key) {
        if descriptor.is_accessor_descriptor() ||
            descriptor.configurable() == Some(true) ||
            descriptor.enumerable() == Some(true) ||
            descriptor.writable() == Some(false)
        {
            return Ok(false.into());
        }
        return match descriptor.value() {
            Some(value) => Ok(set_length(&handler, context, value)?.into()),
            None => Ok(true.into()),
        };
    }
    if let Some(index) = index_of(&key) {
        if descriptor.is_accessor_descriptor() ||
            descriptor.configurable() == Some(false) ||
            descriptor.enumerable() == Some(false) ||
            descriptor.writable() == Some(false)
        {
            return Ok(false.into());
        }
        return match descriptor.value() {
            Some(value) => Ok(set_indexed_value(&handler, context, index, value)?.into()),
            None => Ok(true.into()),
        };
    }
    let reflect = reflect_of(context);
    reflect.define_property.call(
        &JsValue::undefined(),
        &[target.into(), key_value(&key), descriptor_object],
        context,
    )
}

/// `deleteProperty`: `length` cannot be deleted, an index only if it is the last, and then the delete steps run;
/// anything else is deleted from the target.
fn delete_property(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    if is_length(&key) {
        return Ok(false.into());
    }
    if let Some(index) = index_of(&key) {
        let len = handler.len();
        if len == 0 || index != len - 1 {
            return Ok(false.into());
        }
        let value = handler.item(index).expect("the last index");
        (handler.ops.on_delete)(context, &handler.owner, &value, index)?;
        handler.with_backing(|list| {
            if list.len() as u32 == len {
                list.pop();
            }
        });
        return Ok(true.into());
    }
    let reflect = reflect_of(context);
    reflect.delete_property.call(
        &JsValue::undefined(),
        &[target.into(), key_value(&key)],
        context,
    )
}

/// `get`: the length, the item at an index (`undefined` past the end), and for anything else the target's own
/// and inherited properties, with the receiver that the caller gave.
fn get(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    if is_length(&key) {
        return Ok(handler.len().into());
    }
    if let Some(index) = index_of(&key) {
        return Ok(handler.item(index).unwrap_or_default());
    }
    let receiver = args.get(2).cloned().unwrap_or_default();
    let reflect = reflect_of(context);
    reflect.get.call(
        &JsValue::undefined(),
        &[target.into(), key_value(&key), receiver],
        context,
    )
}

/// `getOwnPropertyDescriptor`: `length` is writable and neither enumerable nor configurable; an item is a
/// writable, enumerable, configurable data property; the target has the rest.
fn get_own_property_descriptor(
    this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    if is_length(&key) {
        let descriptor = PropertyDescriptor::builder()
            .value(handler.len())
            .writable(true)
            .enumerable(false)
            .configurable(false)
            .build();
        return Ok(descriptor_object(context, &descriptor).into());
    }
    if let Some(index) = index_of(&key) {
        let Some(value) = handler.item(index) else {
            return Ok(JsValue::undefined());
        };
        let descriptor = PropertyDescriptor::builder()
            .value(value)
            .writable(true)
            .enumerable(true)
            .configurable(true)
            .build();
        return Ok(descriptor_object(context, &descriptor).into());
    }
    let own = target.borrow().properties().get(&key);
    Ok(match own {
        Some(descriptor) => descriptor_object(context, &descriptor).into(),
        None => JsValue::undefined(),
    })
}

/// `has`: `length`, an index below the length, and what the target has.
fn has(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    if is_length(&key) {
        return Ok(true.into());
    }
    if let Some(index) = index_of(&key) {
        return Ok((index < handler.len()).into());
    }
    Ok(target.has_property(key, context)?.into())
}

/// `ownKeys`: the indices below the length, ascending, then the target's own keys (`length` and what script put
/// on the array).
fn own_keys(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let mut keys: Vec<JsValue> = (0..handler.len())
        .map(|index| JsString::from(index.to_string()).into())
        .collect();
    for key in target.own_property_keys(context)? {
        keys.push(key_value(&key));
    }
    Ok(JsArray::from_iter(keys, context).into())
}

/// `preventExtensions`: always `false`, so that `Object.preventExtensions`, `Object.seal` and `Object.freeze`
/// throw `TypeError` on an observable array.
fn prevent_extensions(_: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    Ok(false.into())
}

/// `set`: the length, the item at an index (whatever the receiver is), and for anything else the ordinary
/// algorithm on the target with the receiver that the caller gave.
fn set(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let handler = Handler::of(this)?;
    let target = target_of(args);
    let key = key_of(args, context)?;
    let value = args.get(2).cloned().unwrap_or_default();
    if is_length(&key) {
        return Ok(set_length(&handler, context, &value)?.into());
    }
    if let Some(index) = index_of(&key) {
        return Ok(set_indexed_value(&handler, context, index, &value)?.into());
    }
    let receiver = args.get(3).cloned().unwrap_or_default();
    let reflect = reflect_of(context);
    reflect.set.call(
        &JsValue::undefined(),
        &[target.into(), key_value(&key), value, receiver],
        context,
    )
}

// --- The arrays of a world ---------------------------------------------------------------------------

/// The object that every handler of the world has as its prototype: the eight traps, made in the realm of the
/// world, and nothing else (no prototype of its own).
fn make_traps(context: &mut Context) -> JsObject {
    let realm = context.realm().clone();
    let traps = JsObject::with_null_proto();
    let rows: [(JsString, usize, NativeFunctionPointer); 8] = [
        (js_string!("get"), 3, get),
        (js_string!("set"), 4, set),
        (js_string!("has"), 2, has),
        (
            js_string!("getOwnPropertyDescriptor"),
            2,
            get_own_property_descriptor,
        ),
        (js_string!("defineProperty"), 3, define_property),
        (js_string!("deleteProperty"), 2, delete_property),
        (js_string!("ownKeys"), 1, own_keys),
        (js_string!("preventExtensions"), 1, prevent_extensions),
    ];
    for (name, length, function) in rows {
        let function = FunctionObjectBuilder::new(&realm, NativeFunction::from_fn_ptr(function))
            .length(length)
            .build();
        traps
            .create_data_property_or_throw(name, function, context)
            .expect("a new object takes properties");
    }
    traps
}

/// What the world has for `ops`: the traps, and the cache of the attribute. Made when missing.
fn world_parts(context: &mut Context, ops: &ObservableArrayOperations) -> (JsObject, JsWeakMap) {
    let key = (ops.prototype_id, ops.index);
    let found = {
        let host = context.realm().host_defined();
        let world = host
            .get::<WorldData>()
            .expect("an observable array is made in a world's realm");
        let observables = world.observables.borrow();
        let cache = observables
            .caches
            .iter()
            .find(|row| row.key == key)
            .map(|row| row.map.clone());
        (observables.traps.clone(), cache)
    };
    let traps = match found.0 {
        Some(traps) => traps,
        None => {
            let traps = make_traps(context);
            let host = context.realm().host_defined();
            let world = host
                .get::<WorldData>()
                .expect("an observable array is made in a world's realm");
            world.observables.borrow_mut().traps = Some(traps.clone());
            traps
        },
    };
    let cache = match found.1 {
        Some(cache) => cache,
        None => {
            let map = JsWeakMap::new(context);
            let host = context.realm().host_defined();
            let world = host
                .get::<WorldData>()
                .expect("an observable array is made in a world's realm");
            world.observables.borrow_mut().caches.push(ObservableCache {
                key,
                map: map.clone(),
            });
            map
        },
    };
    (traps, cache)
}

/// The observable array that the attribute `ops` of `owner` is: the same object each time it is asked for, made
/// when it is first. `owner` is the object that script sees (for an interface with indexed or named properties,
/// the proxy); it must be an object of the interface of the attribute, which the caller has checked.
///
/// # Errors
/// None that script can cause; the `Result` is the engine's.
///
/// # Panics
/// If the current realm is not a world.
pub fn observable_array(
    context: &mut Context,
    owner: &JsObject,
    ops: &'static ObservableArrayOperations,
) -> JsResult<JsObject> {
    let (traps, cache) = world_parts(context, ops);
    if let Some(array) = cache.get(owner, context)?.as_object() {
        return Ok(array);
    }
    let target: JsObject = JsArray::new(context)?.into();
    let handler = ObjectInitializer::with_native_data_and_proto(
        ArrayData {
            owner: owner.clone(),
            backing: GcRefCell::new(Vec::new()),
            ops,
        },
        traps,
        context,
    )
    .build();
    let constructor = context.intrinsics().constructors().proxy().constructor();
    let array = constructor.construct(&[target.into(), handler.into()], None, context)?;
    cache.set(owner, array.clone().into(), context)?;
    Ok(array)
}

/// What assigning to the attribute does (the setter of an attribute of an observable array type): the array is
/// emptied (the delete steps run on each item, last first) and then each new value is set at the end (the set
/// steps run on each). `values` are what the glue has converted from the sequence that script assigned.
///
/// # Errors
/// What the steps throw: the array keeps what was done before.
pub fn assign(
    context: &mut Context,
    owner: &JsObject,
    ops: &'static ObservableArrayOperations,
    values: &[JsValue],
) -> JsResult<()> {
    let array = observable_array(context, owner, ops)?;
    array.set(js_string!("length"), 0, true, context)?;
    for (index, value) in values.iter().enumerate() {
        array.set(index as u32, value.clone(), true, context)?;
    }
    Ok(())
}
