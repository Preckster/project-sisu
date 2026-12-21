// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::glue`: the functions of `mozjs`'s glue that the stand-in offers.
//!
//! So far only the tracing call that `script_bindings/trace.rs` makes. On Boa it does nothing,
//! because Boa's collector never asks for a trace: a `Heap` is found through the counted handle
//! it holds, and reports that handle to Boa's `Trace` (see `gc`).

use std::ffi::c_char;

use super::jsapi::{Heap, JSObject, JSTracer};
// The names that the scripting crates need, one module for each issue of milestone 4 (`script/`, decision D4).
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::clone::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::execution::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::globals::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::promises::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::runtime::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::tracing::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::values::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::web::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::webapis::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::window_proxy::glue::*;
#[allow(unused_imports)] // Empty until an issue of milestone 4 adds names.
pub use super::script::workers::glue::*;

/// Tells SpiderMonkey's collector that `objp` holds an object, during a trace.
///
/// **A no-op on Boa.** Nothing calls a trace on Boa's side, so there is nothing to tell. The
/// object that `objp` holds is kept alive, or not, by the counted handle in the `Heap` itself.
///
/// # Safety
/// As on SpiderMonkey, `trc` must be the tracer that the collector passed in and `objp` a
/// `Heap` that lives at least until the end of the trace. None of that is checked here.
pub unsafe fn CallObjectTracer(
    _trc: *mut JSTracer,
    _objp: *mut Heap<*mut JSObject>,
    _name: *const c_char,
) {
}
