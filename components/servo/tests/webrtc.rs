// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! WebRTC is off while a proxy is set (rule XP12 of `docs/design/proxy.md`).

mod common;

use std::rc::Rc;

use servo::{JSValue, Preferences, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

const OFF: &str = "NotSupportedError: WebRTC is off while a proxy is set";

/// What `new RTCPeerConnection()` does in a page, with `dom_webrtc_enabled` on.
fn construct(proxy_mode: &str) -> JSValue {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = proxy_mode.into();
        preferences.network_proxy_url = "http://127.0.0.1:1".into();
        preferences.dom_webrtc_enabled = true;
        builder.preferences(preferences)
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate)
        .url(Url::parse("data:text/html,").unwrap())
        .build();
    evaluate_javascript(
        &servo_test,
        webview,
        "try { new RTCPeerConnection(); 'made' } catch (e) { e.name + ': ' + e.message }",
    )
    .expect("the script runs")
}

#[test]
fn webrtc_is_refused_while_a_proxy_is_set() {
    assert_eq!(construct("manual"), JSValue::String(OFF.into()));
}

#[test]
fn webrtc_is_not_refused_for_a_proxy_without_one() {
    assert_ne!(construct("none"), JSValue::String(OFF.into()));
}
