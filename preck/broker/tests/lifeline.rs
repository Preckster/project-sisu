// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lifeline of a content process (issue #771): a process that sends into it, one that closes
//! it and runs on, and one that sends half of a large message are all ended, and none of them
//! holds up what another process sends.
//!
//! This program is the first process of the test and, started again by the launcher, its content
//! processes. That is why it has a `main` of its own (`harness = false`).

use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use ipc_channel::ipc::{self, IpcReceiver, IpcSender};
use ipc_channel::router::ROUTER;
use ipc_channel::{IpcError, TryRecvError};
use preck_broker::{LifelineTimes, ProcessRecord, watch_lifeline};
use preck_process::{
    CONTENT_PROCESS_ARGUMENT, ChildKind, ChildProcess, Confinement, Launcher, enter_with,
};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericReceiver, GenericSender, channel};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;

const TIMES: LifelineTimes = LifelineTimes {
    tick: Duration::from_millis(200),
    silence: Duration::from_secs(3),
    grace: Duration::from_secs(3),
};

/// What anything is waited for at most.
const PATIENCE: Duration = Duration::from_secs(60);

/// What another process's message may take.
const AT_ONCE: Duration = Duration::from_secs(2);

#[derive(Deserialize, Serialize)]
enum How {
    /// Keeps the lifeline open for longer than two silences, then ends.
    Honest,
    Sends,
    ClosesAndRunsOn,
    SendsHalf,
}

#[derive(Deserialize, Serialize)]
enum Role {
    /// The lifeline carries bytes here, so that a large message can be begun in it; the first
    /// process does with it what it does with the engine's `()`.
    Lifeline {
        lifeline: GenericSender<Vec<u8>>,
        how: How,
        ready: IpcSender<()>,
    },
    /// A second process, whose messages the router that all processes share must go on reading.
    Page {
        asked: IpcReceiver<()>,
        answer: IpcSender<()>,
    },
}

fn main() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() == Some(CONTENT_PROCESS_ARGUMENT) {
        child(arguments.next().expect("a token"));
        return;
    }

    an_honest_process_is_left_to_end_by_itself();
    println!("test an_honest_process_is_left_to_end_by_itself ... ok");
    a_process_that_sends_into_its_lifeline_is_refused_and_ended();
    println!("test a_process_that_sends_into_its_lifeline_is_refused_and_ended ... ok");
    a_process_that_closes_its_lifeline_and_runs_on_is_ended();
    println!("test a_process_that_closes_its_lifeline_and_runs_on_is_ended ... ok");
    half_a_message_is_refused_and_holds_up_no_other_process();
    println!("test half_a_message_is_refused_and_holds_up_no_other_process ... ok");
}

// ---- The content processes --------------------------------------------------------------------

fn child(token: String) {
    let bootstrap = enter_with::<Role>(token, None).expect("the child enters");
    match bootstrap.started().expect("the launcher is still there") {
        Role::Lifeline {
            lifeline,
            how,
            ready,
        } => match how {
            How::Honest => {
                ready.send(()).expect("the test");
                thread::sleep(TIMES.silence * 3);
            },
            How::Sends => {
                lifeline.send(Vec::new()).expect("sent");
                ready.send(()).expect("the test");
                run_on();
            },
            How::ClosesAndRunsOn => {
                drop(lifeline);
                ready.send(()).expect("the test");
                run_on();
            },
            How::SendsHalf => {
                // Nobody reads yet, so the send stops part of the way; then the thread that
                // sends is stopped where it is, and the rest is never sent.
                let sender = thread::spawn(move || {
                    let _ = lifeline.send(vec![0; 32 * 1024 * 1024]);
                    run_on();
                });
                thread::sleep(Duration::from_secs(1));
                assert!(!sender.is_finished(), "the message was sent whole");
                stop_thread(&sender);
                ready.send(()).expect("the test");
                run_on();
            },
        },
        Role::Page { asked, answer } => {
            while asked.recv().is_ok() {
                answer.send(()).expect("the test");
            }
        },
    }
}

fn run_on() -> ! {
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

#[cfg(unix)]
fn stop_thread(thread: &thread::JoinHandle<()>) {
    use std::os::unix::thread::JoinHandleExt;

    extern "C" fn stay(_: libc::c_int) {
        loop {
            // SAFETY: `pause` may be called in a signal handler and takes nothing.
            unsafe { libc::pause() };
        }
    }
    // SAFETY: the handler only calls `pause`, and the thread is alive: it has not been joined.
    unsafe {
        libc::signal(libc::SIGUSR1, stay as *const () as libc::sighandler_t);
        assert_eq!(libc::pthread_kill(thread.as_pthread_t(), libc::SIGUSR1), 0);
    }
}

#[cfg(windows)]
fn stop_thread(thread: &thread::JoinHandle<()>) {
    use std::os::windows::io::AsRawHandle;

    // A large message is written with overlapped I/O, which Windows finishes while the thread
    // is only suspended. A thread that ends has its pending I/O cancelled, and nothing closes
    // what it held: the pipe stays open and the rest never comes.
    // SAFETY: the handle is the thread's own, and is open while the `JoinHandle` is. The thread
    // waits for its write and holds no lock; this process is ended by the test afterwards.
    let ended = unsafe {
        windows_sys::Win32::System::Threading::TerminateThread(thread.as_raw_handle() as _, 0)
    };
    assert_ne!(ended, 0, "the thread is ended");
}

// ---- The first process ------------------------------------------------------------------------

fn start(role: Role) -> ChildProcess {
    Launcher::new()
        .program(Some(std::env::current_exe().expect("this program")))
        .spawn(ChildKind::Content, Confinement::Open, role)
        .expect("the content process starts")
}

struct Watched {
    /// The process holds the sending end as long as it lives.
    alive: IpcReceiver<()>,
    record: std::sync::Arc<ProcessRecord>,
    ended: Receiver<()>,
    since: Instant,
}

/// Start a content process that does `how`, and watch it once it has done it.
fn watched(how: How) -> Watched {
    let (lifeline, receiver): (GenericSender<Vec<u8>>, GenericReceiver<Vec<u8>>) =
        channel().expect("a channel");
    let (ready, is_ready) = ipc::channel().expect("a channel");
    let process = start(Role::Lifeline {
        lifeline,
        how,
        ready,
    });
    is_ready
        .try_recv_timeout(PATIENCE)
        .expect("the content process is ready");
    let record = ProcessRecord::quiet("a test content process");
    let (ended_sender, ended) = unbounded();
    let since = Instant::now();
    watch_lifeline(process, receiver, Some(record.clone()), TIMES, move || {
        let _ = ended_sender.send(());
    });
    Watched {
        alive: is_ready,
        record,
        ended,
        since,
    }
}

/// The process itself is gone, not only reported as ended.
fn assert_gone(watched: &Watched) {
    assert!(
        matches!(
            watched.alive.try_recv_timeout(AT_ONCE),
            Err(TryRecvError::IpcError(IpcError::Disconnected))
        ),
        "the process is still running"
    );
}

fn an_honest_process_is_left_to_end_by_itself() {
    let watched = watched(How::Honest);
    watched
        .ended
        .recv_timeout(PATIENCE)
        .expect("the process ends");
    assert!(
        watched.since.elapsed() >= TIMES.silence * 2,
        "a process that was only silent was ended after {:?}",
        watched.since.elapsed()
    );
    assert_eq!(watched.record.refused(), 0);
}

fn a_process_that_sends_into_its_lifeline_is_refused_and_ended() {
    let watched = watched(How::Sends);
    watched
        .ended
        .recv_timeout(TIMES.grace)
        .expect("the process is ended at once");
    assert_gone(&watched);
    assert_eq!(watched.record.refused(), 1);
    assert_eq!(watched.record.refusals()[0].channel, "lifeline");
}

fn a_process_that_closes_its_lifeline_and_runs_on_is_ended() {
    let watched = watched(How::ClosesAndRunsOn);
    watched
        .ended
        .recv_timeout(PATIENCE)
        .expect("the process is ended");
    assert!(
        watched.since.elapsed() >= TIMES.grace,
        "the process had no time to end by itself"
    );
    assert_gone(&watched);
    assert_eq!(watched.record.refused(), 0);
}

fn half_a_message_is_refused_and_holds_up_no_other_process() {
    let (ask, asked) = ipc::channel().expect("a channel");
    let (answer, answers) = ipc::channel::<()>().expect("a channel");
    let mut page = start(Role::Page { asked, answer });
    // As the engine reads what most processes send: on the router's one thread.
    let (heard, pages) = unbounded();
    ROUTER.add_typed_route(
        answers,
        Box::new(move |message| {
            let _ = heard.send(message.is_ok());
        }),
    );

    let watched = watched(How::SendsHalf);
    // By now the reading of the lifeline has begun on the half message.
    thread::sleep(Duration::from_secs(1));
    ask.send(()).expect("the second process");
    assert_eq!(
        pages.recv_timeout(AT_ONCE),
        Ok(true),
        "the second process's message was not read"
    );
    watched
        .ended
        .recv_timeout(PATIENCE)
        .expect("the process is ended");
    assert_gone(&watched);
    assert_eq!(watched.record.refused(), 1);
    assert_eq!(
        watched.record.refusals()[0].reason,
        "a message was begun in it and not finished"
    );
    page.kill();
}
