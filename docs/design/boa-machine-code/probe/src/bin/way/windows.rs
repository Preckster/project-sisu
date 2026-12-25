// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Windows: the arena is a section. The first process, which made the page's process and has its handle anyway,
//! maps the section into it to execute, before it runs its first instruction. The page's process is made with
//! `ProhibitDynamicCode` and never has a handle of the section; the compiler never has one of the page's process.

use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_EXECUTE, FILE_MAP_READ, FILE_MAP_WRITE, MEM_COMMIT, MEM_RESERVE,
    MapViewOfFile, MapViewOfFileNuma2, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READWRITE,
    VirtualAlloc, VirtualProtect,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, PROCESS_INFORMATION, ResumeThread, STARTUPINFOEXW,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

use boa_machine_code_probe::MOST_OPS;

use crate::{ARENA, Answer, Arena, answer, check, page};

/// `PROCESS_CREATION_MITIGATION_POLICY_PROHIBIT_DYNAMIC_CODE_ALWAYS_ON`.
const PROHIBIT_DYNAMIC_CODE: u64 = 1 << 36;
/// `NUMA_NO_PREFERRED_NODE`; with it the call is `MapViewOfFile2`.
const NO_NODE: u32 = u32::MAX;
const PAGE: usize = 4096;
/// `ERROR_DYNAMIC_CODE_BLOCKED`.
const BLOCKED: u32 = 1655;

fn ok(result: i32, what: &str) {
    assert!(result != 0, "{what}: {}", io::Error::last_os_error());
}

fn section(length: usize) -> HANDLE {
    // SAFETY: No file, no name, no attributes.
    let handle = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null(),
            PAGE_EXECUTE_READWRITE,
            0,
            length as u32,
            null(),
        )
    };
    assert!(
        !handle.is_null(),
        "CreateFileMappingW: {}",
        io::Error::last_os_error()
    );
    handle
}

fn write(pipe: HANDLE, bytes: &[u8]) {
    use std::io::Write as _;
    file(pipe, |file| file.write_all(bytes)).expect("write to a pipe");
}

fn read(pipe: HANDLE, bytes: &mut [u8]) -> io::Result<()> {
    use std::io::Read as _;
    file(pipe, |file| file.read_exact(bytes))
}

fn file<T>(pipe: HANDLE, work: impl FnOnce(&mut std::fs::File) -> T) -> T {
    use std::os::windows::io::FromRawHandle as _;
    // SAFETY: A handle of this process, which is not closed here.
    let mut file = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_handle(pipe) });
    work(&mut file)
}

/// A pipe whose two ends every child inherits: this probe has no list of handles.
fn pipe() -> (HANDLE, HANDLE) {
    let (mut read, mut write) = (null_mut(), null_mut());
    let inherited = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: 1,
    };
    // SAFETY: Room for two handles.
    ok(
        unsafe { CreatePipe(&raw mut read, &raw mut write, &raw const inherited, 1 << 17) },
        "CreatePipe",
    );
    (read, write)
}

/// This program again in another role, suspended, under the ban on new machine code.
fn start(role: &str, handles: [HANDLE; 2]) -> PROCESS_INFORMATION {
    let program = std::env::current_exe().expect("this program");
    let line = format!(
        "\"{}\" {role} {} {}",
        program.display(),
        handles[0] as usize,
        handles[1] as usize
    );
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let mut list = [0_u64; 64];
    let mut size = size_of_val(&list);
    let policy = PROHIBIT_DYNAMIC_CODE;
    // SAFETY: Every pointer is to memory that lives until the process has been made.
    unsafe {
        let mut information: PROCESS_INFORMATION = std::mem::zeroed();
        let mut startup: STARTUPINFOEXW = std::mem::zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = list.as_mut_ptr().cast();
        ok(
            InitializeProcThreadAttributeList(startup.lpAttributeList, 1, 0, &raw mut size),
            "InitializeProcThreadAttributeList",
        );
        ok(
            UpdateProcThreadAttribute(
                startup.lpAttributeList,
                0,
                PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
                (&raw const policy).cast(),
                size_of::<u64>(),
                null_mut(),
                null(),
            ),
            "UpdateProcThreadAttribute",
        );
        ok(
            CreateProcessW(
                null(),
                line.as_mut_ptr(),
                null(),
                null(),
                1,
                CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT,
                null(),
                null(),
                (&raw const startup).cast(),
                &raw mut information,
            ),
            "CreateProcessW",
        );
        information
    }
}

/// Maps the section into a process that this one has a handle of.
fn map_into(process: HANDLE, section: HANDLE, protection: u32) -> usize {
    // SAFETY: Handles of this process, and a place that Windows chooses.
    let view =
        unsafe { MapViewOfFileNuma2(section, process, 0, null(), ARENA, 0, protection, NO_NODE) };
    assert!(
        !view.Value.is_null(),
        "MapViewOfFile2: {}",
        io::Error::last_os_error()
    );
    view.Value as usize
}

/// Requests are a length of four bytes, the kind and the program; answers have one length.
fn compiler(from_page: HANDLE, to_page: HANDLE, memory: usize) {
    let mut arena = Arena {
        memory: memory as *mut u8,
        next: 0,
    };
    let mut buffer = vec![0; 13 + 16 * MOST_OPS];
    let mut length = [0; 4];
    while read(from_page, &mut length).is_ok() {
        let length = u32::from_le_bytes(length) as usize;
        if length == 0 {
            break;
        }
        assert!(length <= buffer.len(), "a wrong length");
        read(from_page, &mut buffer[..length]).expect("the rest of a request");
        write(
            to_page,
            &answer(buffer[0], &buffer[1..length], &mut arena).to_bytes(),
        );
    }
    // SAFETY: Room for the counters, with their size.
    let counters = unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        ok(
            K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, counters.cb),
            "K32GetProcessMemoryInfo",
        );
        counters
    };
    println!(
        "memory that the compiler has committed: {} kB",
        counters.PagefileUsage / 1024
    );
}

/// Whether a call failed, and how.
fn refused(failed: bool) -> (bool, u32) {
    // SAFETY: No arguments.
    (failed, unsafe { GetLastError() })
}

fn page_process(from_compiler: HANDLE, to_compiler: HANDLE, memory: usize) {
    let arena = memory as *mut c_void;
    let own = section(PAGE);
    // SAFETY: New memory, or protections of memory that nothing uses yet.
    unsafe {
        let mut old = 0;
        let both = VirtualAlloc(
            null(),
            PAGE,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        );
        check(
            "no memory to write and execute",
            refused(both.is_null()) == (true, BLOCKED),
        );
        let written = VirtualAlloc(null(), PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        let done = VirtualProtect(written, PAGE, PAGE_EXECUTE_READ, &raw mut old);
        check(
            "memory that was written cannot be made executable",
            refused(done == 0) == (true, BLOCKED),
        );
        let view = MapViewOfFile(own, FILE_MAP_READ | FILE_MAP_EXECUTE, 0, 0, PAGE);
        let (failed, error) = refused(view.Value.is_null());
        check(
            &format!("a section of its own cannot be mapped to execute (error {error})"),
            failed,
        );
        let view = MapViewOfFile(own, FILE_MAP_WRITE, 0, 0, PAGE);
        check("it can be mapped to write", !view.Value.is_null());
        let done = VirtualProtect(view.Value, PAGE, PAGE_EXECUTE_READ, &raw mut old);
        let (failed, error) = refused(done == 0);
        check(
            &format!("and then not made executable (error {error})"),
            failed,
        );
        for (name, protection) in [
            ("writable", PAGE_READWRITE),
            ("writable and executable", PAGE_EXECUTE_READWRITE),
        ] {
            let done = VirtualProtect(arena, PAGE, protection, &raw mut old);
            let (failed, error) = refused(done == 0);
            check(
                &format!("the arena cannot be made {name} (error {error})"),
                failed,
            );
        }
    }
    let mut message = Vec::new();
    page(memory as *const u8, |kind, request| {
        message.clear();
        message.extend_from_slice(&(request.len() as u32 + 1).to_le_bytes());
        message.push(kind);
        message.extend_from_slice(request);
        write(to_compiler, &message);
        let mut bytes = [0; Answer::SIZE];
        read(from_compiler, &mut bytes).expect("an answer");
        Answer::from_bytes(&bytes)
    });
}

pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, role, input, output] = args.as_slice() {
        let handle = |text: &str| text.parse::<usize>().expect("a number") as HANDLE;
        let (input, output) = (handle(input), handle(output));
        // The first message to each child says where its view of the arena is.
        let mut place = [0; 8];
        read(input, &mut place).expect("the place of the arena");
        let place = u64::from_le_bytes(place) as usize;
        return if role == "compiler" {
            compiler(input, output, place)
        } else {
            page_process(input, output, place)
        };
    }
    let arena = section(ARENA);
    let (page_reads, compiler_writes) = pipe();
    let (compiler_reads, page_writes) = pipe();
    let compiler = start("compiler", [compiler_reads, compiler_writes]);
    let page = start("page", [page_reads, page_writes]);
    let to_write = map_into(compiler.hProcess, arena, PAGE_READWRITE);
    let to_execute = map_into(page.hProcess, arena, PAGE_EXECUTE_READ);
    check(
        "a process under the ban gets the arena from the first process",
        true,
    );
    write(page_writes, &(to_write as u64).to_le_bytes());
    write(compiler_writes, &(to_execute as u64).to_le_bytes());
    // SAFETY: Handles of this process, each closed once.
    let code = unsafe {
        CloseHandle(arena);
        ResumeThread(compiler.hThread);
        ResumeThread(page.hThread);
        WaitForSingleObject(page.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(page.hProcess, &raw mut code);
        code
    };
    check("the page's process ended well", code == 0);
    // The compiler inherited every end of the pipes, so it does not see that the page is gone; it is told.
    write(page_writes, &0_u32.to_le_bytes());
    // SAFETY: As above.
    unsafe {
        WaitForSingleObject(compiler.hProcess, INFINITE);
    }
}
