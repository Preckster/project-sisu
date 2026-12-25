// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The processor time of a thread.

use std::time::Duration;

/// How long the calling thread has run on a processor. The time that it waits, or that other
/// threads run in its place, does not count.
#[cfg(unix)]
#[expect(unsafe_code)]
pub fn thread_time() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is valid for the write.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(result, 0, "a thread can read its own time");
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// How long the calling thread has run on a processor. The time that it waits, or that other
/// threads run in its place, does not count. It goes on in steps of about 16 ms.
#[cfg(windows)]
#[expect(unsafe_code)]
pub fn thread_time() -> Duration {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    const NONE: FILETIME = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut ended, mut kernel, mut user) = (NONE, NONE, NONE, NONE);
    // SAFETY: the handle always stands for the calling thread, and the four are valid for the
    // write.
    let result = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut created,
            &mut ended,
            &mut kernel,
            &mut user,
        )
    };
    assert_ne!(result, 0, "a thread can read its own time");
    // In units of 100 ns.
    let units =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    Duration::from_nanos((units(kernel) + units(user)) * 100)
}
