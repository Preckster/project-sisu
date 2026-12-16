// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::jsapi`: the types of SpiderMonkey's C++ interface that this slice offers.
//!
//! The types are opaque or minimal. `JSClass` and `JSClassOps` have the fields of SpiderMonkey's,
//! but only `name`, `flags`, `cOps` and, in `JSClassOps`, `finalize` do anything on Boa.

use std::ffi::{CStr, c_char, c_void};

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

/// The kinds of thing that SpiderMonkey's collector traces, with its values. Boa's collector
/// does not ask for anything to be traced, so nothing here is used by the engine; the type is
/// there so that code that names a kind compiles (`script_bindings/trace.rs` passes
/// `TraceKind::Object`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub enum TraceKind {
    /// An object.
    Object = 0,
    /// A big integer.
    BigInt = 1,
    /// A string.
    String = 2,
    /// A getter or setter pair.
    GetterSetter = 3,
    /// A symbol.
    Symbol = 4,
    /// A shape.
    Shape = 5,
    /// Nothing.
    Null = 6,
    /// A base shape.
    BaseShape = 7,
    /// Compiled code.
    JitCode = 8,
    /// A script.
    Script = 9,
    /// A scope.
    Scope = 10,
    /// A shared regular expression.
    RegExpShared = 11,
    /// A property map.
    PropMap = 12,
}

/// The name of a kind of traced thing, as a static C string.
///
/// This is the only one of the tracing functions that does something on Boa, and only because it
/// is a table: it is used to describe what is traced, and nothing else reads it.
///
/// # Safety
/// None needed; `unsafe` as on SpiderMonkey, where it is a foreign function.
pub unsafe fn GCTraceKindToAscii(kind: TraceKind) -> *const c_char {
    let name: &'static CStr = match kind {
        TraceKind::Object => c"Object",
        TraceKind::BigInt => c"BigInt",
        TraceKind::String => c"String",
        TraceKind::GetterSetter => c"GetterSetter",
        TraceKind::Symbol => c"Symbol",
        TraceKind::Shape => c"Shape",
        TraceKind::Null => c"Null",
        TraceKind::BaseShape => c"BaseShape",
        TraceKind::JitCode => c"JitCode",
        TraceKind::Script => c"Script",
        TraceKind::Scope => c"Scope",
        TraceKind::RegExpShared => c"RegExpShared",
        TraceKind::PropMap => c"PropMap",
    };
    name.as_ptr()
}

/// Makes the location `vp` a root until [`RemoveRawValueRoot`], as the function of the same name
/// in `mozjs`'s `js::jsapi`, which takes the raw context. See `js::rust::wrappers2` for the one
/// that takes `&JSContext`; this does the same.
///
/// # Safety
/// `vp` must point at a live `JSVal` that holds a live value, and must stay valid until the root
/// is removed or the runtime ends.
pub unsafe fn AddRawValueRoot(_cx: *mut JSContext, vp: *mut Value, _name: *const c_char) -> bool {
    // SAFETY: as for the caller.
    unsafe { super::roots::add(vp) }
}

/// Ends the root that [`AddRawValueRoot`] made at `vp`. Nothing happens if there is none.
///
/// # Safety
/// None needed beyond a live context; `unsafe` as on SpiderMonkey, where it is a foreign function.
pub unsafe fn RemoveRawValueRoot(_cx: *mut JSContext, vp: *mut Value) {
    super::roots::remove(vp);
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

/// Whether `JS_SetPendingException` records the stack of the script that is running with the exception
/// (`JS::ExceptionStackBehavior`). Boa keeps no stack beside a pending exception, so both do the same here.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionStackBehavior {
    /// Do not record the stack.
    DoNotCapture = 0,
    /// Record the stack.
    Capture = 1,
}

/// The state of a promise (`JS::PromiseState`), as `GetPromiseState` gives it.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromiseState {
    /// Neither fulfilled nor rejected yet.
    Pending = 0,
    /// Fulfilled with a value.
    Fulfilled = 1,
    /// Rejected with a reason.
    Rejected = 2,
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
    /// Called when Boa frees an object made with `JS_NewObject` of this class. The first argument
    /// is null (there is no `GCContext`); the second is the dying object's address.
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
