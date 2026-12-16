// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `finalize.rs` on Boa: nothing, on purpose (milestone 3, issue 6 of `docs/design/boa-swap/milestone-3.md`,
//! and decision D9 of that document).
//!
//! The file holds the generic finalizers that a SpiderMonkey class calls when its object is collected. A DOM
//! object on Boa is a value that the collector drops itself, so no class has a finalizer and the Boa glue
//! writes none:
//!
//! | `finalize.rs` (SpiderMonkey) | On Boa |
//! | --- | --- |
//! | `finalize_common::<T>(this)`: frees the `Box<T>` of the object and gives back its associated memory (`drop_memory`) | The collector drops the object, and the reflector's `Drop` gives back the bytes that it counted (`js::dom::Reflector`; `dom-wrappers.md`, section 4). A `T` that forgets to call `drop_memory` loses nothing, as the module says |
//! | `finalize_weak_referenceable::<T>(this)`: the same for an `Rc<T>` | The same: there is no `Rc` (`weakref.rs`) |
//! | `finalize_global::<T>(obj, this)` and `do_finalize_global`: frees the table of the protos and interface objects that a global holds in a reserved slot | Issue 22 (global interfaces): the world of a realm holds its table of prototypes in the realm's host data (`js::dom::install_world`), which the realm's own `Trace` and `Drop` free |
//!
//! Nothing imports these names on Boa (`import.rs` lists none), and nothing in this crate calls them. The
//! binding generator's `CGClassFinalizeHook` (decision D9, 11,481 lines of SpiderMonkey's output with the
//! trace hook) has no counterpart, so there is no stub to count.
