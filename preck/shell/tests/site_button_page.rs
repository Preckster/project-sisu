// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the site button (issue #278, section 11.4 of `docs/design/ux/site-button.md`):
//! a page with a tracker is loaded in the engine, from a server of its own on the loopback
//! address. The count of what the blocker stopped is shown by the button and the panel; turning
//! the switch off reloads the page, and the tracker loads; the site is in the list of sites where
//! blocking is off, which is kept in the profile; and turning the switch on again stops the
//! tracker once more, and takes the site out of the list.
//!
//! What the window does with the engine is done here by the same code (`SiteState`, `Engine`,
//! `Hook`): the test presses the panel's controls as the window does, and reloads the page when
//! the window would.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use preck_blocker::Blocker;
use preck_blocker::hook::Hook;
use preck_shell::engine::Engine;
use preck_shell::panel::{Control, Row};
use preck_shell::site_button::{Blocking, Shape};
use preck_shell::site_state::{Pressed, SiteState};
use preck_shell::switch::{Blocker as SwitchBlocker, Profile, Shared};
use url::Url;

/// What reached the server, in order: the path of each request.
type Seen = Arc<Mutex<Vec<String>>>;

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
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
    }
    seen.lock().unwrap().push(path.clone());
    let (status, kind, body) = match path.as_str() {
        "/" => (
            "200 OK",
            "text/html",
            format!(
                "<!doctype html><html><head><title>site button page</title>\
                 <script src=\"http://localhost:{port}/tracker.js\"></script>\
                 <script src=\"/ok.js\"></script>\
                 </head><body><p>a page with a tracker</p></body></html>"
            ),
        ),
        // The pages of rule SW1: a page of one site with a frame from the other (`127.0.0.1` and
        // `localhost` are two sites that this one server answers for).
        "/top" => (
            "200 OK",
            "text/html",
            format!(
                "<!doctype html><html><head><title>top</title></head><body>\
                 <iframe src=\"http://localhost:{port}/frame\"></iframe></body></html>"
            ),
        ),
        "/top2" => (
            "200 OK",
            "text/html",
            format!(
                "<!doctype html><html><head><title>top2</title></head><body>\
                 <iframe src=\"http://127.0.0.1:{port}/frame\"></iframe></body></html>"
            ),
        ),
        "/frame" => (
            "200 OK",
            "text/html",
            "<!doctype html><html><head><script src=\"/frametracker.js\"></script></head>\
             <body>a frame</body></html>"
                .to_owned(),
        ),
        "/ok.js" | "/tracker.js" | "/frametracker.js" => {
            ("200 OK", "text/javascript", "void 0;".to_owned())
        }
        _ => ("404 Not Found", "text/plain", String::new()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Lets the engine work until the page has loaded `loads` times, and then a while longer for
/// what it asks for last; whatever the engine tells the site button on the way is given to it.
fn load(engine: &Engine, site: &mut SiteState, loads: u64) {
    let started = Instant::now();
    let mut loaded_at = None;
    while started.elapsed() < Duration::from_secs(90) {
        engine.spin();
        for seen in engine.take_seen() {
            site.see(seen);
        }
        let page = engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        if page.loads >= loads && loaded_at.is_none() {
            loaded_at = Some(Instant::now());
        }
        if loaded_at.is_some_and(|at| at.elapsed() > Duration::from_secs(4)) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the page did not load {loads} times");
}

fn times(seen: &Seen, path: &str) -> usize {
    seen.lock().unwrap().iter().filter(|p| *p == path).count()
}

#[test]
fn the_count_the_switch_the_list_and_the_switch_again() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    let seen: Seen = Arc::default();
    {
        let seen = Arc::clone(&seen);
        thread::spawn(move || serve(listener, port, seen));
    }

    let profile_directory = tempfile::tempdir().expect("a folder for the profile");
    let profile = Profile::new(profile_directory.path());
    let mut site = SiteState::new(SwitchBlocker::On, Some(profile.clone()));

    // The same arrangement as the window's: the hook does not ask the blocker about a page of a
    // site where blocking is off.
    let shared = site.shared();
    let hook = Hook::new(Blocker::from_list_texts(&["||localhost^$third-party\n"]))
        .with_exception(Arc::new(move |page| shared.is_off_for(page)));
    let address = format!("http://127.0.0.1:{port}/");
    let engine = Engine::with_blocker(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&address).unwrap(),
        Some(hook),
    )
    .expect("the engine starts");

    // 1. A page with a tracker: it is stopped, never reaches the server, and is counted.
    load(&engine, &mut site, 1);
    assert_eq!(
        times(&seen, "/tracker.js"),
        0,
        "a stopped request reached the server"
    );
    assert!(times(&seen, "/ok.js") >= 1, "the page's own script arrives");
    assert!(site.count() >= 1, "nothing was counted");
    let blocked = site.count();
    let button = site.button(&address);
    // The page is from this computer over `http:`, so the button has the words, and the count
    // is in what it says (rules SB2, SB4 and SA1).
    assert_eq!(button.shape, Shape::Warning);
    assert_eq!(button.words, Some("Not secure"));
    assert!(
        button.description.contains(&format!("{blocked} request")),
        "{}",
        button.description
    );
    assert_eq!(site.blocking(&address), Some(Blocking::On));
    site.open_panel();
    let panel = site.panel(&address).expect("the panel is open");
    assert!(
        panel.controls().contains(&Control::Switch) && panel.controls().contains(&Control::Show),
        "the panel has the switch and \"Show\": {:?}",
        panel.controls()
    );
    let shown = panel
        .sections
        .iter()
        .flat_map(|section| &section.rows)
        .any(|row| {
            matches!(row, Row::Button { control: Control::Show, description: Some(text), .. }
            if text.contains(&blocked.to_string()))
        });
    assert!(shown, "\"Show\" does not say how many were blocked");
    assert!(site.off_sites().is_empty());

    // 2. The switch is turned off: the page is reloaded, and the tracker loads. The site is in
    // the list, and the list is in the profile.
    assert_eq!(site.press(Control::Switch, &address), Pressed::Reload);
    assert!(site.off_sites().contains("127.0.0.1"));
    assert!(profile.read().unwrap().contains("127.0.0.1"));
    assert_eq!(site.blocking(&address), Some(Blocking::OffHere));
    assert_eq!(site.count(), 0, "the count is cleared when blocking is off");
    engine.reload();
    load(&engine, &mut site, 2);
    assert!(
        times(&seen, "/tracker.js") >= 1,
        "the tracker did not load with blocking off: {:?}",
        seen.lock().unwrap()
    );
    assert_eq!(site.count(), 0, "nothing is counted while blocking is off");
    assert_eq!(site.button(&address).shape, Shape::Warning);
    let panel = site.panel(&address).expect("the panel is open");
    assert!(panel.controls().contains(&Control::Switch));
    assert!(
        !panel.controls().contains(&Control::Show),
        "there is nothing to show while blocking is off"
    );
    // A new window reads the list from the profile.
    assert_eq!(
        SiteState::new(SwitchBlocker::On, Some(profile.clone())).blocking(&address),
        Some(Blocking::OffHere)
    );

    // 3. The switch is turned on again: the page is reloaded and the tracker is stopped again.
    let reached = times(&seen, "/tracker.js");
    assert_eq!(site.press(Control::Switch, &address), Pressed::Reload);
    assert!(site.off_sites().is_empty());
    assert!(!profile.read().unwrap().contains("127.0.0.1"));
    engine.reload();
    load(&engine, &mut site, 3);
    assert_eq!(
        times(&seen, "/tracker.js"),
        reached,
        "the tracker reached the server with blocking on again"
    );
    assert!(site.count() >= 1, "the tracker was not counted again");
    assert_eq!(site.blocking(&address), Some(Blocking::On));
}

/// Loads `address` (with `PORT` for the server's port) with blocking off for the site `off`, and
/// says whether the tracker of the frame in it reached the server.
fn frame_tracker_reached(address: &str, off: &str) -> bool {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    let seen: Seen = Arc::default();
    {
        let seen = Arc::clone(&seen);
        thread::spawn(move || serve(listener, port, seen));
    }
    let sites = std::collections::BTreeSet::from([off.to_owned()]);
    let shared = Shared::new(&sites);
    let hook = Hook::new(Blocker::from_list_texts(&["/frametracker.js\n"]))
        .with_exception(Arc::new(move |page| shared.is_off_for(page)));
    let address = address.replace("PORT", &port.to_string());
    let engine = Engine::with_blocker(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&address).unwrap(),
        Some(hook),
    )
    .expect("the engine starts");
    let mut site = SiteState::new(SwitchBlocker::On, None);
    load(&engine, &mut site, 1);
    assert!(times(&seen, "/frame") >= 1, "the frame did not load");
    times(&seen, "/frametracker.js") >= 1
}

/// Rule SW1: the switch follows the tab's own page. A frame from another site inside a page of
/// a site where blocking is off is not blocked; a frame from a site where blocking is off,
/// inside a page of another site, is still blocked.
#[test]
fn the_switch_follows_the_tabs_page_for_frames() {
    // The tab is a page of `127.0.0.1` (off); the frame is from `localhost` (on).
    assert!(
        frame_tracker_reached("http://127.0.0.1:PORT/top", "127.0.0.1"),
        "a frame inside a page where blocking is off was blocked"
    );
    // The tab is a page of `localhost` (on); the frame is from `127.0.0.1` (off).
    assert!(
        !frame_tracker_reached("http://localhost:PORT/top2", "127.0.0.1"),
        "a frame from a site where blocking is off was let go inside a page where it is on"
    );
}
