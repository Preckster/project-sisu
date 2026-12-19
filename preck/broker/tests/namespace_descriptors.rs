// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 31 and the first process's descriptors (issue #400, round 2 of the second review).
//!
//! A request for a pipeline namespace carries the sender for its answer, which is a descriptor of
//! the first process while the request waits to be read. While the namespace gate holds a request
//! for the rate, a queue in front of it must not keep the ones that come after: 8,200 of them used
//! up the engine's limit of descriptors and panicked the thread of the IPC router. This test is
//! in a file of its own because it counts the descriptors of the whole program, and so must be
//! the only test that runs in it.

#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use preck_broker::profilers::{MOST_HELD_NAMESPACE_REQUESTS, namespace_gate_at};
use preck_broker::{NamespaceRate, ProcessRecord};
use servo_base::generic_channel::{GenericSender, channel};
use servo_base::id::{PipelineNamespaceId, PipelineNamespaceRequest};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

fn descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors of this program")
        .count()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited for {what} for 20 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// The constellation, a stand-in: it gives the next number to each request it reads.
fn constellation_of_numbers() -> GenericSender<PipelineNamespaceRequest> {
    let (constellation, port) = channel::<PipelineNamespaceRequest>().expect("a channel");
    let given = Arc::new(AtomicU32::new(0));
    thread::spawn(move || {
        while let Ok(PipelineNamespaceRequest(reply)) = port.recv() {
            let number = given.fetch_add(1, Ordering::Relaxed) + 2;
            let _ = reply.send(PipelineNamespaceId(number));
        }
    });
    constellation
}

#[test]
fn check_31_requests_held_for_the_rate_keep_at_most_the_held_few_descriptors() {
    let record = ProcessRecord::quiet("test");
    record.hold_url(&ServoUrl::parse("http://www.own.example/page.html").expect("an address"));
    let rate = NamespaceRate {
        most: 2,
        window: Duration::from_millis(1500),
    };
    let gated = namespace_gate_at(
        rate,
        MOST_HELD_NAMESPACE_REQUESTS,
        &record,
        constellation_of_numbers(),
    );
    let (reply, answers) = channel::<PipelineNamespaceId>().expect("a channel");

    // The rate's worth, answered: the gate, the stand-in and the router have all started.
    for _ in 0..rate.most {
        gated
            .send(PipelineNamespaceRequest(reply.clone()))
            .expect("the gate takes it");
        answers
            .try_recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| panic!("an answer"));
    }
    let before = descriptors();

    // A burst that keeps nothing: each request holds only the way back for its answer, and the
    // process has none of its own to give to it.
    let burst = 500;
    for _ in 0..burst {
        gated
            .send(PipelineNamespaceRequest(reply.clone()))
            .expect("the gate takes it");
    }
    wait_until("the requests over the held few are refused", || {
        record.refused() == burst - MOST_HELD_NAMESPACE_REQUESTS
    });
    let during = descriptors();
    assert!(
        during <= before + MOST_HELD_NAMESPACE_REQUESTS,
        "{burst} requests held for the rate: the first process had {before} descriptors, and has \
         {during}"
    );

    // What is held is answered once the window allows it, and a later request is answered too.
    for index in 0..MOST_HELD_NAMESPACE_REQUESTS {
        answers
            .try_recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|_| panic!("held request {index} is answered"));
    }
    gated
        .send(PipelineNamespaceRequest(reply.clone()))
        .expect("the gate takes it");
    answers
        .try_recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|_| panic!("a request after the burst is answered"));
    assert_eq!(record.refused(), burst - MOST_HELD_NAMESPACE_REQUESTS);
    let after = descriptors();
    assert!(
        after <= before,
        "the descriptors are let go: {before} before, {after} after"
    );
}
