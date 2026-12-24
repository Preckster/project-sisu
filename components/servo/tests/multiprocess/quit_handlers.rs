// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the handlers of a page are told when the browser quits (issue #1140).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::{WebView, WebViewBuilder, WebViewDelegate};
use servo_config::opts;

use crate::common::ServoTest;
use crate::{spin_for_at_most, wait_for_title};

tests![
    test_the_last_handlers_run_on_quitting_in_one_process,
    test_the_last_handlers_run_on_quitting_in_several_processes,
    test_endless_last_handlers_do_not_hold_the_browser_open_in_one_process,
    test_endless_last_handlers_do_not_hold_the_browser_open_in_several_processes,
    test_a_stuck_last_handler_does_not_hold_the_browser_open_in_one_process,
    test_a_stuck_last_handler_does_not_hold_the_browser_open_in_several_processes,
];

/// A document that says what it is told by a synchronous request, which the server has had when
/// the handler goes on. With `loop` its last two handlers never end, with `open` it first opens
/// a tab that runs on its thread, and with `stuck` its `pagehide` asks a server that never
/// answers.
const GOODBYE: &str = r#"<!DOCTYPE html><title>goodbye</title><body><script>
const say = (what) => {
  for (let i = 0; i < 10000000; i++);
  const request = new XMLHttpRequest();
  request.open('GET', `/said/${what}`, false);
  request.send();
};
const asked = new URLSearchParams(location.search);
for (const what of ['beforeunload', 'pagehide', 'unload']) {
  addEventListener(what, () => {
    say(what);
    if (asked.has('loop') && what !== 'beforeunload') {
      for (;;) {}
    }
  });
}
if (asked.has('stuck')) {
  addEventListener('pagehide', () => {
    const request = new XMLHttpRequest();
    request.open('GET', asked.get('stuck'), false);
    request.send();
  });
}
if (asked.has('open')) {
  window.open('/empty');
}
</script>"#;

/// Takes the tabs that pages open.
struct Opened {
    rendering_context: Rc<dyn servo::RenderingContext>,
    tabs: RefCell<Vec<WebView>>,
}

impl WebViewDelegate for Opened {
    fn request_create_new(&self, parent: WebView, request: servo::CreateNewWebViewRequest) {
        let tab = request
            .builder(self.rendering_context.clone())
            .delegate(parent.delegate())
            .build();
        self.tabs.borrow_mut().push(tab);
    }
}

/// Loads [`GOODBYE`] with `query`, quits, and gives how long that took and what the server was
/// told until then.
fn quit_with_a_page(multiprocess: bool, query: &str) -> (Duration, Vec<String>) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        builder.opts(opts).preferences(preferences)
    });
    let said = Arc::new(Mutex::new(Vec::new()));
    let received = said.clone();
    let (_server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let path = request.uri().path();
            if let Some(what) = path.strip_prefix("/said/") {
                received.lock().unwrap().push(what.to_owned());
            }
            let body = if path == "/empty" {
                "<!DOCTYPE html><title>empty</title>"
            } else {
                GOODBYE
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let mut page = url.url().into_url();
    page.set_query(Some(query));
    let opened = Rc::new(Opened {
        rendering_context: servo_test.rendering_context.clone(),
        tabs: Default::default(),
    });
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(opened.clone())
        .url(page)
        .build();
    assert!(wait_for_title(&servo_test, &webview, "goodbye"));
    if query.contains("open") {
        spin_for_at_most(&servo_test, Duration::from_secs(8), || {
            opened.tabs.borrow().is_empty()
        });
        assert!(wait_for_title(
            &servo_test,
            &opened.tabs.borrow()[0],
            "empty"
        ));
    }

    let start = Instant::now();
    let tabs = opened.tabs.take();
    drop(webview);
    drop(tabs);
    drop(servo_test);
    let took = start.elapsed();
    let said = said.lock().unwrap().clone();
    (took, said)
}

/// Issue #1140: the last handlers of a page run when the browser quits.
fn test_the_last_handlers_run_on_quitting(multiprocess: bool) {
    let (took, said) = quit_with_a_page(multiprocess, "");
    assert_eq!(said, ["beforeunload", "pagehide", "unload"]);
    assert!(took < Duration::from_secs(8), "{took:?}");
}

/// Issue #1140: handlers that never end are ended, one after the other, also where two tabs
/// share a script thread, which closing each of the tabs alone does not end.
fn test_endless_last_handlers_do_not_hold_the_browser_open(multiprocess: bool) {
    let (took, said) = quit_with_a_page(multiprocess, "loop&open");
    assert_eq!(said, ["beforeunload", "pagehide", "unload"]);
    assert!(took < Duration::from_secs(9), "{took:?}");
}

/// Issue #1140: a last handler that waits for a server, which no interrupt ends, is left behind.
fn test_a_stuck_last_handler_does_not_hold_the_browser_open(multiprocess: bool) {
    // Connections are taken by the system, and nothing ever answers.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = silent.local_addr().expect("an address").port();
    let (took, _) = quit_with_a_page(multiprocess, &format!("stuck=http://127.0.0.1:{port}/"));
    assert!(took >= Duration::from_secs(9), "not stuck: {took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
}

fn test_the_last_handlers_run_on_quitting_in_one_process() {
    test_the_last_handlers_run_on_quitting(false);
}

fn test_the_last_handlers_run_on_quitting_in_several_processes() {
    test_the_last_handlers_run_on_quitting(true);
}

fn test_endless_last_handlers_do_not_hold_the_browser_open_in_one_process() {
    test_endless_last_handlers_do_not_hold_the_browser_open(false);
}

fn test_endless_last_handlers_do_not_hold_the_browser_open_in_several_processes() {
    test_endless_last_handlers_do_not_hold_the_browser_open(true);
}

fn test_a_stuck_last_handler_does_not_hold_the_browser_open_in_one_process() {
    test_a_stuck_last_handler_does_not_hold_the_browser_open(false);
}

fn test_a_stuck_last_handler_does_not_hold_the_browser_open_in_several_processes() {
    test_a_stuck_last_handler_does_not_hold_the_browser_open(true);
}
