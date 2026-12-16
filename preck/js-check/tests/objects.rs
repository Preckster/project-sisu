// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Making an object, and reading and writing its properties through handles.

use std::ffi::CStr;

use js::context::{JSContext, NoGC};
use js::jsapi::GCReason;
use js::jsval::{
    BooleanValue, DoubleValue, Int32Value, JSVal, NullValue, ObjectValue, UndefinedValue,
};
use js::rooted;
use js::rust::wrappers2::{JS_GC, JS_GetProperty, JS_NewPlainObject, JS_SetProperty};
use js::rust::{HandleObject, HandleValue, MutableHandleValue};

fn set(cx: &mut JSContext, object: HandleObject, name: &CStr, value: HandleValue) {
    // SAFETY: the handles are rooted, and the name is a C string.
    assert!(unsafe { JS_SetProperty(cx, object, name.as_ptr(), value) });
}

fn get(cx: &mut JSContext, object: HandleObject, name: &CStr, out: MutableHandleValue) {
    // SAFETY: as above.
    assert!(unsafe { JS_GetProperty(cx, object, name.as_ptr(), out) });
}

/// Fills a mutable handle, as a function of the scripting layer does with its return value.
fn fill(mut out: MutableHandleValue, value: JSVal) {
    out.set(value);
}

/// Reads through a handle with no collection possible meanwhile.
fn peek(no_gc: &NoGC, value: HandleValue) -> i32 {
    value.as_ref(no_gc).to_int32()
}

#[test]
fn objects_and_properties() {
    preck_js_check::run(|cx| {
        // SAFETY: every pointer is rooted before the next call that can collect.
        rooted!(&in(cx) let object = unsafe { JS_NewPlainObject(cx) });
        assert!(!object.get().is_null());

        // A number, written and read back.
        rooted!(&in(cx) let mut value = Int32Value(42));
        rooted!(&in(cx) let mut out = UndefinedValue());
        set(cx, object.handle(), c"answer", value.handle());
        get(cx, object.handle(), c"answer", out.handle_mut());
        assert!(out.get().is_number());
        assert_eq!(out.get().to_number(), 42.0);
        assert_eq!(peek(cx.no_gc(), out.handle()), 42);

        // A property that was never written is undefined.
        get(cx, object.handle(), c"missing", out.handle_mut());
        assert!(out.get().is_undefined());

        // A property can be written again with a value of another kind.
        value.set(BooleanValue(true));
        set(cx, object.handle(), c"answer", value.handle());
        get(cx, object.handle(), c"answer", out.handle_mut());
        assert!(out.get().is_boolean());
        assert!(out.get().to_boolean());

        value.set(DoubleValue(2.5));
        set(cx, object.handle(), c"answer", value.handle());
        get(cx, object.handle(), c"answer", out.handle_mut());
        assert_eq!(out.get().to_number(), 2.5);

        value.set(NullValue());
        set(cx, object.handle(), c"answer", value.handle());
        get(cx, object.handle(), c"answer", out.handle_mut());
        assert!(out.get().is_null());

        // A mutable handle can be filled by another function.
        fill(out.handle_mut(), Int32Value(9));
        assert_eq!(out.get().to_int32(), 9);

        // An object is stored and comes back as the same object.
        rooted!(&in(cx) let child = unsafe { JS_NewPlainObject(cx) });
        assert_ne!(child.get(), object.get());
        value.set(ObjectValue(child.get()));
        assert!(value.get().is_object());
        assert_eq!(value.get().to_object(), child.get());
        set(cx, object.handle(), c"child", value.handle());
        get(cx, object.handle(), c"child", out.handle_mut());
        assert!(out.get().is_object());
        assert_eq!(out.get().to_object(), child.get());

        // Writing through the object that came back is seen through the original handle.
        rooted!(&in(cx) let fetched = out.get().to_object());
        value.set(Int32Value(7));
        set(cx, fetched.handle(), c"depth", value.handle());
        get(cx, child.handle(), c"depth", out.handle_mut());
        assert_eq!(out.get().to_int32(), 7);

        // And all of it is still there after a collection.
        // SAFETY: everything that is used afterwards is rooted.
        unsafe { JS_GC(cx, GCReason::API) };
        get(cx, object.handle(), c"child", out.handle_mut());
        assert_eq!(out.get().to_object(), child.get());
        get(cx, child.handle(), c"depth", out.handle_mut());
        assert_eq!(out.get().to_int32(), 7);

        // A variable of a type can be rooted before it has a value, and then holds null.
        rooted!(&in(cx) let empty: *mut js::jsapi::JSObject);
        assert!(empty.get().is_null());
    });
}
