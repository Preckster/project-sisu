// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Messages for a port that has not arrived yet (check 56, #728).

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

tests![test_messages_for_a_port_on_its_way];

/// The page sends a port to a worker that does not take it before the page has sent everything
/// into it: first 300 pictures of 256 by 256 pixels (75 MiB), then, to a second worker, 100 more
/// small messages than one process may have waiting.
const PAGE: &str = r#"<!doctype html><title>starting</title><script>
    async function send(name, number, make) {
        const worker = new Worker("worker.js");
        const channel = new MessageChannel();
        worker.postMessage(null, [channel.port2]);
        for (let i = 0; i < number; i++) {
            const [value, transfer] = await make(i);
            channel.port1.postMessage(value, transfer);
        }
        // The messages are routed by tasks: the last of them has run when this one has.
        await new Promise(resolve => setTimeout(resolve, 500));
        const counted = new Promise(resolve => worker.onmessage = event => resolve(event.data));
        await fetch("sent-" + name);
        return counted;
    }
    async function picture(i) {
        const pixels = new ImageData(256, 256);
        pixels.data.set([i % 256, Math.floor(i / 256), 0, 255]);
        const bitmap = await createImageBitmap(pixels);
        return [{ i, bitmap }, [bitmap]];
    }
    (async () => {
        const pictures = await send("pictures", 300, picture);
        const small = await send("small", 16 * 1024 + 100, async i => [{ i }, []]);
        document.title = `${pictures} ${small}`;
    })();
    </script>"#;

/// Stands still until the server has heard that the page has sent, so that its port has not
/// arrived until then. Then counts what arrives, in order, until nothing more does.
const WORKER: &str = r#"
    function ask(name) {
        const request = new XMLHttpRequest();
        request.open("GET", "ready", false);
        request.send();
        return request.responseText;
    }
    const before = Number(ask());
    while (Number(ask()) == before) {}
    onmessage = event => {
        let count = 0;
        let inOrder = true;
        let last;
        event.ports[0].onmessage = message => {
            inOrder &&= message.data.i == count;
            count++;
            clearTimeout(last);
            last = setTimeout(() => postMessage(inOrder ? count : -count), 2000);
        };
    };
    "#;

fn test_messages_for_a_port_on_its_way() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    // After Servo: the server takes its async runtime, which only Servo may start.
    let pictures_sent = Arc::new(AtomicBool::new(false));
    let small_sent = Arc::new(AtomicBool::new(false));
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let sent = |flag: &AtomicBool| u8::from(flag.load(Ordering::SeqCst));
            let (kind, body) = match request.uri().path() {
                "/worker.js" => ("text/javascript", WORKER.to_owned()),
                "/ready" => (
                    "text/plain",
                    (sent(&pictures_sent) + sent(&small_sent)).to_string(),
                ),
                "/sent-pictures" => {
                    pictures_sent.store(true, Ordering::SeqCst);
                    ("text/plain", String::new())
                },
                "/sent-small" => {
                    small_sent.store(true, Ordering::SeqCst);
                    ("text/plain", String::new())
                },
                _ => ("text/html", PAGE.to_owned()),
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static(kind));
            *response.body_mut() = make_body(body.into_bytes());
        },
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.url().into_url())
        .delegate(delegate.clone())
        .build();

    let start = Instant::now();
    let mut title = String::new();
    while start.elapsed() < Duration::from_secs(50) && !title.contains(' ') {
        spin_for_at_most(&servo_test, Duration::from_millis(500), || true);
        if let Ok(JSValue::String(now)) =
            evaluate_javascript(&servo_test, webview.clone(), "document.title")
        {
            title = now;
        }
    }
    // All the pictures, and of the small messages as many as may wait.
    assert_eq!(title, "300 16384");
    assert_eq!(delegate.crashes.get(), 0);
    drop(server);
}
