// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The object that a `WindowProxy` is, for now: a plain object that is the `this` of its window's realm, and that
//! points at the window's global object (issue 6 of `docs/design/boa-swap/milestone-4.md`).
//!
//! On SpiderMonkey the `WindowProxy` is a proxy (`NewWindowProxy`) whose target is the `Window`'s global object,
//! made after the `Window` and told to the engine (`SetWindowProxy`), which makes it the `this` of the global's
//! realm. Boa takes the realm's `this` from the host when the realm is made (`HostHooks::create_global_this`) and
//! has no way to change it afterwards, so the object is made with the realm: [`MaybeUnreflectedDom::reflect_as_window_global`]
//! asks the host's hook for it, and `script`'s `WindowProxy::new` finds it again with [`window_proxy_object`] and
//! makes it the page world's wrapper of the `WindowProxy` (`Reflector::init_reflector`, as SpiderMonkey's text does
//! for its proxy). Nothing else of the proxy is here yet:
//!
//! - **It has no traps.** Script that reads `window.document` through `this`, or a frame of another origin that
//!   is denied a property, finds an ordinary object with nothing on it. What a proxy does is the engine's `host-objects`
//!   (milestone 6e); no script runs before milestone 5, and a page with one window and no frame never asks a
//!   `WindowProxy` for a property.
//! - **It is not the DOM object's wrapper in the sense of [`unwrap_dom`](super::unwrap_dom).** Its data is the
//!   target, not a handle to the `WindowProxy`, which is what SpiderMonkey keeps in a reserved slot. Reading a
//!   `WindowProxy` from a value (`windowproxy_from_handlevalue`) is 6e's, as the generator says.
//! - **The proxy keeps its identity when its browsing context navigates**, and the realm of the new `Window` does
//!   not have it as its `this`: that realm was made with its own object, which also points at its window.
//!   [`set_window_proxy_target`] points the proxy at the new window ("navigation replaces the `Window` it points
//!   at"). A realm's `this` that is the browsing context's one proxy for every `Window` it has had needs the engine
//!   to let the host change it, which is 6e's as well.
//!
//! A realm's `this` is made for the realms of `Window`s only (`Globals::WINDOW`): a worker's global is its own
//! `this`. The `WindowProxy` of a browsing context whose page is in another script thread is an object of the same
//! kind that is no realm's `this` ([`new_window_proxy_object`]): it points at the global object of a
//! `DissimilarOriginWindow`, and it is empty, with no prototype, so that nothing can be read from it until 6e
//! (decision D5 of `docs/design/boa-swap/milestone-5.md`).

use std::cell::Cell;

use boa_engine::context::intrinsics::Intrinsics;
use boa_engine::object::JsObject;
use boa_engine::property::PropertyDescriptor;
use boa_engine::{Context, js_string};
use boa_gc::{Finalize, GcRefCell, Trace};

use super::world::ContextAccess;
use crate::boa::gc::HandleObject;
use crate::boa::jsapi::JSObject;
use crate::boa::object::{object_from_raw, object_to_raw};

/// The data of the object that is the `this` of a window's realm.
#[derive(Trace, Finalize, boa_engine::JsData)]
struct WindowProxyData {
    /// The global object of the `Window` that the proxy points at.
    target: GcRefCell<Option<JsObject>>,
    /// Whether a `WindowProxy` has taken the object (`window_proxy_object`).
    #[unsafe_ignore_trace]
    taken: Cell<bool>,
}

/// What a realm that `reflect_as_window_global` made has in its host data: the object that the host gave it as its
/// `this`.
#[derive(Trace, Finalize, boa_engine::JsData)]
struct GlobalThis(JsObject);

/// What the host's `create_global_this` is to do for the realm that is being made.
#[derive(Default)]
pub(crate) enum ThisRequest {
    /// Boa's default: the realm's `this` is its global object.
    #[default]
    Unwanted,
    /// The realm of a window's global: make the object, and say that it was made.
    Wanted,
    /// The object that was made, until the caller has taken it.
    Made(JsObject),
}

/// The realm's `this`, made when it is wanted (`HostHooks::create_global_this`): an ordinary object with no
/// target yet.
pub(crate) fn make_window_this(
    state: &mut ThisRequest,
    intrinsics: &Intrinsics,
) -> Option<JsObject> {
    match std::mem::take(state) {
        ThisRequest::Wanted => {
            let this = JsObject::from_proto_and_data(
                intrinsics.constructors().object().prototype(),
                WindowProxyData {
                    target: GcRefCell::new(None),
                    taken: Cell::new(false),
                },
            );
            *state = ThisRequest::Made(this.clone());
            Some(this)
        },
        other => {
            *state = other;
            None
        },
    }
}

/// Puts the object that the host made into the host data of the realm that is current (the new one), pointed at the
/// realm's global object.
///
/// Boa defines the global object's `globalThis` from the realm's `this`, which would make `globalThis` this plain
/// object, with none of the global's properties: `globalThis.console`, `Object.getPrototypeOf(globalThis)` and the
/// rest of what script asks of the global by that name would find nothing. So `globalThis` is defined again, as
/// the global object, as it is for any other realm; only `this` of global code (and of a function called with no
/// `this` in sloppy mode) is the plain object, which is what a `WindowProxy` is for now. A browser has both the
/// proxy, which forwards: that is 6e's.
pub(super) fn install_window_this(ctx: &mut Context, this: JsObject, global: &JsObject) {
    let data = this
        .downcast_ref::<WindowProxyData>()
        .expect("the host made the realm's this with the data of a window proxy");
    *data.target.borrow_mut() = Some(global.clone());
    drop(data);
    let replaced = ctx.realm().host_defined_mut().insert(GlobalThis(this));
    assert!(
        replaced.is_none(),
        "the realm has an object for a window proxy already"
    );
    global
        .define_property_or_throw(
            js_string!("globalThis"),
            PropertyDescriptor::builder()
                .value(global.clone())
                .writable(true)
                .enumerable(false)
                .configurable(true),
            ctx,
        )
        .expect("`globalThis` of a new global object can be defined again");
}

/// The object that is the `this` of the current realm, which `reflect_as_window_global` made: the object that the
/// `WindowProxy` of the realm's window is. It is the `Window`'s own realm that is current, and the object points
/// at the realm's global object. SpiderMonkey's `NewWindowProxy` makes the object; here the realm did.
///
/// # Panics
/// If the current realm is not that of a window's global, or a `WindowProxy` has taken the object already (a
/// realm has one).
pub fn window_proxy_object(cx: &mut impl ContextAccess) -> *mut JSObject {
    let ctx = cx.boa_context();
    let this = {
        let host = ctx.realm().host_defined();
        host.get::<GlobalThis>()
            .expect(
                "the current realm is not that of a window's global (`reflect_as_window_global`)",
            )
            .0
            .clone()
    };
    let data = this
        .downcast_ref::<WindowProxyData>()
        .expect("the realm's this has the data of a window proxy");
    assert!(
        !data.taken.replace(true),
        "a WindowProxy has taken the realm's this already"
    );
    drop(data);
    object_to_raw(&this)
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
        },
    ))
}

/// The global object that `object` points at, if it is a window proxy's object. `realm_of` asks it: the realm of a
/// window proxy is that of the `Window` it points at, as on SpiderMonkey, so that the global of a `WindowProxy`
/// is that window's and not whatever is current.
pub(crate) fn proxied_global(object: &JsObject) -> Option<JsObject> {
    object
        .downcast_ref::<WindowProxyData>()
        .and_then(|data| data.target.borrow().clone())
}

/// The global object of the `Window` that the window proxy `proxy` points at, or null if `proxy` is not a window
/// proxy's object. SpiderMonkey's `GetProxyPrivate` of the proxy gives the target; so does this.
pub fn window_proxy_target(proxy: HandleObject<'_>) -> *mut JSObject {
    let Some(pointer) = std::ptr::NonNull::new(proxy.get()) else {
        return std::ptr::null_mut();
    };
    // SAFETY: the handle holds a live object.
    let object = unsafe { object_from_raw(pointer) };
    object
        .downcast_ref::<WindowProxyData>()
        .and_then(|data| data.target.borrow().as_ref().map(object_to_raw))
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
    let data = proxy
        .downcast_ref::<WindowProxyData>()
        .expect("the object is not a window proxy's");
    *data.target.borrow_mut() = Some(window);
}
