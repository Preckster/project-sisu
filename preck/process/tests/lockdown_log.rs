// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the mode of the Linux lockdown that writes down what an allow list would refuse
//! (issue #935), with a real child: `preck-process-lockdown-child`, told by its payload to make
//! calls that are on the list and calls that are not. In a release build the mode is not there,
//! and the last test says so: `cargo test -p preck-process --release --test lockdown_log`.

#![cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

#[path = "../test-support/lockdown_probe.rs"]
mod lockdown_probe;

use std::fs::{self, File};
use std::io;
use std::process::{Command, Stdio};
use std::sync::Arc;

use ipc_channel::ipc;
use preck_process::{ChildKind, Confinement, Launcher, Lockdown};
#[cfg(debug_assertions)]
use preck_process::{LinuxLockdown, LogCalls};

#[cfg(debug_assertions)]
use crate::lockdown_probe::THREAD_VARIABLE;
use crate::lockdown_probe::{FORBID_VARIABLE, Tries};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-lockdown-child");

/// What the lines of the mode begin with, and its variables: none of it is in a release build.
const MARKERS: [&str; 2] = ["preck-lockdown-log", "PRECK_LOCKDOWN_LOG"];

/// The launcher's side: the child's log goes to a file, and the mode, if any, to another.
struct ToFiles {
    child: std::path::PathBuf,
    #[cfg(debug_assertions)]
    calls: Option<(LogCalls, std::path::PathBuf)>,
    /// The child starts a thread before it enters the lockdown.
    #[cfg(debug_assertions)]
    second_thread: bool,
}

impl Lockdown for ToFiles {
    fn prepare(&self, _kind: ChildKind, command: &mut Command) -> io::Result<()> {
        command.stderr(Stdio::from(File::create(&self.child)?));
        command.env(FORBID_VARIABLE, "0");
        #[cfg(debug_assertions)]
        if self.second_thread {
            command.env(THREAD_VARIABLE, "1");
        }
        #[cfg(debug_assertions)]
        if let Some((calls, path)) = &self.calls {
            LinuxLockdown::new()
                .log_calls(*calls)
                .log_calls_to(File::create(path)?)
                .prepare(_kind, command)?;
        }
        // What the launcher of a developer build would tell the child. A release build does not
        // read it; one that did would fail to start on a descriptor that is not there.
        #[cfg(not(debug_assertions))]
        command.env("PRECK_LOCKDOWN_LOG_CHANNEL", "999:all");
        Ok(())
    }
}

/// Start the child, have it make the probe's calls and wait for it to end. With `written_down`
/// the calls that are not on the list go on; without it the list is enforced (issue #937).
fn run(lockdown: ToFiles, written_down: bool) {
    let (reply, replies) = ipc::channel().unwrap();
    let mut child = Launcher::new()
        .program(Some(CHILD.into()))
        .lockdown(Some(Arc::new(lockdown)))
        .spawn(
            ChildKind::Content,
            Confinement::LockedDown,
            Tries {
                reply,
                path: "/etc/passwd".to_owned(),
                program: "/bin/true".to_owned(),
                look: None,
                unlisted: true,
                signals_blocked: written_down,
                allow_list: false,
                reach: None,
            },
        )
        .expect("the child starts");
    let report = replies.recv().expect("the child reports");
    let refused = "returned -1 (Operation not permitted (os error 1))";
    let expected = if written_down {
        vec![
            "getpgid: ran".to_owned(),
            "prctl get dumpable: ran".to_owned(),
            "getpgid with signals blocked: ran".to_owned(),
            "open: error PermissionDenied (os error 1)".to_owned(),
            "a thread: ok".to_owned(),
            "a process: true".to_owned(),
        ]
    } else {
        vec![
            format!("getpgid: {refused}"),
            format!("prctl get dumpable: {refused}"),
            "open: error PermissionDenied (os error 1)".to_owned(),
            "a thread: ok".to_owned(),
            "a process: false".to_owned(),
        ]
    };
    assert_eq!(report, expected);
    assert!(child.wait().expect("it ends").success());
}

/// Run with `calls` and give back what the launcher wrote, without the process number.
#[cfg(debug_assertions)]
fn logged(calls: LogCalls) -> (String, String) {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    let log = directory.path().join("calls");
    run(
        ToFiles {
            child: child.clone(),
            calls: Some((calls, log.clone())),
            second_thread: false,
        },
        true,
    );
    // The thread that writes ends when the child has; it has written each line before it let the
    // call go on, so what the child did is there.
    (
        fs::read_to_string(log).unwrap(),
        fs::read_to_string(child).unwrap(),
    )
}

/// The lines about calls, without what names the process.
#[cfg(debug_assertions)]
fn calls_in(log: &str) -> Vec<&str> {
    log.lines()
        .filter_map(|line| line.strip_prefix("preck-lockdown-log: content process "))
        .filter_map(|line| Some(line.split_once(": ")?.1))
        .collect()
}

#[cfg(debug_assertions)]
#[test]
fn a_call_that_is_not_listed_is_written_once_and_goes_on() {
    // That each call succeeds is in `run`: it went on.
    let (log, child) = logged(LogCalls::Unlisted);
    let calls = calls_in(&log);
    assert_eq!(
        calls[0], "calls that are not on the list are written",
        "{log}"
    );
    let count = |line: &str| calls.iter().filter(|call| **call == line).count();
    // Once, though the child made it twice, once with every signal blocked.
    assert_eq!(count("getpgid() is not on the list"), 1, "{log}");
    // The argument that matters: `PR_GET_DUMPABLE` is 3.
    assert_eq!(count("prctl(option=0x3) is not on the list"), 1, "{log}");
    // A `clone` for a process is written, the one for the thread before it is not.
    let clones = calls
        .iter()
        .filter(|call| call.starts_with("clone("))
        .count();
    assert_eq!(clones, 1, "{log}");
    // Calls on the list are not written.
    for listed in ["write(", "getpid(", "futex(", "prctl(option=0xf)"] {
        assert!(
            !calls.iter().any(|call| call.starts_with(listed)),
            "{listed}: {log}"
        );
    }
    // The open to read is on the list; its file is not, so its path is written.
    assert_eq!(
        count("opened a file that is not listed: \"/etc/passwd\""),
        1,
        "{log}"
    );
    // What the lockdown refuses is refused as before, and in the child's log.
    assert!(
        child.contains("openat(\"/etc/passwd\") was refused (EPERM)"),
        "{child}"
    );
}

#[cfg(debug_assertions)]
#[test]
fn the_second_setting_writes_every_call() {
    let (log, _) = logged(LogCalls::All);
    let calls = calls_in(&log);
    assert_eq!(calls[0], "every call is written", "{log}");
    for called in [
        "getpgid() was called",
        "getpid() was called",
        "prctl(option=0xf) was called",
    ] {
        assert!(calls.contains(&called), "{called}: {log}");
    }
    for call in ["write()", "exit_group()"] {
        assert!(
            calls.iter().any(|line| line.starts_with(call)),
            "{call}: {log}"
        );
    }
    // The child made a thread. The lockdown answers `clone3` with an error code before this
    // mode sees it, and the C library then calls `clone`.
    assert!(
        !calls.iter().any(|line| line.starts_with("clone3(")),
        "{log}"
    );
}

/// Issue #938: the mode `files` writes the files that the rule over paths keeps from the child,
/// which nothing in the child sees, and the list of calls stays enforced.
#[cfg(debug_assertions)]
#[test]
fn the_mode_of_files_writes_their_paths_and_enforces_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    let log = directory.path().join("calls");
    // `false`: what is not on the list is refused, as without the mode.
    run(
        ToFiles {
            child,
            calls: Some((LogCalls::Files, log.clone())),
            second_thread: false,
        },
        false,
    );
    let log = fs::read_to_string(log).unwrap();
    assert_eq!(
        calls_in(&log),
        [
            "opens of files that are not listed are written",
            "opened a file that is not listed: \"/etc/passwd\""
        ],
        "{log}"
    );
}

/// The filter of the mode is put on one thread. A process that has a second one does not start.
#[cfg(debug_assertions)]
#[test]
fn a_child_with_a_second_thread_is_not_started() {
    let directory = tempfile::tempdir().unwrap();
    let (reply, _replies) = ipc::channel().unwrap();
    let lockdown = ToFiles {
        child: directory.path().join("child"),
        calls: Some((LogCalls::All, directory.path().join("calls"))),
        second_thread: true,
    };
    let started = Launcher::new()
        .program(Some(CHILD.into()))
        .lockdown(Some(Arc::new(lockdown)))
        .spawn(
            ChildKind::Content,
            Confinement::LockedDown,
            Tries {
                reply,
                path: "/etc/passwd".to_owned(),
                program: "/bin/true".to_owned(),
                look: None,
                unlisted: true,
                signals_blocked: false,
                allow_list: false,
                reach: None,
            },
        );
    let Err(error) = started else {
        panic!("the child started");
    };
    assert!(error.to_string().contains("has 2 threads"), "{error}");
}

/// Without the setting the child is as before: no line about calls.
#[cfg(debug_assertions)]
#[test]
fn without_the_setting_nothing_is_written() {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    run(
        ToFiles {
            child: child.clone(),
            calls: None,
            second_thread: false,
        },
        false,
    );
    let log = fs::read_to_string(child).unwrap();
    assert!(!log.contains(MARKERS[0]), "{log}");
}

/// Issue #935: a release build does not contain the mode. The child is a program that has the
/// whole lockdown in it, the launcher's side and the child's; neither what the mode writes nor
/// the names of its variables are in it. A developer build has them, which shows that the search
/// finds what is there.
#[test]
fn only_a_developer_build_contains_the_mode() {
    let program = fs::read(CHILD).unwrap();
    for marker in MARKERS {
        let there = program
            .windows(marker.len())
            .any(|part| part == marker.as_bytes());
        assert_eq!(there, cfg!(debug_assertions), "{marker}");
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn a_release_build_ignores_what_would_switch_it_on() {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    run(
        ToFiles {
            child: child.clone(),
        },
        false,
    );
    let log = fs::read_to_string(child).unwrap();
    assert!(!log.contains(MARKERS[0]), "{log}");
}
