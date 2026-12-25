/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for how gradients with many color stops are drawn.
mod common;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use servo::WebViewBuilder;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl};

/// The colors of the gradient.
const COLORS: usize = 20;

/// The width and height of the box of a gradient, in pixels.
const SIZE: u32 = 190;

/// How far the second box is from the left.
const SECOND_BOX: u32 = 200;

/// How far a channel of a pixel may be from the one that it is compared with, of 255.
const TOLERANCE: u8 = 6;

/// Neighbors are 100 degrees of hue apart.
fn color(index: usize) -> String {
    format!("oklch(0.7 0.1 {})", index * 100 % 360)
}

/// Draws a gradient of 20 colors in `oklch`, for which layout makes about 1290 color stops, and
/// beside it the same one in three layers that have at most 550 each. Both have to look the same.
///
/// `function` is the CSS function, `shape` its first argument, and the last color is at `end`, a
/// number of `unit`.
fn check_gradient(function: &str, shape: &str, end: f32, unit: &str) {
    let position = |index: usize| format!("{}{unit}", end * index as f32 / (COLORS - 1) as f32);

    let all: Vec<_> = (0..COLORS).map(color).collect();
    let whole = format!("{function}({shape} in oklch, {})", all.join(", "));

    // Each layer is transparent after its last color, where the next layer goes on.
    let layers: Vec<_> = [(0, 10), (10, 15), (15, COLORS - 1)]
        .into_iter()
        .map(|(first, last)| {
            let mut stops: Vec<_> = (first..=last)
                .map(|index| format!("{} {}", color(index), position(index)))
                .collect();
            if last != COLORS - 1 {
                stops.push(format!("transparent {}", position(last)));
            }
            format!("{function}({shape} in oklch, {})", stops.join(", "))
        })
        .collect();
    let layers = layers.join(", ");

    let servo_test = ServoTest::new();
    servo_test.set_deadline(Duration::from_secs(15));
    let url = Url::parse(&format!(
        "data:text/html,<!DOCTYPE html>\
         <style>\
           div {{ position: absolute; top: 0; width: {SIZE}px; height: {SIZE}px }}\
         </style>\
         <div style='left: 0; background: {whole}'></div>\
         <div style='left: {SECOND_BOX}px; background: {layers}'></div>"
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

    let mut colors = HashSet::new();
    let mut worst: (u8, u32, u32) = (0, 0, 0);
    for (x, y) in (0..SIZE).flat_map(|x| (0..SIZE).map(move |y| (x, y))) {
        let one = screenshot.get_pixel(x, y).0;
        let other = screenshot.get_pixel(SECOND_BOX + x, y).0;
        colors.insert(other);
        for (one, other) in one.into_iter().zip(other) {
            worst = worst.max((one.abs_diff(other), x, y));
        }
    }
    assert!(
        colors.len() > 100,
        "The gradient in layers should be drawn, but has only {} colors",
        colors.len()
    );
    let (difference, x, y) = worst;
    assert!(
        difference <= TOLERANCE,
        "The gradients differ by {difference} at {x}, {y}"
    );
}

#[test]
fn test_linear_gradient_with_many_stops() {
    // Slanted, because WebRender may cut one along an axis into pieces of two color stops each.
    check_gradient("linear-gradient", "to bottom right", 100., "%");
}

#[test]
fn test_radial_gradient_with_many_stops() {
    check_gradient("radial-gradient", "circle 190px at 0 0", SIZE as f32, "px");
}

#[test]
fn test_conic_gradient_with_many_stops() {
    check_gradient("conic-gradient", "from 0deg", 360., "deg");
}
