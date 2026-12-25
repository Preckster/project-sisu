// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A content process on Windows ends with the first process from the moment it is made (issue
//! #1584): also when the first process ends before it has let the child run.
#![cfg(windows)]

#[path = "../test-support/probe.rs"]
mod probe;

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::{env, fs, process};

use ipc_channel::ipc;
use preck_process::{
    ChildKind, ChildProcess, Confinement, Inherited, Launcher, Lockdown, lockdown_for_this_system,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};

use crate::probe::Probe;

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-test-child");

/// Set for the run of this test that plays the first process: the file for the child's number.
const NUMBER_FILE: &str = "PRECK_TEST_END_BEFORE_THE_CHILD_RUNS";

const NAME: &str = "a_child_that_was_never_let_run_ends_with_the_first_process";

/// The lockdown of `--sandbox`, which leaves its child suspended until `adopt`. This ends the
/// whole first process as soon as the child is made.
struct EndsOnceTheChildIsMade {
    lockdown: Arc<dyn Lockdown>,
    number_file: PathBuf,
}

impl Lockdown for EndsOnceTheChildIsMade {
    fn prepare(&self, kind: ChildKind, command: &mut Command) -> std::io::Result<()> {
        self.lockdown.prepare(kind, command)
    }

    fn start(
        &self,
        kind: ChildKind,
        command: &mut Command,
        inherited: &Inherited,
    ) -> std::io::Result<ChildProcess> {
        let child = self.lockdown.start(kind, command, inherited)?;
        fs::write(&self.number_file, child.pid().to_string())?;
        process::exit(0);
    }
}

fn be_the_first_process(number_file: PathBuf) {
    let (reply, _replies) = ipc::channel::<String>().expect("a channel");
    let lockdown = EndsOnceTheChildIsMade {
        lockdown: lockdown_for_this_system().expect("Windows has a lockdown"),
        number_file,
    };
    let started = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .lockdown(Some(Arc::new(lockdown)))
        .spawn(
            ChildKind::Content,
            Confinement::LockedDown,
            Probe {
                log: PathBuf::new(),
                reply,
                end_before_started: false,
                descriptors: None,
                say: None,
            },
        );
    panic!("the first process did not end: {:?}", started.err());
}

#[test]
fn a_child_that_was_never_let_run_ends_with_the_first_process() {
    if let Some(number_file) = env::var_os(NUMBER_FILE) {
        be_the_first_process(number_file.into());
    }

    let folder = tempfile::tempdir().expect("a folder");
    let number_file = folder.path().join("child");
    let status = Command::new(env::current_exe().expect("this program"))
        .args(["--exact", NAME, "--nocapture"])
        .env(NUMBER_FILE, &number_file)
        .status()
        .expect("the first process runs");
    assert!(status.success(), "the first process failed: {status}");
    let pid: u32 = fs::read_to_string(&number_file)
        .expect("the child was made")
        .parse()
        .expect("its number");

    // SAFETY: plain calls; the handle is checked, used and closed here.
    #[allow(unsafe_code)]
    unsafe {
        let child = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
        if child.is_null() {
            // There is no process with that number: it has ended. Any other refusal would
            // hide one that is still there.
            let error = GetLastError();
            assert_eq!(
                error, ERROR_INVALID_PARAMETER,
                "the child cannot be asked about"
            );
            return;
        }
        let ended = WaitForSingleObject(child, 10_000) == WAIT_OBJECT_0;
        if !ended {
            TerminateProcess(child, 1);
        }
        CloseHandle(child);
        assert!(
            ended,
            "the child {pid} stayed behind after the first process"
        );
    }
}
