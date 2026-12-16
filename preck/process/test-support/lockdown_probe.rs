// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the test of the Linux lockdown and the child that it starts have in common.

// Each of the two programs that include this file uses only part of it.
#![allow(dead_code)]

use ipc_channel::ipc::IpcSender;
use serde::{Deserialize, Serialize};

/// The variable by which the launcher says whether the child bans new machine code: `1` or `0`.
pub const FORBID_VARIABLE: &str = "PRECK_PROCESS_TEST_FORBID_MACHINE_CODE";

/// What the child is asked to try, after it has entered the lockdown.
#[derive(Deserialize, Serialize)]
pub struct Tries {
    /// Where the child reports, one line for each try.
    pub reply: IpcSender<Vec<String>>,
    /// A file to open for reading.
    pub path: String,
    /// A program to start.
    pub program: String,
}
