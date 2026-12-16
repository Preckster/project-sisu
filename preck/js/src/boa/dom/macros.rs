// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The macro that `#[dom_struct]` calls, to write on Boa what a DOM struct promises
//! ([`DomStruct`](super::DomStruct)). On SpiderMonkey `js::dom_struct_impl!` writes nothing, so
//! `components/dom_struct` has no feature of its own and writes the same text for either engine.
//!
//! What it writes for a struct `Name` whose first field is `first`:
//!
//! - `unsafe impl DomStruct for Name {}`, which is what lets `Dom::new` take a `Name`;
//! - for a struct without generics, a compile-time assertion that `Name` is aligned to 16 at most
//!   (`MAX_ALIGN`; the same refusal as `Dom::new`, here at the struct and not where it is first
//!   allocated), and that `first` is at offset 0 (the parent, or the `Reflector`, which is what
//!   lets a handle to a derived struct be read as one to its parent). A struct with generics gets
//!   no assertion here, because a `const` cannot name a type that is not yet one: `Dom::new`
//!   makes the assertion about alignment for each type that it is called with.
//!
//! It does not write `Inherits<Parent>`: that needs to know which prototype ids the struct's
//! descendants have, which only the binding generator knows (it writes `DerivedFrom` for every
//! pair on SpiderMonkey). See `docs/design/boa-swap/dom-structs.md`.

/// Writes the promises of a DOM struct on Boa; nothing on SpiderMonkey. Called by
/// `#[dom_struct]` with the generics, the `where` clause, the type and the name of the first
/// field, so a hand-written call is not needed. The two bracketed groups are as in
/// `js::impl_finalize!`.
#[macro_export]
macro_rules! dom_struct_impl {
    ([] [$($where_clause:tt)*] $ty:ty, $first:ident) => {
        // SAFETY: `#[dom_struct]` made the struct `#[repr(C)]`, which puts the first field at
        // offset 0, and the constants below refuse an alignment above 16. The third promise, that
        // a value is only handed out once it is in the collector, is the rule for DOM structs
        // that `crown` enforces on SpiderMonkey and `DomStruct` documents.
        #[allow(unsafe_code)]
        unsafe impl $crate::dom::DomStruct for $ty $($where_clause)* {}

        const _: () = {
            assert!(
                ::std::mem::align_of::<$ty>() <= $crate::dom::MAX_ALIGN,
                "js::dom: the alignment of a DOM object must be 16 or less, or it cannot be found again from a reference to its parent"
            );
            assert!(
                ::std::mem::offset_of!($ty, $first) == 0,
                "js::dom: the first field of a DOM struct (its parent, or the reflector) must be at offset 0"
            );
        };
    };
    ([$($generics:tt)+] [$($where_clause:tt)*] $ty:ty, $first:ident) => {
        // SAFETY: as above, and `Dom::new` refuses an alignment above 16 for each type it is
        // called with.
        #[allow(unsafe_code)]
        unsafe impl $($generics)+ $crate::dom::DomStruct for $ty $($where_clause)* {}
    };
}
