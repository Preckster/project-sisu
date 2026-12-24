// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of a minimised window (issue #990): the page that is shown is told that it is
//! hidden and keeps its size, no tab is shown while the window is minimised, and the page is told
//! that it is visible when the window comes back. A server on the loopback address serves one
//! page, which notes what it is told. It needs no display.
//!
//! The engine starts once in a process, so this is one test.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use preck_shell::engine::Engine;
use url::Url;

const PAGE: &str = r#"<!doctype html>
<html><head><title>noting</title><script>
var told = [];
document.addEventListener('visibilitychange', () => told.push(document.visibilityState));
addEventListener('resize', () => told.push('resize ' + innerWidth + 'x' + innerHeight));
</script></head><body></body></html>"#;

/// What the page says of itself: whether it is visible, its size, and what it was told since
/// this was last asked.
const SAY: &str = "document.visibilityState + ' ' + innerWidth + 'x' + innerHeight + ' [' + \
                   told.splice(0).join() + ']'";

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || answer(stream));
    }
}

fn answer(mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
    }
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
        PAGE.len()
    );
}

fn spin_for(engine: &Engine, time: Duration) {
    let started = Instant::now();
    while started.elapsed() < time {
        engine.spin();
        thread::sleep(Duration::from_millis(5));
    }
}

fn load(engine: &Engine) {
    let started = Instant::now();
    while !(engine.page().loaded && engine.page().title.as_deref() == Some("noting")) {
        assert!(
            started.elapsed() < Duration::from_secs(90),
            "not loaded: {:?}",
            engine.page()
        );
        spin_for(engine, Duration::from_millis(50));
    }
}

/// What the page in front says, after it has had time to be told.
fn say(engine: &Engine) -> String {
    spin_for(engine, Duration::from_millis(500));
    engine.read(SAY);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        engine.spin();
        if let Some(text) = engine.take_read().into_iter().next() {
            return text;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("the page did not answer");
}

#[test]
fn a_page_in_a_minimised_window_is_hidden_and_keeps_its_size() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || serve(listener));
    let address = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();

    let mut engine = Engine::new(|| {}, PhysicalSize::new(800, 600), 1.0, address.clone())
        .expect("the engine starts");
    load(&engine);
    // What the page was told while it loaded does not count.
    say(&engine);
    assert_eq!(say(&engine), "visible 800x600 []");

    engine.set_minimised(true);
    assert_eq!(say(&engine), "hidden 800x600 [hidden]");
    engine.set_minimised(true);
    assert_eq!(say(&engine), "hidden 800x600 []");

    // Another tab that comes to the front is not shown either.
    let other = engine.open_tab(address);
    engine.select_tab(other);
    load(&engine);
    let said = say(&engine);
    assert!(said.starts_with("hidden 800x600 "), "another tab: {said}");
    // Nor is the one that comes to the front because the shown one is closed.
    assert!(engine.close_tab(other, 0));
    assert_eq!(say(&engine), "hidden 800x600 []");

    engine.set_minimised(false);
    assert_eq!(say(&engine), "visible 800x600 [visible]");
    engine.set_minimised(false);
    assert_eq!(say(&engine), "visible 800x600 []");
}
