// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 35, the GL player thread (issue #400, F6 of `docs/design/process-broker.md`).
//!
//! The stand-in for the thread is as unforgiving as the real one: it counts (`bogus`) an
//! `UnregisterPlayer` for a number that is not live, and `Lock`, `Unlock` and `Exit` from a
//! content process, where the real thread would unregister another page's player, take a
//! number out of WebRender's table of external images, or end. A player is made the way the
//! engine makes one: the process sends `RegisterPlayer` with a callback of its own through its
//! gate, the stand-in numbers the player and sends the number to the callback that the gate
//! put in, and the process reads its own callback.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use euclid::default::Size2D;
use media::{GLPlayerMsg, GLPlayerMsgForward, WindowGLContext};
use preck_broker::{MOST_PLAYERS, ProcessRecord, admit_gl_players};
use servo_base::generic_channel::{GenericCallback, GenericReceiver, GenericSender, channel};
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::IdNamespace;

fn own() -> ServoUrl {
    ServoUrl::parse("http://www.own.example/page.html").expect("an address")
}

/// What the stand-in thread has seen.
#[derive(Default)]
struct Seen {
    registered: usize,
    unregistered: Vec<u64>,
    refused_kinds: Vec<&'static str>,
}

struct Thread {
    sender: GenericSender<GLPlayerMsg>,
    players: Arc<Mutex<HashMap<u64, GenericCallback<GLPlayerMsgForward>>>>,
    bogus: Arc<AtomicUsize>,
    seen: Arc<Mutex<Seen>>,
}

impl Thread {
    fn new() -> Thread {
        let (sender, port) = channel::<GLPlayerMsg>().expect("a channel");
        let players: Arc<Mutex<HashMap<u64, GenericCallback<GLPlayerMsgForward>>>> = Arc::default();
        let bogus = Arc::new(AtomicUsize::new(0));
        let seen = Arc::new(Mutex::new(Seen::default()));
        {
            let (players, bogus, seen) =
                (Arc::clone(&players), Arc::clone(&bogus), Arc::clone(&seen));
            let next = AtomicU64::new(100);
            thread::spawn(move || {
                while let Ok(message) = port.recv() {
                    match message {
                        GLPlayerMsg::RegisterPlayer(callback) => {
                            let id = next.fetch_add(1, Ordering::SeqCst);
                            players
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .insert(id, callback.clone());
                            seen.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .registered += 1;
                            // The real thread `unwrap`s this send.
                            if callback.send(GLPlayerMsgForward::PlayerId(id)).is_err() {
                                bogus.fetch_add(1, Ordering::SeqCst);
                            }
                        },
                        GLPlayerMsg::UnregisterPlayer(id) => {
                            if players
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .remove(&id)
                                .is_none()
                            {
                                bogus.fetch_add(1, Ordering::SeqCst);
                            }
                            seen.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .unregistered
                                .push(id);
                        },
                        GLPlayerMsg::Lock(id, _) => {
                            seen.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .refused_kinds
                                .push("Lock");
                            let _ = id;
                        },
                        GLPlayerMsg::Unlock(_) => {
                            seen.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .refused_kinds
                                .push("Unlock");
                        },
                        GLPlayerMsg::Exit => {
                            seen.lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .refused_kinds
                                .push("Exit");
                        },
                    }
                }
            });
        }
        Thread {
            sender,
            players,
            bogus,
            seen,
        }
    }

    fn context(&self) -> WindowGLContext {
        let mut context = WindowGLContext::inactive();
        context.glplayer_thread_sender = Some(self.sender.clone());
        context
    }

    fn unregistered(&self) -> Vec<u64> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .unregistered
            .clone()
    }

    fn refused_kinds(&self) -> Vec<&'static str> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .refused_kinds
            .clone()
    }

    fn live(&self, id: u64) -> bool {
        self.players
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&id)
    }

    fn bogus(&self) -> usize {
        self.bogus.load(Ordering::SeqCst)
    }
}

struct Process {
    record: Arc<ProcessRecord>,
    context: WindowGLContext,
}

thread_local! {
    static NAMESPACE_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

fn process(thread: &Thread, namespace: u32) -> Process {
    // The namespace of ids is one for each thread, and each test runs on a thread of its own.
    if !NAMESPACE_INSTALLED.replace(true) {
        PipelineNamespace::install(PipelineNamespaceId(9));
    }
    let record = ProcessRecord::quiet(format!("test {namespace}"));
    let painter = PainterId::from(IdNamespace(namespace));
    record.hold_url(&own());
    record.hold_pipeline(
        PipelineId {
            namespace_id: PipelineNamespaceId(namespace),
            index: servo_base::id::Index::new(1).expect("an index"),
        },
        WebViewId::new(painter),
        &own(),
    );
    let context = admit_gl_players(&record, &thread.context());
    Process { record, context }
}

/// The next message of a player's callback, which must come within 20 seconds.
fn next(receiver: &GenericReceiver<GLPlayerMsgForward>) -> GLPlayerMsgForward {
    let Ok(message) = receiver.try_recv_timeout(Duration::from_secs(20)) else {
        panic!("no message for the player in 20 seconds");
    };
    message
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited for {what} for 20 seconds"
        );
        thread::sleep(Duration::from_millis(2));
    }
}

impl Process {
    fn gate(&self) -> &GenericSender<GLPlayerMsg> {
        self.context
            .glplayer_thread_sender
            .as_ref()
            .expect("a gate to the thread")
    }

    /// The process registers a player: its callback, and the number that it is given.
    fn register(&self) -> (u64, GenericReceiver<GLPlayerMsgForward>) {
        let (callback, receiver) = GenericCallback::new_blocking().expect("a callback");
        self.gate()
            .send(GLPlayerMsg::RegisterPlayer(callback))
            .expect("the gate");
        let Ok(GLPlayerMsgForward::PlayerId(id)) =
            receiver.try_recv_timeout(Duration::from_secs(20))
        else {
            panic!("the player was not numbered");
        };
        (id, receiver)
    }

    /// Send `messages`, then an unregistration of the player `marker` that the process holds,
    /// and wait until the thread has seen it.
    fn send_all(&self, thread: &Thread, marker: u64, messages: Vec<GLPlayerMsg>) {
        for message in messages {
            self.gate().send(message).expect("the gate");
        }
        self.gate()
            .send(GLPlayerMsg::UnregisterPlayer(marker))
            .expect("the gate");
        wait_until("the marker", || thread.unregistered().contains(&marker));
    }
}

#[test]
fn check_35_a_player_is_the_processs_when_the_thread_numbered_it_for_the_process() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let theirs = process(&thread, 4);
    let (own_id, _own_receiver) = mine.register();
    let (marker, _marker_receiver) = mine.register();
    let (their_id, _their_receiver) = theirs.register();
    assert!(mine.record.holds_player(own_id));
    assert!(!mine.record.holds_player(their_id));

    // Another process's player, and a number that was never made: not unregistered.
    mine.send_all(
        &thread,
        marker,
        vec![
            GLPlayerMsg::UnregisterPlayer(their_id),
            GLPlayerMsg::UnregisterPlayer(9_999),
        ],
    );
    assert!(
        thread.live(their_id),
        "another process's player was unregistered"
    );
    assert_eq!(
        thread.bogus(),
        0,
        "the thread would have unregistered a number that is not a player"
    );
    assert_eq!(mine.record.refused(), 2);
    // Its own: unregistered, once.
    let (second_marker, _second_receiver) = mine.register();
    mine.send_all(
        &thread,
        second_marker,
        vec![
            GLPlayerMsg::UnregisterPlayer(own_id),
            GLPlayerMsg::UnregisterPlayer(own_id),
        ],
    );
    assert!(!thread.live(own_id));
    assert_eq!(
        thread
            .unregistered()
            .iter()
            .filter(|id| **id == own_id)
            .count(),
        1,
        "a player was unregistered twice"
    );
    assert_eq!(thread.bogus(), 0);
}

#[test]
fn check_35_what_only_the_first_process_sends_is_refused() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let (id, _receiver) = mine.register();
    let (marker, _marker_receiver) = mine.register();
    let (reply, _answers) = channel().expect("a channel");
    mine.send_all(
        &thread,
        marker,
        vec![
            GLPlayerMsg::Lock(id, reply),
            GLPlayerMsg::Unlock(id),
            GLPlayerMsg::Exit,
        ],
    );
    assert_eq!(
        thread.refused_kinds(),
        Vec::<&str>::new(),
        "a content process sent what only the first process sends"
    );
    assert!(thread.live(id));
    assert_eq!(mine.record.refused(), 3);
}

#[test]
fn check_35_what_the_thread_sends_to_a_player_is_forwarded() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let (id, receiver) = mine.register();
    // WebRender's `Lock` reaches the page's callback through the thread, and through the
    // first process's gate for the callback.
    let (locked, _answers) = channel::<(u32, Size2D<i32>, usize)>().expect("a channel");
    let callback = thread
        .players
        .lock()
        .unwrap()
        .get(&id)
        .expect("the player")
        .clone();
    callback
        .send(GLPlayerMsgForward::Lock(locked))
        .expect("the callback");
    assert!(matches!(next(&receiver), GLPlayerMsgForward::Lock(_)));
    callback
        .send(GLPlayerMsgForward::Unlock())
        .expect("the callback");
    assert!(matches!(next(&receiver), GLPlayerMsgForward::Unlock()));
}

#[test]
fn check_35_the_number_of_players_is_bounded() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let mut held = Vec::new();
    for _ in 0..MOST_PLAYERS {
        held.push(mine.register());
    }
    assert_eq!(thread.seen.lock().unwrap().registered, MOST_PLAYERS);
    // One more is refused, and its callback is dropped with it.
    let (callback, receiver) = GenericCallback::new_blocking().expect("a callback");
    mine.gate()
        .send(GLPlayerMsg::RegisterPlayer(callback))
        .expect("the gate");
    assert!(
        receiver.recv().is_err(),
        "a player past the bound was numbered"
    );
    let (marker, _) = &held[0];
    mine.send_all(&thread, *marker, Vec::new());
    assert_eq!(
        thread.seen.lock().unwrap().registered,
        MOST_PLAYERS,
        "the thread was asked for one more"
    );
    // A player that is unregistered gives its place back.
    let (marker, _) = &held[1];
    mine.send_all(&thread, *marker, Vec::new());
    let _ = mine.register();
}

#[test]
fn check_35_the_players_of_a_process_that_ended_are_unregistered() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let theirs = process(&thread, 4);
    let (first, first_receiver) = mine.register();
    let (second, _second_receiver) = mine.register();
    let (their_id, _their_receiver) = theirs.register();
    drop(first_receiver);

    mine.record.close();
    let Process { context, .. } = mine;
    drop(context);
    wait_until("the players of the process to be unregistered", || {
        !thread.live(first) && !thread.live(second)
    });
    assert!(
        thread.live(their_id),
        "another process's player was unregistered"
    );
    assert_eq!(thread.bogus(), 0);
}

#[test]
fn check_35_a_player_that_is_numbered_after_the_process_is_gone_is_unregistered() {
    let thread = Thread::new();
    let mine = process(&thread, 3);
    let (callback, receiver) = GenericCallback::new_blocking().expect("a callback");
    // The process is collected before the thread numbers the player: hold the thread's input by
    // closing the record, then register.
    mine.record.close();
    mine.gate()
        .send(GLPlayerMsg::RegisterPlayer(callback))
        .expect("the gate");
    wait_until("the thread to register the player", || {
        thread.seen.lock().unwrap().registered == 1
    });
    // The thread numbered it; the first process let go of it at once.
    wait_until("the player to be unregistered", || {
        thread.players.lock().unwrap().is_empty()
    });
    drop(receiver);
    assert_eq!(thread.bogus(), 0);
    assert_eq!(mine.record.pending_replies(), 0);
}
