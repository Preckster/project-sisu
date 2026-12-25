// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Issue #719: how much of the first process's memory what one content process sends can take.
//!
//! The content process is a pretended one: it writes into a gate as fast as it can. What the
//! gate passes on goes to a reader of the first process that has fallen behind, read with
//! `GenericReceiver::route_bounded` as the constellation and the storage threads read.

#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use preck_broker::{ProcessRecord, gate};
use servo_base::generic_channel::{GenericSharedMemory, channel};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;

#[path = "support/descriptor_limit.rs"]
mod descriptor_limit;

const MESSAGES: usize = 512;
const EACH: usize = 1 << 20;
/// The most messages that leave the sender while nobody takes any: the one that waits, the one
/// in the hand of the reading thread, the one in the gate's, and what the kernel's buffers of the
/// two channels may hold of others.
const MOST_AHEAD: usize = 8;

fn several_processes() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        descriptor_limit::raise();
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        });
    });
}

fn flood<T>(label: &str, message: impl Fn() -> T + Send + 'static)
where
    T: for<'de> serde::Deserialize<'de> + serde::Serialize + Send + 'static,
{
    several_processes();
    let record = ProcessRecord::quiet(label);
    let (target, port) = channel::<T>().expect("a channel");
    // The reader of the first process, which does not take anything for now.
    let waiting = port.route_bounded(1);
    let gate = gate(&record, "test", target, |_, message| Some(message));
    let sent = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&sent);
    let sender = thread::spawn(move || {
        for _ in 0..MESSAGES {
            if gate.send(message()).is_err() {
                break;
            }
            count.fetch_add(1, Ordering::SeqCst);
        }
    });
    thread::sleep(Duration::from_secs(3));
    let ahead = sent.load(Ordering::SeqCst);
    assert!(
        ahead <= MOST_AHEAD,
        "{label}: {ahead} messages of 1 MiB left the sender while nobody read"
    );
    // The process waited and was not ended: every message arrives once the reader goes on.
    for _ in 0..MESSAGES {
        waiting
            .recv_timeout(Duration::from_secs(30))
            .expect("the next message")
            .expect("a message that reads");
    }
    sender.join().expect("the sender");
    assert_eq!(record.refused(), 0);
}

#[test]
fn what_one_process_sends_in_messages_does_not_fill_the_first_processs_memory() {
    flood("data", || "x".repeat(EACH));
}

#[test]
fn what_one_process_sends_in_shared_memory_does_not_fill_the_first_processs_memory() {
    flood("shared memory", || GenericSharedMemory::from_byte(1, EACH));
}
