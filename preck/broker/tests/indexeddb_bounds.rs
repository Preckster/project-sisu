// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! **Check 63, very many IndexedDB requests at once** (issue #1628): what the first process holds
//! for them stays bounded, and none is left without an answer.

// The channels between processes are what the bound is about.
#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use preck_broker::{AnswerBounds, ProcessRecord, admit_storage_threads};
use profile_traits::generic_callback::GenericCallback;
use servo_base::generic_channel::{GenericReceiver, GenericSend, GenericSender, channel};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::{ImmutableOrigin, ServoUrl};
use storage_traits::StorageThreads;
use storage_traits::indexeddb::{
    AsyncOperation, AsyncReadOnlyOperation, BackendError, BackendResult, IndexedDBKeyRange,
    IndexedDBThreadMsg, IndexedDBTxnMode, SyncOperation, TxnCompleteMsg,
};

#[path = "support/descriptor_limit.rs"]
mod descriptor_limit;

const MANY: usize = 2000;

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

fn a_channel<T: serde::Serialize + for<'de> serde::Deserialize<'de>>()
-> (GenericSender<T>, GenericReceiver<T>) {
    channel().expect("a channel")
}

fn request(origin: &ImmutableOrigin, id: u64, errors: &Arc<AtomicUsize>) -> IndexedDBThreadMsg {
    let errors = Arc::clone(errors);
    let callback = GenericCallback::new(move |answer: Result<BackendResult<u64>, _>| {
        if matches!(answer, Ok(Err(BackendError::QuotaExceeded))) {
            errors.fetch_add(1, Ordering::SeqCst);
        }
    })
    .expect("a callback");
    IndexedDBThreadMsg::Async(
        origin.clone(),
        "database".to_owned(),
        "store".to_owned(),
        1,
        id,
        IndexedDBTxnMode::Readonly,
        AsyncOperation::ReadOnly(AsyncReadOnlyOperation::Count {
            callback,
            key_range: IndexedDBKeyRange::default(),
        }),
    )
}

fn commit(origin: &ImmutableOrigin, txn: u64, errors: &Arc<AtomicUsize>) -> IndexedDBThreadMsg {
    let errors = Arc::clone(errors);
    let callback = GenericCallback::new(move |answer: Result<TxnCompleteMsg, _>| {
        if answer.is_ok_and(|answer| matches!(answer.result, Err(BackendError::QuotaExceeded))) {
            errors.fetch_add(1, Ordering::SeqCst);
        }
    })
    .expect("a callback");
    IndexedDBThreadMsg::Sync(SyncOperation::Commit(
        callback,
        origin.clone(),
        "database".to_owned(),
        txn,
    ))
}

#[test]
fn check_63_very_many_indexeddb_requests_are_each_answered_and_stay_bounded() {
    descriptor_limit::raise();
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });

    // 16 senders, 12 of them in one gate, 9 of those for requests.
    let record =
        ProcessRecord::quiet_with_answer_bounds("indexeddb", AnswerBounds::with_channels(16));
    let origin = ServoUrl::parse("https://own.example/")
        .expect("a URL")
        .origin();
    record.hold_origin(&origin);

    let (client_storage, _client_storage) = a_channel();
    let (indexed_db, storage) = a_channel::<IndexedDBThreadMsg>();
    let (web_storage, _web_storage) = a_channel();
    let (cache_storage, _cache_storage) = a_channel();
    let threads = admit_storage_threads(
        &record,
        &StorageThreads::new(client_storage, indexed_db, web_storage, cache_storage),
    );

    // The storage thread answers none of them: what it holds, stays held.
    let errors = Arc::new(AtomicUsize::new(0));
    for id in 0..MANY {
        threads
            .send(request(&origin, id as u64, &errors))
            .expect("the gate takes it");
    }
    let held: Vec<_> = (0..9)
        .map(|_| storage.recv().expect("a request that was passed on"))
        .collect();
    wait_until("an error for each request over the bound", || {
        errors.load(Ordering::SeqCst) == MANY - 9
    });
    wait_until("the refused to be let go", || {
        record.answers().open_channels() == 9
    });
    assert!(storage.try_recv().is_err(), "no more than 9 are passed on");

    // There is still room for what ends a transaction.
    let commit_errors = Arc::new(AtomicUsize::new(0));
    for txn in 0..3 {
        threads
            .send(commit(&origin, txn, &commit_errors))
            .expect("the gate takes it");
    }
    let commits: Vec<_> = (0..3)
        .map(|_| storage.recv().expect("a commit that was passed on"))
        .collect();
    assert_eq!(record.answers().open_channels(), 12);

    // Past the gate's bound, while the process takes no answer: the gate owes only so many, and
    // then reads no further.
    let (release, blocked) = crossbeam_channel::bounded::<()>(0);
    assert!(record.answers().submit(
        Box::new(move || {
            let _ = blocked.recv();
        }),
        1,
    ));
    let before = record.refused();
    // From a thread of its own, as the process is: its send waits once the gate reads no further.
    let sender = thread::spawn({
        let (threads, origin) = (threads.clone(), origin.clone());
        let commit_errors = Arc::clone(&commit_errors);
        move || {
            for txn in 0..MANY {
                threads
                    .send(commit(&origin, txn as u64, &commit_errors))
                    .expect("the gate takes it");
            }
        }
    });
    wait_until("the gate to owe all it may", || {
        record.refused() - before >= 256
    });
    thread::sleep(Duration::from_millis(500));
    assert_eq!(record.refused() - before, 256);
    assert_eq!(commit_errors.load(Ordering::SeqCst), 0);

    // It takes them again: every one is answered.
    drop(release);
    wait_until("an error for each commit over the bound", || {
        commit_errors.load(Ordering::SeqCst) == MANY
    });
    sender.join().expect("every commit was sent");
    drop((held, commits));
}
