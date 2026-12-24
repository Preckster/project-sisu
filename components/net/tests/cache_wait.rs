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
use net_traits::request::{
    BackpressureMode, CacheMode, Destination, RedirectMode, Referrer, Request, RequestBuilder,
    RequestMode, TraversableForUserPrompts,
};
use net_traits::response::{Response, ResponseBody};
use net_traits::{FetchTaskTarget, NetworkError};
use servo_base::id::TEST_PIPELINE_ID;
use servo_url::ServoUrl;

use crate::new_fetch_context;

/// The written time, from the end of the first load: long enough for a loaded machine.
const WAIT: Duration = Duration::from_secs(10);

/// The answer to the first request. Its head and `first` are sent at once, `rest` when the test
/// says so, and then the connection is closed. A conditional request gets a 304 when the test
/// says so, and a whole answer, "again", once the test can no longer say so. Each other later
/// request gets that answer too.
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
    confirm: Sender<()>,
    /// How many conditional requests have arrived.
    conditional: Arc<AtomicUsize>,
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
    let (confirm, confirmed) = channel::<()>();
    let confirmed = Arc::new(std::sync::Mutex::new(confirmed));
    let conditional = Arc::new(AtomicUsize::new(0));
    let conditional_in_server = conditional.clone();
    let answer = Arc::new(answer);
    let asked = Arc::new(AtomicUsize::new(0));
    let asked_in_server = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (released, answer, asked) =
                (released.clone(), answer.clone(), asked_in_server.clone());
            let (confirmed, conditional) = (confirmed.clone(), conditional_in_server.clone());
            std::thread::spawn(move || {
                let Some(head) = read_head(&mut stream) else {
                    return;
                };
                let is_conditional = head.to_ascii_lowercase().contains("if-none-match:");
                if is_conditional {
                    conditional.fetch_add(1, Ordering::SeqCst);
                }
                if is_conditional && confirmed.lock().unwrap().recv().is_ok() {
                    let _ = stream.write_all(
                        b"HTTP/1.1 304 Not Modified\r\nETag: \"one\"\r\nConnection: close\r\n\r\n",
                    );
                } else if head.starts_with("GET /end ") {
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
        confirm,
        conditional,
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

/// The answer at its end, and the bytes that were handed over on the way.
struct Target {
    end: Sender<(Response, Vec<u8>)>,
    chunks: Vec<u8>,
}

impl FetchTaskTarget for Target {
    fn process_request_body(&mut self, _: &Request) {}
    fn process_response(&mut self, _: &Request, _: &Response) {}
    fn process_response_chunk(&mut self, _: &Request, chunk: bytes::Bytes) {
        self.chunks.extend_from_slice(&chunk);
    }
    fn process_response_eof(&mut self, _: &Request, response: &Response) {
        let _ = self
            .end
            .send((response.clone(), std::mem::take(&mut self.chunks)));
    }
    fn process_csp_violations(&mut self, _: &Request, _: Vec<csp::Violation>) {}
    fn process_response_length_hint(&mut self, _: &Request, _: usize) {}
}

type Load = Receiver<(Response, Vec<u8>)>;

fn start(request: Request, context: &FetchContext) -> Load {
    let (sender, receiver) = channel();
    let context = context.clone();
    spawn_task(async move {
        let mut target = Target {
            end: sender,
            chunks: Vec::new(),
        };
        methods::fetch(request, &mut target, &context).await;
    });
    receiver
}

/// The body of a successful answer, or the error.
fn end(load: &Load) -> Result<Vec<u8>, NetworkError> {
    let (response, _) = load.recv_timeout(WAIT).expect("the request was not woken");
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
fn first_and_waiting(server: &Server, first: Request, context: &FetchContext) -> (Load, Load) {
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
    assert_the_server_is_asked_again(&server, &context);
}

/// The server closes the connection before the length it gave. The first request gets what has
/// arrived, and so does the one that waits. The cache does not keep it as the whole answer.
#[test]
fn test_a_load_whose_connection_is_cut_wakes_who_waits_for_it() {
    let server = server(Answer { rest: b"", ..PLAIN });
    let context = new_fetch_context(None, None, None);
    let (first, waiting) = first_and_waiting(&server, request(&server.url).build(), &context);
    server.release.send(()).unwrap();
    assert_eq!(end(&first), Ok(b"some".to_vec()));
    assert_eq!(end(&waiting), Ok(b"some".to_vec()));
    assert_the_server_is_asked_again(&server, &context);
}

/// A new request does not get what is stored for the address: the server answers it.
fn assert_the_server_is_asked_again(server: &Server, context: &FetchContext) {
    let later = start(request(&server.url).build(), context);
    assert_eq!(end(&later), Ok(b"again".to_vec()));
    assert_eq!(server.asked.load(Ordering::SeqCst), 2);
}

/// Cancel `first`, hold it right after it has thrown its body away, and ask for the same
/// address in that moment.
fn ask_while_the_cancelled_load_is_held(
    server: &Server,
    first: Request,
    context: &FetchContext,
    arrive: impl FnOnce(),
) {
    // The first request alone can be cancelled.
    let mut cancellable = context.clone();
    cancellable.cancellation_listener = Arc::new(Default::default());
    let (reached, is_held) = channel();
    let (go_on, may_go_on) = channel();
    *cancellable.cancellation_listener.hold.lock().unwrap() = Some((reached, may_go_on));

    let first = start(first, &cancellable);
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
    arrive();
    cancellable.cancellation_listener.cancel();
    is_held
        .recv_timeout(WAIT)
        .expect("the load did not throw its body away");

    let between = start(request(&server.url).build(), context);
    assert_eq!(end(&between), Ok(b"again".to_vec()));
    assert_eq!(server.asked.load(Ordering::SeqCst), 2);

    go_on.send(()).unwrap();
    let _ = first
        .recv_timeout(WAIT)
        .expect("the first load did not end");
}

/// The load is cancelled while it waits for the server.
#[test]
fn test_a_request_during_a_cancel_does_not_get_an_empty_body() {
    let server = server(PLAIN);
    let context = new_fetch_context(None, None, None);
    let first = request(&server.url).build();
    ask_while_the_cancelled_load_is_held(&server, first, &context, || {});
}

/// The load is cancelled while it waits for its reader to ask for more.
#[test]
fn test_a_request_during_a_cancel_under_backpressure_does_not_get_an_empty_body() {
    let server = server(PLAIN);
    let (_limit, listener) = tokio::sync::watch::channel(1);
    let context = new_fetch_context(None, None, Some(listener));
    let first = request(&server.url)
        .backpressure_mode(BackpressureMode::Controlled { initial_bytes: 1 })
        .build();
    // The first four bytes are over the limit: the load stops reading and waits.
    ask_while_the_cancelled_load_is_held(&server, first, &context, || {
        std::thread::sleep(Duration::from_millis(500));
    });
}

/// Cancel a load whose answer a second request is revalidating: before the server has confirmed
/// the answer with a 304, or once that request waits for the body.
///
/// `not_copied`: the fetch works on the second request itself instead of on a copy, so what the
/// cache adds to revalidate stays on it unless it is taken off again.
fn cancel_while_revalidating(confirm_first: bool, not_copied: bool) {
    let server = server(Answer {
        head: "HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"one\"\r\n",
        ..PLAIN
    });
    let context = new_fetch_context(None, None, None);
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
    let mut second = request(&server.url).cache_mode(CacheMode::NoCache).build();
    if not_copied {
        second.traversable_for_user_prompts = TraversableForUserPrompts::NoTraversable;
        second.redirect_mode = RedirectMode::Error;
    }
    let revalidating = start(second, &context);
    while server.conditional.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline, "no conditional request");
        std::thread::sleep(Duration::from_millis(10));
    }
    if confirm_first {
        server.confirm.send(()).unwrap();
        // Two places in the list: one from when the cache chose the answer, which stays there
        // though nobody listens, and one from the 304.
        wait_for_waiting(&context, &server.url, 2);
    }

    cancellable.cancellation_listener.cancel();
    let _ = first
        .recv_timeout(WAIT)
        .expect("the first load did not end");
    if !confirm_first {
        server.confirm.send(()).unwrap();
    }
    // For a second conditional request, which must not be made.
    server.confirm.send(()).unwrap();
    let (response, chunks) = revalidating
        .recv_timeout(WAIT)
        .expect("the request was not woken");
    assert_eq!(response.get_network_error(), None);
    assert_eq!(chunks, b"again".to_vec());
    assert_eq!(server.conditional.load(Ordering::SeqCst), 1);
    assert_eq!(server.asked.load(Ordering::SeqCst), 2);
}

/// A request that revalidated a stored answer waits for its body like any other: when that
/// load is cancelled it asks again, and is not handed the empty body.
#[test]
fn test_a_cancelled_load_makes_a_revalidated_request_ask_again() {
    cancel_while_revalidating(true, false);
}

/// The 304 confirms an answer that is no longer there to be handed out.
#[test]
fn test_a_load_cancelled_before_the_304_makes_the_revalidating_request_ask_again() {
    cancel_while_revalidating(false, false);
}

#[test]
fn test_a_cancelled_load_makes_a_revalidated_request_that_was_not_copied_ask_again() {
    cancel_while_revalidating(true, true);
}

#[test]
fn test_a_load_cancelled_before_the_304_makes_a_request_that_was_not_copied_ask_again() {
    cancel_while_revalidating(false, true);
}

/// A stored answer that varies on the header that revalidates it cannot be used once a 304 has
/// confirmed it. The request then asks once for the whole answer, and does not revalidate again.
#[test]
fn test_a_304_for_an_answer_that_varies_on_the_condition_asks_once_for_all_of_it() {
    let server = server(Answer {
        head: "HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"one\"\r\n\
               Vary: If-None-Match\r\n",
        ..PLAIN
    });
    let context = new_fetch_context(None, None, None);
    server.release.send(()).unwrap();
    let first = start(request(&server.url).build(), &context);
    assert_eq!(end(&first), Ok(b"somebody".to_vec()));

    // A few confirmations, then none: a request that goes on revalidating ends all the same.
    for _ in 0..3 {
        server.confirm.send(()).unwrap();
    }
    drop(server.confirm);
    let second = start(
        request(&server.url).cache_mode(CacheMode::NoCache).build(),
        &context,
    );
    assert_eq!(end(&second), Ok(b"again".to_vec()));
    assert_eq!(server.conditional.load(Ordering::SeqCst), 1);
    assert_eq!(server.asked.load(Ordering::SeqCst), 2);
}
