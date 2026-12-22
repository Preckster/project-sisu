// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! F31 (issue #511): the router that reads the answers of one content process ends with the
//! process, and never waits for itself.
//!
//! Dropping a `RouterProxy` waits for the router's thread to answer. A route of that router that
//! owned the process's answers would be their last owner when the record is dropped first (the
//! process ended while a fetch or an upload was in flight), and the thread would wait for itself
//! for ever. Found by the second review of #514 (round 4).
//!
//! This test is a program of its own: it counts the threads and the descriptors of the whole
//! program, so no other test may run in it.

#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{BodyChunkRequest, BodySource, Referrer, RequestBody, RequestBuilder};
use net_traits::{CoreResourceMsg, FetchChannels};
use preck_broker::{ProcessRecord, resource};
use servo_base::generic_channel::proxy_ipc_sender;
use servo_base::id::TEST_WEBVIEW_ID;
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

/// The threads of this program that are the router of a `RouterProxy`.
fn router_threads() -> usize {
    std::fs::read_dir("/proc/self/task")
        .expect("the threads")
        .filter_map(Result::ok)
        .filter(|task| {
            std::fs::read_to_string(task.path().join("comm"))
                .is_ok_and(|name| name.trim_end() == "router-proxy")
        })
        .count()
}

fn descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors")
        .count()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "waited for {what} for 5 seconds: {} router threads, {} descriptors",
            router_threads(),
            descriptors()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Waits for the router of the process to be counted. A thread gives itself its name once it
/// runs, so it may not be found by name at the moment it is made.
fn wait_for_the_router() {
    wait_until("the process to have a router", || router_threads() == 1);
}

/// A request whose body is streamed and that has been redirected once: the router of the process
/// reads the stream that the network writes into, which is the body that is returned.
fn redirected_body(
    record: &Arc<ProcessRecord>,
) -> (RequestBody, ipc_channel::ipc::IpcReceiver<BodyChunkRequest>) {
    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    record.hold_url(&own);
    let (stream, process_side) =
        ipc_channel::ipc::channel::<BodyChunkRequest>().expect("a channel");
    let builder = RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        UrlWithBlobClaim::for_url(own.clone()).expect("not a blob address"),
        Referrer::NoReferrer,
    )
    .origin(own.origin())
    .body(Some(RequestBody::new(stream, BodySource::Object, None)));
    let Some(CoreResourceMsg::Fetch(builder, _)) = resource::rule(
        record,
        CoreResourceMsg::Fetch(builder, FetchChannels::Prefetch),
    ) else {
        panic!("a request for the process's own origin is passed on");
    };
    let mut body = builder.body.expect("the body is still there");
    body.extract_source();
    let BodyChunkRequest::Extract(next) = process_side
        .try_recv_timeout(Duration::from_secs(10))
        .expect("the process gets Extract(receiver)")
    else {
        panic!("what arrived is not Extract");
    };
    (body, next)
}

#[test]
fn check_f31_the_router_of_a_process_ends_with_it_and_never_waits_for_itself() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    // Once, in the order that was always right (the sender first), so that what the program
    // makes only once is made before the descriptors are counted.
    {
        let record = ProcessRecord::quiet("warm-up");
        let body = redirected_body(&record);
        drop(body);
        drop(record);
        wait_until("the router of the warm-up to end", || router_threads() == 0);
    }
    let at_start = descriptors();

    // The record goes first, then the redirected body stream.
    let record = ProcessRecord::quiet("record-first-body");
    let (body, process_side) = redirected_body(&record);
    wait_for_the_router();
    drop(record);
    wait_until(
        "the router to end with the record, while the body stream is still held",
        || router_threads() == 0,
    );
    drop(body);
    drop(process_side);
    wait_until("the descriptors to be closed", || descriptors() == at_start);

    // The record goes first, then a plain sender (a fetch callback, no body).
    let record = ProcessRecord::quiet("record-first-sender");
    let (sender, receiver) = ipc_channel::ipc::channel::<u32>().expect("a channel");
    let ours = proxy_ipc_sender(&record.answers().scope_of("resource"), sender)
        .expect("the process may have it");
    wait_for_the_router();
    drop(record);
    wait_until(
        "the router to end with the record, while the sender is still held",
        || router_threads() == 0,
    );
    drop(ours);
    drop(receiver);
    wait_until("the descriptors to be closed", || descriptors() == at_start);

    // The last holder of the answers is a route of the process's own router: a route that has
    // the scope for a moment, while the record is dropped on another thread. Here a route that
    // keeps it, so that the order is certain.
    let record = ProcessRecord::quiet("router-is-last");
    let scope = record.answers().scope_of("resource");
    let (ours, ends) = ipc_channel::ipc::channel::<u32>().expect("a channel");
    let held = Arc::clone(&scope);
    scope.router().add_typed_route(
        ends,
        Box::new(move |_| {
            let _ = &held;
        }),
    );
    // The route is in place when the router has passed a message on to it.
    thread::sleep(Duration::from_millis(200));
    wait_for_the_router();
    drop(scope);
    drop(record);
    assert_eq!(router_threads(), 1, "the route keeps the router");
    drop(ours);
    wait_until(
        "the router to end, although its own thread let go of the answers last",
        || router_threads() == 0,
    );
    wait_until("the descriptors to be closed", || descriptors() == at_start);
}
