// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A content process is given a channel to Bluetooth only while `dom_bluetooth_enabled` is on.
//!
//! The test interface (`window.testRunner`, under a preference of its own) sends into that channel,
//! so it says whether the process of its page holds one.

#![cfg(feature = "bluetooth")]

use std::rc::Rc;

use servo::{JSValue, Preferences, WebViewBuilder};
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

tests![
    test_multiprocess_no_bluetooth_channel_while_the_preference_is_off,
    test_multiprocess_bluetooth_channel_while_the_preference_is_on,
];

/// Starts Servo with several processes and returns what a page's process says to a request for a
/// mock Bluetooth adapter.
fn ask_for_bluetooth(enabled: bool) -> Result<JSValue, servo::JavaScriptEvaluationError> {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.dom_bluetooth_enabled = enabled;
        preferences.dom_bluetooth_testing_enabled = true;
        builder.opts(opts).preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate)
        .build();

    evaluate_javascript(
        &servo_test,
        webview,
        "try { window.testRunner.setBluetoothMockDataSet('NotPresentAdapter'); 'given' } \
         catch (error) { error.name }",
    )
}

fn test_multiprocess_no_bluetooth_channel_while_the_preference_is_off() {
    assert_eq!(
        ask_for_bluetooth(false),
        Ok(JSValue::String("NotFoundError".into()))
    );
}

fn test_multiprocess_bluetooth_channel_while_the_preference_is_on() {
    assert_eq!(ask_for_bluetooth(true), Ok(JSValue::String("given".into())));
}
