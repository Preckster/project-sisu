/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use crossbeam_channel::{Receiver, Select};
use log::debug;
use preck_broker::{LifelineTimes, ProcessRecord};
pub(crate) use preck_process::ChildProcess as Process;
use profile_traits::mem::{ProfilerChan, ProfilerMsg};
use servo_base::generic_channel::GenericReceiver;
use servo_base::id::ScriptEventLoopId;

/// Says once that a process has ended and has been collected.
type ProcessReceiver = Receiver<()>;

/// What a child process was started for. When the process ends, this says whose work was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProcessOwner {
    /// A script event loop: the pages of one or more tabs run in it.
    ScriptEventLoop(ScriptEventLoopId),
    /// The service worker manager of one origin.
    ServiceWorkerManager,
}

pub(crate) struct ProcessManager {
    processes: Vec<(
        u32,
        ProcessReceiver,
        ProcessOwner,
        Option<Arc<ProcessRecord>>,
    )>,
    mem_profiler_chan: ProfilerChan,
}

impl ProcessManager {
    pub fn new(mem_profiler_chan: ProfilerChan) -> Self {
        Self {
            processes: vec![],
            mem_profiler_chan,
        }
    }

    /// Watch `process`, whose lifeline is `lifeline`, on threads of its own
    /// ([`preck_broker::watch_lifeline`]): the constellation hears of it only when it has ended.
    ///
    /// `record` is what the first process knows of the process, if it checks what the process
    /// sends: when the process is collected, the reporters that it registered with the memory
    /// profiler are taken out of it (check 31).
    pub fn add(
        &mut self,
        lifeline: GenericReceiver<()>,
        process: Process,
        owner: ProcessOwner,
        record: Option<Arc<ProcessRecord>>,
    ) {
        let pid = process.pid();
        debug!("Adding process pid={pid} for {owner:?}");
        let (ended_sender, ended_receiver) = crossbeam_channel::bounded(1);
        preck_broker::watch_lifeline(
            process,
            lifeline,
            record.clone(),
            LifelineTimes::default(),
            move || {
                let _ = ended_sender.send(());
            },
        );
        self.processes.push((pid, ended_receiver, owner, record));
    }

    pub fn register<'a>(&'a self, select: &mut Select<'a>) {
        for (_, receiver, ..) in &self.processes {
            select.recv(receiver);
        }
    }

    pub fn receiver_at(&self, index: usize) -> &ProcessReceiver {
        let (_, receiver, ..) = &self.processes[index];
        receiver
    }

    /// Take a process that has ended off the list. Returns what it was started for, so that the
    /// caller can tell whose work was lost.
    #[servo_tracing::instrument(skip_all)]
    pub fn remove(&mut self, index: usize) -> ProcessOwner {
        let (pid, _, owner, record) = self.processes.swap_remove(index);
        self.collected(pid, record.as_deref());
        owner
    }

    /// Let go of what a process that has ended and has been collected left behind.
    pub(crate) fn collected(&self, pid: u32, record: Option<&ProcessRecord>) {
        debug!("Removing process pid={pid}");
        // Take what this process registered with the memory profiler out of it. A process that
        // the first process checks has a record that knows every reporter it registered (its
        // system reporter, its script thread's, its workers'); the names are let go with them,
        // which the system's number needs, since it gives it again to a later process (check 31).
        // This is after the process ended; a reporter that is left in the profiler by a
        // registration that was still on its way is one of a process that is gone: the profiler
        // drops it at its next report.
        match record {
            Some(record) => {
                preck_broker::profilers::unregister_reporters(record, &self.mem_profiler_chan)
            },
            None => self
                .mem_profiler_chan
                .send(ProfilerMsg::UnregisterReporter(format!(
                    "system-content-{pid}"
                ))),
        }
    }
}
