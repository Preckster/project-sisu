// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! WebRTC and a proxy, with the process split.

use std::rc::Rc;
use std::time::{Duration, Instant};

use servo::{JSValue, WebViewBuilder};
use servo_config::{opts, prefs};

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::{page, spin_for_at_most, wait_for_title};

tests![test_multiprocess_webrtc_follows_the_proxy];

/// Rule XP12 of `docs/design/proxy.md`: every content process that is there learns that a proxy
/// was set, one that starts afterwards too. A build without WebRTC cannot open a connection, and
/// then only the refusal is looked at.
fn test_multiprocess_webrtc_follows_the_proxy() {
    const MAKE: &str = "try { window.made = new RTCPeerConnection(); 'made' } \
                        catch (e) { e.name + ': ' + e.message }";
    const STATE: &str = "window.made.signalingState";
    const OFF: &str = "NotSupportedError: WebRTC is off while a proxy is set";

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        let mut preferences = servo::Preferences::default();
        preferences.dom_webrtc_enabled = true;
        builder.opts(opts).preferences(preferences)
    });
    let open = |title: &str| {
        let delegate = Rc::new(WebViewDelegateImpl::default());
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(page(title))
            .delegate(delegate)
            .build();
        assert!(wait_for_title(&servo_test, &webview, title));
        webview
    };
    let answers = |webview: &servo::WebView, script: &str, wanted: &str| {
        let start = Instant::now();
        loop {
            let answer = evaluate_javascript(&servo_test, webview.clone(), script);
            if answer == Ok(JSValue::String(wanted.into())) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{script}: {answer:?}, not {wanted}"
            );
            spin_for_at_most(&servo_test, Duration::from_millis(100), || true);
        }
    };
    let set_proxy = |mode: &str| {
        let mut preferences = prefs::get().clone();
        preferences.network_proxy_mode = mode.into();
        preferences.network_proxy_url = "http://127.0.0.1:1".into();
        prefs::set(preferences);
    };

    let tabs = [open("first"), open("second")];
    // "made", or why this build has no WebRTC.
    let before = evaluate_javascript(&servo_test, tabs[0].clone(), MAKE);
    let Ok(JSValue::String(before)) = before else {
        panic!("{before:?}");
    };
    assert_ne!(before, OFF);
    let made = before == "made";
    for tab in &tabs {
        answers(tab, MAKE, &before);
        if made {
            answers(tab, STATE, "stable");
        }
    }

    set_proxy("manual");
    for tab in &tabs {
        if made {
            answers(tab, STATE, "closed");
        }
        answers(tab, MAKE, OFF);
    }
    answers(&open("third"), MAKE, OFF);

    set_proxy("none");
    for tab in &tabs {
        answers(tab, MAKE, &before);
    }
}
