// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Compiling, on threads of its own (`docs/design/boa-swap/milestone-8.md`, section 7).
//!
//! A compile cannot be stopped. So a process has [`THREADS`] threads for it, and no more, and
//! the script's thread only waits: for `new WebAssembly.Module` where it stands, until the
//! result or an interrupt, and for the forms with a promise not at all. A compile that nobody
//! waits for any more is not started; one that has started runs to its end, which
//! [`cost`](super::cost) bounds.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use boa_engine::error::RuntimeLimitError;
use boa_engine::{JsError, JsNativeError};

use super::{MODULE_BYTES, Module, build, throw_compile_error};
use crate::boa::context::JSContext;
use crate::boa::dom::ContextAccess;

/// The threads of the process that compile.
pub(super) const THREADS: usize = 2;

/// The bytes of all modules that wait for a thread or are being compiled. Each is a copy of the
/// page's bytes.
const WAITING_BYTES: usize = 8 * MODULE_BYTES;

/// Cranelift is given what a script's thread has.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// How often a thread that waits for a compile looks at its interrupt flag.
const LOOK_AT_THE_FLAG: Duration = Duration::from_millis(10);

/// Why there is no module.
#[derive(Debug)]
pub enum Refusal {
    /// The module, or what waits to be compiled, is over a limit: a `RangeError`.
    Limit(&'static str),
    /// The bytes are no module that can be compiled: a `CompileError`.
    Invalid(String),
}

type Job = Box<dyn FnOnce() + Send>;

static WAITING: AtomicUsize = AtomicUsize::new(0);

/// Where the threads take their jobs from. `None` if not one of them could be started.
static QUEUE: LazyLock<Option<mpsc::Sender<Job>>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::channel::<Job>();
    let receiver = Arc::new(Mutex::new(receiver));
    let started = (0..THREADS)
        .filter(|_| {
            let receiver = receiver.clone();
            thread::Builder::new()
                .name("WasmCompile".to_owned())
                .stack_size(STACK_BYTES)
                .spawn(move || {
                    loop {
                        // The lock is let go before the job runs.
                        let job = receiver
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .recv();
                        match job {
                            Ok(job) => job(),
                            Err(_) => return,
                        }
                    }
                })
                .is_ok()
        })
        .count();
    (started > 0).then_some(sender)
});

/// The share of [`WAITING_BYTES`] of one job, given back when the job goes.
struct Waiting(usize);

impl Waiting {
    #[expect(
        clippy::incompatible_msrv,
        reason = "`fetch_update` is deprecated on the pinned toolchain"
    )]
    fn take(bytes: usize) -> Option<Waiting> {
        WAITING
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |waiting| {
                waiting
                    .checked_add(bytes)
                    .filter(|sum| *sum <= WAITING_BYTES)
            })
            .ok()
            .map(|_| Waiting(bytes))
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        WAITING.fetch_sub(self.0, Ordering::Relaxed);
    }
}

/// Compiles `bytes` on a thread of its own and gives the result to `done`, on that thread, or on
/// this one if the module is refused before it gets there. If `wanted` says no when a thread
/// gets to it, nothing is compiled and `done` is dropped.
pub fn compile_off_thread(
    bytes: Vec<u8>,
    wanted: impl FnOnce() -> bool + Send + 'static,
    done: impl FnOnce(Result<Module, Refusal>) + Send + 'static,
) {
    if bytes.len() > MODULE_BYTES {
        return done(Err(Refusal::Limit(
            "the module is too large to be compiled",
        )));
    }
    let Some(waiting) = Waiting::take(bytes.len()) else {
        return done(Err(Refusal::Limit("too much is waiting to be compiled")));
    };
    let Some(queue) = QUEUE.as_ref() else {
        return done(Err(Refusal::Limit("there is no thread to compile on")));
    };
    let job = move || {
        let _waiting = waiting;
        if !wanted() {
            return;
        }
        // A fault of the compiler must not take the thread along.
        let result = catch_unwind(AssertUnwindSafe(|| build(&bytes)))
            .unwrap_or_else(|_| Err(Refusal::Invalid("the compiler failed".to_owned())));
        done(result);
    };
    queue
        .send(Box::new(job))
        .expect("the threads never drop the receiver while there is a sender");
}

/// Leaves the exception for `refusal` pending.
pub fn throw_refusal(cx: &mut JSContext, refusal: Refusal) {
    match refusal {
        Refusal::Limit(message) => {
            cx.set_pending(JsNativeError::range().with_message(message).into());
        },
        Refusal::Invalid(message) => throw_compile_error(cx, &message),
    }
}

/// Compiles a module while the script waits, as `new WebAssembly.Module` does. A
/// `CompileError` or a `RangeError` is pending if it cannot be. An interrupt of the thread ends
/// the wait: then what is pending is the interrupt, which no script catches.
///
/// # Errors
/// If there is no module, or the wait was ended.
#[expect(
    clippy::result_unit_err,
    reason = "the exception is pending on the context"
)]
pub fn compile(cx: &mut JSContext, bytes: &[u8]) -> Result<Module, ()> {
    let interrupt = cx.boa_context().interrupt_flag();
    let interrupted = |cx: &mut JSContext| {
        cx.set_pending(JsError::from(RuntimeLimitError::Interrupted));
        Err(())
    };
    // Looked at before a compile starts: a thread that is to end starts none.
    if interrupt.load(Ordering::Acquire) {
        return interrupted(cx);
    }
    let abandoned = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = mpsc::channel();
    let wanted = abandoned.clone();
    compile_off_thread(
        bytes.to_vec(),
        move || !wanted.load(Ordering::Acquire),
        move |result| {
            // Nobody listens after an interrupt.
            let _ = sender.send(result);
        },
    );
    let result = loop {
        match receiver.recv_timeout(LOOK_AT_THE_FLAG) {
            Ok(result) => break result,
            Err(RecvTimeoutError::Timeout) if interrupt.load(Ordering::Acquire) => {
                abandoned.store(true, Ordering::Release);
                return interrupted(cx);
            },
            Err(RecvTimeoutError::Timeout) => {},
            Err(RecvTimeoutError::Disconnected) => {
                break Err(Refusal::Invalid("the compiler failed".to_owned()));
            },
        }
    };
    result.map_err(|refusal| throw_refusal(cx, refusal))
}

#[cfg(test)]
mod tests {
    use std::sync::MutexGuard;
    use std::time::Instant;

    use boa_engine::Context;

    use super::*;
    use crate::boa::context::in_native_function;

    const EMPTY: &[u8] = b"\0asm\x01\0\0\0";

    /// The threads are the process's, so the tests that hold them run one at a time.
    fn alone() -> MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        ALONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds every thread until the sender that is returned is dropped.
    fn hold_every_thread() -> mpsc::Sender<()> {
        let (release, released) = mpsc::channel::<()>();
        let released = Arc::new(Mutex::new(released));
        let (started, starts) = mpsc::channel();
        for _ in 0..THREADS {
            let (released, started) = (released.clone(), started.clone());
            compile_off_thread(
                EMPTY.to_vec(),
                move || {
                    started.send(()).unwrap();
                    let _ = released.lock().unwrap().recv();
                    false
                },
                |_| unreachable!(),
            );
        }
        for _ in 0..THREADS {
            starts.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        release
    }

    fn compile_in(context: &mut Context, bytes: &[u8]) -> Result<bool, JsError> {
        in_native_function(context, |cx| compile(cx, bytes).is_ok())
    }

    #[test]
    fn an_interrupt_ends_the_wait() {
        let _alone = alone();
        let release = hold_every_thread();
        let flag = Arc::new(AtomicBool::new(false));
        let mut context = Context::default();
        context.set_interrupt_flag(flag.clone());
        let asking = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            let asked = Instant::now();
            flag.store(true, Ordering::Release);
            asked
        });
        let ended = compile_in(&mut context, EMPTY);
        let now = Instant::now();
        let asked = asking.join().unwrap();
        assert!(now.duration_since(asked) < Duration::from_millis(100));
        // What is no value: script cannot catch it.
        assert!(
            ended
                .unwrap_err()
                .to_string()
                .contains("the host interrupted")
        );
        drop(release);
    }

    #[test]
    fn no_compile_starts_on_a_thread_that_is_interrupted() {
        let _alone = alone();
        let mut context = Context::default();
        context.set_interrupt_flag(Arc::new(AtomicBool::new(true)));
        assert!(compile_in(&mut context, EMPTY).is_err());
    }

    #[test]
    fn a_compile_waits_for_a_thread_and_one_that_is_not_wanted_is_not_made() {
        let _alone = alone();
        let release = hold_every_thread();
        let (sender, receiver) = mpsc::channel();
        let not_wanted = sender.clone();
        compile_off_thread(
            EMPTY.to_vec(),
            || false,
            move |result| {
                not_wanted.send(("not wanted", result.is_ok())).unwrap();
            },
        );
        compile_off_thread(
            EMPTY.to_vec(),
            || true,
            move |result| {
                sender.send(("wanted", result.is_ok())).unwrap();
            },
        );
        assert!(
            receiver.recv_timeout(Duration::from_millis(200)).is_err(),
            "compiled while every thread is held"
        );
        drop(release);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
            ("wanted", true)
        );
        // Both senders are gone: the other was dropped, not called.
        assert!(receiver.recv_timeout(Duration::from_secs(10)).is_err());
    }

    #[test]
    fn what_waits_has_a_limit_and_is_given_back() {
        let _alone = alone();
        let release = hold_every_thread();
        let (sender, receiver) = mpsc::channel();
        let large = vec![0; MODULE_BYTES];
        for _ in 0..=WAITING_BYTES / MODULE_BYTES {
            let sender = sender.clone();
            compile_off_thread(
                large.clone(),
                || true,
                move |result| {
                    sender.send(result.map(|_| ())).unwrap();
                },
            );
        }
        // What is over the limit is refused at once, while every thread is held.
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
            Err(Refusal::Limit(_))
        ));
        drop(release);
        drop(sender);
        while receiver.recv_timeout(Duration::from_secs(60)).is_ok() {}
        // Everything was given back: a module of the largest size is taken again.
        let (sender, receiver) = mpsc::channel();
        compile_off_thread(
            large,
            || true,
            move |result| {
                sender.send(result.map(|_| ())).unwrap();
            },
        );
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(60)).unwrap(),
            Err(Refusal::Invalid(_))
        ));
    }
}
