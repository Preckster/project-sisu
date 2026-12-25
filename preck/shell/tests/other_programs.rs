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

/// The file window of the bookmarks starts a program with Rust's `Command` where there is no
/// portal, also when no launcher ran (issue #1269). So `main` takes the handling of `SIGCHLD`
/// back itself, before it reads what was asked for. What the call does is tested in
/// `preck/process/tests/child_signal.rs`.
#[test]
fn the_window_takes_back_the_handling_of_sigchld_at_its_start() {
    let source = include_str!("../src/main.rs");
    let at = |what: &str| source.find(what).unwrap_or_else(|| panic!("no {what}"));
    let call = at("preck_process::take_back_child_signal();");
    assert!(at("content_process::run_if_asked()") < call);
    assert!(call < at("cli::parse("));
}
