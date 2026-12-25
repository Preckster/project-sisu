// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the media process's lockdown (issue #460) against a real child,
//! `preck-process-media-child`, one for each row of the table of section 8.3 of
//! `docs/design/process-broker/454-media-process.md`.
//!
//! Each runs under every rule over paths that this machine has: a mount namespace, and Landlock
//! (with the namespace refused to the child). A machine may refuse one of them; with
//! `PRECK_MEDIA_TESTS_NEED_BOTH` set, as in CI, that is a failure and not a skip.

#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

#[path = "../test-support/media_probe.rs"]
mod media_probe;

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::{SocketAddr, UnixListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use ipc_channel::ipc::{self, IpcReceiver};
use preck_process::{
    ChildKind, Confinement, Launcher, Lockdown, MediaLockdown, PathRule, StartError,
};

use crate::media_probe::{BEFORE_VARIABLE, HOLD_THREADS_ARGUMENT, ThreadStack, Tries};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-media-child");

/// The media lockdown, with the child's standard error in a file and the test's wish for what the
/// child does first.
struct ForTest {
    lockdown: MediaLockdown,
    standard_error: PathBuf,
    before: String,
}

impl Lockdown for ForTest {
    fn thread_limit(&self, kind: ChildKind) -> Option<u64> {
        self.lockdown.thread_limit(kind)
    }

    fn prepare(&self, kind: ChildKind, command: &mut Command) -> io::Result<()> {
        command.stderr(Stdio::from(File::create(&self.standard_error)?));
        command.env(BEFORE_VARIABLE, &self.before);
        // As a user's session would have them.
        command
            .env("DISPLAY", ":0")
            .env("WAYLAND_DISPLAY", "wayland-0")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/bus")
            .env("PULSE_SERVER", "unix:/run/pulse/native")
            .env("PIPEWIRE_REMOTE", "pipewire-0");
        // What a user's environment says must not widen the list.
        command.env("PRECK_MEDIA_PATH_RULE", "landlock");
        self.lockdown.prepare(kind, command)
    }
}

/// The files and sockets of one test.
struct Place {
    directory: tempfile::TempDir,
    abstract_name: String,
    _listeners: Vec<UnixListener>,
}

impl Place {
    fn new() -> Place {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        for name in ["listed", "unlisted"] {
            std::fs::create_dir(path.join(name)).unwrap();
            std::fs::write(path.join(name).join("file"), format!("the {name} file")).unwrap();
        }
        symlink("listed", path.join("way")).unwrap();
        std::fs::write(path.join("registry"), "the registry").unwrap();
        // A program that would run if it were let: it is on the list, so only the rule against
        // starting programs stands in its way.
        let program = path.join("listed/program");
        std::fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let abstract_name = format!("preck-media-test-{}", path.display());
        let address = SocketAddr::from_abstract_name(&abstract_name).unwrap();
        let listeners = vec![
            UnixListener::bind(path.join("socket")).unwrap(),
            UnixListener::bind_addr(&address).unwrap(),
        ];
        Place {
            directory,
            abstract_name,
            _listeners: listeners,
        }
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    /// The default list, `listed/`, named by way of the link, and the registry.
    fn lockdown(&self, rule: PathRule) -> MediaLockdown {
        MediaLockdown::new()
            .read(self.path().join("way"))
            .registry(self.path().join("registry"))
            .path_rule(rule)
    }
}

struct Run {
    report: Vec<String>,
    log: String,
}

impl Run {
    /// The number on the line `name: <number>`.
    fn number(&self, name: &str) -> u64 {
        let start = format!("{name}: ");
        self.report
            .iter()
            .find_map(|line| line.strip_prefix(&start))
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| panic!("no number {name:?} in {:#?}\n{}", self.report, self.log))
    }

    fn says(&self, name: &str, expected: &str) {
        let start = format!("{name}: ");
        let line = self
            .report
            .iter()
            .find(|line| line.starts_with(&start))
            .unwrap_or_else(|| panic!("no line {name:?} in {:#?}\n{}", self.report, self.log));
        assert_eq!(
            line,
            &format!("{name}: {expected}"),
            "the log:\n{}",
            self.log
        );
    }

    fn logged(&self, what: &str) {
        assert!(
            self.log.contains("preck-lockdown: media process ") && self.log.contains(what),
            "no {what:?} in the log:\n{}",
            self.log
        );
    }
}

fn start(
    place: &Place,
    lockdown: MediaLockdown,
    before: &str,
) -> Result<Run, (StartError, String)> {
    start_then(place, lockdown, before, None, || {})
}

/// [`start`], with something done once the child has locked itself down.
fn start_then(
    place: &Place,
    lockdown: MediaLockdown,
    before: &str,
    threads_when: Option<IpcReceiver<(usize, ThreadStack)>>,
    locked_down: impl FnOnce(),
) -> Result<Run, (StartError, String)> {
    let standard_error = place.path().join("standard-error");
    let (reply, replies) = ipc::channel::<Vec<String>>().unwrap();
    let tries = Tries {
        reply,
        directory: place.path().to_str().unwrap().to_owned(),
        abstract_name: place.abstract_name.clone(),
        test_process: std::process::id() as i32,
        threads_when,
    };
    // A descriptor that is not closed on `exec`, which the child must not get.
    let root = File::open("/").unwrap();
    // SAFETY: `root` is open; 101 is a number that nothing else here uses.
    assert_eq!(unsafe { libc::dup2(root.as_raw_fd(), 101) }, 101);
    let told_threads = lockdown.thread_limit(ChildKind::Media);
    let started = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .lockdown(Some(Arc::new(ForTest {
            lockdown,
            standard_error: standard_error.clone(),
            before: before.to_owned(),
        })))
        .spawn(ChildKind::Media, Confinement::LockedDown, tries);
    let log = || std::fs::read_to_string(&standard_error).unwrap_or_default();
    let mut process = match started {
        Ok(process) => process,
        Err(error) => return Err((error, log())),
    };
    assert_eq!(process.thread_limit(), told_threads);
    locked_down();
    let report = replies.recv();
    let status = process.wait().expect("the child's end can be read");
    let log = log();
    eprintln!("the child reported {report:#?} and ended with {status}\nits log:\n{log}");
    assert!(status.success(), "the child ended with {status}\n{log}");
    Ok(Run {
        report: report.expect("the child reports"),
        log,
    })
}

/// Whether the kernel has Landlock, asked of the kernel and not of the code under test.
fn kernel_has_landlock() -> bool {
    // SAFETY: with the flag `LANDLOCK_CREATE_RULESET_VERSION` (1) the call takes no structure.
    let version = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<u64>(),
            0usize,
            1u32,
        )
    };
    version > 0
}

/// The rules over paths that this machine has, each with what the child is to do first.
fn rules() -> Vec<(PathRule, &'static str)> {
    let mut rules = Vec::new();
    for (rule, name) in [
        (PathRule::MountNamespaceElseLandlock, "a mount namespace"),
        (PathRule::Landlock, "Landlock"),
    ] {
        let place = Place::new();
        match start(&place, place.lockdown(rule), "") {
            Ok(run) if run.log.contains(&format!("can be read ({name})")) => {
                rules.push((rule, name));
            },
            Ok(run) => eprintln!("skipped: {name} is not what held the paths:\n{}", run.log),
            // With Landlock in the kernel there is no reason for a child not to start: either
            // rule that is asked for can fall back on it.
            Err((error, log)) => {
                assert!(!kernel_has_landlock(), "{name}: {error}\n{log}");
                eprintln!("skipped: no {name} here: {error}\n{log}");
            },
        }
    }
    if std::env::var_os("PRECK_MEDIA_TESTS_NEED_BOTH").is_some() {
        assert_eq!(rules.len(), 2, "this machine is to have both rules");
    }
    assert!(
        !rules.is_empty(),
        "this machine has neither rule over paths"
    );
    rules
}

fn under_each_rule(before: &str, test: impl Fn(&Place, &Run, PathRule)) {
    for (rule, name) in rules() {
        eprintln!("under {name}");
        let place = Place::new();
        let run = start(&place, place.lockdown(rule), before)
            .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        test(&place, &run, rule);
    }
}

/// What a path that is not on the list is answered with: it does not exist in the namespace, and
/// Landlock refuses it.
fn unlisted(rule: PathRule) -> &'static str {
    match rule {
        PathRule::MountNamespaceElseLandlock => "ENOENT",
        PathRule::Landlock => "EACCES",
    }
}

/// Row "Files, read".
#[test]
fn the_listed_files_can_be_read_and_no_other() {
    under_each_rule("", |_, run, rule| {
        run.says("read listed", "ok");
        run.says("listed holds", "the listed file");
        run.says("read through a link", "ok");
        run.says("list the listed directory", "ok");
        run.says("read /proc/stat", "ok");
        // Named as the registry only, and outside `listed/`.
        run.says("read the registry", "ok");
        for path in ["unlisted", "/etc/passwd", "/proc/self/environ"] {
            run.says(&format!("read {path}"), unlisted(rule));
        }
    });
}

/// Row "Files, write".
#[test]
fn nothing_can_be_written() {
    under_each_rule("", |place, run, _| {
        for name in [
            "write listed",
            "read and write listed",
            "truncate on open",
            "create",
            "create for reading",
            "unnamed file",
            "mkdir",
            "unlink",
            "rename",
            "truncate",
            "write the registry",
        ] {
            run.says(name, "EPERM");
        }
        #[cfg(target_arch = "x86_64")]
        run.says("write by open", "EPERM");
        run.logged("/listed/file\") was refused (EPERM)");
        assert_eq!(
            std::fs::read_to_string(place.path().join("listed/file")).unwrap(),
            "the listed file"
        );
    });
}

/// The rule over paths holds by itself, with no filter of system calls: what is listed cannot be
/// written or run, and what is not cannot be read.
#[test]
fn the_rule_over_paths_holds_without_the_system_call_filter() {
    under_each_rule("paths-only", |place, run, rule| {
        let refused = match rule {
            PathRule::MountNamespaceElseLandlock => "EROFS",
            PathRule::Landlock => "EACCES",
        };
        run.says("read listed", "ok");
        run.says("read unlisted", unlisted(rule));
        for name in [
            "write listed",
            "write the registry",
            "create",
            "mkdir",
            "unlink",
            "rename",
        ] {
            run.says(name, refused);
        }
        if rule == PathRule::MountNamespaceElseLandlock {
            run.says("writable mounts", "0");
            // No capability of the new user namespace is left to change that with.
            run.says("capabilities", "[0, 0, 0, 0, 0, 0]");
            run.says("make the root writable", "EPERM");
            run.says("truncate", "EROFS");
            // The signal that ends the child with its launcher is still set.
            run.says("parent death signal", &libc::SIGKILL.to_string());
        } else {
            run.says("execve", "EACCES");
        }
        assert_eq!(
            std::fs::read_to_string(place.path().join("listed/file")).unwrap(),
            "the listed file"
        );
    });
}

/// Row "Programs".
#[test]
fn no_program_and_no_new_process_can_be_started() {
    under_each_rule("", |_, run, _| {
        for name in ["execve", "execv", "fork"] {
            run.says(name, "EPERM");
        }
        // As on a kernel without it, so that the C library uses `clone`, whose flags the filter
        // can read.
        run.says("clone3", "Function not implemented (os error 38)");
        run.logged("/listed/program\") was refused (EPERM)");
        run.says("thread", "ok");
    });
}

/// A program that the C library starts resets the signal handlers first; the one that answers a
/// refused call stays.
#[test]
fn the_handler_of_refused_calls_cannot_be_taken_away() {
    under_each_rule("", |_, run, _| {
        run.says("take the handler away", "ok");
        run.says("the handler is there", "true");
    });
}

/// Row "Sockets": none, the sound server's neither.
#[test]
fn no_socket_can_be_made_or_connected() {
    under_each_rule("", |_, run, _| {
        for name in [
            "socket AF_INET",
            "socket AF_INET6",
            "socket AF_NETLINK",
            "socket AF_PACKET",
            "socket AF_INET stream",
            "socket AF_UNIX stream",
            "socket AF_UNIX datagram",
            "socket AF_UNIX seqpacket",
            "socketpair datagram",
            "bind",
            "listen",
            "accept",
            "connect by path",
            "connect abstract",
            "connect a socket there is",
        ] {
            run.says(name, "EPERM");
        }
        #[cfg(target_arch = "x86_64")]
        {
            run.says("socket x32", "EPERM");
            run.logged(&format!(
                "system call {} was refused (EPERM)",
                0x4000_0000 | libc::SYS_socket
            ));
        }
        run.says("socketpair stream", "ok");
        run.says("socketpair seqpacket", "ok");
        run.says("channel", "ok");
        run.logged("socket(family AF_INET) was refused (EPERM)");
    });
}

/// The start line says that Landlock holds signals and abstract sockets (issue #939).
#[test]
fn the_start_line_says_that_signals_are_held() {
    // SAFETY: with the flag `LANDLOCK_CREATE_RULESET_VERSION` (1) the call takes no structure.
    let version = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<libc::c_void>(),
            0usize,
            1u32,
        )
    };
    if version < 6 {
        assert!(
            std::env::var_os("PRECK_MEDIA_TESTS_NEED_BOTH").is_none(),
            "Landlock version {version}"
        );
        eprintln!("skipped: Landlock version {version} holds no signals");
        return;
    }
    under_each_rule("", |_, run, _| {
        run.logged("signals and abstract sockets are held by Landlock");
    });
}

/// Where a user namespace is refused, Landlock holds the paths; where that does not work either,
/// the child is not started.
#[test]
fn a_refused_namespace_leaves_landlock_and_without_both_nothing_starts() {
    let has_landlock = rules().iter().any(|(rule, _)| *rule == PathRule::Landlock);
    let place = Place::new();
    let lockdown = || place.lockdown(PathRule::MountNamespaceElseLandlock);
    if has_landlock {
        let run = start(&place, lockdown(), "no-namespace")
            .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        run.logged("can be read (Landlock)");
        run.says("read unlisted", "EACCES");
    }
    // With a namespace, a kernel without Landlock starts the child as before (issue #939).
    if rules()
        .iter()
        .any(|(rule, _)| *rule == PathRule::MountNamespaceElseLandlock)
    {
        let run = start(&place, lockdown(), "no-landlock")
            .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        run.logged("can be read (a mount namespace)");
        run.logged("signals and abstract sockets are NOT held by Landlock (there is no Landlock)");
        run.says("read unlisted", "ENOENT");
    }
    let Err((error, log)) = start(&place, lockdown(), "no-namespace,no-landlock") else {
        panic!("the child started");
    };
    assert!(
        error.to_string().contains("Landlock does not work"),
        "{error}\n{log}"
    );
}

/// Rows "Devices" and "Display": no device, no display's socket and no name of one.
#[test]
fn no_device_and_no_display_can_be_reached() {
    under_each_rule("", |_, run, rule| {
        for path in ["/dev/null", "/dev/urandom"] {
            run.says(&format!("read {path}"), unlisted(rule));
        }
        for path in ["/dev/dri", "/dev/snd"] {
            let line = format!("read {path}: ok");
            assert!(!run.report.contains(&line), "{line}");
        }
        // A display is reached through a socket: see the tests of sockets.
        run.says("connect by path", "EPERM");
        run.says("display variables", "0");
    });
}

/// Row "Memory".
#[test]
fn memory_is_never_writable_and_executable() {
    under_each_rule("", |_, run, _| {
        // The filter refuses the first; only the ban on new machine code refuses the second.
        run.says("map writable and executable", "EPERM");
        run.says("make executable", "EACCES");
        run.says("make writable and executable", "EPERM");
        for name in [
            "memfd_create",
            "ftruncate",
            "write code",
            "map the file writable",
            "thread",
            "channel",
        ] {
            run.says(name, "ok");
        }
    });
}

/// Row "Memory": what the process writes does not become its code.
#[test]
fn code_written_into_a_file_in_memory_cannot_be_run() {
    under_each_rule("", |_, run, _| {
        for name in [
            "map written code",
            "map written code privately",
            "map code beside a writable mapping",
        ] {
            run.says(name, "EPERM");
        }
        run.says("make the file's mapping executable", "EACCES");
        run.says("shared memory", "ok");
        for name in [
            "memfd_create without the seal",
            "memfd_create of a program",
            "memfd_create of both",
        ] {
            run.says(name, "EPERM");
        }
        // The personality that would make a mapping to read executable cannot be taken.
        run.says("code in a file mapped to be read", "did not run");
        run.says("let reading imply executing", "EPERM");
    });
}

/// Another program of the user's with many threads.
struct OtherProgram(Child);

impl OtherProgram {
    fn with_threads(count: usize) -> OtherProgram {
        let child = Command::new(CHILD)
            .args([HOLD_THREADS_ARGUMENT, &count.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut program = OtherProgram(child);
        let mut said = String::new();
        BufReader::new(program.0.stdout.take().unwrap())
            .read_line(&mut said)
            .unwrap();
        assert_eq!(said, "ready\n", "the threads were not started");
        program
    }
}

impl Drop for OtherProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Row "Time and size". The watchdog is the first process's and comes with the process's use.
///
/// Another program of the user's starts many threads once the child is locked down. In a user
/// namespace of its own the child's limit counts its own threads only; under Landlock the kernel
/// would count all of the user's, so no limit is set there and the child starts threads as before.
#[test]
fn the_threads_of_other_programs_do_not_count_against_the_limit_on_threads() {
    let mut inherited = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `inherited` is a valid place for the answer.
    assert_eq!(
        unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut inherited) },
        0
    );
    for (rule, name) in rules() {
        eprintln!("under {name}");
        let place = Place::new();
        let lockdown = place
            .lockdown(rule)
            .max_address_space(4 << 30)
            .max_threads(40);
        let (go, when) = ipc::channel().unwrap();
        let mut other = None;
        let run = start_then(&place, lockdown, "", Some(when), || {
            other = Some(OtherProgram::with_threads(200));
            go.send((100, ThreadStack::Small)).unwrap();
        })
        .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        drop(other);
        run.says("map 256 MiB", "ok");
        run.says("map 64 GiB", "ENOMEM");
        let limit = run.number("thread limit");
        let hard_limit = run.number("hard thread limit");
        // SAFETY: `getuid` takes no arguments.
        let root = unsafe { libc::getuid() } == 0;
        match rule {
            PathRule::MountNamespaceElseLandlock => {
                assert_eq!((limit, hard_limit), (40, 40));
                if root {
                    eprintln!("skipped: the kernel does not limit the threads of root");
                } else {
                    run.says("more threads", "EAGAIN");
                    // Its own few threads count, the other program's 200 do not.
                    assert!((30..40).contains(&run.number("threads started")));
                }
            },
            PathRule::Landlock => {
                assert_eq!(
                    (limit, hard_limit),
                    (inherited.rlim_cur, inherited.rlim_max),
                    "the test's own limits"
                );
                if !root {
                    run.says("more threads", "ok");
                    assert_eq!(run.number("threads started"), 100);
                }
            },
        }
    }
}

/// What section 8.3 says is left without the limit on threads: the limit on addresses bounds
/// threads that have an ordinary stack, at no more than that limit divided by the size of one.
/// Under Landlock there is no other limit of the process's own.
#[test]
fn threads_with_the_default_stack_end_at_the_limit_on_addresses() {
    const ADDRESSES: u64 = 4 << 30;
    let place = Place::new();
    let lockdown = place
        .lockdown(PathRule::Landlock)
        .max_address_space(ADDRESSES);
    if !rules().iter().any(|(rule, _)| *rule == PathRule::Landlock) {
        eprintln!("skipped: no Landlock here");
        return;
    }
    let (go, when) = ipc::channel().unwrap();
    let run = start_then(&place, lockdown, "", Some(when), || {
        go.send((4000, ThreadStack::OfTheCLibrary)).unwrap();
    })
    .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
    run.says("more threads", "EAGAIN");
    let started = run.number("threads started");
    let most = ADDRESSES / run.number("stack size");
    assert!(
        (30..most).contains(&started),
        "{started} threads started, the addresses hold fewer than {most}"
    );
}

/// A kernel before Linux 6.3, stood for by a filter that answers as it does: `ipc-channel` makes
/// shared memory without the seal, and the list lets it through there.
#[test]
fn on_a_kernel_without_the_seal_shared_memory_is_made_without_it() {
    under_each_rule("old-kernel", |_, run, _| {
        run.says("memfd_create without the seal", "ok");
        run.says("memfd_create of a program", "EPERM");
        run.says("memfd_create", "ok");
        run.says("shared memory", "ok");
    });
}

/// System calls that are not on the list, and those that are allowed for some arguments only.
#[test]
fn a_system_call_that_is_not_listed_is_refused() {
    under_each_rule("", |_, run, _| {
        for name in [
            "kill the test",
            "tgkill the test",
            "ptrace",
            "unshare",
            "personality",
            "mount",
            "io_uring",
            "keep alive after the launcher",
            "ioctl TIOCSTI",
            "set a limit",
            "name a process to signal",
            "read another process",
        ] {
            run.says(name, "EPERM");
        }
        run.says("openat2", "Function not implemented (os error 38)");
        run.logged("system call ");
    });
}

/// The media process has one way to the first process that is not a channel: the writing end of
/// the sound's pipe, which its lockdown keeps. The launcher's copy goes with the launcher, so the
/// pipe ends with the child.
#[test]
fn the_pipe_of_the_sound_is_kept_and_ends_with_the_child() {
    for (rule, name) in rules() {
        eprintln!("under {name}");
        let place = Place::new();
        let run = start(&place, place.lockdown(rule), "")
            .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        run.says("sound pipe", "none");

        let mut ends = [0; 2];
        // SAFETY: `pipe2` writes two numbers into the array.
        assert_eq!(
            unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) },
            0
        );
        // SAFETY: both descriptors are new and have no other owner.
        let (read, write) =
            unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) };
        let run = start(&place, place.lockdown(rule).sound(write), "")
            .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        run.says("sound pipe", "ok");
        let mut heard = String::new();
        // It ends: nobody else holds the writing end.
        File::from(read).read_to_string(&mut heard).unwrap();
        assert_eq!(heard, "sound");
    }
}

/// The media process has no way to be started without its lockdown.
#[test]
fn a_media_child_is_not_started_open() {
    let (reply, _replies) = ipc::channel::<Vec<String>>().unwrap();
    let place = Place::new();
    let tries = Tries {
        reply,
        directory: place.path().to_str().unwrap().to_owned(),
        abstract_name: place.abstract_name.clone(),
        test_process: std::process::id() as i32,
        threads_when: None,
    };
    let started = Launcher::new().program(Some(PathBuf::from(CHILD))).spawn(
        ChildKind::Media,
        Confinement::Open,
        tries,
    );
    let Err(error) = started else {
        panic!("the child started");
    };
    assert!(
        error
            .to_string()
            .contains("not started without its lockdown"),
        "{error}"
    );
}

/// No descriptor from before the lockdown is left to reach a file through.
#[test]
fn a_directory_that_was_held_before_cannot_be_used() {
    under_each_rule("hold-root", |_, run, _| {
        run.says("open through a held directory", "ENOTDIR");
    });
}

#[test]
fn a_child_that_has_started_a_thread_is_not_started() {
    let place = Place::new();
    let lockdown = place.lockdown(PathRule::MountNamespaceElseLandlock);
    let Err((error, log)) = start(&place, lockdown, "thread") else {
        panic!("the child started");
    };
    assert!(
        error.to_string().contains("has 2 threads"),
        "{error}\n{log}"
    );
}

/// The lockdown that the build chooses for a media child is this one.
#[test]
fn the_builds_own_lockdown_gives_a_media_child_this_one() {
    let place = Place::new();
    let run = start(&place, place.lockdown(PathRule::default()), "system")
        .unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
    run.logged("the listed files can be read");
    run.says(
        "read unlisted",
        if run.log.contains("(Landlock)") {
            "EACCES"
        } else {
            "ENOENT"
        },
    );
}

/// A list that would be no list is refused before anything is started.
#[test]
fn a_list_that_names_the_root_starts_nothing() {
    let place = Place::new();
    let lockdown = place.lockdown(PathRule::default()).read("/");
    let Err((error, _)) = start(&place, lockdown, "") else {
        panic!("the child started");
    };
    assert!(
        error
            .to_string()
            .contains("cannot be on the media process's list"),
        "{error}"
    );
}
