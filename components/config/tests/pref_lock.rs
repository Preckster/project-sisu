// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `pref!` does not keep the lock around the preferences (issue #701). These tests change the
//! process's preferences, so they have a test program of their own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use servo_config::{pref, prefs};

/// Two reads in one statement, again and again, while another thread writes. With a guard
/// that lives to the end of the statement, a writer that comes in between the two reads
/// waits for the first, and the second read waits behind the writer.
#[test]
fn test_two_reads_in_one_statement_with_a_writer_between_them() {
    static DONE: AtomicBool = AtomicBool::new(false);
    static WRITES: AtomicBool = AtomicBool::new(false);

    let (finished, wait) = mpsc::channel();
    let writer_finished = finished.clone();
    thread::spawn(move || {
        let mut preferences = prefs::get().clone();
        while !DONE.load(Ordering::Relaxed) {
            // `set` takes the write lock only for a change.
            preferences.thread_pool_workers_max ^= 1;
            prefs::set(preferences.clone());
            WRITES.store(true, Ordering::Relaxed);
        }
        writer_finished.send(()).unwrap();
    });
    thread::spawn(move || {
        while !WRITES.load(Ordering::Relaxed) {
            thread::yield_now();
        }
        for _ in 0..1_000_000 {
            std::hint::black_box(
                pref!(thread_pool_fallback_workers).min(pref!(thread_pool_workers_max)),
            );
        }
        DONE.store(true, Ordering::Relaxed);
        finished.send(()).unwrap();
    });

    for _ in 0..2 {
        wait.recv_timeout(Duration::from_secs(60))
            .expect("a reader and a writer of the preferences wait for each other");
    }
}
