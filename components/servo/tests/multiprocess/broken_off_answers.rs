// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a page sees of an answer that breaks off (issue #1359).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::thread;

use servo::WebViewBuilder;
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::wait_for_title;

tests![
    test_an_answer_that_breaks_off_is_an_error_in_one_process,
    test_an_answer_that_breaks_off_is_an_error_in_several_processes,
];

/// Loads each kind of thing from an address that breaks off, and writes down in its title what
/// it was told.
const PAGE: &str = r#"<!DOCTYPE html><title>loading</title><body><p id=styled>x</p><script>
const load = (element, attributes) => new Promise(done => {
    const made = Object.assign(document.createElement(element), attributes);
    made.onload = () => done([made, 'load']);
    made.onerror = () => done([made, 'error']);
    document.body.append(made);
});
(async () => {
    const out = [];
    let [, event] = await load('script', { src: '/script' });
    out.push(`script ${event} ${!!window.ran}`);
    [, event] = await load('link', { rel: 'stylesheet', href: '/style' });
    out.push(`style ${event} ${getComputedStyle(styled).color === 'rgb(1, 2, 3)'}`);
    [, event] = await load('img', { src: '/picture' });
    out.push(`picture ${event}`);
    const [frame, loaded] = await load('iframe', { src: '/part' });
    out.push(`page ${loaded} ${frame.contentDocument.body.textContent.trim()}`);
    try {
        const answer = await fetch('/text');
        await answer.text().then(() => out.push('fetch whole'), e => out.push(`fetch ${e.name}`));
    } catch (e) {
        out.push(`fetch refused ${e.name}`);
    }
    await new Promise(done => {
        const request = new XMLHttpRequest();
        request.open('GET', '/text');
        request.onload = () => done(out.push('xhr load'));
        request.onerror = () => done(out.push('xhr error'));
        request.send();
    });
    await new Promise(done => {
        const events = new EventSource('/events');
        let messages = 0;
        events.onmessage = () => {
            if (++messages === 2) {
                events.close();
                done(out.push('events again'));
            }
        };
    });
    document.title = out.join(', ');
})();
</script>"#;

const TOLD: &str = "script error false, style error false, picture error, \
                    page load first part, fetch TypeError, xhr error, events again";

/// Every answer but the page itself announces more than it sends.
fn serve() -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let mut head = Vec::new();
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") {
                    if stream.read_exact(&mut byte).is_err() {
                        return;
                    }
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head);
                let (kind, body, missing) = match head.split(' ').nth(1) {
                    Some("/page") => ("text/html", PAGE, 0),
                    Some("/script") => ("text/javascript", "window.ran = true;\n", 100),
                    Some("/style") => ("text/css", "#styled { color: rgb(1, 2, 3) }\n", 100),
                    // A whole picture, so that only the connection is at fault.
                    Some("/picture") => (
                        "image/svg+xml",
                        "<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'/>",
                        100,
                    ),
                    Some("/part") => ("text/html", "<body>first part", 100),
                    Some("/events") => ("text/event-stream", "retry: 10\ndata: one\n\n", 100),
                    _ => ("text/plain", "some", 100),
                };
                let length = body.len() + missing;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\
                     Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}"
                );
            });
        }
    });
    Url::parse(&format!("http://{address}/page")).expect("a URL")
}

fn an_answer_that_breaks_off_is_an_error(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(serve())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    let told = wait_for_title(&servo_test, &webview, TOLD);
    assert!(told, "title: {:?}", webview.page_title());
}

fn test_an_answer_that_breaks_off_is_an_error_in_one_process() {
    an_answer_that_breaks_off_is_an_error(false);
}

fn test_an_answer_that_breaks_off_is_an_error_in_several_processes() {
    an_answer_that_breaks_off_is_an_error(true);
}
