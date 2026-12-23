// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! #532: a message whose descriptors the first process cannot take is refused whole, and the
//! gate goes on. A test program of its own, with one test: it lowers the program's limit on
//! descriptors.

#![cfg(target_os = "linux")]

use std::thread;
use std::time::{Duration, Instant};

use preck_broker::{ProcessRecord, gate};
use servo_base::generic_channel::{GenericCallback, GenericSender, channel};
use servo_config::opts::{self, Opts};
use servo_default_resources as _;

fn limit() -> libc::rlimit {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes a `rlimit` into the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    assert_eq!(result, 0);
    limit
}

fn set_soft_limit(soft: libc::rlim_t) {
    let new = libc::rlimit {
        rlim_cur: soft,
        ..limit()
    };
    // SAFETY: `setrlimit` reads a `rlimit` from the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let result = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &new) };
    assert_eq!(result, 0);
}

/// Fill every free number below the highest that is open, then allow `room` more.
fn leave_room_for(room: usize) -> Vec<std::fs::File> {
    let highest: u64 = std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors of this program")
        .map(|entry| {
            let name = entry.expect("an entry").file_name();
            name.to_str()
                .and_then(|name| name.parse().ok())
                .expect("a number")
        })
        .max()
        .expect("some are open");
    let mut held = Vec::new();
    loop {
        let file = std::fs::File::open("/dev/null").expect("/dev/null");
        if std::os::fd::AsRawFd::as_raw_fd(&file) as u64 > highest {
            break;
        }
        held.push(file);
    }
    set_soft_limit(highest + 1 + room as u64);
    held
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "waited for {what} for 30 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn check_532_a_message_whose_descriptors_cannot_be_taken_is_refused_whole() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    let record = ProcessRecord::quiet("no-descriptors");
    let (target, port) = channel::<Vec<GenericCallback<u32>>>().expect("a channel");
    let gate: GenericSender<Vec<GenericCallback<u32>>> =
        gate(&record, "test", target, |_, message| Some(message));
    let (callback, _answers) = GenericCallback::<u32>::new_blocking().expect("a callback");
    let message = || vec![callback.clone(); 4];
    let receive = || {
        port.try_recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the message was not passed on"))
    };

    // Once, so that the gate has made what it makes only once (the router of its answers).
    gate.send(message()).expect("the gate takes it");
    drop(receive());
    thread::sleep(Duration::from_millis(200));
    let before = limit().rlim_cur;

    // No descriptor of the message can be taken; then some; then all of them and not the
    // channels that answer into them.
    for (refusals, room) in [0, 2, 6].into_iter().enumerate() {
        let held = leave_room_for(room);
        gate.send(message()).expect("the gate takes it");
        wait_until("the gate to refuse the message", || {
            record.refused() == refusals + 1
        });
        set_soft_limit(before);
        drop(held);
        // The gate's thread is alive.
        gate.send(message()).expect("the gate takes it");
        assert_eq!(receive().len(), 4);
    }
}
