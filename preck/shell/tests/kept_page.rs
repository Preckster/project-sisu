// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of what websites keep from one run to the next (issue #1126,
//! `docs/design/ux/data-folder.md`, section 5): a cookie with an expiry date and `localStorage`
//! are there in the next run; a cookie without one and `sessionStorage` are not; and clearing
//! reaches what an earlier run left, also for a site that was not opened in this run.
//!
//! The engine can be started once in a process, so each run is this test program again, told by
//! a variable what to do. It needs no display.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use preck_shell::engine::{Engine, forget_websites};
use url::Url;

#[path = "support/processes.rs"]
mod processes;

const TEST: &str = "what_a_site_keeps_is_there_in_the_next_run_and_clearing_reaches_it";
const RUN: &str = "PRECK_KEPT_RUN";
const FOLDER: &str = "PRECK_KEPT_FOLDER";
const BASE: &str = "PRECK_KEPT_BASE";

const KEPT: &str = "kept-4471";
const SESSION: &str = "session-8823";
const EXPIRING: &str = "expiring-5567";
/// The seconds that the short-lived cookie lives: enough for a slow machine to end the run
/// that got it.
const SHORT_LIFE: u64 = 10;
/// Written by the run that ends as a killed window does, just before it ends.
const KILLED: &str = "about-to-be-killed";

fn page(script: &str) -> String {
    format!(
        "<!doctype html><html><head><title>pending</title></head><body><script>\
         function value(store) {{ var v = store.getItem('kept'); return v === null ? 'none' : v; }}\
         {script}</script></body></html>"
    )
}

fn answer(mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
    }
    let target = request_line.split_whitespace().nth(1).unwrap_or("/");
    let (cookies, body) = match target {
        "/set" => (
            format!("Set-Cookie: kept={KEPT}; Max-Age=3600\r\nSet-Cookie: passing={SESSION}\r\n"),
            page(
                "localStorage.setItem('kept', 'yes'); sessionStorage.setItem('kept', 'yes');\
                 document.title = 'read|set';",
            ),
        ),
        "/short" => (
            format!("Set-Cookie: gone={EXPIRING}; Max-Age={SHORT_LIFE}\r\n"),
            page("document.title = 'read|set';"),
        ),
        _ => (
            String::new(),
            page(
                "document.title = 'read|cookie=' + document.cookie.split('; ').sort().join('; ') +\
                 '|local=' + value(localStorage) + '|session=' + value(sessionStorage);",
            ),
        ),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n{cookies}\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn title_of(engine: &Engine) -> String {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        engine.spin();
        let page = engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        if let Some(rest) = page.title.as_deref().and_then(|t| t.strip_prefix("read|")) {
            return rest.to_owned();
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the page did not say what it read: {:?}", engine.page());
}

/// One run of the engine with the folder, as a run of the window is.
fn one_run(run: &str, folder: &Path, base: &str) {
    let start = match run {
        "set" | "set-and-forget" | "set-and-be-killed" => format!("{base}/set"),
        "short" => format!("{base}/short"),
        // These two do not visit the site.
        "clear" | "expired" => "about:blank".to_owned(),
        _ => format!("{base}/show"),
    };
    // What the window does first when it deletes site data on close.
    if run == "start-and-forget" {
        forget_websites(folder);
    }
    processes::as_asked();
    let engine = Engine::with_storage(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&start).expect("an address"),
        None,
        None,
        false,
        Some(folder.to_owned()),
    )
    .unwrap_or_else(|error| panic!("{}", error.0));
    match run {
        "set" | "short" => assert_eq!(title_of(&engine), "set"),
        // Nothing to do: ending is what takes the expired cookie out of the file.
        "expired" => {},
        "set-and-forget" => {
            assert_eq!(title_of(&engine), "set");
            engine.forget_websites_at_close(true);
        },
        "set-and-be-killed" => {
            assert_eq!(title_of(&engine), "set");
            // `localStorage` is on disk by then.
            thread::sleep(Duration::from_secs(3));
            std::fs::write(folder.join(KILLED), "").expect("written");
            // As a killed window: nothing runs any more. `exit` would still take apart what
            // the engine holds, under its running threads, and fail by itself.
            std::process::abort();
        },
        "start-and-forget" => {
            assert_eq!(title_of(&engine), "cookie=|local=none|session=none")
        },
        "after" => assert_eq!(
            title_of(&engine),
            format!("cookie=kept={KEPT}|local=yes|session=none")
        ),
        "clear" => {
            engine.clear_cookies_and_site_data();
            // At once, so that a window that is killed now does not bring the cookie back.
            assert!(!folder.join("cookie_jar.json").exists());
        },
        "cleared" => assert_eq!(title_of(&engine), "cookie=|local=none|session=none"),
        other => panic!("no run {other}"),
    }
    // The engine writes its files when it is dropped, as when the window closes.
    drop(engine);
}

#[test]
fn what_a_site_keeps_is_there_in_the_next_run_and_clearing_reaches_it() {
    if let Ok(run) = std::env::var(RUN) {
        let folder = std::env::var(FOLDER).expect("the folder");
        let base = std::env::var(BASE).expect("the server");
        one_run(&run, Path::new(&folder), &base);
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let base = format!("http://{}", listener.local_addr().expect("an address"));
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer(stream));
        }
    });
    let folder = tempfile::tempdir().expect("a folder");
    let status_of = |run: &str| {
        Command::new(std::env::current_exe().expect("this program"))
            .args(["--exact", TEST, "--nocapture"])
            .env(RUN, run)
            .env(FOLDER, folder.path())
            .env(BASE, &base)
            .status()
            .expect("started")
    };
    let run = |run: &str| {
        assert!(status_of(run).success(), "the run {run:?} failed");
    };

    let cookie_file = || {
        std::fs::read_to_string(folder.path().join("cookie_jar.json"))
            .expect("the cookie file is written when the engine ends")
    };
    // A cookie that expires between two runs, of a site that is not visited again.
    run("short");
    let cookies = cookie_file();
    assert!(cookies.contains(EXPIRING), "{cookies}");
    thread::sleep(Duration::from_secs(SHORT_LIFE + 1));
    run("expired");
    let cookies = cookie_file();
    assert!(
        !cookies.contains(EXPIRING),
        "an expired cookie is not written: {cookies}"
    );

    run("set");
    let cookies = cookie_file();
    assert!(cookies.contains(KEPT), "{cookies}");
    assert!(
        !cookies.contains(SESSION),
        "a cookie with no expiry is not written: {cookies}"
    );
    assert!(!folder.path().join("auth_cache.json").exists());
    run("after");
    run("clear");
    run("cleared");

    // "Delete cookies and site data on close".
    run("set-and-forget");
    for file in ["cookie_jar.json", "hsts_list.json", "auth_cache.json"] {
        assert!(!folder.path().join(file).exists(), "{file}");
    }
    run("cleared");
    assert!(!status_of("set-and-be-killed").success());
    assert!(
        folder.path().join(KILLED).exists(),
        "the run ended before it could be killed"
    );
    run("start-and-forget");
}
