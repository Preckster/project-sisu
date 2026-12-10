// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::context`: the token that says "script may run here".
//!
//! `JSContext` and `NoGC` keep SpiderMonkey's rules: a function that may collect garbage takes
//! `&mut JSContext`; one that cannot takes `&NoGC`, which a `&JSContext` turns into; and while a
//! `&NoGC` is alive, no `&mut JSContext` can be made.

use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

use boa_engine::{Context, JsError};

/// What `*mut js::jsapi::JSContext` points at on Boa: Boa's context and the exception that is
/// pending on it, as SpiderMonkey keeps one per context.
pub struct RawJSContext {
    pub(crate) ctx: Context,
    pub(crate) pending_exception: Option<JsError>,
}

/// A wrapper for the pointer to the context of a [`Runtime`](super::rust::Runtime). Every
/// function that takes `&mut JSContext` can collect garbage; one that takes `&JSContext` cannot.
pub struct JSContext {
    pub(crate) ptr: NonNull<RawJSContext>,
    // A zero-sized token, kept here so that `&mut NoGC` can be handed out safely.
    no_gc: NoGC,
}

impl JSContext {
    /// Wraps the pointer to a context.
    ///
    /// # Safety
    /// `cx` must point to a live context, and only one `JSContext` for it may exist at a time,
    /// except for the ones that `AutoRealm` and `CurrentRealm` make and keep borrowed.
    pub unsafe fn from_ptr(cx: NonNull<RawJSContext>) -> JSContext {
        JSContext {
            ptr: cx,
            no_gc: NoGC(()),
        }
    }

    /// The `NoGC` token for as long as `self` is borrowed.
    #[inline]
    #[must_use]
    pub fn no_gc(&self) -> &NoGC {
        &NoGC(())
    }

    /// The `NoGC` token, mutably, for as long as `self` is borrowed mutably.
    #[inline]
    #[must_use]
    pub fn no_gc_mut(&mut self) -> &mut NoGC {
        &mut self.no_gc
    }

    /// The pointer to the context, for a call that may collect.
    ///
    /// # Safety
    /// Use the result as the argument of the call and do not keep it.
    pub unsafe fn raw_cx(&mut self) -> *mut RawJSContext {
        self.ptr.as_ptr()
    }

    /// The pointer to the context, for a call that cannot collect.
    ///
    /// # Safety
    /// Use the result as the argument of the call and do not keep it.
    pub unsafe fn raw_cx_no_gc(&self) -> *mut RawJSContext {
        self.ptr.as_ptr()
    }

    pub(crate) fn state(&mut self) -> &mut RawJSContext {
        // SAFETY: a `JSContext` points to a live context (see `from_ptr`), and `&mut self`
        // makes sure that no other reference through this wrapper exists.
        unsafe { self.ptr.as_mut() }
    }
}

impl AsMut<JSContext> for JSContext {
    fn as_mut(&mut self) -> &mut JSContext {
        self
    }
}

impl Deref for JSContext {
    type Target = NoGC;

    fn deref(&self) -> &NoGC {
        self.no_gc()
    }
}

impl DerefMut for JSContext {
    fn deref_mut(&mut self) -> &mut NoGC {
        self.no_gc_mut()
    }
}

/// A token that says that no garbage collection can happen while it is alive. It cannot be made
/// except from a [`JSContext`] (or from nothing, with `unsafe`).
pub struct NoGC(());

impl NoGC {
    /// A token from nothing.
    ///
    /// # Safety
    /// No `JSContext` or other `NoGC` may be alive while this one is.
    pub unsafe fn new() -> Self {
        NoGC(())
    }
}
