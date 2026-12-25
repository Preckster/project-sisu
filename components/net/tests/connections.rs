// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bound on open connections, seen from the servers.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ipc_channel::ipc;
use net::connections::ConnectionLimits;
use net::connector::{CACertificates, Road, verifier_for};
use net::door::ProxyConfig;
use net::fetch::methods::{CancellationListener, WebSocketChannel};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    BodySource, Destination, InsecureRequestsPolicy, Origin, Referrer, RequestBody, RequestBuilder,
    RequestClient, RequestMode,
};
use net_traits::response::{Response, ResponseBody};
use net_traits::{CoreResourceMsg, NetworkError, WebSocketDomAction, WebSocketNetworkEvent};
use parking_lot::{Mutex, RwLock};
use profile_traits::generic_callback::GenericCallback;
use servo_base::generic_channel::lazy_callback;
use servo_base::id::{
    BrowsingContextId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
use servo_url::ServoUrl;

use crate::{fetch_with_context, mock_origin, new_fetch_context};

fn client(total: usize, per_site: usize) -> (Arc<Road>, Arc<ConnectionLimits>) {
    client_through(ProxyConfig::direct(), total, per_site)
}

fn client_through(
    proxy: ProxyConfig,
    total: usize,
    per_site: usize,
) -> (Arc<Road>, Arc<ConnectionLimits>) {
    client_with(proxy, ConnectionLimits::new(total, per_site))
}

fn client_with(
    proxy: ProxyConfig,
    limits: Arc<ConnectionLimits>,
) -> (Arc<Road>, Arc<ConnectionLimits>) {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let verifier = verifier_for(&proxy);
    let road = Road::with_limits(
        Arc::new(proxy),
        verifier,
        CACertificates::Default,
        false,
        Default::default(),
        limits.clone(),
    );
    (Arc::new(road), limits)
}

/// Fetch `url` with `client` on a thread of its own, and give the body.
fn get(client: &Arc<Road>, url: String) -> JoinHandle<String> {
    let client = client.clone();
    std::thread::spawn(move || {
        let response = fetch_now(client, &url);
        match &*response.actual_response().body.lock() {
            ResponseBody::Done(body) => String::from_utf8_lossy(body).into_owned(),
            other => panic!("{url}: {other:?}"),
        }
    })
}

/// Fetch `url` with `client` on this thread.
fn fetch_now(client: Arc<Road>, url: &str) -> Response {
    let mut context = new_fetch_context(None, None, None);
    Arc::get_mut(&mut context.state).unwrap().road = RwLock::new(client);
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(ServoUrl::parse(url).unwrap()),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default())
    .build();
    fetch_with_context(request, &mut context)
}

fn answer(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\n\r\n{body}",
        body.len()
    )
}

/// Whether the other end of a connection with nothing to read has closed it.
fn is_closed(stream: &TcpStream) -> bool {
    match stream.peek(&mut [0]) {
        Ok(read) => read == 0,
        Err(error) => error.kind() != ErrorKind::WouldBlock,
    }
}

/// `count` servers on one thread, which answer every request and keep their connections. The
/// thread records the most connections that were open at once, and the order in which the other
/// end closed them.
struct Servers {
    urls: Vec<String>,
    most: Arc<AtomicUsize>,
    closed: Receiver<usize>,
}

fn servers(count: usize) -> Servers {
    let listeners: Vec<_> = (0..count)
        .map(|_| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            listener
        })
        .collect();
    let urls = listeners
        .iter()
        .map(|listener| format!("http://{}/", listener.local_addr().unwrap()))
        .collect();
    let most = Arc::new(AtomicUsize::new(0));
    let seen = most.clone();
    let (report, closed) = channel();
    std::thread::spawn(move || serve(&listeners, &seen, &report));
    Servers { urls, most, closed }
}

fn serve(listeners: &[TcpListener], most: &AtomicUsize, report: &Sender<usize>) {
    let mut open: Vec<(usize, TcpStream, Vec<u8>)> = Vec::new();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(120) {
        for (server, listener) in listeners.iter().enumerate() {
            let Ok((stream, _)) = listener.accept() else {
                continue;
            };
            stream.set_nonblocking(true).unwrap();
            // The end of a connection that was closed before this one was made has arrived, so
            // it is not counted with it.
            open.retain(|(server, stream, _)| {
                let closed = is_closed(stream);
                if closed {
                    let _ = report.send(*server);
                }
                !closed
            });
            open.push((server, stream, Vec::new()));
            most.fetch_max(open.len(), Ordering::SeqCst);
        }
        open.retain_mut(|(server, stream, request)| {
            let mut bytes = [0; 4096];
            match stream.read(&mut bytes) {
                Ok(0) => {},
                Ok(read) => {
                    request.extend_from_slice(&bytes[..read]);
                    if request.ends_with(b"\r\n\r\n") {
                        request.clear();
                        let _ = stream.write_all(answer("here").as_bytes());
                    }
                    return true;
                },
                Err(error) if error.kind() == ErrorKind::WouldBlock => return true,
                Err(_) => {},
            }
            let _ = report.send(*server);
            false
        });
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn test_150_servers_stay_within_the_bound_and_all_answer() {
    let (client, limits) = client(16, 16);
    let servers = servers(150);
    let requests: Vec<_> = servers
        .urls
        .iter()
        .map(|url| get(&client, url.clone()))
        .collect();
    for request in requests {
        assert_eq!(request.join().unwrap(), "here");
    }
    let most = servers.most.load(Ordering::SeqCst);
    assert!(most <= 16, "{most} connections were open at once");
    assert!(limits.open() <= 16);
}

#[test]
fn test_the_oldest_idle_connection_makes_room() {
    let (client, _) = client(2, 2);
    let servers = servers(3);
    for url in &servers.urls[..2] {
        assert_eq!(get(&client, url.clone()).join().unwrap(), "here");
    }
    assert_eq!(
        get(&client, servers.urls[2].clone()).join().unwrap(),
        "here"
    );
    assert_eq!(
        servers
            .closed
            .recv_timeout(Duration::from_secs(10))
            .unwrap(),
        0
    );
    assert!(
        servers
            .closed
            .recv_timeout(Duration::from_millis(500))
            .is_err()
    );
    // The one that was kept is used again.
    assert_eq!(
        get(&client, servers.urls[1].clone()).join().unwrap(),
        "here"
    );
    assert_eq!(servers.most.load(Ordering::SeqCst), 2);
}

/// A server that answers its one request in two steps, each when it is told to.
fn slow_server() -> (String, Sender<()>, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (step, steps) = channel::<()>();
    let (asked, was_asked) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let whole = answer("first, then the rest");
        let (start, rest) = whole.split_at(whole.len() - 10);
        let _ = asked.send(());
        let _ = steps.recv();
        let _ = stream.write_all(start.as_bytes());
        let _ = steps.recv();
        let _ = stream.write_all(rest.as_bytes());
        // Kept open, as a server that allows the connection to be used again does.
        let _ = stream.read(&mut byte);
    });
    (url, step, was_asked)
}

#[test]
fn test_a_connection_with_a_request_on_it_is_not_closed() {
    let (client, _) = client(1, 1);
    let (slow, step, was_asked) = slow_server();
    let servers = servers(1);
    let first = get(&client, slow);
    was_asked.recv_timeout(Duration::from_secs(10)).unwrap();
    let second = get(&client, servers.urls[0].clone());
    // No header of the response yet, and then only a part of its body.
    for _ in 0..2 {
        std::thread::sleep(Duration::from_secs(1));
        assert!(!second.is_finished());
        assert_eq!(servers.most.load(Ordering::SeqCst), 0);
        step.send(()).unwrap();
    }
    assert_eq!(first.join().unwrap(), "first, then the rest");
    assert_eq!(second.join().unwrap(), "here");
}

#[test]
fn test_one_site_leaves_room_for_another() {
    let (client, _) = client(3, 2);
    let held: Vec<_> = (0..2).map(|_| slow_server()).collect();
    let _busy: Vec<_> = held
        .iter()
        .map(|(url, ..)| get(&client, url.clone()))
        .collect();
    for (_, _, was_asked) in &held {
        was_asked.recv_timeout(Duration::from_secs(10)).unwrap();
    }
    let servers = servers(2);
    let same_site = get(&client, servers.urls[0].clone());
    let other_site = get(&client, servers.urls[1].replace("127.0.0.1", "localhost"));
    assert_eq!(other_site.join().unwrap(), "here");
    std::thread::sleep(Duration::from_millis(500));
    assert!(!same_site.is_finished());
    for (_, step, _) in &held {
        step.send(()).unwrap();
        step.send(()).unwrap();
    }
    assert_eq!(same_site.join().unwrap(), "here");
}

/// Behind a proxy every connection goes to one address; it still counts for its destination.
#[test]
fn test_connections_to_a_proxy_count_for_their_destination() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (report, asked) = channel();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
                head.push(byte[0]);
            }
            let line = String::from_utf8_lossy(&head);
            let _ = report.send(line.lines().next().unwrap_or_default().to_owned());
            // Never answered.
            held.push(stream);
        }
    });
    let config = ProxyConfig::new("manual", &format!("http://{address}"), "", |_| None);
    let (client, _) = client_through(config, 4, 1);
    // Forwarded and tunnelled, each for two sites.
    for url in [
        "http://one.invalid/",
        "http://two.invalid/",
        "https://three.invalid/",
        "https://four.invalid/",
    ] {
        let _ = get(&client, url.to_owned());
        let line = asked.recv_timeout(Duration::from_secs(10)).unwrap();
        let host = url.split('/').nth(2).unwrap();
        assert!(line.contains(host), "{line} is not for {host}");
    }
}

#[test]
fn test_the_wait_for_a_place_is_not_the_proxys_time_to_answer() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (report, asked) = channel();
    let (release, released) = channel();
    std::thread::spawn(move || {
        for (number, stream) in listener.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let mut buffer = [0; 1024];
            // The greeting of SOCKS5 and the request to connect, both accepted.
            let _ = stream.read(&mut buffer).unwrap();
            stream.write_all(&[5, 0]).unwrap();
            let _ = stream.read(&mut buffer).unwrap();
            stream.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            let _ = stream.read(&mut buffer).unwrap();
            report.send(()).unwrap();
            if number == 0 {
                released.recv().unwrap();
            }
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    let config = ProxyConfig::new("manual", &format!("socks5://{address}"), "", |_| None)
        .with_handshake_limit(Duration::from_millis(500));
    let (client, limits) = client_through(config, 1, 1);
    let first = get(&client, "http://one.invalid/".to_owned());
    asked.recv_timeout(Duration::from_secs(10)).unwrap();
    let second = get(&client, "http://two.invalid/".to_owned());
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(limits.waiting(), 1);
    release.send(()).unwrap();
    assert_eq!(first.join().unwrap(), "ok");
    assert_eq!(second.join().unwrap(), "ok");
}

/// A SOCKS5 proxy whose first handshake goes wrong: it answers the greeting with `refusal`, or
/// not at all. The later ones work, and the site behind them answers `ok`.
fn proxy_that_fails_once(refusal: Option<&'static [u8]>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for (number, stream) in listener.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let mut buffer = [0; 1024];
            let _ = stream.read(&mut buffer);
            if number == 0 {
                if let Some(refusal) = refusal {
                    let _ = stream.write_all(refusal);
                }
                held.push(stream);
                continue;
            }
            stream.write_all(&[5, 0]).unwrap();
            let _ = stream.read(&mut buffer).unwrap();
            stream.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            let _ = stream.read(&mut buffer).unwrap();
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    format!("socks5://{address}")
}

#[test]
fn test_a_failed_proxy_handshake_gives_its_place_back() {
    // A proxy that accepts no login method, and one that says nothing until the time is up.
    for refusal in [Some(&[5, 0xFF][..]), None] {
        let proxy = proxy_that_fails_once(refusal);
        let config = ProxyConfig::new("manual", &proxy, "", |_| None)
            .with_handshake_limit(Duration::from_secs(2));
        let (client, limits) = client_through(config, 1, 1);
        let response = fetch_now(client.clone(), "http://one.invalid/");
        assert!(response.is_network_error(), "{refusal:?}");
        assert_nothing_is_held(&limits);
        assert_eq!(
            get(&client, "http://two.invalid/".to_owned())
                .join()
                .unwrap(),
            "ok"
        );
    }
}

/// A fetch of `url` on a thread of its own, which can be cancelled.
fn cancellable(
    client: &Arc<Road>,
    url: &str,
    body: Option<RequestBody>,
) -> (Arc<CancellationListener>, Receiver<Response>) {
    let client = client.clone();
    let mut context = new_fetch_context(None, None, None);
    Arc::get_mut(&mut context.state).unwrap().road = RwLock::new(client);
    let cancellation = context.cancellation_listener.clone();
    let mut builder = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(ServoUrl::parse(url).unwrap()),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default());
    if body.is_some() {
        builder = builder.method(http::Method::POST).body(body);
    }
    let request = builder.build();
    let (report, response) = channel();
    std::thread::spawn(move || {
        let _ = report.send(fetch_with_context(request, &mut context));
    });
    (cancellation, response)
}

/// A server that takes connections, sends `start` on each and then says nothing more. It reports
/// each connection on which a request has arrived.
fn silent_server(start: &'static str) -> (String, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (report, asked) = channel();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
                head.push(byte[0]);
            }
            let _ = stream.write_all(start.as_bytes());
            let _ = report.send(());
            held.push(stream);
        }
    });
    (url, asked)
}

const WAIT: Duration = Duration::from_secs(10);

/// Wait until no connection has a place or waits for one.
fn assert_nothing_is_held(limits: &ConnectionLimits) {
    let started = Instant::now();
    while (limits.open(), limits.waiting()) != (0, 0) {
        assert!(
            started.elapsed() < WAIT,
            "{} open, {} waiting",
            limits.open(),
            limits.waiting()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn test_a_fetch_cancelled_before_the_headers_gives_its_place_back() {
    let (client, limits) = client(1, 1);
    let (url, asked) = silent_server("");
    let (cancellation, response) = cancellable(&client, &url, None);
    asked.recv_timeout(WAIT).unwrap();
    assert_eq!(limits.open(), 1);
    cancellation.cancel();
    let response = response.recv_timeout(WAIT).unwrap();
    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::LoadCancelled)
    );
    assert_nothing_is_held(&limits);
}

#[test]
fn test_a_fetch_cancelled_during_the_body_gives_its_place_back() {
    let (client, limits) = client(1, 1);
    let (url, asked) = silent_server(
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nAccess-Control-Allow-Origin: *\r\n\r\nstart",
    );
    let (cancellation, response) = cancellable(&client, &url, None);
    asked.recv_timeout(WAIT).unwrap();
    // Time for the headers to arrive; the rest of the body never does.
    assert_eq!(
        response.recv_timeout(Duration::from_secs(1)).err(),
        Some(RecvTimeoutError::Timeout)
    );
    cancellation.cancel();
    response.recv_timeout(WAIT).unwrap();
    assert_nothing_is_held(&limits);
}

#[test]
fn test_a_fetch_cancelled_in_the_queue_leaves_it() {
    let (client, limits) = client(1, 1);
    let (url, asked) = silent_server("");
    let (first, first_response) = cancellable(&client, &url, None);
    asked.recv_timeout(WAIT).unwrap();
    let (other, _asked) = silent_server("");
    let (second, second_response) = cancellable(&client, &other, None);
    let started = Instant::now();
    while limits.waiting() != 1 {
        assert!(started.elapsed() < WAIT);
        std::thread::sleep(Duration::from_millis(10));
    }
    second.cancel();
    second_response.recv_timeout(WAIT).unwrap();
    assert_eq!((limits.open(), limits.waiting()), (1, 0));
    first.cancel();
    first_response.recv_timeout(WAIT).unwrap();
    assert_nothing_is_held(&limits);
}

/// A server may answer before it has the whole body of the request; the fetch then waits for the
/// rest of that body. The connection may go on waiting for it after the fetch is cancelled, but no
/// request is on it, so it makes room for the next one.
#[test]
fn test_a_fetch_cancelled_while_its_request_body_is_sent_gives_its_place_back() {
    let (client, limits) = client(1, 1);
    let (url, asked) = silent_server(
        "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\n\r\n",
    );
    // Nobody ever answers the requests for the chunks of this body.
    let (body_sender, _body_receiver) = ipc::channel().unwrap();
    let body = RequestBody::new(body_sender, BodySource::Null, None);
    let (cancellation, response) = cancellable(&client, &url, Some(body));
    asked.recv_timeout(WAIT).unwrap();
    assert_eq!(
        response.recv_timeout(Duration::from_secs(1)).err(),
        Some(RecvTimeoutError::Timeout)
    );
    cancellation.cancel();
    let response = response.recv_timeout(WAIT).unwrap();
    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::LoadCancelled)
    );
    let (other, asked) = silent_server("");
    let (next, next_response) = cancellable(&client, &other, None);
    asked.recv_timeout(WAIT).unwrap();
    next.cancel();
    next_response.recv_timeout(WAIT).unwrap();
    assert_nothing_is_held(&limits);
}

#[test]
fn test_a_redirect_with_a_body_that_never_ends_is_followed() {
    let (client, _limits) = client(1, 1);
    let (target, _target_asked) = silent_server(
        "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\n\r\n",
    );
    let redirect =
        format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 100\r\n\r\n");
    let (url, _asked) = silent_server(redirect.leak());
    let (_cancellation, response) = cancellable(&client, &url, None);
    let response = response.recv_timeout(WAIT).unwrap();
    assert!(response.get_network_error().is_none());
}

#[test]
fn test_the_unread_body_of_a_redirect_gives_its_place_back() {
    let (client, _limits) = client(2, 2);
    let (target, _target_asked) = silent_server(
        "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\n\r\n",
    );
    let redirect =
        format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 100\r\n\r\n");
    let (url, _asked) = silent_server(redirect.leak());
    let (cancellation, response) = cancellable(&client, &url, None);
    let response = response.recv_timeout(WAIT).unwrap();
    assert!(response.get_network_error().is_none());
    // The fetch is over. Two silent fetches to another server take the two places.
    let (other, other_asked) = silent_server("");
    let (first, first_response) = cancellable(&client, &other, None);
    let (second, second_response) = cancellable(&client, &other, None);
    other_asked.recv_timeout(WAIT).unwrap();
    let both = other_asked.recv_timeout(WAIT);
    cancellation.cancel();
    first.cancel();
    second.cancel();
    let _ = first_response.recv_timeout(WAIT);
    let _ = second_response.recv_timeout(WAIT);
    both.expect("the 302's connection is still held after its fetch ended");
}

#[test]
fn test_the_unread_body_of_a_preflight_gives_its_place_back() {
    let (client, _limits) = client(1, 1);
    let (url, asked) = silent_server(
        "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: PUT\r\nContent-Length: 100\r\n\r\n",
    );
    let mut context = new_fetch_context(None, None, None);
    Arc::get_mut(&mut context.state).unwrap().road = RwLock::new(client);
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(ServoUrl::parse(&url).unwrap()),
        Referrer::NoReferrer,
    )
    .method(http::Method::PUT)
    .mode(RequestMode::CorsMode)
    .use_cors_preflight(true)
    .origin(mock_origin())
    .policy_container(Default::default())
    .build();
    std::thread::spawn(move || {
        let _ = fetch_with_context(request, &mut context);
    });
    // The preflight, then the `PUT` on a second connection.
    asked.recv_timeout(WAIT).unwrap();
    asked
        .recv_timeout(WAIT)
        .expect("the request after the preflight waits for good");
}

/// Two tabs and a page, of ids that no other test has.
fn tabs() -> [WebViewId; 3] {
    PipelineNamespace::install(PipelineNamespaceId(4321));
    std::array::from_fn(|_| WebViewId::mock_for_testing(BrowsingContextId::new()))
}

/// A fetch of `url` for `tab`, of its own page if `own_page`, else of an image in it.
fn fetch_for(
    client: &Arc<Road>,
    url: &str,
    tab: WebViewId,
    own_page: bool,
    pipeline: Option<PipelineId>,
) -> (Arc<CancellationListener>, Receiver<Response>) {
    let client = client.clone();
    let mut context = new_fetch_context(None, None, None);
    Arc::get_mut(&mut context.state).unwrap().road = RwLock::new(client);
    let cancellation = context.cancellation_listener.clone();
    let (destination, mode) = if own_page {
        (Destination::Document, RequestMode::Navigate)
    } else {
        (Destination::Image, RequestMode::NoCors)
    };
    let request = RequestBuilder::new(
        Some(tab),
        UrlWithBlobClaim::from_url_without_having_claimed_blob(ServoUrl::parse(url).unwrap()),
        Referrer::NoReferrer,
    )
    .destination(destination)
    .mode(mode)
    .pipeline_id(pipeline)
    .origin(mock_origin())
    .policy_container(Default::default())
    .client(RequestClient {
        preloaded_resources: Default::default(),
        policy_container: Default::default(),
        origin: Origin::Origin(mock_origin()),
        is_nested_browsing_context: false,
        insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
        upgrade_insecure_navigations_set: Default::default(),
        has_trustworthy_ancestor_origin: false,
        network_partition_key: None,
        top_level_url: None,
    })
    .build();
    let (report, response) = channel();
    std::thread::spawn(move || {
        let _ = report.send(fetch_with_context(request, &mut context));
    });
    (cancellation, response)
}

/// Wait until so many connections have a place and so many wait for one.
fn wait_for(limits: &ConnectionLimits, held: (usize, usize)) {
    let started = Instant::now();
    while (limits.open(), limits.waiting()) != held {
        assert!(
            started.elapsed() < WAIT,
            "{} open, {} waiting",
            limits.open(),
            limits.waiting()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn assert_answered(response: &Receiver<Response>) {
    let response = response.recv_timeout(WAIT).expect("no answer");
    assert_eq!(response.get_network_error(), None);
}

fn assert_cancelled(response: &Receiver<Response>) {
    let response = response.recv_timeout(WAIT).expect("it was not closed");
    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::LoadCancelled)
    );
}

/// A server on an address of its own, which is a site of its own, that never answers.
fn silent_site(number: u8) -> String {
    let listener = TcpListener::bind(format!("127.0.0.{number}:0")).unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let held: Vec<_> = listener.incoming().collect();
        drop(held);
    });
    url
}

#[test]
fn test_ten_domains_that_never_answer_leave_room_for_another_tab() {
    let [first_tab, second_tab, _] = tabs();
    let (client, limits) = client_with(
        ProxyConfig::direct(),
        ConnectionLimits::with_shares(16, 4, 8, 2),
    );
    let held: Vec<_> = (2..12)
        .flat_map(|number| {
            let url = silent_site(number);
            [
                fetch_for(&client, &url, first_tab, false, None),
                fetch_for(&client, &url, first_tab, false, None),
            ]
        })
        .collect();
    wait_for(&limits, (8, 12));
    let servers = servers(1);
    let (_, response) = fetch_for(&client, &servers.urls[0], second_tab, false, None);
    assert_answered(&response);
    held.iter()
        .for_each(|(cancellation, _)| cancellation.cancel());
}

#[test]
fn test_the_page_of_a_tab_gets_a_place_when_all_are_taken() {
    let [first_tab, second_tab, third_tab] = tabs();
    let (client, limits) = client_with(
        ProxyConfig::direct(),
        ConnectionLimits::with_shares(3, 3, 3, 1),
    );
    let (url, asked) = silent_server("");
    let (_, first) = fetch_for(&client, &url, first_tab, false, None);
    asked.recv_timeout(WAIT).unwrap();
    let (_, second) = fetch_for(&client, &url, first_tab, false, None);
    asked.recv_timeout(WAIT).unwrap();
    // The place that is kept.
    let (_, other_page) = fetch_for(&client, &url, second_tab, true, None);
    asked.recv_timeout(WAIT).unwrap();
    wait_for(&limits, (3, 0));

    // None is left: the oldest that is no page goes, and its fetch ends.
    let servers = servers(1);
    let (_, response) = fetch_for(&client, &servers.urls[0], third_tab, true, None);
    assert_answered(&response);
    assert_cancelled(&first);
    assert!(second.try_recv().is_err());
    assert!(other_page.try_recv().is_err());
}

/// A page that is still there never takes half an answer for a whole one: with a length, and
/// where only the end of the connection ends the body.
#[test]
fn test_an_answer_that_is_cut_off_to_make_room_is_a_network_error() {
    let [first_tab, second_tab, _] = tabs();
    for head in [
        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 100\r\n\r\nhalf",
        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nConnection: close\r\n\r\nhalf",
    ] {
        let (client, _) = client_with(
            ProxyConfig::direct(),
            ConnectionLimits::with_shares(1, 1, 1, 0),
        );
        let (url, asked) = silent_server(head);
        let (_, first) = fetch_for(&client, &url, first_tab, false, None);
        asked.recv_timeout(WAIT).unwrap();
        // Time for the half to arrive.
        std::thread::sleep(Duration::from_millis(500));
        let servers = servers(1);
        let (_, response) = fetch_for(&client, &servers.urls[0], second_tab, true, None);
        assert_answered(&response);
        assert_cancelled(&first);
    }
}

/// A server that answers the first request with nothing to show and never answers the second,
/// on one connection. It says when it has the second one.
fn server_that_answers_once() -> (String, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (report, asked_again) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]);
        let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n");
        let _ = stream.read(&mut [0; 4096]);
        let _ = report.send(());
        std::thread::sleep(Duration::from_secs(60));
    });
    (url, asked_again)
}

#[test]
fn test_navigations_do_not_take_a_tab_past_its_share_for_good() {
    let [first_tab, second_tab, _] = tabs();
    // All the servers are of one site, whose bound must not be the one that holds.
    let (client, limits) = client_with(
        ProxyConfig::direct(),
        ConnectionLimits::with_shares(4, 8, 2, 0),
    );
    let held: Vec<_> = (0..4)
        .map(|_| {
            let (url, asked_again) = server_that_answers_once();
            let (_, page) = fetch_for(&client, &url, first_tab, true, None);
            assert_answered(&page);
            // Time for the connection to go back to the pool.
            std::thread::sleep(Duration::from_millis(50));
            let image = fetch_for(&client, &url, first_tab, false, None);
            asked_again
                .recv_timeout(WAIT)
                .expect("the connection of the page is not used again");
            image
        })
        .collect();
    wait_for(&limits, (4, 0));
    let servers = servers(1);
    let (_, response) = fetch_for(&client, &servers.urls[0], second_tab, false, None);
    assert_answered(&response);
    held.iter()
        .for_each(|(cancellation, _)| cancellation.cancel());
}

/// A navigation that hangs holds its place only until another tab is asked for a page.
#[test]
fn test_a_page_closes_an_older_page_when_there_is_nothing_else() {
    let [first_tab, second_tab, _] = tabs();
    let (client, _) = client_with(
        ProxyConfig::direct(),
        ConnectionLimits::with_shares(1, 1, 1, 0),
    );
    let (url, asked) = silent_server("");
    let (_, first) = fetch_for(&client, &url, first_tab, true, None);
    asked.recv_timeout(WAIT).unwrap();
    let servers = servers(1);
    let (_, response) = fetch_for(&client, &servers.urls[0], second_tab, true, None);
    assert_answered(&response);
    assert_cancelled(&first);
}

#[test]
fn test_the_request_of_a_gone_page_gives_way_after_a_while() {
    let [first_tab, second_tab, _] = tabs();
    let (client, limits) = client(1, 1);
    let pipeline = PipelineId::new();
    let (url, asked) = silent_server("");
    let (_, first) = fetch_for(&client, &url, first_tab, false, Some(pipeline));
    asked.recv_timeout(WAIT).unwrap();
    let servers = servers(1);
    let (_, response) = fetch_for(&client, &servers.urls[0], second_tab, false, None);
    wait_for(&limits, (1, 1));
    limits.page_gone(pipeline);
    // Time for a beacon to arrive.
    std::thread::sleep(Duration::from_secs(2));
    assert!(first.try_recv().is_err());
    assert_answered(&response);
    assert_cancelled(&first);
}

#[test]
fn test_the_network_thread_tells_the_bounds_which_pages_are_gone() {
    PipelineNamespace::install(PipelineNamespaceId(4322));
    let pipeline = PipelineId::new();
    let directory = tempfile::TempDir::new().unwrap();
    let network = crate::websocket_ends::network(&directory);
    let limits = ConnectionLimits::of_the_process();
    assert!(!limits.is_gone(pipeline));
    network
        .send(CoreResourceMsg::ForgetPreloadsOfPage(pipeline))
        .unwrap();
    let started = Instant::now();
    while !limits.is_gone(pipeline) {
        assert!(started.elapsed() < WAIT, "the page is not known to be gone");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A server that reads what it is sent and says nothing: no TLS handshake ever ends.
fn mute_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let held: Vec<_> = listener.incoming().collect();
        drop(held);
    });
    address
}

fn short_setup() -> ProxyConfig {
    ProxyConfig::direct().with_handshake_limit(Duration::from_millis(300))
}

#[test]
fn test_a_silent_tls_handshake_gives_its_place_back() {
    let (client, limits) = client_through(short_setup(), 1, 1);
    let url = format!("https://{}/", mute_server());
    let (_, response) = cancellable(&client, &url, None);
    assert!(response.recv_timeout(WAIT).unwrap().is_network_error());
    assert_nothing_is_held(&limits);
}

/// Neither the wait for a place nor the wait for the answer is part of setting up.
#[test]
fn test_the_time_to_set_up_counts_only_the_setting_up() {
    let (client, limits) = client_through(short_setup(), 1, 1);
    let (slow, step, was_asked) = slow_server();
    let first = get(&client, slow);
    was_asked.recv_timeout(WAIT).unwrap();
    let servers = servers(1);
    let second = get(&client, servers.urls[0].clone());
    wait_for(&limits, (1, 1));
    std::thread::sleep(Duration::from_millis(1500));
    step.send(()).unwrap();
    step.send(()).unwrap();
    assert_eq!(first.join().unwrap(), "first, then the rest");
    assert_eq!(second.join().unwrap(), "here");
}

/// The second try after a cut off handshake is made for the same tab.
#[test]
fn test_the_second_try_of_a_handshake_counts_for_its_tab() {
    let [tab, ..] = tabs();
    let (client, limits) = client_with(
        ProxyConfig::direct(),
        ConnectionLimits::with_shares(8, 8, 1, 0),
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/", listener.local_addr().unwrap());
    let (report, tried_again) = channel();
    std::thread::spawn(move || {
        // Cut off after the first bytes of the handshake.
        let (mut first, _) = listener.accept().unwrap();
        let _ = first.read(&mut [0; 16]);
        drop(first);
        let (_second, _) = listener.accept().unwrap();
        let _ = report.send(());
        std::thread::sleep(Duration::from_secs(60));
    });
    let (one, _) = fetch_for(&client, &url, tab, false, None);
    tried_again.recv_timeout(WAIT).unwrap();
    let (other, _) = fetch_for(&client, &silent_site(2), tab, false, None);
    wait_for(&limits, (1, 1));
    one.cancel();
    other.cancel();
}

/// Fetch a WebSocket to `address` for `tab`.
fn websocket(client: &Arc<Road>, address: &str, tab: WebViewId) -> Receiver<Response> {
    let mut context = new_fetch_context(None, None, None);
    Arc::get_mut(&mut context.state).unwrap().road = RwLock::new(client.clone());
    let events =
        GenericCallback::new(|_: Result<WebSocketNetworkEvent, _>| {}).expect("no callback");
    let (actions, receiver) = lazy_callback::<WebSocketDomAction>();
    context.websocket_chan = Some(Arc::new(Mutex::new(WebSocketChannel::new(
        events,
        Some(receiver),
    ))));
    // As `resource_thread` hands it to fetch: `wss:` as `https:`.
    let url = ServoUrl::parse(&format!("wss://{address}/")).unwrap();
    let as_https = ServoUrl::parse(&format!("https://{address}/")).unwrap();
    let request = RequestBuilder::new(
        Some(tab),
        UrlWithBlobClaim::from_url_without_having_claimed_blob(as_https),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default())
    .mode(RequestMode::WebSocket {
        protocols: Vec::new(),
        original_url: url,
    })
    .build();
    let (report, response) = channel();
    std::thread::spawn(move || {
        let response = fetch_with_context(request, &mut context);
        drop(actions);
        let _ = report.send(response);
    });
    response
}

#[test]
fn test_a_websocket_counts_for_its_tab_and_has_a_time_to_set_up() {
    let [tab, ..] = tabs();
    let (client, limits) = client_with(
        short_setup().with_handshake_limit(Duration::from_secs(2)),
        ConnectionLimits::with_shares(8, 8, 1, 0),
    );
    let address = mute_server();
    let first = websocket(&client, &address, tab);
    let second = websocket(&client, &address, tab);
    wait_for(&limits, (1, 1));
    assert!(first.recv_timeout(WAIT).unwrap().is_network_error());
    assert!(second.recv_timeout(WAIT).unwrap().is_network_error());
    assert_nothing_is_held(&limits);
}
