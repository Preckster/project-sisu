// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A blank frame or window that `document.open()` gave the address of the page that made it may
//! change its history (issue #1410).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use preck_broker::trail;
use servo::{CreateNewWebViewRequest, WebView, WebViewBuilder, WebViewDelegate};
use servo_config::opts;

use crate::common::ServoTest;
use crate::{spin_for_at_most, wait_for_title};

tests![
    test_document_open_and_then_history_in_one_process,
    test_document_open_and_then_history_in_several_processes,
    test_document_open_and_then_history_in_a_sandbox_with_its_origin,
];

/// The page opens three documents and writes into each a script that changes the history entry:
/// a frame that was there when the page loaded, a frame that the script has just made (the
/// constellation may not have heard of it yet), and a window that it opens.
const OPENER: &str = r#"<!DOCTYPE html><title>loading</title><iframe id=there></iframe><script>
// A property of the window, not only a variable: the written scripts read `parent.done`.
const done = window.done = [];
function write(target, how) {
    const inner = target.document;
    inner.open();
    inner.write('<p>written<script>' +
        'history.' + how + '(1, "", location.href);' +
        'location.hash = "part";' +
        'history.' + how + '(2, "", "/pushed");' +
        'parent.done.push(location.pathname);' +
        '<\/script>');
    inner.close();
}
addEventListener('load', () => {
    write(document.getElementById('there').contentWindow, 'replaceState');
    const made = document.createElement('iframe');
    document.body.append(made);
    write(made.contentWindow, 'replaceState');
    const popup = window.open();
    popup.done = done;
    write(popup, 'pushState');
    document.title = done.join(' ');
});
</script>"#;

/// The same page in a frame whose sandbox leaves it its origin, and which says the frame's title.
const AROUND: &str = r#"<!DOCTYPE html><title>loading</title>
<iframe sandbox="allow-scripts allow-same-origin allow-popups" src="/page"></iframe><script>
setInterval(() => { document.title = frames[0].document.title; }, 20);
</script>"#;

/// Keeps the windows that the page opens.
#[derive(Default)]
struct Popups {
    context: RefCell<Option<Rc<dyn servo::RenderingContext>>>,
    opened: RefCell<Vec<WebView>>,
}

impl WebViewDelegate for Popups {
    fn request_create_new(&self, _: WebView, request: CreateNewWebViewRequest) {
        let context = self.context.borrow().clone().expect("a rendering context");
        let webview = request.builder(context).build();
        self.opened.borrow_mut().push(webview);
    }
}

fn document_open_and_then_history(multiprocess: bool, path: &str) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            let body = match request.uri().path() {
                "/around" => AROUND,
                _ => OPENER,
            };
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    trail::keep();

    let popups = Rc::new(Popups::default());
    *popups.context.borrow_mut() = Some(servo_test.rendering_context.clone());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.join(path).expect("a URL").into_url())
        .delegate(popups.clone())
        .build();
    // Each written script ran and reached its end, in its own document.
    let written = wait_for_title(&servo_test, &webview, "/pushed /pushed /pushed");
    let title = webview.page_title();
    // The first process took the window's entry: the embedder hears of its address.
    let at_pushed = || {
        popups
            .opened
            .borrow()
            .first()
            .and_then(|popup| popup.url())
            .is_some_and(|url| url.path() == "/pushed")
    };
    spin_for_at_most(&servo_test, Duration::from_secs(10), || !at_pushed());
    let popup_url = popups.opened.borrow().first().and_then(|popup| popup.url());
    let _ = server.close();

    assert!(written, "title: {title:?}");
    assert_eq!(trail::refusals(), Vec::<String>::new());
    assert!(at_pushed(), "the window is at {popup_url:?}");
}

fn test_document_open_and_then_history_in_one_process() {
    document_open_and_then_history(false, "/page");
}

fn test_document_open_and_then_history_in_several_processes() {
    document_open_and_then_history(true, "/page");
}

/// Issue #1489: the first process adds the flags of the page around a new frame. These do not take
/// the frame its origin, so nothing is refused.
fn test_document_open_and_then_history_in_a_sandbox_with_its_origin() {
    document_open_and_then_history(true, "/around");
}
