// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A mode of the Linux lockdown that writes down the system calls that an allow list would
//! refuse, and lets them go on (issue #935, `docs/design/process-lockdown-linux.md`, section 2.8).
//! It is how the list of a content process is measured and not guessed. **It is a developer's
//! tool: the module is in builds with debug assertions only**, so a release build has none of it.
//!
//! The child installs one more filter, after those of the lockdown, that answers with
//! `SECCOMP_RET_USER_NOTIF`, and sends the filter's listener to the process that started it. That
//! process writes a line for the call and answers "continue". A filter can only make the answer
//! stricter, and the kernel takes the strictest: what the lockdown refuses stays refused.
//!
//! The process that started the child reads what a child that may have been taken over says, so
//! it takes from it numbers and, of an open, the path; it keeps a bounded number of them and
//! writes a path with every byte that is not printable escaped. "Continue" is no boundary and is
//! not meant to be one.
//!
//! **The files** (issue #938): the lockdown lets every open to read through and the kernel's rule
//! over paths answers it, so nothing in the child sees a file that is refused. Every mode here
//! writes the path of an open whose file is not on the list. The mode `files` writes only those,
//! with the list of calls enforced; it is what `preck-headless smoke --sandbox` runs with.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::mem::{size_of, size_of_val};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::{env, io, thread};

use libc::{c_int, c_long, c_uint};
use seccompiler::{BpfProgram, SeccompAction, SeccompFilter};

use crate::allow_list::{self, Rules};
use crate::kind::ChildKind;
use crate::{call_names, linux};

/// Set in the environment of the first process, with `--sandbox`: `files`, `unlisted` or `all`.
pub(crate) const VARIABLE: &str = "PRECK_LOCKDOWN_LOG";

/// What the launcher tells the child: the number of its end of the channel for the listener, and
/// the mode, as `700:all`.
const CHANNEL_VARIABLE: &str = "PRECK_LOCKDOWN_LOG_CHANNEL";

/// Where the child's end of the channel is moved to, so that no descriptor that the process makes
/// by itself has the same number: the filter lets `sendmsg` on it through.
const CHANNEL_NUMBER: c_int = 700;

/// The most different calls that are written for one child.
const MAXIMUM_LINES: usize = 10_000;

const PREFIX: &str = "preck-lockdown-log:";

/// What the line of an open goes on with, before the path. `preck-headless` looks for these words
/// (`preck/headless/src/shell.rs`).
const FILE_NOT_LISTED: &str = "opened a file that is not listed:";

/// The most bytes of a path that are read.
const PATH_CAPACITY: usize = 512;

/// Which calls of a locked-down child are written down. Each is written once for each process and
/// each set of the arguments that matter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogCalls {
    /// The opens of files that are not on the list of paths; the list of calls is enforced.
    Files,
    /// Those that are not on the list.
    Unlisted,
    /// Every call, listed or not: to find entries that nothing uses.
    All,
}

impl LogCalls {
    fn name(self) -> &'static str {
        match self {
            LogCalls::Files => "files",
            LogCalls::Unlisted => "unlisted",
            LogCalls::All => "all",
        }
    }

    pub(crate) fn parse(value: &OsStr) -> io::Result<LogCalls> {
        match value.to_str() {
            Some("files") => Ok(LogCalls::Files),
            Some("unlisted") => Ok(LogCalls::Unlisted),
            Some("all") => Ok(LogCalls::All),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{VARIABLE} is {value:?}; it can be \"files\", \"unlisted\" or \"all\""),
            )),
        }
    }

    pub(crate) fn from_environment() -> io::Result<Option<LogCalls>> {
        env::var_os(VARIABLE)
            .map(|value| LogCalls::parse(&value))
            .transpose()
    }
}

fn check(result: c_long) -> io::Result<c_long> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

/// The room for the control message that carries one descriptor, aligned as a `cmsghdr` is.
type Control = [u64; 4];

// The launcher's side.

/// In the launcher, before the child is started: make the channel on which the child sends the
/// listener, give the child its end, and start the thread that reads and writes to `output`.
pub(crate) fn prepare(
    kind: ChildKind,
    calls: LogCalls,
    command: &mut Command,
    output: OwnedFd,
) -> io::Result<()> {
    let mut pair = [0 as c_int; 2];
    // `SOCK_SEQPACKET`, which the lockdown keeps when it drops the other descriptors.
    // SAFETY: `pair` has room for the two descriptors.
    check(c_long::from(unsafe {
        libc::socketpair(
            libc::AF_UNIX,
            libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
            0,
            pair.as_mut_ptr(),
        )
    }))?;
    // SAFETY: both were just made here and have no other owner.
    let (ours, theirs) = unsafe { (OwnedFd::from_raw_fd(pair[0]), OwnedFd::from_raw_fd(pair[1])) };
    command.env(
        CHANNEL_VARIABLE,
        format!("{}:{}", theirs.as_raw_fd(), calls.name()),
    );
    // The command owns the child's end: when it is dropped, a child that never sent anything
    // leaves the thread at the end of the channel.
    // SAFETY: the closure calls only `fcntl`, which is async-signal-safe.
    unsafe {
        command.pre_exec(move || {
            check(c_long::from(libc::fcntl(
                theirs.as_raw_fd(),
                libc::F_SETFD,
                0,
            )))?;
            Ok(())
        });
    }
    thread::Builder::new()
        .name("LockdownLog".to_owned())
        .spawn(move || {
            if let Err(error) = serve(kind, calls, &ours, &output) {
                write_line(&output, &format!("{PREFIX} the log ended: {error}"));
            }
        })?;
    Ok(())
}

/// One `write`, so that lines of several processes do not mix.
fn write_line(output: &OwnedFd, line: &str) {
    let line = format!("{line}\n");
    // SAFETY: the buffer is valid for the length given. If it fails there is nowhere to say so.
    let _ = unsafe { libc::write(output.as_raw_fd(), line.as_ptr().cast(), line.len()) };
}

/// Receive the child's process number and listener, or `None` if the child ended without them.
fn receive_listener(channel: &OwnedFd) -> io::Result<Option<(u32, OwnedFd)>> {
    let mut pid = [0u8; 4];
    let mut part = libc::iovec {
        iov_base: pid.as_mut_ptr().cast(),
        iov_len: pid.len(),
    };
    let mut control: Control = [0; 4];
    // SAFETY: an all-zero `msghdr` is valid; the pointers put into it outlive the call.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut part;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = size_of_val(&control) as _;
        let read = loop {
            let read = libc::recvmsg(channel.as_raw_fd(), &mut message, libc::MSG_CMSG_CLOEXEC);
            if read >= 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                break read;
            }
        };
        check(read as c_long)?;
        if read == 0 {
            return Ok(None);
        }
        let header = libc::CMSG_FIRSTHDR(&message);
        if header.is_null() ||
            (*header).cmsg_level != libc::SOL_SOCKET ||
            (*header).cmsg_type != libc::SCM_RIGHTS
        {
            return Err(io::Error::other("the child sent no listener"));
        }
        let listener = std::ptr::read_unaligned(libc::CMSG_DATA(header).cast::<c_int>());
        Ok(Some((
            u32::from_ne_bytes(pid),
            OwnedFd::from_raw_fd(listener),
        )))
    }
}

/// Read the child's calls, write them down and let each go on, until no process is left under
/// the filter.
fn serve(kind: ChildKind, calls: LogCalls, channel: &OwnedFd, output: &OwnedFd) -> io::Result<()> {
    let Some((pid, listener)) = receive_listener(channel)? else {
        return Ok(());
    };
    let who = format!("{PREFIX} {} {pid}:", kind.label());
    write_line(
        output,
        &match calls {
            LogCalls::Files => format!("{who} opens of files that are not listed are written"),
            LogCalls::Unlisted => format!("{who} calls that are not on the list are written"),
            LogCalls::All => format!("{who} every call is written"),
        },
    );

    // The kernel says how large its structures are; a newer one may have more than `libc`'s.
    let mut sizes: libc::seccomp_notif_sizes = unsafe { std::mem::zeroed() };
    // SAFETY: `sizes` is the structure that this operation fills.
    check(unsafe {
        libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_GET_NOTIF_SIZES,
            0,
            &raw mut sizes,
        )
    })?;
    let size = usize::from(sizes.seccomp_notif).max(size_of::<libc::seccomp_notif>());
    let mut buffer = vec![0u64; size.div_ceil(8)];

    let mut written = HashSet::new();
    loop {
        let mut wait = libc::pollfd {
            fd: listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one `pollfd`.
        if unsafe { libc::poll(&mut wait, 1, -1) } < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if wait.revents & libc::POLLIN == 0 {
            // Hung up: every process that had the filter has ended.
            return Ok(());
        }
        buffer.fill(0);
        // SAFETY: the buffer is zeroed and as large as the kernel's structure.
        if unsafe {
            libc::ioctl(
                listener.as_raw_fd(),
                libc::SECCOMP_IOCTL_NOTIF_RECV,
                buffer.as_mut_ptr(),
            )
        } < 0
        {
            let error = io::Error::last_os_error();
            // `ENOENT`: the thread was killed before its call was read.
            if matches!(error.raw_os_error(), Some(libc::ENOENT | libc::EINTR)) {
                continue;
            }
            return Err(error);
        }
        // SAFETY: the kernel filled the start of the buffer, which is aligned for it.
        let notice = unsafe { &*buffer.as_ptr().cast::<libc::seccomp_notif>() };
        let number = i64::from(notice.data.nr);
        if let Some(address) = path_argument(number, &notice.data.args) {
            // The thread waits for the answer below, so its memory is there to be read.
            let path = read_path(notice.pid, address);
            if let Some(line) = line_for_file(&mut written, &who, number, path.as_deref()) {
                write_line(output, &line);
            }
        }
        // With `files` nothing is asked about but opens, and with `unlisted` an open is asked
        // about for its path alone.
        let listed_open =
            calls != LogCalls::All && path_argument(number, &notice.data.args).is_some();
        if !listed_open {
            let arguments = arguments_that_matter(number, &notice.data.args, pid);
            if let Some(line) = line_for(&mut written, &who, calls, number, arguments) {
                write_line(output, &line);
            }
        }
        let mut answer = libc::seccomp_notif_resp {
            id: notice.id,
            val: 0,
            error: 0,
            flags: libc::SECCOMP_USER_NOTIF_FLAG_CONTINUE as u32,
        };
        // SAFETY: `answer` is the structure that this operation reads. It fails when the
        // thread has gone meanwhile, and then there is nothing to answer.
        unsafe {
            libc::ioctl(
                listener.as_raw_fd(),
                libc::SECCOMP_IOCTL_NOTIF_SEND,
                &mut answer,
            )
        };
    }
}

/// The argument of `open` or `openat` that holds the path, for those two.
fn path_argument(number: i64, arguments: &[u64; 6]) -> Option<u64> {
    match number {
        libc::SYS_openat => Some(arguments[1]),
        #[cfg(target_arch = "x86_64")]
        libc::SYS_open => Some(arguments[0]),
        _ => None,
    }
}

/// The path at `address` of the thread `thread`, without its NUL, or `None` if it cannot be read
/// or is longer than [`PATH_CAPACITY`]. Read up to the end of each page, so that a path just below
/// memory that is not mapped is read too.
fn read_path(thread: u32, address: u64) -> Option<Vec<u8>> {
    let mut path = Vec::new();
    let mut next = address;
    while path.len() < PATH_CAPACITY {
        let mut part = [0u8; 256];
        let length = part.len().min((4096 - next % 4096) as usize);
        let local = libc::iovec {
            iov_base: part.as_mut_ptr().cast(),
            iov_len: length,
        };
        let remote = libc::iovec {
            iov_base: next as usize as *mut libc::c_void,
            iov_len: length,
        };
        // SAFETY: the local vector is a buffer of this function; the kernel checks the remote one.
        let read =
            unsafe { libc::process_vm_readv(thread as libc::pid_t, &local, 1, &remote, 1, 0) };
        if read <= 0 {
            return None;
        }
        let read = &part[..read as usize];
        if let Some(end) = read.iter().position(|&byte| byte == 0) {
            path.extend_from_slice(&read[..end]);
            return Some(path);
        }
        path.extend_from_slice(read);
        next = next.checked_add(read.len() as u64)?;
    }
    None
}

/// The line to write for an open of `path`, or `None` if the file is on the list, or the line has
/// been written for this child before, or enough has been.
fn line_for_file(
    written: &mut HashSet<(i64, String)>,
    who: &str,
    number: i64,
    path: Option<&[u8]>,
) -> Option<String> {
    let text = match path {
        Some(path)
            if linux::is_machine_information(path) || linux::is_a_refused_thread_stat(path) =>
        {
            return None;
        },
        Some(path) => {
            let mut line = linux::Line::new();
            line.text(b"\"");
            line.escaped(path);
            line.text(b"\"");
            let text = line.finish();
            String::from_utf8_lossy(&text[..text.len() - 1]).into_owned()
        },
        None => "a path that could not be read".to_owned(),
    };
    if written.len() >= MAXIMUM_LINES || !written.insert((number, text.clone())) {
        return None;
    }
    Some(format!("{who} {FILE_NOT_LISTED} {text}"))
}

/// The line to write for a call, or `None` if it has been written for this child before, or
/// enough has been.
fn line_for(
    written: &mut HashSet<(i64, String)>,
    who: &str,
    calls: LogCalls,
    number: i64,
    arguments: String,
) -> Option<String> {
    if written.len() > MAXIMUM_LINES || !written.insert((number, arguments.clone())) {
        return None;
    }
    if written.len() > MAXIMUM_LINES {
        return Some(format!(
            "{who} that is enough: further calls are not written"
        ));
    }
    let call = match call_names::NAMES.iter().find(|known| known.0 == number) {
        Some((_, name)) => format!("{name}({arguments})"),
        None => format!("system call {number}({arguments})"),
    };
    Some(match calls {
        LogCalls::Files | LogCalls::Unlisted => format!("{who} {call} is not on the list"),
        LogCalls::All => format!("{who} {call} was called"),
    })
}

/// The arguments of a call that an allow list would look at: flags, commands, families. No
/// address and no descriptor's number, so that one kind of call is one line.
fn arguments_that_matter(number: i64, arguments: &[u64; 6], own: u32) -> String {
    let named: &[(&str, usize)] = match number {
        libc::SYS_clone => &[("flags", 0)],
        libc::SYS_unshare => &[("flags", 0)],
        libc::SYS_setns => &[("type", 1)],
        libc::SYS_socket | libc::SYS_socketpair => &[("family", 0), ("type", 1), ("protocol", 2)],
        libc::SYS_getsockopt | libc::SYS_setsockopt => &[("level", 1), ("name", 2)],
        libc::SYS_ioctl => &[("request", 1)],
        libc::SYS_fcntl => &[("command", 1)],
        libc::SYS_prctl => &[("option", 0)],
        libc::SYS_seccomp => &[("operation", 0)],
        libc::SYS_futex => &[("operation", 1)],
        libc::SYS_madvise => &[("advice", 2)],
        libc::SYS_mmap => &[("prot", 2), ("flags", 3)],
        libc::SYS_mprotect => &[("prot", 2)],
        libc::SYS_memfd_create => &[("flags", 1)],
        libc::SYS_fallocate => &[("mode", 1)],
        libc::SYS_openat => &[("flags", 2)],
        #[cfg(target_arch = "x86_64")]
        libc::SYS_open => &[("flags", 1)],
        libc::SYS_kill => &[("pid", 0), ("signal", 1)],
        libc::SYS_tgkill => &[("pid", 0), ("signal", 2)],
        libc::SYS_prlimit64 => &[("pid", 0), ("resource", 1), ("new", 2)],
        libc::SYS_process_vm_readv | libc::SYS_process_vm_writev => &[("pid", 0)],
        _ => &[],
    };
    named
        .iter()
        .map(|&(name, index)| {
            let value = arguments[index];
            match name {
                // Which process it is differs from run to run; whose it is does not.
                "pid" if value as u32 == own => "pid=own".to_owned(),
                "pid" if value as u32 == 0 => "pid=0".to_owned(),
                "pid" => "pid=other".to_owned(),
                // An address: what counts is whether there is one, so whether a limit is set.
                "new" if value == 0 => "new=none".to_owned(),
                "new" => "new=set".to_owned(),
                // The kernel reads these as 32 bits; the rest of the register is anything.
                "family" | "type" | "protocol" | "level" | "name" | "request" | "command" |
                "option" | "operation" | "signal" | "resource" => {
                    format!("{name}={:#x}", value as u32)
                },
                _ => format!("{name}={value:#x}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// The child's side.

/// The child's end of the channel and what it was asked to write.
pub(crate) struct Channel {
    socket: OwnedFd,
    calls: LogCalls,
}

impl Channel {
    /// Whether the list of calls is enforced beside what is written.
    pub(crate) fn enforces(&self) -> bool {
        self.calls == LogCalls::Files
    }

    /// What the launcher prepared for this child, or `None` if it did not ask for the log.
    pub(crate) fn from_environment() -> io::Result<Option<Channel>> {
        let Some(value) = env::var_os(CHANNEL_VARIABLE) else {
            return Ok(None);
        };
        let (number, calls) = value
            .to_str()
            .and_then(|value| value.split_once(':'))
            .and_then(|(number, calls)| {
                Some((
                    number.parse::<RawFd>().ok()?,
                    LogCalls::parse(OsStr::new(calls)).ok()?,
                ))
            })
            .ok_or_else(|| io::Error::other(format!("{CHANNEL_VARIABLE} cannot be read")))?;
        // A limit on descriptors below the number: the one that it has will do.
        // SAFETY: `fcntl` takes numbers; one that is not open is an error.
        let high = unsafe { libc::fcntl(number, libc::F_DUPFD_CLOEXEC, CHANNEL_NUMBER) };
        let number = if high < 0 {
            check(c_long::from(unsafe { libc::fcntl(number, libc::F_GETFD) }))?;
            number
        } else {
            // SAFETY: the launcher gave this process the descriptor, and it has no other owner.
            unsafe { libc::close(number) };
            high
        };
        // SAFETY: as above.
        let socket = unsafe { OwnedFd::from_raw_fd(number) };
        Ok(Some(Channel { socket, calls }))
    }

    /// Install the filter and send its listener to the launcher. To be called when every other
    /// filter is on (with `files`, before the list, which lets no filter be installed), by the only thread of the process: the filter is not put on other threads.
    /// That there is no other is checked earlier in the lockdown, by
    /// [`crate::media_lockdown::hold_paths`], which fails the start of a process that has one.
    pub(crate) fn start(self, listed: Rules) -> io::Result<()> {
        let program = filter(self.calls, listed, self.socket.as_raw_fd())?;
        // The message is made before the filter is installed: from then until the launcher has
        // the listener, a call that the filter does not let through would wait for ever, and an
        // allocation can be such a call.
        // SAFETY: `getpid` takes no arguments.
        let mut pid = (unsafe { libc::getpid() } as u32).to_ne_bytes();
        let mut part = libc::iovec {
            iov_base: pid.as_mut_ptr().cast(),
            iov_len: pid.len(),
        };
        let mut control: Control = [0; 4];
        // SAFETY: an all-zero `msghdr` is valid; what it points to outlives its use, and the
        // control buffer has room for one descriptor.
        let (message, place) = unsafe {
            let mut message: libc::msghdr = std::mem::zeroed();
            message.msg_iov = &mut part;
            message.msg_iovlen = 1;
            message.msg_control = control.as_mut_ptr().cast();
            message.msg_controllen = libc::CMSG_SPACE(size_of::<c_int>() as c_uint) as _;
            let header = libc::CMSG_FIRSTHDR(&message);
            (*header).cmsg_level = libc::SOL_SOCKET;
            (*header).cmsg_type = libc::SCM_RIGHTS;
            (*header).cmsg_len = libc::CMSG_LEN(size_of::<c_int>() as c_uint) as _;
            (message, libc::CMSG_DATA(header).cast::<c_int>())
        };

        let listener = install(&program)?;
        // SAFETY: `place` is in `control`, and `message` is complete.
        let sent = unsafe {
            std::ptr::write_unaligned(place, listener.as_raw_fd());
            libc::sendmsg(self.socket.as_raw_fd(), &message, libc::MSG_NOSIGNAL)
        };
        if sent < 0 {
            let error = io::Error::last_os_error();
            // Without a reader every call that the filter asks about waits for ever. With the
            // listener closed it fails instead, and so the start fails. With `all` the `close`
            // is itself asked about, so the child hangs until it is killed. `sendmsg` fails
            // here only if the launcher's thread has already gone.
            drop(listener);
            return Err(error);
        }
        Ok(())
    }
}

/// The filter: "ask the launcher" for every call that is not to be let through unseen.
fn filter(calls: LogCalls, listed: Rules, channel: RawFd) -> io::Result<BpfProgram> {
    // The opens, for their paths: every one of them is on the list of calls.
    let mut opens: Rules = BTreeMap::from([(libc::SYS_openat, Vec::new())]);
    #[cfg(target_arch = "x86_64")]
    opens.insert(libc::SYS_open, Vec::new());
    let (rules, otherwise, matching) = match calls {
        LogCalls::Files => (opens, SeccompAction::Allow, SeccompAction::Trace(0)),
        LogCalls::Unlisted => {
            // The list holds every `clone`, because the filter of `allow_list::threads_only`
            // beside it answers all but a thread's. What that one answers is written here.
            let thread = libc::CLONE_THREAD as u64;
            let namespaces = allow_list::NAMESPACE_FLAGS
                .iter()
                .fold(0, |all, &flag| all | flag as u64);
            let mut listed = listed;
            listed.insert(
                libc::SYS_clone,
                vec![allow_list::rule(vec![allow_list::masked(
                    0,
                    thread | namespaces,
                    thread,
                )?])?],
            );
            for open in opens.keys() {
                listed.remove(open);
            }
            (listed, SeccompAction::Trace(0), SeccompAction::Allow)
        },
        // Only the message that brings the listener to its reader, which cannot be asked about.
        LogCalls::All => (
            BTreeMap::from([(
                libc::SYS_sendmsg,
                vec![allow_list::rule(vec![allow_list::equals(
                    0,
                    channel as u64,
                )?])?],
            )]),
            SeccompAction::Trace(0),
            SeccompAction::Allow,
        ),
    };
    // `seccompiler` has no "ask" answer: `Trace` stands for it and is replaced.
    let mut program: BpfProgram =
        SeccompFilter::new(rules, otherwise, matching, linux::ARCHITECTURE)
            .map_err(linux::invalid)?
            .try_into()
            .map_err(linux::invalid)?;
    for instruction in &mut program {
        if instruction.code == (libc::BPF_RET | libc::BPF_K) as u16 &&
            instruction.k == libc::SECCOMP_RET_TRACE
        {
            instruction.k = libc::SECCOMP_RET_USER_NOTIF;
        }
    }
    Ok(program)
}

/// Install `program` on this thread, and return its listener.
fn install(program: &BpfProgram) -> io::Result<OwnedFd> {
    let program = libc::sock_fprog {
        len: program.len() as u16,
        // `seccompiler`'s instruction is the kernel's `struct sock_filter`, as `libc`'s is.
        filter: program.as_ptr().cast_mut().cast(),
    };
    let install = |flags: libc::c_ulong| {
        // SAFETY: `program` points to the instructions, which outlive the call.
        check(unsafe {
            libc::syscall(
                libc::SYS_seccomp,
                libc::SECCOMP_SET_MODE_FILTER,
                flags,
                &raw const program,
            )
        })
    };
    // With the second flag a signal that is not fatal does not interrupt a call that waits for
    // its answer (Linux 5.19); without it the call starts again, which changes what it returns
    // for some.
    let listener = install(
        libc::SECCOMP_FILTER_FLAG_NEW_LISTENER | libc::SECCOMP_FILTER_FLAG_WAIT_KILLABLE_RECV,
    )
    .or_else(|error| match error.raw_os_error() {
        Some(libc::EINVAL) => install(libc::SECCOMP_FILTER_FLAG_NEW_LISTENER),
        _ => Err(error),
    })
    .map_err(|error| {
        io::Error::other(format!(
            "the filter that {VARIABLE} asks for was refused: {error}"
        ))
    })?;
    // SAFETY: the kernel has just made the descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(listener as RawFd) })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{LogCalls, MAXIMUM_LINES, arguments_that_matter, line_for, line_for_file};
    use crate::allow_list;

    #[test]
    fn the_refused_stat_file_of_a_thread_is_not_written_and_its_mount_table_is() {
        let mut written = Default::default();
        let mut line = |path: &[u8]| {
            line_for_file(
                &mut written,
                "content process 7:",
                libc::SYS_openat,
                Some(path),
            )
        };
        assert_eq!(line(b"/proc/self/task/12/stat"), None);
        assert!(line(b"/proc/self/task/12/mountinfo").is_some());
    }

    /// The lockdown answers `clone3` with an error code before this mode can see it, so no
    /// log shows it. It stays on the list: without its entry a list that traps would trap it,
    /// which goes before an error code, and no thread could be made.
    #[test]
    fn clone3_is_on_the_list_though_no_log_shows_it() {
        let listed = allow_list::content_rules(false).unwrap();
        assert!(listed.contains_key(&libc::SYS_clone3));
    }

    #[test]
    fn a_new_limit_is_told_from_reading_one_and_its_address_is_not_written() {
        for (new, said) in [(0, "none"), (0x7fff_0000_1000, "set")] {
            assert_eq!(
                arguments_that_matter(libc::SYS_prlimit64, &[0, 7, new, 0x1000, 0, 0], 7),
                format!("pid=0, resource=0x7, new={said}")
            );
        }
    }

    #[test]
    fn a_call_is_written_once_for_each_set_of_arguments_and_not_without_end() {
        let mut written = HashSet::new();
        let mut line = |number, arguments: &str| {
            line_for(
                &mut written,
                "who:",
                LogCalls::Unlisted,
                number,
                arguments.to_owned(),
            )
        };
        assert_eq!(
            line(libc::SYS_read, "a=1").as_deref(),
            Some("who: read(a=1) is not on the list")
        );
        assert_eq!(line(libc::SYS_read, "a=1"), None);
        assert!(line(libc::SYS_read, "a=2").is_some());
        assert_eq!(
            line(9999, "").as_deref(),
            Some("who: system call 9999() is not on the list")
        );
        for number in 3..MAXIMUM_LINES {
            assert!(line(libc::SYS_read, &number.to_string()).is_some());
        }
        assert_eq!(
            line(libc::SYS_read, "over").as_deref(),
            Some("who: that is enough: further calls are not written")
        );
        assert_eq!(line(libc::SYS_read, "further"), None);
    }

    #[test]
    fn no_address_and_no_process_number_is_in_the_arguments() {
        let arguments = [7, 0x5401, 0x7fff_0000_1000, 3, 4, 5];
        assert_eq!(
            arguments_that_matter(libc::SYS_ioctl, &arguments, 7),
            "request=0x5401"
        );
        assert_eq!(arguments_that_matter(libc::SYS_read, &arguments, 7), "");
        for (first, said) in [(7, "own"), (0, "0"), (8, "other")] {
            assert_eq!(
                arguments_that_matter(libc::SYS_kill, &[first, 9, 0, 0, 0, 0], 7),
                format!("pid={said}, signal=0x9")
            );
        }
        // The upper half of an argument that the kernel reads as 32 bits is left out.
        assert_eq!(
            arguments_that_matter(libc::SYS_prctl, &[0xabcd_0000_0003, 0, 0, 0, 0, 0], 7),
            "option=0x3"
        );
    }

    #[test]
    fn a_value_that_names_no_mode_is_an_error() {
        assert_eq!(
            LogCalls::parse("unlisted".as_ref()).unwrap(),
            LogCalls::Unlisted
        );
        assert_eq!(LogCalls::parse("all".as_ref()).unwrap(), LogCalls::All);
        for value in ["", "0", "1", "ALL", "unlisted "] {
            assert!(LogCalls::parse(value.as_ref()).is_err(), "{value:?}");
        }
    }
}
