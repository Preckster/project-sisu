// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of `Launcher` against a real child: the program `preck-process-test-child`, started the
//! way the engine starts servoshell.

#[path = "../test-support/probe.rs"]
mod probe;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ipc_channel::ipc;
use preck_process::{ChildKind, Confinement, Launcher, StartError};

use crate::probe::{Probe, RecordingLockdown, log, read_log};

/// The program that is a child in these tests: not the test program itself, so that a test also
/// shows that the program named for a child is the one that runs.
const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-test-child");

const LOCKDOWN_ENTERED_BEFORE_THE_PAYLOAD: [&str; 4] = [
    "launcher: prepare",
    "launcher: adopt",
    "child: enter",
    "launcher: payload sent",
];

fn launcher_with_lockdown(log: &Path, fail_in_child: bool) -> Launcher {
    Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .lockdown(Some(Arc::new(RecordingLockdown {
            log: log.to_owned(),
            fail_in_child,
        })))
}

fn failure(result: Result<preck_process::ChildProcess, StartError>) -> StartError {
    match result {
        Ok(mut process) => {
            process.kill();
            panic!("the start should have failed");
        },
        Err(error) => error,
    }
}

/// The order that issue #90 asks for. The log is written by both processes, a line at a time, so
/// its order is the order in which things happened: the child's lockdown is entered, and only
/// then does the launcher send the payload (and with it the child's channels), and only then does
/// the child receive it.
#[test]
fn the_lockdown_runs_before_the_child_receives_its_channels() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path.clone(),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let mut process = launcher_with_lockdown(&log_path, false)
        .spawn(ChildKind::Content, Confinement::LockedDown, probe)
        .expect("a child with a lockdown starts");

    let mut expected = LOCKDOWN_ENTERED_BEFORE_THE_PAYLOAD.to_vec();
    expected.push("child: payload received");
    assert_eq!(read_log(&log_path), expected);

    // The child has its channels, and they work: it answers on one of them.
    let answer = replies.recv().expect("the child answers on its channel");
    assert!(answer.contains("kind=Content"), "{answer}");
    process.wait();
}

/// Gap G14: the program that is a child is the one that the embedder names.
#[test]
fn the_child_is_the_program_that_the_embedder_names() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path,
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let mut process = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .spawn(ChildKind::Worker, Confinement::Open, probe)
        .expect("a child starts");

    let answer = replies.recv().expect("the child answers");
    assert!(answer.contains("kind=Worker"), "{answer}");
    assert!(
        answer.contains("program=preck-process-test-child"),
        "{answer}"
    );
    process.wait();
}

/// A child that is not to be locked down is not touched by the lockdown, and still gets its
/// payload.
#[test]
fn a_child_that_is_not_locked_down_skips_the_hooks() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path.clone(),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let mut process = launcher_with_lockdown(&log_path, false)
        .spawn(ChildKind::Content, Confinement::Open, probe)
        .expect("a child starts");

    replies.recv().expect("the child answers");
    process.wait();
    assert_eq!(
        read_log(&log_path),
        ["launcher: payload sent", "child: payload received"]
    );
}

/// A lockdown that fails in the child stops the start before the payload is even serialised: the
/// child never had its channels, and the error says why.
#[test]
fn a_lockdown_that_fails_in_the_child_stops_the_payload() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, _replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path.clone(),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let started = Instant::now();
    let error = failure(launcher_with_lockdown(&log_path, true).spawn(
        ChildKind::Content,
        Confinement::LockedDown,
        probe,
    ));

    assert!(started.elapsed() < Duration::from_secs(15));
    let message = error.message();
    assert!(
        message.starts_with("Could not start a content process"),
        "{message}"
    );
    assert!(message.contains("could not lock itself down"), "{message}");
    assert!(
        message.contains("the test lockdown was told to fail"),
        "{message}"
    );
    assert_eq!(
        read_log(&log_path),
        ["launcher: prepare", "launcher: adopt", "child: enter"],
        "the payload was never sent"
    );
}

/// `--sandbox` on a build that has no lockdown for this system is an error that says so, and
/// nothing is started. Linux has one now (issue #92), and Windows a test token (issue #91), so the
/// test takes the lockdown away, as the builds for the other systems have none.
#[test]
fn a_lockdown_that_is_asked_for_and_not_there_is_an_error_and_starts_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, _replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path.clone(),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let error = failure(
        Launcher::new()
            .program(Some(PathBuf::from(CHILD)))
            .lockdown(None)
            .spawn(ChildKind::Content, Confinement::LockedDown, probe),
    );

    let message = error.message();
    assert!(
        message.starts_with("Could not start a content process"),
        "{message}"
    );
    assert!(message.contains("--sandbox"), "{message}");
    assert!(message.contains("has none for this system"), "{message}");
    assert!(message.contains("nothing was started"), "{message}");
    assert!(
        read_log(&log_path).is_empty(),
        "no hook ran and no child started"
    );
}

/// A program that cannot be run is an error that names the content process and the program.
#[test]
fn a_program_that_does_not_exist_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let (reply, _replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: directory.path().join("log"),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let error = failure(
        Launcher::new()
            .program(Some(PathBuf::from("/this/program/does/not/exist")))
            .spawn(ChildKind::Content, Confinement::Open, probe),
    );

    let message = error.message();
    assert!(
        message.contains("Could not start a content process"),
        "{message}"
    );
    assert!(
        message.contains("/this/program/does/not/exist"),
        "{message}"
    );
}

/// A child that ends without connecting ends the wait at once, with an error that says so, and
/// does not leave the constellation waiting for ever. The test program stands in for it: it does
/// not know `--content-process`, and ends at once.
#[test]
fn a_child_that_ends_without_connecting_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let (reply, _replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: directory.path().join("log"),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };

    let started = Instant::now();
    let error = failure(Launcher::new().spawn(ChildKind::Content, Confinement::Open, probe));

    assert!(started.elapsed() < Duration::from_secs(15));
    let message = error.message();
    assert!(
        message.contains("Could not start a content process"),
        "{message}"
    );
    assert!(
        message.contains("ended before it could connect"),
        "{message}"
    );
}

/// A child that has its payload and ends before it says that it has started is an error at once.
#[test]
fn a_child_that_ends_before_it_has_started_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    let (reply, _replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: log_path,
        reply,
        end_before_started: true,
        descriptors: None,
        say: None,
    };

    let started = Instant::now();
    let error = failure(Launcher::new().program(Some(PathBuf::from(CHILD))).spawn(
        ChildKind::Content,
        Confinement::Open,
        probe,
    ));

    assert!(started.elapsed() < Duration::from_secs(15));
    let message = error.message();
    assert!(message.contains("ended before it could start"), "{message}");
}

/// The log helper itself keeps what it is given in order.
#[test]
fn the_log_keeps_its_order() {
    let directory = tempfile::tempdir().unwrap();
    let log_path = directory.path().join("log");
    log(&log_path, "one");
    log(&log_path, "two");
    assert_eq!(read_log(&log_path), ["one", "two"]);
}
