// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Back before a page with an `unload` listener has said that it is to be discarded (issue
//! #1619): it is loaded again.

use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use servo::{LoadStatus, WebViewBuilder};
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::spin_for_at_most;

tests![test_back_before_the_left_page_is_discarded_in_several_processes];

/// The `unload` listener of the first page takes a while. The next page is of another site and
/// so of another content process: it is there, and the person goes back, before the first page
/// has said that it is to be discarded.
fn test_back_before_the_left_page_is_discarded_in_several_processes() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("A listener");
    let port = listener
        .local_addr()
        .expect("The listener's address")
        .port();
    let first_requests = Arc::new(AtomicUsize::new(0));
    let noted = first_requests.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let length = stream.read(&mut request).unwrap_or(0);
            let body = if request[..length].starts_with(b"GET /first ") {
                noted.fetch_add(1, Ordering::SeqCst);
                "<!DOCTYPE html><title>first</title><script>onunload = () => {\
                 const end = Date.now() + 2000; while (Date.now() < end) {} }</script>"
            } else {
                "<!DOCTYPE html><title>next</title>"
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
                 Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let at =
        |host: &str, path: &str| Url::parse(&format!("http://{host}:{port}{path}")).expect("A URL");

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    });
    let tab = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(at("localhost", "/first"))
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    let waits_for = |title: &str, requests: usize| {
        !spin_for_at_most(&servo_test, Duration::from_secs(10), || {
            tab.page_title().as_deref() != Some(title) ||
                tab.load_status() != LoadStatus::Complete ||
                first_requests.load(Ordering::SeqCst) != requests
        })
    };
    assert!(waits_for("first", 1));
    tab.load(at("127.0.0.1", "/next"));
    assert!(waits_for("next", 1));
    tab.go_back(1);
    assert!(
        waits_for("first", 2),
        "{:?} {:?} {} requests",
        tab.page_title(),
        tab.load_status(),
        first_requests.load(Ordering::SeqCst)
    );
}
