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

#[path = "support/processes.rs"]
mod processes;

use dpi::PhysicalSize;
use preck_blocker::hook::{Asked, Hook};
use preck_blocker::policy::Cause;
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
         </head><body><p>a page with a tracker, an icon and a redirect</p>\
         <iframe src=\"/frame.html\"></iframe></body></html>"
    );
    // A frame that goes on to another host by itself: that request is for a document, as the
    // tab's own is, and it is not the tab's own.
    let frame = format!(
        "<!doctype html><title>a frame</title>\
         <script>location.href = \"http://localhost:{port}/framed-tracker.html\";</script>"
    );
    // The same page with a referrer policy of `no-referrer`: the engine then leaves every
    // request's referrer empty (it applies the policy before it tells the window), and the
    // blocker must still see the tracker as a third party. A tracker can ask for this itself.
    let no_referrer_page = format!(
        "<!doctype html><html><head><title>blocker page, no referrer</title>\
         <meta name=\"referrer\" content=\"no-referrer\">\
         <link rel=\"icon\" href=\"/icon-nr.png\">\
         <script src=\"http://localhost:{port}/tracker-nr.js\"></script>\
         <script src=\"/ok-nr.js\"></script>\
         <script src=\"/redir-nr.js\"></script>\
         </head><body><p>the same page, with no referrer</p></body></html>"
    );
    // Two pages with a frame whose address the lists stop (issue #853): from the start, and
    // when the page sends its frame on to such an address before it has finished loading. Each
    // says in its `load` event which document its frame shows then.
    let says_what_the_frame_shows = "<script>addEventListener(\"load\", () => {\
         new Image().src = \"/loaded.png?\" + document.title + \"=\" +\
         document.querySelector(\"iframe\").contentDocument.URL;\
         });</script>";
    let stopped_frame_page = format!(
        "<!doctype html><html><head><title>stopped</title>{says_what_the_frame_shows}\
         </head><body><iframe src=\"http://localhost:{port}/framed.html\"></iframe></body></html>"
    );
    let frame_goes_on_page = format!(
        "<!doctype html><html><head><title>goes-on</title>{says_what_the_frame_shows}\
         <script>function goOn() {{\
         document.querySelector(\"iframe\").src = \"http://localhost:{port}/framed-later.html\";\
         }}</script>\
         </head><body><iframe src=\"/going-on.html\"></iframe></body></html>"
    );
    let going_on = "<!doctype html><title>a frame</title><script>parent.goOn();</script>";
    let (status, extra, kind, body) = match path.as_str() {
        "/first" => ("200 OK", String::new(), "text/html", page),
        "/frame.html" => ("200 OK", String::new(), "text/html", frame),
        "/no-referrer" => ("200 OK", String::new(), "text/html", no_referrer_page),
        "/stopped-frame" => ("200 OK", String::new(), "text/html", stopped_frame_page),
        "/frame-goes-on" => ("200 OK", String::new(), "text/html", frame_goes_on_page),
        "/going-on.html" => ("200 OK", String::new(), "text/html", going_on.to_owned()),
        "/ok.js" |
        "/tracker.js" |
        "/after-redirect.js" |
        "/ok-nr.js" |
        "/tracker-nr.js" |
        "/after-redirect-nr.js" => (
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
        "/redir-nr.js" => (
            "302 Found",
            format!("Location: http://localhost:{port}/after-redirect-nr.js\r\n"),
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

    let lists = "||localhost^$third-party\n/favicon.ico$image\n";
    // What the site button's switch is asked about, for every request that is put to the blocker:
    // the address of the tab's page (`Hook::with_exception`). It never says that blocking is off.
    let switch_asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let hook = Hook::new(Blocker::from_list_texts(&[lists])).with_exception({
        let switch_asked = Arc::clone(&switch_asked);
        Arc::new(move |page: &str| {
            switch_asked.lock().unwrap().push(page.to_owned());
            false
        })
    });
    let url = Url::parse(&format!("http://127.0.0.1:{port}/first")).unwrap();
    processes::as_asked();
    let engine = Engine::with_blocker(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        url,
        Some(hook.clone()),
        None,
        false,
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
    let seen_first = seen.lock().unwrap().clone();
    let reached = |path: &str| seen_first.iter().any(|(_, seen_path)| seen_path == path);
    eprintln!("asked: {asked:#?}");
    eprintln!("reached the server: {seen_first:?}");

    // The tab's own document is never asked about (BQ5), and it loads.
    assert!(reached("/first"), "the page's own document is loaded");
    assert!(
        asked
            .iter()
            .all(|entry| !entry.question.address.ends_with(&format!(":{port}/first"))),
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
    // The page's own request for it is among the questions (what the engine read ahead is asked
    // about too, and is marked, so that a stop of it is not counted: BQ3).
    assert!(tracker.iter().any(|entry| entry.cause == Cause::Page));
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

    // A frame that goes on to a host that the lists stop: only the tab's own document is let go
    // without a question (BQ5), so this one is asked about, as a frame, and is never sent.
    assert!(reached("/frame.html"), "the frame is loaded");
    let framed = asked_about(&asked, "/framed-tracker.html");
    assert!(
        !framed.is_empty(),
        "the document that the frame went on to was not put to the blocker"
    );
    assert!(framed.iter().all(|entry| entry.answer == Answer::Stop));
    assert!(
        framed
            .iter()
            .all(|entry| entry.question.kind == RequestKind::Frame)
    );
    assert!(
        !reached("/framed-tracker.html"),
        "a stopped document of a frame reached the server"
    );

    // A redirect: the first request is let go and arrives; the engine then follows the redirect,
    // and the blocker is asked about the address that the redirect points to, which is on a host
    // that the lists stop (the site button's rule SN6, issue #249's `redirect_url`).
    assert!(reached("/redir.js"), "the request that redirects is let go");
    let target = asked_about(&asked, "/after-redirect.js");
    assert!(
        target.iter().any(|entry| entry.is_redirect),
        "the address the redirect points to was not put to the blocker: {asked:?}"
    );
    assert!(target.iter().all(|entry| entry.answer == Answer::Stop));
    assert!(
        !reached("/after-redirect.js"),
        "the redirect's target, which the lists stop, reached the server"
    );
    // The request that redirects is asked about once, as itself, and not again by its first
    // address.
    let redirect = asked_about(&asked, "/redir.js");
    assert!(redirect.iter().all(|entry| !entry.is_redirect));
    assert!(redirect.iter().all(|entry| entry.answer == Answer::LetGo));

    // The second page, the same engine: `no-referrer`. The tracker is still a third party, so it
    // is stopped and nothing reaches the server; the page's own script and the redirect behave as
    // before. Every question names the page that made the request, never the request's own address.
    let second = Url::parse(&format!("http://127.0.0.1:{port}/no-referrer")).unwrap();
    // What was asked of the switch for the first page is of no interest to the second.
    switch_asked.lock().unwrap().clear();
    engine.load(second.clone());
    let started = Instant::now();
    let mut loaded_at = None;
    while started.elapsed() < Duration::from_secs(90) {
        engine.spin();
        let page = engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        if page.loaded && page.url.as_deref() == Some(second.as_str()) && loaded_at.is_none() {
            loaded_at = Some(Instant::now());
        }
        if loaded_at.is_some_and(|at| at.elapsed() > Duration::from_secs(4)) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        loaded_at.is_some(),
        "the page with no referrer did not load"
    );

    let asked = hook.asked();
    let seen_second = seen.lock().unwrap().clone();
    let reached = |path: &str| seen_second.iter().any(|(_, seen_path)| seen_path == path);
    eprintln!("asked (no referrer): {asked:#?}");
    eprintln!("reached the server (no referrer): {seen_second:?}");
    assert!(reached("/no-referrer"), "the second page's document loads");

    let tracker = asked_about(&asked, "/tracker-nr.js");
    assert!(
        !tracker.is_empty(),
        "the tracker of the no-referrer page was not put to the blocker"
    );
    assert!(
        tracker.iter().all(|entry| entry.answer == Answer::Stop),
        "a tracker was let go because the page's referrer policy left its referrer empty: {tracker:?}"
    );
    assert!(
        tracker
            .iter()
            .all(|entry| entry.question.page == second.as_str()),
        "the page of the question is not the page that made the request: {tracker:?}"
    );
    assert!(
        !reached("/tracker-nr.js"),
        "a stopped tracker reached the server under no-referrer"
    );
    let ok = asked_about(&asked, "/ok-nr.js");
    assert!(!ok.is_empty() && ok.iter().all(|entry| entry.answer == Answer::LetGo));
    assert!(reached("/ok-nr.js"));
    assert!(reached("/redir-nr.js"));
    let target = asked_about(&asked, "/after-redirect-nr.js");
    assert!(target.iter().any(|entry| entry.is_redirect));
    assert!(target.iter().all(|entry| entry.answer == Answer::Stop));
    assert!(
        !reached("/after-redirect-nr.js"),
        "the redirect's target reached the server under no-referrer"
    );
    // Every question about a request of this page names this page, and never the previous one:
    // the tab's own address is still the previous page's for a moment after a load starts
    // (issue #389), and what the engine read ahead in that moment, and what the page asked for,
    // were once asked about with the previous page. The page is the page's address, or, where the
    // engine's referrer policy cut the referrer of a request that follows a redirect to another
    // host down to the origin, that origin: the first page has a path of its own so that the
    // previous page's address is neither.
    let first = Url::parse(&format!("http://127.0.0.1:{port}/first")).unwrap();
    let origin = format!("http://127.0.0.1:{port}/");
    let of_this_page = asked
        .iter()
        .filter(|entry| entry.question.address.contains("-nr.js"))
        .collect::<Vec<_>>();
    assert!(
        !of_this_page.is_empty(),
        "nothing of the second page was asked about"
    );
    assert!(
        of_this_page
            .iter()
            .all(|entry| entry.question.page == second.as_str() || entry.question.page == origin),
        "a question of the second page names another page than its own (the first is {first}): {asked:#?}"
    );
    // The switch is asked about the same page: the page that made the request, and never the
    // first page's address, which the tab still has for a moment (a switch that is off for the
    // first page must not decide for the second, nor one that is on).
    let switch_asked = switch_asked.lock().unwrap().clone();
    assert!(
        !switch_asked.is_empty(),
        "the switch was not asked about anything of the second page"
    );
    assert!(
        switch_asked.iter().all(|page| page == second.as_str()),
        "the switch was asked about another page than the second ({first} is the first): {switch_asked:#?}"
    );

    // Two pages whose frame has an address that the lists stop (issue #853). The frame gets no
    // document from there, and its page must finish loading all the same and get its `load`
    // event. The frame keeps the document that it had. Both pages are loaded before anything is
    // checked, so that a failure says which of them did not finish.
    let mut outcomes = Vec::new();
    for (path, framed, shown) in [
        (
            "/stopped-frame",
            "/framed.html",
            "/loaded.png?stopped=about:blank".to_owned(),
        ),
        (
            "/frame-goes-on",
            "/framed-later.html",
            format!("/loaded.png?goes-on=http://127.0.0.1:{port}/going-on.html"),
        ),
    ] {
        let url = Url::parse(&format!("http://127.0.0.1:{port}{path}")).unwrap();
        engine.load(url.clone());
        let started = Instant::now();
        let mut loaded_at = None;
        while started.elapsed() < Duration::from_secs(30) {
            engine.spin();
            let page = engine.page();
            assert!(page.crashed.is_none(), "{:?}", page.crashed);
            if page.loaded && page.url.as_deref() == Some(url.as_str()) && loaded_at.is_none() {
                loaded_at = Some(Instant::now());
            }
            if loaded_at.is_some_and(|at| at.elapsed() > Duration::from_secs(2)) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let asked = hook.asked();
        let asked = asked_about(&asked, framed);
        outcomes.push((
            path,
            framed,
            shown,
            loaded_at.is_some(),
            !asked.is_empty() &&
                asked.iter().all(|entry| {
                    entry.answer == Answer::Stop && entry.question.kind == RequestKind::Frame
                }),
        ));
    }
    eprintln!("pages with a stopped frame: {outcomes:#?}");
    let seen = seen.lock().unwrap().clone();
    eprintln!("reached the server (stopped frames): {seen:?}");
    let reached = |path: &str| seen.iter().any(|(_, seen_path)| seen_path == path);
    for (path, framed, shown, loaded, stopped) in &outcomes {
        assert!(stopped, "{path}: {framed} was not asked about and stopped");
        assert!(!reached(framed), "{path}: {framed} reached the server");
        assert!(loaded, "{path}: the page did not finish loading");
        assert!(
            reached(shown),
            "{path}: no `load` event, or the frame shows something else than {shown}"
        );
    }
}
