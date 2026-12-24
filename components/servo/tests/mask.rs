/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for how a mask is drawn that is inside of a 3D rendering context.
mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use servo::WebViewBuilder;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl};

/// A green box of 100 by 100 pixels in the corner of the page, of which the mask shows the upper
/// half.
const MASKED: &str = "<div style='position: absolute; top: 0; left: 0; width: 100px; \
     height: 100px; background: rgb(0, 128, 0); \
     mask-image: linear-gradient(black 50%25, transparent 50%25)'></div>";

/// Draws the page with this body, and looks for the upper half of the green box.
fn check_mask(body: &str) {
    let servo_test = ServoTest::new();
    servo_test.set_deadline(Duration::from_secs(15));
    let url = Url::parse(&format!(
        "data:text/html,<!DOCTYPE html><body style='margin: 0'>{body}"
    ))
    .unwrap();
    // The delegate paints each new frame: a picture is only taken when the page is painted.
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .url(url)
        .build();

    let screenshot = Rc::new(RefCell::new(None));
    let callback_screenshot = screenshot.clone();
    webview.take_screenshot(None, move |result| {
        *callback_screenshot.borrow_mut() = Some(result);
    });
    servo_test.spin_for(
        || "the picture of the page".to_owned(),
        || screenshot.borrow().is_none(),
    );
    let screenshot = screenshot
        .take()
        .unwrap()
        .expect("Should get a picture of the page");
    assert_eq!(screenshot.get_pixel(50, 25).0, [0, 128, 0, 255]);
    assert_eq!(screenshot.get_pixel(50, 75).0, [255, 255, 255, 255]);
}

#[test]
fn test_mask() {
    check_mask(MASKED);
}

/// The element in between has no stacking context of its own.
#[test]
fn test_mask_in_a_3d_rendering_context() {
    check_mask(&format!(
        "<div style='transform-style: preserve-3d'><div>{MASKED}</div></div>"
    ));
}

#[test]
fn test_mask_in_a_frame_in_a_3d_rendering_context() {
    check_mask(&format!(
        "<div style='transform-style: preserve-3d'>\
           <iframe style='border: 0; display: block' srcdoc=\"{MASKED}\"></iframe>\
         </div>"
    ));
}
