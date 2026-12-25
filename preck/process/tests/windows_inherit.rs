// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a process inherits from the first process on Windows (issue #1066): a content process
//! only what the launcher names, however it is started, and another program that the first
//! process starts nothing, also while a content process is starting.
#![cfg(windows)]

#[path = "../test-support/probe.rs"]
mod probe;
// Only who holds what is asked here, not what each handle is.
#[allow(dead_code)]
#[path = "../test-support/windows_handles.rs"]
mod windows_handles;

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::windows::io::{AsRawHandle, AsRawSocket, RawHandle};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use ipc_channel::ipc;
use preck_process::{
    ChildKind, ChildProcess, Confinement, Inherited, Launcher, Lockdown, WindowsTestToken,
    lockdown_for_this_system, start_program,
};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::System::Threading::{GetProcessId, TerminateProcess};

use crate::probe::{PLAIN_VARIABLE, PlainLockdown, Probe};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-test-child");

/// A program that waits until it is ended, when it is given `--bystander`.
const BYSTANDER: &str = env!("CARGO_BIN_EXE_preck-process-windows-lockdown-child");

/// How the launcher makes the child is the lockdown's own; the test child enters a lockdown
/// that does nothing.
struct StartedBy(Arc<dyn Lockdown>);

impl Lockdown for StartedBy {
    fn prepare(&self, kind: ChildKind, command: &mut Command) -> std::io::Result<()> {
        command.env(PLAIN_VARIABLE, "1");
        self.0.prepare(kind, command)
    }

    fn start(
        &self,
        kind: ChildKind,
        command: &mut Command,
        inherited: &Inherited,
    ) -> std::io::Result<ChildProcess> {
        self.0.start(kind, command, inherited)
    }

    fn adopt(&self, kind: ChildKind, child: &ChildProcess) -> std::io::Result<()> {
        self.0.adopt(kind, child)
    }
}

/// A content process that the launcher has started and that stays until it is ended.
fn content_process(lockdown: Option<Arc<dyn Lockdown>>) -> ChildProcess {
    let (reply, replies) = ipc::channel::<String>().expect("a channel");
    let confinement = match lockdown {
        Some(_) => Confinement::LockedDown,
        None => Confinement::Open,
    };
    let child = Launcher::new()
        .program(Some(PathBuf::from(CHILD)))
        .lockdown(lockdown)
        .spawn(
            ChildKind::Content,
            confinement,
            Probe {
                log: PathBuf::new(),
                reply,
                end_before_started: false,
                descriptors: None,
                say: Some("half".to_owned()),
            },
        )
        .expect("the launcher starts the child");
    replies.recv().expect("the child answers");
    child
}

/// Three sockets that may be inherited, and what keeps them open.
fn inheritable_sockets() -> ([usize; 3], (TcpListener, TcpStream, TcpStream)) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a socket");
    let address = listener.local_addr().expect("an address");
    let connected = TcpStream::connect(address).expect("a connection");
    let (accepted, _) = listener.accept().expect("the connection is accepted");
    let sockets = [
        listener.as_raw_socket() as usize,
        connected.as_raw_socket() as usize,
        accepted.as_raw_socket() as usize,
    ];
    for socket in sockets {
        // SAFETY: a plain call on a socket that this function owns.
        #[allow(unsafe_code)]
        let set = unsafe {
            SetHandleInformation(
                socket as RawHandle,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            )
        };
        assert!(set != 0, "{}", std::io::Error::last_os_error());
    }
    (sockets, (listener, connected, accepted))
}

/// Which of the first process's `handles` the process `process` holds too: the same objects.
fn which_are_held(process: RawHandle, pid: u32, handles: &[usize]) -> Vec<bool> {
    let held = windows_handles::held_by(process, pid).expect("its handles can be asked about");
    handles
        .iter()
        .map(|handle| held.iter().any(|one| one.shared_with.contains(handle)))
        .collect()
}

/// Which of `handles` a program holds that Rust's `Command::spawn` starts now.
fn held_by_a_program_that_rust_starts(handles: &[usize]) -> Vec<bool> {
    let mut program = Command::new(BYSTANDER)
        .arg("--bystander")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a program starts");
    let held = which_are_held(program.as_raw_handle(), program.id(), handles);
    let _ = program.kill();
    let _ = program.wait();
    held
}

/// Which of `handles` a program holds that `start_program` starts now.
fn held_by_a_program_that_the_window_starts(handles: &[usize]) -> Vec<bool> {
    let program = start_program(&PathBuf::from(BYSTANDER), &["--bystander".as_ref()])
        .expect("a program starts");
    let process = program.as_raw_handle();
    // SAFETY: a plain call on a handle that `program` owns.
    #[allow(unsafe_code)]
    let pid = unsafe { GetProcessId(process) };
    let held = which_are_held(process, pid, handles);
    // SAFETY: the same.
    #[allow(unsafe_code)]
    unsafe {
        TerminateProcess(process, 1);
    }
    held
}

/// A socket of the first process that may be inherited is in no content process, whichever way
/// the content process is started. A program that Rust starts gets it, which shows that the
/// test would see one.
#[test]
fn no_start_of_a_content_process_passes_on_a_socket() {
    let (sockets, _open) = inheritable_sockets();
    assert_eq!(
        held_by_a_program_that_rust_starts(&sockets),
        [true; 3],
        "the test does not see a socket that is inherited"
    );

    let ways: [(&str, Option<Arc<dyn Lockdown>>); 4] = [
        ("without a lockdown", None),
        (
            "with a lockdown that leaves the start as it is",
            Some(Arc::new(StartedBy(Arc::new(PlainLockdown)))),
        ),
        (
            "with the test token",
            Some(Arc::new(StartedBy(Arc::new(WindowsTestToken)))),
        ),
        (
            "with the lockdown of --sandbox",
            Some(Arc::new(StartedBy(
                lockdown_for_this_system().expect("Windows has a lockdown"),
            ))),
        ),
    ];
    let mut inherited = Vec::new();
    for (way, lockdown) in ways {
        let mut child = content_process(lockdown);
        let held = which_are_held(child.as_raw_handle(), child.pid(), &sockets);
        child.kill();
        if held != [false; 3] {
            inherited.push((way, held));
        }
    }
    assert!(
        inherited.is_empty(),
        "a content process holds a socket of the first process (listening, connected, \
         accepted): {inherited:?}"
    );
}

/// What the two programs that are started in the middle of a start hold of what the content
/// process is to inherit.
#[derive(Default)]
struct InTheMiddle {
    by_rust: Vec<bool>,
    by_the_window: Vec<bool>,
}

/// Starts the child as the launcher does without a lockdown, and before that, while the ends
/// of the child's channels may be inherited, starts the two other programs.
struct ProgramsStartInTheMiddle(Arc<Mutex<InTheMiddle>>);

impl Lockdown for ProgramsStartInTheMiddle {
    fn prepare(&self, _kind: ChildKind, command: &mut Command) -> std::io::Result<()> {
        command.env(PLAIN_VARIABLE, "1");
        Ok(())
    }

    fn start(
        &self,
        kind: ChildKind,
        command: &mut Command,
        inherited: &Inherited,
    ) -> std::io::Result<ChildProcess> {
        let handles: Vec<usize> = inherited
            .handles()
            .iter()
            .map(|&handle| handle as usize)
            .collect();
        *self.0.lock().expect("not poisoned") = InTheMiddle {
            by_rust: held_by_a_program_that_rust_starts(&handles),
            by_the_window: held_by_a_program_that_the_window_starts(&handles),
        };
        PlainLockdown.start(kind, command, inherited)
    }
}

/// A program that the first process starts with `start_program` while a content process is
/// starting holds none of the content process's channels. One that Rust starts at the same
/// moment holds all three, which shows that it is such a moment.
#[test]
fn a_program_that_starts_while_a_content_process_starts_gets_none_of_it() {
    let seen = Arc::new(Mutex::new(InTheMiddle::default()));
    let mut child = content_process(Some(Arc::new(ProgramsStartInTheMiddle(seen.clone()))));
    child.kill();
    let seen = seen.lock().expect("not poisoned");
    assert_eq!(seen.by_rust, [true; 3], "the test does not see a channel");
    assert_eq!(
        seen.by_the_window, [false; 3],
        "a program that the window starts holds a channel of a content process (control \
         pipe, reports, what it is told)"
    );
}

/// A program that the window starts gets no other handle either.
#[test]
fn a_program_that_the_window_starts_gets_no_socket() {
    let (sockets, _open) = inheritable_sockets();
    assert_eq!(
        held_by_a_program_that_the_window_starts(&sockets),
        [false; 3],
        "a program that the window starts holds a socket of the first process"
    );
}
