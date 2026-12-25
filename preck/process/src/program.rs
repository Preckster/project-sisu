// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Starting a program that is **not** a child of this crate's: the file manager that opens a
//! download, for one (issue #1066).
//!
//! On Windows a handle that may be inherited is inherited by every process that is made while it
//! may be, unless that process is made with a list or with no inheritance at all. The launcher
//! makes the first channels of a content process inheritable while it starts it, and a program
//! that Rust's `Command` starts at that moment gets them too. So the first process starts other
//! programs here, with no inheritance.

use std::ffi::OsStr;
use std::io;
use std::path::Path;

/// Start `program` with `arguments`, on Windows with **no handle** of this process: not the
/// channels of a content process that is starting at the same moment, and nothing else. It gets
/// this process's environment and working directory, and is not waited for.
///
/// On Windows `program` is taken as the path that it is, with no search.
#[cfg(windows)]
pub fn start_program(program: &Path, arguments: &[&OsStr]) -> io::Result<StartedProgram> {
    crate::windows_create::start_inheriting_nothing(program.as_os_str(), arguments)
        .map(|process| StartedProgram { process })
}

/// [`start_program`] for a program that cuts its command line into arguments by rules of its
/// own, as Windows' file manager does: `arguments` is the rest of the line after the program's
/// name, and is passed as it is written.
#[cfg(windows)]
pub fn start_program_with_line(program: &Path, arguments: &OsStr) -> io::Result<StartedProgram> {
    crate::windows_create::start_inheriting_nothing_as_written(program.as_os_str(), arguments)
        .map(|process| StartedProgram { process })
}

/// Start `program` with `arguments` and do not wait for it. Here a program inherits no
/// descriptor that is marked to be closed when a program is run, as Rust and `ipc-channel` mark
/// theirs.
#[cfg(not(windows))]
pub fn start_program(program: &Path, arguments: &[&OsStr]) -> io::Result<StartedProgram> {
    crate::child_signal::take_back();
    std::process::Command::new(program)
        .args(arguments)
        .spawn()
        .map(|process| StartedProgram { process })
}

/// A program that [`start_program`] started. Dropping it neither ends nor collects it.
#[derive(Debug)]
pub struct StartedProgram {
    #[cfg(windows)]
    process: std::os::windows::io::OwnedHandle,
    #[cfg(not(windows))]
    process: std::process::Child,
}

#[cfg(windows)]
impl std::os::windows::io::AsRawHandle for StartedProgram {
    /// The handle of the process.
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self.process.as_raw_handle()
    }
}

#[cfg(not(windows))]
impl StartedProgram {
    /// The number of the process.
    pub fn id(&self) -> u32 {
        self.process.id()
    }
}
