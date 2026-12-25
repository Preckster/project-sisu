// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A first process that was started with `SIGCHLD` ignored still collects its children itself
//! (issue #1269). Each test runs this program again, started that way, and does its work there:
//! the handling of a signal belongs to the whole process.

#![cfg(target_os = "linux")]
#![allow(unsafe_code)]

#[path = "../test-support/probe.rs"]
mod probe;

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ipc_channel::ipc;
use preck_process::{ChildKind, Confinement, Launcher, start_program};

use crate::probe::Probe;

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-test-child");

/// Set in the second run of this program.
const STARTED_IGNORING: &str = "PRECK_PROCESS_TEST_SIGCHLD_IGNORED";

/// Run the test `name` of this program again with `SIGCHLD` ignored, as the second run.
/// `true` in that second run, which is to do the work of the test.
fn in_a_program_started_ignoring(name: &str) -> bool {
    if std::env::var_os(STARTED_IGNORING).is_some() {
        assert_eq!(handling().sa_sigaction, libc::SIG_IGN, "it was not ignored");
        return true;
    }
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command
        .args(["--exact", name, "--nocapture"])
        .env(STARTED_IGNORING, "1");
    // SAFETY: `signal` is async-signal-safe, and the closure allocates nothing.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGCHLD, libc::SIG_IGN);
            Ok(())
        });
    }
    let output = command.output().expect("this program runs again");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

fn handling() -> libc::sigaction {
    // SAFETY: with no new action, `sigaction` only writes the present one.
    unsafe {
        let mut present: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut present);
        present
    }
}

fn set_handling(handler: libc::sighandler_t, flags: libc::c_int) {
    // SAFETY: the action is fully initialised, and its handler, if it is one, does nothing.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = handler;
        action.sa_flags = flags;
        assert_eq!(
            libc::sigaction(libc::SIGCHLD, &action, std::ptr::null_mut()),
            0
        );
    }
}

/// Start a child, which answers and ends, and show that it is this process that collects it.
fn start_a_child_and_collect_it() {
    let (reply, replies) = ipc::channel::<String>().unwrap();
    let probe = Probe {
        log: Path::new("/dev/null").to_owned(),
        reply,
        end_before_started: false,
        descriptors: None,
        say: None,
    };
    let mut process = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .spawn(ChildKind::Content, Confinement::Open, probe)
        .expect("a child starts");
    replies.recv().expect("the child answers");

    let deadline = Instant::now() + Duration::from_secs(30);
    while !process.has_ended() {
        assert!(Instant::now() < deadline, "the child did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = process.exit_status();
    assert!(
        status.is_some_and(|status| status.success()),
        "the child was not there to be collected: {status:?}"
    );
}

#[test]
fn a_child_of_the_launcher_is_collected_by_us() {
    if !in_a_program_started_ignoring("a_child_of_the_launcher_is_collected_by_us") {
        return;
    }
    start_a_child_and_collect_it();
    assert_eq!(handling().sa_sigaction, libc::SIG_DFL);
}

/// `start_program` does not collect what it starts: an ended program stays until this process
/// does.
#[test]
fn a_program_that_was_started_is_not_collected_by_the_kernel() {
    if !in_a_program_started_ignoring("a_program_that_was_started_is_not_collected_by_the_kernel") {
        return;
    }
    let program = start_program(Path::new("/bin/true"), &[]).expect("it starts");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = std::fs::read_to_string(format!("/proc/{}/status", program.id()))
            .expect("the ended program is still there, not yet collected");
        if status.contains("\nState:\tZ") {
            break;
        }
        assert!(Instant::now() < deadline, "the program did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

extern "C" fn own_handler(_signal: libc::c_int) {}

/// An embedder may have set the handling itself. `SA_NOCLDWAIT` has the kernel collect the
/// children as ignoring does, and goes; a handler without it stays.
#[test]
fn only_a_handling_that_loses_children_is_replaced() {
    if !in_a_program_started_ignoring("only_a_handling_that_loses_children_is_replaced") {
        return;
    }
    let handler = own_handler as extern "C" fn(libc::c_int) as libc::sighandler_t;

    set_handling(handler, libc::SA_NOCLDWAIT);
    start_a_child_and_collect_it();
    assert_eq!(handling().sa_sigaction, libc::SIG_DFL);

    set_handling(handler, libc::SA_RESTART);
    start_a_child_and_collect_it();
    assert_eq!(handling().sa_sigaction, handler);
}
