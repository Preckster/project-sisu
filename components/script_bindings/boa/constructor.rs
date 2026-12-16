// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `constructor.rs` on Boa: what a generated constructor does around the call of the interface's `Constructor`
//! (milestone 3, issue 11 of `docs/design/boa-swap/milestone-3.md`). `lib.rs` includes this file in place of
//! `constructor.rs` under `--features boa`.
//!
//! | `constructor.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `call_default_constructor::<D>(cx, args, global, proto_id, ctor_name, creator, constructor)`: throws if `!args.is_constructing()`, finds the prototype of `new.target` (`get_desired_proto`), calls `constructor` | [`call_default_constructor`]: the same, with `new.target` as the `this` of the native function (a value, `undefined` when the function was called without `new`) and the check of `new` in [`generic_constructor`](crate::utils::generic_constructor), which every constructor goes through first |
//! | `NamespaceInit`, `CallbackInit`, `InterfaceInit`, `InitType` and the `create_*` functions | `interface.rs` of this directory: they make objects in a realm, which is not what a constructor does |
//!
//! `call_html_constructor`, the other half of the constructors, is a method of `DomHelpers` (`interfaces.rs`), because
//! the HTML spec's algorithm needs the custom element registry, which `script` has.

use std::ptr;

use js::context::JSContext;
use js::dom::interface::JsValue;
use js::jsapi::JSObject;
use js::rooted;
use js::rust::HandleObject;

use crate::codegen::PrototypeList;
use crate::interface::get_desired_proto;

/// The body of a generated constructor that makes its object with `new.target`'s prototype: finds
/// `new_target.prototype` (or the world's prototype of the interface `proto_id`, if that is not an object) and
/// calls `constructor` with it as the `proto` that the interface's `Constructor` takes. Returns `false`, with an
/// exception pending, if reading the prototype threw or `constructor` failed.
///
/// `creator` is the interface's `CreateInterfaceObjects`, which makes the prototype object if the realm does not
/// have it yet (the interface is defined eagerly, so it has, in a realm that was made by `define_exposed_interfaces`).
///
/// The caller has checked that the function was called with `new` (`generic_constructor`).
pub fn call_default_constructor<G>(
    cx: &mut JSContext,
    new_target: &JsValue,
    global: &G,
    proto_id: PrototypeList::ID,
    creator: fn(&mut JSContext, HandleObject),
    constructor: impl FnOnce(&mut JSContext, &G, HandleObject) -> bool,
) -> bool {
    rooted!(&in(cx) let mut desired_proto = ptr::null_mut::<JSObject>());
    if get_desired_proto(
        cx,
        new_target,
        proto_id,
        creator,
        desired_proto.handle_mut(),
    )
    .is_err()
    {
        return false;
    }

    constructor(cx, global, desired_proto.handle())
}
