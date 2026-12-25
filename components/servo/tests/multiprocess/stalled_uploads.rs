// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A request body that stops coming (issue #1423), with several processes: the request ends if
//! nothing more of the body comes for some time, or if its page or its process ends, and a slow
//! body that goes on is not ended.

use std::cell::Cell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use servo::{JSValue, Preferences, WebView, WebViewBuilder};
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::{CONTENT_PROCESS_LIST_VARIABLE, content_processes, kill};

tests![
    test_an_upload_that_stalls_is_ended,
    test_a_slow_upload_that_goes_on_is_not_ended,
    test_an_upload_ends_at_once_when_its_tab_is_closed,
    test_an_upload_ends_at_once_when_its_frame_is_removed,
    test_an_upload_ends_at_once_when_its_process_ends,
];

/// Well under the limit of a stalled body that a browser has when nothing is set, so that what
/// ends within it was not ended by that limit.
const WAIT: Duration = Duration::from_secs(20);
/// With the line end before it: a head that ends in a port such as 65270 is not a last chunk.
const LAST_CHUNK: &[u8] = b"\r\n0\r\n\r\n";

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

/// Serves an empty page, and writes down what the upload brings until its connection ends.
fn server() -> (Url, Arc<Mutex<Vec<u8>>>, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let upload = Arc::new(Mutex::new(Vec::new()));
    let written = upload.clone();
    let (end, ended) = channel();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let written = written.clone();
            let end = end.clone();
            thread::spawn(move || {
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let length = stream.read(&mut buffer).unwrap_or(0);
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

/// A page whose upload has sent its first part and says no more.
struct Upload {
    servo_test: ServoTest,
    webview: WebView,
    got: Arc<Mutex<Vec<u8>>>,
    ended: Receiver<()>,
}

impl Upload {
    /// With `in_a_frame`, the upload is made by a frame of the page. `limit` is the time limit of
    /// a stalled body in seconds, if it is not the browser's own.
    fn start(limit: Option<u64>, in_a_frame: bool) -> Upload {
        let servo_test = ServoTest::new_with_builder(|builder| {
            let mut opts = opts::Opts::default();
            opts.multiprocess = true;
            opts.hard_fail = false;
            let mut preferences = Preferences::default();
            // As `ServoTest` sets it: everything here is on this machine.
            preferences.network_proxy_mode = "none".into();
            if let Some(limit) = limit {
                preferences.network_request_body_timeout = limit;
            }
            builder.opts(opts).preferences(preferences)
        });
        let (url, got, ended) = server();
        let delegate = Rc::new(WebViewDelegateImpl::default());
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .delegate(delegate.clone())
            .url(url)
            .build();
        servo_test.spin(move || !delegate.url_changed.get());

        let upload = Upload {
            servo_test,
            webview,
            got,
            ended,
        };
        let script = r#"
            window.outcome = "waiting";
            const start = global => {
                const body = new global.ReadableStream({
                    start(stream) {
                        window.stream = stream;
                        stream.enqueue(new global.TextEncoder().encode("the first part"));
                    },
                });
                global.fetch(location.origin + "/upload", { method: "POST", body, duplex: "half" })
                    .then(() => { window.outcome = "answered"; },
                          error => { window.outcome = error.name; });
            };
            if (IN_A_FRAME) {
                window.frame = document.createElement("iframe");
                document.body.append(frame);
                start(frame.contentWindow);
            } else {
                start(window);
            }
            true
        "#
        .replace("IN_A_FRAME", &in_a_frame.to_string());
        upload.run(&script);
        upload.comes(b"the first part");
        upload
    }

    fn run(&self, script: &str) {
        let done = evaluate_javascript(&self.servo_test, self.webview.clone(), script);
        assert_eq!(done, Ok(JSValue::Boolean(true)));
    }

    /// Waits until the server has these bytes.
    fn comes(&self, part: &[u8]) {
        let start = Instant::now();
        self.servo_test
            .spin(|| !contains(&self.got.lock().unwrap(), part) && start.elapsed() < WAIT);
        assert!(contains(&self.got.lock().unwrap(), part));
    }

    /// Waits until the server's connection has ended. Returns whether it got a whole body.
    fn ends(servo_test: &ServoTest, got: &Mutex<Vec<u8>>, ended: &Receiver<()>) -> bool {
        let start = Instant::now();
        let has_ended = Cell::new(false);
        servo_test.spin(|| {
            has_ended.set(has_ended.get() || ended.try_recv().is_ok());
            !has_ended.get() && start.elapsed() < WAIT
        });
        let got = String::from_utf8_lossy(&got.lock().unwrap()).into_owned();
        assert!(has_ended.get(), "the connection stays open: {got:?}");
        contains(got.as_bytes(), LAST_CHUNK)
    }

    /// What the page is told in the end.
    fn told(&self) -> Result<JSValue, servo::JavaScriptEvaluationError> {
        let start = Instant::now();
        loop {
            let said = evaluate_javascript(&self.servo_test, self.webview.clone(), "outcome");
            if said != Ok(JSValue::String("waiting".into())) || start.elapsed() > WAIT {
                return said;
            }
        }
    }
}

fn test_an_upload_that_stalls_is_ended() {
    let upload = Upload::start(Some(2), false);
    assert!(!Upload::ends(
        &upload.servo_test,
        &upload.got,
        &upload.ended
    ));
    assert_eq!(upload.told(), Ok(JSValue::String("TypeError".into())));
}

fn test_a_slow_upload_that_goes_on_is_not_ended() {
    let upload = Upload::start(Some(2), false);
    // Ten parts, half a second apart: over twice the limit in all.
    upload.run(
        r#"
            let parts = 0;
            const more = setInterval(() => {
                stream.enqueue(new TextEncoder().encode("another part"));
                if (++parts === 10) {
                    clearInterval(more);
                    stream.close();
                }
            }, 500);
            true
        "#,
    );
    assert!(Upload::ends(&upload.servo_test, &upload.got, &upload.ended));
    assert_eq!(upload.told(), Ok(JSValue::String("answered".into())));
}

fn test_an_upload_ends_at_once_when_its_tab_is_closed() {
    let Upload {
        servo_test,
        webview,
        got,
        ended,
    } = Upload::start(None, false);
    drop(webview);
    assert!(!Upload::ends(&servo_test, &got, &ended));
}

fn test_an_upload_ends_at_once_when_its_frame_is_removed() {
    let upload = Upload::start(None, true);
    upload.run("frame.remove(); true");
    assert!(!Upload::ends(
        &upload.servo_test,
        &upload.got,
        &upload.ended
    ));
}

fn test_an_upload_ends_at_once_when_its_process_ends() {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of processes"),
    );
    let upload = Upload::start(None, false);
    let processes = content_processes(&list);
    assert!(!processes.is_empty());
    processes.into_iter().for_each(kill);
    assert!(!Upload::ends(
        &upload.servo_test,
        &upload.got,
        &upload.ended
    ));
}
