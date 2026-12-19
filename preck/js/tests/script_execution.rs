// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names that issue 7 of milestone 4 (`docs/design/boa-swap/milestone-4.md`) adds to the stand-in for the
//! files that compile and run script (`preck/js/src/boa/script/execution.rs`), in the form that `script` uses
//! them:
//!
//! - `js::jsapi::ModuleType`, the key of `script`'s module map, with `mozjs`'s variants and values.
//! - `RootedGuard::as_mut_ref`, which `script` uses to change the handler of an event that sits in a rooting slot.
//!
//! Boa only: the first is a name that `mozjs` has too, and the shared suite of `preck-js-check` covers what both
//! engines do; the second is what only the stand-in has to write.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, mpsc};

use boa_engine::prelude::{Finalize, Trace};
use js::context::JSContext;
use js::dom::testing;
use js::jsapi::{Heap, JSObject, ModuleType};
use js::rooted;
use js::rust::wrappers2::JS_NewPlainObject;
use js::rust::{JSEngine, JSEngineHandle, Runtime};

/// A handle to the engine, which starts once in a process: a thread of its own owns it for as long as the process
/// lives, and every test thread takes a handle for its runtime.
fn engine_handle() -> JSEngineHandle {
    static HANDLE: OnceLock<Mutex<JSEngineHandle>> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let engine = JSEngine::init().expect("the engine starts once in a process");
                sender.send(engine.handle()).expect("the test is waiting");
                loop {
                    std::thread::park();
                }
            });
            Mutex::new(receiver.recv().expect("the engine thread sends a handle"))
        })
        .lock()
        .expect("the handle is not poisoned")
        .clone()
}

/// Runs `test` on a thread of its own with a runtime, then ends the runtime and checks that the thread ends in
/// order.
#[track_caller]
fn with_runtime(test: impl FnOnce(&mut JSContext) + Send + 'static) {
    testing::on_a_thread_of_its_own(move || {
        let mut runtime = Runtime::new(engine_handle());
        test(runtime.cx());
        drop(runtime);
    });
}

/// `script`'s module map is keyed by the URL and the type, so the type has to hash and compare as `mozjs`'s does,
/// and `module_type_allowed` matches on every variant: a variant that is missing or renamed does not compile.
#[test]
fn a_module_type_is_a_key_and_has_the_variants_and_values_of_mozjs() {
    let mut map = HashMap::new();
    map.insert(("https://example.org/a.js", ModuleType::JavaScript), 1);
    map.insert(("https://example.org/a.js", ModuleType::JSON), 2);
    assert_eq!(
        map[&("https://example.org/a.js", ModuleType::JavaScript)],
        1
    );
    assert_eq!(map[&("https://example.org/a.js", ModuleType::JSON)], 2);
    assert_ne!(ModuleType::Text, ModuleType::Bytes);

    // The match of `script/scripting/module_loading.rs`, written out: all six variants, none left to a wildcard.
    let allowed = |module_type| match module_type {
        ModuleType::Unknown | ModuleType::Bytes => false,
        ModuleType::CSS => true,
        ModuleType::JavaScript | ModuleType::JSON | ModuleType::Text => true,
    };
    assert!(!allowed(ModuleType::Unknown));
    assert!(!allowed(ModuleType::Bytes));
    assert!(allowed(ModuleType::CSS));
    assert!(allowed(ModuleType::Text));

    // `mozjs`'s numbers (`JS::ModuleType` in `jsapi.rs`), which the C++ side of SpiderMonkey also uses.
    assert_eq!(ModuleType::Unknown as u32, 0);
    assert_eq!(ModuleType::JavaScript as u32, 1);
    assert_eq!(ModuleType::JSON as u32, 2);
    assert_eq!(ModuleType::CSS as u32, 3);
    assert_eq!(ModuleType::Bytes as u32, 4);
    assert_eq!(ModuleType::Text as u32, 5);
}

/// Like `script`'s `InlineEventListener`: a value in a rooting slot that holds its own `Heap`.
#[derive(Trace, Finalize)]
struct Listener {
    callback: Heap<*mut JSObject>,
}

impl js::gc::Rootable for Listener {}

/// `rooted!(… let mut slot = Some(..))` then `slot.as_mut_ref(cx.no_gc())`, which is how `script` hands a slot's
/// `Option` to a function that takes `&mut Option<..>`: the change is seen through the slot, and what the new
/// value points at is the new value's own `Heap`s' business.
#[test]
fn a_rooting_slot_gives_a_mutable_reference_to_its_value() {
    with_runtime(|cx| {
        // SAFETY: the objects are rooted at once.
        rooted!(&in(cx) let first = unsafe { JS_NewPlainObject(cx) });
        rooted!(&in(cx) let second = unsafe { JS_NewPlainObject(cx) });
        let heap = Heap::default();
        heap.set(first.get());
        rooted!(&in(cx) let mut slot = Some(Listener { callback: heap }));

        let value = slot.as_mut_ref(cx.no_gc());
        assert_eq!(value.as_ref().unwrap().callback.get(), first.get());

        // Replace it, as `set_inline_event_listener` does: the slot sees the new value.
        let heap = Heap::default();
        heap.set(second.get());
        *value = Some(Listener { callback: heap });
        assert_eq!(
            slot.as_mut_ref(cx.no_gc()).as_ref().unwrap().callback.get(),
            second.get()
        );

        // `take` goes through `DerefMut`, as `get_compiled_handler` takes a handler out of its slot.
        let taken = slot.take();
        assert_eq!(taken.unwrap().callback.get(), second.get());
        assert!(slot.is_none());

        // And `None` can be put back through the reference.
        *slot.as_mut_ref(cx.no_gc()) = None;
        assert!(slot.as_mut_ref(cx.no_gc()).is_none());
    });
}
