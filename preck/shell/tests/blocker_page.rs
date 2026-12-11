// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the content blocker (issue #248): a page with a tracker, an icon and a
//! redirect is loaded in the engine, from a server of its own on the loopback address, and the
//! server says what reached it. It is test BT3 of `docs/design/blocker-lists.md` for the three
//! kinds of request that a page of this size can cause, watched from outside: what the blocker
//! stops is never connected to; what it lets go arrives.
//!
//! The "hosts" are `127.0.0.1` (the page's own) and `localhost` (another site, to the blocker).
//! The lists are made up and hold three rules: stop `localhost` for a third party, stop the
//! icon of the page's own host, and nothing else.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use preck_blocker::hook::{Asked, Hook};
use preck_blocker::{Answer, Blocker, RequestKind};
use preck_shell::engine::Engine;
use url::Url;

/// What reached the server, in order: the host the request was addressed to, and the path.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

fn serve(listener: TcpListener, port: u16, seen: Seen) {
    for stream in listener.incoming().flatten() {
        let seen = Arc::clone(&seen);
        thread::spawn(move || answer(stream, port, seen));
    }
}

fn answer(mut stream: TcpStream, port: u16, seen: Seen) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_owned();
    let mut host = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("host:") {
            host = value.trim().to_owned();
        }
    }
    seen.lock().unwrap().push((host, path.clone()));
    let page = format!(
        "<!doctype html><html><head><title>blocker page</title>\
         <script src=\"http://localhost:{port}/tracker.js\"></script>\
         <script src=\"/ok.js\"></script>\
         <script src=\"/redir.js\"></script>\
         </head><body><p>a page with a tracker, an icon and a redirect</p></body></html>"
    );
    let (status, extra, kind, body) = match path.as_str() {
        "/" => ("200 OK", String::new(), "text/html", page),
        "/ok.js" | "/tracker.js" | "/after-redirect.js" => (
            "200 OK",
            String::new(),
            "text/javascript",
            "void 0;".to_owned(),
        ),
        "/redir.js" => (
            "302 Found",
            format!("Location: http://localhost:{port}/after-redirect.js\r\n"),
            "text/plain",
            String::new(),
        ),
        _ => ("404 Not Found", String::new(), "text/plain", String::new()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{extra}Content-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn asked_about<'a>(asked: &'a [Asked], path: &str) -> Vec<&'a Asked> {
    asked
        .iter()
        .filter(|entry| entry.question.address.ends_with(path))
        .collect()
}

#[test]
fn a_page_with_a_tracker_an_icon_and_a_redirect() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    let seen: Seen = Arc::default();
    {
        let seen = Arc::clone(&seen);
        thread::spawn(move || serve(listener, port, seen));
    }

    let lists = "||localhost^$third-party\n||127.0.0.1/favicon.ico\n";
    let hook = Hook::new(Blocker::from_list_texts(&[lists]));
    let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
    let engine = Engine::with_blocker(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        url,
        Some(hook.clone()),
    )
    .expect("the engine starts");

    // Until the page has loaded, then a while longer for its icon and for what it asks for last.
    let started = Instant::now();
    let mut loaded_at = None;
    while started.elapsed() < Duration::from_secs(90) {
        engine.spin();
        let page = engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        if page.loaded && loaded_at.is_none() {
            loaded_at = Some(Instant::now());
        }
        if loaded_at.is_some_and(|at| at.elapsed() > Duration::from_secs(4)) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(loaded_at.is_some(), "the page did not load");

    let asked = hook.asked();
    let seen = seen.lock().unwrap().clone();
    let reached = |path: &str| seen.iter().any(|(_, seen_path)| seen_path == path);
    eprintln!("asked: {asked:#?}");
    eprintln!("reached the server: {seen:?}");

    // The tab's own document is never asked about (BQ5), and it loads.
    assert!(reached("/"), "the page's own document is loaded");
    assert!(
        asked
            .iter()
            .all(|entry| !entry.question.address.ends_with(&format!(":{port}/"))),
        "the page's own document was put to the blocker"
    );

    // A tracker: asked about as a script, stopped, and the server is never connected to for it
    // (BQ8).
    let tracker = asked_about(&asked, "/tracker.js");
    assert!(
        !tracker.is_empty(),
        "the tracker was not put to the blocker"
    );
    assert!(tracker.iter().all(|entry| entry.answer == Answer::Stop));
    assert!(
        tracker
            .iter()
            .all(|entry| entry.question.kind == RequestKind::Script)
    );
    assert!(
        !reached("/tracker.js"),
        "a stopped request reached the server"
    );

    // A request that the lists let go is asked about too, and arrives.
    let ok = asked_about(&asked, "/ok.js");
    assert!(!ok.is_empty() && ok.iter().all(|entry| entry.answer == Answer::LetGo));
    assert!(reached("/ok.js"));

    // The icon of a page that names none (`maybe_fetch_fallback_favicon`): an ordinary request
    // for an image, put to the blocker (BQ2), stopped by the list, and never sent.
    let icon = asked_about(&asked, "/favicon.ico");
    assert!(
        !icon.is_empty(),
        "the page's icon was not put to the blocker"
    );
    assert!(icon.iter().all(|entry| entry.answer == Answer::Stop));
    assert!(
        icon.iter()
            .all(|entry| entry.question.kind == RequestKind::Image)
    );
    assert!(
        !reached("/favicon.ico"),
        "a stopped icon reached the server"
    );

    // A redirect: the first request is let go and arrives; the engine then follows the redirect
    // and the blocker is asked again, with the engine saying that it is a redirect (SN6).
    let redirect = asked_about(&asked, "/redir.js");
    assert!(reached("/redir.js"), "the request that redirects is let go");
    assert!(
        redirect.iter().any(|entry| entry.is_redirect),
        "the redirect was not put to the blocker: {redirect:?}"
    );
    // #249: the window is handed the request's first address and not the one the redirect points
    // to (section 11 of docs/design/blocker-lists.md), so the blocker is asked about
    // `/redir.js` a second time and cannot stop `/after-redirect.js`, which is on a host that
    // the lists stop. When the engine hands over the address, this becomes
    // `assert!(!reached("/after-redirect.js"))` and the row of the table in section 11 goes.
    assert!(
        redirect.iter().all(|entry| entry.answer == Answer::LetGo),
        "until #249 the redirect is asked about by its first address"
    );
    assert!(
        reached("/after-redirect.js"),
        "#249 has landed: the redirect's target is now stopped; change this test"
    );
}
