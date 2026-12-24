// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The web fonts of pages that go (issue #969).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use base64::Engine;
use servo::{ServoDelegate, ServoError, WebViewBuilder};
use servo_config::opts;
use url::Url;

use crate::common::{
    ServoTest, WebViewDelegateImpl, evaluate_javascript, wait_for_webview_scene_to_be_up_to_date,
};
use crate::{page, spin_for_at_most, wait_for_title, webrender_bytes};

tests![
    test_fonts_of_pages_that_go_in_one_process,
    test_fonts_of_pages_that_go_in_several_processes,
];

/// A web font, and so one whose bytes WebRender holds and counts.
const AHEM: &[u8] = include_bytes!("../../../../tests/wpt/tests/fonts/Ahem.ttf");

/// The rule that gives the family `name` to [`AHEM`]. `kind` is part of the font's address, so
/// that two rules with another `kind` name two fonts.
fn font_face(name: &str, kind: &str) -> String {
    let font = base64::engine::general_purpose::STANDARD.encode(AHEM);
    format!("@font-face {{ font-family: {name}; src: url(data:font/{kind};base64,{font}) }}")
}

/// A page whose title is `title` and whose text is in a web font.
fn page_with_a_web_font(title: &str) -> Url {
    let rule = font_face("first", "ttf");
    Url::parse(&format!(
        "data:text/html,<!DOCTYPE html><title>{title}</title><style>{rule}</style>\
         <body style='font: 32px first'>{title}</body>"
    ))
    .expect("The URL of the page should be valid")
}

/// The bytes of the fonts that WebRender holds.
fn font_bytes(servo_test: &ServoTest) -> usize {
    webrender_bytes(servo_test, "fonts")
}

/// Wait until WebRender holds as many bytes of fonts as `wanted` accepts: a page tells of its
/// fonts, and takes them back, in its own time.
fn wait_for_font_bytes(servo_test: &ServoTest, what: &str, wanted: impl Fn(usize) -> bool) {
    let start = Instant::now();
    loop {
        let bytes = font_bytes(servo_test);
        if wanted(bytes) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{what}: WebRender holds {bytes} bytes of fonts"
        );
        spin_for_at_most(servo_test, Duration::from_millis(100), || true);
    }
}

/// Counts the times that the embedder is told that nothing is drawn any more.
#[derive(Default)]
struct DrawingStopped(Cell<usize>);

impl ServoDelegate for DrawingStopped {
    fn notify_error(&self, error: ServoError) {
        if matches!(error, ServoError::DrawingStopped) {
            self.0.set(self.0.get() + 1);
        }
    }
}

/// Issue #969: a web font is replaced, a tab goes to another page and tabs are closed. The
/// drawing goes on, and WebRender does not keep the fonts of what is gone.
fn test_fonts_of_pages_that_go(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let stopped = Rc::new(DrawingStopped::default());
    servo_test.servo().set_delegate(stopped.clone());
    let open = |url: Url, title: &str| {
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(url)
            .delegate(Rc::new(WebViewDelegateImpl::default()))
            .build();
        assert!(wait_for_title(&servo_test, &webview, title));
        webview
    };

    // A tab that stays: WebRender is not started anew for the tabs that follow.
    let staying = open(page("staying"), "staying");
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);
    let before = font_bytes(&servo_test);
    let one_more = |bytes: usize| bytes >= before + AHEM.len() && bytes < before + 2 * AHEM.len();

    let tab = open(page_with_a_web_font("replaced"), "replaced");
    wait_for_font_bytes(&servo_test, "a page with a web font", one_more);
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);

    // The web font is replaced by another one.
    let rule = font_face("second", "otf");
    let replace = format!(
        "document.querySelector('style').textContent = '{rule}'; \
         document.body.style.fontFamily = 'second';"
    );
    evaluate_javascript(&servo_test, tab.clone(), replace).expect("the font is replaced");
    evaluate_javascript(&servo_test, tab.clone(), "document.body.offsetWidth")
        .expect("the page is laid out");
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
    wait_for_font_bytes(&servo_test, "the web font was replaced", one_more);

    // The tab goes to another page. The one it leaves may be kept for the way back.
    tab.load(page("elsewhere"));
    assert!(wait_for_title(&servo_test, &tab, "elsewhere"));
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
    drop(tab);
    wait_for_font_bytes(&servo_test, "the tab was closed", |bytes| bytes <= before);
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);

    for round in 0..5 {
        let title = format!("page {round}");
        let tab = open(page_with_a_web_font(&title), &title);
        wait_for_font_bytes(&servo_test, &title, one_more);
        wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
        drop(tab);
        wait_for_font_bytes(&servo_test, &title, |bytes| bytes <= before);
        wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);
    }
    assert_eq!(stopped.0.get(), 0, "the drawing stopped");
}

fn test_fonts_of_pages_that_go_in_one_process() {
    test_fonts_of_pages_that_go(false);
}

fn test_fonts_of_pages_that_go_in_several_processes() {
    test_fonts_of_pages_that_go(true);
}
