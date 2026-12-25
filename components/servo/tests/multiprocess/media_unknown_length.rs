// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A video whose length is not known yet can be sought, and gives its player up when others
//! need one (issue #1488).
//!
//! The clip does not name its length and has no index, as what a browser records, and the server
//! never sends its end: the length stays unknown for as long as the test runs.

#![cfg(all(target_os = "linux", feature = "media-gstreamer"))]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use servo::{JSValue, WebViewBuilder};
use servo_config::{opts, prefs};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::{comes_true, wait_for_title};

tests![
    test_media_process_seeks_and_takes_back_a_clip_of_unknown_length,
    test_media_in_a_content_process_seeks_and_takes_back_a_clip_of_unknown_length,
];

/// `first` is the clip of unknown length. The eight others are as many as a page may hold
/// players for, so the last of them needs that of `first`.
const PAGE: &str = r#"<!DOCTYPE html><title>media</title><body><script>
function video(source) {
    const video = document.body.appendChild(document.createElement('video'));
    video.width = 40;
    video.muted = true;
    video.loop = true;
    video.src = source;
    return video;
}
function start() {
    window.first = video('/unknown');
    first.onloadedmetadata = () => {
        window.known = [first.duration, first.seekable.length && first.seekable.end(0)].join(' ');
        first.currentTime = 20;
    };
    first.onseeked = () => { first.pause(); window.sought = true; };
    first.play();
}
function fill() {
    window.others = [];
    window.played = 0;
    for (let i = 0; i < 8; i++) {
        others.push(video('/short?' + i));
        others[i].play().then(() => played++, error => window.refused = String(error));
    }
}
function again() {
    others[0].pause();
    window.position = first.currentTime;
    first.play().then(() => window.back = true, error => window.refused = String(error));
}
</script>"#;

/// The bytes of the clip that are sent: about a minute of its five.
const SENT: usize = 1_000_000;

/// movie_300.webm without its `Duration` element and without its index.
fn clip_of_unknown_length() -> Vec<u8> {
    let mut clip = media_file("movie_300.webm");
    // `Duration` with its size of 8 bytes. A `Void` element of the same length takes its place.
    let duration = find(&clip, &[0x44, 0x89, 0x88]).expect("the clip names its length");
    clip[duration..duration + 11].fill(0);
    clip[duration..duration + 2].copy_from_slice(&[0xec, 0x89]);
    // The ID of `Cues`, where the file points to it and at the element: with another ID it is
    // an element that nobody knows.
    while let Some(cues) = find(&clip, &[0x1c, 0x53, 0xbb, 0x6b]) {
        clip[cues + 3] = 0x6a;
    }
    clip
}

fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes
        .windows(wanted.len())
        .position(|window| window == wanted)
}

fn media_file(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/wpt/tests/media")
            .join(name),
    )
    .expect("The clip should be read")
}

/// Serves ranges. Of `/unknown` nothing from [`SENT`] on arrives.
fn serve() -> Url {
    let unknown = clip_of_unknown_length();
    let short = media_file("movie_5.webm");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let (unknown, short) = (unknown.clone(), short.clone());
            thread::spawn(move || {
                let mut head = Vec::new();
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") {
                    if stream.read_exact(&mut byte).is_err() {
                        return;
                    }
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).to_lowercase();
                let path = head.split(' ').nth(1).unwrap_or_default();
                let (kind, body, sent) = if path == "/unknown" {
                    ("video/webm", &unknown[..], SENT)
                } else if path.starts_with("/short") {
                    ("video/webm", &short[..], short.len())
                } else {
                    ("text/html", PAGE.as_bytes(), PAGE.len())
                };
                let from = head
                    .split_once("range: bytes=")
                    .and_then(|(_, range)| range.split('-').next()?.parse::<usize>().ok());
                let start = from.unwrap_or(0).min(body.len());
                let status = match from {
                    Some(_) => format!(
                        "206 Partial Content\r\nContent-Range: bytes {start}-{}/{}",
                        body.len() - 1,
                        body.len()
                    ),
                    None => "200 OK".to_owned(),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                     Accept-Ranges: bytes\r\nCache-Control: no-store\r\n\
                     Connection: close\r\n\r\n",
                    body.len() - start
                );
                let _ = stream.write_all(&body[start..sent.max(start)]);
                if sent < body.len() {
                    // Held open: the rest is late, not broken off.
                    thread::sleep(Duration::from_secs(120));
                }
            });
        }
    });
    Url::parse(&format!("http://{address}/page")).expect("a URL")
}

fn a_clip_of_unknown_length_is_sought_and_taken_back(media_process: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.sandbox = media_process;
        opts.hard_fail = false;
        let mut prefs = prefs::Preferences::default();
        prefs.media_process_enabled = media_process;
        builder.opts(opts).preferences(prefs)
    });
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(serve())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    assert!(wait_for_title(&servo_test, &webview, "media"));
    let run = |script: &str| evaluate_javascript(&servo_test, webview.clone(), script);
    let holds = |script: &str| comes_true(&servo_test, &webview, script);
    let state = || {
        run(
            "[window.known, first.currentTime, first.seeking, first.readyState, \
             first.error?.code, window.played, window.refused].join(' | ')",
        )
    };

    let _ = run("start()");
    assert!(
        holds("window.sought === true"),
        "no `seeked`: {:?}",
        state()
    );
    assert_eq!(
        run("window.known"),
        Ok(JSValue::String("Infinity Infinity".into()))
    );
    assert_eq!(
        run("Math.abs(first.currentTime - 20) < 2 && first.duration === Infinity"),
        Ok(JSValue::Boolean(true)),
        "{:?}",
        state()
    );

    let _ = run("fill()");
    assert!(
        holds("window.played === 8"),
        "not every video plays: {:?}",
        state()
    );
    let _ = run("again()");
    assert!(
        holds("window.back === true && first.currentTime > window.position + 0.2"),
        "the first video does not go on: {:?}",
        state()
    );
    assert_eq!(
        run("first.currentTime < window.position + 15 && first.error === null"),
        Ok(JSValue::Boolean(true)),
        "{:?}",
        state()
    );
}

fn test_media_process_seeks_and_takes_back_a_clip_of_unknown_length() {
    a_clip_of_unknown_length_is_sought_and_taken_back(true);
}

fn test_media_in_a_content_process_seeks_and_takes_back_a_clip_of_unknown_length() {
    a_clip_of_unknown_length_is_sought_and_taken_back(false);
}
