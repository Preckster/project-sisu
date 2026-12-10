// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The seam between Servo's scripting crates and the JavaScript engine.
//!
//! Servo's scripting crates name this crate `js` in their manifests, so every `use js::…` in
//! their files resolves here.
//!
//! - With the feature `spidermonkey`, which is on by default, this crate passes SpiderMonkey
//!   through unchanged: it re-exports `mozjs` whole, macros included.
//! - With the feature `boa` and without `spidermonkey`, it offers the same paths and names on top
//!   of Boa, as far as the first slice of the stand-in goes (see the `boa` module).
//!
//! If both features are on, `spidermonkey` wins and the Boa side is not compiled in, because the
//! two sides use the same names. Cargo features add up, and a build of the whole workspace with
//! `--all-features` must not fail for that.

#[cfg(feature = "spidermonkey")]
pub use mozjs::*;

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
mod boa;

#[cfg(all(feature = "boa", not(feature = "spidermonkey")))]
pub use boa::*;

/// Writes the body of `Traceable::trace` for a type that is traced by hand, in the shape of
/// Boa's `custom_trace!` (`core/gc/src/trace.rs`), so that one text may compile against either
/// engine's trait (decision D2 of `docs/design/boa-swap/milestone-2.md`).
///
/// `this` names `&self`, and `mark` is a function that reports one field. The body calls
/// `mark(&this.field)` for every field that holds something the collector must see, in the order
/// in which they were traced before. Everything that is passed to `mark` must be `Traceable`.
///
/// ```ignore
/// unsafe impl js::gc::Traceable for Pair {
///     js::custom_trace!(this, mark, {
///         mark(&this.first);
///         mark(&this.second);
///     });
/// }
/// ```
///
/// With either feature this expands to
///
/// ```ignore
/// #[inline]
/// unsafe fn trace(&self, tracer: *mut js::jsapi::JSTracer) { /* mark(x) is x.trace(tracer) */ }
/// ```
///
/// For now Boa's side expands in the same way, on the stand-in's `Traceable` (issue 10 of the
/// milestone changes that).
///
/// `mark` takes a `&dyn Traceable`, as Boa's does, so that it can be called on fields of
/// different types. The body cannot reach the tracer itself, so a trace function that needs it
/// (to call back through a tracer of another crate, say) cannot be written with this macro.
#[macro_export]
macro_rules! custom_trace {
    ($this:ident, $marker:ident, $body:expr) => {
        #[inline]
        unsafe fn trace(&self, tracer: *mut $crate::jsapi::JSTracer) {
            // A body that marks nothing does not use these.
            #[allow(unused_variables)]
            let $this = self;
            #[allow(unused_variables)]
            let $marker = |it: &dyn $crate::gc::Traceable| {
                // SAFETY: the implementor must report every field, as with a hand-written
                // `trace`; the tracer is the one that the collector passed in.
                unsafe {
                    $crate::gc::Traceable::trace(it, tracer);
                }
            };
            $body
        }
    };
}
