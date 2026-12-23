// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The time limit of a check of the window (issue #646) and of a run that saves a picture and ends
//! (issue #701).
//!
//! The script of a check has a limit of its own, but it is looked at by the window's event loop,
//! so it says nothing when that loop is what hangs. The limit here has a thread of its own: it
//! ends the program whatever the other threads do, and names the step that the check was in.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// How long a check may take, from the start of the program to its end. It is longer than the
/// script's own limit, whose message says more, and which therefore comes first when it can.
pub const CHECK_LIMIT: Duration = Duration::from_secs(180);

/// The step that the check is in. `None` while no limit runs: then steps are not printed.
static STEP: Mutex<Option<String>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<String>> {
    STEP.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the limit, with the program in the step `first`. When `limit` has passed, the program
/// says which step it was in and ends with an error.
pub fn start(limit: Duration, first: &str) {
    *current() = Some(String::new());
    step(first);
    thread::spawn(move || {
        thread::sleep(limit);
        let step = current().clone().unwrap_or_default();
        eprintln!(
            "preck-shell: the check failed: it did not end within {} s; it was in the step: {step}",
            limit.as_secs()
        );
        // Not `exit`: that runs what the libraries do at the end of a program, and in a program
        // that hangs it may wait for the thread that hangs.
        std::process::abort();
    });
}

/// Says that the check is now in the step `name`, and prints it if that is news.
pub fn step(name: &str) {
    match current().as_mut() {
        Some(step) if step != name => name.clone_into(step),
        _ => return,
    }
    println!("preck-shell: step: {name}");
}
