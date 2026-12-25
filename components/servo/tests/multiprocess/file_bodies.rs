// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A chosen file as the body of a request, and redirects that cannot be followed (issue #1335).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread;

use preck_broker::trail;
use servo::{EmbedderControl, MouseButton, WebView, WebViewBuilder};
use servo_config::opts;
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready,
};
use crate::{comes_true, wait_for_title};

tests![
    test_a_chosen_file_is_sent_as_a_body_in_one_process,
    test_a_chosen_file_is_sent_as_a_body_in_several_processes,
    test_a_redirect_that_cannot_be_followed_ends_the_load_in_one_process,
    test_a_redirect_that_cannot_be_followed_ends_the_load_in_several_processes,
];

/// The path and the body of each `POST`.
type Posts = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

const PAGE: &str = "<!DOCTYPE html><title>page</title><input type=file id=input \
    style=\"position:fixed;left:0;top:0;width:200px;height:100px\">";

/// Serves the page and the redirects, and writes down what is posted.
fn server() -> (Url, Posts) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let posts = Posts::default();
    let written = posts.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let written = written.clone();
            thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                let mut words = line.split(' ');
                let method = words.next().unwrap_or_default().to_owned();
                let path = words.next().unwrap_or_default().to_owned();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') &&
                        name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; length];
                if reader.read_exact(&mut body).is_err() {
                    return;
                }
                if method == "POST" {
                    written.lock().unwrap().push((path.clone(), body));
                }
                let (status, location, content) = match path.as_str() {
                    "/page" => ("200 OK", None, PAGE),
                    "/keeps-the-method" => ("307 Temporary Redirect", Some("/redirected"), ""),
                    "/loop" => ("302 Found", Some("/loop"), ""),
                    "/bad-location" => ("302 Found", Some("http://["), "not followed"),
                    "/not-http" => ("302 Found", Some("ftp://example.test/"), "not followed"),
                    _ => ("200 OK", None, ""),
                };
                let location = location
                    .map(|location| format!("Location: {location}\r\n"))
                    .unwrap_or_default();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{location}Content-Type: text/html\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{content}",
                    content.len()
                );
            });
        }
    });
    let url = Url::parse(&format!("http://127.0.0.1:{port}/")).expect("an address");
    (url, posts)
}

fn servo_test(multiprocess: bool) -> ServoTest {
    ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    })
}

/// Choose `path` in the file input of the page, as a person does in the picker.
fn choose_file(
    servo_test: &ServoTest,
    webview: &WebView,
    delegate: &WebViewDelegateImpl,
    path: &std::path::Path,
) {
    let shown = delegate.number_of_controls_shown.get();
    // A real click: the picker opens only for a person's action.
    click_at_point(webview, DevicePoint::new(50., 50.), MouseButton::Primary);
    servo_test.spin(|| delegate.number_of_controls_shown.get() == shown);
    let control = delegate.controls_shown.borrow_mut().pop();
    let Some(EmbedderControl::FilePicker(mut picker)) = control else {
        panic!("not a file picker");
    };
    picker.select(&[path.to_owned()]);
    picker.submit();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a name");
    let chosen = format!("input.files.length === 1 && input.files[0].name === '{name}'");
    assert!(comes_true(servo_test, webview, &chosen));
}

/// Each way to send a `Blob` that is a file, the chosen one and a slice of it.
const SEND: &str = r#"
    const file = input.files[0];
    const post = (url, body) => fetch(url, { method: "POST", body });
    const xhr = (url, asynchronous) => new Promise((resolve, reject) => {
        const request = new XMLHttpRequest();
        request.open("POST", url, asynchronous);
        request.onload = resolve;
        request.onerror = reject;
        request.send(file);
        if (!asynchronous) resolve();
    });
    (async () => {
        await post("/fetch", file);
        await post("/slice", file.slice(1, -1));
        await fetch(new Request("/request", { method: "POST", body: file }));
        await xhr("/xhr", true);
        await xhr("/sync-xhr", false);
        await post("/keeps-the-method", file);
        if (!navigator.sendBeacon("/beacon", file)) throw new Error("no beacon");
    })().then(() => window.outcome = "sent", error => window.outcome = `${error}`);
    true
"#;

/// The file is gone when it is to be sent: each request ends in an error.
const SEND_A_FILE_THAT_IS_GONE: &str = r#"
    fetch("/gone", { method: "POST", body: input.files[0] })
        .then(() => window.gone = "answered", error => window.gone = error.name);
    true
"#;

fn a_chosen_file_is_sent_as_a_body(multiprocess: bool) {
    let servo_test = servo_test(multiprocess);
    let (url, posts) = server();
    let directory = tempfile::tempdir().expect("a directory");
    let content: Vec<u8> = (0..40_000u32).map(|index| (index % 251) as u8).collect();
    let chosen = directory.path().join("chosen.bin");
    let gone = directory.path().join("gone.bin");
    std::fs::write(&chosen, &content).expect("a file");
    std::fs::write(&gone, &content).expect("a file");
    trail::keep();

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url.join("/page").expect("a URL"))
        .build();
    assert!(wait_for_title(&servo_test, &webview, "page"));
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
    choose_file(&servo_test, &webview, &delegate, &chosen);
    let started = evaluate_javascript(&servo_test, webview.clone(), SEND);
    assert_eq!(started, Ok(servo::JSValue::Boolean(true)));
    let sent = comes_true(&servo_test, &webview, "window.outcome === 'sent'");
    let outcome = evaluate_javascript(&servo_test, webview.clone(), "`${window.outcome}`");
    assert!(sent, "{outcome:?}");
    // A beacon has no answer to wait for.
    servo_test.spin_for(
        || "the beacon".to_owned(),
        || {
            !posts
                .lock()
                .unwrap()
                .iter()
                .any(|(path, _)| path == "/beacon")
        },
    );

    let posts_so_far = posts.lock().unwrap().clone();
    for path in [
        "/fetch",
        "/request",
        "/xhr",
        "/sync-xhr",
        "/keeps-the-method",
        "/redirected",
        "/beacon",
        "/slice",
    ] {
        let expected = if path == "/slice" {
            &content[1..content.len() - 1]
        } else {
            &content[..]
        };
        let body = posts_so_far.iter().find(|(posted, _)| posted == path);
        assert_eq!(
            body.map(|(_, body)| body.len()),
            Some(expected.len()),
            "{path}"
        );
        assert!(body.is_some_and(|(_, body)| body == expected), "{path}");
    }

    choose_file(&servo_test, &webview, &delegate, &gone);
    std::fs::remove_file(&gone).expect("the file can be removed");
    let started = evaluate_javascript(&servo_test, webview.clone(), SEND_A_FILE_THAT_IS_GONE);
    assert_eq!(started, Ok(servo::JSValue::Boolean(true)));
    assert!(comes_true(
        &servo_test,
        &webview,
        "window.gone === 'TypeError'"
    ));
    assert_eq!(trail::refusals(), Vec::<String>::new());
}

fn test_a_chosen_file_is_sent_as_a_body_in_one_process() {
    a_chosen_file_is_sent_as_a_body(false);
}

fn test_a_chosen_file_is_sent_as_a_body_in_several_processes() {
    a_chosen_file_is_sent_as_a_body(true);
}

/// What the script is told of each redirect that cannot be followed.
const ASK: &str = r#"
    const paths = ["/loop", "/bad-location", "/not-http"];
    const xhr = path => new Promise(resolve => {
        const request = new XMLHttpRequest();
        request.open("GET", path);
        request.onload = () => resolve("answered");
        request.onerror = () => resolve("error");
        request.send();
    });
    Promise.all(paths.flatMap(path => [
        fetch(path).then(() => "answered", () => "error"),
        xhr(path),
    ])).then(told => window.told = told.join());
    true
"#;

fn a_redirect_that_cannot_be_followed_ends_the_load(multiprocess: bool) {
    let servo_test = servo_test(multiprocess);
    let (url, _posts) = server();
    trail::keep();

    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .url(url.join("/page").expect("a URL"))
        .build();
    assert!(wait_for_title(&servo_test, &webview, "page"));
    let started = evaluate_javascript(&servo_test, webview.clone(), ASK);
    assert_eq!(started, Ok(servo::JSValue::Boolean(true)));
    assert!(comes_true(
        &servo_test,
        &webview,
        "window.told === 'error,error,error,error,error,error'"
    ));

    for path in ["/loop", "/bad-location", "/not-http"] {
        webview.load(url.join("/page").expect("a URL"));
        assert!(wait_for_title(&servo_test, &webview, "page"), "{path}");
        webview.load(url.join(path).expect("a URL"));
        assert!(
            wait_for_title(&servo_test, &webview, "Error loading page"),
            "{path}"
        );
    }
    assert_eq!(trail::refusals(), Vec::<String>::new());
}

fn test_a_redirect_that_cannot_be_followed_ends_the_load_in_one_process() {
    a_redirect_that_cannot_be_followed_ends_the_load(false);
}

fn test_a_redirect_that_cannot_be_followed_ends_the_load_in_several_processes() {
    a_redirect_that_cannot_be_followed_ends_the_load(true);
}
