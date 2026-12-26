// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A seek in a WebM without an index does not end playback (issue #1745).

#![cfg(all(target_os = "linux", feature = "media-gstreamer"))]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::rc::Rc;
use std::thread;

use servo::{JSValue, WebViewBuilder};
use servo_config::{opts, prefs};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::{comes_true, wait_for_title};

tests![
    test_media_process_seeks_without_an_index,
    test_media_in_a_content_process_seeks_without_an_index,
];

const PAGE: &str = r#"<!DOCTYPE html><title>media</title><body><video muted></video><script>
const video = document.querySelector('video');
window.errors = 0;
window.seeks = 0;
video.onerror = () => errors++;
video.onseeking = () => seeks++;
// A seek as soon as the page may make one.
video.onloadedmetadata = () => video.currentTime = 3;
video.src = '/clip';
video.play();
/// As many videos with an index as a page may hold players for.
function fill() {
    window.others = [];
    window.played = 0;
    for (let i = 0; i < 8; i++) {
        const other = document.body.appendChild(document.createElement('video'));
        other.width = 40;
        other.muted = other.loop = true;
        other.src = '/indexed?' + i;
        other.play().then(() => played++);
        others.push(other);
    }
}
</script>"#;

/// `movie_5.webm`, five seconds, without its index: what names the `Cues` and the `Cues`
/// themselves get an ID that means nothing.
fn clip() -> Vec<u8> {
    let mut clip = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/wpt/tests/media/movie_5.webm"),
    )
    .expect("The clip should be read");
    let cues = [0x1c, 0x53, 0xbb, 0x6b];
    let mut found = 0;
    for at in 0..clip.len() - cues.len() {
        if clip[at..].starts_with(&cues) {
            clip[at + 3] = 0x6a;
            found += 1;
        }
    }
    assert_eq!(found, 2, "the entry of the `SeekHead` and the `Cues`");
    clip
}

/// Serves ranges.
fn serve() -> Url {
    let clip = clip();
    let indexed = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/wpt/tests/media/movie_5.webm"),
    )
    .expect("The clip should be read");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let (clip, indexed) = (clip.clone(), indexed.clone());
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
                let (kind, body) = if path == "/clip" {
                    ("video/webm", &clip[..])
                } else if path.starts_with("/indexed") {
                    ("video/webm", &indexed[..])
                } else {
                    ("text/html", PAGE.as_bytes())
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
                let _ = stream.write_all(&body[start..]);
            });
        }
    });
    Url::parse(&format!("http://{address}/page")).expect("a URL")
}

fn seeks_without_an_index(media_process: bool) {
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
            "[video.currentTime, video.duration, video.readyState, video.seeking, \
             video.seekable.length, video.paused, video.ended, video.error?.message, \
             errors, seeks].join(' | ')",
        )
    };

    assert!(
        holds("video.currentTime > 0.5"),
        "no playback: {:?}",
        state()
    );
    assert_eq!(
        run("video.seekable.length === 0"),
        Ok(JSValue::Boolean(true)),
        "{:?}",
        state()
    );

    // Forward, back and beyond the end: each leaves the video where it was.
    for to in ["video.currentTime + 2", "0", "100"] {
        assert_eq!(
            run(&format!(
                "window.before = video.currentTime; video.currentTime = {to}; \
                 !video.seeking && video.currentTime === before"
            )),
            Ok(JSValue::Boolean(true)),
            "{to}: {:?}",
            state()
        );
        assert!(
            holds("video.currentTime > before + 0.3 && errors === 0"),
            "{to}: playback does not go on: {:?}",
            state()
        );
    }
    // A paused video answers where it is, not where it was told to go.
    assert_eq!(
        run(
            "video.pause(); window.before = video.currentTime; video.currentTime = 100; \
             video.currentTime === before"
        ),
        Ok(JSValue::Boolean(true)),
        "{:?}",
        state()
    );

    // A player that stopped where no new one could go is not given to another video.
    let _ = run("fill()");
    assert!(
        holds("played >= 7"),
        "the others do not play: {:?}",
        state()
    );
    let _ = run("others[0].pause()");
    assert!(holds("played === 8"), "no eighth video: {:?}", state());
    let _ = run("window.went_back = false; \
         video.ontimeupdate = () => went_back ||= video.currentTime < before - 0.3; \
         video.play()");
    assert!(
        holds("video.currentTime > before + 0.3 && errors === 0"),
        "it does not play on: {:?}",
        state()
    );
    assert_eq!(
        run("went_back"),
        Ok(JSValue::Boolean(false)),
        "{:?}",
        state()
    );

    // A change of the rate is a seek for GStreamer.
    let _ = run("window.before = video.currentTime; video.playbackRate = 2");
    assert!(
        holds("video.currentTime > before + 0.3 && errors === 0"),
        "another rate: playback does not go on: {:?}",
        state()
    );

    assert!(holds("video.ended"), "no end: {:?}", state());
    assert_eq!(
        run("errors === 0 && seeks === 0"),
        Ok(JSValue::Boolean(true)),
        "{:?}",
        state()
    );
}

fn test_media_process_seeks_without_an_index() {
    seeks_without_an_index(true);
}

fn test_media_in_a_content_process_seeks_without_an_index() {
    seeks_without_an_index(false);
}
