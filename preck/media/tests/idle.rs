// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Both ends sleep while there is nothing to do (a thread that wakes all the time costs battery).
//!
//! In a file of its own, with one test: it counts how often the threads of this process whose
//! names begin with `preck-media` have gone to sleep, which is once for each time they woke.

#![cfg(target_os = "linux")]

mod common;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::*;
use ipc_channel::ipc;
use preck_media::{Refusals, Timeouts, serve};
use servo_media_player::StreamType;

/// The voluntary context switches of the threads of both ends, and how many threads there are.
fn sleeps() -> (u64, usize) {
    let mut switches = 0;
    let mut threads = 0;
    for task in std::fs::read_dir("/proc/self/task").unwrap() {
        let task = task.unwrap().path();
        let (Ok(name), Ok(status)) = (
            std::fs::read_to_string(task.join("comm")),
            std::fs::read_to_string(task.join("status")),
        ) else {
            continue;
        };
        if !name.starts_with("preck-media") {
            continue;
        }
        threads += 1;
        switches += status
            .lines()
            .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
            .unwrap()
            .trim()
            .parse::<u64>()
            .unwrap();
    }
    (switches, threads)
}

/// How often the two ends went to sleep in this time.
fn wakes_in(time: Duration) -> u64 {
    let (before, threads) = sleeps();
    // The server, and the reader, writer and watchdog of the content process.
    assert_eq!(threads, 4);
    thread::sleep(time);
    sleeps().0 - before
}

#[test]
fn both_ends_sleep_when_there_is_nothing_to_do() {
    let (to_media, from_content) = ipc::channel().unwrap();
    let (to_content, from_media) = ipc::channel().unwrap();
    let world = World::default();
    let backend = PretendBackend(world.clone());
    let _server = thread::Builder::new()
        .name("preck-media server".to_owned())
        .spawn(move || {
            serve(
                &backend,
                from_content,
                to_content,
                Arc::new(Refusals::default()),
            )
        })
        .unwrap();
    // Pings that come at once, to show that there are none while there is no player.
    let eager = Timeouts {
        ping_every: Duration::from_millis(10),
        answer_within: Duration::from_secs(60),
    };
    let backend = remote(to_media, from_media, eager);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(wakes_in(Duration::from_millis(500)), 0, "with no player");

    // A player that is gone again leaves nothing to do either.
    drop(Element::new(&backend, 1, StreamType::Seekable));
    thread::sleep(Duration::from_millis(300));
    assert_eq!(wakes_in(Duration::from_millis(500)), 0, "after a player");
}
