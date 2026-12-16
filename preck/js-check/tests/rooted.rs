// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `rooted!` value surviving a collection, and being freed after its scope. A value that is
//! not rooted is freed by the same collection, which shows that the collection does something.

use js::context::JSContext;
use js::jsapi::GCReason;
use js::jsval::{Int32Value, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{JS_GC, JS_GetProperty, JS_SetProperty};

fn collect(cx: &mut JSContext) {
    // SAFETY: what is used afterwards is rooted.
    unsafe { JS_GC(cx, GCReason::API) };
}

#[test]
fn rooted_values_survive_and_are_freed() {
    preck_js_check::run(|cx| {
        assert_eq!(preck_js_check::counted::finalized(), 0);

        // Five objects that nothing roots are freed by the first collection.
        for _ in 0..5 {
            // SAFETY: nothing is done with the object, which is meant to be garbage.
            let _garbage = unsafe { preck_js_check::counted::new_object(cx) };
        }
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), 5);

        {
            // An object and, separately, a value that holds it: each is a root.
            // SAFETY: both are rooted as they are made.
            rooted!(&in(cx) let object = unsafe { preck_js_check::counted::new_object(cx) });
            rooted!(&in(cx) let mut value = ObjectValue(object.get()));
            rooted!(&in(cx) let mut number = Int32Value(11));
            // SAFETY: the handles are rooted, and the name is a C string.
            assert!(unsafe { JS_SetProperty(cx, object.handle(), c"n".as_ptr(), number.handle()) });

            collect(cx);
            collect(cx);
            assert_eq!(preck_js_check::counted::finalized(), 5);
            assert!(value.get().is_object());
            assert_eq!(value.get().to_object(), object.get());
            // SAFETY: as above.
            assert!(unsafe {
                JS_GetProperty(cx, object.handle(), c"n".as_ptr(), number.handle_mut())
            });
            assert_eq!(number.get().to_int32(), 11);

            // A root can be given another value. The first object is still held by `object`.
            // SAFETY: rooted as it is made.
            rooted!(&in(cx) let replacement = unsafe { preck_js_check::counted::new_object(cx) });
            value.set(ObjectValue(replacement.get()));
            assert_eq!(value.get().to_object(), replacement.get());
            collect(cx);
            assert_eq!(preck_js_check::counted::finalized(), 5);
        }

        // The scope is over, and both objects are freed.
        collect(cx);
        assert_eq!(preck_js_check::counted::finalized(), 7);

        // A root with no value yet holds undefined, and can be replaced like any other.
        rooted!(&in(cx) let mut nothing: js::jsval::JSVal);
        assert!(nothing.get().is_undefined());
        nothing.set(UndefinedValue());
        assert!(nothing.get().is_undefined());
    });
}
