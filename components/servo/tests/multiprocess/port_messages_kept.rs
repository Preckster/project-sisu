// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The backlog of a port counts against the side that keeps the port on its way (issue #728).

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::{JSValue, WebViewBuilder};
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::spin_for_at_most;

tests![
    test_a_port_that_another_site_keeps_on_its_way,
    test_a_port_that_another_site_keeps_on_its_way_after_its_page_closed,
    test_a_port_that_another_site_takes_and_later_keeps_on_its_way,
];

/// The page gives a port to a frame of another site, which sends it on to a worker that does not
/// take it: in the task in which it got the port, or with `?later` after it has taken it. The page
/// posts more into it than one process may have waiting, then sends 100 messages through a second
/// port to a worker of its own. With `?closed` it removes the frame before it posts: the port stays
/// on its way, and no page of the other site is left.
const PAGE: &str = r#"<!doctype html><title>starting</title><body><script>
    const frame = document.createElement("iframe");
    frame.src = `http://127.0.0.1:${location.port}/frame.html${location.search}`;
    const kept = new MessageChannel();
    frame.onload = () => frame.contentWindow.postMessage(null, "*", [kept.port2]);
    document.body.appendChild(frame);
    const routed = () => new Promise(resolve => setTimeout(resolve, 500));
    onmessage = async () => {
        if (location.search == "?closed") {
            frame.remove();
            await routed();
        }
        for (let i = 0; i < 16 * 1024 + 100; i++) kept.port1.postMessage({ i });
        await routed();
        const worker = new Worker("worker.js?own");
        const channel = new MessageChannel();
        worker.postMessage(null, [channel.port2]);
        for (let i = 0; i < 100; i++) channel.port1.postMessage({ i });
        await routed();
        worker.onmessage = event => document.title = `${event.data}`;
        await fetch("sent");
    };
    </script>"#;

const FRAME: &str = r#"<!doctype html><script>
    onmessage = event => {
        const port = event.ports[0];
        const send_on = () => {
            new Worker("worker.js?never").postMessage(null, [port]);
            parent.postMessage("sent on", "*");
        };
        if (location.search == "?later") setTimeout(send_on, 500);
        else send_on();
    };
    </script>"#;

/// Stands still until the server says so: for `never` it does not, while the test counts.
const WORKER: &str = r#"
    function may_go() {
        const request = new XMLHttpRequest();
        request.open("GET", "ready-" + location.search.slice(1), false);
        request.send();
        return request.responseText == "1";
    }
    while (!may_go()) {}
    onmessage = event => {
        let count = 0;
        let last;
        const report = () => postMessage(count);
        last = setTimeout(report, 5000);
        event.ports[0].onmessage = () => {
            count++;
            clearTimeout(last);
            if (count == 100) report();
            else last = setTimeout(report, 5000);
        };
    };
    "#;

fn test_a_port_that_another_site_keeps_on_its_way() {
    keeps_on_its_way(None);
}

fn test_a_port_that_another_site_keeps_on_its_way_after_its_page_closed() {
    keeps_on_its_way(Some("closed"));
}

fn test_a_port_that_another_site_takes_and_later_keeps_on_its_way() {
    keeps_on_its_way(Some("later"));
}

fn keeps_on_its_way(query: Option<&str>) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        builder.opts(opts).preferences(preferences)
    });
    // After Servo: the server takes its async runtime, which only Servo may start.
    let sent = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let (server, url) = make_server({
        let done = done.clone();
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let flag = |flag: &AtomicBool| u8::from(flag.load(Ordering::SeqCst)).to_string();
            let (kind, body) = match request.uri().path() {
                "/worker.js" => ("text/javascript", WORKER.to_owned()),
                "/frame.html" => ("text/html", FRAME.to_owned()),
                "/ready-own" => ("text/plain", flag(&sent)),
                "/ready-never" => ("text/plain", flag(&done)),
                "/sent" => {
                    sent.store(true, Ordering::SeqCst);
                    ("text/plain", String::new())
                },
                _ => ("text/html", PAGE.to_owned()),
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static(kind));
            *response.body_mut() = make_body(body.into_bytes());
        }
    });
    let mut page = url.url().into_url();
    page.set_host(Some("localhost")).unwrap();
    page.set_query(query);
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page)
        .delegate(delegate.clone())
        .build();

    let start = Instant::now();
    let mut title = String::new();
    while start.elapsed() < Duration::from_secs(60) && title.parse::<usize>().is_err() {
        spin_for_at_most(&servo_test, Duration::from_millis(500), || true);
        if let Ok(JSValue::String(now)) =
            evaluate_javascript(&servo_test, webview.clone(), "document.title")
        {
            title = now;
        }
    }
    done.store(true, Ordering::SeqCst);
    assert_eq!(title, "100");
    assert_eq!(delegate.crashes.get(), 0);
    drop(server);
}
