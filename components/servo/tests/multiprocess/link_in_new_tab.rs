// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A link that the person opens in a new tab, with the process split (issue #1138): the load is
//! sent by the page's process, and names no page as its initiator. The first process must not
//! take it for one of its own, which it refuses from a content process.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use servo::{
    CreateNewWebViewRequest, MouseButton, RenderingContext, WebView, WebViewBuilder,
    WebViewDelegate,
};
use servo_config::opts;
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{ServoTest, click_at_point};
use crate::{spin_for_at_most, wait_for_title};

tests![test_link_opens_in_new_tab_in_several_processes];

struct NewTabDelegate {
    rendering_context: Rc<dyn RenderingContext>,
    opened: RefCell<Option<WebView>>,
}

impl WebViewDelegate for NewTabDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn request_create_new(&self, parent_webview: WebView, request: CreateNewWebViewRequest) {
        let webview = request
            .builder(self.rendering_context.clone())
            .delegate(parent_webview.delegate())
            .build();
        self.opened.borrow_mut().replace(webview);
    }
}

/// A click with the middle button on a link opens it in a new tab, which loads it.
fn test_link_opens_in_new_tab_in_several_processes() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    });
    let delegate = Rc::new(NewTabDelegate {
        rendering_context: servo_test.rendering_context.clone(),
        opened: RefCell::new(None),
    });
    let page = "data:text/html,<!DOCTYPE html><title>opener</title><body style='margin:0'>\
                <a href='data:text/html,<title>opened</title>' \
                style='display:block;width:200px;height:200px'>a link</a>";
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse(page).expect("The URL of the page should be valid"))
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &webview, "opener"));

    // A picture of the page is taken once it is laid out, and a click then finds the link.
    let pictured = Rc::new(Cell::new(false));
    webview.take_screenshot(None, {
        let pictured = pictured.clone();
        move |result| pictured.set(result.is_ok())
    });
    assert!(
        !spin_for_at_most(&servo_test, Duration::from_secs(10), || !pictured.get()),
        "no picture of the page could be taken"
    );
    click_at_point(
        &webview,
        DevicePoint::new(50.0, 50.0),
        MouseButton::Auxiliary,
    );

    let no_tab = || delegate.opened.borrow().is_none();
    assert!(
        !spin_for_at_most(&servo_test, Duration::from_secs(10), no_tab),
        "no new tab was asked for"
    );
    let opened = delegate.opened.borrow().clone().expect("a new tab");
    assert!(
        wait_for_title(&servo_test, &opened, "opened"),
        "the new tab did not load the link"
    );
}
