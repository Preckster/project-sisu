// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tab does not keep the process of every site that it has left (issue #1170): the first
//! address takes the place of `about:blank`, the pages that the histories keep alive have a bound
//! for the whole browser, and one that was let go comes back where it was.

use std::path::PathBuf;
use std::time::Duration;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{Server, make_body, make_server};
use servo::{JSValue, WebView, WebViewBuilder};
use servo_config::opts;
use url::Url;

use crate::common::{ServoTest, evaluate_javascript};
use crate::multiprocess::process_end::is_running;
use crate::{
    CONTENT_PROCESS_LIST_VARIABLE, comes_true, content_processes, spin_for_at_most, wait_for_title,
};

tests![
    test_the_first_address_takes_the_place_of_about_blank,
    test_the_tab_left_longest_ago_gives_up_its_page_first,
    test_a_page_let_go_at_once_comes_back_where_it_was_in_one_process,
    test_a_page_let_go_at_once_comes_back_where_it_was_in_several_processes,
];

fn engine(multiprocess: bool, kept_pages: i64) -> ServoTest {
    ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.session_history_max_kept_pages = kept_pages;
        builder.opts(opts).preferences(preferences)
    })
}

/// Every page has its path as its title and is long enough to scroll.
fn server() -> (Server, Url) {
    let (server, url) = make_server(
        |request: HyperRequest<Incoming>,
         response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let body = format!(
                "<!DOCTYPE html><title>{}</title><body style='height: 3000px'>",
                request.uri().path()
            );
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(body.into_bytes());
        },
    );
    (server, url.url().into_url())
}

/// The page `path` of the site of `host`.
fn address(server: &Url, host: &str, path: &str) -> Url {
    let mut url = server.join(path).expect("a path");
    url.set_host(Some(host)).expect("a host");
    url
}

fn open(servo_test: &ServoTest, url: Url, title: &str) -> WebView {
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .build();
    assert!(wait_for_title(servo_test, &webview, title));
    webview
}

fn process_list() -> PathBuf {
    PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of processes"),
    )
}

fn assert_ends(servo_test: &ServoTest, process: u32) {
    // Less than the time after which the first process ends one that does not end by itself.
    spin_for_at_most(servo_test, Duration::from_secs(5), || is_running(process));
    assert!(
        !is_running(process),
        "the process of the page is still there"
    );
}

fn test_the_first_address_takes_the_place_of_about_blank() {
    let list = process_list();
    let servo_test = engine(true, 8);
    let (_server, url) = server();
    let tab = open(&servo_test, Url::parse("about:blank").expect("a URL"), "");
    assert!(comes_true(
        &servo_test,
        &tab,
        "document.readyState == 'complete'"
    ));
    let processes = content_processes(&list);
    assert_eq!(processes.len(), 1, "{processes:?}");

    tab.load(address(&url, "127.0.0.1", "/first"));
    assert!(wait_for_title(&servo_test, &tab, "/first"));
    assert!(comes_true(&servo_test, &tab, "history.length == 1"));
    assert!(!tab.can_go_back());
    assert_ends(&servo_test, processes[0]);

    // Only the first one: the next is added.
    tab.load(address(&url, "127.0.0.1", "/second"));
    assert!(wait_for_title(&servo_test, &tab, "/second"));
    assert!(comes_true(&servo_test, &tab, "history.length == 2"));
}

/// Leave the page of `tab` scrolled, with a state and a mark that only the document itself has.
fn mark(servo_test: &ServoTest, tab: &WebView) {
    let script = "history.replaceState('kept', ''); scrollTo(0, 500); window.old = 1; scrollY";
    assert_eq!(
        evaluate_javascript(servo_test, tab.clone(), script),
        Ok(JSValue::Number(500.))
    );
}

/// The page that [`mark`] marked is loaded again, where it was.
const LOADED_AGAIN: &str = "window.old === undefined && history.state === 'kept' && scrollY == 500";

fn test_the_tab_left_longest_ago_gives_up_its_page_first() {
    let list = process_list();
    let servo_test = engine(true, 1);
    let (_server, url) = server();
    let first = open(&servo_test, address(&url, "127.0.0.1", "/first"), "/first");
    let second = open(
        &servo_test,
        address(&url, "127.0.0.1", "/second"),
        "/second",
    );
    let processes = content_processes(&list);
    assert_eq!(processes.len(), 2, "{processes:?}");

    for tab in [&first, &second] {
        mark(&servo_test, tab);
        tab.load(address(&url, "localhost", "/away"));
        assert!(wait_for_title(&servo_test, tab, "/away"));
    }
    assert_ends(&servo_test, processes[0]);
    assert!(is_running(processes[1]), "one page is kept");

    second.go_back(1);
    assert!(wait_for_title(&servo_test, &second, "/second"));
    assert!(comes_true(
        &servo_test,
        &second,
        "window.old === 1 && scrollY == 500"
    ));
    first.go_back(1);
    assert!(wait_for_title(&servo_test, &first, "/first"));
    assert!(comes_true(&servo_test, &first, LOADED_AGAIN));
}

/// With no page kept, the page is closed before it has said where it was left.
fn let_go_at_once(multiprocess: bool) {
    let servo_test = engine(multiprocess, 0);
    let (_server, url) = server();
    let tab = open(&servo_test, address(&url, "127.0.0.1", "/first"), "/first");
    mark(&servo_test, &tab);
    tab.load(address(&url, "localhost", "/away"));
    assert!(wait_for_title(&servo_test, &tab, "/away"));
    tab.go_back(1);
    assert!(wait_for_title(&servo_test, &tab, "/first"));
    assert!(comes_true(&servo_test, &tab, LOADED_AGAIN));
}

fn test_a_page_let_go_at_once_comes_back_where_it_was_in_one_process() {
    let_go_at_once(false);
}

fn test_a_page_let_go_at_once_comes_back_where_it_was_in_several_processes() {
    let_go_at_once(true);
}
