// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `CustomAutoRooter`, its guard, the trait `CustomTrace` and the macro `auto_root!`: what `mozjs` has in
//! `js::gc` (its `gc/custom.rs`) for rooting, for the length of a call, a Rust value that holds bare pointers
//! of the engine: a `Vec<JSVal>` or a `Vec<*mut JSObject>` that a `sequence<any>` or a `sequence<object>`
//! argument was converted to.
//!
//! On SpiderMonkey the rooter is on a list that the collector walks, and the collector asks the value what it
//! points at (`CustomTrace::trace`) at each collection. On Boa a root is a counted handle held outside Boa's
//! heap (see `gc`), so the rooter takes one for each thing the value points at when it is made
//! (`CustomTrace::keep`), and holds them until it is dropped.
//!
//! That gives one difference. SpiderMonkey sees what the value holds at the time of each collection, so a
//! pointer pushed into a rooted `Vec` afterwards is rooted too. Here the handles are those of the value as it
//! was given to `CustomAutoRooter::new`, so the guard gives the value out for reading only: it has `Deref`
//! and no `DerefMut`.
//!
//! This file does not name Boa's collector.

use std::ops::{Deref, DerefMut};

use super::context::RawJSContext;
use super::gc::{Handle, Keep, RootKind};
use super::jsapi::JSObject;
use super::jsval::JSVal;
use super::typedarray::{TypedArray, TypedArrayElement};

/// A Rust value that a [`CustomAutoRooter`] can root: one that can say what it points at.
///
/// # Safety
/// `keep` must give a handle for everything of the engine's that the value points at: what it leaves out can
/// be freed while the value is in use.
pub unsafe trait CustomTrace {
    /// The counted handles for what the value points at.
    #[doc(hidden)]
    fn keep(&self) -> Keep;
}

// SAFETY: the one thing that it points at is the object, which `RootKind::keep` takes a handle to.
unsafe impl CustomTrace for *mut JSObject {
    fn keep(&self) -> Keep {
        <Self as RootKind>::keep(self)
    }
}

// SAFETY: as above, for the object or the string of the value, if it has one.
unsafe impl CustomTrace for JSVal {
    fn keep(&self) -> Keep {
        <Self as RootKind>::keep(self)
    }
}

// SAFETY: it points at what its value points at, if it has one.
unsafe impl<T: CustomTrace> CustomTrace for Option<T> {
    fn keep(&self) -> Keep {
        match self {
            Some(value) => value.keep(),
            None => Keep::nothing(),
        }
    }
}

// SAFETY: it points at what its items point at, and each of them is asked.
unsafe impl<T: CustomTrace> CustomTrace for Vec<T> {
    fn keep(&self) -> Keep {
        Keep::several(self.iter().map(CustomTrace::keep).collect())
    }
}

/// Holds a Rust value and, once it is made, the handles that keep alive what the value points at. Make one
/// with `auto_root!`.
pub struct CustomAutoRooter<T> {
    data: T,
    // Never read: it is here to be dropped with the rooter, which gives the handles back.
    _keep: Keep,
}

impl<T: CustomTrace> CustomAutoRooter<T> {
    /// Takes `data` and roots what it points at. The pointers in `data` must be live, as those of a value
    /// that goes into a `rooted!` slot must be.
    pub fn new(data: T) -> Self {
        let keep = data.keep();
        CustomAutoRooter { data, _keep: keep }
    }

    /// The guard through which the value is read. On SpiderMonkey this is what puts the rooter on the
    /// collector's list; here the value is rooted from `new` on, and the guard is the way to it.
    pub fn root(&'_ mut self, _cx: *mut RawJSContext) -> CustomAutoRooterGuard<'_, T> {
        CustomAutoRooterGuard { rooter: self }
    }
}

/// The rooted value of a [`CustomAutoRooter`], for as long as the guard lives. It derefs to the value.
///
/// The type has no bound on `T`, where `mozjs` asks for `CustomTrace`: only `CustomAutoRooter::new` makes
/// one, and it asks.
pub struct CustomAutoRooterGuard<'a, T: 'a> {
    rooter: &'a mut CustomAutoRooter<T>,
}

impl<'a, T: 'a> Deref for CustomAutoRooterGuard<'a, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.rooter.data
    }
}

/// A typed array is a pointer to an object, and nothing that a `&mut` can reach changes the pointer (it has
/// `update`, which writes bytes), so the guard of one can be written through, as `mozjs`'s can.
impl<'a, E: TypedArrayElement + 'a> DerefMut
    for CustomAutoRooterGuard<'a, TypedArray<E, *mut JSObject>>
{
    fn deref_mut(&mut self) -> &mut TypedArray<E, *mut JSObject> {
        &mut self.rooter.data
    }
}

/// The same for a typed array that may be absent (`pixels.as_mut()` of `readPixels`, which writes into the array):
/// a `&mut` of the `Option` reaches the pointer only through the typed array, as above.
impl<'a, E: TypedArrayElement + 'a> DerefMut
    for CustomAutoRooterGuard<'a, Option<TypedArray<E, *mut JSObject>>>
{
    fn deref_mut(&mut self) -> &mut Option<TypedArray<E, *mut JSObject>> {
        &mut self.rooter.data
    }
}

impl<'a, T: 'a + RootKind> CustomAutoRooterGuard<'a, T> {
    /// A handle to the value, as `mozjs`'s guard gives (`seq.handle().iter()`, for a `sequence<any>`). The value
    /// is rooted from `CustomAutoRooter::new` on, and the guard has no `DerefMut` for it, so what the handle
    /// points at is what was rooted.
    pub fn handle(&'a self) -> Handle<'a, T> {
        // SAFETY: the value of a rooter is held by the rooter for as long as the guard lives, and it does not
        // move.
        unsafe { Handle::from_marked_location(&raw const self.rooter.data) }
    }
}

/// Roots a Rust value that holds bare pointers of the engine for the rest of the scope, as the macro of
/// `mozjs` of the same name: `auto_root!(&in(cx) let items = items);`, where `items` is a `Vec<JSVal>`, say.
/// The new variable is a [`CustomAutoRooterGuard`].
#[macro_export]
macro_rules! auto_root {
    (&in($cx:expr) $($t:tt)*) => {
        $crate::auto_root!(in(unsafe { $cx.raw_cx_no_gc() }) $($t)*);
    };
    (in($cx:expr) let $($var:ident)+ = $init:expr) => {
        let mut __root = $crate::gc::CustomAutoRooter::new($init);
        let $($var)+ = __root.root($cx);
    };
    (in($cx:expr) let $($var:ident)+: $type:ty = $init:expr) => {
        let mut __root = $crate::gc::CustomAutoRooter::new($init);
        let $($var)+: $crate::gc::CustomAutoRooterGuard<$type> = __root.root($cx);
    };
}
