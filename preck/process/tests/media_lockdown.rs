// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the media process's lockdown (issue #460) against a real child,
//! `preck-process-media-child`, one for each row of the table of section 8.3 of
//! `docs/design/process-broker.md`.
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
use std::io;
use std::os::fd::AsRawFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::{SocketAddr, UnixListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use ipc_channel::ipc;
use preck_process::{
    ChildKind, Confinement, Launcher, Lockdown, MediaLockdown, PathRule, StartError,
};

use crate::media_probe::{BEFORE_VARIABLE, Tries};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-media-child");

/// The media lockdown, with the child's standard error in a file and the test's wish for what the
/// child does first.
struct ForTest {
    lockdown: MediaLockdown,
    standard_error: PathBuf,
    before: String,
}

impl Lockdown for ForTest {
    fn prepare(&self, kind: ChildKind, command: &mut Command) -> io::Result<()> {
        command.stderr(Stdio::from(File::create(&self.standard_error)?));
        command.env(BEFORE_VARIABLE, &self.before);
        // As a user's session would have them.
        command
            .env("DISPLAY", ":0")
            .env("WAYLAND_DISPLAY", "wayland-0");
        // What a user's environment says must not widen the list.
        command
            .env("PRECK_MEDIA_SOUND", "/nowhere")
            .env("PRECK_MEDIA_PATH_RULE", "landlock");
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
        // A program that would run if it were let: it is on the list, so only the rule against
        // starting programs stands in its way.
        let program = path.join("listed/program");
        std::fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let abstract_name = format!("preck-media-test-{}", path.display());
        let address = SocketAddr::from_abstract_name(&abstract_name).unwrap();
        let listeners = vec![
            UnixListener::bind(path.join("sound")).unwrap(),
            UnixListener::bind(path.join("other")).unwrap(),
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

    /// The default list and `listed/`, named by way of the link.
    fn lockdown(&self, rule: PathRule) -> MediaLockdown {
        MediaLockdown::new()
            .read(self.path().join("way"))
            .path_rule(rule)
    }
}

struct Run {
    report: Vec<String>,
    log: String,
}

impl Run {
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
    let standard_error = place.path().join("standard-error");
    let (reply, replies) = ipc::channel::<Vec<String>>().unwrap();
    let tries = Tries {
        reply,
        directory: place.path().to_str().unwrap().to_owned(),
        abstract_name: place.abstract_name.clone(),
        test_process: std::process::id() as i32,
    };
    // A descriptor that is not closed on `exec`, which the child must not get.
    let root = File::open("/").unwrap();
    // SAFETY: `root` is open; 101 is a number that nothing else here uses.
    assert_eq!(unsafe { libc::dup2(root.as_raw_fd(), 101) }, 101);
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
        for name in ["write listed", "create", "mkdir", "unlink", "rename"] {
            run.says(name, refused);
        }
        if rule == PathRule::MountNamespaceElseLandlock {
            run.says("writable mounts", "0");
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
        run.logged("/listed/program\") was refused (EPERM)");
        run.says("thread", "ok");
    });
}

/// Row "Sockets", with no sound.
#[test]
fn without_a_sound_server_no_socket_can_be_made_or_connected() {
    under_each_rule("", |_, run, _| {
        for name in [
            "socket AF_INET",
            "socket AF_INET6",
            "socket AF_NETLINK",
            "socket AF_PACKET",
            "socket AF_UNIX stream",
            "socket AF_UNIX datagram",
            "socket AF_UNIX seqpacket",
            "socketpair datagram",
            "bind",
            "listen",
            "accept",
        ] {
            run.says(name, "EPERM");
        }
        for name in ["connect sound", "connect other", "connect abstract"] {
            run.says(name, "EPERM");
        }
        run.says("socketpair stream", "ok");
        run.says("socketpair seqpacket", "ok");
        run.says("channel", "ok");
        run.logged("socket(family AF_INET) was refused (EPERM)");
    });
}

/// Row "Sockets", with sound: the one connection is to the sound server.
#[test]
fn the_only_socket_that_can_be_reached_is_the_sound_servers() {
    if !rules()
        .iter()
        .any(|(rule, _)| *rule == PathRule::MountNamespaceElseLandlock)
    {
        return;
    }
    let place = Place::new();
    let lockdown = place
        .lockdown(PathRule::MountNamespaceElseLandlock)
        .sound_server(place.path().join("sound"));
    let run = start(&place, lockdown, "").unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
    run.says("socket AF_UNIX stream", "ok");
    run.says("connect sound", "ok");
    run.says("connect other", "ENOENT");
    run.says("connect abstract", "ECONNREFUSED");
    for name in [
        "socket AF_INET",
        "socket AF_INET stream",
        "socket AF_UNIX datagram",
        "socket AF_UNIX seqpacket",
        "bind",
        "listen",
    ] {
        run.says(name, "EPERM");
    }
}

/// Where there is no namespace, a child that is to have sound is not started: Landlock does not
/// keep it from the other sockets of the system.
#[test]
fn with_sound_and_no_namespace_the_child_is_not_started() {
    let place = Place::new();
    let lockdown = place
        .lockdown(PathRule::MountNamespaceElseLandlock)
        .sound_server(place.path().join("sound"));
    let Err((error, log)) = start(&place, lockdown, "no-namespace") else {
        panic!("the child started");
    };
    assert!(
        error.to_string().contains("Landlock alone cannot keep"),
        "{error}\n{log}"
    );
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
        run.says("connect other", "EPERM");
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
        for name in ["memfd_create", "ftruncate", "thread", "channel"] {
            run.says(name, "ok");
        }
    });
}

/// Row "Time and size". The watchdog is the first process's and comes with the process's use.
#[test]
fn the_address_space_and_the_threads_are_limited() {
    for (rule, name) in rules() {
        eprintln!("under {name}");
        let place = Place::new();
        let lockdown = place
            .lockdown(rule)
            .max_address_space(4 << 30)
            .max_threads(40);
        let run =
            start(&place, lockdown, "").unwrap_or_else(|(error, log)| panic!("{error}\n{log}"));
        run.says("map 256 MiB", "ok");
        run.says("map 64 GiB", "ENOMEM");
        // SAFETY: `getuid` takes no arguments.
        if unsafe { libc::getuid() } == 0 {
            eprintln!("skipped: the kernel does not limit the threads of root");
        } else {
            run.says("more threads", "EAGAIN");
        }
    }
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
            "mount",
            "io_uring",
            "keep alive after the launcher",
            "ioctl TIOCSTI",
            "set a limit",
        ] {
            run.says(name, "EPERM");
        }
        run.logged("system call ");
    });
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
