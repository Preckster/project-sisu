// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A frame of another site that goes to other pages by itself: by a link, a form, a redirect and
//! a `javascript:` URL. The process of the page around it is told that it does, and nothing of
//! where to or with what (issue #1287).

use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use http::header::{CONTENT_LENGTH, CONTENT_TYPE, HeaderValue, LOCATION};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse, StatusCode};
use net::test_util::{Server, make_body, make_server};
use preck_broker::trail;
use servo::WebViewBuilder;
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::spin_for_at_most;

tests![
    test_a_frame_of_another_site_goes_on_in_one_process,
    test_a_frame_of_another_site_goes_on_in_several_processes,
];

/// The document of the frame. `step` says where it is; each one tells the page around it, and goes
/// on to the next. Everything with `hushed` in it is for the frame and the server only.
const FRAME: &str = r#"<!DOCTYPE html>
<a id="link" href="/frame?step=link&hushed-link">link</a>
<form id="post" method="post" action="/307?hushed-form">
<input name="hushed-body" value="1"></form>
<script>
const step = new URLSearchParams(location.search).get('step');
parent.postMessage(step, '*');
const next = {
  start: () => document.getElementById('link').click(),
  link: () => document.getElementById('post').submit(),
  posted: () => { location.href = '/302?hushed-location'; },
  redirected: () => {
    location.href = "javascript:'<script>parent.postMessage(\"hushed-script\", \"*\")<\/script>'";
  },
};
addEventListener('load', () => next[step]());
</script>"#;

/// The page around the frame. Its title is what the frame has told it, one step after the other.
const PAGE: &str = r#"<!DOCTYPE html><title>waiting</title><script>
const said = [];
addEventListener('message', event => {
  said.push(event.data.replace('hushed-', ''));
  document.title = said.join(' ');
});
const frame = document.createElement('iframe');
frame.src = `http://127.0.0.1:${location.port}/frame?step=start`;
addEventListener('DOMContentLoaded', () => document.body.append(frame));
</script>"#;

/// How the server was asked for the pages that a redirect leads to: the query, the method and the
/// length of the body.
type Asked = Arc<Mutex<Vec<(String, String, Option<String>)>>>;

fn server(asked: Asked) -> (Server, Url) {
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let path = request.uri().path().to_owned();
            let query = request.uri().query().unwrap_or_default().to_owned();
            let method = request.method().to_string();
            let length = request
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            if let Some((status, to)) = match path.as_str() {
                "/307" => Some((StatusCode::TEMPORARY_REDIRECT, "/frame?step=posted&hushed-307")),
                "/302" => Some((StatusCode::FOUND, "/frame?step=redirected&hushed-302")),
                _ => None,
            } {
                *response.status_mut() = status;
                response
                    .headers_mut()
                    .insert(LOCATION, HeaderValue::from_static(to));
                return;
            }
            let page = if path == "/page" {
                PAGE
            } else {
                if query.contains("step=posted") || query.contains("step=redirected") {
                    asked.lock().unwrap().push((query, method, length));
                }
                FRAME
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(page.as_bytes().to_vec());
        },
    );
    (server, url.url().into_url())
}

fn a_frame_of_another_site_goes_on(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let asked = Asked::default();
    let (server, mut url) = server(asked.clone());
    url.set_host(Some("localhost")).expect("a host");
    trail::keep();

    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.join("/page").expect("a URL"))
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    let wanted = "start link posted redirected script";
    spin_for_at_most(&servo_test, Duration::from_secs(30), || {
        webview.page_title().as_deref() != Some(wanted)
    });
    let title = webview.page_title();
    let _ = server.close();

    assert_eq!(title.as_deref(), Some(wanted));
    let asked = asked.lock().unwrap().clone();
    let asked: Vec<_> = asked
        .iter()
        .map(|(query, method, length)| (query.as_str(), method.as_str(), length.as_deref()))
        .collect();
    assert_eq!(
        asked,
        [
            // The form's body, `hushed-body=1`, is sent on to where the 307 leads.
            ("step=posted&hushed-307", "POST", Some("13")),
            ("step=redirected&hushed-302", "GET", None),
        ]
    );
    assert_eq!(trail::refusals(), Vec::<String>::new());

    if !multiprocess {
        return;
    }
    let loads = trail::loads();
    // The link, the form, the `location` and the `javascript:` URL: each asked the parent.
    let to_parent: Vec<_> = loads
        .iter()
        .filter(|sent| sent.message == "NavigateIframe")
        .collect();
    assert_eq!(to_parent.len(), 4, "{loads:#?}");
    let parent = &to_parent[0].process;
    for sent in &to_parent {
        assert_eq!(&sent.process, parent);
        for empty in ["data: None", "js_eval_result: None", "headers: {}"] {
            assert!(sent.load.contains(empty), "{empty} is not in {sent:?}");
        }
    }
    for sent in loads.iter().filter(|sent| sent.process == *parent) {
        assert!(!sent.load.contains("hushed"), "{sent:?}");
    }
    // The loads do say these things to the frame's own process, so the search above can find them.
    assert!(
        loads
            .iter()
            .any(|sent| sent.process != *parent && sent.load.contains("hushed-link")),
        "{loads:#?}"
    );
}

fn test_a_frame_of_another_site_goes_on_in_one_process() {
    a_frame_of_another_site_goes_on(false);
}

fn test_a_frame_of_another_site_goes_on_in_several_processes() {
    a_frame_of_another_site_goes_on(true);
}
