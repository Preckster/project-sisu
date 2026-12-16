// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that the conversions of sequences, records, `object` and `any` use (issue 15 of
//! `docs/design/boa-swap/milestone-3.md`), on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `Vec<T>` to and from a value | `mozjs::conversions` |
//! | `*mut JSObject` from a value | `mozjs::conversions` |
//! | `auto_root!`, `CustomAutoRooterGuard` | `mozjs::auto_root`, `mozjs::rust::CustomAutoRooterGuard` |
//! | `IdVector` | `mozjs::rust::IdVector` |
//! | `jsid`, `PropertyDescriptor` | `mozjs::jsapi::jsid`, `mozjs::jsapi::PropertyDescriptor` |
//! | `GetPropertyKeys` | `mozjs::rust::wrappers2::GetPropertyKeys` |
//! | `JS_GetOwnPropertyDescriptorById` | `mozjs::rust::wrappers2::JS_GetOwnPropertyDescriptorById` |
//! | `JS_GetPropertyById` | `mozjs::rust::wrappers2::JS_GetPropertyById` |
//! | `JS_IdToValue` | `mozjs::rust::wrappers2::JS_IdToValue` |
//! | `JS_DefineUCProperty2` | `mozjs::rust::wrappers2::JS_DefineUCProperty2` |
//! | `IsArrayObject` | `mozjs::rust::wrappers2::IsArrayObject` |
//! | `JS_FreezeObject` | `mozjs::rust::wrappers2::JS_FreezeObject` |
//!
//! What the stand-in does differently is not asked here, and is listed in
//! `docs/design/boa-swap/script-bindings-sequences.md`: a key or a value that is a symbol, a `Symbol.iterator`
//! that is `null`, and a proxy of an array.

use std::ffi::CString;

use js::context::JSContext;
use js::conversions::{
    ConversionBehavior, ConversionResult, FromJSValConvertible, ToJSValConvertible,
};
use js::jsapi::{
    JSITER_HIDDEN, JSITER_OWNONLY, JSITER_SYMBOLS, JSObject, JSPROP_ENUMERATE, PropertyDescriptor,
};
use js::jsval::{Int32Value, JSVal, UndefinedValue};
use js::realm::CurrentRealm;
use js::rust::wrappers2::{
    GetPropertyKeys, IsArrayObject, JS_ClearPendingException, JS_DefineUCProperty2,
    JS_FreezeObject, JS_GetOwnPropertyDescriptorById, JS_GetPropertyById, JS_IdToValue,
    JS_IsExceptionPending, JS_NewPlainObject,
};
use js::rust::{
    CompileOptionsWrapper, CustomAutoRooterGuard, HandleObject, HandleValue, IdVector,
    evaluate_script,
};
use js::{auto_root, rooted};

/// Evaluates `code` in `global` and gives the result to `read`, in a rooted slot.
fn with_value<R>(
    cx: &mut JSContext,
    global: HandleObject,
    code: &str,
    read: impl FnOnce(&mut JSContext, HandleValue) -> R,
) -> R {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("sequence_names").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code}"
    );
    read(cx, value.handle())
}

/// Whether `code`, a function of one argument, gives true for `value`.
fn check(cx: &mut JSContext, global: HandleObject, name: &str, value: HandleValue, code: &str) {
    let name = CString::new(name).unwrap();
    // SAFETY: a live context, global and value.
    assert!(unsafe { js::rust::wrappers2::JS_SetProperty(cx, global, name.as_ptr(), value) });
    let passed = with_value(cx, global, code, |_, result| {
        result.is_boolean() && result.to_boolean()
    });
    assert!(passed, "{code}");
}

fn long_sequence(cx: &mut JSContext, value: HandleValue) -> Result<ConversionResult<Vec<i32>>, ()> {
    Vec::<i32>::from_jsval(cx, value, ConversionBehavior::Default)
}

/// The sum of the integers in a rooted vector of values: what a method that takes a `sequence<any>` is given.
fn sum(values: CustomAutoRooterGuard<Vec<JSVal>>) -> i32 {
    values.iter().map(|value| value.to_int32()).sum()
}

fn sequences(cx: &mut JSContext, global: HandleObject) {
    // Read through the iterator protocol: an array, any other iterable, and each item converted as it comes.
    for (code, expected) in [
        ("[1, 2, 3]", vec![1, 2, 3]),
        ("[]", vec![]),
        ("new Set([4, '5'])", vec![4, 5]),
        ("(function* () { yield 6; yield 7.9; })()", vec![6, 7]),
        (
            "({ [Symbol.iterator]() { return [8][Symbol.iterator](); } })",
            vec![8],
        ),
    ] {
        match with_value(cx, global, code, long_sequence) {
            Ok(ConversionResult::Success(items)) => assert_eq!(items, expected, "{code}"),
            _ => panic!("{code} is a sequence"),
        }
    }
    // A value that is not an object, or has no `Symbol.iterator`, is a failure with no exception.
    for (code, message) in [
        ("5", c"Value is not an object"),
        ("'text'", c"Value is not an object"),
        ("null", c"Value is not an object"),
        ("({})", c"Value is not iterable"),
    ] {
        match with_value(cx, global, code, long_sequence) {
            Ok(ConversionResult::Failure(reason)) => assert_eq!(&*reason, message, "{code}"),
            _ => panic!("{code} is not a sequence"),
        }
        // SAFETY: a live context.
        assert!(!unsafe { JS_IsExceptionPending(cx) }, "{code}");
    }
    // What the iterator or the conversion of an item throws stays pending.
    for code in [
        "({ [Symbol.iterator]() { throw new RangeError('no'); } })",
        "[{ valueOf() { throw new RangeError('no'); } }]",
        "({ [Symbol.iterator]() { return { next() { throw new RangeError('no'); } }; } })",
    ] {
        assert!(
            with_value(cx, global, code, long_sequence).is_err(),
            "{code}"
        );
        // SAFETY: a live context.
        unsafe {
            assert!(JS_IsExceptionPending(cx), "{code}");
            JS_ClearPendingException(cx);
        }
    }

    // Written as a new array, with each item defined on it.
    rooted!(&in(cx) let mut array = UndefinedValue());
    vec![1i32, 2, 3].to_jsval(cx, array.handle_mut());
    check(
        cx,
        global,
        "written",
        array.handle(),
        "Array.isArray(written) && written.length === 3 && written.join() === '1,2,3' &&
            Object.getPrototypeOf(written) === Array.prototype &&
            Object.getOwnPropertyDescriptor(written, '0').writable",
    );
    let mut is_array = false;
    // SAFETY: a live context and value, and a writable result.
    assert!(unsafe { IsArrayObject(cx, array.handle(), &mut is_array) });
    assert!(is_array);
    with_value(cx, global, "({ length: 0 })", |cx, value| {
        let mut is_array = true;
        // SAFETY: as above.
        assert!(unsafe { IsArrayObject(cx, value, &mut is_array) });
        assert!(!is_array);
    });

    // `sequence<any>` and `sequence<object>`: bare pointers, which `auto_root!` roots for the call.
    let values: Vec<JSVal> = match with_value(cx, global, "[1, 2, 39]", |cx, value| {
        Vec::<JSVal>::from_jsval(cx, value, ())
    }) {
        Ok(ConversionResult::Success(values)) => values,
        _ => panic!("a sequence of any"),
    };
    auto_root!(&in(cx) let values = values);
    assert_eq!(sum(values), 42);

    with_value(cx, global, "[{ tag: 1 }, { tag: 2 }]", |cx, value| {
        let objects: Vec<*mut JSObject> = match Vec::from_jsval(cx, value, ()) {
            Ok(ConversionResult::Success(objects)) => objects,
            _ => panic!("a sequence of objects"),
        };
        auto_root!(&in(cx) let objects = objects);
        assert_eq!(objects.len(), 2);
        assert!(objects.iter().all(|object| !object.is_null()));
        assert_ne!(objects[0], objects[1]);
    });
    // An item that is not an object throws.
    with_value(cx, global, "[{}, 5]", |cx, value| {
        assert!(Vec::<*mut JSObject>::from_jsval(cx, value, ()).is_err());
        // SAFETY: a live context.
        unsafe {
            assert!(JS_IsExceptionPending(cx));
            JS_ClearPendingException(cx);
        }
    });
}

/// The own keys of `object` that `flags` ask for, each as `int 3` or `string name`, with `!` after one whose
/// property is not enumerable and the value of the property after `=`.
fn keys(cx: &mut JSContext, object: HandleObject, flags: u32) -> Vec<String> {
    let mut ids = IdVector::new(cx);
    // SAFETY: a live context and object, and the handle of a live vector.
    assert!(unsafe { GetPropertyKeys(cx, object, flags, ids.handle_mut()) });
    let mut found = Vec::new();
    for id in &*ids {
        rooted!(&in(cx) let id = *id);
        rooted!(&in(cx) let mut descriptor = PropertyDescriptor::default());
        let mut is_none = true;
        // SAFETY: a live context, object and key, a rooted slot and a writable result.
        assert!(unsafe {
            JS_GetOwnPropertyDescriptorById(
                cx,
                object,
                id.handle(),
                descriptor.handle_mut(),
                &mut is_none,
            )
        });
        assert!(!is_none, "a key that the object listed is a property of it");
        rooted!(&in(cx) let mut value = UndefinedValue());
        // SAFETY: a live context, object and key, and a rooted slot.
        assert!(unsafe { JS_GetPropertyById(cx, object, id.handle(), value.handle_mut()) });
        rooted!(&in(cx) let mut key = UndefinedValue());
        // SAFETY: a live context and key, and a rooted slot.
        assert!(unsafe { JS_IdToValue(cx, id.get(), key.handle_mut()) });
        let name = if id.get().is_int() {
            assert!(key.get().is_int32());
            assert_eq!(key.get().to_int32(), id.get().to_int());
            format!("int {}", id.get().to_int())
        } else {
            assert!(id.get().is_string() && key.get().is_string());
            match String::from_jsval(cx, key.handle(), ()) {
                Ok(ConversionResult::Success(name)) => format!("string {name}"),
                _ => panic!("a string key converts to a string"),
            }
        };
        let hidden = if descriptor.enumerable_() { "" } else { "!" };
        found.push(format!("{name}{hidden}={}", value.get().to_int32()));
    }
    found
}

fn records(cx: &mut JSContext, global: HandleObject) {
    let code = "(() => {
        const object = Object.create({ inherited: 9 });
        object.b = 1; object.a = 2; object[7] = 3; object[2] = 4;
        Object.defineProperty(object, 'hidden', { value: 5, enumerable: false });
        Object.defineProperty(object, 'got', { get() { return 6; }, enumerable: true });
        object[Symbol('left out')] = 7;
        return object;
    })()";
    with_value(cx, global, code, |cx, value| {
        rooted!(&in(cx) let object = value.to_object());
        // The own keys in the standard's order: the indices ascending, then the strings as they were made.
        // Without `JSITER_SYMBOLS` no symbol, and without `JSITER_HIDDEN` no key that is not enumerable.
        assert_eq!(
            keys(cx, object.handle(), JSITER_OWNONLY | JSITER_HIDDEN),
            [
                "int 2=4",
                "int 7=3",
                "string b=1",
                "string a=2",
                "string hidden!=5",
                "string got=6"
            ]
        );
        assert_eq!(
            keys(cx, object.handle(), JSITER_OWNONLY),
            [
                "int 2=4",
                "int 7=3",
                "string b=1",
                "string a=2",
                "string got=6"
            ]
        );
        // With both, the symbol is the last key.
        let mut ids = IdVector::new(cx);
        // SAFETY: a live context and object, and the handle of a live vector.
        assert!(unsafe {
            GetPropertyKeys(
                cx,
                object.handle(),
                JSITER_OWNONLY | JSITER_HIDDEN | JSITER_SYMBOLS,
                ids.handle_mut(),
            )
        });
        assert_eq!(ids.len(), 7);
        assert!(ids[6].is_symbol() && !ids[6].is_string() && !ids[6].is_int());
        assert!(ids[..6].iter().all(|id| !id.is_symbol()));
    });

    // A key that the object does not have: no descriptor, and no exception.
    with_value(cx, global, "({ only: 1 })", |cx, value| {
        rooted!(&in(cx) let object = value.to_object());
        let mut ids = IdVector::new(cx);
        // SAFETY: a live context and object, and the handle of a live vector.
        assert!(unsafe { GetPropertyKeys(cx, object.handle(), JSITER_OWNONLY, ids.handle_mut()) });
        assert_eq!(ids.len(), 1);
        rooted!(&in(cx) let id = ids[0]);
        // SAFETY: the object is rooted as it is made.
        rooted!(&in(cx) let other = unsafe { JS_NewPlainObject(cx) });
        rooted!(&in(cx) let mut descriptor = PropertyDescriptor::default());
        let mut is_none = false;
        // SAFETY: a live context, object and key, a rooted slot and a writable result.
        assert!(unsafe {
            JS_GetOwnPropertyDescriptorById(
                cx,
                other.handle(),
                id.handle(),
                descriptor.handle_mut(),
                &mut is_none,
            )
        });
        assert!(is_none);
    });

    // A record is written with `JS_DefineUCProperty2`: a data property of the object itself, whatever its name.
    // SAFETY: the object is rooted as it is made.
    rooted!(&in(cx) let written = unsafe { JS_NewPlainObject(cx) });
    rooted!(&in(cx) let three = Int32Value(3));
    for name in ["plain", "__proto__", "5"] {
        let name: Vec<u16> = name.encode_utf16().collect();
        // SAFETY: a live context, object and value, and `name.len()` code units at `name`.
        assert!(unsafe {
            JS_DefineUCProperty2(
                cx,
                written.handle(),
                name.as_ptr(),
                name.len(),
                three.handle(),
                JSPROP_ENUMERATE as u32,
            )
        });
    }
    assert_eq!(
        keys(cx, written.handle(), JSITER_OWNONLY),
        ["int 5=3", "string plain=3", "string __proto__=3"]
    );
    rooted!(&in(cx) let mut written_value = UndefinedValue());
    written.get().to_jsval(cx, written_value.handle_mut());
    check(
        cx,
        global,
        "record",
        written_value.handle(),
        "Object.getPrototypeOf(record) === Object.prototype && Object.hasOwn(record, '__proto__') &&
            Object.getOwnPropertyDescriptor(record, 'plain').writable &&
            Object.getOwnPropertyDescriptor(record, 'plain').configurable",
    );

    // Frozen, as a sequence that is kept for an attribute is.
    // SAFETY: a live context and object.
    assert!(unsafe { JS_FreezeObject(cx, written.handle()) });
    check(
        cx,
        global,
        "record",
        written_value.handle(),
        "Object.isFrozen(record) && !Object.getOwnPropertyDescriptor(record, 'plain').writable",
    );
}

fn names(cx: &mut JSContext) {
    let current_global = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current_global);
    sequences(cx, global.handle());
    records(cx, global.handle());
    // SAFETY: a live context.
    assert!(!unsafe { JS_IsExceptionPending(cx) });
}

#[test]
fn sequences_and_the_keys_of_objects_by_the_names_of_mozjs() {
    preck_js_check::run(names);
}
