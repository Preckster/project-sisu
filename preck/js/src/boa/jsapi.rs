// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::jsapi`: the types of SpiderMonkey's C++ interface that this slice offers.
//!
//! The types are opaque or minimal. `JSClass` and `JSClassOps` have the fields of SpiderMonkey's,
//! but only `name`, `flags`, `cOps` and, in `JSClassOps`, `finalize` do anything on Boa.

use std::ffi::{c_char, c_void};

pub use super::context::RawJSContext as JSContext;
pub use super::gc::Heap;
pub use super::jsval::Value;

/// An object. Only ever used behind a pointer; see `object.rs` for what the pointer is.
#[repr(C)]
pub struct JSObject {
    _private: [u8; 0],
}

/// A string. Only ever used behind a pointer.
#[repr(C)]
pub struct JSString {
    _private: [u8; 0],
}

/// The tracer that SpiderMonkey's collector passes to `Traceable::trace`. Boa's collector needs
/// none, so there is nothing in it.
#[repr(C)]
pub struct JSTracer {
    _private: [u8; 0],
}

/// The context that SpiderMonkey passes to finalizers. There is nothing in it here.
#[repr(C)]
pub struct GCContext {
    _private: [u8; 0],
}

/// Principals of a realm. Not used by this slice.
#[repr(C)]
pub struct JSPrincipals {
    _private: [u8; 0],
}

/// Options for a new realm. Not used by this slice.
#[derive(Default)]
pub struct RealmOptions {
    _private: (),
}

pub use boa_engine::realm::Realm;

/// Why a collection is run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GCReason {
    /// A call of the API: the only reason this slice has.
    API,
}

/// Whether the new-global hook of the embedding runs. Not used by this slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnNewGlobalHookOption {
    /// Run the hook.
    FireOnNewGlobalHook,
    /// Do not.
    DontFireOnNewGlobalHook,
}

/// Class flag: the finalizer must run on the thread that owns the object. Boa's finalizers
/// always do, so the flag has no effect.
pub const JSCLASS_FOREGROUND_FINALIZE: u32 = 1 << 20;

/// A hook of a class that this slice does not call. It exists so that the fields of
/// `JSClassOps` are there; setting one to anything but `None` is accepted and ignored.
pub type UnsupportedHook = unsafe extern "C" fn();

/// The operations of a class.
#[repr(C)]
pub struct JSClassOps {
    /// Not called on Boa.
    pub addProperty: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub delProperty: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub enumerate: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub newEnumerate: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub resolve: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub mayResolve: Option<UnsupportedHook>,
    /// Called when Boa frees an object made with `JS_NewObject` of this class. Boa passes null
    /// for both arguments.
    pub finalize: Option<unsafe extern "C" fn(*mut GCContext, *mut JSObject)>,
    /// Not called on Boa.
    pub call: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub construct: Option<UnsupportedHook>,
    /// Not called on Boa.
    pub trace: Option<UnsupportedHook>,
}

// SAFETY: a table of function pointers, as on SpiderMonkey.
unsafe impl Sync for JSClassOps {}

/// A class of objects.
#[repr(C)]
pub struct JSClass {
    /// The name.
    pub name: *const c_char,
    /// The flags.
    pub flags: u32,
    /// The operations.
    pub cOps: *const JSClassOps,
    /// Not used on Boa.
    pub spec: *const c_void,
    /// Not used on Boa.
    pub ext: *const c_void,
    /// Not used on Boa.
    pub oOps: *const c_void,
}

// SAFETY: classes are statics that nothing writes to, as on SpiderMonkey.
unsafe impl Sync for JSClass {}
