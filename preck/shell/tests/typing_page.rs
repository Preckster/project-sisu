// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of typing (issue #331): a page with a text field, from a server of its own on the
//! loopback address, is typed into with the same code that the window uses to decide which key
//! presses go to the page (`preck_shell::keys`) and to make the engine's key from Iced's.
//!
//! * Letters, a capital, Space and Backspace are typed into the field, and the page reads the
//!   value back and writes it into its title.
//! * A key that the table of commands owns (`docs/design/ux/commands.md`: F6, Ctrl+L, Alt+D,
//!   Alt+Left, Alt+Right, F5, Ctrl+R, Tab, Shift+Tab, Ctrl+,) does not reach the page, and neither
//!   does its release: the page counts every key that went down on it and every key that came
//!   up, and the counts are those of the keys it was given.
//! * Enter, Space and Escape are the page's; Escape is the window's only while it has something
//!   to do (the address field was edited). Ctrl+Shift+L is not Ctrl+L, so the page has it.
//!
//! The engine can be started once in a process, so this is one test.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

#[path = "support/processes.rs"]
mod processes;

use dpi::PhysicalSize;
use iced::keyboard::{self, key};
use preck_shell::engine::{Engine, PageButton};
use preck_shell::keys::{Decision, Owner, PageKeys};
use preck_shell::settings::profile::Profile;
use preck_shell::settings::window;
use url::Url;

/// The page: a field, and a title that says what the field holds, which keys went down on the
/// page (their `key`, in order) and how many came up.
const PAGE: &str = "<!doctype html><html><head><title>ready</title></head>\
    <body style=\"margin:0\">\
    <input id=\"f\" autocomplete=\"off\" style=\"position:absolute;left:10px;top:10px;\
    width:300px;height:30px;font-size:20px\">\
    <script>\
    var keys = [], ups = 0, f = document.getElementById('f');\
    function show() { document.title = 'value=' + f.value + '|keys=' + keys.join(',') + \
    '|ups=' + ups; }\
    document.addEventListener('keydown', function (e) { \
    keys.push(e.key === ' ' ? 'Space' : e.key); show(); });\
    document.addEventListener('keyup', function () { ups += 1; show(); });\
    f.addEventListener('input', show);\
    </script></body></html>";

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
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
        PAGE.len()
    );
}

/// The window, as far as keys go.
struct Window {
    engine: Engine,
    keys: PageKeys,
    profile: Profile,
    /// Whether Escape has something to do for the window (the address field was edited).
    escape_has_work: bool,
    /// How many presses and releases the page was given.
    given_down: usize,
    given_up: usize,
}

impl Window {
    fn pump(&self) {
        self.engine.spin();
        let page = self.engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
    }

    fn wait(&self, milliseconds: u64) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(milliseconds) {
            self.pump();
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn title(&self) -> String {
        self.engine.page().title.unwrap_or_default()
    }

    fn until(&self, what: &str, done: impl Fn(&Window) -> bool) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(60) {
            self.pump();
            if done(self) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("gave up waiting for {what}: title {:?}", self.title());
    }

    /// What the page wrote into its title: the value of the field, the keys that went down, and
    /// how many came up.
    fn page_says(&self) -> (String, String, usize) {
        let title = self.title();
        let mut parts = title.splitn(3, '|');
        let value = parts
            .next()
            .unwrap_or_default()
            .trim_start_matches("value=");
        let keys = parts.next().unwrap_or_default().trim_start_matches("keys=");
        let ups = parts
            .next()
            .unwrap_or_default()
            .trim_start_matches("ups=")
            .parse()
            .unwrap_or(0);
        (value.to_owned(), keys.to_owned(), ups)
    }

    /// A key goes down and comes up, as Iced reports it. Whether the page was given it is
    /// answered, as the window's own code decided.
    fn press(
        &mut self,
        key: keyboard::Key,
        modified: keyboard::Key,
        code: key::Code,
        modifiers: keyboard::Modifiers,
    ) -> bool {
        let press = keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: modified.clone(),
            physical_key: key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        let release = keyboard::Event::KeyReleased {
            key,
            modified_key: modified,
            physical_key: key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers,
        };
        let mut delivered = false;
        for event in [press, release] {
            let owner = Owner {
                profile: &self.profile,
                escape_has_work: self.escape_has_work,
            };
            if let Decision::Deliver { event, .. } = self.keys.decide(&event, &owner, true) {
                if event.event.state == servo::KeyState::Down {
                    self.given_down += 1;
                    delivered = true;
                } else {
                    self.given_up += 1;
                }
                self.engine.key(event);
            }
        }
        delivered
    }

    fn character(&mut self, text: &str, code: key::Code) -> bool {
        let key = keyboard::Key::Character(text.into());
        self.press(key.clone(), key, code, keyboard::Modifiers::empty())
    }

    fn named(
        &mut self,
        named: key::Named,
        code: key::Code,
        modifiers: keyboard::Modifiers,
    ) -> bool {
        let key = keyboard::Key::Named(named);
        self.press(key.clone(), key, code, modifiers)
    }
}

#[test]
fn text_is_typed_into_a_field_and_a_key_of_the_table_does_not_reach_the_page() {
    // A failed check ends the process at once: stopping the engine after a panic can wait for
    // a page for ever.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}");
        std::process::exit(1);
    }));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || serve(listener));
    let address = format!("http://127.0.0.1:{port}/");

    processes::as_asked();
    let engine = Engine::new(
        || {},
        PhysicalSize::new(800, 600),
        1.0,
        Url::parse(&address).unwrap(),
    )
    .expect("the engine starts");
    let mut window = Window {
        engine,
        keys: PageKeys::default(),
        profile: Profile::new(&window::context()),
        escape_has_work: false,
        given_down: 0,
        given_up: 0,
    };
    window.until("the page", |w| w.engine.page().loads >= 1);
    window.wait(500);

    // The field has the keyboard after a click on it, as for a person.
    window
        .engine
        .mouse_button(true, PageButton::Left, 100.0, 25.0);
    window
        .engine
        .mouse_button(false, PageButton::Left, 100.0, 25.0);
    window.wait(300);

    // 1. Letters are typed, and the page reads the value back.
    for (letter, code) in [
        ("h", key::Code::KeyH),
        ("e", key::Code::KeyE),
        ("l", key::Code::KeyL),
        ("l", key::Code::KeyL),
        ("o", key::Code::KeyO),
    ] {
        assert!(window.character(letter, code), "{letter} is the page's");
    }
    window.until("the word", |w| w.page_says().0 == "hello");
    assert_eq!(window.page_says().1, "h,e,l,l,o");

    // 2. Space is a space, a capital letter is a capital, and Backspace takes one away.
    assert!(window.named(
        key::Named::Space,
        key::Code::Space,
        keyboard::Modifiers::empty()
    ));
    assert!(window.press(
        keyboard::Key::Character("w".into()),
        keyboard::Key::Character("W".into()),
        key::Code::KeyW,
        keyboard::Modifiers::SHIFT,
    ));
    window.until("the capital", |w| w.page_says().0 == "hello W");
    assert!(window.named(
        key::Named::Backspace,
        key::Code::Backspace,
        keyboard::Modifiers::empty()
    ));
    window.until("the letter taken away", |w| w.page_says().0 == "hello ");
    assert_eq!(window.page_says().1, "h,e,l,l,o,Space,W,Backspace");

    // 3. The keys of the table are the window's: none of them reaches the page, and neither does
    // its release. The page's own count of keys that went down does not change.
    let none = keyboard::Modifiers::empty();
    let ctrl = keyboard::Modifiers::CTRL;
    let alt = keyboard::Modifiers::ALT;
    let shift = keyboard::Modifiers::SHIFT;
    let before = window.page_says();
    assert!(!window.named(key::Named::F6, key::Code::F6, none), "F6");
    assert!(!window.named(key::Named::F5, key::Code::F5, none), "F5");
    assert!(!window.named(key::Named::Tab, key::Code::Tab, none), "Tab");
    assert!(
        !window.named(key::Named::Tab, key::Code::Tab, shift),
        "Shift+Tab"
    );
    assert!(
        !window.named(key::Named::ArrowLeft, key::Code::ArrowLeft, alt),
        "Alt+Left"
    );
    assert!(
        !window.named(key::Named::ArrowRight, key::Code::ArrowRight, alt),
        "Alt+Right"
    );
    for (letter, code, modifiers, name) in [
        ("l", key::Code::KeyL, ctrl, "Ctrl+L"),
        ("d", key::Code::KeyD, alt, "Alt+D"),
        ("r", key::Code::KeyR, ctrl, "Ctrl+R"),
        (",", key::Code::Comma, ctrl, "Ctrl+,"),
    ] {
        let key = keyboard::Key::Character(letter.into());
        assert!(!window.press(key.clone(), key, code, modifiers), "{name}");
    }
    window.wait(500);
    assert_eq!(
        window.page_says(),
        before,
        "the page saw a key that is the window's"
    );

    // The page is still listening: a letter now reaches it, after nothing of the above.
    assert!(window.character("x", key::Code::KeyX));
    window.until("the letter", |w| w.page_says().0 == "hello x");
    assert_eq!(window.page_says().1, "h,e,l,l,o,Space,W,Backspace,x");

    // 4. Enter and Escape are the page's; Escape is the window's while it has work to do.
    // Ctrl+Shift+L is not Ctrl+L, and the page has it.
    assert!(window.named(key::Named::Enter, key::Code::Enter, none));
    assert!(window.named(key::Named::Escape, key::Code::Escape, none));
    window.escape_has_work = true;
    assert!(
        !window.named(key::Named::Escape, key::Code::Escape, none),
        "Escape puts the address back"
    );
    window.escape_has_work = false;
    assert!(window.press(
        keyboard::Key::Character("l".into()),
        keyboard::Key::Character("L".into()),
        key::Code::KeyL,
        ctrl | shift,
    ));
    window.until("the last keys", |w| {
        w.page_says().1 == "h,e,l,l,o,Space,W,Backspace,x,Enter,Escape,L"
    });

    // 5. Every key that went down on the page came up on it, and no key that the window kept did.
    let (_, keys, _) = window.page_says();
    assert_eq!(keys.split(',').count(), window.given_down);
    window.until("the releases", |w| w.page_says().2 == w.given_up);
    assert_eq!(window.given_up, window.given_down);
}
