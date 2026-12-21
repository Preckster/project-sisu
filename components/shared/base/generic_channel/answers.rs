// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Senders that a content process wrote into a message, and what the first process does with
//! them (F31 of `docs/design/process-broker.md`).
//!
//! A message of a content process often carries the sender for its answer. A thread of the first
//! process writes the answer into it, and a **send into a Unix socket whose buffer is full waits**
//! until the process reads. A process that keeps the receiving end and never reads would stop the
//! thread: the constellation's, the WebGL thread, the network, the first process's main thread,
//! each of which serves every page.
//!
//! So a thread of the first process that reads the messages of one content process (a gate) reads
//! them **inside a scope** ([`read_answers_through`]), and every sender that it reads is replaced,
//! as it is read, by a sender of the first process's own:
//!
//! * the first process's threads answer into the new sender, and the answer is read at once by a
//!   thread of the process's own (its router, [`AnswerScope::router`]) that does nothing but put
//!   it into a queue **that is never waited for** ([`AnswerOutbox::submit`]); a queue that is
//!   full drops the answer;
//! * another thread of the process's own (its writer) takes the answers out of the queue and
//!   writes each into the sender that the content process wrote. This is the one place that
//!   waits for the process, and it is a thread that serves that process only.
//!
//! The scope is a thread-local value, because a sender is read by the `Deserialize` of the types
//! of this module, wherever it is in the message: the one place that finds every sender of every
//! message without a list of the messages that carry one.

use std::any::Any;
use std::cell::RefCell;
use std::sync::Arc;

use ipc_channel::SerDeError;
use ipc_channel::ipc::{self, IpcSender};
use ipc_channel::router::RouterProxy;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A write that waits for the content process: one answer into one of its senders.
pub type AnswerJob = Box<dyn FnOnce() + Send + 'static>;

/// Where answers wait for the thread that writes them into a content process's senders.
pub trait AnswerOutbox: Send + Sync {
    /// Put `job` into the queue, **without waiting**. `false` if the queue is full or has ended,
    /// and the job is dropped.
    fn submit(&self, job: AnswerJob) -> bool;
}

/// What a scope gives for one sender that was read.
pub struct AnswerPlace {
    /// What counts the sender, and is dropped when the first process lets it go.
    pub keep: Box<dyn Any + Send>,
    /// Where its answers go.
    pub outbox: Arc<dyn AnswerOutbox>,
}

/// What a gate of one content process says about the senders of its messages.
pub trait AnswerScope: Send + Sync {
    /// A sender has been read: it may be answered through the first process, or why not (the
    /// process has too many already). A message with a sender that may not be answered is not
    /// read.
    fn admit(&self) -> Result<AnswerPlace, String>;

    /// The router that reads the answers of this process: a thread of the process's own, so that
    /// the work of reading them does not hold up what every process shares.
    fn router(&self) -> &RouterProxy;
}

thread_local! {
    static SCOPE: RefCell<Option<Arc<dyn AnswerScope>>> = const { RefCell::new(None) };
}

/// Ends the scope that [`read_answers_through`] began.
#[must_use = "the scope ends when this is dropped"]
pub struct AnswerScopeGuard {
    previous: Option<Arc<dyn AnswerScope>>,
}

impl Drop for AnswerScopeGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        SCOPE.with(|scope| *scope.borrow_mut() = previous);
    }
}

/// Until the returned guard is dropped, every sender that this thread reads from a message (a
/// [`GenericSender`](super::GenericSender), a [`GenericCallback`](super::GenericCallback), a
/// [`GenericOneshotSender`](super::GenericOneshotSender)) is replaced by one that the first
/// process answers into without waiting (see the module). Only the reading thread is changed.
pub fn read_answers_through(scope: &Arc<dyn AnswerScope>) -> AnswerScopeGuard {
    let previous = SCOPE.with(|current| current.borrow_mut().replace(Arc::clone(scope)));
    AnswerScopeGuard { previous }
}

/// The scope of this thread, if it is reading a content process's messages.
fn current() -> Option<Arc<dyn AnswerScope>> {
    SCOPE.with(|scope| scope.borrow().clone())
}

/// A sender that the thread has just read: itself, if no scope is on, or the first process's
/// sender that answers into it without waiting.
pub(crate) fn intercept<T>(sender: IpcSender<T>) -> Result<IpcSender<T>, String>
where
    T: Serialize + DeserializeOwned + Send + 'static,
{
    let Some(scope) = current() else {
        return Ok(sender);
    };
    proxy_ipc_sender(&scope, sender)
}

/// The first process's own sender that answers into `sender`, a sender that a content process
/// wrote, without waiting for the process (see the module). For a sender that the thread did not
/// read inside a scope: one that is a plain `IpcSender` in a message (the body of a request), which
/// a [`GenericSender`](super::GenericSender) is not, and so the scope does not find it.
pub fn proxy_ipc_sender<T>(
    scope: &Arc<dyn AnswerScope>,
    sender: IpcSender<T>,
) -> Result<IpcSender<T>, String>
where
    T: Serialize + DeserializeOwned + Send + 'static,
{
    let place = scope.admit()?;
    let (ours, answers) = ipc::channel::<T>()
        .map_err(|error| format!("the first process could not make a channel: {error}"))?;
    let AnswerPlace { keep, outbox } = place;
    // The route is on the process's own router: it is read at once, and what it does with each
    // answer does not wait. It ends, and `keep` is dropped, when every copy of `ours` is gone.
    scope.router().add_typed_route(
        answers,
        Box::new(move |received: Result<T, SerDeError>| {
            let _keep = &keep;
            let Ok(answer) = received else {
                return;
            };
            let target = sender.clone();
            let _ = outbox.submit(Box::new(move || {
                // The write that waits. A process that is gone, or that closed the channel, is
                // an error that nobody is told of: the answer had nobody to read it.
                let _ = target.send(answer);
            }));
        }),
    );
    Ok(ours)
}
