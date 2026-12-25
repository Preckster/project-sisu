// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `preck-headless` started with `SIGCHLD` ignored still collects the program that it starts
//! (issue #1269). `false` stands in for servoshell: it ends at once, and nothing here starts an
//! engine.

#![cfg(target_os = "linux")]
#![allow(unsafe_code)]

use std::os::unix::process::CommandExt;
use std::process::Command;

#[test]
fn started_with_sigchld_ignored_it_learns_how_servoshell_ended() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_preck-headless"));
    command.args(["load", "about:blank", "--servoshell", "/bin/false"]);
    // SAFETY: `signal` is async-signal-safe, and the closure allocates nothing.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGCHLD, libc::SIG_IGN);
            Ok(())
        });
    }
    let output = command
        .output()
        .expect("preck-headless could not be started");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("ended before its WebDriver server was ready (exit status: 1)"),
        "{said}"
    );
}
