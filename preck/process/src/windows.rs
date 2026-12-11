// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A test token for Windows: a child that cannot open the process that started it with any right
//! that acts on that process (issue #91, `docs/decisions/0004-windows-transport.md`).
//!
//! **This is a test tool and not a security boundary.** It exists to show that the transport
//! between the first process and a child needs no handle to the other process, and to be the
//! place where the Windows lockdown of issue #96 starts. It does one thing: the child runs at
//! low integrity. Windows then refuses the child every right that writes to a process of a
//! higher level, and `PROCESS_DUP_HANDLE` is one of them; the first process runs at medium
//! integrity, or at high integrity when it was started by an administrator. A child at low
//! integrity can still read most of what its user can read, which is why this is no lockdown.
//!
//! How it is put on, in the launcher, from outside the child:
//!
//! 1. [`Lockdown::prepare`]: the child is started suspended, so that not one instruction of it
//!    runs under the token of the first process.
//! 2. [`Lockdown::adopt`]: the level of the child's token is lowered, read back, and only then is
//!    the child's first thread resumed. A level that cannot be set or does not read back as low
//!    fails the start, and the child is ended without having run.
//!
//! In the child, [`Lockdown::enter`] reads the level of the process's own token and refuses to go
//! on if it is not low. The launcher sends the child's channels only after that, so a child that
//! has its channels ran under the token from its first instruction.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::{io, mem, ptr};

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Security::{
    CreateWellKnownSid, GetLengthSid, GetSidSubAuthority, GetSidSubAuthorityCount,
    GetTokenInformation, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel, WinLowLabelSid,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, GetCurrentProcess, OpenProcessToken, OpenThread, ResumeThread,
    THREAD_SUSPEND_RESUME,
};

use crate::kind::ChildKind;
use crate::lockdown::Lockdown;

/// The attribute that marks a group of a token as its integrity level (`SE_GROUP_INTEGRITY`).
const INTEGRITY_GROUP: u32 = 0x20;

/// The test token: a child at low integrity. See the module's documentation.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsTestToken;

impl WindowsTestToken {
    /// The integrity level that the token gives a child: low (`SECURITY_MANDATORY_LOW_RID`).
    /// Medium is `0x2000`, and high, an administrator's, is `0x3000`.
    pub const LEVEL: u32 = 0x1000;

    /// The integrity level of the process that calls this.
    pub fn level_of_this_process() -> io::Result<u32> {
        // SAFETY: `GetCurrentProcess` returns a number that always means this process.
        #[allow(unsafe_code)]
        let this_process = unsafe { GetCurrentProcess() };
        let token = open_token(this_process, TOKEN_QUERY)?;
        integrity_level(&token)
    }
}

impl Lockdown for WindowsTestToken {
    fn prepare(&self, _kind: ChildKind, command: &mut Command) -> io::Result<()> {
        command.creation_flags(CREATE_SUSPENDED);
        Ok(())
    }

    fn adopt(&self, _kind: ChildKind, child: &Child) -> io::Result<()> {
        let token = open_token(child.as_raw_handle(), TOKEN_ADJUST_DEFAULT | TOKEN_QUERY)?;
        lower_to_low_integrity(&token)?;
        let level = integrity_level(&token)?;
        if level != WindowsTestToken::LEVEL {
            return Err(io::Error::other(format!(
                "the integrity level of process {} is {level:#x} after it was set to {:#x}",
                child.id(),
                WindowsTestToken::LEVEL
            )));
        }
        resume(child)
    }

    fn enter(&self, _kind: ChildKind) -> io::Result<()> {
        let level = WindowsTestToken::level_of_this_process()?;
        if level != WindowsTestToken::LEVEL {
            return Err(io::Error::other(format!(
                "this process was to be started at integrity level {:#x} and runs at {level:#x}",
                WindowsTestToken::LEVEL
            )));
        }
        Ok(())
    }
}

/// A handle from a call that has just returned it.
fn owned(handle: RawHandle) -> OwnedHandle {
    // SAFETY: every caller passes a handle that Windows has just made for this process, checked
    // for failure, and that nothing else owns.
    #[allow(unsafe_code)]
    unsafe {
        OwnedHandle::from_raw_handle(handle)
    }
}

fn open_token(process: RawHandle, access: u32) -> io::Result<OwnedHandle> {
    let mut token = ptr::null_mut();
    // SAFETY: `process` is a process handle that is valid for the length of the call, and
    // `token` is where the new handle is written.
    #[allow(unsafe_code)]
    let opened = unsafe { OpenProcessToken(process, access, &mut token) };
    if opened == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(owned(token))
}

/// Set the integrity level of `token` to low. Lowering it needs no privilege.
fn lower_to_low_integrity(token: &OwnedHandle) -> io::Result<()> {
    // The identifier of the low level, `S-1-16-4096`. An array of `u32` gives it the alignment
    // that an identifier needs; 68 bytes is the size of the largest one.
    let mut sid = [0u32; 17];
    let mut sid_size = mem::size_of_val(&sid) as u32;
    // SAFETY: `sid` is `sid_size` bytes of writable memory with the alignment of an identifier.
    #[allow(unsafe_code)]
    let made = unsafe {
        CreateWellKnownSid(
            WinLowLabelSid,
            ptr::null_mut(),
            sid.as_mut_ptr().cast(),
            &mut sid_size,
        )
    };
    if made == 0 {
        return Err(io::Error::last_os_error());
    }
    let label = TOKEN_MANDATORY_LABEL {
        Label: SID_AND_ATTRIBUTES {
            Sid: sid.as_mut_ptr().cast(),
            Attributes: INTEGRITY_GROUP,
        },
    };
    // SAFETY: `label` is the structure that `TokenIntegrityLevel` takes, and its identifier
    // lives in `sid` for the length of the call. The length is the structure's and the
    // identifier's together, as the call wants it.
    #[allow(unsafe_code)]
    let set = unsafe {
        SetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            ptr::addr_of!(label).cast(),
            mem::size_of::<TOKEN_MANDATORY_LABEL>() as u32 + GetLengthSid(label.Label.Sid),
        )
    };
    if set == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The integrity level of `token`: the last number of the identifier of its level.
fn integrity_level(token: &OwnedHandle) -> io::Result<u32> {
    // The label is a structure with a pointer, followed by the identifier that it points to.
    // An array of `u64` gives the alignment; 128 bytes hold both.
    let mut buffer = [0u64; 16];
    let mut needed = 0;
    // SAFETY: `buffer` is writable for the length that is passed, and aligned for the structure.
    #[allow(unsafe_code)]
    let got = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            mem::size_of_val(&buffer) as u32,
            &mut needed,
        )
    };
    if got == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so the buffer holds a `TOKEN_MANDATORY_LABEL` whose `Sid`
    // points into the buffer, at a valid identifier with at least one sub-authority.
    #[allow(unsafe_code)]
    let level = unsafe {
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        if count == 0 {
            return Err(io::Error::other("the integrity level has no number"));
        }
        *GetSidSubAuthority(label.Label.Sid, u32::from(count) - 1)
    };
    Ok(level)
}

/// Resume the threads of a child that was started suspended. It has one, and Rust's `Child`
/// does not keep its handle, so the thread is looked up in a list of the system's threads.
fn resume(child: &Child) -> io::Result<()> {
    // SAFETY: a plain call; the result is checked.
    #[allow(unsafe_code)]
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = owned(snapshot);

    // SAFETY: the structure is plain numbers, and all zero is a valid value of it.
    #[allow(unsafe_code)]
    let mut entry: THREADENTRY32 = unsafe { mem::zeroed() };
    entry.dwSize = mem::size_of::<THREADENTRY32>() as u32;
    let mut resumed = 0;
    // SAFETY: `snapshot` is a valid snapshot, and `entry` has its size set.
    #[allow(unsafe_code)]
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
    while more != 0 {
        if entry.th32OwnerProcessID == child.id() {
            // SAFETY: a plain call; the result is checked.
            #[allow(unsafe_code)]
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if thread.is_null() {
                return Err(io::Error::last_os_error());
            }
            let thread = owned(thread);
            // SAFETY: `thread` is a valid thread handle with the right to resume.
            #[allow(unsafe_code)]
            let before = unsafe { ResumeThread(thread.as_raw_handle()) };
            if before == u32::MAX {
                return Err(io::Error::last_os_error());
            }
            resumed += 1;
        }
        // SAFETY: as for `Thread32First`.
        #[allow(unsafe_code)]
        {
            more = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
        }
    }
    if resumed == 0 {
        return Err(io::Error::other(format!(
            "process {} was started suspended, and no thread of it was found to resume",
            child.id()
        )));
    }
    Ok(())
}
