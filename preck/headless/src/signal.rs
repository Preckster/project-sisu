// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lets the long-running `webdriver` command stop cleanly on Ctrl-C (SIGINT) or `kill` (SIGTERM).
//!
//! The handler only sets a flag. The command polls the flag, then drops its [`crate::shell::Shell`],
//! which stops the engine and deletes the throw-away profile. On systems that are not Unix there is
//! no handler and [`requested`] stays `false`.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn on_signal(_signal: libc::c_int) {
    // Setting an atomic is the only thing a signal handler may safely do here.
    STOP.store(true, Ordering::SeqCst);
}

/// From now on SIGINT and SIGTERM set the flag that [`requested`] reads, instead of ending the
/// program at once.
pub fn install() {
    #[cfg(unix)]
    {
        let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: `on_signal` only stores to an atomic, which is async-signal-safe.
        unsafe {
            libc::signal(libc::SIGINT, handler);
            libc::signal(libc::SIGTERM, handler);
        }
    }
}

/// Take back the default handling of `SIGCHLD`. A program that is started by one that ignores it
/// ignores it too, and the kernel then collects servoshell before this program can learn how it
/// ended (issue #1269). Servoshell is also started with what is set here.
pub fn default_child_signal() {
    #[cfg(unix)]
    // SAFETY: the default handling runs no code of this program.
    unsafe {
        libc::signal(libc::SIGCHLD, libc::SIG_DFL);
    }
}

/// Whether the program was asked to stop since [`install`] was called.
pub fn requested() -> bool {
    STOP.load(Ordering::SeqCst)
}
