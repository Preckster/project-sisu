// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A locked-down content process with many threads (issue #1236).

#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::WebViewBuilder;
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::{CONTENT_PROCESS_LIST_VARIABLE, content_processes, spin_for_at_most, wait_for_title};

tests![test_sandboxed_page_with_many_workers];

/// Issue #1236: the first process counts the threads of a locked-down content process. An honest
/// page with many workers, each of which is a thread, stays.
fn test_sandboxed_page_with_many_workers() {
    const WORKERS: usize = 100;
    static PAGE: &str = r#"<!doctype html><title>starting</title><script>
        let answers = 0;
        window.workers = Array.from({ length: 100 }, () => {
            const worker = new Worker("worker.js");
            worker.onmessage = () => {
                if (++answers == 100) document.title = "all answered";
            };
            return worker;
        });
        </script>"#;
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.sandbox = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    // After Servo: the server takes its async runtime, which only Servo may start.
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let (kind, body) = match request.uri().path() {
                "/worker.js" => ("text/javascript", "postMessage('here')"),
                _ => ("text/html", PAGE),
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static(kind));
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.url().into_url())
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &webview, "all answered"));

    // Two ticks of the watch, and a second.
    spin_for_at_most(&servo_test, Duration::from_secs(11), || true);
    let process = *content_processes(&list)
        .last()
        .expect("The page should have a content process");
    let status = std::fs::read_to_string(format!("/proc/{process}/status"))
        .expect("The content process should be there");
    let threads: usize = status
        .lines()
        .find_map(|line| line.strip_prefix("Threads:"))
        .and_then(|number| number.trim().parse().ok())
        .expect("The number of its threads");
    println!("the content process of {WORKERS} workers has {threads} threads");
    assert!(threads > WORKERS, "each worker is a thread: {threads}");
    assert_eq!(delegate.crashes.get(), 0);
    assert!(wait_for_title(&servo_test, &webview, "all answered"));
    drop(server);
}
