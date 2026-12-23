// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::realm`: entering a realm and leaving it again.
//!
//! As on SpiderMonkey, `AutoRealm` enters the realm of an object and leaves it when dropped,
//! derefs to the `JSContext` for as long as it is current, and borrows the context it was made
//! from, so realms can only be left in the order they were entered.

use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

use boa_engine::realm::Realm;

use super::context::JSContext;
use super::gc::{Handle, Rooted};
use super::jsapi::JSObject;
use super::object::{object_from_raw, object_to_raw, realm_to_enter};

/// The global object of the current realm, in a slot that the realm guard owns.
struct GlobalSlot {
    slot: Box<Rooted<*mut JSObject>>,
}

impl GlobalSlot {
    fn current(cx: &mut JSContext) -> GlobalSlot {
        let ctx = &mut cx.state().ctx;
        let global = ctx.global_object();
        let raw = object_to_raw(&global);
        GlobalSlot {
            slot: Box::new(Rooted::new_unrooted(raw)),
        }
    }

    fn handle(&self) -> Handle<'_, *mut JSObject> {
        // SAFETY: the slot is a rooting slot, and it is alive as long as `self`.
        unsafe { Handle::from_marked_location(&raw const self.slot.value) }
    }
}

/// Enters the realm of an object, and leaves it when dropped.
///
/// While it is alive it can be used in place of the `JSContext`, through `Deref`, and the
/// context it was made from cannot be used.
pub struct AutoRealm<'cx> {
    cx: JSContext,
    left: Option<Realm>,
    global: GlobalSlot,
    phantom: PhantomData<&'cx mut ()>,
}

impl<'cx> AutoRealm<'cx> {
    /// Enters the realm of `target`. The realm is left when the `AutoRealm` is dropped.
    pub fn new(cx: &'cx mut JSContext, target: NonNull<JSObject>) -> AutoRealm<'cx> {
        // SAFETY: `target` is alive, as the caller of a SpiderMonkey API promises.
        let object = unsafe { object_from_raw(target) };
        let realm = realm_to_enter(&mut cx.state().ctx, &object);
        // SAFETY: the new `JSContext` shares the pointer of the borrowed one, which stays
        // borrowed, and unused, for `'cx`.
        let mut inner = unsafe { cx.reborrow() };
        let left = inner.state().ctx.enter_realm(realm);
        let global = GlobalSlot::current(&mut inner);
        AutoRealm {
            cx: inner,
            left: Some(left),
            global,
            phantom: PhantomData,
        }
    }

    /// Enters the realm of the object that the handle holds.
    pub fn new_from_handle(
        cx: &'cx mut JSContext,
        target: Handle<*mut JSObject>,
    ) -> AutoRealm<'cx> {
        Self::new(
            cx,
            NonNull::new(target.get()).expect("the target is not null"),
        )
    }

    /// The current realm, which this is.
    pub fn current_realm(&'_ mut self) -> CurrentRealm<'_> {
        CurrentRealm::assert(self)
    }

    /// The global object of this realm. The handle borrows the realm, so a call that needs the
    /// context cannot be made while it is alive: use [`AutoRealm::global_and_reborrow`].
    pub fn global(&'_ self) -> Handle<'_, *mut JSObject> {
        self.global.handle()
    }

    /// The global object of this realm, and the realm again.
    pub fn global_and_reborrow(&'_ mut self) -> (Handle<'_, *mut JSObject>, &'_ mut Self) {
        // SAFETY: the handle points into a box that the realm owns and that does not move, so
        // it stays valid for as long as the realm does, whatever happens to the borrow of `self`.
        let handle = unsafe { Handle::from_marked_location(&raw const self.global.slot.value) };
        (handle, self)
    }
}

impl<'cx> AsMut<JSContext> for AutoRealm<'cx> {
    fn as_mut(&mut self) -> &mut JSContext {
        &mut self.cx
    }
}

impl<'cx> Deref for AutoRealm<'cx> {
    type Target = JSContext;

    fn deref(&self) -> &JSContext {
        &self.cx
    }
}

impl<'cx> DerefMut for AutoRealm<'cx> {
    fn deref_mut(&mut self) -> &mut JSContext {
        &mut self.cx
    }
}

impl Drop for AutoRealm<'_> {
    fn drop(&mut self) {
        if let Some(left) = self.left.take() {
            self.cx.state().ctx.enter_realm(left);
        }
    }
}

/// The realm that is current on the context: the top of the stack of entered realms.
///
/// It has no `Drop` of its own, as `mozjs`'s has none: the borrow of the context ends at the last use of the
/// realm, so `script` can make one, read the global from it and go on with the context
/// (`run_package_data_algorithm` of `fetch/body.rs`). What it owns is freed by its fields, which borrow
/// nothing.
pub struct CurrentRealm<'cx> {
    cx: &'cx mut JSContext,
    realm: KeptRealm,
    global: GlobalSlot,
}

/// A realm in an allocation of its own, at an address that stays where it is when its owner moves.
struct KeptRealm(NonNull<Realm>);

impl Drop for KeptRealm {
    fn drop(&mut self) {
        // SAFETY: made by `Box::leak` in `CurrentRealm::assert`, and given back only here.
        drop(unsafe { Box::from_raw(self.0.as_ptr()) });
    }
}

impl<'cx> CurrentRealm<'cx> {
    /// The current realm. Unlike SpiderMonkey's, which panics if no realm has been entered, Boa's
    /// context always has one.
    pub fn assert(cx: &'cx mut JSContext) -> CurrentRealm<'cx> {
        let realm = Box::new(cx.state().ctx.realm().clone());
        let global = GlobalSlot::current(cx);
        CurrentRealm {
            cx,
            realm: KeptRealm(NonNull::from(Box::leak(realm))),
            global,
        }
    }

    /// The global object of this realm. See [`AutoRealm::global`].
    pub fn global(&'_ self) -> Handle<'_, *mut JSObject> {
        self.global.handle()
    }

    /// The global object of this realm, and the realm again.
    pub fn global_and_reborrow(&'_ mut self) -> (Handle<'_, *mut JSObject>, &'_ mut Self) {
        // SAFETY: as for `AutoRealm::global_and_reborrow`.
        let handle = unsafe { Handle::from_marked_location(&raw const self.global.slot.value) };
        (handle, self)
    }

    /// The realm.
    pub fn realm(&self) -> &NonNull<Realm> {
        &self.realm.0
    }
}

impl<'cx> AsMut<JSContext> for CurrentRealm<'cx> {
    fn as_mut(&mut self) -> &mut JSContext {
        self.cx
    }
}

impl<'cx> Deref for CurrentRealm<'cx> {
    type Target = JSContext;

    fn deref(&self) -> &JSContext {
        self.cx
    }
}

impl<'cx> DerefMut for CurrentRealm<'cx> {
    fn deref_mut(&mut self) -> &mut JSContext {
        self.cx
    }
}
