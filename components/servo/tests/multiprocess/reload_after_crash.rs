// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A reload that is asked for while the page shown for a crash is still loading (issue #1538).
//! What that page says of its own load must not look like the end of the reload.

use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use servo::{LoadStatus, WebView, WebViewBuilder, WebViewDelegate};
use servo_config::opts;
use url::Url;

use crate::common::ServoTest;
use crate::{CONTENT_PROCESS_LIST_VARIABLE, content_processes, kill, spin_for_at_most};

tests![
    test_reload_after_crash_page_has_said_its_load,
    test_reload_while_crash_page_loads,
    test_reload_when_crash_page_is_parsed,
];

/// A server on the loopback address with one page. While `hold` is set it does not answer.
struct Server {
    url: Url,
    hold: Arc<AtomicBool>,
    requests: Arc<AtomicUsize>,
}

impl Server {
    fn new() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("A listener");
        let port = listener.local_addr().expect("The address").port();
        let hold = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicUsize::new(0));
        let (held, seen) = (hold.clone(), requests.clone());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (held, seen) = (held.clone(), seen.clone());
                std::thread::spawn(move || {
                    let mut request = [0; 4096];
                    let length = stream.read(&mut request).unwrap_or(0);
                    if !request[..length].starts_with(b"GET /page ") {
                        return;
                    }
                    seen.fetch_add(1, Ordering::SeqCst);
                    while held.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                          Cache-Control: no-store\r\nConnection: close\r\n\r\n\
                          <!DOCTYPE html><title>page</title>",
                    );
                });
            }
        });
        Self {
            url: Url::parse(&format!("http://127.0.0.1:{port}/page")).expect("A URL"),
            hold,
            requests,
        }
    }
}

#[derive(Default)]
struct Tab {
    crashed: Cell<bool>,
    /// How many pages were asked for: the engine asks the embedder, for its crash page too.
    pages_asked: Cell<usize>,
    status: Cell<Option<LoadStatus>>,
    /// Reload as soon as the page shown for the crash says this.
    reload_at: Cell<Option<LoadStatus>>,
    reloaded: Cell<bool>,
    /// What was said of a load after that reload.
    said: RefCell<Vec<LoadStatus>>,
}

impl WebViewDelegate for Tab {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn load_web_resource(&self, _webview: WebView, load: servo::WebResourceLoad) {
        if load.request().is_for_main_frame {
            self.pages_asked.set(self.pages_asked.get() + 1);
        }
    }

    fn notify_crashed(&self, _webview: WebView, _reason: String, _backtrace: Option<String>) {
        self.crashed.set(true);
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        self.status.set(Some(status));
        if self.reloaded.get() {
            self.said.borrow_mut().push(status);
        } else if self.crashed.get() && self.reload_at.get() == Some(status) {
            self.reloaded.set(true);
            webview.reload();
        }
    }
}

/// A tab with the server's page, whose content process is then killed. The server holds back
/// what is asked from then on.
fn crash(reload_at: Option<LoadStatus>) -> (ServoTest, Server, WebView, Rc<Tab>) {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    let server = Server::new();
    let tab = Rc::new(Tab::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(server.url.clone())
        .delegate(tab.clone())
        .build();
    let loading = tab.clone();
    servo_test.spin(move || loading.status.get() != Some(LoadStatus::Complete));

    server.hold.store(true, Ordering::SeqCst);
    tab.reload_at.set(reload_at);
    kill(
        *content_processes(&list)
            .last()
            .expect("The tab should have a content process"),
    );
    let crashing = tab.clone();
    servo_test.spin(move || !crashing.crashed.get());
    (servo_test, server, webview, tab)
}

/// The reload is asked for and held back: nothing may say that a page has come. Then it is let
/// go, and the load ends.
fn held_back_then_answered(
    servo_test: &ServoTest,
    server: &Server,
    webview: &WebView,
    tab: &Rc<Tab>,
) {
    let requests = server.requests.clone();
    servo_test.spin(move || requests.load(Ordering::SeqCst) < 2);
    spin_for_at_most(servo_test, Duration::from_secs(2), || true);
    let said = tab.said.borrow().clone();
    assert!(
        said.iter().all(|status| *status == LoadStatus::Started),
        "while the reload is held back: {said:?}"
    );
    assert_eq!(webview.load_status(), LoadStatus::Started);

    server.hold.store(false, Ordering::SeqCst);
    let loading = tab.clone();
    servo_test.spin(move || loading.said.borrow().last() != Some(&LoadStatus::Complete));
}

/// What the page shown for the crash said is still on its way when the reload is asked for.
fn test_reload_after_crash_page_has_said_its_load() {
    let (servo_test, server, webview, tab) = crash(None);
    // The page for the crash waits until the embedder has seen its request. Then the engine
    // goes on without the embedder, which is not spun: that page loads.
    let asked = tab.clone();
    servo_test.spin(move || asked.pages_asked.get() < 2);
    std::thread::sleep(Duration::from_secs(3));
    tab.reloaded.set(true);
    webview.reload();
    held_back_then_answered(&servo_test, &server, &webview, &tab);
}

/// The reload reaches the engine while the page shown for the crash is still loading.
fn test_reload_while_crash_page_loads() {
    let (servo_test, server, webview, tab) = crash(Some(LoadStatus::Started));
    let asked = tab.clone();
    servo_test.spin(move || !asked.reloaded.get());
    held_back_then_answered(&servo_test, &server, &webview, &tab);
}

/// The reload is asked for when the page shown for the crash is parsed. The engine then says
/// that the reload starts, so only it can keep back what that page still says.
fn test_reload_when_crash_page_is_parsed() {
    let (servo_test, server, webview, tab) = crash(Some(LoadStatus::HeadParsed));
    let asked = tab.clone();
    servo_test.spin(move || !asked.reloaded.get());
    held_back_then_answered(&servo_test, &server, &webview, &tab);
}
