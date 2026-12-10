// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Entering a second realm and leaving it.

use std::ptr;

use js::context::JSContext;
use js::jsapi::{JSObject, OnNewGlobalHookOption};
use js::jsval::Int32Value;
use js::realm::{AutoRealm, CurrentRealm};
use js::rooted;
use js::rust::wrappers2::{JS_GetProperty, JS_NewGlobalObject, JS_SetProperty};
use js::rust::{HandleObject, RealmOptions, SIMPLE_GLOBAL_CLASS};

fn current_global(cx: &mut JSContext) -> *mut JSObject {
    let realm = CurrentRealm::assert(cx);
    realm.global().get()
}

fn new_global(cx: &mut JSContext, options: &RealmOptions) -> *mut JSObject {
    // SAFETY: the caller roots the result at once.
    unsafe {
        JS_NewGlobalObject(
            cx,
            &SIMPLE_GLOBAL_CLASS,
            ptr::null_mut(),
            OnNewGlobalHookOption::FireOnNewGlobalHook,
            &**options,
        )
    }
}

fn set_number(cx: &mut JSContext, global: HandleObject, name: &std::ffi::CStr, number: i32) {
    rooted!(&in(cx) let value = Int32Value(number));
    // SAFETY: the handles are rooted, and the name is a C string.
    assert!(unsafe { JS_SetProperty(cx, global, name.as_ptr(), value.handle()) });
}

fn is_undefined(cx: &mut JSContext, global: HandleObject, name: &std::ffi::CStr) -> bool {
    rooted!(&in(cx) let mut value = Int32Value(1));
    // SAFETY: as above.
    assert!(unsafe { JS_GetProperty(cx, global, name.as_ptr(), value.handle_mut()) });
    value.get().is_undefined()
}

#[test]
fn entering_a_second_realm_and_leaving_it() {
    preck_js_check::run(|cx| {
        let options = RealmOptions::default();

        // The realm that the test starts in, and its global.
        rooted!(&in(cx) let first = current_global(cx));
        assert!(!first.get().is_null());

        // A second realm, made while the first is current. It has a global of its own, and
        // making it does not change the current realm.
        rooted!(&in(cx) let second = new_global(cx, &options));
        assert!(!second.get().is_null());
        assert_ne!(second.get(), first.get());
        assert_eq!(current_global(cx), first.get());

        {
            let mut entered = AutoRealm::new_from_handle(cx, second.handle());

            // It is the current realm now, and says so in every way it can be asked.
            assert_eq!(entered.global().get(), second.get());
            assert_eq!(current_global(&mut entered), second.get());
            assert_eq!(entered.current_realm().global().get(), second.get());

            // What is done while it is current lands in its global.
            set_number(&mut entered, second.handle(), c"where", 2);
            assert!(!is_undefined(&mut entered, second.handle(), c"where"));
            // The first global does not have it.
            assert!(is_undefined(&mut entered, first.handle(), c"where"));

            // The global can be had with the realm borrowed again, and used at once.
            let (global, realm) = entered.global_and_reborrow();
            set_number(realm, global, c"again", 3);
            assert!(!is_undefined(realm, global, c"again"));

            // A third realm is entered and left in the order of a stack.
            rooted!(&in(realm) let third = new_global(realm, &options));
            {
                let mut inner = AutoRealm::new_from_handle(&mut entered, third.handle());
                assert_eq!(current_global(&mut inner), third.get());
                assert_ne!(third.get(), second.get());
            }
            assert_eq!(current_global(&mut entered), second.get());
        }

        // The second realm has been left, and the first is current again.
        assert_eq!(current_global(cx), first.get());
        // Both globals keep what was written to them; the first has none of the second's.
        assert!(!is_undefined(cx, second.handle(), c"where"));
        assert!(is_undefined(cx, first.handle(), c"where"));
        assert!(is_undefined(cx, first.handle(), c"again"));

        // Entering it a second time works as the first.
        {
            let mut entered = AutoRealm::new_from_handle(cx, second.handle());
            assert_eq!(current_global(&mut entered), second.get());
        }
        assert_eq!(current_global(cx), first.get());
    });
}
