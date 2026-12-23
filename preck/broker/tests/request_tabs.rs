// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tab that a request is for (issue #717, check 42, F47 of
//! `docs/design/process-broker.md`): `tab_of_the_process` and `for_a_tab_of_the_process` in
//! `src/resource.rs`, and `ProcessRecord::webview_for_a_request`.
//!
//! The network tells the window of a request for the tab that the request names, and asks that tab
//! for a password. The process writes the name. The tests say which tab a process may name, for
//! every way to send a request, and that what an honest page, frame or worker sends goes on.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{RedirectMode, Referrer, RequestBuilder, RequestMode};
use net_traits::response::ResponseInit;
use net_traits::{CoreResourceMsg, FetchChannels, FetchResponseMsg};
use preck_broker::{ProcessRecord, RELEASED_GRACE, resource};
use servo_base::generic_channel::{GenericCallback, lazy_callback};
use servo_base::id::{
    Index, PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::IdNamespace;

const OWN: &str = "http://www.own.example/page.html";
const NEXT: &str = "http://www.own.example/next.html";

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).expect("an address")
}

fn page(index: u32) -> PipelineId {
    PipelineId {
        namespace_id: PipelineNamespaceId(1),
        index: Index::new(index).expect("an index"),
    }
}

/// `N` tabs of one window. (The namespace of ids is one for each thread, and each test runs on a
/// thread of its own, so a test calls this once.)
fn tabs<const N: usize>() -> [WebViewId; N] {
    PipelineNamespace::install(PipelineNamespaceId(9));
    std::array::from_fn(|_| WebViewId::new(PainterId::from(IdNamespace(3))))
}

/// The process of one page of `OWN`, `page(1)`, in `tab`.
fn process_with_a_page_in(tab: WebViewId) -> Arc<ProcessRecord> {
    let record = ProcessRecord::quiet("test");
    record.hold_url(&url(OWN));
    record.hold_pipeline(page(1), tab, &url(OWN));
    record
}

/// The page left the process longer ago than the process may go on naming it.
fn leave(record: &ProcessRecord, page: PipelineId) {
    record.release_pipeline_at(
        page,
        Instant::now() - RELEASED_GRACE - Duration::from_secs(1),
    );
}

fn request(tab: Option<WebViewId>, page: Option<PipelineId>, mode: RequestMode) -> RequestBuilder {
    RequestBuilder::new(
        tab,
        UrlWithBlobClaim::for_url(url(OWN)).expect("not a blob address"),
        Referrer::NoReferrer,
    )
    .origin(url(OWN).origin())
    .mode(mode)
    .pipeline_id(page)
    .redirect_mode(RedirectMode::Manual)
}

fn callback() -> (
    GenericCallback<FetchResponseMsg>,
    mpsc::Receiver<FetchResponseMsg>,
) {
    let (sender, received) = mpsc::channel();
    let callback = GenericCallback::new(move |message| {
        if let Ok(message) = message {
            let _ = sender.send(message);
        }
    })
    .expect("a callback");
    (callback, received)
}

fn fetch(builder: RequestBuilder) -> CoreResourceMsg {
    CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback().0))
}

fn websocket(tab: Option<WebViewId>) -> CoreResourceMsg {
    let mode = RequestMode::WebSocket {
        protocols: Vec::new(),
        original_url: url("ws://www.own.example/socket"),
    };
    let (_actions, action_receiver) = lazy_callback();
    CoreResourceMsg::Fetch(
        request(tab, Some(page(1)), mode),
        FetchChannels::WebSocket {
            event_sender: profile_traits::generic_callback::GenericCallback::new(|_| {})
                .expect("a callback"),
            action_receiver,
        },
    )
}

/// The redirect from `OWN` to `NEXT`, followed for `page` in `tab`.
fn redirect(tab: Option<WebViewId>, page: PipelineId) -> CoreResourceMsg {
    CoreResourceMsg::FetchRedirect(
        request(tab, Some(page), RequestMode::Navigate),
        ResponseInit {
            url: url(OWN),
            headers: http::HeaderMap::new(),
            status_code: 302,
            referrer: None,
            location_url: Some(Ok(url(NEXT))),
        },
        callback().0,
    )
}

/// The tab that a request is passed on for, or why it is refused.
fn passed_for(
    record: &Arc<ProcessRecord>,
    message: CoreResourceMsg,
) -> Result<Option<WebViewId>, String> {
    match resource::rule(record, message) {
        Some(CoreResourceMsg::Fetch(builder, _) | CoreResourceMsg::FetchRedirect(builder, ..)) => {
            Ok(builder.target_webview_id)
        },
        Some(other) => panic!("not a request: {other:?}"),
        None => Err(record.refusals().last().expect("a refusal").reason.clone()),
    }
}

/// Every way to send a request that is no navigation, for `tab`.
fn requests_for(tab: Option<WebViewId>) -> Vec<(&'static str, CoreResourceMsg)> {
    let of = |mode| request(tab, Some(page(1)), mode);
    vec![
        ("no-cors", fetch(of(RequestMode::NoCors))),
        ("cors", fetch(of(RequestMode::CorsMode))),
        ("same-origin", fetch(of(RequestMode::SameOrigin))),
        (
            "a request that names no page",
            fetch(request(tab, None, RequestMode::NoCors)),
        ),
        (
            "a prefetch",
            CoreResourceMsg::Fetch(of(RequestMode::NoCors), FetchChannels::Prefetch),
        ),
        ("a WebSocket", websocket(tab)),
    ]
}

/// A page and its dedicated workers name the tab that the page is in: a dedicated worker is a
/// thread of the page's process and names the page's tab and number.
#[test]
fn check_42_a_request_for_a_tab_that_the_process_never_held_is_refused() {
    let [own, foreign] = tabs();
    let record = process_with_a_page_in(own);
    for (name, message) in requests_for(Some(own)) {
        assert_eq!(passed_for(&record, message), Ok(Some(own)), "{name}");
    }
    assert_eq!(record.refused(), 0);
    let mut refused = 0;
    for (name, message) in requests_for(Some(foreign)) {
        let reason = passed_for(&record, message).expect_err(name);
        assert!(reason.contains("of which it never held a page"), "{reason}");
        refused += 1;
        assert_eq!(record.refused(), refused, "{name}");
    }

    // The page that asked is told.
    let (callback, received) = callback();
    let message = CoreResourceMsg::Fetch(
        request(Some(foreign), Some(page(1)), RequestMode::NoCors),
        FetchChannels::ResponseMsg(callback),
    );
    assert!(resource::rule(&record, message).is_none());
    let answer = received.recv_timeout(Duration::from_secs(10));
    assert!(
        matches!(answer, Ok(FetchResponseMsg::ProcessResponse(_, Err(_)))),
        "{answer:?}"
    );
}

/// What a request without a tab may do: it goes on as it is, for no tab. The engine sends
/// `navigator.sendBeacon`, the reports of a page's policy and the pictures of a notification so.
#[test]
fn check_42_a_request_without_a_tab_goes_on_without_one() {
    let [own] = tabs();
    let record = process_with_a_page_in(own);
    for (name, message) in requests_for(None) {
        assert_eq!(passed_for(&record, message), Ok(None), "{name}");
    }
    assert_eq!(record.refused(), 0);
}

/// A navigation is the request that a password is asked for, so it is for the tab of its own page:
/// not for no tab, not for another process's tab, and not for another tab of the same process.
#[test]
fn check_42_a_navigation_is_for_the_tab_of_its_page() {
    let [own, second, foreign] = tabs();
    let navigation = |tab| fetch(request(tab, Some(page(1)), RequestMode::Navigate));
    let followed = |tab| redirect(tab, page(1));
    type Navigation<'a> = &'a dyn Fn(Option<WebViewId>) -> CoreResourceMsg;
    let ways: [(&str, Navigation); 2] = [("Fetch", &navigation), ("FetchRedirect", &followed)];
    for (name, message) in ways {
        let record = process_with_a_page_in(own);
        record.hold_pipeline(page(2), second, &url(OWN));
        record.name_page(page(1), &url(OWN));
        record.hold_answer(page(1), &url(OWN), Some(&url(NEXT)));
        for tab in [None, Some(second), Some(foreign)] {
            let reason = passed_for(&record, message(tab)).expect_err(name);
            assert!(
                reason.contains("not a page of its own in that tab"),
                "{name}: {reason}"
            );
        }
        // The refusals used nothing up: the page's own navigation goes on.
        assert_eq!(
            passed_for(&record, message(Some(own))),
            Ok(Some(own)),
            "{name}"
        );
    }
}

/// A frame of another site is a page of its own process, in the tab of the page that framed it.
#[test]
fn check_42_a_frame_of_another_site_asks_for_the_tab_that_it_is_in() {
    let [framed_in, elsewhere] = tabs();
    let record = ProcessRecord::quiet("frame");
    record.hold_url(&url(OWN));
    record.hold_pipeline_as(page(1), framed_in, &url(OWN), true);
    record.name_page(page(1), &url(OWN));
    let navigation = |tab| fetch(request(Some(tab), Some(page(1)), RequestMode::Navigate));
    assert!(passed_for(&record, navigation(elsewhere)).is_err());
    assert_eq!(
        passed_for(&record, navigation(framed_in)),
        Ok(Some(framed_in))
    );
    for (name, message) in requests_for(Some(framed_in)) {
        assert_eq!(passed_for(&record, message), Ok(Some(framed_in)), "{name}");
    }
    for (name, message) in requests_for(Some(elsewhere)) {
        assert!(passed_for(&record, message).is_err(), "{name}");
    }
}

/// The process hears a little later that a page was closed, and names its tab until then.
#[test]
fn check_42_a_tab_that_was_just_closed_is_still_named() {
    let [closed, open] = tabs();
    let record = process_with_a_page_in(closed);
    record.hold_pipeline(page(2), open, &url(OWN));
    record.name_page(page(1), &url(OWN));
    record.release_pipeline(page(1));
    for (name, message) in requests_for(Some(closed)) {
        assert_eq!(passed_for(&record, message), Ok(Some(closed)), "{name}");
    }
    let navigation = fetch(request(Some(closed), Some(page(1)), RequestMode::Navigate));
    assert_eq!(passed_for(&record, navigation), Ok(Some(closed)));
}

/// A tab that the process left long ago may show another site by now. A request that names it goes
/// on, for a tab that the process holds or for none; a navigation of the page that left does not.
#[test]
fn check_42_a_request_for_a_tab_that_the_process_left_goes_on_for_one_that_it_holds() {
    let [left, open, newest] = tabs();
    let record = process_with_a_page_in(left);
    record.hold_pipeline(page(3), newest, &url(OWN));
    record.hold_pipeline(page(2), open, &url(OWN));
    record.name_page(page(1), &url(OWN));
    leave(&record, page(1));
    for (name, message) in requests_for(Some(left)) {
        assert_eq!(passed_for(&record, message), Ok(Some(open)), "{name}");
    }
    let navigation = fetch(request(Some(left), Some(page(1)), RequestMode::Navigate));
    assert!(passed_for(&record, navigation).is_err());

    leave(&record, page(2));
    leave(&record, page(3));
    for (name, message) in requests_for(Some(left)) {
        assert_eq!(passed_for(&record, message), Ok(None), "{name}");
    }
}

/// A shared worker names the tab of the page that made it for as long as it runs. Its manager's
/// record holds each page that connected (`Constellation::shared_worker_script_sender`).
#[test]
fn check_42_a_shared_worker_outlives_the_tab_that_made_it() {
    let [maker, second, stranger] = tabs();
    let record = ProcessRecord::for_origin("SharedWorkerManager(test)", &url(OWN).origin());
    record.hold_pipeline(page(1), maker, &url(OWN));
    let of_the_worker = |tab| fetch(request(Some(tab), Some(page(1)), RequestMode::CorsMode));
    assert_eq!(
        passed_for(&record, of_the_worker(maker)),
        Ok(Some(maker)),
        "the worker's page is there"
    );
    // A page in a second tab connects, and the first is closed.
    record.hold_pipeline(page(2), second, &url(OWN));
    leave(&record, page(1));
    assert_eq!(
        passed_for(&record, of_the_worker(maker)),
        Ok(Some(second)),
        "the second page keeps the worker"
    );
    // The last page is closed: the worker may run on for a moment.
    leave(&record, page(2));
    assert_eq!(passed_for(&record, of_the_worker(maker)), Ok(None));
    assert_eq!(record.refused(), 0);
    // No page of this tab ever connected.
    assert!(passed_for(&record, of_the_worker(stranger)).is_err());
}

/// A service worker's manager holds no page. It asks for the worker's script for no tab
/// (`serviceworkerglobalscope.rs`); what the worker itself asks for goes through the gate of the
/// page that registered it, which is the case of a tab that the process left.
#[test]
fn check_42_a_service_workers_manager_asks_for_no_tab() {
    let [any] = tabs();
    let record = ProcessRecord::for_origin("ServiceWorkerManager(test)", &url(OWN).origin());
    let script = |tab| fetch(request(tab, None, RequestMode::SameOrigin));
    assert_eq!(passed_for(&record, script(None)), Ok(None));
    assert!(passed_for(&record, script(Some(any))).is_err());
}

/// The memory of the tabs that were left is bounded, and the one that was left first goes first.
#[test]
fn check_42_the_tab_that_was_left_first_is_forgotten_first() {
    let [first, again, one_more] = tabs();
    let record = process_with_a_page_in(first);
    record.hold_pipeline(page(2), again, &url(OWN));
    leave(&record, page(1));
    leave(&record, page(2));
    let mut others = Vec::new();
    for index in 0..1023 {
        let tab = WebViewId::new(PainterId::from(IdNamespace(3)));
        others.push(tab);
        record.hold_pipeline(page(10 + index), tab, &url(OWN));
        leave(&record, page(10 + index));
        // A page of the same tab again: the tab is remembered once, as the one left last.
        record.hold_pipeline(page(2), again, &url(OWN));
        leave(&record, page(2));
    }
    assert!(!record.has_held_webview(first));
    assert!(record.has_held_webview(others[0]));
    assert!(record.has_held_webview(again));
    record.hold_pipeline(page(5), one_more, &url(OWN));
    leave(&record, page(5));
    assert!(!record.has_held_webview(others[0]));
    assert!(record.has_held_webview(again));
}
