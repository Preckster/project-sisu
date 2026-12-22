// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The child that the tests of the media process's lockdown start (issue #460): it enters the
//! lockdown, tries what the table of section 8.3 of `docs/design/process-broker.md` allows and
//! refuses, and reports what each call returned. On a system with no such lockdown it does
//! nothing.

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

    use preck_process::{
        CONTENT_PROCESS_ARGUMENT, ChildKind, Lockdown, MediaLockdown, enter_with,
        hold_media_paths_only,
    };
    use seccompiler::{BpfProgram, SeccompAction, SeccompFilter, apply_filter};

    use crate::media_probe::{BEFORE_VARIABLE, Tries};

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
                MediaLockdown::new().enter(kind)
            }
        }
    }

    /// Make one system call answer `EPERM` from here on.
    fn refuse(call: libc::c_long) {
        #[cfg(target_arch = "x86_64")]
        let architecture = seccompiler::TargetArch::x86_64;
        #[cfg(target_arch = "aarch64")]
        let architecture = seccompiler::TargetArch::aarch64;
        let filter = SeccompFilter::new(
            [(call, Vec::new())].into_iter().collect(),
            SeccompAction::Allow,
            SeccompAction::Errno(libc::EPERM as u32),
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
        // The type that the sound server's socket has, of another family.
        // SAFETY: `socket` takes only numbers.
        let made = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
        report.add("socket AF_INET stream", descriptor(made));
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
            "connect sound",
            UnixStream::connect(format!("{}/sound", tries.directory)).map(|_| ()),
        );
        report.add(
            "connect other",
            UnixStream::connect(format!("{}/other", tries.directory)).map(|_| ()),
        );
        report.add(
            "connect abstract",
            SocketAddr::from_abstract_name(&tries.abstract_name)
                .and_then(|address| UnixStream::connect_addr(&address))
                .map(|_| ()),
        );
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
        // SAFETY: a NUL-terminated name.
        let file = unsafe { libc::memfd_create(c"frame".as_ptr(), libc::MFD_CLOEXEC) };
        report.add("memfd_create", call(file.into()));
        // SAFETY: `file` was just made.
        report.add(
            "ftruncate",
            call(unsafe { libc::ftruncate(file, 1 << 20) }.into()),
        );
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
    fn time_and_size(report: &mut Report) {
        report.add("map 256 MiB", map(256 << 20, libc::PROT_READ).map(|_| ()));
        report.add("map 64 GiB", map(64 << 30, libc::PROT_READ).map(|_| ()));
        let mut threads = Vec::new();
        let mut failure = Ok(());
        while threads.len() < 200 {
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
            ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"]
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

    pub fn main() {
        let mut arguments = std::env::args().skip(1);
        let (Some(flag), Some(token)) = (arguments.next(), arguments.next()) else {
            eprintln!("usage: preck-process-media-child {CONTENT_PROCESS_ARGUMENT} <token>");
            exit(2);
        };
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

        let mut report = Report(Vec::new());
        state(&mut report);
        files(&mut report, &tries.directory);
        programs_and_the_rest(&mut report, &tries, &before);
        tries.reply.send(report.0).expect("the test is still there");
    }

    fn programs_and_the_rest(report: &mut Report, tries: &Tries, before: &str) {
        // Without the filter a copy of the process or a signal would only test the system.
        if before.contains("paths-only") {
            let program = format!("{}/listed/program", tries.directory);
            report.add(
                "execve",
                std::process::Command::new(program).status().map(|_| ()),
            );
            return;
        }
        programs(report, &tries.directory);
        sockets(report, tries);
        memory(report);
        other_calls(report, tries.test_process);
        time_and_size(report);
    }
}

fn main() {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    linux::main();
}
