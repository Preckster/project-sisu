// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BorrowedDOMString` on both engines: the argument that the generator writes for a method in the
//! `borrowed_strings` of `Bindings.conf` (`document.querySelector` and the like). On SpiderMonkey `as_str` reads a
//! string of ASCII characters in place; Boa's strings are not read in place, and both of its forms give the Rust
//! string that `jsstr_to_string` makes.

use js::context::JSContext;
use js::rooted;
use js::rust::HandleValue;
use script_bindings::str::BorrowedDOMString;

use crate::with_page;

/// Converts `value` as the generated text converts an argument (the goldens
/// `codegen/tests/golden/*/Bindings/TestBorrowedStringsBinding.rs`), and gives what `as_str` reads before and
/// after `str`, and what `str` gives. `None` if the conversion failed.
fn read(cx: &mut JSContext, value: HandleValue) -> Option<[String; 3]> {
    rooted!(&in(cx) let string = unsafe { js::rust::ToString(cx, value) });
    if string.is_null() {
        return None;
    }
    let borrowed = BorrowedDOMString::from_js_string(string.handle());
    let first = borrowed.as_str(cx.no_gc()).to_owned();
    let whole = borrowed.str().to_owned();
    // The Rust string is made once and kept.
    assert!(std::ptr::eq(borrowed.str(), borrowed.str()));
    let second = borrowed.as_str(cx.no_gc()).to_owned();
    assert_eq!(borrowed.to_string(), whole);
    Some([first, whole, second])
}

#[test]
fn a_borrowed_string_reads_as_the_string_of_the_script() {
    with_page(|page| {
        for (code, expected) in [
            ("'div > .a'", "div > .a"),
            ("''", ""),
            // Latin-1 and not ASCII: the bytes of the engine's string are not UTF-8.
            (r"'caf\u00e9'", "caf\u{e9}"),
            // Not Latin-1.
            (r"'\u0100 \u{1F600}'", "\u{100} \u{1F600}"),
            // A lone surrogate has no Rust form.
            (r"'a\ud800b'", "a\u{FFFD}b"),
            // A string that script put together, and what is not a string.
            ("['#a', '#b'].join(', ') + ' i'", "#a, #b i"),
            ("12.5", "12.5"),
            ("null", "null"),
            ("({toString() { return 'made'; }})", "made"),
        ] {
            let read = page.with_value(code, read);
            assert_eq!(read, Some([expected; 3].map(str::to_owned)), "{code}");
        }
    });
}

#[test]
fn a_borrowed_string_of_rust_is_itself() {
    with_page(|page| {
        page.with_value("null", |cx, _| {
            let text = "a\u{e9}";
            let borrowed = BorrowedDOMString::from(text);
            assert!(std::ptr::eq(borrowed.str(), text));
            assert!(std::ptr::eq(borrowed.as_str(cx.no_gc()), text));
        });
    });
}
