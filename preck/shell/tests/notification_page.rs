// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of notifications (issue #333, section 15.1 of
//! `docs/design/ux/permission-prompts.md`): a page asks for notifications and then makes one, from
//! a server of its own on the loopback address, and the window is handed the notification only if
//! the page was allowed to show it.
//!
//! * A page that is refused (no click first, or "Block") makes a notification and is told that it
//!   could not: its title says `error`, and the engine hands the window nothing.
//! * A page that is allowed ("Always allow") makes one, and the engine hands the window the
//!   notification with the origin of the page; the window's list of notifications
//!   (`notification.rs`) shows it with the host named, and with the page's words cut to one line.
//! * After the window is started again from the same profile, the page that was allowed makes one
//!   with no click and no question.
//!
//! What the window does with the engine is done here by the same code (`Held::step`,
//! `Permissions`, `Loaded`, `Notifications`): only the drawing is not.
//!
//! The engine can be started once in a process, so this is one test.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

#[path = "support/processes.rs"]
mod processes;

use dpi::PhysicalSize;
use preck_shell::engine::{Engine, Held, PageButton};
use preck_shell::notification::{Incoming, Notifications};
use preck_shell::permission::{Answer, Kind, Permissions, Pressed};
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
/// milliseconds after a press of the pointer on it (`/click`), then makes a notification whether
/// it was allowed or not, and writes into its title what it was told: `asked:granted`,
/// `asked:denied` or, with no click first, `asked:default`; then `shown` when the engine says the
/// notification was shown, or `error` when it says it could not be.
fn page(when: &str) -> String {
    format!(
        "<!doctype html><html><head><title>ready</title></head>\
         <body style=\"margin:0\"><div style=\"width:100vw;height:100vh\"></div><script>\
         var said = [];\
         function say(word) {{ said.push(word); document.title = said.join(' '); }}\
         function ask() {{ Notification.requestPermission().then(function (r) {{ \
         say('asked:' + r); \
         var n = new Notification('Hello from the page', \
         {{ body: 'First line\\nSecond line', tag: 'greeting' }}); \
         n.onshow = function () {{ say('shown'); }}; \
         n.onerror = function () {{ say('error'); }}; }}); }}\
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
        _ => ("404 Not Found", String::new()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The window, as far as permissions and notifications go.
struct Window {
    engine: Engine,
    permissions: Permissions,
    held: Held,
    loaded: Loaded,
    context: Context,
    /// The folder of the profile, read again by [`Window::start_again`].
    folder: std::path::PathBuf,
    /// The window's notifications, and every one that the engine handed over, in order.
    notifications: Notifications,
    received: Vec<Incoming>,
}

impl Window {
    fn new(engine: Engine, folder: &Path) -> Window {
        let mut window = Window {
            engine,
            permissions: Permissions::new(),
            held: Held::default(),
            loaded: window::load(Some(folder), None, &BTreeSet::new()),
            context: window::context(),
            folder: folder.to_owned(),
            notifications: Notifications::new(),
            received: Vec::new(),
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
        self.notifications = Notifications::new();
        self.received.clear();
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
        for incoming in self.engine.take_notifications() {
            self.received.push(incoming.clone());
            self.notifications.add(incoming);
        }
        let page = self.engine.page();
        assert!(page.crashed.is_none(), "{:?}", page.crashed);
        let address = page.url.filter(|url| url != "about:blank");
        self.held.step(
            &mut self.permissions,
            address.as_deref(),
            new_document,
            asks,
        );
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
            "gave up waiting for {what}: title {:?}, received {:?}",
            self.title(),
            self.received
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
}

#[test]
fn a_page_that_was_allowed_shows_a_notification_with_its_origin_and_one_that_was_refused_does_not()
{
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
    let host = format!("127.0.0.1:{port}");

    let profile = tempfile::tempdir().expect("a folder for the profile");
    processes::as_asked();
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

    // 1. A page with no click first is refused quietly (rule PG3), and is told "default", as for a
    // request that nobody answered (rule PQ5). It makes a notification all the same and is told
    // that it could not: nothing reaches the window.
    window.load(&auto);
    window.until("the page's refusal", |w| {
        w.title().contains("asked:default") && w.title().contains("error")
    });
    window.wait(500);
    assert!(window.received.is_empty(), "{:?}", window.received);
    assert!(window.notifications.is_empty());

    // 2. After "Block" the page is refused again, and nothing reaches the window.
    window.load(&click);
    window.wait(1_000);
    window.click();
    window.until("the question", |w| w.permissions.question().is_some());
    thread::sleep(Duration::from_millis(700));
    assert_eq!(
        window.press(Answer::Block),
        Pressed::Answered(Answer::Block)
    );
    window.until("the page's refusal", |w| {
        w.title().contains("asked:denied") && w.title().contains("error")
    });
    window.wait(500);
    assert!(window.received.is_empty(), "{:?}", window.received);
    assert!(window.notifications.is_empty());
    assert!(
        !window.title().contains("shown"),
        "the page was told its notification was shown: {:?}",
        window.title()
    );

    // 3. "Remove" forgets the block; "Always allow" gives the page what it asked for, and its
    // notification reaches the window with the origin of the page.
    window.permissions.remove(Kind::Notifications);
    window.permissions.keep(&mut window.loaded);
    window.load(&click);
    window.wait(500);
    window.click();
    window.until("the question", |w| w.permissions.question().is_some());
    thread::sleep(Duration::from_millis(700));
    assert_eq!(
        window.press(Answer::Always),
        Pressed::Answered(Answer::Always)
    );
    window.until("the notification", |w| !w.received.is_empty());
    window.until("the page's answer", |w| {
        w.title().contains("asked:granted") && w.title().contains("shown")
    });
    assert_eq!(window.received.len(), 1, "{:?}", window.received);
    let first = &window.received[0];
    assert_eq!(first.origin, format!("http://{host}"));
    assert_eq!(first.title, "Hello from the page");
    assert_eq!(first.body, "First line\nSecond line");
    assert_eq!(first.tag, "greeting");
    // The window shows it with the host named, and the page's words on one line.
    let shown = window.notifications.shown().expect("a card is shown");
    assert_eq!(shown.host, host);
    assert_eq!(shown.from_line(), format!("Notification from {host}"));
    assert_eq!(shown.title, "Hello from the page");
    assert_eq!(shown.body, "First line Second line");
    assert_eq!(shown.waiting, 0);
    // Closing the card empties the window of it.
    assert!(window.notifications.close());
    assert!(window.notifications.shown().is_none());

    // 4. After the window is started again from the same profile, the page that was allowed makes
    // a notification with no click and no question, and it reaches the window as before.
    window.start_again();
    window.load(&auto);
    window.until("the notification", |w| !w.received.is_empty());
    window.until("the page's answer", |w| {
        w.title().contains("asked:granted") && w.title().contains("shown")
    });
    assert!(window.permissions.question().is_none(), "a question");
    assert_eq!(window.received.len(), 1, "{:?}", window.received);
    assert_eq!(window.received[0].origin, format!("http://{host}"));
    assert_eq!(
        window.notifications.shown().expect("a card").host,
        host,
        "the card names the host"
    );

    // Last, "Remove" and a refusal, so that no page waits when the engine is stopped.
    window.permissions.remove(Kind::Notifications);
    window.permissions.keep(&mut window.loaded);
}
