/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::process::{Child, ExitStatus};

use crossbeam_channel::{Receiver, Select};
use log::{debug, warn};
use profile_traits::mem::{ProfilerChan, ProfilerMsg};
use servo_base::generic_channel::SendError;
use servo_base::id::ScriptEventLoopId;

pub enum Process {
    Unsandboxed(Child),
    Sandboxed(u32),
}

impl Process {
    pub(crate) fn pid(&self) -> u32 {
        match self {
            Self::Unsandboxed(child) => child.id(),
            Self::Sandboxed(pid) => *pid,
        }
    }

    /// How the process ended, if it is known to have ended. This does not wait. It is only known
    /// for an unsandboxed process: for a sandboxed one the answer is always `None`.
    pub(crate) fn exit_status(&mut self) -> Option<ExitStatus> {
        match self {
            Self::Unsandboxed(child) => child.try_wait().ok().flatten(),
            Self::Sandboxed(_pid) => None,
        }
    }

    /// End a process that was started but did not come up. This is not yet possible for a
    /// sandboxed process.
    pub(crate) fn kill(&mut self) {
        match self {
            Self::Unsandboxed(child) => {
                let _ = child.kill();
                let _ = child.wait();
            },
            Self::Sandboxed(pid) => {
                warn!("kill() is not yet implemented for sandboxed processes (pid {pid}).");
            },
        }
    }

    fn wait(&mut self) {
        match self {
            Self::Unsandboxed(child) => {
                let _ = child.wait();
            },
            Self::Sandboxed(_pid) => {
                // TODO: use nix::waitpid() on supported platforms.
                warn!("wait() is not yet implemented for sandboxed processes.");
            },
        }
    }
}

type ProcessReceiver = Receiver<Result<(), SendError>>;

/// What a child process was started for. When the process ends, this says whose work was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProcessOwner {
    /// A script event loop: the pages of one or more tabs run in it.
    ScriptEventLoop(ScriptEventLoopId),
    /// The service worker manager of one origin.
    ServiceWorkerManager,
}

pub(crate) struct ProcessManager {
    processes: Vec<(Process, ProcessReceiver, ProcessOwner)>,
    mem_profiler_chan: ProfilerChan,
}

impl ProcessManager {
    pub fn new(mem_profiler_chan: ProfilerChan) -> Self {
        Self {
            processes: vec![],
            mem_profiler_chan,
        }
    }

    pub fn add(&mut self, receiver: ProcessReceiver, process: Process, owner: ProcessOwner) {
        debug!("Adding process pid={} for {owner:?}", process.pid());
        self.processes.push((process, receiver, owner));
    }

    pub fn register<'a>(&'a self, select: &mut Select<'a>) {
        for (_, receiver, _) in &self.processes {
            select.recv(receiver);
        }
    }

    pub fn receiver_at(&self, index: usize) -> &ProcessReceiver {
        let (_, receiver, _) = &self.processes[index];
        receiver
    }

    /// Take a process whose lifeline has closed off the list and collect it. Returns what it
    /// was started for, so that the caller can tell whose work was lost.
    #[servo_tracing::instrument(skip_all)]
    pub fn remove(&mut self, index: usize) -> ProcessOwner {
        let (process, _, owner) = self.processes.swap_remove(index);
        self.reap(process);
        owner
    }

    pub(crate) fn reap(&self, mut process: Process) {
        debug!("Removing process pid={}", process.pid());
        // Unregister this process system memory profiler
        self.mem_profiler_chan
            .send(ProfilerMsg::UnregisterReporter(format!(
                "system-content-{}",
                process.pid()
            )));
        process.wait();
    }
}
