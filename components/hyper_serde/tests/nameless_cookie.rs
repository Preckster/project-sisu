// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cookie with no name, as the Cookie Store interface can set one, must survive being sent as
//! text between processes. `Cookie::parse` refuses an empty name, so before the fix it did not:
//! the receiver could not read the message and the page's promise was never settled.

use cookie::Cookie;
use servo_hyper_serde::Serde;

fn round_trip(cookie: Cookie<'static>) -> Cookie<'static> {
    let text = serde_json::to_string(&Serde(cookie)).expect("serialising a cookie");
    let back: Serde<Cookie<'static>> =
        serde_json::from_str(&text).expect("a cookie that was serialised can be read again");
    back.into_inner()
}

#[test]
fn a_nameless_cookie_survives_a_round_trip() {
    let mut cookie = Cookie::build(("", "value")).path("/").build();
    cookie.set_secure(true);
    let back = round_trip(cookie.clone());
    assert_eq!(back.name(), "");
    assert_eq!(back.value(), "value");
    assert_eq!(back.path(), Some("/"));
    assert_eq!(back.secure(), Some(true));
    assert_eq!(back, cookie);
}

#[test]
fn a_nameless_cookie_with_the_longest_value_survives_a_round_trip() {
    let value = "1".repeat(4096);
    let back = round_trip(Cookie::build(("", value.clone())).path("/").build());
    assert_eq!(back.name(), "");
    assert_eq!(back.value(), value);
}

#[test]
fn a_named_cookie_is_unchanged() {
    let back = round_trip(Cookie::build(("name", "value")).path("/").build());
    assert_eq!(back.name(), "name");
    assert_eq!(back.value(), "value");
}

#[test]
fn text_that_is_not_a_cookie_is_still_refused() {
    for text in ["\"\"", "\"value\"", "\"; Path=/\""] {
        assert!(
            serde_json::from_str::<Serde<Cookie<'static>>>(text).is_err(),
            "{text} was accepted"
        );
    }
}
