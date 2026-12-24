// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What follows when WebRender's drawing thread ends (#968): the embedder is told, the
//! screenshots that wait and the ones asked for afterwards end with an error, and Servo still
//! shuts down.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use servo::{ScreenshotCaptureError, ServoDelegate, ServoError, WebViewBuilder};
use url::Url;

use crate::common::{
    ServoTest, WebViewDelegateImpl, show_webview_and_wait_for_rendering_to_be_ready,
};

/// The written time within which the end is noticed (`docs/design/process-broker.md`).
const NOTICED_WITHIN: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Told(Cell<usize>);

impl ServoDelegate for Told {
    fn notify_error(&self, error: ServoError) {
        if matches!(error, ServoError::DrawingStopped) {
            self.0.set(self.0.get() + 1);
        }
    }
}

#[test]
fn test_a_drawing_thread_that_ends_is_noticed() {
    let servo_test = ServoTest::new();
    let told = Rc::new(Told::default());
    servo_test.servo().set_delegate(told.clone());
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse("data:text/html,<body>text</body>").unwrap())
        .build();
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    let take = || {
        let result = Rc::new(RefCell::new(None));
        let callback_result = result.clone();
        webview.take_screenshot(None, move |screenshot| {
            *callback_result.borrow_mut() = Some(screenshot.map(|_| ()));
        });
        result
    };

    // The panic that is wanted prints no backtrace: reading a test build's symbols can take
    // longer than the time that is allowed here.
    std::panic::set_hook(Box::new(|info| eprintln!("{info}")));

    // One that waits when the thread ends. The event loop does not turn until the thread has had
    // time to end, so the picture cannot be taken first.
    let waiting = take();
    servo_test
        .servo()
        .break_drawing_thread_for_testing(&webview);
    let ended = Instant::now();
    std::thread::sleep(Duration::from_millis(200));
    servo_test.spin(|| {
        (told.0.get() == 0 || waiting.borrow().is_none()) && ended.elapsed() < NOTICED_WITHIN
    });
    assert_eq!(told.0.get(), 1, "the embedder was not told in time");
    assert_eq!(
        waiting.take(),
        Some(Err(ScreenshotCaptureError::DrawingStopped))
    );

    // One that is asked for afterwards.
    let later = take();
    let asked = Instant::now();
    servo_test.spin(|| later.borrow().is_none() && asked.elapsed() < NOTICED_WITHIN);
    assert_eq!(
        later.take(),
        Some(Err(ScreenshotCaptureError::DrawingStopped))
    );

    // What else the embedder does goes on: none of it reaches WebRender.
    webview.resize(dpi::PhysicalSize::new(300, 300));
    webview.paint();
    servo_test.spin(|| asked.elapsed() < Duration::from_millis(200));
    assert_eq!(told.0.get(), 1, "told once");
}
