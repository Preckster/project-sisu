// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A port that is sent on several times at once between a page, a frame and a worker arrives, and
//! its messages in order, whatever order the answers about its transfers come in (#1760).

use std::rc::Rc;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::WebViewBuilder;
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::wait_for_title;

tests![
    test_a_port_passed_to_and_fro_arrives_in_one_process,
    test_a_port_passed_to_and_fro_arrives_in_several_processes,
];

/// What the page, the frame and the worker share. A message with a port names those that are to
/// hold it, one after the other: `route[at]` is next. The holder sends it on in the task that it
/// got it in, in the next one, or a little later. The last one reads it.
const STEP: &str = r#"
    function step(port, hop) {
        if (hop.at == hop.route.length) return read(port);
        const wait = (hop.at + hop.round) % 3;
        if (!wait) return hand(port, hop);
        setTimeout(() => hand(port, hop), wait == 1 ? 0 : 20);
    }
    function arrived(event) {
        const hop = event.data;
        if (hop.route[hop.at] != me) return hand(event.ports[0], hop);
        step(event.ports[0], { route: hop.route, at: hop.at + 1, round: hop.round });
    }
    function read(port) {
        const got = [];
        port.onmessage = message => {
            if (message.data == "end") return report(got.join());
            got.push(message.data);
            if (got.length == 10) report("half");
        };
    }
    "#;

/// The page keeps one end of each channel, posts five messages before it sends the other end off
/// and five right after, and five more once the last holder has had those. The frame is of another
/// site.
const PAGE: &str = r#"<!doctype html><title>starting</title>
    <iframe></iframe>
    <script src="step.js"></script>
    <script>
    const me = "page";
    const rounds = 30;
    const expected = [...Array(15).keys()].join();
    const routes = [
        ["page", "page", "page", "frame"],
        ["frame", "frame", "page", "worker"],
        ["worker", "worker", "page", "page"],
        ["page", "frame", "worker", "page", "worker", "frame", "page", "page", "worker"],
    ];
    const frame = document.querySelector("iframe");
    const worker = new Worker("worker.js");
    let round = 0;
    let wrong = 0;
    let first;
    let kept;
    let next = 0;
    function post(count) {
        while (count--) kept.postMessage(next++);
    }
    function report(text) {
        if (text == "half") {
            post(5);
            return kept.postMessage("end");
        }
        if (text != expected && !wrong++) first = "round " + round + ": " + text;
        if (++round == rounds) document.title = "done " + wrong + (wrong ? " " + first : "");
        else start();
    }
    function hand(port, hop) {
        const to = hop.route[hop.at];
        if (to == "page") postMessage(hop, "*", [port]);
        else if (to == "frame") frame.contentWindow.postMessage(hop, "*", [port]);
        else worker.postMessage(hop, [port]);
    }
    function start() {
        const channel = new MessageChannel();
        kept = channel.port1;
        next = 0;
        post(5);
        hand(channel.port2, { route: routes[round % routes.length], at: 0, round });
        post(5);
    }
    function hears(event) {
        if (event.ports.length) arrived(event);
        else report(event.data);
    }
    onmessage = hears;
    worker.onmessage = hears;
    frame.onload = start;
    frame.src = location.origin.replace("localhost", "127.0.0.1") + "/frame.html";
    </script>"#;

const FRAME: &str = r#"<!doctype html><script src="step.js"></script><script>
    const me = "frame";
    function report(text) {
        parent.postMessage(text, "*");
    }
    function hand(port, hop) {
        (hop.route[hop.at] == me ? window : parent).postMessage(hop, "*", [port]);
    }
    onmessage = arrived;
    </script>"#;

const WORKER: &str = r#"
    importScripts("step.js");
    const me = "worker";
    const own = new MessageChannel();
    own.port2.onmessage = arrived;
    function report(text) {
        postMessage(text);
    }
    function hand(port, hop) {
        if (hop.route[hop.at] == me) own.port1.postMessage(hop, [port]);
        else postMessage(hop, [port]);
    }
    onmessage = arrived;
    "#;

fn pass_a_port_to_and_fro(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(move |builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    let (server, url) = make_server(
        |request: HyperRequest<Incoming>,
         response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let (kind, body) = match request.uri().path() {
                "/step.js" => ("text/javascript", STEP),
                "/worker.js" => ("text/javascript", WORKER),
                "/frame.html" => ("text/html", FRAME),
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

    assert!(
        wait_for_title(&servo_test, &webview, "done 0"),
        "got {:?}",
        webview.page_title()
    );
    assert_eq!(delegate.crashes.get(), 0);
    drop(server);
}

fn test_a_port_passed_to_and_fro_arrives_in_one_process() {
    pass_a_port_to_and_fro(false);
}

fn test_a_port_passed_to_and_fro_arrives_in_several_processes() {
    pass_a_port_to_and_fro(true);
}
