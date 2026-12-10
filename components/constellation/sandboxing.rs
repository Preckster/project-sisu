/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ffi::OsStr;
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use std::{env, io, process, thread};

#[cfg(any(
    target_os = "macos",
    all(
        not(target_os = "windows"),
        not(target_os = "ios"),
        not(target_os = "android"),
        not(target_env = "ohos"),
        not(target_arch = "arm"),
        not(target_arch = "aarch64"),
        not(target_arch = "riscv32"),
        not(target_arch = "riscv64")
    )
))]
use gaol::profile::{Operation, PathPattern, Profile};
use ipc_channel::ipc::{IpcOneShotServer, IpcReceiver, IpcSender};
use ipc_channel::{IpcError, TryRecvError};
use log::error;
use serde::{Deserialize, Serialize};
use servo_config::opts::Opts;
use servo_config::prefs::Preferences;

use crate::event_loop::NewScriptEventLoopProcessInfo;
use crate::process_manager::Process;
use crate::serviceworker::ServiceWorkerUnprivilegedContent;
use crate::sharedworker::SharedWorkerUnprivilegedContent;

#[derive(Deserialize, Serialize)]
#[expect(clippy::large_enum_variant)]
pub enum UnprivilegedContent {
    ScriptEventLoop(NewScriptEventLoopProcessInfo),
    ServiceWorker(ServiceWorkerUnprivilegedContent),
    SharedWorker(SharedWorkerUnprivilegedContent),
}

impl UnprivilegedContent {
    pub fn opts(&self) -> Opts {
        match self {
            UnprivilegedContent::ScriptEventLoop(content) => content.opts.clone(),
            UnprivilegedContent::ServiceWorker(content) => content.opts.clone(),
            UnprivilegedContent::SharedWorker(content) => content.opts.clone(),
        }
    }

    pub fn prefs(&self) -> &Preferences {
        match self {
            UnprivilegedContent::ScriptEventLoop(content) => &content.prefs,
            UnprivilegedContent::ServiceWorker(content) => &content.prefs,
            UnprivilegedContent::SharedWorker(content) => &content.prefs,
        }
    }
}

/// What a new content process says to the constellation, on the channel that it connects to.
#[derive(Deserialize, Serialize)]
pub enum ContentProcessMessage {
    /// The first message: the process is there, and this is where to send what it is to run.
    Connected(IpcSender<UnprivilegedContent>),
    /// The last: the process has set itself up (the sandbox, if any, is on, and the JavaScript
    /// engine is up) and is about to run what it was sent.
    Started,
}

/// How long a new content process has to connect back to the constellation, and then to start,
/// before the start counts as failed. Each of the two takes a fraction of a second.
const CONTENT_PROCESS_START_TIMEOUT: Duration = Duration::from_secs(15);

/// How often the constellation looks at a content process that has not yet connected or started.
const CONTENT_PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The error for a content process that could not be started, with the reason in its message.
/// The message is also logged, so that it is seen whatever the caller does with the error.
fn content_process_error(kind: io::ErrorKind, reason: impl std::fmt::Display) -> IpcError {
    let message = format!("Could not start a content process: {reason}");
    error!("{message}");
    IpcError::Io(io::Error::new(kind, message))
}

/// The one-shot server that a new content process connects to, and the token that names it.
fn content_process_server() -> Result<(IpcOneShotServer<ContentProcessMessage>, String), IpcError> {
    IpcOneShotServer::new().map_err(|error| {
        content_process_error(
            error.kind(),
            format!("the connection point for it could not be made ({error})"),
        )
    })
}

/// Look at a content process that has not yet finished a step of its start: an error if it has
/// ended, or if `deadline` has passed. An unsandboxed child that is past its time is killed.
fn check_content_process_is_starting(
    process: &mut Process,
    deadline: Instant,
    step: &str,
) -> Result<(), IpcError> {
    if let Some(status) = process.exit_status() {
        return Err(content_process_error(
            io::ErrorKind::ConnectionAborted,
            format!(
                "process {} ended before it could {step} ({status})",
                process.pid()
            ),
        ));
    }
    if Instant::now() >= deadline {
        process.kill();
        return Err(content_process_error(
            io::ErrorKind::TimedOut,
            format!(
                "process {} did not {step} within {} seconds",
                process.pid(),
                CONTENT_PROCESS_START_TIMEOUT.as_secs()
            ),
        ));
    }
    Ok(())
}

/// Wait for a content process that has been started to connect to `server`, for at most
/// [`CONTENT_PROCESS_START_TIMEOUT`]. Without a limit, a child that dies or never runs leaves the
/// constellation waiting for ever.
///
/// The thread that waits for the connection cannot be stopped from outside; if the child never
/// connects, it ends with the process.
fn wait_for_content_process(
    server: IpcOneShotServer<ContentProcessMessage>,
    process: &mut Process,
) -> Result<
    (
        IpcReceiver<ContentProcessMessage>,
        IpcSender<UnprivilegedContent>,
    ),
    IpcError,
> {
    let (result_sender, result_receiver) = channel();
    thread::Builder::new()
        .name("ContentProcessAccept".to_owned())
        .spawn(move || {
            let _ = result_sender.send(server.accept());
        })
        .map_err(|error| {
            content_process_error(
                error.kind(),
                format!("the thread that waits for it could not be started ({error})"),
            )
        })?;

    let deadline = Instant::now() + CONTENT_PROCESS_START_TIMEOUT;
    loop {
        match result_receiver.recv_timeout(CONTENT_PROCESS_POLL_INTERVAL) {
            Ok(Ok((receiver, ContentProcessMessage::Connected(sender)))) => {
                return Ok((receiver, sender));
            },
            Ok(Ok((_, ContentProcessMessage::Started))) => {
                return Err(content_process_error(
                    io::ErrorKind::InvalidData,
                    format!("process {} sent a message out of turn", process.pid()),
                ));
            },
            Ok(Err(error)) => {
                return Err(content_process_error(
                    io::ErrorKind::ConnectionAborted,
                    format!("process {} did not connect ({error})", process.pid()),
                ));
            },
            Err(RecvTimeoutError::Disconnected) => {
                return Err(content_process_error(
                    io::ErrorKind::ConnectionAborted,
                    format!("the thread that waits for process {} ended", process.pid()),
                ));
            },
            Err(RecvTimeoutError::Timeout) => {},
        }
        check_content_process_is_starting(process, deadline, "connect")?;
    }
}

/// Wait for a content process that has been sent what it is to run to say that it has set itself
/// up, for at most [`CONTENT_PROCESS_START_TIMEOUT`]. A process that is sandboxed can fail here
/// and end, because it is the process itself that enters the sandbox; its end closes the channel
/// and is seen at once.
fn wait_for_content_process_to_start(
    receiver: &IpcReceiver<ContentProcessMessage>,
    process: &mut Process,
) -> Result<(), IpcError> {
    let deadline = Instant::now() + CONTENT_PROCESS_START_TIMEOUT;
    loop {
        match receiver.try_recv_timeout(CONTENT_PROCESS_POLL_INTERVAL) {
            Ok(ContentProcessMessage::Started) => return Ok(()),
            Ok(ContentProcessMessage::Connected(_)) => {
                return Err(content_process_error(
                    io::ErrorKind::InvalidData,
                    format!("process {} sent a message out of turn", process.pid()),
                ));
            },
            Err(TryRecvError::Empty) => {},
            Err(TryRecvError::IpcError(error)) => {
                return Err(content_process_error(
                    io::ErrorKind::ConnectionAborted,
                    format!(
                        "process {} ended before it could start ({error})",
                        process.pid()
                    ),
                ));
            },
        }
        check_content_process_is_starting(process, deadline, "start")?;
    }
}

/// Start this program again, without a sandbox, as a content process that is to connect to the
/// one-shot server that `token` names.
fn spawn_unsandboxed(token: String) -> Result<Process, IpcError> {
    let path_to_self = env::current_exe().map_err(|error| {
        content_process_error(
            error.kind(),
            format!("the path of the program to run for it is not known ({error})"),
        )
    })?;
    spawn_unsandboxed_program(&path_to_self, token)
}

fn spawn_unsandboxed_program(program: &Path, token: String) -> Result<Process, IpcError> {
    let mut child_process = process::Command::new(program);
    setup_common(&mut child_process, token);
    crate::process_lifetime::before_spawn(&mut child_process);

    #[allow(clippy::zombie_processes)]
    let child = child_process.spawn().map_err(|error| {
        content_process_error(
            error.kind(),
            format!(
                "the program {} could not be run ({error})",
                program.display()
            ),
        )
    })?;
    crate::process_lifetime::after_spawn(&child);
    Ok(Process::Unsandboxed(child))
}

/// Our content process sandbox profile on Mac. As restrictive as possible.
#[cfg(target_os = "macos")]
pub fn content_process_sandbox_profile() -> Profile {
    use std::path::PathBuf;

    use embedder_traits::resources;
    use gaol::platform;

    let mut operations = vec![
        Operation::FileReadAll(PathPattern::Literal(PathBuf::from("/dev/urandom"))),
        Operation::FileReadAll(PathPattern::Subpath(PathBuf::from("/Library/Fonts"))),
        Operation::FileReadAll(PathPattern::Subpath(PathBuf::from("/System/Library/Fonts"))),
        Operation::FileReadAll(PathPattern::Subpath(PathBuf::from(
            "/System/Library/Frameworks/ApplicationServices.framework",
        ))),
        Operation::FileReadAll(PathPattern::Subpath(PathBuf::from(
            "/System/Library/Frameworks/CoreGraphics.framework",
        ))),
        Operation::FileReadMetadata(PathPattern::Literal(PathBuf::from("/"))),
        Operation::FileReadMetadata(PathPattern::Literal(PathBuf::from("/Library"))),
        Operation::FileReadMetadata(PathPattern::Literal(PathBuf::from("/System"))),
        Operation::FileReadMetadata(PathPattern::Literal(PathBuf::from("/etc"))),
        Operation::SystemInfoRead,
        Operation::PlatformSpecific(platform::macos::Operation::MachLookup(
            b"com.apple.FontServer".to_vec(),
        )),
    ];

    operations.extend(
        resources::sandbox_access_files()
            .into_iter()
            .map(|p| Operation::FileReadAll(PathPattern::Literal(p))),
    );
    operations.extend(
        resources::sandbox_access_files_dirs()
            .into_iter()
            .map(|p| Operation::FileReadAll(PathPattern::Subpath(p))),
    );

    Profile::new(operations).expect("Failed to create sandbox profile!")
}

/// Our content process sandbox profile on Linux. As restrictive as possible.
#[cfg(all(
    not(target_os = "macos"),
    not(target_os = "windows"),
    not(target_os = "ios"),
    not(target_os = "android"),
    not(target_env = "ohos"),
    not(target_arch = "arm"),
    not(target_arch = "aarch64"),
    not(target_arch = "riscv32"),
    not(target_arch = "riscv64")
))]
pub fn content_process_sandbox_profile() -> Profile {
    use std::path::PathBuf;

    use embedder_traits::resources;

    let mut operations = vec![Operation::FileReadAll(PathPattern::Literal(PathBuf::from(
        "/dev/urandom",
    )))];

    operations.extend(
        resources::sandbox_access_files()
            .into_iter()
            .map(|p| Operation::FileReadAll(PathPattern::Literal(p))),
    );
    operations.extend(
        resources::sandbox_access_files_dirs()
            .into_iter()
            .map(|p| Operation::FileReadAll(PathPattern::Subpath(p))),
    );

    Profile::new(operations).expect("Failed to create sandbox profile!")
}

#[cfg(any(
    target_os = "windows",
    target_os = "ios",
    target_os = "android",
    target_env = "ohos",
    target_arch = "arm",
    target_arch = "riscv32",
    target_arch = "riscv64",

    // exclude apple arm devices
    all(target_arch = "aarch64", not(target_os = "macos"))
))]
pub fn content_process_sandbox_profile() {
    log::error!("Sandboxed multiprocess is not supported on this platform.");
    process::exit(1);
}

#[cfg(any(
    target_os = "windows",
    target_os = "android",
    target_env = "ohos",
    target_arch = "arm",
    target_arch = "aarch64",
    target_arch = "riscv32",
    target_arch = "riscv64"
))]
pub fn spawn_multiprocess(
    content: UnprivilegedContent,
) -> Result<crate::process_manager::Process, ipc_channel::IpcError> {
    let (server, token) = content_process_server()?;

    let mut process = spawn_unsandboxed(token)?;
    let (receiver, sender) = wait_for_content_process(server, &mut process)?;
    sender.send(content)?;
    wait_for_content_process_to_start(&receiver, &mut process)?;

    Ok(process)
}

#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "ios"),
    not(target_os = "android"),
    not(target_env = "ohos"),
    not(target_arch = "arm"),
    not(target_arch = "aarch64"),
    not(target_arch = "riscv32"),
    not(target_arch = "riscv64")
))]
pub fn spawn_multiprocess(
    content: UnprivilegedContent,
) -> Result<crate::process_manager::Process, ipc_channel::IpcError> {
    use gaol::sandbox::{self, Sandbox, SandboxMethods};

    // TODO: Move this impl out of the function. It is only currently here to avoid
    // duplicating the feature flagging.
    #[allow(non_local_definitions)]
    impl CommandMethods for gaol::sandbox::Command {
        fn arg<T>(&mut self, arg: T)
        where
            T: AsRef<OsStr>,
        {
            self.arg(arg);
        }

        fn env<T, U>(&mut self, key: T, val: U)
        where
            T: AsRef<OsStr>,
            U: AsRef<OsStr>,
        {
            self.env(key, val);
        }
    }

    let (server, token) = content_process_server()?;

    // If there is a sandbox, use the `gaol` API to create the child process.
    let mut process = if content.opts().sandbox {
        let mut command = sandbox::Command::me().map_err(|error| {
            content_process_error(
                error.kind(),
                format!("the program to run for it was not found ({error})"),
            )
        })?;
        setup_common(&mut command, token);

        let profile = content_process_sandbox_profile();
        Process::Sandboxed(
            Sandbox::new(profile)
                .start(&mut command)
                .map_err(|error| {
                    content_process_error(
                        error.kind(),
                        format!("the sandbox did not start it ({error})"),
                    )
                })?
                .pid as u32,
        )
    } else {
        spawn_unsandboxed(token)?
    };

    let (receiver, sender) = wait_for_content_process(server, &mut process)?;
    sender.send(content)?;
    wait_for_content_process_to_start(&receiver, &mut process)?;

    Ok(process)
}

#[cfg(target_os = "ios")]
pub fn spawn_multiprocess(_content: UnprivilegedContent) -> Result<Process, Error> {
    log::error!("Multiprocess is not supported on iOS.");
    process::exit(1);
}

fn setup_common<C: CommandMethods>(command: &mut C, token: String) {
    C::arg(command, "--content-process");
    C::arg(command, token);

    if let Ok(value) = env::var("RUST_BACKTRACE") {
        C::env(command, "RUST_BACKTRACE", value);
    }

    if let Ok(value) = env::var("RUST_LOG") {
        C::env(command, "RUST_LOG", value);
    }
}

/// A trait to unify commands launched as multiprocess with or without a sandbox.
trait CommandMethods {
    /// A command line argument.
    fn arg<T>(&mut self, arg: T)
    where
        T: AsRef<OsStr>;

    /// An environment variable.
    fn env<T, U>(&mut self, key: T, val: U)
    where
        T: AsRef<OsStr>,
        U: AsRef<OsStr>;
}

impl CommandMethods for process::Command {
    fn arg<T>(&mut self, arg: T)
    where
        T: AsRef<OsStr>,
    {
        self.arg(arg);
    }

    fn env<T, U>(&mut self, key: T, val: U)
    where
        T: AsRef<OsStr>,
        U: AsRef<OsStr>,
    {
        self.env(key, val);
    }
}

#[cfg(all(test, not(target_os = "ios")))]
mod tests {
    use std::path::Path;
    use std::time::Instant;

    use super::*;

    fn message(error: IpcError) -> String {
        match error {
            IpcError::Io(error) => error.to_string(),
            error => format!("not an I/O error: {error:?}"),
        }
    }

    /// A program that cannot be run is an error that names the content process and the program.
    #[test]
    fn a_program_that_does_not_exist_is_an_error() {
        let program = Path::new("/this/program/does/not/exist");
        let error = spawn_unsandboxed_program(program, "token".to_owned())
            .err()
            .expect("a program that does not exist cannot start");
        let message = message(error);
        assert!(message.contains("Could not start a content process"));
        assert!(message.contains("/this/program/does/not/exist"));
    }

    /// A child that ends without connecting ends the wait at once, with an error that says so,
    /// and does not leave the constellation waiting for ever.
    #[test]
    fn a_process_that_ends_without_connecting_is_an_error() {
        let (server, token) = content_process_server().expect("a one-shot server");
        // The test program does not know `--content-process` and ends at once.
        let mut process = spawn_unsandboxed(token).expect("the test program starts");

        let started = Instant::now();
        let error = wait_for_content_process(server, &mut process)
            .err()
            .expect("a process that does not connect is an error");
        assert!(started.elapsed() < CONTENT_PROCESS_START_TIMEOUT);

        let message = message(error);
        assert!(message.contains("Could not start a content process"));
        assert!(message.contains(&format!("process {}", process.pid())));
        assert!(message.contains("ended before it could connect"));
    }

    /// Plays the part of a content process: connects, then does `then` with the connection.
    fn connect_as_content_process(
        token: String,
        then: impl FnOnce(IpcSender<ContentProcessMessage>) + Send + 'static,
    ) {
        std::thread::spawn(move || {
            let (content_sender, _content_receiver) =
                ipc_channel::ipc::channel::<UnprivilegedContent>().expect("a channel");
            let connection =
                IpcSender::<ContentProcessMessage>::connect(token).expect("the connection point");
            connection
                .send(ContentProcessMessage::Connected(content_sender))
                .expect("to send the first message");
            then(connection);
        });
    }

    /// A process that connects and then ends, as one does that cannot enter its sandbox, is an
    /// error at once, and does not leave the constellation waiting for ever.
    #[test]
    fn a_process_that_ends_before_it_starts_is_an_error() {
        let (server, token) = content_process_server().expect("a one-shot server");
        connect_as_content_process(token.clone(), drop);
        let (receiver, _first_message) = server.accept().expect("it connects");
        // The program that stands in for the process ends at once.
        let mut process = spawn_unsandboxed(token).expect("the test program starts");

        let started = Instant::now();
        let error = wait_for_content_process_to_start(&receiver, &mut process)
            .expect_err("a process that ends before it starts is an error");
        assert!(started.elapsed() < CONTENT_PROCESS_START_TIMEOUT);
        assert!(message(error).contains("ended before it could start"));
    }

    /// A process that connects and says that it has started is started.
    #[test]
    fn a_process_that_says_it_has_started_is_started() {
        let (server, token) = content_process_server().expect("a one-shot server");
        connect_as_content_process(token.clone(), |connection| {
            connection
                .send(ContentProcessMessage::Started)
                .expect("to send the last message");
            // The channel stays open, as a running process's does.
            std::thread::sleep(CONTENT_PROCESS_START_TIMEOUT);
        });
        let (receiver, _first_message) = server.accept().expect("it connects");
        let mut process = spawn_unsandboxed(token).expect("the test program starts");

        wait_for_content_process_to_start(&receiver, &mut process).expect("it has started");
    }
}
