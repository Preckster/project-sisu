// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `root.rs` on Boa: the handles of `js::dom` under the names that the crate has (milestone 3, issue 6 of
//! `docs/design/boa-swap/milestone-3.md`, which milestone 2's decision D1 promised).
//!
//! `Dom<T>` and `DomRoot<T>` are `js::dom::Dom<T>` and `js::dom::DomRoot<T>`, the same types and not
//! wrappers of them: a `Gc<T>` of Boa's collector, 8 bytes, `Option` of it 8 bytes. Boa finds its roots by
//! counting, so nothing here keeps a list of them. The table of what stands behind each public item of
//! Servo's `root.rs` is in `docs/design/boa-swap/script-bindings-memory.md`; in short:
//!
//! | `root.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `Dom<T>`, `DomRoot<T>`, `MaybeUnreflectedDom<T>` | `js::dom::Dom`, `DomRoot`, `MaybeUnreflectedDom`, re-exported |
//! | `Root<T>` | [`Root`], an alias: `Root<Dom<T>>` is `DomRoot<T>` and `Root<MaybeUnreflectedDom<T>>` is the `MaybeUnreflectedDom<T>` itself, so the text that names them (`import.rs`, the generator's) is the same on both engines |
//! | `DomSlice` | `js::dom::DomSlice`, whose `as_ref_slice` returns a `RefSlice` (`dom-handles.md`, section 2) |
//! | `rooted_heap_handle` | `js::dom::rooted_heap_handle` |
//! | `StableTraceObject`, `RootCollection`, `STACK_ROOTS`, `trace_roots` | None. There is no list of roots on Boa: the collector counts them. |
//!
//! What is asserted when this crate is compiled is at the end of the file: `Dom` and `DomRoot` are the types
//! of `js::dom`, and a `Dom<T>` and an `Option<Dom<T>>` take 8 bytes for a `T` of alignment 8 and of 16.

pub use js::dom::{Dom, DomRoot, DomSlice, MaybeUnreflectedDom, RefSlice, rooted_heap_handle};

/// What `Root<T>` is for the `T`s that `root.rs` of SpiderMonkey makes one of: the rooted form of a handle.
///
/// SpiderMonkey has one `Root<T>` for every kind of thing that a stack roots (`Root<Dom<T>>` is `DomRoot<T>`,
/// and `Root<MaybeUnreflectedDom<T>>` an object that is not reflected yet). Boa has a rooted form of its own
/// for the first and none for the second: a handle on the stack is a root, and so is a `MaybeUnreflectedDom`.
pub trait Rooted {
    /// The rooted form.
    type Root;
}

impl<T: js::gc::Traceable + 'static> Rooted for Dom<T> {
    type Root = DomRoot<T>;
}

impl<T: js::dom::DomObject> Rooted for MaybeUnreflectedDom<T> {
    type Root = MaybeUnreflectedDom<T>;
}

/// `Root<Dom<T>>` is a [`DomRoot<T>`], and `Root<MaybeUnreflectedDom<T>>` is a [`MaybeUnreflectedDom<T>`].
pub type Root<T> = <T as Rooted>::Root;

/// Compile-time assertions of the issue: the types are the types of `js::dom`, and a handle is as big as a
/// pointer, `Option` of it too, for the alignments that a DOM struct may have (8, and 16 at most).
mod assertions {
    use super::{Dom, DomRoot};

    /// A struct aligned to 8, which holds nothing of the collector's.
    struct Align8(#[allow(dead_code)] u64);

    /// A struct aligned to 16, which holds nothing of the collector's.
    #[repr(align(16))]
    struct Align16(#[allow(dead_code)] u8);

    macro_rules! quiet {
        ($($ty:ident),+) => {
            $(
                // SAFETY: there is nothing in it for the collector to see.
                #[expect(unsafe_code)]
                unsafe impl js::gc::Traceable for $ty {
                    js::custom_trace!(this, mark, {});
                }
                js::impl_finalize!($ty);
            )+
        };
    }

    quiet!(Align8, Align16);

    // The same types: a function pointer coerces from a closure only when the types are equal.
    const _: fn(Dom<Align8>) -> js::dom::Dom<Align8> = |handle| handle;
    const _: fn(js::dom::Dom<Align8>) -> Dom<Align8> = |handle| handle;
    const _: fn(DomRoot<Align8>) -> js::dom::DomRoot<Align8> = |handle| handle;
    const _: fn(js::dom::DomRoot<Align8>) -> DomRoot<Align8> = |handle| handle;

    const _: () = {
        assert!(size_of::<Dom<Align8>>() == 8);
        assert!(size_of::<Option<Dom<Align8>>>() == 8);
        assert!(size_of::<DomRoot<Align8>>() == 8);
        assert!(size_of::<Option<DomRoot<Align8>>>() == 8);
        assert!(align_of::<Align16>() == 16);
        assert!(size_of::<Dom<Align16>>() == 8);
        assert!(size_of::<Option<Dom<Align16>>>() == 8);
        assert!(size_of::<DomRoot<Align16>>() == 8);
        assert!(size_of::<Option<DomRoot<Align16>>>() == 8);
    };
}
