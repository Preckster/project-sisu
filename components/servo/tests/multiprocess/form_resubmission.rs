// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A form is not sent again by itself, with the pages in content processes, which is how the
//! browser runs (issue #926). `form_resubmission.rs` has the rest, in one process.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use servo::{JSValue, LoadStatus, MouseButton, WebView, WebViewBuilder};
use servo_config::opts;
use servo_config::prefs::Preferences;
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready,
};
use crate::{first_page_seen, page_limit};

tests![test_a_form_is_sent_again_only_with_the_button];

/// The title of the page that stands where the answer to a form was.
const NOTICE: &str = "Send the form again?";

const BODY: &str = "item=book";

/// The method, the path and the body of every request, in order.
type Requests = Arc<Mutex<Vec<(String, String, String)>>>;

/// Answers one request and notes it. `/form` has a form that is sent to the address in its
/// query, and `/redirect` answers with 303 to `/page`.
fn answer(stream: TcpStream, requests: &Requests) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut words = line.split(' ');
    let method = words.next().unwrap_or_default().to_owned();
    let target = words.next().unwrap_or_default().to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') &&
            name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    requests.lock().unwrap().push((
        method,
        path.to_owned(),
        String::from_utf8_lossy(&body).into_owned(),
    ));

    let page = match path {
        "/form" => format!(
            "<!DOCTYPE html><title>form</title><form method=post action='/{query}'>\
             <input name=item value=book></form>"
        ),
        "/redirect" => String::new(),
        _ => format!("<!DOCTYPE html><title>{}</title>", &path[1..]),
    };
    let (status, location) = match path {
        "/redirect" => ("303 See Other", "Location: /page\r\n"),
        _ => ("200 OK", ""),
    };
    let _ = write!(
        reader.get_mut(),
        "HTTP/1.1 {status}\r\n{location}Content-Type: text/html\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

fn spin_for(servo_test: &ServoTest, what: &str, done: impl Fn() -> bool) {
    let limit = page_limit(Duration::from_secs(10));
    let start = Instant::now();
    servo_test.spin(move || {
        assert!(start.elapsed() < limit, "gave up waiting for {what}");
        !done()
    });
}

fn spin_a_while(servo_test: &ServoTest) {
    let start = Instant::now();
    servo_test.spin(move || start.elapsed() < Duration::from_secs(2));
}

fn wait_for_page(servo_test: &ServoTest, webview: &WebView, title: &str) {
    spin_for(servo_test, title, || {
        webview.page_title().as_deref() == Some(title) &&
            webview.load_status() == LoadStatus::Complete
    });
    first_page_seen();
}

/// The methods and bodies of the requests for `path`.
fn requests_for(requests: &Requests, path: &str) -> Vec<(String, String)> {
    requests
        .lock()
        .unwrap()
        .iter()
        .filter(|request| request.1 == path)
        .map(|request| (request.0.clone(), request.2.clone()))
        .collect()
}

/// Issue #926: Back to the answer of a form shows the notice, its button sends the same body,
/// and the page that a 303 led to is loaded again with `GET`.
fn test_a_form_is_sent_again_only_with_the_button() {
    let requests = Requests::default();
    let noted = requests.clone();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let noted = noted.clone();
            std::thread::spawn(move || answer(stream, &noted));
        }
    });

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = "none".into();
        // No page of the history is kept, so that going back loads it again.
        preferences.session_history_max_length = 0;
        builder.opts(opts).preferences(preferences)
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url.join("/form?answer").unwrap())
        .build();
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
    let send_and_leave = |answer: &str| {
        wait_for_page(&servo_test, &webview, "form");
        let _ = evaluate_javascript(&servo_test, webview.clone(), "document.forms[0].submit()");
        wait_for_page(&servo_test, &webview, answer);
        webview.load(url.join("/away").unwrap());
        wait_for_page(&servo_test, &webview, "away");
        webview.go_back(1);
    };
    let posted = ("POST".to_owned(), BODY.to_owned());

    send_and_leave("answer");
    wait_for_page(&servo_test, &webview, NOTICE);
    spin_a_while(&servo_test);
    assert_eq!(requests_for(&requests, "/answer"), [posted.clone()]);

    click_at_point(&webview, DevicePoint::new(100., 56.), MouseButton::Primary);
    wait_for_page(&servo_test, &webview, "answer");
    assert_eq!(
        requests_for(&requests, "/answer"),
        [posted.clone(), posted.clone()]
    );

    // The answer's other entries are still that answer's after a reload and the button.
    let run = |script: &str| evaluate_javascript(&servo_test, webview.clone(), script);
    let _ = run("location.hash = 'part'");
    spin_for(&servo_test, "the fragment", || {
        webview
            .url()
            .is_some_and(|url| url.fragment() == Some("part"))
    });
    webview.reload();
    wait_for_page(&servo_test, &webview, NOTICE);
    // The button does not take a press at once.
    spin_a_while(&servo_test);
    click_at_point(&webview, DevicePoint::new(100., 56.), MouseButton::Primary);
    wait_for_page(&servo_test, &webview, "answer");
    let _ = run("window.mark = 'sent'");
    webview.go_back(1);
    spin_for(&servo_test, "the entry before", || webview.can_go_forward());
    spin_a_while(&servo_test);
    assert_eq!(webview.page_title().as_deref(), Some("answer"));
    assert_eq!(run("window.mark"), Ok(JSValue::String("sent".into())));
    assert_eq!(
        requests_for(&requests, "/answer"),
        [posted.clone(), posted.clone(), posted.clone()]
    );

    webview.load(url.join("/form?redirect").unwrap());
    send_and_leave("page");
    wait_for_page(&servo_test, &webview, "page");
    let got = ("GET".to_owned(), String::new());
    assert_eq!(requests_for(&requests, "/page"), [got.clone(), got]);
    assert_eq!(requests_for(&requests, "/redirect"), [posted]);
}
