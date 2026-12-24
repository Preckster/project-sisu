/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 * Copyright (c) Preck.Dev */

//! A form is sent once: nothing sends it again without the person asking (issue #926).
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use servo::{JSValue, LoadStatus, MouseButton, WebView, WebViewBuilder};
use servo_config::prefs::Preferences;
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready,
};

/// The title of the page that stands where the answer to a form was.
const NOTICE: &str = "Send the form again?";

const BODY: &str = "item=book&count=1";

/// The method, the path and the body of every request, in order.
type Requests = Arc<Mutex<Vec<(String, String, String)>>>;

/// Answers one request and notes it. `/form` has a form that is sent to the address in its
/// query. `/answer` is its answer and `/slow` an answer that takes a while. `/moved`, `/found`
/// and `/redirect` answer with 301, 302 and 303 to `/page`, and `/chain` with 303 to `/kept`,
/// which answers with 307 to `/page`. `/holder` holds `/form` in an `<iframe>`.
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

    let redirect = match path {
        "/moved" => Some(("301 Moved Permanently", "/page")),
        "/found" => Some(("302 Found", "/page")),
        "/redirect" => Some(("303 See Other", "/page")),
        "/chain" => Some(("303 See Other", "/kept")),
        "/kept" => Some(("307 Temporary Redirect", "/page")),
        _ => None,
    };
    if path == "/slow" {
        std::thread::sleep(Duration::from_secs(3));
    }
    let page = match path {
        "/form" => format!(
            "<!DOCTYPE html><title>form</title><form method=post action='/{query}'>\
             <input name=item value=book><input name=count value=1></form>"
        ),
        "/holder" => "<!DOCTYPE html><title>holder</title>\
                      <iframe src='/form?answer' width=600 height=400 \
                      style='border:0;position:fixed;left:0;top:0'></iframe>"
            .to_owned(),
        _ if redirect.is_some() => String::new(),
        _ => format!("<!DOCTYPE html><title>{}</title>", &path[1..]),
    };
    let (status, location) = match redirect {
        Some((status, to)) => (status, format!("Location: {to}\r\n")),
        None => ("200 OK", String::new()),
    };
    let _ = write!(
        reader.get_mut(),
        "HTTP/1.1 {status}\r\n{location}Content-Type: text/html\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

/// The server of this test. It goes on until the test ends.
fn form_server() -> (Url, Requests) {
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
    (url, requests)
}

/// With `kept` 0 no page of the history is kept, so that going back loads it again.
fn servo_test(kept: i64) -> ServoTest {
    ServoTest::new_with_builder(move |builder| {
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.session_history_max_length = kept;
        builder.preferences(preferences)
    })
}

fn spin_for(servo_test: &ServoTest, what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    servo_test.spin(move || {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "gave up waiting for {what}"
        );
        !done()
    });
}

/// Give what must not happen the time to happen.
fn spin_a_while(servo_test: &ServoTest) {
    let start = Instant::now();
    servo_test.spin(move || start.elapsed() < Duration::from_secs(2));
}

struct Tab {
    servo_test: Rc<ServoTest>,
    webview: WebView,
    url: Url,
    requests: Requests,
}

impl Tab {
    fn showing(path: &str, kept: i64) -> Self {
        Self::showing_in(Rc::new(servo_test(kept)), path)
    }

    /// A process can start Servo once: a test with more than one tab gives it to each.
    fn showing_in(servo_test: Rc<ServoTest>, path: &str) -> Self {
        let (url, requests) = form_server();
        let delegate = Rc::new(WebViewDelegateImpl::default());
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .delegate(delegate.clone())
            .url(url.join(path).unwrap())
            .build();
        show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
        let tab = Tab {
            servo_test,
            webview,
            url,
            requests,
        };
        tab.wait_for(path.trim_start_matches('/').split('?').next().unwrap());
        tab
    }

    fn wait_for(&self, title: &str) {
        spin_for(&self.servo_test, title, || {
            self.webview.page_title().as_deref() == Some(title) &&
                self.webview.load_status() == LoadStatus::Complete
        });
    }

    fn run(&self, script: &str) -> Option<JSValue> {
        evaluate_javascript(&self.servo_test, self.webview.clone(), script).ok()
    }

    fn load(&self, path: &str) {
        self.webview.load(self.url.join(path).unwrap());
    }

    /// The methods of the requests for `path`.
    fn methods(&self, path: &str) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request.1 == path)
            .map(|request| request.0.clone())
            .collect()
    }

    /// The bodies of the forms that arrived, anywhere.
    fn sent(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request.0 == "POST")
            .map(|request| request.2.clone())
            .collect()
    }

    /// The notice is shown, and the server has had the form once.
    fn assert_notice(&self, what: &str) {
        spin_for(&self.servo_test, what, || {
            self.webview.page_title().as_deref() == Some(NOTICE) || self.sent().len() > 1
        });
        spin_a_while(&self.servo_test);
        assert_eq!(self.sent(), [BODY], "{what}");
        self.wait_for(NOTICE);
    }

    /// Click where the button of the notice is, as a person does.
    fn press_the_button(&self) {
        // Give the notice the time to be drawn, so that the click finds the button.
        spin_a_while(&self.servo_test);
        click_at_point(
            &self.webview,
            DevicePoint::new(100., 56.),
            MouseButton::Primary,
        );
    }

    /// `/form`, the form sent, then `/away`.
    fn send_the_form_and_leave(kept: i64) -> Self {
        let tab = Tab::showing("/form?answer", kept);
        tab.run("document.forms[0].submit()");
        tab.wait_for("answer");
        tab.load("/away");
        tab.wait_for("away");
        tab
    }
}

#[test]
fn test_back_shows_a_notice_and_its_button_sends_the_form() {
    let tab = Tab::send_the_form_and_leave(0);

    tab.webview.go_back(1);
    tab.assert_notice("Back");
    assert_eq!(tab.webview.url(), Some(tab.url.join("/answer").unwrap()));

    // A script has no way to press the button.
    tab.run("document.querySelector('button').click()");
    spin_a_while(&tab.servo_test);
    assert_eq!(tab.sent(), [BODY], "a script's click");

    tab.press_the_button();
    tab.wait_for("answer");
    assert_eq!(tab.sent(), [BODY, BODY], "the button");
    // The answer took the place of the notice.
    assert_eq!(tab.run("history.length"), Some(JSValue::Number(3.)));
    assert!(tab.webview.can_go_forward());

    // And what was sent with the button is not sent again by itself either.
    tab.webview.go_forward(1);
    tab.wait_for("away");
    tab.webview.go_back(1);
    tab.wait_for(NOTICE);
    spin_a_while(&tab.servo_test);
    assert_eq!(tab.sent(), [BODY, BODY]);
}

#[test]
fn test_no_way_through_the_history_sends_a_form_again() {
    let tab = Tab::send_the_form_and_leave(0);

    tab.run("history.back()");
    tab.assert_notice("history.back()");
    tab.webview.reload();
    tab.assert_notice("Reload of the notice");
    tab.webview.go_back(1);
    tab.wait_for("form");
    tab.webview.go_forward(1);
    tab.assert_notice("Forward");
}

#[test]
fn test_reload_of_an_answer_does_not_send_the_form_again() {
    let servo_test = Rc::new(servo_test(20));
    for way in ["", "location.reload()", "history.go(0)"] {
        let tab = Tab::showing_in(servo_test.clone(), "/form?answer");
        tab.run("document.forms[0].submit()");
        tab.wait_for("answer");
        if way.is_empty() {
            tab.webview.reload();
        } else {
            tab.run(way);
        }
        tab.assert_notice(way);
        assert_eq!(tab.methods("/answer"), ["POST"], "{way}");
        tab.press_the_button();
        tab.wait_for("answer");
        assert_eq!(tab.sent(), [BODY, BODY], "{way}");
    }
}

#[test]
fn test_a_page_after_a_redirect_is_loaded_again_without_the_form() {
    let servo_test = Rc::new(servo_test(0));
    for action in ["moved", "found", "redirect", "chain"] {
        let tab = Tab::showing_in(servo_test.clone(), &format!("/form?{action}"));
        tab.run("document.forms[0].submit()");
        tab.wait_for("page");
        // The second redirect of the chain keeps the method: after the first it is GET.
        assert_eq!(tab.methods("/page"), ["GET"], "{action}");
        tab.load("/away");
        tab.wait_for("away");
        tab.webview.go_back(1);
        tab.wait_for("page");
        assert_eq!(tab.methods("/page"), ["GET", "GET"], "{action}");
        assert_eq!(tab.sent().len(), 1, "{action}");
    }
}

#[test]
fn test_going_back_in_a_frame_does_not_send_the_form_again() {
    let tab = Tab::showing("/holder", 0);
    let in_frame = "frames[0].document.title";
    spin_for(&tab.servo_test, "the form in the frame", || {
        tab.run(in_frame) == Some(JSValue::String("form".into()))
    });
    tab.run("frames[0].document.forms[0].submit()");
    spin_for(&tab.servo_test, "the answer in the frame", || {
        tab.run(in_frame) == Some(JSValue::String("answer".into()))
    });
    tab.run("frames[0].location.href = '/away'");
    spin_for(&tab.servo_test, "the page after the answer", || {
        tab.run(in_frame) == Some(JSValue::String("away".into()))
    });

    tab.webview.go_back(1);
    // The notice has an origin of its own, which the page around it cannot read.
    spin_for(&tab.servo_test, "the notice in the frame", || {
        tab.run("try { frames[0].document.title; false } catch (e) { true }") ==
            Some(JSValue::Boolean(true))
    });
    spin_a_while(&tab.servo_test);
    assert_eq!(tab.sent(), [BODY]);

    tab.press_the_button();
    spin_for(&tab.servo_test, "the answer in the frame again", || {
        tab.run(in_frame) == Some(JSValue::String("answer".into()))
    });
    assert_eq!(tab.sent(), [BODY, BODY]);
}

#[test]
fn test_reload_of_an_answer_in_a_frame_does_not_send_the_form_again() {
    let tab = Tab::showing("/holder", 20);
    let in_frame = "frames[0].document.title";
    spin_for(&tab.servo_test, "the form in the frame", || {
        tab.run(in_frame) == Some(JSValue::String("form".into()))
    });
    tab.run("frames[0].document.forms[0].submit()");
    spin_for(&tab.servo_test, "the answer in the frame", || {
        tab.run(in_frame) == Some(JSValue::String("answer".into()))
    });
    tab.run("frames[0].location.reload()");
    spin_for(&tab.servo_test, "the notice in the frame", || {
        tab.run("try { frames[0].document.title; false } catch (e) { true }") ==
            Some(JSValue::Boolean(true))
    });
    spin_a_while(&tab.servo_test);
    assert_eq!(tab.sent(), [BODY]);

    tab.press_the_button();
    spin_for(&tab.servo_test, "the answer in the frame again", || {
        tab.run(in_frame) == Some(JSValue::String("answer".into()))
    });
    assert_eq!(tab.sent(), [BODY, BODY]);
}

#[test]
fn test_the_button_sends_the_form_once() {
    let tab = Tab::showing("/form?slow", 0);
    tab.run("document.forms[0].submit()");
    tab.wait_for("slow");
    tab.load("/away");
    tab.wait_for("away");
    tab.webview.go_back(1);
    tab.wait_for(NOTICE);

    // Pressed again while the answer is on the way.
    tab.press_the_button();
    tab.press_the_button();
    tab.wait_for("slow");
    spin_a_while(&tab.servo_test);
    assert_eq!(tab.sent(), [BODY, BODY]);
}

#[test]
fn test_a_tab_opened_at_the_address_of_an_answer_sends_no_form() {
    let tab = Tab::send_the_form_and_leave(20);
    let webview = WebViewBuilder::new(
        tab.servo_test.servo(),
        tab.servo_test.rendering_context.clone(),
    )
    .delegate(Rc::new(WebViewDelegateImpl::default()))
    .url(tab.url.join("/answer").unwrap())
    .build();
    spin_for(&tab.servo_test, "the restored tab", || {
        webview.page_title().as_deref() == Some("answer")
    });
    assert_eq!(tab.methods("/answer"), ["POST", "GET"]);
}
