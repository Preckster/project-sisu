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

use boa_engine::object::JsObject;

use super::context::JSContext;
use super::jsapi::JSObject;
use super::object::{object_box, object_to_raw};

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
