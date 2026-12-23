// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How many descriptors (Linux) or handles (Windows) this program has open, for the tests that
//! flood a gate and look at the peak (issues #400 and #510).
//!
//! **What a message that nobody has read costs is different on the two systems.** On Linux its
//! descriptors are the kernel's, and the reading process has none of them. On Windows a handle in
//! a message is in the first process from the moment it is sent (the table of
//! `ipc_channel::platform::broker`), so a flood holds as many handles as there are messages in the
//! pipe and in the reader's buffer: each is bounded in bytes. [`UNREAD`] is the most that this can
//! be, and [`FLOOD`] is far more than that, so that a queue with no end still shows.

#![allow(dead_code)]

/// The size of a pipe of the `ipc-channel` fork, and of one read from it (`PIPE_BUFFER_SIZE`).
#[cfg(windows)]
const PIPE_BYTES: usize = 68 * 1024;

/// The least that a message with one handle takes in the pipe: its header (8), one byte of data,
/// and the list of tickets (one of 16 bytes, and three bytes that say how many of each kind).
#[cfg(windows)]
const LEAST_MESSAGE_BYTES: usize = 28;

/// The handles of messages that were sent and that the gate has not taken yet: what the pipe
/// holds, and what the gate's last read brought.
#[cfg(windows)]
pub const UNREAD: usize = 2 * PIPE_BYTES / LEAST_MESSAGE_BYTES;
#[cfg(not(windows))]
pub const UNREAD: usize = 0;

/// How many messages of a flood. The probes of the reviews of #400 used 3,000.
#[cfg(windows)]
pub const FLOOD: usize = 20_000;
#[cfg(not(windows))]
pub const FLOOD: usize = 3_000;

/// How many descriptors this program has open.
#[cfg(target_os = "linux")]
pub fn count() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors of this program")
        .count()
}

/// How many handles this program has open.
#[cfg(windows)]
pub fn count() -> usize {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

    let mut count = 0;
    // SAFETY: the first is a pseudo handle that is always valid, and the second a pointer to a
    // number that is there for the call.
    #[allow(unsafe_code)]
    let done = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    assert_ne!(done, 0, "the handles of this program");
    count as usize
}

/// Say what a flood held, in the log of the check.
pub fn report(what: &str, before: usize, peak: usize, bound: usize) {
    println!(
        "{what}: {before} descriptors or handles before, {peak} at the peak ({} more; at most \
         {bound} more are allowed)",
        peak.saturating_sub(before)
    );
}
