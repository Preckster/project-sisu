// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A content process that is killed (issue #88).

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use servo::{JSValue, WebViewBuilder};
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crate::{
    CONTENT_PROCESS_LIST_VARIABLE, content_processes, kill, page, spin_for_at_most, wait_for_title,
};

tests![test_notify_crashed];

/// Issue #88: a content process that is killed is reported to the embedder, once, for the tab that
/// had its page in it and for no other tab, and that tab can be loaded again.
fn test_notify_crashed() {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });

    // Two tabs, each in a content process of its own. The process of the first tab is the one
    // that is there when the first tab has loaded; the process of the second is the next one.
    let delegate_a = Rc::new(WebViewDelegateImpl::default());
    let tab_a = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page("tab A"))
        .delegate(delegate_a.clone())
        .build();
    let result = evaluate_javascript(&servo_test, tab_a.clone(), "document.title");
    assert_eq!(result, Ok(JSValue::String("tab A".into())));
    let before_b = content_processes(&list);

    let delegate_b = Rc::new(WebViewDelegateImpl::default());
    let tab_b = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page("tab B"))
        .delegate(delegate_b.clone())
        .build();
    let result = evaluate_javascript(&servo_test, tab_b.clone(), "document.title");
    assert_eq!(result, Ok(JSValue::String("tab B".into())));
    let after_b = content_processes(&list);

    let process_a = *before_b
        .last()
        .expect("Tab A should have a content process");
    assert!(
        after_b.len() > before_b.len(),
        "Tab B should have a content process of its own: {before_b:?} then {after_b:?}"
    );
    assert_eq!(delegate_a.crashes.get() + delegate_b.crashes.get(), 0);

    kill(process_a);

    // The embedder is told within the time that a request to the tab is given in the probe.
    let timed_out = spin_for_at_most(&servo_test, Duration::from_secs(5), || {
        delegate_a.crashes.get() == 0
    });
    assert!(
        !timed_out,
        "notify_crashed was not called within 5 seconds of the kill"
    );

    // Not twice, and not for the other tab: wait a while for anything that is still on its way.
    spin_for_at_most(&servo_test, Duration::from_secs(2), || true);
    assert_eq!(
        delegate_a.crashes.get(),
        1,
        "notify_crashed should be called once for the tab whose process was killed"
    );
    assert_eq!(
        delegate_b.crashes.get(),
        0,
        "notify_crashed should not be called for the other tab"
    );

    // The tab that crashed can be loaded again, and the other one never stopped working.
    tab_a.load(page("tab A again"));
    assert!(
        wait_for_title(&servo_test, &tab_a, "tab A again"),
        "The tab should load a page again after its content process was killed"
    );
    assert!(wait_for_title(&servo_test, &tab_b, "tab B"));
    assert_eq!(delegate_a.crashes.get(), 1);
    assert_eq!(delegate_b.crashes.get(), 0);
}
