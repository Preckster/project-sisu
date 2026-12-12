// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the probe of the Windows lockdown and the child that it starts say to each other
//! (issue #96, `docs/design/process-lockdown-windows.md`).

// Each of the two programs that include this file uses only part of it.
#![allow(dead_code)]

use ipc_channel::ipc::{IpcReceiver, IpcSender, IpcSharedMemory};
use serde::{Deserialize, Serialize};

/// What the first process puts into the shared memory that it sends.
pub const FROM_THE_FIRST_PROCESS: &[u8] = b"from the first process";

/// What a child puts into the shared memory that it sends to the first process.
pub const FROM_THE_CHILD: &[u8] = b"from the child";

/// What waits in the receiving end that the first process sends.
pub const WAITING: &str = "this was sent before the receiving end moved";

/// What the first process says on a channel that the child made.
pub const HEARD: &str = "the first process on the child's own channel";

/// The last line that a child writes in the mode without the launcher.
pub const DONE: &str = "done";

/// More bytes than one write to a pipe holds (64 KiB), so that ipc-channel sends them through a
/// channel of their own, whose receiving end travels as one more handle.
pub fn many_bytes() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

/// What a child is to try things on.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Targets {
    /// The process that started the child.
    pub first_process: u32,
    /// Another program of the same user, which the launcher did not start and which is under no
    /// lockdown: a stand-in for the user's other programs.
    pub bystander: u32,
    /// Another child under the same pieces, or 0 for none.
    pub sibling: u32,
    /// A file in the user's own folder that the user's programs can read.
    pub file_of_the_user: String,
    /// A port of this computer on which the test listens.
    pub port: u16,
    /// A copy of a library of Windows, in a folder of the user, that was given a low label
    /// (issue #270): what a file has that a process at low integrity wrote.
    pub library_with_a_low_label: String,
}

/// What the child is sent when the launcher starts it.
#[derive(Deserialize, Serialize)]
pub struct Probe {
    pub targets: Targets,
    /// Where the child reports.
    pub report: IpcSender<Report>,
    /// Where the first process sends the child handles. The first process made this channel, so
    /// the child needs to make nothing to receive on it.
    pub answers: IpcReceiver<Answer>,
}

/// What the child reports when the launcher started it, in this order.
#[derive(Deserialize, Serialize)]
pub enum Report {
    /// What the child found: a name and an outcome, in words, for each thing that it looked at
    /// or tried.
    Findings(Vec<(String, String)>),
    /// What the child made of the handles that the first process sent: "ok", or what was wrong.
    Received(String),
    /// Handles from the child, if it could make them (the findings say why not).
    Sent(Option<FromChild>),
    /// What the child heard on the channel that it made itself.
    Heard(String),
}

/// Handles from the first process to the child.
#[derive(Deserialize, Serialize)]
pub struct Answer {
    pub memory: IpcSharedMemory,
    pub bytes: Vec<u8>,
    /// A receiving end in which [`WAITING`] already waits.
    pub waiting: IpcReceiver<String>,
}

/// Handles from the child to the first process.
#[derive(Deserialize, Serialize)]
pub struct FromChild {
    /// The sending end of a channel that the child made.
    pub sender: IpcSender<String>,
    pub memory: IpcSharedMemory,
    pub bytes: Vec<u8>,
}
