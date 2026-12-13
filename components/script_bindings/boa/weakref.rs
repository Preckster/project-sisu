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
//!   `downgrade` has (an assertion on the prototype id, an `Rc` made from a reference) is not carried over.
//! - **`unrooted` returns a `DomRoot<T>`**, not an `UnrootedDom<'a, T>` (the doc of `js::dom::WeakRef::unrooted`
//!   says why: a `NoGC` token does not stop an allocation from collecting).
//! - **`MutableWeakRef`, `WeakRefVec`, `WeakRefEntry` and `DOMTracker`**, which Servo has in
//!   `script/dom/bindings/weakref.rs`, are in `js::dom` too and are not re-exported here, because this file
//!   is not where they are named; milestone 4's `script` names them from `js::dom`.
//! - `MallocSizeOf for WeakRef<T>` (zero, as there) is in `servo-malloc-size-of`, feature `boa`.

pub use js::dom::{WeakRef, WeakReferenceable};
