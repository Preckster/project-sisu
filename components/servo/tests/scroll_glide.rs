// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A step of a mouse wheel glides to its place (issue #1222).

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{
    DeviceIntRect, InputEvent, JSValue, Key, KeyState, KeyboardEvent, Modifiers, NamedKey,
    Preferences, Scroll, TouchEvent, TouchEventType, TouchId, TouchPointerType, WebView,
    WebViewBuilder, WebViewPoint, WheelDelta, WheelEvent, WheelMode,
};
use url::Url;
use webrender_api::units::{DevicePoint, DeviceVector2D};

use crate::common::{
    ServoTest, WebViewDelegateImpl, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready, wait_for_webview_scene_to_be_up_to_date,
};

/// A page of 3000 pixels, red for the first 299 of them, with an inner area at the left that can
/// scroll by 50.
const PAGE: &str = r#"<!DOCTYPE html>
<style>
  body { margin: 0; height: 3000px; }
  #top { height: 299px; background: rgb(255, 0, 0); }
  #inner { position: absolute; top: 320px; left: 0; width: 100px; height: 100px; overflow: auto; }
  #inner div { height: 150px; }
</style>
<div id="top"></div>
<div id="inner"><div></div></div>
<script>
  window.seen = [];
  addEventListener("scroll", () => {
    seen.push(scrollY);
    if (window.goElsewhere) {
      window.goElsewhere = false;
      scrollTo(0, 1000);
    }
  });
  addEventListener("wheel", (event) => {
    if (window.prevent) {
      event.preventDefault();
    }
    if (window.block) {
      setTimeout(() => {
        const end = Date.now() + 1000;
        while (Date.now() < end) {}
      }, 0);
    }
  }, { passive: false });
</script>"#;

/// A point of the page outside the inner area, and one inside it.
const ON_PAGE: (f32, f32) = (400., 400.);
const ON_INNER: (f32, f32) = (50., 350.);

struct Page {
    servo_test: ServoTest,
    delegate: Rc<WebViewDelegateImpl>,
    webview: WebView,
}

impl Page {
    fn open() -> Self {
        Self::open_with(|_| {})
    }

    fn open_with(set: impl FnOnce(&mut Preferences)) -> Self {
        let servo_test = ServoTest::new_with_builder(|builder| {
            let mut preferences = Preferences::default();
            preferences.network_proxy_mode = "none".into();
            set(&mut preferences);
            builder.preferences(preferences)
        });
        servo_test.set_deadline(Duration::from_secs(60));
        let delegate = Rc::new(WebViewDelegateImpl::default());
        let url = format!("data:text/html,{}", PAGE.replace('#', "%23"));
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .delegate(delegate.clone())
            .url(Url::parse(&url).unwrap())
            .build();
        webview.show();
        webview.resize(PhysicalSize::new(500, 500));
        show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
        wait_for_webview_scene_to_be_up_to_date(&servo_test, &webview);
        delegate.reset();
        Self {
            servo_test,
            delegate,
            webview,
        }
    }

    fn run(&self, script: &str) -> JSValue {
        evaluate_javascript(&self.servo_test, self.webview.clone(), script).expect(script)
    }

    fn number(&self, script: &str) -> f64 {
        match self.run(script) {
            JSValue::Number(number) => number,
            other => panic!("{script}: {other:?}"),
        }
    }

    /// Turn the wheel so that the page goes `down` pixels, and wait until the page had the event.
    fn wheel(&self, (x, y): (f32, f32), down: f64, glide: bool) {
        let handled = self.delegate.input_events_handled.get();
        self.send_wheel((x, y), down, glide);
        self.servo_test
            .spin(|| self.delegate.input_events_handled.get() == handled);
    }

    fn send_wheel(&self, (x, y): (f32, f32), down: f64, glide: bool) {
        let delta = WheelDelta {
            x: 0.,
            y: -down,
            z: 0.,
            mode: WheelMode::DeltaPixel,
        };
        let mut event = WheelEvent::new(delta, DevicePoint::new(x, y).into(), Modifiers::default());
        event.glide = glide;
        self.webview.notify_input_event(InputEvent::Wheel(event));
    }

    /// Let time pass in which anything that still moves would arrive.
    fn rest(&self) {
        let until = Instant::now() + Duration::from_millis(500);
        self.servo_test.spin(|| Instant::now() < until);
    }

    fn wait_for(&self, condition: &str) {
        while self.run(condition) != JSValue::Boolean(true) {
            self.servo_test.servo().spin_event_loop();
        }
    }

    /// The offsets of the page that its `scroll` events saw, without repeats.
    fn seen(&self) -> Vec<f64> {
        let JSValue::String(seen) = self.run("seen.join()") else {
            panic!("`seen` is not a list");
        };
        let mut seen: Vec<f64> = seen.split(',').filter_map(|y| y.parse().ok()).collect();
        seen.dedup();
        seen
    }

    fn assert_at(&self, script: &str, expected: f64) {
        self.wait_for(&format!("Math.abs({script} - {expected}) < 0.5"));
        self.rest();
        let at = self.number(script);
        assert!(
            (at - expected).abs() < 0.5,
            "{script} is {at}, not {expected}"
        );
    }
}

#[test]
fn a_step_passes_places_on_the_way_and_arrives() {
    let page = Page::open();
    page.wheel(ON_PAGE, 200., true);
    page.assert_at("scrollY", 200.);

    let seen = page.seen();
    assert!(seen.len() > 1, "{seen:?}");
    assert!(seen[0] > 0. && seen[0] < 200., "{seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
}

#[test]
fn what_does_not_glide_is_there_at_once() {
    let page = Page::open();
    page.wheel(ON_PAGE, 200., false);
    page.assert_at("scrollY", 200.);
    assert_eq!(page.seen(), [200.]);
}

#[test]
fn with_less_motion_the_page_jumps() {
    let page = Page::open_with(|preferences| preferences.layout_prefers_reduced_motion = true);
    page.wheel(ON_PAGE, 200., true);
    page.assert_at("scrollY", 200.);
    assert_eq!(page.seen(), [200.]);
}

#[test]
fn a_page_zoomed_in_with_two_fingers_jumps() {
    let page = Page::open();
    page.webview
        .adjust_pinch_zoom(2.0, DevicePoint::new(0., 0.));
    page.rest();
    page.wheel(ON_PAGE, 800., true);
    page.wait_for("scrollY > 0");
    page.rest();
    let seen = page.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
}

#[test]
fn a_further_step_extends_the_way() {
    let page = Page::open();
    page.send_wheel(ON_PAGE, 100., true);
    page.send_wheel(ON_PAGE, 100., true);
    page.assert_at("scrollY", 200.);
}

#[test]
fn an_inner_area_takes_a_step_and_passes_the_next_on_to_the_page() {
    let page = Page::open();
    let inner = "document.getElementById('inner').scrollTop";
    // The second step comes while the inner area is still on its way to its end.
    page.send_wheel(ON_INNER, 76., true);
    page.send_wheel(ON_INNER, 76., true);
    page.assert_at("scrollY", 76.);
    page.assert_at(inner, 50.);
}

#[test]
fn a_prevented_wheel_event_scrolls_nothing() {
    let page = Page::open();
    page.run("window.prevent = true");
    page.wheel(ON_PAGE, 200., true);
    page.rest();
    assert_eq!(page.number("scrollY"), 0.);
}

#[test]
fn a_script_that_scrolls_the_page_takes_it_over() {
    let page = Page::open();
    page.run("window.goElsewhere = true");
    page.wheel(ON_PAGE, 200., true);
    page.wait_for("seen.length > 0 && !window.goElsewhere");
    page.rest();
    // Where painting has the page: a report that it sent before it heard of the script's
    // `scrollTo` may have left the script with an older place, until the next report.
    page.wheel(ON_PAGE, 1., false);
    page.assert_at("scrollY", 1001.);
}

/// What the person does in the middle of a glide of 2000 pixels stops it there.
fn assert_stops_a_glide(act: impl FnOnce(&Page)) {
    let page = Page::open();
    page.wheel(ON_PAGE, 2000., true);
    act(&page);
    page.wait_for("scrollY > 0");
    page.rest();
    let at = page.number("scrollY");
    assert!(at < 1900., "the glide went on to {at}");
}

#[test]
fn a_scroll_that_does_not_glide_stops_the_glide() {
    assert_stops_a_glide(|page| {
        page.webview.notify_scroll_event(
            Scroll::Delta(DeviceVector2D::new(0., 10.).into()),
            DevicePoint::new(ON_PAGE.0, ON_PAGE.1).into(),
        );
    });
}

#[test]
fn a_key_that_scrolls_stops_the_glide() {
    assert_stops_a_glide(|page| {
        page.webview
            .notify_input_event(InputEvent::Keyboard(KeyboardEvent::from_state_and_key(
                KeyState::Down,
                Key::Named(NamedKey::ArrowDown),
            )));
    });
}

#[test]
fn a_finger_on_the_page_stops_the_glide() {
    assert_stops_a_glide(|page| {
        page.webview
            .notify_input_event(InputEvent::Touch(TouchEvent::new(
                TouchEventType::Down,
                TouchId(1),
                WebViewPoint::Device(DevicePoint::new(ON_PAGE.0, ON_PAGE.1)),
                TouchPointerType::Touch,
            )));
    });
}

#[test]
fn a_glide_goes_on_while_the_script_of_the_page_is_busy() {
    let page = Page::open();
    page.run("window.block = true");
    page.wheel(ON_PAGE, 200., true);

    // The script blocks for a second right after the event. This one has to wait for it.
    let answered = Rc::new(Cell::new(false));
    let callback_answered = answered.clone();
    page.webview
        .evaluate_javascript("1", move |_| callback_answered.set(true));

    // The pixel is red until the page has gone 199 pixels down.
    let red_at = || {
        let image = page
            .servo_test
            .rendering_context
            .read_to_image(DeviceIntRect::from_size((500, 500).into()))
            .expect("Could not read the picture");
        image.get_pixel(250, 100).0[0] > 200
    };
    page.servo_test.spin(red_at);
    assert!(!answered.get(), "the script was not busy during the glide");
}
