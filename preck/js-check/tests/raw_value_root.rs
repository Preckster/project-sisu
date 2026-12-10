// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `AddRawValueRoot` and `RemoveRawValueRoot`: a location that has been made a root keeps its
//! value alive through collections until the root is removed, and a root on a `Heap` follows the
//! value that the `Heap` is given next. Objects that nothing roots are freed by the same
//! collections, which shows that they do something.

use js::context::JSContext;
use js::jsapi::{GCReason, Heap, RemoveRawValueRoot};
use js::jsval::{JSVal, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{AddRawValueRoot, JS_GC};

fn collect(cx: &mut JSContext) {
    // SAFETY: what is used afterwards is held by a root.
    unsafe { JS_GC(cx, GCReason::API) };
}

fn add_root(cx: &JSContext, location: *mut JSVal) {
    // SAFETY: the location holds a live value and is kept alive until the root is removed.
    assert!(unsafe { AddRawValueRoot(cx, location, c"permanent root".as_ptr()) });
}

fn remove_root(cx: &JSContext, location: *mut JSVal) {
    // SAFETY: the raw context is used for the call only.
    unsafe { RemoveRawValueRoot(cx.raw_cx_no_gc(), location) };
}

#[test]
fn raw_value_root_survives_until_removed() {
    preck_js_check::run(|cx| {
        let base = preck_js_check::counted::finalized();

        // Three objects that nothing roots are freed by the first collection.
        for _ in 0..3 {
            // SAFETY: nothing is done with the object, which is meant to be garbage.
            let _garbage = unsafe { preck_js_check::counted::new_object(cx) };
        }
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 3);

        // A value in a slot that is only a value (a `Box<JSVal>`): the root is all that holds
        // the object, once the `rooted!` slot that carried it is gone.
        let mut slot: Box<JSVal> = {
            // SAFETY: rooted as it is made.
            rooted!(&in(cx) let object = unsafe { preck_js_check::counted::new_object(cx) });
            let mut slot = Box::new(ObjectValue(object.get()));
            add_root(cx, &raw mut *slot);
            slot
        };
        collect(cx);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 3);
        assert!(slot.is_object());

        // Removing the root gives the object up. A second removal does nothing.
        remove_root(cx, &raw mut *slot);
        *slot = UndefinedValue();
        remove_root(cx, &raw mut *slot);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 4);
        drop(slot);

        // A root on the value of a `Heap`, as `PermanentRoot` makes it: it follows the value
        // that the `Heap` is given next, and the first object is let go.
        let heap = Heap::boxed(
            // SAFETY: the object goes straight into the `Heap`.
            ObjectValue(unsafe { preck_js_check::counted::new_object(cx) }),
        );
        add_root(cx, heap.get_unsafe());
        // SAFETY: the object goes straight into the `Heap`.
        heap.set(ObjectValue(unsafe {
            preck_js_check::counted::new_object(cx)
        }));
        collect(cx);
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 5);
        assert!(heap.get().is_object());

        // The root ends, and the `Heap` is emptied (a `Heap` in a `Box` is itself a root on Boa,
        // and not on SpiderMonkey), so the second object goes too.
        remove_root(cx, heap.get_unsafe());
        heap.set(UndefinedValue());
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 6);
        drop(heap);
    });
}
