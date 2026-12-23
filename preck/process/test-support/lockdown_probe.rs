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
    /// The first process and the made-up secret that it has, for the child to look for in
    /// `/proc` (issue #621). With `None` the child makes the other tries.
    pub look: Option<(u32, String)>,
}

/// The `cpu.max` of this process's control group, or of the nearest group above it that has one.
/// The child and the test that starts it are in the same group.
pub fn processor_limit_of_this_group() -> Option<std::path::PathBuf> {
    // Not `/proc/self/status` or the like: the child may read only what is on the list.
    let groups = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let group = groups.lines().find_map(|line| line.strip_prefix("0::/"))?;
    std::path::Path::new("/sys/fs/cgroup")
        .join(group)
        .ancestors()
        .map(|directory| directory.join("cpu.max"))
        .find(|limit| limit.exists())
}

/// Set to `landlock` to have Landlock hold the paths, and to `none` to enter no lockdown.
pub const RULE_VARIABLE: &str = "PRECK_LOCKDOWN_TEST_RULE";
