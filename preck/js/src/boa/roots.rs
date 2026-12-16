// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The raw value roots: `AddRawValueRoot` and `RemoveRawValueRoot`.
//!
//! On SpiderMonkey, `AddRawValueRoot(cx, vp, name)` makes the location `vp` a root until
//! `RemoveRawValueRoot(cx, vp)`: whatever value is in `*vp` at a collection is kept alive.
//! `script_bindings/permanent_root.rs` uses it on the value of a `Heap<JSVal>` that sits inside
//! an object of the DOM.
//!
//! On Boa a root is a counted handle held outside Boa's heap. So the thread has a table, outside
//! the heap, from the address `vp` to one counted handle ([`Keep`]) to what `*vp` holds. The
//! entry is the "leaked slot": it lives until it is removed, whatever happens to the memory at
//! `vp`. The table holds the handle strongly and nothing traces it, so it is a root.
//!
//! SpiderMonkey reads `*vp` at each collection, so a root follows a value that is written later.
//! Boa has no such step, so a write that goes through a slot of the stand-in (`Heap::set`,
//! `MutableHandle::set`, `RootedGuard::set`) updates the entry as well (`follow`), and a write
//! through a bare pointer is not seen (see the pull request's list of differences).
//!
//! This file does not name Boa's collector.

use std::cell::RefCell;
use std::collections::HashMap;

use super::gc::{Keep, RootKind};
use super::jsval::JSVal;

thread_local! {
    static RAW_ROOTS: RefCell<HashMap<usize, Keep>> = RefCell::new(HashMap::new());
}

/// Makes `vp` a root: the value in it now is kept alive until [`remove`]. Adding a location that
/// is a root already replaces its entry, as on SpiderMonkey, where one removal ends it.
///
/// # Safety
/// `vp` must point at a live `JSVal`, and what it holds must be alive.
pub(crate) unsafe fn add(vp: *mut JSVal) -> bool {
    assert!(!vp.is_null(), "a raw value root needs a location");
    // SAFETY: the caller promises that `vp` is live and holds a live value.
    let keep = <JSVal as RootKind>::keep(unsafe { &*vp });
    let replaced = RAW_ROOTS.with(|roots| roots.borrow_mut().insert(vp as usize, keep));
    drop(replaced);
    true
}

/// Ends the root at `vp`. Nothing happens if there is none, as on SpiderMonkey. `vp` is not read,
/// so it may point at memory that is gone.
pub(crate) fn remove(vp: *mut JSVal) {
    let removed = RAW_ROOTS
        .try_with(|roots| roots.borrow_mut().remove(&(vp as usize)))
        .ok()
        .flatten();
    drop(removed);
}

/// Called after a slot of the stand-in has been given a new value: if its address is a root, the
/// entry takes the new value's handle, made by `keep`.
pub(crate) fn follow(address: usize, keep: impl FnOnce() -> Keep) {
    let replaced = RAW_ROOTS
        .try_with(|roots| {
            roots
                .borrow_mut()
                .get_mut(&address)
                .map(|entry| std::mem::replace(entry, keep()))
        })
        .ok()
        .flatten();
    // Dropped after the table is let go of, as in `add`.
    drop(replaced);
}

/// Ends every root of this thread. Called when a runtime ends, before the thread's other state
/// goes: SpiderMonkey drops its roots with the runtime too.
pub(crate) fn clear() {
    let all = RAW_ROOTS
        .try_with(|roots| std::mem::take(&mut *roots.borrow_mut()))
        .ok();
    drop(all);
}
