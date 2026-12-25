// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Taking headers out of a `no-cors` request (issue #1258).

use std::rc::Rc;

use servo::{JSValue, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

tests![test_delete_takes_each_safelisted_header_out_of_a_no_cors_request];

/// Every header that a script can give a `no-cors` request can be taken out again. The script
/// says which names there were before the calls, and which are left after them.
fn test_delete_takes_each_safelisted_header_out_of_a_no_cors_request() {
    let servo_test = ServoTest::new();
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse("data:text/html,<!DOCTYPE html>").expect("a URL"))
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();

    let result = evaluate_javascript(
        &servo_test,
        webview,
        r#"(() => {
            const headers = new Request('https://example.com/', { mode: 'no-cors' }).headers;
            const names = ['Accept', 'Accept-Language', 'Content-Language', 'Content-Type'];
            for (const name of names) {
                headers.set(name, name === 'Content-Type' ? 'text/plain' : 'de');
            }
            const before = [...headers.keys()].join();
            for (const name of names) {
                headers.delete(name);
            }
            return `${before}|${[...headers.keys()].join()}`;
        })()"#,
    );
    assert_eq!(
        result,
        Ok(JSValue::String(
            "accept,accept-language,content-language,content-type|".into()
        ))
    );
}
