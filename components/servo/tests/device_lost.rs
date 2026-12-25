// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What follows when the graphics device is lost (#1416): the embedder is told, and the
//! screenshots that wait end with an error.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use paint_api::rendering_context::{RenderingContext, SoftwareRenderingContext};
use servo::{ScreenshotCaptureError, ServoDelegate, ServoError, WebViewBuilder};
use url::Url;

use crate::common::{
    ServoTest, WebViewDelegateImpl, show_webview_and_wait_for_rendering_to_be_ready,
};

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
fn test_a_lost_graphics_device_is_noticed() {
    let servo_test = ServoTest::new();
    let told = Rc::new(Told::default());
    servo_test.servo().set_delegate(told.clone());
    // A context of its own, which the test can take the device from.
    let context = Rc::new(
        SoftwareRenderingContext::new(PhysicalSize::new(500, 500)).expect("a rendering context"),
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), context.clone())
        .delegate(delegate.clone())
        .url(Url::parse("data:text/html,<body>text</body>").unwrap())
        .build();
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
    webview.paint();
    assert_eq!(told.0.get(), 0);

    let result = Rc::new(RefCell::new(None));
    let callback_result = result.clone();
    webview.take_screenshot(None, move |screenshot| {
        *callback_result.borrow_mut() = Some(screenshot.map(|_| ()));
    });

    assert!(context.make_current().is_ok());
    context.lose_for_testing();
    webview.paint();
    let lost = Instant::now();
    servo_test.spin(|| {
        (told.0.get() == 0 || result.borrow().is_none()) && lost.elapsed() < NOTICED_WITHIN
    });
    assert_eq!(told.0.get(), 1, "the embedder was not told in time");
    assert_eq!(
        result.take(),
        Some(Err(ScreenshotCaptureError::DrawingStopped))
    );
}
