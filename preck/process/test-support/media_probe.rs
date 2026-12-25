// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the test of the media process's lockdown and the child that it starts have in common.

// Each of the two programs that include this file uses only part of it.
#![allow(dead_code)]

use ipc_channel::ipc::{IpcReceiver, IpcSender};
use serde::{Deserialize, Serialize};

/// What the child is to do before it enters its lockdown, in this variable.
pub const BEFORE_VARIABLE: &str = "PRECK_PROCESS_TEST_MEDIA_BEFORE";

/// The value of [`BEFORE_VARIABLE`] that asks the child, once it is locked down, only to fill
/// sockets with descriptors and to say what came of it (the test of F37).
pub const FLOOD_DESCRIPTORS: &str = "flood-descriptors";

/// The first argument of the child that is to do nothing but hold as many threads as the second
/// argument says.
pub const HOLD_THREADS_ARGUMENT: &str = "--hold-threads";

/// The stacks of the threads that the child starts when the test asks for them.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum ThreadStack {
    /// 64 KiB, so that only the limit on threads can stop them.
    Small,
    /// What the C library gives a thread when nothing is said, as the media library's threads
    /// have it.
    OfTheCLibrary,
}

/// What the child is asked to try, after it has entered the lockdown.
#[derive(Deserialize, Serialize)]
pub struct Tries {
    /// Where the child reports, one line for each try.
    pub reply: IpcSender<Vec<String>>,
    /// A directory of the test's, which holds `listed/`, `unlisted/` and the sockets.
    pub directory: String,
    /// The name of an abstract socket that the test listens on.
    pub abstract_name: String,
    /// The process of the test.
    pub test_process: i32,
    /// Where the test asks for threads: the child waits here until the test says how many it
    /// is to start at most, and with which stacks.
    pub threads_when: Option<IpcReceiver<(usize, ThreadStack)>>,
}
