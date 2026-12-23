// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a WebSocket of a content process ends (issue #532): at a `Cancel`, before and after the
//! server has answered, and at an action that cannot be read. Its own program: the tests run in
//! multiprocess mode, which is a setting of the whole process.

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Once};
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use embedder_traits::{EventLoopWaker, GenericEmbedderProxy, WebResourceResponseMsg};
use ipc_channel::ipc;
use ipc_channel::router::ROUTER;
use net::connector::CACertificates;
use net::embedder::NetToEmbedderMsg;
use net::protocols::ProtocolRegistry;
use net::resource_thread::new_core_resource_thread;
use net_traits::request::{Referrer, RequestBuilder, RequestId, RequestMode};
use net_traits::{CoreResourceMsg, FetchChannels, WebSocketDomAction, WebSocketNetworkEvent};
use profile_traits::generic_callback::GenericCallback;
use profile_traits::mem::ProfilerChan as MemProfilerChan;
use profile_traits::time::ProfilerChan;
use servo_base::generic_channel::{self, CallbackSetter, GenericSender, lazy_callback};
use servo_base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use servo_config::opts::{Opts, initialize_options};
use servo_url::ServoUrl;
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(10);

struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn wake(&self) {}

    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(NoWaker)
    }
}

fn multiprocess() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        initialize_options(Opts {
            multiprocess: true,
            ..Default::default()
        })
    });
}

/// A network thread with an embedder that lets every request go.
fn network(directory: &TempDir) -> GenericSender<CoreResourceMsg> {
    let (sender, embedder) = unbounded();
    std::thread::spawn(move || {
        while let Ok(message) = embedder.recv() {
            if let NetToEmbedderMsg::WebResourceRequested(_, _, response) = message {
                let _ = response.send(WebResourceResponseMsg::DoNotIntercept);
            }
        }
    });
    let proxy = GenericEmbedderProxy {
        sender,
        event_loop_waker: Box::new(NoWaker),
    };
    let (profiler, _) = generic_channel::channel().unwrap();
    let (memory, _) = generic_channel::channel().unwrap();
    new_core_resource_thread(
        None,
        ProfilerChan(Some(profiler)),
        MemProfilerChan(memory),
        proxy,
        directory.path().to_owned(),
        directory.path().to_owned(),
        CACertificates::Default,
        false,
        Arc::new(ProtocolRegistry::with_internal_protocols()),
    )
    .0
}

/// Ask `network` for a WebSocket to `server`, and accept its connection.
fn connect(
    network: &GenericSender<CoreResourceMsg>,
    server: &TcpListener,
    action_receiver: CallbackSetter<WebSocketDomAction>,
    events: Sender<WebSocketNetworkEvent>,
) -> (RequestId, TcpStream) {
    let url = ServoUrl::parse(&format!("ws://{}/", server.local_addr().unwrap())).unwrap();
    let event_sender = GenericCallback::new(move |event: Result<WebSocketNetworkEvent, _>| {
        let _ = events.send(event.unwrap());
    })
    .unwrap();
    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .pipeline_id(Some(TEST_PIPELINE_ID))
        .policy_container(Default::default())
        .mode(RequestMode::WebSocket {
            protocols: Vec::new(),
            original_url: url,
        });
    let id = request.id;
    network
        .send(CoreResourceMsg::Fetch(
            request,
            FetchChannels::WebSocket {
                event_sender,
                action_receiver,
            },
        ))
        .unwrap();
    let (connection, _) = server.accept().unwrap();
    connection.set_read_timeout(Some(WAIT)).unwrap();
    (id, connection)
}

/// Read until the other end closes. A read that times out fails the test.
fn wait_for_the_close(connection: &mut TcpStream) {
    let mut bytes = [0; 4096];
    loop {
        match connection.read(&mut bytes) {
            Ok(0) => return,
            Ok(_) => {},
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => return,
            Err(error) => panic!("the WebSocket was not closed: {error}"),
        }
    }
}

#[test]
fn test_cancel_closes_a_websocket_that_the_server_has_not_answered() {
    multiprocess();
    let directory = TempDir::new().unwrap();
    let network = network(&directory);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let (_actions, action_receiver) = lazy_callback::<WebSocketDomAction>();
    let (events, _received) = unbounded();
    let (id, mut connection) = connect(&network, &server, action_receiver, events);

    network.send(CoreResourceMsg::Cancel(vec![id])).unwrap();
    wait_for_the_close(&mut connection);
}

#[test]
fn test_cancel_closes_an_open_websocket() {
    multiprocess();
    let directory = TempDir::new().unwrap();
    let network = network(&directory);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let (_actions, action_receiver) = lazy_callback::<WebSocketDomAction>();
    let (events, received) = unbounded();
    let (id, connection) = connect(&network, &server, action_receiver, events);
    let mut socket = tungstenite::accept(connection).expect("a handshake");
    assert!(matches!(
        received.recv_timeout(WAIT),
        Ok(WebSocketNetworkEvent::ConnectionEstablished { .. })
    ));

    network.send(CoreResourceMsg::Cancel(vec![id])).unwrap();
    wait_for_the_close(socket.get_mut());
}

/// The page's process writes the channel of a WebSocket's actions, and the network reads it on
/// the router that every route of the first process shares.
#[test]
fn test_an_unreadable_websocket_action_ends_the_websocket_and_not_the_router() {
    #[derive(serde::Serialize, serde::Deserialize)]
    enum Raw {
        Ipc(ipc::IpcReceiver<u32>),
    }
    multiprocess();
    let directory = TempDir::new().unwrap();
    let network = network(&directory);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    // A `CallbackSetter` whose channel the test can write anything into.
    let (page, from_page) = ipc::channel::<u32>().unwrap();
    let (setter_sender, setter_receiver) =
        ipc::channel::<CallbackSetter<WebSocketDomAction>>().unwrap();
    setter_sender
        .to_opaque()
        .to::<Raw>()
        .send(Raw::Ipc(from_page))
        .unwrap();
    let action_receiver = setter_receiver.recv().unwrap();
    let (events, _received) = unbounded();
    // The connection has been made, so the listener for the page's actions is set.
    let (_, mut connection) = connect(&network, &server, action_receiver, events);

    page.send(u32::MAX).unwrap();
    wait_for_the_close(&mut connection);

    let (sender, receiver) = ipc::channel::<u32>().unwrap();
    let (passed_on, arrived) = unbounded();
    ROUTER.add_typed_route(
        receiver,
        Box::new(move |message| {
            let _ = passed_on.send(message.unwrap());
        }),
    );
    sender.send(7).unwrap();
    assert_eq!(arrived.recv_timeout(WAIT), Ok(7));
}
