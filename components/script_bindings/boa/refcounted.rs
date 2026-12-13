// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `refcounted.rs` on Boa: `Trusted<T>`, a pointer to a DOM object that may cross threads and keeps its
//! object alive, which is `js::dom::Trusted` (milestone 3, issue 6 of
//! `docs/design/boa-swap/milestone-3.md`; the design is in `preck/js/src/boa/dom/trusted.rs`).
//!
//! | `refcounted.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `Trusted<T>` | `js::dom::Trusted`, re-exported: `new`, `root`, `Clone`, `Send`, `Debug` |
//! | `LiveDOMReferences::destruct()` | [`LiveDOMReferences::destruct`], which is `js::dom::destruct_trusted()` |
//! | `trace_live_domreferences(tracer)` | None. SpiderMonkey asks the embedder to trace the table at each collection; Boa has no such call. The table holds strong handles, which are roots, and an entry is dropped when its last `Trusted` is, by `js::dom::sweep_trusted()`, which the script thread calls at each turn of its loop |
//! | `TrustedReference`, `LIVE_DOM_REFERENCES`, `remove_nulls` | private to `js::dom::trusted` |
//!
//! What differs, for the code that calls it:
//!
//! - **A dropped `Trusted` gives its object back at the next sweep,** not at the next collection:
//!   [`sweep_trusted`] is the call that the script thread makes (milestone 4 puts it in its event loop), and
//!   `Trusted::new` makes it too.
//! - **The bound is `T: DomStruct`,** not `T: DomObject`: `Trusted` reads an address and makes a handle, and
//!   nothing of the reflector (`js::dom` widened it for this issue). Every `DomObject` of the crate is one.
//! - `MallocSizeOf for Trusted<T>` is in `servo-malloc-size-of`, feature `boa`, and measures nothing (SpiderMonkey's
//!   measures the `Arc` of the count).

pub use js::dom::{Trusted, destruct_trusted, sweep_trusted, trusted_entries};

/// The thread's table of the objects that a `Trusted` keeps alive, under the name that Servo gives it.
pub struct LiveDOMReferences;

impl LiveDOMReferences {
    /// Empties the table of the calling thread, before the thread ends. Servo's
    /// `LiveDOMReferences::destruct`; a `Trusted` made before it can no longer be rooted.
    pub fn destruct() {
        destruct_trusted();
    }
}
