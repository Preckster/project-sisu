/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for what an inline SVG shows from one frame to the next.
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use servo::{DeviceIntRect, WebView, WebViewBuilder, WebViewDelegate};
use url::Url;
use webrender_api::units::{DeviceIntPoint, DeviceIntSize};

use crate::common::{ServoTest, evaluate_javascript};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// Keeps the color of one pixel of the SVG in each frame: 50 pixels from the left and from the top.
#[derive(Default)]
struct FrameColors(RefCell<Vec<[u8; 4]>>);

impl WebViewDelegate for FrameColors {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
        let size = webview.rendering_context().size();
        let pixel = DeviceIntRect::from_origin_and_size(
            // `read_to_image` counts from the bottom, as OpenGL does.
            DeviceIntPoint::new(50, size.height as i32 - 50),
            DeviceIntSize::new(1, 1),
        );
        let image = webview
            .rendering_context()
            .read_to_image(pixel)
            .expect("Should be able to read image");
        self.0.borrow_mut().push(image.get_pixel(0, 0).0);
    }
}

/// Only the style of a symbol changes. The SVG that uses it shows its old picture until the new one
/// is ready, which takes many frames here because of the noise, and never nothing.
#[test]
fn test_old_picture_stays_until_the_new_one_is_ready() {
    let servo_test = ServoTest::new();
    // The box that moves makes a new frame each time.
    let url = Url::parse(
        "data:text/html,<!DOCTYPE html>\
         <style>\
           body { margin: 0 } .mark { fill: red } .changed .mark { fill: blue }\
           div { position: absolute; top: 400px; height: 10px; background: green }\
         </style>\
         <svg width='0' height='0' style='position: absolute'><symbol id='mark'>\
           <rect class='mark' width='100' height='300'/>\
           <filter id='noise' x='0' y='0' width='1' height='1'>\
             <feTurbulence baseFrequency='0.05' numOctaves='10'/>\
           </filter>\
           <rect x='100' width='200' height='200' filter='url(%23noise)'/>\
         </symbol></svg>\
         <svg width='300' height='300'><use href='%23mark'/></svg>\
         <div></div>\
         <script>\
           let frames = 0;\
           (function move() {\
             document.querySelector('div').style.width = (++frames & 63) + 'px';\
             requestAnimationFrame(move);\
           })();\
         </script>",
    )
    .unwrap();
    let colors = Rc::new(FrameColors::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(colors.clone())
        .url(url)
        .build();
    servo_test.spin(|| colors.0.borrow().last() != Some(&RED));

    colors.0.borrow_mut().clear();
    let result = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.documentElement.className = 'changed'",
    );
    assert!(result.is_ok());
    let frames_before = colors.0.borrow().len();
    servo_test.spin(|| colors.0.borrow().last() != Some(&BLUE));

    let colors = colors.0.borrow();
    let (_, old_colors) = colors.split_last().unwrap();
    assert!(
        old_colors.iter().all(|color| *color == RED),
        "Only the old picture is there before the new one: {old_colors:?}"
    );
    assert!(
        old_colors.len() > frames_before + 2,
        "The new picture should take longer than a few frames"
    );
}
