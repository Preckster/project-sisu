// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::process::{Child, ExitStatus};

use log::warn;

use crate::kind::ChildKind;

/// A child that has started. Every kind of child is looked at, ended and collected the same way.
/// Dropping it neither ends nor collects the child.
#[derive(Debug)]
pub struct ChildProcess {
    child: Child,
    kind: ChildKind,
}

impl ChildProcess {
    pub(crate) fn new(child: Child, kind: ChildKind) -> Self {
        ChildProcess { child, kind }
    }

    pub(crate) fn child(&self) -> &Child {
        &self.child
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn kind(&self) -> ChildKind {
        self.kind
    }

    /// How the child ended, if it is known to have ended. This does not wait.
    pub fn exit_status(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// End a child that was started and did not come up, and collect it.
    pub fn kill(&mut self) {
        // An error here means that the child has ended already.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Wait for the child to end, and collect it. Returns how it ended, if that could be read.
    pub fn wait(&mut self) -> Option<ExitStatus> {
        match self.child.wait() {
            Ok(status) => Some(status),
            Err(error) => {
                warn!("Could not wait for process {}: {error}", self.pid());
                None
            },
        }
    }
}
