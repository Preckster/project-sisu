/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Crash handling API unit tests.
mod common;

use std::panic::PanicHookInfo;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use euclid::default::Point2D;
use log::error;
use servo::{DeviceIntRect, DevicePoint, JSValue, MouseButton, Opts, WebView, WebViewBuilder};
use servo_config::prefs::Preferences;
use url::Url;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready, wait_for_webview_scene_to_be_up_to_date,
};

/// A test with pages that can panic, in a single process that goes on after it.
fn servo_that_survives_a_panic() -> ServoTest {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences::default();
        preferences.dom_servo_helpers_enabled = true;
        let mut opts = Opts::default();
        opts.hard_fail = false;
        builder.preferences(preferences).opts(opts)
    });

    servo_test.servo().setup_logging();

    // This is necessary for the panic to be communicated to different parts of Servo.
    std::panic::set_hook(Box::new(|info: &PanicHookInfo| {
        let panic_message = match info.payload().downcast_ref::<&'static str>() {
            Some(string) => *string,
            None => match info.payload().downcast_ref::<String>() {
                Some(string) => &**string,
                None => "Box<Any>",
            },
        };
        error!("{panic_message}");
    }));
    servo_test
}

fn titled(title: &str) -> Url {
    Url::parse(&format!("data:text/html,<title>{title}</title>")).unwrap()
}

/// Waits until a page that has loaded since the last [`crash`] says that its title is `title`.
fn wait_until_shown(servo_test: &ServoTest, webview: &WebView, title: &str) {
    servo_test.set_deadline(Duration::from_secs(30));
    let started = Instant::now();
    let script = "window.marked ? 'the old page' : document.title";
    loop {
        let said = evaluate_javascript(servo_test, webview.clone(), script);
        if said == Ok(JSValue::String(title.into())) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the page {title:?} did not come, the last answer was {said:?}"
        );
        servo_test.servo().spin_event_loop();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Ends the script thread of the page, and returns as soon as the embedder is told: the crash
/// page is not there yet.
fn crash(servo_test: &ServoTest, webview: &WebView, delegate: &Rc<WebViewDelegateImpl>) {
    servo_test.set_deadline(Duration::from_secs(30));
    let told = delegate.crashes.get();
    let _ = evaluate_javascript(
        servo_test,
        webview.clone(),
        "window.marked = true; setTimeout(() => ServoTestUtils.panic(), 0);",
    );
    servo_test.spin(|| delegate.crashes.get() == told);
}

/// Issue #1155: what is asked for right after a crash, before the crash page is there, is done.
#[test]
fn test_a_request_right_after_a_crash_is_not_lost() {
    let servo_test = servo_that_survives_a_panic();
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(titled("start"))
        .delegate(delegate.clone())
        .build();
    wait_until_shown(&servo_test, &webview, "start");

    for round in 0..50 {
        let title = format!("address{round}");
        crash(&servo_test, &webview, &delegate);
        webview.load(titled(&title));
        wait_until_shown(&servo_test, &webview, &title);
    }

    crash(&servo_test, &webview, &delegate);
    webview.reload();
    wait_until_shown(&servo_test, &webview, "address49");

    crash(&servo_test, &webview, &delegate);
    webview.go_back(1);
    wait_until_shown(&servo_test, &webview, "address48");
    webview.go_forward(1);
    wait_until_shown(&servo_test, &webview, "address49");

    // The page that was lost is in the history behind the address that took its place.
    crash(&servo_test, &webview, &delegate);
    webview.load(titled("after"));
    wait_until_shown(&servo_test, &webview, "after");
    webview.go_back(1);
    wait_until_shown(&servo_test, &webview, "address49");
}

#[test]
fn test_crash_in_webview() {
    let servo_test = servo_that_survives_a_panic();

    let url = Url::parse(
        "data:text/html,<button style='width: 500px; height: 500px' \
         onclick='ServoTestUtils.panic()'>crash</button>",
    )
    .unwrap();

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(delegate.clone())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
    click_at_point(
        &webview,
        DevicePoint::new(100.0, 100.0),
        MouseButton::Primary,
    );

    let delegate_clone = delegate.clone();
    servo_test.spin(move || delegate_clone.crashes.get() == 0);

    assert_eq!(
        delegate.crashes.get(),
        1,
        "A forced crash triggers only a single crash notification"
    );

    webview.resize(PhysicalSize::new(300, 300));
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &webview);

    let image = webview
        .rendering_context()
        .read_to_image(DeviceIntRect::new(
            Point2D::origin().cast_unit(),
            Point2D::new(300, 300).cast_unit(),
        ))
        .expect("Should be able to read image");

    let first_pixel = image.pixels().next().expect("Should always have pixels");
    assert!(
        image.pixels().any(|pixel| pixel != first_pixel),
        "The image should not be a solid color"
    )
}
