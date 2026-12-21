// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How many descriptors a child may put in flight (F37 of `docs/design/process-broker.md`,
//! issue #511).
//!
//! **What Linux does.** A descriptor that is inside a message in a Unix socket, and that the
//! receiver has not taken yet, is *in flight*. The kernel counts them **for each user**, and a
//! process that sends a descriptor is refused (`ETOOMANYREFS`) when the count is **above the
//! sending process's own `RLIMIT_NOFILE`** (`net/unix/scm.c`, `too_many_unix_fds`; the limit that
//! counts is the sender's, not the receiver's). The first process and every content process run
//! as one user, so a content process that fills sockets that nobody drains (it makes its own
//! channels, and sends descriptors into them, and never reads) raises the count, and every
//! process whose limit is below it can no longer send a message that carries a sender: the first
//! process with its answers (a canvas, a context, a reply that carries a channel), other content
//! processes with their requests.
//!
//! **What this bounds.** The count that a content process can reach is its own limit, because
//! the process is refused once the count is above it. So a content process that has been given a
//! limit *below the first process's* can raise the count only to its own limit (and the 64
//! descriptors of the one message that crosses it), which is below the first process's limit:
//! **the first process's sends never fail because of it**. The launcher gives each child that
//! limit when it starts it (`before_spawn`, a `setrlimit` between `fork` and `exec`, hard limit
//! too, so that the child cannot raise it again).
//!
//! **What this does not bound.** The count is for the user and not for the process. A hostile
//! content process can still raise it to its own limit, and then another content process, whose
//! limit is the same, is refused when it sends a descriptor. That needs a user of its own for
//! each content process, which is a question for the lockdown (`docs/design/process-lockdown-linux.md`),
//! and is listed as F37 (b) in the design note.

use std::io;

/// What the first process raises its own soft limit on open descriptors to (the number that
/// Chromium uses, and that `raise_file_handle_limit` of the script crate gives a process that
/// runs pages itself), or to its hard limit if that is lower. **The first process does this when
/// it starts in several processes** ([`raise_own_limit`]): every number that the first process's
/// bounds assume (the limit of a child, the senders that it answers into for a process) is for
/// this limit, and the 1,024 that most Linux desktops give a process is too few for them.
pub const FIRST_PROCESS_DESCRIPTORS: u64 = 8192;

/// The most descriptors that a child may have open, and so put in flight: below what the first
/// process raises its own limit to ([`FIRST_PROCESS_DESCRIPTORS`]).
pub const MOST_CHILD_DESCRIPTORS: u64 = 4096;

/// How far below the first process's limit a child's is: more than the 64 descriptors that one
/// message may carry, so that a child that is refused at its limit has not taken the first
/// process's room.
const FIRST_PROCESS_ROOM: u64 = 512;

/// The least that a child is given. Below this the child could not run what it must, and the
/// first process is better off with a child that is not limited than one that does not start.
const LEAST_CHILD_DESCRIPTORS: u64 = 1024;

/// The name of the variable that sets the limit for a start by hand: a number of descriptors, or
/// `0` for no limit. It is for tests and for finding out whether a failure is the limit's; the
/// engine does not set it.
pub const CHILD_DESCRIPTORS_VARIABLE: &str = "PRECK_CHILD_DESCRIPTOR_LIMIT";

/// The limit for a child, if the first process's own soft limit is `first`: [`MOST_CHILD_DESCRIPTORS`], or
/// [`FIRST_PROCESS_ROOM`] below `first` if that is less; `None` if the result is below what a
/// child needs, so that the child is not limited.
pub fn child_limit(first: u64) -> Option<u64> {
    let limit = first
        .saturating_sub(FIRST_PROCESS_ROOM)
        .min(MOST_CHILD_DESCRIPTORS);
    (limit >= LEAST_CHILD_DESCRIPTORS).then_some(limit)
}

/// The soft and hard limit on open descriptors of this process, if the system says.
#[cfg(target_os = "linux")]
fn own_limits() -> io::Result<(u64, u64)> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes a `rlimit` into the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok((limit.rlim_cur, limit.rlim_max))
}

/// This process's soft limit on open descriptors, if the system says (`None`: no limit, or it
/// cannot be read).
#[cfg(target_os = "linux")]
pub fn soft_limit() -> Option<u64> {
    let (soft, _) = own_limits().ok()?;
    (soft != libc::RLIM_INFINITY).then_some(soft)
}

/// Raise this process's soft limit on open descriptors to [`FIRST_PROCESS_DESCRIPTORS`], or to
/// its hard limit if that is lower, and say what it is now (`None`: no limit, or it cannot be
/// read). The first process calls this when it starts in several processes, before it makes a
/// child or a gate: content processes raise their own (`script::init`), the first process did not
/// (review of #511, round 1: a first process with the 1,024 that it inherited, and a page of 400
/// fetches, ran out of descriptors).
#[cfg(target_os = "linux")]
pub fn raise_own_limit() -> Option<u64> {
    let Ok((soft, hard)) = own_limits() else {
        log::warn!("The limit on open descriptors cannot be read; it is not raised");
        return None;
    };
    if soft != libc::RLIM_INFINITY && soft < FIRST_PROCESS_DESCRIPTORS {
        let wanted = if hard == libc::RLIM_INFINITY {
            FIRST_PROCESS_DESCRIPTORS
        } else {
            hard.min(FIRST_PROCESS_DESCRIPTORS)
        };
        if wanted > soft {
            let limit = libc::rlimit {
                rlim_cur: wanted,
                rlim_max: hard,
            };
            // SAFETY: `setrlimit` reads a `rlimit` from the pointer, which is valid for the call.
            #[allow(unsafe_code)]
            if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } == -1 {
                log::warn!(
                    "The limit on open descriptors could not be raised from {soft}: {}",
                    io::Error::last_os_error()
                );
            }
        }
    }
    soft_limit()
}

/// What the limit of a child is to be now, as the first process stands: the value of
/// [`CHILD_DESCRIPTORS_VARIABLE`] if it is set, else [`child_limit`] of this process's own limit.
/// `None`: the child is not limited (the log says why, unless it was asked for).
#[cfg(target_os = "linux")]
pub(crate) fn limit_for_children() -> Option<u64> {
    let (soft, hard) = match own_limits() {
        Ok(limits) => limits,
        Err(error) => {
            log::warn!("The descriptors of content processes are not limited: {error}");
            return None;
        },
    };
    let limit = match std::env::var(CHILD_DESCRIPTORS_VARIABLE) {
        Ok(value) => match value.trim().parse::<u64>() {
            Ok(0) => return None,
            Ok(limit) => limit,
            Err(_) => {
                log::warn!("{CHILD_DESCRIPTORS_VARIABLE} is not a number: {value:?}; ignored");
                child_limit(soft)?
            },
        },
        Err(_) => match child_limit(soft) {
            Some(limit) => limit,
            None => {
                log::warn!(
                    "The descriptors of content processes are not limited: the first process's \
                     own limit is only {soft}"
                );
                return None;
            },
        },
    };
    // Never above what the first process may itself give.
    Some(limit.min(hard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_has_less_than_the_first_process_by_more_than_one_message() {
        // The first process raises its limit to 8,192: the child has half.
        assert_eq!(child_limit(8192), Some(4096));
        // The limit that this container gives a process: the child has what is left over.
        assert_eq!(child_limit(4096), Some(3584));
        assert_eq!(child_limit(2048), Some(1536));
        for first in [1536, 2048, 4096, 8192, 65536, u64::MAX] {
            let limit = child_limit(first).expect("a child is limited");
            // One message carries at most 64 descriptors (`MAX_FDS_IN_CMSG` of ipc-channel); a
            // child that is refused at its limit is above it by at most those.
            assert!(limit + 64 < first, "{limit} for {first}");
        }
    }

    #[test]
    fn a_child_is_not_limited_when_the_first_process_has_too_few_itself() {
        assert_eq!(child_limit(1024), None);
        assert_eq!(child_limit(1535), None);
        assert_eq!(child_limit(0), None);
    }
}
