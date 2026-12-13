// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `dom.rs` on Boa: the cells that DOM objects keep their handles in, which are `js::dom`'s own (milestone 3,
//! issue 6 of `docs/design/boa-swap/milestone-3.md`).
//!
//! | `dom.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `MutDom<T>` | `js::dom::MutDom`, re-exported |
//! | `MutNullableDom<T>` | `js::dom::MutNullableDom`, re-exported |
//! | `UnrootedDom<'a, T>` | `js::dom::UnrootedDom`, re-exported |
//!
//! A cell reports what it holds to the collector, so a handle in a cell is not a root while the cell's owner
//! is alive (`docs/design/boa-swap/dom-cells.md`). The bounds are `T: DomStruct` where Servo's are
//! `T: DomObject`; every `DomObject` of the crate is a `DomStruct` (`reflector.rs`), so a bound that says
//! `DomObject` is enough at the places that name a cell. `MallocSizeOf` of the cells is in
//! `servo-malloc-size-of` (feature `boa`). Servo's `assert_in_script` in each method is not carried over: a
//! handle of `js::dom` is neither `Send` nor `Sync`, so a cell that holds one cannot leave its thread.

pub use js::dom::{DomOnceCell, MutDom, MutNullableDom, UnrootedDom};
