// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A request that finds in the HTTP cache an answer whose body is still arriving waits for it.
//! However the load that brings the body ends, the waiting request goes on or fails: at the
//! latest [`WAIT`] after the end. One test for each way of ending.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use content_security_policy as csp;
use net::async_runtime::{spawn_blocking_task, spawn_task};
use net::fetch::methods::{self, FetchContext};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Destination, Referrer, Request, RequestBuilder, RequestMode};
use net_traits::response::{Response, ResponseBody};
use net_traits::{FetchTaskTarget, NetworkError};
use servo_base::id::TEST_PIPELINE_ID;
use servo_url::ServoUrl;

use crate::new_fetch_context;

/// The written time, from the end of the first load: long enough for a loaded machine.
const WAIT: Duration = Duration::from_secs(10);

/// The answer to the first request. Its head and `first` are sent at once, `rest` when the test
/// says so, and then the connection is closed. Each later request gets a whole answer, "again".
struct Answer {
    head: &'static str,
    first: &'static [u8],
    rest: &'static [u8],
}

const PLAIN: Answer = Answer {
    head: "HTTP/1.1 200 OK\r\nContent-Length: 8\r\n",
    first: b"some",
    rest: b"body",
};

struct Server {
    url: ServoUrl,
    release: Sender<()>,
    /// How often the path of the first request was asked for.
    asked: Arc<AtomicUsize>,
}

fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    String::from_utf8(head).ok()
}

fn server(answer: Answer) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (release, released) = channel::<()>();
    let released = Arc::new(std::sync::Mutex::new(released));
    let answer = Arc::new(answer);
    let asked = Arc::new(AtomicUsize::new(0));
    let asked_in_server = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (released, answer, asked) =
                (released.clone(), answer.clone(), asked_in_server.clone());
            std::thread::spawn(move || {
                let Some(head) = read_head(&mut stream) else {
                    return;
                };
                if head.starts_with("GET /end ") {
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nend",
                    );
                } else if asked.fetch_add(1, Ordering::SeqCst) == 0 {
                    let _ = write!(
                        stream,
                        "{}Cache-Control: max-age=1000\r\nConnection: close\r\n\r\n",
                        answer.head
                    );
                    let _ = stream.write_all(answer.first);
                    let _ = released.lock().unwrap().recv();
                    let _ = stream.write_all(answer.rest);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nagain",
                    );
                }
            });
        }
    });
    Server {
        url: ServoUrl::parse(&format!("http://{address}/start")).unwrap(),
        release,
        asked,
    }
}

fn request(url: &ServoUrl) -> RequestBuilder {
    RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .origin(url.origin())
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .mode(RequestMode::SameOrigin)
    .policy_container(Default::default())
}

struct Target(Sender<Response>);

impl FetchTaskTarget for Target {
    fn process_request_body(&mut self, _: &Request) {}
    fn process_response(&mut self, _: &Request, _: &Response) {}
    fn process_response_chunk(&mut self, _: &Request, _: bytes::Bytes) {}
    fn process_response_eof(&mut self, _: &Request, response: &Response) {
        let _ = self.0.send(response.clone());
    }
    fn process_csp_violations(&mut self, _: &Request, _: Vec<csp::Violation>) {}
    fn process_response_length_hint(&mut self, _: &Request, _: usize) {}
}

fn start(request: Request, context: &FetchContext) -> Receiver<Response> {
    let (sender, receiver) = channel();
    let context = context.clone();
    spawn_task(async move {
        methods::fetch(request, &mut Target(sender), &context).await;
    });
    receiver
}

/// The body of a successful answer, or the error.
fn end(load: &Receiver<Response>) -> Result<Vec<u8>, NetworkError> {
    let response = load.recv_timeout(WAIT).expect("the request was not woken");
    if let Some(error) = response.get_network_error() {
        return Err(error.clone());
    }
    match *response.actual_response().body.lock() {
        ResponseBody::Done(ref body) => Ok(body.clone()),
        ref body => panic!("the body is not complete: {body:?}"),
    }
}

/// Until `count` requests wait in the cache for the body of the answer to `url`.
fn wait_for_waiting(context: &FetchContext, url: &ServoUrl, count: usize) {
    let request = request(url).build();
    let deadline = Instant::now() + WAIT;
    loop {
        let cache = context.state.clone();
        let request = request.clone();
        let waiting =
            spawn_blocking_task(async move { cache.http_cache.waiting_consumers(&request).await });
        if waiting == count {
            return;
        }
        assert!(Instant::now() < deadline, "{waiting} requests wait");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Start `first`, then a second request for the same address that waits for its body.
fn first_and_waiting(
    server: &Server,
    first: Request,
    context: &FetchContext,
) -> (Receiver<Response>, Receiver<Response>) {
    let first = start(first, context);
    // The answer is in the cache once its head has arrived.
    let deadline = Instant::now() + WAIT;
    while server.asked.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let cached = request(&server.url).build();
    loop {
        let state = context.state.clone();
        let cached = cached.clone();
        if spawn_blocking_task(async move { state.http_cache.holds(&cached).await }) {
            break;
        }
        assert!(Instant::now() < deadline, "the answer was not stored");
        std::thread::sleep(Duration::from_millis(10));
    }
    let waiting = start(request(&server.url).build(), context);
    wait_for_waiting(context, &server.url, 1);
    (first, waiting)
}

#[test]
fn test_a_load_that_is_done_wakes_who_waits_for_it() {
    let server = server(PLAIN);
    let context = new_fetch_context(None, None, None);
    let (first, waiting) = first_and_waiting(&server, request(&server.url).build(), &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Ok(b"somebody".to_vec()));
    assert_eq!(end(&waiting), Ok(b"somebody".to_vec()));
}

#[test]
fn test_a_synchronous_load_wakes_who_waits_for_it() {
    let server = server(PLAIN);
    let context = new_fetch_context(None, None, None);
    let synchronous = request(&server.url).synchronous(true).build();
    let (first, waiting) = first_and_waiting(&server, synchronous, &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Ok(b"somebody".to_vec()));
    assert_eq!(end(&waiting), Ok(b"somebody".to_vec()));
}

/// The integrity metadata is the first request's own: the other one gets the answer.
#[test]
fn test_a_load_refused_by_its_integrity_check_wakes_who_waits_for_it() {
    let server = server(PLAIN);
    let context = new_fetch_context(None, None, None);
    let checked = request(&server.url)
        .integrity_metadata("sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into())
        .build();
    let (first, waiting) = first_and_waiting(&server, checked, &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Err(NetworkError::SubresourceIntegrity));
    assert_eq!(end(&waiting), Ok(b"somebody".to_vec()));
}

/// `nosniff` refuses a text as a script, and takes it for anything else.
#[test]
fn test_a_load_whose_answer_is_refused_wakes_who_waits_for_it() {
    let server = server(Answer {
        head: "HTTP/1.1 200 OK\r\nContent-Length: 8\r\nContent-Type: text/plain\r\n\
               X-Content-Type-Options: nosniff\r\n",
        ..PLAIN
    });
    let context = new_fetch_context(None, None, None);
    let script = request(&server.url)
        .destination(Destination::Script)
        .build();
    let (first, waiting) = first_and_waiting(&server, script, &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Err(NetworkError::Nosniff));
    assert_eq!(end(&waiting), Ok(b"somebody".to_vec()));
}

/// The redirect has a body of its own, which is still arriving when the first load is already
/// done with the address it leads to.
#[test]
fn test_a_load_that_was_redirected_wakes_who_waits_for_the_redirect() {
    let server = server(Answer {
        head: "HTTP/1.1 301 Moved Permanently\r\nLocation: /end\r\nContent-Length: 8\r\n",
        ..PLAIN
    });
    let context = new_fetch_context(None, None, None);
    let (first, waiting) = first_and_waiting(&server, request(&server.url).build(), &context);
    assert_eq!(end(&first), Ok(b"end".to_vec()));
    server.release.send(()).unwrap();
    assert_eq!(end(&waiting), Ok(b"end".to_vec()));
    assert_eq!(server.asked.load(Ordering::SeqCst), 1);
}

/// What was cancelled is not the whole answer: who waited for it asks the server itself.
#[test]
fn test_a_cancelled_load_makes_who_waits_for_it_ask_again() {
    let server = server(PLAIN);
    let context = new_fetch_context(None, None, None);
    // The first request alone can be cancelled.
    let mut cancellable = context.clone();
    cancellable.cancellation_listener = Arc::new(Default::default());
    let first = start(request(&server.url).build(), &cancellable);
    let deadline = Instant::now() + WAIT;
    loop {
        let state = context.state.clone();
        let cached = request(&server.url).build();
        if spawn_blocking_task(async move { state.http_cache.holds(&cached).await }) {
            break;
        }
        assert!(Instant::now() < deadline, "the answer was not stored");
        std::thread::sleep(Duration::from_millis(10));
    }
    let waiting = start(request(&server.url).build(), &context);
    wait_for_waiting(&context, &server.url, 1);

    cancellable.cancellation_listener.cancel();
    // The cancellation is seen when the next part arrives.
    server.release.send(()).unwrap();
    let _ = first
        .recv_timeout(WAIT)
        .expect("the first load did not end");
    assert_eq!(end(&waiting), Ok(b"again".to_vec()));
    assert_eq!(server.asked.load(Ordering::SeqCst), 2);
}

#[test]
fn test_a_load_that_fails_to_decompress_fails_who_waits_for_it() {
    let server = server(Answer {
        head: "HTTP/1.1 200 OK\r\nContent-Length: 8\r\nContent-Encoding: gzip\r\n",
        first: b"",
        rest: b"not gzip",
    });
    let context = new_fetch_context(None, None, None);
    let (first, waiting) = first_and_waiting(&server, request(&server.url).build(), &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Err(NetworkError::DecompressionError));
    assert_eq!(end(&waiting), Err(NetworkError::DecompressionError));
}

/// The server closes the connection before the length it gave. The first request gets what has
/// arrived, and so does the one that waits.
#[test]
fn test_a_load_whose_connection_is_cut_wakes_who_waits_for_it() {
    let server = server(Answer { rest: b"", ..PLAIN });
    let context = new_fetch_context(None, None, None);
    let (first, waiting) = first_and_waiting(&server, request(&server.url).build(), &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Ok(b"some".to_vec()));
    assert_eq!(end(&waiting), Ok(b"some".to_vec()));
}
