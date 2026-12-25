// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A request that needs a preflight never goes out without one (issue #1035, check 47 of
//! `docs/design/process-broker.md`), and what an honest page sends without the flags goes on.

use std::sync::Arc;

use http::{HeaderMap, HeaderName, HeaderValue, Method};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Destination, RedirectMode, Referrer, RequestBuilder, RequestMode};
use net_traits::{CoreResourceMsg, FetchChannels};
use preck_broker::{ProcessRecord, resource};
use servo_base::generic_channel::GenericCallback;
use servo_base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

const OWN: &str = "http://www.own.example/page.html";

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).expect("an address")
}

fn process() -> Arc<ProcessRecord> {
    let record = ProcessRecord::quiet("test");
    record.hold_url(&url(OWN));
    record.hold_pipeline(TEST_PIPELINE_ID, TEST_WEBVIEW_ID, &url(OWN));
    record.name_page(TEST_PIPELINE_ID, &url(OWN));
    record
}

fn request(mode: RequestMode, method: &str, headers: &[(&str, &str)]) -> RequestBuilder {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        map.append(
            HeaderName::from_bytes(name.as_bytes()).expect("a name"),
            HeaderValue::from_str(value).expect("a value"),
        );
    }
    RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        UrlWithBlobClaim::for_url(url(OWN)).expect("not a blob address"),
        Referrer::NoReferrer,
    )
    .origin(url(OWN).origin())
    .mode(mode)
    .method(Method::from_bytes(method.as_bytes()).expect("a method"))
    .headers(map)
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .redirect_mode(RedirectMode::Manual)
}

/// Why the request is refused, or `None` if it goes on.
fn refused(builder: RequestBuilder) -> Option<String> {
    let record = process();
    let callback = GenericCallback::new(|_| {}).expect("a callback");
    let message = CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback));
    match resource::rule(&record, message) {
        Some(_) => None,
        None => Some(record.refusals().last().expect("a refusal").reason.clone()),
    }
}

#[track_caller]
fn assert_refused(builder: RequestBuilder, what: &str) {
    let reason = refused(builder).expect("refused");
    assert!(
        reason.contains(what) && reason.contains("and no preflight"),
        "{reason}"
    );
}

#[test]
fn check_47_a_method_that_needs_a_preflight_is_refused_without_one() {
    for method in ["PUT", "DELETE", "PATCH", "PROPFIND"] {
        for mode in [
            RequestMode::CorsMode,
            RequestMode::NoCors,
            RequestMode::Navigate,
        ] {
            assert_refused(request(mode, method, &[]), &format!("method {method}"));
        }
        // No flag helps outside mode `cors`: the network makes no preflight there.
        for mode in [RequestMode::NoCors, RequestMode::Navigate] {
            let flagged = request(mode, method, &[])
                .unsafe_request(true)
                .use_cors_preflight(true);
            assert_refused(flagged, &format!("method {method}"));
        }
    }
}

#[test]
fn check_47_a_header_that_needs_a_preflight_is_refused_without_one() {
    for (name, value) in [
        ("authorization", "Basic eA=="),
        ("x-own", "1"),
        ("content-type", "application/json"),
        ("range", "bytes=-5"),
    ] {
        for mode in [RequestMode::CorsMode, RequestMode::NoCors] {
            for method in ["GET", "POST"] {
                assert_refused(
                    request(mode.clone(), method, &[("accept", "*/*"), (name, value)]),
                    &format!("header {name}"),
                );
            }
        }
        let flagged = request(RequestMode::NoCors, "GET", &[(name, value)]).unsafe_request(true);
        assert_refused(flagged, &format!("header {name}"));
    }
}

/// With either flag the network asks the other site first.
#[test]
fn check_47_a_request_that_is_asked_about_goes_on() {
    let request = || request(RequestMode::CorsMode, "PUT", &[("x-own", "1")]);
    assert_eq!(refused(request().unsafe_request(true)), None);
    assert_eq!(refused(request().use_cors_preflight(true)), None);
}

#[test]
fn check_47_what_needs_no_preflight_goes_on() {
    let headers = [
        ("accept", "text/event-stream"),
        ("accept-language", "en"),
        ("content-type", "text/plain"),
        ("range", "bytes=0-"),
    ];
    for mode in [RequestMode::CorsMode, RequestMode::NoCors] {
        for method in ["GET", "HEAD", "POST"] {
            assert_eq!(refused(request(mode.clone(), method, &headers)), None);
        }
    }
    for method in ["GET", "HEAD", "POST"] {
        assert_eq!(refused(request(RequestMode::Navigate, method, &[])), None);
    }
    // It does not leave its origin.
    let same_origin = request(RequestMode::SameOrigin, "PUT", &[("x-own", "1")]);
    assert_eq!(refused(same_origin), None);
}

/// The safelisted headers may hold 1,024 bytes together, however they are spread over names.
#[test]
fn check_47_the_safelisted_headers_are_limited_together() {
    let long = "a".repeat(128);
    let mut headers = [("accept", long.as_str()); 4].to_vec();
    headers.extend([("content-language", long.as_str()); 4]);
    let one_more = [headers.as_slice(), &[("accept-language", "a")]].concat();
    for mode in [RequestMode::CorsMode, RequestMode::NoCors] {
        assert_eq!(refused(request(mode.clone(), "GET", &headers)), None);
        assert_refused(request(mode, "GET", &one_more), "header accept");
    }
}

#[test]
fn check_47_an_event_source_connects_again() {
    let again = |mode, method| request(mode, method, &[("last-event-id", "7")]);
    assert_eq!(refused(again(RequestMode::CorsMode, "GET")), None);
    assert_refused(again(RequestMode::CorsMode, "POST"), "last-event-id");
    assert_refused(again(RequestMode::NoCors, "GET"), "last-event-id");
}

#[test]
fn check_47_a_report_to_report_uri_goes_on() {
    let report = |mode, method, content_type| {
        request(mode, method, &[("content-type", content_type)]).destination(Destination::Report)
    };
    let csp = "application/csp-report";
    assert_eq!(refused(report(RequestMode::NoCors, "POST", csp)), None);
    assert_refused(report(RequestMode::CorsMode, "POST", csp), "content-type");
    assert_refused(report(RequestMode::NoCors, "GET", csp), "content-type");
    assert_refused(
        report(RequestMode::NoCors, "POST", "application/json"),
        "content-type",
    );
    let other_destination = request(RequestMode::NoCors, "POST", &[("content-type", csp)]);
    assert_refused(other_destination, "content-type");
    let other_header =
        request(RequestMode::NoCors, "POST", &[("x-own", csp)]).destination(Destination::Report);
    assert_refused(other_header, "x-own");
    // Every value of the header has to be the report's type, not only one of them.
    let two_types = request(
        RequestMode::NoCors,
        "POST",
        &[("content-type", csp), ("content-type", "application/json")],
    )
    .destination(Destination::Report);
    assert_refused(two_types, "content-type");
}
