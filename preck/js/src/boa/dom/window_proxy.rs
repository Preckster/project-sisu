// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `WindowProxy` of a window on Boa: decision D3 of `docs/design/boa-swap/milestone-5.md`.
//!
//! It is Boa's `Proxy` of an empty object. The empty object's data says which `Window`'s global object the proxy
//! forwards to now, so that a navigation can change that while the proxy keeps its identity. It is the `this`
//! and the `globalThis` of the window's realm, and every value that would be the global object of a `Window` is
//! the proxy instead ([`outer_object`]; SpiderMonkey's `ToWindowProxyIfWindow`), also the `this` of a getter or
//! setter of script that a name alone reaches (our fork's topic `global-accessor-this`), so that script holds no
//! global object of a window. The getters and setters of the DOM get the global object there (`dom::interface`),
//! so that a page that was left reads its own window by a name alone.
//!
//! **It is the boundary between origins.** Every trap, and every generated member that is called on a window
//! ([`check_window_access`]), first asks whether the realm that is current may reach the window: the realm of the
//! global itself may, and any other realm when the host's check ([`set_window_access_check`]) says so. With no
//! check set, no other realm may. The traps are functions that run in the realm of their caller
//! (`FunctionObjectBuilder::in_callers_realm`, our fork's topic `caller-realm`): that realm is the one that asks.
//!
//! So the host must not ask from the window's own realm on behalf of another page. `AutoRealm::new` and
//! `EnterRealm` do not enter the realm of a window proxy that the current realm may not reach, and a callback
//! interface object that is a window proxy is called in the realm of whoever gave it
//! (`script_bindings::callback`), as SpiderMonkey's wrapper is in that page's compartment.
//!
//! **The host follows a window proxy only after the check**, also where script gives one as an argument of an
//! interface type (`unwrap_dom_of_script`): the conversion fails for a window that may not be reached, and script
//! gets a `TypeError`.
//!
//! **A `Location` is checked the same way** (issue 3 of milestone 5). Its object is a `Proxy` of its ordinary
//! wrapper ([`create_window_checked_handler`]), with the same traps: each asks whether the realm that is current may
//! reach the window in whose realm the `Location` was made, and then forwards to the wrapper. HTML's
//! `[[SetPrototypeOf]]`, `[[IsExtensible]]` and `[[PreventExtensions]]` of a `Location` are those of a window proxy.
//! Which document a `Location` stands for after a navigation is its members' own question (`location.rs` of
//! `script`, which asks for the entry settings object's origin).
//!
//! Script that a `Window` may not be reached from gets a `SecurityError` for every operation. The members that
//! another origin may reach (`postMessage`, `closed` and so on) stay 6e's. What 6e must keep, each with the test
//! that it needs:
//!
//! - The members are made in the realm of the page that asks, never in the asked one; the host's own calls too
//!   (above). `other.close` is a function of the asking realm.
//! - They are kept for each pair of realms: `other.close === other.close`.
//! - Arguments are converted and exceptions made in the asking realm (`postMessage`'s message and transfer list).
//! - `then`, `@@toStringTag`, `@@hasInstance` and `@@isConcatSpreadable` give `undefined`
//!   (`CrossOriginPropertyFallback`): `Promise.resolve(other)` fulfils. Today it rejects.
//! - `[[GetPrototypeOf]]` gives `null`, `[[SetPrototypeOf]]` is `SetImmutablePrototype`, `[[IsExtensible]]` gives
//!   `true` and `[[PreventExtensions]]` `false`, none with a `SecurityError`: `Object.getPrototypeOf(other) === null`.
//! - `ownKeys` is `CrossOriginOwnPropertyKeys` (the frame indices, the members, the three symbols):
//!   `Reflect.ownKeys(other)` is that list.
//! - `Location`: the setter of `href` and `replace` are for another origin too; the rest is as for a window.
//!
//! **Child frames.** An array index is the name of a child frame, which the host's [`set_window_child_hook`]
//! gives: `window[0]` is read-only and enumerable, and no index can be set or defined on a window.
//!
//! **A property that is not configurable** and has a getter or setter (the `[LegacyUnforgeable]` members of
//! `Window`: `window`, `document`, `location`, `top`) is reported as it is. ECMAScript allows that only for a
//! property that the proxy's target has too, so the trap puts a copy on the target when it first reports one.
//!
//! **Known differences.** Every other property that the proxy reports is `configurable: true`, also a `var`, and
//! `Object.defineProperty` with `configurable: false` gives a `TypeError`.
//!
//! A realm's `this` is made for the realms of `Window`s only (`Globals::WINDOW`): a worker's global is its own
//! `this`. The `WindowProxy` of a browsing context whose page is in another script thread is an object of the same
//! kind that is no realm's `this` ([`new_window_proxy_object`]): it points at the global object of a
//! `DissimilarOriginWindow`, and it is empty, with no prototype, so that nothing can be read from it until 6e
//! (decision D5 of `docs/design/boa-swap/milestone-5.md`). It stays that object when its browsing context
//! navigates to a page of this thread: the realm of that page has a proxy of its own for its `this`, so that
//! another page's `WindowProxy` of the frame and the frame's `window` are two objects until 6e.

use std::cell::{Cell, RefCell};

use boa_engine::native_function::NativeFunction;
use boa_engine::object::builtins::JsArray;
use boa_engine::object::{FunctionObjectBuilder, JsObject};
use boa_engine::property::{PropertyDescriptor, PropertyKey};
use boa_engine::{Context, JsNativeError, JsResult, JsSymbol, JsValue, js_string};
use boa_gc::{Finalize, GcRefCell, Trace};

use super::proxy::{proxy_data, set_proxy_data};
use super::world::{ContextAccess, set_world_proxy_handler};
use super::wrap::own_wrapper_realm;
use crate::boa::context::JSContext;
use crate::boa::gc::HandleObject;
use crate::boa::jsapi::JSObject;
use crate::boa::object::{object_from_raw, object_to_raw};
use crate::boa::value::set_pending;

/// The data of the empty object that is the target of a window proxy.
#[derive(Trace, Finalize, boa_engine::JsData)]
pub(super) struct WindowProxyData {
    /// The global object of the `Window` that the proxy forwards to.
    pub(super) target: GcRefCell<Option<JsObject>>,
    /// Whether a `WindowProxy` has taken the proxy (`window_proxy_object`).
    #[unsafe_ignore_trace]
    taken: Cell<bool>,
    /// The keys of the properties that the object with this data has, copied from the window it forwards to.
    #[unsafe_ignore_trace]
    copied: RefCell<Vec<PropertyKey>>,
}

/// What a realm that `reflect_as_window_global` made has in its host data: its global object, the proxy that is
/// its `this` and the functions that a proxy forwards to it with.
#[derive(Trace, Finalize, boa_engine::JsData)]
struct WindowRealm {
    global: JsObject,
    proxy: JsObject,
    forward: Forward,
}

/// The `this` of a window's realm that is being made.
pub(crate) struct WindowThis {
    /// The proxy.
    pub(crate) proxy: JsObject,
    /// The proxy's handler, if the proxy is new and the handler has no traps yet.
    handler: Option<JsObject>,
}

/// Makes the `this` of a window's realm that is about to be made. The handler gets its traps when the realm
/// exists ([`install_window_this`]).
pub(super) fn new_window_this(ctx: &mut Context) -> WindowThis {
    let target = JsObject::from_proto_and_data(
        None,
        WindowProxyData {
            target: GcRefCell::new(None),
            taken: Cell::new(false),
            copied: RefCell::default(),
        },
    );
    let handler = JsObject::with_null_proto();
    let constructor = ctx.intrinsics().constructors().proxy().constructor();
    let proxy = constructor
        .construct(&[target.clone().into(), handler.clone().into()], None, ctx)
        .expect("a proxy of an ordinary object with an ordinary handler");
    set_proxy_data(&proxy, &target);
    WindowThis {
        proxy,
        handler: Some(handler),
    }
}

/// The `this` for the next window's realm when it is an existing proxy (a browsing context that navigates keeps
/// its `WindowProxy`, and the new `Window`'s realm has it as its `this`). `None` if `proxy` is not a window proxy.
pub(super) fn existing_window_this(proxy: JsObject) -> Option<WindowThis> {
    // An empty object that is no `Proxy` is not: it has no traps, and nothing could be read from a realm's `this`.
    proxy_window_data(&proxy)?;
    Some(WindowThis {
        proxy,
        handler: None,
    })
}

/// Records in the realm that is current (the new one, before any script has run in it) that `this.proxy` is its
/// `this`. A new proxy gets its traps and forwards to `global`; an existing one
/// forwards where it did until [`set_window_proxy_target`] says otherwise.
pub(super) fn install_window_this(ctx: &mut Context, this: WindowThis, global: &JsObject) {
    if let Some(handler) = &this.handler {
        install_traps(ctx, handler, WINDOW_TRAPS);
        let target = window_data(&this.proxy).expect("a proxy that was just made has its data");
        set_target(&target, global.clone());
    }
    let forward = Forward::new(ctx);
    let replaced = ctx.realm().host_defined_mut().insert(WindowRealm {
        forward,
        global: global.clone(),
        proxy: this.proxy,
    });
    assert!(
        replaced.is_none(),
        "the realm has an object for a window proxy already"
    );
}

/// The object that holds the data of the window proxy `object`, if `object` is one: the target of the `Proxy`
/// that is a realm's `this`, or the object itself if it is no realm's ([`new_window_proxy_object`]).
fn window_data(object: &JsObject) -> Option<JsObject> {
    if object.is::<WindowProxyData>() {
        return Some(object.clone());
    }
    proxy_window_data(object)
}

/// The target of the window proxy `object`, if it is a `Proxy` and so can be a realm's `this`.
fn proxy_window_data(object: &JsObject) -> Option<JsObject> {
    let target = proxy_data(object)?;
    target.is::<WindowProxyData>().then_some(target)
}

fn set_target(data: &JsObject, global: JsObject) {
    let data = data
        .downcast_ref::<WindowProxyData>()
        .expect("the data of a window proxy");
    *data.target.borrow_mut() = Some(global);
}

/// The `WindowRealm` of the realm of `object`, if `object` is the global object of a window.
fn realm_of_window_global(object: &JsObject) -> Option<JsObject> {
    // Not `wrapper_realm`: every object that goes to script comes through here, and a global is no proxy.
    let realm = own_wrapper_realm(object)?;
    let host = realm.host_defined();
    let window = host.get::<WindowRealm>()?;
    JsObject::equals(&window.global, object).then(|| window.proxy.clone())
}

/// The functions that forward to the window whose global object is `global`.
fn forward_of(global: &JsObject) -> Option<Forward> {
    let realm = own_wrapper_realm(global)?;
    let host = realm.host_defined();
    host.get::<WindowRealm>()
        .map(|window| window.forward.clone())
}

/// `object` as script is to see it: the window proxy for the global object of a window, any other object as it is.
pub(crate) fn outer_object(object: JsObject) -> JsObject {
    realm_of_window_global(&object).unwrap_or(object)
}

/// The host's answer to whether the current realm may reach the window whose global object is `target`, which is
/// not the current realm's: `Ok`, or the exception to throw.
pub type WindowAccessCheck = fn(&mut Context, &JsObject) -> JsResult<()>;

thread_local! {
    static ACCESS_CHECK: Cell<Option<WindowAccessCheck>> = const { Cell::new(None) };
}

/// Sets the host's check for this thread. Until it is called, a window is reached from its own realm only.
pub fn set_window_access_check(check: WindowAccessCheck) {
    ACCESS_CHECK.set(Some(check));
}

fn may_access(ctx: &mut Context, global: &JsObject) -> JsResult<()> {
    if JsObject::equals(&ctx.global_object(), global) {
        return Ok(());
    }
    match ACCESS_CHECK.get() {
        Some(check) => check(ctx, global),
        None => Err(JsNativeError::typ()
            .with_message("this window may not be reached from here")
            .into()),
    }
}

/// The key of the property that marks a handler of [`create_window_checked_handler`] and each proxy made with it.
/// A symbol that no script has.
fn checked_key() -> PropertyKey {
    thread_local! {
        static CHECKED: JsSymbol = JsSymbol::new(Some(js_string!("preck window checked")))
            .expect("a symbol can be made");
    }
    CHECKED.with(|symbol| PropertyKey::from(symbol.clone()))
}

/// Whether `object` is marked with [`checked_key`]. No trap runs.
pub(super) fn is_window_checked(object: &JsObject) -> bool {
    object.borrow().properties().get(&checked_key()).is_some()
}

/// Marks `object` with [`checked_key`].
pub(super) fn mark_window_checked(object: &JsObject) {
    object.insert_property(
        checked_key(),
        PropertyDescriptor::builder()
            .value(true)
            .writable(false)
            .enumerable(false)
            .configurable(false)
            .build(),
    );
}

/// The global object of the window in whose realm the wrapper `object` was made, if that is a window's.
fn window_of_wrapper(object: &JsObject) -> Option<JsObject> {
    let realm = own_wrapper_realm(object)?;
    let host = realm.host_defined();
    host.get::<WindowRealm>()
        .map(|window| window.global.clone())
}

/// The global object of the window that says who may use `object`: the one that a window proxy points at, or the
/// one that a `Location` is of. `None` for any other object.
fn guarded_global(object: &JsObject) -> Option<JsObject> {
    if let Some(data) = object.downcast_ref::<WindowProxyData>() {
        return target_of(&data);
    }
    // Every generated member asks this of its `this`: an object that is no proxy of ours is answered with this one
    // look-up of a property. Only a proxy is asked for the mark as well.
    let held = proxy_data(object)?;
    if let Some(data) = held.downcast_ref::<WindowProxyData>() {
        return target_of(&data);
    }
    if !is_window_checked(object) {
        return None;
    }
    window_of_wrapper(&held)
}

/// Whether `object` is one that `guarded_global` has a window for: a window proxy or a `Location`. `realm_of`
/// does not follow a chain of prototypes past one.
pub(crate) fn is_window_guarded(object: &JsObject) -> bool {
    guarded_global(object).is_some()
}

/// The global object that the window proxy with the data `data` points at.
fn target_of(data: &WindowProxyData) -> Option<JsObject> {
    data.target.borrow().clone()
}

/// Makes the handler of the interface `proto_id` in the current world, for an interface whose objects only a realm
/// that may reach their window may use (`Location`): what [`wrap`](super::wrap) gives each new object of the
/// interface as the handler of its proxy. Call it before an object of the interface can be wrapped.
///
/// # Panics
/// If the realm is not a world.
pub fn create_window_checked_handler(cx: &mut impl ContextAccess, proto_id: u16) {
    let ctx = cx.boa_context();
    let handler = JsObject::with_null_proto();
    install_traps(ctx, &handler, LOCATION_TRAPS);
    mark_window_checked(&handler);
    set_world_proxy_handler(cx, proto_id, &handler);
}

/// What the generated members do with their `this` before they run: if it is a window proxy, a `Location` or the
/// global object of a window, the realm that is current (the member's own) must be allowed to reach that window.
/// `false`, with the exception of the check pending, if it is not.
pub fn check_window_access(cx: &mut JSContext, object: &JsObject) -> bool {
    match access_to(cx.boa_context(), object) {
        Ok(()) => true,
        Err(error) => {
            set_pending(cx, error);
            false
        },
    }
}

fn access_to(ctx: &mut Context, object: &JsObject) -> JsResult<()> {
    if let Some(global) = guarded_global(object) {
        return may_access(ctx, &global);
    }
    if realm_of_window_global(object).is_some() {
        return may_access(ctx, object);
    }
    Ok(())
}

/// The functions of `Reflect` of a window's realm, taken before script runs in it. A trap forwards with those of
/// the realm that it forwards to, which the caller may reach: `set` defines the property on the proxy from inside
/// that realm, and what these functions create or throw is that realm's. Never those of the realm that made the
/// proxy: after a navigation that is another window's, of any origin.
#[derive(Clone, Trace, Finalize)]
struct Forward {
    define_property: JsObject,
    delete_property: JsObject,
    get: JsObject,
    get_own_property_descriptor: JsObject,
    get_prototype_of: JsObject,
    has: JsObject,
    own_keys: JsObject,
    set: JsObject,
    /// The target of the proxy that was asked, set for each trap that runs.
    asked: Option<JsObject>,
}

impl Forward {
    fn new(ctx: &mut Context) -> Forward {
        let reflect = ctx.intrinsics().objects().reflect();
        let mut function = |name| {
            reflect
                .get(name, ctx)
                .ok()
                .and_then(|value| value.as_object())
                .expect("`Reflect` has the functions of ECMAScript")
        };
        Forward {
            define_property: function(js_string!("defineProperty")),
            delete_property: function(js_string!("deleteProperty")),
            get: function(js_string!("get")),
            get_own_property_descriptor: function(js_string!("getOwnPropertyDescriptor")),
            get_prototype_of: function(js_string!("getPrototypeOf")),
            has: function(js_string!("has")),
            own_keys: function(js_string!("ownKeys")),
            set: function(js_string!("set")),
            asked: None,
        }
    }
}

/// One trap, after the check: `global` is the global object that the proxy forwards to, and `args` are the
/// trap's arguments without the proxy's target.
type Trap = fn(&mut Context, &Forward, JsValue, &[JsValue]) -> JsResult<JsValue>;

/// The traps in which a window proxy and a `Location` differ.
struct Traps {
    get_own_property_descriptor: Trap,
    define_property: Trap,
    has: Trap,
    get: Trap,
    set: Trap,
    delete_property: Trap,
    own_keys: Trap,
}

const WINDOW_TRAPS: Traps = Traps {
    get_own_property_descriptor: window_get_own_property_descriptor,
    define_property: window_define_property,
    has: window_has,
    get: window_get,
    set: window_set,
    delete_property: window_delete_property,
    own_keys: window_own_keys,
};

const LOCATION_TRAPS: Traps = Traps {
    get_own_property_descriptor: own_property_descriptor_as_it_is,
    define_property: define_own_property,
    has,
    get,
    set,
    delete_property,
    own_keys,
};

/// Puts the traps of a window proxy, or of a `Location`, on `handler`. Every trap that `Proxy` has for an ordinary
/// object is here, so that no operation reaches the target without the check.
fn install_traps(ctx: &mut Context, handler: &JsObject, own: Traps) {
    let traps: [(_, usize, Trap); 11] = [
        (js_string!("getPrototypeOf"), 1, get_prototype_of),
        (js_string!("setPrototypeOf"), 2, set_prototype_of),
        (js_string!("isExtensible"), 1, is_extensible),
        (js_string!("preventExtensions"), 1, prevent_extensions),
        (
            js_string!("getOwnPropertyDescriptor"),
            2,
            own.get_own_property_descriptor,
        ),
        (js_string!("defineProperty"), 3, own.define_property),
        (js_string!("has"), 2, own.has),
        (js_string!("get"), 3, own.get),
        (js_string!("set"), 4, own.set),
        (js_string!("deleteProperty"), 2, own.delete_property),
        (js_string!("ownKeys"), 1, own.own_keys),
    ];
    for (name, length, trap) in traps {
        let function = NativeFunction::from_copy_closure_with_captures(
            |_, args, trap: &TrapPointer, ctx| {
                // The `Proxy`'s target: the empty object of a window proxy, which says where to forward, or the
                // wrapper of a `Location`, which is what is forwarded to.
                let data = args.first().and_then(JsValue::as_object);
                let found =
                    data.as_ref()
                        .and_then(|data| match data.downcast_ref::<WindowProxyData>() {
                            Some(window) => {
                                let global = window.target.borrow().clone()?;
                                Some((global.clone(), global))
                            },
                            None => Some((window_of_wrapper(data)?, data.clone())),
                        });
                let (global, target) = found.ok_or_else(|| {
                    JsNativeError::typ()
                        .with_message("not the trap of a window proxy or of a `Location`")
                })?;
                may_access(ctx, &global)?;
                let mut forward = forward_of(&global).ok_or_else(|| {
                    JsNativeError::typ().with_message("this window is not one of this thread's")
                })?;
                forward.asked = data;
                (trap.0)(
                    ctx,
                    &forward,
                    target.into(),
                    args.get(1..).unwrap_or_default(),
                )
            },
            TrapPointer(trap),
        );
        let function = FunctionObjectBuilder::new(ctx.realm(), function)
            .name(name.clone())
            .length(length)
            .in_callers_realm()
            .build();
        handler.insert_property(
            name,
            PropertyDescriptor::builder()
                .value(function)
                .writable(false)
                .enumerable(false)
                .configurable(false)
                .build(),
        );
    }
}

/// A [`Trap`] as a capture of a native function: there is nothing in it for the collector.
#[derive(Clone, Trace, Finalize)]
struct TrapPointer(#[unsafe_ignore_trace] Trap);

fn argument(args: &[JsValue], index: usize) -> JsValue {
    args.get(index).cloned().unwrap_or_default()
}

fn call(ctx: &mut Context, function: &JsObject, args: &[JsValue]) -> JsResult<JsValue> {
    function.call(&JsValue::undefined(), args, ctx)
}

/// A new object with no prototype and the own properties of `from` that a property descriptor has: what script
/// puts on `Object.prototype` is not read as a part of a descriptor.
fn descriptor_of(ctx: &mut Context, from: &JsObject) -> JsResult<JsObject> {
    let to = JsObject::with_null_proto();
    for name in [
        js_string!("value"),
        js_string!("writable"),
        js_string!("get"),
        js_string!("set"),
        js_string!("enumerable"),
        js_string!("configurable"),
    ] {
        if from.has_own_property(name.clone(), ctx)? {
            let value = from.get(name.clone(), ctx)?;
            to.create_data_property_or_throw(name, value, ctx)?;
        }
    }
    Ok(to)
}

fn get_prototype_of(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    _: &[JsValue],
) -> JsResult<JsValue> {
    call(ctx, &forward.get_prototype_of, &[global])
}

/// HTML's `[[SetPrototypeOf]]` of a `WindowProxy` is `SetImmutablePrototype`: only the prototype that it has.
fn set_prototype_of(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    let current = call(ctx, &forward.get_prototype_of, &[global])?;
    Ok(current.strict_equals(&argument(args, 0)).into())
}

fn is_extensible(_: &mut Context, _: &Forward, _: JsValue, _: &[JsValue]) -> JsResult<JsValue> {
    Ok(true.into())
}

fn prevent_extensions(
    _: &mut Context,
    _: &Forward,
    _: JsValue,
    _: &[JsValue],
) -> JsResult<JsValue> {
    Ok(false.into())
}

/// `[[GetOwnProperty]]` of a `Location` for the same origin: the wrapper's own answer (it has its unforgeable
/// members itself, and they are not configurable). The answer is handed on without a prototype: what reads a
/// trap's result also reads inherited properties.
fn own_property_descriptor_as_it_is(
    ctx: &mut Context,
    forward: &Forward,
    target: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    let found = call(
        ctx,
        &forward.get_own_property_descriptor,
        &[target, argument(args, 0)],
    )?;
    let Some(found) = found.as_object() else {
        return Ok(found);
    };
    Ok(descriptor_of(ctx, &found)?.into())
}

/// `[[DefineOwnProperty]]` of a `Location` for the same origin: the wrapper's own.
fn define_own_property(
    ctx: &mut Context,
    forward: &Forward,
    target: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    let Some(given) = argument(args, 1).as_object() else {
        return Ok(false.into());
    };
    let descriptor = descriptor_of(ctx, &given)?;
    call(
        ctx,
        &forward.define_property,
        &[target, argument(args, 0), descriptor.into()],
    )
}

fn has(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    call(ctx, &forward.has, &[global, argument(args, 0)])
}

fn get(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    call(
        ctx,
        &forward.get,
        &[global, argument(args, 0), argument(args, 1)],
    )
}

fn set(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    call(
        ctx,
        &forward.set,
        &[
            global,
            argument(args, 0),
            argument(args, 1),
            argument(args, 2),
        ],
    )
}

fn delete_property(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    call(ctx, &forward.delete_property, &[global, argument(args, 0)])
}

fn own_keys(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    _: &[JsValue],
) -> JsResult<JsValue> {
    call(ctx, &forward.own_keys, &[global])
}

/// The host's answer to which child frame of the window whose global object is `target` has the index `index`:
/// the object of its `WindowProxy`, or `None` if the window has no child at that index.
pub type WindowChildHook = fn(&mut Context, &JsObject, u32) -> JsResult<Option<*mut JSObject>>;

thread_local! {
    static CHILD_HOOK: Cell<Option<WindowChildHook>> = const { Cell::new(None) };
}

/// Sets the host's answer for this thread. Until it is called, no window has child frames.
pub fn set_window_child_hook(hook: WindowChildHook) {
    CHILD_HOOK.set(Some(hook));
}

/// The index that the property key `key` of a trap is, if it is an array index.
fn array_index(key: &JsValue) -> Option<u32> {
    match PropertyKey::from(key.as_string()?) {
        PropertyKey::Index(index) => Some(index.get()),
        _ => None,
    }
}

fn child_window(ctx: &mut Context, global: &JsValue, index: u32) -> JsResult<Option<JsValue>> {
    let (Some(hook), Some(global)) = (CHILD_HOOK.get(), global.as_object()) else {
        return Ok(None);
    };
    Ok(hook(ctx, &global, index)?
        .and_then(std::ptr::NonNull::new)
        // SAFETY: the host gives a live object, and no script has run since.
        .map(|child| unsafe { object_from_raw(child) }.into()))
}

/// HTML's `[[GetOwnProperty]]` of a `WindowProxy` for the same origin: a child frame for an array index, and else
/// the global object's own property.
fn window_get_own_property_descriptor(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    let key = argument(args, 0);
    if let Some(index) = array_index(&key) {
        let Some(child) = child_window(ctx, &global, index)? else {
            return Ok(JsValue::undefined());
        };
        let descriptor = JsObject::with_null_proto();
        for (name, value) in [
            (js_string!("value"), child),
            (js_string!("writable"), false.into()),
            (js_string!("enumerable"), true.into()),
            (js_string!("configurable"), true.into()),
        ] {
            descriptor.create_data_property_or_throw(name, value, ctx)?;
        }
        return Ok(descriptor.into());
    }
    let found = call(
        ctx,
        &forward.get_own_property_descriptor,
        &[global.clone(), key.clone()],
    )?;
    let Some(found) = found.as_object() else {
        return Ok(found);
    };
    let descriptor = descriptor_of(ctx, &found)?;
    let fixed = !descriptor
        .get(js_string!("configurable"), ctx)?
        .to_boolean();
    if fixed && descriptor.has_own_property(js_string!("get"), ctx)? {
        copy_to_target(ctx, forward.asked.as_ref(), &key, &descriptor)?;
    } else {
        descriptor.set(js_string!("configurable"), true, true, ctx)?;
    }
    Ok(descriptor.into())
}

/// Puts the accessor `descriptor`, which is not configurable, on `data`, the target of the window proxy that was
/// asked, so that the proxy may report it.
fn copy_to_target(
    ctx: &mut Context,
    data: Option<&JsObject>,
    key: &JsValue,
    descriptor: &JsObject,
) -> JsResult<()> {
    let Some(data) = data else {
        return Ok(());
    };
    let key = key.to_property_key(ctx)?;
    let property = PropertyDescriptor::builder()
        .get(descriptor.get(js_string!("get"), ctx)?)
        .set(descriptor.get(js_string!("set"), ctx)?)
        .enumerable(descriptor.get(js_string!("enumerable"), ctx)?.to_boolean())
        .configurable(false)
        .build();
    data.insert_property(key.clone(), property);
    let held = data
        .downcast_ref::<WindowProxyData>()
        .expect("the data of a window proxy");
    let mut copied = held.copied.borrow_mut();
    if !copied.contains(&key) {
        copied.push(key);
    }
    Ok(())
}

fn window_define_property(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    if array_index(&argument(args, 0)).is_some() {
        return Ok(false.into());
    }
    let Some(given) = argument(args, 1).as_object() else {
        return Ok(false.into());
    };
    let descriptor = descriptor_of(ctx, &given)?;
    if descriptor.has_own_property(js_string!("configurable"), ctx)? &&
        !descriptor
            .get(js_string!("configurable"), ctx)?
            .to_boolean()
    {
        return Ok(false.into());
    }
    call(
        ctx,
        &forward.define_property,
        &[global, argument(args, 0), descriptor.into()],
    )
}

fn window_has(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    if let Some(index) = array_index(&argument(args, 0)) &&
        child_window(ctx, &global, index)?.is_some()
    {
        return Ok(true.into());
    }
    has(ctx, forward, global, args)
}

fn window_get(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    if let Some(index) = array_index(&argument(args, 0)) &&
        let Some(child) = child_window(ctx, &global, index)?
    {
        return Ok(child);
    }
    get(ctx, forward, global, args)
}

fn window_set(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    if array_index(&argument(args, 0)).is_some() {
        return Ok(false.into());
    }
    set(ctx, forward, global, args)
}

fn window_delete_property(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    if let Some(index) = array_index(&argument(args, 0)) {
        return Ok(child_window(ctx, &global, index)?.is_none().into());
    }
    delete_property(ctx, forward, global, args)
}

/// The indices of the child frames, then the global object's own keys.
fn window_own_keys(
    ctx: &mut Context,
    forward: &Forward,
    global: JsValue,
    args: &[JsValue],
) -> JsResult<JsValue> {
    let mut keys = Vec::new();
    for index in 0..u32::MAX {
        if child_window(ctx, &global, index)?.is_none() {
            break;
        }
        keys.push(JsValue::from(js_string!(index.to_string())));
    }
    let own = own_keys(ctx, forward, global, args)?;
    if keys.is_empty() {
        return Ok(own);
    }
    let Some(own) = own.as_object() else {
        return Ok(own);
    };
    let length = own.get(js_string!("length"), ctx)?.to_length(ctx)?;
    for position in 0..length {
        keys.push(own.get(position, ctx)?);
    }
    Ok(JsArray::from_iter(keys, ctx).into())
}

/// The window proxy that is the `this` of the current realm, which `reflect_as_window_global` made or was given:
/// the object that the `WindowProxy` of the realm's window is. SpiderMonkey's `NewWindowProxy` makes the object;
/// here the realm did.
///
/// # Panics
/// If the current realm is not that of a window's global, or a `WindowProxy` has taken the object already (a
/// browsing context has one).
pub fn window_proxy_object(cx: &mut impl ContextAccess) -> *mut JSObject {
    let ctx = cx.boa_context();
    let proxy = {
        let host = ctx.realm().host_defined();
        host.get::<WindowRealm>()
            .expect(
                "the current realm is not that of a window's global (`reflect_as_window_global`)",
            )
            .proxy
            .clone()
    };
    let data = window_data(&proxy).expect("the realm's this is a window proxy");
    let data = data
        .downcast_ref::<WindowProxyData>()
        .expect("the data of a window proxy");
    assert!(
        !data.taken.replace(true),
        "a WindowProxy has taken the realm's this already"
    );
    object_to_raw(&proxy)
}

/// A window proxy's object that is no realm's `this`, pointed at the global object `window`: an object with no
/// properties and no prototype. It is what the `WindowProxy` of a browsing context of another script thread is
/// (SpiderMonkey's `NewWindowProxy` over a `DissimilarOriginWindow`); [`set_window_proxy_target`] points it at a
/// `Window` when the browsing context navigates to a page of this thread.
///
/// # Panics
/// If `window` is null.
pub fn new_window_proxy_object(window: HandleObject<'_>) -> *mut JSObject {
    let window = std::ptr::NonNull::new(window.get()).expect("the window is not null");
    // SAFETY: the handle holds a live object.
    let window = unsafe { object_from_raw(window) };
    object_to_raw(&JsObject::from_proto_and_data(
        None::<JsObject>,
        WindowProxyData {
            target: GcRefCell::new(Some(window)),
            // It is its `WindowProxy`'s from the start.
            taken: Cell::new(true),
            copied: RefCell::default(),
        },
    ))
}

/// The global object that `object` points at, if it is a window proxy's object. `realm_of` asks it: the realm of a
/// window proxy is that of the `Window` it points at, as on SpiderMonkey, so that the global of a `WindowProxy`
/// is that window's and not whatever is current.
pub(crate) fn proxied_global(object: &JsObject) -> Option<JsObject> {
    window_data(object)?
        .downcast_ref::<WindowProxyData>()
        .and_then(|data| data.target.borrow().clone())
}

/// Whether `object` is a window proxy's object, or a `Location`, whose window the current realm may not reach. No
/// realm is entered for such an object (`realm_to_enter`): the window's own realm would pass the check that the
/// current one fails.
pub(crate) fn is_unreachable_window_proxy(ctx: &mut Context, object: &JsObject) -> bool {
    guarded_global(object).is_some_and(|global| may_access(ctx, &global).is_err())
}

/// Whether `object` is a window proxy's object or a `Location`. A callback interface object that is one is called
/// in the realm of whoever gave it (`script_bindings::callback`), as a cross-compartment wrapper is on SpiderMonkey.
pub fn is_window_proxy(object: *mut JSObject) -> bool {
    std::ptr::NonNull::new(object).is_some_and(|object| {
        // SAFETY: the caller of a callback's API holds it rooted.
        let object = unsafe { object_from_raw(object) };
        window_data(&object).is_some() || is_window_checked(&object)
    })
}

/// The global object of the `Window` that the window proxy `proxy` points at, or null if `proxy` is not a window
/// proxy's object. SpiderMonkey's `GetProxyPrivate` of the proxy gives the target; so does this.
pub fn window_proxy_target(proxy: HandleObject<'_>) -> *mut JSObject {
    window_proxy_global(proxy.get())
}

/// [`window_proxy_target`] of an object that the caller holds and has no handle to: what reads which
/// `WindowProxy` script gave. No realm is asked.
pub fn window_proxy_global(proxy: *mut JSObject) -> *mut JSObject {
    let Some(pointer) = std::ptr::NonNull::new(proxy) else {
        return std::ptr::null_mut();
    };
    // SAFETY: the caller holds the object.
    let object = unsafe { object_from_raw(pointer) };
    window_data(&object)
        .and_then(|data| {
            data.downcast_ref::<WindowProxyData>()
                .and_then(|data| data.target.borrow().as_ref().map(object_to_raw))
        })
        .unwrap_or(std::ptr::null_mut())
}

/// Points the window proxy `proxy` at the global object of a `Window`: what a navigation does when a browsing
/// context gets a new `Window`, with the proxy keeping its identity (SpiderMonkey transplants the proxy to the new
/// global). The old window is not kept alive by it any longer.
///
/// # Panics
/// If `proxy` is not the object of a window proxy, or `window` is null.
pub fn set_window_proxy_target(proxy: HandleObject<'_>, window: HandleObject<'_>) {
    let proxy = std::ptr::NonNull::new(proxy.get()).expect("the proxy is not null");
    let window = std::ptr::NonNull::new(window.get()).expect("the window is not null");
    // SAFETY: the handles hold live objects.
    let (proxy, window) = unsafe { (object_from_raw(proxy), object_from_raw(window)) };
    let data = window_data(&proxy).expect("the object is not a window proxy's");
    // What was copied from the window that is left must not bind the next one. A property of the target cannot be
    // removed from outside the engine; a configurable one binds nothing.
    let copied = data
        .downcast_ref::<WindowProxyData>()
        .map(|data| data.copied.take())
        .unwrap_or_default();
    for key in copied {
        data.insert_property(
            key,
            PropertyDescriptor::builder()
                .value(JsValue::undefined())
                .writable(false)
                .enumerable(false)
                .configurable(true)
                .build(),
        );
    }
    set_target(&data, window);
}

/// Makes `proxy`, the window proxy of a browsing context that is about to get a new `Window`, the `this` of the
/// realm that the next `reflect_as_window_global` makes. Anything that is not a window proxy is ignored.
pub fn reuse_window_proxy(cx: &mut impl ContextAccess, proxy: HandleObject<'_>) {
    let Some(pointer) = std::ptr::NonNull::new(proxy.get()) else {
        return;
    };
    // SAFETY: the handle holds a live object.
    let proxy = unsafe { object_from_raw(pointer) };
    let hooks = crate::boa::jobs::hooks_of(cx.boa_context())
        .expect("the context is a runtime's, whose host hooks make a window's `this`");
    *hooks.reused_window_this.borrow_mut() = Some(proxy);
}
