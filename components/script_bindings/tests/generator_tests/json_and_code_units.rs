// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The two functions of `script_bindings/str.rs` that read a value of the engine, on Boa (issue 10 of
//! `docs/design/boa-swap/milestone-4.md`): `serialize_jsval_to_json_utf8`, which `Response.json()` and
//! `XMLHttpRequest` write a body with, and `js_string_to_code_units`, which `TextEncoderStream` reads a chunk
//! with. Their text is SpiderMonkey's, unchanged; the names that it calls (`ToJSON`, `HandleObject::null()`,
//! `JS_DeprecatedStringHasLatin1Chars`, `JS_GetTwoByteStringCharsAndLength`) are the stand-in's, tested by their
//! own names on both engines in `preck/js-check/tests/web_names.rs`.

use std::ptr;

use js::context::JSContext;
use js::jsapi::JSString;
use js::rooted;
use script_bindings::error::Error;
use script_bindings::js::{
    JS_ClearPendingException, JS_GetPendingException, JS_IsExceptionPending,
};
use script_bindings::str::{
    ConversionResult, js_string_to_code_units, serialize_jsval_to_json_utf8,
};

use crate::harness::Page;
use crate::with_page;

/// Whether an exception is pending, and of the kind that `kind` names; it is cleared.
fn threw(page: &mut Page<'_>, kind: &str) -> bool {
    let mut pending = false;
    page.define_value("thrown", |cx, value| {
        pending = JS_GetPendingException(cx, value);
        JS_ClearPendingException(cx);
    });
    pending && page.eval_bool(&format!("thrown instanceof {kind}"))
}

/// What `serialize_jsval_to_json_utf8` gives for the value of `code`: the text, or the kind of its error.
fn json(page: &mut Page<'_>, code: &str) -> Result<String, &'static str> {
    let result = page.with_value(code, |cx, value| {
        let result = serialize_jsval_to_json_utf8(cx, value);
        match result {
            Ok(text) => {
                assert!(!JS_IsExceptionPending(cx));
                Ok(text.to_string())
            },
            Err(Error::Type(_)) => {
                assert!(!JS_IsExceptionPending(cx));
                Err("a type error")
            },
            Err(Error::JSFailed) => {
                assert!(JS_IsExceptionPending(cx));
                Err("an exception")
            },
            Err(_) => Err("another error"),
        }
    });
    if result == Err("an exception") {
        JS_ClearPendingException(page.cx());
    }
    result
}

#[test]
fn a_value_is_written_as_json() {
    with_page(|page| {
        assert_eq!(
            json(page, "({a: [1, 'x', null], b: {c: true}})").as_deref(),
            Ok(r#"{"a":[1,"x",null],"b":{"c":true}}"#)
        );
        assert_eq!(json(page, "'text'").as_deref(), Ok(r#""text""#));
        assert_eq!(json(page, "null").as_deref(), Ok("null"));
        assert_eq!(json(page, "-0.5").as_deref(), Ok("-0.5"));
        // The text is UTF-8 with the characters as they are; a lone surrogate, which UTF-8 cannot hold, is
        // written as the escape that `JSON.stringify` gives it.
        assert_eq!(
            json(page, r"'caf\u00e9 \u{1F600}'").as_deref(),
            Ok("\"caf\u{e9} \u{1F600}\"")
        );
        assert_eq!(json(page, r"'\ud800'").as_deref(), Ok(r#""\ud800""#));
        // A `toJSON` method is called.
        assert_eq!(
            json(page, "({toJSON() { return [1]; }})").as_deref(),
            Ok("[1]")
        );
    });
}

#[test]
fn a_value_without_json_is_a_type_error_and_a_throw_is_handed_on() {
    with_page(|page| {
        // What `JSON.stringify` gives `undefined` for: a `TypeError`, by the step of the standard that the
        // function's own text names, with nothing pending.
        for code in ["undefined", "(function () {})", "(class A {})"] {
            assert_eq!(json(page, code), Err("a type error"), "{code}");
        }
        // What `JSON.stringify` throws is left pending for the caller to hand on.
        let cyclic = page.with_value("var o = {}; o.o = o; o", |cx, value| {
            matches!(
                serialize_jsval_to_json_utf8(cx, value),
                Err(Error::JSFailed)
            )
        });
        assert!(cyclic);
        assert!(threw(page, "TypeError"));
        let thrown = page.with_value(
            "({toJSON() { throw new RangeError('no'); }})",
            |cx, value| {
                matches!(
                    serialize_jsval_to_json_utf8(cx, value),
                    Err(Error::JSFailed)
                )
            },
        );
        assert!(thrown);
        assert!(threw(page, "RangeError"));
    });
}

/// The code units that `js_string_to_code_units` gives for the value of `code`, whichever of its two forms the
/// result has; `None` if it fails, with an exception pending.
fn code_units(cx: &mut JSContext, value: js::rust::HandleValue) -> Option<Vec<u16>> {
    rooted!(&in(cx) let mut string = ptr::null_mut::<JSString>());
    match js_string_to_code_units(cx, value, string.handle_mut()) {
        Ok(ConversionResult::CodeUnits(units)) => {
            assert!(!string.get().is_null());
            Some(units.0)
        },
        Ok(ConversionResult::String(text)) => {
            assert!(!string.get().is_null());
            Some(text.encode_utf16().collect())
        },
        Err(Error::JSFailed) => {
            assert!(JS_IsExceptionPending(cx));
            None
        },
        Err(_) => panic!("a conversion to a string fails with an exception or not at all"),
    }
}

#[test]
fn the_code_units_of_a_string_are_read_as_they_are() {
    with_page(|page| {
        let units = |page: &mut Page<'_>, code: &str| page.with_value(code, code_units);
        let utf16 = |text: &str| Some(text.encode_utf16().collect::<Vec<u16>>());

        assert_eq!(units(page, "'abc'"), utf16("abc"));
        assert_eq!(units(page, "''"), utf16(""));
        assert_eq!(units(page, r"'caf\u00e9'"), utf16("caf\u{e9}"));
        assert_eq!(
            units(page, r"'\u0100 \u{1F600}'"),
            utf16("\u{100} \u{1F600}")
        );
        // A lone surrogate stays the code unit that it is: this is what the function is for, and what a
        // `DOMString` of this crate would not keep.
        assert_eq!(
            units(page, r"'a\ud800b\udc00'"),
            Some(vec![0x61, 0xD800, 0x62, 0xDC00])
        );
        // The two halves of a pair that script put together from two strings.
        assert_eq!(
            units(page, r"'\ud83d' + '\ude00'"),
            Some(vec![0xD83D, 0xDE00])
        );
        // What is not a string is converted as `ToString` converts it; `null` is not the empty string.
        assert_eq!(units(page, "12.5"), utf16("12.5"));
        assert_eq!(units(page, "null"), utf16("null"));
        assert_eq!(units(page, "undefined"), utf16("undefined"));
        assert_eq!(
            units(page, "({toString() { return 'made'; }})"),
            utf16("made")
        );
    });
}

#[test]
fn a_value_that_has_no_string_leaves_its_exception() {
    with_page(|page| {
        // An object with no `toString` and no `valueOf` has no primitive value.
        assert_eq!(page.with_value("Object.create(null)", code_units), None);
        assert!(threw(page, "TypeError"));
        assert_eq!(
            page.with_value("({toString() { throw new RangeError('no'); }})", code_units),
            None
        );
        assert!(threw(page, "RangeError"));
    });
}
