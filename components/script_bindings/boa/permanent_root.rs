// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `permanent_root.rs` on Boa: a manual root for one value, which lasts until it is dropped (milestone 3,
//! issue 6 of `docs/design/boa-swap/milestone-3.md`).
//!
//! SpiderMonkey adds the value's address to its list of roots (`AddRawValueRoot`) and takes it off when the
//! root is dropped (`RemoveRawValueRoot`, which asks for the runtime: `Runtime::get()`). Boa has no list: a
//! handle is a root unless the `Trace` of an object in the collector reports it. A `Heap<JSVal>` is a counted
//! handle that its owner can set, so **the root is the `Heap` itself**, and it has the two properties that
//! `PermanentRoot` needs:
//!
//! - it keeps its value alive for as long as it exists, wherever it lives, because **its `Trace` reports
//!   nothing** (below): a `PermanentRoot` that sits in a struct inside the collector (a
//!   `#[derive(JSTraceable)]` field, as `RootedCallback` and `RootedPromise` hold it) is not a field that the
//!   struct traces, so the handle stays a root and does not become an edge of the graph;
//! - it lets go when it is dropped, which is `Heap`'s own `Drop`: nothing asks the runtime, so there is no
//!   `Runtime::get()` to call, and a root that is dropped after the runtime is gone is harmless.
//!
//! The safety rule of the SpiderMonkey version (the root is valid only as long as it is never moved after
//! `init`) does not apply: the handle is counted in the allocation that holds the value, not in a list by
//! address. `init` keeps its signature, and its two arguments that Boa does not need (`cx`, the name of the
//! root, which SpiderMonkey shows in its reports).

use std::ffi::CStr;

use js::context::JSContext;
use js::jsapi::{Heap, JSObject};
use js::jsval::{JSVal, ObjectValue};
use malloc_size_of::{MallocSizeOf, MallocSizeOfOps};

/// A manual GC root that will exist until this PermanentRoot is dropped.
///
/// Maintains a GC root for the contained value until this object is dropped.
#[derive(Default)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::allow_unrooted_interior)]
pub struct PermanentRoot(Heap<JSVal>);

impl PermanentRoot {
    /// Add a GC root for the provided JS object.
    ///
    /// # Safety
    /// - `object` must point to a live object of the engine.
    /// - This must only be called once per instance of `PermanentRoot`.
    ///
    /// (SpiderMonkey's version also asks that the `PermanentRoot` is not moved afterwards, which is a rule of
    /// its list of roots by address. It does not bind here.)
    #[expect(unsafe_code)]
    pub unsafe fn init(&self, _cx: &JSContext, object: *mut JSObject, _name: &CStr) {
        self.0.set(ObjectValue(object));
    }
}

// SAFETY: it reports nothing, on purpose: the handle in it must stay a root, and a handle is a root exactly
// when no `Trace` of an object in the collector reports it (see the module's documentation).
#[expect(unsafe_code)]
unsafe impl js::gc::Traceable for PermanentRoot {
    js::custom_trace!(this, mark, {});
}

js::impl_finalize!(PermanentRoot);

impl MallocSizeOf for PermanentRoot {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        // The value is the engine's ("mozjs value" on SpiderMonkey).
        0
    }
}
