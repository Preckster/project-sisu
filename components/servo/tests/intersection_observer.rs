/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An `IntersectionObserver` with a `delay` holds back the targets that are not due, and
//! nothing else.
mod common;

use std::rc::Rc;

use servo::{JSValue, WebView, WebViewBuilder};
use servo_config::prefs::Preferences;
use url::Url;

use crate::common::{
    ServoTest, WebViewDelegateImpl, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready,
};

/// Two elements in view. `observe(name, ids, options)` writes what an observer is told
/// into `told`, and `frames` lets some rendering updates and the tasks after them pass.
const PAGE: &str = "data:text/html,<!DOCTYPE html>\
<div id=a style='width:50px;height:50px'></div>\
<div id=b style='width:50px;height:50px'></div>\
<script>\
window.told = [];\
window.done = false;\
window.observe = (name, ids, options) => {\
  const observer = new IntersectionObserver(entries => {\
    for (const e of entries) told.push(name + ':' + e.target.id + ':' + e.isIntersecting);\
  }, options);\
  for (const id of ids) observer.observe(document.getElementById(id));\
  return observer;\
};\
window.frames_ = async () => {\
  for (let i = 0; i < 10; i++) {\
    await new Promise(resolve => requestAnimationFrame(resolve));\
    await new Promise(resolve => setTimeout(resolve));\
  }\
};\
</script>";

/// Run `script` (the body of an async function) in [`PAGE`] and return what was told.
fn told_after(script: &str) -> String {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences::default();
        preferences.dom_intersection_observer_enabled = true;
        builder.preferences(preferences)
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview: WebView =
        WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .delegate(delegate.clone())
            .url(Url::parse(PAGE).unwrap())
            .build();
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    evaluate_javascript(
        &servo_test,
        webview.clone(),
        format!("(async () => {{ {script} window.done = true; }})();"),
    )
    .expect("The script of the test starts");
    servo_test.spin(|| {
        evaluate_javascript(&servo_test, webview.clone(), "window.done") !=
            Ok(JSValue::Boolean(true))
    });

    match evaluate_javascript(&servo_test, webview, "told.join(' ')") {
        Ok(JSValue::String(told)) => told,
        other => panic!("Expected a string, got {other:?}"),
    }
}

/// A target that is not due must not hold back the targets observed after it.
///
/// The delay is one minute on purpose. A registration's last update time starts at zero on
/// the monotonic clock, so a delay longer than the machine has been running would also hold
/// back the first report.
#[test]
fn test_delayed_target_does_not_hold_back_later_targets() {
    let told = told_after(
        "const observer = observe('delayed', ['a'], { delay: 60000 });\
         await frames_();\
         observer.observe(document.getElementById('b'));\
         await frames_();",
    );
    assert_eq!(told, "delayed:a:true delayed:b:true");
}

/// An observer with a delay must not hold back another observer, whichever came first.
#[test]
fn test_delayed_observer_does_not_hold_back_other_observers() {
    let told = told_after(
        "observe('before', ['a'], {});\
         observe('delayed', ['a'], { delay: 60000 });\
         observe('after', ['a'], {});\
         await frames_();\
         told.length = 0;\
         document.getElementById('a').style.display = 'none';\
         await frames_();",
    );
    assert_eq!(told, "before:a:false after:a:false");
}
