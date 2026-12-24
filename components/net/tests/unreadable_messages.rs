/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Issue #835: a content process writes bytes that do not deserialize into a channel that the
//! first process reads on its router thread. Only that channel may end: the router, which is one
//! thread for every process, goes on.
//!
//! The channels are real ones between processes (`multiprocess`), and a request goes the way it
//! goes in the engine: through the first process's rule for the process (`preck-broker`) to the
//! network's thread. The test plays the content process.
//!
//! This is a program of its own: a callback that panics ends the router of the whole program.

use std::io::Read;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use embedder_traits::{EventLoopWaker, GenericEmbedderProxy};
use ipc_channel::ipc::{self, IpcReceiver, IpcSender};
use net::embedder::NetToEmbedderMsg;
use net::protocols::ProtocolRegistry;
use net::resource_thread::new_resource_threads;
use net::test_util::make_server;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    BodyChunkRequest, BodyChunkResponse, BodySource, RedirectMode, Referrer, RequestBody,
    RequestBuilder, RequestMode,
};
use net_traits::{
    CoreResourceMsg, FetchChannels, FetchResponseMsg, NetworkError, ResourceThreads,
    WebSocketDomAction, WebSocketNetworkEvent,
};
use preck_broker::{ProcessRecord, constellation, resource};
use profile_traits::generic_callback::GenericCallback as ProfileGenericCallback;
use profile_traits::mem::ProfilerChan as MemProfilerChan;
use profile_traits::time::ProfilerChan;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{self, CallbackSetter, GenericCallback};
use servo_base::id::{PipelineId, PipelineNamespaceId, TEST_WEBVIEW_ID};
use servo_config::opts::{self, Opts};
use servo_constellation_traits::{
    LoadData, NavigationHistoryBehavior, ScriptToConstellationMessage,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(20);

struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn wake(&self) {}
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(NoWaker)
    }
}

fn network() -> &'static Mutex<ResourceThreads> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        });
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .expect("the cryptography of the network");
    });
    static NETWORK: OnceLock<Mutex<ResourceThreads>> = OnceLock::new();
    NETWORK.get_or_init(|| {
        let (time, _) = generic_channel::channel().expect("a channel");
        let (memory, _) = generic_channel::channel().expect("a channel");
        let directory = TempDir::new().expect("a directory").keep();
        // Built here: `create_generic_embedder_proxy` of `test_util` starts the async runtime,
        // which `new_resource_threads` starts itself, and it can be started only once.
        let embedder: GenericEmbedderProxy<NetToEmbedderMsg> = GenericEmbedderProxy {
            sender: unbounded().0,
            event_loop_waker: Box::new(NoWaker),
        };
        let (threads, _private, _private_sessions, runtime) = new_resource_threads(
            None,
            ProfilerChan(Some(time)),
            MemProfilerChan(memory),
            embedder,
            directory.clone(),
            directory,
            None,
            false,
            Arc::new(ProtocolRegistry::default()),
        );
        std::mem::forget(runtime);
        Mutex::new(threads)
    })
}

/// A route of the first process's router that has nothing to do with the process that the test
/// plays: what another content process would have.
struct OtherRoute {
    sender: GenericCallback<u32>,
    received: Receiver<u32>,
}

impl OtherRoute {
    fn new() -> OtherRoute {
        let (sender, received) = unbounded();
        let route = OtherRoute {
            sender: GenericCallback::new(move |message| {
                let _ = sender.send(message.expect("a number"));
            })
            .expect("a callback"),
            received,
        };
        route.gets_its_messages(1);
        route
    }

    fn gets_its_messages(&self, number: u32) {
        self.sender.send(number).expect("sent");
        assert_eq!(
            self.received.recv_timeout(WAIT),
            Ok(number),
            "a route of another process no longer gets its messages: the router has ended"
        );
    }
}

/// Bytes that are no message of the channel: a number where an enum has a few variants.
fn write_unreadable<T>(sender: IpcSender<T>)
where
    T: Serialize,
{
    sender
        .to_opaque()
        .to::<u32>()
        .send(u32::MAX)
        .expect("the bytes are written");
}

fn refused_as_unreadable(record: &ProcessRecord) {
    let start = Instant::now();
    loop {
        let refusals = record.refusals();
        if refusals
            .iter()
            .any(|refusal| refusal.channel == "resource" && refusal.message == "(unreadable)")
        {
            return;
        }
        assert!(
            start.elapsed() < WAIT,
            "the message that cannot be read was not counted against its sender: {refusals:?}"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn request(own: &ServoUrl, url: ServoUrl) -> RequestBuilder {
    RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        UrlWithBlobClaim::new(url, None),
        Referrer::NoReferrer,
    )
    .origin(own.origin())
    .policy_container(Default::default())
}

/// The process holds a page of this address in the tab that its requests name.
fn hold_page(record: &ProcessRecord, url: &ServoUrl) {
    record.hold_url(url);
    record.hold_pipeline(pipeline(1), TEST_WEBVIEW_ID, url);
}

/// The process's request goes through the rule for it to the network.
fn ask(record: &Arc<ProcessRecord>, message: CoreResourceMsg) {
    let message = resource::rule(record, message).unwrap_or_else(|| {
        panic!("the request was refused: {:?}", record.refusals());
    });
    network()
        .lock()
        .expect("the network")
        .core_thread
        .send(message)
        .expect("the network takes it");
}

/// A POST with a streamed body, for which the process then writes an unreadable chunk. `source`
/// `Null` is a body of unknown length, which the network streams to the server; any other is
/// collected first.
fn a_request_body_that_cannot_be_read(source: BodySource) {
    let _ = network();
    let other = OtherRoute::new();
    let arrived = Arc::new(AtomicBool::new(false));
    let seen = arrived.clone();
    let (server, url) = make_server(move |_, _| seen.store(true, Ordering::SeqCst));
    // A body of a known length is collected before it is sent: not whole, it is not sent.
    let collected = !matches!(source, BodySource::Null);
    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let record = ProcessRecord::quiet("body");
    hold_page(&record, &own);

    let (stream, asked) = ipc::channel::<BodyChunkRequest>().expect("a channel");
    let mut builder = request(&own, url.url()).body(Some(RequestBody::new(stream, source, None)));
    builder.method = http::Method::POST;
    let (sender, answers) = unbounded();
    let callback = GenericCallback::new(move |message| {
        let _ = sender.send(message.expect("an answer of the network"));
    })
    .expect("a callback");
    ask(
        &record,
        CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)),
    );

    let chunks = next_body_stream(&asked);
    write_unreadable(chunks);

    other.gets_its_messages(2);
    loop {
        match answers.recv_timeout(WAIT) {
            Ok(FetchResponseMsg::ProcessResponse(_, response)) => {
                assert_eq!(response.err(), Some(NetworkError::ConnectionFailure));
                break;
            },
            Ok(_) => {},
            Err(error) => panic!("the request was not answered: {error}"),
        }
    }
    refused_as_unreadable(&record);
    assert!(
        !(collected && arrived.load(Ordering::SeqCst)),
        "a body that is not whole was sent"
    );
    let _ = server.close();
}

/// The sender that the network connects to the process's body stream.
fn next_body_stream(asked: &IpcReceiver<BodyChunkRequest>) -> IpcSender<BodyChunkResponse> {
    match asked.try_recv_timeout(WAIT) {
        Ok(BodyChunkRequest::Connect(sender)) => sender,
        other => panic!("the network did not connect to the body: {other:?}"),
    }
}

#[test]
fn an_unreadable_chunk_of_a_body_ends_only_its_request() {
    a_request_body_that_cannot_be_read(BodySource::Object);
}

#[test]
fn an_unreadable_chunk_of_a_streamed_body_ends_only_its_request() {
    a_request_body_that_cannot_be_read(BodySource::Null);
}

/// What the content process sends in the place of the receiver of a WebSocket's actions: a
/// channel of its own, of which it keeps the sending end.
#[derive(Deserialize, Serialize)]
enum ReceiverOfActions {
    Ipc(IpcReceiver<u32>),
}

fn actions_of_a_websocket() -> (IpcSender<u32>, CallbackSetter<WebSocketDomAction>) {
    let (sender, receiver) = ipc::channel::<u32>().expect("a channel");
    let (carrier, carried) = ipc::channel::<ReceiverOfActions>().expect("a channel");
    carrier
        .send(ReceiverOfActions::Ipc(receiver))
        .expect("sent");
    let setter = carried
        .to_opaque()
        .to::<CallbackSetter<WebSocketDomAction>>()
        .recv()
        .expect("the receiver reads as the actions of a WebSocket");
    (sender, setter)
}

/// A WebSocket whose channel of actions gets an unreadable message: while it connects
/// (`handshake` is false: the server never answers) or once it is open.
fn a_websocket_action_that_cannot_be_read(handshake: bool) {
    let _ = network();
    let other = OtherRoute::new();
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    let (accepted, connection) = unbounded();
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        let _ = accepted.send(());
        if handshake {
            let mut socket = tungstenite::accept(stream).expect("a WebSocket");
            while socket.read().is_ok() {}
        } else {
            let mut stream = stream;
            let mut buffer = [0; 1024];
            while matches!(stream.read(&mut buffer), Ok(length) if length > 0) {}
        }
    });

    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let record = ProcessRecord::quiet("websocket");
    hold_page(&record, &own);
    let url = ServoUrl::parse(&format!("ws://{address}/")).expect("an address");
    let builder = request(&own, url.clone()).mode(RequestMode::WebSocket {
        protocols: vec![],
        original_url: url,
    });
    let (sender, events) = unbounded();
    let event_sender = ProfileGenericCallback::new(move |event| {
        let _ = sender.send(event.expect("an event of the network"));
    })
    .expect("a callback");
    let (actions, action_receiver) = actions_of_a_websocket();
    ask(
        &record,
        CoreResourceMsg::Fetch(
            builder,
            FetchChannels::WebSocket {
                event_sender,
                action_receiver,
            },
        ),
    );

    connection.recv_timeout(WAIT).expect("the network connects");
    if handshake {
        match events.recv_timeout(WAIT) {
            Ok(WebSocketNetworkEvent::ConnectionEstablished { .. }) => {},
            other => panic!("the WebSocket did not open: {other:?}"),
        }
    }
    write_unreadable(actions);

    other.gets_its_messages(2);
    match events.recv_timeout(WAIT) {
        Ok(WebSocketNetworkEvent::Fail) => {},
        other => panic!("the WebSocket was not closed as failed: {other:?}"),
    }
    refused_as_unreadable(&record);
}

#[test]
fn an_unreadable_action_ends_only_its_open_websocket() {
    a_websocket_action_that_cannot_be_read(true);
}

#[test]
fn an_unreadable_action_ends_only_its_connecting_websocket() {
    a_websocket_action_that_cannot_be_read(false);
}

#[test]
fn a_process_cannot_say_whom_the_network_tells() {
    let _ = network();
    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let other = ProcessRecord::quiet("another");
    let record = ProcessRecord::quiet("writer");
    hold_page(&record, &own);

    let mut builder = request(&own, own.clone());
    builder.unreadable_report = other.unreadable_report();
    let passed = resource::rule(
        &record,
        CoreResourceMsg::Fetch(builder, FetchChannels::Prefetch),
    );
    let Some(CoreResourceMsg::Fetch(builder, _)) = passed else {
        panic!("the request was refused: {:?}", record.refusals());
    };
    builder.unreadable_report.tell("not a message");

    refused_as_unreadable(&record);
    assert!(other.refusals().is_empty(), "{:?}", other.refusals());
}

/// A form's `POST` navigation: the page of one process writes the body, and the process that runs
/// the new page makes the request with it. A chunk that cannot be read is counted against the
/// writer, not against the process that carried the body to the network.
#[test]
fn an_unreadable_chunk_of_a_forms_body_is_counted_against_its_writer() {
    let _ = network();
    let (_server, url) = make_server(move |_, _| {});
    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let tab = TEST_WEBVIEW_ID;

    let writer = ProcessRecord::quiet("writer of the form");
    let form = pipeline(1);
    writer.hold_url(&own);
    writer.hold_pipeline(form, tab, &own);

    let (stream, asked) = ipc::channel::<BodyChunkRequest>().expect("a channel");
    let mut load = LoadData::new_for_new_unrelated_webview(url.url());
    load.method = http::Method::POST;
    load.data = Some(RequestBody::new(stream, BodySource::Object, None));
    let said = ScriptToConstellationMessage::LoadUrl(
        load,
        NavigationHistoryBehavior::Push,
        Default::default(),
    );
    let Some((_, _, ScriptToConstellationMessage::LoadUrl(load, ..))) =
        constellation::rule(&writer, (tab, form, said))
    else {
        panic!("the load was refused: {:?}", writer.refusals());
    };

    // The constellation puts the new page into another process.
    let carrier = ProcessRecord::quiet("process of the new page");
    let page = pipeline(2);
    carrier.hold_url(&url);
    carrier.hold_pipeline(page, tab, &url);
    carrier.name_navigation(page, &load);

    let mut builder = RequestBuilder::new(
        Some(tab),
        UrlWithBlobClaim::new(url.url(), None),
        Referrer::NoReferrer,
    )
    .policy_container(Default::default())
    .origin(url.origin())
    .mode(RequestMode::Navigate)
    .redirect_mode(RedirectMode::Manual)
    .pipeline_id(Some(page))
    .body(load.data.clone());
    builder.method = http::Method::POST;
    let (sender, answers) = unbounded();
    let callback = GenericCallback::new(move |message| {
        let _ = sender.send(message.expect("an answer of the network"));
    })
    .expect("a callback");
    ask(
        &carrier,
        CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)),
    );

    write_unreadable(next_body_stream(&asked));

    loop {
        match answers.recv_timeout(WAIT) {
            Ok(FetchResponseMsg::ProcessResponse(_, response)) => {
                assert_eq!(response.err(), Some(NetworkError::ConnectionFailure));
                break;
            },
            Ok(_) => {},
            Err(error) => panic!("the request was not answered: {error}"),
        }
    }
    refused_as_unreadable(&writer);
    assert!(carrier.refusals().is_empty(), "{:?}", carrier.refusals());
}

/// A page of the content process.
fn pipeline(index: u32) -> PipelineId {
    PipelineId {
        namespace_id: PipelineNamespaceId(7),
        index: servo_base::id::Index::new(index).expect("an index"),
    }
}

/// Issue #645, point 2: a content process begins a large message in a channel that the first
/// process reads on its router and never sends the rest. The router reads its other channels on,
/// and what it keeps of such messages is bounded for each process by itself.
///
/// The test stops the thread that sends in the middle of its send, so that the rest never comes.
#[cfg(target_os = "linux")]
mod unfinished {
    use std::os::unix::thread::JoinHandleExt;

    use paint_api::CrossProcessPaintApi;
    use preck_broker::admit_paint;
    use servo_base::id::PainterId;

    use super::*;

    /// The most unfinished messages of one group (`ipc-channel`, `MOST_OF_A_GROUP`).
    const MOST_OF_A_PROCESS: usize = 8;

    /// A content process that the test plays, with a page at a server that takes its uploads.
    struct Process {
        record: Arc<ProcessRecord>,
        own: ServoUrl,
    }

    impl Process {
        fn new(name: &str) -> Process {
            let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
            let record = ProcessRecord::quiet(name);
            hold_page(&record, &own);
            Process { record, own }
        }

        /// The sender into the body stream of a new `POST` of the process, as the raw bytes
        /// that a process that was taken over can write into it.
        fn body_stream(&self, url: ServoUrl) -> IpcSender<Vec<u8>> {
            let (stream, asked) = ipc::channel::<BodyChunkRequest>().expect("a channel");
            let mut builder = request(&self.own, url).body(Some(RequestBody::new(
                stream,
                BodySource::Null,
                None,
            )));
            builder.method = http::Method::POST;
            let callback = GenericCallback::new(|_| {}).expect("a callback");
            ask(
                &self.record,
                CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)),
            );
            let chunks = next_body_stream(&asked);
            // The network asks for the first chunk just before it routes the channel.
            assert!(matches!(
                asked.try_recv_timeout(WAIT),
                Ok(BodyChunkRequest::Chunk)
            ));
            chunks.to_opaque().to::<Vec<u8>>()
        }

        fn unread(&self) -> usize {
            self.record
                .refusals()
                .iter()
                .filter(|refusal| refusal.message == "(unreadable)")
                .count()
        }
    }

    extern "C" fn stay(_: libc::c_int) {
        loop {
            // SAFETY: `pause` may be called in a signal handler and takes nothing.
            unsafe { libc::pause() };
        }
    }

    /// Begin a large message in each of `senders`, and never finish one. Returns when the router
    /// has read what there is of them.
    fn stall(senders: Vec<IpcSender<Vec<u8>>>, other: &OtherRoute) {
        // The router is held in a callback of its own meanwhile, so that no send can finish.
        let (held, is_held) = unbounded();
        let (release, released) = unbounded::<()>();
        let holder = GenericCallback::new(move |_: Result<u32, _>| {
            let _ = held.send(());
            let _ = released.recv_timeout(WAIT);
        })
        .expect("a callback");
        holder.send(0).expect("sent");
        is_held.recv_timeout(WAIT).expect("the router is held");

        let threads: Vec<_> = senders
            .into_iter()
            .map(|sender| {
                let whole = Arc::new(AtomicBool::new(false));
                let sent = whole.clone();
                let thread = thread::spawn(move || {
                    let _ = sender.send(vec![0; 4 * 1024 * 1024]);
                    sent.store(true, Ordering::SeqCst);
                });
                (thread, whole)
            })
            .collect();
        // Each is now in its send, and the socket holds no more.
        thread::sleep(Duration::from_secs(1));
        for (thread, whole) in threads {
            assert!(!whole.load(Ordering::SeqCst), "a message was sent whole");
            // SAFETY: the handler only calls `pause`, and the thread is alive: it is not joined.
            unsafe {
                libc::signal(libc::SIGUSR1, stay as *const () as libc::sighandler_t);
                assert_eq!(libc::pthread_kill(thread.as_pthread_t(), libc::SIGUSR1), 0);
            }
        }
        release.send(()).expect("the router");
        // Twice: what was ready when the router was let go is read before the second.
        other.gets_its_messages(2);
        other.gets_its_messages(3);
    }

    /// Issue #771, criterion 3, for the network's `body_port`.
    #[test]
    fn half_a_message_in_a_body_stream_holds_up_no_other_process() {
        let _ = network();
        let other = OtherRoute::new();
        let (_server, url) = make_server(move |_, _| {});
        let process = Process::new("stalls a body");

        stall(vec![process.body_stream(url.url())], &other);

        assert_eq!(process.unread(), 0, "the message was given up at once");
    }

    #[test]
    fn a_process_with_too_many_unfinished_messages_holds_up_only_itself() {
        let _ = network();
        let other = OtherRoute::new();
        let (_server, url) = make_server(move |_, _| {});
        let honest = Process::new("slow and honest");
        let hostile = Process::new("begins too many");

        // The honest one first: it is the one that has waited the longest.
        stall(vec![honest.body_stream(url.url())], &other);
        let many = (0..MOST_OF_A_PROCESS + 1)
            .map(|_| hostile.body_stream(url.url()))
            .collect();
        stall(many, &other);

        assert_eq!(hostile.unread(), 0, "{:?}", hostile.record.refusals());
        assert_eq!(honest.unread(), 0, "{:?}", honest.record.refusals());

        // Another channel of the honest process is still read.
        write_unreadable(honest.body_stream(url.url()));
        refused_as_unreadable(&honest.record);
    }

    /// The process has as many unfinished messages in body streams as it may; the channel that
    /// `last` writes into must count with them, and so is not read. `last` gives the check of
    /// that: reading what it wrote would leave a refusal.
    fn counts_with_the_bodies<Check: FnOnce(&Process)>(last: impl FnOnce(&Process) -> Check) {
        let _ = network();
        let other = OtherRoute::new();
        let (_server, url) = make_server(move |_, _| {});
        let process = Process::new("one more elsewhere");

        let bodies = (0..MOST_OF_A_PROCESS)
            .map(|_| process.body_stream(url.url()))
            .collect();
        stall(bodies, &other);
        assert_eq!(process.unread(), 0, "{:?}", process.record.refusals());

        let check = last(&process);
        // Twice: what was ready is read before the second.
        other.gets_its_messages(2);
        other.gets_its_messages(3);

        check(&process);
    }

    #[test]
    fn a_processs_websocket_actions_count_with_its_bodies() {
        // The server never answers: the network waits in the handshake.
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        let (accepted, connection) = unbounded();
        thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a connection");
            let _ = accepted.send(());
            thread::sleep(WAIT);
            drop(stream);
        });
        counts_with_the_bodies(move |process| {
            let url = ServoUrl::parse(&format!("ws://{address}/")).expect("an address");
            let builder = request(&process.own, url.clone()).mode(RequestMode::WebSocket {
                protocols: vec![],
                original_url: url,
            });
            let event_sender = ProfileGenericCallback::new(|_| {}).expect("a callback");
            let (actions, action_receiver) = actions_of_a_websocket();
            ask(
                &process.record,
                CoreResourceMsg::Fetch(
                    builder,
                    FetchChannels::WebSocket {
                        event_sender,
                        action_receiver,
                    },
                ),
            );
            connection.recv_timeout(WAIT).expect("the network connects");
            write_unreadable(actions.to_opaque().to::<Vec<u8>>());
            |process: &Process| {
                assert_eq!(process.unread(), 0, "{:?}", process.record.refusals());
            }
        });
    }

    #[test]
    fn a_processs_paint_messages_count_with_its_bodies() {
        counts_with_the_bodies(|process| {
            let (painting, _painted) = unbounded();
            let api = admit_paint(&process.record, painting, Box::new(NoWaker));
            let (carrier, carried) = ipc::channel::<CrossProcessPaintApi>().expect("a channel");
            carrier.send(api).expect("sent");
            let api = carried.recv().expect("a sender");
            // A window that is not the process's: painting's gate refuses it once it is read.
            // An unreadable message would not do, as painting only logs one.
            api.generate_frame(vec![PainterId::next()]);
            move |process: &Process| {
                let _keep = api;
                let refusals = process.record.refusals();
                assert!(refusals.is_empty(), "{refusals:?}");
            }
        });
    }
}
