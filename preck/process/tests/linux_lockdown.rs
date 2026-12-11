// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the Linux test lockdown (issue #92, `docs/design/process-lockdown-linux.md`) against a
//! real child: `preck-process-lockdown-child` enters the lockdown, tries to open a file, make
//! sockets, start a program and map executable memory, and reports what each call returned. The
//! test reads that report, the child's standard error (where the lockdown says what it refused)
//! and how the child ended.

#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

#[path = "../test-support/lockdown_probe.rs"]
mod lockdown_probe;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use ipc_channel::ipc;
use preck_process::{ChildKind, Confinement, Launcher, Lockdown};

use crate::lockdown_probe::{FORBID_VARIABLE, Tries};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-lockdown-child");

/// The lockdown as the launcher has it in these tests: it adds nothing to what the build's own
/// lockdown does in the child (which is built there, from the variable below), but it says where
/// the child's standard error goes, so that the test can read what the lockdown logged.
struct ToFile {
    standard_error: PathBuf,
    forbid_new_machine_code: bool,
    stacks: bool,
}

impl Lockdown for ToFile {
    fn prepare(&self, _kind: ChildKind, command: &mut Command) -> io::Result<()> {
        command.stderr(Stdio::from(File::create(&self.standard_error)?));
        command.env(
            FORBID_VARIABLE,
            if self.forbid_new_machine_code {
                "1"
            } else {
                "0"
            },
        );
        if self.stacks {
            command.env("PRECK_LOCKDOWN_STACKS", "1");
        }
        Ok(())
    }
}

/// What a run of the child gave back.
struct Run {
    /// One line for each try, as the child reported it.
    report: Vec<String>,
    /// What the child wrote to its standard error.
    log: String,
    /// How the child ended.
    status: std::process::ExitStatus,
}

impl Run {
    fn line(&self, start: &str) -> &str {
        self.report
            .iter()
            .find(|line| line.starts_with(start))
            .unwrap_or_else(|| panic!("no line {start:?} in {:?}", self.report))
    }
}

fn run_child(directory: &Path, path: &str, forbid_new_machine_code: bool) -> Run {
    run_child_with_stacks(directory, path, forbid_new_machine_code, false)
}

fn run_child_with_stacks(
    directory: &Path,
    path: &str,
    forbid_new_machine_code: bool,
    stacks: bool,
) -> Run {
    let standard_error = directory.join("standard-error");
    let (reply, replies) = ipc::channel::<Vec<String>>().unwrap();
    let tries = Tries {
        reply,
        path: path.to_owned(),
        program: "/bin/true".to_owned(),
    };
    let mut process = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .lockdown(Some(Arc::new(ToFile {
            standard_error: standard_error.clone(),
            forbid_new_machine_code,
            stacks,
        })))
        .spawn(ChildKind::Content, Confinement::LockedDown, tries)
        .expect("a child with the Linux lockdown starts");

    let report = replies
        .recv()
        .expect("the child reports: it was not killed by the lockdown");
    let status = process.wait().expect("the child's end can be read");
    let log = std::fs::read_to_string(&standard_error).unwrap_or_default();
    // Shown by the test runner when a test fails.
    eprintln!("the child reported {report:#?}\nits log:\n{log}");
    Run {
        report,
        log,
        status,
    }
}

/// The acceptance criterion of issue #92: a content process that opens a file gets an error, the
/// log names the path, and nothing is killed.
#[test]
fn opening_a_file_is_an_error_the_log_names_the_path_and_nothing_is_killed() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/etc/passwd", false);

    // The same file opens in this process, so the refusal is the lockdown's.
    assert!(File::open("/etc/passwd").is_ok());
    assert_eq!(
        run.line("open:"),
        "open: error PermissionDenied (os error 1)"
    );
    assert_eq!(
        run.line("open in a thread:"),
        "open in a thread: error PermissionDenied (os error 1)"
    );

    assert!(
        run.log.contains("content process") &&
            run.log
                .contains("openat(\"/etc/passwd\") was refused (EPERM)"),
        "the log names the path:\n{}",
        run.log
    );
    // The child went on after the refusals, reported, and ended by itself.
    assert!(run.status.success(), "the child ended with {}", run.status);
}

#[test]
fn making_sockets_and_starting_programs_are_errors_and_the_log_names_them() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/etc/passwd", false);

    assert_eq!(
        run.line("socket AF_INET:"),
        "socket AF_INET: error PermissionDenied (os error 1)"
    );
    assert_eq!(
        run.line("socket AF_UNIX:"),
        "socket AF_UNIX: error PermissionDenied (os error 1)"
    );
    // A program is started in three ways, and each of them fails with an error (not a kill of the
    // program that was being started): Rust's `Command`, which uses `posix_spawn`; `fork` and
    // `exec`; and `posix_spawn` itself.
    for line in ["exec:", "exec by fork:", "posix_spawn:"] {
        let said = run.line(line);
        assert!(
            said.starts_with(&format!("{line} error PermissionDenied")),
            "{said}\nthe report: {:?}\nthe log:\n{}",
            run.report,
            run.log
        );
    }
    // A pair of connected sockets is not refused: the channels between processes are made so.
    assert_eq!(run.line("socketpair AF_UNIX:"), "socketpair AF_UNIX: ok");

    assert!(
        run.log
            .contains("socket(family AF_INET) was refused (EPERM)"),
        "the log names the family:\n{}",
        run.log
    );
    assert!(
        run.log
            .contains("socket(family AF_UNIX) was refused (EPERM)"),
        "{}",
        run.log
    );
    assert_eq!(
        run.log
            .matches("execve(\"/bin/true\") was refused (EPERM)")
            .count(),
        3,
        "the log names the program each time it is asked for:\n{}",
        run.log
    );
    // The handler cannot be taken away by a call that sets `SIGSYS`, which a library does before
    // it starts a program; it stays, and the next refusal is an error and not a kill.
    assert_eq!(run.line("reset SIGSYS:"), "reset SIGSYS: ok");
    assert_eq!(
        run.line("open after SIGSYS was reset:"),
        "open after SIGSYS was reset: error PermissionDenied (os error 1)"
    );
    assert!(run.status.success(), "the child ended with {}", run.status);
}

/// What a page controls (a path) cannot add a line or an escape sequence to the log.
#[test]
fn a_path_with_a_line_break_in_it_stays_on_one_line_of_the_log() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/no/such\nline \"two\"\u{1b}[31m", false);

    assert!(
        run.log
            .contains("openat(\"/no/such\\x0aline \\\"two\\\"\\x1b[31m\") was refused (EPERM)"),
        "{}",
        run.log
    );
    assert!(
        !run.log.lines().any(|line| line.starts_with("line ")),
        "{}",
        run.log
    );
}

/// The child says that it is locked down, and what it refuses, before the page's data arrives.
#[test]
fn the_child_says_that_it_is_locked_down() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/etc/passwd", false);
    assert!(
        run.log
            .contains("open, socket and exec are refused with EPERM and logged"),
        "{}",
        run.log
    );
}

/// With `PRECK_LOCKDOWN_STACKS` set, each refusal is followed by the stack of the call, which is
/// how a refusal is traced to the code that asked.
#[test]
fn with_stacks_asked_for_each_refusal_is_followed_by_the_calling_code() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child_with_stacks(directory.path(), "/etc/passwd", false, true);

    let mut lines = run.log.lines();
    let refusal = lines
        .find(|line| line.contains("openat(\"/etc/passwd\") was refused"))
        .expect("the refusal is in the log");
    let after: Vec<&str> = lines
        .take_while(|line| !line.starts_with("preck-lockdown:"))
        .collect();
    let frame_of_the_child = |line: &&str| {
        line.contains("preck-process-lockdown-child(") && line.contains("[0x")
    };
    assert!(
        after.iter().any(frame_of_the_child),
        "no frame of the child after {refusal:?}:\n{}",
        run.log
    );
    // Without it the log has no frames.
    let plain = run_child(directory.path(), "/etc/passwd", false);
    assert!(!plain.log.contains("[0x"), "{}", plain.log);
}

/// The ban on new machine code, where the engine allows it: memory that is writable and
/// executable at once, and memory made executable afterwards, are refused. Skipped, with a
/// message, on a kernel older than 6.3 that has no such ban.
#[test]
fn new_machine_code_is_banned_when_the_build_asks_for_it() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/etc/passwd", true);
    if run.log.contains("new machine code is NOT banned") {
        eprintln!(
            "skipped: this kernel has no PR_SET_MDWE (it needs Linux 6.3):\n{}",
            run.log
        );
        return;
    }
    assert!(
        run.log.contains("new machine code is banned"),
        "{}",
        run.log
    );
    // The kernel answers a refused `mmap` with `EACCES`, so the error is `PermissionDenied` with
    // either number.
    let mapped = run.line("map writable and executable:");
    assert!(
        mapped.starts_with("map writable and executable: error PermissionDenied"),
        "{mapped}"
    );
    let changed = run.line("make executable:");
    assert!(
        changed.starts_with("make executable: error PermissionDenied"),
        "{changed}"
    );
    assert!(run.status.success(), "the child ended with {}", run.status);
}

/// Where the engine makes machine code at run time, the ban is off, and the child can.
#[test]
fn new_machine_code_is_not_banned_when_the_engine_makes_it() {
    let directory = tempfile::tempdir().unwrap();
    let run = run_child(directory.path(), "/etc/passwd", false);
    assert!(
        run.log
            .contains("new machine code is not banned (this engine makes machine code)"),
        "{}",
        run.log
    );
    assert_eq!(
        run.line("map writable and executable:"),
        "map writable and executable: ok"
    );
    assert_eq!(run.line("make executable:"), "make executable: ok");
}
