// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window (the embedder) is told about each request: whether the engine is reading
//! ahead, whether it is a background refresh, whether a connection is kept open, where a
//! redirect points to, and whether the engine has already refused the request
//! (`docs/design/blocker-lists.md`, rules BQ3, BQ6 and BQ12, and section 14, follow-up 3).

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use content_security_policy::Destination;
use crossbeam_channel::{Receiver, unbounded};
use embedder_traits::{GenericEmbedderProxy, WebResourceRequest, WebResourceResponseMsg};
use http::StatusCode;
use http::header::{self, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::Incoming;
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::connector::CACertificates;
use net::download::is_download;
use net::embedder::NetToEmbedderMsg;
use net::protocols::ProtocolRegistry;
use net::resource_thread::new_core_resource_thread;
use net::test_util::make_server;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    InsecureRequestsPolicy, Origin, Referrer, RequestBuilder, RequestClient, RequestMode,
    RequestPurpose,
};
use net_traits::response::Response;
use net_traits::{
    CoreResourceMsg, FetchChannels, FetchResponseMsg, ResourceFetchTiming, ResourceTimingType,
};
use profile_traits::mem::ProfilerChan as MemProfilerChan;
use profile_traits::time::ProfilerChan;
use servo_base::generic_channel::{self, GenericCallback};
use servo_base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use servo_url::ServoUrl;
use tempfile::TempDir;

use crate::{create_generic_embedder_proxy_and_receiver, fetch_with_context, new_fetch_context};

const WAIT: Duration = Duration::from_secs(10);

/// An embedder that lets every request go and hands each `WebResourceRequest` it was asked
/// about to the test, in the order it was asked.
fn recording_embedder() -> (
    GenericEmbedderProxy<NetToEmbedderMsg>,
    Receiver<WebResourceRequest>,
) {
    let (embedder_proxy, embedder_receiver) = create_generic_embedder_proxy_and_receiver();
    let (request_sender, request_receiver) = unbounded();
    std::thread::spawn(move || {
        while let Ok(message) = embedder_receiver.recv() {
            if let NetToEmbedderMsg::WebResourceRequested(_, request, response_sender) = message {
                let _ = request_sender.send(request);
                let _ = response_sender.send(WebResourceResponseMsg::DoNotIntercept);
            }
        }
    });
    (embedder_proxy, request_receiver)
}

fn plain_page_handler(
    _: HyperRequest<Incoming>,
    response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>,
) {
    *response.body_mut() = crate::make_body(b"page".to_vec());
}

/// Starts the tests' async runtime (the nextest run gives each test a process of its own), by
/// starting a server that the test does not use.
fn start_async_runtime() -> impl Sized {
    make_server(plain_page_handler)
}

/// A request that the page made itself has none of the new marks.
#[test]
fn test_pages_own_request_has_no_marks() {
    let (server, url) = make_server(plain_page_handler);
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .policy_container(Default::default())
        .build();
    let response = fetch_with_context(request, &mut context);
    let _ = server.close();
    assert!(!response.is_network_error());

    let seen = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(seen.url, url.url());
    assert!(!seen.is_reading_ahead);
    assert!(!seen.is_background_refresh);
    assert!(!seen.keeps_connection_open);
    assert!(!seen.is_redirect);
    assert!(!seen.is_own_download);
    assert_eq!(seen.redirect_url, None);
    assert!(!seen.is_already_refused);
    // No document made it, so none names a page.
    assert_eq!(seen.page_url, None);
}

/// The page of a request is the one that the document which made it names, so that the window
/// need not ask the tab, whose address still names the previous page while the tab moves
/// (issue #389). A frame's request names the tab's page, not the frame's own address.
#[test]
fn test_request_carries_the_page_of_its_document() {
    let (server, url) = make_server(plain_page_handler);
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let page = ServoUrl::parse("https://news.example/story?page=2").unwrap();
    let client =
        |top_level_url: Option<ServoUrl>, is_nested_browsing_context: bool| RequestClient {
            preloaded_resources: Default::default(),
            policy_container: Default::default(),
            origin: Origin::Origin(url.origin()),
            is_nested_browsing_context,
            insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
            upgrade_insecure_navigations_set: Default::default(),
            has_trustworthy_ancestor_origin: false,
            network_partition_key: None,
            top_level_url,
        };
    let builder = || {
        // No referrer, as under `no-referrer`: the page can only come from the client.
        RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
            .origin(url.origin())
            .policy_container(Default::default())
    };

    let from_page = builder().client(client(Some(page.clone()), false)).build();
    let from_frame = builder().client(client(Some(page.clone()), true)).build();
    let from_nothing = builder().client(client(None, false)).build();
    for request in [from_page, from_frame, from_nothing] {
        let response = fetch_with_context(request, &mut context);
        assert!(!response.is_network_error());
    }
    let _ = server.close();

    let seen = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(seen.referrer_url, None);
    assert_eq!(seen.page_url, Some(page.clone()));
    // A frame's request names the tab's page too.
    assert_eq!(requests.recv_timeout(WAIT).unwrap().page_url, Some(page));
    // A client that does not know the page says none.
    assert_eq!(requests.recv_timeout(WAIT).unwrap().page_url, None);
}

/// The tab's own document is the answer to a navigation of the tab's page, and nothing else that
/// says it is for a document: the window lets it go without asking its blocker (BQ5). A frame that
/// follows a link asks for a document too, and a process can write the word on any request
/// (check 42 of `docs/design/process-broker.md`).
#[test]
fn test_only_a_navigation_of_the_tabs_page_is_for_the_main_frame() {
    let (server, url) = make_server(plain_page_handler);
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);
    for (mode, is_nested_browsing_context, expected) in [
        (RequestMode::Navigate, false, true),
        (RequestMode::Navigate, true, false),
        (RequestMode::SameOrigin, false, false),
        (RequestMode::NoCors, false, false),
    ] {
        let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
            .origin(url.origin())
            .policy_container(Default::default())
            .mode(mode.clone())
            .destination(Destination::Document)
            .client(RequestClient {
                preloaded_resources: Default::default(),
                policy_container: Default::default(),
                origin: Origin::Origin(url.origin()),
                is_nested_browsing_context,
                insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
                upgrade_insecure_navigations_set: Default::default(),
                has_trustworthy_ancestor_origin: false,
                network_partition_key: None,
                top_level_url: None,
            })
            .build();
        fetch_with_context(request, &mut context);
        let seen = requests.recv_timeout(WAIT).unwrap();
        assert_eq!(
            seen.is_for_main_frame, expected,
            "{mode:?}, in a frame: {is_nested_browsing_context}"
        );
    }
    let _ = server.close();
}

/// Only the navigation of a tab's own page can be a download, whatever else says that it is for a
/// document (check 42 of `docs/design/process-broker.md`, rule DL1 of `docs/design/ux/downloads.md`).
#[test]
fn test_only_a_navigation_of_a_top_level_page_is_a_download() {
    let url = ServoUrl::parse("https://www.example/file").unwrap();
    let mut attachment = Response::new(
        url.clone(),
        ResourceFetchTiming::new(ResourceTimingType::Navigation),
    );
    attachment.headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"a.zip\""),
    );
    let request = |mode, destination, is_nested_browsing_context: Option<bool>| {
        let builder = RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            UrlWithBlobClaim::for_url(url.clone()).expect("not a blob address"),
            Referrer::NoReferrer,
        )
        .origin(url.origin())
        .mode(mode)
        .destination(destination);
        match is_nested_browsing_context {
            Some(is_nested_browsing_context) => builder.client(RequestClient {
                preloaded_resources: Default::default(),
                policy_container: Default::default(),
                origin: Origin::Origin(url.origin()),
                is_nested_browsing_context,
                insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
                upgrade_insecure_navigations_set: Default::default(),
                has_trustworthy_ancestor_origin: false,
                network_partition_key: None,
                top_level_url: None,
            }),
            None => builder,
        }
        .build()
    };
    use Destination::{Document, IFrame};
    use RequestMode::{CorsMode, Navigate, NoCors, SameOrigin};
    assert!(is_download(
        &request(Navigate, Document, Some(false)),
        &attachment
    ));
    for (what, request) in [
        ("same-origin", request(SameOrigin, Document, Some(false))),
        ("cors", request(CorsMode, Document, Some(false))),
        ("no-cors", request(NoCors, Document, Some(false))),
        ("a frame's", request(Navigate, Document, Some(true))),
        ("for a frame", request(Navigate, IFrame, Some(false))),
        ("no client", request(Navigate, Document, None)),
    ] {
        assert!(!is_download(&request, &attachment), "{what}");
    }
}

/// What the engine fetches while it reads ahead is marked, and what the page asks for
/// later is not (BQ3).
#[test]
fn test_reading_ahead_is_marked() {
    let (server, url) = make_server(plain_page_handler);
    let (embedder_proxy, requests) = recording_embedder();

    let (tx, _rx) = generic_channel::channel().unwrap();
    let (mtx, _mrx) = generic_channel::channel().unwrap();
    let (exit_sender, exit_receiver) = generic_channel::oneshot().unwrap();
    let temporary_directory = TempDir::new().unwrap();
    let (resource_thread, _private_resource_thread) = new_core_resource_thread(
        None,
        ProfilerChan(Some(tx)),
        MemProfilerChan(mtx),
        embedder_proxy,
        temporary_directory.path().to_owned(),
        temporary_directory.path().to_owned(),
        CACertificates::Default,
        false, /* ignore_certificate_errors */
        Arc::new(ProtocolRegistry::with_internal_protocols()),
    );

    let builder = || {
        RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
            .origin(url.origin())
            .pipeline_id(Some(TEST_PIPELINE_ID))
            .policy_container(Default::default())
    };

    // What the parser fetches ahead of itself goes by this channel
    // (`components/script/dom/servoparser/prefetch.rs`).
    resource_thread
        .send(CoreResourceMsg::Fetch(builder(), FetchChannels::Prefetch))
        .unwrap();
    let read_ahead = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(read_ahead.url, url.url());
    assert!(read_ahead.is_reading_ahead);
    assert!(!read_ahead.is_background_refresh);
    assert!(!read_ahead.is_already_refused);

    // A page's own request for the same address, made through a channel of its own, is not.
    let (callback, response_receiver) =
        GenericCallback::<FetchResponseMsg>::new_blocking().unwrap();
    resource_thread
        .send(CoreResourceMsg::Fetch(
            builder(),
            FetchChannels::ResponseMsg(callback),
        ))
        .unwrap();
    let own = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(own.url, url.url());
    assert!(!own.is_reading_ahead);
    drop(response_receiver);

    let _ = server.close();
    resource_thread
        .send(CoreResourceMsg::Exit(exit_sender))
        .unwrap();
    exit_receiver.recv().unwrap();
}

/// The same marks are on the request, whatever channel carries it.
#[test]
fn test_purpose_is_kept_by_the_builder() {
    let url = ServoUrl::parse("https://example.org/").unwrap();
    let builder = || {
        RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            net_traits::blob_url_store::UrlWithBlobClaim::new(url.clone(), None),
            Referrer::NoReferrer,
        )
    };
    assert_eq!(builder().build().purpose, RequestPurpose::Normal);
    assert_eq!(
        builder()
            .purpose(RequestPurpose::ReadingAhead)
            .build()
            .purpose,
        RequestPurpose::ReadingAhead
    );
    assert_eq!(
        builder()
            .purpose(RequestPurpose::BackgroundRefresh)
            .build()
            .purpose,
        RequestPurpose::BackgroundRefresh
    );
}

/// The embedder's own download says that it is one, so that the window does not put it to the
/// content blocker (issue #787).
#[test]
fn test_own_download_is_marked() {
    let (server, url) = make_server(plain_page_handler);
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let request = RequestBuilder::new(None, url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .policy_container(Default::default())
        .purpose(RequestPurpose::OwnDownload)
        .build();
    let response = fetch_with_context(request, &mut context);
    let _ = server.close();
    assert!(!response.is_network_error());

    let seen = requests.recv_timeout(WAIT).unwrap();
    assert!(seen.is_own_download);
    assert!(!seen.is_background_refresh && !seen.is_reading_ahead);
}

/// When the engine serves a kept copy and fetches a fresh one in the background, the
/// refresh is marked and the page's own two requests are not (BQ6).
#[test]
fn test_background_refresh_is_marked() {
    let handler = |_: HyperRequest<Incoming>,
                   response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("max-age=0, stale-while-revalidate=30"),
        );
        *response.body_mut() = crate::make_body(b"cached".to_vec());
    };
    let (server, url) = make_server(handler);
    let (embedder_proxy, requests) = recording_embedder();
    // One context, so that both fetches use the same cache.
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .policy_container(Default::default())
        .build();

    // Cold: from the server. Warm: the kept copy is stale, is served at once, and a fresh
    // copy is fetched in the background.
    let _ = fetch_with_context(request.clone(), &mut context);
    let _ = fetch_with_context(request, &mut context);

    let first = requests.recv_timeout(WAIT).unwrap();
    let second = requests.recv_timeout(WAIT).unwrap();
    let refresh = requests.recv_timeout(WAIT).unwrap();
    let _ = server.close();

    assert!(!first.is_background_refresh && !first.is_reading_ahead);
    assert!(!second.is_background_refresh && !second.is_reading_ahead);
    assert!(refresh.is_background_refresh);
    assert!(!refresh.is_reading_ahead);
    assert_eq!(refresh.url, url.url());
}

/// A redirect is asked about with the address it points to (the site button's rule SN6).
#[test]
fn test_redirect_gives_the_address_it_points_to() {
    let handler = |request: HyperRequest<Incoming>,
                   response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
        if request.uri().path() == "/" {
            *response.status_mut() = StatusCode::FOUND;
            response
                .headers_mut()
                .insert(header::LOCATION, HeaderValue::from_static("target"));
        } else {
            *response.body_mut() = crate::make_body(b"target".to_vec());
        }
    };
    let (server, url) = make_server(handler);
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .policy_container(Default::default())
        .build();
    let response = fetch_with_context(request, &mut context);
    let _ = server.close();
    assert!(!response.is_network_error());

    let target = ServoUrl::parse(&format!("{}target", url.url())).unwrap();

    let first = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(first.url, url.url());
    assert!(!first.is_redirect);
    assert_eq!(first.redirect_url, None);

    let after_redirect = requests.recv_timeout(WAIT).unwrap();
    assert!(after_redirect.is_redirect);
    // `url` is still the first address; the new field is the one the redirect points to.
    assert_eq!(after_redirect.url, url.url());
    assert_eq!(after_redirect.redirect_url, Some(target));
}

/// A request that opens a connection that is kept open says so. The request goes to a port
/// that a request may not use, so that the engine refuses it before it looks for the
/// WebSocket's own channels, which the test does not have; the question to the window is
/// asked all the same.
#[test]
fn test_connection_kept_open_is_marked() {
    let _runtime = start_async_runtime();
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    // The engine turns the scheme of a WebSocket request into http or https before it
    // fetches it (`websocket_connect` in `components/net/resource_thread.rs`).
    let url = ServoUrl::parse("http://127.0.0.1:6000/").unwrap();
    let request = RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        net_traits::blob_url_store::UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .origin(url.origin())
    .mode(RequestMode::WebSocket {
        protocols: vec![],
        original_url: ServoUrl::parse("ws://127.0.0.1:6000/").unwrap(),
    })
    .policy_container(Default::default())
    .build();
    let _ = fetch_with_context(request, &mut context);

    let seen = requests.recv_timeout(WAIT).unwrap();
    assert!(seen.keeps_connection_open);
    assert!(!seen.is_reading_ahead);
    assert!(!seen.is_background_refresh);
}

/// A request that the engine has refused by itself is marked as refused (BQ12). Port 6000
/// is on the list of ports that a request may not use, so nothing needs to be listening.
#[test]
fn test_request_already_refused_is_marked() {
    let _runtime = start_async_runtime();
    let (embedder_proxy, requests) = recording_embedder();
    let mut context = new_fetch_context(None, Some(embedder_proxy), None);

    let url = ServoUrl::parse("http://127.0.0.1:6000/").unwrap();
    let request = RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        net_traits::blob_url_store::UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .origin(url.origin())
    .policy_container(Default::default())
    .build();
    let response = fetch_with_context(request, &mut context);
    assert!(response.is_network_error());

    let seen = requests.recv_timeout(WAIT).unwrap();
    assert_eq!(seen.url, url);
    assert!(seen.is_already_refused);
    assert!(!seen.keeps_connection_open);
}
