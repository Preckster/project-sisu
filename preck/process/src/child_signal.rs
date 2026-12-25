// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The handling of `SIGCHLD` in the process that starts others (issue #1269).
//!
//! A program that is started by one that ignores `SIGCHLD` ignores it too. The kernel then
//! collects its children as they end, and can give their numbers to other processes while this
//! process still uses them. So the default handling is taken back before a child is started.

/// Take back the default handling of `SIGCHLD`, if the present one would have the kernel collect
/// the children: the signal ignored, or `SA_NOCLDWAIT`. A handler that the program has set
/// itself is left in place. On other systems than Linux it does nothing.
///
/// The launcher and `start_program` call it. A program that may start a child in another way, as
/// a library does, calls it at its start.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub fn take_back() {
    // SAFETY: a `sigaction` of zeros is a valid value: the default handling, with no flags and
    // an empty mask.
    let default: libc::sigaction = unsafe { std::mem::zeroed() };
    let mut present = default;
    // SAFETY: with no new action, `sigaction` only writes the present one into `present`.
    let read = unsafe { libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut present) };
    if read == 0 &&
        (present.sa_sigaction == libc::SIG_IGN || present.sa_flags & libc::SA_NOCLDWAIT != 0)
    {
        // SAFETY: `default` is fully initialised, and no place is given for the old action.
        // The call cannot fail for this signal and these arguments.
        unsafe { libc::sigaction(libc::SIGCHLD, &default, std::ptr::null_mut()) };
    }
}

#[cfg(not(target_os = "linux"))]
pub fn take_back() {}
