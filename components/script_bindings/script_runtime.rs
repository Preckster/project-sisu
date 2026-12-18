/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use js::context::JSContext;
#[cfg(feature = "spidermonkey")]
use js::jsapi::JS::{HeapState, RuntimeHeapState};

thread_local!(
    static THREAD_ACTIVE: Cell<bool> = const { Cell::new(true) };
);

pub fn runtime_is_alive() -> bool {
    THREAD_ACTIVE.with(|t| t.get())
}

// SpiderMonkey's: it reads the heap state of the engine. Boa's is below.
#[cfg(feature = "spidermonkey")]
/// Whether a GC collection is in progress.
/// Mainly useful for (debug) assertions.
pub fn during_gc_collection() -> bool {
    // SAFETY: `RuntimeHeapState` only reads thread-local runtime state and has no preconditions.
    matches!(
        unsafe { RuntimeHeapState() },
        HeapState::MajorCollecting | HeapState::MinorCollecting
    )
}

/// Whether a GC collection is in progress, on Boa: whether the collector is freeing values on this thread
/// (`js::gc::collection_in_progress`, milestone 4). A `Drop` that must not call into the collector asks it, as
/// `document_loader.rs` in `script` does.
#[cfg(not(feature = "spidermonkey"))]
pub fn during_gc_collection() -> bool {
    js::gc::collection_in_progress()
}

pub fn mark_runtime_dead() {
    THREAD_ACTIVE.with(|t| t.set(false));
}

// SpiderMonkey's: the runtime of the thread, as a temporary workaround that the comment below says every caller will drop for a `&mut JSContext`. Boa's is below.
#[cfg(feature = "spidermonkey")]
/// Get the current JSContext for the running thread.
///
/// ## Safety
/// Using this function is unsafe because no other JSContext may be constructed apart from initial ones,
/// but because we are still working on passing down &mut SafeJSContext references,
/// this function is provided as temporary workaround/placeholder.
///
/// As such all it's usages will need to be eventually replaced with proper &mut SafeJSContext references.
pub unsafe fn temp_cx() -> JSContext {
    unsafe { JSContext::from_ptr(js::rust::Runtime::get().unwrap()) }
}

/// Get the current JSContext for the running thread, on Boa (milestone 4).
///
/// This is `JSContext::get_from_thread`: the context of the innermost native function that is running on the
/// thread, or the runtime's if none is. `JSContext::from_ptr` of the runtime's context would panic inside a native
/// function (the function's own `JSContext` is the one to use there), and the callers of this, the parsers, run from
/// script as well (`document.write`, `innerHTML`).
///
/// ## Safety
/// As on SpiderMonkey: no other `JSContext` of the thread may be in use while the result is, and the thread must
/// have a runtime.
#[cfg(not(feature = "spidermonkey"))]
pub unsafe fn temp_cx() -> JSContext {
    unsafe { JSContext::get_from_thread() }
        .expect("temp_cx is called on a thread that has a runtime")
}
