// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of the question for the location (issue #375, tests LT3 and LT4 of
//! `docs/design/location.md`, rules LQ1 to LQ4): a page asks for the position, from a server of
//! its own on the loopback address, after a click.
//!
//! * With no place chosen, the question's second line says so (LQ2). After "Allow this time" the
//!   page is told that no position is available, the engine says that it told it so (which is
//!   what the label "No place chosen" beside the site button stands on, LQ3), and the row of the
//!   panel is "Allow this time".
//! * Once a place is chosen, the label is gone; the page asks again after a click and is told the
//!   place, with no second question.
//! * With a place chosen, the question of another site names it in its second line (LQ1), and
//!   "Allow this time" gives the page that place. When the place changes while the question is
//!   open, the line changes with it, and the page is given the place that stands when the answer
//!   is pressed.
//! * The engine's own source of positions, which is armed with a test position, is never reached
//!   (LT2): no page is told that position.
//!
//! What the window does with the engine is done here by the same code (`Held::step`,
//! `Permissions`): only the drawing and the keys are not. The engine can be started once in a
//! process, so this is one test.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

#[path = "support/processes.rs"]
mod processes;

use dpi::PhysicalSize;
use preck_shell::engine::{Engine, Held, PageButton};
use preck_shell::permission::location::Place;
use preck_shell::permission::{Answer, Kind, Outcome, Permissions, Pressed, Remembered, RowState};
use preck_shell::settings::profile::Context;
use preck_shell::settings::window::{self, Loaded};
use preck_shell::site_state::Seen;
use url::Url;

/// The page: 300 milliseconds after a press of the pointer on it, it asks once for the position
/// and writes what it was told into its title.
const PAGE: &str = "<!doctype html><html><head><title>ready</title></head>\
    <body style=\"margin:0\"><div style=\"width:100vw;height:100vh\"></div><script>\
    function ask() { navigator.geolocation.getCurrentPosition(\
    function (p) { document.title = 'told:' + [p.coords.latitude, p.coords.longitude, \
    p.coords.accuracy].join(','); }, \
    function (e) { document.title = 'error:' + e.code; }); }\
    document.addEventListener('mousedown', function () { setTimeout(ask, 300); });\
    </script></body></html>";

/// What the engine's own source would tell, with the test position that it is armed with.
const ENGINES_OWN: &str = "-37.0675,-12.3111";

const NONE_LINE: &str = "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings.";

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || answer(stream));
    }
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
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    let (status, body) = if path.starts_with("/ask") {
        ("200 OK", PAGE)
    } else {
        ("404 Not Found", "")
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The window, as far as the question for the location goes.
struct Window {
    engine: Engine,
    permissions: Permissions,
    held: Held,
    loaded: Loaded,
    outcomes: Vec<Outcome>,
    /// Settings, or another page of the window's own, stands in front of the page: the page is
    /// the same document, and it is not in front (rule PG4).
    covered: bool,
}

impl Window {
    fn new(engine: Engine, folder: &std::path::Path) -> Window {
        let context: Context = window::context();
        let loaded = window::load(Some(folder), None, &BTreeSet::new());
        let mut permissions = Permissions::new();
        permissions.start(&loaded.profile, &context);
        Window {
            engine,
            permissions,
            held: Held::default(),
            loaded,
            outcomes: Vec::new(),
            covered: false,
        }
    }

    /// One round of the window's work, as the window's pump does it.
    fn pump(&mut self) {
        self.engine.spin();
        let new_document = self
            .engine
            .take_seen()
            .iter()
            .any(|seen| matches!(seen, Seen::NewDocument(_)));
        let asks = self.engine.take_permission_asks();
        let page = self.engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        let address = page.url.filter(|url| url != "about:blank");
        let step = self.held.step_in(
            &mut self.permissions,
            address.as_deref(),
            new_document,
            asks,
            !self.covered,
        );
        self.outcomes.extend(step.outcomes);
        // What the window does with its pictures: they show the question, if one is open.
        self.permissions.seen(self.permissions.showing());
        self.permissions.keep(&mut self.loaded);
    }

    fn until(&mut self, what: &str, done: impl Fn(&Window) -> bool) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(60) {
            self.pump();
            if done(self) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "gave up waiting for {what}: title {:?}, outcomes {:?}",
            self.title(),
            self.outcomes
        );
    }

    fn wait(&mut self, milliseconds: u64) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(milliseconds) {
            self.pump();
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn title(&self) -> String {
        self.engine.page().title.unwrap_or_default()
    }

    fn load(&mut self, address: &str) {
        let before = self.engine.page().loads;
        self.outcomes.clear();
        self.engine.load(Url::parse(address).unwrap());
        self.until("the page to load", |w| w.engine.page().loads > before);
        // Let the first document of the new page be seen before anything is asked of it.
        self.wait(300);
    }

    /// A click on the page, as the window does it.
    fn click(&mut self) {
        self.permissions.click_elsewhere();
        self.engine
            .mouse_button(true, PageButton::Left, 100.0, 100.0);
        self.engine
            .mouse_button(false, PageButton::Left, 100.0, 100.0);
    }

    /// The person chose this place in Settings (or none), as `App::apply_place` does it: the
    /// engine and the question are told.
    fn choose(&mut self, place: Option<Place>) {
        self.permissions.set_place(place.as_ref().map(Place::shown));
        self.engine.set_place(place);
    }

    /// An answer is pressed, and what the page asked is given or refused, as the window does.
    fn press(&mut self, answer: Answer) -> Pressed {
        let (pressed, closed) = self.permissions.press(answer);
        if let (Pressed::Answered(given), Some(closed)) = (pressed, closed) {
            self.held
                .answered(&mut self.permissions, &closed, Some(given));
            self.permissions.keep(&mut self.loaded);
        }
        pressed
    }

    fn lines(&self) -> Vec<String> {
        self.permissions.question().expect("a question").lines
    }

    /// Clicks, and waits for the question to appear.
    fn click_for_the_question(&mut self) {
        self.click();
        self.until("the question", |w| w.permissions.question().is_some());
    }

    /// "Allow this time", after the half second in which it waits (rule PQ10).
    fn allow_this_time(&mut self) {
        thread::sleep(Duration::from_millis(700));
        assert_eq!(self.press(Answer::Once), Pressed::Answered(Answer::Once));
    }

    fn row(&self) -> Option<RowState> {
        self.permissions
            .rows()
            .into_iter()
            .find(|row| row.kind == Kind::Location)
            .map(|row| row.state)
    }
}

#[test]
fn the_question_names_the_place_or_says_there_is_none_and_the_page_is_told_what_it_says() {
    // A failed check ends the process at once: with the page waiting for an answer, stopping the
    // engine after a panic does not come back.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}");
        std::process::exit(1);
    }));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    // The same server answers on another address of the loopback range, which is another host,
    // so that a second question is asked.
    let other = TcpListener::bind(("127.0.0.2", port)).expect("the same port on 127.0.0.2");
    thread::spawn(move || serve(listener));
    thread::spawn(move || serve(other));
    let first = format!("http://127.0.0.1:{port}/ask");
    let second = format!("http://127.0.0.2:{port}/ask");
    let third = format!("http://localhost:{port}/ask");

    let profile = tempfile::tempdir().expect("a folder for the profile");
    processes::as_asked();
    let engine = Engine::new(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&first).unwrap(),
    )
    .expect("the engine starts");
    // The engine's own source of positions answers with a test position if it is ever reached.
    engine.arm_the_engines_own_source();
    let mut window = Window::new(engine, profile.path());
    window.until("the first page", |w| w.engine.page().loads >= 1);
    window.wait(500);
    assert!(
        window.engine.place().is_none(),
        "a new profile has no place"
    );

    // 1. No place (LQ2): the question says so, and says what an allowing answer will do.
    window.click_for_the_question();
    let question = window.permissions.question().expect("the question");
    assert_eq!(question.label, "Use your location?");
    assert_eq!(
        window.lines(),
        [
            format!("127.0.0.1:{port} wants to know your location."),
            NONE_LINE.to_owned()
        ]
    );
    assert!(!window.engine.told_no_place(), "nothing was told yet");
    assert_eq!(window.title(), "ready", "the page has not been answered");

    // "Allow this time": the page is told that no position is available (error 2, LP5), and
    // the engine says that it was told so, which is what the label stands on (LQ3).
    window.allow_this_time();
    window.until("the page's answer", |w| w.title() == "error:2");
    window.until("the label", |w| w.engine.told_no_place());
    assert_eq!(
        window.row(),
        Some(RowState::Remembered(Remembered::Once)),
        "the panel has the row, with its line and button for the place"
    );

    // 2. The person goes to Settings in the page's own tab (the label's button does it), chooses
    // a place, and goes Back (LQ3, LT4). Settings stands in front of the same document for a
    // while: "Allow this time" lasts through it. The label is gone as soon as a place is
    // chosen, and the page that asks again after a click is told the place, with no second
    // question.
    window.covered = true;
    window.wait(300);
    assert_eq!(
        window.row(),
        Some(RowState::Remembered(Remembered::Once)),
        "Settings in front of the page ended \"Allow this time\""
    );
    let tampere = Place::from_list("Tampere, Finland", 61.4978, 23.761);
    window.choose(Some(tampere));
    assert!(!window.engine.told_no_place(), "the label is gone");
    window.covered = false;
    window.wait(300);
    assert_eq!(
        window.row(),
        Some(RowState::Remembered(Remembered::Once)),
        "Back ended \"Allow this time\""
    );
    window.click();
    window.until("the page's answer", |w| {
        w.title() == "told:61.4978,23.761,10000"
    });
    assert!(window.permissions.question().is_none(), "a second question");
    assert!(!window.engine.told_no_place());

    // 3. Another site, with the place chosen (LQ1): the second line names the place, and "Allow
    // this time" gives the page that place.
    window.load(&second);
    window.click_for_the_question();
    assert_eq!(
        window.lines(),
        [
            format!("127.0.0.2:{port} wants to know your location."),
            "It will be told the place you chose: Tampere, Finland. You can change the place in \
             Settings."
                .to_owned()
        ]
    );
    window.allow_this_time();
    window.until("the page's answer", |w| {
        w.title() == "told:61.4978,23.761,10000"
    });
    assert!(!window.engine.told_no_place());

    // 4. The place changes while a question is open (LQ1): the line changes with it, a typed
    // place is shown with its numbers named, and the page is given the place that stands when
    // the answer is pressed.
    window.load(&third);
    window.click_for_the_question();
    assert!(window.lines()[1].contains("Tampere, Finland"));
    window.choose(Some(Place::typed("61.498, 23.761", 61.498, 23.761, 3)));
    assert_eq!(
        window.lines()[1],
        "It will be told the place you chose: latitude 61.498, longitude 23.761. You can change \
         the place in Settings."
    );
    window.allow_this_time();
    window.until("the page's answer", |w| {
        w.title() == "told:61.498,23.761,100"
    });

    // 5. The place is removed while the page is allowed: a page that asks again is told that no
    // position is available, and the label stands again (LQ3).
    window.choose(None);
    window.click();
    window.until("the page's answer", |w| w.title() == "error:2");
    window.until("the label", |w| w.engine.told_no_place());
    // A new document has been told nothing yet.
    window.load(&first);
    assert!(!window.engine.told_no_place());

    // 6. The engine's own source was never reached (LT2).
    assert!(
        !window.title().contains(ENGINES_OWN),
        "a page was told the position of the engine's own source"
    );
    eprintln!("ok: the question for the location and the page's answers");
}
