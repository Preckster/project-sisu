// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A content process ends when the first process does, however the first process ended
//! (`docs/design/process-split.md`, gap G10).
//!
//! Servo starts a content process with a plain `spawn`, and nothing ties its life to the process
//! that started it: when the first process is killed, its content processes go on running with
//! nobody to talk to. Each system has its own way to tie them:
//!
//! * **Linux:** the parent-death signal (`PR_SET_PDEATHSIG`). The kernel sends `SIGKILL` to the
//!   content process when the thread that started it ends. Content processes are started by the
//!   constellation's thread, which lives as long as the first process, so in effect this is the
//!   death of the first process.
//! * **Windows:** a job object that kills its processes when its last handle is closed
//!   (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`). The first process holds the one handle and never
//!   closes it, so Windows closes it when the process ends, however it ends, and kills every
//!   content process that is in the job. A child that is made here
//!   (`windows_create::create`) is in the job from the call that makes it: it is made suspended,
//!   and one that was put in the job afterwards stayed behind, suspended for good, when the
//!   first process ended in between (issue #1584).
//! * **Elsewhere:** nothing yet. On macOS the way would be a pipe that the content process
//!   watches, which needs a change in the content process's own start-up.
//!
//! This is not a lockdown, and it runs for every child, locked down or not. The launcher calls
//! [`before_spawn`] on the command just before it starts the child, and [`after_spawn`] on the
//! child just after (issue #87, moved here by issue #90). A lockdown that starts the child some
//! other way has `Lockdown::prepare` and `Lockdown::adopt` to keep the child under the first
//! process.

use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};

use crate::process::ChildProcess;

/// To be called on the command of a content process before it is started.
#[cfg(target_os = "linux")]
pub(crate) fn before_spawn(command: &mut Command) {
    use std::io;
    use std::os::unix::process::CommandExt;

    let first_process = std::process::id() as libc::pid_t;
    // The most descriptors that the child may have open, and so put in flight (F37): worked out
    // here, where the first process may allocate and log, and set between `fork` and `exec`.
    let descriptors = crate::descriptors::limit_for_children().map(|limit| libc::rlimit {
        rlim_cur: limit,
        rlim_max: limit,
    });
    // SAFETY: the closure runs in the child between `fork` and `exec`. It calls only `prctl`,
    // `getppid` and `setrlimit`, which are async-signal-safe, and it allocates nothing.
    #[allow(unsafe_code)]
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                return Err(io::Error::last_os_error());
            }
            // The signal comes only when the parent ends after this call. If it ended before,
            // this process has been handed to another parent already, so say so, and do not go on
            // as a content process that nobody will ever end.
            if libc::getppid() != first_process {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "the process that starts content processes has ended",
                ));
            }
            // Hard limit as well as soft: a child that has been taken over cannot raise it.
            if let Some(limit) = &descriptors &&
                libc::setrlimit(libc::RLIMIT_NOFILE, limit) == -1
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn before_spawn(_command: &mut Command) {}

/// Set by [`close_descriptors_one_by_one`].
#[cfg(target_os = "linux")]
static ONE_BY_ONE: AtomicBool = AtomicBool::new(false);

/// For tests: from now on, do as on a kernel that has no `close_range` for this (before 5.11).
#[cfg(target_os = "linux")]
pub fn close_descriptors_one_by_one() {
    ONE_BY_ONE.store(true, Ordering::Relaxed);
}

/// The highest number that is looked at one by one: the most descriptors that a kernel lets a
/// process have unless it is told otherwise (`fs.nr_open`). A limit that is set to no end would
/// else take minutes for each child.
#[cfg(target_os = "linux")]
const MOST_ONE_BY_ONE: libc::rlim_t = 1 << 20;

/// Leave nothing but the three standard streams open in the child's program (issue #936): a
/// descriptor that whoever started this process left open, to its terminal or its log, would
/// else be the child's too. A kernel before 5.11 cannot do this in one call; there each number
/// up to this process's limit of descriptors is marked by itself.
///
/// To be called before [`Lockdown::prepare`](crate::Lockdown::prepare): a lockdown that hands
/// the child a descriptor keeps it open with a hook of its own, which has to run after this one.
#[cfg(target_os = "linux")]
pub(crate) fn close_other_descriptors(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    let one_by_one = ONE_BY_ONE.load(Ordering::Relaxed);
    // Read here, in the first process: the child's own limit may be set lower before the
    // closure runs, and descriptors above it stay open all the same.
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` is a valid place for the answer.
    #[allow(unsafe_code)]
    let read = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    let end = if read == 0 {
        limit.rlim_cur.min(MOST_ONE_BY_ONE)
    } else {
        MOST_ONE_BY_ONE
    } as libc::c_int;

    // SAFETY: the closure runs in the child between `fork` and `exec`. It makes only the system
    // calls `close_range` and `fcntl`, which are async-signal-safe, and it allocates nothing.
    #[allow(unsafe_code)]
    unsafe {
        command.pre_exec(move || {
            let marked = !one_by_one &&
                libc::syscall(
                    libc::SYS_close_range,
                    3 as libc::c_uint,
                    libc::c_uint::MAX,
                    libc::CLOSE_RANGE_CLOEXEC,
                ) == 0;
            if !marked {
                for descriptor in 3..end {
                    // A number that nothing is open on is an error, which changes nothing.
                    libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC);
                }
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn close_other_descriptors(_command: &mut Command) {}

/// The job that ends the content processes when this process ends. `None`: none could be made.
#[cfg(windows)]
pub(crate) fn job() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use std::sync::OnceLock;

    use log::warn;
    use windows_sys::Win32::Foundation::HANDLE;

    // The job is made when the first content process is. Its handle is kept as a number, so that
    // it can sit in a static, and it is never closed: closing it is what ends the job. The handle
    // is not inheritable, so no child holds it.
    static JOB: OnceLock<Option<usize>> = OnceLock::new();

    let job = JOB.get_or_init(|| match create_kill_on_close_job() {
        Ok(job) => Some(job as usize),
        Err(error) => {
            warn!("Content processes will outlive this process: no job object: {error}");
            None
        },
    });
    job.map(|job| job as HANDLE)
}

/// To be called with the child, as soon as a content process has been started. One that was made
/// here is in the job already; this is for one that a lockdown started some other way.
#[cfg(windows)]
pub(crate) fn after_spawn(child: &ChildProcess) {
    use std::os::windows::io::AsRawHandle;

    use log::warn;
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, IsProcessInJob};

    let Some(job) = job() else {
        return;
    };
    let mut inside = 0;
    // SAFETY: both handles are valid: the job is never closed, and `child` owns its process handle
    // for the length of this call. `inside` is where the answer is written.
    #[allow(unsafe_code)]
    let asked = unsafe { IsProcessInJob(child.as_raw_handle(), job, &mut inside) };
    if asked != 0 && inside != 0 {
        return;
    }
    // SAFETY: the same two handles.
    #[allow(unsafe_code)]
    let assigned = unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) };
    if assigned == 0 {
        warn!(
            "Content process {} will outlive this process: it cannot be put in the job object: {}",
            child.pid(),
            std::io::Error::last_os_error()
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn after_spawn(_child: &ChildProcess) {}

/// A job object with the one limit that makes it end its processes when its last handle closes.
#[cfg(windows)]
fn create_kill_on_close_job() -> std::io::Result<windows_sys::Win32::Foundation::HANDLE> {
    use std::{io, mem, ptr};

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };

    // SAFETY: plain calls into the Windows API. The attributes and the name are null, so the job
    // has no name and its handle cannot be inherited. `limits` is the structure that the class
    // `JobObjectExtendedLimitInformation` takes, all zero but the flag, and its size is passed.
    #[allow(unsafe_code)]
    unsafe {
        let job = CreateJobObjectW(ptr::null(), ptr::null());
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            ptr::addr_of!(limits).cast(),
            mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if set == 0 {
            let error = io::Error::last_os_error();
            CloseHandle(job);
            return Err(error);
        }
        Ok(job)
    }
}
