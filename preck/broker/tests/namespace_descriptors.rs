// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 31 and the first process's descriptors (issue #400, rounds 2 to 5 of the reviews).
//!
//! A request for a pipeline namespace carries the sender for its answer, which is a descriptor of
//! the first process once the request has been read off the channel. While the namespace gate
//! holds a request for the rate, nothing in front of it may keep the ones that come after: 8,200
//! of them used up the engine's limit of descriptors and panicked the thread of the IPC router.
//! Two things could keep them: a queue in the gate (round 2), and the IPC router, which reads
//! every request at once into a queue of its own when the gate reads through it (round 5). So the
//! test counts the descriptors **at their peak, while the burst goes through**, and not only
//! after it.
//!
//! The channels are real ones between processes (`multiprocess`): with crossbeam channels a
//! request holds no descriptor, and the count could not fail. This test is in a file of its own
//! because it counts the descriptors of the whole program, and so must be the only test that runs
//! in it, and because it switches IPC on for the whole program.

#![cfg(any(target_os = "linux", windows))]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use preck_broker::profilers::{MOST_HELD_NAMESPACE_REQUESTS, namespace_gate_at};
use preck_broker::{AnswerBounds, NamespaceRate, ProcessRecord};
use servo_base::generic_channel::{GenericSender, channel, use_ipc};
use servo_base::id::{PipelineNamespaceId, PipelineNamespaceRequest};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

/// How many senders that the first process answers into the process may hold in this test: the
/// engine's bound is [`preck_broker::MOST_ANSWER_CHANNELS`].
const MOST_ANSWER_CHANNELS: usize = 256;

#[path = "support/open_handles.rs"]
mod open_handles;

/// The number of descriptors once it has stood still for 100 milliseconds (it settles at most 20
/// seconds after the last answer).
fn settled_descriptors() -> usize {
    let start = Instant::now();
    let mut last = open_handles::count();
    let mut since = Instant::now();
    while since.elapsed() < Duration::from_millis(100) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the descriptors did not settle for 20 seconds"
        );
        thread::sleep(Duration::from_millis(10));
        let now = open_handles::count();
        if now != last {
            last = now;
            since = Instant::now();
        }
    }
    last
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
    // Channels between processes, as in the engine with several processes: a request in such a
    // channel is a descriptor of the process that holds it.
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    assert!(use_ipc(), "the channels are between processes");

    let record = ProcessRecord::quiet_with_answer_bounds(
        "test",
        AnswerBounds::with_channels(MOST_ANSWER_CHANNELS),
    );
    record.hold_url(&ServoUrl::parse("http://www.own.example/page.html").expect("an address"));
    let rate = NamespaceRate {
        most: 2,
        // Longer than the burst takes: a window that opens while the burst runs lets held
        // requests go and takes others in their place, and then fewer are refused. The burst is
        // ten times as long on Windows, and takes about a second and a half there.
        window: if cfg!(windows) {
            Duration::from_secs(8)
        } else {
            Duration::from_millis(1500)
        },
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
    // The stand-in drops each way back after it has answered, so the count settles a moment
    // after the answer: take it when it has stood still, not in between (it was 11 before and 12
    // after in one run in ten, from a way back that had been counted open and was let go later).
    let before = settled_descriptors();

    // A burst that keeps nothing: each request holds only the way back for its answer, and the
    // process has none of its own to give to it. A thread counts the descriptors all the while,
    // for the peak: the router that reads every request at once, and a gate that keeps what it
    // reads, each use up a descriptor for every request at some moment, and the count after the
    // burst would not show it.
    let peak = Arc::new(AtomicUsize::new(before));
    let counting = Arc::new(AtomicBool::new(true));
    let counter = {
        let (peak, counting) = (Arc::clone(&peak), Arc::clone(&counting));
        thread::spawn(move || {
            while counting.load(Ordering::Relaxed) {
                peak.fetch_max(open_handles::count(), Ordering::Relaxed);
                thread::sleep(Duration::from_micros(100));
            }
        })
    };
    let burst = if cfg!(windows) {
        open_handles::FLOOD
    } else {
        2000
    };
    for _ in 0..burst {
        gated
            .send(PipelineNamespaceRequest(reply.clone()))
            .expect("the gate takes it");
    }
    // Every request is either held or refused: a count that stays lower is a request that was
    // lost, and the message says how many.
    let over = burst - MOST_HELD_NAMESPACE_REQUESTS;
    let sent = Instant::now();
    while record.refused() < over && sent.elapsed() < Duration::from_secs(20) {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        record.refused(),
        over,
        "the requests over the held few are refused, of {burst}"
    );
    // The gate has read them all; a moment more for the last of them to be let go.
    thread::sleep(Duration::from_millis(50));
    counting.store(false, Ordering::Relaxed);
    counter.join().expect("the thread that counts");
    let peak = peak.load(Ordering::Relaxed);
    // No more than the ones held, and the one that the gate has in hand: it reads one request at
    // a time. Each is a sender that the first process answers into since F31: the process's own,
    // the way in (held by the request) and the way out (in the process's router), three
    // descriptors of the first process. A request that the gate refuses leaves its way out open
    // until the process's router has seen the way in close, and the router may be behind the gate
    // by as many as the process may have open (`MOST_ANSWER_CHANNELS`, which no request is read
    // beyond). The burst is longer than all that together, so a gate that kept what it read would
    // show.
    // On Windows also the handles of the requests that wait to be read (`UNREAD`; none on Linux).
    let most_above =
        3 * (MOST_HELD_NAMESPACE_REQUESTS + 1 + MOST_ANSWER_CHANNELS) + 16 + open_handles::UNREAD;
    open_handles::report(
        "namespace gate, held for the rate",
        before,
        peak,
        most_above,
    );
    assert!(
        peak <= before + most_above,
        "{burst} requests held for the rate: the first process had {before} descriptors, and \
         at most {peak} while they went through"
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
    // The stand-in drops each way back after it has answered: they are let go a moment later.
    wait_until("the descriptors are let go", || {
        open_handles::count() <= before
    });
    // Our own way back is held until this count, because `before` counted it.
    drop(reply);

    a_constellation_that_does_not_read();
}

/// The same flood while the constellation, which the gate passes the requests on to, does not
/// read. In the burst above the gate is never stopped, so on Windows, where a send takes longer
/// than the gate takes to refuse, a queue in front of the gate stays empty and would not show.
fn a_constellation_that_does_not_read() {
    let record = ProcessRecord::quiet_with_answer_bounds(
        "constellation-does-not-read",
        AnswerBounds::with_channels(MOST_ANSWER_CHANNELS),
    );
    // A rate that the flood does not reach.
    let rate = NamespaceRate {
        most: 1_000_000,
        window: Duration::from_secs(60),
    };
    let (constellation, _unread) = channel::<PipelineNamespaceRequest>().expect("a channel");
    let gated = namespace_gate_at(rate, MOST_HELD_NAMESPACE_REQUESTS, &record, constellation);
    let (reply, _answers) = channel::<PipelineNamespaceId>().expect("a channel");
    let before = settled_descriptors();

    let sent = Arc::new(AtomicUsize::new(0));
    // The thread is not waited for: a send waits when the gate's channel is full, as it should.
    let _flood = {
        let sent = Arc::clone(&sent);
        thread::spawn(move || {
            for _ in 0..open_handles::FLOOD {
                if gated.send(PipelineNamespaceRequest(reply.clone())).is_err() {
                    return;
                }
                sent.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    let start = Instant::now();
    let mut peak = before;
    while start.elapsed() < Duration::from_millis(3000) {
        peak = peak.max(open_handles::count());
        thread::sleep(Duration::from_micros(100));
    }
    // What was admitted and waits in the constellation's channel (at most `MOST_ANSWER_CHANNELS`,
    // three descriptors each, and on Windows one more for the message in the pipe), and what
    // waits in front of the gate.
    let most_above = 4 * MOST_ANSWER_CHANNELS + 32 + open_handles::UNREAD;
    open_handles::report(
        "namespace gate, a constellation that does not read",
        before,
        peak,
        most_above,
    );
    assert!(
        peak <= before + most_above,
        "{} requests to a constellation that does not read: the first process had {before} \
         descriptors, and at most {peak}",
        sent.load(Ordering::Relaxed)
    );
}
