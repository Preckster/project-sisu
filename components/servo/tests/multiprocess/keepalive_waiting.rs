// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A beacon that waits for a turn is not lost when its page's process ends (issue #1509).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use servo::WebViewBuilder;
use servo_config::opts;
use url::Url;

use crate::common::ServoTest;
use crate::spin_for_at_most;

tests![test_a_beacon_that_waits_for_a_turn_is_sent_after_its_page_is_closed];

/// More images than a content process has requests under way, none of which is ever answered,
/// and a beacon when the page is left. An image's load is not cancelled by its page's script.
/// The images are asked for after the load: a page that has not finished loading has no
/// `pagehide`.
const PAGE: &str = "<!DOCTYPE html><body><script>\
    addEventListener('pagehide', () => navigator.sendBeacon('/beacon', 'told')); \
    addEventListener('load', () => setTimeout(() => { \
    for (let i = 0; i < 150; i++) { const image = new Image(); image.src = '/never?' + i; \
    document.body.append(image); } }));</script>";

#[derive(Default)]
struct Received {
    /// The connections that are never answered, kept open.
    never: Vec<TcpStream>,
    beacons: Vec<String>,
}

fn answer(mut stream: TcpStream, received: &Mutex<Received>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') &&
            name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let path = request_line.split(' ').nth(1).unwrap_or_default();
    if path.starts_with("/never") {
        received.lock().unwrap().never.push(stream);
        return Ok(());
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    if path == "/beacon" {
        let body = String::from_utf8_lossy(&body).into_owned();
        received.lock().unwrap().beacons.push(body);
    }
    let page = if path == "/page" { PAGE } else { "" };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    )
}

/// The address of [`PAGE`] on a server that goes on as long as the test program.
fn server() -> (Url, Arc<Mutex<Received>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("its address");
    let received = Arc::new(Mutex::new(Received::default()));
    let for_the_server = received.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let received = for_the_server.clone();
            // A connection that breaks off is one that the browser gave up.
            std::thread::spawn(move || answer(stream, &received));
        }
    });
    let url = Url::parse(&format!("http://{address}/page")).expect("a URL");
    (url, received)
}

fn test_a_beacon_that_waits_for_a_turn_is_sent_after_its_page_is_closed() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    let (url, received) = server();
    let tab = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .build();
    let under_way = || received.lock().unwrap().never.len();
    // The network has at most 64 connections to one site, so no more reach the server. The page
    // asks for all the images in one task, so by the time it is left the 100 turns are taken
    // and the beacon has to wait.
    spin_for_at_most(&servo_test, Duration::from_secs(10), || under_way() < 64);
    assert!(under_way() >= 64, "{}", under_way());

    drop(tab);
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        received.lock().unwrap().beacons.is_empty()
    });
    assert_eq!(received.lock().unwrap().beacons, ["told"]);
}
