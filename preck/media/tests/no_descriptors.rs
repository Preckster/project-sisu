// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The reader of the content process panics while it holds what a proxy keeps: a block for the
//! next bytes cannot be made when the process is out of descriptors. Every player still gets its
//! error, and the content process lives: the poisoned lock is taken all the same.
//!
//! In a file of its own, with one test: it changes the limit of the whole process.

#![cfg(target_os = "linux")]

mod common;

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::*;
use preck_media::MAX_PUSHES_IN_FLIGHT;
use servo_base::generic_channel::GenericCallback;
use servo_media::Backend;
use servo_media_player::{Player, PlayerEvent, StreamType};
use servo_media_traits::ClientContextId;

/// An element without a screen: a frame would need a descriptor of the media process's end too,
/// which is in this process here.
fn element(backend: &dyn Backend) -> (Arc<Mutex<dyn Player>>, Receiver<PlayerEvent>) {
    let (sender, events) = mpsc::channel();
    let callback = GenericCallback::new(move |event| {
        let _ = sender.send(event.unwrap());
    })
    .unwrap();
    let player = backend.create_player(
        &ClientContextId::build(1, 1),
        StreamType::Seekable,
        callback,
        None,
        None,
        Box::new(NoGl),
    );
    (player, events)
}

fn wait_for_error(events: &Receiver<PlayerEvent>) {
    loop {
        let event = events.recv_timeout(PATIENCE).expect("an error");
        if matches!(event, PlayerEvent::Error(_)) {
            return;
        }
    }
}

/// Sets the soft limit on open descriptors, and returns the one before.
fn set_limit(soft: libc::rlim_t) -> libc::rlim_t {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid place for the answer, and a valid limit.
    #[allow(unsafe_code)]
    unsafe {
        assert_eq!(libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit), 0);
        let before = limit.rlim_cur;
        limit.rlim_cur = soft;
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &limit), 0);
        before
    }
}

#[test]
fn a_reader_that_panics_over_a_proxy_gives_every_player_an_error() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let (fed, fed_events) = element(&backend);
    let handle = world.player(0);
    let (_other, other_events) = element(&backend);
    world.player(1);

    handle.full.store(true, Ordering::SeqCst);
    // As many as may be in flight, and one that waits.
    for _ in 0..=MAX_PUSHES_IN_FLIGHT {
        fed.lock().unwrap().push_data(vec![1; 10]).unwrap();
    }
    // The server has taken the blocks, and let go of their descriptors.
    thread::sleep(Duration::from_millis(500));

    // No new descriptor from here on. What is open stays usable.
    let before = set_limit(0);
    handle.full.store(false, Ordering::SeqCst);
    wait_for_error(&fed_events);
    wait_for_error(&other_events);
    set_limit(before);

    let (_later, later_events) = element(&backend);
    wait_for_error(&later_events);
}
