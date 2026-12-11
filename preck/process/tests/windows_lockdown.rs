// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The probe of the Windows lockdown (issue #96, `docs/design/process-lockdown-windows.md`).
//!
//! For each piece of [`WindowsLockdown`], and for the combinations that the design is about, a
//! real child is started under it, twice: through the hook alone, and by the launcher as a
//! content process is. The child tries what a lockdown is to refuse and says what Windows
//! answered. Every answer is printed, one to a line that begins `probe|`, so that the design
//! document can be filled in from the log of a run; what the design relies on is also required.

#![cfg(windows)]

#[path = "../test-support/windows_lockdown_probe.rs"]
mod windows_lockdown_probe;

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::os::windows::io::{AsRawHandle, OwnedHandle, RawHandle};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use ipc_channel::ipc::{self, IpcReceiver, IpcSharedMemory};
use preck_process::{
    ChildKind, ChildProcess, Confinement, Inherited, Launcher, Lockdown, WindowsLockdown,
};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

use crate::windows_lockdown_probe::{
    Answer, DONE, FROM_THE_CHILD, FROM_THE_FIRST_PROCESS, FromChild, HEARD, Probe, Report, Targets,
    WAITING, many_bytes,
};

const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-windows-lockdown-child");

/// How long the probe waits for a child to say something.
const PATIENCE: Duration = Duration::from_secs(60);

/// The shape that the design proposes for a content process that still holds SpiderMonkey,
/// which writes machine code as it runs.
const WITH_AN_ENGINE_THAT_WRITES_CODE: &str =
    "lockdown,untrusted,job,job-ui,policies,no-child,strict-handles";

/// The shape for a content process that holds no SpiderMonkey: the same with the ban on new
/// machine code, without the window system's kernel half, and with the system's fonts only.
const WITHOUT_ONE: &str = concat!(
    "lockdown,untrusted,job,job-ui,policies,no-new-code,no-win32k,system-fonts,no-child,",
    "strict-handles"
);

/// What a child under `job` says of the innermost job that it is in: the two limits of
/// `put_in_a_job` (`0x8`, a number of processes, and `0x400`, no dialogue when it crashes), and
/// the number. Only a job of the child's own says this: the job that the launcher puts every
/// child in (issue #87) has no such number, or there could be no second child.
const THE_LIMITS_OF_ITS_OWN_JOB: &str = "0x408, processes at most: 1";

/// What a child under `job-ui` says of that job's limits on the window system: all eight.
const EVERY_LIMIT_ON_THE_WINDOW_SYSTEM: &str = "0xff";

/// The names of those two answers.
const LIMITS: &str = "about: limits of the innermost job";
const LIMITS_ON_THE_WINDOW_SYSTEM: &str = "about: limits of the innermost job on the window system";

/// What is tried: each token by itself, then each other piece on the plainest token, so that a
/// difference in the answers is that piece's doing, and then the two shapes of the design.
const DESCRIPTIONS: [&str; 21] = [
    "low",
    "restricted",
    "restricted,untrusted",
    "lockdown",
    "lockdown,untrusted",
    "appcontainer",
    "lpac",
    "appcontainer,profile",
    "lpac,profile",
    "low,untrusted",
    "low,job",
    "low,job,job-ui",
    "low,policies",
    "low,no-new-code",
    "low,no-win32k",
    "low,microsoft-only",
    "low,system-fonts",
    "low,no-child",
    "low,strict-handles",
    WITH_AN_ENGINE_THAT_WRITES_CODE,
    WITHOUT_ONE,
];

/// The findings of one child: a name and an outcome for each thing.
type Findings = Vec<(String, String)>;

fn finding<'a>(findings: &'a Findings, name: &str) -> Option<&'a str> {
    findings
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, outcome)| outcome.as_str())
}

/// What the children try things on: another program of the user, a file of the user, and a port
/// on which this process listens.
struct Stage {
    bystander: Child,
    file: tempfile::NamedTempFile,
    listener: TcpListener,
    /// A folder that every AppContainer may read and run programs from, with a copy of the
    /// child in it; and what `icacls` said when it was asked to allow that.
    folder: tempfile::TempDir,
    allowed: String,
    /// Whether text was put in the clipboard, for a child to ask for.
    clipboard: String,
}

impl Stage {
    fn new() -> Stage {
        let bystander = Command::new(CHILD)
            .arg("--bystander")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("another program of the user starts");
        // In the user's own folder for temporary files, which the user's programs can read.
        let mut file = tempfile::NamedTempFile::new().expect("a file of the user");
        file.write_all(b"a file of the user")
            .expect("the file can be written");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port to listen on");
        // The two identifiers are "all application packages" and "all restricted application
        // packages"; the second is the one that a less privileged AppContainer has. The copy
        // is made after the folder is opened to them, so that it inherits the two entries.
        let folder = tempfile::tempdir().expect("a folder of the user");
        let allowed = match Command::new("icacls")
            .arg(folder.path())
            .args([
                "/grant",
                "*S-1-15-2-1:(OI)(CI)(RX)",
                "*S-1-15-2-2:(OI)(CI)(RX)",
                "/Q",
            ])
            .output()
        {
            Ok(output) if output.status.success() => "yes".to_owned(),
            Ok(output) => format!(
                "no: icacls ended with {}: {} {}",
                output.status,
                String::from_utf8_lossy(&output.stdout).trim(),
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            Err(error) => format!("no: icacls could not be run: {error}"),
        };
        let clipboard = text_in_the_clipboard();
        let stage = Stage {
            bystander,
            file,
            listener,
            folder,
            allowed,
            clipboard,
        };
        std::fs::copy(CHILD, stage.copy_of_the_child()).expect("the child can be copied");
        stage
    }

    fn copy_of_the_child(&self) -> String {
        self.folder
            .path()
            .join("preck-process-windows-lockdown-child.exe")
            .display()
            .to_string()
    }

    fn targets(&self, sibling: u32) -> Targets {
        Targets {
            first_process: std::process::id(),
            bystander: self.bystander.id(),
            sibling,
            file_of_the_user: self.file.path().display().to_string(),
            port: self.listener.local_addr().expect("the port").port(),
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = self.bystander.kill();
        let _ = self.bystander.wait();
    }
}

/// Put a word into the clipboard, for a child to ask for, and say whether that was done. Without
/// text there, a child that may read the clipboard and one that may not both get nothing, with
/// different error codes.
///
/// This is done only on a runner of the automated checks, which says in its environment that it
/// is one. On a person's own machine the clipboard is theirs, and a test does not write over it.
fn text_in_the_clipboard() -> String {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return "no: this is no runner of the automated checks, so the clipboard is left alone"
            .to_owned();
    }
    // `clip` is a program of Windows that puts what it reads into the clipboard.
    let mut clip = match Command::new("clip")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(clip) => clip,
        Err(error) => return format!("no: clip could not be run: {error}"),
    };
    let written = clip
        .stdin
        .take()
        .expect("clip has a standard input")
        .write_all(b"preck-probe");
    match (written, clip.wait()) {
        (Ok(()), Ok(status)) if status.success() => "yes".to_owned(),
        (written, status) => format!("no: {written:?}, {status:?}"),
    }
}

/// Start the probe's child through the hook alone, by the three calls that the launcher makes
/// in the first process. The child inherits `inherit` and nothing else.
fn start_alone(
    lockdown: &WindowsLockdown,
    program: &str,
    arguments: &[String],
    inherit: Option<RawHandle>,
) -> io::Result<ChildProcess> {
    let mut command = Command::new(program);
    command.args(arguments);
    lockdown.prepare(ChildKind::Content, &mut command)?;
    let mut child = lockdown.start(
        ChildKind::Content,
        &mut command,
        &Inherited::new(inherit.into_iter().collect()),
    )?;
    if let Err(error) = lockdown.adopt(ChildKind::Content, &child) {
        child.kill();
        return Err(error);
    }
    Ok(child)
}

/// The findings of a child that was started through the hook alone, with another child under
/// the same pieces beside it. The child, which is `program`, writes them to a pipe that it
/// inherits, each as soon as it is known; what a child wrote before it was ended is kept.
fn alone(description: &str, stage: &Stage, program: &str) -> Findings {
    let lockdown = WindowsLockdown::from_description(description).expect("a known description");
    let mut sibling = start_alone(
        &lockdown,
        program,
        &["--sleep-under-the-lockdown".to_owned()],
        None,
    )
    .ok();
    let targets = stage.targets(sibling.as_ref().map_or(0, ChildProcess::pid));

    let (reader, writer) = io::pipe().expect("a pipe");
    let writer = OwnedHandle::from(writer);
    // SAFETY: a plain call on a handle that this function owns.
    #[allow(unsafe_code)]
    let inheritable = unsafe {
        SetHandleInformation(
            writer.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    };
    assert_ne!(inheritable, 0, "the pipe can be made inheritable");

    let arguments = [
        "--alone".to_owned(),
        format!("{:x}", writer.as_raw_handle() as usize),
        format!("{:x}", targets.first_process),
        format!("{:x}", targets.bystander),
        format!("{:x}", targets.sibling),
        format!("{:x}", targets.port),
        targets.file_of_the_user.clone(),
    ];
    let started = start_alone(&lockdown, program, &arguments, Some(writer.as_raw_handle()));
    // The child has its own handle to the writing end, or there is no child.
    drop(writer);

    let mut findings = Findings::new();
    match started {
        Err(error) => findings.push(("start".to_owned(), format!("failed: {error}"))),
        Ok(mut child) => {
            findings.push(("start".to_owned(), "works".to_owned()));
            // The lines come one by one. The sending end is dropped after the last line, or
            // when the pipe closes because the child is gone.
            let (sender, lines) = mpsc::channel();
            thread::spawn(move || {
                for line in BufReader::new(reader).lines() {
                    match line {
                        Ok(line) if line != DONE => {
                            if sender.send(line).is_err() {
                                break;
                            }
                        },
                        _ => break,
                    }
                }
            });
            let deadline = Instant::now() + PATIENCE;
            let in_time = loop {
                match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(line) => {
                        let (name, outcome) = line.split_once('\t').unwrap_or((&line, ""));
                        findings.push((name.to_owned(), outcome.to_owned()));
                    },
                    Err(mpsc::RecvTimeoutError::Disconnected) => break true,
                    Err(mpsc::RecvTimeoutError::Timeout) => break false,
                }
            };
            findings.push((
                "the child ended".to_owned(),
                how_it_ended(&mut child, in_time),
            ));
        },
    }
    if let Some(sibling) = &mut sibling {
        sibling.kill();
    }
    findings
}

/// How a child ended that has said everything, or that is `in_time` no longer.
fn how_it_ended(child: &mut ChildProcess, in_time: bool) -> String {
    if !in_time {
        child.kill();
        return format!("it was ended after {PATIENCE:?} without having finished");
    }
    match child.wait() {
        Some(status) if status.success() => "with code 0".to_owned(),
        Some(status) => format!("with {status}"),
        None => "and how cannot be read".to_owned(),
    }
}

/// Whether a program of Windows itself starts under the pieces, and how it ends: the command
/// interpreter, told to do nothing. It is in a folder that every AppContainer may read, and it
/// knows nothing of the lockdown, so nothing is put on from inside.
fn a_program_of_windows(description: &str) -> Findings {
    let lockdown = WindowsLockdown::from_description(description).expect("a known description");
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()));
    let program = system.join("System32\\cmd.exe").display().to_string();
    let mut findings = Findings::new();
    match start_alone(
        &lockdown,
        &program,
        &["/c".to_owned(), "exit".to_owned()],
        None,
    ) {
        Err(error) => add(&mut findings, "start", format!("failed: {error}")),
        Ok(mut child) => {
            add(&mut findings, "start", "works".to_owned());
            let deadline = Instant::now() + PATIENCE;
            while child.exit_status().is_none() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(50));
            }
            let in_time = child.exit_status().is_some();
            add(
                &mut findings,
                "the child ended",
                how_it_ended(&mut child, in_time),
            );
        },
    }
    findings
}

/// The findings of a child that the launcher started under the pieces, as it starts a content
/// process, and what came of passing handles both ways. The child is `program`.
fn through_the_launcher(description: &str, stage: &Stage, program: &str) -> Findings {
    let lockdown = WindowsLockdown::from_description(description).expect("a known description");
    let (report, reports) = ipc::channel::<Report>().expect("a channel");
    let (answer, answers) = ipc::channel::<Answer>().expect("a channel");
    let probe = Probe {
        targets: stage.targets(0),
        report,
        answers,
    };

    let mut findings = Findings::new();
    let started = Launcher::new()
        .program(Some(PathBuf::from(program)))
        .lockdown(Some(Arc::new(lockdown)))
        .start_timeout(Duration::from_secs(20))
        .spawn(ChildKind::Content, Confinement::LockedDown, probe);
    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            add(
                &mut findings,
                "the launcher starts the child",
                format!("no: {error}"),
            );
            return findings;
        },
    };
    add(
        &mut findings,
        "the launcher starts the child",
        "yes".to_owned(),
    );
    for (name, answer) in WindowsLockdown::about_child(&child) {
        add(&mut findings, &format!("from outside: {name}"), answer);
    }

    // To the child: shared memory, bytes that need a channel of their own, and a receiving end
    // with a message waiting in it. The child takes them after it has reported its findings.
    let (waiting_sender, waiting) = ipc::channel::<String>().expect("a channel");
    waiting_sender
        .send(WAITING.to_owned())
        .expect("a message can wait in a channel");
    if let Err(error) = answer.send(Answer {
        memory: IpcSharedMemory::from_bytes(FROM_THE_FIRST_PROCESS),
        bytes: many_bytes(),
        waiting,
    }) {
        add(
            &mut findings,
            "handles from the first process to the child",
            format!("could not be sent: {error:?}"),
        );
    }

    let mut finished = false;
    while !finished {
        match next(&reports) {
            Err(why) => {
                add(
                    &mut findings,
                    "the child's reports",
                    format!("stopped: {why}"),
                );
                finished = true;
            },
            Ok(Report::Findings(from_child)) => {
                for (name, outcome) in from_child {
                    add(&mut findings, &name, outcome);
                }
            },
            Ok(Report::Received(outcome)) => {
                add(
                    &mut findings,
                    "handles from the first process to the child",
                    outcome,
                );
            },
            Ok(Report::Sent(None)) => {
                add(
                    &mut findings,
                    "handles from the child to the first process",
                    "none: the child could not make them".to_owned(),
                );
                finished = true;
            },
            Ok(Report::Sent(Some(FromChild {
                sender,
                memory,
                bytes,
            }))) => {
                let outcome = if &*memory != FROM_THE_CHILD {
                    "the shared memory holds something else".to_owned()
                } else if bytes != many_bytes() {
                    "the bytes are not the ones that were sent".to_owned()
                } else if let Err(error) = sender.send(HEARD.to_owned()) {
                    format!("the child's channel does not work: {error:?}")
                } else {
                    "ok".to_owned()
                };
                add(
                    &mut findings,
                    "handles from the child to the first process",
                    outcome,
                );
            },
            Ok(Report::Heard(text)) => {
                let outcome = if text == HEARD { "ok".to_owned() } else { text };
                add(
                    &mut findings,
                    "the child hears on a channel that it made",
                    outcome,
                );
                finished = true;
            },
        }
    }
    // A child that has reported everything ends by itself. One that has not is ended.
    thread::sleep(Duration::from_millis(200));
    if child.exit_status().is_none() {
        child.kill();
    }
    findings
}

fn add(findings: &mut Findings, name: &str, outcome: String) {
    findings.push((name.to_owned(), outcome));
}

fn next(reports: &IpcReceiver<Report>) -> Result<Report, String> {
    reports
        .try_recv_timeout(PATIENCE)
        .map_err(|error| format!("{error:?}"))
}

fn print(how: &str, description: &str, findings: &Findings) {
    for (name, outcome) in findings {
        println!("probe|{how}|{description}|{name}|{outcome}");
    }
}

/// Require `expected` of the finding `name`, and say whose finding it was if it is another.
fn require(findings: &Findings, how: &str, description: &str, name: &str, expected: &str) {
    assert_eq!(
        finding(findings, name),
        Some(expected),
        "{how}, under {description}: {name}"
    );
}

/// The probe. It prints what every child found, and requires what the design relies on.
#[test]
fn what_a_child_can_still_do_under_each_piece() {
    let stage = Stage::new();
    print(
        "the first process",
        "",
        &WindowsLockdown::about_this_process(),
    );

    println!(
        "probe|the first process||a folder that every AppContainer may read|{}",
        stage.allowed
    );
    println!(
        "probe|the first process||text was put in the clipboard|{}",
        stage.clipboard
    );

    let mut all = Vec::new();
    for description in DESCRIPTIONS {
        let by_itself = alone(description, &stage, CHILD);
        print("alone", description, &by_itself);
        let launched = through_the_launcher(description, &stage, CHILD);
        print("launcher", description, &launched);
        // Why a child in an AppContainer does or does not start: the same with a program of
        // Windows, and with the child in a folder that every AppContainer may read.
        if description.contains("appcontainer") || description.contains("lpac") {
            let copy = stage.copy_of_the_child();
            print(
                "alone, a program of Windows",
                description,
                &a_program_of_windows(description),
            );
            print(
                "alone, from the folder",
                description,
                &alone(description, &stage, &copy),
            );
            print(
                "launcher, from the folder",
                description,
                &through_the_launcher(description, &stage, &copy),
            );
        }
        all.push((description, by_itself, launched));
    }

    // The plainest piece is what the test token of issue #91 is: it must do here what it does
    // there, or nothing that this probe prints about the others can be trusted.
    let (_, by_itself, launched) = &all[0];
    assert_eq!(finding(by_itself, "enter"), Some("works"));
    assert_eq!(finding(by_itself, "about: integrity level"), Some("0x1000"));
    assert_eq!(
        finding(by_itself, "open the first process to duplicate handles"),
        Some("refused (error 5)")
    );
    assert_eq!(
        finding(launched, "the launcher starts the child"),
        Some("yes")
    );
    assert_eq!(
        finding(launched, "handles from the first process to the child"),
        Some("ok")
    );
    assert_eq!(
        finding(launched, "handles from the child to the first process"),
        Some("ok")
    );
    assert_eq!(
        finding(launched, "the child hears on a channel that it made"),
        Some("ok")
    );

    // The job by itself, on the plainest token, where what it does can be seen. A child that
    // the launcher starts is in a job whatever the lockdown does (issue #87), and so is
    // everything on a runner, so "in a job" says nothing about the job of the child's own.
    // What is required is what only that job gives: its limits, as the child reads them from
    // the innermost job that it is in, and what the limits refuse. Under `low,job` a new
    // program is refused by the number of processes (error 1816) and a desktop can be made;
    // with `job-ui` a desktop cannot be made either.
    let refused = "refused (error 5)";
    for (description, by_itself, launched) in &all {
        let (limits, on_the_window_system, a_program, a_desktop) = match *description {
            "low" => (None, None, "works", "works"),
            "low,job" => (
                Some(THE_LIMITS_OF_ITS_OWN_JOB),
                Some("0x0"),
                "refused (error 1816)",
                "works",
            ),
            "low,job,job-ui" => (
                Some(THE_LIMITS_OF_ITS_OWN_JOB),
                Some(EVERY_LIMIT_ON_THE_WINDOW_SYSTEM),
                "refused (error 1816)",
                refused,
            ),
            _ => continue,
        };
        for (how, findings) in [("alone", by_itself), ("launcher", launched)] {
            match limits {
                Some(limits) => require(findings, how, description, LIMITS, limits),
                // Without the piece, the innermost job is somebody else's, and it does not
                // have the limits of a child's own.
                None => assert_ne!(
                    finding(findings, LIMITS),
                    Some(THE_LIMITS_OF_ITS_OWN_JOB),
                    "{how}, under {description}: {LIMITS}"
                ),
            }
            if let Some(expected) = on_the_window_system {
                require(
                    findings,
                    how,
                    description,
                    LIMITS_ON_THE_WINDOW_SYSTEM,
                    expected,
                );
            }
            require(findings, how, description, "start a program", a_program);
            require(findings, how, description, "make a desktop", a_desktop);
        }
    }

    // The two shapes of the design. What the design document says that they refuse is required
    // of them, so that a change that lets one of these through fails here and not in an audit.
    // Under them nothing shows what the job refuses, because the token refuses it first; so
    // the job's limits are required as the child reads them.
    for (description, by_itself, launched) in &all {
        if ![WITH_AN_ENGINE_THAT_WRITES_CODE, WITHOUT_ONE].contains(description) {
            continue;
        }
        for (name, expected) in [
            ("the launcher starts the child", "yes"),
            ("from outside: restricted token", "yes"),
            ("from outside: integrity level", "0x0"),
            (LIMITS, THE_LIMITS_OF_ITS_OWN_JOB),
            (
                LIMITS_ON_THE_WINDOW_SYSTEM,
                EVERY_LIMIT_ON_THE_WINDOW_SYSTEM,
            ),
            ("open the first process to duplicate handles", refused),
            ("open the first process to ask a little about it", refused),
            (
                "open another program of the user to read its memory",
                refused,
            ),
            ("open another program of the user to end it", refused),
            ("read a file of the user", refused),
            ("write a file where low integrity may write", refused),
            ("read the user's registry", refused),
            ("make a pipe with a name", refused),
            ("handles from the first process to the child", "ok"),
        ] {
            require(launched, "launcher", description, name, expected);
        }
        for name in [
            "open another child to read its memory",
            "open another child to duplicate handles",
            "open another child to end it",
        ] {
            require(by_itself, "alone", description, name, refused);
        }
        // The ban on new machine code is in one shape and not in the other.
        let new_code = if *description == WITHOUT_ONE {
            "refused (error 1655)"
        } else {
            "works"
        };
        for name in [
            "memory that is writable and executable at once",
            "writable memory made executable",
        ] {
            require(launched, "launcher", description, name, new_code);
        }
    }
}

/// `--sandbox` with pieces named in the environment: a name that is no piece starts nothing,
/// and says which name. Without the variable it is the test token of issue #91, as before.
#[test]
fn a_name_that_is_no_piece_starts_nothing() {
    let ask = |value: Option<&str>| {
        let mut command = Command::new(CHILD);
        command.arg("--what-the-environment-names");
        match value {
            Some(value) => command.env(WindowsLockdown::VARIABLE, value),
            None => command.env_remove(WindowsLockdown::VARIABLE),
        };
        let output = command.output().expect("the child runs");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        )
    };

    let (started, said) = ask(Some("low,sandbox"));
    assert!(!started, "{said}");
    assert!(
        said.contains("\"sandbox\" is no piece of the Windows lockdown"),
        "{said}"
    );
    assert_eq!(ask(Some("low,job,policies")), (true, "ok".to_owned()));
    assert_eq!(ask(None), (true, "ok".to_owned()));
}
