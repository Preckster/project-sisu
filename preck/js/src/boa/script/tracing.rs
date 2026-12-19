// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 3 of `docs/design/boa-swap/milestone-4.md` (tracing and the DOM traits):
//! `Rootable` and `Traceable` at `js::rust`, and `Initialize` at `js::gc`. Each submodule is re-exported, with a
//! glob, by the module of `js` of the same name (decision D4), so a name added here is found at the path that
//! `mozjs` gives it.
//!
//! # What is not here: `Traceable` for `Rc<T>`
//!
//! `mozjs` has `Traceable for Rc<T>` (and for `RefCell<T>`, `Duration`, `Instant` and other types of `std`), and
//! `script` relies on it: in `RootedTraceableBox<Rc<..>>` and in the fields of structs that derive
//! `JSTraceable`. On Boa the trait is `boa_gc::Trace`, and neither the trait nor `Rc` is this crate's, so Rust's
//! orphan rule does not let the stand-in write the impl (Boa's own `boa_gc` has one for `Rc<str>` only). It has
//! to be written in `boa_gc`, a change to Boa; the pull request of issue 3 gives the types that need it. The
//! rule for it, which the milestone-2 check (section 3, item 5) gives, is that a handle must be reached by one
//! traced path only: an `Rc<T>` is a shared owner, so its `Trace` must report `T` when the `Rc` is the only
//! owner (`Rc::strong_count` is 1), and nothing when it is shared.

/// Re-exported by `js::jsapi`.
pub mod jsapi {}
/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {}
/// Re-exported by `js::glue`.
pub mod glue {}
/// Re-exported by `js::jsval`.
pub mod jsval {}
/// Re-exported by `js::rust`.
pub mod rust {
    // `mozjs`'s `js::rust` re-exports everything of its `gc` (`pub use crate::gc::*`), `Rootable` and `Traceable`
    // among them. The stand-in's `js::rust` names only what code used when it was written.
    pub use crate::boa::gc::{Rootable, Traceable};
}
/// Re-exported by `js::gc`.
pub mod gc {
    /// A GC-safe default for a type, if there is one. `mozjs`'s `js::gc::Initialize`, which a type that is
    /// held in a rooting slot implements (`Slottable` of `htmlslotelement.rs`). Boa's rooting slots start from
    /// a value that the caller gives, so nothing in the stand-in calls it; it is here so that the impls of
    /// `script` compile unchanged.
    pub trait Initialize: Sized {
        /// Creates a default value. If there is no meaningful default possible, returns `None`.
        ///
        /// # Safety
        ///
        /// The default must not be a value that can be meaningfully collected.
        unsafe fn initial() -> Option<Self>;
    }

    impl<T> Initialize for Option<T> {
        unsafe fn initial() -> Option<Self> {
            Some(None)
        }
    }
}
