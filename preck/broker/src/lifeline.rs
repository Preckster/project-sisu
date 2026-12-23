// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lifeline of a child process, and the end of the process (issue #771).
//!
//! A lifeline is a channel whose sending end a child holds and never writes to. It closes when the
//! child ends. A child that has been taken over can close it and run on, send into it, or begin a
//! message and never finish it. None of these may hold up the first process's own thread or the
//! router that every process shares, so each child has two threads of its own: one reads the
//! lifeline, and one watches that reader, ends the child and collects it.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use log::{error, warn};
use preck_process::ChildProcess;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericReceiver, ReceiveError, TryReceiveError};

use crate::record::ProcessRecord;

/// The name of the lifeline in a refusal.
pub const CHANNEL: &str = "lifeline";

/// The times that [`watch`] goes by. The engine uses the default.
#[derive(Clone, Copy, Debug)]
pub struct LifelineTimes {
    /// How long one wait of the reading thread lasts. After each, it says that it is waiting.
    pub tick: Duration,
    /// The reading thread waits for a message no longer than `tick`. If it has said nothing for
    /// this long, twice in a row, a message has begun and has not been finished. (Twice, so that
    /// a computer that was asleep is not taken for that.)
    pub silence: Duration,
    /// How long a child may go on running after its lifeline has closed.
    pub grace: Duration,
}

impl Default for LifelineTimes {
    fn default() -> Self {
        Self {
            tick: Duration::from_secs(5),
            silence: Duration::from_secs(10),
            grace: Duration::from_secs(10),
        }
    }
}

/// What the reading thread has to say.
enum Read {
    Waiting,
    Closed,
    Sent,
}

/// Watch the child `process`, whose lifeline is `lifeline`, on threads of its own, and call
/// `ended` when the child has ended and has been collected.
///
/// The child is ended if it sends anything into its lifeline (a refusal, kept in `record`), if it
/// is still running [`grace`](LifelineTimes::grace) after its lifeline closed, or if it cannot be
/// watched.
pub fn watch<T>(
    process: ChildProcess,
    lifeline: GenericReceiver<T>,
    record: Option<Arc<ProcessRecord>>,
    times: LifelineTimes,
    ended: impl FnOnce() + Send + 'static,
) where
    T: Serialize + for<'de> Deserialize<'de> + Send + 'static,
{
    let pid = process.pid();
    // The process is handed over only once the thread is there, so that it is still here to be
    // ended if there is none.
    let (hand_over, handed_over) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name(format!("Lifeline:{pid}"))
        .spawn(move || {
            let Ok((process, ended)): Result<(ChildProcess, _), _> = handed_over.recv() else {
                return;
            };
            end_with_lifeline(process, lifeline, record.as_deref(), times);
            ended();
        });
    match spawned {
        Ok(_) => {
            let _ = hand_over.send((process, ended));
        },
        Err(error) => {
            error!("Could not watch process {pid}, so it is ended: {error}");
            let mut process = process;
            process.kill();
            ended();
        },
    }
}

/// Wait until the child has to be ended or has closed its lifeline, then end and collect it.
fn end_with_lifeline<T>(
    mut process: ChildProcess,
    lifeline: GenericReceiver<T>,
    record: Option<&ProcessRecord>,
    times: LifelineTimes,
) where
    T: Serialize + for<'de> Deserialize<'de> + Send + 'static,
{
    let pid = process.pid();
    let (say, heard) = mpsc::channel();
    let reader = thread::Builder::new()
        .name(format!("LifelineRead:{pid}"))
        .spawn(move || {
            loop {
                let read = match lifeline.try_recv_timeout(times.tick) {
                    Err(TryReceiveError::Empty) => Read::Waiting,
                    Ok(_) |
                    Err(TryReceiveError::ReceiveError(ReceiveError::DeserializationFailed(_))) => {
                        Read::Sent
                    },
                    Err(TryReceiveError::ReceiveError(_)) => Read::Closed,
                };
                let go_on = matches!(read, Read::Waiting);
                if say.send(read).is_err() || !go_on {
                    break;
                }
            }
        });
    if let Err(error) = reader {
        error!("Could not watch process {pid}, so it is ended: {error}");
        process.kill();
        return;
    }

    let mut silent = 0;
    let refusal = loop {
        match heard.recv_timeout(times.silence) {
            Ok(Read::Waiting) => silent = 0,
            Ok(Read::Closed) | Err(RecvTimeoutError::Disconnected) => break None,
            Ok(Read::Sent) => break Some("a message was sent into it"),
            Err(RecvTimeoutError::Timeout) => {
                silent += 1;
                if silent == 2 {
                    break Some("a message was begun in it and not finished");
                }
            },
        }
    };

    match refusal {
        Some(reason) => {
            match record {
                Some(record) => record.refuse(CHANNEL, "anything", reason.to_owned()),
                None => warn!("Process {pid} broke the rule of its lifeline: {reason}"),
            }
            // This ends the reading thread as well, if it still waits for the rest of a message.
            process.kill();
        },
        None => {
            let closed = Instant::now();
            while process.exit_status().is_none() {
                if closed.elapsed() >= times.grace {
                    warn!(
                        "Process {pid} closed its lifeline and still ran {:?} later; it is ended",
                        times.grace
                    );
                    process.kill();
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            process.wait();
        },
    }
}
