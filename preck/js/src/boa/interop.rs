// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::interop`: the way from an object of Boa to a `*mut JSObject`, for code that is written
//! for Boa only.
//!
//! This is not a path of `mozjs`: code that has to compile against both engines must not use it.
//! It exists because Boa 0.22 has no public way to turn a `JsObject` into a pointer (decision
//! record 0003 names the topic `raw-handles`), while a test of the memory model has to put an
//! object with its own data, one that holds a handle back to the object that holds it, behind a
//! `Heap`. Milestone 2's wrappers (`js::dom`) will use the same step inside this crate.

use std::ptr::NonNull;

use boa_engine::Context;
use boa_engine::object::JsObject;

use super::context::JSContext;
use super::jsapi::JSObject;
use super::object::{object_box, object_from_raw, object_to_raw};

/// The pointer for `object`, in the realm that `cx` is in.
///
/// As for every function of SpiderMonkey that returns an object that is not rooted yet, the
/// pointer keeps nothing alive: the caller roots it (a `rooted!` slot, a `Heap`) before anything
/// can collect, and keeps `object` until then. Asking twice for one object gives one pointer
/// while something holds it.
pub fn object_to_pointer(cx: &mut JSContext, object: &JsObject) -> *mut JSObject {
    let realm = cx.state().ctx.realm().clone();
    object_to_raw(&object_box(object, &realm))
}

/// The object of the engine that `pointer` points at.
///
/// # Safety
/// `pointer` must point at a live object that this crate made (`object_to_pointer`, a function
/// of `wrappers2` that returns an object, or a wrapper of `js::dom`), and something must keep
/// the object alive (a root, a `Heap`) until this call returns.
pub unsafe fn pointer_to_object(pointer: NonNull<JSObject>) -> JsObject {
    // SAFETY: as for the caller.
    unsafe { object_from_raw(pointer) }.obj.clone()
}

/// Boa's own context, behind a `JSContext`.
///
/// For code that runs a script or makes an object of the engine itself, as the tests of
/// `js::dom` do. It borrows the `JSContext`, so nothing else can use it meanwhile.
pub fn context(cx: &mut JSContext) -> &mut Context {
    &mut cx.state().ctx
}
