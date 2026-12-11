// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Worlds: a realm with host data.
//!
//! A world is a realm of Boa's context with a [`WorldData`] in its host data: the world's number,
//! its prototypes (a table from a prototype id to the object that wrappers of that interface
//! have as their prototype in this world), and its document. This is the probe's `WorldInfo`
//! (`docs/design/boa-swap/probe/src/bin/worlds.rs`), with the prototype of `Node` made a table
//! so that every interface can have one, and the document typed as any DOM object.
//!
//! [`wrap`](super::wrap) reads the number to choose the wrapper of an object and the table to
//! choose its prototype. The number is the key of the table in each object's
//! [`Reflector`](super::Reflector): [`PAGE_WORLD`] has a slot of its own, every other number a
//! row in a small table. Numbers are the embedder's to hand out; two realms with one number
//! share wrappers, so a window's page realm and its content-script realms each get one of their
//! own, and the page worlds of two windows must not share one number if a DOM object can be
//! wrapped in both (an object that is moved from one window to another needs its wrappers
//! made again; milestone 4 settles that).
//!
//! Anything of Boa's that a world's host data holds is traced by the realm, so a world's
//! prototypes and document live as long as its realm does.

use std::ops::DerefMut;

use boa_engine::Context;
use boa_engine::object::JsObject;
use boa_gc::{Finalize, GcRefCell, Trace};

use super::handle::{Dom, DomRoot};
use super::reflector::{DomObject, ReflectorBase};
use crate::boa::context::JSContext;
use crate::boa::realm::{AutoRealm, CurrentRealm};

/// What the functions of this module and of [`wrap`](super::wrap) can be called with: Boa's own
/// context, or the stand-in's `JSContext` and the guards that stand for it.
///
/// It is the way to write one function that a script thread (which has a `JSContext`) and a
/// native function of Boa (which has a `&mut Context`) both call.
pub trait ContextAccess {
    /// Boa's context, for as long as `self` is borrowed.
    fn boa_context(&mut self) -> &mut Context;
}

impl ContextAccess for Context {
    fn boa_context(&mut self) -> &mut Context {
        self
    }
}

impl ContextAccess for JSContext {
    fn boa_context(&mut self) -> &mut Context {
        &mut self.state().ctx
    }
}

impl ContextAccess for AutoRealm<'_> {
    fn boa_context(&mut self) -> &mut Context {
        DerefMut::deref_mut(self).boa_context()
    }
}

impl ContextAccess for CurrentRealm<'_> {
    fn boa_context(&mut self) -> &mut Context {
        DerefMut::deref_mut(self).boa_context()
    }
}

/// One row of a world's table of prototypes.
#[derive(Trace, Finalize)]
struct Prototype {
    #[unsafe_ignore_trace]
    id: u16,
    object: JsObject,
}

/// What a realm knows about the world it is. It sits in the realm's host data.
#[derive(Trace, Finalize, boa_engine::JsData)]
pub(super) struct WorldData {
    #[unsafe_ignore_trace]
    pub(super) number: u32,
    prototypes: GcRefCell<Vec<Prototype>>,
    document: GcRefCell<Option<Dom<ReflectorBase>>>,
}

impl WorldData {
    /// The prototype that wrappers of the interface `proto_id` have in this world.
    pub(super) fn prototype(&self, proto_id: u16) -> Option<JsObject> {
        self.prototypes
            .borrow()
            .iter()
            .find(|row| row.id == proto_id)
            .map(|row| row.object.clone())
    }
}

/// Makes the current realm a world, with number `number`.
///
/// # Panics
/// If the current realm is a world already.
pub fn install_world(cx: &mut impl ContextAccess, number: u32) {
    let ctx = cx.boa_context();
    let replaced = ctx.realm().host_defined_mut().insert(WorldData {
        number,
        prototypes: GcRefCell::new(Vec::new()),
        document: GcRefCell::new(None),
    });
    assert!(replaced.is_none(), "the current realm is a world already");
}

/// The number of the world that the current realm is, or `None` if it is not one.
pub fn world_number(cx: &mut impl ContextAccess) -> Option<u32> {
    let ctx = cx.boa_context();
    ctx.realm()
        .host_defined()
        .get::<WorldData>()
        .map(|world| world.number)
}

/// Sets the prototype that wrappers of the interface `proto_id` have in the current world, in
/// place of an earlier one.
///
/// # Panics
/// If the current realm is not a world.
pub fn set_world_prototype(cx: &mut impl ContextAccess, proto_id: u16, prototype: &JsObject) {
    let ctx = cx.boa_context();
    let host = ctx.realm().host_defined();
    let world = host
        .get::<WorldData>()
        .expect("the current realm is not a world");
    let mut rows = world.prototypes.borrow_mut();
    match rows.iter_mut().find(|row| row.id == proto_id) {
        Some(row) => row.object = prototype.clone(),
        None => rows.push(Prototype {
            id: proto_id,
            object: prototype.clone(),
        }),
    }
}

/// The prototype that wrappers of the interface `proto_id` have in the current world.
pub fn world_prototype(cx: &mut impl ContextAccess, proto_id: u16) -> Option<JsObject> {
    let ctx = cx.boa_context();
    let host = ctx.realm().host_defined();
    host.get::<WorldData>()?.prototype(proto_id)
}

/// Sets the document of the current world: the DOM object that its global's `document` is.
///
/// # Panics
/// If the current realm is not a world.
pub fn set_world_document<T: DomObject>(cx: &mut impl ContextAccess, document: &T) {
    let handle = Dom::from_ref(document);
    // SAFETY: a DOM object starts with its `Reflector`, which starts with a `ReflectorBase`
    // (`DomObject`), both aligned to 8, and the allocation is traced as what it was made as.
    let base = unsafe { Dom::cast_unchecked::<ReflectorBase>(handle) };
    let ctx = cx.boa_context();
    let host = ctx.realm().host_defined();
    let world = host
        .get::<WorldData>()
        .expect("the current realm is not a world");
    *world.document.borrow_mut() = Some(base);
}

/// The document of the current world, if it has one and it is a `T`.
pub fn world_document<T: DomObject>(cx: &mut impl ContextAccess) -> Option<DomRoot<T>> {
    let ctx = cx.boa_context();
    let base = {
        let host = ctx.realm().host_defined();
        let world = host.get::<WorldData>()?;
        let document = world.document.borrow();
        document.clone()?
    };
    downcast_base(base)
}

/// Reads a handle to a base as a handle to a `T`, if the object is one.
pub(super) fn downcast_base<T: DomObject>(base: Dom<ReflectorBase>) -> Option<DomRoot<T>> {
    if !T::derives(base.proto_id()) {
        return None;
    }
    // SAFETY: the object says it is a `T` or derived from one (`derives`, which is a promise of
    // `DomObject`), and a `T` is at offset 0 of the allocation, as its base is.
    Some(unsafe { Dom::cast_unchecked::<T>(base) }.into())
}
