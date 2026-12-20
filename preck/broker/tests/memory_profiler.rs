// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 31 against the **real** memory profiler of the first process (`profile::mem::Profiler`),
//! through channels between processes: a reporter that a content process registered may be dead
//! (its process ended, or crashed) or silent (the process is stuck, or was taken over and keeps
//! the channel for the answer without using it). Neither may stop the profiler: when it did, no
//! report of the browser was possible, which is what the `Exit` that the gate refuses does.
//!
//! The channels are made as the engine makes them in several processes, so that a send to a
//! receiver that is gone fails, as it does in the engine.

use std::sync::Once;
use std::time::Duration;

use profile::mem::Profiler;
use profile_traits::mem::{self, MemoryReportResult, Reporter};
use servo_base::generic_channel::{GenericCallback, GenericReceiver};
use servo_config::opts::{self, Opts};

/// Channels that cross a process boundary are made as the engine makes them in several
/// processes. This is the first thing every test does, before it makes a channel.
fn in_several_processes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        })
    });
}

/// The longest that a report may take: the profiler's own deadline for a reporter that does not
/// answer, and some room.
const REPORT_TIME: Duration = Duration::from_secs(20);

/// Ask the profiler for a report. `None` if it did not answer in [`REPORT_TIME`].
fn report(profiler: &mem::ProfilerChan) -> Option<MemoryReportResult> {
    let (callback, port) = GenericCallback::new_blocking().expect("a callback");
    profiler.send(mem::ProfilerMsg::Report(callback));
    port.try_recv_timeout(REPORT_TIME).ok()
}

fn dead_reporter() -> Reporter {
    // Nobody reads the other end: the process that made it is gone.
    let (callback, port): (_, GenericReceiver<mem::ReporterRequest>) =
        GenericCallback::new_blocking().expect("a callback");
    drop(port);
    Reporter(callback)
}

#[test]
fn a_reporter_whose_process_is_gone_does_not_stop_the_profiler() {
    in_several_processes();
    let profiler = Profiler::create();
    let name = "dedicated-worker-reporter-dead";
    profiler.send(mem::ProfilerMsg::RegisterReporter(
        name.to_owned(),
        dead_reporter(),
    ));

    let result = report(&profiler).expect("a report is answered");
    assert!(
        result.results.iter().any(|process| process.is_main_process),
        "the first process's own report is in it"
    );
    // The profiler took the reporter out: its name is free. A name that was still taken makes
    // the profiler panic, so that it would not answer the next report.
    profiler.send(mem::ProfilerMsg::RegisterReporter(
        name.to_owned(),
        dead_reporter(),
    ));
    assert!(
        report(&profiler).is_some(),
        "the profiler is still there after a second registration"
    );
    assert!(report(&profiler).is_some());
}

#[test]
fn a_reporter_that_never_answers_does_not_stop_the_profiler() {
    in_several_processes();
    let profiler = Profiler::create();
    // The process is stuck: it keeps the receiving end and reads nothing.
    let (callback, _kept): (_, GenericReceiver<mem::ReporterRequest>) =
        GenericCallback::new_blocking().expect("a callback");
    profiler.send(mem::ProfilerMsg::RegisterReporter(
        "dedicated-worker-reporter-silent".to_owned(),
        Reporter(callback),
    ));

    let began = std::time::Instant::now();
    let result = report(&profiler).expect("a report is answered");
    assert!(
        began.elapsed() < REPORT_TIME,
        "answered within the profiler's deadline: {:?}",
        began.elapsed()
    );
    assert!(
        result.results.iter().any(|process| process.is_main_process),
        "the reports of those who answer are in it"
    );
    // And again: the profiler thread is alive.
    assert!(report(&profiler).is_some());
}

#[test]
fn a_reporter_that_answers_after_the_deadline_does_not_panic() {
    in_several_processes();
    let profiler = Profiler::create();
    let (callback, port): (_, GenericReceiver<mem::ReporterRequest>) =
        GenericCallback::new_blocking().expect("a callback");
    // A process that is slow: it answers when the profiler has stopped waiting.
    let slow = std::thread::spawn(move || {
        let request = port.recv().expect("a request for a report");
        std::thread::sleep(Duration::from_secs(7));
        request
            .reports_channel
            .send(mem::ProcessReports::new(Vec::new()));
    });
    profiler.send(mem::ProfilerMsg::RegisterReporter(
        "dedicated-worker-reporter-slow".to_owned(),
        Reporter(callback),
    ));

    assert!(report(&profiler).is_some(), "answered without it");
    assert!(
        slow.join().is_ok(),
        "the late answer is not an error of the reporter's thread"
    );
}

#[test]
fn a_reporter_that_is_unregistered_is_not_asked() {
    in_several_processes();
    let profiler = Profiler::create();
    let (callback, _kept): (_, GenericReceiver<mem::ReporterRequest>) =
        GenericCallback::new_blocking().expect("a callback");
    let name = "dedicated-worker-reporter-gone-after-collection";
    profiler.send(mem::ProfilerMsg::RegisterReporter(
        name.to_owned(),
        Reporter(callback),
    ));
    // What the constellation does when it collects the process.
    profiler.send(mem::ProfilerMsg::UnregisterReporter(name.to_owned()));

    // The silent reporter is out, so the report does not wait for its deadline.
    let began = std::time::Instant::now();
    assert!(report(&profiler).is_some());
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "no wait for a reporter that was taken out: {:?}",
        began.elapsed()
    );
}
