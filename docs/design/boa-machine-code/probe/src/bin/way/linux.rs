// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Linux: the arena is a file in memory. The compiler maps it to write and then seals it, so that nobody can
//! make another writable mapping of it or write to it; the page gets a descriptor that is only for reading.

use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::FileExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use std::time::Instant;

use boa_machine_code_probe::{Code, HOT_REGISTERS, MOST_OPS, call, encode, hot_loop, microseconds};

use crate::{ARENA, Answer, Arena, INTO_OWN_FILE, answer, check, code_for, page};

const PR_SET_MDWE: libc::c_int = 65;
const PR_MDWE_REFUSE_EXEC_GAIN: libc::c_ulong = 1;
const F_SEAL_FUTURE_WRITE: libc::c_int = 0x10;
const PAGE: usize = 4096;

fn ok(result: libc::c_int, what: &str) -> libc::c_int {
    assert!(result >= 0, "{what}: {}", io::Error::last_os_error());
    result
}

fn map(
    length: usize,
    protection: libc::c_int,
    flags: libc::c_int,
    file: RawFd,
) -> io::Result<*mut u8> {
    // SAFETY: A new mapping at a place that the kernel chooses.
    let memory = unsafe { libc::mmap(null_mut(), length, protection, flags, file, 0) };
    if memory == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(memory.cast())
}

fn protect(memory: *mut u8, protection: libc::c_int) -> bool {
    // SAFETY: One page of a mapping of this process that nothing else uses.
    unsafe { libc::mprotect(memory.cast(), PAGE, protection) == 0 }
}

fn file_in_memory(length: usize) -> RawFd {
    // SAFETY: A name with a zero at its end, and flags. The flags are those that the lockdown's list allows.
    let file = unsafe {
        libc::memfd_create(
            c"code".as_ptr(),
            libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING | libc::MFD_NOEXEC_SEAL,
        )
    };
    ok(file, "memfd_create");
    // SAFETY: The descriptor from above.
    ok(
        unsafe { libc::ftruncate(file, length as libc::off_t) },
        "ftruncate",
    );
    file
}

/// The ban on new machine code of the lockdown (`LinuxLockdown::forbid_new_machine_code`).
fn ban_new_machine_code() {
    // SAFETY: Numbers only.
    ok(
        unsafe { libc::prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN, 0_u64, 0_u64, 0_u64) },
        "PR_SET_MDWE",
    );
}

/// The rule of the lockdown's allow list for an engine that makes no machine code: `mmap` and `mprotect` never
/// with `PROT_EXEC`. (In the list `mprotect` to executable is left to the ban above.)
fn refuse_executable_mappings() {
    let load = |at: u32| libc::sock_filter {
        code: 0x20,
        jt: 0,
        jf: 0,
        k: at,
    };
    let equal = |k: u32, jt: u8, jf: u8| libc::sock_filter {
        code: 0x15,
        jt,
        jf,
        k,
    };
    let give = |k: u32| libc::sock_filter {
        code: 0x06,
        jt: 0,
        jf: 0,
        k,
    };
    let mut filter = [
        load(0),
        equal(libc::SYS_mmap as u32, 2, 0),
        equal(libc::SYS_mprotect as u32, 1, 0),
        give(libc::SECCOMP_RET_ALLOW),
        load(16 + 8 * 2),
        libc::sock_filter {
            code: 0x45,
            jt: 0,
            jf: 1,
            k: libc::PROT_EXEC as u32,
        },
        give(libc::SECCOMP_RET_ERRNO | libc::EPERM as u32),
        give(libc::SECCOMP_RET_ALLOW),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: A filter of the length that is given; it lives until the call returns.
    unsafe {
        ok(
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1_u64, 0_u64, 0_u64, 0_u64),
            "PR_SET_NO_NEW_PRIVS",
        );
        ok(
            libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER,
                &raw const program,
            ),
            "PR_SET_SECCOMP",
        );
    }
}

fn send(socket: RawFd, parts: &[&[u8]], file: Option<RawFd>) {
    let mut pieces: Vec<libc::iovec> = parts
        .iter()
        .map(|part| libc::iovec {
            iov_base: part.as_ptr().cast_mut().cast(),
            iov_len: part.len(),
        })
        .collect();
    let mut control = [0_u64; 4];
    // SAFETY: Every pointer is to memory that lives until the call returns, with its length beside it.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = pieces.as_mut_ptr();
        message.msg_iovlen = pieces.len() as _;
        if let Some(file) = file {
            message.msg_control = control.as_mut_ptr().cast();
            message.msg_controllen = libc::CMSG_SPACE(4) as _;
            let head = libc::CMSG_FIRSTHDR(&raw const message);
            (*head).cmsg_level = libc::SOL_SOCKET;
            (*head).cmsg_type = libc::SCM_RIGHTS;
            (*head).cmsg_len = libc::CMSG_LEN(4) as _;
            libc::CMSG_DATA(head).cast::<RawFd>().write_unaligned(file);
        }
        ok(
            libc::sendmsg(socket, &raw const message, libc::MSG_NOSIGNAL) as libc::c_int,
            "sendmsg",
        );
    }
}

/// The length of the message, 0 when the other side is gone, and the descriptor that came with it.
fn receive(socket: RawFd, buffer: &mut [u8]) -> (usize, Option<RawFd>) {
    let mut piece = libc::iovec {
        iov_base: buffer.as_mut_ptr().cast(),
        iov_len: buffer.len(),
    };
    let mut control = [0_u64; 4];
    // SAFETY: As in `send`.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &raw mut piece;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = size_of_val(&control) as _;
        let length = ok(
            libc::recvmsg(socket, &raw mut message, libc::MSG_CMSG_CLOEXEC) as libc::c_int,
            "recvmsg",
        );
        let head = libc::CMSG_FIRSTHDR(&raw const message);
        let file =
            (!head.is_null()).then(|| libc::CMSG_DATA(head).cast::<RawFd>().read_unaligned());
        (length as usize, file)
    }
}

/// The compiling process. It makes no memory executable, so it is under the same ban.
fn compiler(socket: RawFd, file: RawFd) {
    let shared = libc::MAP_SHARED;
    let memory =
        map(ARENA, libc::PROT_READ | libc::PROT_WRITE, shared, file).expect("the arena to write");
    let seals = libc::F_SEAL_GROW | libc::F_SEAL_SHRINK | F_SEAL_FUTURE_WRITE | libc::F_SEAL_SEAL;
    // SAFETY: Numbers only.
    ok(
        unsafe { libc::fcntl(file, libc::F_ADD_SEALS, seals) },
        "F_ADD_SEALS",
    );
    ban_new_machine_code();
    refuse_executable_mappings();
    send(socket, &[b"ready"], None);
    let mut arena = Arena { memory, next: 0 };
    let mut buffer = vec![0; 13 + 16 * MOST_OPS];
    loop {
        let (length, _) = receive(socket, &mut buffer);
        if length == 0 {
            break;
        }
        let (kind, request) = (buffer[0], &buffer[1..length]);
        if kind != INTO_OWN_FILE {
            send(
                socket,
                &[&answer(kind, request, &mut arena).to_bytes()],
                None,
            );
            continue;
        }
        let start = Instant::now();
        let code = code_for(request).expect("a right program");
        let own = file_in_memory(code.len());
        // SAFETY: The descriptor from above and the bytes of `code`.
        unsafe {
            assert_eq!(
                libc::write(own, code.as_ptr().cast(), code.len()),
                code.len() as isize
            );
            ok(
                libc::fcntl(own, libc::F_ADD_SEALS, seals | libc::F_SEAL_WRITE),
                "F_ADD_SEALS",
            );
        }
        let answer = Answer {
            done: true,
            place: 0,
            length: code.len() as u32,
            nanoseconds: start.elapsed().as_nanos() as u64,
        };
        send(socket, &[&answer.to_bytes()], Some(own));
        // SAFETY: Made here, and sent.
        unsafe { libc::close(own) };
    }
    let memory = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let of = |name: &str| {
        memory
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap_or("not known")
            .to_owned()
    };
    println!(
        "memory of the compiler that is its own: {}; {}",
        of("Private_Dirty:"),
        of("Private_Clean:")
    );
}

/// The page's process.
fn page_process(socket: RawFd, file: RawFd) {
    let mut buffer = [0; 64];
    assert_eq!(receive(socket, &mut buffer).0, 5, "the compiler is ready");
    let execute = libc::PROT_READ | libc::PROT_EXEC;
    let arena = map(ARENA, execute, libc::MAP_SHARED, file).expect("the arena to execute");
    let mut ask = |kind: u8, request: &[u8]| {
        send(socket, &[&[kind], request], None);
        let (length, _) = receive(socket, &mut buffer);
        assert_eq!(length, Answer::SIZE);
        Answer::from_bytes(&buffer)
    };

    // The other way: a file for each piece of code, which this process maps itself. The list of system calls
    // does not allow that mapping, so it is timed before the list is on.
    ban_new_machine_code();
    for copies in [1, 30] {
        let request = encode(HOT_REGISTERS, 2, &hot_loop(copies));
        let mut answer_buffer = [0; 64];
        let mut times: Vec<u64> = (0..5000)
            .map(|_| {
                let start = Instant::now();
                send(socket, &[&[INTO_OWN_FILE], &request], None);
                let (_, own) = receive(socket, &mut answer_buffer);
                let own = own.expect("a descriptor");
                let length = Answer::from_bytes(&answer_buffer).length as usize;
                let code = map(length, execute, libc::MAP_SHARED, own).expect("a file to execute");
                // SAFETY: The descriptor came with the message; the code is the compiler's for `hot_loop`.
                let result = unsafe {
                    libc::close(own);
                    let result = call(std::mem::transmute::<*mut u8, Code>(code), 2);
                    libc::munmap(code.cast(), length);
                    result
                };
                assert_eq!(result, Ok(copies as i32));
                start.elapsed().as_nanos() as u64
            })
            .collect();
        println!(
            "a file for each piece of code, mapped and called, {} opcodes: {}",
            hot_loop(copies).len(),
            microseconds(&mut times)
        );
    }

    let private = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
    let (read_write, all) = (
        libc::PROT_READ | libc::PROT_WRITE,
        execute | libc::PROT_WRITE,
    );
    let own = file_in_memory(PAGE);
    let hole = map(PAGE, execute, libc::MAP_SHARED, own).is_ok();
    println!(
        "NOTE under the ban alone, a file in memory that this process wrote itself can be mapped to execute: {hole}"
    );
    refuse_executable_mappings();
    check(
        "a file in memory of its own cannot be mapped to execute",
        map(PAGE, execute, libc::MAP_SHARED, own).is_err(),
    );
    check(
        "no memory to write and execute",
        map(PAGE, all, private, -1).is_err(),
    );
    let written = map(PAGE, read_write, private, -1).expect("memory to write");
    check(
        "memory that was written cannot be made executable",
        !protect(written, execute),
    );
    let read = map(PAGE, libc::PROT_READ, libc::MAP_SHARED, own).expect("the file to read");
    check(
        "a file that is mapped to read cannot be made executable",
        !protect(read, execute),
    );
    check(
        "the arena cannot be made writable",
        !protect(arena, read_write) && !protect(arena, all),
    );
    check(
        "the arena's file cannot be mapped to write",
        map(ARENA, read_write, libc::MAP_SHARED, file).is_err(),
    );
    // The same user may open the file again, so it is the seal that has to hold.
    let again = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!("/proc/self/fd/{file}"));
    let holds = again.map_or(true, |again| {
        again.write_at(&[0xC3], 0).is_err()
            && map(ARENA, read_write, libc::MAP_SHARED, again.as_raw_fd()).is_err()
    });
    check(
        "nor written or mapped to write when it is opened again",
        holds,
    );
    // SAFETY: The mapping stays; nothing uses the descriptor any more.
    unsafe { libc::close(file) };
    page(arena, &mut ask);
}

/// A process without the ban that compiles for itself, as an ordinary engine does.
fn alone() {
    for copies in [1, 30] {
        let request = encode(HOT_REGISTERS, 2, &hot_loop(copies));
        let mut times: Vec<u64> = (0..5000)
            .map(|_| {
                let start = Instant::now();
                let code = code_for(&request).expect("a right program");
                let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
                let memory =
                    map(PAGE * 4, libc::PROT_READ | libc::PROT_WRITE, flags, -1).expect("memory");
                // SAFETY: The code fits into the new mapping, which nothing else uses, and is made of `hot_loop`.
                let result = unsafe {
                    assert!(code.len() <= PAGE * 4);
                    std::ptr::copy_nonoverlapping(code.as_ptr(), memory, code.len());
                    let execute = libc::PROT_READ | libc::PROT_EXEC;
                    ok(libc::mprotect(memory.cast(), PAGE * 4, execute), "mprotect");
                    let result = call(std::mem::transmute::<*mut u8, Code>(memory), 2);
                    libc::munmap(memory.cast(), PAGE * 4);
                    result
                };
                assert_eq!(result, Ok(copies as i32));
                start.elapsed().as_nanos() as u64
            })
            .collect();
        println!(
            "for comparison, all in one process without the ban, {} opcodes: {}",
            hot_loop(copies).len(),
            microseconds(&mut times)
        );
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, role, socket, file] = args.as_slice() {
        let (socket, file) = (
            socket.parse().expect("a number"),
            file.parse().expect("a number"),
        );
        return if role == "compiler" {
            compiler(socket, file)
        } else {
            page_process(socket, file)
        };
    }
    let file = file_in_memory(ARENA);
    // SAFETY: A path with a zero at its end.
    let to_read = unsafe {
        let path = std::ffi::CString::new(format!("/proc/self/fd/{file}")).expect("no zero in it");
        ok(
            libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC),
            "open the arena to read",
        )
    };
    let mut ends = [0; 2];
    // SAFETY: Room for two descriptors.
    ok(
        unsafe {
            libc::socketpair(
                libc::AF_UNIX,
                libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
                0,
                ends.as_mut_ptr(),
            )
        },
        "socketpair",
    );
    let start = |role: &str, socket: RawFd, file: RawFd| {
        let program = std::env::current_exe().expect("this program");
        let mut command = Command::new(program);
        command
            .args([role, &socket.to_string(), &file.to_string()])
            .stdin(Stdio::null());
        // SAFETY: `fcntl` may be called between `fork` and `exec`.
        unsafe {
            command.pre_exec(move || {
                libc::fcntl(socket, libc::F_SETFD, 0);
                libc::fcntl(file, libc::F_SETFD, 0);
                Ok(())
            });
        }
        command.spawn().expect("a process")
    };
    let mut compiler = start("compiler", ends[0], file);
    let mut page = start("page", ends[1], to_read);
    // SAFETY: The children have their own.
    unsafe {
        libc::close(ends[0]);
        libc::close(ends[1]);
    }
    let page = page.wait().expect("the page's process");
    let compiler = compiler.wait().expect("the compiler");
    check(
        "both processes ended well",
        page.success() && compiler.success(),
    );
    alone();
}
