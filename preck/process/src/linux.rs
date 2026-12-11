// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The test lockdown on Linux (issue #92, `docs/design/process-lockdown-linux.md`).
//!
//! **This is a test tool, not a security boundary.** It makes the gaps of
//! `docs/design/process-split.md` (G4 to G7) visible where they can be fixed quickly: a child that
//! has entered it cannot open a file, make a socket or start a program, and says what it asked
//! for. It is a list of what to refuse, not of what to allow, so a system call that is not on the
//! list works as before, and a child that tries hard enough gets round it.
//!
//! What it does, in the child, from [`Lockdown::enter`]:
//!
//! 1. It installs a handler for `SIGSYS`.
//! 2. It installs a system call filter (seccomp, through the crate `seccompiler`) that answers the
//!    refused calls with `SECCOMP_RET_TRAP` and lets every other call through.
//! 3. A refused call therefore does not run. The kernel sends the calling thread `SIGSYS`; the
//!    handler writes one line to standard error that names what was asked for (the path of an
//!    open, the family of a socket, the program of an exec), and makes the call return `-EPERM`.
//!    The program sees an ordinary error (`PermissionDenied` in Rust), and nothing is killed.
//! 4. If it was asked to, it also bans new machine code (`PR_SET_MDWE`).
//!
//! The handler reads the name of the path from the process's own memory with `process_vm_readv`,
//! which answers `EFAULT` for a bad address and does not fault, and it builds its line in a buffer
//! on the stack: it allocates nothing and takes no lock, as a signal handler must.

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use libc::{c_int, c_long, c_void};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch, apply_filter_all_threads,
};

use crate::kind::ChildKind;
use crate::lockdown::Lockdown;

/// `prctl` options from `linux/prctl.h` (Linux 6.3). The `libc` crate does not have them.
const PR_SET_MDWE: c_int = 65;
const PR_MDWE_REFUSE_EXEC_GAIN: libc::c_ulong = 1;

/// The most refusals that the handler writes. A page that tries a refused call in a loop must
/// not fill the log.
const MAXIMUM_LINES: usize = 5_000;

/// The size of the line that the handler builds. A longer line is cut, and still ends in a newline.
const LINE_CAPACITY: usize = 1024;

/// The most bytes of a path that the handler reads.
const PATH_CAPACITY: usize = 512;

/// The kind of the child that is locked down, for the handler to name it. Set before the filter.
static CHILD_KIND: AtomicU8 = AtomicU8::new(0);

/// How many refusals have been seen, written or not.
static REFUSALS: AtomicUsize = AtomicUsize::new(0);

/// Whether the handler also writes the stack of each refused call. Set from the environment
/// variable below when the lockdown is entered.
static WRITE_STACKS: AtomicBool = AtomicBool::new(false);

/// If this is set in a child's environment (and is not `0`), the log also holds the stack of each
/// refused call, as the module and offset of each frame, for `addr2line`. It is how a refusal is
/// traced to the code that asked (see the work list in `docs/design/process-lockdown-linux.md`).
/// On glibc only. It is a debugging aid: it makes the handler call `backtrace`, which is not safe
/// in a signal handler if the thread was inside the allocator or the loader.
pub const STACKS_VARIABLE: &str = "PRECK_LOCKDOWN_STACKS";

/// The Linux test lockdown. See the [module documentation](self).
#[derive(Clone, Debug)]
pub struct LinuxLockdown {
    forbid_new_machine_code: bool,
}

impl LinuxLockdown {
    /// The lockdown that refuses opening files, making sockets and starting programs, and also
    /// bans new machine code.
    pub fn new() -> LinuxLockdown {
        LinuxLockdown {
            forbid_new_machine_code: true,
        }
    }

    /// Whether the child also bans new machine code (`prctl(PR_SET_MDWE)`, Linux 6.3). The ban
    /// cannot be lifted, and an engine that makes machine code at run time (SpiderMonkey with its
    /// JIT) cannot run under it, so it is on only where the engine allows it. Default: on.
    pub fn forbid_new_machine_code(mut self, forbid: bool) -> LinuxLockdown {
        self.forbid_new_machine_code = forbid;
        self
    }
}

impl Default for LinuxLockdown {
    fn default() -> LinuxLockdown {
        LinuxLockdown::new()
    }
}

impl Lockdown for LinuxLockdown {
    fn enter(&self, kind: ChildKind) -> io::Result<()> {
        CHILD_KIND.store(kind_code(kind), Ordering::Relaxed);
        if std::env::var_os(STACKS_VARIABLE).is_some_and(|value| value != "0") {
            prepare_stacks();
            WRITE_STACKS.store(true, Ordering::Relaxed);
        }
        install_handler()?;

        let machine_code = if self.forbid_new_machine_code {
            match ban_new_machine_code() {
                Ok(()) => "banned",
                Err(error) => {
                    eprintln!(
                        "preck-lockdown: {} {}: new machine code is NOT banned, because the kernel \
                         refused PR_SET_MDWE ({error}); it needs Linux 6.3",
                        kind.label(),
                        std::process::id()
                    );
                    "not banned (the kernel refused)"
                },
            }
        } else {
            "not banned (this engine makes machine code)"
        };

        for program in build_filters()? {
            apply_filter_all_threads(&program).map_err(|error| {
                io::Error::other(format!("the system call filter was refused: {error}"))
            })?;
        }
        eprintln!(
            "preck-lockdown: {} {}: open, socket and exec are refused with EPERM and logged; new \
             machine code is {machine_code}",
            kind.label(),
            std::process::id()
        );
        Ok(())
    }
}

fn kind_code(kind: ChildKind) -> u8 {
    match kind {
        ChildKind::Worker => 1,
        _ => 0,
    }
}

/// The system calls that the lockdown refuses, with the argument that names what was asked for.
fn refused_calls() -> Vec<c_long> {
    let mut calls = vec![
        libc::SYS_openat,
        libc::SYS_openat2,
        libc::SYS_open_by_handle_at,
        libc::SYS_open_tree,
        libc::SYS_io_uring_setup,
        libc::SYS_socket,
        libc::SYS_execve,
        libc::SYS_execveat,
    ];
    // The older calls that x86-64 still has and aarch64 never had.
    #[cfg(target_arch = "x86_64")]
    calls.extend([libc::SYS_open, libc::SYS_creat]);
    calls
}

/// The filters, which are applied one after the other. Where two give different answers to one
/// call, the kernel takes the stricter, and these never overlap.
fn build_filters() -> io::Result<Vec<BpfProgram>> {
    #[cfg(target_arch = "x86_64")]
    let arch = TargetArch::x86_64;
    #[cfg(target_arch = "aarch64")]
    let arch = TargetArch::aarch64;

    // The refused calls, which trap, so that the handler can say what was asked for.
    let rules: BTreeMap<i64, Vec<SeccompRule>> = refused_calls()
        .into_iter()
        // An empty list of rules matches every call to it.
        .map(|call| (call, Vec::new()))
        .collect();
    let refusing = SeccompFilter::new(rules, SeccompAction::Allow, SeccompAction::Trap, arch)
        .map_err(invalid)?;

    // `SIGSYS` keeps its handler. A library may reset the handlers of a process before it starts a
    // program: glibc's `posix_spawn`, which Rust's `Command` uses, does so in the child, and a
    // refused `execve` would then end that child with `SIGSYS` instead of an error and a line in
    // the log. A call that sets the action for `SIGSYS` is therefore answered with success and
    // does nothing. Asking what the action is (a null new action) works as before.
    let sets_sigsys = SeccompRule::new(vec![
        SeccompCondition::new(
            0,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::Eq,
            libc::SIGSYS as u64,
        )
        .map_err(invalid)?,
        // A new action, and no place for the old one: the call that glibc makes.
        SeccompCondition::new(1, SeccompCmpArgLen::Qword, SeccompCmpOp::Ne, 0).map_err(invalid)?,
        SeccompCondition::new(2, SeccompCmpArgLen::Qword, SeccompCmpOp::Eq, 0).map_err(invalid)?,
    ])
    .map_err(invalid)?;
    let keeping = SeccompFilter::new(
        BTreeMap::from([(libc::SYS_rt_sigaction, vec![sets_sigsys])]),
        SeccompAction::Allow,
        SeccompAction::Errno(0),
        arch,
    )
    .map_err(invalid)?;

    // `clone3` is answered with "not implemented", so that the C library starts its children
    // with `clone`, which it does when the kernel is older than `clone3`. A child that glibc
    // 2.41's `posix_spawn` starts with `clone3` was ended by `SIGSYS` at its first refused call
    // (`execve`) without running the handler, whatever the filter above did, which is what the
    // tests of this crate saw; started with `clone`, it gets the handler and an error. A thread
    // is started the same way, and glibc falls back to `clone` for it as well.
    let without_clone3 = SeccompFilter::new(
        BTreeMap::from([(libc::SYS_clone3, Vec::new())]),
        SeccompAction::Allow,
        SeccompAction::Errno(libc::ENOSYS as u32),
        arch,
    )
    .map_err(invalid)?;

    let mut programs = Vec::new();
    for filter in [refusing, keeping, without_clone3] {
        let program: BpfProgram = filter.try_into().map_err(invalid)?;
        programs.push(program);
    }
    Ok(programs)
}

/// An error of the filter's making, as an `io::Error`.
fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("the system call filter could not be made: {error}"))
}

fn ban_new_machine_code() -> io::Result<()> {
    // SAFETY: `prctl` with these arguments reads nothing from memory.
    let result = unsafe { libc::prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN, 0, 0, 0) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn install_handler() -> io::Result<()> {
    // SAFETY: `sigaction` is given a fully initialised structure, and the handler is an
    // `extern "C"` function with the signature that `SA_SIGINFO` asks for.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_refused as *const () as usize;
        action.sa_flags = libc::SA_SIGINFO;
        libc::sigemptyset(&mut action.sa_mask);
        if libc::sigaction(libc::SIGSYS, &action, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// The handler of `SIGSYS`: it runs on the thread that made a refused call, instead of the call.
///
/// Everything it does is safe in a signal handler: it reads registers, builds a line in a buffer
/// on the stack, and calls `write`, `getpid` and `process_vm_readv`, which the filter lets
/// through. It then sets the return value of the refused call to `-EPERM`.
extern "C" fn on_refused(_signal: c_int, _info: *mut libc::siginfo_t, context: *mut c_void) {
    // SAFETY: `context` is the `ucontext_t` that the kernel gave this handler, for a thread that
    // was stopped at a system call; its registers are those of that call.
    unsafe {
        let saved_errno = *libc::__errno_location();
        let call = Registers::read(context);
        if write_line(&call) && WRITE_STACKS.load(Ordering::Relaxed) {
            write_stack();
        }
        Registers::refuse(context);
        *libc::__errno_location() = saved_errno;
    }
}

/// What the refused call was, as its registers say.
struct Registers {
    number: c_long,
    first: u64,
    second: u64,
}

impl Registers {
    #[cfg(target_arch = "x86_64")]
    unsafe fn read(context: *mut c_void) -> Registers {
        // SAFETY: the caller's.
        let registers = unsafe { &(*(context as *mut libc::ucontext_t)).uc_mcontext.gregs };
        Registers {
            // The kernel restores `rax` to the call's number before it signals.
            number: registers[libc::REG_RAX as usize] as c_long,
            first: registers[libc::REG_RDI as usize] as u64,
            second: registers[libc::REG_RSI as usize] as u64,
        }
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn read(context: *mut c_void) -> Registers {
        // SAFETY: the caller's.
        let registers = unsafe { &(*(context as *mut libc::ucontext_t)).uc_mcontext.regs };
        Registers {
            number: registers[8] as c_long,
            first: registers[0],
            second: registers[1],
        }
    }

    /// Make the refused call return `-EPERM` when the handler returns.
    #[cfg(target_arch = "x86_64")]
    unsafe fn refuse(context: *mut c_void) {
        // SAFETY: the caller's.
        unsafe {
            (*(context as *mut libc::ucontext_t)).uc_mcontext.gregs[libc::REG_RAX as usize] =
                -(libc::EPERM as i64);
        }
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn refuse(context: *mut c_void) {
        // SAFETY: the caller's.
        unsafe {
            (*(context as *mut libc::ucontext_t)).uc_mcontext.regs[0] =
                -(libc::EPERM as i64) as u64;
        }
    }
}

/// A line that is built in a buffer of fixed size, with no allocation.
struct Line {
    bytes: [u8; LINE_CAPACITY],
    length: usize,
}

impl Line {
    fn new() -> Line {
        Line {
            bytes: [0; LINE_CAPACITY],
            length: 0,
        }
    }

    /// Add text. What does not fit is dropped; the last byte is kept for the newline.
    fn text(&mut self, text: &[u8]) {
        for &byte in text {
            if self.length < LINE_CAPACITY - 1 {
                self.bytes[self.length] = byte;
                self.length += 1;
            }
        }
    }

    fn number(&mut self, mut number: u64) {
        let mut digits = [0u8; 20];
        let mut start = digits.len();
        loop {
            start -= 1;
            digits[start] = b'0' + (number % 10) as u8;
            number /= 10;
            if number == 0 {
                break;
            }
        }
        self.text(&digits[start..]);
    }

    /// Add text that came from the child, so that it cannot add a line or an escape sequence to
    /// the log: anything that is not printable ASCII is written as `\xNN`, and `"` and `\` get a
    /// backslash before them.
    fn escaped(&mut self, text: &[u8]) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in text {
            match byte {
                b'"' | b'\\' => self.text(&[b'\\', byte]),
                0x20..=0x7e => self.text(&[byte]),
                _ => self.text(&[
                    b'\\',
                    b'x',
                    HEX[(byte >> 4) as usize],
                    HEX[(byte & 15) as usize],
                ]),
            }
        }
    }

    fn finish(&mut self) -> &[u8] {
        self.bytes[self.length] = b'\n';
        &self.bytes[..=self.length]
    }
}

/// Write the line about one refused call to standard error. Returns whether a line was written.
///
/// # Safety
///
/// Called only from the handler.
unsafe fn write_line(call: &Registers) -> bool {
    let count = REFUSALS.fetch_add(1, Ordering::Relaxed);
    if count > MAXIMUM_LINES {
        return false;
    }

    let mut line = Line::new();
    line.text(b"preck-lockdown: ");
    line.text(match CHILD_KIND.load(Ordering::Relaxed) {
        1 => b"worker process ",
        _ => b"content process ",
    });
    // SAFETY: `getpid` takes no arguments.
    line.number(unsafe { libc::getpid() } as u64);
    line.text(b": ");

    if count == MAXIMUM_LINES {
        line.text(b"that is enough: further refusals are counted but not written");
    } else {
        describe(&mut line, call);
        line.text(b" was refused (EPERM)");
    }

    let bytes = line.finish();
    // One write, so that lines of several threads do not mix. If it fails there is nowhere else
    // to say so.
    // SAFETY: `bytes` is a valid buffer of the length given.
    let _ = unsafe { libc::write(libc::STDERR_FILENO, bytes.as_ptr().cast(), bytes.len()) };
    count < MAXIMUM_LINES
}

/// The stack of the refused call, one frame to a line (`module(symbol+offset) [address]`),
/// written by glibc without allocating.
#[cfg(target_env = "gnu")]
fn write_stack() {
    let mut frames = [std::ptr::null_mut::<c_void>(); 40];
    // SAFETY: `frames` has room for the number of addresses asked for.
    unsafe {
        let count = libc::backtrace(frames.as_mut_ptr(), frames.len() as c_int);
        libc::backtrace_symbols_fd(frames.as_ptr(), count, libc::STDERR_FILENO);
    }
}

#[cfg(not(target_env = "gnu"))]
fn write_stack() {}

/// Make the first call of `backtrace` now, because it loads a library (`libgcc_s`), which opens a
/// file, which the lockdown refuses.
#[cfg(target_env = "gnu")]
fn prepare_stacks() {
    let mut frames = [std::ptr::null_mut::<c_void>(); 4];
    // SAFETY: as in `write_stack`.
    unsafe {
        libc::backtrace(frames.as_mut_ptr(), frames.len() as c_int);
    }
}

#[cfg(not(target_env = "gnu"))]
fn prepare_stacks() {}

/// Say what the call was: `openat("/etc/hosts")`, `socket(family AF_INET)`, `execve("/bin/ls")`.
fn describe(line: &mut Line, call: &Registers) {
    let number = call.number;
    let (name, path) = match number {
        n if n == libc::SYS_openat => ("openat", Some(call.second)),
        n if n == libc::SYS_openat2 => ("openat2", Some(call.second)),
        n if n == libc::SYS_execve => ("execve", Some(call.first)),
        n if n == libc::SYS_execveat => ("execveat", Some(call.second)),
        n if n == libc::SYS_open_tree => ("open_tree", Some(call.second)),
        _ => {
            #[cfg(target_arch = "x86_64")]
            if number == libc::SYS_open {
                return describe_path(line, "open", call.first);
            } else if number == libc::SYS_creat {
                return describe_path(line, "creat", call.first);
            }
            if number == libc::SYS_socket {
                line.text(b"socket(family ");
                describe_family(line, call.first as c_int);
                line.text(b")");
            } else if number == libc::SYS_open_by_handle_at {
                line.text(b"open_by_handle_at()");
            } else if number == libc::SYS_io_uring_setup {
                line.text(b"io_uring_setup()");
            } else {
                line.text(b"system call ");
                line.number(number as u64);
            }
            return;
        },
    };
    if let Some(address) = path {
        describe_path(line, name, address);
    }
}

fn describe_path(line: &mut Line, name: &str, address: u64) {
    line.text(name.as_bytes());
    line.text(b"(");
    let mut path = [0u8; PATH_CAPACITY];
    match read_own_memory(address, &mut path) {
        Some(read) => {
            line.text(b"\"");
            match path[..read].iter().position(|&byte| byte == 0) {
                Some(end) => line.escaped(&path[..end]),
                None => {
                    line.escaped(&path[..read]);
                    line.text(b"...");
                },
            }
            line.text(b"\"");
        },
        None => line.text(b"an unreadable path"),
    }
    line.text(b")");
}

/// Read up to `buffer.len()` bytes at `address` of this process, and say how many were read, or
/// `None` if none could be. A bad address is `EFAULT` here and not a fault in the handler.
fn read_own_memory(address: u64, buffer: &mut [u8]) -> Option<usize> {
    let local = libc::iovec {
        iov_base: buffer.as_mut_ptr().cast(),
        iov_len: buffer.len(),
    };
    let remote = libc::iovec {
        iov_base: address as usize as *mut c_void,
        iov_len: buffer.len(),
    };
    // SAFETY: both vectors are valid structures; the kernel checks the remote address.
    let read = unsafe { libc::process_vm_readv(libc::getpid(), &local, 1, &remote, 1, 0) };
    (read > 0).then_some(read as usize)
}

/// The name of an address family, or its number if it is not one of the common ones.
fn describe_family(line: &mut Line, family: c_int) {
    let name: &[u8] = match family {
        libc::AF_UNIX => b"AF_UNIX",
        libc::AF_INET => b"AF_INET",
        libc::AF_INET6 => b"AF_INET6",
        libc::AF_NETLINK => b"AF_NETLINK",
        libc::AF_PACKET => b"AF_PACKET",
        libc::AF_VSOCK => b"AF_VSOCK",
        other => {
            line.number(u64::from(other as u32));
            return;
        },
    };
    line.text(name);
}
