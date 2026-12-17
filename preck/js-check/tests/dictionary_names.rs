// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the conversions of dictionaries use (`get_dictionary_property`,
//! `set_dictionary_property` and the `ToJSValConvertible` of a dictionary, issue 14 of
//! `docs/design/boa-swap/milestone-3.md`), on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `JS_HasProperty` | `mozjs::rust::wrappers2::JS_HasProperty` |
//! | `JS_HasOwnProperty` | `mozjs::rust::wrappers2::JS_HasOwnProperty` |
//! | `JS_NewObject` with a null class | `mozjs::rust::wrappers2::JS_NewObject` |

use js::context::JSContext;
use js::jsval::{Int32Value, ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::wrappers2::{
    JS_GetProperty, JS_HasOwnProperty, JS_HasProperty, JS_NewObject, JS_NewPlainObject,
    JS_SetProperty,
};

fn has(cx: &mut JSContext, object: js::rust::HandleObject, name: &std::ffi::CStr) -> (bool, bool) {
    let mut found = false;
    let mut own = false;
    // SAFETY: a live context and object, and writable results.
    unsafe {
        assert!(JS_HasProperty(cx, object, name.as_ptr(), &mut found));
        assert!(JS_HasOwnProperty(cx, object, name.as_ptr(), &mut own));
    }
    (found, own)
}

fn properties_by_name(cx: &mut JSContext) {
    // SAFETY: every object is rooted as it is made, and the handles are rooted.
    unsafe {
        // A null class is the plain class: an ordinary object whose prototype is `Object.prototype`.
        rooted!(&in(cx) let object = JS_NewObject(cx, std::ptr::null()));
        assert!(!object.get().is_null());
        let (found, own) = has(cx, object.handle(), c"toString");
        assert!(found && !own, "toString is inherited from Object.prototype");
        let (found, own) = has(cx, object.handle(), c"count");
        assert!(!found && !own);

        rooted!(&in(cx) let value = Int32Value(3));
        assert!(JS_SetProperty(
            cx,
            object.handle(),
            c"count".as_ptr(),
            value.handle()
        ));
        let (found, own) = has(cx, object.handle(), c"count");
        assert!(found && own);
        // A property whose value is `undefined` is there.
        rooted!(&in(cx) let undefined = UndefinedValue());
        assert!(JS_SetProperty(
            cx,
            object.handle(),
            c"nothing".as_ptr(),
            undefined.handle()
        ));
        assert_eq!(has(cx, object.handle(), c"nothing"), (true, true));

        // A property of the prototype chain is found by `JS_HasProperty` and is not own: a dictionary reads
        // the members that an object inherits, as WebIDL says.
        rooted!(&in(cx) let child = JS_NewPlainObject(cx));
        rooted!(&in(cx) let prototype = ObjectValue(object.get()));
        assert!(JS_SetProperty(
            cx,
            child.handle(),
            c"__proto__".as_ptr(),
            prototype.handle()
        ));
        assert_eq!(has(cx, child.handle(), c"count"), (true, false));
        rooted!(&in(cx) let mut read = UndefinedValue());
        assert!(JS_GetProperty(
            cx,
            child.handle(),
            c"count".as_ptr(),
            read.handle_mut()
        ));
        assert_eq!(read.get().to_int32(), 3);
    }
}

#[test]
fn properties_by_name_as_the_conversions_of_dictionaries_ask() {
    preck_js_check::run(properties_by_name);
}
