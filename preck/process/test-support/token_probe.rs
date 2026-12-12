// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the tests of the Windows test token and the child that they start say to each other
//! (issue #91).

// Each of the two programs that include this file uses only part of it.
#![allow(dead_code)]

use ipc_channel::ipc::{IpcReceiver, IpcSender, IpcSharedMemory};
use serde::{Deserialize, Serialize};

/// What the first process puts into the shared memory that it sends.
pub const FROM_THE_FIRST_PROCESS: &[u8] = b"from the first process";

/// What a child puts into the shared memory that it sends to the first process.
pub const FROM_THE_CHILD: &[u8] = b"from the child";

/// What a child puts into the shared memory that it sends to another child.
pub const FROM_ONE_CHILD: &[u8] = b"from one child to another";

/// What waits in the receiving end that the first process sends.
pub const WAITING: &str = "this was sent before the receiving end moved";

/// More bytes than one write to a pipe holds (64 KiB), so that ipc-channel sends them through a
/// channel of their own, whose receiving end travels as one more handle.
pub fn many_bytes() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

/// More rights that the child asks for on the first process, with one `OpenProcess` each: the
/// name and the access mask. Under the test token every one of them must be refused, so that
/// the child cannot open the first process at all. Without the token every one of them opens.
pub const OTHER_RIGHTS: &[(&str, u32)] = &[
    ("PROCESS_ALL_ACCESS", 0x001F_FFFF),
    ("PROCESS_VM_WRITE | PROCESS_VM_OPERATION", 0x0020 | 0x0008),
    ("PROCESS_CREATE_THREAD", 0x0002),
    ("PROCESS_CREATE_PROCESS", 0x0080),
    ("PROCESS_SET_INFORMATION", 0x0200),
    ("PROCESS_SUSPEND_RESUME", 0x0800),
    ("PROCESS_VM_READ", 0x0010),
    ("PROCESS_QUERY_INFORMATION", 0x0400),
    // The next three are what the label that Windows gives a process leaves to a lower level.
    // The label that the test token puts on the first process refuses them too.
    ("PROCESS_TERMINATE", 0x0001),
    ("PROCESS_QUERY_LIMITED_INFORMATION", 0x1000),
    ("SYNCHRONIZE", 0x0010_0000),
    // The rights that every kind of object has.
    ("READ_CONTROL", 0x0002_0000),
    ("WRITE_DAC", 0x0004_0000),
    ("WRITE_OWNER", 0x0008_0000),
    ("DELETE", 0x0001_0000),
];

/// What the test child is sent to run.
#[derive(Deserialize, Serialize)]
pub struct TokenProbe {
    /// The process to try to open: the one that started the child.
    pub first_process: u32,
    /// Where the child reports.
    pub report: IpcSender<Report>,
    /// Set for a child that is to send a channel to another child.
    pub to_peer: Option<IpcSender<PeerMessage>>,
    /// Set for a child that is to receive a channel from another child.
    pub from_peer: Option<IpcReceiver<PeerMessage>>,
    /// How many messages the child is to send for [`Report::Burst`]; none if zero.
    pub burst: u32,
    /// Set for a child that, once it has sent its handles, is to keep the receiving end of its
    /// answer channel and read nothing from it (issue #243).
    pub never_reads: bool,
    /// The receiving end of a channel that the first process made, which such a child keeps
    /// and never reads either (issue #272).
    pub kept: Option<IpcReceiver<u32>>,
}

/// What the child reports, in this order.
#[derive(Deserialize, Serialize)]
pub enum Report {
    /// How the child runs.
    Token {
        /// The integrity level of the child's own token.
        level: u32,
        /// `OpenProcess(PROCESS_DUP_HANDLE)` on the first process: the Windows error code, or
        /// `None` if the process could be opened.
        open_to_duplicate: Option<u32>,
        /// The same for each of [`OTHER_RIGHTS`], in that order.
        other_rights: Vec<Option<u32>>,
        /// What followed `--content-process` on the child's command line.
        reached_by: String,
    },
    /// Handles from the child: a channel to answer on, shared memory, and many bytes.
    Handles {
        answer: IpcSender<Answer>,
        memory: IpcSharedMemory,
        bytes: Vec<u8>,
    },
    /// From a child that never reads (issue #272): the sending end of one more channel that
    /// the child made, by asking the first process for it, and whose receiving end it keeps.
    Kept(IpcSender<u32>),
    /// What the child made of the answer: "ok", or what was wrong.
    Answered(String),
    /// What came of the exchange with the other child: "ok", or what was wrong.
    Peer(String),
    /// One message of a burst, with nothing in it but a number.
    Plain(u32),
    /// One message of a burst, with a sending end in it.
    WithHandle(IpcSender<u32>),
    /// How long the child took to send a burst of each kind, by its own clock.
    Burst {
        count: u32,
        plain_nanos: u64,
        with_handle_nanos: u64,
    },
}

/// Handles from the first process to the child.
#[derive(Deserialize, Serialize)]
pub struct Answer {
    pub memory: IpcSharedMemory,
    pub bytes: Vec<u8>,
    /// A receiving end in which [`WAITING`] already waits.
    pub waiting: IpcReceiver<String>,
}

/// Handles from one child to another.
#[derive(Deserialize, Serialize)]
pub struct PeerMessage {
    pub answer: IpcSender<String>,
    pub memory: IpcSharedMemory,
}
