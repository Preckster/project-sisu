// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `rooted_vec!` and `RootedVec`: what a rooted vector holds survives collections while the
//! vector is alive, and is freed once it is dropped, or once an item is taken out of it. Objects
//! that nothing roots are freed by the same collections, which shows that they do something.

use js::context::JSContext;
use js::jsapi::{GCReason, Heap, JSObject};
use js::jsval::{JSVal, ObjectValue};
use js::rooted_vec;
use js::rust::wrappers2::JS_GC;

fn collect(cx: &mut JSContext) {
    // SAFETY: what is used afterwards is held by a rooted vector.
    unsafe { JS_GC(cx, GCReason::API) };
}

/// A new object in a `Heap` of its own, in a `Box`, as the vectors of `script` hold values.
fn new_item(cx: &mut JSContext) -> Box<Heap<JSVal>> {
    // SAFETY: the object goes straight into the `Heap`.
    Heap::boxed(ObjectValue(unsafe {
        preck_js_check::counted::new_object(cx)
    }))
}

#[test]
fn rooted_vec_survives_and_is_freed() {
    preck_js_check::run(|cx| {
        let base = preck_js_check::counted::finalized();

        // Four objects that nothing roots are freed by the first collection.
        for _ in 0..4 {
            // SAFETY: nothing is done with the object, which is meant to be garbage.
            let _garbage = unsafe { preck_js_check::counted::new_object(cx) };
        }
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 4);

        {
            // An empty vector that is filled afterwards, and one made from an iterator.
            rooted_vec!(let mut items);
            for _ in 0..3 {
                items.push(new_item(cx));
            }
            rooted_vec!(let more <- (0..2).map(|_| new_item(cx)));
            assert_eq!(items.len(), 3);
            assert_eq!(more.len(), 2);

            collect(cx);
            collect(cx);
            assert_eq!(preck_js_check::counted::finalized(), base + 4);
            for item in items.iter().chain(more.iter()) {
                assert!(item.get().is_object());
            }

            // An item taken out of the vector, and dropped, is given up.
            let taken = items.pop().expect("the vector has items");
            drop(taken);
            collect(cx);
            assert_eq!(preck_js_check::counted::finalized(), base + 5);
            assert_eq!(items.len(), 2);
            assert!(items.iter().all(|item| item.get().is_object()));

            // Growing the vector past its first capacity moves the items; they are still held.
            let first_value = items[0].get();
            for _ in 0..40 {
                items.push(Heap::boxed(first_value));
            }
            collect(cx);
            assert_eq!(preck_js_check::counted::finalized(), base + 5);
            assert_eq!(items.len(), 42);
            let first: *mut JSObject = items[0].get().to_object();
            assert!(
                items[2..]
                    .iter()
                    .all(|item| item.get().to_object() == first)
            );
        }

        // The scope is over: the two vectors held four objects, which are freed now.
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), base + 9);
    });
}
