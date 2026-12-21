// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 12 of `docs/design/boa-swap/milestone-4.md` (workers and worklets build, with stubs
//! for milestone 7). Each submodule is re-exported, with a glob, by the module of `js` of the same name (decision
//! D4), so a name added here is found at the path that `mozjs` gives it.
//!
//! | `mozjs` path | Names |
//! | --- | --- |
//! | `js::rust::wrappers2` | `NewArrayObject` (`paintworkletglobalscope.rs`) |
//!
//! **Not here: `JS_AddInterruptCallback`.** The document gives it to nobody (section 6.1): interrupting script is
//! milestone 7's, and Boa's `interrupt` is a change that is not made before it (section 5). The two worker files
//! that add the callback keep their SpiderMonkey text under `spidermonkey` and have a stub marked `7` on Boa, so they
//! need no name for it.
//!
//! **Not here: `JS_GetGCParameter`.** The one parameter that `worklet.rs` reads, `JSGC_BYTES`, is the one that Boa
//! has a counterpart of, and issue 4 gives it as [`heap::parameter`](super::runtime::heap::parameter) (`js::rust::heap`).
//! `worklet.rs` has a Boa version of its `current_memory_usage` that calls it, so the stand-in needs no
//! `JS_GetGCParameter` (and no stub for the parameters that Boa has no counterpart of).

/// Re-exported by `js::jsapi`.
pub mod jsapi {}
/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {
    use boa_engine::object::JsObject;
    use boa_engine::object::builtins::JsArray;

    use crate::boa::context::JSContext;
    use crate::boa::jsapi::{HandleValueArray, JSObject};
    use crate::boa::object::object_to_raw;
    use crate::boa::value::from_jsval;

    /// A new `Array` that holds the values of `contents` (`NewArrayObject`), in the current realm. The result is not
    /// rooted: root it before anything else can allocate.
    ///
    /// # Safety
    /// As on SpiderMonkey: `contents` must point at a list of `length_` values (`elements_` may be null if `length_`
    /// is 0), each of them alive, and the result must be rooted before anything else can allocate.
    pub unsafe fn NewArrayObject(
        cx: &mut JSContext,
        contents: *const HandleValueArray,
    ) -> *mut JSObject {
        // SAFETY: the caller promises that `contents` points at a list.
        let contents = unsafe { &*contents };
        let values = if contents.length_ == 0 {
            Vec::new()
        } else {
            // SAFETY: the caller promises that `elements_` points at `length_` live values.
            unsafe { std::slice::from_raw_parts(contents.elements_, contents.length_) }
                .iter()
                // SAFETY: the same promise: the values are alive.
                .map(|value| unsafe { from_jsval(*value) })
                .collect()
        };
        let array = JsArray::from_iter(values, &mut cx.state().ctx);
        object_to_raw(&JsObject::from(array))
    }
}
/// Re-exported by `js::glue`.
pub mod glue {}
/// Re-exported by `js::jsval`.
pub mod jsval {}
/// Re-exported by `js::rust`.
pub mod rust {}
/// Re-exported by `js::gc`.
pub mod gc {}
