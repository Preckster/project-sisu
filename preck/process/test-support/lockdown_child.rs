// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The child of `tests/linux_lockdown.rs`: it enters the Linux test lockdown, then does what the
//! payload says (open a file, make sockets, start a program, ask for new machine code) and
//! reports what each call returned. On a system with no Linux lockdown it does nothing: the test
//! that starts it does not exist there.

mod lockdown_probe;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use std::os::unix::process::CommandExt;
    use std::process::exit;

    use preck_process::{CONTENT_PROCESS_ARGUMENT, LinuxLockdown, Lockdown, enter_with};

    use crate::lockdown_probe::{FORBID_VARIABLE, Tries};

    fn result<T>(what: &str, result: std::io::Result<T>) -> String {
        match result {
            Ok(_) => format!("{what}: ok"),
            Err(error) => format!(
                "{what}: error {:?} (os error {})",
                error.kind(),
                error.raw_os_error().unwrap_or(0)
            ),
        }
    }

    fn socket(family: libc::c_int) -> std::io::Result<()> {
        // SAFETY: `socket` takes only numbers; the descriptor is closed at once.
        let descriptor = unsafe { libc::socket(family, libc::SOCK_STREAM, 0) };
        if descriptor < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `descriptor` was just made here.
        unsafe { libc::close(descriptor) };
        Ok(())
    }

    fn socketpair() -> std::io::Result<()> {
        let mut pair = [0 as libc::c_int; 2];
        // SAFETY: `pair` has room for the two descriptors.
        let made =
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, pair.as_mut_ptr()) };
        if made != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: both were just made here.
        unsafe {
            libc::close(pair[0]);
            libc::close(pair[1]);
        }
        Ok(())
    }

    /// Ask the kernel for memory that is writable and executable at once.
    fn map_writable_and_executable() -> std::io::Result<()> {
        // SAFETY: an anonymous mapping of one page, unmapped at once.
        unsafe {
            let address = libc::mmap(
                std::ptr::null_mut(),
                4096,
                libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            if address == libc::MAP_FAILED {
                return Err(std::io::Error::last_os_error());
            }
            libc::munmap(address, 4096);
        }
        Ok(())
    }

    /// Make memory executable after it was writable: the other way to new machine code.
    fn make_executable() -> std::io::Result<()> {
        // SAFETY: an anonymous mapping of one page, unmapped at once.
        unsafe {
            let address = libc::mmap(
                std::ptr::null_mut(),
                4096,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            if address == libc::MAP_FAILED {
                return Err(std::io::Error::last_os_error());
            }
            let changed = libc::mprotect(address, 4096, libc::PROT_READ | libc::PROT_EXEC);
            let error = std::io::Error::last_os_error();
            libc::munmap(address, 4096);
            if changed != 0 {
                return Err(error);
            }
        }
        Ok(())
    }

    /// Start a program with `posix_spawn` itself and no attributes, and say what happened. Rust's
    /// `Command` uses `posix_spawn` too, but with attributes.
    fn posix_spawn(program: &str) -> String {
        let path = std::ffi::CString::new(program).expect("a path with no NUL");
        let arguments = [path.as_ptr(), std::ptr::null()];
        let mut pid: libc::pid_t = 0;
        // SAFETY: `path` and `arguments` outlive the call, and `arguments` ends with a null.
        let code = unsafe {
            libc::posix_spawn(
                &mut pid,
                path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                arguments.as_ptr().cast(),
                std::ptr::null(),
            )
        };
        if code != 0 {
            let error = std::io::Error::from_raw_os_error(code);
            return format!("error {:?} (os error {code})", error.kind());
        }
        let mut status = 0;
        // SAFETY: `pid` is a child that was just started here.
        unsafe { libc::waitpid(pid, &mut status, 0) };
        if libc::WIFSIGNALED(status) {
            format!("ran, ended by signal {}", libc::WTERMSIG(status))
        } else {
            format!("ran, exit code {}", libc::WEXITSTATUS(status))
        }
    }

    pub fn main() {
        let mut arguments = std::env::args().skip(1);
        let (Some(flag), Some(token)) = (arguments.next(), arguments.next()) else {
            eprintln!("usage: preck-process-lockdown-child {CONTENT_PROCESS_ARGUMENT} <token>");
            exit(2);
        };
        if flag != CONTENT_PROCESS_ARGUMENT {
            eprintln!("not a child: {flag}");
            exit(2);
        }

        let lockdown = LinuxLockdown::new()
            .forbid_new_machine_code(std::env::var(FORBID_VARIABLE).is_ok_and(|v| v == "1"));
        let bootstrap = match enter_with::<Tries>(token, Some(&lockdown as &dyn Lockdown)) {
            Ok(bootstrap) => bootstrap,
            Err(error) => {
                eprintln!("could not enter: {error}");
                exit(1);
            },
        };
        let tries = bootstrap.started().expect("the launcher is still there");

        let mut report = Vec::new();
        report.push(result("open", std::fs::File::open(&tries.path).map(|_| ())));
        // The same from another thread: the filter holds for every thread.
        let path = tries.path.clone();
        let from_thread = std::thread::spawn(move || std::fs::File::open(path).map(|_| ()))
            .join()
            .expect("the thread ends");
        report.push(result("open in a thread", from_thread));
        report.push(result("socket AF_INET", socket(libc::AF_INET)));
        report.push(result("socket AF_UNIX", socket(libc::AF_UNIX)));
        report.push(result("socketpair AF_UNIX", socketpair()));

        // Starting a program, the three ways that a program does it. `Command::status` is `Ok`
        // for a program that ran and for one that was ended by a signal, and only a program that
        // could not be started is an `Err`, so the report keeps the status of one that ran.
        //
        // 1. Rust's `Command`, which uses `posix_spawn` when it can.
        report.push(match std::process::Command::new(&tries.program).status() {
            Ok(status) => format!("exec: ran, {status}"),
            Err(error) => result::<()>("exec", Err(error)),
        });
        // 2. `fork` and `exec`, which Rust uses when it has to run code in the child.
        let mut forked = std::process::Command::new(&tries.program);
        // SAFETY: the closure does nothing.
        unsafe { forked.pre_exec(|| Ok(())) };
        report.push(match forked.status() {
            Ok(status) => format!("exec by fork: ran, {status}"),
            Err(error) => result::<()>("exec by fork", Err(error)),
        });
        // 3. `posix_spawn` itself.
        report.push(format!("posix_spawn: {}", posix_spawn(&tries.program)));

        report.push(result(
            "map writable and executable",
            map_writable_and_executable(),
        ));
        report.push(result("make executable", make_executable()));

        // A library resets the handlers of a process before it starts a program. The lockdown
        // answers that for `SIGSYS` with success and keeps its handler, so the next refusal is
        // still an error and not a kill.
        // SAFETY: `sigaction` is given a fully initialised action and no place for the old one.
        let reset = unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = libc::SIG_DFL;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(libc::SIGSYS, &action, std::ptr::null_mut())
        };
        report.push(format!(
            "reset SIGSYS: {}",
            if reset == 0 { "ok" } else { "error" }
        ));
        report.push(result(
            "open after SIGSYS was reset",
            std::fs::File::open(&tries.path).map(|_| ()),
        ));

        // The files that tell a program about the machine (issue #94) are opened for it, to read;
        // files next to them, and any open that writes, are refused.
        // SAFETY: `gettid` takes no arguments.
        let thread = unsafe { libc::syscall(libc::SYS_gettid) };
        for path in [
            "/proc/stat".to_owned(),
            "/proc/self/stat".to_owned(),
            format!("/proc/self/task/{thread}/stat"),
            "/proc/self/cgroup".to_owned(),
            "/proc/self/mountinfo".to_owned(),
            "/sys/devices/system/cpu/online".to_owned(),
            "/sys/devices/system/cpu/possible".to_owned(),
        ] {
            let read = std::fs::read_to_string(&path).and_then(|text| {
                if text.is_empty() {
                    Err(std::io::Error::other("it read nothing"))
                } else {
                    Ok(())
                }
            });
            report.push(result(&format!("machine information {path}"), read));
        }
        // The capacity of a core, which Servo's thread booster reads. Only some machines have the
        // file (not x86), and where it is missing the error is "not found", not a refusal.
        report.push(result(
            "cpu capacity",
            std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpu_capacity").map(|_| ()),
        ));
        // The time zone: where the machine has the files they read, and "not found" where it has
        // not, but never a refusal.
        for path in [
            "/etc/localtime",
            "/usr/share/zoneinfo",
            "/usr/share/zoneinfo/UTC",
            "/etc/zoneinfo",
            "/proc/sys/vm/overcommit_memory",
        ] {
            report.push(result(
                &format!("time zone or allocator {path}"),
                std::fs::File::open(path).map(|_| ()),
            ));
        }
        for path in [
            "/proc/self/status",
            "/proc/self/environ",
            "/proc/1/stat",
            "/proc/self/../self/stat",
            "/proc/self/task/../stat",
            "/sys/devices/system/cpu/cpu0/online",
        ] {
            report.push(result(
                &format!("not machine information {path}"),
                std::fs::File::open(path).map(|_| ()),
            ));
        }
        report.push(result(
            "write machine information",
            std::fs::OpenOptions::new()
                .write(true)
                .open("/proc/stat")
                .map(|_| ()),
        ));
        // `open` after the allowed ones: still refused (the allowed opens did not change the rule).
        report.push(result(
            "open after machine information",
            std::fs::File::open(&tries.path).map(|_| ()),
        ));

        tries.reply.send(report).expect("the test is still there");
    }
}

fn main() {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    linux::main();
}
