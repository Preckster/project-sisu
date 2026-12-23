// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! #532: one budget of descriptors for all content processes together. The tests count the
//! descriptors of the whole program, so they run one at a time.

#![cfg(target_os = "linux")]

use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder, RequestMode};
use net_traits::{CoreResourceMsg, FetchChannels, FetchResponseMsg};
use preck_broker::{
    AnswerBounds, DESCRIPTORS_OF_A_PROCESS, DescriptorBudget, GUARANTEED_DESCRIPTORS,
    MOST_PENDING_REPLIES, gate, paint,
    ProcessRecord, gate_answering, resource,
};
use servo_base::generic_channel::{
    GenericCallback, GenericReceiver, GenericSender, channel, use_ipc,
};
use paint_api::PaintMessage;
use servo_base::id::{Index, PipelineId, PipelineNamespaceId, TEST_WEBVIEW_ID};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::ImageKey;

#[path = "support/descriptor_limit.rs"]
mod descriptor_limit;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn ipc() -> MutexGuard<'static, ()> {
    static ONCE: Once = Once::new();
    let lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    ONCE.call_once(|| {
        descriptor_limit::raise();
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        });
    });
    assert!(use_ipc(), "the channels are between processes");
    lock
}

fn descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors of this program")
        .count()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "waited for {what} for 30 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn own_url() -> ServoUrl {
    ServoUrl::parse("http://own.example/").expect("an address")
}

fn fetch(mode: RequestMode, callback: GenericCallback<FetchResponseMsg>) -> CoreResourceMsg {
    let own = own_url();
    let builder = RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        UrlWithBlobClaim::for_url(own.clone()).expect("not a blob address"),
        Referrer::NoReferrer,
    )
    .origin(own.origin())
    .mode(mode);
    CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback))
}

/// A content process as far as its requests go: its gate to the network, the one sender that
/// all of its fetches carry, and the network's end, which holds each request that it is given.
struct Process {
    record: Arc<ProcessRecord>,
    gate: GenericSender<CoreResourceMsg>,
    callback: GenericCallback<FetchResponseMsg>,
    answers: GenericReceiver<FetchResponseMsg>,
    held: Arc<Mutex<Vec<CoreResourceMsg>>>,
}

impl Process {
    fn new(label: &str, budget: &Arc<DescriptorBudget>) -> Process {
        let record = ProcessRecord::quiet_with_budget(
            label,
            AnswerBounds::with_channels(1024),
            Arc::clone(budget),
        );
        let (target, port) = channel::<CoreResourceMsg>().expect("a channel");
        let held: Arc<Mutex<Vec<CoreResourceMsg>>> = Arc::default();
        let kept = Arc::clone(&held);
        thread::spawn(move || {
            while let Ok(message) = port.recv() {
                kept.lock().unwrap().push(message);
            }
        });
        let gate = gate_answering(
            &record,
            resource::CHANNEL,
            target,
            |_, message| Some(message),
            resource::turned_away,
        );
        let (callback, answers) =
            GenericCallback::<FetchResponseMsg>::new_blocking().expect("a callback");
        Process {
            record,
            gate,
            callback,
            answers,
            held,
        }
    }

    /// Ask for `count` things at once, and wait until each is held by the network or answered
    /// with a refusal. How many are held.
    fn ask(&self, count: usize) -> usize {
        let held_before = self.held.lock().unwrap().len();
        let refused_before = self.record.refused();
        for _ in 0..count {
            self.gate
                .send(fetch(RequestMode::CorsMode, self.callback.clone()))
                .expect("the gate takes it");
        }
        wait_until("the gate to have read every request", || {
            self.held.lock().unwrap().len() - held_before + self.record.refused() - refused_before ==
                count
        });
        let held = self.held.lock().unwrap().len() - held_before;
        // A refused request is answered: an error, and its end.
        for _ in 0..2 * (count - held) {
            self.answers
                .try_recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|_| panic!("a refusal was not answered"));
        }
        held
    }
}

/// Three processes at their bounds take all that they can; the first process keeps its reserve,
/// and the next process still has what an honest page needs.
#[test]
fn check_532_processes_at_their_bounds_leave_the_reserve_and_room_for_others() {
    let _one = ipc();
    let budget = DescriptorBudget::for_limit(2048);
    let before = descriptors();
    let taken: Vec<Process> = (0..3)
        .map(|index| {
            let process = Process::new(&format!("taken-{index}"), &budget);
            let held = process.ask(768);
            assert!(held < 768, "process {index} was not refused at all");
            process
        })
        .collect();
    assert!(budget.used() <= budget.most(), "{}", budget.used());
    let honest = Process::new("honest", &budget);
    let held = honest.ask(64);
    assert!(held > 0, "the fourth process is given nothing");
    assert!(budget.used() <= budget.most(), "{}", budget.used());
    // What the budget counts is at least what the program holds: the reserve is not eaten. (This
    // program is each process too, with a few dozen descriptors of its own for each.)
    let grown = descriptors().saturating_sub(before);
    assert!(
        grown <= budget.used() + 4 * 32,
        "{grown} descriptors more, and the budget counts {}",
        budget.used()
    );
    // What the processes held comes back when their requests end.
    for process in taken.iter().chain([&honest]) {
        process.held.lock().unwrap().clear();
    }
    wait_until("the budget to be given back", || {
        budget.used() == 4 * DESCRIPTORS_OF_A_PROCESS
    });
}

/// Four frames of another site, with 768 fetches each: what does not fit is refused, one by one,
/// and every process goes on.
#[test]
fn check_532_four_processes_with_768_fetches_each() {
    let _one = ipc();
    let budget = DescriptorBudget::for_limit(8192);
    let frames: Vec<Process> = (0..4)
        .map(|index| Process::new(&format!("frame-{index}"), &budget))
        .collect();
    let held: Vec<usize> = frames.iter().map(|frame| frame.ask(768)).collect();
    assert!(budget.used() <= budget.most(), "{}", budget.used());
    assert!(
        held.iter()
            .all(|held| *held >= GUARANTEED_DESCRIPTORS / 4 / 2),
        "{held:?}"
    );
    // The gates live on.
    for frame in &frames {
        frame.held.lock().unwrap().clear();
    }
    wait_until("the budget to be given back", || {
        budget.used() == 4 * DESCRIPTORS_OF_A_PROCESS
    });
    for frame in &frames {
        assert_eq!(frame.ask(10), 10);
    }
}

/// A `no-cors` request (an image) costs two descriptors more: the first process watches its
/// answer.
#[test]
fn check_532_what_watches_an_answer_is_in_the_budget() {
    let _one = ipc();
    let budget = DescriptorBudget::for_limit(8192);
    let record = ProcessRecord::quiet_with_budget(
        "watched",
        AnswerBounds::with_channels(8),
        Arc::clone(&budget),
    );
    // The site of the requests is the process's: the rules of the network let them pass.
    record.hold_url(&own_url());
    let (target, port) = channel::<CoreResourceMsg>().expect("a channel");
    let gate = gate_answering(
        &record,
        resource::CHANNEL,
        target,
        resource::rule,
        resource::turned_away,
    );
    for (mode, cost) in [(RequestMode::CorsMode, 4), (RequestMode::NoCors, 6)] {
        let (callback, _answers) =
            GenericCallback::<FetchResponseMsg>::new_blocking().expect("a callback");
        gate.send(fetch(mode, callback)).expect("the gate takes it");
        let passed = port
            .try_recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the request was not passed on"));
        assert_eq!(record.answers().descriptors(), cost);
        drop(passed);
        wait_until("the request to be let go of", || {
            record.answers().descriptors() == 0
        });
    }
}

/// Many processes (cross-site frames), each waiting for as many answers as one may: what the
/// first process makes for them is in the budget, so the budget's count stands for what the
/// program really holds, with the gates of each process in its
/// [`DESCRIPTORS_OF_A_PROCESS`].
#[test]
fn check_532_what_fifty_processes_wait_for_is_in_the_budget() {
    let _one = ipc();
    const PROCESSES: usize = 50;
    /// The channels that a content process has gates for from the start (`admit`).
    const GATES: [&str; 11] = [
        "resource",
        "client-storage",
        "indexed-db",
        "web-storage",
        "cache-storage",
        "constellation",
        "memory-profiler",
        "time-profiler",
        "hang-monitor",
        "fonts",
        "namespace",
    ];
    // This program is each process too: the sending ends of its gates and the reply that its
    // requests carry. And a little for the program itself.
    const SLACK: usize = PROCESSES * (GATES.len() + 2) + 64;

    let budget = DescriptorBudget::for_limit(8192);
    let (target, _port) = channel::<u32>().expect("a channel");
    let before = descriptors();
    let processes: Vec<_> = (0..PROCESSES)
        .map(|index| {
            let record = ProcessRecord::quiet_with_budget(
                format!("frame-{index}"),
                AnswerBounds::with_channels(1024),
                Arc::clone(&budget),
            );
            let webview = TEST_WEBVIEW_ID;
            let pipeline = PipelineId {
                namespace_id: PipelineNamespaceId(1),
                index: Index::new(1).expect("an index"),
            };
            record.hold_pipeline(pipeline, webview, &own_url());
            let gates: Vec<_> = GATES
                .iter()
                .map(|name| gate(&record, name, target.clone(), |_, message| Some(message)))
                .collect();
            (record, gates)
        })
        .collect();
    let grown = descriptors().saturating_sub(before);
    assert!(
        grown <= budget.used() + SLACK,
        "{grown} descriptors more for the gates, and the budget counts {}",
        budget.used()
    );

    let mut waiting = Vec::new();
    for (record, _) in &processes {
        let (reply, answer) = channel::<ImageKey>().expect("a channel");
        for _ in 0..MOST_PENDING_REPLIES {
            let message = PaintMessage::GenerateImageKey(TEST_WEBVIEW_ID, reply.clone());
            waiting.push((paint::rule(record, message).expect("it is passed on"), None));
        }
        waiting.push((
            PaintMessage::GenerateImageKey(TEST_WEBVIEW_ID, reply),
            Some(answer),
        ));
    }
    assert!(budget.used() <= budget.most(), "{}", budget.used());
    let grown = descriptors().saturating_sub(before);
    assert!(
        grown <= budget.used() + SLACK,
        "{grown} descriptors more, and the budget counts {}",
        budget.used()
    );

    drop(waiting);
    wait_until("the replies to be given back", || {
        budget.used() == PROCESSES * DESCRIPTORS_OF_A_PROCESS
    });
    drop(processes);
    wait_until("the processes to be given back", || budget.used() == 0);
}
