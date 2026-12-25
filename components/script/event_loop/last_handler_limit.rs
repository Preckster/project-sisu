// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ends a last handler of a closed tab that is still running when the tab has had its time
//! (issue #1391).

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
#[cfg(not(feature = "spidermonkey"))]
use std::sync::atomic::Ordering;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use log::warn;

#[cfg(not(feature = "spidermonkey"))]
use crate::event_loop::script_thread::ScriptThread;
use crate::runtime::script_runtime::ThreadSafeJSContext;

/// How often a script that still runs after the time is interrupted again: one interrupt ends
/// only what runs at that moment.
const INTERRUPT_REPEAT: Duration = Duration::from_millis(100);

/// While this lives, script on the thread of `context` is interrupted from `end` on. The thread
/// itself cannot do that: it is the one that runs the script.
pub(crate) struct LastHandlerLimit<'a> {
    /// `end`, while this lives: what the script thread asks before it starts more script.
    current: &'a Cell<Option<Instant>>,
    disarm: Option<Sender<()>>,
    watchdog: Option<JoinHandle<()>>,
    #[cfg(not(feature = "spidermonkey"))]
    context: ThreadSafeJSContext,
    /// Whether the whole thread is told to end.
    #[cfg(not(feature = "spidermonkey"))]
    closing: Arc<AtomicBool>,
}

impl<'a> LastHandlerLimit<'a> {
    pub(crate) fn new(
        context: ThreadSafeJSContext,
        closing: Arc<AtomicBool>,
        end: Instant,
        current: &'a Cell<Option<Instant>>,
    ) -> LastHandlerLimit<'a> {
        current.set(Some(end));
        // On Boa an interrupt would empty the microtask queue, the other pages' share of it too.
        #[cfg(not(feature = "spidermonkey"))]
        js::jobs::interrupt_ends_only_what_runs_while(Some(ScriptThread::last_handlers_are_over));
        let (disarm, disarmed) = channel::<()>();
        let interrupted = context.clone();
        let watchdog = thread::Builder::new()
            .name("LastHandlers".to_owned())
            .spawn(move || {
                let mut wait = end.saturating_duration_since(Instant::now());
                // Nothing is ever sent: dropping the sender ends the wait.
                while disarmed.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
                    interrupted.request_interrupt_callback();
                    wait = INTERRUPT_REPEAT;
                }
            })
            .inspect_err(|error| warn!("No time limit for the last handlers of a page: {error}"))
            .ok();
        #[cfg(feature = "spidermonkey")]
        let _ = (context, closing);
        LastHandlerLimit {
            current,
            disarm: Some(disarm),
            watchdog,
            #[cfg(not(feature = "spidermonkey"))]
            context,
            #[cfg(not(feature = "spidermonkey"))]
            closing,
        }
    }
}

impl Drop for LastHandlerLimit<'_> {
    fn drop(&mut self) {
        self.disarm.take();
        // Joined, so that no interrupt is asked for after this.
        if let Some(watchdog) = self.watchdog.take() {
            let _ = watchdog.join();
        }
        // Only now: an interrupt may arrive until the watchdog is gone.
        self.current.set(None);
        // On Boa the request stays until it is taken, and would end every later script of the
        // thread. One of the hang monitor, which ends the whole thread, is kept (or made again,
        // if the job queue took it).
        #[cfg(not(feature = "spidermonkey"))]
        {
            js::jobs::interrupt_ends_only_what_runs_while(None);
            self.context.take_interrupt_request();
            if self.closing.load(Ordering::SeqCst) {
                self.context.request_interrupt_callback();
            }
        }
    }
}
