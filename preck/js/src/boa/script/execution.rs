// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names of `mozjs` for issue 7 of `docs/design/boa-swap/milestone-4.md` (compiling and running script, with stubs
//! for milestones 5 and 6c). Each submodule is re-exported, with a glob, by the module of `js` of the same name
//! (decision D4), so a name added here is found at the path that `mozjs` gives it.
//!
//! **What is here** is what the files of this issue use on a path that builds on Boa: plain data, `ModuleType`
//! (the key of `script`'s module map), and two methods of a rooting slot (`DerefMut` and `as_mut_ref`).
//!
//! **What is not here** is the engine's functions that compile and run (`Compile1`, `CompileModule1`,
//! `JS_ExecuteScript`, `ModuleEvaluate`, `transform_str_to_source_text`, the module hooks, `js::offthread`). They
//! take and give a `JSScript` or a compile option of SpiderMonkey's, and the functions of `script` that call them
//! are the stubs of this issue as a whole (a classic script and an event handler are milestone 5, a module and a
//! dynamic import 6c): the files put those calls under `spidermonkey` and write the stub in their place, so
//! nothing would call a stand-in of them, and its shape would be guessed for the milestone that writes it.

/// Re-exported by `js::jsapi`.
pub mod jsapi {
    /// The type of a module as the host asks for it (`mozjs`'s `JS::ModuleType`): the `type` import attribute of a
    /// module request, or `javascript-or-wasm` when there is none. `script` keys its module map by it, whichever
    /// engine loads the module, so the values are `mozjs`'s.
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    #[allow(clippy::upper_case_acronyms)]
    pub enum ModuleType {
        /// A module request with a type that the host does not know.
        Unknown = 0,
        /// `javascript-or-wasm`, the default.
        JavaScript = 1,
        /// `type: "json"`.
        JSON = 2,
        /// `type: "css"`.
        CSS = 3,
        /// `type: "bytes"`.
        Bytes = 4,
        /// `type: "text"`.
        Text = 5,
    }
}
/// Re-exported by `js::rust::wrappers2`.
pub mod wrappers2 {}
/// Re-exported by `js::glue`.
pub mod glue {}
/// Re-exported by `js::jsval`.
pub mod jsval {}
/// Re-exported by `js::rust`.
pub mod rust {}
/// Re-exported by `js::gc`.
pub mod gc {}

mod rooting_slot {
    use std::ops::DerefMut;

    use crate::boa::context::NoGC;
    use crate::boa::gc::{Rootable, RootedGuard};

    /// The value of a slot, to change in place (`mozjs`'s `RootedGuard` has this too): `compiled.take()` on a
    /// `rooted!(… let mut compiled = Some(..))`, which is how `script` takes a handler out of its slot. Only for a
    /// `Rootable`, as [`RootedGuard::as_mut_ref`] below says.
    impl<'a, T: 'a + Rootable> DerefMut for RootedGuard<'a, T> {
        fn deref_mut(&mut self) -> &mut T {
            // SAFETY: the slot is alive for `'a`, and `self` is borrowed mutably for as long as the reference.
            unsafe { &mut *self.as_ptr() }
        }
    }

    impl<'a, T: 'a + Rootable> RootedGuard<'a, T> {
        /// A mutable reference to the value of the slot (`mozjs`'s `RootedGuard::as_mut_ref`), for a value that is
        /// changed in place: `script` keeps the handler of an event in a slot of `Option<InlineEventListener>` and
        /// passes the `Option` on as `&mut`. No collection can run while it is alive, because it borrows the
        /// `NoGC` token.
        ///
        /// Only for a `Rootable`: what such a value points at is kept alive by its own `Heap` fields, which the
        /// new content brings with it, so the slot has no handle to take again. (A slot of `Vec<JSVal>` keeps a
        /// handle for each item, and has `extend` and `set_index` for that reason.)
        pub fn as_mut_ref<'s: 'r, 'cx: 'r, 'r>(&'s mut self, _no_gc: &'cx NoGC) -> &'r mut T
        where
            'a: 's,
        {
            // SAFETY: the slot is alive for `'a`, and `self` is borrowed mutably for as long as the reference.
            unsafe { &mut *self.as_ptr() }
        }
    }
}
