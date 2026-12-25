// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A blob that a slice still uses is kept, and let go afterwards (issue #1392). The page is that
//! of the Boa build's check, `tests/boa/window-proxy/blobs.html`, so both engines run the same.

use std::rc::Rc;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use preck_broker::trail;
use servo::{Preferences, WebViewBuilder};
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::wait_for_title;

tests![
    test_blobs_with_slices_are_kept_in_one_process,
    test_blobs_with_slices_are_kept_in_several_processes,
];

const PAGE: &str = include_str!("../../../../tests/boa/window-proxy/blobs.html");

fn blobs_with_slices_are_kept(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let preferences = Preferences {
            dom_servo_helpers_enabled: true,
            dom_testing_html_input_element_select_files_enabled: true,
            dom_testutils_enabled: true,
            ..Preferences::default()
        };
        builder.opts(opts).preferences(preferences)
    });
    let directory = tempfile::tempdir().expect("a directory");
    let file = directory.path().join("digits");
    std::fs::write(&file, "0123456789").expect("a file");
    let (server, url) = make_server(
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(PAGE.as_bytes().to_vec());
        },
    );
    trail::keep();

    let mut url = url.join("/page").expect("a URL").into_url();
    url.set_query(Some(file.to_str().expect("a path")));
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    // The page collects garbage many times over: longer than one wait.
    let read = (0..3).any(|_| wait_for_title(&servo_test, &webview, "read"));
    let title = webview.page_title();
    let _ = server.close();

    assert!(read, "title: {title:?}");
    assert_eq!(trail::refusals(), Vec::<String>::new());
}

fn test_blobs_with_slices_are_kept_in_one_process() {
    blobs_with_slices_are_kept(false);
}

fn test_blobs_with_slices_are_kept_in_several_processes() {
    blobs_with_slices_are_kept(true);
}
