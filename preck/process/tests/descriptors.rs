// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! F37 (issue #511): a content process cannot use up the descriptors in flight that the first
//! process needs.
//!
//! Linux counts the descriptors that are inside messages in Unix sockets and not yet received,
//! for each **user**, and refuses (`ETOOMANYREFS`) a send of a descriptor by a process when the
//! count is above **that process's** limit of open descriptors. The first process and its
//! children run as one user. So a child that fills sockets that nobody reads with descriptors
//! raises the count up to its own limit, and every process whose limit is lower than the count
//! can no longer send one.
//!
//! The launcher gives each child a limit below the first process's (`preck_process::child_limit`),
//! hard limit as well as soft. This test starts a child that does what a taken-over content
//! process could, with a limit that is small so that it does not take the room of anything else
//! that runs as the same user (the container runs several jobs as one user), and shows:
//!
//! * the child is refused at its own limit, and no later: what it can put in flight is its limit;
//! * the process that started it (this one) can still send a descriptor;
//! * **what is not bounded:** another child, with the same limit, is refused too. The count is
//!   for the user, so one content process can still stop another's messages that carry a sender
//!   (F37 (b) of `docs/design/process-broker.md`; the cure is a user for each content process,
//!   which is a question for the lockdown). The same goes for the media process: a media child
//!   that fills the count stops a content child. The test says so, so that a change is noticed.
//!
//! In a file of its own: it sets the variable that the launcher reads the child's limit from.

#![cfg(target_os = "linux")]

#[path = "../test-support/probe.rs"]
mod probe;

use std::path::PathBuf;
use std::time::Duration;

use ipc_channel::ipc::{self, IpcSender};
use preck_process::{CHILD_DESCRIPTORS_VARIABLE, ChildKind, Confinement, Launcher, StartError};

use crate::probe::Probe;

/// The program that is a child in these tests.
const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-test-child");

/// The media process's lockdown, with the child told to do to the descriptors what the test of
/// the content child does.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
mod media {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Arc;
    use std::time::Duration;

    use ipc_channel::ipc;
    use preck_process::{ChildKind, Confinement, Launcher, Lockdown, MediaLockdown};

    use crate::media_probe::{BEFORE_VARIABLE, FLOOD_DESCRIPTORS, Tries};

    const CHILD: &str = env!("CARGO_BIN_EXE_preck-process-media-child");

    struct Flood(MediaLockdown);

    impl Lockdown for Flood {
        fn prepare(&self, kind: ChildKind, command: &mut Command) -> std::io::Result<()> {
            command.env(BEFORE_VARIABLE, FLOOD_DESCRIPTORS);
            self.0.prepare(kind, command)
        }
    }

    /// Start a media child that fills sockets with descriptors, and what it said of them. A start
    /// is tried again as for the content child.
    pub fn flood() -> (preck_process::ChildProcess, String) {
        let mut attempt = 0;
        loop {
            let (reply, replies) = ipc::channel::<Vec<String>>().expect("a channel");
            let tries = Tries {
                reply,
                directory: String::new(),
                abstract_name: String::new(),
                test_process: std::process::id() as i32,
                threads_when: None,
            };
            let started = Launcher::new()
                .program(Some(PathBuf::from(CHILD)))
                .lockdown(Some(Arc::new(Flood(MediaLockdown::new()))))
                .spawn(ChildKind::Media, Confinement::LockedDown, tries);
            match started {
                Ok(process) => {
                    let said = replies
                        .try_recv_timeout(Duration::from_secs(60))
                        .unwrap_or_else(|_| panic!("the media child says what it did"));
                    return (process, said.join(" "));
                },
                Err(error) if attempt < 30 => {
                    eprintln!("a media child does not start (attempt {attempt}): {error:?}");
                    attempt += 1;
                    std::thread::sleep(Duration::from_secs(2));
                },
                Err(error) => panic!("a media child starts: {error:?}"),
            }
        }
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[path = "../test-support/media_probe.rs"]
mod media_probe;

/// The limit that the test gives its children: well above what a child needs to start, well below
/// this process's own, and few enough that what is in flight does not touch what other jobs of
/// the same user (which have 4,096 or more) need.
const LIMIT: usize = 300;

/// The number after `name=` in what the child said.
fn number(said: &str, name: &str) -> usize {
    let start = said
        .find(&format!("{name}="))
        .unwrap_or_else(|| panic!("no {name} in {said:?}")) +
        name.len() +
        1;
    said[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("{name} is not a number in {said:?}"))
}

/// Start a child that does `mode` to the descriptors, and what it said of them. `Err` if the child
/// could not even say that it had started.
fn try_child(mode: &str) -> Result<(preck_process::ChildProcess, String), StartError> {
    let directory = tempfile::tempdir().expect("a directory");
    let (reply, replies) = ipc::channel::<String>().expect("a channel");
    let probe = Probe {
        log: directory.path().join("log"),
        reply,
        end_before_started: false,
        descriptors: Some(mode.to_owned()),
        say: None,
    };
    let process = Launcher::new().program(Some(PathBuf::from(CHILD))).spawn(
        ChildKind::Content,
        Confinement::Open,
        probe,
    )?;
    let said = replies
        .try_recv_timeout(Duration::from_secs(60))
        .unwrap_or_else(|_| panic!("the child says what it did to the descriptors"));
    Ok((process, said))
}

/// As [`try_child`], for a child that has to start. The count of descriptors in flight is for the
/// user, and other jobs of the same user may have it above this child's limit for a while: such a
/// child cannot even say that it has started. A start that fails is tried again, for a minute.
fn child(mode: &str) -> (preck_process::ChildProcess, String) {
    let mut attempt = 0;
    loop {
        match try_child(mode) {
            Ok(started) => return started,
            Err(error) if attempt < 30 => {
                eprintln!("a child does not start (attempt {attempt}): {error:?}");
                attempt += 1;
                std::thread::sleep(Duration::from_secs(2));
            },
            Err(error) => panic!("a child starts: {error:?}"),
        }
    }
}

#[test]
fn check_37_a_child_can_put_in_flight_no_more_than_its_limit_and_the_first_process_can_still_send()
{
    // SAFETY: the only test of this file, so nothing else reads the environment at the same time.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var(CHILD_DESCRIPTORS_VARIABLE, LIMIT.to_string());
    }

    let (mut hostile, said) = child("flood");
    // The limit that the launcher gave it, soft and hard.
    assert_eq!(number(&said, "soft"), LIMIT, "{said}");
    assert_eq!(number(&said, "hard"), LIMIT, "{said}");
    // It was refused (ETOOMANYREFS is 109 on Linux), at its limit and not after: the count is
    // checked before each message, and one message carries one descriptor here. (The count is for
    // the user, so what other jobs of the user have in flight is part of it: the child puts in
    // flight that much less, and so there is no lower bound.)
    assert!(
        said.contains("code: 109"),
        "the child was not refused for too many descriptors in flight: {said}"
    );
    let in_flight = number(&said, "in_flight");
    assert!(
        in_flight <= LIMIT + 64,
        "the child put {in_flight} descriptors in flight with a limit of {LIMIT}: {said}"
    );

    // The first process can still send a descriptor, though the child has its in flight.
    let (sender, receiver) = ipc::channel::<IpcSender<()>>().expect("a channel");
    let (carried, kept) = ipc::channel::<()>().expect("a channel whose sender is carried");
    sender.send(carried).unwrap_or_else(|error| {
        panic!(
            "the first process cannot send a descriptor while a child has {in_flight} in flight: \
             {error:?}"
        )
    });
    drop((receiver, kept));

    // What the bound does not do: a second child, with the same limit, is refused. The count is
    // for the user. The child's first message, which tells the launcher that it has started,
    // carries a descriptor, so it is refused already: the child ends before it can connect. (If a
    // child gets as far as a message, that is refused too.)
    match try_child("send") {
        Err(error) => eprintln!("the second child could not start, as it should not: {error:?}"),
        Ok((mut other, said_by_the_other)) => {
            assert!(
                said_by_the_other.contains("code: 109"),
                "another child with the same limit could send a descriptor, which is F37 (b) \
                 fixed; change this test and the design note: {said_by_the_other}"
            );
            other.kill();
        },
    }
    hostile.kill();
    hostile.wait().expect("the content child's end can be read");

    // The media process is started by the same launcher and has the same limit: under its own
    // lockdown it is refused at that limit too.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        let (mut media, said) = media::flood();
        assert_eq!(number(&said, "soft"), LIMIT, "{said}");
        assert_eq!(number(&said, "hard"), LIMIT, "{said}");
        assert!(
            said.contains("code: 109"),
            "the media child was not refused for too many descriptors in flight: {said}"
        );
        assert!(number(&said, "in_flight") <= LIMIT + 64, "{said}");

        // F37 (b) applies to the media process too: while it has its descriptors in flight, a
        // content child is refused.
        match try_child("send") {
            Err(error) => eprintln!("a content child could not start beside it: {error:?}"),
            Ok((mut other, said_by_the_other)) => {
                assert!(
                    said_by_the_other.contains("code: 109"),
                    "a content child could send a descriptor beside a media child that had \
                     filled the count, which is F37 (b) fixed; change this test and the design \
                     note: {said_by_the_other}"
                );
                other.kill();
            },
        }
        media.kill();
    }
}
