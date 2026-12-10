// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `RootedTraceableBox` keeping what its contents point at alive through collections, also
//! after it has been moved, and giving it up when it is dropped. Objects that nothing roots are
//! freed by the same collections, which shows that they do something.

use std::ffi::CStr;

use js::context::JSContext;
use js::gc::RootedTraceableBox;
use js::jsapi::{GCReason, Heap, JSObject, JSTracer};
use js::jsval::{Int32Value, JSVal, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::Trace;
use js::rust::wrappers2::{JS_GC, JS_GetProperty, JS_NewPlainObject, JS_SetProperty};

/// A struct that holds values of the engine, as the DOM's structs do, and says so through
/// `Trace`.
struct Holder {
    object: Heap<*mut JSObject>,
    value: Heap<JSVal>,
}

impl Holder {
    fn new() -> Holder {
        Holder {
            object: Heap::default(),
            value: Heap::default(),
        }
    }
}

// SAFETY: `trace` reports both fields, which are all that the struct holds.
unsafe impl Trace for Holder {
    unsafe fn trace(&self, trc: *mut JSTracer) {
        // SAFETY: the tracer is the one the collector passed in.
        unsafe {
            self.object.trace(trc);
            self.value.trace(trc);
        }
    }
}

fn collect(cx: &mut JSContext) {
    // SAFETY: what is used afterwards is held by a `RootedTraceableBox` or a `rooted!` slot.
    unsafe { JS_GC(cx, GCReason::API) };
}

/// A box that holds a new object (with the property `tag` set to `number`) in both of its fields.
fn new_holder(cx: &mut JSContext, number: i32) -> RootedTraceableBox<Holder> {
    let name: &CStr = c"tag";
    // The box is made first and filled afterwards, because a `Heap` must not move once it holds
    // something.
    let holder = RootedTraceableBox::new(Holder::new());
    // SAFETY: the object goes straight into a `Heap` in the box.
    holder
        .object
        .set(unsafe { preck_js_check::counted::new_object(cx) });
    holder.value.set(ObjectValue(holder.object.get()));

    rooted!(&in(cx) let object = holder.object.get());
    rooted!(&in(cx) let value = Int32Value(number));
    // SAFETY: the handles are rooted, and the name is a C string.
    assert!(unsafe { JS_SetProperty(cx, object.handle(), name.as_ptr(), value.handle()) });
    holder
}

fn read_tag(cx: &mut JSContext, holder: &RootedTraceableBox<Holder>) -> i32 {
    let name: &CStr = c"tag";
    rooted!(&in(cx) let object = holder.object.get());
    rooted!(&in(cx) let mut read = UndefinedValue());
    // SAFETY: the handles are rooted, and the name is a C string.
    assert!(unsafe { JS_GetProperty(cx, object.handle(), name.as_ptr(), read.handle_mut()) });
    read.get().to_int32()
}

#[test]
fn rooted_traceable_box_survives_and_is_freed() {
    preck_js_check::run(|cx| {
        let base = preck_js_check::counted::finalized();

        // Five objects that nothing roots are freed by the first collection.
        for _ in 0..5 {
            // SAFETY: nothing is done with the object, which is meant to be garbage.
            let _garbage = unsafe { preck_js_check::counted::new_object(cx) };
        }
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 5);

        // A box holding an object: it survives two collections with garbage around it, and
        // after being moved (into a vector and out again, and into a function).
        let holder = new_holder(cx, 7);
        for _ in 0..50 {
            // SAFETY: nothing is done with the object, which is meant to be garbage.
            let _garbage = unsafe { JS_NewPlainObject(cx) };
        }
        collect(cx);
        let mut moved = vec![holder];
        collect(cx);
        let holder = moved.pop().expect("the box is in the vector");
        fn pass_on(holder: RootedTraceableBox<Holder>) -> RootedTraceableBox<Holder> {
            holder
        }
        let holder = pass_on(holder);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 5);
        assert!(holder.value.get().is_object());
        assert_eq!(holder.value.get().to_object(), holder.object.get());
        assert_eq!(read_tag(cx, &holder), 7);

        // A box of a single `Heap`, and the handle that it gives.
        let single = RootedTraceableBox::new(Heap::<*mut JSObject>::default());
        // SAFETY: the object goes straight into the `Heap` in the box.
        single.set(unsafe { preck_js_check::counted::new_object(cx) });
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 5);
        assert_eq!(single.handle().get(), single.get());
        assert!(!single.get().is_null());

        // A box that is given back as a plain `Box`. On SpiderMonkey its contents are no longer
        // rooted; on Boa their `Heap`s still keep what they point at. Either way nothing runs
        // before it is dropped here, which is all that is common to both.
        let third = new_holder(cx, 9);
        let plain: Box<Holder> = third.into_box();
        assert!(plain.value.get().is_object());
        drop(plain);

        // Dropping a box gives up what it held: the `single` object and the one of `third`
        // first, then the holder's.
        drop(single);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 7);
        assert!(holder.value.get().is_object());
        assert_eq!(read_tag(cx, &holder), 7);
        drop(holder);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 8);
    });
}
