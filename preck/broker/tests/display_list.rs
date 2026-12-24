// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A display list whose data a content process announces and does not send (issue #645): the
//! window's thread, which paints for every page, must not wait for it.
//!
//! The process is a pretended one: it has the way to painting that the first process gives a
//! content process, and writes into it what it likes. The window's thread is a stand-in that does
//! with each message what `Painter::handle_new_display_list` does: where a message names channels
//! instead of carrying the data, it waits for the data on them.

use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use embedder_traits::{EventLoopWaker, ViewportDetails};
use ipc_channel::ipc;
use paint_api::display_list::{AxesScrollSensitivity, PaintDisplayListInfo, ScrollType};
use paint_api::viewport_description::ViewportDescription;
use paint_api::{CrossProcessPaintApi, PaintMessage, SerializableDisplayListPayload};
use preck_broker::paint::MOST_WAITING_WITH_CHANNELS;
use preck_broker::{MOST_PENDING_REPLIES, ProcessRecord};
use servo_base::Epoch;
use servo_base::generic_channel::{self, GenericCallback, GenericSender, SendError};
use servo_base::id::{
    Index, PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
use servo_config::opts::{self, Opts};
use servo_url::ServoUrl;
use webrender_api::units::LayoutRect;
use webrender_api::{
    BuiltDisplayList, BuiltDisplayListDescriptor, DisplayListBuilder, IdNamespace,
};

#[path = "support/descriptor_limit.rs"]
mod descriptor_limit;

/// Held by each test that makes the first process hold thousands of descriptors: together they
/// would pass the limit, and one of them counts them.
fn many_descriptors() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Longer than the first process waits for a display list's data, and some room.
const LONG: Duration = Duration::from_secs(30);
/// How long the first process waits for one part of a display list's data.
const DATA_WAIT: Duration = Duration::from_secs(5);
/// What another process's message may take while one process is silent.
const AT_ONCE: Duration = Duration::from_secs(2);

fn in_several_processes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // As the first process does when it starts in several processes.
        descriptor_limit::raise();
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        })
    });
}

#[derive(Clone)]
struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {}
}

/// What the window's thread has handled.
#[derive(Debug, PartialEq)]
enum Painted {
    /// A display list: its epoch and the bytes of its items.
    DisplayList(u32, Vec<u8>),
    UpdateEpoch(u32),
    Other,
}

/// The window's thread.
fn window() -> (
    crossbeam_channel::Sender<Result<PaintMessage, SendError>>,
    Receiver<Painted>,
) {
    let (painting, port) = unbounded::<Result<PaintMessage, SendError>>();
    let (report, painted) = unbounded();
    thread::spawn(move || {
        while let Ok(Ok(message)) = port.recv() {
            let handled = match message {
                PaintMessage::SendDisplayList {
                    display_list_info_receiver,
                    display_list_data_receiver,
                    ..
                } => {
                    let (Ok(info), Ok(data)) = (
                        display_list_info_receiver.recv(),
                        display_list_data_receiver.recv(),
                    ) else {
                        continue;
                    };
                    Painted::DisplayList(info.epoch.0, data.items_data)
                },
                PaintMessage::UpdateEpoch { epoch, .. } => Painted::UpdateEpoch(epoch.0),
                PaintMessage::DisplayListReceived {
                    display_list_info,
                    display_list_data,
                    ..
                } => Painted::DisplayList(display_list_info.epoch.0, display_list_data.items_data),
                _ => Painted::Other,
            };
            if report.send(handled).is_err() {
                break;
            }
        }
    });
    (painting, painted)
}

/// A content process that holds one page.
struct Process {
    record: Arc<ProcessRecord>,
    /// The way to painting that the process was given.
    api: CrossProcessPaintApi,
    webview: WebViewId,
    page: PipelineId,
}

fn process(
    number: u32,
    painting: &crossbeam_channel::Sender<Result<PaintMessage, SendError>>,
) -> Process {
    in_several_processes();
    // A thread may install a namespace only once, and a test makes two processes.
    thread_local! {
        static NAMESPACE: () = PipelineNamespace::install(PipelineNamespaceId(900));
    }
    NAMESPACE.with(|_| {});
    let record = ProcessRecord::quiet(format!("test content process {number}"));
    let webview = WebViewId::new(PainterId::from(IdNamespace(number)));
    let page = PipelineId {
        namespace_id: PipelineNamespaceId(number),
        index: Index::new(1).expect("an index"),
    };
    let url = ServoUrl::parse("http://www.own.example/").expect("an address");
    record.hold_pipeline(page, webview, &url);
    let api = preck_broker::admit_paint(&record, painting.clone(), Box::new(NoWaker));
    Process {
        record,
        api,
        webview,
        page,
    }
}

/// The process's way to painting as a process that does not keep to `CrossProcessPaintApi` has
/// it: the sending end, to write any message into.
fn raw(api: &CrossProcessPaintApi) -> GenericCallback<PaintMessage> {
    let (sender, receiver) = ipc::channel::<CrossProcessPaintApi>().expect("a channel");
    sender
        .send(api.clone())
        .expect("sending the way to painting");
    receiver
        .to_opaque()
        .to::<GenericCallback<PaintMessage>>()
        .recv()
        .expect("the sending end")
}

fn info(process: &Process, epoch: u32) -> PaintDisplayListInfo {
    PaintDisplayListInfo::new(
        ViewportDetails::default(),
        LayoutRect::zero(),
        process.page.into(),
        Epoch(epoch),
        AxesScrollSensitivity {
            x: ScrollType::InputEvents,
            y: ScrollType::InputEvents,
        },
        false,
    )
}

fn empty_list(process: &Process) -> BuiltDisplayList {
    let mut builder = DisplayListBuilder::new(process.page.into());
    builder.begin();
    builder.end().1
}

fn descriptor(process: &Process) -> BuiltDisplayListDescriptor {
    empty_list(process).into_data().1
}

/// The sending ends of the channels that a message announces data on. While they are held, the
/// data can still come.
struct Announced {
    info: GenericSender<PaintDisplayListInfo>,
    data: GenericSender<SerializableDisplayListPayload>,
}

/// Send a `SendDisplayList` and nothing after it.
fn announce(process: &Process) -> Announced {
    let (info, info_receiver) = generic_channel::channel().expect("a channel");
    let (data, data_receiver) = generic_channel::channel().expect("a channel");
    raw(&process.api)
        .send(PaintMessage::SendDisplayList {
            webview_id: process.webview,
            display_list_descriptor: descriptor(process),
            display_list_info_receiver: info_receiver,
            display_list_data_receiver: data_receiver,
        })
        .expect("sending");
    Announced { info, data }
}

fn payload(bytes: &[u8]) -> SerializableDisplayListPayload {
    SerializableDisplayListPayload {
        items_data: bytes.to_vec(),
        spatial_tree: Vec::new(),
    }
}

fn next(painted: &Receiver<Painted>, within: Duration) -> Painted {
    painted
        .recv_timeout(within)
        .expect("the window's thread is waiting")
}

/// Issue #645, point 1: a process announces a display list and sends nothing. The window's thread
/// handles what other processes send, and the silent process loses its display list and goes on.
fn silent_after(send: impl FnOnce(&Process, &Announced)) {
    let (painting, painted) = window();
    let silent = process(1, &painting);
    let other = process(2, &painting);

    let announced = announce(&silent);
    send(&silent, &announced);
    silent
        .api
        .update_epoch(silent.webview, silent.page, Epoch(7));
    // Time for the message to get to painting, if it goes there before its data.
    thread::sleep(Duration::from_millis(200));
    other.api.update_epoch(other.webview, other.page, Epoch(3));

    assert_eq!(next(&painted, AT_ONCE), Painted::UpdateEpoch(3));
    assert_eq!(next(&painted, LONG), Painted::UpdateEpoch(7));
    assert_eq!(silent.record.refused(), 1);
    assert_eq!(other.record.refused(), 0);
    drop(announced);
}

#[test]
fn a_display_list_that_is_announced_and_never_sent_does_not_stop_the_window() {
    silent_after(|_, _| {});
}

#[test]
fn a_display_list_without_its_data_does_not_stop_the_window() {
    silent_after(|process, announced| {
        announced.info.send(info(process, 1)).expect("sending");
    });
}

/// The form that carries the data is the first process's own: a process that writes it is
/// refused.
#[test]
fn a_content_process_may_not_send_what_the_first_process_makes() {
    let (painting, painted) = window();
    let process = process(1, &painting);
    raw(&process.api)
        .send(PaintMessage::DisplayListReceived {
            webview_id: process.webview,
            display_list_descriptor: descriptor(&process),
            display_list_info: Box::new(info(&process, 1)),
            display_list_data: payload(b"items"),
        })
        .expect("sending");
    process
        .api
        .update_epoch(process.webview, process.page, Epoch(2));
    assert_eq!(next(&painted, LONG), Painted::UpdateEpoch(2));
    assert_eq!(process.record.refused(), 1);
}

/// What a process that keeps to the rules sends arrives whole and in the order that it was sent,
/// also a list that is far larger than a channel's buffer.
#[test]
fn a_display_list_arrives_before_what_was_sent_after_it() {
    let (painting, painted) = window();
    let honest = process(1, &painting);
    let api = honest.api.clone();
    let paint_info = info(&honest, 5);
    let items: Vec<u8> = (0..4_000_000u32).map(|n| n as u8).collect();
    let (webview, page) = (honest.webview, honest.page);
    let sent = items.clone();
    let descriptor = descriptor(&honest);
    let sender = thread::spawn(move || {
        let (info_sender, info_receiver) = generic_channel::channel().expect("a channel");
        let (data_sender, data_receiver) = generic_channel::channel().expect("a channel");
        raw(&api)
            .send(PaintMessage::SendDisplayList {
                webview_id: webview,
                display_list_descriptor: descriptor,
                display_list_info_receiver: info_receiver,
                display_list_data_receiver: data_receiver,
            })
            .expect("sending");
        info_sender.send(paint_info).expect("sending");
        data_sender.send(payload(&sent)).expect("sending");
        api.update_epoch(webview, page, Epoch(6));
    });

    assert_eq!(next(&painted, LONG), Painted::DisplayList(5, items));
    assert_eq!(next(&painted, LONG), Painted::UpdateEpoch(6));
    assert_eq!(honest.record.refused(), 0);
    sender.join().expect("the sender");
}

/// Data that comes late but within the limit is taken.
#[test]
fn a_display_list_that_is_a_second_late_is_painted() {
    let (painting, painted) = window();
    let slow = process(1, &painting);
    let announced = announce(&slow);
    thread::sleep(Duration::from_secs(1));
    announced.info.send(info(&slow, 2)).expect("sending");
    thread::sleep(Duration::from_secs(1));
    announced.data.send(payload(b"items")).expect("sending");
    assert_eq!(
        next(&painted, LONG),
        Painted::DisplayList(2, b"items".to_vec())
    );
    assert_eq!(slow.record.refused(), 0);
}

/// Send a display list as `CrossProcessPaintApi::send_display_list` does, with bytes of the
/// test's own as its items.
fn send_list(process: &Process, list: PaintDisplayListInfo, items: &[u8]) {
    let announced = announce(process);
    // The information and the data may find the other end gone: the list was refused.
    let _ = announced.info.send(list);
    let _ = announced.data.send(payload(items));
}

/// Poll until the record has at least `count` refusals.
fn refused_within(record: &ProcessRecord, count: usize, within: Duration) {
    let start = Instant::now();
    while record.refused() < count {
        assert!(
            start.elapsed() < within,
            "{} of {count} refusals after {within:?}",
            record.refused()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// The rule runs before the queue of the process's thread: a message that it refuses does not
/// wait, with what it holds, behind a list whose data is missing.
#[test]
fn a_refused_message_does_not_wait_behind_a_silent_display_list() {
    let (painting, _painted) = window();
    let silent = process(1, &painting);
    let announced = announce(&silent);
    silent.api.viewport(
        WebViewId::new(PainterId::from(IdNamespace(2))),
        ViewportDescription::default(),
    );
    refused_within(&silent.record, 1, Duration::from_secs(1));
    drop(announced);
}

#[cfg(target_os = "linux")]
fn open_descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors")
        .count()
}

/// Announce a display list whose sending ends are dropped at once: only what the first process
/// holds of it stays.
fn announce_and_leave(process: &Process, way: &GenericCallback<PaintMessage>) {
    let (_, info_receiver) = generic_channel::channel().expect("a channel");
    let (_, data_receiver) = generic_channel::channel().expect("a channel");
    way.send(PaintMessage::SendDisplayList {
        webview_id: process.webview,
        display_list_descriptor: descriptor(process),
        display_list_info_receiver: info_receiver,
        display_list_data_receiver: data_receiver,
    })
    .expect("sending");
}

/// Behind a silent list only so many messages with channels wait: the rest are refused at once,
/// and their descriptors closed. Another process's list is painted meanwhile.
#[test]
fn only_so_many_display_lists_of_a_process_wait() {
    let _alone = many_descriptors();
    let (painting, painted) = window();
    let flooding = process(1, &painting);
    let other = process(2, &painting);
    let way = raw(&flooding.api);
    let announced = announce(&flooding);
    #[cfg(target_os = "linux")]
    let before = open_descriptors();
    let start = Instant::now();
    let sent = 2_000;
    for _ in 0..sent {
        announce_and_leave(&flooding, &way);
    }
    // The silent list is one of those that wait.
    let refused = sent - (MOST_WAITING_WITH_CHANNELS - 1);
    refused_within(&flooding.record, refused, AT_ONCE);
    // Without a bound there are thousands more. The margin is for the tests that run beside.
    #[cfg(target_os = "linux")]
    {
        let after = open_descriptors();
        assert!(
            after < before + 2 * MOST_WAITING_WITH_CHANNELS + 200,
            "{before} descriptors before, {after} after"
        );
    }
    send_list(&other, info(&other, 4), b"other");
    assert_eq!(
        next(&painted, AT_ONCE),
        Painted::DisplayList(4, b"other".to_vec())
    );
    assert!(
        start.elapsed() < DATA_WAIT,
        "the silent list was given up before the checks were made"
    );
    assert_eq!(flooding.record.refused(), refused);
    assert_eq!(other.record.refused(), 0);
    drop(announced);
}

/// Requests for keys carry a channel as well. Behind a silent list, `asked` of them are sent, of
/// which the rules let `waiting` wait, and then more lists than may wait: those that wait take
/// their places among the messages with channels.
fn keys_that_wait_take_places(
    asked: usize,
    waiting: usize,
    ask: impl Fn(&Process) -> PaintMessage,
) {
    let _alone = many_descriptors();
    let (painting, _painted) = window();
    let flooding = process(1, &painting);
    let way = raw(&flooding.api);
    let announced = announce(&flooding);
    for _ in 0..asked {
        way.send(ask(&flooding)).expect("sending");
    }
    let sent = MOST_WAITING_WITH_CHANNELS;
    for _ in 0..sent {
        announce_and_leave(&flooding, &way);
    }
    // The silent list and the requests leave the other lists the rest of the places.
    let lists = MOST_WAITING_WITH_CHANNELS - 1 - waiting;
    let refused = (asked - waiting) + (sent - lists);
    refused_within(&flooding.record, refused, AT_ONCE);
    // Time for any refusal past those.
    thread::sleep(Duration::from_millis(200));
    assert_eq!(flooding.record.refused(), refused);
    drop(announced);
}

#[test]
fn requests_for_font_keys_that_wait_count_with_the_display_lists() {
    keys_that_wait_take_places(100, 100, |process| {
        let (reply, _) = generic_channel::channel().expect("a channel");
        PaintMessage::GenerateFontKeys(1, 1, reply, PainterId::from(process.webview))
    });
}

/// Of the requests for image keys only the replies that may be pending wait (check 33).
#[test]
fn requests_for_image_keys_that_wait_count_with_the_display_lists() {
    keys_that_wait_take_places(40, MOST_PENDING_REPLIES, |process| {
        let (reply, _) = generic_channel::channel().expect("a channel");
        PaintMessage::GenerateImageKey(process.webview, reply)
    });
}

/// The most descriptors that `docs/design/process-broker.md` 5.7a says one process's waiting
/// messages make the first process hold.
#[cfg(target_os = "linux")]
const MOST_HELD_BY_WAITING: usize = 2_850;

/// The dearest mix that may wait: as many requests for keys as the rules let wait, which hold
/// three descriptors each, and lists in the other places.
#[cfg(target_os = "linux")]
#[test]
fn waiting_messages_hold_no_more_descriptors_than_5_7a_says() {
    let _alone = many_descriptors();
    let (painting, _painted) = window();
    let flooding = process(1, &painting);
    let way = raw(&flooding.api);
    let announced = announce(&flooding);
    let before = open_descriptors();
    let start = Instant::now();
    let (font_keys, image_keys) = (768, MOST_PENDING_REPLIES);
    for _ in 0..font_keys {
        let (reply, _) = generic_channel::channel().expect("a channel");
        way.send(PaintMessage::GenerateFontKeys(
            1,
            1,
            reply,
            PainterId::from(flooding.webview),
        ))
        .expect("sending");
    }
    for _ in 0..image_keys {
        let (reply, _) = generic_channel::channel().expect("a channel");
        way.send(PaintMessage::GenerateImageKey(flooding.webview, reply))
            .expect("sending");
    }
    // The silent list has one of the places.
    for _ in 0..MOST_WAITING_WITH_CHANNELS - 1 - font_keys - image_keys {
        announce_and_leave(&flooding, &way);
    }
    // A message that the rule refuses: once it is, all before it wait.
    flooding.api.viewport(
        WebViewId::new(PainterId::from(IdNamespace(2))),
        ViewportDescription::default(),
    );
    refused_within(&flooding.record, 1, AT_ONCE);
    let after = open_descriptors();
    assert!(
        start.elapsed() < DATA_WAIT,
        "the silent list was given up before the checks were made"
    );
    assert_eq!(flooding.record.refused(), 1, "a message did not wait");
    // The margin is for the tests that run beside.
    assert!(
        after <= before + MOST_HELD_BY_WAITING + 200,
        "{before} descriptors before, {after} after"
    );
    drop(announced);
}

/// The count goes down as the lists are read: a process that keeps to the rules and sends many
/// lists one after the other loses none.
#[test]
fn a_thousand_display_lists_in_a_row_are_all_painted() {
    let _alone = many_descriptors();
    let (painting, painted) = window();
    let honest = process(1, &painting);
    // WebRender's builder puts bytes into a list with nothing in it.
    let items = empty_list(&honest).into_data().0.items_data;
    // Twice: together they are more than may wait, so each list that is read must give up its
    // place.
    for _ in 0..2 {
        for epoch in 0..1_000 {
            honest.api.send_display_list(
                honest.webview,
                &info(&honest, epoch),
                empty_list(&honest),
            );
        }
        for epoch in 0..1_000 {
            assert_eq!(
                next(&painted, LONG),
                Painted::DisplayList(epoch, items.clone())
            );
        }
    }
    assert_eq!(honest.record.refused(), 0);
}

/// F19 (a): the pipeline that a display list is drawn at is in its information, and must be a
/// page of the process, not one that another process holds in the same web view.
#[test]
fn a_display_list_for_another_processes_page_is_refused() {
    let (painting, painted) = window();
    let sender = process(1, &painting);
    let other = process(2, &painting);
    let url = ServoUrl::parse("http://www.other.example/").expect("an address");
    other.record.hold_pipeline(other.page, sender.webview, &url);

    let mut foreign = info(&sender, 1);
    foreign.pipeline_id = other.page.into();
    send_list(&sender, foreign, b"foreign");
    send_list(&sender, info(&sender, 2), b"own");

    assert_eq!(
        next(&painted, LONG),
        Painted::DisplayList(2, b"own".to_vec())
    );
    assert_eq!(sender.record.refused(), 1);
}

/// Check 44 (issue #802): the page that a list is for comes with its information, so what the
/// window shows is asked again when the list is there. The process has another page in the window
/// all the time, so the message itself passes.
#[test]
fn a_display_list_for_a_page_that_was_left_is_not_painted() {
    let (painting, painted) = window();
    let process = process(1, &painting);
    let url = ServoUrl::parse("http://www.own.example/next").expect("an address");
    let next_page = PipelineId {
        namespace_id: PipelineNamespaceId(1),
        index: Index::new(2).expect("an index"),
    };
    process
        .record
        .hold_pipeline(next_page, process.webview, &url);
    let arrived = |epoch| {
        // Something after the list that is always painted: the list has been dealt with then.
        process
            .api
            .update_epoch(process.webview, next_page, Epoch(epoch));
        next(&painted, LONG)
    };

    // The page is left while the data of its list is on the way: the list is late, not refused.
    let announced = announce(&process);
    process.record.leave_tab(process.page);
    announced
        .info
        .send(info(&process, 1))
        .expect("the information");
    announced.data.send(payload(b"late")).expect("the data");
    assert_eq!(arrived(11), Painted::UpdateEpoch(11));
    assert_eq!(process.record.refused(), 0);

    // In the session history for longer than the grace.
    process.record.enter_tab(process.page);
    process
        .record
        .leave_tab_at(process.page, Instant::now() - Duration::from_secs(11));
    send_list(&process, info(&process, 2), b"history");
    assert_eq!(arrived(12), Painted::UpdateEpoch(12));
    assert_eq!(process.record.refused(), 1);

    // The person goes back.
    process.record.enter_tab(process.page);
    send_list(&process, info(&process, 3), b"back");
    assert_eq!(
        next(&painted, LONG),
        Painted::DisplayList(3, b"back".to_vec())
    );
    assert_eq!(process.record.refused(), 1);
}

/// How long the window's thread is busy with taking a display list's data, and how long a list
/// takes from the sender to the window's thread. Run by hand, with `--release`:
/// `cargo test --release -p preck-broker --test display_list figures -- --ignored --nocapture`
#[test]
#[ignore = "prints figures"]
fn figures() {
    in_several_processes();
    for size in [20_000usize, 500_000, 5_000_000] {
        let (painting, port) = unbounded::<Result<PaintMessage, SendError>>();
        let sender_process = process(1, &painting);
        let api = sender_process.api.clone();
        let (webview, page) = (sender_process.webview, sender_process.page);
        let paint_info = info(&sender_process, 1);
        let lists = 300;
        let (go, ready) = unbounded::<Instant>();
        let (done, finished) = unbounded::<()>();
        thread::spawn(move || {
            let bytes = vec![7u8; size];
            for _ in 0..lists {
                let mut builder = DisplayListBuilder::new(page.into());
                builder.begin();
                let (_, list) = builder.end();
                let (_, descriptor) = list.into_data();
                let (info_sender, info_receiver) = generic_channel::channel().expect("a channel");
                let (data_sender, data_receiver) = generic_channel::channel().expect("a channel");
                go.send(Instant::now()).expect("the window");
                raw(&api)
                    .send(PaintMessage::SendDisplayList {
                        webview_id: webview,
                        display_list_descriptor: descriptor,
                        display_list_info_receiver: info_receiver,
                        display_list_data_receiver: data_receiver,
                    })
                    .expect("sending");
                info_sender.send(paint_info.clone()).expect("sending");
                data_sender.send(payload(&bytes)).expect("sending");
                // One at a time, as frames are.
                finished.recv().expect("the window");
            }
        });
        let mut busy = Vec::new();
        let mut whole = Vec::new();
        for _ in 0..lists {
            let message = port.recv().expect("a message").expect("readable");
            let arrived = Instant::now();
            match message {
                PaintMessage::SendDisplayList {
                    display_list_info_receiver,
                    display_list_data_receiver,
                    ..
                } => {
                    display_list_info_receiver.recv().expect("info");
                    display_list_data_receiver.recv().expect("data");
                },
                PaintMessage::DisplayListReceived { .. } => {},
                _ => panic!("another message"),
            }
            busy.push(arrived.elapsed());
            whole.push(ready.recv().expect("the sender").elapsed());
            done.send(()).expect("the sender");
        }
        busy.sort();
        whole.sort();
        println!(
            "{size} bytes: the window's thread {:?} median, {:?} 95th; sender to window {:?} median, {:?} 95th",
            busy[lists / 2],
            busy[lists * 95 / 100],
            whole[lists / 2],
            whole[lists * 95 / 100],
        );
    }
}
