// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `cell.rs` on Boa: `DomRefCell`, which is `js::dom`'s (milestone 3, issue 6 of
//! `docs/design/boa-swap/milestone-3.md`).
//!
//! | `cell.rs` (SpiderMonkey) | Here |
//! | --- | --- |
//! | `DomRefCell<T>`, `Ref`, `RefCell`, `RefMut` | `js::dom::DomRefCell` and the standard cell types, re-exported |
//! | `borrow_for_layout`, `borrow_mut_for_layout`, `borrow_for_script_deallocation`, `safe_borrow_mut`, `safe_try_borrow_mut`, `borrow`, `borrow_mut`, `try_borrow`, `try_borrow_mut`, `take` | the same methods of `js::dom::DomRefCell`, without Servo's `assert_in_script` and `assert_in_layout` |
//! | `JSTraceable for DomRefCell<T>` | Boa's `Trace` of `js::dom::DomRefCell`, which leaves out a cell that is borrowed mutably while a collection runs (`dom-cells.md`) |
//! | `CustomTraceable for DomRefCell<T>` | Here: the same rule, through `try_borrow` |
//! | `MallocSizeOf`, `MallocConditionalSizeOf` | `servo-malloc-size-of`, feature `boa` |

pub use js::dom::{DomRefCell, Ref, RefCell, RefMut};

use crate::CustomTraceable;

// SAFETY: as for `Trace` of `js::dom::DomRefCell`, which does the same for a `Trace` content: a cell that is
// borrowed mutably while the collector looks at it is left out of all three methods, which keeps what it
// holds alive as roots until the borrow ends, and a shared borrow does not matter, because nothing writes
// during a collection.
#[expect(unsafe_code)]
unsafe impl<T: CustomTraceable> CustomTraceable for DomRefCell<T> {
    js::custom_trace!(this, mark, mark_custom: CustomTraceable, {
        if let Ok(value) = this.try_borrow() {
            mark_custom(&*value);
        }
    });
}
