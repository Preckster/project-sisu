// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `Heap` inside an object in Boa's collector is not a root (milestone 2, section 3, item 3;
//! issue 5 of `docs/design/boa-swap/milestone-2.md`).
//!
//! Boa treats a handle as a root when it has more owners than the collector found while tracing
//! its own objects. The stand-in's `Heap` holds a counted handle, so unless it reports that
//! handle to Boa's `Trace`, every `Heap` is a root, and a cycle that passes through one is never
//! freed. This test checks three cases, each with objects that record when they are freed:
//!
//! 1. A `Heap<*mut JSObject>` in an object of the collector, whose target holds a handle back to
//!    that object. The cycle is freed once the handles outside it are dropped and a collection
//!    runs, and not before: the object keeps its target alive while it is alive itself.
//! 2. The same `Heap` in a `Box`, outside the collector. It is a root there, and its target is
//!    not freed until the box is.
//! 3. A `rooted!` value on the stack keeps its object through a collection, and the object is
//!    freed after the scope.
//!
//! Boa only, because it names Boa's own types, which `mozjs` has no counterpart of. The shared
//! suite of `preck-js-check` covers what both engines do.
//!
//! The engine starts once per process, so the cases run one after another in one test.

#![cfg(feature = "boa")]

use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use boa_engine::gc::{Gc, GcRefCell, empty_trace};
use boa_engine::object::JsObject;
use boa_engine::prelude::{Finalize, JsData, Trace};
use js::context::JSContext;
use js::interop::object_to_pointer;
use js::jsapi::{GCReason, Heap, JSObject, OnNewGlobalHookOption};
use js::realm::AutoRealm;
use js::rooted;
use js::rust::wrappers2::{JS_GC, JS_NewGlobalObject};
use js::rust::{JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS};

/// Counts how many times it has been freed. It holds no handles, so tracing it reports nothing.
struct Canary(Arc<AtomicUsize>);

impl Canary {
    fn new(count: &Arc<AtomicUsize>) -> Canary {
        Canary(Arc::clone(count))
    }
}

impl Drop for Canary {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Finalize for Canary {}

// SAFETY: a counter holds no handle of Boa's collector.
unsafe impl Trace for Canary {
    empty_trace!();
}

/// An object in the collector, or in a `Box`, that holds an object of the engine in a `Heap`.
#[derive(Trace, Finalize)]
struct Container {
    heap: Heap<*mut JSObject>,
    canary: Canary,
}

impl Container {
    fn new(count: &Arc<AtomicUsize>) -> Container {
        Container {
            heap: Heap::default(),
            canary: Canary::new(count),
        }
    }
}

/// The data of the object that a `Container`'s `Heap` points at. `back` is the way from the
/// target to the container.
#[derive(Trace, Finalize, JsData)]
struct Target {
    back: GcRefCell<Option<Gc<Container>>>,
    canary: Canary,
}

impl Target {
    fn new(count: &Arc<AtomicUsize>) -> Target {
        Target {
            back: GcRefCell::new(None),
            canary: Canary::new(count),
        }
    }
}

fn counter() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

fn freed(count: &Arc<AtomicUsize>) -> usize {
    count.load(Ordering::SeqCst)
}

fn collect(cx: &mut JSContext) {
    // SAFETY: nothing that is not held by a handle, a `Heap` or a `rooted!` slot is used after
    // this call; the cases below keep to that.
    unsafe { JS_GC(cx, GCReason::API) };
}

/// Case 1: the `Heap` is inside an object of the collector, so it is not a root.
fn heap_in_the_collector(cx: &mut JSContext) {
    let container_freed = counter();
    let target_freed = counter();

    let container = Gc::new(Container::new(&container_freed));
    let target = JsObject::from_proto_and_data(None, Target::new(&target_freed));
    let pointer = object_to_pointer(cx, &target);
    container.heap.set(pointer);
    // The cycle: the container reaches the target through its `Heap`, and the target reaches the
    // container through its data.
    {
        let data = target.downcast_ref::<Target>().expect("the target's data");
        *data.back.borrow_mut() = Some(Gc::clone(&container));
    }
    assert_eq!(container.heap.get(), pointer);

    // Everything is held from outside: nothing is freed.
    collect(cx);
    assert_eq!(freed(&container_freed), 0, "1: the container, held outside");
    assert_eq!(freed(&target_freed), 0, "1: the target, held outside");

    // Only the container is held from outside. It keeps its target alive through the `Heap`,
    // which reports its handle and so counts as owned by the heap, not as a root.
    drop(target);
    collect(cx);
    collect(cx);
    assert_eq!(freed(&container_freed), 0, "1: the container, held outside");
    assert_eq!(
        freed(&target_freed),
        0,
        "1: the target is kept alive by the Heap of the container"
    );
    assert_eq!(container.heap.get(), pointer);

    // Nothing is held from outside any more. What is left is the cycle through the `Heap`: the
    // container, its `Heap`'s handle, the target, and the target's handle to the container.
    drop(container);
    collect(cx);
    assert_eq!(
        freed(&container_freed),
        1,
        "1: the container is freed with the cycle"
    );
    assert_eq!(
        freed(&target_freed),
        1,
        "1: the target is freed with the cycle"
    );
}

/// Case 2: the `Heap` is in a `Box`, outside the collector, so it is a root.
fn heap_in_a_box(cx: &mut JSContext) {
    let container_freed = counter();
    let target_freed = counter();

    let container = Box::new(Container::new(&container_freed));
    let target = JsObject::from_proto_and_data(None, Target::new(&target_freed));
    let pointer = object_to_pointer(cx, &target);
    container.heap.set(pointer);
    drop(target);

    collect(cx);
    collect(cx);
    assert_eq!(freed(&container_freed), 0, "2: the box is alive");
    assert_eq!(
        freed(&target_freed),
        0,
        "2: the Heap in a Box is a root, and keeps its target alive"
    );
    assert_eq!(container.heap.get(), pointer);

    // The root goes with the box, and the target with it, at the next collection.
    drop(container);
    assert_eq!(freed(&container_freed), 1, "2: the box is dropped");
    collect(cx);
    assert_eq!(
        freed(&target_freed),
        1,
        "2: the target is freed once the Heap is gone"
    );
}

/// Case 3: a `rooted!` value on the stack keeps its object, and lets it go after its scope.
fn rooted_on_the_stack(cx: &mut JSContext) {
    let target_freed = counter();
    {
        let target = JsObject::from_proto_and_data(None, Target::new(&target_freed));
        let pointer = object_to_pointer(cx, &target);
        rooted!(&in(cx) let rooted_object = pointer);
        drop(target);

        collect(cx);
        collect(cx);
        assert_eq!(
            freed(&target_freed),
            0,
            "3: the rooted! value keeps its object through a collection"
        );
        assert_eq!(rooted_object.get(), pointer);
    }
    collect(cx);
    assert_eq!(
        freed(&target_freed),
        1,
        "3: the object is freed after the scope of the rooted! value"
    );
}

#[test]
fn heap_in_the_collector_is_not_a_root() {
    let engine = JSEngine::init().expect("the engine starts once in a process");
    let mut runtime = Runtime::new(engine.handle());
    let context = runtime.cx();
    let options = RealmOptions::default();

    // SAFETY: the global object is rooted as soon as it is made, and the realm is entered before
    // anything is allocated in it.
    unsafe {
        rooted!(&in(context) let global = JS_NewGlobalObject(
            context,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &*options,
        ));
        let mut realm = AutoRealm::new_from_handle(context, global.handle());
        heap_in_the_collector(&mut realm);
        heap_in_a_box(&mut realm);
        rooted_on_the_stack(&mut realm);
    }
}
