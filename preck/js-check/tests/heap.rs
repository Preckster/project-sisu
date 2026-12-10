// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A value in a `Heap`, inside a struct that is traced, surviving a collection, and being freed
//! once the struct is gone.

use std::ffi::CStr;

use js::gc::Rootable;
use js::jsapi::{GCReason, Heap, JSObject, JSTracer};
use js::jsval::{Int32Value, JSVal, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::Trace;
use js::rust::wrappers2::{JS_GC, JS_GetProperty, JS_NewPlainObject, JS_SetProperty};

/// A struct that holds values of the engine, as the DOM's structs do. It says what it holds
/// through `Trace`, and `rooted!` may then keep it for a scope.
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

impl Rootable for Holder {}

#[test]
fn heap_in_a_traced_struct() {
    preck_js_check::run(|cx| {
        let freed_before = preck_js_check::counted::finalized();
        let name: &CStr = c"tag";
        {
            // The struct is rooted first and filled afterwards, because a `Heap` must not move
            // once it holds something.
            rooted!(&in(cx) let holder = Holder::new());
            assert!(holder.object.get().is_null());
            assert!(holder.value.get().is_undefined());

            // SAFETY: the object goes straight into the `Heap`.
            holder
                .object
                .set(unsafe { preck_js_check::counted::new_object(cx) });
            holder.value.set(ObjectValue(holder.object.get()));

            rooted!(&in(cx) let object = holder.object.get());
            rooted!(&in(cx) let mut number = Int32Value(7));
            // SAFETY: the handles are rooted, and the name is a C string.
            assert!(unsafe { JS_SetProperty(cx, object.handle(), name.as_ptr(), number.handle()) });

            // Garbage around it, so that the collections have something to do.
            for _ in 0..50 {
                // SAFETY: nothing is done with the object, which is meant to be garbage.
                let _garbage = unsafe { JS_NewPlainObject(cx) };
            }

            // SAFETY: what is used afterwards is rooted: the `Heap`s are in a rooted struct.
            unsafe {
                JS_GC(cx, GCReason::API);
                JS_GC(cx, GCReason::API);
            }

            // The object is still there and is still the object, and so is its property.
            assert_eq!(preck_js_check::counted::finalized(), freed_before);
            assert!(holder.value.get().is_object());
            assert_eq!(holder.value.get().to_object(), holder.object.get());
            rooted!(&in(cx) let object = holder.object.get());
            rooted!(&in(cx) let mut read = UndefinedValue());
            // SAFETY: as above.
            assert!(unsafe {
                JS_GetProperty(cx, object.handle(), name.as_ptr(), read.handle_mut())
            });
            assert_eq!(read.get().to_int32(), 7);
        }

        // The struct is gone, and so is the object.
        // SAFETY: nothing is used afterwards.
        unsafe { JS_GC(cx, GCReason::API) };
        assert_eq!(preck_js_check::counted::finalized(), freed_before + 1);
    });
}
