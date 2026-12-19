/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crossbeam_channel::{Receiver, Select};
use log::debug;
pub(crate) use preck_process::ChildProcess as Process;
use profile_traits::mem::{ProfilerChan, ProfilerMsg};
use servo_base::generic_channel::SendError;
use servo_base::id::ScriptEventLoopId;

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
        // The first process's gates keep the name taken until now (check 27); the system gives
        // the number to a later process, which must be let register its own.
        preck_broker::profilers::release_reporter_name(&format!(
            "system-content-{}",
            process.pid()
        ));
        process.wait();
    }
}
