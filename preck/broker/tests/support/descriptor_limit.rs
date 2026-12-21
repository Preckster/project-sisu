// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The limit on open descriptors that the engine runs under, for the tests that make many
//! channels at once (F31, issue #511).
//!
//! The first process raises its soft limit to 8,192 when it starts, in one process (`script::init`,
//! `raise_file_handle_limit`) and in several (`preck_process::raise_own_limit`, in `Servo::new`); a
//! test program has the 1,024 that the system gives. A
//! sender that a content process wrote costs the first process three descriptors for as long as
//! the first process answers into it (`preck_broker::answers`), and the tests run in parallel, so
//! the tests that fill what a process may have raise the limit as the engine does.

#![allow(dead_code)]

/// Raise the soft limit on open descriptors to 8,192, or to the hard limit if that is lower.
#[cfg(unix)]
pub fn raise() {
    const MOST: libc::rlim_t = 8192;
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes a `rlimit` into the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0 || limit.rlim_cur >= MOST {
        return;
    }
    limit.rlim_cur = match limit.rlim_max {
        libc::RLIM_INFINITY => MOST,
        hard => hard.min(MOST),
    };
    // SAFETY: as above; the pointer is valid for the call.
    #[allow(unsafe_code)]
    let _ = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) };
}

#[cfg(not(unix))]
pub fn raise() {}
