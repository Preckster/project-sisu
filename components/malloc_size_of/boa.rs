// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `MallocSizeOf` for the memory model of the Boa build (`js::dom`).
//!
//! On SpiderMonkey the handles and cells of the DOM (`Dom<T>`, `MutDom<T>`, `DomRefCell<T>` and the rest)
//! are types of `script_bindings`, which writes their `MallocSizeOf`. On Boa they are `js::dom`'s own types
//! (milestone 3, issue 6 of `docs/design/boa-swap/milestone-3.md`: the types are the same types), and the
//! orphan rules say where the impl of a trait for a type that two other crates own can be: in the crate of
//! the trait or in the crate of the type. `preck-js` does not depend on this crate (it would bring
//! WebRender into every test of `js::dom`), so the impls are here, behind the feature `boa`, which only
//! `servo-script-bindings` turns on, from its own feature of the same name.
//!
//! What is measured is what SpiderMonkey's impls measure, and nothing more: **zero for a handle**, as on
//! SpiderMonkey ("see the comment on `MallocSizeOf for Dom<T>`": a handle is something like an `Rc`, and it is
//! not clear how to avoid counting an object twice, so none is followed), the contents of a `DomRefCell`, and
//! zero for what the other types own that is not DOM data. A `Trusted<T>` is not measured here as
//! SpiderMonkey's is (the `Arc` of its count, conditionally); the difference is a few words for each.

use js::dom::{
    AssociatedMemory, DOMTracker, Dom, DomOnceCell, DomRefCell, DomRoot, DomStruct, MutDom,
    MutNullableDom, MutableWeakRef, Reflector, Trusted, WeakRef, WeakRefVec, WeakReferenceable,
};

use crate::{MallocConditionalSizeOf, MallocSizeOf, MallocSizeOfOps};

impl<T: js::gc::Traceable + 'static> MallocSizeOf for Dom<T> {
    /// A handle: not followed (see the module's documentation).
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        0
    }
}

impl<T: js::gc::Traceable + 'static> MallocSizeOf for DomRoot<T> {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        0
    }
}

macro_rules! cell {
    ($($ty:ident),+ $(,)?) => {
        $(
            impl<T: DomStruct> MallocSizeOf for $ty<T> {
                fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
                    // See `MallocSizeOf for Dom<T>`.
                    0
                }
            }
        )+
    };
}

cell!(MutDom, MutNullableDom, DomOnceCell);

macro_rules! weak {
    ($($ty:ident),+ $(,)?) => {
        $(
            impl<T: WeakReferenceable> MallocSizeOf for $ty<T> {
                fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
                    0
                }
            }
        )+
    };
}

weak!(WeakRef, MutableWeakRef, WeakRefVec, DOMTracker);

impl<T: DomStruct> MallocSizeOf for Trusted<T> {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        0
    }
}

impl<T: MallocSizeOf> MallocSizeOf for DomRefCell<T> {
    fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        self.borrow().size_of(ops)
    }
}

impl<T: MallocConditionalSizeOf> MallocConditionalSizeOf for DomRefCell<T> {
    fn conditional_size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        self.borrow().conditional_size_of(ops)
    }
}

impl<T: js::dom::AssociatedMemorySize> MallocSizeOf for Reflector<T> {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        // The wrappers are objects of the engine, which the engine measures; the associated memory is
        // what the object reports to the collector (`AssociatedMemory`), not what the report counts.
        0
    }
}

impl MallocSizeOf for AssociatedMemory {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        0
    }
}
