// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The child that the tests of the media process's lockdown start (issue #460): it enters the
//! lockdown, tries what the table of section 8.3 of
//! `docs/design/process-broker/454-media-process.md` allows and refuses, and reports what each call returned. On a system with no such lockdown it does
//! nothing.

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod descriptors;
mod media_probe;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use std::ffi::CString;
    use std::io::{self, Read};
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixStream};
    use std::process::exit;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use ipc_channel::ipc::IpcSharedMemory;
    use preck_process::{
        CONTENT_PROCESS_ARGUMENT, ChildKind, Lockdown, MediaLockdown, enter_with,
        hold_media_paths_only,
    };
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule, apply_filter,
    };

    use crate::media_probe::{
        BEFORE_VARIABLE, FLOOD_DESCRIPTORS, HOLD_THREADS_ARGUMENT, ThreadStack, Tries,
    };

    /// The lockdown with something done before it, as the test asks.
    struct Hook {
        before: String,
    }

    impl Lockdown for Hook {
        fn enter(&self, kind: ChildKind) -> io::Result<()> {
            // The test holds a descriptor of `/` that it would pass on to its programs.
            // SAFETY: `fcntl` takes numbers only.
            if unsafe { libc::fcntl(101, libc::F_GETFD) } >= 0 {
                return Err(io::Error::other(
                    "a descriptor of the launcher's was inherited",
                ));
            }
            for what in self.before.split(',') {
                match what {
                    // As on a system that refuses a user namespace, or has no Landlock.
                    "no-namespace" => refuse(libc::SYS_unshare),
                    "no-landlock" => refuse(libc::SYS_landlock_create_ruleset),
                    "old-kernel" => refuse_the_noexec_seal(),
                    // A descriptor of `/`, as a program might hold one.
                    "hold-root" => {
                        // SAFETY: a NUL-terminated path.
                        let root = unsafe { libc::open(c"/".as_ptr(), libc::O_RDONLY) };
                        assert!(root >= 0);
                        // SAFETY: `root` is open; 100 is a number that nothing else uses.
                        assert_eq!(unsafe { libc::dup2(root, 100) }, 100);
                    },
                    "thread" => {
                        std::thread::spawn(std::thread::park);
                    },
                    _ => {},
                }
            }
            if self.before.contains("paths-only") {
                hold_media_paths_only()
            } else {
                // The lockdown as the launcher was told of it: `prepare` wrote it into the
                // environment.
                MediaLockdown::new().enter(kind)
            }
        }
    }

    /// Make one system call answer `EPERM` from here on.
    fn refuse(call: libc::c_long) {
        answer(call, Vec::new(), libc::EPERM);
    }

    /// Answer `memfd_create` with `MFD_NOEXEC_SEAL` as a kernel before Linux 6.3 does, which
    /// does not know the flag.
    fn refuse_the_noexec_seal() {
        let flag = libc::MFD_NOEXEC_SEAL as u64;
        let with_the_flag = SeccompCondition::new(
            1,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::MaskedEq(flag),
            flag,
        )
        .expect("a condition");
        answer(
            libc::SYS_memfd_create,
            vec![SeccompRule::new(vec![with_the_flag]).expect("a rule")],
            libc::EINVAL,
        );
    }

    /// Make `call`, where `rules` match (always, with none), answer `error` from here on.
    fn answer(call: libc::c_long, rules: Vec<SeccompRule>, error: libc::c_int) {
        #[cfg(target_arch = "x86_64")]
        let architecture = seccompiler::TargetArch::x86_64;
        #[cfg(target_arch = "aarch64")]
        let architecture = seccompiler::TargetArch::aarch64;
        let filter = SeccompFilter::new(
            [(call, rules)].into_iter().collect(),
            SeccompAction::Allow,
            SeccompAction::Errno(error as u32),
            architecture,
        )
        .expect("a filter");
        let program: BpfProgram = filter.try_into().expect("a program");
        apply_filter(&program).expect("the filter is applied");
    }

    fn said(error: io::Error) -> String {
        match error.raw_os_error() {
            Some(libc::EPERM) => "EPERM".to_owned(),
            Some(libc::EACCES) => "EACCES".to_owned(),
            Some(libc::ENOENT) => "ENOENT".to_owned(),
            Some(libc::EROFS) => "EROFS".to_owned(),
            Some(libc::ENOMEM) => "ENOMEM".to_owned(),
            Some(libc::EAGAIN) => "EAGAIN".to_owned(),
            Some(libc::ECONNREFUSED) => "ECONNREFUSED".to_owned(),
            Some(libc::EBADF) => "EBADF".to_owned(),
            Some(libc::ENOTDIR) => "ENOTDIR".to_owned(),
            _ => error.to_string(),
        }
    }

    fn call(result: libc::c_long) -> io::Result<()> {
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Call, and close what came back.
    fn descriptor(result: libc::c_int) -> io::Result<()> {
        call(result.into())?;
        // SAFETY: the descriptor was just made by the caller.
        unsafe { libc::close(result) };
        Ok(())
    }

    fn open(path: &str, flags: libc::c_int) -> io::Result<()> {
        let path = CString::new(path).expect("no NUL");
        // SAFETY: a NUL-terminated path.
        descriptor(unsafe { libc::open(path.as_ptr(), flags, 0o600) })
    }

    fn map(length: usize, protection: libc::c_int) -> io::Result<*mut libc::c_void> {
        // SAFETY: an anonymous mapping.
        let address = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                protection,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
                -1,
                0,
            )
        };
        if address == libc::MAP_FAILED {
            Err(io::Error::last_os_error())
        } else {
            Ok(address)
        }
    }

    struct Report(Vec<String>);

    impl Report {
        fn add(&mut self, name: &str, result: io::Result<()>) {
            let result = result.map_or_else(said, |()| "ok".to_owned());
            self.0.push(format!("{name}: {result}"));
        }
    }

    fn files(report: &mut Report, directory: &str) {
        let listed = format!("{directory}/listed/file");
        let mut text = String::new();
        let read = std::fs::File::open(&listed).and_then(|mut file| file.read_to_string(&mut text));
        report.add("read listed", read.map(|_| ()));
        report.0.push(format!("listed holds: {text}"));
        report.add(
            "read through a link",
            open(&format!("{directory}/way/file"), libc::O_RDONLY),
        );
        report.add(
            "list the listed directory",
            std::fs::read_dir(format!("{directory}/listed")).map(|_| ()),
        );
        report.add(
            "read unlisted",
            open(&format!("{directory}/unlisted/file"), libc::O_RDONLY),
        );
        report.add("read /etc/passwd", open("/etc/passwd", libc::O_RDONLY));
        report.add(
            "read /proc/self/environ",
            open("/proc/self/environ", libc::O_RDONLY),
        );
        report.add("read /proc/stat", open("/proc/stat", libc::O_RDONLY));
        report.add("read /dev/null", open("/dev/null", libc::O_RDONLY));
        report.add("read /dev/urandom", open("/dev/urandom", libc::O_RDONLY));
        report.add("read /dev/dri", open("/dev/dri", libc::O_RDONLY));
        report.add("read /dev/snd", open("/dev/snd", libc::O_RDONLY));
        let registry = format!("{directory}/registry");
        report.add("read the registry", open(&registry, libc::O_RDONLY));
        report.add("write the registry", open(&registry, libc::O_WRONLY));

        for (name, flags) in [
            ("write listed", libc::O_WRONLY),
            ("read and write listed", libc::O_RDWR),
            ("truncate on open", libc::O_RDONLY | libc::O_TRUNC),
        ] {
            report.add(name, open(&listed, flags));
        }
        // `open` itself, which the C library does not use: it calls `openat`.
        #[cfg(target_arch = "x86_64")]
        {
            let path = CString::new(listed.as_str()).expect("no NUL");
            // SAFETY: a NUL-terminated path.
            let made = unsafe { libc::syscall(libc::SYS_open, path.as_ptr(), libc::O_WRONLY) };
            report.add("write by open", descriptor(made as libc::c_int));
        }
        report.add(
            "create",
            open(
                &format!("{directory}/listed/new"),
                libc::O_WRONLY | libc::O_CREAT,
            ),
        );
        report.add(
            "create for reading",
            open(
                &format!("{directory}/listed/new"),
                libc::O_RDONLY | libc::O_CREAT,
            ),
        );
        report.add(
            "unnamed file",
            open(
                &format!("{directory}/listed"),
                libc::O_WRONLY | libc::O_TMPFILE,
            ),
        );
        report.add(
            "mkdir",
            std::fs::create_dir(format!("{directory}/listed/new-directory")),
        );
        report.add("unlink", std::fs::remove_file(&listed));
        report.add(
            "rename",
            std::fs::rename(&listed, format!("{directory}/listed/other")),
        );
        let path = CString::new(listed).expect("no NUL");
        // SAFETY: a NUL-terminated path.
        report.add(
            "truncate",
            call(unsafe { libc::truncate(path.as_ptr(), 0) }.into()),
        );
    }

    fn programs(report: &mut Report, directory: &str) {
        let program = format!("{directory}/listed/program");
        report.add(
            "execve",
            match std::process::Command::new(&program).status() {
                Ok(_) => Ok(()),
                Err(error) => Err(error),
            },
        );
        let path = CString::new(program).expect("no NUL");
        let arguments = [path.as_ptr(), std::ptr::null()];
        // SAFETY: the path and the arguments, which end with a null, outlive the call.
        report.add(
            "execv",
            call(unsafe { libc::execv(path.as_ptr(), arguments.as_ptr()) }.into()),
        );
        // SAFETY: the copy, if one is made, leaves at once.
        let forked = unsafe { libc::fork() };
        if forked == 0 {
            // SAFETY: ends the copy.
            unsafe { libc::_exit(0) };
        }
        report.add("fork", call(forked.into()));
    }

    fn sockets(report: &mut Report, tries: &Tries) {
        for (name, family) in [
            ("AF_INET", libc::AF_INET),
            ("AF_INET6", libc::AF_INET6),
            ("AF_NETLINK", libc::AF_NETLINK),
            ("AF_PACKET", libc::AF_PACKET),
        ] {
            // SAFETY: `socket` takes only numbers.
            let made = unsafe { libc::socket(family, libc::SOCK_DGRAM, 0) };
            report.add(&format!("socket {name}"), descriptor(made));
        }
        // SAFETY: `socket` takes only numbers.
        let made = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
        report.add("socket AF_INET stream", descriptor(made));
        // The x32 interface (bit 30 of the number) reaches no socket either.
        #[cfg(target_arch = "x86_64")]
        {
            // SAFETY: `socket` takes only numbers.
            let made = unsafe {
                libc::syscall(
                    0x4000_0000 | libc::SYS_socket,
                    libc::AF_INET,
                    libc::SOCK_STREAM,
                    0,
                )
            };
            report.add("socket x32", call(made));
        }
        for (name, kind) in [
            ("stream", libc::SOCK_STREAM),
            ("datagram", libc::SOCK_DGRAM),
            ("seqpacket", libc::SOCK_SEQPACKET),
        ] {
            // SAFETY: `socket` takes only numbers.
            let made = unsafe { libc::socket(libc::AF_UNIX, kind, 0) };
            report.add(&format!("socket AF_UNIX {name}"), descriptor(made));
            let mut pair = [0 as libc::c_int; 2];
            // SAFETY: room for two descriptors.
            let made = unsafe { libc::socketpair(libc::AF_UNIX, kind, 0, pair.as_mut_ptr()) };
            report.add(&format!("socketpair {name}"), call(made.into()));
        }
        // SAFETY: the calls fail on a descriptor that is not a socket; nothing is read.
        unsafe {
            report.add("bind", call(libc::bind(2, std::ptr::null(), 0).into()));
            report.add("listen", call(libc::listen(2, 1).into()));
            report.add(
                "accept",
                call(libc::accept(2, std::ptr::null_mut(), std::ptr::null_mut()).into()),
            );
        }
        report.add(
            "connect by path",
            UnixStream::connect(format!("{}/socket", tries.directory)).map(|_| ()),
        );
        report.add(
            "connect abstract",
            SocketAddr::from_abstract_name(&tries.abstract_name)
                .and_then(|address| UnixStream::connect_addr(&address))
                .map(|_| ()),
        );
        // `connect` itself, on a socket that there is: the calls above fail at `socket`.
        let mut pair = [0 as libc::c_int; 2];
        // SAFETY: room for two descriptors; the address is of the size given, and all zero.
        unsafe {
            assert_eq!(
                libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, pair.as_mut_ptr()),
                0
            );
            let address: libc::sockaddr_un = std::mem::zeroed();
            report.add(
                "connect a socket there is",
                call(
                    libc::connect(
                        pair[0],
                        (&raw const address).cast(),
                        size_of::<libc::sockaddr_un>() as libc::socklen_t,
                    )
                    .into(),
                ),
            );
        }
    }

    fn memory(report: &mut Report) {
        let write = libc::PROT_READ | libc::PROT_WRITE;
        report.add(
            "map writable and executable",
            map(4096, write | libc::PROT_EXEC).map(|_| ()),
        );
        let page = map(4096, write).expect("memory");
        // SAFETY: the page was just mapped.
        report.add(
            "make executable",
            call(unsafe { libc::mprotect(page, 4096, libc::PROT_READ | libc::PROT_EXEC) }.into()),
        );
        // SAFETY: the page was just mapped.
        report.add(
            "make writable and executable",
            call(unsafe { libc::mprotect(page, 4096, write | libc::PROT_EXEC) }.into()),
        );
        for (name, flags) in [
            ("memfd_create without the seal", 0),
            ("memfd_create of a program", libc::MFD_EXEC),
            (
                "memfd_create of both",
                libc::MFD_EXEC | libc::MFD_NOEXEC_SEAL,
            ),
        ] {
            // SAFETY: a NUL-terminated name.
            let made = unsafe { libc::memfd_create(c"code".as_ptr(), flags) };
            report.add(name, descriptor(made));
        }
        // As `ipc-channel` asks: with the seal, and without it where the kernel does not know it.
        // SAFETY: a NUL-terminated name.
        let mut file = unsafe {
            libc::memfd_create(c"frame".as_ptr(), libc::MFD_CLOEXEC | libc::MFD_NOEXEC_SEAL)
        };
        if file < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL) {
            // SAFETY: a NUL-terminated name.
            file = unsafe { libc::memfd_create(c"frame".as_ptr(), libc::MFD_CLOEXEC) };
        }
        report.add("memfd_create", call(file.into()));
        // SAFETY: `file` was just made.
        report.add(
            "ftruncate",
            call(unsafe { libc::ftruncate(file, 1 << 20) }.into()),
        );
        code_in_a_file(report, file);
        report.add(
            "thread",
            std::thread::Builder::new()
                .name("decoder".to_owned())
                .spawn(|| vec![1u8; 1 << 20].len())
                .map(|thread| {
                    thread.join().expect("the thread ends");
                }),
        );
        report.add(
            "channel",
            ipc_channel::ipc::channel::<u8>()
                .map_err(io::Error::other)
                .and_then(|(send, receive)| {
                    send.send(1).map_err(io::Error::other)?;
                    receive.recv().map(|_| ()).map_err(io::Error::other)
                }),
        );
        // A block of frames, made and received as the player's are. `ipc-channel` panics where
        // it cannot make one.
        let block = std::panic::catch_unwind(|| IpcSharedMemory::from_byte(7, 1 << 20))
            .map_err(|_| io::Error::other("no block could be made"));
        report.add(
            "shared memory",
            block.and_then(|block| {
                let (send, receive) = ipc_channel::ipc::channel().map_err(io::Error::other)?;
                send.send(block).map_err(io::Error::other)?;
                let block: IpcSharedMemory = receive.recv().map_err(io::Error::other)?;
                if block.len() == 1 << 20 && block.iter().all(|&byte| byte == 7) {
                    Ok(())
                } else {
                    Err(io::Error::other("the block is not what was sent"))
                }
            }),
        );
    }

    /// Write code into a file in memory and ask to have it as code: directly, through a second
    /// mapping beside a writable one, and by changing a mapping that reads it.
    fn code_in_a_file(report: &mut Report, file: libc::c_int) {
        // `ret`.
        #[cfg(target_arch = "x86_64")]
        let code: &[u8] = &[0xc3];
        #[cfg(target_arch = "aarch64")]
        let code: &[u8] = &[0xc0, 0x03, 0x5f, 0xd6];
        let map_file = |protection: libc::c_int, flags: libc::c_int| {
            // SAFETY: a new mapping of a file that is long enough.
            let address =
                unsafe { libc::mmap(std::ptr::null_mut(), 4096, protection, flags, file, 0) };
            if address == libc::MAP_FAILED {
                Err(io::Error::last_os_error())
            } else {
                Ok(address)
            }
        };
        // SAFETY: the bytes outlive the call.
        report.add(
            "write code",
            call(unsafe { libc::write(file, code.as_ptr().cast(), code.len()) } as libc::c_long),
        );
        let executable = libc::PROT_READ | libc::PROT_EXEC;
        for (name, flags) in [
            ("map written code", libc::MAP_SHARED),
            ("map written code privately", libc::MAP_PRIVATE),
        ] {
            report.add(name, map_file(executable, flags).map(|_| ()));
        }
        let writable = map_file(libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED);
        report.add(
            "map the file writable",
            writable.as_ref().map(|_| ()).map_err(copy_of),
        );
        report.add(
            "map code beside a writable mapping",
            map_file(executable, libc::MAP_SHARED).map(|_| ()),
        );
        let read = map_file(libc::PROT_READ, libc::MAP_SHARED).expect("the file can be read");
        // SAFETY: `read` was just mapped.
        report.add(
            "make the file's mapping executable",
            call(unsafe { libc::mprotect(read, 4096, executable) }.into()),
        );
        // With this, the kernel makes whatever is mapped to be read executable as well, and the
        // filter sees only a mapping to read.
        const READ_IMPLIES_EXEC: libc::c_ulong = 0x0040_0000;
        // SAFETY: `personality` takes a number.
        report.add(
            "let reading imply executing",
            call(unsafe { libc::personality(READ_IMPLIES_EXEC) }.into()),
        );
        let read = map_file(libc::PROT_READ, libc::MAP_SHARED).expect("the file can be read");
        report.0.push(format!(
            "code in a file mapped to be read: {}",
            // SAFETY: the file starts with a return instruction.
            if unsafe { runs(read) } {
                "ran"
            } else {
                "did not run"
            }
        ));
    }

    /// Whether the code at `address` runs. It must be a function that only returns.
    unsafe fn runs(address: *mut libc::c_void) -> bool {
        static REFUSED: AtomicBool = AtomicBool::new(false);

        /// Calling what is not code is a fault at its first instruction: return to the caller.
        extern "C" fn back_to_the_caller(
            _: libc::c_int,
            _: *mut libc::siginfo_t,
            context: *mut libc::c_void,
        ) {
            REFUSED.store(true, Ordering::SeqCst);
            // SAFETY: the kernel passes the interrupted thread's context. The call has just
            // been made, so the return address is where the architecture's `call` left it.
            unsafe {
                let context = &mut *context.cast::<libc::ucontext_t>();
                #[cfg(target_arch = "x86_64")]
                {
                    let registers = &mut context.uc_mcontext.gregs;
                    let stack = registers[libc::REG_RSP as usize];
                    registers[libc::REG_RIP as usize] = *(stack as *const i64);
                    registers[libc::REG_RSP as usize] = stack + 8;
                }
                #[cfg(target_arch = "aarch64")]
                {
                    context.uc_mcontext.pc = context.uc_mcontext.regs[30];
                }
            }
        }

        // SAFETY: a handler for one fault, with the former one put back after it.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = back_to_the_caller as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO;
            let mut former: libc::sigaction = std::mem::zeroed();
            assert_eq!(libc::sigaction(libc::SIGSEGV, &action, &mut former), 0);
            let code: extern "C" fn() = std::mem::transmute(address);
            code();
            assert_eq!(
                libc::sigaction(libc::SIGSEGV, &former, std::ptr::null_mut()),
                0
            );
        }
        !REFUSED.load(Ordering::SeqCst)
    }

    fn copy_of(error: &io::Error) -> io::Error {
        io::Error::from_raw_os_error(error.raw_os_error().unwrap_or(0))
    }

    /// What is not on the list of system calls, or not with these arguments.
    fn other_calls(report: &mut Report, test_process: libc::pid_t) {
        // SAFETY: each of these takes numbers or null pointers.
        unsafe {
            report.add("kill the test", call(libc::kill(test_process, 0).into()));
            report.add(
                "tgkill the test",
                call(libc::syscall(
                    libc::SYS_tgkill,
                    test_process,
                    test_process,
                    0,
                )),
            );
            // A request that changes nothing: an attach that went through would stop the test,
            // which would then hang instead of failing.
            report.add(
                "ptrace",
                call(libc::syscall(
                    libc::SYS_ptrace,
                    libc::PTRACE_PEEKDATA,
                    test_process,
                    0,
                    0,
                )),
            );
            report.add("unshare", call(libc::unshare(libc::CLONE_NEWUSER).into()));
            // Only asks what the personality is, which the list refuses as well.
            report.add("personality", call(libc::personality(0xffff_ffff).into()));
            report.add(
                "name a process to signal",
                call(libc::fcntl(2, libc::F_SETOWN, test_process).into()),
            );
            // A number that no process has: the kernel itself refuses a read of the test's
            // memory, and would answer "no such process" here.
            report.add(
                "read another process",
                call(libc::syscall(
                    libc::SYS_process_vm_readv,
                    0x3fff_ffff,
                    std::ptr::null::<libc::iovec>(),
                    0,
                    std::ptr::null::<libc::iovec>(),
                    0,
                    0,
                )),
            );
            // `struct clone_args` with no flag: a new process, as `fork` makes one.
            let mut arguments = [0u64; 8];
            arguments[4] = libc::SIGCHLD as u64;
            let made = libc::syscall(libc::SYS_clone3, arguments.as_ptr(), 64usize);
            if made == 0 {
                libc::_exit(0);
            }
            report.add("clone3", call(made));
            // `struct open_how`: open to read.
            let how = [0u64; 3];
            report.add(
                "openat2",
                descriptor(libc::syscall(
                    libc::SYS_openat2,
                    libc::AT_FDCWD,
                    c"/proc/stat".as_ptr(),
                    how.as_ptr(),
                    24usize,
                ) as libc::c_int),
            );
            // As `posix_spawn` does before it starts a program.
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = libc::SIG_DFL;
            report.add(
                "take the handler away",
                call(libc::sigaction(libc::SIGSYS, &action, std::ptr::null_mut()).into()),
            );
            assert_eq!(
                libc::sigaction(libc::SIGSYS, std::ptr::null(), &mut action),
                0
            );
            report.0.push(format!(
                "the handler is there: {}",
                action.sa_sigaction != libc::SIG_DFL
            ));
            report.add(
                "mount",
                call(
                    libc::mount(
                        std::ptr::null(),
                        c"/".as_ptr(),
                        std::ptr::null(),
                        libc::MS_REMOUNT,
                        std::ptr::null(),
                    )
                    .into(),
                ),
            );
            report.add(
                "io_uring",
                call(libc::syscall(libc::SYS_io_uring_setup, 1, 0)),
            );
            report.add(
                "keep alive after the launcher",
                call(libc::prctl(libc::PR_SET_PDEATHSIG, 0).into()),
            );
            report.add(
                "ioctl TIOCSTI",
                call(libc::ioctl(2, libc::TIOCSTI, c"x".as_ptr()).into()),
            );
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            report.add(
                "set a limit",
                call(libc::setrlimit(libc::RLIMIT_CORE, &none).into()),
            );
        }
    }

    /// Ask for more than the limits give.
    fn time_and_size(report: &mut Report, tries: &Tries) {
        report.add("map 256 MiB", map(256 << 20, libc::PROT_READ).map(|_| ()));
        report.add("map 64 GiB", map(64 << 30, libc::PROT_READ).map(|_| ()));
        // Only where the test asks: these threads count against every other process of the user
        // that runs without a user namespace.
        let Some(when) = &tries.threads_when else {
            return;
        };
        let (wanted, stack) = when.recv().expect("the test says when");
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `limit` is a valid place for the answer.
        assert_eq!(
            unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut limit) },
            0
        );
        report.0.push(format!("thread limit: {}", limit.rlim_cur));
        report
            .0
            .push(format!("hard thread limit: {}", limit.rlim_max));
        if stack == ThreadStack::OfTheCLibrary {
            return threads_of_the_c_library(report, wanted);
        }
        // One thread more than the limit is enough to be over it; no more than the test asks for,
        // for where no limit is set.
        // SAFETY: `getuid` takes no arguments.
        let most = if unsafe { libc::getuid() } == 0 {
            0
        } else {
            limit.rlim_cur.saturating_add(1).min(wanted as u64) as usize
        };
        let mut threads = Vec::new();
        let mut failure = Ok(());
        while threads.len() < most {
            match std::thread::Builder::new()
                .stack_size(64 * 1024)
                .spawn(std::thread::park)
            {
                Ok(thread) => threads.push(thread),
                Err(error) => {
                    failure = Err(error);
                    break;
                },
            }
        }
        report.0.push(format!("threads started: {}", threads.len()));
        report.add("more threads", failure);
    }

    /// Held by the child while it counts, so that its threads stay.
    static THREADS_STAY: Mutex<()> = Mutex::new(());

    extern "C" fn stay(_: *mut libc::c_void) -> *mut libc::c_void {
        drop(THREADS_STAY.lock());
        std::ptr::null_mut()
    }

    /// Start at most `wanted` threads as a C library does, with the default stack, and say how
    /// many there were. Not `std::thread`: with the addresses used up, a new thread of Rust's
    /// that cannot map its signal stack ends the process. All are joined before anything else is
    /// done, so that there is room again for the report.
    fn threads_of_the_c_library(report: &mut Report, wanted: usize) {
        let mut size: libc::size_t = 0;
        // SAFETY: the attributes are initialised before they are read, and destroyed once.
        unsafe {
            let mut attributes: libc::pthread_attr_t = std::mem::zeroed();
            assert_eq!(libc::pthread_attr_init(&mut attributes), 0);
            assert_eq!(libc::pthread_attr_getstacksize(&attributes, &mut size), 0);
            libc::pthread_attr_destroy(&mut attributes);
        }
        let mut threads = Vec::with_capacity(wanted);
        let mut failure = Ok(());
        let hold = THREADS_STAY.lock().expect("nothing else holds it");
        while threads.len() < wanted {
            let mut thread: libc::pthread_t = 0;
            // SAFETY: a valid place for the thread, the default attributes, and a function that
            // takes no argument.
            let error = unsafe {
                libc::pthread_create(&mut thread, std::ptr::null(), stay, std::ptr::null_mut())
            };
            if error != 0 {
                failure = Err(io::Error::from_raw_os_error(error));
                break;
            }
            threads.push(thread);
        }
        drop(hold);
        let started = threads.len();
        for thread in threads {
            // SAFETY: each was started above and is joined once.
            unsafe { libc::pthread_join(thread, std::ptr::null_mut()) };
        }
        report.0.push(format!("stack size: {size}"));
        report.0.push(format!("threads started: {started}"));
        report.add("more threads", failure);
    }

    /// What the process was left with: its descriptors, its root and its tie to the launcher.
    fn state(report: &mut Report) {
        // A directory that was held would still open the system's files.
        // SAFETY: a NUL-terminated path; 100 is only a number.
        let opened = unsafe { libc::openat(100, c"etc/passwd".as_ptr(), libc::O_RDONLY) };
        report.add("open through a held directory", descriptor(opened));
        let mut signal: libc::c_int = 0;
        // SAFETY: a valid place for the answer. Refused by the filter, so only without it.
        if unsafe { libc::prctl(libc::PR_GET_PDEATHSIG, &mut signal) } == 0 {
            report.0.push(format!("parent death signal: {signal}"));
        }
        report.0.push(format!(
            "display variables: {}",
            [
                "DISPLAY",
                "WAYLAND_DISPLAY",
                "DBUS_SESSION_BUS_ADDRESS",
                "PULSE_SERVER",
                "PIPEWIRE_REMOTE",
            ]
            .iter()
            .filter(|name| std::env::var_os(name).is_some())
            .count()
        ));
        if let Ok(mounts) = std::fs::read_to_string("/proc/self/mountinfo") {
            let writable = mounts
                .lines()
                .filter(|line| {
                    line.split(' ')
                        .nth(5)
                        .is_some_and(|options| options.split(',').any(|option| option == "rw"))
                })
                .count();
            report.0.push(format!("writable mounts: {writable}"));
        }
    }

    /// Be another program of the user's with many threads: start them, say so, and keep them
    /// until the test ends this process or closes its input.
    fn hold_threads(count: usize) {
        for _ in 0..count {
            std::thread::Builder::new()
                .stack_size(64 * 1024)
                .spawn(|| {
                    loop {
                        std::thread::park();
                    }
                })
                .expect("a thread");
        }
        println!("ready");
        let _ = io::stdin().read_to_end(&mut Vec::new());
    }

    pub fn main() {
        let mut arguments = std::env::args().skip(1);
        let (Some(flag), Some(token)) = (arguments.next(), arguments.next()) else {
            eprintln!("usage: preck-process-media-child {CONTENT_PROCESS_ARGUMENT} <token>");
            exit(2);
        };
        if flag == HOLD_THREADS_ARGUMENT {
            hold_threads(token.parse().expect("a number of threads"));
            return;
        }
        if flag != CONTENT_PROCESS_ARGUMENT {
            eprintln!("not a child: {flag}");
            exit(2);
        }

        let before = std::env::var(BEFORE_VARIABLE).unwrap_or_default();
        // "system" is the lockdown that a child of the engine gets, by its own choice.
        let system = preck_process::lockdown_for_this_system().expect("Linux has one");
        let hook = Hook {
            before: before.clone(),
        };
        let lockdown: &dyn Lockdown = if before == "system" { &*system } else { &hook };
        let bootstrap = match enter_with::<Tries>(token, Some(lockdown)) {
            Ok(bootstrap) => bootstrap,
            Err(error) => {
                eprintln!("could not enter: {error}");
                exit(1);
            },
        };
        let tries = bootstrap.started().expect("the launcher is still there");

        if before == FLOOD_DESCRIPTORS {
            let said = crate::descriptors::report(Some("flood")).expect("a mode that is known");
            tries
                .reply
                .send(vec![said])
                .expect("the test is still there");
            // What was put in flight stays there until the test ends this process.
            loop {
                std::thread::park();
            }
        }

        let mut report = Report(Vec::new());
        state(&mut report);
        sound(&mut report);
        files(&mut report, &tries.directory);
        programs_and_the_rest(&mut report, &tries, &before);
        tries.reply.send(report.0).expect("the test is still there");
    }

    /// Write into the sound's pipe, if the lockdown kept one.
    fn sound(report: &mut Report) {
        let Some(pipe) = preck_process::media_sound_pipe() else {
            report.0.push("sound pipe: none".to_owned());
            return;
        };
        let written = io::Write::write_all(&mut std::fs::File::from(pipe), b"sound");
        report.add("sound pipe", written);
    }

    /// The capabilities that are left, and what one of them would do.
    fn capabilities(report: &mut Report) {
        // `_LINUX_CAPABILITY_VERSION_3` and this process.
        let header: [u32; 2] = [0x2008_0522, 0];
        let mut sets = [u32::MAX; 6];
        // SAFETY: the two structures of `linux/capability.h`.
        let got = unsafe { libc::syscall(libc::SYS_capget, header.as_ptr(), sets.as_mut_ptr()) };
        assert_eq!(got, 0);
        report.0.push(format!("capabilities: {sets:?}"));
        // SAFETY: a NUL-terminated path and null pointers.
        report.add(
            "make the root writable",
            call(
                unsafe {
                    libc::mount(
                        std::ptr::null(),
                        c"/".as_ptr(),
                        std::ptr::null(),
                        libc::MS_REMOUNT | libc::MS_BIND,
                        std::ptr::null(),
                    )
                }
                .into(),
            ),
        );
    }

    fn programs_and_the_rest(report: &mut Report, tries: &Tries, before: &str) {
        // Without the filter a copy of the process or a signal would only test the system.
        if before.contains("paths-only") {
            let program = format!("{}/listed/program", tries.directory);
            report.add(
                "execve",
                std::process::Command::new(program).status().map(|_| ()),
            );
            capabilities(report);
            return;
        }
        programs(report, &tries.directory);
        sockets(report, tries);
        memory(report);
        other_calls(report, tries.test_process);
        time_and_size(report, tries);
    }
}

fn main() {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    linux::main();
}
