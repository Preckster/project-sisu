// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `js::boa_stub!` (issue 4 of `docs/design/boa-swap/milestone-3.md`): what the Boa back end of the
//! binding generator writes where a conversion names something that is not on Boa yet.
//!
//! The macro is the same under both engines, so these tests run under either.

/// A stub has the type `!`, so it can be the whole body of a function of any signature, as the
/// generator writes it: the signature of a conversion stays the one that SpiderMonkey's text has.
fn convert(_value: &str) -> Result<Option<u32>, ()> {
    js::boa_stub!("conversion of a string", "issue 12")
}

fn unit(_value: u8) {
    js::boa_stub!("a function that returns nothing", "issue 14")
}

#[test]
fn a_stub_panics_and_names_what_is_missing_and_the_issue_that_writes_it() {
    let message = std::panic::catch_unwind(|| {
        let _ = convert("x");
    })
    .expect_err("a stub must panic when it is run");
    // The payload is a `&'static str` when the compiler has joined the two literals into the format
    // string, and a `String` when it has not; either way it is the same text.
    let message = message
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| message.downcast_ref::<String>().cloned())
        .expect("the panic carries a message");
    assert_eq!(
        message,
        "js::boa_stub!: conversion of a string is not written for Boa yet (issue 12)"
    );
}

#[test]
fn a_stub_in_a_function_that_returns_nothing_panics_too() {
    assert!(std::panic::catch_unwind(|| unit(0)).is_err());
}

#[test]
fn a_stub_in_an_expression_has_any_type_and_is_not_run_unless_it_is_reached() {
    let reached = |flag: bool| -> u32 {
        if flag {
            js::boa_stub!("a number", "6e")
        } else {
            7
        }
    };
    assert_eq!(reached(false), 7);
    assert!(std::panic::catch_unwind(|| reached(true)).is_err());
}
