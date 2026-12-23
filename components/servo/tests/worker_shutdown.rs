// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The network goes while a worker waits for a script: the worker must take that as a failed load
//! and end. A worker's thread that panics there keeps its script runtime, and the engine then waits
//! for that runtime for ever when it shuts down.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use servo::{LoadStatus, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

/// The script that the server never answers.
const NEVER: &str = "/never.js";

/// A server of its own thread: the servers of `net::test_util` run on the engine's async runtime,
/// and end with the engine.
fn serve(files: &'static [(&str, &str)], asked_for_never: Sender<()>) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let asked_for_never = asked_for_never.clone();
            thread::spawn(move || answer(stream.unwrap(), files, asked_for_never));
        }
    });
    Url::parse(&format!("http://localhost:{port}/")).unwrap()
}

fn answer(mut stream: TcpStream, files: &[(&str, &str)], asked_for_never: Sender<()>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request = String::new();
    if reader.read_line(&mut request).is_err() {
        return;
    }
    let mut header = String::new();
    while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
        header.clear();
    }
    let path = request.split(' ').nth(1).unwrap_or_default();
    if path == NEVER {
        let _ = asked_for_never.send(());
        // Keep the connection open until the test's process ends.
        loop {
            thread::park();
        }
    }
    let (content_type, body) = match files.iter().find(|(name, _)| *name == path) {
        Some((_, body)) => ("text/javascript", *body),
        None => ("text/html", "<!DOCTYPE html><title>page</title>"),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Run `start` in a page, wait until a worker asks for [`NEVER`], then shut the engine down.
fn shut_down_while_a_worker_loads(files: &'static [(&str, &str)], start: &str) {
    let panicked = Arc::new(AtomicBool::new(false));
    let record = panicked.clone();
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record.store(true, Ordering::SeqCst);
        report(info);
    }));

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.dom_serviceworker_enabled = true;
        // Without it there is no storage key, and `register` rejects before a worker starts.
        preferences.dom_indexeddb_enabled = true;
        builder.preferences(preferences)
    });
    let (asked, asked_for_never) = channel();
    let url = serve(files, asked);
    let delegate = std::rc::Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate)
        .url(url)
        .build();
    // Run the script in the loaded page, not in the blank one that is there before it.
    servo_test.spin(|| webview.load_status() != LoadStatus::Complete);
    evaluate_javascript(&servo_test, webview.clone(), start).expect("the worker starts");

    let begun = Instant::now();
    while asked_for_never.try_recv().is_err() {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "no worker asked for the script"
        );
        servo_test.servo().spin_event_loop();
        thread::sleep(Duration::from_millis(1));
    }

    // A shutdown that hangs cannot fail an assertion, so end the process.
    let done = Arc::new(AtomicBool::new(false));
    let watched = done.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(12));
        if !watched.load(Ordering::SeqCst) {
            eprintln!("the engine did not shut down");
            std::process::abort();
        }
    });
    drop(webview);
    drop(servo_test);
    done.store(true, Ordering::SeqCst);

    assert!(!panicked.load(Ordering::SeqCst), "a thread panicked");
}

const REGISTER: &str = "navigator.serviceWorker.register('/worker.js'); 'started'";

#[test]
fn test_shutdown_while_a_service_worker_loads_its_script() {
    shut_down_while_a_worker_loads(
        &[],
        "navigator.serviceWorker.register('/never.js'); 'started'",
    );
}

/// The second `importScripts` asks when the network is already gone: sending the request fails.
#[test]
fn test_shutdown_while_a_service_worker_imports_a_script() {
    shut_down_while_a_worker_loads(
        &[(
            "/worker.js",
            "try { importScripts('/never.js') } catch (error) {}
             try { importScripts('/late.js') } catch (error) {}",
        )],
        REGISTER,
    );
}
