// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A test token for Windows: a child that cannot open the process that started it (issue #91,
//! `docs/decisions/0004-windows-transport.md`).
//!
//! **This is a test tool and not a security boundary.** It exists to show that the transport
//! between the first process and a child needs no handle to the other process, and to be the
//! place where the Windows lockdown of issue #96 starts. Since issue #270 `--sandbox` no longer
//! uses it: it uses pieces of that lockdown (`windows_lockdown.rs`), whose `low` gives a child
//! the same level with a token that is made low before the child exists. The test token is kept
//! for its tests (`tests/windows_token.rs`), which are the tests of the transport. It does two
//! things:
//!
//! * The child runs at low integrity. Windows then refuses the child every right that writes to
//!   a process of a higher level, and `PROCESS_DUP_HANDLE` is one of them; the first process
//!   runs at medium integrity, or at high integrity when it was started by an administrator.
//! * The first process puts a label on itself that refuses a lower level the rest as well. With
//!   the label that Windows gives a process, a child at low integrity can still open the first
//!   process to end it, to wait for it and to ask a little about it; with this one it cannot
//!   open the first process with any right.
//!
//! A child at low integrity can still read most of what its user can read, and nothing here
//! keeps it from a process of its own level, another child for one, which is why this is no
//! lockdown.
//! A first process that itself runs at low integrity cannot be protected this way, so there the
//! start fails.
//!
//! How it is put on, in the launcher, from outside the child:
//!
//! 1. [`Lockdown::prepare`]: the first process labels itself, and the child is started
//!    suspended, so that not one instruction of it runs under the token of the first process.
//! 2. [`Lockdown::adopt`]: the level of the child's token is lowered, read back, and only then is
//!    the child's first thread resumed. A level that cannot be set or does not read back as low
//!    fails the start, and the child is ended without having run.
//!
//! In the child, [`Lockdown::enter`] reads the level of the process's own token and refuses to go
//! on if it is not low. The launcher sends the child's channels only after that, so a child that
//! has its channels ran under the token from its first instruction.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::{io, mem, ptr};

use windows_sys::Win32::Foundation::{
    HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
};
use windows_sys::Win32::Security::{
    ACL, ACL_REVISION, AddMandatoryAce, CreateWellKnownSid, GetLengthSid, GetSidSubAuthority,
    GetSidSubAuthorityCount, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
    LABEL_SECURITY_INFORMATION, SECURITY_DESCRIPTOR, SID, SID_AND_ATTRIBUTES,
    SID_IDENTIFIER_AUTHORITY, SetKernelObjectSecurity, SetSecurityDescriptorSacl,
    SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    TokenIntegrityLevel, WELL_KNOWN_SID_TYPE, WinLowLabelSid,
};
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, DETACHED_PROCESS, GetCurrentProcess, OpenProcessToken, OpenThread,
    ResumeThread, THREAD_SUSPEND_RESUME,
};

use crate::kind::ChildKind;
use crate::lockdown::Lockdown;
use crate::process::ChildProcess;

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
        // This runs in the first process, before the child exists.
        let level = WindowsTestToken::level_of_this_process()?;
        if level <= WindowsTestToken::LEVEL {
            return Err(io::Error::other(format!(
                "this process runs at integrity level {level:#x}, and the test token means \
                 something only to a process above {:#x}",
                WindowsTestToken::LEVEL
            )));
        }
        refuse_lower_levels(level)?;
        // These take the place of the flags that the launcher set, so the second is given again.
        command.creation_flags(CREATE_SUSPENDED | DETACHED_PROCESS);
        Ok(())
    }

    fn adopt(&self, _kind: ChildKind, child: &ChildProcess) -> io::Result<()> {
        let token = open_token(child.as_raw_handle(), TOKEN_ADJUST_DEFAULT | TOKEN_QUERY)?;
        set_integrity_level(&token, WinLowLabelSid)?;
        let level = integrity_level(&token)?;
        if level != WindowsTestToken::LEVEL {
            return Err(io::Error::other(format!(
                "the integrity level of process {} is {level:#x} after it was set to {:#x}",
                child.pid(),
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

/// Keep the console and the standard handles of this process from the child that `command`
/// describes (issue #936). A child with no console cannot open it. A program that was started
/// with its output in a file or a pipe usually holds those handles as inheritable ones, and
/// Rust's `Command` lets a child inherit every such handle, whatever its own standard streams
/// are.
pub(crate) fn keep_standard_handles_and_console(command: &mut Command) {
    command.creation_flags(DETACHED_PROCESS);
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: plain calls on a handle that this process owns, or on nothing. A failure is
        // that there is no such handle to inherit.
        #[allow(unsafe_code)]
        unsafe {
            let handle = GetStdHandle(which);
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

/// A handle from a call that has just returned it.
pub(crate) fn owned(handle: RawHandle) -> OwnedHandle {
    // SAFETY: every caller passes a handle that Windows has just made for this process, checked
    // for failure, and that nothing else owns.
    #[allow(unsafe_code)]
    unsafe {
        OwnedHandle::from_raw_handle(handle)
    }
}

pub(crate) fn open_token(process: RawHandle, access: u32) -> io::Result<OwnedHandle> {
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

/// What a process of a lower integrity level may not do with this process: write to it, read it,
/// or "execute" it (`SYSTEM_MANDATORY_LABEL_NO_WRITE_UP`, `_NO_READ_UP`, `_NO_EXECUTE_UP`).
/// Together they are every right that a process handle can have.
const NOTHING_FROM_BELOW: u32 = 0x1 | 0x2 | 0x4;

/// The revision of a security descriptor (`SECURITY_DESCRIPTOR_REVISION`).
const DESCRIPTOR_REVISION: u32 = 1;

/// Make this process, whose integrity level is `level`, refuse a process of a lower level every
/// right.
///
/// Windows gives a process a label that refuses a lower level the rights that write to it and
/// read it. That leaves three: to end it (`PROCESS_TERMINATE`), to wait for it (`SYNCHRONIZE`)
/// and to ask a little about it (`PROCESS_QUERY_LIMITED_INFORMATION`); a run of the test showed
/// a child at low integrity opening the first process with each. The label that this sets
/// refuses those too, so that such a child cannot open this process at all. A process may put a
/// label of its own level on itself without any privilege. Doing it again changes nothing.
pub(crate) fn refuse_lower_levels(level: u32) -> io::Result<()> {
    // The identifier of the level, `S-1-16-<level>`: the authority of mandatory labels is 16.
    let mut sid = SID {
        Revision: 1,
        SubAuthorityCount: 1,
        IdentifierAuthority: SID_IDENTIFIER_AUTHORITY {
            Value: [0, 0, 0, 0, 0, 16],
        },
        SubAuthority: [level],
    };
    // A list with one entry, the label. An array of `u32` gives it its alignment; the list's
    // head (8 bytes), the entry (8 bytes before its identifier) and the identifier (12 bytes)
    // need 28 of the 64 bytes.
    let mut list = [0u32; 16];
    let list_pointer = list.as_mut_ptr().cast::<ACL>();
    // SAFETY: `list` is writable memory of the length that is passed, aligned for a list, and
    // `sid` is a valid identifier that lives for the length of the calls.
    #[allow(unsafe_code)]
    let listed = unsafe {
        InitializeAcl(list_pointer, mem::size_of_val(&list) as u32, ACL_REVISION) != 0 &&
            AddMandatoryAce(
                list_pointer,
                ACL_REVISION,
                0,
                NOTHING_FROM_BELOW,
                ptr::addr_of_mut!(sid).cast(),
            ) != 0
    };
    if !listed {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the structure is plain numbers and pointers, and `InitializeSecurityDescriptor`
    // fills it in before anything reads it.
    #[allow(unsafe_code)]
    let mut descriptor: SECURITY_DESCRIPTOR = unsafe { mem::zeroed() };
    let descriptor_pointer = ptr::addr_of_mut!(descriptor).cast();
    // SAFETY: `descriptor` is writable and of the type that the calls take; `list` outlives the
    // calls, and the descriptor is not used after them. `GetCurrentProcess` returns a number
    // that always means this process, with every right over it.
    #[allow(unsafe_code)]
    let set = unsafe {
        InitializeSecurityDescriptor(descriptor_pointer, DESCRIPTOR_REVISION) != 0 &&
            SetSecurityDescriptorSacl(descriptor_pointer, 1, list_pointer, 0) != 0 &&
            SetKernelObjectSecurity(
                GetCurrentProcess(),
                LABEL_SECURITY_INFORMATION,
                descriptor_pointer,
            ) != 0
    };
    if !set {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Set the integrity level of `token` to the one that `level` names (`WinLowLabelSid` for low,
/// `WinUntrustedLabelSid` for untrusted). Lowering it needs no privilege.
pub(crate) fn set_integrity_level(
    token: &OwnedHandle,
    level: WELL_KNOWN_SID_TYPE,
) -> io::Result<()> {
    // The identifier of the level (`S-1-16-4096` for low). An array of `u32` gives it the
    // alignment that an identifier needs; 68 bytes is the size of the largest one.
    let mut sid = [0u32; 17];
    let mut sid_size = mem::size_of_val(&sid) as u32;
    // SAFETY: `sid` is `sid_size` bytes of writable memory with the alignment of an identifier.
    #[allow(unsafe_code)]
    let made = unsafe {
        CreateWellKnownSid(
            level,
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
pub(crate) fn integrity_level(token: &OwnedHandle) -> io::Result<u32> {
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
fn resume(child: &ChildProcess) -> io::Result<()> {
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
        if entry.th32OwnerProcessID == child.pid() {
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
            child.pid()
        )));
    }
    Ok(())
}
