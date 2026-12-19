// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `weakref.rs` on Boa: weak references to DOM objects, which are `js::dom`'s, on Boa's `WeakGc` (milestone 3,
//! issue 6 of `docs/design/boa-swap/milestone-3.md`; the design is `docs/design/boa-swap/weak-refs.md`).
//!
//! | `weakref.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `WeakRef<T>` | `js::dom::WeakRef`, re-exported: `new`, `root`, `unrooted`, `is_alive`, `Clone`, `Eq`, `Hash`, `PartialEq`, `PartialEq<T>` |
//! | `WeakReferenceable` | `js::dom::WeakReferenceable`, re-exported |
//!
//! What is not matched, and why it does not matter to the code that calls it:
//!
//! - **`WeakReferenceable` has no `IDLInterface` or `DomObject` supertraits.** It is a `DomStruct`, and any DOM
//!   object can be weakly referenced, not only the leaf of an interface that is marked `weakReferenceable` (an
//!   `Rc`'s `Weak`, there). The marker stays, so that the 180 bounds `T: WeakReferenceable` and the `impl
//!   WeakReferenceable for X {}` that the generator writes compile unchanged. The text that Servo's
//!   `downgrade` has (the class's `downgrade_weak` function, an `Rc` made from a reference) is not carried over.
//! - **A weak reference may name a parent type of the object's class, as Servo's since the first monthly merge
//!   (a `WeakRef<Element>` to an `HTMLDivElement`; `T` of `downgrade` need not be the concrete type).** Nothing
//!   has to be matched for that: `WeakRef::new` makes the handle again from the reference whatever its type
//!   (`Gc::from_ref`, which a derived struct's start allows), `root` gives the whole object back as a `T`, and
//!   `downgrade` does not panic for a parent type. `preck/js/tests/weak_refs.rs` has the test
//!   (`a_weak_reference_can_be_made_from_a_parent_type_and_roots_to_the_whole_object`).
//! - **`unrooted` returns a `DomRoot<T>`**, not an `UnrootedDom<'a, T>` (the doc of `js::dom::WeakRef::unrooted`
//!   says why: a `NoGC` token does not stop an allocation from collecting).
//! - **`MutableWeakRef`, `WeakRefVec`, `WeakRefEntry` and `DOMTracker`**, which Servo has in
//!   `script/dom/bindings/weakref.rs`, are in `js::dom` too and are not re-exported here, because this file
//!   is not where they are named; milestone 4's `script` names them from `js::dom`.
//! - `MallocSizeOf for WeakRef<T>` (zero, as there) is in `servo-malloc-size-of`, feature `boa`.

pub use js::dom::{WeakRef, WeakReferenceable};
