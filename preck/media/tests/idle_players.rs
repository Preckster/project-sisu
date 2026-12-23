// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The media process sleeps while its players have nothing to do, and wakes for those that do.
//!
//! In a file of its own, with one test, for the same reason as `idle.rs`: it counts how often one
//! thread of this process, by its name, has gone to sleep.

#![cfg(target_os = "linux")]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use common::*;
use ipc_channel::ipc;
use preck_media::{Refusals, Timeouts, serve};
use servo_media_player::{PlayerEvent, StreamType};

/// The voluntary context switches of the server's thread.
fn server_sleeps() -> u64 {
    for task in std::fs::read_dir("/proc/self/task").unwrap() {
        let task = task.unwrap().path();
        if std::fs::read_to_string(task.join("comm")).is_ok_and(|name| name.trim() == "the server")
        {
            return std::fs::read_to_string(task.join("status"))
                .unwrap()
                .lines()
                .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
        }
    }
    panic!("no server thread");
}

fn wakes_in(time: Duration) -> u64 {
    let before = server_sleeps();
    thread::sleep(time);
    server_sleeps() - before
}

#[test]
fn the_server_sleeps_while_its_players_wait() {
    let (to_media, from_content) = ipc::channel().unwrap();
    let (to_content, from_media) = ipc::channel().unwrap();
    let world = World::default();
    let backend = PretendBackend(world.clone());
    let _server = thread::Builder::new()
        .name("the server".to_owned())
        .spawn(move || {
            serve(
                &backend,
                from_content,
                to_content,
                Arc::new(Refusals::default()),
            )
        })
        .unwrap();
    // No ping in the time of this test.
    let quiet = Timeouts {
        ping_every: Duration::from_secs(3600),
        answer_within: Duration::from_secs(3600),
    };
    let backend = remote(to_media, from_media, quiet);

    // A player that was fed and is paused.
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![1; 10])
        .unwrap();
    until("the bytes", || handle.received.lock().unwrap().len() == 10);
    thread::sleep(Duration::from_millis(2000));
    assert_eq!(wakes_in(Duration::from_millis(1000)), 0, "a paused player");

    // While it plays, what is buffered is looked at though nothing is said.
    element.player.lock().unwrap().play().unwrap();
    until("play", || handle.asked().contains(&"play".to_owned()));
    thread::sleep(Duration::from_millis(1500));
    *handle.ranges.lock().unwrap() = Some(vec![0.0..7.0]);
    until("what is buffered", || {
        element.player.lock().unwrap().buffered() == vec![0.0..7.0]
    });

    // A paused player that is full is offered its bytes again, but not all the time.
    element.player.lock().unwrap().pause().unwrap();
    handle.full.store(true, Ordering::SeqCst);
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![2; 10])
        .unwrap();
    thread::sleep(Duration::from_millis(2500));
    // At 20 ms it would be about a hundred.
    let wakes = wakes_in(Duration::from_millis(2000));
    assert!(wakes <= 10, "a full player that is paused: {wakes} wakes");
    // What is buffered has not been looked at for a while. Bytes that are taken that late are
    // still told to the element, also when no frame makes the element answer.
    handle.no_frames.store(true, Ordering::SeqCst);
    *handle.ranges.lock().unwrap() = Some(vec![0.0..9.0]);
    handle.full.store(false, Ordering::SeqCst);
    until("the bytes that waited", || {
        handle.received.lock().unwrap().len() == 20
    });
    until("what is buffered after late bytes", || {
        element.player.lock().unwrap().buffered() == vec![0.0..9.0]
    });
    thread::sleep(Duration::from_millis(2000));
    assert_eq!(wakes_in(Duration::from_millis(1000)), 0, "after late bytes");

    // The same for an end of the stream that waits for a seek to be unlocked.
    handle.seek_takes.store(3000, Ordering::SeqCst);
    element.player.lock().unwrap().seek(1.0).unwrap();
    let lock = element
        .wait_for("seek data", |event| {
            matches!(event, PlayerEvent::SeekData(..))
        })
        .pop();
    let Some(PlayerEvent::SeekData(_, lock)) = lock else {
        unreachable!()
    };
    let element_player = element.player.clone();
    let unlock = thread::spawn(move || lock.unlock(true));
    unlock.join().unwrap();
    element_player.lock().unwrap().end_of_stream().unwrap();
    // Past the time in which the ranges are looked at after a message.
    thread::sleep(Duration::from_millis(2000));
    assert!(
        !handle.ended.load(Ordering::SeqCst),
        "the end came too soon"
    );
    *handle.ranges.lock().unwrap() = Some(vec![0.0..10.0]);
    until("what is buffered after a late end", || {
        element.player.lock().unwrap().buffered() == vec![0.0..10.0]
    });
}
