// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The headers that a `no-cors` request carries (issue #1246).

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use preck_broker::trail;
use servo::WebViewBuilder;
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::wait_for_title;

tests![
    test_a_no_cors_body_keeps_only_a_safelisted_type_in_one_process,
    test_a_no_cors_body_keeps_only_a_safelisted_type_in_several_processes,
];

/// The page of [`a_no_cors_body_keeps_only_a_safelisted_type`]. Each request says in its path
/// how it was made and with what type of body.
const NO_CORS_BODIES: &str = r#"<!DOCTYPE html><title>sending</title><script>
const send = (how, name, type) => {
    const url = `/${how}-${name}`;
    const init = { method: 'POST', mode: 'no-cors', body: new Blob(['{}'], { type }) };
    return how === 'fetch' ? fetch(url, init) : fetch(new Request(url, init));
};
Promise.all(['fetch', 'request'].flatMap(how => [
    send(how, 'json', 'application/json'),
    send(how, 'text', 'text/plain'),
])).then(() => document.title = 'sent', error => document.title = `error: ${error}`);
</script>"#;

/// Issue #1246: a `no-cors` request carries the type of its body only if the type is
/// safelisted, both from `fetch()` and as a `Request` object. It arrives either way.
fn a_no_cors_body_keeps_only_a_safelisted_type(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let received = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let seen = received.clone();
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let path = request.uri().path().to_owned();
            if path == "/page" {
                response
                    .headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
                *response.body_mut() = make_body(NO_CORS_BODIES.as_bytes().to_vec());
            } else if request.method() == http::Method::POST {
                let content_type = request
                    .headers()
                    .get(CONTENT_TYPE)
                    .map(|value| value.to_str().unwrap_or("not text").to_owned());
                seen.lock().unwrap().push((path, content_type));
            }
        },
    );
    trail::keep();

    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.join("/page").expect("a URL").into_url())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    let sent = wait_for_title(&servo_test, &webview, "sent");
    let title = webview.page_title();
    let _ = server.close();

    let mut received = received.lock().unwrap().clone();
    received.sort();
    let expected = [
        ("/fetch-json", None),
        ("/fetch-text", Some("text/plain")),
        ("/request-json", None),
        ("/request-text", Some("text/plain")),
    ]
    .map(|(path, kind)| (path.to_owned(), kind.map(str::to_owned)));
    assert_eq!(received, expected, "title: {title:?}");
    assert!(sent, "title: {title:?}");
    assert_eq!(trail::refusals(), Vec::<String>::new());
}

fn test_a_no_cors_body_keeps_only_a_safelisted_type_in_one_process() {
    a_no_cors_body_keeps_only_a_safelisted_type(false);
}

fn test_a_no_cors_body_keeps_only_a_safelisted_type_in_several_processes() {
    a_no_cors_body_keeps_only_a_safelisted_type(true);
}
