// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Glyphs above the limit of the size of a glyph's picture (issue #1360).

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine;
use servo::{JSValue, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::wait_for_title;

tests![test_a_glyph_above_the_limit_is_left_out];

const AHEM: &[u8] = include_bytes!("../../../../tests/wpt/tests/fonts/Ahem.ttf");

/// [`AHEM`] with 133 units to the em where it has 1000: its square glyphs are 7.5 em wide, which
/// at the largest size that is rasterized (320 px) is 2,400 px: each side is within the limit,
/// their 5.8 million pixels are not. DirectWrite and Skrifa make a picture of that size if asked.
fn ahem_with_large_glyphs() -> Vec<u8> {
    let mut font = AHEM.to_vec();
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let head = (0..tables)
        .map(|table| 12 + 16 * table)
        .find(|&record| &font[record..record + 4] == b"head")
        .expect("Ahem has a `head` table");
    let offset = u32::from_be_bytes(font[head + 8..head + 12].try_into().unwrap()) as usize;
    font[offset + 18..offset + 20].copy_from_slice(&133u16.to_be_bytes());
    font
}

/// A glyph above the limit is left out. The text beside it, also text larger than the largest
/// size that is rasterized, is drawn, and the page goes on.
fn test_a_glyph_above_the_limit_is_left_out() {
    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const GREEN: [u8; 4] = [0, 128, 0, 255];

    let encode = |font: &[u8]| base64::engine::general_purpose::STANDARD.encode(font);
    let large = encode(&ahem_with_large_glyphs());
    let ahem = encode(AHEM);
    // `large` covers the whole page if it is drawn.
    let url = Url::parse(&format!(
        "data:text/html,<!DOCTYPE html><style>\
         @font-face {{ font-family: large; src: url(data:font/ttf;base64,{large}) }}\
         @font-face {{ font-family: ahem; src: url(data:font/ttf;base64,{ahem}) }}\
         body {{ margin: 0; overflow: hidden }}\
         div {{ position: absolute; top: 0; left: 0; line-height: 1 }}\
         </style>\
         <div id=large style='font: 320px large; color: red'>X</div>\
         <div id=ahem style='font: 400px ahem; color: green'>X</div>\
         <script>document.fonts.ready.then(() => document.title =\
         large.offsetWidth > 2000 && ahem.offsetWidth == 400 ? 'ready' : 'no font')</script>"
    ))
    .expect("The URL of the page should be valid");

    let servo_test = ServoTest::new();
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    assert!(wait_for_title(&servo_test, &webview, "ready"));

    let pixels = Rc::new(RefCell::new(None));
    webview.take_screenshot(None, {
        let pixels = pixels.clone();
        move |result| {
            let image = result.expect("A picture of the page should be taken");
            // In the ordinary glyph, and beside it.
            *pixels.borrow_mut() =
                Some([(200, 200), (450, 450)].map(|(x, y)| image.get_pixel(x, y).0));
        }
    });
    servo_test.spin_for(
        || "a picture of the page".to_owned(),
        || pixels.borrow().is_none(),
    );
    assert_eq!(pixels.take(), Some([GREEN, WHITE]));

    let result = evaluate_javascript(&servo_test, webview, "1 + 1");
    assert_eq!(result, Ok(JSValue::Number(2.0)));
}
