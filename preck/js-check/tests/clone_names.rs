// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The names of `mozjs` that `components/script/dom/indexeddb/key.rs` needs and issue 11 of
//! `docs/design/boa-swap/milestone-4.md` adds, on both engines:
//!
//! | name | `mozjs` path |
//! | --- | --- |
//! | `PropertyKey`, `JS_GetStringLength` | `mozjs::jsapi` |
//! | `NewArrayObject1`, `JS_StringToId`, `JS_IndexToId`, `JS_IsIdentifier`, `JS_DefinePropertyById2` | `mozjs::rust::wrappers2` |
//!
//! and, with them, **the conversion of IndexedDB keys that needs no serialiser**: numbers, strings, dates and
//! arrays, both ways (the plan's "convert a value to a key" and "convert a key to a value"). `key.rs` is in
//! `script`, which does not build on Boa as a whole until issue 14, so it cannot be run there yet; the two
//! functions below (`convert_value_to_key` and `key_to_value`) are `key.rs`'s steps one for one, written against
//! the same names and with a local `Key` in place of `IndexedDBKeyType`. What they find on SpiderMonkey and on Boa is
//! the same, which is what `key.rs` needs of the engine.

use std::ffi::CString;
use std::ptr::NonNull;

use js::context::JSContext;
use js::conversions::{ToJSValConvertible, jsstr_to_string};
use js::jsapi::{ClippedTime, JS_GetStringLength, JSPROP_ENUMERATE, PropertyKey};
use js::jsval::{DoubleValue, ObjectValue, UndefinedValue};
use js::realm::CurrentRealm;
use js::rooted;
use js::rust::wrappers2::{
    DateGetMsecSinceEpoch, GetArrayLength, IsArrayObject, JS_DefinePropertyById2, JS_GetProperty,
    JS_GetPropertyById, JS_HasOwnPropertyById, JS_IndexToId, JS_IsIdentifier, JS_StringToId,
    NewArrayObject1, NewDateObject, ObjectIsDate, SameValue,
};
use js::rust::{
    CompileOptionsWrapper, HandleObject, HandleValue, MutableHandleValue, evaluate_script,
};

/// A key of IndexedDB, less the binary kind (which is a buffer source, `6a`'s and the buffers' business).
#[derive(Clone, Debug, PartialEq)]
enum Key {
    Number(f64),
    String(String),
    Date(f64),
    Array(Vec<Key>),
}

#[derive(Debug, PartialEq)]
enum Converted {
    Valid(Key),
    Invalid,
}

/// Evaluates `code` in `global` and gives what it makes to `read`, in a rooted slot.
fn evaluate<R>(
    cx: &mut JSContext,
    global: HandleObject,
    code: &str,
    read: impl FnOnce(&mut JSContext, HandleValue) -> R,
) -> R {
    rooted!(&in(cx) let mut value = UndefinedValue());
    let options = CompileOptionsWrapper::new(cx, CString::new("clone_names").unwrap(), 1);
    assert!(
        evaluate_script(cx, global, code, value.handle_mut(), options).is_ok(),
        "{code}"
    );
    read(cx, value.handle())
}

/// <https://www.w3.org/TR/IndexedDB-3/#convert-a-value-to-a-key>, as `key.rs` writes it.
fn convert_value_to_key(
    cx: &mut JSContext,
    input: HandleValue,
    seen: Option<Vec<HandleValue>>,
) -> Result<Converted, ()> {
    // Step 1: If seen was not given, then let seen be a new empty set.
    let mut seen = seen.unwrap_or_default();

    // Step 2: If seen contains input, then return "invalid value".
    for seen_input in &seen {
        let mut same = false;
        // SAFETY: the handles are rooted.
        if unsafe { !SameValue(cx, *seen_input, input, &mut same) } {
            return Err(());
        }
        if same {
            return Ok(Converted::Invalid);
        }
    }

    // Number.
    if input.is_number() {
        if input.to_number().is_nan() {
            return Ok(Converted::Invalid);
        }
        return Ok(Converted::Valid(Key::Number(input.to_number())));
    }

    // String.
    if input.is_string() {
        let string_ptr = NonNull::new(input.to_string()).unwrap();
        // SAFETY: the string is that of a rooted value.
        let key = unsafe { jsstr_to_string(cx, string_ptr) };
        return Ok(Converted::Valid(Key::String(key)));
    }

    if input.is_object() {
        rooted!(&in(cx) let object = input.to_object());
        // SAFETY: the handles are rooted, and the pointers are of locals.
        unsafe {
            // Date.
            let mut is_date = false;
            if !ObjectIsDate(cx, object.handle(), &mut is_date) {
                return Err(());
            }
            if is_date {
                let mut ms = f64::NAN;
                if !DateGetMsecSinceEpoch(cx, object.handle(), &mut ms) {
                    return Err(());
                }
                if ms.is_nan() {
                    return Ok(Converted::Invalid);
                }
                return Ok(Converted::Valid(Key::Date(ms)));
            }

            // Array.
            let mut is_array = false;
            if !IsArrayObject(cx, input, &mut is_array) {
                return Err(());
            }
            if is_array {
                let mut len = 0;
                if !GetArrayLength(cx, object.handle(), &mut len) {
                    return Err(());
                }
                seen.push(input);
                let mut keys = vec![];
                let mut index: u32 = 0;
                while index < len {
                    rooted!(&in(cx) let mut id: PropertyKey);
                    if !JS_IndexToId(cx, index, id.handle_mut()) {
                        return Err(());
                    }
                    let mut hop = false;
                    if !JS_HasOwnPropertyById(cx, object.handle(), id.handle(), &mut hop) {
                        return Err(());
                    }
                    if !hop {
                        return Ok(Converted::Invalid);
                    }
                    rooted!(&in(cx) let mut entry = UndefinedValue());
                    if !JS_GetPropertyById(cx, object.handle(), id.handle(), entry.handle_mut()) {
                        return Err(());
                    }
                    let key = match convert_value_to_key(cx, entry.handle(), Some(seen.clone()))? {
                        Converted::Valid(key) => key,
                        Converted::Invalid => return Ok(Converted::Invalid),
                    };
                    keys.push(key);
                    index += 1;
                }
                return Ok(Converted::Valid(Key::Array(keys)));
            }
        }
    }

    // Otherwise, "invalid type".
    Ok(Converted::Invalid)
}

/// <https://www.w3.org/TR/IndexedDB-3/#convert-a-key-to-a-value>, as `key.rs` writes it (`key_type_to_jsval`).
fn key_to_value(cx: &mut JSContext, key: &Key, mut result: MutableHandleValue) {
    match key {
        Key::Number(n) => result.set(DoubleValue(*n)),
        Key::String(s) => s.to_jsval(cx, result),
        Key::Date(d) => unsafe {
            // SAFETY: the date is rooted at once by `to_jsval`'s caller below.
            let date = NewDateObject(cx, ClippedTime { t: *d });
            assert!(!date.is_null(), "a date");
            date.to_jsval(cx, result);
        },
        Key::Array(a) => unsafe {
            // SAFETY: the array is rooted at once.
            rooted!(&in(cx) let array = NewArrayObject1(cx, 0));
            assert!(!array.get().is_null(), "an array");
            for (index, entry_key) in a.iter().enumerate() {
                rooted!(&in(cx) let mut entry = UndefinedValue());
                key_to_value(cx, entry_key, entry.handle_mut());
                rooted!(&in(cx) let mut id: PropertyKey);
                assert!(JS_IndexToId(cx, index as u32, id.handle_mut()));
                assert!(JS_DefinePropertyById2(
                    cx,
                    array.handle(),
                    id.handle(),
                    entry.handle(),
                    JSPROP_ENUMERATE as u32,
                ));
            }
            result.set(ObjectValue(array.get()));
        },
    }
}

/// `convert_value_to_key` of what a script writes.
fn conversion(cx: &mut JSContext, global: HandleObject) {
    use Converted::{Invalid, Valid};
    let number = |n| Valid(Key::Number(n));
    let string = |s: &str| Valid(Key::String(s.to_owned()));
    let date = |d| Valid(Key::Date(d));
    let array = |entries: Vec<Key>| Valid(Key::Array(entries));

    let cases: Vec<(&str, Converted)> = vec![
        ("1", number(1.0)),
        ("-0", number(-0.0)),
        ("1.5e3", number(1500.0)),
        ("Infinity", number(f64::INFINITY)),
        ("NaN", Invalid),
        ("'abc'", string("abc")),
        ("''", string("")),
        ("'\\u00e9\\ud83d\\ude00'", string("é😀")),
        ("new Date(86400000)", date(86_400_000.0)),
        ("new Date(0)", date(0.0)),
        ("new Date(NaN)", Invalid),
        ("[]", array(vec![])),
        (
            "[1, 'a', new Date(5), [2, [3]]]",
            array(vec![
                Key::Number(1.0),
                Key::String("a".into()),
                Key::Date(5.0),
                Key::Array(vec![Key::Number(2.0), Key::Array(vec![Key::Number(3.0)])]),
            ]),
        ),
        // Invalid values: a hole, an invalid entry, a type that is not a key, a cycle.
        ("[1, , 2]", Invalid),
        ("[1, NaN]", Invalid),
        ("[1, {}]", Invalid),
        ("true", Invalid),
        ("null", Invalid),
        ("undefined", Invalid),
        ("({})", Invalid),
        ("(() => 1)", Invalid),
        ("(() => { const a = []; a.push(a); return a; })()", Invalid),
        // The same array twice in two branches is not a cycle: `seen` is the path, not everything met.
        (
            "(() => { const a = []; return [a, a]; })()",
            array(vec![Key::Array(vec![]), Key::Array(vec![])]),
        ),
    ];
    for (code, expected) in cases {
        evaluate(cx, global, code, |cx, value| {
            assert_eq!(
                convert_value_to_key(cx, value, None),
                Ok(expected),
                "{code}"
            );
        });
    }
}

/// A key goes to a value and comes back as the same key, and what a script sees is what the standard says.
fn round_trip(cx: &mut JSContext) {
    let keys = [
        Key::Number(42.5),
        Key::String("héllo".into()),
        Key::Date(1_700_000_000_000.0),
        Key::Array(vec![]),
        Key::Array(vec![
            Key::Number(1.0),
            Key::String("two".into()),
            Key::Date(3.0),
            Key::Array(vec![Key::Array(vec![Key::Number(4.0)])]),
        ]),
    ];
    for key in keys {
        rooted!(&in(cx) let mut value = UndefinedValue());
        key_to_value(cx, &key, value.handle_mut());
        assert_eq!(
            convert_value_to_key(cx, value.handle(), None),
            Ok(Converted::Valid(key.clone())),
            "{key:?}"
        );
    }

    // What a script sees of an array that was a key: a real `Array`, of the length of the key, with the entries.
    rooted!(&in(cx) let mut value = UndefinedValue());
    key_to_value(
        cx,
        &Key::Array(vec![
            Key::Number(1.0),
            Key::String("a".into()),
            Key::Date(5.0),
        ]),
        value.handle_mut(),
    );
    rooted!(&in(cx) let object = value.to_object());
    // SAFETY: the handles are rooted.
    unsafe {
        let mut is_array = false;
        assert!(IsArrayObject(cx, value.handle(), &mut is_array));
        assert!(is_array);
        let mut length = 0;
        assert!(GetArrayLength(cx, object.handle(), &mut length));
        assert_eq!(length, 3);
        // The entry that is a date is a `Date` of the right time, and an entry that is a string is a string.
        rooted!(&in(cx) let mut third = UndefinedValue());
        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"2".as_ptr(),
            third.handle_mut()
        ));
        rooted!(&in(cx) let third_object = third.to_object());
        let mut is_date = false;
        assert!(ObjectIsDate(cx, third_object.handle(), &mut is_date));
        assert!(is_date);
        let mut time = 0.0;
        assert!(DateGetMsecSinceEpoch(cx, third_object.handle(), &mut time));
        assert_eq!(time, 5.0);
        rooted!(&in(cx) let mut second = UndefinedValue());
        assert!(JS_GetProperty(
            cx,
            object.handle(),
            c"1".as_ptr(),
            second.handle_mut()
        ));
        assert!(second.is_string());
    }
}

/// A string is the key of a property, and so is a number; the key reaches the property of the object.
fn property_keys(cx: &mut JSContext) {
    // SAFETY: the handles are rooted.
    unsafe {
        rooted!(&in(cx) let array = NewArrayObject1(cx, 0));
        assert!(!array.get().is_null());
        let mut length = 99;
        assert!(GetArrayLength(cx, array.handle(), &mut length));
        assert_eq!(length, 0);

        // `NewArrayObject1(cx, 3)` is an array with the length 3 and no entries.
        rooted!(&in(cx) let three = NewArrayObject1(cx, 3));
        assert!(GetArrayLength(cx, three.handle(), &mut length));
        assert_eq!(length, 3);
        rooted!(&in(cx) let mut id: PropertyKey);
        assert!(JS_IndexToId(cx, 1, id.handle_mut()));
        let mut found = true;
        assert!(JS_HasOwnPropertyById(
            cx,
            three.handle(),
            id.handle(),
            &mut found
        ));
        assert!(!found, "a hole");

        // A string is a key, and a string that is an index is the key of that index: both name the element.
        rooted!(&in(cx) let mut text = UndefinedValue());
        "1".to_jsval(cx, text.handle_mut());
        rooted!(&in(cx) let one = text.to_string());
        rooted!(&in(cx) let mut from_string: PropertyKey);
        assert!(JS_StringToId(cx, one.handle(), from_string.handle_mut()));
        rooted!(&in(cx) let value = DoubleValue(7.0));
        assert!(JS_DefinePropertyById2(
            cx,
            three.handle(),
            from_string.handle(),
            value.handle(),
            JSPROP_ENUMERATE as u32,
        ));
        assert!(JS_HasOwnPropertyById(
            cx,
            three.handle(),
            id.handle(),
            &mut found
        ));
        assert!(
            found,
            "the key of the string \"1\" is the key of the index 1"
        );
        rooted!(&in(cx) let mut read = UndefinedValue());
        assert!(JS_GetPropertyById(
            cx,
            three.handle(),
            id.handle(),
            read.handle_mut()
        ));
        assert_eq!(read.to_number(), 7.0);

        // A name that is not an index is a key of its own, and defines a property by its name.
        "answer".to_jsval(cx, text.handle_mut());
        rooted!(&in(cx) let name = text.to_string());
        rooted!(&in(cx) let mut by_name: PropertyKey);
        assert!(JS_StringToId(cx, name.handle(), by_name.handle_mut()));
        assert!(JS_DefinePropertyById2(
            cx,
            three.handle(),
            by_name.handle(),
            value.handle(),
            JSPROP_ENUMERATE as u32,
        ));
        assert!(JS_GetProperty(
            cx,
            three.handle(),
            c"answer".as_ptr(),
            read.handle_mut()
        ));
        assert_eq!(read.to_number(), 7.0);
        assert!(JS_HasOwnPropertyById(
            cx,
            three.handle(),
            id.handle(),
            &mut found
        ));

        // The length of a string, in code units.
        for (text_value, units) in [("", 0), ("abc", 3), ("é", 1), ("😀", 2)] {
            text_value.to_jsval(cx, read.handle_mut());
            assert_eq!(JS_GetStringLength(read.to_string()), units, "{text_value}");
        }
    }
}

/// An `IdentifierName` is a string of the characters that start and continue one, and reserved words are names.
fn identifiers(cx: &mut JSContext) {
    for (text, expected) in [
        ("a", true),
        ("abc", true),
        ("a1", true),
        ("$", true),
        ("_x", true),
        ("class", true),
        ("null", true),
        ("true", true),
        ("this", true),
        ("é", true),
        ("名前", true),
        ("", false),
        ("1a", false),
        ("a-b", false),
        ("a.b", false),
        ("a b", false),
        (" a", false),
        ("a ", false),
        ("a\nb", false),
        ("a+b", false),
        ("a\\u0062", false),
        ("#a", false),
        ("'a'", false),
        ("/*c*/a", false),
        ("a//c", false),
        ("😀", false),
    ] {
        rooted!(&in(cx) let mut value = UndefinedValue());
        text.to_jsval(cx, value.handle_mut());
        rooted!(&in(cx) let string = value.to_string());
        let mut is_identifier = !expected;
        // SAFETY: the handle is rooted.
        assert!(unsafe { JS_IsIdentifier(cx, string.handle(), &mut is_identifier) });
        assert_eq!(is_identifier, expected, "{text:?}");
    }
}

fn names(cx: &mut JSContext) {
    let current = CurrentRealm::assert(cx).global().get();
    rooted!(&in(cx) let global = current);
    property_keys(cx);
    identifiers(cx);
    conversion(cx, global.handle());
    round_trip(cx);
}

#[test]
fn the_names_of_the_keys_of_indexeddb_by_the_paths_of_mozjs() {
    preck_js_check::run(names);
}
