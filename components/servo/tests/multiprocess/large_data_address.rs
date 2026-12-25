// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An answer of more than 32 MiB reaches its page (issue #1617): a `data:` address that the page
//! fetches. The first process sends it back in two messages of more than 32 MiB each.

use std::rc::Rc;
use std::time::{Duration, Instant};

use servo::{JSValue, Preferences, WebViewBuilder};
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

tests![test_a_large_data_address_reaches_its_page];

const PAGE: &str = "data:text/html,<title>loading</title><script>\
    fetch('data:text/plain,' + 'x'.repeat(33 * 1024 * 1024))\
        .then(response => response.text())\
        .then(text => document.title = 'got ' + text.length, error => document.title = error);\
    </script>";

fn test_a_large_data_address_reaches_its_page() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts).preferences(Preferences::default())
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate)
        .url(Url::parse(PAGE).expect("A valid address"))
        .build();
    // A debug build takes a while over an address of this length, on Windows more than a minute.
    let wanted = Ok(JSValue::String("got 34603008".into()));
    let start = Instant::now();
    loop {
        let title = evaluate_javascript(&servo_test, webview.clone(), "document.title");
        if title == wanted {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(210),
            "the answer did not reach the page: {title:?}"
        );
        let step = Instant::now();
        servo_test.spin(move || step.elapsed() < Duration::from_millis(200));
    }
}
