// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 5 of `docs/design/boa-swap/milestone-4.md` (a realm and a global for a window, and the
//! page world). Each submodule is re-exported, with a glob, by the module of `js` of the same name (decision D4), so
//! a name added here is found at the path that `mozjs` gives it; `root` is the root of `js` itself.
//!
//! **Section 6.1's names that this issue adds for others:** `get_object_class` and `JSCLASS_IS_GLOBAL`
//! (`windowproxy.rs`, issue 6). `JSCLASS_IS_DOMJSCLASS` and `is_dom_class` come with them, because the one asks the
//! class of an object for the two flags and a file that has the first has the other (`globalscope.rs` does).
//!
//! **There are no classes on Boa**: an object of the engine has a prototype and data, and the DOM object that a
//! wrapper stands for is in its data (`js::dom`). The class that [`get_object_class`] gives is the stand-in's
//! answer to the question that the callers ask (is it a DOM object, is it the global of a realm), with the flags
//! that SpiderMonkey's classes have for them; it has no operations and nothing may be made from it.
//!
//! **What else is here** is what `settings_stack.rs`, `globalscope.rs` and `window.rs` ask of the engine on a path
//! that runs: `GetScriptedCallerGlobal`, `CurrentGlobalOrNull` and `JS_MaybeGC`.

/// Re-exported by `js::jsapi`.
pub mod jsapi {
    use boa_engine::vm::ActiveRunnable;

    use crate::boa::context::{RawJSContext, with_thread_context};
    use crate::boa::dom::wrapper_world;
    use crate::boa::jsapi::JSObject;
    use crate::boa::object::object_to_raw;

    /// The global of the script that is running, or null if no script is: SpiderMonkey's answer when the stack of
    /// scripts is empty or hidden (`HideScriptedCaller`, which does nothing on Boa for the same reason). Boa gives
    /// no view of the stack of the script that is running yet, and none runs until milestone 5; so the incumbent
    /// global (`settings_stack.rs`) is what the settings stack of `script` says, as it is on SpiderMonkey
    /// whenever script does not run.
    ///
    /// # Safety
    /// As on SpiderMonkey: `cx` is the thread's context.
    pub unsafe fn GetScriptedCallerGlobal(_cx: *mut RawJSContext) -> *mut JSObject {
        std::ptr::null_mut()
    }

    /// The global of the script that is running, or null if no script is. Not a name of `mozjs`: it stands in for
    /// [`GetScriptedCallerGlobal`] where the settings stack of `script` is empty. Script runs then too, as the
    /// getter of `then` does when the host resolves a promise from its event loop (issue #1449). It is not the
    /// answer of [`GetScriptedCallerGlobal`] itself, which would come before the incumbent global of a callback:
    /// `HideScriptedCaller` does nothing on Boa.
    ///
    /// # Safety
    /// As [`GetScriptedCallerGlobal`], and nothing else may be using the thread's context.
    pub unsafe fn running_script_global(_cx: *mut RawJSContext) -> *mut JSObject {
        // SAFETY: as for the caller; nothing runs script here.
        let found = unsafe {
            with_thread_context(|ctx| {
                // No call of script: the host is running.
                ctx.stack_trace().next()?;
                let realm = match ctx.get_active_script_or_module() {
                    Some(ActiveRunnable::Script(script)) => script.realm().clone(),
                    Some(ActiveRunnable::Module(module)) => module.realm().clone(),
                    None => ctx.realm().clone(),
                };
                // `Realm::global_object` is private to Boa: enter the realm, read the global, leave it.
                let left = ctx.enter_realm(realm);
                let global = ctx.global_object();
                ctx.enter_realm(left);
                wrapper_world(&global).map(|_| object_to_raw(&global))
            })
        };
        found.flatten().unwrap_or(std::ptr::null_mut())
    }

    /// Runs a full collection, for the raw context (`js::jsapi::JS_GC` of `mozjs`; `js::rust::wrappers2::JS_GC`
    /// is the same with the safe context). `TestUtils.gc()` calls it from a task.
    ///
    /// # Safety
    /// As `wrappers2::JS_GC`: anything that is not rooted may be freed.
    pub unsafe fn JS_GC(_cx: *mut RawJSContext, _reason: crate::boa::jsapi::GCReason) {
        boa_gc::force_collect();
    }
}

/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {
    use crate::boa::context::{JSContext, with_thread_context};
    use crate::boa::dom::wrapper_world;
    use crate::boa::jsapi::JSObject;
    use crate::boa::object::object_to_raw;

    /// The global object of the current realm, or null if the current realm is not that of a DOM global (the realm
    /// that the runtime was made with, before any `Window` was): SpiderMonkey's `CurrentGlobalOrNull`, which is
    /// null where no realm has been entered. Every global that `script` makes is the wrapper of its DOM object
    /// (`js::dom::MaybeUnreflectedDom::reflect_as_global`), and that is what is asked for.
    ///
    /// # Safety
    /// As on SpiderMonkey, and nothing else may be using the thread's context (`with_thread_context`); the
    /// pointer keeps nothing alive.
    pub unsafe fn CurrentGlobalOrNull(_cx: &JSContext) -> *mut JSObject {
        // SAFETY: as for the caller.
        let found = unsafe {
            with_thread_context(|ctx| {
                let global = ctx.global_object();
                wrapper_world(&global).map(|_| object_to_raw(&global))
            })
        };
        found.flatten().unwrap_or(std::ptr::null_mut())
    }

    /// Runs a collection if the heap has grown to the threshold that Boa's collector would run one at: what
    /// SpiderMonkey's `JS_MaybeGC` does when its heuristics say that a collection is worth its cost. Boa's
    /// collector runs on allocation when the threshold is reached, so this finds the threshold reached only when
    /// something has lowered it, or between two allocations that have not met it (`boa_gc::control`).
    ///
    /// # Safety
    /// As `JS_GC`: anything that is not rooted may be freed.
    pub unsafe fn JS_MaybeGC(_cx: &JSContext) {
        if boa_gc::control::bytes_allocated() >= boa_gc::control::threshold() {
            boa_gc::force_collect();
        }
    }
}

/// Re-exported by `js::glue`.
pub mod glue {}

/// Re-exported by `js::jsval`.
pub mod jsval {}

/// Re-exported by `js::rust`.
pub mod rust {
    use super::root::{JSCLASS_IS_DOMJSCLASS, JSCLASS_IS_GLOBAL};
    use crate::boa::dom::wrapper_world;
    use crate::boa::jsapi::{JSClass, JSObject};
    use crate::boa::object::object_from_raw;

    static PLAIN: JSClass = class(c"Object", 0);
    static DOM: JSClass = class(c"DOMObject", JSCLASS_IS_DOMJSCLASS);
    static GLOBAL: JSClass = class(c"Global", JSCLASS_IS_GLOBAL);
    static DOM_GLOBAL: JSClass = class(c"DOMGlobal", JSCLASS_IS_DOMJSCLASS | JSCLASS_IS_GLOBAL);

    const fn class(name: &'static std::ffi::CStr, flags: u32) -> JSClass {
        JSClass {
            name: name.as_ptr(),
            flags,
            cOps: std::ptr::null(),
            spec: std::ptr::null(),
            ext: std::ptr::null(),
            oOps: std::ptr::null(),
        }
    }

    /// The class of an object, as far as its callers read it: `JSCLASS_IS_DOMJSCLASS` if the object is the wrapper
    /// of a DOM object (`js::dom`), and `JSCLASS_IS_GLOBAL` if it is the global object of its realm. The class is
    /// one of four statics that have no operations (see the module's documentation).
    ///
    /// # Safety
    /// `obj` must point to a live object, as on SpiderMonkey, and nothing else may be using the thread's context.
    ///
    /// # Panics
    /// If `obj` is null.
    pub unsafe fn get_object_class(obj: *mut JSObject) -> *const JSClass {
        let obj = std::ptr::NonNull::new(obj).expect("get_object_class of a null object");
        // SAFETY: the caller promises that the object is alive.
        let object = unsafe { object_from_raw(obj) };
        let is_dom = wrapper_world(&object).is_some();
        // SAFETY: as for the caller.
        let global = unsafe { crate::boa::jsapi::GetNonCCWObjectGlobal(obj.as_ptr()) };
        let is_global = global == obj.as_ptr();
        match (is_dom, is_global) {
            (false, false) => &PLAIN,
            (true, false) => &DOM,
            (false, true) => &GLOBAL,
            (true, true) => &DOM_GLOBAL,
        }
    }

    /// Whether the class is that of a DOM object (`JSCLASS_IS_DOMJSCLASS`).
    #[must_use]
    pub fn is_dom_class(class: &JSClass) -> bool {
        class.flags & JSCLASS_IS_DOMJSCLASS != 0
    }
}

/// Re-exported by `js::gc`.
pub mod gc {}

/// Re-exported by the root of `js` (`js::JSCLASS_IS_GLOBAL`).
pub mod root {
    /// The flag of a class that is the class of a global object. The bit is the stand-in's own; the callers only
    /// test it.
    pub const JSCLASS_IS_GLOBAL: u32 = 1 << 2;

    /// The flag of a class that is the class of a DOM object (`mozjs`'s `JSCLASS_IS_DOMJSCLASS`). The bit is the
    /// stand-in's own.
    pub const JSCLASS_IS_DOMJSCLASS: u32 = 1 << 3;
}
