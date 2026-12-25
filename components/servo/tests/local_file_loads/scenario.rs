// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who may open a local file (issue #1356): a web page's link, frame and script do not, and a
//! local file's do, as in Chrome and Firefox. The test with one process and the test with several
//! both run this.

use std::cell::RefCell;
use std::rc::Rc;

use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::{
    ConsoleLogLevel, CreateNewWebViewRequest, JSValue, LoadStatus, MouseButton, RenderingContext,
    WebView, WebViewBuilder, WebViewDelegate,
};
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{ServoTest, click_at_point, evaluate_javascript};

struct Delegate {
    rendering_context: Rc<dyn RenderingContext>,
    opened: RefCell<Vec<WebView>>,
    console: RefCell<Vec<String>>,
}

impl Delegate {
    fn refusals(&self) -> usize {
        self.console
            .borrow()
            .iter()
            .filter(|message| message.contains("Not allowed to load local resource"))
            .count()
    }
}

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn request_create_new(&self, parent_webview: WebView, request: CreateNewWebViewRequest) {
        let webview = request
            .builder(self.rendering_context.clone())
            .delegate(parent_webview.delegate())
            .build();
        self.opened.borrow_mut().push(webview);
    }

    fn show_console_message(&self, _: WebView, _: ConsoleLogLevel, message: String) {
        self.console.borrow_mut().push(message);
    }
}

fn open(servo_test: &ServoTest, delegate: &Rc<Delegate>, url: Url) -> WebView {
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(delegate.clone())
        .build();
    servo_test.spin_for(
        || "the page to load".to_owned(),
        || webview.load_status() != LoadStatus::Complete,
    );
    webview
}

/// Wait until `script` answers `true` in the page of `webview`.
fn wait_until(servo_test: &ServoTest, webview: &WebView, script: &str) {
    servo_test.spin_for(
        || format!("`{script}` to be true"),
        || evaluate_javascript(servo_test, webview.clone(), script) != Ok(JSValue::Boolean(true)),
    );
}

/// A click with the middle button on the link at the top left of the page.
fn middle_click_the_link(servo_test: &ServoTest, webview: &WebView) {
    // A picture of the page is taken once it is laid out, and a click then finds the link.
    let pictured = Rc::new(RefCell::new(false));
    webview.take_screenshot(None, {
        let pictured = pictured.clone();
        move |result| *pictured.borrow_mut() = result.is_ok()
    });
    servo_test.spin_for(
        || "a picture of the page".to_owned(),
        || !*pictured.borrow(),
    );
    click_at_point(
        webview,
        DevicePoint::new(50.0, 20.0),
        MouseButton::Auxiliary,
    );
}

const LINK: &str = "<a style='display:block;width:200px;height:40px'";

pub fn only_a_local_file_opens_a_local_file(servo_test: ServoTest) {
    let directory = tempfile::tempdir().expect("a directory for the files");
    let write = |name: &str, text: &str| {
        let path = directory.path().join(name);
        std::fs::write(&path, text).expect("a file");
        Url::from_file_path(path).expect("the address of a file")
    };
    let framed = write("b.html", "<script>parent.postMessage('b', '*')</script>");
    let in_blank = write("c.html", "<script>parent.postMessage('c', '*')</script>");
    let next = write("d.html", "<title>the next file</title>");
    let linked = write("e.html", "<title>the linked file</title>");
    let file = write(
        "a.html",
        &format!(
            "<!DOCTYPE html><title>a file</title><body style='margin:0'>\
             {LINK} href='{linked}'>a file</a>\
             <script>window.heard = ''; onmessage = event => heard += event.data;</script>\
             <iframe src='{framed}'></iframe><iframe></iframe>"
        ),
    );

    let body = format!(
        "<!DOCTYPE html><title>web</title><body style='margin:0'>\
         {LINK} href='{linked}'>a file</a>\
         <script>window.loads = 0;</script>\
         <iframe src='{framed}' onload='loads++'></iframe>"
    );
    let (server, url) = make_server(
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response.headers_mut().insert(
                http::header::CONTENT_TYPE,
                http::header::HeaderValue::from_static("text/html"),
            );
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let delegate = Rc::new(Delegate {
        rendering_context: servo_test.rendering_context.clone(),
        opened: RefCell::new(Vec::new()),
        console: RefCell::new(Vec::new()),
    });
    let refused = |count: usize| {
        servo_test.spin_for(
            || format!("refusal {count} in the console"),
            || delegate.refusals() < count,
        );
    };

    // A web page: its frame's first load, a later one, its script and its link.
    let web = open(&servo_test, &delegate, url.as_url().clone());
    let blank = "loads >= 1 && frames[0].location.href === 'about:blank'";
    wait_until(&servo_test, &web, blank);
    refused(1);
    let _ = evaluate_javascript(
        &servo_test,
        web.clone(),
        format!("document.querySelector('iframe').src = '{in_blank}'"),
    );
    refused(2);
    let _ = evaluate_javascript(
        &servo_test,
        web.clone(),
        format!("location.href = '{next}'"),
    );
    refused(3);
    middle_click_the_link(&servo_test, &web);
    refused(4);
    // What would open a new tab opens none: `window.open`, a link and a form.
    assert_eq!(
        evaluate_javascript(
            &servo_test,
            web.clone(),
            format!("window.open('{next}') === null"),
        ),
        Ok(JSValue::Boolean(true))
    );
    refused(5);
    let _ = evaluate_javascript(
        &servo_test,
        web.clone(),
        "const link = document.querySelector('a'); link.target = '_blank'; link.click()",
    );
    refused(6);
    let _ = evaluate_javascript(
        &servo_test,
        web.clone(),
        format!(
            "const form = document.body.appendChild(document.createElement('form')); \
             form.action = '{next}'; form.target = '_blank'; form.submit()"
        ),
    );
    refused(7);
    wait_until(&servo_test, &web, "document.title === 'web'");
    wait_until(&servo_test, &web, blank);
    assert!(delegate.opened.borrow().is_empty());
    // All web views share one rendering context, where a click goes to whichever of the shown
    // ones is on top, and their order is not that of opening. Only the clicked one stays shown.
    web.hide();

    // A local file, which the person opens: what it asks for goes.
    let local = open(&servo_test, &delegate, file);
    wait_until(&servo_test, &local, "heard === 'b'");
    // A script of its `about:blank` frame opens a file in a tab with no opener, whose own origin
    // is nobody's: what counts is who asks.
    let _ = evaluate_javascript(
        &servo_test,
        local.clone(),
        format!(
            "const script = frames[1].document.createElement('script'); \
             script.text = \"window.open('{linked}', '_blank', 'noopener')\"; \
             frames[1].document.body.appendChild(script)"
        ),
    );
    servo_test.spin_for(
        || "a tab with no opener".to_owned(),
        || delegate.opened.borrow().is_empty(),
    );
    let unopened = delegate.opened.borrow()[0].clone();
    wait_until(
        &servo_test,
        &unopened,
        "document.title === 'the linked file'",
    );
    unopened.hide();
    // An `about:blank` frame is its maker's, and so what it may open is.
    let _ = evaluate_javascript(
        &servo_test,
        local.clone(),
        format!("frames[1].eval(\"location.href = '{in_blank}'\")"),
    );
    wait_until(&servo_test, &local, "heard === 'bc'");
    middle_click_the_link(&servo_test, &local);
    servo_test.spin_for(
        || "a new tab".to_owned(),
        || delegate.opened.borrow().len() < 2,
    );
    let opened = delegate.opened.borrow()[1].clone();
    wait_until(&servo_test, &opened, "document.title === 'the linked file'");
    let _ = evaluate_javascript(
        &servo_test,
        local.clone(),
        format!("location.href = '{next}'"),
    );
    wait_until(&servo_test, &local, "document.title === 'the next file'");
    assert_eq!(delegate.refusals(), 7);
    // An opened view holds the delegate and Servo, and the delegate holds it: without this Servo
    // is never shut down, and the process crashes as it ends.
    delegate.opened.borrow_mut().clear();

    let _ = server.close();
}
