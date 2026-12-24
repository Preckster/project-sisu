// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fetch is cancelled while its server sends nothing, and another fetch waits in the cache for
//! the same answer (issue #795).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use embedder_traits::{EventLoopWaker, GenericEmbedderProxy};
use net::async_runtime::init_async_runtime;
use net::connector::CACertificates;
use net::protocols::ProtocolRegistry;
use net::resource_thread::new_core_resource_thread;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder, RequestId};
use net_traits::{CoreResourceMsg, CoreResourceThread, FetchChannels, FetchResponseMsg};
use profile_traits::mem::ProfilerChan as MemProfilerChan;
use profile_traits::time::ProfilerChan;
use servo_base::generic_channel::{self, GenericCallback};
use servo_url::ServoUrl;
use tempfile::TempDir;

/// Long enough for anything that is going to happen on a loaded machine.
const WAIT: Duration = Duration::from_secs(20);

#[derive(Debug, PartialEq)]
enum Seen {
    /// The number of the connection whose request has arrived.
    Request(usize),
    /// The number of the connection that the engine has closed.
    Closed(usize),
}

/// The first connection gets half of an answer and then nothing. Each later one gets all of it.
fn serve(number: usize, mut stream: TcpStream, seen: Sender<Seen>) {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read_exact(&mut byte).is_err() {
            return;
        }
        head.push(byte[0]);
    }
    let _ = seen.send(Seen::Request(number));
    let body = if number == 0 {
        "the first half"
    } else {
        "the first half, the second half"
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nCache-Control: max-age=1000\r\nContent-Length: 31\r\n\r\n{body}"
    );
    while let Ok(1..) = stream.read(&mut byte) {}
    let _ = seen.send(Seen::Closed(number));
}

fn server() -> (String, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/shared", listener.local_addr().unwrap());
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for (number, stream) in listener.incoming().enumerate() {
            let sender = sender.clone();
            let stream = stream.unwrap();
            std::thread::spawn(move || serve(number, stream, sender));
        }
    });
    (url, receiver)
}

fn fetch(thread: &CoreResourceThread, url: &str) -> (RequestId, Receiver<FetchResponseMsg>) {
    let url = ServoUrl::parse(url).unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(url.clone()),
        Referrer::NoReferrer,
    )
    .origin(url.origin())
    .policy_container(Default::default());
    let id = request.id;
    let (sender, receiver) = channel();
    let callback = GenericCallback::new(move |message| {
        let _ = sender.send(message.unwrap());
    })
    .unwrap();
    thread
        .send(CoreResourceMsg::Fetch(
            request,
            FetchChannels::ResponseMsg(callback),
        ))
        .unwrap();
    (id, receiver)
}

#[derive(Clone)]
struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn wake(&self) {}
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
}

#[test]
fn test_a_fetch_that_waited_for_a_cancelled_one_asks_again() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let _runtime = init_async_runtime();

    let (profiler, _profiler) = generic_channel::channel().unwrap();
    let (memory, _memory) = generic_channel::channel().unwrap();
    let (embedder, _) = crossbeam_channel::unbounded();
    let directory = TempDir::new().unwrap();
    let (thread, _private_thread) = new_core_resource_thread(
        None,
        ProfilerChan(Some(profiler)),
        MemProfilerChan(memory),
        GenericEmbedderProxy {
            sender: embedder,
            event_loop_waker: Box::new(NoWaker),
        },
        directory.path().to_owned(),
        directory.path().to_owned(),
        CACertificates::Default,
        false, /* ignore_certificate_errors */
        Arc::new(ProtocolRegistry::default()),
    );
    let (url, seen) = server();

    let (first, first_response) = fetch(&thread, &url);
    assert_eq!(seen.recv_timeout(WAIT), Ok(Seen::Request(0)));
    while !matches!(
        first_response.recv_timeout(WAIT).unwrap(),
        FetchResponseMsg::ProcessResponseChunk(..)
    ) {}

    // The second one waits in the cache for what the first is receiving.
    let (_, second_response) = fetch(&thread, &url);
    assert_eq!(
        seen.recv_timeout(Duration::from_millis(500)),
        Err(RecvTimeoutError::Timeout)
    );

    thread.send(CoreResourceMsg::Cancel(vec![first])).unwrap();

    // The connection is closed although the server is silent, and the second one asks again.
    let after = [
        seen.recv_timeout(WAIT).unwrap(),
        seen.recv_timeout(WAIT).unwrap(),
    ];
    assert!(after.contains(&Seen::Closed(0)), "{after:?}");
    assert!(after.contains(&Seen::Request(1)), "{after:?}");

    let mut body = Vec::new();
    loop {
        match second_response.recv_timeout(WAIT).unwrap() {
            FetchResponseMsg::ProcessResponseChunk(_, chunk) => body.extend_from_slice(&chunk),
            FetchResponseMsg::ProcessResponseEOF(_, result, _) => {
                assert_eq!(result, Ok(()));
                break;
            },
            _ => {},
        }
    }
    assert_eq!(
        String::from_utf8_lossy(&body),
        "the first half, the second half"
    );
}
