// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of permission questions (issue #322, section 14.2 to 14.4 of
//! `docs/design/ux/permission-prompts.md`): a page asks for notifications, from a server of its
//! own on the loopback address.
//!
//! * With no click on the page, the request is refused quietly, and the panel has the row "asked,
//!   not answered".
//! * After a click, the question appears, with the label beside the site button, and the page's
//!   own title says what answer it got. A click on "Allow this time" a fifth of a second after the
//!   question appeared changes nothing; one later allows (rule PQ10).
//! * Each of the three answers does what rule PA says: "Block" is refused again at once, with the
//!   label "Notifications blocked"; "Allow this time" is allowed again in the same tab and writes
//!   nothing; "Always allow" is allowed again after the window is started again from the same
//!   profile folder, and "Remove" in the panel forgets it, also in the file.
//!
//! What the window does with the engine is done here by the same code (`Held::step`,
//! `Permissions`, `Loaded`): only the drawing and the keys are not.
//!
//! The engine can be started once in a process, so this is one test. Starting the window again is
//! done as the window does at its start: the profile folder is read again, and a `Permissions`
//! takes what it holds.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use iced::keyboard::{self, key};
use preck_shell::engine::{Engine, Held, PageButton};
use preck_shell::keys::{Decision, Owner, PageKeys};
use preck_shell::permission::{Answer, Kind, Outcome, Permissions, Pressed, Remembered, RowState};
use preck_shell::settings::profile::Context;
use preck_shell::settings::window::{self, Loaded};
use preck_shell::site_state::Seen;
use url::Url;

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || answer(stream));
    }
}

/// The page: it asks for notifications 800 milliseconds after it loads (`/auto`), or 300
/// milliseconds after a press of the pointer on it (`/click`), and writes the answer it got into
/// its title.
fn page(when: &str) -> String {
    format!(
        "<!doctype html><html><head><title>ready</title></head>\
         <body style=\"margin:0\"><div style=\"width:100vw;height:100vh\"></div><script>\
         function ask() {{ Notification.requestPermission().then(function (r) {{ \
         document.title = 'asked:' + r; }}); }}\
         {when}</script></body></html>"
    )
}

fn answer(mut stream: TcpStream) {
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
    let (status, body) = match path.as_str() {
        "/auto" => ("200 OK", page("setTimeout(ask, 800);")),
        "/click" => (
            "200 OK",
            page("document.addEventListener('mousedown', function () { setTimeout(ask, 300); });"),
        ),
        // Asks 300 milliseconds after a key goes down on it (issue #331).
        "/key" => (
            "200 OK",
            page("document.addEventListener('keydown', function () { setTimeout(ask, 300); });"),
        ),
        _ => ("404 Not Found", String::new()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The window, as far as permissions go.
struct Window {
    engine: Engine,
    permissions: Permissions,
    held: Held,
    loaded: Loaded,
    context: Context,
    outcomes: Vec<Outcome>,
    /// The folder of the profile, read again by [`Window::start_again`].
    folder: std::path::PathBuf,
    /// The keys that the page was given the press of (`keys.rs`).
    keys: PageKeys,
}

impl Window {
    fn new(engine: Engine, folder: &Path) -> Window {
        let mut window = Window {
            engine,
            permissions: Permissions::new(),
            held: Held::default(),
            loaded: window::load(Some(folder), None, &BTreeSet::new()),
            context: window::context(),
            outcomes: Vec::new(),
            folder: folder.to_owned(),
            keys: PageKeys::default(),
        };
        window.start_again();
        window
    }

    /// The window is started again from the same folder: what lives in memory is gone, and the
    /// profile is read (rule PA8).
    fn start_again(&mut self) {
        self.held.refuse_all();
        self.held = Held::default();
        self.loaded = window::load(Some(&self.folder), None, &BTreeSet::new());
        self.permissions = Permissions::new();
        self.permissions.start(&self.loaded.profile, &self.context);
        self.permissions.keep(&mut self.loaded);
    }

    /// One round of the window's work, as the window's pump does it.
    fn pump(&mut self) {
        self.engine.spin();
        let new_document = self
            .engine
            .take_seen()
            .iter()
            .any(|seen| matches!(seen, Seen::NewDocument));
        let asks = self.engine.take_permission_asks();
        let page = self.engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        let address = page.url.filter(|url| url != "about:blank");
        let step = self.held.step(
            &mut self.permissions,
            address.as_deref(),
            new_document,
            asks,
        );
        self.outcomes.extend(step.outcomes);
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

    /// A click on the page, as the window does it: the permissions hear of it, and so does the
    /// page.
    fn click(&mut self) {
        self.permissions.click_elsewhere();
        self.engine
            .mouse_button(true, PageButton::Left, 100.0, 100.0);
        self.engine
            .mouse_button(false, PageButton::Left, 100.0, 100.0);
    }

    fn asked(&self) -> bool {
        self.permissions.question().is_some()
    }

    /// A press and a release of a key with the keyboard on the page, as the window does it: the
    /// keys code (`keys.rs`) says whether the page has it, and a press that counts is a click on
    /// the page for the permissions (rule PG1).
    fn key(&mut self, pressed: keyboard::Key, code: key::Code) {
        let press = keyboard::Event::KeyPressed {
            key: pressed.clone(),
            modified_key: pressed.clone(),
            physical_key: key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        };
        let release = keyboard::Event::KeyReleased {
            key: pressed.clone(),
            modified_key: pressed,
            physical_key: key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
        };
        for event in [press, release] {
            let owner = Owner {
                profile: &self.loaded.profile,
                escape_has_work: false,
            };
            if let Decision::Deliver { event, activation } = self.keys.decide(&event, &owner, true)
            {
                if activation {
                    self.permissions.click_on_page();
                }
                self.engine.key(event);
            }
        }
    }

    fn row(&self, kind: Kind) -> Option<RowState> {
        self.permissions
            .rows()
            .into_iter()
            .find(|row| row.kind == kind)
            .map(|row| row.state)
    }

    /// An answer is pressed, and what the page asked is given or refused, as the window does.
    fn press(&mut self, answer: Answer) -> Pressed {
        let (pressed, closed) = self.permissions.press(answer);
        if let (Pressed::Answered(given), Some(closed)) = (pressed, closed) {
            self.held
                .answered(&mut self.permissions, &closed, given.allows());
            self.permissions.keep(&mut self.loaded);
        }
        pressed
    }
}

#[test]
fn a_request_with_no_click_is_refused_then_a_click_brings_the_question_and_each_answer_is_kept() {
    // A failed check ends the process at once: with the page waiting for an answer, stopping the
    // engine after a panic does not come back.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}");
        std::process::exit(1);
    }));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || serve(listener));
    let auto = format!("http://127.0.0.1:{port}/auto");
    let click = format!("http://127.0.0.1:{port}/click");

    let profile = tempfile::tempdir().expect("a folder for the profile");
    let engine = Engine::new(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&click).unwrap(),
    )
    .expect("the engine starts");
    let mut window = Window::new(engine, profile.path());
    window.until("the first page", |w| w.engine.page().loads >= 1);
    window.wait(500);

    // 1. A page asks with no click first (rule PG3): refused quietly, no question, and the row of
    // the panel says so.
    window.load(&auto);
    window.until("the page's answer", |w| w.title() == "asked:denied");
    assert!(!window.asked(), "a question with no click on the page");
    assert!(
        window.outcomes.contains(&Outcome::NoGesture),
        "{:?}",
        window.outcomes
    );
    assert_eq!(window.row(Kind::Notifications), Some(RowState::Asked));
    assert_eq!(window.permissions.blocked_label(), None);

    // 2. After a click the question appears (rule PQ13), and the page goes on (rule PQ5).
    window.load(&click);
    window.wait(1_000);
    window.click();
    window.until("the question", |w| w.asked());
    let question = window.permissions.question().expect("the question");
    assert_eq!(question.label, "Show notifications?");
    assert_eq!(
        question.sentence(),
        format!("127.0.0.1:{port} wants to show you notifications.")
    );
    assert_eq!(window.title(), "ready", "the page has not been answered");

    // 3. A click on "Allow this time" in the first half second changes nothing (rule PQ10), and
    // "Block" acts at once.
    let (pressed, closed) = window.permissions.press(Answer::Once);
    assert_eq!((pressed, closed), (Pressed::Dropped, None));
    assert!(window.asked());
    thread::sleep(Duration::from_millis(700));

    // "Allow this time": the page is given what it asked for; nothing is written (rule PA4).
    assert_eq!(window.press(Answer::Once), Pressed::Answered(Answer::Once));
    window.until("the page's answer", |w| w.title() == "asked:granted");
    assert_eq!(
        window.permissions.remembered(Kind::Notifications),
        Some(Remembered::Once)
    );
    assert!(window.loaded.profile.lists.answers.is_empty());
    assert_eq!(
        window.row(Kind::Notifications),
        Some(RowState::Remembered(Remembered::Once))
    );
    // Again in the same tab, with another document of the same site: no question.
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the page's answer", |w| w.title() == "asked:granted");
    assert!(!window.asked());
    assert!(window.loaded.profile.lists.answers.is_empty());
    // After a restart it is a question again.
    window.start_again();
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the question", |w| w.asked());

    // 4. "Block": at once, and refused; remembered, also after a restart (rule PA3); the label
    // stands beside the site button after a click (rule PA6).
    assert_eq!(
        window.press(Answer::Block),
        Pressed::Answered(Answer::Block)
    );
    window.until("the page's answer", |w| w.title() == "asked:denied");
    assert_eq!(window.loaded.profile.lists.answers.len(), 1);
    assert_eq!(window.loaded.profile.lists.answers[0].state, "blocked");
    window.start_again();
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the page's refusal", |w| w.title() == "asked:denied");
    assert!(!window.asked(), "a question after Block");
    assert_eq!(
        window.permissions.blocked_label().as_deref(),
        Some("Notifications blocked")
    );
    assert_eq!(
        window.row(Kind::Notifications),
        Some(RowState::Remembered(Remembered::Block))
    );

    // 5. "Remove" in the panel forgets it, in the file too (rule PL3): the next click brings the
    // question again.
    window.permissions.remove(Kind::Notifications);
    window.permissions.keep(&mut window.loaded);
    assert!(window.loaded.profile.lists.answers.is_empty());
    assert_eq!(window.permissions.blocked_label(), None);
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the question", |w| w.asked());

    // 6. "Always allow": allowed, written with the day of last use, and allowed again after a
    // restart with no question and no click needed for the answer (rules PA5 and PA8).
    thread::sleep(Duration::from_millis(700));
    assert_eq!(
        window.press(Answer::Always),
        Pressed::Answered(Answer::Always)
    );
    window.until("the page's answer", |w| w.title() == "asked:granted");
    let kept = window.loaded.profile.lists.answers.clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].host, format!("127.0.0.1:{port}"));
    assert_eq!(kept[0].what, "Show notifications");
    assert_eq!(kept[0].state, "always allowed");
    assert!(kept[0].last_use.is_some());
    window.start_again();
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the page's answer", |w| w.title() == "asked:granted");
    assert!(!window.asked(), "a question after Always allow");
    assert!(window.outcomes.contains(&Outcome::Allowed));

    // 7. "Remove" on this row, too: after it the page asks again.
    window.permissions.remove(Kind::Notifications);
    window.permissions.keep(&mut window.loaded);
    assert!(window.loaded.profile.lists.answers.is_empty());
    assert_eq!(window.permissions.remembered(Kind::Notifications), None);

    // 8. A key press on the page is a click for the next request, but Escape, and Shift on its
    // own, are not (rule PG1): a page that asks after one of them is refused quietly.
    let keyed = format!("http://127.0.0.1:{port}/key");
    window.load(&keyed);
    window.key(keyboard::Key::Named(key::Named::Escape), key::Code::Escape);
    window.until("the page's answer", |w| w.title() == "asked:denied");
    assert!(!window.asked(), "a question after Escape");
    assert!(
        window.outcomes.contains(&Outcome::NoGesture),
        "{:?}",
        window.outcomes
    );
    window.load(&keyed);
    window.key(
        keyboard::Key::Named(key::Named::Shift),
        key::Code::ShiftLeft,
    );
    window.until("the page's answer", |w| w.title() == "asked:denied");
    assert!(!window.asked(), "a question after Shift on its own");

    // 9. A key press, not a click, brings the question: the page asks 300 milliseconds after a
    // key went down on it (the section on keys of the specification, rule PG1).
    window.load(&keyed);
    window.key(keyboard::Key::Character("a".into()), key::Code::KeyA);
    window.until("the question", |w| w.asked());
    let question = window.permissions.question().expect("the question");
    assert_eq!(question.label, "Show notifications?");
    assert_eq!(window.title(), "ready", "the page has not been answered");
    // The page waits for the answer, so it is given one before the engine is stopped.
    assert_eq!(
        window.press(Answer::Block),
        Pressed::Answered(Answer::Block)
    );
    window.until("the page's answer", |w| w.title() == "asked:denied");
}
