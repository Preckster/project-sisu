// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The child of the Windows test token's tests (issue #91). It says at which integrity level it
//! runs and whether it can open the process that started it, then passes handles to the first
//! process and back, and to another child if it is given one.
//!
//! The one call to `OpenProcess` in the tree that is meant to be reached from a child is here:
//! it is the test's question, and under the token the answer is "access denied". The check
//! `etc/ci/check_no_openprocess.py` lists this file for that reason.

#[cfg(windows)]
mod token_probe;

#[cfg(not(windows))]
fn main() {
    eprintln!("preck-process-token-child does something on Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    use std::process::exit;
    use std::time::Instant;

    use ipc_channel::ipc::{self, IpcSharedMemory};
    use preck_process::{CONTENT_PROCESS_ARGUMENT, Lockdown, WindowsTestToken, enter_with};
    use windows_sys::Win32::System::Threading::PROCESS_DUP_HANDLE;

    use crate::token_probe::{
        Answer, FROM_ONE_CHILD, FROM_THE_CHILD, FROM_THE_FIRST_PROCESS, OTHER_RIGHTS, PeerMessage,
        Report, TokenProbe, WAITING, many_bytes,
    };

    let mut arguments = std::env::args().skip(1);
    let (Some(flag), Some(token)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: preck-process-token-child {CONTENT_PROCESS_ARGUMENT} <token>");
        exit(2);
    };
    if flag != CONTENT_PROCESS_ARGUMENT {
        eprintln!("not a child: {flag}");
        exit(2);
    }

    // The test token, which the test names as the launcher's lockdown too.
    let lockdown = WindowsTestToken;
    let bootstrap = match enter_with::<TokenProbe>(token.clone(), Some(&lockdown as &dyn Lockdown))
    {
        Ok(bootstrap) => bootstrap,
        Err(error) => {
            eprintln!("could not enter: {error}");
            exit(1);
        },
    };
    let probe = bootstrap.started().expect("the launcher is still there");
    let report = |message: Report| probe.report.send(message).expect("the test is still there");

    report(Report::Token {
        level: WindowsTestToken::level_of_this_process().unwrap_or(0),
        // What ipc-channel 0.23.1 did with the other process for every handle that it passed.
        open_to_duplicate: open(probe.first_process, PROCESS_DUP_HANDLE),
        other_rights: OTHER_RIGHTS
            .iter()
            .map(|&(_, access)| open(probe.first_process, access))
            .collect(),
        reached_by: token,
    });

    // To the first process: a sending end, shared memory, and bytes that need a channel of
    // their own. The first process copies all three out of this process.
    let (answer_sender, answers) = ipc::channel::<Answer>().expect("a channel");
    report(Report::Handles {
        answer: answer_sender,
        memory: IpcSharedMemory::from_bytes(FROM_THE_CHILD),
        bytes: many_bytes(),
    });

    if probe.never_reads {
        // A child that is there and takes nothing: it keeps the receiving end and waits to be
        // ended. It ends by itself after a while, so that no run leaves it behind. It keeps
        // two more receiving ends (issue #272): that of a channel that it makes here, which
        // means that the first process makes it and puts both ends into this process, and the
        // one that the first process sent it, which stays in `probe`.
        let (kept_sender, kept) = ipc::channel::<u32>().expect("a channel");
        report(Report::Kept(kept_sender));
        std::thread::sleep(std::time::Duration::from_secs(300));
        drop((answers, kept));
        exit(3);
    }

    // And back: the first process moves these into this process.
    let answered = match answers.recv() {
        Err(error) => format!("no answer came: {error:?}"),
        Ok(answer) => {
            let waiting = answer.waiting.recv();
            if &*answer.memory != FROM_THE_FIRST_PROCESS {
                "the shared memory holds something else".to_owned()
            } else if answer.bytes != many_bytes() {
                "the bytes are not the ones that were sent".to_owned()
            } else if waiting.as_deref().ok() != Some(WAITING) {
                format!("the receiving end did not hold its message: {waiting:?}")
            } else {
                "ok".to_owned()
            }
        },
    };
    report(Report::Answered(answered));

    // How much a handle in a message costs a child: the same number of messages without one and
    // with one. The sending ends are made first, so that only the sending is timed.
    if probe.burst > 0 {
        let senders: Vec<_> = (0..probe.burst)
            .map(|_| ipc::channel::<u32>().expect("a channel").0)
            .collect();
        let started = Instant::now();
        for number in 0..probe.burst {
            report(Report::Plain(number));
        }
        let plain = started.elapsed();
        let started = Instant::now();
        for sender in senders {
            report(Report::WithHandle(sender));
        }
        let with_handle = started.elapsed();
        report(Report::Burst {
            count: probe.burst,
            plain_nanos: plain.as_nanos() as u64,
            with_handle_nanos: with_handle.as_nanos() as u64,
        });
    }

    // To another child and back. Neither child holds a handle to the other, or to the first
    // process: the first process copies the handles out of the one and moves them into the other.
    if let Some(to_peer) = &probe.to_peer {
        let (sender, replies) = ipc::channel::<String>().expect("a channel");
        let sent = to_peer.send(PeerMessage {
            answer: sender,
            memory: IpcSharedMemory::from_bytes(FROM_ONE_CHILD),
        });
        let outcome = match (sent, replies.recv()) {
            (Err(error), _) => format!("the message could not be sent: {error:?}"),
            (Ok(()), Err(error)) => format!("the other child did not answer: {error:?}"),
            (Ok(()), Ok(reply)) => reply,
        };
        report(Report::Peer(outcome));
    }
    if let Some(from_peer) = &probe.from_peer {
        let outcome = match from_peer.recv() {
            Err(error) => format!("nothing came from the other child: {error:?}"),
            Ok(message) => {
                let read = if &*message.memory == FROM_ONE_CHILD {
                    "ok".to_owned()
                } else {
                    "the shared memory from the other child holds something else".to_owned()
                };
                match message.answer.send(read.clone()) {
                    Ok(()) => read,
                    Err(error) => format!("the other child could not be answered: {error:?}"),
                }
            },
        };
        report(Report::Peer(outcome));
    }
}

/// Try to open `process` with the rights of `access`. `None` if it could be opened, or the
/// Windows error code.
#[cfg(windows)]
fn open(process: u32, access: u32) -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::System::Threading::OpenProcess;

    // SAFETY: plain calls; the handle, if there is one, is closed at once.
    #[allow(unsafe_code)]
    unsafe {
        let handle = OpenProcess(access, 0, process);
        if handle.is_null() {
            return Some(GetLastError());
        }
        CloseHandle(handle);
        None
    }
}
