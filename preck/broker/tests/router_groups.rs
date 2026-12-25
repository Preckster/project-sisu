// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Issue #1450: the channels of the first process that a content process writes into are in that
//! process's group of the router, so what one process leaves unfinished holds up no other.
//!
//! The test plays two content processes. One leaves more messages unfinished than a group may
//! have; the other's channels, made by the same functions, are still read.
//!
//! This is a program of its own: it asks for channels between processes, for the whole program,
//! and stops threads in the middle of a send. Linux only, as the fork's handling of an unfinished
//! message is what `docs/design/process-broker/645-unfinished-messages.md` describes there.

#![cfg(target_os = "linux")]

use std::os::unix::thread::JoinHandleExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use ipc_channel::ipc::{self, IpcSender};
use preck_broker::{ProcessRecord, admit_callback, admit_relay, storage};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{self, GenericCallback};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use storage_traits::cache_storage::{
    CacheOperation, CacheStorageThreadMessage, CacheStorageThreadResponse,
};
use storage_traits::client_storage::{
    ClientStorageThreadHandle, ClientStorageThreadMessage, StorageProxyMap,
};

const WAIT: Duration = Duration::from_secs(20);

/// The most unfinished messages of one group (`ipc-channel`, `MOST_OF_A_GROUP`).
const MOST_OF_A_PROCESS: usize = 8;

fn several_processes() {
    static SET: std::sync::Once = std::sync::Once::new();
    SET.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Default::default()
        });
    });
}

/// The end of a channel as a process that was taken over holds it: it writes what it likes.
/// `sender` is a `GenericSender` or a `GenericCallback` of several processes, which travels as the
/// first variant of an enum that holds the IPC sender.
fn raw<T>(sender: T) -> IpcSender<Vec<u8>>
where
    T: Serialize + for<'de> Deserialize<'de>,
{
    #[derive(Deserialize, Serialize)]
    enum Raw {
        Ipc(IpcSender<Vec<u8>>),
    }
    let (send, receive) = ipc::channel::<T>().expect("a channel");
    send.send(sender).expect("sent");
    let Raw::Ipc(raw) = receive.to_opaque().to::<Raw>().recv().expect("a sender");
    raw
}

/// A route of the first process that the test waits on.
fn route() -> (GenericCallback<u32>, Receiver<u32>) {
    let (sender, received) = unbounded();
    let callback = GenericCallback::new(move |message| {
        let _ = sender.send(message.expect("a number"));
    })
    .expect("a callback");
    (callback, received)
}

extern "C" fn stay(_: libc::c_int) {
    loop {
        // SAFETY: `pause` may be called in a signal handler and takes nothing.
        unsafe { libc::pause() };
    }
}

/// Begin a large message in each of `senders`, and never finish one.
fn stall(senders: Vec<IpcSender<Vec<u8>>>) {
    // The router is held in a callback of its own meanwhile, so that no send can finish.
    let (held, is_held) = unbounded();
    let (release, released) = unbounded::<()>();
    let holder = GenericCallback::new(move |_: Result<u32, _>| {
        let _ = held.send(());
        let _ = released.recv_timeout(WAIT);
    })
    .expect("a callback");
    holder.send(0).expect("sent");
    is_held.recv_timeout(WAIT).expect("the router is held");

    let threads: Vec<_> = senders
        .into_iter()
        .map(|sender| {
            let whole = Arc::new(AtomicBool::new(false));
            let sent = whole.clone();
            let thread = thread::spawn(move || {
                let _ = sender.send(vec![0; 4 * 1024 * 1024]);
                sent.store(true, Ordering::SeqCst);
            });
            (thread, whole)
        })
        .collect();
    // Each is now in its send, and the socket holds no more.
    thread::sleep(Duration::from_secs(1));
    for (thread, whole) in threads {
        assert!(!whole.load(Ordering::SeqCst), "a message was sent whole");
        // SAFETY: the handler only calls `pause`, and the thread is alive: it is not joined.
        unsafe {
            libc::signal(libc::SIGUSR1, stay as *const () as libc::sighandler_t);
            assert_eq!(libc::pthread_kill(thread.as_pthread_t(), libc::SIGUSR1), 0);
        }
    }
    release.send(()).expect("the router");
    // Twice: what was ready when the router was let go is read before the second.
    let (other, received) = route();
    for number in [1, 2] {
        other.send(number).expect("sent");
        assert_eq!(received.recv_timeout(WAIT), Ok(number));
    }
}

/// The handle of a cache that the process of `record` is given for the cache behind `shared`:
/// its `OpenCache` passes the process's rule, and the test answers it as the cache thread does.
fn cache_handle(
    record: &Arc<ProcessRecord>,
    shared: &GenericCallback<CacheOperation>,
) -> GenericCallback<CacheOperation> {
    let page = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    record.hold_url(&page);
    record.grant_bottle(41);
    let (bottles, _port) =
        generic_channel::channel::<ClientStorageThreadMessage>().expect("a channel");
    let (callback, answer) = GenericCallback::new_blocking().expect("a callback");
    let open = CacheStorageThreadMessage::OpenCache {
        cache_name: "c".to_owned(),
        callback,
        proxy: StorageProxyMap {
            bottle_id: 41,
            handle: ClientStorageThreadHandle::new(bottles),
        },
        origin: page.origin(),
    };
    let Some(CacheStorageThreadMessage::OpenCache { callback, .. }) =
        storage::cache_storage_rule(record, open)
    else {
        panic!("the rule passes it: {:?}", record.refusals());
    };
    callback
        .send(CacheStorageThreadResponse::OpenCacheResult(Ok(
            shared.clone()
        )))
        .expect("sent");
    match answer.try_recv_timeout(WAIT) {
        Ok(CacheStorageThreadResponse::OpenCacheResult(Ok(own))) => own,
        _ => panic!("no handle"),
    }
}

#[test]
fn what_one_process_leaves_unfinished_holds_up_no_other_process() {
    several_processes();
    // The Cache API is off by default, and then no process is given a handle at all.
    let mut preferences = servo_config::prefs::get().clone();
    preferences.dom_serviceworker_enabled = true;
    servo_config::prefs::set(preferences);
    let honest = ProcessRecord::quiet("honest");
    let hostile = ProcessRecord::quiet("leaves messages unfinished");

    // The honest process's channels: a callback, a relayed sender and the handle of a cache.
    let (heard, callback_received) = unbounded();
    let callback = admit_callback(&honest, move |message: Result<u32, _>| {
        let _ = heard.send(message.expect("a number"));
    })
    .expect("a callback");
    let (target, port) = generic_channel::channel::<u32>().expect("a channel");
    let relay = admit_relay(&honest, target);
    let (opened, operations) = unbounded();
    let shared = GenericCallback::new(move |operation: Result<CacheOperation, _>| {
        if operation.is_ok() {
            let _ = opened.send(());
        }
    })
    .expect("a cache");
    let honest_cache = cache_handle(&honest, &shared);

    // The other process: more handles of the same cache, callbacks and relayed senders than a
    // group may have unfinished messages.
    let mut unfinished = Vec::new();
    for _ in 0..=MOST_OF_A_PROCESS {
        unfinished.push(raw(cache_handle(&hostile, &shared)));
        let callback = admit_callback(&hostile, |_: Result<u32, _>| {}).expect("a callback");
        unfinished.push(raw(callback));
        let (target, _port) = generic_channel::channel::<u32>().expect("a channel");
        unfinished.push(raw(admit_relay(&hostile, target)));
    }
    stall(unfinished);

    callback.send(3).expect("sent");
    assert_eq!(
        callback_received.recv_timeout(WAIT),
        Ok(3),
        "the callback of the other process is not read"
    );
    relay.send(4).expect("sent");
    assert_eq!(
        port.try_recv_timeout(WAIT).ok(),
        Some(4),
        "the relayed sender of the other process is not read"
    );
    let (answer, _answered) = GenericCallback::new_blocking().expect("a callback");
    honest_cache
        .send(CacheOperation::Keys {
            request: None,
            options: Default::default(),
            callback: answer,
        })
        .expect("sent");
    assert_eq!(
        operations.recv_timeout(WAIT),
        Ok(()),
        "the cache handle of the other process is not read"
    );
}
