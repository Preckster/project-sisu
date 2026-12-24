// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The window starts other programs with `preck_process::start_program` and not with Rust's
//! `Command` (issue #1066): on Windows a program that `Command` starts while a content process
//! is starting can inherit that process's first channels. What `start_program` gives a program
//! is tested in `preck/process/tests/windows_inherit.rs`; this is that the window uses it, and
//! is read from the source, since the file manager cannot be asked what it holds.

#[test]
fn the_download_manager_starts_no_program_with_rusts_command() {
    let source = include_str!("../src/download_manager.rs");
    // Not on Windows, and on Windows.
    assert!(source.contains("preck_process::start_program("));
    assert!(source.contains("preck_process::start_program_with_line("));
    assert!(!source.contains("Command::new"));
}
