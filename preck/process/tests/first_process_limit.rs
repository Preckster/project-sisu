// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first process's limit on open descriptors (F37, issue #511, review round 1).
//!
//! The bounds of the first process (the senders it answers into for a content process, the limit
//! that it gives a child) are for the limit that it raises itself to when it starts in several
//! processes, 8,192. Content processes raise their own in `script::init`; the first process did
//! not, so it ran with the 1,024 that it inherited, and a page of 400 fetches took 768 of them.
//! The test starts from 1,024, as a desktop gives, calls what the engine calls
//! (`preck_process::raise_own_limit`, from `Servo::new` in several processes), and checks the
//! limit that the bounds assume. In a file of its own: it changes the limit of the whole program.

#![cfg(target_os = "linux")]

use preck_process::{
    FIRST_PROCESS_DESCRIPTORS, MOST_CHILD_DESCRIPTORS, child_limit, raise_own_limit, soft_limit,
};

fn limits() -> (libc::rlim_t, libc::rlim_t) {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes a `rlimit` into the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    assert_eq!(result, 0, "getrlimit");
    (limit.rlim_cur, limit.rlim_max)
}

#[test]
fn the_first_process_raises_its_limit_to_what_its_bounds_assume() {
    let (soft, hard) = limits();
    let start = 1024.min(soft);
    let lowered = libc::rlimit {
        rlim_cur: start,
        rlim_max: hard,
    };
    // SAFETY: `setrlimit` reads a `rlimit` from the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let result = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lowered) };
    assert_eq!(result, 0, "lower the limit to what a desktop gives");
    assert_eq!(soft_limit(), Some(start));

    let now = raise_own_limit().expect("a limit after the raise");
    let most = if hard == libc::RLIM_INFINITY {
        FIRST_PROCESS_DESCRIPTORS
    } else {
        hard.min(FIRST_PROCESS_DESCRIPTORS)
    };
    assert_eq!(
        now,
        most.max(start),
        "the first process has {now} descriptors after the raise (hard limit {hard})"
    );
    // And it is the real limit of the process, not only what the function says.
    assert_eq!(limits().0, now);
    // What the children get follows from it, below it by more than the descriptors of a message.
    if now >= FIRST_PROCESS_DESCRIPTORS {
        assert_eq!(child_limit(now), Some(MOST_CHILD_DESCRIPTORS));
    }
    // Raising again changes nothing.
    assert_eq!(raise_own_limit(), Some(now));
}
