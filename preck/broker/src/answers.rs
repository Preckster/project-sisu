// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The answers that the first process writes into the senders of a content process (F31 of
//! `docs/design/process-broker.md`, issue #511).
//!
//! A message of a content process often carries a sender for its answer (a reply channel, a
//! callback), and a thread of the first process writes the answer into it. A **send into a Unix
//! socket whose buffer is full waits** until the process has read. A process that keeps the
//! receiving end and never reads would stop that thread: the constellation's, the WebGL thread,
//! the network's, and every page with it.
//!
//! The gates read each message of a process inside a scope ([`Answers`] is the scope of one
//! process, `servo_base::generic_channel::read_answers_through`), and every sender that a gate reads
//! is replaced, as it is read, by one that the first process makes:
//!
//! ```text
//!  thread of the first process --send--> [ the first process's sender ]
//!        (never waits for the process)          |  read at once by the process's own router
//!                                               v
//!                       [ queue of MOST_UNSENT_ANSWERS answers, never waited for ]
//!                                               |  the process's own writer thread
//!                                               v
//!                          [ the sender that the content process wrote ]
//! ```
//!
//! * **What waits is one thread for each process**, the writer: a process that does not read
//!   stops its own answers and nobody else's.
//! * **What is queued is bounded.** An answer that does not fit (the process has not read the
//!   [`MOST_UNSENT_ANSWERS`] before it) is dropped, and the sender that it was for sees the
//!   answers stop. The first process does not keep them: a process that never reads cannot use up
//!   the first process's memory.
//! * **What the first process holds for the process is bounded.** A sender that the process
//!   writes costs the first process a channel (two descriptors) and a route of the router, until
//!   the first process has dropped every copy of the sender it answers into. A process may have
//!   [`MOST_ANSWER_CHANNELS`] at once; a message that carries more is not read (the gate
//!   logs it as unreadable), and the senders in it are dropped, so that what waits for them sees
//!   the channel close.
//!
//! Windows: the gates read there through the IPC router, which is shared and reads before a gate
//! can set a scope, so the senders are not replaced there (F32, F36 of the design note; the
//! reads of #510).

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use ipc_channel::router::RouterProxy;
use servo_base::generic_channel::{
    AnswerJob, AnswerOutbox, AnswerPlace, AnswerScope, AnswerScopeGuard, read_answers_through,
};

/// How many senders that a content process wrote the first process may answer into at once. Each
/// is a channel of the first process from the moment its message is read until the first process
/// has let go of it: **three descriptors** of the first process (the sender that the process
/// wrote, the sender that the first process's threads answer into, and the receiving end that the
/// process's router reads), so this is also a bound on the descriptors that a process makes the
/// first process hold: 768 of the 8,192 that the first process has. The senders of one message of
/// an honest page are a few, and a page has a few dozen messages that wait for an answer; a page
/// that loads very many resources at once has a callback for each.
pub const MOST_ANSWER_CHANNELS: usize = 256;

/// How many answers may wait for a content process to read the ones before them. A process that
/// has not read these has stopped reading: the answers after them are dropped. The answers of an
/// honest process are read as they come, by a thread that does nothing else.
pub const MOST_UNSENT_ANSWERS: usize = 256;

/// The bounds of one process's answers: [`MOST_ANSWER_CHANNELS`] and [`MOST_UNSENT_ANSWERS`], unless
/// a test asks for fewer, so that it does not have to fill what an engine's process may fill.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnswerBounds {
    /// How many senders that the process wrote the first process answers into at once.
    pub channels: usize,
    /// How many answers wait for the process to read the ones before them.
    pub unsent: usize,
}

impl Default for AnswerBounds {
    fn default() -> AnswerBounds {
        AnswerBounds {
            channels: MOST_ANSWER_CHANNELS,
            unsent: MOST_UNSENT_ANSWERS,
        }
    }
}

/// What the threads that answer, and the process's own threads, share.
#[derive(Default)]
struct Counters {
    /// Senders that the process wrote and that the first process still answers into.
    open: AtomicUsize,
    /// Answers in the queue or being written.
    unsent: AtomicUsize,
    /// Answers dropped because the queue was full.
    dropped: AtomicUsize,
    /// Answers that the writer has written (or found nobody to read).
    written: AtomicUsize,
    /// Senders that were not admitted, because the process had too many already (the message
    /// that carried one was not read, and so nothing is owed for it).
    turned_away: AtomicUsize,
}

/// Counts a sender that the process wrote until the first process lets go of it.
struct Open(Arc<Counters>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The queue of answers of one process, and the thread that writes them.
struct Outbox {
    counters: Arc<Counters>,
    label: String,
    log: bool,
    unsent_bound: usize,
    /// `None` once the process is gone: nothing more is queued.
    queue: Mutex<Option<Sender<AnswerJob>>>,
    /// The writer's end, until the thread that takes it is started.
    writer: Mutex<Option<Receiver<AnswerJob>>>,
}

impl AnswerOutbox for Outbox {
    fn submit(&self, job: AnswerJob) -> bool {
        // The writer thread is started by the first answer, and not before: a process that is
        // never answered into a sender of its own costs nothing.
        if let Some(receiver) = self
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            let counters = Arc::clone(&self.counters);
            let spawned = thread::Builder::new()
                .name(format!("Gate:answers:{}", self.label))
                .spawn(move || {
                    // Ends when the queue has no sender any more: the process is gone and the
                    // first process has dropped every sender that it answers into.
                    while let Ok(job) = receiver.recv() {
                        job();
                        counters.unsent.fetch_sub(1, Ordering::Relaxed);
                        counters.written.fetch_add(1, Ordering::Relaxed);
                    }
                });
            if let Err(error) = spawned {
                eprintln!(
                    "preck-broker: content process {}: the first process could not start a thread \
                     that writes its answers: {error}",
                    self.label
                );
                *self.queue.lock().unwrap_or_else(PoisonError::into_inner) = None;
                return false;
            }
        }
        let queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(queue) = queue.as_ref() else {
            return false;
        };
        self.counters.unsent.fetch_add(1, Ordering::Relaxed);
        match queue.try_send(job) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.counters.unsent.fetch_sub(1, Ordering::Relaxed);
                if self.counters.dropped.fetch_add(1, Ordering::Relaxed) == 0 && self.log {
                    eprintln!(
                        "preck-broker: content process {}: answers: it has not read the {} \
                         answers before the last, and the answers after them are dropped",
                        self.label, self.unsent_bound
                    );
                }
                false
            },
        }
    }
}

/// The scope of one content process: what a gate reads its messages inside, so that the senders
/// in them are answered into without waiting (see the module).
pub struct Answers {
    counters: Arc<Counters>,
    outbox: Arc<Outbox>,
    channels_bound: usize,
    /// A thread of the process's own that reads the answers of the first process's threads and
    /// puts them into the queue. Made with the first sender.
    router: OnceLock<RouterProxy>,
    closed: AtomicBool,
}

impl Answers {
    pub(crate) fn new(label: &str, log: bool, bounds: AnswerBounds) -> Answers {
        let counters = Arc::new(Counters::default());
        let (queue, writer) = bounded(bounds.unsent);
        Answers {
            outbox: Arc::new(Outbox {
                counters: Arc::clone(&counters),
                label: label.to_owned(),
                log,
                unsent_bound: bounds.unsent,
                queue: Mutex::new(Some(queue)),
                writer: Mutex::new(Some(writer)),
            }),
            channels_bound: bounds.channels,
            counters,
            router: OnceLock::new(),
            closed: AtomicBool::new(false),
        }
    }

    /// Until the guard is dropped, the thread that calls this replaces every sender that it reads
    /// from a message (see the module). A gate calls it around each read of its channel.
    pub fn reading(self: &Arc<Self>) -> AnswerScopeGuard {
        let scope: Arc<dyn AnswerScope> = Arc::clone(self) as Arc<dyn AnswerScope>;
        read_answers_through(&scope)
    }

    /// The process is gone: no sender is replaced from now on, and nothing more is queued. What
    /// is in the queue is still written (into senders whose receiving end has gone, which is a
    /// failure that ends the writer's work quickly).
    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        *self
            .outbox
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Senders that the process wrote and that the first process still answers into.
    pub fn open_channels(&self) -> usize {
        self.counters.open.load(Ordering::Relaxed)
    }

    /// Answers that wait for the process to read the ones before them (and the one that is
    /// being written).
    pub fn unsent(&self) -> usize {
        self.counters.unsent.load(Ordering::Relaxed)
    }

    /// Answers that were dropped, because the process had not read the ones before them.
    pub fn dropped(&self) -> usize {
        self.counters.dropped.load(Ordering::Relaxed)
    }

    /// Senders that were turned away because the process had [`MOST_ANSWER_CHANNELS`] already.
    /// The message that carried one was not read (it is a refusal of the gate), so no answer is
    /// owed for it.
    pub fn turned_away(&self) -> usize {
        self.counters.turned_away.load(Ordering::Relaxed)
    }

    /// Answers that the writer has written, or found nobody to read.
    pub fn written(&self) -> usize {
        self.counters.written.load(Ordering::Relaxed)
    }
}

impl AnswerScope for Answers {
    fn admit(&self) -> Result<AnswerPlace, String> {
        if self.closed.load(Ordering::Relaxed) {
            return Err("the process has ended".to_owned());
        }
        // Count first, and undo if it is too many: two senders read at once must not both pass.
        if self.counters.open.fetch_add(1, Ordering::Relaxed) >= self.channels_bound {
            self.counters.open.fetch_sub(1, Ordering::Relaxed);
            self.counters.turned_away.fetch_add(1, Ordering::Relaxed);
            return Err(format!(
                "it has {} senders that the first process answers into already",
                self.channels_bound
            ));
        }
        let keep: Box<dyn Any + Send> = Box::new(Open(Arc::clone(&self.counters)));
        let outbox: Arc<dyn AnswerOutbox> = Arc::clone(&self.outbox) as Arc<dyn AnswerOutbox>;
        Ok(AnswerPlace { keep, outbox })
    }

    fn router(&self) -> &RouterProxy {
        self.router.get_or_init(RouterProxy::new)
    }
}
