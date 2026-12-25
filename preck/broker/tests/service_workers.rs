// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the gates hold to with service workers switched on (issue #1307).

use std::time::Duration;

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder, RequestMode};
use net_traits::{CoreResourceMsg, FetchChannels};
use preck_broker::{ProcessRecord, admit_service_worker_manager, resource, service_workers};
use servo_base::generic_channel::{GenericCallback, channel};
use servo_base::id::{
    PipelineNamespace, PipelineNamespaceId, ServiceWorkerId, ServiceWorkerRegistrationId,
    TEST_PIPELINE_ID, TEST_WEBVIEW_ID,
};
use servo_constellation_traits::{ServiceWorkerManagerMsg, ServiceWorkerState};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::{ImmutableOrigin, ServoUrl};

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).expect("an address")
}

fn own() -> ImmutableOrigin {
    url("https://www.own.example/page.html").origin()
}

/// Of the same site as [`own`], and another origin.
fn neighbour() -> ImmutableOrigin {
    url("https://shop.own.example/").origin()
}

#[test]
fn no_answer_is_kept_for_the_cache_api_with_service_workers_on_too() {
    // The only test of this program that reads or writes a preference.
    let mut preferences = servo_config::prefs::get().clone();
    preferences.dom_serviceworker_enabled = true;
    servo_config::prefs::set(preferences);

    let at = url("https://www.own.example/page.html");
    let record = ProcessRecord::quiet("test");
    record.hold_url(&at);
    record.hold_pipeline(TEST_PIPELINE_ID, TEST_WEBVIEW_ID, &at);
    let url = UrlWithBlobClaim::for_url(at.clone()).expect("not a blob address");
    let mut builder = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url, Referrer::NoReferrer)
        .origin(at.origin())
        .mode(RequestMode::NoCors)
        .pipeline_id(Some(TEST_PIPELINE_ID));
    builder.retain_response_for_cache = true;
    let callback = GenericCallback::new(|_| {}).expect("a callback");

    match resource::rule(
        &record,
        CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)),
    ) {
        Some(CoreResourceMsg::Fetch(builder, _)) => assert!(!builder.retain_response_for_cache),
        other => panic!("{other:?}, {:?}", record.refusals()),
    }
}

#[test]
fn a_manager_names_no_origin_but_its_own() {
    // The namespace of ids is one for each thread.
    PipelineNamespace::install(PipelineNamespaceId(9));
    let record = ProcessRecord::quiet("ServiceWorkerManager(test)");
    let (sender, receiver) = channel::<ServiceWorkerManagerMsg>().expect("a channel");
    let gate = admit_service_worker_manager(&record, &own(), sender);
    let found = |origin| ServiceWorkerManagerMsg::UpdateFound {
        registration_id: ServiceWorkerRegistrationId::new(),
        origin,
    };
    let state = |origin| ServiceWorkerManagerMsg::UpdateWorkerState {
        worker_id: ServiceWorkerId::new(),
        state: ServiceWorkerState::Installed,
        origin,
    };

    for message in [
        found(neighbour()),
        state(neighbour()),
        found(own()),
        state(own()),
    ] {
        gate.send(message).expect("the gate");
    }

    // The channel's error cannot be printed, so no `expect` here.
    let next = || match receiver.try_recv_timeout(Duration::from_secs(10)) {
        Ok(message) => message,
        Err(_) => panic!("the message was not passed on"),
    };
    assert!(matches!(
        next(),
        ServiceWorkerManagerMsg::UpdateFound { origin, .. } if origin == own()
    ));
    assert!(matches!(
        next(),
        ServiceWorkerManagerMsg::UpdateWorkerState { origin, .. } if origin == own()
    ));
    let refused: Vec<_> = record
        .refusals()
        .iter()
        .map(|refusal| (refusal.channel, refusal.message))
        .collect();
    assert_eq!(
        refused,
        [
            (service_workers::CHANNEL, "UpdateFound"),
            (service_workers::CHANNEL, "UpdateWorkerState"),
        ]
    );
}
