// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The desktop of the content processes (the piece `desktop`, issue #944,
//! `docs/design/process-lockdown-windows.md`, section 5.13).
//!
//! Windows on one desktop can send each other messages. A content process is therefore made on a
//! desktop that is not the user's: one for all the content processes of a first process, as
//! Chromium's sandbox does it. Each content process is in a job of its own, whose limits keep it
//! from the windows of the others (`job-ui`).
//!
//! The functions of the window system are looked up by name and not linked, so that a program
//! that uses this crate does not load `user32.dll` for it: a content process under `no-win32k`
//! could not start if it did.

use std::ffi::{CStr, c_void};
use std::sync::Mutex;
use std::{io, mem, ptr};

use uuid::Uuid;
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, GetLastError, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SECURITY_ATTRIBUTES,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

/// Every right over a desktop, and to read and change who may open it and its label
/// (`DESKTOP_*`, `READ_CONTROL`, `WRITE_DAC` and `WRITE_OWNER`).
const EVERY_RIGHT: u32 = 0x01FF | 0x0002_0000 | 0x0004_0000 | 0x0008_0000;

/// The question for the name of a desktop (`UOI_NAME`).
const ITS_NAME: i32 = 2;

type CreateDesktop = unsafe extern "system" fn(
    *const u16,
    *const u16,
    *const c_void,
    u32,
    u32,
    *const SECURITY_ATTRIBUTES,
) -> *mut c_void;
type CloseDesktop = unsafe extern "system" fn(*mut c_void) -> i32;
type GetThreadDesktop = unsafe extern "system" fn(u32) -> *mut c_void;
type GetObjectInformation =
    unsafe extern "system" fn(*mut c_void, i32, *mut c_void, u32, *mut u32) -> i32;
type GetObjectSecurity =
    unsafe extern "system" fn(*mut c_void, *const u32, PSECURITY_DESCRIPTOR, u32, *mut u32) -> i32;
type SetObjectSecurity =
    unsafe extern "system" fn(*mut c_void, *const u32, PSECURITY_DESCRIPTOR) -> i32;

/// The name of the desktop that this process made, if it has made one. The handle of the desktop
/// is never closed: the desktop lasts as long as this process.
static MADE: Mutex<Option<String>> = Mutex::new(None);

/// The name of the desktop for the content processes of this process. It is made the first time
/// that it is asked for.
///
/// Its name has a random part. `CreateDesktopW` opens a desktop that exists already under the
/// name that is asked for, and leaves who may open it as it was: with a name that can be
/// guessed, another program could make the desktop first.
pub(crate) fn for_content_processes() -> io::Result<String> {
    let mut made = MADE.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(name) = &*made {
        return Ok(name.clone());
    }
    let name = format!(
        "preck-content-{}-{}",
        std::process::id(),
        Uuid::new_v4().simple()
    );
    make(&name)?;
    *made = Some(name.clone());
    Ok(name)
}

/// The name of the desktop of the thread that calls this; `None` if the window system is not
/// loaded in this process, which then has no desktop to speak of. The window system is not
/// loaded for the question.
pub(crate) fn of_this_thread() -> io::Result<Option<String>> {
    // SAFETY: the name ends in a zero.
    #[allow(unsafe_code)]
    let library = unsafe { GetModuleHandleW(wide("user32.dll").as_ptr()) };
    if library.is_null() {
        return Ok(None);
    }
    // SAFETY: `GetThreadDesktop` and `GetUserObjectInformationW` have these signatures.
    #[allow(unsafe_code)]
    let (desktop_of, information) = unsafe {
        (
            mem::transmute::<Found, GetThreadDesktop>(of_user32(c"GetThreadDesktop")?),
            mem::transmute::<Found, GetObjectInformation>(of_user32(c"GetUserObjectInformationW")?),
        )
    };
    let mut name = [0u16; 256];
    // SAFETY: `name` is writable for the length that is passed. The handle of the thread's
    // desktop is not one that is to be closed.
    #[allow(unsafe_code)]
    let got = unsafe {
        let desktop = desktop_of(GetCurrentThreadId());
        if desktop.is_null() {
            return Err(io::Error::last_os_error());
        }
        information(
            desktop,
            ITS_NAME,
            name.as_mut_ptr().cast(),
            mem::size_of_val(&name) as u32,
            ptr::null_mut(),
        )
    };
    if got == 0 {
        return Err(io::Error::last_os_error());
    }
    let length = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    Ok(Some(String::from_utf16_lossy(&name[..length])))
}

/// Make the desktop `name` in the window station of this process: with the list of who may open
/// it that this thread's desktop has, so that whoever can put a window on that one can put one on
/// this, and with a low label, so that a child at low integrity can.
fn make(name: &str) -> io::Result<()> {
    // SAFETY: each function has this signature.
    #[allow(unsafe_code)]
    let (create, close, desktop_of, security, set_security) = unsafe {
        (
            mem::transmute::<Found, CreateDesktop>(of_user32(c"CreateDesktopW")?),
            mem::transmute::<Found, CloseDesktop>(of_user32(c"CloseDesktop")?),
            mem::transmute::<Found, GetThreadDesktop>(of_user32(c"GetThreadDesktop")?),
            mem::transmute::<Found, GetObjectSecurity>(of_user32(c"GetUserObjectSecurity")?),
            mem::transmute::<Found, SetObjectSecurity>(of_user32(c"SetUserObjectSecurity")?),
        )
    };

    // Who may open the desktop of this thread.
    // SAFETY: a plain call; the handle is not one that is to be closed.
    #[allow(unsafe_code)]
    let current = unsafe { desktop_of(GetCurrentThreadId()) };
    if current.is_null() {
        return Err(io::Error::last_os_error());
    }
    let list = DACL_SECURITY_INFORMATION;
    let mut needed = 0;
    // SAFETY: with no buffer, the call only writes the length that one needs.
    #[allow(unsafe_code)]
    unsafe {
        security(current, &list, ptr::null_mut(), 0, &mut needed);
        if GetLastError() != ERROR_INSUFFICIENT_BUFFER {
            return Err(io::Error::last_os_error());
        }
    }
    // Words, so that the buffer is aligned for the structure.
    let mut descriptor = vec![0u64; (needed as usize).div_ceil(mem::size_of::<u64>())];
    // SAFETY: `descriptor` is writable for the length that is passed.
    #[allow(unsafe_code)]
    let got = unsafe {
        security(
            current,
            &list,
            descriptor.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    if got == 0 {
        return Err(io::Error::last_os_error());
    }

    let attributes = SECURITY_ATTRIBUTES {
        nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    // SAFETY: the name ends in a zero, and `attributes` and the descriptor that it points to
    // live until the call has returned.
    #[allow(unsafe_code)]
    let desktop = unsafe {
        create(
            wide(name).as_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            EVERY_RIGHT,
            &attributes,
        )
    };
    if desktop.is_null() {
        return Err(io::Error::last_os_error());
    }

    // The label: low, and no writing up.
    let mut label: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: the text ends in a zero, and `label` is where the address of the new descriptor is
    // written, which is freed below.
    #[allow(unsafe_code)]
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide("S:(ML;;NW;;;LW)").as_ptr(),
            SDDL_REVISION_1,
            &mut label,
            ptr::null_mut(),
        )
    };
    if converted == 0 {
        return Err(io::Error::last_os_error());
    }
    let labelled = LABEL_SECURITY_INFORMATION;
    // SAFETY: `desktop` is the handle that was just made, with the right to change its label, and
    // `label` a descriptor that holds one.
    #[allow(unsafe_code)]
    unsafe {
        let set = set_security(desktop, &labelled, label);
        let error = io::Error::last_os_error();
        LocalFree(label);
        if set == 0 {
            // The next start makes a desktop again, under the same rules.
            close(desktop);
            return Err(error);
        }
    }
    Ok(())
}

/// What `GetProcAddress` returns: a function of which only the address is known.
type Found = unsafe extern "system" fn() -> isize;

/// A function of the window system's library, which is loaded from Windows' own folder if it was
/// not.
fn of_user32(name: &CStr) -> io::Result<Found> {
    // SAFETY: the names end in a zero.
    #[allow(unsafe_code)]
    let found = unsafe {
        let library = LoadLibraryExW(
            wide("user32.dll").as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return Err(io::Error::last_os_error());
        }
        GetProcAddress(library, name.as_ptr().cast())
    };
    found.ok_or_else(io::Error::last_os_error)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
