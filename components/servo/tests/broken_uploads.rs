/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Issue #920, from a page: an upload that is aborted, whose stream fails or whose tab is closed
//! ends without the last chunk, so that the server can tell that it did not get all of it.

mod common;

use std::cell::Cell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use servo::{JSValue, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

const WAIT: Duration = Duration::from_secs(20);
/// With the line end before it: a head that ends in a port such as 65270 is not a last chunk.
const LAST_CHUNK: &[u8] = b"\r\n0\r\n\r\n";

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

/// Serves the page, and writes down what the upload brings until its connection ends.
fn server() -> (Url, Arc<Mutex<Vec<u8>>>, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let upload = Arc::new(Mutex::new(Vec::new()));
    let written = upload.clone();
    let (end, ended) = channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let written = written.clone();
            let end = end.clone();
            thread::spawn(move || {
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let length = match stream.read(&mut buffer) {
                        Ok(length) => length,
                        Err(_) => 0,
                    };
                    request.extend_from_slice(&buffer[..length]);
                    if request.starts_with(b"POST ") {
                        *written.lock().unwrap() = request.clone();
                        if length == 0 || request.ends_with(LAST_CHUNK) {
                            let _ = stream.write_all(
                                b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                            let _ = end.send(());
                            return;
                        }
                    } else if length == 0 {
                        return;
                    } else if contains(&request, b"\r\n\r\n") {
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 15\r\n\
                              Connection: close\r\n\r\n<!DOCTYPE html>",
                        );
                        return;
                    }
                }
            });
        }
    });
    let url = Url::parse(&format!("http://127.0.0.1:{port}/")).expect("an address");
    (url, upload, ended)
}

#[derive(Clone, Copy, PartialEq)]
enum Then {
    Close,
    Abort,
    Fail,
    CloseTab,
}

fn upload_then(then: Then) {
    let servo_test = ServoTest::new();
    let (url, upload, ended) = server();
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url)
        .build();
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());

    let script = r#"
        window.controller = new AbortController();
        window.outcome = "waiting";
        const body = new ReadableStream({
            start(stream) {
                window.stream = stream;
                stream.enqueue(new TextEncoder().encode("the first part"));
            },
        });
        fetch("/upload", { method: "POST", body, duplex: "half", signal: controller.signal })
            .then(() => { window.outcome = "answered"; }, error => { window.outcome = error.name; });
        true
    "#;
    let started = evaluate_javascript(&servo_test, webview.clone(), script);
    assert_eq!(started, Ok(JSValue::Boolean(true)));

    let start = Instant::now();
    servo_test
        .spin(|| !contains(&upload.lock().unwrap(), b"the first part") && start.elapsed() < WAIT);
    assert!(contains(&upload.lock().unwrap(), b"the first part"));

    // The page goes on, or breaks the upload off.
    // What the page does, and what it is told; a closed tab is told nothing.
    let action = match then {
        Then::Close => Some(("stream.close(); true", "answered")),
        Then::Abort => Some(("controller.abort(); true", "AbortError")),
        Then::Fail => Some(("stream.error(new Error('no more')); true", "TypeError")),
        Then::CloseTab => None,
    };
    let page = match action {
        Some((script, outcome)) => {
            let done = evaluate_javascript(&servo_test, webview.clone(), script);
            assert_eq!(done, Ok(JSValue::Boolean(true)));
            Some((webview, outcome))
        },
        None => {
            drop(webview);
            None
        },
    };

    let start = Instant::now();
    let has_ended = Cell::new(false);
    servo_test.spin(|| {
        has_ended.set(has_ended.get() || ended.try_recv().is_ok());
        !has_ended.get() && start.elapsed() < WAIT
    });
    let got = String::from_utf8_lossy(&upload.lock().unwrap()).into_owned();
    assert!(has_ended.get(), "the connection stays open: {got:?}");
    assert_eq!(
        contains(got.as_bytes(), LAST_CHUNK),
        then == Then::Close,
        "the server got {got:?}"
    );

    if let Some((webview, outcome)) = page {
        let start = Instant::now();
        loop {
            let said = evaluate_javascript(&servo_test, webview.clone(), "window.outcome");
            if said != Ok(JSValue::String("waiting".into())) || start.elapsed() > WAIT {
                assert_eq!(said, Ok(JSValue::String(outcome.into())));
                break;
            }
        }
    }
}

#[test]
fn test_upload_that_is_closed_is_whole() {
    upload_then(Then::Close);
}

#[test]
fn test_upload_that_is_aborted_is_not_whole() {
    upload_then(Then::Abort);
}

#[test]
fn test_upload_whose_stream_fails_is_not_whole() {
    upload_then(Then::Fail);
}

#[test]
fn test_upload_whose_tab_is_closed_is_not_whole() {
    upload_then(Then::CloseTab);
}
